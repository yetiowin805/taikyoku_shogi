//! Royal attack study, #373. A Shitennou is worth more against a last royal than against two.
//!
//! The same holds for the Chariot Soldier that promotes to one. The piece table holds one price
//! for both cases. This moves the strategic score only: exchanges and pruning keep the table's price.
use crate::piece::PieceType;
use serde::{Deserialize, Serialize};

const LIMIT: i16 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShitennouPrice {
    /// Points for owning any Shitennou while the enemy is on its last royal.
    pub last: i16,
    /// Points for each Shitennou while the enemy has a spare royal. Usually negative.
    pub spare: i16,
    /// Points for each Chariot Soldier while the enemy is on its last royal.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub soldier: i16,
}

fn is_zero(x: &i16) -> bool {
    *x == 0
}

/// Pieces with a conditional price. Each count is indexed by owner, Black first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Counts {
    shitennou: [u16; 2],
    soldiers: [u16; 2],
}

impl Counts {
    fn of(&mut self, kind: PieceType) -> Option<&mut [u16; 2]> {
        match kind {
            PieceType::Shitennou => Some(&mut self.shitennou),
            PieceType::ChariotSoldier => Some(&mut self.soldiers),
            _ => None,
        }
    }

    pub(super) fn add(&mut self, kind: PieceType, owner: usize) {
        if let Some(n) = self.of(kind) {
            n[owner] += 1;
        }
    }

    pub(super) fn sub(&mut self, kind: PieceType, owner: usize) {
        if let Some(n) = self.of(kind) {
            n[owner] -= 1;
        }
    }
}

impl ShitennouPrice {
    pub(super) fn validate(self) -> Result<(), String> {
        if [self.last, self.spare, self.soldier]
            .iter()
            .any(|x| !(-LIMIT..=LIMIT).contains(x))
        {
            return Err(format!("Shitennou prices must stay within {LIMIT} points"));
        }
        Ok(())
    }

    /// Black's points minus White's. `royals` is indexed by owner, Black first.
    pub(super) fn score(self, counts: Counts, royals: [u16; 2]) -> f32 {
        let side = |own: usize| {
            let hunters = i32::from(counts.shitennou[own]);
            match royals[1 - own] {
                0 => 0,
                1 => {
                    i32::from(self.last) * hunters.min(1)
                        + i32::from(self.soldier) * i32::from(counts.soldiers[own])
                }
                _ => i32::from(self.spare) * hunters,
            }
        };
        (side(0) - side(1)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{EvalInc, EvalWeights};
    use crate::game_state::GameState;
    use crate::piece::{Color, Piece};
    use crate::position::Position;

    #[test]
    fn price_follows_the_enemy_royals_and_survives_undo() {
        let at = |f, r| Position::new(f, r).unwrap();
        let mut state = GameState::new();
        for (kind, color, square) in [
            (PieceType::King, Color::Black, at(0, 0)),
            (PieceType::Shitennou, Color::Black, at(10, 10)),
            (PieceType::ChariotSoldier, Color::Black, at(20, 5)),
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
            soldier: 200,
        });
        // What the price adds, on kept sums and on a fresh walk of the board.
        let added = |state: &GameState| {
            let fresh = EvalInc::from_board(state.get_board(), &w);
            let kept = state.eval_inc().unwrap();
            assert_eq!(kept.priced, fresh.priced);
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
        assert_eq!(added(&state), 800.);
        state.unmake_move_for_search(undo);
        assert_eq!(added(&state), -300.);
    }
}
