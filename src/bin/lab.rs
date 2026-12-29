//! Research only. `lab decide|judge POSITIONS.jsonl CHECKPOINT.json key=value...`
use serde_json::{json, Value};
use std::{collections::HashMap, io::Write, time::Instant};
use taikyoku_shogi::{
    alphabeta_player::AlphaBetaPlayer,
    eval::EvalCheckpoint,
    game_history::GameHistory,
    game_state::{GameState, LegalMoveGen, Move},
    search::{
        policy_v1::lab::{self, Knobs},
        SearchConfig,
    },
    training::record::GameRecordV2,
};
type Kv = HashMap<String, String>;
fn g<T: std::str::FromStr>(kv: &Kv, k: &str, d: T) -> T {
    match kv.get(k) {
        None => d,
        Some(v) => v.parse().unwrap_or_else(|_| panic!("bad value for {k}")),
    }
}
fn knobs(kv: &Kv) -> Knobs {
    let o = lab::OFF;
    let k = g(kv, "k", o.k[0]);
    Knobs {
        on: g(kv, "on", 0) == 1,
        sd: g(kv, "sd", o.sd),
        rsd: g(kv, "rsd", o.rsd),
        wide: g(kv, "wide", o.wide),
        k: [
            g(kv, "k2", k),
            g(kv, "k3", k),
            g(kv, "k4", k),
            g(kv, "k5", k),
        ],
        kr: g(kv, "kr", k),
        n4: g(kv, "n4", 0),
        n5: g(kv, "n5", 0),
        h: g(kv, "h", o.h),
        red: g(kv, "red", o.red),
        ra: g(kv, "ra", o.ra),
        rb: g(kv, "rb", o.rb),
        rmax: g(kv, "rmax", o.rmax),
        rcap: g(kv, "rcap", 0) == 1,
        free: g(kv, "free", 0) == 1,
        at: g(kv, "at", o.at),
        side: g(kv, "side", o.side),
        gap: g(kv, "gap", o.gap),
        nonull: g(kv, "nonull", 0) == 1,
        qcap: g(kv, "qcap", 0),
        part: g(kv, "part", 0) == 1,
        nohang: g(kv, "nohang", 0) == 1,
        rnd: g(kv, "rnd", 0),
        nl: g(kv, "nl", 0),
        i2: g(kv, "i2", 0),
        i1: g(kv, "i1", 0),
        ih: g(kv, "ih", 0),
        fut: g(kv, "fut", 0),
        esc: g(kv, "esc", 0),
        x8: g(kv, "x8", 0),
        x8r: g(kv, "x8r", 0),
    }
}
fn main() {
    let mut pos = vec![];
    let mut kv = Kv::new();
    for a in std::env::args().skip(1) {
        match a.split_once('=') {
            Some((k, v)) => {
                kv.insert(k.into(), v.into());
            }
            None => pos.push(a),
        }
    }
    let (shard, shards): (usize, usize) = (g(&kv, "shard", 0), g(&kv, "shards", 1));
    let limit: usize = g(&kv, "n", usize::MAX);
    let cp = EvalCheckpoint::load_path(&pos[2]).unwrap();
    let player = AlphaBetaPlayer::from_checkpoint(cp);
    let mut cfg: SearchConfig = player.config().clone();
    let kn = knobs(&kv);
    if let Some(p) = kv.get("xw") {
        lab::load_exact(p);
    }
    let mut games: HashMap<u64, GameRecordV2> = HashMap::new();
    let text = std::fs::read_to_string(&pos[1]).unwrap();
    let out = std::io::stdout();
    let mut feat = kv
        .get("bin")
        .map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    for (n, l) in text.lines().take(limit).enumerate() {
        if n % shards != shard {
            continue;
        }
        let r: Value = serde_json::from_str(l).unwrap();
        let (s, i) = (
            r["slot"].as_u64().unwrap(),
            r["i"].as_u64().unwrap() as usize,
        );
        let dir = kv.get("games").map_or("games", |x| x.as_str());
        let q = games.entry(s).or_insert_with(|| {
            serde_json::from_str(&std::fs::read_to_string(format!("{dir}/{s}.json")).unwrap())
                .unwrap()
        });
        let mut st: GameState = q.start.to_state().unwrap();
        for m in &q.moves[..i] {
            st.make_move(GameHistory::record_to_move(m).unwrap());
        }
        for x in r["x"].as_array().into_iter().flatten() {
            let m = st.generate_legal_moves_mode(LegalMoveGen::All)[x.as_u64().unwrap() as usize]
                .clone();
            st.make_move(m);
        }
        let all: Vec<Move> = st.generate_legal_moves_mode(LegalMoveGen::All);
        lab::set(kn);
        lab::root_rank(
            r["rr"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| all[x.as_u64().unwrap() as usize].clone())
                .collect(),
        );
        let _ = lab::stats();
        let line = if pos[0] == "decide" {
            // a clock that has settled where tournament clocks do
            let inc: u64 = g(&kv, "inc", 1000);
            let bank: u64 = g(&kv, "bank", 18000);
            cfg.depth = g(&kv, "depth", 64);
            if inc > 0 {
                cfg.max_time_ms = Some(bank - 1000);
                cfg.fischer_soft_ms = Some(inc);
            } else {
                cfg.max_time_ms = None;
                cfg.fischer_soft_ms = None;
            }
            lab::want_nodes(g(&kv, "nodes", 0));
            let t = Instant::now();
            let mut o = player.search(&st, &cfg);
            let q = lab::stats();
            // a wide, shallow search checks the narrow search's choice
            let ver: u32 = g(&kv, "ver", 0);
            let mut check = Value::Null;
            if let (true, Some(best)) = (ver > 0, o.best_move.clone()) {
                let c0 = cfg.clone();
                cfg.max_time_ms = None;
                cfg.fischer_soft_ms = None;
                lab::set(lab::Knobs {
                    on: true,
                    at: 0,
                    sd: 0,
                    ..lab::OFF
                });
                let t1 = Instant::now();
                let v = player
                    .lab_judge(&st, &cfg, std::slice::from_ref(&best), ver)
                    .0[0];
                let us = t1.elapsed().as_micros() as u64;
                let bad = v < o.score - g(&kv, "vm", 150);
                if bad {
                    let mut list = lab::shortlist(&st, player.weights(), g(&kv, "vk", 20));
                    if !list.contains(&best) {
                        list.push(best);
                    }
                    let w = player.lab_judge(&st, &cfg, &list, ver).0;
                    let i = (0..list.len()).max_by_key(|&i| w[i]).unwrap();
                    o.best_move = Some(list[i].clone());
                }
                check = json!([v, bad, us, t1.elapsed().as_micros() as u64]);
                cfg = c0;
            }
            let ms = t.elapsed().as_millis() as u64;
            let m = o
                .best_move
                .as_ref()
                .and_then(|m| all.iter().position(|q| q == m));
            if kv.contains_key("nodes") {
                let (seen, paths) = lab::got_nodes();
                for (d, p, w) in paths {
                    let mut x: Vec<usize> = r["x"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|v| v.as_u64().unwrap() as usize)
                        .collect();
                    let mut t = st.clone();
                    for m in &p {
                        let l = t.generate_legal_moves_mode(LegalMoveGen::All);
                        x.push(l.iter().position(|q| q == m).unwrap());
                        t.make_move(m.clone());
                    }
                    if t.get_winner().is_none() {
                        println!(
                            "{}",
                            json!({"slot": s, "i": i, "x": x, "d": d, "seen": seen, "win": [w.0, w.1, w.2]})
                        );
                    }
                }
                continue;
            }
            json!({"slot": s, "i": i, "x": r["x"], "m": m, "v": o.score, "d": o.completed_depth, "n": o.nodes, "ms": ms,
                "rl": lab::root_list().iter().filter_map(|m| all.iter().position(|q| q == m)).collect::<Vec<_>>(),
                "us": q.us, "calls": q.calls, "free": q.free_us / 1000, "check": check,
                "it": o.iteration_timings.iter().map(|t| json!([t.depth, t.elapsed_us / 1000, t.completed])).collect::<Vec<_>>()})
        } else if pos[0] == "after" {
            let t = Instant::now();
            let a = lab::after(&st, player.weights(), &all);
            let us = t.elapsed().as_micros() as u64;
            let b: Vec<u8> = a.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            feat.as_mut().unwrap().write_all(&b).unwrap();
            json!({"slot": s, "i": i, "n": all.len(), "us": us})
        } else if pos[0] == "exact" {
            let (dense, ids) = lab::export(&st, player.weights(), &all);
            let list: Vec<usize> = (0..all.len()).collect();
            let v = lab::exact_scores(&st, player.weights(), &all, &list, &dense, &ids);
            json!({"slot": s, "i": i, "v": v})
        } else if pos[0] == "feat" {
            // one binary row per legal move: 49 dense and 5 identities, float32
            let (dense, ids) = lab::export(&st, player.weights(), &all);
            let mut b = Vec::with_capacity(all.len() * 54 * 4);
            for (d, i) in dense.chunks_exact(49).zip(&ids) {
                d.iter()
                    .copied()
                    .chain(i.iter().map(|&x| f32::from(x)))
                    .for_each(|v| b.extend(v.to_le_bytes()));
            }
            feat.as_mut().unwrap().write_all(&b).unwrap();
            json!({"slot": s, "i": i, "x": r["x"], "n": all.len(),
            "p": (i > 0 && r["x"].is_null() && i < q.moves.len()).then(|| {
                let m = GameHistory::record_to_move(&q.moves[i]).unwrap();
                all.iter().position(|q| *q == m)
            })})
        } else if pos[0] == "tree" {
            cfg.max_time_ms = None;
            cfg.fischer_soft_ms = None;
            let t = Instant::now();
            let (a, b, v, e, dp, tab) = player.lab_best_first(
                &st,
                &cfg,
                g(&kv, "ms", 960),
                g(&kv, "ld", 0),
                g(&kv, "c", 300.0),
                g(&kv, "tau", 1.0),
            );
            let ix = |m: Option<Move>| m.and_then(|m| all.iter().position(|q| *q == m));
            json!({"slot": s, "i": i, "x": r["x"], "m": ix(a), "m2": ix(b), "v": v, "d": dp, "n": e, "ms": t.elapsed().as_millis() as u64,
                "us": lab::stats().us, "calls": [e], "free": 0, "it": [], "tab": tab})
        } else if pos[0] == "values" {
            let c: Option<Vec<usize>> = r["c"]
                .as_array()
                .map(|c| c.iter().map(|x| x.as_u64().unwrap() as usize).collect());
            let mv: Vec<Move> = c.as_ref().map_or_else(
                || all.clone(),
                |c| c.iter().map(|&i| all[i].clone()).collect(),
            );
            cfg.max_time_ms = None;
            cfg.fischer_soft_ms = None;
            cfg.depth = 64;
            let t = Instant::now();
            let v = player.lab_values(&st, &cfg, g(&kv, "d", 1), g(&kv, "win", 400), &mv);
            json!({"slot": s, "i": i, "x": r["x"], "c": c, "d": g(&kv, "d", 1), "v": v, "ms": t.elapsed().as_millis() as u64})
        } else {
            let c: Vec<usize> = match r["c"].as_array() {
                Some(c) => c.iter().map(|x| x.as_u64().unwrap() as usize).collect(),
                None => (0..all.len()).collect(),
            };
            let mv: Vec<Move> = c.iter().map(|&i| all[i].clone()).collect();
            let ms: u64 = g(&kv, "ms", 5000);
            cfg.max_time_ms = (ms > 0).then_some(ms);
            cfg.fischer_soft_ms = None;
            let t = Instant::now();
            let (v, d, h) = player.lab_judge(&st, &cfg, &mv, g(&kv, "depth", 64));
            json!({"slot": s, "i": i, "x": r["x"], "c": c, "v": v, "d": d, "ms": t.elapsed().as_millis() as u64, "h": h})
        };
        let mut o = out.lock();
        writeln!(o, "{line}").unwrap();
        o.flush().unwrap();
    }
}
