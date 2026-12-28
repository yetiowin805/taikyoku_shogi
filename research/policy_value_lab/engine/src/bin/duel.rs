//! Scratch-only paired duel. duel STARTS.jsonl A.json B.json a.k=v b.k=v games=N ms=.. shard/shards
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use taikyoku_shogi::{
    eval::EvalCheckpoint,
    game_history::GameHistory,
    game_state::GameState,
    lab::{self, Knobs},
    piece::Color,
    search::{search, SearchConfig},
    training::record::GameRecordV2,
};
type Kv = HashMap<String, String>;
fn g<T: std::str::FromStr>(kv: &Kv, p: &str, k: &str, d: T) -> T {
    kv.get(&format!("{p}.{k}"))
        .or_else(|| kv.get(k))
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}
struct Side {
    cp: EvalCheckpoint,
    cfg: SearchConfig,
    kn: Knobs,
    mc: Option<taikyoku_shogi::search::Mc>,
}
fn side(path: &str, kv: &Kv, p: &str) -> Side {
    let cp = EvalCheckpoint::load_path(path).unwrap();
    let mut cfg: SearchConfig = cp.search_defaults.clone().into();
    cfg.depth = g(kv, p, "depth", 8);
    if let Some(q) = kv.get(&format!("{p}.qd")) {
        cfg.quiescence_depth = q.parse().unwrap();
    }
    let ms: u64 = g(kv, p, "ms", 0);
    if ms > 0 {
        cfg.max_time_ms = Some(ms)
    }
    let kn = Knobs {
        res_scale: g(kv, p, "res", 1.0),
        noise_amp: g(kv, p, "noise", 0),
        node_limit: g(kv, p, "nl", 0),
        fut: g(kv, p, "fut", -1),
        pass1: g(kv, p, "pass1", 0) == 1,
        keep_tt: g(kv, p, "keep", 0) == 1,
        stats: false,
        lmr: g(kv, p, "lmr", 0),
        tpm: g(kv, p, "tpm", 0),
        tp: g(kv, p, "tp", 0),
        asp2: g(kv, p, "asp2", 0) == 1,
        aspw: g(kv, p, "aspw", 0),
        lm: g(kv, p, "lm", 0) == 1,
        lf: g(kv, p, "lf", 0),
        qcap: g(kv, p, "qcap", 1),
        sel: g(kv, p, "sel", 0),
        selk: g(kv, p, "selk", 0),
        selv: g(kv, p, "selv", 0),
        nf: g(kv, p, "nf", 0) == 1,
        wt: g(kv, p, "wt", 1.0),
        wf: g(kv, p, "wf", 0.0),
        adapt: g(kv, p, "adapt", 0),
        rk: g(kv, p, "rk", 0),
        rkd: g(kv, p, "rkd", 2),
        rka: g(kv, p, "rka", 0) == 1,
        part: g(kv, p, "part", 0) == 1,
        stg: g(kv, p, "stg", 0) == 1,
        fc: g(kv, p, "fc", -1),
        lc: g(kv, p, "lc", 0),
        lr: g(kv, p, "lr", 0),
        dw: g(kv, p, "dw", 0),
        rw: g(kv, p, "rw", 0),
        sc: g(kv, p, "sc", 0),
        scm: g(kv, p, "scm", 0),
        polk: g(kv, p, "polk", 0),
        pold: g(kv, p, "pold", 2),
        polc: g(kv, p, "polc", 0.0),
        polh: g(kv, p, "polh", 0),
        polr: g(kv, p, "polr", 0),
    };
    let mc = (g(kv, p, "mcts", 0) == 1).then(|| taikyoku_shogi::search::Mc {
        ms,
        sims: g(kv, p, "sims", 0),
        c: g(kv, p, "c", 1.0),
        s: g(kv, p, "sq", 250.0),
        w: g(kv, p, "w", 64),
        mm: g(kv, p, "mm", 0.0),
        t: g(kv, p, "temp", 1.0),
    });
    Side { cp, cfg, kn, mc }
}
/// Take a set of pieces of one class, worth about `target`, off one side. Returns the worth and number taken.
fn take_off(
    st: &mut GameState,
    c: Color,
    class: &str,
    target: f32,
    w: &taikyoku_shogi::eval::EvalWeights,
    seed: u64,
) -> (f32, usize) {
    use taikyoku_shogi::piece::PieceType as T;
    let mut v: Vec<(f32, taikyoku_shogi::position::Position)> = st
        .get_board()
        .pieces_by_color(c)
        .iter()
        .filter_map(|p| {
            let x = taikyoku_shogi::eval::material_piece_value(p, w);
            let roy = matches!(p.piece_type, T::King | T::CrownPrince);
            let ok = match class {
                "prince" => p.piece_type == T::CrownPrince,
                "king" => p.piece_type == T::King,
                "major" => !roy && x >= 300.0,
                "middle" => !roy && (30.0..300.0).contains(&x),
                "small" => !roy && x < 30.0,
                "rangecap" => matches!(
                    p.piece_type,
                    T::ViceGeneral
                        | T::FlyingCrocodile
                        | T::FlyingGeneral
                        | T::FierceDragon
                        | T::BishopGeneral
                ),
                t => format!("{:?}", p.piece_type) == t,
            };
            ok.then_some((x, p.position))
        })
        .collect();
    let mut z = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut rnd = |n: usize| {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        (z >> 11) as usize % n
    };
    let one = !matches!(class, "major" | "middle" | "small" | "rangecap");
    let mut best: (f32, f32, Vec<taikyoku_shogi::position::Position>) = (f32::MAX, 0.0, vec![]);
    for _ in 0..(if one { 1 } else { 300 }) {
        for i in (1..v.len()).rev() {
            let j = rnd(i + 1);
            v.swap(i, j);
        }
        let mut t = 0.0;
        let mut q = vec![];
        for (x, p) in &v {
            if one || t + x <= target * 1.03 {
                t += x;
                q.push(*p);
                if one {
                    break;
                }
            }
            if t >= target * 0.97 {
                break;
            }
        }
        let e = (t - target).abs();
        if e < best.0 {
            best = (e, t, q);
        }
        if best.0 <= target * 0.03 {
            break;
        }
    }
    for p in &best.2 {
        st.remove_piece(*p);
    }
    (best.1, best.2.len())
}
/// Take the same number of pieces of every type off both sides (kings, princes and the types in `keep` stay): both lose `f` of what the side with fewer has.
fn thin(st: &mut GameState, f: f64, keep: &[&str], seed: u64) -> usize {
    use std::collections::BTreeMap;
    use taikyoku_shogi::piece::PieceType as T;
    let mut z = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut rnd = |n: usize| {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        (z >> 11) as usize % n
    };
    let mut gone = 0;
    let mut m: [BTreeMap<String, Vec<taikyoku_shogi::position::Position>>; 2] =
        [BTreeMap::new(), BTreeMap::new()];
    for (i, c) in [Color::Black, Color::White].into_iter().enumerate() {
        for p in st.get_board().pieces_by_color(c) {
            let n = format!("{:?}", p.piece_type);
            if !matches!(p.piece_type, T::King | T::CrownPrince) && !keep.contains(&n.as_str()) {
                m[i].entry(n).or_default().push(p.position);
            }
        }
        for v in m[i].values_mut() {
            v.sort_by_key(|p| (p.rank(), p.file()));
        }
    }
    let names: Vec<String> = m[0].keys().cloned().collect();
    for n in names {
        let k = m[0][&n].len().min(m[1].get(&n).map_or(0, |v| v.len()));
        let mut q = 0;
        for _ in 0..k {
            if (rnd(1_000_000) as f64) < f * 1e6 {
                q += 1;
            }
        }
        for i in 0..2 {
            let mut v = m[i].get(&n).cloned().unwrap_or_default();
            for _ in 0..q {
                let j = rnd(v.len());
                st.remove_piece(v.swap_remove(j));
                gone += 1;
            }
        }
    }
    gone
}
fn main() {
    let mut pos = vec![];
    let mut kv = Kv::new();
    for a in std::env::args().skip(1) {
        if let Some((k, v)) = a.split_once('=') {
            kv.insert(k.into(), v.into());
        } else {
            pos.push(a);
        }
    }
    let (shard, shards): (usize, usize) = (g(&kv, "", "shard", 0), g(&kv, "", "shards", 1));
    let pairs: usize = g(&kv, "", "pairs", 10);
    let maxply: usize = g(&kv, "", "maxply", 500);
    let adj: i32 = g(&kv, "", "adj", 2000);
    let a = side(&pos[1], &kv, "a");
    let b = side(&pos[2], &kv, "b");
    for (i, p) in ["a", "b"].iter().enumerate() {
        if let Some(m) = kv.get(&format!("{p}.net")) {
            taikyoku_shogi::labnn::put(i as u8, taikyoku_shogi::labnn::Mlp::load(m));
        }
    }
    let judge = kv
        .get("judge")
        .map(|p| EvalCheckpoint::load_path(p).unwrap());
    let jw = judge.as_ref().map_or(&a.cp.weights, |c| &c.weights);
    if let Some(f) = kv.get("pick") {
        // the move side A picks in each listed position
        let mut games: HashMap<u64, taikyoku_shogi::training::record::GameRecordV2> =
            HashMap::new();
        for (n, l) in std::io::BufReader::new(std::fs::File::open(f).unwrap())
            .lines()
            .enumerate()
        {
            if n % shards != shard {
                continue;
            }
            let r: Value = serde_json::from_str(&l.unwrap()).unwrap();
            let (s, i) = (
                r["slot"].as_u64().unwrap(),
                r["i"].as_u64().unwrap() as usize,
            );
            let q = games.entry(s).or_insert_with(|| {
                serde_json::from_str(
                    &std::fs::read_to_string(format!("games/{s}.json")).unwrap(),
                )
                .unwrap()
            });
            let mut st = q.start.to_state().unwrap();
            for m in &q.moves[..i] {
                st.make_move(taikyoku_shogi::game_history::GameHistory::record_to_move(m).unwrap());
            }
            let all = st.generate_legal_moves_mode(taikyoku_shogi::game_state::LegalMoveGen::All);
            lab::set(a.kn);
            lab::set_slot(0);
            taikyoku_shogi::search::lab_forget();
            let t0 = std::time::Instant::now();
            let (m, n, d, x) = if let Some(mc) = a.mc {
                let o = taikyoku_shogi::search::lab_mcts(&st, &a.cp.weights, &a.cfg, mc);
                (o.best, o.sims, o.depth, o.expanded)
            } else {
                let o = search(&st, &a.cp.weights, &a.cfg);
                (o.best_move, o.nodes, o.completed_depth, 0)
            };
            println!(
                "{}",
                json!({"slot": s, "i": i, "m": m.as_ref().and_then(|m| all.iter().position(|q| q == m)), "n": n, "d": d, "x": x, "ms": t0.elapsed().as_millis() as u64})
            );
        }
        return;
    }
    let starts: Vec<Value> =
        std::io::BufReader::new(std::fs::File::open(kv.get("starts").unwrap_or(&pos[0])).unwrap())
            .lines()
            .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
            .collect();
    for (i, s) in starts.iter().take(pairs).enumerate() {
        if i % shards != shard {
            continue;
        }
        let game: GameRecordV2 =
            serde_json::from_str(&std::fs::read_to_string(s["game"].as_str().unwrap()).unwrap())
                .unwrap();
        let ply = s["ply"].as_u64().unwrap() as usize;
        for a_black in [true, false] {
            taikyoku_shogi::search::lab_forget();
            let mut st: GameState = game.start.to_state().unwrap();
            for r in &game.moves[..ply - 1] {
                st.make_move(GameHistory::record_to_move(r).unwrap());
            }
            let th: f64 = g(&kv, "", "thin", 0.0);
            if th > 0.0 {
                thin(
                    &mut st,
                    th,
                    &[
                        "HookMover",
                        "ViceGeneral",
                        "FlyingCrocodile",
                        "FlyingGeneral",
                        "FierceDragon",
                        "BishopGeneral",
                    ],
                    (i as u64 + g(&kv, "", "tseed", 0u64) * 1000) * 104729 + 7,
                );
            }
            // handicap: A loses pieces of class rma worth rmt, B loses class rmb worth what A really lost (times rmx)
            let mut took = json!(null);
            if let Some(ca) = kv.get("rma") {
                let (bc, wc) = (Color::Black, Color::White);
                let (ac, oc) = if a_black { (bc, wc) } else { (wc, bc) };
                let sd = i as u64 * 7919 + 13 + g(&kv, "", "tseed", 0u64) * 1_000_003;
                let (x, n) = take_off(&mut st, ac, ca, g(&kv, "", "rmt", 800.0), jw, sd);
                let (y, m) = match kv.get("rmb") {
                    Some(cb) => take_off(
                        &mut st,
                        oc,
                        cb,
                        g(&kv, "", "rmu", x) * g(&kv, "", "rmx", 1.0),
                        jw,
                        sd + 1,
                    ),
                    None => (0.0, 0),
                };
                took = json!([x, n, y, m]);
            }
            let np0 = [
                st.get_board().pieces_by_color(Color::Black).len(),
                st.get_board().pieces_by_color(Color::White).len(),
            ];
            let mut mcs = [0u64; 4];
            let mut gain = [0i64; 2];
            let mut promos: [Vec<Value>; 2] = [vec![], vec![]];
            let mut last = [0i32; 2];
            let mut ring: Vec<i32> = vec![];
            let mut streak = 0i32;
            let mut n = 0;
            let mut nodes = [0u64; 2];
            let mut depth = [0u64; 2];
            let mut cnt = [0u64; 2];
            let mut think = [0u64; 2];
            let track = kv.get("track").map_or("HookMover", |x| x.as_str());
            let mut capv = [[0f32; 3]; 2];
            let mut capn = [[0u32; 3]; 2];
            let mut life = [-1i64; 2];
            let (res, why) = loop {
                if let Some(w) = st.get_winner() {
                    break (if w == Color::Black { 1.0 } else { 0.0 }, "royal");
                }
                if st.is_draw_by_progress_rule()
                    || st.is_draw_by_fivefold_repetition()
                    || st.is_draw_by_insufficient_material()
                {
                    break (0.5, "draw");
                }
                if n >= maxply {
                    let e = ring.iter().rev().take(8).sum::<i32>() / 8;
                    break (
                        if e > 700 {
                            1.0
                        } else if e < -700 {
                            0.0
                        } else {
                            0.5
                        },
                        "maxply",
                    );
                }
                let black = st.get_current_turn() == Color::Black;
                let ai = usize::from(black != a_black);
                let sd = if ai == 0 { &a } else { &b };
                lab::set(sd.kn);
                lab::set_slot(ai as u8);
                lab::set_n2([
                    st.get_board().pieces_by_color(Color::Black).len() as i32,
                    st.get_board().pieces_by_color(Color::White).len() as i32,
                ]);
                lab::set_n0(
                    (st.get_board().pieces_by_color(Color::Black).len()
                        + st.get_board().pieces_by_color(Color::White).len())
                        as i32,
                );
                let t0 = std::time::Instant::now();
                let r = if let Some(mc) = sd.mc {
                    let o = taikyoku_shogi::search::lab_mcts(&st, &sd.cp.weights, &sd.cfg, mc);
                    mcs[0] += o.sims;
                    mcs[1] += o.expanded;
                    mcs[2] += 1;
                    mcs[3] += u64::from(o.depth);
                    (o.best, o.score, o.sims, o.depth)
                } else {
                    let r = search(&st, &sd.cp.weights, &sd.cfg);
                    (r.best_move, r.score, r.nodes, r.completed_depth)
                };
                think[ai] += t0.elapsed().as_micros() as u64;
                nodes[ai] += r.2;
                depth[ai] += u64::from(r.3);
                cnt[ai] += 1;
                let Some(mv) = r.0 else {
                    break (if black { 0.0 } else { 1.0 }, "nomove");
                };
                last[ai] = if black { r.1 } else { -r.1 };
                if mv.promoted {
                    if let Some(p) = st.get_board().get_piece(mv.from) {
                        let t = taikyoku_shogi::eval::lab_walkers(&a.cp.weights);
                        if !p.is_promoted && t[p.piece_type as usize].0 > 0.0 {
                            promos[ai].push(json!([format!("{:?}", p.piece_type), n]));
                        }
                    }
                }
                let kind = st.get_board().get_piece(mv.from).map_or(2, |p| {
                    use taikyoku_shogi::piece::PieceType as T;
                    match p.piece_type {
                        t if format!("{t:?}") == track => 0,
                        T::ViceGeneral
                        | T::FlyingCrocodile
                        | T::FlyingGeneral
                        | T::FierceDragon
                        | T::BishopGeneral => 1,
                        _ => 2,
                    }
                });
                let opp = if black { Color::White } else { Color::Black };
                let worth = |s: &GameState| -> f32 {
                    s.get_board()
                        .pieces_by_color(opp)
                        .iter()
                        .map(|p| taikyoku_shogi::eval::material_piece_value(p, jw))
                        .sum()
                };
                let w0 = worth(&st);
                let rc = |s: &taikyoku_shogi::game_state::GameState, c| {
                    taikyoku_shogi::search::lab_royals(s, c)
                };
                let mover = st.get_current_turn();
                let r0 = rc(&st, mover);
                st.make_move(mv);
                n += 1;
                if rc(&st, mover) > r0 {
                    gain[ai] = n as i64;
                }
                let w1 = w0 - worth(&st);
                if w1 > 0.0 {
                    capv[ai][kind] += w1;
                    capn[ai][kind] += 1;
                }
                for (k, c) in [Color::Black, Color::White].into_iter().enumerate() {
                    let s = usize::from((k == 0) != a_black);
                    if life[s] < 0
                        && !st
                            .get_board()
                            .pieces_by_color(c)
                            .iter()
                            .any(|p| format!("{:?}", p.piece_type) == track)
                    {
                        life[s] = n as i64;
                    }
                }
                // neutral adjudication: the shared static score (Black's view), not either side's search score
                lab::set(lab::OFF);
                let e = taikyoku_shogi::eval::evaluate(&st, jw);
                let e = if st.get_current_turn() == Color::Black {
                    e
                } else {
                    -e
                };
                ring.push(e);
                if e.abs() >= adj {
                    streak = if streak.signum() == e.signum() {
                        streak + e.signum()
                    } else {
                        e.signum()
                    };
                } else {
                    streak = 0;
                }
                if streak.abs() >= 8 {
                    break (if streak > 0 { 1.0 } else { 0.0 }, "adj");
                }
            };
            let sa = if a_black { res } else { 1.0 - res };
            let walked: Vec<Value> = [Color::Black, Color::White]
                .iter()
                .map(|c| {
                    let t = taikyoku_shogi::eval::lab_walkers(&a.cp.weights);
                    json!(st
                        .get_board()
                        .pieces_by_color(*c)
                        .iter()
                        .filter(|p| p.is_promoted
                            && p.base_piece_type.is_some_and(|q| t[q as usize].0 > 0.0))
                        .count())
                })
                .collect();
            let des: Vec<Value> = [Color::Black, Color::White]
                .iter()
                .map(|c| {
                    let q = st.get_board().pieces_by_color(*c);
                    json!(q
                        .iter()
                        .find(|p| p.piece_type == taikyoku_shogi::piece::PieceType::DrunkenElephant)
                        .map(|p| p.position.rank()))
                })
                .collect();
            println!(
                "{}",
                json!({"mc": mcs, "pol": taikyoku_shogi::labnn::USED.with(|u| u.get()), "capv": capv, "capn": capn, "life": life, "promos": promos, "walked": walked, "took": took, "de": des, "gain": gain, "royals": [taikyoku_shogi::search::lab_royals(&st, Color::Black), taikyoku_shogi::search::lab_royals(&st, Color::White)], "start": format!("{}-{}", s["id"].as_str().map_or_else(|| s["id"].to_string(), |x| x.to_string()), g(&kv, "", "tseed", 0u64)), "np0": np0, "a_black": a_black, "a": sa, "why": why, "end": ring.last(), "ta": think[0] / 1000 / cnt[0].max(1), "tb": think[1] / 1000 / cnt[1].max(1), "plies": n, "na": nodes[0] / cnt[0].max(1), "nb": nodes[1] / cnt[1].max(1), "da": depth[0] as f64 / cnt[0].max(1) as f64, "db": depth[1] as f64 / cnt[1].max(1) as f64})
            );
            let _ = std::io::stdout().flush();
        }
    }
}
