//! Alpha-beta player wired to eval checkpoints.

use crate::eval::{load_checkpoint_or_seed, EvalCheckpoint, EvalWeights, DEFAULT_MODEL_PATH};
use crate::game_state::{GameState, Move};
use crate::piece::Color;
use crate::player::{AgentOptions, MoveAnnotation};
use crate::search::{
    search_info_for_display, search_with_progress, QPruneMode, SearchConfig, SearchProgress,
    SearchResult,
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
    WEIGHTS.get_or_init(|| {
        let path = env::var("TAIKYOKU_AB_MODEL")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(DEFAULT_MODEL_PATH));
        load_checkpoint_or_seed(&path).weights
    })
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
        let using_default_model = opts.model.is_none() && env::var("TAIKYOKU_AB_MODEL").is_err();
        let checkpoint = if using_default_model {
            None
        } else {
            let model_path = opts
                .model
                .as_ref()
                .map(PathBuf::from)
                .or_else(|| env::var("TAIKYOKU_AB_MODEL").ok().map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from(DEFAULT_MODEL_PATH));
            Some(load_checkpoint_or_seed(&model_path))
        };
        let weights = checkpoint
            .as_ref()
            .map(|cp| cp.weights.clone())
            .unwrap_or_else(|| cached_seed_weights().clone());
        let checkpoint_defaults = checkpoint
            .as_ref()
            .map(|cp| cp.search_defaults.clone())
            .unwrap_or_default();

        let mut config = SearchConfig {
            depth: checkpoint_defaults.depth.max(1),
            max_time_ms: checkpoint_defaults.max_time_ms,
            cancel: opts.cancel.clone(),
            cpu_percent: opts.cpu_percent.unwrap_or(100).clamp(10, 100),
            collect_trace: false,
            quiescence_depth: checkpoint_defaults.quiescence_depth,
            q_prune_mode: QPruneMode::PathAware,
            sibling_mode: checkpoint_defaults.sibling_mode,
            q_loud_promo_simple_only: checkpoint_defaults.q_loud_promo_simple_only,
            hang_q_dest_multileg: checkpoint_defaults.hang_q_dest_multileg,
            hang_q_dest_pathclear: checkpoint_defaults.hang_q_dest_pathclear,
            q_open_large_mover: checkpoint_defaults.q_open_large_mover,
            q_open_any_capture: checkpoint_defaults.q_open_any_capture,
            q_recapture_only: checkpoint_defaults.q_recapture_only,
            q_own_large_only: checkpoint_defaults.q_own_large_only,
            experiment: checkpoint_defaults.experiment,
            trial: checkpoint_defaults.trial,
            ..Default::default()
        };
        if let Ok(d) = env::var("TAIKYOKU_AB_DEPTH") {
            if let Ok(v) = d.parse::<u32>() {
                config.depth = v.max(1);
            }
        }
        if let Ok(t) = env::var("TAIKYOKU_AB_TIME_MS") {
            config.max_time_ms = t.parse::<u64>().ok();
        }
        if let Ok(q) = env::var("TAIKYOKU_AB_QDEPTH") {
            if let Ok(v) = q.parse::<u32>() {
                config.quiescence_depth = v;
            }
        }
        if let Some(d) = opts.depth {
            config.depth = d.max(1);
        }
        if let Some(t) = opts.max_time_ms {
            config.max_time_ms = Some(t);
        }
        if let Some(q) = opts.quiescence_depth {
            config.quiescence_depth = q;
        }
        Self::new(weights, config)
    }

    pub fn from_checkpoint(checkpoint: EvalCheckpoint) -> Self {
        Self::from_checkpoint_with_overrides(checkpoint, &AgentOptions::default())
    }

    fn from_checkpoint_with_overrides(checkpoint: EvalCheckpoint, opts: &AgentOptions) -> Self {
        let mut config = SearchConfig {
            depth: checkpoint.search_defaults.depth.max(1),
            max_time_ms: checkpoint.search_defaults.max_time_ms,
            cancel: opts.cancel.clone(),
            cpu_percent: opts.cpu_percent.unwrap_or(100).clamp(10, 100),
            collect_trace: false,
            quiescence_depth: checkpoint.search_defaults.quiescence_depth,
            q_prune_mode: QPruneMode::PathAware,
            sibling_mode: checkpoint.search_defaults.sibling_mode,
            q_loud_promo_simple_only: checkpoint.search_defaults.q_loud_promo_simple_only,
            hang_q_dest_multileg: checkpoint.search_defaults.hang_q_dest_multileg,
            hang_q_dest_pathclear: checkpoint.search_defaults.hang_q_dest_pathclear,
            q_open_large_mover: checkpoint.search_defaults.q_open_large_mover,
            q_open_any_capture: checkpoint.search_defaults.q_open_any_capture,
            q_recapture_only: checkpoint.search_defaults.q_recapture_only,
            q_own_large_only: checkpoint.search_defaults.q_own_large_only,
            experiment: checkpoint.search_defaults.experiment,
            trial: checkpoint.search_defaults.trial,
            ..Default::default()
        };
        if let Ok(d) = env::var("TAIKYOKU_AB_DEPTH") {
            if let Ok(v) = d.parse::<u32>() {
                config.depth = v.max(1);
            }
        }
        if let Ok(t) = env::var("TAIKYOKU_AB_TIME_MS") {
            config.max_time_ms = t.parse::<u64>().ok();
        }
        if let Ok(q) = env::var("TAIKYOKU_AB_QDEPTH") {
            if let Ok(v) = q.parse::<u32>() {
                config.quiescence_depth = v;
            }
        }
        // Explicit options win (GUI / API).
        if let Some(d) = opts.depth {
            config.depth = d.max(1);
        }
        if let Some(t) = opts.max_time_ms {
            config.max_time_ms = Some(t);
        }
        if let Some(q) = opts.quiescence_depth {
            config.quiescence_depth = q;
        }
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

    /// Respect an explicit model selection. An unavailable or malformed
    /// checkpoint must not silently run a different player under its name.
    /// Unspecified models retain the environment and built-in defaults.
    pub fn try_from_options(opts: &AgentOptions) -> Result<Self, String> {
        let Some(path) = opts.model.as_ref() else {
            return Ok(Self::from_options(opts));
        };
        let checkpoint = EvalCheckpoint::load_path(path)
            .map_err(|e| format!("Cannot load model {path}: {e}"))?;
        Ok(Self::from_checkpoint_with_overrides(checkpoint, opts))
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
        self.analyze_for_display(game_state).1
    }

    pub(crate) fn analyze_for_display(
        &self,
        game_state: &GameState,
    ) -> (Option<Move>, crate::search::SearchInfo) {
        let side = match game_state.get_current_turn() {
            crate::piece::Color::Black => "Black",
            crate::piece::Color::White => "White",
        };
        let result = self.analyze(game_state);
        let info = search_info_for_display("ab", side, game_state, self.config.depth, &result);
        (result.best_move, info)
    }

    pub fn weights(&self) -> &EvalWeights {
        &self.weights
    }

    pub fn config(&self) -> &SearchConfig {
        &self.config
    }
}
