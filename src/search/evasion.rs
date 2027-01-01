//! Necessary conditions only. The ordinary make/unmake still verifies every survivor.
use super::{capture_hits_square, GameState, Move, Position};
use crate::board::SquareSet;

/// One verified attacker is enough even in double check: every escape must stop it.
pub(super) struct Check {
    royal: Position,
    attacker: Position,
    /// Where a piece must land to get in the way.
    between: SquareSet,
}

impl Check {
    pub(super) fn find(state: &GameState) -> Option<Self> {
        let board = state.get_board();
        let us = state.get_current_turn();
        let them = us.opposite();
        let royal = board.single_royal(us)?;
        let attacker = board.line_attackers(royal, them).next().or_else(|| {
            // Resolve special movers with the same royal-specific rules as the check probe.
            board.probed_candidates(royal, them).copied().find(|piece| {
                crate::board::is_position_attacked_by_piece_iter(
                    board,
                    royal,
                    std::iter::once(piece),
                    true,
                )
            })
        })?;
        Some(Self {
            royal,
            attacker: attacker.position,
            between: board.squares_behind_check(&attacker, royal),
        })
    }

    /// Every move that may answer the check or take the last enemy royal.
    pub(super) fn moves(&self, state: &GameState) -> Vec<Move> {
        let royals = state
            .get_board()
            .royal_squares(state.get_current_turn().opposite());
        let marks = [&[self.attacker], royals].concat();
        let mut moves = state.generate_moves_helping(&marks, &self.between);
        moves.retain(|mv| {
            self.may_resolve(state, mv) || super::capture_takes_last_enemy_royal(state, mv)
        });
        moves
    }

    // Immediate wins (including multiple royal captures) have already been accepted.
    pub(super) fn may_resolve(&self, state: &GameState, mv: &Move) -> bool {
        mv.from == self.royal
            || self.between.contains(mv.to)
            || (mv.promoted && promotes_to_royal(state, mv))
            || capture_hits_square(state, mv, self.attacker)
    }
}

/// A second royal ends the danger. Any other promotion helps only by where it lands.
fn promotes_to_royal(state: &GameState, mv: &Move) -> bool {
    let piece = state.get_board().get_piece(mv.from);
    let kind = piece.and_then(|piece| piece.piece_type.promotes_to());
    kind.is_some_and(|kind| kind.is_royal())
}
