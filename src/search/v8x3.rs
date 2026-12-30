//! v8_experiments_3. Each trial varies search alone on an unchanged v8 parent.
use super::*;
use crate::piece::PieceType;

impl SearchTrial {
    pub(super) fn shi_lmr(self) -> bool {
        matches!(self, Self::ShiL | Self::Shi | Self::ShiRetX)
    }

    pub(super) fn shi_q(self) -> bool {
        matches!(self, Self::ShiQ | Self::Shi | Self::ShiRetX)
    }

    pub(super) fn terminal_recapture(self) -> bool {
        matches!(self, Self::RetD | Self::RetX | Self::ShiRetX)
    }

    pub(super) fn root_retry(self) -> bool {
        matches!(self, Self::Retry2 | Self::Sweep)
    }
}

/// Whether promoting this type is loud. `shi` also admits the Shitennou.
pub(crate) fn promotion_type(pt: PieceType, shi: bool) -> bool {
    (shi && pt == PieceType::ChariotSoldier) || promotes_into_big_piece(pt)
}

/// Additional q ply only at the normal horizon. No TT entry at this node,
/// no unrelated captures, and no further extensions along the same line.
pub(super) fn recapture(
    state: &mut GameState,
    weights: &EvalWeights,
    target: Position,
    stand_pat: i32,
    mut alpha: i32,
    beta: i32,
    ctx: &mut SearchContext,
) -> i32 {
    if stand_pat >= beta {
        return stand_pat;
    }
    alpha = alpha.max(stand_pat);
    let Some(piece) = state.get_board().get_piece(target) else {
        return stand_pat;
    };
    if piece.color == state.get_current_turn()
        || material_piece_value(&piece, weights) < capture_floor(weights)
    {
        return stand_pat;
    }
    let mut best = stand_pat;
    let parent = ctx.ply;
    let direct = ctx.experiments.trial == SearchTrial::RetD;
    let mut extended = false;
    for mv in generate_captures_hitting_square(state, target) {
        if direct && mv.to != target {
            continue;
        }
        if ctx.timed_out() {
            break;
        }
        let landing = mv.to;
        let Some(undo) = state.make_move_for_search_with_weights(mv, weights) else {
            continue;
        };
        if !extended {
            ctx.experiments.recapture_extensions += 1;
            extended = true;
        }
        ctx.experiments.recapture_spent = true;
        ctx.ply = parent + 1;
        ctx.q_caps_searched += 1;
        let score = -quiesce_impl(
            state,
            weights,
            0,
            -beta,
            -alpha,
            Some(landing),
            true,
            false,
            ctx,
        );
        state.unmake_move_for_search(undo);
        ctx.ply = parent;
        ctx.experiments.recapture_spent = false;
        ctx.q_depth_left = 0;
        if ctx.abort {
            break;
        }
        best = best.max(score);
        if best >= beta {
            break;
        }
        alpha = alpha.max(best);
    }
    best
}

/// Search at most two rejected root captures. Compute the shortlist once per
/// root, so aspiration retries and iterative deepening can reuse it.
pub(super) fn root_retries(
    state: &GameState,
    weights: &EvalWeights,
    moves: &[Move],
    proven_check: Option<&Move>,
    ctx: &mut SearchContext,
) -> Vec<Move> {
    let mut cache = LandingAttackCache::new();
    let mut candidates = Vec::new();
    for mv in moves {
        if ctx.timed_out() {
            return Vec::new();
        }
        if proven_check == Some(mv)
            || !move_captures_enemy(state, mv)
            || !capture_hangs_high_value_piece(state, weights, mv, true, &mut cache)
        {
            continue;
        }
        let (enemy, own, kind) = capture_exchange_kind(state, weights, mv);
        if ctx.experiments.trial == SearchTrial::Sweep && !matches!(kind, CaptureKind::PathClear) {
            continue;
        }
        candidates.push((enemy - own, mv));
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    let sweep = ctx.experiments.trial == SearchTrial::Sweep;
    candidates
        .into_iter()
        .take_while(|_| !ctx.timed_out())
        .filter(|(_, mv)| !sweep || opens_attack(state, mv))
        .take(2)
        .map(|(_, mv)| mv.clone())
        .collect()
}

/// Compare individual surviving attackers. A target that was already attacked
/// by another piece may have gained an additional attacker from the clearance.
fn opens_attack(state: &GameState, mv: &Move) -> bool {
    use crate::board::is_position_attacked_by_pieces;
    use crate::move_simulation::{move_to_delta, VirtualBoard};
    let board = state.get_board();
    let us = state.get_current_turn();
    let mover = board.get_piece(mv.from).expect("legal root move");
    let delta = move_to_delta(board, mv, &mover);
    if delta
        .pieces_removed
        .iter()
        .filter(|(_, p)| p.color == us)
        .count()
        < 2
    {
        return false;
    }
    let after = VirtualBoard::new(board, delta);
    for target in board.pieces_by_color(us.opposite()) {
        let royal = target.piece_type.is_royal();
        if !(royal || is_big_piece(target.piece_type) || target.piece_type == PieceType::Shitennou)
            || after
                .get_piece(target.position)
                .is_none_or(|p| p.color == us)
        {
            continue;
        }
        for p in board.pieces_by_color(us) {
            if p.position == mv.from || after.get_piece(p.position).is_none() {
                continue;
            }
            let one = std::slice::from_ref(p);
            if is_position_attacked_by_pieces(&after, target.position, one, royal)
                && !is_position_attacked_by_pieces(board, target.position, one, royal)
            {
                return true;
            }
        }
    }
    false
}
