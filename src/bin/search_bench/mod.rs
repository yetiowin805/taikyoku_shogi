//! Common positions, command-line limits and timing for the two search probes.
use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;
use taikyoku_shogi::game_state::{GameState, Move};
use taikyoku_shogi::piece::{Color, PieceType};
use taikyoku_shogi::position::Position;

pub fn nodes_per_second(nodes: u64, elapsed: Duration) -> u128 {
    (u128::from(nodes) * 1_000_000_000)
        .checked_div(elapsed.as_nanos())
        .unwrap_or(0)
}

#[derive(Default)]
pub struct Options<'a> {
    pub depth: Option<u32>,
    pub time_ms: Option<u64>,
    pub only: Option<&'a str>,
}

impl<'a> Options<'a> {
    pub fn set(&mut self, arg: &'a str) -> Result<(), String> {
        match arg.split_once('=') {
            Some(("--depth", s)) if self.depth.is_none() => {
                self.depth = Some(
                    s.parse::<NonZeroU32>()
                        .map_err(|_| format!("invalid depth: {s}"))?
                        .get(),
                );
            }
            Some(("--time-ms", s)) if self.time_ms.is_none() => {
                self.time_ms = Some(
                    s.parse::<NonZeroU64>()
                        .map_err(|_| format!("invalid time limit: {s}"))?
                        .get(),
                );
            }
            Some(("--only", s)) if self.only.is_none() && !s.is_empty() => self.only = Some(s),
            _ => return Err(format!("unknown, malformed or repeated argument: {arg}")),
        }
        Ok(())
    }
}

pub fn opening() -> GameState {
    let mut state = GameState::new();
    state.setup_initial_position();
    state
}

pub fn pawn_midgame() -> GameState {
    let mut state = opening();
    for file in [4u8, 8, 12, 16, 20, 24, 28] {
        for &(from_rank, to_rank, color) in
            &[(10u8, 11u8, Color::Black), (25u8, 24u8, Color::White)]
        {
            state.set_current_turn(color);
            let from = Position::new(file, from_rank).unwrap();
            let to = Position::new(file, to_rank).unwrap();
            if state.get_board().get_piece(from).map(|p| p.piece_type) == Some(PieceType::Pawn)
                && state.get_board().get_piece(to).is_none()
            {
                state
                    .make_move_for_search(Move::new(from, to))
                    .expect("fixture pawn move");
            }
        }
    }
    state.set_current_turn(Color::Black);
    state
}
