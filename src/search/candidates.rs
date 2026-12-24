//! Quiescence candidate scoring. Admission and search budgets are applied by the caller.
use super::{
    capture_exchange_kind, capture_hits_square, capture_takes_enemy_royal,
    captured_enemy_royal_count, dest_hang_kind, experiments, is_loud_promotion_move,
    loud_promotion_material_gain, material_piece_value, same_tt_move, CaptureKind, EvalWeights,
    GameState, Move, MoveKey, Position, QHangOpts, SearchContext,
};
use std::cmp::Reverse;

pub(super) struct Candidate {
    pub(super) mv: Move,
    pub(super) enemy: f32,
    pub(super) own: f32,
    pub(super) kind: CaptureKind,
    pub(super) mover_value: f32,
    pub(super) is_recapture: bool,
    pub(super) is_dest_recapture: bool,
    pub(super) is_loud_promo: bool,
    /// Capture victim + promo material jump (for delta / ordering).
    pub(super) tactical_gain: f32,
    /// Idea A/B dest-hang (keep even when not a dest recapture).
    pub(super) is_hang_dest: bool,
    /// King / CP capture (two-step dest is one ply). Always keep.
    pub(super) is_royal_take: bool,
}

impl Candidate {
    pub(super) fn new(
        state: &GameState,
        weights: &EvalWeights,
        mv: Move,
        prev_to: Option<Position>,
        loud_st: bool,
        hang: QHangOpts,
    ) -> Self {
        let mover_value = state
            .get_board()
            .get_piece(mv.from)
            .map(|p| material_piece_value(&p, weights))
            .unwrap_or(0.0);
        let is_recapture = prev_to.is_some_and(|sq| capture_hits_square(state, &mv, sq));
        let is_dest_recapture = prev_to == Some(mv.to);
        let (enemy, own, kind) = capture_exchange_kind(state, weights, &mv);
        let is_loud_promo = is_loud_promotion_move(state, &mv)
            && !(loud_st && matches!(kind, CaptureKind::PathClear | CaptureKind::MultiLeg));
        let promo_gain = if is_loud_promo {
            loud_promotion_material_gain(state, weights, &mv)
        } else {
            0.0
        };
        let is_hang_dest = dest_hang_kind(state, weights, &mv, hang)
            .is_some_and(|k| !matches!(k, CaptureKind::SimpleTake));
        let is_royal_take = capture_takes_enemy_royal(state, &mv);
        Self {
            mv,
            enemy,
            own,
            kind,
            mover_value,
            is_recapture,
            is_dest_recapture,
            is_loud_promo,
            tactical_gain: enemy + promo_gain,
            is_hang_dest,
            is_royal_take,
        }
    }

    pub(super) fn gain(&self, use_net: bool) -> f32 {
        if self.is_loud_promo {
            self.tactical_gain
        } else if use_net {
            self.enemy - self.own
        } else {
            self.enemy
        }
    }

    /// A royal capture can win regardless of its material value.
    pub(super) fn futile(moves: &[Self], use_net: bool, stand_pat: i32, alpha: i32) -> bool {
        let mut best = 0.0_f32;
        for c in moves {
            if c.is_royal_take {
                return false;
            }
            best = best.max(c.gain(use_net));
        }
        stand_pat.saturating_add(best.round() as i32) <= alpha
    }

    pub(super) fn order(moves: &mut [Self], state: &GameState, ctx: &SearchContext) {
        if moves.len() < 2 {
            return;
        }
        let royals = state
            .get_board()
            .royal_count(state.get_current_turn().opposite()) as usize;
        // Preserve generation order for ties. Each history lookup, royal count
        // and floating-point score is computed at most once per surviving move.
        moves.sort_by_cached_key(|c| {
            let wins = c.is_royal_take
                && royals > 0
                && (royals == 1 || captured_enemy_royal_count(state, &c.mv) >= royals);
            let history = if ctx.experiments.trial.q_history() {
                experiments::capture_history_score(ctx, state, &c.mv).saturating_mul(32)
            } else {
                0
            };
            let score = ((c.tactical_gain * 1000.0).round() as i32).saturating_add(history);
            let net_lva = ((c.tactical_gain - c.own) * 1000.0 - c.mover_value).round() as i32;
            Reverse((
                wins,
                c.is_loud_promo,
                score,
                c.is_dest_recapture,
                c.is_recapture,
                net_lva,
            ))
        });
    }

    pub(super) fn prefer_tt(moves: &mut [Self], tt_move: Option<MoveKey>) {
        if let Some(key) = tt_move {
            if let Some(idx) = moves.iter().position(|c| same_tt_move(&c.mv, key)) {
                moves.swap(0, idx);
            }
        }
    }
}
