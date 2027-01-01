//! Prepare an agent's first moves with long searches, and save the agent with that book.
//!
//! build_opening_book AGENT.json OUT.json MS_PER_MOVE MOVES ROUNDS PLAY_MS OPPONENT.json...
//!
//! Each round plays the agent's first MOVES moves from the standard position, as both colors,
//! against every opponent. The agent thinks MS_PER_MOVE in a position it has not met and
//! remembers the answer. Opponents get 0.6 to 2.4 times PLAY_MS, so that rounds differ.
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::{collections::BTreeMap, error::Error, path::Path};
use taikyoku_shogi::{
    alphabeta_player::AlphaBetaPlayer, eval::EvalCheckpoint, game_state::GameState,
    notation::move_encode, opening_book, piece::Color,
};

fn choose(
    player: &AlphaBetaPlayer,
    state: &GameState,
    ms: u64,
) -> Option<taikyoku_shogi::game_state::Move> {
    let mut config = player.config().clone();
    config.depth = 64;
    config.max_time_ms = Some(ms);
    config.collect_trace = false;
    player.search(state, &config).best_move
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, agent, out, ms, moves, rounds, play_ms, opponents @ ..] = args.as_slice() else {
        return Err("usage: build_opening_book AGENT.json OUT.json MS_PER_MOVE MOVES ROUNDS PLAY_MS OPPONENT.json...".into());
    };
    if opponents.is_empty() {
        return Err("name at least one opponent".into());
    }
    if Path::new(out).exists() {
        return Err(format!("{out} already exists").into());
    }
    let (ms, play_ms): (u64, f64) = (ms.parse()?, play_ms.parse()?);
    let (moves, rounds): (usize, u64) = (moves.parse()?, rounds.parse()?);
    let load = |path: &String| AlphaBetaPlayer::from_checkpoint(EvalCheckpoint::load_path(path)?);
    let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(agent)?)?;
    if json["weights"].get("opening_book").is_some() {
        return Err("the agent already has a book".into());
    }
    // The copy may be saved elsewhere, so point it at the same network and tables.
    let home = Path::new(agent).canonicalize()?;
    let absolute = |file: &mut serde_json::Value| {
        if let Some(name) = file.as_str() {
            *file = home.with_file_name(name).to_string_lossy().into();
        }
    };
    for path in [
        "/weights/nnue/file",
        "/weights/phase_table/files/0",
        "/weights/phase_table/files/1",
    ] {
        json.pointer_mut(path).map(absolute);
    }
    let player = load(agent)?;
    let rivals = opponents.iter().map(load).collect::<Result<Vec<_>, _>>()?;
    let mut book: BTreeMap<String, String> = BTreeMap::new();
    let mut rng = StdRng::seed_from_u64(1);
    for round in 0..rounds {
        for rival in &rivals {
            for own in [Color::Black, Color::White] {
                let mut state = GameState::new();
                state.setup_initial_position();
                let mut played = 0;
                while played < moves {
                    let mine = state.get_current_turn() == own;
                    let known = mine.then(|| book.get(&opening_book::key(&state))).flatten();
                    let next = match known {
                        Some(mv) => Some(taikyoku_shogi::notation::move_decode(mv)?),
                        None if mine => choose(&player, &state, ms),
                        None => {
                            choose(rival, &state, (play_ms * 0.6 * 4f64.powf(rng.gen())) as u64)
                        }
                    };
                    let Some(mv) = next else { break };
                    if mine {
                        book.insert(opening_book::key(&state), move_encode(&mv));
                        played += 1;
                    }
                    state.make_move(mv);
                }
            }
        }
        eprintln!("round {}: {} moves", round + 1, book.len());
    }
    json["name"] = format!("{}_Book", json["name"].as_str().ok_or("agent has no name")?).into();
    json["weights"]["opening_book"] = serde_json::to_value(book)?;
    std::fs::write(out, json.to_string() + "\n")?;
    EvalCheckpoint::load_path(out)?;
    Ok(())
}
