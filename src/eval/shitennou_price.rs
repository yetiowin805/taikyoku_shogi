//! Royal attack study, #373. A Shitennou is worth more against a last royal than against two.
//!
//! The piece table holds one price for both. This moves the strategic score only: exchanges
//! and pruning keep the table's price.
use serde::{Deserialize, Serialize};

const LIMIT: i16 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShitennouPrice {
    /// Points for owning any Shitennou while the enemy is on its last royal.
    pub last: i16,
    /// Points for each Shitennou while the enemy has a spare royal. Usually negative.
    pub spare: i16,
}

impl ShitennouPrice {
    pub(super) fn validate(self) -> Result<(), String> {
        if [self.last, self.spare]
            .iter()
            .any(|x| !(-LIMIT..=LIMIT).contains(x))
        {
            return Err(format!("Shitennou prices must stay within {LIMIT} points"));
        }
        Ok(())
    }

    /// Black's points minus White's. Both counts are indexed by owner, Black first.
    pub(super) fn score(self, shitennou: [u16; 2], royals: [u16; 2]) -> f32 {
        let side = |own: usize| match (shitennou[own], royals[1 - own]) {
            (0, _) | (_, 0) => 0,
            (_, 1) => i32::from(self.last),
            (n, _) => i32::from(self.spare) * i32::from(n),
        };
        (side(0) - side(1)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{EvalInc, EvalWeights};
    use crate::game_state::GameState;
    use crate::piece::{Color, Piece, PieceType};
    use crate::position::Position;

    #[test]
    fn price_follows_the_enemy_royals_and_survives_undo() {
        let at = |f, r| Position::new(f, r).unwrap();
        let mut state = GameState::new();
        for (kind, color, square) in [
            (PieceType::King, Color::Black, at(0, 0)),
            (PieceType::Shitennou, Color::Black, at(10, 10)),
            (PieceType::King, Color::White, at(30, 35)),
            (PieceType::CrownPrince, Color::White, at(10, 20)),
        ] {
            state.place_piece(Piece::new(kind, color, square));
        }
        state.set_current_turn(Color::Black);
        let mut w = EvalWeights::seed();
        let parent = w.clone();
        w.shitennou_price = Some(ShitennouPrice {
            last: 600,
            spare: -300,
        });
        // What the price adds, on kept sums and on a fresh walk of the board.
        let added = |state: &GameState| {
            let fresh = EvalInc::from_board(state.get_board(), &w);
            let kept = state.eval_inc().unwrap();
            assert_eq!(kept.shitennou, fresh.shitennou);
            let with = kept.neural_baseline(state.get_board(), &w);
            with - kept.neural_baseline(state.get_board(), &parent)
        };
        state.ensure_eval_inc(&w);
        assert_eq!(added(&state), -300.);
        let take = state
            .generate_legal_moves()
            .into_iter()
            .find(|m| m.from == at(10, 10) && m.to == at(10, 20))
            .unwrap();
        let undo = state.make_move_for_search_with_weights(take, &w).unwrap();
        assert_eq!(added(&state), 600.);
        state.unmake_move_for_search(undo);
        assert_eq!(added(&state), -300.);
    }
}
