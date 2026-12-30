//! Scratch: parity and speed of the ported scorer. nnp AGENT.json MODEL.json < {"slot","i"} lines
use serde_json::{json, Value};
use std::{collections::HashMap, io::BufRead, time::Instant};
use taikyoku_shogi::{
    eval::EvalCheckpoint, game_history::GameHistory, game_state::LegalMoveGen, labnn,
    training::record::GameRecordV2,
};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cp = EvalCheckpoint::load_path(&a[0]).unwrap();
    let net = labnn::Mlp::load(&a[1]);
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
            let m = st.generate_legal_moves_mode(LegalMoveGen::All)[x as usize].clone();
            st.make_move(m);
        }
        st.ensure_eval_inc(&cp.weights);
        let mv = st.generate_legal_moves_mode(LegalMoveGen::All);
        let t = Instant::now();
        let f = labnn::features(&st, &cp.weights, &mv, net.after);
        let tf = t.elapsed().as_micros() as u64;
        let t = Instant::now();
        let v = net.score(&f);
        let ts = t.elapsed().as_micros() as u64;
        println!(
            "{}",
            json!({"slot": s, "i": i, "tf": tf, "ts": ts, "v": v, "x": r["x"], "f": if a.len() > 2 { json!(f.dense.chunks_exact(labnn::DENSE).map(|q| [q[45], q[42], q[0]]).collect::<Vec<_>>()) } else { Value::Null }})
        );
    }
}
