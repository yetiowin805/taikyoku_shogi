//! Scratch: move features and a small move scorer, matching nn/data.py `dense` and nn/net.py `Net` (ids + squares).
use crate::{
    board::Board,
    eval::{evaluate, material_piece_value, EvalWeights},
    game_state::{GameState, LegalMoveGen, Move},
    movement::{MovementConfig, MovementGenerator},
    piece::{Color, Piece},
    position::Position,
    search::lab_royals,
};
use std::collections::{HashMap, HashSet};
pub const CHEAP: usize = 40;
pub const DENSE: usize = 49;
pub fn code(p: &Piece, me: Color) -> usize {
    1 + p.piece_type as usize
        + if p.is_promoted { 512 } else { 0 }
        + if p.color != me { 1024 } else { 0 }
}
pub fn sq(p: Position, me: Color) -> usize {
    if me == Color::Black {
        p.to_index()
    } else {
        1295 - p.to_index()
    }
}
fn bucket(v: f32) -> u8 {
    if v <= 0.0 {
        0
    } else {
        ((v + 1.0).ln() * 20.0).round().min(250.0) as u8 + 1
    }
}
fn lg(v: f32) -> f32 {
    v.signum() * v.abs().ln_1p() / 3.0 * f32::from(v != 0.0)
}
struct Cap {
    enemy: f32,
    own: f32,
    royal: bool,
    any: bool,
}
fn capture(b: &Board, m: &Move, w: &EvalWeights) -> Cap {
    let me = b.get_piece(m.from).unwrap();
    let mut c = Cap {
        enemy: 0.0,
        own: 0.0,
        royal: false,
        any: false,
    };
    let mut take = |s: Position| {
        if s == m.from {
            return;
        }
        if let Some(p) = b.get_piece(s) {
            let v = material_piece_value(&p, w);
            if p.color == me.color {
                c.own += v;
            } else {
                c.enemy += v;
                c.any = true;
                c.royal |= p.piece_type.is_royal();
            }
        }
    };
    take(m.to);
    let via = m.intermediate();
    if let Some(v) = via {
        if v != m.to {
            take(v);
        }
    }
    if let Some(p) = m.free_eagle_path() {
        for (i, q) in p.iter().enumerate().skip(1) {
            if *q != m.to && Some(*q) != via && !p[1..i].contains(q) {
                take(*q);
            }
        }
    } else if MovementConfig::uses_capturing_range(&me, m.from, m.to) {
        for p in b.pieces_between(m.from, m.to) {
            take(p.position);
        }
    }
    c
}
pub struct Def {
    v: Vec<u8>,
}
impl Def {
    pub fn new() -> Self {
        Def { v: vec![0; 1296] }
    }
    fn clear(&mut self) {
        self.v.fill(0);
    }
    fn get(&mut self, b: &Board, p: Position, c: Color) -> bool {
        let i = p.to_index();
        if self.v[i] == 0 {
            self.v[i] = 1 + u8::from(b.is_position_attacked_by_color(p, c));
        }
        self.v[i] == 2
    }
}
/// Best capture for the side to move after subtracting own losses and, if the landing square is defended, the capturer.
pub fn best_take(
    st: &GameState,
    w: &EvalWeights,
    buf: &mut Vec<Move>,
    def: &mut Def,
) -> (f32, Option<(Position, Position)>, bool) {
    st.generate_legal_moves_mode_into(LegalMoveGen::CapturesOnly, buf);
    let b = st.get_board();
    let me = st.get_current_turn();
    let one = lab_royals(st, me.opposite()) == 1;
    let mut best = (0.0f32, None, false);
    def.clear();
    for m in buf.iter() {
        let c = capture(b, m, w);
        if c.royal && one {
            return (5000.0, Some((m.from, m.to)), true);
        }
        let mut g = c.enemy - c.own;
        if g <= best.0 {
            continue;
        }
        if def.get(b, m.to, me.opposite()) {
            g -= material_piece_value(&b.get_piece(m.from).unwrap(), w);
        }
        if g > best.0 {
            best = (g, Some((m.from, m.to)), false);
        }
    }
    best
}
pub struct Feat {
    pub dense: Vec<f32>,
    pub ids: Vec<[u16; 5]>,
}
pub fn features(st: &GameState, w: &EvalWeights, mvs: &[Move], after: u8) -> Feat {
    let me = st.get_current_turn();
    let him = me.opposite();
    let b = st.get_board();
    let mut buf = vec![];
    let mut def = Def::new();
    let val = |p: Position| b.get_piece(p).map_or(0.0, |q| material_piece_value(&q, w));
    let opp = st.with_opponent_turn();
    let om = opp.generate_legal_moves_mode(LegalMoveGen::All);
    let mut cnt = vec![[0u8; 2]; 1296];
    let mut mn = vec![[f32::MAX; 2]; 1296];
    let mut last = vec![u16::MAX; 1296 * 2];
    for (k, l) in [(0usize, mvs), (1, &om[..])] {
        let mut far: HashSet<(Position, Position)> = HashSet::new();
        for m in l {
            let (f, q) = (m.from.to_index(), sq(m.to, me));
            if last[q * 2 + k] == f as u16 {
                continue;
            }
            last[q * 2 + k] = f as u16;
            if (m.is_two_step() || m.is_free_eagle() || m.promoted || cnt[q][k] > 0)
                && !far.insert((m.from, m.to))
            {
                continue;
            }
            if !(m.is_two_step() || m.is_free_eagle() || m.promoted || cnt[q][k] > 0) {
                far.insert((m.from, m.to));
            }
            cnt[q][k] = cnt[q][k].saturating_add(1);
            mn[q][k] = mn[q][k].min(val(m.from));
        }
    }
    for (k, c) in [(0usize, me), (1, him)] {
        for p in b.pieces_by_color(c) {
            if b.is_position_attacked_by_color(p.position, c) {
                cnt[sq(p.position, me)][k] = 1;
            }
        }
    }
    let pass = best_take(&opp, w, &mut buf, &mut def);
    let stat = evaluate(st, w);
    let (p1, p2) = last_two(st);
    let (r0, r1) = (lab_royals(st, me), lab_royals(st, him));
    let np = (b.pieces_by_color(me).len() + b.pieces_by_color(him).len()) as f32;
    let ps = pass.0.min(1500.0);
    let mut out = Feat {
        dense: vec![0.0; mvs.len() * DENSE],
        ids: Vec::with_capacity(mvs.len()),
    };
    let mut work = (after == 1).then(|| st.clone());
    let ap = (after == 2).then(|| {
        let mut held = vec![false; 1296];
        for p in b.pieces_by_color(him) {
            held[p.position.to_index()] = cnt[sq(p.position, me)][1] > 0;
        }
        approx(st, w, mvs, &om, &held, &mut HashMap::new())
    });
    let xy = |i: usize| ((i % 36) as f32, (i / 36) as f32);
    for (k, (m, f)) in mvs
        .iter()
        .zip(out.dense.chunks_exact_mut(DENSE))
        .enumerate()
    {
        let mover = b.get_piece(m.from).unwrap();
        let c = capture(b, m, w);
        let mut aft = mover;
        if m.promoted {
            aft.promote();
        }
        let (v0, v1) = (
            material_piece_value(&mover, w),
            material_piece_value(&aft, w),
        );
        let (fr, to) = (sq(m.from, me), sq(m.to, me));
        let ((fx, fy), (tx, ty)) = (xy(fr), xy(to));
        let (bf, bt) = (cnt[fr], cnt[to]);
        let mb = |q: usize| {
            if mn[q][1] == f32::MAX {
                0.0
            } else {
                f32::from(bucket(mn[q][1]))
            }
        };
        f[0] = f32::from(c.any);
        f[1] = f32::from(m.promoted);
        f[2] = f32::from(m.is_two_step());
        f[3] = f32::from(m.is_free_eagle());
        f[4] = f32::from(c.royal);
        f[6] = lg(c.enemy);
        f[7] = lg(c.own);
        f[8] = lg(v0);
        f[9] = lg(v1 - v0);
        let (ta, fa, td, fd) = (bt[1] > 0, bf[1] > 0, bt[0] > 1, bf[0] > 0);
        f[10] = f32::from(ta);
        f[11] = f32::from(fa);
        f[12] = f32::from(td);
        f[13] = f32::from(fd);
        f[14] = mb(to) / 100.0;
        f[15] = mb(fr) / 100.0;
        f[16] = f32::from(bt[1]).ln_1p();
        f[17] = f32::from(bt[0]).ln_1p();
        f[18] = f32::from(bf[1]).ln_1p();
        f[19] = lg(c.enemy - c.own - if ta { v1 } else { 0.0 });
        f[20] = lg(if fa && !fd { v0 } else { 0.0 }
            + if fa && fd {
                (v0 - ((mb(fr) - 1.0).max(0.0) / 20.0).exp_m1()).max(0.0)
            } else {
                0.0
            });
        let (dx, dy) = ((tx - fx).abs(), (ty - fy).abs());
        f[21] = (ty - fy) / 10.0;
        f[22] = dx / 10.0;
        f[23] = dx.max(dy).ln_1p();
        f[24] = fy / 18.0 - 1.0;
        f[25] = ty / 18.0 - 1.0;
        f[26] = (tx - 17.5).abs() / 18.0;
        if let Some(p) = p1 {
            let q = sq(p.1, me);
            let (qx, qy) = xy(q);
            f[27] = f32::from(to == q);
            f[28] = 1.0 / (1.0 + (tx - qx).abs().max((ty - qy).abs()));
            f[29] = 1.0 / (1.0 + (fx - qx).abs().max((fy - qy).abs()));
        }
        if let Some(p) = p2 {
            let (q, q0) = (sq(p.1, me), sq(p.0, me));
            let (qx, qy) = xy(q);
            f[30] = f32::from(fr == q);
            f[31] = f32::from(fr == q && to == q0);
            f[32] = 1.0 / (1.0 + (tx - qx).abs().max((ty - qy).abs()));
        }
        f[33] = lg(ps);
        if let Some((a, v)) = pass.1 {
            f[34] = f32::from(m.from == v) * lg(ps);
            f[35] = f32::from(m.to == a) * lg(ps);
        }
        f[36] = stat.clamp(-3000, 3000) as f32 / if me == Color::Black { 1000.0 } else { -1000.0 };
        f[37] = np / 400.0 - 1.0;
        f[38] = r0 as f32 - 1.0;
        f[39] = r1 as f32 - 1.0;
        if let Some(work) = work.as_mut() {
            let undo = work.make_move_for_search(m.clone()).unwrap();
            let wb = work.get_board();
            let ap = wb.get_piece(m.to).unwrap();
            let safe = !wb.is_position_attacked_by_color(m.to, him);
            f[5] = f32::from(work.repetition_count() > 1);
            let (mut t1, mut t2) = (0f32, 0f32);
            for q in MovementGenerator::generate_targets(
                &ap,
                wb,
                &MovementConfig::for_piece(&ap).capabilities,
            ) {
                if let Some(v) = wb.get_piece(q) {
                    if v.color != me {
                        let x = material_piece_value(&v, w);
                        if x > t1 {
                            t1 = x;
                        }
                        if x > t2 && !wb.is_position_attacked_by_color(q, him) {
                            t2 = x;
                        }
                    }
                }
            }
            let r = if c.royal && r1 == 1 {
                (0.0, None, false)
            } else {
                best_take(work, w, &mut buf, &mut def)
            };
            work.unmake_move_for_search(undo);
            let rp = r.0.min(1500.0);
            f[40] = f32::from(safe);
            f[41] = lg(t1);
            f[42] = lg(t2);
            f[43] = lg(rp);
            f[44] = lg(ps - rp);
            f[45] = lg(c.enemy - c.own - rp);
            f[46] = f32::from(r.2);
            f[47] = f32::from(r.0 > pass.0 + 5.0 && !c.any);
            f[48] = f32::from(t2 > 30.0 && safe);
        }
        if let Some(ap) = &ap {
            let [r0, t2] = ap[k];
            let (safe, rp) = (!ta, r0.min(1500.0));
            f[40] = f32::from(safe);
            f[42] = lg(t2);
            f[43] = lg(rp);
            f[44] = lg(ps - rp);
            f[45] = lg(c.enemy - c.own - rp);
            f[46] = f32::from(r0 >= 5000.0);
            f[47] = f32::from(r0 > pass.0 + 5.0 && !c.any);
            f[48] = f32::from(t2 > 30.0 && safe);
        }
        out.ids.push([
            code(&mover, me) as u16,
            code(&aft, me) as u16,
            b.get_piece(m.to).map_or(0, |p| code(&p, me) as u16),
            fr as u16,
            to as u16,
        ]);
    }
    out
}
pub struct Mlp {
    pub rule: bool,
    pub after: u8,
    n: usize,
    h: usize,
    mu: Vec<f32>,
    sd: Vec<f32>,
    col: Vec<f32>,
    emb: [Vec<f32>; 5],
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
    w3: Vec<f32>,
    b3: f32,
}
impl Mlp {
    pub fn load(p: &str) -> Mlp {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        let g = |k: &str| -> Vec<f32> {
            v[k].as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap() as f32)
                .collect()
        };
        let after = if v["approx"].as_bool() == Some(true) {
            2
        } else {
            u8::from(v["after"].as_bool().unwrap())
        };
        let n = if after > 0 { DENSE } else { CHEAP };
        let (w1, b1, pe, se) = (g("w1"), g("b1"), g("pe"), g("se"));
        let h = b1.len();
        let nin = w1.len() / h;
        assert_eq!(nin, n + 96);
        let mut col = vec![0.0; n * h];
        for i in 0..n {
            for j in 0..h {
                col[i * h + j] = w1[j * nin + i];
            }
        }
        let tab = |e: &[f32], d: usize, off: usize| {
            let r = e.len() / d;
            let mut t = vec![0.0f32; r * h];
            for a in 0..r {
                for j in 0..h {
                    t[a * h + j] = (0..d).map(|k| e[a * d + k] * w1[j * nin + off + k]).sum();
                }
            }
            t
        };
        let emb = [
            tab(&pe, 24, n),
            tab(&pe, 24, n + 24),
            tab(&pe, 24, n + 48),
            tab(&se, 12, n + 72),
            tab(&se, 12, n + 84),
        ];
        Mlp {
            rule: v["rule"].as_bool() == Some(true),
            after,
            n,
            h,
            mu: g("mu"),
            sd: g("sd"),
            col,
            emb,
            b1,
            w2: g("w2"),
            b2: g("b2"),
            w3: g("w3"),
            b3: g("b3")[0],
        }
    }
    pub fn score(&self, f: &Feat) -> Vec<f32> {
        if self.rule {
            let un = |x: f32| x.signum() * ((x.abs() * 3.0).exp() - 1.0);
            return f
                .dense
                .chunks_exact(DENSE)
                .map(|d| un(d[45]) + 0.1 * un(d[42]))
                .collect();
        }
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            unsafe { self.score_avx2(f) }
        } else {
            self.score_any(f)
        }
    }
    #[target_feature(enable = "avx2,fma")]
    unsafe fn score_avx2(&self, f: &Feat) -> Vec<f32> {
        self.score_any(f)
    }
    #[inline(always)]
    fn score_any(&self, f: &Feat) -> Vec<f32> {
        let h = self.h;
        let h2 = self.b2.len();
        let mut a = vec![0.0f32; h];
        let mut o = Vec::with_capacity(f.ids.len());
        for (d, id) in f.dense.chunks_exact(DENSE).zip(&f.ids) {
            a.copy_from_slice(&self.b1);
            for (e, i) in self.emb.iter().zip(id) {
                let r = &e[usize::from(*i) * h..][..h];
                for (x, y) in a.iter_mut().zip(r) {
                    *x += y;
                }
            }
            for i in 0..self.n {
                let v = (d[i] - self.mu[i]) / self.sd[i];
                let r = &self.col[i * h..][..h];
                for (x, y) in a.iter_mut().zip(r) {
                    *x += v * y;
                }
            }
            for x in a.iter_mut() {
                *x = x.max(0.0);
            }
            let mut s = self.b3;
            for k in 0..h2 {
                let r = &self.w2[k * h..][..h];
                let mut t = [0.0f32; 16];
                for (p, q) in a.chunks_exact(16).zip(r.chunks_exact(16)) {
                    for z in 0..16 {
                        t[z] += p[z] * q[z];
                    }
                }
                s += (t.iter().sum::<f32>() + self.b2[k]).max(0.0) * self.w3[k];
            }
            o.push(s);
        }
        o
    }
}
thread_local! { static MODELS: std::cell::RefCell<HashMap<u8, std::rc::Rc<Mlp>>> = std::cell::RefCell::new(HashMap::new()); pub static USED: std::cell::Cell<[u64; 3]> = const { std::cell::Cell::new([0; 3]) }; }
pub fn put(slot: u8, m: Mlp) {
    MODELS.with(|x| x.borrow_mut().insert(slot, std::rc::Rc::new(m)));
}
pub fn get(slot: u8) -> Option<std::rc::Rc<Mlp>> {
    MODELS.with(|x| x.borrow().get(&slot).cloned())
}

type Step = (Position, Position, Color);
thread_local! { static PATH: std::cell::RefCell<Vec<Step>> = const { std::cell::RefCell::new(Vec::new()) }; }
pub fn path_push(s: Step) {
    PATH.with(|p| p.borrow_mut().push(s));
}
pub fn path_pop() {
    PATH.with(|p| {
        p.borrow_mut().pop();
    });
}
/// The last two moves of the game (joining the logged legs of a multi-leg move), oldest first.
pub fn from_history(st: &GameState) -> Vec<Step> {
    let h = st.get_move_history();
    let (me, him) = (st.get_current_turn(), st.get_current_turn().opposite());
    let mut o = vec![];
    let mut i = h.len();
    for c in [him, me] {
        if i == 0 {
            break;
        }
        let to = h[i - 1].to;
        let mut from = h[i - 1].from;
        i -= 1;
        while i > 0
            && h[i - 1].to == from
            && matches!(h[i - 1].data, crate::game_state::MoveData::Standard)
            && leg(st, i, c)
        {
            from = h[i - 1].from;
            i -= 1;
        }
        o.push((from, to, c));
    }
    o.reverse();
    o
}
/// Whether logged entry `i - 1` is an earlier leg of the move at `i`: a leg is followed by an entry that starts where it ended.
fn leg(st: &GameState, i: usize, _c: Color) -> bool {
    let h = st.get_move_history();
    i < h.len() && h[i - 1].to == h[i].from
}
pub fn path_reset(st: &GameState) {
    let v = from_history(st);
    PATH.with(|p| *p.borrow_mut() = v);
}
pub fn path_clear() {
    PATH.with(|p| p.borrow_mut().clear());
}
fn last_two(st: &GameState) -> (Option<Step>, Option<Step>) {
    let v = PATH.with(|p| p.borrow().iter().rev().take(2).copied().collect::<Vec<_>>());
    let v = if v.is_empty() {
        let mut q = from_history(st);
        q.reverse();
        q
    } else {
        v
    };
    let me = st.get_current_turn();
    let p1 = v.first().filter(|s| s.2 != me).copied();
    let p2 = v.iter().find(|s| s.2 == me).copied();
    (p1, p2)
}
/// Once-per-board approximation of the after-move features: [best reply, new safe threat] per move.
/// Reply: the best capture of a pass that the move does not dodge, block or remove; or taking the mover where it lands; or a line it uncovers.
pub fn approx(
    st: &GameState,
    w: &EvalWeights,
    mvs: &[Move],
    om: &[Move],
    held: &[bool],
    cache: &mut HashMap<(u16, bool, u16), f32>,
) -> Vec<[f32; 2]> {
    let me = st.get_current_turn();
    let him = me.opposite();
    let b = st.get_board();
    let mut def = Def::new();
    let val = |p: Position| b.get_piece(p).map_or(0.0, |q| material_piece_value(&q, w));
    let one = lab_royals(st, me) == 1;
    struct T {
        g: f32,
        a: Position,
        v: Position,
        via: Option<Position>,
        line: bool,
    }
    let mut list: Vec<T> = vec![];
    let mut att = vec![0u8; 1296];
    let mut low = vec![f32::MAX; 1296];
    let mut disc = vec![0f32; 1296];
    for m in om {
        let i = m.to.to_index();
        att[i] = att[i].saturating_add(1);
        low[i] = low[i].min(val(m.from));
        let c = capture(b, m, w);
        if !c.any {
            continue;
        }
        let mut g = c.enemy - c.own;
        if c.royal && one {
            g = 5000.0;
        } else if def.get(b, m.to, me) {
            g -= val(m.from);
        }
        let sweep = m.is_two_step()
            || m.is_free_eagle()
            || MovementConfig::uses_capturing_range(&b.get_piece(m.from).unwrap(), m.from, m.to);
        if g > 0.0 {
            list.push(T {
                g,
                a: m.from,
                v: m.to,
                via: m.intermediate(),
                line: !sweep,
            });
        }
        // what stands behind the piece that is now shielding it
        if !sweep && b.get_piece(m.to).is_some_and(|p| p.color == me) {
            let (fx, fy, tx, ty) = (
                i32::from(m.from.file()),
                i32::from(m.from.rank()),
                i32::from(m.to.file()),
                i32::from(m.to.rank()),
            );
            let (dx, dy) = (tx - fx, ty - fy);
            if dx == 0 || dy == 0 || dx.abs() == dy.abs() {
                if dx.abs().max(dy.abs()) > 1 {
                    let (sx, sy) = (dx.signum(), dy.signum());
                    let (mut x, mut y) = (tx + sx, ty + sy);
                    while (0..36).contains(&x) && (0..36).contains(&y) {
                        let q = Position::new(x as u8, y as u8).unwrap();
                        if let Some(p) = b.get_piece(q) {
                            if p.color == me {
                                let mut g = material_piece_value(&p, w);
                                if p.piece_type.is_royal() && one {
                                    g = 5000.0;
                                } else if def.get(b, q, me) {
                                    g -= val(m.from);
                                }
                                let k = m.to.to_index();
                                disc[k] = disc[k].max(g);
                            }
                            break;
                        }
                        x += sx;
                        y += sy;
                    }
                }
            }
        }
    }
    list.sort_by(|x, y| y.g.total_cmp(&x.g));
    list.truncate(64);
    let between = |a: Position, z: Position, q: Position| -> bool {
        let (ax, ay, zx, zy, qx, qy) = (
            i32::from(a.file()),
            i32::from(a.rank()),
            i32::from(z.file()),
            i32::from(z.rank()),
            i32::from(q.file()),
            i32::from(q.rank()),
        );
        let (dx, dy, ex, ey) = (zx - ax, zy - ay, qx - ax, qy - ay);
        if !(dx == 0 || dy == 0 || dx.abs() == dy.abs()) {
            return false;
        }
        let (n, k) = (dx.abs().max(dy.abs()), ex.abs().max(ey.abs()));
        k > 0 && k < n && ex == dx.signum() * k && ey == dy.signum() * k
    };
    let mut own = vec![0u8; 1296];
    for m in mvs {
        let i = m.to.to_index();
        own[i] = own[i].saturating_add(1);
    }
    mvs.iter()
        .map(|m| {
            let mover = b.get_piece(m.from).unwrap();
            let mut aft = mover;
            if m.promoted {
                aft.promote();
            }
            let v1 = material_piece_value(&aft, w);
            let sweep = MovementConfig::uses_capturing_range(&mover, m.from, m.to);
            let mut r = disc[m.from.to_index()];
            for t in &list {
                if t.g <= r {
                    break;
                }
                let gone = t.a == m.to
                    || m.intermediate() == Some(t.a)
                    || (sweep && between(m.from, m.to, t.a));
                if gone
                    || t.v == m.from
                    || (t.line && between(t.a, t.v, m.to))
                    || t.via == Some(m.to)
                {
                    continue;
                }
                r = t.g;
                break;
            }
            let i = m.to.to_index();
            let hit = if let Some(q) = b.get_piece(m.to) {
                if q.color == me {
                    false
                } else {
                    def.get(b, m.to, him)
                }
            } else {
                att[i] > 0
            };
            if hit {
                let guarded = own[i] > 1;
                let a = if low[i] == f32::MAX { 0.0 } else { low[i] };
                let mut g = if guarded { v1 - a } else { v1 };
                if aft.piece_type.is_royal() && one {
                    g = 5000.0;
                }
                r = r.max(g);
            }
            let key = (code(&aft, me) as u16, me == Color::Black, i as u16);
            let t2 = *cache.entry(key).or_insert_with(|| {
                let np = Piece {
                    position: m.to,
                    ..aft
                };
                let mut t2 = 0f32;
                for q in MovementGenerator::generate_targets(
                    &np,
                    b,
                    &MovementConfig::for_piece(&np).capabilities,
                ) {
                    if let Some(v) = b.get_piece(q) {
                        if v.color == him {
                            let x = material_piece_value(&v, w);
                            if x > t2 && !held[q.to_index()] {
                                t2 = x;
                            }
                        }
                    }
                }
                t2
            });
            [r, t2]
        })
        .collect()
}
