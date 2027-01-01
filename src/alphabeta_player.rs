//! Alpha-beta player wired to eval checkpoints.

use crate::eval::{load_default_checkpoint, EvalCheckpoint, EvalWeights, SearchDefaults};
use crate::game_state::{GameState, Move};
use crate::piece::Color;
use crate::player::{AgentOptions, MoveAnnotation};
use crate::search::{
    search_info_for_display, search_with_progress, SearchConfig, SearchProgress, SearchResult,
};
use std::env;
use std::sync::OnceLock;

/// Convert STM-relative scores to black-absolute.
fn stm_to_black_abs(stm: Color, score: i32) -> i32 {
    match stm {
        Color::Black => score,
        Color::White => -score,
    }
}

/// Cached default seed weights (avoids re-parsing JSON every request).
fn cached_seed_weights() -> Result<&'static EvalWeights, String> {
    static WEIGHTS: OnceLock<Result<EvalWeights, String>> = OnceLock::new();
    WEIGHTS
        .get_or_init(|| load_default_checkpoint().map(|cp| cp.weights))
        .as_ref()
        .map_err(Clone::clone)
}

/// Explicit options override environment settings, then checkpoint defaults.
/// An environment setting that is needed but unreadable is an error: ignoring a
/// mistyped time limit would search without one.
/// Pass a lookup so tests need not mutate process-wide environment variables.
fn search_config(
    defaults: SearchDefaults,
    opts: &AgentOptions,
    env_value: impl Fn(&str) -> Option<String>,
) -> Result<SearchConfig, String> {
    fn setting<T: std::str::FromStr>(
        explicit: Option<T>,
        name: &str,
        env_value: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<T>, String> {
        if explicit.is_some() {
            return Ok(explicit);
        }
        env_value(name)
            .map(|value| {
                value
                    .parse()
                    .map_err(|_| format!("{name}={value:?} is not a valid number"))
            })
            .transpose()
    }
    let mut config = SearchConfig::from(defaults);
    config.cancel = opts.cancel.clone();
    config.cpu_percent = opts.cpu_percent.unwrap_or(100).clamp(10, 100);
    if let Some(depth) = setting(opts.depth, "TAIKYOKU_AB_DEPTH", &env_value)? {
        config.depth = depth.max(1);
    }
    if let Some(ms) = setting(opts.max_time_ms, "TAIKYOKU_AB_TIME_MS", &env_value)? {
        config.max_time_ms = Some(ms);
    }
    if let Some(q) = setting(opts.quiescence_depth, "TAIKYOKU_AB_QDEPTH", &env_value)? {
        config.quiescence_depth = q;
    }
    Ok(config)
}

pub struct AlphaBetaPlayer {
    weights: EvalWeights,
    cache: crate::nnue::PlayerCache,
    config: SearchConfig,
}

impl AlphaBetaPlayer {
    pub fn new(weights: EvalWeights, config: SearchConfig) -> Self {
        Self {
            weights,
            config,
            cache: Default::default(),
        }
    }

    /// Built-in seed weights, default search depth.
    pub fn seed() -> Self {
        Self::new(EvalWeights::seed(), SearchConfig::default())
    }

    /// Build from explicit options (GUI/API), falling back to `TAIKYOKU_AB_MODEL`,
    /// `TAIKYOKU_AB_DEPTH`, `TAIKYOKU_AB_TIME_MS` and `TAIKYOKU_AB_QDEPTH`, then
    /// checkpoint defaults. A requested model that cannot be loaded is an error;
    /// only the default one falls back to the built-in seed.
    pub fn from_options(opts: &AgentOptions) -> Result<Self, String> {
        let path = opts
            .model
            .clone()
            .or_else(|| env::var("TAIKYOKU_AB_MODEL").ok());
        if let Some(path) = path {
            let checkpoint = EvalCheckpoint::load_path(&path)
                .map_err(|e| format!("cannot load model {path}: {e}"))?;
            return Self::from_checkpoint_with_overrides(checkpoint, opts);
        }

        // The built-in agent caches seed weights only. A legacy checkpoint
        // may omit fields whose serde defaults differ from current policy.
        Ok(Self::new(
            cached_seed_weights()?.clone(),
            search_config(SearchDefaults::default(), opts, |name| env::var(name).ok())?,
        ))
    }

    pub fn from_checkpoint(checkpoint: EvalCheckpoint) -> Result<Self, String> {
        Self::from_checkpoint_with_overrides(checkpoint, &AgentOptions::default())
    }

    fn from_checkpoint_with_overrides(
        checkpoint: EvalCheckpoint,
        opts: &AgentOptions,
    ) -> Result<Self, String> {
        let config = search_config(checkpoint.search_defaults, opts, |name| env::var(name).ok())?;
        Ok(Self::new(checkpoint.weights, config))
    }

    pub fn with_depth(mut self, depth: u32) -> Self {
        self.config.depth = depth.max(1);
        self
    }

    pub fn choose_move_inner(&self, game_state: &GameState) -> Option<Move> {
        self.choose_move_annotated_inner(game_state)
            .map(|(mv, _)| mv)
    }

    /// One search: best move plus black-absolute eval telemetry for game records.
    pub fn choose_move_annotated_inner(
        &self,
        game_state: &GameState,
    ) -> Option<(Move, MoveAnnotation)> {
        self.choose_move_with_clock(game_state, None, None)
    }

    pub fn choose_move_with_clock(
        &self,
        game_state: &GameState,
        budget: Option<crate::training::clock::MoveBudget>,
        cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    ) -> Option<(Move, MoveAnnotation)> {
        // A prepared move has no search behind it, so the record says nothing about depth or score.
        if let Some(mv) = self
            .weights
            .opening_book
            .as_ref()
            .and_then(|book| book.get(game_state))
        {
            return Some((mv, MoveAnnotation::default()));
        }
        let mut cfg = self.config.clone();
        cfg.collect_trace = false;
        if let Some(budget) = budget {
            cfg.max_time_ms = Some(budget.hard_ms);
            cfg.fischer_soft_ms = Some(budget.soft_ms);
            cfg.cancel = cancel;
        }
        let result = self.search(game_state, &cfg);
        let mv = match result.best_move {
            Some(mv) => mv,
            None => game_state.generate_legal_moves().into_iter().next()?,
        };
        let stm = game_state.get_current_turn();
        Some((
            mv,
            MoveAnnotation {
                completed_depth: Some(result.completed_depth),
                selected_depth: result.partial_root_depth,
                iteration_timings: result.iteration_timings,
                eval: Some(stm_to_black_abs(stm, result.score)),
                static_eval: Some(stm_to_black_abs(stm, result.static_eval)),
                nodes: Some(result.nodes),
            },
        ))
    }

    /// GUI search for Play and Suggest. Root lines come from the main search.
    /// The reply-tree trace stays off so these actions do not run a second search.
    pub fn analyze(&self, game_state: &GameState) -> crate::search::SearchResult {
        let mut cfg = self.config.clone();
        cfg.collect_trace = false;
        self.search(game_state, &cfg)
    }

    pub fn search(&self, state: &GameState, config: &SearchConfig) -> SearchResult {
        self.search_with_progress(state, config, &mut |_, _, _, _, _| {})
    }

    pub fn search_with_progress(
        &self,
        state: &GameState,
        config: &SearchConfig,
        progress: SearchProgress<'_>,
    ) -> SearchResult {
        let _scope = self
            .weights
            .nnue_runtime
            .as_ref()
            .map(|_| self.cache.enter());
        search_with_progress(state, &self.weights, config, progress)
    }

    pub fn search_info(&self, game_state: &GameState) -> crate::search::SearchInfo {
        let side = match game_state.get_current_turn() {
            crate::piece::Color::Black => "Black",
            crate::piece::Color::White => "White",
        };
        let result = self.analyze(game_state);
        search_info_for_display("ab", side, game_state, self.config.depth, &result)
    }

    pub fn weights(&self) -> &EvalWeights {
        &self.weights
    }

    pub fn config(&self) -> &SearchConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{SearchExperiment, SearchTrial};

    #[test]
    fn checkpoint_policy_survives_runtime_overrides() {
        let saved = SearchDefaults {
            depth: 5,
            max_time_ms: Some(300),
            quiescence_depth: 3,
            experiment: SearchExperiment::HistoryTacticalLmrQFixNull,
            trial: SearchTrial::InternalPvs,
            q_open_any_capture: true,
            q_own_large_only: false,
            ..Default::default()
        };
        let env = |key: &str| {
            Some(
                match key {
                    "TAIKYOKU_AB_DEPTH" => "4",
                    "TAIKYOKU_AB_QDEPTH" => "1",
                    "TAIKYOKU_AB_TIME_MS" => "200",
                    _ => unreachable!(),
                }
                .to_owned(),
            )
        };
        let explicit = AgentOptions {
            depth: Some(0),
            max_time_ms: Some(10),
            quiescence_depth: Some(0),
            cpu_percent: Some(2),
            ..Default::default()
        };
        let opts = AgentOptions::default();
        for (config, expected) in [
            (
                search_config(saved.clone(), &opts, |_| None),
                (5, Some(300), 3, 100),
            ),
            (
                search_config(saved.clone(), &opts, env),
                (4, Some(200), 1, 100),
            ),
            (
                search_config(saved.clone(), &explicit, env),
                (1, Some(10), 0, 10),
            ),
        ] {
            let config = config.unwrap();
            assert_eq!(
                (
                    config.depth,
                    config.max_time_ms,
                    config.quiescence_depth,
                    config.cpu_percent
                ),
                expected
            );
            assert_eq!(
                (config.experiment, config.trial),
                (saved.experiment, saved.trial)
            );
            assert!(config.q_open_any_capture && !config.q_own_large_only);
        }

        // An unreadable limit must not become "no limit", but it does not matter
        // when an explicit option replaces it.
        let bad = |_: &str| Some("5s".to_owned());
        let error = search_config(saved.clone(), &opts, bad).unwrap_err();
        assert!(error.contains("TAIKYOKU_AB_DEPTH"), "{error}");
        assert!(search_config(saved, &explicit, bad).is_ok());
    }

    #[test]
    fn a_requested_model_never_falls_back_to_the_seed() {
        let dir = crate::test_support::TempDir::new();
        let malformed = dir.path().join("malformed.json");
        std::fs::write(&malformed, "{}").unwrap();
        for path in [dir.path().join("missing.json"), malformed] {
            let opts = AgentOptions {
                model: Some(path.display().to_string()),
                ..Default::default()
            };
            let error = AlphaBetaPlayer::from_options(&opts).err().unwrap();
            assert!(error.contains(opts.model.as_ref().unwrap()), "{error}");
        }
    }
}
