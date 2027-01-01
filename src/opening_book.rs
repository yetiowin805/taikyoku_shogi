//! Moves prepared before the game. Experiment `overlooked_ideas_20270101`.
//!
//! Most tournament games start from the same position, where a long search finds better moves
//! than the clock allows. An agent with a book plays the stored move at once in a position it holds.
use crate::{
    game_state::{GameState, Move},
    notation::move_decode,
    zobrist::repetition_key,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Position keys, as hexadecimal, and the move to play there.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OpeningBook(BTreeMap<String, String>);

/// Pieces and side to move. Keys depend on the order of `PieceType`.
pub fn key(state: &GameState) -> String {
    format!("{:016x}", repetition_key(state))
}

impl OpeningBook {
    pub fn validate(&self) -> Result<(), String> {
        for (key, mv) in self.0.iter() {
            if key.len() != 16 || !key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                return Err(format!("opening_book: invalid position key {key:?}"));
            }
            move_decode(mv).map_err(|e| format!("opening_book: {e}"))?;
        }
        Ok(())
    }

    /// The stored move, if it is legal here.
    pub fn get(&self, state: &GameState) -> Option<Move> {
        let stored = move_decode(self.0.get(&key(state))?).ok()?;
        state
            .generate_legal_moves()
            .into_iter()
            .find(|mv| *mv == stored)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        alphabeta_player::AlphaBetaPlayer, eval::EvalWeights, notation::move_encode,
        search::SearchConfig,
    };

    fn book(entries: &[(String, &str)]) -> OpeningBook {
        let text: BTreeMap<_, _> = entries.iter().cloned().collect();
        serde_json::from_value(serde_json::to_value(text).unwrap()).unwrap()
    }

    #[test]
    fn plays_a_stored_move_only_in_its_position() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let config = SearchConfig {
            depth: 1,
            ..SearchConfig::default()
        };
        let searched = AlphaBetaPlayer::new(EvalWeights::seed(), config.clone())
            .choose_move_inner(&state)
            .unwrap();
        let other = state
            .generate_legal_moves()
            .into_iter()
            .find(|mv| *mv != searched)
            .unwrap();

        let mut weights = EvalWeights::seed();
        weights.opening_book = Some(book(&[(key(&state), &move_encode(&other))]));
        let player = AlphaBetaPlayer::new(weights, config);
        let (mv, note) = player.choose_move_annotated_inner(&state).unwrap();
        assert_eq!(mv, other);
        assert!(note.completed_depth.is_none() && note.eval.is_none());

        state.make_move(mv);
        let (_, note) = player.choose_move_annotated_inner(&state).unwrap();
        assert_eq!(note.completed_depth, Some(1));
    }

    #[test]
    fn rejects_broken_books_and_skips_illegal_moves() {
        let mut state = GameState::new();
        state.setup_initial_position();
        assert!(book(&[("xyz".into(), "0,0-1,1")]).validate().is_err());
        assert!(book(&[(key(&state), "nonsense")]).validate().is_err());
        let illegal = book(&[(key(&state), "0,0-20,20")]);
        assert!(illegal.validate().is_ok());
        assert!(illegal.get(&state).is_none());
    }
}
