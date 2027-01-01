//! Alpha-beta search over GameState with make/unmake, compact traces for the GUI.
//!
//! Pipeline, PathAware q, and what each prune can miss: `src/README.md`.

use crate::eval::{
    evaluate_with_ply, is_big_piece, is_range_two_mover, material_piece_value,
    promotes_into_big_piece, seed_loud_capture_floor, EvalWeights,
};
use crate::fast_hash::{HashMap, HashSet};
use crate::game_state::{GameState, LegalMoveGen, Move};
use crate::move_simulation::{BoardAfterStep, BoardLike};
use crate::movement::direction::Direction;
use crate::movement::{BlockingMode, MovementCapability, MovementConfig, MovementGenerator};
use crate::path_utils;
use crate::piece::{Color, Piece};
use crate::position::Position;
mod evasion;
mod experiments;
mod jump_mate;
mod move_feed;
pub mod policy_v1;
mod policy_v3;
pub mod ready_capture;
use policy_v3::Control;
mod v8x3;
use crate::eval::{SearchDefaults, SearchExperiment, SearchTrial};
use experiments::{ExperimentState, QuietEntry};
use jump_mate::jump_mate;
use move_feed::{CaptureOrder, MoveFeed};
use serde::{Deserialize, Serialize};
pub(crate) use v8x3::promotion_type;

use std::sync::{
    atomic::{AtomicBool, Ordering as AtomicOrdering},
    Arc,
};
use std::time::{Duration, Instant};

mod candidates;
mod captures;
use candidates::Candidate;
pub use captures::move_captures_enemy;
use captures::{
    capture_exchange_kind, captured_enemy_royal_count, quiesce_move_looks_path_or_multileg,
    CaptureKind,
};
pub(crate) use captures::{capture_hits_square, capture_material_exchange};
#[cfg(test)]
use captures::{captured_enemy_royal_count_full_walk, square_on_capture_path};

/// Max root moves kept in the GUI tree (best + alternatives).
pub const MAX_TREE_ROOT_CHILDREN: usize = 12;
/// Max children kept under a non-root tree node.
pub const MAX_TREE_BRANCH: usize = 8;

/// Cap unique-q hash tracking (memory); report saturated if hit.
const Q_UNIQUE_CAP: usize = 65_536;

/// Experimental / production quiescence capture filters.
///
/// Measured after a Great General sweep, leaf q=6:
/// - **TopN**: ~4.4× fewer q-nodes, score ~5 vs baseline 7
/// - **NetGain**: little leaf effect; fewer AB nodes on opening
/// - **RecaptureOnly**: ~200× cut but score 90 vs 7 (over-prune) — not default
/// - **StaleHang**: no meaningful cut on the GG blowup
/// - **PathAware**: ~37× fewer q-nodes vs baseline on post-GG leaf (58 vs 2158),
///   score 127 vs 126; ~3× fewer than A+B alone — shipped default.
///   Tuned further with first-ply TopN=2, deep TopN=3, PathClear/MultiLeg
///   deep budget ([`QUIESCE_PATHCLEAR_DEEP_BUDGET`]), and deep SimpleTakes
///   restricted to recaptures onto the previous landing square.
///
/// Default: [`QPruneMode::PathAware`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QPruneMode {
    /// Existing: free-capture delta only (`stand_pat + enemy > α`).
    Baseline,
    /// A: delta uses net path material `enemy - own`.
    NetGainDelta,
    /// B: after MVV order, search at most [`QUIESCE_TOP_N`] captures.
    TopN,
    /// C: after the first q-ply, only recaptures onto the previous landing square.
    RecaptureOnly,
    /// D: drop captures where landing looks attacked and net < frac*mover (stale).
    StaleHang,
    /// A+B — previous default after first measurement pass.
    NetGainAndTopN,
    /// B+C (kept for harness; recapture over-pruned alone).
    TopNAndRecapture,
    /// Path-aware quietness: A+B + SimpleTake hang + deep loudness/fanout taper.
    #[default]
    PathAware,
}

/// Max captures expanded per q-node at the first quiescence ply.
pub const QUIESCE_TOP_N: usize = 8;
/// PathAware first ply: keep fanout small — GG/BG PathClears dominate here.
pub const QUIESCE_TOP_N_PATH_AWARE_ROOT: usize = 2;
/// Max captures at deeper q-plies under [`QPruneMode::PathAware`].
pub const QUIESCE_TOP_N_DEEP: usize = 3;
/// At deep q-plies, expand at most this many PathClear/MultiLeg captures.
pub const QUIESCE_PATHCLEAR_DEEP_BUDGET: usize = 1;
/// Hang / demote when net material gain is below this fraction of mover value.
pub const HANG_NET_FRAC: f32 = 0.8;
/// AB skips captures that hang a mover at or above this piece value.
pub const HIGH_VALUE_HANGER: f32 = 400.0;
/// Scores at or above this are mate / last-royal wins. Order those first and
/// stop the root loop once one is found.
const MATE_SCORE_BAND: i32 = 900_000;
/// Move-order key so last-royal captures sort above every MVV capture.
const LAST_ROYAL_ORDER: i32 = i32::MAX / 2;

/// Deeper-ply loudness floor (same formula as root worthwhile threshold).
pub fn min_quiescence_deep_enemy() -> f32 {
    seed_loud_capture_floor()
}

/// Enemy on `prev_to` is a major piece that just landed. Dest recaptures must
/// run before a stand-pat β cutoff (and stay outside TopN / live delta).
fn prev_to_is_major_enemy(
    state: &GameState,
    weights: &EvalWeights,
    prev_to: Option<Position>,
) -> bool {
    let Some(sq) = prev_to else {
        return false;
    };
    let Some(piece) = state.get_board().get_piece(sq) else {
        return false;
    };
    if piece.color == state.get_current_turn() {
        return false;
    }
    is_big_piece(piece.piece_type)
        || material_piece_value(&piece, weights) >= capture_floor(weights)
}

/// PathClear empty-beyond landings that share `(from, direction, occupied-between)`.
/// Landing on a victim is `None` (always full-search). Empty rays are `None`.
fn capturing_wipe_group_key(state: &GameState, mv: &Move) -> Option<u64> {
    if mv.is_two_step() || mv.is_free_eagle() {
        return None;
    }
    let board = state.get_board();
    let piece = board.get_piece(mv.from)?;
    if !MovementConfig::uses_capturing_range(&piece, mv.from, mv.to) {
        return None;
    }
    if board.get_piece(mv.to).is_some() {
        return None;
    }
    let file_diff = mv.to.file() as i8 - mv.from.file() as i8;
    let rank_diff = mv.to.rank() as i8 - mv.from.rank() as i8;
    if file_diff == 0 && rank_diff == 0 {
        return None;
    }
    let file_step = file_diff.signum();
    let rank_step = rank_diff.signum();
    if file_step != 0 && rank_step != 0 && file_diff.abs() != rank_diff.abs() {
        return None;
    }

    let mut occ = 0u64;
    let mut n = 0u32;
    for pos in path_utils::path_positions(mv.from, mv.to) {
        if pos == mv.to {
            continue;
        }
        if board.get_piece(pos).is_some() {
            n += 1;
            occ ^= 0x9E3779B97F4A7C15u64.wrapping_mul(1 + pos.to_index() as u64);
            occ = occ.rotate_left(7);
        }
    }
    if n == 0 {
        return None;
    }
    let dir = (file_step as u8 as u64) | ((rank_step as u8 as u64) << 3);
    Some(
        occ ^ (mv.from.to_index() as u64).wrapping_mul(0x100000001B3)
            ^ dir.wrapping_mul(0xD1B54A32D192ED03)
            ^ (n as u64).wrapping_mul(0xC2B2AE3D27D4EB4F),
    )
}

enum SiblingAction {
    Full,
    Reduce { r: u32, rel_expected: Option<i32> },
    Static { expected: i32 },
}

fn sibling_action(
    mode: u8,
    key: Option<u64>,
    reps: &HashMap<u64, (i32, i32)>,
    e_i: i32,
    landing_attacked: bool,
    child_depth: u32,
    is_first_move: bool,
) -> SiblingAction {
    if mode == 0 || is_first_move || landing_attacked || child_depth == 0 {
        return SiblingAction::Full;
    }
    let Some(k) = key else {
        return SiblingAction::Full;
    };
    let Some(&(s_rep, e_rep)) = reps.get(&k) else {
        return SiblingAction::Full;
    };
    let expected = s_rep.saturating_add(e_i.saturating_sub(e_rep));
    match mode {
        1 => SiblingAction::Reduce {
            r: 1.min(child_depth),
            rel_expected: None,
        },
        2 => SiblingAction::Reduce {
            r: 2.min(child_depth),
            rel_expected: None,
        },
        3 => SiblingAction::Reduce {
            r: 1.min(child_depth),
            rel_expected: Some(expected),
        },
        4 => SiblingAction::Static { expected },
        _ => SiblingAction::Full,
    }
}

#[derive(Debug, Clone)]
pub struct SearchConfig {
    pub depth: u32,
    pub max_time_ms: Option<u64>,
    /// Sustainable Fischer budget; permit only one additional completed depth.
    pub fischer_soft_ms: Option<u64>,
    /// Cooperative cancellation for interactive/background analysis.
    pub cancel: Option<Arc<AtomicBool>>,
    /// Approximate single-thread CPU duty cycle (10..=100).
    pub cpu_percent: u8,
    /// When true, build multipv root lines + reply trees for the GUI.
    /// Does not change which move is selected as best.
    pub collect_trace: bool,
    /// Capture-only quiescence plies at main-search leaves (0 = off).
    pub quiescence_depth: u32,
    /// Quiescence capture prune policy.
    pub q_prune_mode: QPruneMode,
    /// TT cluster width (clamped to 1..=8). `1` is the production default.
    /// Other widths can reduce table capacity: the set count rounds down to
    /// a power of two so every allocated set is reachable by the key mask.
    pub tt_clusters: u8,
    /// Loud-promo exemption applies only to SimpleTakes (not PathClear/MultiLeg).
    pub q_loud_promo_simple_only: bool,
    /// Count unique q hashes in release (capped). Off in production.
    pub track_q_unique: bool,
    /// Same-wipe PathClear sibling search: 0 off, 1 LMR R=1, 2 LMR R=2,
    /// 3 rel-window R=1, 4 static `S_rep+δ` (no probe).
    pub sibling_mode: u8,
    /// Dest MultiLeg takes of hanging range two-movers open q (default on).
    pub hang_q_dest_multileg: bool,
    /// Dest PathClear takes of hanging range two-movers open q (default on).
    pub hang_q_dest_pathclear: bool,
    /// Open q after a capture by a large mover (`is_big_piece`).
    pub q_open_large_mover: bool,
    /// Open q after any enemy capture (not only loud / hang / royal).
    pub q_open_any_capture: bool,
    /// Keep dest recaptures onto `prev_to` (plus royals / loud promos).
    pub q_recapture_only: bool,
    /// Open q for dest recapture of a large landing; keep only large-victim takes.
    pub q_own_large_only: bool,
    /// October 2026 W512-v3 tournament policy (baseline unless explicitly selected).
    pub experiment: SearchExperiment,
    /// Third-wave October 2026 experiment; None preserves old agents.
    pub trial: SearchTrial,
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchDefaults::default().into()
    }
}

impl From<SearchDefaults> for SearchConfig {
    fn from(defaults: SearchDefaults) -> Self {
        // Destructure exhaustively so a new checkpoint setting cannot be
        // silently dropped on the way into the engine.
        let SearchDefaults {
            depth,
            max_time_ms,
            quiescence_depth,
            sibling_mode,
            q_loud_promo_simple_only,
            hang_q_dest_multileg,
            hang_q_dest_pathclear,
            q_open_large_mover,
            q_open_any_capture,
            q_recapture_only,
            q_own_large_only,
            experiment,
            trial,
        } = defaults;
        Self {
            depth: depth.max(1),
            max_time_ms,
            quiescence_depth,
            sibling_mode,
            q_loud_promo_simple_only,
            hang_q_dest_multileg,
            hang_q_dest_pathclear,
            q_open_large_mover,
            q_open_any_capture,
            q_recapture_only,
            q_own_large_only,
            experiment,
            trial,
            fischer_soft_ms: None,
            cancel: None,
            cpu_percent: 100,
            collect_trace: false,
            q_prune_mode: QPruneMode::PathAware,
            tt_clusters: 1,
            track_q_unique: false,
        }
    }
}

mod display;
#[cfg(test)]
use display::display_root;
use display::{move_label, LazyMoveLabel};
pub use display::{
    search_info_for_display, search_info_from_iteration, search_info_from_result, MoveCoordinates,
    RootMoveInfo, SearchInfo, SearchTreeNode,
};

/// One iterative-deepening attempt, including all aspiration re-searches.
/// An incomplete entry is a lower bound on the cost of finishing that depth.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IterationTiming {
    pub depth: u32,
    pub elapsed_us: u64,
    pub completed: bool,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub iteration_timings: Vec<IterationTiming>,
    pub royal_extensions: u64,
    pub royal_probe: Option<crate::eval::royal_probes::ProbeResult>,
    /// Fully completed iterative-deepening depth; zero means no completed iteration.
    pub completed_depth: u32,
    /// Third-wave PR selected a verified line from this incomplete iteration.
    pub partial_root_depth: Option<u32>,
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
    pub static_eval: i32,
    pub root_lines: Vec<(Move, i32)>,
    pub tree: SearchTreeNode,
    /// Quiescence nodes visited.
    pub q_nodes: u64,
    /// Capture candidates after delta prune (summed over q-nodes).
    pub q_caps_generated: u64,
    /// Captures actually recursed into.
    pub q_caps_searched: u64,
    pub q_tt_hits: u64,
    pub q_tt_probes: u64,
    pub q_kind_path: u64,
    pub q_kind_simple: u64,
    pub q_kind_multi: u64,
    pub q_unique: u64,
    pub q_unique_saturated: bool,
    pub root_moves_scored: u64,
    pub aborted: bool,
}

struct SearchContext {
    config: SearchConfig,
    deadline: Option<Instant>,
    last_throttle: Instant,
    last_throttle_nodes: u64,
    nodes: u64,
    abort: bool,
    /// Ply counter for eval noise (does not rely on move_history during search).
    ply: usize,
    /// Entry q-ply budget for the current quiescence call (PathAware deep_ply).
    quiesce_entry_depth: u32,
    /// Wall-clock start of this `search()` call.
    search_started: Instant,
    last_progress_log: Instant,
    /// Main search depth (for progress logs).
    search_depth: u32,
    /// Root move currently being searched (1-based index / total).
    root_index: usize,
    root_total: usize,
    root_label: Option<LazyMoveLabel>,
    best_score: i32,
    /// Short phase tag for logs: "root", "search", "quiesce", "trace".
    phase: &'static str,
    tt: TranspositionTable,
    /// Dedicated TT for quiescence (depths are q-plies, not AB plies).
    q_tt: TranspositionTable,
    /// Two killer quiets per ply (cutoff memory for capture-setups).
    killers: Vec<[Option<MoveKey>; 2]>,
    // Policy v3 only. The last sibling cutoff can be a capture or a quiet.
    control: Option<Control>,
    giveaway: Option<Giveaway>,
    shitennou_mates: bool,
    /// Opt-in, benchmarks/tree_blowups_20270101. Quiescence drops promotions that are taken back at a loss.
    safe_promotions: bool,
    refute: Vec<Option<MoveKey>>,
    policy_path: policy_v1::Path,
    /// Quiet history: (from_index << 16) | to_index → score.
    history: HashMap<u32, i32>,
    experiments: ExperimentState,
    /// Disallow consecutive null moves.
    allow_null: bool,
    /// Enemy material taken by the AB move that entered this node (0 = quiet).
    /// Loud parents (≥ floor) open capture q; quiet parents may still open q for
    /// loud promos or lesser-valued SimpleTakes of hanging large pieces.
    last_ab_capture_enemy: f32,
    /// Landing of the last AB move (search skips move_history). Seeds q prev_to.
    last_ab_to: Option<Position>,
    /// Last AB move was PathClear/MultiLeg (corridor wipe).
    last_ab_wipe: bool,
    /// Last AB mover was a large piece (`is_big_piece`), capture or quiet.
    last_ab_mover_large: bool,
    /// Quiescence diagnostics (updated while in `quiesce`).
    q_nodes: u64,
    /// `q_nodes` at the start of the current root move.
    q_nodes_at_root_start: u64,
    /// Q-nodes spent on the most recently finished root move.
    q_nodes_last_root: u64,
    q_depth_left: u32,
    q_caps_at_node: usize,
    q_cap_index: usize,
    q_label: Option<LazyMoveLabel>,
    q_stand_pat: i32,
    q_caps_generated: u64,
    q_caps_searched: u64,
    /// Searched quiescence captures by kind (PathAware diagnostics).
    q_kind_simple: u64,
    q_kind_path: u64,
    q_kind_multi: u64,
    /// Root PVS diagnostics.
    root_pvs_tried: u64,
    root_fail_high: u64,
    root_near_best: u64,
    root_moves_scored: u64,
    /// Unique q position hashes (capped).
    q_unique: HashSet<u64>,
    q_unique_saturated: bool,
    q_tt_hits: u64,
    q_tt_probes: u64,
    /// Instant when the current root index last advanced (for `rms=` logs).
    root_move_started: Instant,
    sib_reduced: u64,
    sib_researched: u64,
    royal_extension_spent: bool,
    royal_extensions: u64,
}

enum SearchStart {
    Root,
    Probe,
}

impl SearchContext {
    fn root(config: &SearchConfig, ply: usize, deadline: Option<Instant>) -> Self {
        let mut config = config.clone();
        config.depth = config.depth.max(1);
        config.cpu_percent = config.cpu_percent.clamp(10, 100);
        Self::new(config, ply, deadline, SearchStart::Root)
    }

    // Probes use smaller tables, baseline policy and no S2 filtering.
    // Keep these choices explicit when changing production defaults.
    fn probe(ply: usize, qdepth: u32, mode: QPruneMode, deadline: Option<Instant>) -> Self {
        let config = SearchConfig {
            depth: 0,
            quiescence_depth: qdepth,
            q_prune_mode: mode,
            experiment: SearchExperiment::Baseline,
            q_own_large_only: false,
            ..SearchConfig::default()
        };
        Self::new(config, ply, deadline, SearchStart::Probe)
    }

    fn new(
        config: SearchConfig,
        root_ply: usize,
        deadline: Option<Instant>,
        start: SearchStart,
    ) -> Self {
        let now = Instant::now();
        let (phase, tt, q_tt) = match start {
            SearchStart::Root => (
                "root",
                tt_from_config(1 << 20, &config),
                tt_from_config(1 << 18, &config),
            ),
            SearchStart::Probe => (
                "quiesce",
                TranspositionTable::new(1024),
                TranspositionTable::new(1 << 16),
            ),
        };
        Self {
            deadline,
            last_throttle: now,
            last_throttle_nodes: 0,
            nodes: 0,
            abort: false,
            ply: root_ply,
            quiesce_entry_depth: config.quiescence_depth,
            search_started: now,
            last_progress_log: now,
            search_depth: config.depth,
            root_index: 0,
            root_total: 0,
            root_label: None,
            best_score: i32::MIN + 1,
            phase,
            tt,
            q_tt,
            killers: Vec::new(),
            control: None,
            giveaway: None,
            shitennou_mates: false,
            safe_promotions: false,
            refute: Vec::new(),
            policy_path: policy_v1::Path::default(),
            history: HashMap::default(),
            experiments: ExperimentState::new(config.experiment).with_trial(config.trial),
            allow_null: true,
            last_ab_capture_enemy: 0.0,
            last_ab_to: None,
            last_ab_wipe: false,
            last_ab_mover_large: false,
            q_nodes: 0,
            q_nodes_at_root_start: 0,
            q_nodes_last_root: 0,
            q_depth_left: 0,
            q_caps_at_node: 0,
            q_cap_index: 0,
            q_label: None,
            q_stand_pat: 0,
            q_caps_generated: 0,
            q_caps_searched: 0,
            q_kind_simple: 0,
            q_kind_path: 0,
            q_kind_multi: 0,
            root_pvs_tried: 0,
            root_fail_high: 0,
            root_near_best: 0,
            root_moves_scored: 0,
            q_unique: HashSet::default(),
            q_unique_saturated: false,
            q_tt_hits: 0,
            q_tt_probes: 0,
            root_move_started: now,
            sib_reduced: 0,
            sib_researched: 0,
            royal_extension_spent: false,
            royal_extensions: 0,
            config,
        }
    }
}

impl QPruneMode {
    fn uses_net_gain(self) -> bool {
        matches!(
            self,
            Self::NetGainDelta | Self::NetGainAndTopN | Self::PathAware
        )
    }

    fn uses_top_n(self) -> bool {
        matches!(
            self,
            Self::TopN | Self::NetGainAndTopN | Self::TopNAndRecapture | Self::PathAware
        )
    }

    fn uses_recapture_only(self) -> bool {
        matches!(self, Self::RecaptureOnly | Self::TopNAndRecapture)
    }

    fn uses_stale_hang(self) -> bool {
        matches!(self, Self::StaleHang)
    }

    fn uses_path_aware(self) -> bool {
        matches!(self, Self::PathAware)
    }
}

mod table;
use table::{TranspositionTable, TtBound, TtEntry};

type MoveKey = (u8, u8, u8, u8, bool);

/// Q scores depend on selective context, not just the board. Include the exact
/// budget: entry nodes allow tactics that deeper recapture-only nodes omit.
fn q_tt_key(
    state: &GameState,
    prev_to: Option<Position>,
    qdepth: u32,
    include_captures: bool,
    ctx: &SearchContext,
) -> u64 {
    let mut key = state.hash() ^ royal_extension_key(ctx) ^ experiments::verification_key(ctx);
    let landing = prev_to.map_or(0, |p| 1 + p.to_index() as u64);
    // Bit 0 was always set in production. Keep table indexing stable.
    let flags = 1_u64
        | (u64::from(include_captures) << 1)
        | (u64::from(ctx.last_ab_wipe) << 2)
        | (u64::from(ctx.experiments.recapture_spent) << 3);
    // SplitMix64 mixes each small context value into the board hash. Always
    // include the landing: even ordinary PathAware search uses it for eligibility.
    for value in [
        landing,
        u64::from(qdepth),
        u64::from(ctx.quiesce_entry_depth),
        flags,
    ] {
        let mut x = key.wrapping_add(value).wrapping_add(0x9e3779b97f4a7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        key = x ^ (x >> 31);
    }
    key
}

fn tt_from_config(size_pow2: usize, config: &SearchConfig) -> TranspositionTable {
    TranspositionTable::with_clusters(size_pow2, config.tt_clusters.max(1) as usize)
}

fn move_tt_key(mv: &Move) -> MoveKey {
    (
        mv.from.file(),
        mv.from.rank(),
        mv.to.file(),
        mv.to.rank(),
        mv.promoted,
    )
}

fn same_tt_move(mv: &Move, key: MoveKey) -> bool {
    move_tt_key(mv) == key
}

/// Origin, landing and promotion. Routes that share all three count as one capture.
fn endpoint_key(mv: &Move) -> u32 {
    history_key(mv) << 1 | u32::from(mv.promoted)
}

fn history_key(mv: &Move) -> u32 {
    ((mv.from.to_index() as u32) << 16) | (mv.to.to_index() as u32)
}

fn ensure_killers(ctx: &mut SearchContext, ply: usize) {
    while ctx.killers.len() <= ply {
        ctx.killers.push([None, None]);
    }
}

fn store_killer(ctx: &mut SearchContext, ply: usize, key: MoveKey) {
    ensure_killers(ctx, ply);
    if ctx.killers[ply][0] == Some(key) {
        return;
    }
    ctx.killers[ply][1] = ctx.killers[ply][0];
    ctx.killers[ply][0] = Some(key);
}

fn killer_rank(ctx: &SearchContext, ply: usize, mv: &Move) -> i32 {
    let key = move_tt_key(mv);
    if ctx.killers.get(ply).and_then(|k| k[0]) == Some(key) {
        2
    } else if ctx.killers.get(ply).and_then(|k| k[1]) == Some(key) {
        1
    } else {
        0
    }
}

fn history_score(ctx: &SearchContext, mv: &Move) -> i32 {
    ctx.history.get(&history_key(mv)).copied().unwrap_or(0)
}

fn bump_history(ctx: &mut SearchContext, mv: &Move, depth: u32) {
    if ctx.experiments.policy.history() {
        experiments::update_quiet_history(ctx, mv, experiments::history_bonus(depth));
        return;
    }
    let d = depth as i32;
    let add = d.saturating_mul(d);
    let e = ctx.history.entry(history_key(mv)).or_insert(0);
    *e = e.saturating_add(add).min(1_000_000);
}

/// Minimum enemy material for a capture to enter quiescence (capability scale).
/// Derived from range tariffs via [`seed_loud_capture_floor`].
pub fn min_quiescence_enemy_material() -> f32 {
    seed_loud_capture_floor()
}

#[inline]
fn capture_floor(weights: &EvalWeights) -> f32 {
    weights
        .q_capture_floor
        .map_or_else(seed_loud_capture_floor, |floor| f32::from(floor.get()))
}

/// V8: change only eligibility, never the price used to judge an exchange.
/// Preserve the ordinary check for royal movers even at a lowered floor.
fn check_hanging_mover(mover: &Piece, value: f32, weights: &EvalWeights) -> bool {
    use crate::eval::V8Hang;
    match weights.v8_hang {
        None => value >= HIGH_VALUE_HANGER,
        Some(_) if mover.piece_type.is_royal() => value >= HIGH_VALUE_HANGER,
        Some(V8Hang::Floor(floor)) => value >= f32::from(floor.get()),
        Some(V8Hang::RangeMajors) => {
            // The evaluation's range-capturer class includes Free King, which
            // can promote to Great General. Its already-promoted form cannot.
            let pt = mover.piece_type;
            !(mover.is_promoted && pt == crate::piece::PieceType::FreeKing)
                && (is_range_two_mover(pt) || crate::eval::is_range_capturer(pt))
        }
    }
}

/// True when net exchange is too small vs mover value to risk a hanging landing.
fn net_below_hang_frac(enemy: f32, own: f32, mover_value: f32) -> bool {
    (enemy - own) < mover_value * HANG_NET_FRAC
}

/// Dest, intermediate, capturing-range path, or Free Eagle route takes an enemy King / CP.
/// Hang-skip must not drop these: royals are cheap in material (CP=8) but end the game.
fn capture_takes_enemy_royal(state: &GameState, mv: &Move) -> bool {
    captured_enemy_royal_count(state, mv) > 0
}

/// True when this capture removes every remaining enemy royal (instant win).
fn capture_takes_last_enemy_royal(state: &GameState, mv: &Move) -> bool {
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return false;
    };
    let them = mover.color.opposite();
    let have = board.royal_count(them) as usize;
    have > 0 && captured_enemy_royal_count(state, mv) >= have
}

/// STM has exactly one King/CP and it is attacked (one legal enemy take).
fn stm_last_royal_in_check(state: &GameState) -> bool {
    color_has_last_royal_in_check(state, state.get_current_turn())
}

fn color_has_last_royal_in_check(state: &GameState, color: Color) -> bool {
    let board = state.get_board();
    let Some(sq) = board.single_royal(color) else {
        return false;
    };
    board.is_position_attacked_by_color_for_check(sq, color.opposite())
}

/// After a move: our last royal is safe, we have a spare royal, or we already won.
fn color_last_royal_resolved(state: &GameState, color: Color) -> bool {
    if state.get_winner() == Some(color) {
        return true;
    }
    let board = state.get_board();
    if board.royal_count(color) > 1 {
        return true;
    }
    board
        .single_royal(color)
        .is_some_and(|sq| !board.is_position_attacked_by_color_for_check(sq, color.opposite()))
}

fn move_resolves_last_royal_check(
    state: &mut GameState,
    mv: &Move,
    check: Option<&evasion::Check>,
) -> bool {
    if capture_takes_last_enemy_royal(state, mv) {
        return true;
    }
    if check.is_some_and(|c| !c.may_resolve(state, mv)) {
        return false;
    }
    let us = state.get_current_turn();
    state.with_rule_only_probe(|state| {
        if let Some(undo) = state.make_move_for_search(mv.clone()) {
            let ok = color_last_royal_resolved(state, us);
            state.unmake_move_for_search(undo);
            ok
        } else {
            false
        }
    })
}

/// `Some(evasions)` when the last royal is in check (`empty` = mate). `None` if not.
fn last_royal_evasions(state: &mut GameState) -> Option<Vec<Move>> {
    stm_last_royal_in_check(state).then(|| moves_resolving_last_royal_check(state))
}

fn moves_resolving_last_royal_check(state: &mut GameState) -> Vec<Move> {
    let mut moves = state.generate_legal_moves();
    let check = evasion::Check::find(state);
    moves.retain(|mv| move_resolves_last_royal_check(state, mv, check.as_ref()));
    moves
}

pub fn royal_probe_evasions(state: &mut GameState) -> Option<Vec<Move>> {
    last_royal_evasions(state)
}

/// Policy v4, #361. Test the two giveaway rules independently of NQ/NQF.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
enum Giveaway {
    Root,
    Frontier,
    Both,
}

/// Before moving: even after crediting the sweep, losing the mover costs
/// more than 20 points. Ignore already attacked pieces and royal captures.
fn risks_material(state: &GameState, weights: &EvalWeights, mv: &Move, floor: f32) -> bool {
    let Some(piece) = state.get_board().get_piece(mv.from) else {
        return false;
    };
    let price = material_piece_value(&piece, weights);
    if price < floor {
        return false;
    }
    let (enemy, own) = capture_material_exchange(state, weights, mv);
    price + own - enemy > 20.
        && !capture_takes_enemy_royal(state, mv)
        && !attacked_memo(state, mv.from, state.get_current_turn().opposite())
}

/// After moving: include newly opened lines. Preserve forcing checks.
fn exposed_landing(pos: &GameState, mv: &Move) -> bool {
    pos.get_board()
        .is_position_attacked_by_color(mv.to, pos.get_current_turn())
        && !stm_last_royal_in_check(pos)
}

/// True when a capture hangs a high-value mover and should be skipped in AB.
///
/// Not applied when STM's last royal is in check — those nodes only search
/// evasions, including a hanging recapture that is the only king-save.
///
/// Conditions: eligible mover (default ≥ [`HIGH_VALUE_HANGER`]), net below [`HANG_NET_FRAC`] of
/// mover, and landing attacked.
///
/// `SimpleTake`: cheap pre-move landing attack.
/// `PathClear` / `MultiLeg`: cheap pre-move first; only if that looks hanging,
/// confirm with post-fire simulation. Captured path pieces often "defend" the
/// landing pre-move and vanish after the clear — skipping the confirm false-prunes
/// free takes (e.g. GG path-clearing a Hook Mover then landing safely).
///
/// `postfire_pathclear_hang`: when true, PathClear/MultiLeg go straight to post-fire
/// (root). When false, use confirm-on-prune (interior).
fn capture_hangs_high_value_piece(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
    postfire_pathclear_hang: bool,
    attack_cache: &mut LandingAttackCache,
) -> bool {
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return false;
    };
    let mover_value = material_piece_value(&mover, weights);
    if !check_hanging_mover(&mover, mover_value, weights) {
        return false;
    }
    if capture_takes_enemy_royal(state, mv) {
        return false;
    }
    let (enemy, own, kind) = capture_exchange_kind(state, weights, mv);
    if enemy == 0.0 || !net_below_hang_frac(enemy, own, mover_value) {
        return false;
    }
    let opponent = state.get_current_turn().opposite();
    match kind {
        CaptureKind::SimpleTake => landing_attacked_cached(state, mv.to, opponent, attack_cache),
        CaptureKind::PathClear | CaptureKind::MultiLeg => {
            if !postfire_pathclear_hang
                && !landing_attacked_cached(state, mv.to, opponent, attack_cache)
            {
                return false;
            }
            let vb = crate::move_simulation::simulate_move(board, mv, &mover);
            vb.is_position_attacked_by_color(mv.to, opponent)
        }
    }
}

/// Quiescence candidate: worthwhile captures, or recapture onto the previous landing.
pub fn is_quiescence_capture_candidate(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
    prev_to: Option<Position>,
) -> bool {
    prev_to.is_some_and(|sq| capture_hits_square(state, mv, sq))
        || is_worthwhile_quiescence_capture(state, weights, mv)
}

/// Quiescence only expands "loud" captures (big enemy material), not nibbling
/// at low-value pieces. Pure self-captures excluded.
pub fn is_worthwhile_quiescence_capture(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
) -> bool {
    if !move_captures_enemy(state, mv) {
        return false;
    }
    if capture_takes_enemy_royal(state, mv) {
        return true;
    }
    let (enemy, _own) = capture_material_exchange(state, weights, mv);
    enemy >= capture_floor(weights)
}

/// Promotion that creates a two-mover / range-capturer (e.g. FreeKing→GreatGeneral).
pub fn is_loud_promotion_move(state: &GameState, mv: &Move) -> bool {
    loud_promo(state, mv, false)
}

fn loud_promo(state: &GameState, mv: &Move, shi: bool) -> bool {
    if !mv.promoted {
        return false;
    }
    let Some(piece) = state.get_board().get_piece(mv.from) else {
        return false;
    };
    if piece.is_promoted {
        return false;
    }
    promotion_type(piece.piece_type, shi)
}

/// Material gain from the promotion itself (promoted type − base), else 0.
pub fn loud_promotion_material_gain(state: &GameState, weights: &EvalWeights, mv: &Move) -> f32 {
    promo_gain(state, weights, mv, false)
}

fn promo_gain(state: &GameState, weights: &EvalWeights, mv: &Move, shi: bool) -> f32 {
    if !mv.promoted {
        return 0.0;
    }
    let Some(piece) = state.get_board().get_piece(mv.from) else {
        return 0.0;
    };
    let Some(to_pt) = piece.piece_type.promotes_to() else {
        return 0.0;
    };
    if !promotion_type(piece.piece_type, shi) {
        return 0.0;
    }
    weights.piece_value(to_pt) - weights.piece_value(piece.piece_type)
}

/// AB / leaf gate strength for a move: capture victim value or loud-promo gain.
fn move_loudness(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
    is_capture: bool,
    trial: SearchTrial,
) -> f32 {
    let cap = if is_capture {
        capture_material_exchange(state, weights, mv).0
    } else {
        0.0
    };
    cap.max(promo_gain(state, weights, mv, trial.shi_q()))
}

/// Legal promotions into two-movers / range capturers (quiet or capturing).
pub fn generate_loud_promotions(state: &GameState) -> Vec<Move> {
    loud_promotions(state, false)
}

fn loud_promotions(state: &GameState, shi: bool) -> Vec<Move> {
    let board = state.get_board();
    let mut promoters: Vec<&Piece> = board
        .loud_promoters(state.get_current_turn())
        .filter(|piece| piece_might_loud_promote(board, piece, shi))
        .collect();
    // Piece-list order decides between equally scored moves.
    promoters.sort_unstable_by_key(|piece| board.slot_at(piece.position));
    let mut generated = Vec::new();
    for piece in promoters {
        append_loud_promotions(state, piece, &mut generated);
    }
    generated
}

/// Whether [`loud_promotions`] would find a move.
fn has_loud_promotion(state: &GameState, shi: bool) -> bool {
    let board = state.get_board();
    let mut generated = Vec::new();
    board
        .loud_promoters(state.get_current_turn())
        .filter(|piece| piece_might_loud_promote(board, piece, shi))
        .any(|piece| {
            append_loud_promotions(state, piece, &mut generated);
            !generated.is_empty()
        })
}

fn append_loud_promotions(state: &GameState, piece: &Piece, generated: &mut Vec<Move>) {
    if MovementConfig::for_piece(piece)
        .capabilities
        .iter()
        .any(|cap| matches!(cap, MovementCapability::TwoStep { .. }))
    {
        // Intermediate squares can also enable promotion, so retain the
        // full route generator for two-step movers.
        let mut all = Vec::new();
        state.generate_legal_moves_for_pieces_mode(&[*piece], LegalMoveGen::All, &mut all);
        generated.extend(all.into_iter().filter(|mv| mv.promoted));
    } else {
        state.emit_standard_promotions_for_piece(piece, generated);
    }
}

/// True if this piece can legally promote into a big type this turn. Exact for
/// pieces that step or slide, conservative for the rest.
pub(crate) fn piece_might_loud_promote(
    board: &crate::board::Board,
    piece: &Piece,
    shi: bool,
) -> bool {
    if piece.is_promoted || !promotion_type(piece.piece_type, shi) {
        return false;
    }
    // Ranks still to go before the promotion zone. From inside it any move will do.
    let (missing, forward) = match piece.color {
        Color::Black => (
            25u8.saturating_sub(piece.position.rank()),
            [Direction::N, Direction::NE, Direction::NW],
        ),
        Color::White => (
            piece.position.rank().saturating_sub(10),
            [Direction::S, Direction::SE, Direction::SW],
        ),
    };
    let directions = if missing == 0 {
        &Direction::ALL[..]
    } else {
        &forward
    };
    if let Some(lands) = board.line_mover_lands(piece, directions, missing.max(1)) {
        return lands;
    }
    missing == 0
        || MovementConfig::for_piece(piece)
            .capabilities
            .iter()
            .any(|capability| might_advance(board, piece, capability, missing))
}

/// False only if this capability cannot land `ranks` or more ranks ahead.
fn might_advance(
    board: &crate::board::Board,
    piece: &Piece,
    capability: &MovementCapability,
    ranks: u8,
) -> bool {
    // Hook-style movers are long-ranged but usually shut in behind their army.
    if let MovementCapability::TwoStep { first, second } = capability {
        if let (
            MovementCapability::Range {
                directions: first,
                blocking: BlockingMode::NoJump,
                ..
            },
            MovementCapability::Range {
                directions: second,
                blocking: BlockingMode::NoJump,
                ..
            },
        ) = (first.as_ref(), second.as_ref())
        {
            let [first, second] = [*first, *second]
                .map(|set| MovementGenerator::adjust_directions_for_color(set, piece.color));
            return board.turning_slide_advances(piece, first, second, ranks);
        }
    }
    ranks <= max_forward_ranks(capability)
}

/// Upper bound on the ranks one use of a capability can advance.
fn max_forward_ranks(capability: &MovementCapability) -> u8 {
    const UNLIMITED: u8 = 36;
    // Capabilities are written from Black's side, so north is forward.
    let forward = Direction::N.to_bit() | Direction::NE.to_bit() | Direction::NW.to_bit();
    match capability {
        MovementCapability::Range { directions, .. } if directions & forward == 0 => 0,
        MovementCapability::Simple { directions, .. } if directions & forward == 0 => 0,
        MovementCapability::Simple { max_distance, .. } => *max_distance,
        MovementCapability::Jumping { offsets } => offsets
            .iter()
            .map(|(_, ranks)| ranks.unsigned_abs())
            .max()
            .unwrap_or(0),
        MovementCapability::TwoStep { first, second } => {
            (max_forward_ranks(first) + max_forward_ranks(second)).min(UNLIMITED)
        }
        MovementCapability::Range { .. }
        | MovementCapability::FreeEagleMultiMove { .. }
        | MovementCapability::ConditionalDiagonalJump { .. } => UNLIMITED,
    }
}

/// MVV-LVA capture score without hang checks (for quiescence ordering).
fn mvv_lva_score(state: &GameState, weights: &EvalWeights, mv: &Move) -> i32 {
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return i32::MIN / 4;
    };
    let mover_value = material_piece_value(&mover, weights);
    let (enemy, own) = capture_material_exchange(state, weights, mv);
    if enemy == 0.0 {
        return i32::MIN / 4;
    }
    ((enemy - own) * 1000.0 - mover_value).round() as i32
}

/// Move-ordering score (heuristic only — not search correctness).
///
/// Captures: `gain = enemy - own`. SimpleTake uses a cheap pre-move landing
/// attack cache. PathClear / MultiLeg use confirm-on-prune (cheap pre-move, then
/// post-fire if that looks hanging). When `postfire_pathclear_hang` is set, those
/// kinds go straight to post-fire (root). LVA: `gain*1000 - mover`.
fn move_order_score(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
    attack_cache: &mut LandingAttackCache,
    postfire_pathclear_hang: bool,
) -> i32 {
    let order = capture_order(state, weights, mv);
    if order.safe == order.exposed {
        return order.safe;
    }
    let exposed = if postfire_pathclear_hang && quiesce_move_looks_path_or_multileg(state, mv) {
        lands_exposed_after(state, mv)
    } else {
        capture_lands_exposed(state, mv, attack_cache)
    };
    if exposed {
        order.exposed
    } else {
        order.safe
    }
}

/// Order a capture by what it takes, before asking whether it can be retaken.
fn capture_order(state: &GameState, weights: &EvalWeights, mv: &Move) -> CaptureOrder {
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return CaptureOrder::settled(i32::MIN / 4);
    };
    // An ordinary move to an empty square cannot capture unless it sweeps a ray.
    if !mv.is_two_step()
        && !mv.is_free_eagle()
        && board.is_empty(mv.to)
        && crate::attack_utils::capturing_range_directions(&mover) == 0
    {
        return CaptureOrder::settled(i32::MIN / 4);
    }
    let captured_royals = captured_enemy_royal_count(state, mv);
    let enemy_royals = board.royal_count(mover.color.opposite()) as usize;
    if enemy_royals > 0 && captured_royals >= enemy_royals {
        return CaptureOrder::settled(LAST_ROYAL_ORDER);
    }
    let mover_value = material_piece_value(&mover, weights);
    let (enemy, own, _) = capture_exchange_kind(state, weights, mv);
    if enemy == 0.0 {
        return CaptureOrder::settled(i32::MIN / 4);
    }
    let gain = enemy - own;
    let score = |gain: f32| (gain * 1000.0 - mover_value).round() as i32;
    let safe = score(gain);
    if captured_royals == 0 && net_below_hang_frac(enemy, own, mover_value) {
        CaptureOrder {
            safe,
            exposed: score(gain - mover_value),
        }
    } else {
        CaptureOrder::settled(safe)
    }
}

/// Whether the opponent attacks the landing of a capture. The square is tested
/// before the move, and again after it if the move may remove a defender.
fn capture_lands_exposed(
    state: &GameState,
    mv: &Move,
    attack_cache: &mut LandingAttackCache,
) -> bool {
    let opponent = state.get_current_turn().opposite();
    landing_attacked_cached(state, mv.to, opponent, attack_cache)
        && (!quiesce_move_looks_path_or_multileg(state, mv) || lands_exposed_after(state, mv))
}

fn lands_exposed_after(state: &GameState, mv: &Move) -> bool {
    let board = state.get_board();
    board.get_piece(mv.from).is_some_and(|mover| {
        crate::move_simulation::simulate_move(board, mv, &mover)
            .is_position_attacked_by_color(mv.to, state.get_current_turn().opposite())
    })
}

/// Per-node landing-attack memo (36×36). Avoids a HashMap alloc on every order.
struct LandingAttackCache {
    /// 0 = unknown, 1 = safe, 2 = attacked.
    state: [u8; 1296],
}

impl LandingAttackCache {
    fn new() -> Self {
        Self { state: [0; 1296] }
    }
}

const GATE_MEMO_BITS: u32 = 15;

thread_local! {
    /// Leaf-gate answers keyed by Zobrist key and gate kind. Entries carry the
    /// search generation, so a new search (possibly with other weights or
    /// options) never reads an older answer.
    static GATE_MEMO: std::cell::RefCell<(u32, Vec<(u64, u32)>)> =
        std::cell::RefCell::new((0, vec![(0, 0); 1 << GATE_MEMO_BITS]));
}

fn gate_memo_new_search() {
    GATE_MEMO.with(|m| {
        let mut m = m.borrow_mut();
        // One bit of each stored value is reserved for the answer.
        m.0 = (m.0 + 1) & 0x7fff_ffff;
        if m.0 == 0 {
            m.1.fill((0, 0));
            m.0 = 1;
        }
    });
}

/// Kind of the memoized answer of [`jump_mate`]. The leaf gates use one to three.
const JUMP_MATE_GATE: u64 = 4;

fn gate_memo_slot(state: &GameState, kind: u64) -> (u64, usize) {
    let key = state.hash() ^ kind.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    (key, (key >> (64 - GATE_MEMO_BITS)) as usize)
}

fn gate_memo_get(state: &GameState, kind: u64) -> Option<bool> {
    let (key, slot) = gate_memo_slot(state, kind);
    GATE_MEMO.with(|m| {
        let m = m.borrow();
        let (k, v) = m.1[slot];
        (k == key && v >> 1 == m.0).then_some(v & 1 == 1)
    })
}

fn gate_memo_set(state: &GameState, kind: u64, answer: bool) -> bool {
    let (key, slot) = gate_memo_slot(state, kind);
    GATE_MEMO.with(|m| {
        let mut m = m.borrow_mut();
        let generation = m.0;
        m.1[slot] = (key, (generation << 1) | answer as u32);
    });
    answer
}

/// Memoize a position-only boolean leaf gate for the current search.
fn gate_memo(state: &GameState, kind: u64, f: impl FnOnce() -> bool) -> bool {
    gate_memo_get(state, kind).unwrap_or_else(|| gate_memo_set(state, kind, f()))
}

const ATTACK_MEMO_BITS: u32 = 16;

thread_local! {
    /// Direct-mapped memo of board attack queries, keyed by the position's
    /// Zobrist key, square and attacking colour. The answer depends only on the
    /// position, so entries stay valid across searches (the same collision
    /// caveat as the transposition table applies). The low key
    /// bit holds the answer. Zero denotes an empty slot.
    static ATTACK_MEMO: std::cell::RefCell<Vec<u64>> =
        std::cell::RefCell::new(vec![0; 1 << ATTACK_MEMO_BITS]);
}

/// `board.is_position_attacked_by_color(sq, color)`, memoized per position.
fn attacked_memo(state: &GameState, sq: Position, color: Color) -> bool {
    let key = state.hash()
        ^ (sq.to_index() as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (color as u64 + 1).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    let slot = (key >> (64 - ATTACK_MEMO_BITS)) as usize;
    let hit = ATTACK_MEMO.with(|m| {
        let entry = m.borrow()[slot];
        (entry != 0 && entry | 1 == key | 1).then_some(entry & 1 == 1)
    });
    if let Some(answer) = hit {
        return answer;
    }
    let answer = state.get_board().is_position_attacked_by_color(sq, color);
    ATTACK_MEMO.with(|m| m.borrow_mut()[slot] = (key & !1) | u64::from(answer));
    answer
}

fn landing_attacked_cached(
    state: &GameState,
    to: Position,
    opponent: Color,
    cache: &mut LandingAttackCache,
) -> bool {
    let idx = to.to_index();
    match cache.state[idx] {
        1 => return false,
        2 => return true,
        _ => {}
    }
    let hit = attacked_memo(state, to, opponent);
    cache.state[idx] = if hit { 2 } else { 1 };
    hit
}

/// Dest-hang q gates. Production default is both on (A+B).
#[derive(Debug, Clone, Copy)]
struct QHangOpts {
    dest_multileg: bool,
    dest_pathclear: bool,
}

impl QHangOpts {
    #[cfg(test)]
    const OFF: Self = Self {
        dest_multileg: false,
        dest_pathclear: false,
    };
    const AB: Self = Self {
        dest_multileg: true,
        dest_pathclear: true,
    };

    fn from_ctx(ctx: &SearchContext) -> Self {
        Self {
            dest_multileg: ctx.config.hang_q_dest_multileg,
            dest_pathclear: ctx.config.hang_q_dest_pathclear,
        }
    }

    fn any(self) -> bool {
        self.dest_multileg || self.dest_pathclear
    }
}

impl Default for QHangOpts {
    fn default() -> Self {
        Self::AB
    }
}

/// Dest-capture of a hanging large enemy, optionally including MultiLeg / PathClear.
///
/// SimpleTakes of ordinary heavies still need a cheaper attacker (equal GG
/// trades must not open q). A dest take of a range two-mover counts for any
/// attacker — hook-takes-hook is the same hanging piece whether the mover
/// is a Peacock or the other Hook.
fn dest_hang_kind(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
    opts: QHangOpts,
) -> Option<CaptureKind> {
    if mv.to == mv.from {
        return None;
    }
    let board = state.get_board();
    let mover = board.get_piece(mv.from)?;
    let victim = board.get_piece(mv.to)?;
    if victim.color == mover.color || !is_large_hang_victim(&victim, weights) {
        return None;
    }
    if !is_range_two_mover(victim.piece_type)
        && material_piece_value(&mover, weights) >= material_piece_value(&victim, weights)
    {
        return None;
    }
    let (_, _, kind) = capture_exchange_kind(state, weights, mv);
    match kind {
        CaptureKind::SimpleTake => Some(CaptureKind::SimpleTake),
        CaptureKind::MultiLeg => {
            if opts.dest_multileg && is_range_two_mover(victim.piece_type) {
                Some(CaptureKind::MultiLeg)
            } else {
                None
            }
        }
        CaptureKind::PathClear => {
            if opts.dest_pathclear && is_range_two_mover(victim.piece_type) {
                Some(CaptureKind::PathClear)
            } else {
                None
            }
        }
    }
}

fn generate_hang_dest_takes(
    state: &GameState,
    weights: &EvalWeights,
    opts: QHangOpts,
) -> Vec<Move> {
    if !opts.any() {
        return Vec::new();
    }
    let them = state.get_current_turn().opposite();
    let mut out = Vec::new();
    let mut seen: HashSet<u32> = HashSet::default();
    for enemy in state.get_board().iter_pieces_by_color(them) {
        if !is_range_two_mover(enemy.piece_type) || !is_large_hang_victim(&enemy, weights) {
            continue;
        }
        for mv in generate_captures_hitting_square(state, enemy.position) {
            if mv.to != enemy.position {
                continue;
            }
            if dest_hang_kind(state, weights, &mv, opts)
                .is_none_or(|k| matches!(k, CaptureKind::SimpleTake))
            {
                continue;
            }
            let key = endpoint_key(&mv);
            if seen.insert(key) {
                out.push(mv);
            }
        }
    }
    out
}

/// Dest (or two-step / path) captures of an enemy King or Crown Prince.
///
/// Royals are cheap in material (King 100, CP 8) so they fail the loud floor and
/// `is_big_piece`. A two-step Hook take of the king is still **one move / one q
/// ply** — both legs apply in `make_move_for_search`.
fn generate_royal_captures(state: &GameState) -> Vec<Move> {
    let us = state.get_current_turn();
    let them = state.get_current_turn().opposite();
    let board = state.get_board();
    let mut out = Vec::new();
    let mut seen: HashSet<u32> = HashSet::default();
    for enemy in board.iter_pieces_by_color(them) {
        if !enemy.piece_type.is_royal() {
            continue;
        }
        if !attacked_memo(state, enemy.position, us) {
            continue;
        }
        for mv in generate_captures_hitting_square(state, enemy.position) {
            if !capture_takes_enemy_royal(state, &mv) {
                continue;
            }
            let key = endpoint_key(&mv);
            if seen.insert(key) {
                out.push(mv);
            }
        }
    }
    out
}

fn stm_has_royal_capture(state: &GameState) -> bool {
    let us = state.get_current_turn();
    let them = state.get_current_turn().opposite();
    let board = state.get_board();
    for &square in board.royal_squares(them) {
        if !attacked_memo(state, square, us) {
            continue;
        }
        for mv in generate_captures_hitting_square(state, square) {
            if capture_takes_enemy_royal(state, &mv) {
                return true;
            }
        }
    }
    false
}

fn mover_is_large(state: &GameState, mv: &Move) -> bool {
    state
        .get_board()
        .get_piece(mv.from)
        .is_some_and(|p| is_big_piece(p.piece_type))
}

/// Dest recapture of the previous landing when that piece is a large enemy.
fn stm_has_dest_take_of_prev_large(state: &GameState, prev_to: Option<Position>) -> bool {
    let Some(sq) = prev_to else {
        return false;
    };
    let them = state.get_current_turn().opposite();
    let Some(piece) = state.get_board().get_piece(sq) else {
        return false;
    };
    if piece.color != them || !is_big_piece(piece.piece_type) {
        return false;
    }
    generate_captures_hitting_square(state, sq)
        .iter()
        .any(|mv| mv.to == sq)
}

fn dest_victim_is_big(state: &GameState, mv: &Move) -> bool {
    let them = state.get_current_turn().opposite();
    state
        .get_board()
        .get_piece(mv.to)
        .is_some_and(|p| p.color == them && is_big_piece(p.piece_type))
}

/// Captures worth expanding in quiescence, plus promotions into big pieces.
///
/// Contract: q finishes the contested square (loud SimpleTakes + recaptures),
/// and also expands FreeKing→GG-style promotions that swing material massively.
/// Capturing-range corridor wipes / multi-leg snipes belong to main search unless
/// they are a destination recapture onto `prev_to`, a dest-hang of a range
/// two-mover, or they capture a royal (King/CP; two-step dest is one q ply).
///
/// - Deep PathAware (`victim_square_only`): only captures hitting `prev_to`, plus
///   loud promotions.
/// - Entry with `prev_to`: dest hits on `prev_to` plus loud SimpleTakes (no full-board
///   CapturesOnly), plus loud promotions.
/// - Entry without `prev_to`: full CapturesOnly fallback + loud promotions.
/// - `captures`: when false, loud promotions **and** royal takes (leaf after quiet AB).
#[cfg(test)]
fn generate_quiescence_captures(
    state: &GameState,
    weights: &EvalWeights,
    prev_to: Option<Position>,
    victim_square_only: bool,
    captures: bool,
    loud_promo_simple_only: bool,
) -> Vec<Move> {
    generate_quiescence_captures_with_hang(
        state,
        weights,
        prev_to,
        victim_square_only,
        captures,
        loud_promo_simple_only,
        QHangOpts::default(),
        false,
    )
}

#[allow(clippy::too_many_arguments)] // search recursion state; bundling it is a hot-path refactor
fn generate_quiescence_captures_with_hang(
    state: &GameState,
    weights: &EvalWeights,
    prev_to: Option<Position>,
    victim_square_only: bool,
    captures: bool,
    loud_promo_simple_only: bool,
    hang: QHangOpts,
    shi: bool,
) -> Vec<Move> {
    let mut raw = if !captures {
        Vec::new()
    } else if victim_square_only {
        if let Some(victim) = prev_to {
            generate_captures_hitting_square(state, victim)
        } else {
            state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly)
        }
    } else if let Some(victim) = prev_to {
        generate_entry_quiescence_captures(state, weights, victim)
    } else {
        state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly)
    };
    let mut seen = None;
    append_unique_quiescence_moves(&mut raw, loud_promotions(state, shi), &mut seen);
    // Entry only: dest-hang MultiLeg/PathClear even when prev_to is not the victim.
    if captures && !victim_square_only && hang.any() {
        append_unique_quiescence_moves(
            &mut raw,
            generate_hang_dest_takes(state, weights, hang),
            &mut seen,
        );
    }
    // Royal takes (King/CP), including two-step dest, even when prev_to is a
    // different square (slot0240: quiet Peacock, Hook mates on 18,35).
    append_unique_quiescence_moves(&mut raw, generate_royal_captures(state), &mut seen);
    if !captures {
        return raw;
    }
    raw.into_iter()
        .filter(|mv| {
            if capture_takes_enemy_royal(state, mv) {
                return true;
            }
            if dest_hang_kind(state, weights, mv, hang)
                .is_some_and(|k| !matches!(k, CaptureKind::SimpleTake))
            {
                return true;
            }
            if loud_promo(state, mv, shi)
                && !(loud_promo_simple_only && quiesce_move_looks_path_or_multileg(state, mv))
            {
                return true;
            }
            if !is_quiescence_capture_candidate(state, weights, mv, prev_to) {
                return false;
            }
            // Same policy as PathAware keep: PathClear/MultiLeg only as dest recapture.
            if quiesce_move_looks_path_or_multileg(state, mv) && prev_to != Some(mv.to) {
                return false;
            }
            true
        })
        .collect()
}

fn append_unique_quiescence_moves(
    raw: &mut Vec<Move>,
    extra: Vec<Move>,
    seen: &mut Option<HashSet<u32>>,
) {
    if extra.is_empty() {
        return;
    }
    let seen = seen.get_or_insert_with(|| raw.iter().map(endpoint_key).collect());
    for mv in extra {
        let key = endpoint_key(&mv);
        if seen.insert(key) {
            raw.push(mv);
        }
    }
}

/// Q-entry without full-board CapturesOnly: dest hits on `prev_to` + loud SimpleTakes.
fn generate_entry_quiescence_captures(
    state: &GameState,
    weights: &EvalWeights,
    prev_to: Position,
) -> Vec<Move> {
    let mut out = generate_captures_hitting_square(state, prev_to);
    let mut seen: HashSet<u32> = out.iter().map(endpoint_key).collect();
    for mv in generate_loud_simple_takes(state, weights) {
        let key = endpoint_key(&mv);
        if seen.insert(key) {
            out.push(mv);
        }
    }
    out
}

/// Loud SimpleTakes: dest-capture each enemy piece valued ≥ the loud floor.
fn generate_loud_simple_takes(state: &GameState, weights: &EvalWeights) -> Vec<Move> {
    let floor = capture_floor(weights);
    let us = state.get_current_turn();
    let them = state.get_current_turn().opposite();
    let board = state.get_board();
    let mut out = Vec::new();
    let mut seen: HashSet<u32> = HashSet::default();
    for enemy in board.iter_pieces_by_color(them) {
        if material_piece_value(&enemy, weights) < floor {
            continue;
        }
        if !attacked_memo(state, enemy.position, us) {
            continue;
        }
        for mv in generate_captures_hitting_square(state, enemy.position) {
            if mv.to != enemy.position {
                continue;
            }
            if quiesce_move_looks_path_or_multileg(state, &mv) {
                continue;
            }
            let key = endpoint_key(&mv);
            if seen.insert(key) {
                out.push(mv);
            }
        }
    }
    out
}

/// Large enemy piece eligible for hanging-take quiescence (big type or ≥ loud floor).
fn is_large_hang_victim(piece: &crate::piece::Piece, weights: &EvalWeights) -> bool {
    large_hang_victim_at(capture_floor(weights), piece, weights)
}

/// [`is_large_hang_victim`] for loops that look up the capture floor once.
#[inline]
fn large_hang_victim_at(floor: f32, piece: &Piece, weights: &EvalWeights) -> bool {
    material_piece_value(piece, weights) >= floor || is_big_piece(piece.piece_type)
}

/// True when `mv` is a SimpleTake of a large enemy by a strictly cheaper mover.
#[cfg(test)]
pub(crate) fn is_large_hang_simple_take(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
) -> bool {
    if quiesce_move_looks_path_or_multileg(state, mv) {
        return false;
    }
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return false;
    };
    let Some(victim) = board.get_piece(mv.to) else {
        return false;
    };
    if victim.color == mover.color || !is_large_hang_victim(&victim, weights) {
        return false;
    }
    material_piece_value(&mover, weights) < material_piece_value(&victim, weights)
}

/// STM can SimpleTake a large hanging enemy with a lesser-valued piece.
///
/// Used to open quiescence after quiet AB parents (classical engines resolve
/// free hanging heavies in q; we previously stand-pat and missed them).
#[cfg(test)]
pub(crate) fn stm_has_large_hang_simple_take(state: &GameState, weights: &EvalWeights) -> bool {
    stm_has_large_hang_take(state, weights, QHangOpts::OFF)
}

fn stm_has_large_hang_take(state: &GameState, weights: &EvalWeights, opts: QHangOpts) -> bool {
    let us = state.get_current_turn();
    let board = state.get_board();
    let hangs = |victim: &Piece| {
        attacked_memo(state, victim.position, us)
            && generate_captures_hitting_square(state, victim.position)
                .iter()
                .any(|mv| {
                    mv.to == victim.position && dest_hang_kind(state, weights, mv, opts).is_some()
                })
    };
    let floor = capture_floor(weights);
    let mut scan = board
        .pieces_by_color(us.opposite())
        .iter()
        .filter(|enemy| large_hang_victim_at(floor, enemy, weights));
    match board.large_victims(us.opposite()) {
        Some(mut victims) => {
            debug_assert_eq!(
                board.large_victims(us.opposite()).unwrap().count(),
                scan.count(),
                "tracked victims follow the weights and the board"
            );
            victims.any(hangs)
        }
        None => scan.any(hangs),
    }
}

/// Piece kinds that [`large_hang_victim_at`] accepts, for the board to track.
pub(crate) fn large_victim_kinds(weights: &EvalWeights) -> crate::board::VictimKinds {
    let floor = capture_floor(weights);
    let corner = Position::new(0, 0).expect("corner is on the board");
    let mut kinds = vec![[false; 2]; crate::eval::ALL_PIECE_TYPES.len()];
    for &kind in crate::eval::ALL_PIECE_TYPES {
        for promoted in [false, true] {
            let mut piece = Piece::new(kind, Color::Black, corner);
            piece.is_promoted = promoted;
            kinds[kind as usize][usize::from(promoted)] =
                large_hang_victim_at(floor, &piece, weights);
        }
    }
    kinds.into()
}

fn capability_is_directed_ok(cap: &MovementCapability) -> bool {
    matches!(
        cap,
        MovementCapability::Simple { .. }
            | MovementCapability::Range { .. }
            | MovementCapability::Jumping { .. }
    )
}

/// TwoStep pieces whose legs are Simple/Range/Jumping can emit victim-directed captures.
fn can_directed_two_step_victim_hits(capabilities: &[MovementCapability]) -> bool {
    let mut has_two_step = false;
    for cap in capabilities {
        match cap {
            MovementCapability::FreeEagleMultiMove { .. }
            | MovementCapability::ConditionalDiagonalJump { .. } => return false,
            MovementCapability::TwoStep { first, second } => {
                has_two_step = true;
                if !capability_is_directed_ok(first) || !capability_is_directed_ok(second) {
                    return false;
                }
            }
            _ => {}
        }
    }
    has_two_step
}

/// For two ordinary slides, a perpendicular capture has at most two corners.
fn directed_slide_corners(
    piece: &Piece,
    victim: Position,
    first: &MovementCapability,
    second: &MovementCapability,
) -> Option<[Option<Position>; 2]> {
    use crate::attack_utils::{adjust_directions_for_color, get_direction_toward};
    use crate::movement::direction::{DIRECTION_SET_DIAGONAL, DIRECTION_SET_ORTHOGONAL};
    use crate::movement::BlockingMode;
    use crate::tengu_attack::{
        find_potential_intermediates, find_potential_intermediates_orthogonal,
    };

    let (
        MovementCapability::Range {
            directions: first,
            blocking: BlockingMode::NoJump,
            ..
        },
        MovementCapability::Range {
            directions: second,
            blocking: BlockingMode::NoJump,
            ..
        },
    ) = (first, second)
    else {
        return None;
    };
    let axes = first | second;
    let corners = if axes & !DIRECTION_SET_DIAGONAL == 0 {
        find_potential_intermediates(piece.position, victim)
    } else if axes & !DIRECTION_SET_ORTHOGONAL == 0 {
        find_potential_intermediates_orthogonal(piece.position, victim)
    } else {
        return None;
    };
    let first_dirs = adjust_directions_for_color(*first, piece.color);
    let second_dirs = adjust_directions_for_color(*second, piece.color);
    let mut ordered = corners.map(|corner| {
        let via = corner?;
        let direction = get_direction_toward(piece.position, via)?.to_bit();
        let turn = get_direction_toward(via, victim)?.to_bit();
        (direction & first_dirs != 0 && turn & second_dirs != 0).then_some((direction, via))
    });
    // Each corner has a distinct first-ray direction. Preserve the generator's
    // ascending direction-bit order, including White's oriented capabilities.
    if let [Some((a, _)), Some((b, _))] = ordered {
        if a > b {
            ordered.swap(0, 1);
        }
    }
    Some(ordered.map(|corner| corner.map(|(_, via)| via)))
}

fn emit_directed_two_step_captures_hitting(
    state: &GameState,
    piece: &crate::piece::Piece,
    victim: Position,
    capabilities: &[MovementCapability],
    out: &mut Vec<Move>,
) {
    let board = state.get_board();
    let victim_is_enemy = board
        .get_piece(victim)
        .is_some_and(|p| p.color != piece.color);
    for cap in capabilities {
        match cap {
            MovementCapability::TwoStep { first, second } => {
                for landing in MovementGenerator::capture_landings_hitting_target(
                    piece,
                    board,
                    std::slice::from_ref(first.as_ref()),
                    victim,
                ) {
                    state.emit_standard_moves_to(piece, landing, out);
                }
                if let Some(corners) = directed_slide_corners(piece, victim, first, second) {
                    if victim_is_enemy {
                        for via in corners.into_iter().flatten() {
                            // The empty corner is the only square shared by the legs.
                            // Moving off the origin cannot open or block the second ray.
                            if board.is_empty(via)
                                && path_utils::is_path_clear_for_boardlike(
                                    board,
                                    piece.position,
                                    via,
                                )
                                && path_utils::is_path_clear_for_boardlike(board, via, victim)
                            {
                                state.emit_two_step_moves_to(piece, via, victim, out);
                            }
                        }
                    }
                    continue;
                }
                let first_targets =
                    MovementGenerator::capability_landings(piece, board, first.as_ref());
                for intermediate in first_targets {
                    if cap.is_range_two_step() && !board.is_empty(intermediate) {
                        continue;
                    }
                    let mut temp = *piece;
                    temp.position = intermediate;
                    let after_first = BoardAfterStep::new(board, *piece, intermediate);
                    if victim_is_enemy && intermediate == victim {
                        for target in MovementGenerator::generate_targets_filtered(
                            &temp,
                            &after_first,
                            std::slice::from_ref(second.as_ref()),
                            false,
                        ) {
                            if cap.allows_two_step_continuation(
                                board,
                                piece.position,
                                intermediate,
                                target,
                            ) {
                                state.emit_two_step_moves_to(piece, intermediate, target, out);
                            }
                        }
                    } else {
                        for landing in MovementGenerator::capture_landings_hitting_target(
                            &temp,
                            &after_first,
                            std::slice::from_ref(second.as_ref()),
                            victim,
                        ) {
                            if cap.allows_two_step_continuation(
                                board,
                                piece.position,
                                intermediate,
                                landing,
                            ) {
                                state.emit_two_step_moves_to(piece, intermediate, landing, out);
                            }
                        }
                    }
                }
            }
            _ => {
                for landing in MovementGenerator::capture_landings_hitting_target(
                    piece,
                    board,
                    std::slice::from_ref(cap),
                    victim,
                ) {
                    state.emit_standard_moves_to(piece, landing, out);
                }
            }
        }
    }
}

fn append_full_gen_hits(state: &GameState, piece: Piece, victim: Position, out: &mut Vec<Move>) {
    let start = out.len();
    state.generate_legal_moves_for_pieces_mode(&[piece], LegalMoveGen::CapturesOnly, out);
    let mut w = start;
    for r in start..out.len() {
        if capture_hits_square(state, &out[r], victim) {
            out.swap(w, r);
            w += 1;
        }
    }
    out.truncate(w);
}

const CAPTURE_MEMO_BITS: u32 = 12;
const CAPTURE_MEMO_MAX_MOVES: usize = 128;

struct CaptureMemoEntry {
    key: u64,
    moves: Vec<Move>,
}

thread_local! {
    static CAPTURE_MEMO: std::cell::RefCell<Vec<Option<CaptureMemoEntry>>> =
        std::cell::RefCell::new((0..1 << CAPTURE_MEMO_BITS).map(|_| None).collect());
}

/// Captures that take an enemy on `victim` (dest, path-clear, multi-leg, FE).
///
/// Standard pieces use directed landing emit; TwoStep uses directed first/second
/// legs when both are Simple/Range/Jumping. FreeEagle / conditional-jump fall
/// back to per-piece CapturesOnly + filter (parity-gated via [`crate::parity`]).
pub(crate) fn generate_captures_hitting_square(state: &GameState, victim: Position) -> Vec<Move> {
    // Draw progress is immaterial to generated captures. The canonical piece
    // hash already includes promotion origins that affect movement.
    let key =
        state.repetition_key() ^ (victim.to_index() as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let slot = (key >> (64 - CAPTURE_MEMO_BITS)) as usize;
    if let Some(mut moves) = CAPTURE_MEMO.with(|memo| {
        memo.borrow()[slot]
            .as_ref()
            .filter(|e| e.key == key)
            .map(|e| e.moves.clone())
    }) {
        // Make/unmake restores the board but may permute its piece list. The
        // uncached generator groups moves by that list, with deterministic
        // within-piece route order; stable sorting restores exactly that order.
        moves.sort_by_key(|mv| state.get_board().slot_at(mv.from));
        return moves;
    }
    let moves = generate_captures_hitting_square_uncached(state, victim);
    if moves.len() <= CAPTURE_MEMO_MAX_MOVES {
        CAPTURE_MEMO.with(|memo| {
            memo.borrow_mut()[slot] = Some(CaptureMemoEntry {
                key,
                moves: moves.clone(),
            });
        });
    }
    moves
}

fn generate_captures_hitting_square_uncached(state: &GameState, victim: Position) -> Vec<Move> {
    #[cfg(feature = "search-profile")]
    let _prof = crate::profile_timers::gen_scope();
    let us = state.get_current_turn();
    let board = state.get_board();
    let mut out = Vec::new();
    // Line movers in this list are already known to reach the victim.
    let mut attackers: Vec<(usize, bool)> = Vec::new();
    let slot = |piece: &Piece| board.slot_at(piece.position).expect("listed piece");
    if board.has_piece_of_color(victim, us.opposite()) {
        attackers.extend(board.line_attackers(victim, us).map(|p| (slot(&p), true)));
    }
    attackers.extend(
        board
            .probed_candidates(victim, us)
            .map(|p| (slot(p), false)),
    );
    // Piece-list order decides ties in the stable sorts that follow.
    attackers.sort_unstable();
    let army = board.pieces_by_color(us);
    for (slot, reaches) in attackers {
        if reaches {
            state.emit_standard_moves_to(&army[slot], victim, &mut out);
        } else {
            append_piece_captures_hitting(state, army[slot], victim, &mut out);
        }
    }
    out
}

fn append_piece_captures_hitting(
    state: &GameState,
    piece: Piece,
    victim: Position,
    out: &mut Vec<Move>,
) {
    if !crate::attack_utils::should_check_piece_for_target_position(&piece, victim, false) {
        return;
    }
    if piece.piece_type == crate::piece::PieceType::FreeEagle {
        append_full_gen_hits(state, piece, victim, out);
        return;
    }
    let capabilities = &MovementConfig::for_piece(&piece).capabilities;
    if MovementGenerator::needs_full_gen_for_victim_hits(capabilities) {
        if can_directed_two_step_victim_hits(capabilities) {
            #[cfg(feature = "search-profile")]
            let _ts = crate::profile_timers::two_step_scope();
            emit_directed_two_step_captures_hitting(state, &piece, victim, capabilities, out);
        } else {
            append_full_gen_hits(state, piece, victim, out);
        }
        return;
    }
    #[cfg(feature = "search-profile")]
    let _std = crate::profile_timers::standard_gen_scope();
    for landing in MovementGenerator::capture_landings_hitting_target(
        &piece,
        state.get_board(),
        capabilities,
        victim,
    ) {
        state.emit_standard_moves_to(&piece, landing, out);
    }
}

/// Stop before an iteration that is unlikely to finish before the hard deadline.
fn soft_stop_before_next_iteration(last_duration: Duration, remaining: Duration) -> bool {
    last_duration.saturating_mul(2) > remaining
}

/// Pick a move with alpha-beta (no GUI trace by default).
///
/// Uses iterative deepening from depth 1..=`config.depth`. Timed searches may stop
/// before starting another iteration after depth 2. On timeout mid-iteration,
/// returns the last **completed** iteration's result.
pub fn search(state: &GameState, weights: &EvalWeights, config: &SearchConfig) -> SearchResult {
    search_with_progress(state, weights, config, &mut |_, _, _, _, _| {})
}

/// Called after each completed depth with (depth, score, best move, nodes, scored root moves).
pub type SearchProgress<'a> = &'a mut dyn FnMut(u32, i32, &Move, u64, &[(Move, i32)]);

/// Report each completed iteration before starting deeper work.
pub fn search_with_progress(
    state: &GameState,
    weights: &EvalWeights,
    config: &SearchConfig,
    progress: SearchProgress<'_>,
) -> SearchResult {
    // Search eval skips deterministic noise (hashes every piece when enabled).
    let mut weights_buf;
    let weights = if weights.noise_scale != 0.0 {
        weights_buf = weights.clone();
        weights_buf.noise_scale = 0.0;
        &weights_buf
    } else {
        weights
    };
    gate_memo_new_search();

    let clock_started = Instant::now();
    let deadline = config.max_time_ms.map(|ms| {
        let limit = if let Some(soft_ms) = config.fischer_soft_ms {
            crate::training::clock::MoveBudget {
                hard_ms: ms,
                soft_ms,
            }
            .search_hard_ms()
        } else {
            ms
        };
        clock_started + Duration::from_millis(limit)
    });
    let root_ply = state.get_move_history().len();
    // Bind one root accumulator and reuse it for both the reported static
    // score and the search. Evaluating the immutable input first would build
    // and discard these same sums, then rebuild them on the search clone.
    let mut nnue_root = weights.nnue_runtime.as_ref().map(|_| {
        let mut pos = state.clone();
        pos.ensure_eval_inc(weights);
        pos
    });
    let static_eval = evaluate_with_ply(nnue_root.as_ref().unwrap_or(state), weights, root_ply);
    let mut ctx = SearchContext::root(config, root_ply, deadline);
    ctx.control = weights
        .policy_v1
        .as_ref()
        .and_then(policy_v1::Policy::control);
    ctx.giveaway = weights
        .policy_v1
        .as_ref()
        .and_then(policy_v1::Policy::giveaway);
    ctx.shitennou_mates = weights
        .policy_v1
        .as_ref()
        .is_some_and(policy_v1::Policy::shitennou_mates);
    ctx.safe_promotions = weights
        .policy_v1
        .as_ref()
        .is_some_and(policy_v1::Policy::safe_promotions);
    let max_depth = ctx.search_depth;

    let mut pos = nnue_root.take().unwrap_or_else(|| state.clone());
    pos.ensure_eval_inc(weights);
    pos.prepare_search(large_victim_kinds(weights));
    let mut in_lr_check = stm_last_royal_in_check(&pos);
    let mut moves = if in_lr_check {
        let moves = moves_resolving_last_royal_check(&mut pos);
        // Empty evasions is mate for interior nodes, but the game is not over
        // until the royal is actually taken. Returning `best_move: None` here
        // makes the worker abort (`Player ab returned no move with N legal`).
        if moves.is_empty() {
            in_lr_check = false;
            pos.generate_legal_moves()
        } else {
            moves
        }
    } else {
        pos.generate_legal_moves()
    };
    if moves.is_empty() {
        let score = if in_lr_check {
            -weights.mate_score
        } else {
            static_eval
        };
        let tree = SearchTreeNode {
            label: "root".into(),
            score: Some(score),
            static_eval: Some(static_eval),
            best: true,
            cutoff: false,
            children: vec![],
        };
        return SearchResult {
            royal_extensions: 0,
            royal_probe: None,
            iteration_timings: Vec::new(),
            completed_depth: 0,
            partial_root_depth: None,
            best_move: None,
            score,
            nodes: 0,
            static_eval,
            root_lines: vec![],
            tree,
            q_nodes: 0,
            q_caps_generated: 0,
            q_caps_searched: 0,
            q_tt_hits: 0,
            q_tt_probes: 0,
            q_kind_path: 0,
            q_kind_simple: 0,
            q_kind_multi: 0,
            q_unique: 0,
            q_unique_saturated: false,
            root_moves_scored: 0,
            aborted: false,
        };
    }

    order_moves_with_heuristics(state, weights, &mut moves, &ctx, root_ply, false, true);
    // One private probe per search, never per node/root candidate. Keep the normal
    // move generator as the authority and match the entire route, not just endpoints.
    let royal_probe = if weights.last_royal_mode == crate::eval::LastRoyalMode::MateProbe {
        let remaining = deadline
            .map(|d| d.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::from_millis(2));
        Some(crate::eval::royal_probes::mate_probe(
            state,
            remaining.min(Duration::from_millis(2)),
            64,
        ))
    } else {
        None
    };
    let proven_check = royal_probe.as_ref().and_then(|p| p.winning_check.as_ref());
    if let Some(index) = proven_check.and_then(|m| moves.iter().position(|x| x == m)) {
        let mv = moves.remove(index);
        moves.insert(0, mv);
    }
    ctx.root_total = moves.len();

    let mut completed_best = moves[0].clone();
    let mut completed_score = i32::MIN + 1;
    let mut completed_lines: Vec<(Move, i32)> = Vec::new();
    let mut completed_depth = 0u32;
    let mut actual_completed_depth = 0u32;
    let mut partial_root_depth = None;
    let mut iteration_timings = Vec::new();
    let mut last_iteration_duration: Option<Duration> = None;
    let mut previous_iteration_duration: Option<Duration> = None;
    let mut iteration_budget = crate::training::clock::IterationBudget::default();

    let retries = if !in_lr_check && ctx.experiments.trial.root_retry() {
        v8x3::root_retries(state, weights, &moves, proven_check, &mut ctx)
    } else {
        Vec::new()
    };
    // The root is unchanged across retries and completed depths.
    let quiet_threats = std::cell::OnceCell::new();
    let root_policy = weights.policy_v1.as_ref().filter(|_| !in_lr_check);
    if weights.policy_v1.is_some() {
        ctx.policy_path.start(state);
    }
    let mut policy_defenses = Vec::new();
    let mut policy_cuts = policy_v1::RootCuts::default();
    let mut unlisted = Vec::new();
    // Previous completed score of the same parity. Depth two compares
    // against stand pat, depth one has no room for a recapture.
    let mut horizons = [static_eval, MATE_SCORE_BAND - 1];
    'depths: for d in 1..=max_depth {
        if ctx.timed_out() {
            break;
        }
        if let (Some(soft_ms), Some(hard_ms), Some(last)) = (
            config.fischer_soft_ms,
            config.max_time_ms,
            last_iteration_duration,
        ) {
            let budget = crate::training::clock::MoveBudget { soft_ms, hard_ms };
            let start_next = if ctx.experiments.trial == SearchTrial::GrowthAware {
                // Third-wave GA: observed complete-iteration growth, bounded
                // to 3..16. Sustainable/hard bank caps and one extension remain.
                let growth = previous_iteration_duration.map_or(3.0, |previous| {
                    (last.as_secs_f64() / previous.as_secs_f64().max(0.000_001)).clamp(3.0, 16.0)
                });
                iteration_budget.start_next_with_estimate(
                    last.mul_f64(growth),
                    clock_started.elapsed(),
                    budget,
                )
            } else {
                iteration_budget.start_next(last, clock_started.elapsed(), budget)
            };
            if !start_next {
                break;
            }
        } else if actual_completed_depth >= 2 {
            if let (Some(deadline), Some(last_duration)) = (deadline, last_iteration_duration) {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if soft_stop_before_next_iteration(last_duration, remaining) {
                    break;
                }
            }
        }
        let iteration_started = Instant::now();
        experiments::age_continuation(&mut ctx);
        ctx.search_depth = d;
        ctx.phase = "root";
        // Score once on first reaching the policy horizon. Aspiration retries
        // and deeper iterations keep the shortlist and the incumbent.
        if let Some(policy) = root_policy.filter(|p| p.start_depth() == d && p.selects()) {
            if policy.recheck_losses() {
                unlisted.clone_from(&moves);
            }
            policy_cuts = policy.select(
                &pos,
                weights,
                &ctx,
                &mut moves,
                policy_v1::Pins::Root {
                    best: &completed_best,
                    proven: proven_check,
                },
            );
        }
        policy_cuts.narrow(d, &mut moves, &completed_best);
        let parity = (d % 2) as usize;
        let mut guard_root = matches!(ctx.giveaway, Some(Giveaway::Root | Giveaway::Both))
            && !in_lr_check
            && moves.len() > 1;
        let active_policy = root_policy.filter(|p| p.active(d, &ctx));
        if let Some(policy) = active_policy.filter(|p| !p.selects()) {
            // Reordering at the end of an iteration changes these indices.
            policy_defenses = policy.defenses(&pos, weights, &moves);
        }
        ctx.best_score = completed_score;
        ctx.root_total = moves.len();

        let mut width = if d > 1 && completed_score.abs() < MATE_SCORE_BAND {
            500i32
        } else {
            i32::MAX
        };
        let mut rechecking = false;
        loop {
            let (low, high) = aspiration_window(completed_score, width);
            let mut iter_best = moves[0].clone();
            let mut iter_score = i32::MIN + 1;
            let mut alpha = low;
            let beta = high;
            let mut iter_lines: Vec<(Move, i32)> = Vec::with_capacity(moves.len());
            let mut finished_iteration = true;
            let mut sib_reps: HashMap<u64, (i32, i32)> = HashMap::default();
            let mut rejected = false;
            let mut root_searched = 0usize;
            let mut exact_root_lines = Vec::new();
            // Do not let endpoint aliases select a different two-leg route as the incumbent.
            if ctx.experiments.trial.partial_root() && actual_completed_depth > 0 {
                if let Some(index) = moves.iter().position(|mv| mv == &completed_best) {
                    let incumbent = moves.remove(index);
                    moves.insert(0, incumbent);
                }
            }

            for (i, mv) in moves.iter().enumerate() {
                if ctx.timed_out() {
                    finished_iteration = false;
                    break;
                }
                ctx.root_index = i + 1;
                ctx.root_label = Some(LazyMoveLabel::new(state, mv));
                ctx.phase = "root";
                ctx.q_nodes_at_root_start = ctx.q_nodes;
                ctx.root_move_started = Instant::now();
                ctx.maybe_log_progress();

                let is_capture = move_captures_enemy(state, mv);
                let is_loud_promo = loud_promo(state, mv, ctx.experiments.trial.shi_lmr());
                let mut sacrifice = false;
                if is_capture
                    && !in_lr_check
                    && proven_check != Some(mv)
                    && !(active_policy.is_some_and(|p| p.selects()) && *mv == completed_best)
                {
                    let mut hang_cache = LandingAttackCache::new();
                    if capture_hangs_high_value_piece(state, weights, mv, true, &mut hang_cache) {
                        if !ctx.experiments.policy.sacrifice() && !retries.contains(mv) {
                            continue;
                        }
                        sacrifice = true;
                    }
                }
                let child_depth = d - 1;
                // Root LMR: late quiets at ID depth >= 2 (pre–PR17 rule).
                // Never reduce promotions into two-movers / range capturers.
                let lmr_index = if ctx.experiments.trial == SearchTrial::SearchedLmr {
                    root_searched
                } else {
                    i
                };
                let can_reduce =
                    d >= 2 && lmr_index >= 3 && !is_capture && !is_loud_promo && child_depth >= 1;
                let mut quiet_red = if can_reduce {
                    (if lmr_index >= 12 { 2 } else { 1 }).min(child_depth)
                } else {
                    0
                };
                // Mode zero never consumes sibling metadata or stores representatives.
                let wipe_key = if ctx.config.sibling_mode != 0 {
                    capturing_wipe_group_key(state, mv)
                } else {
                    None
                };

                if quiet_red > 0 && experiments::protect_history(&ctx, mv) {
                    quiet_red -= 1;
                }
                if let Some(policy) = active_policy {
                    quiet_red = policy.reduce(
                        quiet_red,
                        root_searched,
                        policy_defenses.get(i).copied().unwrap_or(false),
                    );
                }
                let protection =
                    experiments::reduction_targets(&quiet_threats, state, weights, &ctx, quiet_red);
                let previous_move = ctx.experiments.previous_move;
                let incoming_move = experiments::incoming_move(state, mv, &ctx);
                let quiet_entry = (!is_capture).then(|| QuietEntry::new(mv));
                let Some(undo) = pos.make_move_for_search_with_weights(mv.clone(), weights) else {
                    continue;
                };
                root_searched += 1;
                if weights.policy_v1.is_some() {
                    ctx.policy_path.push(mv, state.get_current_turn());
                }
                ctx.experiments.quiet_entry = quiet_entry;
                ctx.experiments.previous_move = incoming_move;
                if protection.is_some_and(|targets| targets.protects(&pos, mv)) {
                    quiet_red -= 1;
                }
                ctx.last_ab_capture_enemy =
                    move_loudness(state, weights, mv, is_capture, ctx.experiments.trial);
                ctx.last_ab_to = Some(mv.to);
                ctx.last_ab_wipe = quiesce_move_looks_path_or_multileg(state, mv);
                ctx.last_ab_mover_large = mover_is_large(state, mv);
                ctx.nodes += 1;
                ctx.ply = root_ply + 1;
                ctx.phase = "search";
                ctx.q_label = None;
                ctx.q_caps_at_node = 0;
                ctx.q_cap_index = 0;

                let (e_i, landing_hit) = if ctx.config.sibling_mode != 0 {
                    (
                        -evaluate_with_ply(&pos, weights, ctx.ply),
                        pos.get_board()
                            .is_position_attacked_by_color(mv.to, pos.get_current_turn()),
                    )
                } else {
                    (0, false)
                };
                let sib = sibling_action(
                    ctx.config.sibling_mode,
                    wipe_key,
                    &sib_reps,
                    e_i,
                    landing_hit,
                    child_depth,
                    i == 0,
                );
                let (sib_r, rel_expected, static_score) = match sib {
                    SiblingAction::Full => (0, None, None),
                    SiblingAction::Reduce { r, rel_expected } => (r, rel_expected, None),
                    SiblingAction::Static { expected } => (0, None, Some(expected)),
                };
                let reduction = quiet_red
                    .max(sib_r)
                    .max(u32::from(sacrifice).min(child_depth));
                if sib_r > 0 || static_score.is_some() {
                    ctx.sib_reduced += 1;
                }

                let bar = (guard_root
                    && proven_check != Some(mv)
                    && exposed_landing(&pos, mv)
                    && risks_material(state, weights, mv, 0.))
                .then_some(horizons[parity]);

                // Root PVS: first move full window (PV); later moves null-window then
                // full-window research on fail-high (research keeps full q depth).
                let candidate_start_alpha = alpha;
                let mut root_verified = i == 0 && reduction == 0 && static_score.is_none();
                let mut score = if let Some(expected) = static_score {
                    expected
                } else if i == 0 {
                    if reduction > 0 {
                        let reduced = child_depth - reduction;
                        -alphabeta(&mut pos, weights, reduced, -beta, -alpha, true, &mut ctx)
                    } else {
                        -alphabeta(
                            &mut pos,
                            weights,
                            child_depth,
                            -beta,
                            -alpha,
                            true,
                            &mut ctx,
                        )
                    }
                } else {
                    ctx.root_pvs_tried += 1;
                    let probe_a = rel_expected.map(|exp| alpha.max(exp)).unwrap_or(alpha);
                    let probe_a = bar.map_or(probe_a, |limit| probe_a.max(limit));
                    let nw_beta = probe_a.saturating_add(1);
                    let mut s = if reduction > 0 {
                        let reduced = child_depth - reduction;
                        -alphabeta(
                            &mut pos, weights, reduced, -nw_beta, -probe_a, false, &mut ctx,
                        )
                    } else {
                        -alphabeta(
                            &mut pos,
                            weights,
                            child_depth,
                            -nw_beta,
                            -probe_a,
                            false,
                            &mut ctx,
                        )
                    };
                    if !ctx.abort && s > probe_a {
                        root_verified = true;
                        ctx.root_fail_high += 1;
                        if sib_r > 0 {
                            ctx.sib_researched += 1;
                        }
                        s = -alphabeta(
                            &mut pos,
                            weights,
                            child_depth,
                            -beta,
                            -alpha,
                            true,
                            &mut ctx,
                        );
                    } else if let Some(exp) = rel_expected {
                        if s <= probe_a && s >= exp.saturating_sub(50) {
                            s = exp;
                        }
                    }
                    s
                };
                if static_score.is_none() && i == 0 && reduction > 0 && !ctx.abort && score > alpha
                {
                    root_verified = true;
                    if sib_r > 0 {
                        ctx.sib_researched += 1;
                    }
                    score = -alphabeta(
                        &mut pos,
                        weights,
                        child_depth,
                        -beta,
                        -alpha,
                        true,
                        &mut ctx,
                    );
                }

                pos.unmake_move_for_search(undo);
                if weights.policy_v1.is_some() {
                    ctx.policy_path.pop();
                }
                ctx.experiments.previous_move = previous_move;
                ctx.ply = root_ply;
                ctx.q_nodes_last_root = ctx.q_nodes.saturating_sub(ctx.q_nodes_at_root_start);

                if ctx.abort {
                    finished_iteration = false;
                    break;
                }
                // A failed scout at the higher threshold is only a bound.
                // Never copy it to the incumbent, history or a sibling.
                if bar.is_some_and(|limit| score <= limit && score < MATE_SCORE_BAND) {
                    rejected = true;
                    continue;
                }
                if let Some(k) = wipe_key {
                    sib_reps.entry(k).or_insert((score, e_i));
                }
                if ctx.experiments.trial.partial_root()
                    && root_verified
                    && score > candidate_start_alpha
                    && score < beta
                {
                    exact_root_lines.push((mv.clone(), score));
                }
                iter_lines.push((mv.clone(), score));
                ctx.root_moves_scored += 1;

                let improved = score > iter_score;
                if improved {
                    iter_score = score;
                    iter_best = mv.clone();
                    ctx.best_score = iter_score;
                    if !is_capture {
                        store_killer(&mut ctx, root_ply, move_tt_key(mv));
                        if !ctx.experiments.policy.history() {
                            bump_history(&mut ctx, mv, d);
                        }
                    }
                }
                if iter_score > i32::MIN + 1 && (score - iter_score).abs() < 20 {
                    ctx.root_near_best += 1;
                }
                if score > alpha {
                    alpha = score;
                }
                if score >= beta || score >= MATE_SCORE_BAND {
                    experiments::record_cutoff(state, &mut ctx, mv, d, &iter_lines);
                    break;
                }
            }

            if !finished_iteration {
                iteration_timings.push(IterationTiming {
                    depth: d,
                    elapsed_us: iteration_started.elapsed().as_micros() as u64,
                    completed: false,
                });
                if ctx.experiments.trial.partial_root() && actual_completed_depth > 0 {
                    if let Some((mv, score)) =
                        partial_root_improvement(&completed_best, &exact_root_lines)
                    {
                        completed_best = mv;
                        completed_score = score;
                        partial_root_depth = Some(d);
                        exact_root_lines.sort_by_key(|line| std::cmp::Reverse(line.1));
                        completed_lines = exact_root_lines;
                        // completed_depth remains the last fully completed iteration.
                    }
                }
                if completed_depth == 0 && !iter_lines.is_empty() {
                    // Hard timeout: keep last completed iteration (partial d=1 only if nothing completed yet).
                    iter_lines.sort_by_key(|l| std::cmp::Reverse(l.1));
                    completed_lines = iter_lines;
                    completed_best = iter_best;
                    completed_score = iter_score;
                    completed_depth = d;
                } else if rechecking && iter_score > -MATE_SCORE_BAND {
                    // Out of time, but one move already survives where every listed one lost.
                    completed_best = iter_best;
                    completed_score = iter_score;
                }
                break 'depths;
            }
            // If only rejected lines might avoid mate, try this depth again
            // without the filter. Never record an artificial loss or sentinel.
            if rejected && iter_score <= -MATE_SCORE_BAND {
                guard_root = false;
                width = i32::MAX;
                continue;
            }
            if width != i32::MAX && (iter_score <= low || iter_score >= high) {
                width = if iter_score.abs() >= MATE_SCORE_BAND {
                    i32::MAX
                } else {
                    width.saturating_mul(2)
                };
                continue;
            }
            // Every listed move loses by force. Repeat the depth once with every legal move.
            if iter_score <= -MATE_SCORE_BAND && !unlisted.is_empty() {
                unlisted.retain(|m| !moves.contains(m));
                moves.append(&mut unlisted);
                policy_cuts = policy_v1::RootCuts::default();
                width = i32::MAX;
                rechecking = true;
                continue;
            }

            iter_lines.sort_by_key(|l| std::cmp::Reverse(l.1));
            completed_lines = iter_lines;
            completed_best = iter_best;
            completed_score = iter_score;
            completed_depth = d;
            actual_completed_depth = d;
            horizons[parity] = iter_score;
            let duration = iteration_started.elapsed();
            previous_iteration_duration = last_iteration_duration;
            last_iteration_duration = Some(duration);
            iteration_timings.push(IterationTiming {
                depth: d,
                elapsed_us: duration.as_micros() as u64,
                completed: true,
            });
            progress(
                d,
                completed_score,
                &completed_best,
                ctx.nodes,
                &completed_lines,
            );
            ctx.best_score = completed_score;

            if d < max_depth {
                reorder_root_moves(&mut moves, &completed_best, &completed_lines);
            }
            break;
        }
    }

    let best_move = completed_best;
    let best_score = completed_score;
    let root_lines = completed_lines;
    let depth_for_trace = completed_depth.max(1);

    // One-shot diagnosis summary for midgame dumps.
    {
        let fh_pct = ctx
            .root_fail_high
            .saturating_mul(100)
            .checked_div(ctx.root_pvs_tried)
            .unwrap_or(0);
        let near_pct = ctx
            .root_near_best
            .saturating_mul(100)
            .checked_div(ctx.root_moves_scored)
            .unwrap_or(0);
        let mut scores: Vec<i32> = root_lines.iter().map(|(_, s)| *s).collect();
        scores.sort_unstable();
        let spread = if scores.is_empty() {
            0
        } else {
            scores[scores.len() - 1] - scores[scores.len() / 2]
        };
        let quniq = ctx.q_unique.len();
        let qhit_pct = ctx
            .q_tt_hits
            .saturating_mul(100)
            .checked_div(ctx.q_tt_probes)
            .unwrap_or(0);
        eprintln!(
            "ab diag: root={} scored={} fh={}% near20={}% spread(max-med)={} qnodes={} quniq={}{} qTThit={}%/{}/{} sib={}/{} abort={}",
            ctx.root_total,
            ctx.root_moves_scored,
            fh_pct,
            near_pct,
            spread,
            ctx.q_nodes,
            quniq,
            if ctx.q_unique_saturated { "+" } else { "" },
            qhit_pct,
            ctx.q_tt_hits,
            ctx.q_tt_probes,
            ctx.sib_reduced,
            ctx.sib_researched,
            ctx.abort
        );
    }

    let tree = if config.collect_trace {
        build_trace_tree(
            state,
            weights,
            depth_for_trace,
            root_ply,
            &root_lines,
            &best_move,
            best_score,
            static_eval,
            &mut ctx,
        )
    } else {
        SearchTreeNode {
            label: "root".into(),
            score: Some(best_score),
            static_eval: Some(static_eval),
            best: true,
            cutoff: false,
            children: vec![],
        }
    };

    SearchResult {
        royal_extensions: ctx.royal_extensions,
        royal_probe,
        iteration_timings,
        completed_depth: actual_completed_depth,
        partial_root_depth,
        best_move: Some(best_move),
        score: best_score,
        nodes: ctx.nodes,
        static_eval,
        root_lines,
        tree,
        q_nodes: ctx.q_nodes,
        q_caps_generated: ctx.q_caps_generated,
        q_caps_searched: ctx.q_caps_searched,
        q_tt_hits: ctx.q_tt_hits,
        q_tt_probes: ctx.q_tt_probes,
        q_kind_path: ctx.q_kind_path,
        q_kind_simple: ctx.q_kind_simple,
        q_kind_multi: ctx.q_kind_multi,
        q_unique: ctx.q_unique.len() as u64,
        q_unique_saturated: ctx.q_unique_saturated,
        root_moves_scored: ctx.root_moves_scored,
        aborted: ctx.abort,
    }
}

/// Leaf-only quiescence probe (open window) for prune measurement harnesses.
pub fn probe_quiescence(
    state: &GameState,
    weights: &EvalWeights,
    qdepth: u32,
    mode: QPruneMode,
    max_time_ms: Option<u64>,
) -> SearchResult {
    let root_ply = state.get_move_history().len();
    // Bind one root accumulator and reuse it for both the reported static
    // score and the search. Evaluating the immutable input first would build
    // and discard these same sums, then rebuild them on the search clone.
    let mut nnue_root = weights.nnue_runtime.as_ref().map(|_| {
        let mut pos = state.clone();
        pos.ensure_eval_inc(weights);
        pos
    });
    let static_eval = evaluate_with_ply(nnue_root.as_ref().unwrap_or(state), weights, root_ply);
    let deadline = max_time_ms.map(|ms| Instant::now() + Duration::from_millis(ms));
    let mut ctx = SearchContext::probe(root_ply, qdepth, mode, deadline);
    let mut pos = nnue_root.take().unwrap_or_else(|| state.clone());
    pos.ensure_eval_inc(weights);
    let score = if qdepth == 0 {
        static_eval
    } else {
        pos.prepare_search_repetition();
        ctx.quiesce_entry_depth = qdepth;
        quiesce(
            &mut pos,
            weights,
            qdepth,
            i32::MIN + 1,
            i32::MAX - 1,
            None,
            true,
            &mut ctx,
        )
    };
    SearchResult {
        royal_extensions: ctx.royal_extensions,
        royal_probe: None,
        iteration_timings: Vec::new(),
        completed_depth: 0,
        partial_root_depth: None,
        best_move: None,
        score,
        nodes: ctx.nodes,
        static_eval,
        root_lines: vec![],
        tree: SearchTreeNode {
            label: "qprobe".into(),
            score: Some(score),
            static_eval: Some(static_eval),
            best: true,
            cutoff: false,
            children: vec![],
        },
        q_nodes: ctx.q_nodes,
        q_caps_generated: ctx.q_caps_generated,
        q_caps_searched: ctx.q_caps_searched,
        q_tt_hits: ctx.q_tt_hits,
        q_tt_probes: ctx.q_tt_probes,
        q_kind_path: ctx.q_kind_path,
        q_kind_simple: ctx.q_kind_simple,
        q_kind_multi: ctx.q_kind_multi,
        q_unique: ctx.q_unique.len() as u64,
        q_unique_saturated: ctx.q_unique_saturated,
        root_moves_scored: 0,
        aborted: ctx.abort,
    }
}

/// Test harness: PathAware q with an explicit window and contested square.
#[cfg(test)]
fn probe_quiesce_window(
    state: &GameState,
    weights: &EvalWeights,
    qdepth: u32,
    alpha: i32,
    beta: i32,
    prev_to: Option<Position>,
) -> (i32, u64) {
    with_quiesce_test_context(state, weights, qdepth, prev_to, |pos, ctx| {
        let score = quiesce(pos, weights, qdepth, alpha, beta, prev_to, true, ctx);
        (score, ctx.q_nodes)
    })
}

#[cfg(test)]
fn with_quiesce_test_context<R>(
    state: &GameState,
    weights: &EvalWeights,
    qdepth: u32,
    prev_to: Option<Position>,
    run: impl FnOnce(&mut GameState, &mut SearchContext) -> R,
) -> R {
    let root_ply = state.get_move_history().len();
    let mut ctx = SearchContext::probe(root_ply, qdepth, QPruneMode::PathAware, None);
    ctx.last_ab_capture_enemy = capture_floor(weights);
    ctx.last_ab_to = prev_to;
    let mut pos = state.clone();
    pos.ensure_eval_inc(weights);
    run(&mut pos, &mut ctx)
}

/// Test harness: quiet-parent leaf path (`last_ab_capture_enemy = 0`).
#[cfg(test)]
fn probe_quiet_parent_leaf_or_quiesce(
    state: &GameState,
    weights: &EvalWeights,
    qdepth: u32,
) -> (i32, u64) {
    probe_quiet_parent_leaf_or_quiesce_hang(state, weights, qdepth, QHangOpts::default())
}

#[cfg(test)]
fn probe_quiet_parent_leaf_or_quiesce_hang(
    state: &GameState,
    weights: &EvalWeights,
    qdepth: u32,
    hang: QHangOpts,
) -> (i32, u64) {
    let (score, q_nodes, _) = probe_quiet_parent_leaf_stats(state, weights, qdepth, hang);
    (score, q_nodes)
}

#[cfg(test)]
fn probe_quiet_parent_leaf_stats(
    state: &GameState,
    weights: &EvalWeights,
    qdepth: u32,
    hang: QHangOpts,
) -> (i32, u64, u64) {
    let root_ply = state.get_move_history().len();
    let mut ctx = SearchContext::probe(root_ply, qdepth, QPruneMode::PathAware, None);
    ctx.phase = "leaf";
    ctx.config.hang_q_dest_multileg = hang.dest_multileg;
    ctx.config.hang_q_dest_pathclear = hang.dest_pathclear;
    let mut pos = state.clone();
    pos.ensure_eval_inc(weights);
    let score = leaf_or_quiesce(
        &mut pos,
        weights,
        i32::MIN + 1,
        i32::MAX - 1,
        true,
        &mut ctx,
    );
    assert!(
        !ctx.royal_extension_spent,
        "extension budget must be restored after leaf search"
    );
    (score, ctx.q_nodes, ctx.royal_extensions)
}

/// Third-wave PR compares only completed exact lines from the same depth/attempt.
/// Caller must have searched the previous iteration's full-route incumbent first.
fn partial_root_improvement(incumbent: &Move, exact_lines: &[(Move, i32)]) -> Option<(Move, i32)> {
    let old_score = exact_lines.iter().find(|(mv, _)| mv == incumbent)?.1;
    exact_lines
        .iter()
        .filter(|(_, score)| *score > old_score)
        .max_by_key(|(_, score)| *score)
        .cloned()
}

fn same_root_move(a: &Move, b: &Move) -> bool {
    // Identical endpoints can hide different intermediate captures or FE paths.
    a == b
}

/// After an ID iteration: previous best first, then by that iteration's scores, else unchanged.
fn reorder_root_moves(moves: &mut [Move], best: &Move, scored: &[(Move, i32)]) {
    // A route may be scored more than once. Preserve the first match in
    // the supplied lines, including distinct intermediate and Free Eagle paths.
    let mut scores = HashMap::with_capacity_and_hasher(scored.len(), Default::default());
    for (mv, score) in scored {
        scores.entry(mv).or_insert(*score);
    }
    moves.sort_by_cached_key(|mv| {
        let score = scores.get(mv).copied().unwrap_or(i32::MIN);
        std::cmp::Reverse((same_root_move(mv, best), score))
    });
}

/// After the main search, build a capped GUI tree without changing the chosen move.
#[allow(clippy::too_many_arguments)] // search recursion state; bundling it is a hot-path refactor
fn build_trace_tree(
    state: &GameState,
    weights: &EvalWeights,
    depth: u32,
    root_ply: usize,
    root_lines: &[(Move, i32)],
    best_move: &Move,
    best_score: i32,
    static_eval: i32,
    ctx: &mut SearchContext,
) -> SearchTreeNode {
    let mut children: Vec<SearchTreeNode> = root_lines
        .iter()
        .take(MAX_TREE_ROOT_CHILDREN)
        .map(|(mv, score)| {
            let is_best = same_root_move(mv, best_move);
            SearchTreeNode {
                label: move_label(state, mv),
                score: Some(*score),
                static_eval: None,
                best: is_best,
                cutoff: false,
                children: vec![],
            }
        })
        .collect();

    // Expand replies only under the best root move (one extra depth-1 search with recording).
    if depth > 1 {
        if let Some(best_node) = children.iter_mut().find(|c| c.best) {
            let mut child = state.clone();
            if let Some(undo) = child.make_move_for_search_with_weights(best_move.clone(), weights)
            {
                ctx.last_ab_capture_enemy = move_loudness(
                    state,
                    weights,
                    best_move,
                    move_captures_enemy(state, best_move),
                    ctx.experiments.trial,
                );
                ctx.last_ab_to = Some(best_move.to);
                ctx.last_ab_wipe = quiesce_move_looks_path_or_multileg(state, best_move);
                ctx.last_ab_mover_large = mover_is_large(state, best_move);
                ctx.ply = root_ply + 1;
                ctx.phase = "trace";
                let (_score, subtree) = alphabeta_record(&mut child, weights, depth - 1, &mut *ctx);
                child.unmake_move_for_search(undo);
                if let Some(sub) = subtree {
                    best_node.children = sub.children;
                }
            }
        }
    }

    SearchTreeNode {
        label: "root".into(),
        score: Some(best_score),
        static_eval: Some(static_eval),
        best: true,
        cutoff: false,
        children,
    }
}

fn aspiration_window(score: i32, width: i32) -> (i32, i32) {
    if width == i32::MAX {
        (i32::MIN + 1, i32::MAX - 1)
    } else {
        (
            score.saturating_sub(width).max(i32::MIN + 1),
            score.saturating_add(width).min(i32::MAX - 1),
        )
    }
}

fn royal_extension_key(ctx: &SearchContext) -> u64 {
    if ctx.royal_extension_spent {
        0x796f_7261_6c65_7874
    } else {
        0
    }
}

fn alphabeta(
    state: &mut GameState,
    weights: &EvalWeights,
    depth: u32,
    alpha: i32,
    beta: i32,
    is_pv: bool,
    ctx: &mut SearchContext,
) -> i32 {
    let quiet_entry = ctx.experiments.quiet_entry;
    let previous_move = ctx.experiments.previous_move;
    let incoming = ctx
        .experiments
        .trial
        .restores_incoming()
        .then(|| experiments::IncomingLeaf::read(ctx));
    let score = alphabeta_impl(state, weights, depth, alpha, beta, is_pv, ctx);
    if let Some(incoming) = incoming {
        incoming.restore(ctx);
    }
    ctx.experiments.quiet_entry = quiet_entry;
    ctx.experiments.previous_move = previous_move;
    score
}

fn alphabeta_impl(
    state: &mut GameState,
    weights: &EvalWeights,
    depth: u32,
    mut alpha: i32,
    beta: i32,
    is_pv: bool,
    ctx: &mut SearchContext,
) -> i32 {
    ctx.nodes += 1;

    if cfg!(debug_assertions) && ctx.nodes.is_multiple_of(256) {
        debug_assert_eq!(
            state.hash(),
            crate::zobrist::compute(state),
            "zobrist drift at node {}",
            ctx.nodes
        );
    }

    if state.get_winner().is_some() || ctx.timed_out() {
        return evaluate_with_ply(state, weights, ctx.ply);
    }
    // Revisit on the path → draw (do not probe/store TT).
    if state.is_repetition_draw_for_search() {
        return 0;
    }
    if state.is_draw_by_progress_rule() {
        return 0;
    }
    if ctx.shitennou_mates && jump_mate(state) {
        return weights.mate_score;
    }
    if depth == 0 {
        return leaf_or_quiesce(state, weights, alpha, beta, is_pv, ctx);
    }

    let key = state.hash() ^ royal_extension_key(ctx) ^ experiments::verification_key(ctx);
    let alpha_orig = alpha;
    let mut tt_move: Option<MoveKey> = None;
    if let Some(e) = ctx.tt.probe(key) {
        // Third-wave PV retries need the richer horizon: a scout's exact entry
        // must not immediately answer its PV verification. Keep its move hint.
        if e.depth >= depth && !(is_pv && ctx.experiments.trial.promote_pv()) {
            if let Some(score) = e.cutoff(&mut alpha, beta) {
                return score;
            }
        }
        tt_move = e.best;
    }

    let in_check = stm_last_royal_in_check(state);

    // Third-wave FP: deliberately generous margin, quiet incoming move, and
    // verified tactical exclusions. A heuristic cutoff, never a proof of safety.
    if ctx.experiments.trial == SearchTrial::ShallowFutility
        && depth == 1
        && !is_pv
        && beta.abs() < MATE_SCORE_BAND
        && ctx.last_ab_capture_enemy == 0.0
        && !ctx.last_ab_wipe
    {
        let static_eval = evaluate_with_ply(state, weights, ctx.ply);
        if static_eval.abs() < MATE_SCORE_BAND
            && static_eval.saturating_sub(800) >= beta
            && !in_check
            && !stm_has_royal_capture(state)
            && !stm_has_large_hang_take(state, weights, QHangOpts::from_ctx(ctx))
        {
            return beta;
        }
    }

    // Null-move prune: pass and search shallow; if still >= beta, cutoff.
    // Ultimate Shogi almost always has near-null quiets, so zugzwang is rare.
    // Note: root calls alphabeta with depth = ID_depth - 1, so thresholds must
    // fire at depth >= 2 to help opening d3 searches.
    // Default null leaves use stand-pat. NQ verifies a would-be cutoff.
    const NULL_R: u32 = 2;
    if ctx.allow_null
        && !ctx.experiments.verifying_null
        && (!ctx.experiments.policy.guarded_null()
            || (!is_pv && evaluate_with_ply(state, weights, ctx.ply) >= beta))
        && depth >= 2
        && !(ctx.control == Some(Control::Nn) && depth - 1 == NULL_R.min(depth - 1))
        && beta < MATE_SCORE_BAND
        && beta > -MATE_SCORE_BAND
        && !in_check
    {
        let r = NULL_R.min(depth - 1);
        ctx.allow_null = false;
        let prev_turn = state.get_current_turn();
        let saved_quiet_entry = ctx.experiments.quiet_entry.take();
        let saved_previous_move = ctx.experiments.previous_move.take();
        let saved_enemy = ctx.last_ab_capture_enemy;
        let saved_to = ctx.last_ab_to;
        let saved_wipe = ctx.last_ab_wipe;
        let saved_mover_large = ctx.last_ab_mover_large;
        ctx.last_ab_capture_enemy = 0.0;
        ctx.last_ab_to = None;
        ctx.last_ab_wipe = false;
        ctx.last_ab_mover_large = false;
        state.set_current_turn(prev_turn.opposite());
        state.push_repetition_key();
        let parent_ply = ctx.ply;
        ctx.ply = parent_ply + 1;
        let null_depth = depth - 1 - r;
        let score = if null_depth == 0 && ctx.shitennou_mates && jump_mate(state) {
            // Passing allows mate, so the static score below would be an illusion.
            -weights.mate_score
        } else if null_depth == 0 {
            let stand = -evaluate_with_ply(state, weights, ctx.ply);
            if stand >= beta && matches!(ctx.control, Some(Control::Nq | Control::Nqf)) {
                let saved = ctx.quiesce_entry_depth;
                let verified = -leaf_or_quiesce(state, weights, -beta, -beta + 1, false, ctx);
                ctx.quiesce_entry_depth = saved;
                verified
            } else {
                stand
            }
        } else {
            -alphabeta(state, weights, null_depth, -beta, -beta + 1, false, ctx)
        };
        ctx.ply = parent_ply;
        state.pop_repetition_key();
        state.set_current_turn(prev_turn);
        ctx.experiments.quiet_entry = saved_quiet_entry;
        ctx.experiments.previous_move = saved_previous_move;
        ctx.last_ab_capture_enemy = saved_enemy;
        ctx.last_ab_to = saved_to;
        ctx.last_ab_wipe = saved_wipe;
        ctx.last_ab_mover_large = saved_mover_large;
        ctx.allow_null = true;
        if !ctx.abort && score >= beta {
            let verify = ctx.experiments.policy.verify_null()
                && null_depth == 0
                && (saved_enemy >= capture_floor(weights)
                    || experiments::has_major_recapture(state, weights, saved_to));
            if !verify {
                return score;
            }
            ctx.experiments.null_verifications += 1;
            ctx.experiments.verifying_null = true;
            ctx.allow_null = false;
            let incoming = (
                ctx.last_ab_capture_enemy,
                ctx.last_ab_to,
                ctx.last_ab_wipe,
                ctx.last_ab_mover_large,
                ctx.quiesce_entry_depth,
            );
            let verified = alphabeta(state, weights, depth - 1, beta - 1, beta, false, ctx);
            (
                ctx.last_ab_capture_enemy,
                ctx.last_ab_to,
                ctx.last_ab_wipe,
                ctx.last_ab_mover_large,
                ctx.quiesce_entry_depth,
            ) = incoming;
            ctx.allow_null = true;
            ctx.experiments.verifying_null = false;
            if !ctx.abort && verified >= beta {
                return verified;
            }
        }
    }

    // Last royal in check: search only evasions (including quiets). No staging,
    // no hang-skip of the saving capture.
    if in_check {
        let evasions = state.generate_legal_moves();
        let evasions = MoveFeed::evasions(state, weights, evasions, ctx, tt_move);
        let parent_ply = ctx.ply;
        let (best, best_move_key, _, _, _) = search_move_list(
            state, weights, depth, alpha, beta, is_pv, ctx, parent_ply, evasions, 0, None, true,
            None,
        );
        if best == i32::MIN + 1 {
            return -weights.mate_score;
        }
        if !ctx.abort {
            ctx.tt
                .store_result(key, depth, best, best_move_key, alpha_orig, beta);
        }
        return best;
    }

    if ctx.control == Some(Control::Nqf) && (1..=2).contains(&depth) {
        let (best, best_move_key) =
            policy_v3::frontier_node(state, weights, depth, (alpha, beta), is_pv, ctx, tt_move);
        if best == i32::MIN + 1 {
            return evaluate_with_ply(state, weights, ctx.ply);
        }
        if !ctx.abort {
            ctx.tt
                .store_result(key, depth, best, best_move_key, alpha_orig, beta);
        }
        return best;
    }

    // Stage A: captures + non-multi-leg quiets (+ capturing multi-leg).
    // Stage B: quiet two-step / FreeEagle only if A did not cut.
    let mut moves = state.generate_legal_moves_mode(LegalMoveGen::WithoutQuietMultiLeg);
    let mut used_only_stage_b = false;
    if moves.is_empty() {
        moves = state.generate_legal_moves_mode(LegalMoveGen::QuietMultiLegOnly);
        used_only_stage_b = true;
        if moves.is_empty() {
            return evaluate_with_ply(state, weights, ctx.ply);
        }
    }
    if used_only_stage_b {
        order_moves_with_heuristics(state, weights, &mut moves, ctx, ctx.ply, true, false);
    } else {
        order_moves_with_heuristics(state, weights, &mut moves, ctx, ctx.ply, false, false);
    }
    let selector = weights
        .policy_v1
        .as_ref()
        .filter(|p| p.interior() && p.active(depth, ctx) && p.selects());
    if let Some(policy) = selector {
        // Joint ranking must include quiet multi-leg routes even if a
        // conventional first stage would have cut off.
        if !used_only_stage_b {
            let mut later = state.generate_legal_moves_mode(LegalMoveGen::QuietMultiLegOnly);
            order_moves_with_heuristics(state, weights, &mut later, ctx, ctx.ply, true, false);
            moves.append(&mut later);
        }
        policy.select(
            state,
            weights,
            ctx,
            &mut moves,
            policy_v1::Pins::Interior(tt_move),
        );
    }
    prefer_tt_move(&mut moves, tt_move);
    if selector.is_none() {
        policy_v3::prefer_refutation(&mut moves, tt_move, ctx, ctx.ply);
    }

    let parent_ply = ctx.ply;
    let stage_a_len = moves.len();
    let (mut best, mut best_move_key, alpha, did_cutoff, stage_a_searched) = search_move_list(
        state,
        weights,
        depth,
        alpha,
        beta,
        is_pv,
        ctx,
        parent_ply,
        MoveFeed::sorted(moves),
        0,
        selector.and(tt_move),
        false,
        None,
    );

    if !did_cutoff && !ctx.abort && !used_only_stage_b && selector.is_none() {
        let mut stage_b = state.generate_legal_moves_mode(LegalMoveGen::QuietMultiLegOnly);
        if !stage_b.is_empty() {
            order_moves_with_heuristics(state, weights, &mut stage_b, ctx, parent_ply, true, false);
            prefer_tt_move(&mut stage_b, tt_move);
            let stage_b_index = if ctx.experiments.trial == SearchTrial::SearchedLmr {
                stage_a_searched
            } else {
                stage_a_len
            };
            let (b2, k2, _a2, _cut2, _) = search_move_list(
                state,
                weights,
                depth,
                alpha,
                beta,
                is_pv,
                ctx,
                parent_ply,
                MoveFeed::sorted(stage_b),
                stage_b_index,
                None,
                false,
                None,
            );
            if b2 > best {
                best = b2;
                best_move_key = k2;
            }
        }
    }

    if best == i32::MIN + 1 {
        return evaluate_with_ply(state, weights, ctx.ply);
    }

    if !ctx.abort {
        ctx.tt
            .store_result(key, depth, best, best_move_key, alpha_orig, beta);
    }

    best
}

fn prefer_tt_move(moves: &mut [Move], tt_move: Option<MoveKey>) {
    if let Some(tm) = tt_move {
        if let Some(idx) = moves.iter().position(|m| same_tt_move(m, tm)) {
            moves.swap(0, idx);
        }
    }
}

#[allow(clippy::too_many_arguments)] // search recursion state; bundling it is a hot-path refactor
fn search_move_list(
    state: &mut GameState,
    weights: &EvalWeights,
    depth: u32,
    mut alpha: i32,
    beta: i32,
    is_pv: bool,
    ctx: &mut SearchContext,
    parent_ply: usize,
    mut moves: MoveFeed,
    move_index_base: usize,
    pinned: Option<MoveKey>,
    in_check: bool,
    front: Option<&policy_v3::Frontier>,
) -> (i32, Option<MoveKey>, i32, bool, usize) {
    let mut best = i32::MIN + 1;
    let mut best_move_key = None;
    let mut did_cutoff = false;
    let mut hang_cache = LandingAttackCache::new();
    let mut sib_reps: HashMap<u64, (i32, i32)> = HashMap::default();
    let mut searched = Vec::new();
    let mut actually_searched = 0usize;
    let mut quiets_left = ctx.experiments.trial.quiet_cap(depth);
    let policy = weights
        .policy_v1
        .as_ref()
        .filter(|p| !in_check && p.interior() && p.active(depth, ctx));
    let saved = policy.map_or_else(Vec::new, |p| p.defenses(state, weights, &moves.moves));

    let quiet_threats = std::cell::OnceCell::new();
    for i in 0.. {
        if ctx.timed_out() {
            break;
        }
        let Some(at) = moves.next(state) else {
            break;
        };
        let mv = &moves.moves[at];
        let mv_key = move_tt_key(mv);
        let is_capture = move_captures_enemy(state, mv);
        let is_loud_promo = loud_promo(state, mv, ctx.experiments.trial.shi_lmr());
        if let Some(f) = front {
            if !is_capture
                && !is_loud_promo
                && f.pass + f.margin <= alpha
                && !f.threatened.contains(&mv.from)
                && killer_rank(ctx, parent_ply, mv) == 0
                && history_score(ctx, mv) <= 0
                && Some(mv_key) != pinned
            {
                best = best.max(f.pass);
                continue;
            }
        }
        // Root search has its own loop. Keep every last-royal evasion here.
        if let Some(left) = &mut quiets_left {
            if !in_check && !is_capture && !is_loud_promo {
                if *left == 0 {
                    continue;
                }
                *left -= 1;
            }
        }
        let sacrifice = is_capture
            && !(i == 0 && pinned == Some(mv_key))
            && !in_check
            && capture_hangs_high_value_piece(state, weights, mv, false, &mut hang_cache);
        if sacrifice && !(is_pv && ctx.experiments.policy.sacrifice()) {
            continue;
        }
        let is_killer = killer_rank(ctx, parent_ply, mv) > 0;
        let move_index = move_index_base
            + if ctx.experiments.trial == SearchTrial::SearchedLmr {
                actually_searched
            } else {
                i
            };

        // LMR: late quiet non-killers get a reduced child search.
        // depth is the remaining AB depth at this node (root passes ID_depth-1).
        const LMR_MIN_DEPTH: u32 = 2;
        const LMR_MOVE_THRESHOLD: usize = 3;
        const LMR_R: u32 = 1;
        let can_reduce = depth >= LMR_MIN_DEPTH
            && move_index >= LMR_MOVE_THRESHOLD
            && !is_capture
            && !is_loud_promo
            && !is_killer;
        let mut quiet_red = if can_reduce {
            if move_index >= 12 { 2 } else { LMR_R }.min(depth - 1)
        } else {
            0
        };
        let wipe_key = if ctx.config.sibling_mode != 0 {
            capturing_wipe_group_key(state, mv)
        } else {
            None
        };
        let is_wipe = quiesce_move_looks_path_or_multileg(state, mv);
        let child_depth = depth.saturating_sub(1);

        let capture_enemy = move_loudness(state, weights, mv, is_capture, ctx.experiments.trial);
        let mover_large = mover_is_large(state, mv);
        if quiet_red > 0 && experiments::protect_history(ctx, mv) {
            quiet_red -= 1;
        }
        if let Some(p) = policy {
            quiet_red = p.reduce(
                quiet_red,
                actually_searched,
                saved.get(i).copied().unwrap_or(false),
            );
        }
        let protection =
            experiments::reduction_targets(&quiet_threats, state, weights, ctx, quiet_red);
        let previous_move = ctx.experiments.previous_move;
        let incoming_move = experiments::incoming_move(state, mv, ctx);
        let quiet_entry = (!is_capture).then(|| QuietEntry::new(mv));
        let guard_landing = depth == 1
            && matches!(ctx.giveaway, Some(Giveaway::Frontier | Giveaway::Both))
            && !in_check
            && (actually_searched > 0 || i + 1 < moves.moves.len())
            && risks_material(state, weights, mv, 240.);
        let Some(undo) = state.make_move_for_search_with_weights(mv.clone(), weights) else {
            continue;
        };
        if guard_landing && exposed_landing(state, mv) {
            state.unmake_move_for_search(undo);
            continue;
        }
        ctx.experiments.quiet_entry = quiet_entry;
        ctx.experiments.previous_move = incoming_move;
        if weights.policy_v1.is_some() {
            ctx.policy_path
                .push(mv, state.get_current_turn().opposite());
        }
        if protection.is_some_and(|targets| targets.protects(state, mv)) {
            quiet_red -= 1;
        }
        actually_searched += 1;
        ctx.last_ab_capture_enemy = capture_enemy;
        ctx.last_ab_to = Some(mv.to);
        ctx.last_ab_wipe = is_wipe;
        ctx.last_ab_mover_large = mover_large;
        ctx.ply = parent_ply + 1;

        let (e_i, landing_hit) = if ctx.config.sibling_mode != 0 {
            (
                -evaluate_with_ply(state, weights, ctx.ply),
                state
                    .get_board()
                    .is_position_attacked_by_color(mv.to, state.get_current_turn()),
            )
        } else {
            (0, false)
        };
        let sib = sibling_action(
            ctx.config.sibling_mode,
            wipe_key,
            &sib_reps,
            e_i,
            landing_hit,
            child_depth,
            move_index == 0,
        );
        let (sib_r, rel_expected, static_score) = match sib {
            SiblingAction::Full => (0, None, None),
            SiblingAction::Reduce { r, rel_expected } => (r, rel_expected, None),
            SiblingAction::Static { expected } => (0, None, Some(expected)),
        };
        let reduction = quiet_red
            .max(sib_r)
            .max(u32::from(sacrifice).min(child_depth));
        if sib_r > 0 || static_score.is_some() {
            ctx.sib_reduced += 1;
        }

        // PV only along the first move of a PV node (root PVS / research sets
        // is_pv). Non-PV leaves use capped quiescence when config > 2.
        let child_pv = is_pv && i == 0 && reduction == 0;

        let mut score = if let Some(expected) = static_score {
            expected
        } else if let Some(exp) = rel_expected {
            let probe_a = alpha.max(exp);
            let reduced = child_depth - reduction;
            let s = -alphabeta(
                state,
                weights,
                reduced,
                -(probe_a.saturating_add(1)),
                -probe_a,
                false,
                ctx,
            );
            if !ctx.abort && s > probe_a {
                ctx.sib_researched += 1;
                -alphabeta(
                    state,
                    weights,
                    child_depth,
                    -beta,
                    -alpha,
                    is_pv && i == 0,
                    ctx,
                )
            } else if s <= probe_a && s >= exp.saturating_sub(50) {
                exp
            } else {
                s
            }
        } else if ctx.experiments.trial.internal_pvs() && move_index > 0 {
            let reduced = child_depth - reduction;
            -alphabeta(
                state,
                weights,
                reduced,
                -alpha.saturating_add(1),
                -alpha,
                child_pv,
                ctx,
            )
        } else if reduction > 0 {
            let reduced = depth - 1 - reduction;
            -alphabeta(state, weights, reduced, -beta, -alpha, false, ctx)
        } else {
            -alphabeta(state, weights, depth - 1, -beta, -alpha, child_pv, ctx)
        };

        // Re-search at full depth if reduced search looks interesting.
        // Fail-high research restores PV (full q) when the parent was PV.
        if static_score.is_none()
            && rel_expected.is_none()
            && (reduction > 0
                || (ctx.experiments.trial.internal_pvs() && move_index > 0)
                || (ctx.experiments.trial.promote_pv() && is_pv && !child_pv))
            && !ctx.abort
            && score > alpha
        {
            if sib_r > 0 {
                ctx.sib_researched += 1;
            }
            score = -alphabeta(
                state,
                weights,
                depth - 1,
                -beta,
                -alpha,
                is_pv && (i == 0 || ctx.experiments.trial.promote_pv()),
                ctx,
            );
        }

        state.unmake_move_for_search(undo);
        if weights.policy_v1.is_some() {
            ctx.policy_path.pop();
        }
        ctx.experiments.previous_move = previous_move;
        ctx.ply = parent_ply;
        if !ctx.abort {
            if let Some(k) = wipe_key {
                sib_reps.entry(k).or_insert((score, e_i));
            }
        }

        if score > best {
            best = score;
            best_move_key = Some(mv_key);
        }
        if score > alpha {
            alpha = score;
        }
        if ctx.experiments.policy.history() && !ctx.abort {
            searched.push((mv.clone(), score));
        }
        if alpha >= beta {
            did_cutoff = true;
            if !ctx.abort {
                if ctx.control.is_some_and(Control::uses_refutation) {
                    if ctx.refute.len() <= parent_ply {
                        ctx.refute.resize(parent_ply + 1, None);
                    }
                    ctx.refute[parent_ply] = Some(mv_key);
                }
                if !is_capture {
                    store_killer(ctx, parent_ply, mv_key);
                    if !ctx.experiments.policy.history() {
                        bump_history(ctx, mv, depth);
                    }
                }
                experiments::record_cutoff(state, ctx, mv, depth, &searched);
            }
            break;
        }
    }
    (best, best_move_key, alpha, did_cutoff, actually_searched)
}

/// Quiescence ply budget for this leaf: full config on PV / fail-high research;
/// null-window (non-PV) caps at 1 to keep deep ID (d3/d4) interactive.
fn leaf_quiescence_depth(ctx: &SearchContext, is_pv: bool) -> u32 {
    let cfg = ctx.config.quiescence_depth;
    if cfg == 0 || is_pv || ctx.experiments.policy == SearchExperiment::ScoutQ {
        cfg
    } else {
        cfg.min(1)
    }
}

/// Shared by ordinary leaves and recursively reached q nodes. Evasion search
/// may enter AB and reset q policy; restore it before returning to the q parent.
fn search_leaf_evasions(
    state: &mut GameState,
    weights: &EvalWeights,
    alpha: i32,
    beta: i32,
    is_pv: bool,
    ctx: &mut SearchContext,
) -> i32 {
    let parent_ply = ctx.ply;
    // A royal with no flight and exactly one non-royal defense gets one extra
    // ply, once per path. Routine king flights do not trigger this extension.
    // Reuse the existing evasion list; no extra detection or static score tax.
    let saved = ctx.royal_extension_spent;
    let count_defenses =
        weights.last_royal_mode == crate::eval::LastRoyalMode::ScarceDefenses && !saved;
    let (evasions, extend) = if count_defenses {
        let mut evasions = moves_resolving_last_royal_check(state);
        let extend = evasions.len() == 1
            && state
                .get_board()
                .get_piece(evasions[0].from)
                .is_some_and(|p| !p.piece_type.is_royal());
        order_moves_with_heuristics(state, weights, &mut evasions, ctx, ctx.ply, false, false);
        (MoveFeed::sorted(evasions), extend)
    } else {
        let moves = state.generate_legal_moves();
        let evasions = MoveFeed::evasions(state, weights, moves, ctx, None);
        (evasions, false)
    };
    if extend {
        ctx.royal_extension_spent = true;
        ctx.royal_extensions += 1;
    }
    let saved_policy = (
        ctx.last_ab_capture_enemy,
        ctx.last_ab_to,
        ctx.last_ab_wipe,
        ctx.last_ab_mover_large,
        ctx.quiesce_entry_depth,
    );
    let (best, _, _, _, _) = search_move_list(
        state,
        weights,
        if extend { 2 } else { 1 },
        alpha,
        beta,
        is_pv,
        ctx,
        parent_ply,
        evasions,
        0,
        None,
        true,
        None,
    );
    ctx.royal_extension_spent = saved;
    (
        ctx.last_ab_capture_enemy,
        ctx.last_ab_to,
        ctx.last_ab_wipe,
        ctx.last_ab_mover_large,
        ctx.quiesce_entry_depth,
    ) = saved_policy;
    if best == i32::MIN + 1 {
        -weights.mate_score
    } else {
        best
    }
}

/// The static score of a leaf, plus credit for ready captures when that experiment is on.
fn leaf_score(
    state: &GameState,
    weights: &EvalWeights,
    alpha: i32,
    beta: i32,
    ctx: &SearchContext,
) -> i32 {
    let score = evaluate_with_ply(state, weights, ctx.ply);
    match &weights.ready_capture {
        // The first iteration's scores order the root moves, where a bound would mislead.
        Some(r) if score.abs() < weights.mate_score / 2 && ctx.search_depth <= 1 => {
            r.adjust(state, weights, score, i32::MIN, i32::MAX)
        }
        Some(r) if score.abs() < weights.mate_score / 2 => {
            r.adjust(state, weights, score, alpha, beta)
        }
        _ => score,
    }
}

fn leaf_or_quiesce(
    state: &mut GameState,
    weights: &EvalWeights,
    alpha: i32,
    beta: i32,
    is_pv: bool,
    ctx: &mut SearchContext,
) -> i32 {
    // Search all evasions, including quiet flights and hanging recaptures.
    if stm_last_royal_in_check(state) {
        return search_leaf_evasions(state, weights, alpha, beta, is_pv, ctx);
    }

    let q = leaf_quiescence_depth(ctx, is_pv);
    if q == 0 {
        return leaf_score(state, weights, alpha, beta, ctx);
    }
    // These read-only gates only decide whether to include captures. Try cheap
    // sufficient conditions first; quiesce still generates the same ordered
    // candidates. Promo discovery is needed here only for a promo-only entry.
    let credited = weights.ready_capture.is_some_and(|r| r.quick_leaves);
    let capture_parent = ctx.last_ab_capture_enemy > 0.0;
    let include_caps = ctx.last_ab_capture_enemy >= capture_floor(weights)
        || (ctx.config.q_open_large_mover && ctx.last_ab_mover_large && capture_parent)
        || (ctx.config.q_open_any_capture && capture_parent)
        || (ctx.config.q_own_large_only && stm_has_dest_take_of_prev_large(state, ctx.last_ab_to))
        || (!credited
            && gate_memo(state, 1, || {
                stm_has_large_hang_take(state, weights, QHangOpts::from_ctx(ctx))
            }))
        || gate_memo(state, 2, || stm_has_royal_capture(state))
        || (ctx.experiments.policy.threat_q()
            && ctx.experiments.quiet_entry.is_some_and(|entry| {
                experiments::quiet_leaf_has_major_capture(state, weights, entry)
            }));
    let shi_q = ctx.experiments.trial.shi_q();
    if !include_caps && (credited || !gate_memo(state, 3, || has_loud_promotion(state, shi_q))) {
        leaf_score(state, weights, alpha, beta, ctx)
    } else {
        ctx.phase = "quiesce";
        ctx.quiesce_entry_depth = q;
        // Prefer AB landing (search skips move_history); history as fallback.
        let prev_to = ctx
            .last_ab_to
            .or_else(|| state.get_move_history().last().map(|m| m.to));
        // Quiet leaf with only promo tactics: don't open full capture q.
        // Hang-caps open capture q so free large SimpleTakes get resolved.
        quiesce_impl(
            state,
            weights,
            q,
            alpha,
            beta,
            prev_to,
            include_caps,
            true, // last_royal_evasions above established safety
            ctx,
        )
    }
}

/// Capture-only quiescence (excludes pure self-captures via `move_captures_enemy`),
/// plus promotions into two-movers / range capturers.
///
/// Q contract: resolve hanging exchanges on the contested square (SimpleTakes /
/// dest-recaptures). Non-recapture PathClear/MultiLeg corridor tactics are left
/// to main-search depth (pre–PR 17-style behavior under high piece values).
/// Loud promotions (FreeKing→GG, etc.) are always eligible and skip PathAware
/// top-N / delta / hang cuts.
///
/// `prev_to`: prior move landing (PathAware recapture / RecaptureOnly).
/// `include_captures`: false = promo-only entry after a quiet AB leaf without
/// hanging large SimpleTakes; true for loud parents or hang-cap quiet leaves.
#[allow(clippy::too_many_arguments)] // search recursion state; bundling it is a hot-path refactor
fn quiesce(
    state: &mut GameState,
    weights: &EvalWeights,
    qdepth: u32,
    alpha: i32,
    beta: i32,
    prev_to: Option<Position>,
    include_captures: bool,
    ctx: &mut SearchContext,
) -> i32 {
    let extend = ctx.experiments.policy.recapture_extension()
        && qdepth == 0
        && ctx.quiesce_entry_depth == 1
        && ctx.config.quiescence_depth >= 2
        && !ctx.experiments.recapture_spent
        && experiments::has_major_recapture(state, weights, prev_to);
    let saved = (ctx.experiments.recapture_spent, ctx.quiesce_entry_depth);
    if extend {
        ctx.experiments.recapture_extensions += 1;
        ctx.experiments.recapture_spent = true;
        ctx.quiesce_entry_depth = 2;
    }
    let score = quiesce_impl(
        state,
        weights,
        if extend { 1 } else { qdepth },
        alpha,
        beta,
        prev_to,
        include_captures,
        false,
        ctx,
    );
    if ctx.experiments.policy.recapture_extension() {
        (ctx.experiments.recapture_spent, ctx.quiesce_entry_depth) = saved;
    }
    score
}

#[allow(clippy::too_many_arguments)] // search recursion state; bundling it is a hot-path refactor
fn quiesce_impl(
    state: &mut GameState,
    weights: &EvalWeights,
    qdepth: u32,
    mut alpha: i32,
    beta: i32,
    prev_to: Option<Position>,
    include_captures: bool,
    known_not_in_check: bool,
    ctx: &mut SearchContext,
) -> i32 {
    ctx.nodes += 1;
    ctx.q_nodes += 1;
    ctx.q_depth_left = qdepth;

    if state.get_winner().is_some() || ctx.timed_out() {
        return evaluate_with_ply(state, weights, ctx.ply);
    }
    if state.is_repetition_draw_for_search() {
        return 0;
    }
    if state.is_draw_by_progress_rule() {
        return 0;
    }

    if ctx.shitennou_mates && !known_not_in_check && jump_mate(state) {
        return weights.mate_score;
    }
    // Forced royal defense precedes TT, stand pat, and the qdepth-zero exit.
    // The normal leaf caller has already performed this exact check.
    if !known_not_in_check && stm_last_royal_in_check(state) {
        return search_leaf_evasions(state, weights, alpha, beta, true, ctx);
    }

    // Zero-budget q results are never stored, and the key includes the exact
    // remaining budget. Such a node cannot hit the score table; only diagnostics
    // need its key. Royal defenses above still run at zero budget.
    let key = if qdepth > 0 || ctx.config.track_q_unique || cfg!(debug_assertions) {
        q_tt_key(state, prev_to, qdepth, include_captures, ctx)
    } else {
        0
    };
    // Unique-q tracking is diagnostic-only unless `track_q_unique`.
    if (ctx.config.track_q_unique || cfg!(debug_assertions)) && !ctx.q_unique_saturated {
        if ctx.q_unique.len()
            < if ctx.config.track_q_unique {
                1 << 20
            } else {
                Q_UNIQUE_CAP
            }
        {
            ctx.q_unique.insert(key);
        } else {
            ctx.q_unique_saturated = true;
        }
    }

    if qdepth == 0 {
        let stand_pat = leaf_score(state, weights, alpha, beta, ctx);
        ctx.q_stand_pat = stand_pat;
        if ctx.experiments.trial.terminal_recapture() && !ctx.experiments.recapture_spent {
            if let Some(target) = prev_to {
                return v8x3::recapture(state, weights, target, stand_pat, alpha, beta, ctx);
            }
        }
        return stand_pat;
    }

    // Quiescence TT: depth is remaining q-plies.
    ctx.q_tt_probes += 1;
    let mut tt_move: Option<MoveKey> = None;
    if let Some(e) = ctx.q_tt.probe(key) {
        if e.depth >= qdepth {
            ctx.q_tt_hits += 1;
            if let Some(score) = e.cutoff(&mut alpha, beta) {
                return score;
            }
        }
        tt_move = e.best;
    }
    let alpha_orig = alpha;

    let stand_pat = leaf_score(state, weights, alpha, beta, ctx);
    // What a capture adds to. The credit for ready captures goes once one is played, and
    // `stand_pat` may be only a bound.
    let before_capture = if weights.ready_capture.is_some() {
        stand_pat.min(evaluate_with_ply(state, weights, ctx.ply))
    } else {
        stand_pat
    };
    ctx.q_stand_pat = stand_pat;
    let resolve_major = prev_to_is_major_enemy(state, weights, prev_to);
    let has_royal_take = stm_has_royal_capture(state);
    if stand_pat >= beta && !resolve_major && !has_royal_take {
        ctx.q_tt.store(TtEntry {
            key,
            depth: qdepth,
            score: stand_pat,
            bound: TtBound::Lower,
            best: None,
        });
        return stand_pat;
    }
    // Leave the window intact when deferring a stand-pat cutoff so dest
    // recaptures still expand; `best` starts at stand-pat.
    if stand_pat > alpha && stand_pat < beta {
        alpha = stand_pat;
    }

    let path_aware = ctx.config.q_prune_mode.uses_path_aware();
    let deep_ply = qdepth < ctx.quiesce_entry_depth;
    // Deep PathAware plies only need recaptures onto prev_to — skip full-board gen.
    // Child plies always allow captures; promo-only is entry-only.
    // S1 recapture-only also generates dest hits on prev_to from the first ply.
    let victim_only = (path_aware && deep_ply && prev_to.is_some())
        || (ctx.config.q_recapture_only && prev_to.is_some());
    let gen_captures = include_captures || deep_ply;
    let loud_st = ctx.config.q_loud_promo_simple_only;
    let raw_moves = generate_quiescence_captures_with_hang(
        state,
        weights,
        prev_to,
        victim_only,
        gen_captures,
        loud_st,
        QHangOpts::from_ctx(ctx),
        ctx.experiments.trial.shi_q(),
    );
    if raw_moves.is_empty() {
        return stand_pat;
    }

    let hang = QHangOpts::from_ctx(ctx);
    let shi_q = ctx.experiments.trial.shi_q();
    let mut cands: Vec<_> = raw_moves
        .into_iter()
        .map(|mv| Candidate::new(state, weights, mv, prev_to, loud_st, hang, shi_q))
        .collect();

    // Recapture-only after the first q-ply.
    if ctx.config.q_prune_mode.uses_recapture_only() && prev_to.is_some() {
        cands.retain(|c| c.is_recapture || c.is_loud_promo || c.is_royal_take);
        if cands.is_empty() {
            return stand_pat;
        }
    }
    // S1: dest recapture onto prev_to only (plus royals / loud promos).
    if ctx.config.q_recapture_only && prev_to.is_some() {
        cands.retain(|c| c.is_dest_recapture || c.is_loud_promo || c.is_royal_take);
        if cands.is_empty() {
            return stand_pat;
        }
    }
    // S2: only dest takes of large enemies (plus royals / loud promos).
    if ctx.config.q_own_large_only {
        cands.retain(|c| c.is_loud_promo || c.is_royal_take || dest_victim_is_big(state, &c.mv));
        if cands.is_empty() {
            return stand_pat;
        }
    }

    // PathAware deep taper: loud victims, or recapture onto the previous landing.
    if path_aware && deep_ply {
        let floor = capture_floor(weights);
        cands.retain(|c| c.enemy >= floor || c.is_recapture || c.is_loud_promo || c.is_royal_take);
        if cands.is_empty() {
            return stand_pat;
        }
    }

    let use_net = ctx.config.q_prune_mode.uses_net_gain();

    // Stale hang prune (pre-move landing attack).
    if ctx.config.q_prune_mode.uses_stale_hang() {
        let opponent = state.get_current_turn().opposite();
        let mut attack_cache = LandingAttackCache::new();
        cands.retain(|c| {
            if c.is_loud_promo || c.is_royal_take {
                return true;
            }
            if !net_below_hang_frac(c.enemy, c.own, c.mover_value) {
                return true;
            }
            !landing_attacked_cached(state, c.mv.to, opponent, &mut attack_cache)
        });
        if cands.is_empty() {
            return stand_pat;
        }
    }

    if Candidate::futile(&cands, use_net, before_capture, alpha) {
        return stand_pat;
    }
    Candidate::order(&mut cands, state, ctx);
    Candidate::prefer_tt(&mut cands, tt_move);

    ctx.q_caps_generated = ctx.q_caps_generated.saturating_add(cands.len() as u64);

    let top_n_cap = if ctx.config.q_prune_mode.uses_top_n() {
        if path_aware {
            if deep_ply {
                QUIESCE_TOP_N_DEEP
            } else {
                QUIESCE_TOP_N_PATH_AWARE_ROOT
            }
        } else {
            QUIESCE_TOP_N
        }
    } else {
        usize::MAX
    };

    // Third-wave RF inspects at most three times the usual ordinary quota,
    // then charges slots only after live delta/hanging/make filters accept a move.
    // Mandatory royal/promotion/major recaptures remain outside both quotas.
    let refill = path_aware && ctx.experiments.trial.q_refill();
    let inspect_cap = if refill {
        top_n_cap.saturating_mul(3)
    } else {
        top_n_cap
    };
    let inspect_path_cap = if refill {
        QUIESCE_PATHCLEAR_DEEP_BUDGET * 3
    } else {
        QUIESCE_PATHCLEAR_DEEP_BUDGET
    };

    // PathAware: PathClear/MultiLeg under budget only when they answer a capture
    // or land on a loud piece (drop mop PathClears whose value is path-sum junk).
    // Deep plies also restrict SimpleTakes to recaptures onto the previous landing.
    // Loud promotions are always kept (outside the top-N budget).
    if path_aware {
        let mut ordinary = 0;
        let mut paths = 0;
        cands.retain(|c| {
            if c.is_loud_promo || c.is_royal_take || (resolve_major && c.is_dest_recapture) {
                return true;
            }
            if ordinary >= inspect_cap {
                return false;
            }
            match c.kind {
                CaptureKind::SimpleTake if deep_ply && !c.is_recapture => return false,
                CaptureKind::SimpleTake => {}
                CaptureKind::PathClear | CaptureKind::MultiLeg => {
                    if paths >= inspect_path_cap || !(c.is_dest_recapture || c.is_hang_dest) {
                        return false;
                    }
                    paths += 1;
                }
            }
            ordinary += 1;
            true
        });
    } else if top_n_cap != usize::MAX && cands.len() > top_n_cap {
        // Keep all loud promos, truncate the rest.
        let mut promos = Vec::new();
        let mut rest = Vec::new();
        for c in cands.drain(..) {
            if c.is_loud_promo {
                promos.push(c);
            } else if rest.len() < top_n_cap {
                rest.push(c);
            }
        }
        promos.append(&mut rest);
        cands = promos;
    }
    Candidate::prefer_tt(&mut cands, tt_move);

    let n_caps = cands.len();
    ctx.q_caps_at_node = n_caps;

    let mut best = stand_pat;
    let mut best_move_key: Option<MoveKey> = None;
    let parent_ply = ctx.ply;
    let opponent = state.get_current_turn().opposite();
    let mut ordinary_searched = 0usize;
    let mut path_searched = 0usize;

    for (i, c) in cands.into_iter().enumerate() {
        if ctx.timed_out() {
            break;
        }
        let quota_exempt =
            c.is_loud_promo || c.is_royal_take || (resolve_major && c.is_dest_recapture);
        let path_candidate = matches!(c.kind, CaptureKind::PathClear | CaptureKind::MultiLeg);
        if refill
            && !quota_exempt
            && (ordinary_searched >= top_n_cap
                || (path_candidate && path_searched >= QUIESCE_PATHCLEAR_DEEP_BUDGET))
        {
            continue;
        }
        // Live delta: skip once earlier MVV takes have raised alpha.
        // Loud promos always expand (promo gain is the point of searching them).
        if !quota_exempt && (before_capture as f32 + c.gain(use_net)) <= alpha as f32 {
            continue;
        }
        ctx.q_cap_index = i + 1;
        ctx.q_label = Some(LazyMoveLabel::new(state, &c.mv));
        ctx.phase = "quiesce";
        // Periodic progress while a single loud capture line is exploding.
        if ctx.q_nodes & 0xff == 0 {
            ctx.maybe_log_progress();
        }

        let kind = c.kind;
        let enemy = c.enemy;
        let own = c.own;
        let mover_value = c.mover_value;
        let landing = c.mv.to;
        let mv_key = move_tt_key(&c.mv);
        let mv = c.mv;
        let is_loud_promo = c.is_loud_promo;
        let takes_royal = c.is_royal_take;
        let must_recapture = resolve_major && c.is_dest_recapture;

        // Pre-make hang skip for SimpleTake only. PathClear/MultiLeg often look
        // attacked pre-move only because a path victim "defends" the landing; those
        // go through make + post-fire check below.
        if path_aware
            && !is_loud_promo
            && matches!(kind, CaptureKind::SimpleTake)
            && !takes_royal
            && net_below_hang_frac(enemy, own, mover_value)
            && state
                .get_board()
                .is_position_attacked_by_color(landing, opponent)
        {
            continue;
        }

        let previous_move = ctx.experiments.previous_move;
        let incoming_move = experiments::incoming_move(state, &mv, ctx);
        let Some(undo) = state.make_move_for_search_with_weights(mv, weights) else {
            continue;
        };

        // PathAware post-fire hang for PathClear/MultiLeg (may remove landing defenders).
        if path_aware
            && !is_loud_promo
            && matches!(kind, CaptureKind::PathClear | CaptureKind::MultiLeg)
            && !takes_royal
            && net_below_hang_frac(enemy, own, mover_value)
            && state
                .get_board()
                .is_position_attacked_by_color(landing, opponent)
        {
            state.unmake_move_for_search(undo);
            continue;
        }

        // The enemy takes the promoted piece back, so the promoter is lost for what it took.
        // Without this a Flying General that can reach the far camp opens dozens of lost
        // promotions at every leaf, and the enemy's own answer each of them.
        if ctx.safe_promotions
            && is_loud_promo
            && !takes_royal
            && !must_recapture
            && enemy - own < mover_value
            && state
                .get_board()
                .is_position_attacked_by_color(landing, opponent)
        {
            state.unmake_move_for_search(undo);
            continue;
        }

        // Third-wave PT: ordinary defended destinations are not detected by
        // the pre-make attack query while occupied by the defender's own victim.
        // Verify the actual landing after capture. Mandatory captures remain exempt.
        if ctx.experiments.trial == SearchTrial::PostCaptureSafety
            && path_aware
            && !quota_exempt
            && matches!(kind, CaptureKind::SimpleTake)
            && net_below_hang_frac(enemy, own, mover_value)
            && state
                .get_board()
                .is_position_attacked_by_color(landing, opponent)
        {
            state.unmake_move_for_search(undo);
            continue;
        }

        let next_prev_to = if ctx.config.q_prune_mode.uses_recapture_only()
            || path_aware
            || ctx.experiments.trial.terminal_recapture()
        {
            Some(landing)
        } else {
            None
        };
        ctx.experiments.previous_move = incoming_move;
        if !quota_exempt {
            ordinary_searched += 1;
            path_searched += usize::from(path_candidate);
        }
        ctx.q_caps_searched += 1;
        match kind {
            CaptureKind::SimpleTake => ctx.q_kind_simple += 1,
            CaptureKind::PathClear => ctx.q_kind_path += 1,
            CaptureKind::MultiLeg => ctx.q_kind_multi += 1,
        }
        ctx.ply = parent_ply + 1;
        let score = -quiesce(
            state,
            weights,
            qdepth - 1,
            -beta,
            -alpha,
            next_prev_to,
            true,
            ctx,
        );
        state.unmake_move_for_search(undo);
        ctx.ply = parent_ply;
        ctx.q_depth_left = qdepth;
        ctx.experiments.previous_move = previous_move;
        ctx.q_caps_at_node = n_caps;

        if score > best {
            best = score;
            best_move_key = Some(mv_key);
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            break;
        }
    }

    if !ctx.abort {
        ctx.q_tt
            .store_result(key, qdepth, best, best_move_key, alpha_orig, beta);
    }
    best
}

/// Like alphabeta but records reply nodes for the GUI (best-move expansion only).
fn alphabeta_record(
    state: &mut GameState,
    weights: &EvalWeights,
    depth: u32,
    ctx: &mut SearchContext,
) -> (i32, Option<SearchTreeNode>) {
    ctx.nodes += 1;
    let static_eval = evaluate_with_ply(state, weights, ctx.ply);

    if state.get_winner().is_some() || ctx.timed_out() {
        return (
            static_eval,
            Some(SearchTreeNode {
                label: "eval".into(),
                score: Some(static_eval),
                static_eval: Some(static_eval),
                best: true,
                cutoff: false,
                children: vec![],
            }),
        );
    }
    if depth == 0 {
        let score = leaf_or_quiesce(state, weights, i32::MIN + 1, i32::MAX - 1, true, ctx);
        return (
            score,
            Some(SearchTreeNode {
                label: "eval".into(),
                score: Some(score),
                static_eval: Some(static_eval),
                best: true,
                cutoff: false,
                children: vec![],
            }),
        );
    }

    let mut moves = state.generate_legal_moves();
    if moves.is_empty() {
        return (static_eval, None);
    }

    order_moves(state, weights, &mut moves);

    let mut best = i32::MIN + 1;
    let mut best_label: Option<String> = None;
    let mut children: Vec<SearchTreeNode> = Vec::new();
    let parent_ply = ctx.ply;
    let mut alpha = i32::MIN + 1;
    let beta = i32::MAX - 1;

    for mv in moves {
        if ctx.timed_out() {
            break;
        }
        let label = move_label(state, &mv);
        let is_capture = move_captures_enemy(state, &mv);
        let capture_enemy = move_loudness(state, weights, &mv, is_capture, ctx.experiments.trial);
        let is_wipe = quiesce_move_looks_path_or_multileg(state, &mv);
        let mover_large = mover_is_large(state, &mv);
        let Some(undo) = state.make_move_for_search_with_weights(mv.clone(), weights) else {
            continue;
        };
        ctx.last_ab_capture_enemy = capture_enemy;
        ctx.last_ab_to = Some(mv.to);
        ctx.last_ab_wipe = is_wipe;
        ctx.last_ab_mover_large = mover_large;
        ctx.ply = parent_ply + 1;
        let score = -alphabeta(state, weights, depth - 1, -beta, -alpha, true, ctx);
        state.unmake_move_for_search(undo);
        ctx.ply = parent_ply;

        if score > best {
            best = score;
            best_label = Some(label.clone());
        }
        if score > alpha {
            alpha = score;
        }
        let cutoff = alpha >= beta;
        children.push(SearchTreeNode {
            label,
            score: Some(score),
            static_eval: None,
            best: false,
            cutoff,
            children: vec![],
        });
        if cutoff {
            break;
        }
    }

    if let Some(ref bl) = best_label {
        for c in &mut children {
            if &c.label == bl {
                c.best = true;
            }
        }
    }
    children.sort_by(|a, b| {
        b.best.cmp(&a.best).then(
            b.score
                .unwrap_or(i32::MIN)
                .cmp(&a.score.unwrap_or(i32::MIN)),
        )
    });
    if children.len() > MAX_TREE_BRANCH {
        children.truncate(MAX_TREE_BRANCH);
    }

    (
        best,
        Some(SearchTreeNode {
            label: "replies".into(),
            score: Some(best),
            static_eval: Some(static_eval),
            best: true,
            cutoff: false,
            children,
        }),
    )
}

impl SearchContext {
    /// Log progress about every 3s while a search is still running.
    fn maybe_log_progress(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_progress_log) < Duration::from_secs(3) {
            return;
        }
        self.last_progress_log = now;
        let elapsed = now.duration_since(self.search_started);
        let ms = elapsed.as_millis().max(1) as u64;
        let nps = self.nodes.saturating_mul(1000) / ms;
        let best = if self.best_score > i32::MIN + 1 {
            format!("{}", self.best_score)
        } else {
            "-".into()
        };
        let root = if self.root_total > 0 {
            format!(
                "{}/{} {}",
                self.root_index,
                self.root_total,
                self.root_label
                    .as_ref()
                    .map(LazyMoveLabel::format)
                    .unwrap_or_default()
            )
        } else {
            "-".into()
        };
        let q_this = self.q_nodes.saturating_sub(self.q_nodes_at_root_start);
        let qpct = self
            .q_nodes
            .saturating_mul(100)
            .checked_div(self.nodes)
            .unwrap_or(0);
        let fh_pct = self
            .root_fail_high
            .saturating_mul(100)
            .checked_div(self.root_pvs_tried)
            .unwrap_or(0);
        let qhit_pct = self
            .q_tt_hits
            .saturating_mul(100)
            .checked_div(self.q_tt_probes)
            .unwrap_or(0);
        let qinfo = if self.phase == "quiesce" || self.q_nodes > 0 {
            format!(
                " qnodes={} q%={} qroot={} qlast={} quniq={} qTThit={}% fh={}% qPC/ST/ML={}/{}/{} qleft={} qcaps={}/{} qmv={} spat={}",
                self.q_nodes,
                qpct,
                q_this,
                self.q_nodes_last_root,
                self.q_unique.len(),
                qhit_pct,
                fh_pct,
                self.q_kind_path,
                self.q_kind_simple,
                self.q_kind_multi,
                self.q_depth_left,
                self.q_cap_index,
                self.q_caps_at_node,
                self.q_label.as_ref().map(LazyMoveLabel::format).unwrap_or_else(|| "-".into()),
                self.q_stand_pat
            )
        } else {
            String::new()
        };
        let rms = now.duration_since(self.root_move_started).as_millis();
        eprintln!(
            "ab search: {:.1}s nodes={} nps={} depth={} q={} phase={} root={} best={} rms={}{}",
            elapsed.as_secs_f64(),
            self.nodes,
            nps,
            self.search_depth,
            self.config.quiescence_depth,
            self.phase,
            root,
            best,
            rms,
            qinfo
        );
    }

    fn timed_out(&mut self) -> bool {
        // Cheap throttle: don't Instant::now on every node.
        if self.nodes & 0xff == 0 {
            self.maybe_log_progress();
        }
        if self
            .config
            .cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(AtomicOrdering::Relaxed))
        {
            self.abort = true;
            return true;
        }
        if self.abort {
            return true;
        }
        if self.config.cpu_percent < 100
            && self.nodes & 0xff == 0
            && self.nodes != self.last_throttle_nodes
        {
            let work = self.last_throttle.elapsed();
            let ratio =
                f64::from(100 - self.config.cpu_percent) / f64::from(self.config.cpu_percent);
            let rest = work.mul_f64(ratio).min(Duration::from_millis(50));
            if !rest.is_zero() {
                std::thread::sleep(rest);
            }
            self.last_throttle = Instant::now();
            self.last_throttle_nodes = self.nodes;
        }
        if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline {
                self.abort = true;
                return true;
            }
        }
        false
    }
}

fn order_moves(state: &GameState, weights: &EvalWeights, moves: &mut [Move]) {
    let mut attack_cache = LandingAttackCache::new();
    moves.sort_by_key(|mv| {
        std::cmp::Reverse(move_order_score(
            state,
            weights,
            mv,
            &mut attack_cache,
            false,
        ))
    });
}

/// Main-search ordering: captures (hang/MVV) then killers then history for quiets.
///
/// `postfire_pathclear_hang`: PathClear/MultiLeg hang uses post-fire directly when
/// true (root); interior uses confirm-on-prune (cheap pre-move, sim only if needed).
/// v8x5: bias only the quiet history key, below captures and killers.
fn walk_order(state: &GameState, weights: &EvalWeights, mv: &Move) -> i32 {
    use crate::eval::v10::Trial;
    if weights.v10 != Some(Trial::OrderOnly) || mv.promoted || !state.get_board().is_empty(mv.to) {
        return 0;
    }
    let Some(p) = state.get_board().get_piece(mv.from) else {
        return 0;
    };
    Trial::OrderOnly.credit(&p, mv.to.rank(), weights)
        - Trial::OrderOnly.credit(&p, mv.from.rank(), weights)
}

fn order_moves_with_heuristics(
    state: &GameState,
    weights: &EvalWeights,
    moves: &mut [Move],
    ctx: &SearchContext,
    ply: usize,
    captures_only_style: bool,
    postfire_pathclear_hang: bool,
) {
    #[cfg(feature = "search-profile")]
    let _ord = crate::profile_timers::order_scope();
    if captures_only_style {
        moves.sort_by_key(|mv| {
            let cap = mvv_lva_score(state, weights, mv)
                .saturating_add(experiments::capture_history_score(ctx, state, mv));
            let kr = killer_rank(ctx, ply, mv);
            let hist = history_score(ctx, mv)
                .saturating_add(experiments::continuation_score(ctx, state, mv));
            std::cmp::Reverse((cap, kr, hist.saturating_add(walk_order(state, weights, mv))))
        });
        return;
    }
    let mut attack_cache = LandingAttackCache::new();
    // Score each move once; the stable sort preserves the order of equal keys.
    moves.sort_by_cached_key(|mv| {
        let cap = move_order_score(
            state,
            weights,
            mv,
            &mut attack_cache,
            postfire_pathclear_hang,
        )
        .saturating_add(experiments::capture_history_score(ctx, state, mv));
        let kr = killer_rank(ctx, ply, mv);
        let hist =
            history_score(ctx, mv).saturating_add(experiments::continuation_score(ctx, state, mv));
        std::cmp::Reverse((cap, kr, hist.saturating_add(walk_order(state, weights, mv))))
    });
}

/// Test/helper: ordering score with a fresh per-call attack cache.
#[cfg(test)]
fn move_order_score_fresh(state: &GameState, weights: &EvalWeights, mv: &Move) -> i32 {
    let mut cache = LandingAttackCache::new();
    move_order_score(state, weights, mv, &mut cache, true)
}

#[cfg(test)]
mod tests;
