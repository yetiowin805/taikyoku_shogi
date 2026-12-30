//! Scratch: export positions, per-square context and per-move features. nnx AGENT.json OUTPREFIX PERGAME shard=i/n GAMES...
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};
use taikyoku_shogi::{
    board::Board,
    eval::{evaluate, material_piece_value, EvalCheckpoint, EvalWeights},
    game_history::GameHistory,
    game_state::{GameState, LegalMoveGen, Move},
    movement::{MovementConfig, MovementGenerator},
    piece::{Color, Piece},
    position::Position,
    search::{lab_order, lab_royals},
    training::record::GameRecordV2,
};
fn code(p: &Piece, me: Color) -> u16 {
    1 + p.piece_type as u16
        + if p.is_promoted { 512 } else { 0 }
        + if p.color != me { 1024 } else { 0 }
}
fn sq(p: Position, me: Color) -> u16 {
    (if me == Color::Black {
        p.to_index()
    } else {
        1295 - p.to_index()
    }) as u16
}
fn bucket(v: f32) -> u8 {
    if v <= 0.0 {
        0
    } else {
        ((v + 1.0).ln() * 20.0).round().min(250.0) as u8 + 1
    }
}
struct Cap {
    enemy: f32,
    own: f32,
    n_enemy: u8,
    n_own: u8,
    royal: bool,
}
fn capture(b: &Board, m: &Move, w: &EvalWeights) -> Cap {
    let me = b.get_piece(m.from).unwrap();
    let mut sqs: Vec<Position> = vec![m.to];
    if let Some(v) = m.intermediate() {
        sqs.push(v);
    }
    if let Some(p) = m.free_eagle_path() {
        for q in p.iter().skip(1) {
            if !sqs.contains(q) {
                sqs.push(*q);
            }
        }
    } else if MovementConfig::uses_capturing_range(&me, m.from, m.to) {
        for p in b.pieces_between(m.from, m.to) {
            sqs.push(p.position);
        }
    }
    let mut c = Cap {
        enemy: 0.0,
        own: 0.0,
        n_enemy: 0,
        n_own: 0,
        royal: false,
    };
    for s in sqs {
        if s == m.from {
            continue;
        }
        if let Some(p) = b.get_piece(s) {
            let v = material_piece_value(&p, w);
            if p.color == me.color {
                c.own += v;
                c.n_own = c.n_own.saturating_add(1);
            } else {
                c.enemy += v;
                c.n_enemy = c.n_enemy.saturating_add(1);
                if p.piece_type.is_royal() {
                    c.royal = true;
                }
            }
        }
    }
    c
}
/// best net capture for the side to move: victim(s) minus own losses minus the capturer if the landing square is defended
fn best_take(
    st: &GameState,
    w: &EvalWeights,
    buf: &mut Vec<Move>,
) -> (f32, Option<(Position, Position)>, bool) {
    st.generate_legal_moves_mode_into(LegalMoveGen::CapturesOnly, buf);
    let b = st.get_board();
    let me = st.get_current_turn();
    let one = lab_royals(st, me.opposite()) == 1;
    let mut best = (0.0f32, None, false);
    let mut def: HashMap<Position, bool> = HashMap::new();
    for m in buf.iter() {
        let c = capture(b, m, w);
        if c.royal && one {
            return (5000.0, Some((m.from, m.to)), true);
        }
        let mut g = c.enemy - c.own;
        if g <= best.0 {
            continue;
        }
        if *def
            .entry(m.to)
            .or_insert_with(|| b.is_position_attacked_by_color(m.to, me.opposite()))
        {
            g -= material_piece_value(&b.get_piece(m.from).unwrap(), w);
        }
        if g > best.0 {
            best = (g, Some((m.from, m.to)), false);
        }
    }
    best
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cp = EvalCheckpoint::load_path(&a[0]).unwrap();
    let w = &cp.weights;
    let per: usize = a[2].parse().unwrap();
    let mut f: Vec<BufWriter<std::fs::File>> = ["board", "rays", "moves"]
        .iter()
        .map(|n| BufWriter::new(std::fs::File::create(format!("{}.{n}", a[1])).unwrap()))
        .collect();
    let mut meta = BufWriter::new(std::fs::File::create(format!("{}.meta.jsonl", a[1])).unwrap());
    let mut off = 0u64;
    for path in &a[3..] {
        let game: GameRecordV2 =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let n = game.moves.len();
        let slot: u64 = std::path::Path::new(path)
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        // jittered even spacing over the game
        let mut want: HashSet<usize> = HashSet::new();
        let mut x = slot.wrapping_mul(6364136223846793005).wrapping_add(1);
        for i in 0..per.min(n) {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = (x >> 33) as f64 / (1u64 << 31) as f64;
            want.insert(((i as f64 + u) * n as f64 / per.min(n) as f64) as usize);
        }
        let mut st = game.start.to_state().unwrap();
        let mut seen: HashSet<u64> = HashSet::new();
        let mut mvs = vec![];
        let mut buf = vec![];
        for i in 0..n {
            let played = GameHistory::record_to_move(&game.moves[i]).unwrap();
            seen.insert(st.repetition_key());
            if want.contains(&i) {
                let me = st.get_current_turn();
                st.generate_legal_moves_mode_into(LegalMoveGen::All, &mut mvs);
                let target = mvs.iter().position(|m| *m == played);
                if mvs.len() > 1 {
                    if let Some(target) = target {
                        let b = st.get_board();
                        let val = |p: Position| {
                            b.get_piece(p).map_or(0.0, |q| material_piece_value(&q, w))
                        };
                        let mut occ = vec![0u16; 1296];
                        let mut cnt = vec![[0u8; 2]; 1296];
                        let mut mn = vec![[f32::MAX; 2]; 1296];
                        for c in [me, me.opposite()] {
                            for p in b.pieces_by_color(c) {
                                occ[sq(p.position, me) as usize] = code(p, me);
                            }
                        }
                        let opp = st.with_opponent_turn();
                        let om = opp.generate_legal_moves_mode(LegalMoveGen::All);
                        for (k, l) in [(0usize, &mvs), (1, &om)] {
                            let mut s: HashSet<(Position, Position)> = HashSet::new();
                            for m in l {
                                if s.insert((m.from, m.to)) {
                                    let q = sq(m.to, me) as usize;
                                    cnt[q][k] = cnt[q][k].saturating_add(1);
                                    mn[q][k] = mn[q][k].min(val(m.from));
                                }
                            }
                        }
                        for (k, c) in [(0usize, me), (1, me.opposite())] {
                            for p in b.pieces_by_color(c) {
                                if b.is_position_attacked_by_color(p.position, c) {
                                    cnt[sq(p.position, me) as usize][k] = 1;
                                }
                            }
                        }
                        for q in 0..1296 {
                            f[0].write_all(&occ[q].to_le_bytes()).unwrap();
                            f[0].write_all(&[
                                cnt[q][0],
                                cnt[q][1],
                                if mn[q][0] == f32::MAX {
                                    0
                                } else {
                                    bucket(mn[q][0])
                                },
                                if mn[q][1] == f32::MAX {
                                    0
                                } else {
                                    bucket(mn[q][1])
                                },
                            ])
                            .unwrap();
                        }
                        for q in 0..1296i32 {
                            let (y, xx) = (q / 36, q % 36);
                            for (dx, dy) in [
                                (0, 1),
                                (1, 1),
                                (1, 0),
                                (1, -1),
                                (0, -1),
                                (-1, -1),
                                (-1, 0),
                                (-1, 1),
                            ] {
                                let (mut cx, mut cy, mut d) = (xx + dx, y + dy, 1u8);
                                let mut o = 0u16;
                                while (0..36).contains(&cx) && (0..36).contains(&cy) {
                                    o = occ[(cy * 36 + cx) as usize];
                                    if o != 0 {
                                        break;
                                    }
                                    cx += dx;
                                    cy += dy;
                                    d += 1;
                                }
                                f[1].write_all(&[d]).unwrap();
                                f[1].write_all(&o.to_le_bytes()).unwrap();
                            }
                        }
                        let pass = best_take(&opp, w, &mut buf);
                        let stat = evaluate(&st, w);
                        let prev = (i > 0)
                            .then(|| GameHistory::record_to_move(&game.moves[i - 1]).unwrap());
                        let prev2 = (i > 1)
                            .then(|| GameHistory::record_to_move(&game.moves[i - 2]).unwrap());
                        let mq = |m: &Option<Move>| {
                            m.as_ref().map(|m| {
                                json!([
                                    sq(m.from, me),
                                    sq(m.to, me),
                                    m.intermediate().map(|v| sq(v, me))
                                ])
                            })
                        };
                        let (r0, r1) = (lab_royals(&st, me), lab_royals(&st, me.opposite()));
                        writeln!(meta, "{}", json!({"slot": slot, "i": i, "n": n, "black": me == Color::Black, "off": off, "k": mvs.len(), "t": target, "stat": if me == Color::Black { stat } else { -stat }, "roy": [r0, r1], "np": [b.pieces_by_color(me).len(), b.pieces_by_color(me.opposite()).len()], "pass": [pass.0, pass.1.map(|(x, y)| [sq(x, me), sq(y, me)]), pass.2], "prev": mq(&prev), "prev2": mq(&prev2)})).unwrap();
                        let list = mvs.clone();
                        let mut work = st.clone();
                        for m in &list {
                            let mover = st.get_board().get_piece(m.from).unwrap();
                            let c = capture(st.get_board(), m, w);
                            let order = lab_order(&st, w, m);
                            let mv0 = material_piece_value(&mover, w);
                            let undo = work.make_move_for_search(m.clone()).unwrap();
                            let wb = work.get_board();
                            let after = wb.get_piece(m.to).unwrap();
                            let mv1 = material_piece_value(&after, w);
                            let safe = !wb.is_position_attacked_by_color(m.to, me.opposite());
                            let rep = seen.contains(&work.repetition_key());
                            let (mut t1, mut t2) = (0f32, 0f32);
                            for q in MovementGenerator::generate_targets(
                                &after,
                                wb,
                                &MovementConfig::for_piece(&after).capabilities,
                            ) {
                                if let Some(v) = wb.get_piece(q) {
                                    if v.color != me {
                                        let x = material_piece_value(&v, w);
                                        if x > t1 {
                                            t1 = x;
                                        }
                                        if x > t2
                                            && !wb.is_position_attacked_by_color(q, me.opposite())
                                        {
                                            t2 = x;
                                        }
                                    }
                                }
                            }
                            let won = c.royal && r1 == 1;
                            let r = if won {
                                (0.0, None, false)
                            } else {
                                best_take(&work, w, &mut buf)
                            };
                            work.unmake_move_for_search(undo);
                            let flags = u8::from(m.promoted)
                                | u8::from(m.is_two_step()) << 1
                                | u8::from(m.is_free_eagle()) << 2
                                | u8::from(c.n_enemy > 0) << 3
                                | u8::from(c.royal) << 4
                                | u8::from(safe) << 5
                                | u8::from(rep) << 6
                                | u8::from(r.2) << 7;
                            let o = &mut f[2];
                            for v in [
                                sq(m.from, me),
                                sq(m.to, me),
                                m.intermediate().map_or(65535, |v| sq(v, me)),
                                code(&mover, me),
                                code(&after, me),
                            ] {
                                o.write_all(&v.to_le_bytes()).unwrap();
                            }
                            o.write_all(&[flags, c.n_enemy, c.n_own, 0, 0, 0]).unwrap();
                            for v in [c.enemy, c.own, mv0, mv1, order as f32, t1, t2, r.0] {
                                o.write_all(&v.to_le_bytes()).unwrap();
                            }
                        }
                        off += list.len() as u64;
                    } else {
                        eprintln!("unmatched {slot} {i}");
                    }
                }
            }
            st.make_move(played);
        }
    }
}
