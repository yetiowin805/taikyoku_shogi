//! Experiment `development_denial_20261231`: credit for an intact front line, and less for walking.
//!
//! Delete this, or its opt-in, when the tournament decides the experiment.
use super::{v10::Trial, EvalWeights};
use crate::piece::{Color, Piece, PieceType};
use serde::{Deserialize, Serialize};

const LIMIT: i16 = 200;

/// Points for each unpromoted piece by its rank, counted from 0 at its own back rank. Light pieces
/// are priced 12 to 60 and medium ones 60 to 300. Royals and the walkers get none.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formation {
    /// Light pieces on ranks 8 to 10, where most of the front line starts.
    pub light_front: i16,
    /// Medium pieces on ranks 8 to 10.
    pub medium_front: i16,
    /// Medium pieces on ranks 11 to 13.
    pub medium_next: i16,
    /// Share of the walking credit that is taken away.
    pub walk_cut: f32,
}

impl Formation {
    pub(super) fn validate(self, trial: Option<Trial>) -> Result<(), String> {
        // Other v10 trials scale the sum these points are added to.
        if trial != Some(Trial::Walk40P10) {
            return Err("formation requires a walk40_p10 agent".into());
        }
        if ![self.light_front, self.medium_front, self.medium_next]
            .iter()
            .all(|x| (0..=LIMIT).contains(x))
            || !(0.0..=1.0).contains(&self.walk_cut)
        {
            return Err(format!(
                "formation points must be 0 to {LIMIT} and walk_cut 0 to 1"
            ));
        }
        Ok(())
    }

    /// Points for one piece, given its full walking credit.
    pub(super) fn points(self, p: &Piece, credit: i32, weights: &EvalWeights) -> i32 {
        if p.is_promoted {
            return 0;
        }
        if walks(p.piece_type) {
            return -(self.walk_cut * credit as f32).round() as i32;
        }
        let rank = if p.color == Color::Black {
            p.position.rank()
        } else {
            35 - p.position.rank()
        };
        if !(8..=13).contains(&rank) || p.piece_type.is_royal() {
            return 0;
        }
        let price = weights.piece_value(p.piece_type);
        i32::from(match (rank <= 10, price) {
            (true, v) if (12. ..60.).contains(&v) => self.light_front,
            (true, v) if (60. ..300.).contains(&v) => self.medium_front,
            (false, v) if (60. ..300.).contains(&v) => self.medium_next,
            _ => 0,
        })
    }
}

/// Pieces that earn credit for walking to their promotion.
pub(super) fn walks(kind: PieceType) -> bool {
    use PieceType::*;
    matches!(
        kind,
        PoisonousSerpent
            | FireGeneral
            | WaterGeneral
            | OldKite
            | DrunkenElephant
            | WesternBarbarian
            | FierceEagle
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        board::Board,
        eval::{apply_search_make_eval_inc, EvalInc},
        position::Position,
    };

    fn weights() -> EvalWeights {
        let mut w = EvalWeights::seed();
        w.v10 = Some(Trial::Walk40P10);
        for (kind, price) in [
            (PieceType::Pawn, 1.),
            (PieceType::OxSoldier, 30.),
            (PieceType::ChariotSoldier, 90.),
            (PieceType::FireGeneral, 10.),
            (PieceType::GreatGeneral, 1010.),
        ] {
            w.piece.insert(kind, price);
        }
        w.rebuild_piece_value_table();
        w.formation = Some(Formation {
            light_front: 30,
            medium_front: 15,
            medium_next: 12,
            walk_cut: 0.5,
        });
        w
    }

    #[test]
    fn points_depend_on_price_and_rank_for_both_colors() {
        let w = weights();
        let cases = [
            (PieceType::OxSoldier, 9, 30),
            (PieceType::OxSoldier, 7, 0),
            (PieceType::OxSoldier, 11, 0),
            (PieceType::ChariotSoldier, 10, 15),
            (PieceType::ChariotSoldier, 13, 12),
            (PieceType::Pawn, 9, 0),
        ];
        for (kind, rank, want) in cases {
            for (color, rank, own) in [(Color::Black, rank, 0), (Color::White, 35 - rank, 1)] {
                let mut board = Board::new();
                board.place_piece(Piece::new(kind, color, Position::new(5, rank).unwrap()));
                assert_eq!(
                    EvalInc::from_board(&board, &w).v10[own],
                    want,
                    "{kind:?} {rank}"
                );
            }
        }
    }

    #[test]
    fn walking_credit_is_cut_and_updates_match_a_fresh_count() {
        let w = weights();
        let at = |rank| Position::new(5, rank).unwrap();
        let mut board = Board::new();
        let walker = Piece::new(PieceType::FireGeneral, Color::Black, at(23));
        let soldier = Piece::new(PieceType::OxSoldier, Color::White, at(26));
        board.place_piece(walker);
        board.place_piece(soldier);
        let mut inc = EvalInc::from_board(&board, &w);
        // The full credit here is 360.
        assert_eq!(inc.v10, [180, 30]);
        // The walker takes the soldier and promotes.
        let mut after = walker;
        after.position = at(26);
        after.promote();
        board.remove_piece(at(23));
        board.remove_piece(at(26));
        board.place_piece(after);
        apply_search_make_eval_inc(&mut inc, &w, &walker, &[(at(26), soldier)], Some(&after));
        assert_eq!(inc.v10, [0, 0]);
        assert_eq!(inc.v10, EvalInc::from_board(&board, &w).v10);
    }
}
