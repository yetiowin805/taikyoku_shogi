//! Move-level capture queries for ordering, pruning and quiescence.
//! These describe a move on the current board, independent of search policy.

use crate::eval::{material_piece_value, EvalWeights};
use crate::game_state::{GameState, Move};
use crate::movement::MovementConfig;
use crate::piece::Piece;
use crate::position::Position;

/// How a capture removes material (drives PathAware hang / taper rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CaptureKind {
    /// Single-square enemy take (no path clears / multi-leg).
    SimpleTake,
    /// Capturing-range path edit (may clear many squares).
    PathClear,
    /// Two-step or FreeEagle multi-leg.
    MultiLeg,
}

/// True if `mv` captures enemy material, including a capture-and-return route.
pub fn move_captures_enemy(state: &GameState, mv: &Move) -> bool {
    state
        .get_board()
        .get_piece(mv.from)
        .is_some_and(|piece| state.move_captures_enemy_piece(&piece, mv))
}

/// The landing counts for any capture ending there. Other squares must
/// contain an enemy taken on an intermediate leg or a clearing ray.
pub(crate) fn capture_hits_square(state: &GameState, mv: &Move, sq: Position) -> bool {
    if mv.to == sq {
        return move_captures_enemy(state, mv);
    }
    let board = state.get_board();
    let Some(piece) = board.get_piece(mv.from) else {
        return false;
    };
    if !board.has_piece_of_color(sq, piece.color.opposite()) {
        return false;
    }
    if let Some(path) = mv.free_eagle_path() {
        return path.contains(&sq);
    }
    mv.intermediate() == Some(sq)
        || (square_on_capture_path(mv.from, mv.to, sq)
            && MovementConfig::uses_capturing_range(&piece, mv.from, mv.to))
}

/// Enemy material taken and own material destroyed, before any reply.
pub(crate) fn capture_material_exchange(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
) -> (f32, f32) {
    let (enemy, own, _) = capture_exchange_kind(state, weights, mv);
    (enemy, own)
}

/// Count each victim once, in landing-first order to preserve floating-point sums.
pub(super) fn capture_exchange_kind(
    state: &GameState,
    weights: &EvalWeights,
    mv: &Move,
) -> (f32, f32, CaptureKind) {
    let mut kind = if mv.is_two_step() || mv.is_free_eagle() {
        CaptureKind::MultiLeg
    } else {
        CaptureKind::SimpleTake
    };
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return (0.0, 0.0, kind);
    };
    let mut enemy = 0.0;
    let mut own = 0.0;
    let mut take = |piece: Piece| {
        let total = if piece.color == mover.color {
            &mut own
        } else {
            &mut enemy
        };
        *total += material_piece_value(&piece, weights);
    };
    // The mover leaves its origin, so a return there takes nothing.
    let mut take_at = |pos| {
        if pos != mv.from {
            if let Some(piece) = board.get_piece(pos) {
                take(piece);
            }
        }
    };

    take_at(mv.to);
    if let Some(via) = mv.intermediate() {
        take_at(via);
    }
    if let Some(path) = mv.free_eagle_path() {
        for (index, &pos) in path.iter().enumerate().skip(1) {
            if pos != mv.to && !path[1..index].contains(&pos) {
                take_at(pos);
            }
        }
    } else if MovementConfig::uses_capturing_range(&mover, mv.from, mv.to) {
        for piece in board.pieces_between(mv.from, mv.to) {
            take(piece);
            if kind == CaptureKind::SimpleTake {
                kind = CaptureKind::PathClear;
            }
        }
    }
    (enemy, own, kind)
}

/// True if this capture is a capturing-range path clear or multi-leg (FE / two-step).
/// Cheap structural check — no piece-value walk.
pub(super) fn quiesce_move_looks_path_or_multileg(state: &GameState, mv: &Move) -> bool {
    if mv.is_two_step() || mv.is_free_eagle() {
        return true;
    }
    let board = state.get_board();
    let Some(piece) = board.get_piece(mv.from) else {
        return false;
    };
    if !MovementConfig::uses_capturing_range(&piece, mv.from, mv.to) {
        return false;
    }
    board.pieces_between(mv.from, mv.to).next().is_some()
}

/// Membership in the existing path iterator, excluding the origin. For an
/// off-ray destination that iterator stops when either varying axis passes it;
/// preserve that behavior rather than requiring a valid straight move here.
pub(super) fn square_on_capture_path(from: Position, to: Position, square: Position) -> bool {
    let file = i16::from(square.file()) - i16::from(from.file());
    let rank = i16::from(square.rank()) - i16::from(from.rank());
    let step = file.abs().max(rank.abs());
    if step == 0 {
        return false;
    }
    let df = i16::from(to.file()) - i16::from(from.file());
    let dr = i16::from(to.rank()) - i16::from(from.rank());
    file == df.signum() * step
        && rank == dr.signum() * step
        && (df == 0 || step <= df.abs())
        && (dr == 0 || step <= dr.abs())
}

pub(super) fn captured_enemy_royal_count(state: &GameState, mv: &Move) -> usize {
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return 0;
    };
    let royals = board.royal_squares(mover.color.opposite());
    if royals.is_empty() {
        return 0;
    }
    let free_eagle_path = mv.free_eagle_path();
    // Few moves pass a royal, so look at the geometry first.
    let sweeps = |square| {
        square_on_capture_path(mv.from, mv.to, square)
            && MovementConfig::uses_capturing_range(&mover, mv.from, mv.to)
    };
    royals
        .iter()
        .filter(|&&square| {
            square == mv.to
                || mv.intermediate() == Some(square)
                || free_eagle_path.map_or_else(
                    || sweeps(square),
                    |path| path.contains(&square),
                )
        })
        .take(4)
        .count()
}

#[cfg(test)]
pub(super) fn captured_enemy_royal_count_full_walk(state: &GameState, mv: &Move) -> usize {
    let board = state.get_board();
    let Some(mover) = board.get_piece(mv.from) else {
        return 0;
    };
    let them = mover.color.opposite();
    let enemy_royal = |pos: Position| {
        board
            .get_piece(pos)
            .is_some_and(|p| p.color == them && p.piece_type.is_royal())
    };
    let mut n = 0usize;
    let mut seen = [None; 4];
    let mut add = |pos: Position| {
        if enemy_royal(pos) && !seen[..n].contains(&Some(pos)) && n < seen.len() {
            seen[n] = Some(pos);
            n += 1;
        }
    };
    add(mv.to);
    if let Some(inter) = mv.intermediate() {
        add(inter);
    }
    if let Some(path) = mv.free_eagle_path() {
        for &pos in path {
            add(pos);
        }
    } else if MovementConfig::uses_capturing_range(&mover, mv.from, mv.to) {
        for pos in crate::path_utils::path_positions(mv.from, mv.to) {
            if pos != mv.from && pos != mv.to {
                add(pos);
            }
        }
    }
    n
}
