//! Scratch: values of every legal move. nnj AGENT.json D WIN KEY=V... < lines {"slot","i"}   (positions as in nnx)
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{BufRead, Write},
    time::Instant,
};
use taikyoku_shogi::{
    eval::EvalCheckpoint,
    game_history::GameHistory,
    lab::{self, Knobs},
    search::{lab_forget, lab_values, SearchConfig},
    training::record::GameRecordV2,
};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cp = EvalCheckpoint::load_path(&a[0]).unwrap();
    let d: u32 = a[1].parse().unwrap();
    let win: i32 = a[2].parse().unwrap();
    let sel: usize = a.get(3).map_or(0, |x| x.parse().unwrap());
    let mut cfg: SearchConfig = cp.search_defaults.clone().into();
    cfg.depth = 8;
    cfg.max_time_ms = None;
    lab::set(Knobs {
        sel: u8::from(sel > 0),
        selk: sel,
        stg: true,
        fut: 16,
        fc: 16,
        ..lab::OFF
    });
    let mut games: HashMap<u64, GameRecordV2> = HashMap::new();
    for l in std::io::stdin().lock().lines() {
        let r: Value = serde_json::from_str(&l.unwrap()).unwrap();
        let (s, i) = (
            r["slot"].as_u64().unwrap(),
            r["i"].as_u64().unwrap() as usize,
        );
        let g = games.entry(s).or_insert_with(|| {
            serde_json::from_str(&std::fs::read_to_string(format!("games/{s}.json")).unwrap())
                .unwrap()
        });
        let mut st = g.start.to_state().unwrap();
        for m in &g.moves[..i] {
            st.make_move(GameHistory::record_to_move(m).unwrap());
        }
        if let Some(x) = r["x"].as_u64() {
            let m = st.generate_legal_moves_mode(taikyoku_shogi::game_state::LegalMoveGen::All)
                [x as usize]
                .clone();
            st.make_move(m);
        }
        lab_forget();
        let t = Instant::now();
        let c: Option<Vec<usize>> = r["c"]
            .as_array()
            .map(|x| x.iter().map(|y| y.as_u64().unwrap() as usize).collect());
        let v = lab_values(&st, &cp.weights, &cfg, d, win, c.as_deref());
        let v = match &c {
            Some(c) => c.iter().map(|&i| v[i]).collect(),
            None => v,
        };
        println!(
            "{}",
            json!({"slot": s, "i": i, "x": r["x"], "d": d, "ms": t.elapsed().as_millis() as u64, "c": c, "v": v})
        );
        let _ = std::io::stdout().flush();
    }
}
