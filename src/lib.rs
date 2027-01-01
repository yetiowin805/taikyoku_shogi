/// Move generation makes many short-lived lists, which the system allocator
/// serves noticeably slower. Every program that uses this library shares it.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub mod alphabeta_player;
pub mod attack_utils;
pub mod board;
pub mod board_position;
pub mod debug_tool;
pub mod eval;
pub mod external_player;
mod fast_hash;
pub mod game_history;
pub mod game_state;
pub mod minimal_intelligence_player;
pub mod move_simulation;
pub mod movement;
pub mod notation;
pub mod opening_book;
pub mod parity;
pub mod path_utils;
pub mod piece;
pub mod player;
pub mod position;
#[cfg(feature = "search-profile")]
pub mod profile_timers;
pub mod random_player;
pub mod royal_capture_player;
pub mod search;
pub mod server;
pub mod session_api;
pub mod tengu_attack;
pub mod think_loop;
pub mod training;
pub mod uci;
pub mod zobrist;

#[cfg(test)]
pub(crate) mod test_support;

pub mod nnue;
