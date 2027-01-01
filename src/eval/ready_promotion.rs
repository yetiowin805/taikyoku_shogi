//! Experiment `development_denial_20261231`: count a promotion that is ready to play.
//!
//! The static score otherwise sees a promotion only once it has happened. Delete this, or its
//! opt-in, when the tournament decides the experiment.
use super::{v10::Trial, EvalWeights};
use crate::{
    board::Board,
    movement::{MovementConfig, MovementGenerator},
    piece::Color,
};
use serde::{Deserialize, Serialize};

/// Share of the gain paid for each side's best promotion onto an empty square the enemy does not
/// attack. Credit the piece already has for walking there is taken off.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadyPromotion {
    /// For the side to move, which can play it at once.
    pub mine: f32,
    /// Against the side to move, which may still stop it.
    pub his: f32,
}

impl ReadyPromotion {
    pub(super) fn validate(self) -> Result<(), String> {
        if [self.mine, self.his]
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
        {
            Ok(())
        } else {
            Err("ready_promotion shares must be between 0 and 1".into())
        }
    }

    /// Points for the side to move.
    pub(super) fn score(self, board: &Board, weights: &EvalWeights, stm: Color) -> i32 {
        let Some(trial) = weights.v10 else {
            return 0;
        };
        let side = |share: f32, color| {
            if share > 0. {
                best(share, board, weights, trial, color)
            } else {
                0.
            }
        };
        (side(self.mine, stm) - side(self.his, stm.opposite())).round() as i32
    }
}

fn best(share: f32, board: &Board, weights: &EvalWeights, trial: Trial, color: Color) -> f32 {
    let inside = |rank: u8| {
        if color == Color::Black {
            rank >= 25
        } else {
            rank <= 10
        }
    };
    let mut best = 0f32;
    for p in board.loud_promoters(color) {
        let Some(to) = p.piece_type.promotes_to() else {
            continue;
        };
        let gain = weights.piece_value(to) - weights.piece_value(p.piece_type);
        let pay = share * gain - trial.contribution(p, weights) as f32;
        // Nearly every piece stops at one of these two cheap tests.
        if pay <= best || !crate::search::piece_might_loud_promote(board, p, true) {
            continue;
        }
        let capabilities = &MovementConfig::for_piece(p).capabilities;
        let here = inside(p.position.rank());
        let safe = MovementGenerator::generate_targets(p, board, capabilities)
            .into_iter()
            .any(|q| {
                (here || inside(q.rank()))
                    // An attack query says nothing about a square its own side holds.
                    && board.is_empty(q)
                    && !board.is_position_attacked_by_color(q, color.opposite())
            });
        if safe {
            best = pay;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        piece::{Piece, PieceType},
        position::Position,
    };

    fn at(file: u8, rank: u8) -> Position {
        Position::new(file, rank).unwrap()
    }

    #[test]
    fn pays_either_side_only_for_a_safe_promotion() {
        let mut w = EvalWeights::seed();
        w.v10 = Some(Trial::Walk40P10);
        w.piece.insert(PieceType::FreeKing, 700.);
        w.piece.insert(PieceType::GreatGeneral, 900.);
        w.rebuild_piece_value_table();
        let term = ReadyPromotion {
            mine: 0.5,
            his: 0.25,
        };
        let mut board = Board::new();
        board.place_piece(Piece::new(PieceType::FreeKing, Color::Black, at(4, 20)));
        assert_eq!(term.score(&board, &w, Color::Black), 100);
        assert_eq!(term.score(&board, &w, Color::White), -50);

        // The same piece for White, turned around.
        let mut turned = Board::new();
        turned.place_piece(Piece::new(PieceType::FreeKing, Color::White, at(31, 15)));
        assert_eq!(term.score(&turned, &w, Color::White), 100);

        // Shut in by its own pieces, it has nothing ready.
        for dx in -1..=1i8 {
            for dy in -1..=1i8 {
                if (dx, dy) != (0, 0) {
                    let q = at(4, 20).offset(dx, dy).unwrap();
                    board.place_piece(Piece::new(PieceType::Pawn, Color::Black, q));
                }
            }
        }
        assert_eq!(term.score(&board, &w, Color::Black), 0);
    }

    #[test]
    fn an_attacked_landing_earns_nothing() {
        let mut w = EvalWeights::seed();
        w.v10 = Some(Trial::Walk40P10);
        w.piece.insert(PieceType::ChariotSoldier, 100.);
        w.piece.insert(PieceType::Shitennou, 600.);
        w.rebuild_piece_value_table();
        let term = ReadyPromotion { mine: 0.5, his: 0. };
        let mut board = Board::new();
        board.place_piece(Piece::new(
            PieceType::ChariotSoldier,
            Color::Black,
            at(18, 24),
        ));
        assert_eq!(term.score(&board, &w, Color::Black), 250);
        // White rooks cover every rank of the zone.
        for rank in 25..36 {
            board.place_piece(Piece::new(PieceType::Rook, Color::White, at(0, rank)));
            board.place_piece(Piece::new(PieceType::Rook, Color::White, at(35, rank)));
        }
        assert_eq!(term.score(&board, &w, Color::Black), 0);
    }
}
