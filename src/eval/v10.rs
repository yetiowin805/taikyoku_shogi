//! V10 pricing and v8x5 guidance experiments on the frozen P01 parents.
//! Count the phase-sensitive pieces incrementally, then price them at the current density.
use super::{color_idx, EvalWeights};
use crate::board::Board;
use crate::piece::{Color, Piece, PieceType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trial {
    Prince,
    PrincePhase,
    HookOpening,
    Walk20,
    Walk40,
    Walk80,
    WalkQuadratic,
    WalkMajor,
    WalkChariot,
    OrderOnly,
    P03,
    P10,
    Walk40P10,
    // v10_experiments: conventional search on the same three P01 parents.
    ChariotP10,
    QuadraticP10,
    ChariotQuadraticP10,
    ChariotHalfP10,
    GeneralsP10,
    SerpentP10,
    Walk40P03,
    BlockP10,
    DenseP10,
}

impl Trial {
    pub fn residual_multiplier(self) -> f32 {
        match self {
            Self::P03 | Self::Walk40P03 => 3.,
            Self::P10
            | Self::Walk40P10
            | Self::ChariotP10
            | Self::QuadraticP10
            | Self::ChariotQuadraticP10
            | Self::ChariotHalfP10
            | Self::GeneralsP10
            | Self::SerpentP10
            | Self::BlockP10
            | Self::DenseP10 => 10.,
            _ => 1.,
        }
    }

    // The walking trials measure progress from the normal starting rank. A
    // promoted piece cannot promote again, even if it has a walker's identity.
    pub fn credit(self, p: &Piece, rank: u8, weights: &EvalWeights) -> i32 {
        use PieceType::*;
        if p.is_promoted {
            return 0;
        }
        let home = match p.piece_type {
            PoisonousSerpent | FireGeneral | WaterGeneral => 5,
            OldKite => 2,
            ChariotSoldier
                if matches!(
                    self,
                    Self::WalkChariot
                        | Self::ChariotP10
                        | Self::ChariotQuadraticP10
                        | Self::ChariotHalfP10
                ) =>
            {
                8
            }
            DrunkenElephant if self != Self::WalkMajor => 1,
            WesternBarbarian if self != Self::WalkMajor => 6,
            FierceEagle if self != Self::WalkMajor => 5,
            _ => return 0,
        };
        let rank = if p.color == Color::Black {
            rank
        } else {
            35 - rank
        };
        let progress = f32::from(rank.min(25).saturating_sub(home)) / f32::from(25 - home);
        let gain = weights.piece_value(p.piece_type.promotes_to().unwrap())
            - weights.piece_value(p.piece_type);
        let fraction = match self {
            Self::Walk20 => 0.2,
            Self::Walk80 => 0.8,
            Self::WalkQuadratic | Self::QuadraticP10 | Self::ChariotQuadraticP10 => 0.4 * progress,
            Self::ChariotHalfP10 if p.piece_type == ChariotSoldier => 0.2,
            Self::GeneralsP10 if matches!(p.piece_type, FireGeneral | WaterGeneral) => 0.6,
            Self::SerpentP10 if p.piece_type == PoisonousSerpent => 0.2,
            _ => 0.4,
        };
        (gain * fraction * progress).round() as i32
    }

    pub(super) fn contribution(self, p: &Piece, w: &EvalWeights) -> i32 {
        match self {
            Self::Prince | Self::PrincePhase => i32::from(p.piece_type == PieceType::CrownPrince),
            Self::HookOpening => i32::from(p.piece_type == PieceType::HookMover),
            Self::P03 | Self::P10 | Self::OrderOnly => 0,
            _ => self.credit(p, p.position.rank(), w),
        }
    }

    // Occupancy can change without the walker moving. Only BLOCK pays for
    // this board-dependent correction. A forward capture is an available move.
    fn blocked_credit(board: &Board, color: Color, w: &EvalWeights) -> i32 {
        let dy = if color == Color::Black { 1 } else { -1 };
        board
            .pieces_by_color(color)
            .iter()
            .map(|p| {
                let credit = Self::Walk40.contribution(p, w);
                if credit == 0 {
                    return 0;
                }
                // All W40 walkers step diagonally forward. Only the Old Kite
                // lacks a straight step. Longer paths require a clear first step.
                let blocked = |dx| {
                    p.position
                        .offset(dx, dy)
                        .is_none_or(|pos| board.has_piece_of_color(pos, color))
                };
                if (p.piece_type == PieceType::OldKite || blocked(0)) && blocked(-1) && blocked(1) {
                    credit
                } else {
                    0
                }
            })
            .sum()
    }

    pub(super) fn score(self, board: &Board, w: &EvalWeights, sums: [i32; 2]) -> f32 {
        let count = || {
            (board.pieces_by_color(Color::Black).len() + board.pieces_by_color(Color::White).len())
                as f32
        };
        match self {
            Self::Prince | Self::PrincePhase => {
                let value = if self == Self::Prince {
                    900.
                } else {
                    450. + 450. * ((count() - 350.) / 270.).clamp(0., 1.)
                };
                let spare =
                    |c| sums[color_idx(c)].min(i32::from(board.royal_count(c).saturating_sub(1)));
                (spare(Color::Black) - spare(Color::White)) as f32
                    * (value - w.piece_value(PieceType::CrownPrince))
            }
            Self::BlockP10 => {
                let penalty = Self::blocked_credit(board, Color::Black, w)
                    - Self::blocked_credit(board, Color::White, w);
                (sums[0] - sums[1]) as f32 - 0.5 * penalty as f32
            }
            Self::DenseP10 => {
                // 402 pieces per side initially. Full credit at half material by count.
                let scale = (1.5 - count() / 804.).clamp(0.5, 1.);
                (sums[0] - sums[1]) as f32 * scale
            }
            Self::HookOpening => {
                let fraction = ((count() - 500.) / 200.).clamp(0., 1.);
                (sums[1] - sums[0]) as f32 * 0.25 * fraction * w.piece_value(PieceType::HookMover)
            }
            _ => (sums[0] - sums[1]) as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{apply_search_make_eval_inc, EvalInc};
    use crate::position::Position;

    #[test]
    fn walker_progress_is_symmetric_and_removed_on_promotion() {
        let mut w = EvalWeights::seed();
        w.v10 = Some(Trial::Walk40);
        w.piece.insert(PieceType::FireGeneral, 10.);
        w.piece.insert(PieceType::GreatGeneral, 1010.);
        w.rebuild_piece_value_table();
        let mut board = Board::new();
        let black = Piece::new(
            PieceType::FireGeneral,
            Color::Black,
            Position::new(1, 23).unwrap(),
        );
        let white = Piece::new(
            PieceType::FireGeneral,
            Color::White,
            Position::new(1, 12).unwrap(),
        );
        board.place_piece(black);
        board.place_piece(white);
        let mut inc = EvalInc::from_board(&board, &w);
        assert_eq!(inc.v10, [360, 360]);
        let mut promoted = black;
        promoted.position = Position::new(1, 26).unwrap();
        promoted.promote();
        board.remove_piece(black.position);
        board.place_piece(promoted);
        apply_search_make_eval_inc(&mut inc, &w, &black, &[], Some(&promoted));
        assert_eq!(inc.v10, [0, 360]);
        assert_eq!(inc.v10, EvalInc::from_board(&board, &w).v10);
        assert_eq!(Trial::OrderOnly.contribution(&white, &w), 0);
    }
}
