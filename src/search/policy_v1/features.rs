//! Policy v1 move features. Keep indices, orientation and prices in sync with
//! the lab from PR 339 (ed0e8ed). A pass estimates replies once per board.
//! Nothing here determines legality or the static score.
use crate::{
    board::Board,
    eval::{evaluate, material_piece_value, EvalWeights},
    game_state::{GameState, LegalMoveGen, Move},
    movement::{MovementConfig, MovementGenerator},
    piece::{Color, Piece},
    position::Position,
};
use std::collections::HashSet;
pub(super) const DENSE: usize = 49;
fn code(p: &Piece, me: Color) -> usize {
    1 + p.piece_type as usize
        + if p.is_promoted { 512 } else { 0 }
        + if p.color != me { 1024 } else { 0 }
}
fn sq(p: Position, me: Color) -> usize {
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
struct Def {
    v: Vec<u8>,
}
impl Def {
    fn new() -> Self {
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
fn best_take(
    st: &GameState,
    w: &EvalWeights,
    buf: &mut Vec<Move>,
    def: &mut Def,
) -> (f32, Option<(Position, Position)>, bool) {
    st.generate_legal_moves_mode_into(LegalMoveGen::CapturesOnly, buf);
    let b = st.get_board();
    let me = st.get_current_turn();
    let one = b.royal_count(me.opposite()) == 1;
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

pub(super) struct Feat {
    pub dense: Vec<f32>,
    pub ids: Vec<[u16; 5]>,
    held: Vec<bool>,
    exchange: Vec<f32>,
}
pub(super) fn features(st: &GameState, w: &EvalWeights, mvs: &[Move], path: &[Step]) -> Feat {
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

    let p1 = path.last().filter(|s| s.2 != me).copied();
    let p2 = path.iter().rev().take(2).find(|s| s.2 == me).copied();
    let (r0, r1) = (b.royal_count(me), b.royal_count(him));
    let np = (b.pieces_by_color(me).len() + b.pieces_by_color(him).len()) as f32;
    let ps = pass.0.min(1500.0);
    let mut out = Feat {
        dense: vec![0.0; mvs.len() * DENSE],
        ids: Vec::with_capacity(mvs.len()),

        held: vec![false; 1296],
        exchange: Vec::with_capacity(mvs.len()),
    };
    for p in b.pieces_by_color(him) {
        out.held[p.position.to_index()] = cnt[sq(p.position, me)][1] > 0;
    }
    let replies = approx(st, w, mvs, &om);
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

        // evaluate() already returns the mover's perspective.
        f[36] = stat.clamp(-3000, 3000) as f32 / 1000.;
        f[37] = np / 400.0 - 1.0;
        f[38] = r0 as f32 - 1.0;
        f[39] = r1 as f32 - 1.0;

        let r0 = replies[k];
        // The network clips reply gains more aggressively than the exchange heuristic.
        out.exchange.push(c.enemy - c.own - r0.min(5000.));
        let (safe, rp) = (!ta, r0.min(1500.0));
        f[40] = f32::from(safe);
        f[43] = lg(rp);
        f[44] = lg(ps - rp);
        f[45] = lg(c.enemy - c.own - rp);
        f[46] = f32::from(r0 >= 5000.0);
        f[47] = f32::from(r0 > pass.0 + 5.0 && !c.any);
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

/// Fill just the two expensive columns for the requested subset. Indices
/// still address the original board-wide legal move list.
impl Feat {
    pub(super) fn enrich(&mut self, st: &GameState, w: &EvalWeights, all: &[Move], keep: &[usize]) {
        let b = st.get_board();
        let him = st.get_current_turn().opposite();
        for &i in keep {
            let m = &all[i];
            let mut p = b.get_piece(m.from).unwrap();
            if m.promoted {
                p.promote();
            }
            p.position = m.to;
            let mut t2 = 0.0f32;
            for q in MovementGenerator::generate_targets(
                &p,
                b,
                &MovementConfig::for_piece(&p).capabilities,
            ) {
                if let Some(v) = b
                    .get_piece(q)
                    .filter(|v| v.color == him && !self.held[q.to_index()])
                {
                    t2 = t2.max(material_piece_value(&v, w));
                }
            }
            let f = &mut self.dense[i * DENSE..][..DENSE];
            f[42] = lg(t2);
            f[48] = f32::from(t2 > 30. && f[40] > 0.);
        }
    }
    pub(super) fn exchange(&self, i: usize) -> f32 {
        self.exchange[i]
    }
}
pub(crate) type Step = (Position, Position, Color);
/// The last two moves of the game (joining the logged legs of a multi-leg move), oldest first.
pub(super) fn from_history(st: &GameState) -> Vec<Step> {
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
        {
            from = h[i - 1].from;
            i -= 1;
        }
        o.push((from, to, c));
    }
    o.reverse();
    o
}

pub(super) fn exchanges(st: &GameState, w: &EvalWeights, moves: &[Move]) -> Vec<f32> {
    let om = st
        .with_opponent_turn()
        .generate_legal_moves_mode(LegalMoveGen::All);
    approx(st, w, moves, &om)
        .into_iter()
        .zip(moves)
        .map(|(r, m)| {
            let c = capture(st.get_board(), m, w);
            c.enemy - c.own - r.min(5000.)
        })
        .collect()
}
pub(super) fn defenses(st: &GameState, w: &EvalWeights, moves: &[Move]) -> Vec<bool> {
    let opp = st.with_opponent_turn();
    let pass = best_take(&opp, w, &mut Vec::new(), &mut Def::new()).0;
    if pass < 100. {
        return Vec::new();
    }
    let om = opp.generate_legal_moves_mode(LegalMoveGen::All);
    approx(st, w, moves, &om)
        .into_iter()
        .map(|r| pass - r >= 75.)
        .collect()
}
/// Approximate the best surviving reply, a recapture or an uncovered line.
/// This is an ordering heuristic, never a substitute for a legal attack check.
fn approx(st: &GameState, w: &EvalWeights, mvs: &[Move], om: &[Move]) -> Vec<f32> {
    let me = st.get_current_turn();
    let him = me.opposite();
    let b = st.get_board();
    let mut def = Def::new();
    let val = |p: Position| b.get_piece(p).map_or(0.0, |q| material_piece_value(&q, w));
    let one = b.royal_count(me) == 1;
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
            if (dx == 0 || dy == 0 || dx.abs() == dy.abs()) && dx.abs().max(dy.abs()) > 1 {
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

            r
        })
        .collect()
}

/// Captures open to the side to move, best gain for each victim square, best first.
fn takes(
    st: &GameState,
    w: &EvalWeights,
    buf: &mut Vec<Move>,
    def: &mut Def,
) -> Vec<(f32, Position, Position)> {
    st.generate_legal_moves_mode_into(LegalMoveGen::CapturesOnly, buf);
    let b = st.get_board();
    let me = st.get_current_turn();
    let one = b.royal_count(me.opposite()) == 1;
    def.clear();
    let mut o: Vec<(f32, Position, Position)> = vec![];
    for m in buf.iter() {
        let c = capture(b, m, w);
        let mut g = c.enemy - c.own;
        if c.royal && one {
            g = 5000.0;
        } else {
            if g <= 0.0 {
                continue;
            }
            if def.get(b, m.to, me.opposite()) {
                g -= material_piece_value(&b.get_piece(m.from).unwrap(), w);
            }
            if g <= 0.0 {
                continue;
            }
        }
        match o.iter_mut().find(|x| x.1 == m.to) {
            Some(x) if x.0 < g => *x = (g, m.to, m.from),
            Some(_) => {}
            None => o.push((g, m.to, m.from)),
        }
    }
    o.sort_by(|x, y| y.0.total_cmp(&x.0));
    o
}
/// What both sides can take after each move, played out on the board rather than estimated:
/// the reply's best and second capture, our best and second capture if the reply does nothing,
/// how much each of ours grew, our second capture by a piece the reply cannot take, and a check on the last royal.
pub(super) fn after(st: &GameState, w: &EvalWeights, mvs: &[Move]) -> Vec<[f32; 8]> {
    let mut s = st.clone();
    s.prepare_search();
    let me = st.get_current_turn();
    let (mut buf, mut def) = (vec![], Def::new());
    let now = takes(&s, w, &mut buf, &mut def);
    let at = |l: &[(f32, Position, Position)], i: usize| l.get(i).map_or(0.0, |x| x.0.min(5000.0));
    mvs.iter()
        .map(|m| {
            let u = s.make_move_for_search(m.clone()).expect("legal");
            let him = takes(&s, w, &mut buf, &mut def);
            s.set_current_turn(me);
            let mine = takes(&s, w, &mut buf, &mut def);
            s.set_current_turn(me.opposite());
            let safe: Vec<_> = mine
                .iter()
                .filter(|x| !him.iter().any(|h| h.1 == x.2))
                .copied()
                .collect();
            s.unmake_move_for_search(u);
            [
                lg(at(&him, 0)),
                lg(at(&him, 1)),
                lg(at(&mine, 0)),
                lg(at(&mine, 1)),
                lg(at(&mine, 0) - at(&now, 0)),
                lg(at(&mine, 1) - at(&now, 1)),
                lg(at(&safe, 1)),
                f32::from(at(&mine, 0) >= 5000.0),
            ]
        })
        .collect()
}
