//! Time an opening or pawn-push midgame with the built-in seed or a checkpoint.
//!
//!   cargo run --release --bin search_speed
//!   cargo run --release --bin search_speed -- --time-ms=1000 --depth=8
//!   cargo run --release --bin search_speed -- --model=models/ab-seed.json --only=opening --repeats=3
//!
//! A model supplies its own evaluation and search policy. The benchmark always
//! controls depth (default 3) and time (default unlimited) for comparisons.

mod search_bench;

use search_bench::{nodes_per_second, opening, pawn_midgame, Options};
use std::num::NonZeroU32;
use std::time::Instant;
use taikyoku_shogi::alphabeta_player::AlphaBetaPlayer;
use taikyoku_shogi::eval::EvalCheckpoint;
use taikyoku_shogi::game_state::GameState;
use taikyoku_shogi::notation::move_encode;
use taikyoku_shogi::search::SearchConfig;

fn run(name: &str, state: &GameState, player: &AlphaBetaPlayer, cfg: &SearchConfig, repeat: u32) {
    #[cfg(feature = "search-profile")]
    taikyoku_shogi::profile_timers::reset();
    let t0 = Instant::now();
    let r = player.search(state, cfg);
    let elapsed = t0.elapsed();
    #[cfg(feature = "search-profile")]
    {
        let p = taikyoku_shogi::profile_timers::report();
        let tot = elapsed.as_nanos();
        let pct = |ns: u128| ns.saturating_mul(100).checked_div(tot).unwrap_or(0);
        let accounted = p.eval_ns + p.gen_ns + p.atk_ns + p.make_ns + p.order_ns;
        println!(
            "  profile eval={}% gen={}% (two_step={} std={} fe={}) attack={}% make={}% order={}% other≈{}%",
            pct(p.eval_ns),
            pct(p.gen_ns),
            pct(p.two_step_ns),
            pct(p.standard_gen_ns),
            pct(p.fe_gen_ns),
            pct(p.atk_ns),
            pct(p.make_ns),
            pct(p.order_ns),
            100u128.saturating_sub(pct(accounted)),
        );
    }
    let nps = nodes_per_second(r.nodes, elapsed);
    let best = r
        .best_move
        .as_ref()
        .map(move_encode)
        .unwrap_or_else(|| "-".into());
    println!(
        "{name} depth={} time={:?} nodes={} nps={nps} q={} score={} best={best} ms={} completed={} aborted={} repeat={repeat}",
        cfg.depth, cfg.max_time_ms, r.nodes, r.q_nodes, r.score, elapsed.as_millis(), r.completed_depth, r.aborted
    );
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut opts = Options::default();
    let mut model = None;
    let mut repeats = None;
    let mut unlimited = false;
    for arg in &args {
        match arg.split_once('=') {
            Some(("--model", path)) if model.is_none() && !path.is_empty() => model = Some(path),
            Some(("--repeats", s)) if repeats.is_none() => {
                repeats = Some(
                    s.parse::<NonZeroU32>()
                        .map_err(|_| format!("invalid repeats: {s}"))?
                        .get(),
                );
            }
            Some(("--time-ms", "none")) if !unlimited => unlimited = true,
            _ => opts.set(arg)?,
        }
    }
    if unlimited && opts.time_ms.is_some() {
        return Err("conflicting --time-ms limits".into());
    }
    if let Some(name) = opts.only {
        if !matches!(name, "opening" | "midgame") {
            return Err(format!("unknown --only position: {name}"));
        }
    }
    let player = if let Some(path) = model {
        AlphaBetaPlayer::from_checkpoint(EvalCheckpoint::load_path(path)?)?
    } else {
        AlphaBetaPlayer::seed()
    };
    let mut cfg = player.config().clone();
    cfg.depth = opts.depth.unwrap_or(3);
    cfg.max_time_ms = opts.time_ms;
    let repeats = repeats.unwrap_or(1);
    println!(
        "search_speed: depth={} time_ms={:?} model={} repeats={repeats}",
        cfg.depth,
        cfg.max_time_ms,
        model.unwrap_or("built-in")
    );
    for (name, setup) in [
        ("opening", opening as fn() -> GameState),
        ("midgame", pawn_midgame),
    ] {
        if opts.only.is_none_or(|o| o == name) {
            let state = setup();
            for repeat in 1..=repeats {
                run(name, &state, &player, &cfg, repeat);
            }
        }
    }
    Ok(())
}
