//! Persistent one-move search I/O for historical / current binaries.
//!
//! Protocol (one command per line):
//! ```text
//! position fen <TSFEN1 ...>
//! position startpos
//! go depth N time_ms M model PATH
//! quit
//! ```
//! Replies `bestmove <encoded>`, or `bestmove (none)` if there is no legal move
//! or a command could not be read (stderr says why).

use crate::alphabeta_player::AlphaBetaPlayer;
use crate::game_state::GameState;
use crate::notation::{move_encode, tsfen_decode};
use crate::player::AgentOptions;
use std::io::{self, BufRead, Write};

pub fn run_think_loop() {
    // A closed pipe means that the controlling process is gone.
    let _ = think_loop(io::stdin().lock(), io::stdout().lock());
}

fn think_loop(input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    let mut start = GameState::new();
    start.setup_initial_position();
    // An unreadable position clears the previous one, so that `go` cannot answer
    // for a position nobody asked about.
    let mut state = Ok(start);
    let mut limits = GoLimits::default();

    for line in input.lines() {
        let line = line?;
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.first().copied() {
            None => continue,
            Some("quit") => break,
            Some("isready") => writeln!(out, "readyok")?,
            Some("position") => {
                state = read_position(&parts[1..]);
                if let Err(e) = &state {
                    eprintln!("info string position error: {e}");
                }
            }
            Some("go") => {
                let reply = limits.update(&parts[1..]).and_then(|()| {
                    let state = state
                        .as_ref()
                        .map_err(|e| format!("no valid position: {e}"))?;
                    search_bestmove(state, limits.depth, limits.time_ms, limits.model.as_deref())
                });
                match reply {
                    Ok(tok) => writeln!(out, "bestmove {tok}")?,
                    Err(e) => {
                        eprintln!("info string search error: {e}");
                        writeln!(out, "bestmove (none)")?;
                    }
                }
            }
            Some(_) => {}
        }
        out.flush()?;
    }
    Ok(())
}

fn read_position(args: &[&str]) -> Result<GameState, String> {
    match args {
        ["startpos", ..] => {
            let mut state = GameState::new();
            state.setup_initial_position();
            Ok(state)
        }
        ["fen", fen @ ..] => tsfen_decode(&fen.join(" ")).and_then(|pos| pos.to_state()),
        _ => Err("expected startpos or fen".into()),
    }
}

/// Settings of earlier `go` commands stay in force until replaced.
#[derive(Default)]
struct GoLimits {
    depth: Option<u32>,
    time_ms: Option<u64>,
    model: Option<String>,
}

impl GoLimits {
    fn update(&mut self, args: &[&str]) -> Result<(), String> {
        fn value<T: std::str::FromStr>(name: &str, text: Option<&&str>) -> Result<T, String> {
            text.and_then(|text| text.parse().ok())
                .ok_or_else(|| format!("{name} needs a valid value"))
        }
        let mut args = args.iter();
        while let Some(&name) = args.next() {
            match name {
                "depth" => self.depth = Some(value(name, args.next())?),
                "time_ms" => self.time_ms = Some(value(name, args.next())?),
                "model" => self.model = Some(value(name, args.next())?),
                _ => {}
            }
        }
        Ok(())
    }
}

/// Search `state` and return an encoded best move (or `"(none)"`).
pub fn search_bestmove(
    state: &GameState,
    depth: Option<u32>,
    time_ms: Option<u64>,
    model: Option<&str>,
) -> Result<String, String> {
    let opts = AgentOptions {
        depth,
        model: model.map(|s| s.to_string()),
        max_time_ms: time_ms,
        quiescence_depth: None,
        ..Default::default()
    };
    let player = AlphaBetaPlayer::from_options(&opts)?;
    match player.choose_move_inner(state) {
        Some(mv) => Ok(move_encode(&mv)),
        None => Ok("(none)".into()),
    }
}

/// One-shot helper used by tests.
pub fn search_startpos(depth: u32) -> Result<String, String> {
    let mut state = GameState::new();
    state.setup_initial_position();
    search_bestmove(&state, Some(depth), None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board_position::BoardPosition;
    use crate::notation::{move_decode, move_encode};

    #[test]
    fn an_unreadable_command_is_refused_instead_of_searching_something_else() {
        let ask = |commands: &str| {
            let mut out = Vec::new();
            think_loop(commands.as_bytes(), &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        for commands in [
            "position fen TSFEN1 nonsense\ngo depth 1\n",
            "position somewhere\ngo depth 1\n",
            "go depth 1 time_ms 5s\n",
            "go depth 1 model /missing/model.json\n",
        ] {
            assert_eq!(ask(commands), "bestmove (none)\n", "{commands}");
        }
        // The loop recovers with the next valid position.
        let reply = ask("position fen bad\nposition startpos\ngo depth 1\nquit\n");
        assert!(reply.starts_with("bestmove ") && reply != "bestmove (none)\n");
    }

    #[test]
    fn think_loop_startpos_returns_legal_move() {
        let tok = search_startpos(1).expect("search");
        assert_ne!(tok, "(none)");
        let _mv = move_decode(&tok).expect("parse bestmove");
        let mut state = GameState::new();
        state.setup_initial_position();
        let legal = state.generate_legal_moves();
        assert!(
            legal.iter().any(|m| move_encode(m) == tok),
            "bestmove {tok} not legal"
        );
        let _ = BoardPosition::from_state(&state);
    }
}
