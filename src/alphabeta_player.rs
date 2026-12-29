//! Alpha-beta player wired to eval checkpoints.

use crate::eval::{
    load_checkpoint_or_seed, EvalCheckpoint, EvalWeights, SearchDefaults, DEFAULT_MODEL_PATH,
};
use crate::game_state::{GameState, Move};
use crate::piece::Color;
use crate::player::{AgentOptions, MoveAnnotation};
use crate::search::{
    search_info_for_display, search_with_progress, SearchConfig, SearchProgress, SearchResult,
};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Convert STM-relative scores to black-absolute.
fn stm_to_black_abs(stm: Color, score: i32) -> i32 {
    match stm {
        Color::Black => score,
        Color::White => -score,
    }
}

/// Cached default seed weights (avoids re-parsing JSON every request).
fn cached_seed_weights() -> &'static EvalWeights {
    static WEIGHTS: OnceLock<EvalWeights> = OnceLock::new();
    WEIGHTS.get_or_init(|| load_checkpoint_or_seed(DEFAULT_MODEL_PATH).weights)
}

/// Explicit options override environment settings, then checkpoint defaults.
/// Pass a lookup so tests need not mutate process-wide environment variables.
fn search_config(
    defaults: SearchDefaults,
    opts: &AgentOptions,
    env_value: impl Fn(&str) -> Option<String>,
) -> SearchConfig {
    let mut config = SearchConfig::from(defaults);
    config.cancel = opts.cancel.clone();
    config.cpu_percent = opts.cpu_percent.unwrap_or(100).clamp(10, 100);
    if let Some(depth) = opts
        .depth
        .or_else(|| env_value("TAIKYOKU_AB_DEPTH")?.parse().ok())
    {
        config.depth = depth.max(1);
    }
    config.max_time_ms = match (opts.max_time_ms, env_value("TAIKYOKU_AB_TIME_MS")) {
        (Some(ms), _) => Some(ms),
        (None, Some(value)) => value.parse().ok(),
        (None, None) => config.max_time_ms,
    };
    if let Some(q) = opts
        .quiescence_depth
        .or_else(|| env_value("TAIKYOKU_AB_QDEPTH")?.parse().ok())
    {
        config.quiescence_depth = q;
    }
    config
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

    /// Load from `models/ab-seed.json` if present, else built-in seed.
    /// Honors `TAIKYOKU_AB_MODEL` and `TAIKYOKU_AB_DEPTH` / `TAIKYOKU_AB_TIME_MS`.
    pub fn from_env_or_default() -> Self {
        Self::from_options(&AgentOptions::default())
    }

    /// Build from explicit options (GUI/API), falling back to env then checkpoint defaults.
    pub fn from_options(opts: &AgentOptions) -> Self {
        let path = opts
            .model
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| env::var("TAIKYOKU_AB_MODEL").ok().map(PathBuf::from));
        if let Some(path) = path {
            return Self::from_checkpoint_with_overrides(load_checkpoint_or_seed(path), opts);
        }

        // The built-in agent caches seed weights only. A legacy checkpoint
        // may omit fields whose serde defaults differ from current policy.
        Self::new(
            cached_seed_weights().clone(),
            search_config(SearchDefaults::default(), opts, |name| env::var(name).ok()),
        )
    }

    pub fn from_checkpoint(checkpoint: EvalCheckpoint) -> Self {
        Self::from_checkpoint_with_overrides(checkpoint, &AgentOptions::default())
    }

    fn from_checkpoint_with_overrides(checkpoint: EvalCheckpoint, opts: &AgentOptions) -> Self {
        let config = search_config(checkpoint.search_defaults, opts, |name| env::var(name).ok());
        Self::new(checkpoint.weights, config)
    }

    pub fn with_depth(mut self, depth: u32) -> Self {
        self.config.depth = depth.max(1);
        self
    }

    pub fn with_model_path(path: impl AsRef<Path>) -> Self {
        let checkpoint = load_checkpoint_or_seed(path.as_ref());
        Self::from_checkpoint(checkpoint)
    }

    pub fn make_move(game_state: &GameState) -> Option<Move> {
        Self::from_env_or_default().choose_move_inner(game_state)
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

    pub fn lab_values(
        &self,
        state: &GameState,
        config: &SearchConfig,
        d: u32,
        win: i32,
        list: &[Move],
    ) -> Vec<i32> {
        let _scope = self
            .weights
            .nnue_runtime
            .as_ref()
            .map(|_| self.cache.enter());
        crate::search::policy_v1::lab::values(state, &self.weights, config, d, win, list)
    }

    #[allow(clippy::type_complexity)]
    pub fn lab_best_first(
        &self,
        state: &GameState,
        config: &SearchConfig,
        ms: u64,
        ld: u32,
        c: f32,
        tau: f32,
    ) -> (
        Option<Move>,
        Option<Move>,
        i32,
        usize,
        usize,
        Vec<(u32, i32)>,
    ) {
        let _scope = self
            .weights
            .nnue_runtime
            .as_ref()
            .map(|_| self.cache.enter());
        crate::search::policy_v1::lab::best_first(state, &self.weights, config, ms, ld, c, tau)
    }

    #[allow(clippy::type_complexity)]
    pub fn lab_judge(
        &self,
        state: &GameState,
        config: &SearchConfig,
        cands: &[Move],
        depth: u32,
    ) -> (Vec<i32>, u32, Vec<(u32, Vec<i32>)>) {
        let _scope = self
            .weights
            .nnue_runtime
            .as_ref()
            .map(|_| self.cache.enter());
        crate::search::policy_v1::lab::judge(state, &self.weights, config, cands, depth)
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
            (
                search_config(saved.clone(), &opts, |_| Some("bad".into())),
                (5, None, 3, 100),
            ),
        ] {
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
    }
}
