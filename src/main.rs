// Modules are now declared in lib.rs
use std::env;
use taikyoku_shogi::debug_tool::DebugTool;
use taikyoku_shogi::eval::{EvalCheckpoint, DEFAULT_MODEL_PATH};
use taikyoku_shogi::game_history::{GameHistory, GameResult};
use taikyoku_shogi::game_state::GameState;
use taikyoku_shogi::piece::Color;
use taikyoku_shogi::player::player_by_name;
use taikyoku_shogi::position::Position;
use taikyoku_shogi::training::cli;
use taikyoku_shogi::uci;

/// Convert a number to Japanese/Chinese numerals (1-indexed, no zero)
fn to_japanese_numeral(n: u8) -> String {
    if n == 0 {
        return "零".to_string();
    }

    let digits = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"];

    let mut result = String::new();
    let n = n as usize;

    if n >= 30 {
        let tens = n / 10;
        let ones = n % 10;
        result.push_str(digits[tens]);
        result.push('十');
        if ones > 0 {
            result.push_str(digits[ones]);
        }
    } else if n >= 20 {
        result.push('二');
        result.push('十');
        let ones = n % 10;
        if ones > 0 {
            result.push_str(digits[ones]);
        }
    } else if n >= 10 {
        result.push('十');
        let ones = n % 10;
        if ones > 0 {
            result.push_str(digits[ones]);
        }
    } else {
        result.push_str(digits[n]);
    }

    result
}

/// Flip file number for shogi notation (rightmost is 1, leftmost is 36)
/// Takes 0-indexed file (0-35) and returns 1-indexed flipped file (1-36)
fn flip_file(file: u8) -> u8 {
    36 - file
}

/// Flip rank number for shogi notation (top is 1, bottom is 36)
/// Takes 0-indexed rank (0-35) and returns 1-indexed flipped rank (1-36)
fn flip_rank(rank: u8) -> u8 {
    36 - rank
}

fn print_usage() {
    println!("Usage:");
    println!("  cargo run -- play [mi|random|royal|ab] [--depth N] [--model path]");
    println!("                                 - Self-play (default: mi)");
    println!("  cargo run -- export-seed [path] - Write alpha-beta seed checkpoint JSON");
    println!("  cargo run -- list              - List saved games");
    println!("  cargo run -- view <file>       - View a game");
    println!("  cargo run -- debug             - Start debug REPL");
    println!("  cargo run -- serve [port]      - Start local GUI/API server (default 3000)");
    println!("  cargo run -- position tsfen [--start opening|PATH]");
    println!("  cargo run -- position load-tsfen <TSFEN|startpos> [--out PATH]");
    println!("  cargo run -- game tsfen-moves <game.json>");
    println!("  cargo run -- think-loop        - Persistent search I/O (position/go/bestmove)");
    println!("  cargo run --                   - Start UCI interface (stub)");
    println!();
    println!("  Env for ab: TAIKYOKU_AB_MODEL, TAIKYOKU_AB_DEPTH, TAIKYOKU_AB_TIME_MS");
    println!();
    cli::print_training_usage();
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();

    if args.len() > 1 {
        match args[1].as_str() {
            "tournament-game-protocol" => println!("1"),
            "tournament-game-clock-protocol" => println!("1"),
            "tournament-search-experiments" => println!(
                "{}",
                serde_json::to_string(&taikyoku_shogi::eval::SearchExperiment::ALL).unwrap()
            ),
            "tournament-search-trials" => println!(
                "{}",
                serde_json::to_string(&taikyoku_shogi::eval::SearchTrial::ALL).unwrap()
            ),
            "tournament-game-validate" => {
                let result = args
                    .get(2)
                    .ok_or_else(|| "model path required".to_string())
                    .and_then(|p| EvalCheckpoint::load_path(p).map(|_| ()));
                result.map_err(|e| format!("model validation failed: {e}"))?;
            }
            "tournament-game" => {
                let result = if args.len() == 4 {
                    taikyoku_shogi::training::game_process::child_main(
                        std::path::Path::new(&args[2]),
                        std::path::Path::new(&args[3]),
                    )
                } else {
                    Err("usage: tournament-game REQUEST OUTPUT".into())
                };
                result.map_err(|e| format!("game worker failed: {e}"))?;
            }

            "tournament-adaptive-protocol" => println!("1"),
            "tournament-task-protocol" => {
                println!("{}", taikyoku_shogi::training::runtime_tasks::PROTOCOL)
            }
            "play" => {
                let (agent, depth, model) = parse_play_args(&args)?;
                if let Some(d) = depth {
                    env::set_var("TAIKYOKU_AB_DEPTH", d.to_string());
                }
                if let Some(m) = model {
                    env::set_var("TAIKYOKU_AB_MODEL", m);
                }
                play_game(&agent)?;
            }
            "export-seed" => {
                let path = args
                    .get(2)
                    .map(String::as_str)
                    .unwrap_or(DEFAULT_MODEL_PATH);
                EvalCheckpoint::seed("ab-seed")
                    .save_path(path)
                    .map_err(|e| format!("Failed to write {path}: {e}"))?;
                println!("Wrote seed checkpoint to {path}");
            }
            "view" => {
                let filename = args.get(2).ok_or("Usage: view <game_file>")?;
                let history = GameHistory::new("games");
                let game = history.load_game(filename)?;
                println!("{}", history.format_game(&game));
            }
            "list" => {
                let games = GameHistory::new("games").list_games()?;
                if games.is_empty() {
                    println!("No saved games found.");
                } else {
                    println!("Saved games:");
                    for game in games {
                        println!("  {game}");
                    }
                }
            }
            "debug" => {
                let mut debug_tool = DebugTool::new();
                debug_tool.run();
            }
            "serve" => {
                let port = args
                    .get(2)
                    .map_or(Ok(3000), |arg| arg.parse::<u16>())
                    .map_err(|e| format!("Invalid server port: {e}"))?;
                let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
                let static_dir = std::path::PathBuf::from("web/dist");
                let rt =
                    tokio::runtime::Runtime::new().map_err(|e| format!("Server runtime: {e}"))?;
                rt.block_on(taikyoku_shogi::server::serve(
                    addr,
                    static_dir.exists().then_some(static_dir),
                ))?;
            }
            "worker" => cli::cmd_worker(&args)?,
            "pool" => cli::cmd_pool(&args)?,
            "featurize" => cli::cmd_featurize(&args)?,
            "eval-trace" => cli::cmd_eval_trace(&args)?,
            "mobility-seed" => cli::cmd_mobility_seed(&args)?,
            "scale-sample" => cli::cmd_scale_sample(&args)?,
            "loud-grid" => cli::cmd_loud_grid(&args)?,
            "pst-grid" => cli::cmd_pst_grid(&args)?,
            "file-pst-grid" => cli::cmd_file_pst_grid(&args)?,
            "two-mob-grid" => cli::cmd_two_mob_grid(&args)?,
            "two-mob-q-grid" => cli::cmd_two_mob_q_grid(&args)?,
            "top4-mix-grid" => cli::cmd_top4_mix_grid(&args)?,
            "hang-q-ab-grid" => cli::cmd_hang_q_ab_grid(&args)?,
            "top11-c2-grid" => cli::cmd_top11_c2_grid(&args)?,
            "q-rs-grid" => cli::cmd_q_rs_grid(&args)?,
            "royal-al-policy" => {
                println!(
                    r#"{{"policy":"royal-al-v1","swap_removal":true,"aspiration":500,"checkpoint_L_modes":true}}"#
                );
            }
            "royal-al-grid" => {
                taikyoku_shogi::training::royal_al_grid::cli(&args[2..])
                    .map_err(|e| format!("royal-al-grid failed: {e}; tournament did not start"))?;
            }
            "royal-s2-grid" => cli::cmd_royal_s2_grid(&args)?,
            "royal-s2-champs-grid" => cli::cmd_royal_s2_champs_grid(&args)?,
            "royal-s2-twins-grid" => cli::cmd_royal_s2_twins_grid(&args)?,
            "texel-fit" => cli::cmd_texel_fit(&args)?,
            "match" => cli::cmd_match(&args)?,
            "tournament" => cli::cmd_tournament(&args)?,
            "think-loop" => {
                taikyoku_shogi::think_loop::run_think_loop();
            }
            "position" => cmd_position(&args)?,
            "game" => cmd_game(&args)?,
            "help" | "-h" | "--help" => print_usage(),
            other => return Err(format!("Unknown command {other:?}. Try --help.")),
        }
    } else {
        uci::run_uci_loop();
    }
    Ok(())
}

fn cmd_position(args: &[String]) -> Result<(), String> {
    use std::path::Path;
    use taikyoku_shogi::board_position::BoardPosition;
    use taikyoku_shogi::notation::{tsfen_decode, tsfen_encode};

    let sub = args.get(2).map(|s| s.as_str()).unwrap_or("");
    match sub {
        "tsfen" => {
            let mut start = "opening".to_string();
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--start" {
                    i += 1;
                    start = args.get(i).ok_or("--start needs a value")?.clone();
                    i += 1;
                    continue;
                }
                return Err(format!("Unknown flag {}", args[i]));
            }
            let pos = if start == "opening" || start == "startpos" {
                let mut state = GameState::new();
                state.setup_initial_position();
                BoardPosition::from_state(&state)
            } else {
                BoardPosition::load_path(Path::new(&start))?
            };
            println!("{}", tsfen_encode(&pos));
            Ok(())
        }
        "load-tsfen" => {
            let fen = args
                .get(3)
                .ok_or("Usage: position load-tsfen <TSFEN|startpos> [--out PATH]")?
                .clone();
            let mut out: Option<String> = None;
            let mut i = 4;
            while i < args.len() {
                if args[i] == "--out" {
                    i += 1;
                    out = Some(args.get(i).ok_or("--out needs a path")?.clone());
                    i += 1;
                    continue;
                }
                return Err(format!("Unknown flag {}", args[i]));
            }
            let pos = tsfen_decode(&fen)?;
            if let Some(path) = out {
                pos.save_path(Path::new(&path))?;
                println!("Wrote {}", path);
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&pos).map_err(|e| e.to_string())?
                );
            }
            Ok(())
        }
        _ => Err("Usage: position tsfen|load-tsfen ...".into()),
    }
}

fn cmd_game(args: &[String]) -> Result<(), String> {
    use taikyoku_shogi::board_position::BoardPosition;
    use taikyoku_shogi::game_history::GameHistory;
    use taikyoku_shogi::notation::{move_encode, tsfen_encode};
    use taikyoku_shogi::training::record::{load_game_json, GameStart};

    let sub = args.get(2).map(|s| s.as_str()).unwrap_or("");
    if sub != "tsfen-moves" {
        return Err("Usage: game tsfen-moves <game.json>".into());
    }
    let path = args.get(3).ok_or("Usage: game tsfen-moves <game.json>")?;
    let contents = std::fs::read_to_string(path).map_err(|e| format!("read {}: {}", path, e))?;
    let record = load_game_json(&contents)?;

    let start_pos = match &record.start {
        GameStart::Opening => {
            let mut state = GameState::new();
            state.setup_initial_position();
            BoardPosition::from_state(&state)
        }
        GameStart::Position { position } => position.clone(),
    };
    println!("# start");
    println!("{}", tsfen_encode(&start_pos));
    println!("# moves ({})", record.moves.len());
    for mv_rec in &record.moves {
        let mv = GameHistory::record_to_move(mv_rec)?;
        println!("{}", move_encode(&mv));
    }
    Ok(())
}

fn parse_play_args(args: &[String]) -> Result<(String, Option<u32>, Option<String>), String> {
    let mut agent = "mi".to_string();
    let mut depth = None;
    let mut model = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--depth" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Missing value for --depth".to_string())?
                    .parse::<u32>()
                    .map_err(|_| "Invalid --depth value".to_string())?;
                depth = Some(v);
            }
            "--model" => {
                i += 1;
                let v = args
                    .get(i)
                    .ok_or_else(|| "Missing value for --model".to_string())?
                    .clone();
                model = Some(v);
            }
            other if other.starts_with('-') => {
                return Err(format!("Unknown flag '{}'", other));
            }
            other => {
                agent = other.to_string();
            }
        }
        i += 1;
    }
    Ok((agent, depth, model))
}

fn play_game(agent: &str) -> Result<(), String> {
    let player = player_by_name(agent)?;

    let mut game_state = GameState::new();
    game_state.setup_initial_position();

    let mut history = GameHistory::new("games");
    history.start_game();

    let mut move_number = 1;
    let max_moves = 20000; // Prevent infinite games

    println!("Starting {} self-play game...", player.name());

    while move_number <= max_moves {
        let outcome = if game_state.is_draw_by_progress_rule() {
            Some((GameResult::Draw, "Draw by 100-move rule"))
        } else if game_state.is_draw_by_fivefold_repetition() {
            Some((GameResult::Draw, "Draw by fivefold repetition"))
        } else if game_state.is_draw_by_insufficient_material() {
            Some((GameResult::Draw, "Draw by insufficient material"))
        } else if let Some(winner) = game_state.get_winner() {
            Some(match winner {
                Color::Black => (GameResult::BlackWins, "Black wins by royal capture"),
                Color::White => (GameResult::WhiteWins, "White wins by royal capture"),
            })
        } else if game_state.generate_legal_moves().is_empty() {
            Some(match game_state.get_current_turn() {
                Color::Black => (GameResult::WhiteWins, "Black has no legal moves"),
                Color::White => (GameResult::BlackWins, "White has no legal moves"),
            })
        } else {
            None
        };
        if let Some((result, reason)) = outcome {
            let filename = history.end_game(result)?;
            println!(
                "Game ended after {} moves. {reason}. Saved to: {filename}",
                move_number - 1
            );
            return Ok(());
        }

        let mv = player.choose_move(&game_state).ok_or_else(|| {
            format!(
                "{} returned no move at {move_number} despite legal moves",
                player.name()
            )
        })?;
        let color = game_state.get_current_turn();
        let promoted = mv.promoted;

        // Get piece type before making the move (for shogi-style notation)
        let piece_symbol = if let Some(piece) = game_state.get_board().get_piece(mv.from) {
            // Use the base type symbol (what the piece was before promotion, or current type if not promoted)
            let symbol = piece.base_symbol();
            // Add "+" prefix if the piece is already promoted
            if piece.is_promoted {
                format!("+{}", symbol)
            } else {
                symbol.to_string()
            }
        } else {
            "?".to_string()
        };

        game_state.make_move(mv.clone());
        if game_state.get_current_turn() == color {
            return Err(format!(
                "{} returned an illegal move at {move_number}",
                player.name()
            ));
        }

        // Record the move (two-step moves are saved as a single move with intermediate position)
        history.record_move(&mv, color, move_number, promoted, None);

        let color_str = match color {
            Color::Black => "B",
            Color::White => "W",
        };

        // A two-step move has one saved record but two numbered lines.
        let print_step = |number, from: Position, to: Position, promote: bool| {
            println!(
                "{number}. {color_str}: {}{}{piece_symbol}{}{}{}",
                flip_file(to.file()),
                to_japanese_numeral(flip_rank(to.rank())),
                flip_file(from.file()),
                to_japanese_numeral(flip_rank(from.rank())),
                if promote { "成" } else { "" }
            );
        };
        let mut from = mv.from;
        if let Some(via) = mv.intermediate() {
            print_step(move_number, from, via, false);
            move_number += 1;
            from = via;
        }
        print_step(move_number, from, mv.to, promoted);
        println!(
            "\n=== After move {move_number} ===\n{}",
            history.format_board(&game_state)
        );
        move_number += 1;
    }

    let filename = history.end_game(GameResult::Draw)?;
    println!("Game ended after {max_moves} moves (draw by move limit). Saved to: {filename}");
    Ok(())
}
