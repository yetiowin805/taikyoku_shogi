//! Times the parts of the threat summary and prints the capture search's own verdict for each exported position.
//! nnq AGENT.json PREFIX GAMES_DIR EVERY > lines {slot, i, stat, q, ns: [own moves, opponent moves, counts, defended, pass capture, capture search]}
use serde_json::json;
use std::io::BufRead;
use std::time::Instant;
use taikyoku_shogi::{
    eval::{evaluate, EvalCheckpoint},
    game_history::GameHistory,
    game_state::{GameState, LegalMoveGen},
    lab::{self, Knobs},
    labnn::{best_take, Def},
    piece::Color,
    search::{lab_forget, lab_quiesce, SearchConfig},
    training::record::GameRecordV2,
};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cp = EvalCheckpoint::load_path(&a[0]).unwrap();
    let w = &cp.weights;
    let every: usize = a[3].parse().unwrap();
    let mut cfg: SearchConfig = cp.search_defaults.clone().into();
    cfg.max_time_ms = None;
    lab::set(Knobs {
        sel: 1,
        selk: 30,
        stg: true,
        fut: 16,
        fc: 16,
        ..lab::OFF
    });
    let mut cur: Option<(u64, usize, GameRecordV2, GameState)> = None;
    let mut buf = vec![];
    let mut def = Def::new();
    let meta = std::fs::File::open(format!("{}.meta.jsonl", a[1])).unwrap();
    for (k, l) in std::io::BufReader::new(meta).lines().enumerate() {
        if k % every != 0 {
            continue;
        }
        let r: serde_json::Value = serde_json::from_str(&l.unwrap()).unwrap();
        let (s, i) = (
            r["slot"].as_u64().unwrap(),
            r["i"].as_u64().unwrap() as usize,
        );
        if cur.as_ref().is_none_or(|c| c.0 != s || c.1 > i) {
            let text = std::fs::read_to_string(format!("{}/{s}.json", a[2])).unwrap();
            let g: GameRecordV2 = serde_json::from_str(&text).unwrap();
            let st = g.start.to_state().unwrap();
            cur = Some((s, 0, g, st));
        }
        let c = cur.as_mut().unwrap();
        while c.1 < i {
            c.3.make_move(GameHistory::record_to_move(&c.2.moves[c.1]).unwrap());
            c.1 += 1;
        }
        let st = &c.3;
        let me = st.get_current_turn();
        let mut ns = [0u64; 6];
        let mut lap = |j: usize, t: Instant| ns[j] = t.elapsed().as_nanos() as u64;
        let t = Instant::now();
        let own = st.generate_legal_moves_mode(LegalMoveGen::All);
        lap(0, t);
        let opp = st.with_opponent_turn();
        let t = Instant::now();
        let theirs = opp.generate_legal_moves_mode(LegalMoveGen::All);
        lap(1, t);
        let t = Instant::now();
        let mut cnt = vec![[0u16; 2]; 1296];
        for (j, list) in [&own, &theirs].into_iter().enumerate() {
            for m in list {
                cnt[m.to.to_index()][j] += 1;
            }
        }
        std::hint::black_box(&cnt);
        lap(2, t);
        let t = Instant::now();
        let b = st.get_board();
        let mut held = 0usize;
        for side in [me, me.opposite()] {
            for p in b.pieces_by_color(side) {
                held += usize::from(b.is_position_attacked_by_color(p.position, side));
            }
        }
        std::hint::black_box(held);
        lap(3, t);
        let t = Instant::now();
        std::hint::black_box(best_take(&opp, w, &mut buf, &mut def));
        lap(4, t);
        lab_forget();
        let (q, us) = lab_quiesce(st, w, &cfg);
        ns[5] = us;
        let stat = evaluate(st, w);
        let stat = if me == Color::Black { stat } else { -stat };
        println!(
            "{}",
            json!({"slot": s, "i": i, "stat": stat, "q": q, "moves": own.len(), "ns": ns})
        );
    }
}
