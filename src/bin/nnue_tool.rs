//! Dataset export and cross-language NNUE verification. Does not train or launch games.
use serde_json::json;
use std::{fs, path::Path};
use taikyoku_shogi::{
    eval::{evaluate, EvalCheckpoint},
    nnue::{self, dataset},
    search::search,
    training::{record::load_game_json, worker::replay_to_ply},
};

fn run() -> Result<(), String> {
    let a: Vec<_> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("schema") => println!("{}", dataset::schema()),
        Some("export") if a.len() == 5 => {
            let result = dataset::export(Path::new(&a[2]), Path::new(&a[3]), Path::new(&a[4]))?;
            println!("{result}");
        }
        Some("evaluate") if a.len() >= 5 => {
            let cp = EvalCheckpoint::load_path(&a[2])?;
            let rec = load_game_json(&fs::read_to_string(&a[3]).map_err(|e| e.to_string())?)?;
            let ply: usize = a[4].parse().map_err(|_| "bad ply")?;
            if ply > rec.moves.len() {
                return Err("ply out of bounds".into());
            }
            let mut s = replay_to_ply(&rec, ply)?;
            s.ensure_eval_inc(&cp.weights);
            let static_score = evaluate(&s, &cp.weights);
            let mut value = json!({"score":static_score,"material":nnue::material(s.get_board(),&cp.weights),"turn":s.get_current_turn()});
            if let Some(ms) = a.get(5) {
                let mut cfg =
                    taikyoku_shogi::alphabeta_player::AlphaBetaPlayer::from_checkpoint(cp.clone())?
                        .config()
                        .clone();
                cfg.depth = 8;
                cfg.max_time_ms = Some(ms.parse().map_err(|_| "bad time")?);
                let t = std::time::Instant::now();
                let r = search(&s, &cp.weights, &cfg);
                let elapsed_ms = t.elapsed().as_millis();
                let legal = r
                    .best_move
                    .as_ref()
                    .is_some_and(|m| s.generate_legal_moves().contains(m));
                value["search"] = json!({"depth":r.completed_depth,"nodes":r.nodes,"score":r.score,"best":r.best_move,"legal":legal,"elapsed_ms":elapsed_ms});
            }
            println!("{value}");
        }
        _ => return Err(
            "nnue_tool schema | export BASE JOBS_JSONL OUTDIR | evaluate MODEL GAME PLY [TIME_MS]"
                .into(),
        ),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("nnue_tool: {e}");
        std::process::exit(1)
    }
}
