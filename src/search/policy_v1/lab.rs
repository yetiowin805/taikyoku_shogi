//! Research-only switches for policy_v2 experiments. Never part of a production build.
use super::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug)]
pub struct Knobs {
    /// Use this file's selection instead of the checkpoint's recipe.
    pub on: bool,
    /// Shallowest remaining depth at which interior nodes are scored.
    pub sd: u32,
    /// Iteration at which the root is scored.
    pub rsd: u32,
    /// First-pass survivors rescored by the second network.
    pub wide: usize,
    /// Moves kept at remaining depth <=2, 3, 4, >=5. Zero keeps every move.
    pub k: [usize; 4],
    pub kr: usize,
    /// Root moves kept at the second policy iteration and after it. Zero keeps the first list.
    pub n4: usize,
    pub n5: usize,
    /// Killer and history extras, interior and root.
    pub h: usize,
    /// 0 engine reductions, 1 none, 2 Top10R rule, 3 from the score gap.
    pub red: u8,
    pub ra: f32,
    pub rb: f32,
    pub rmax: f32,
    /// Also reduce captures and promotions under rule 3.
    pub rcap: bool,
    /// Do not charge the clock for scoring moves.
    pub free: bool,
    /// Bit 1 root, bit 2 interior.
    pub at: u8,
    /// Bit 1 nodes where the root side moves, bit 2 the opponent's nodes.
    pub side: u8,
    /// Drop interior moves whose score is this far below the best (score units of 40 points). Zero is off.
    pub gap: f32,
    /// Skip null move.
    pub nonull: bool,
    /// Quiet cap below the policy horizon.
    pub qcap: usize,
    /// Give up an unfinished iteration's work (0) or use an exact improvement from it (1).
    pub part: bool,
    /// Keep the hanging-capture filter off for chosen moves.
    pub nohang: bool,
    /// Extra candidates drawn at random (blind-spot probe).
    pub rnd: usize,
    /// Fixed node budget per search, zero is off.
    pub nl: u64,
    /// Below the policy horizon, keep captures, promotions, killers and this many quiet moves
    /// inherited from the nearest scored position above: at two plies left, at one, and history extras.
    pub i2: usize,
    pub i1: usize,
    pub ih: usize,
    /// One ply above the leaves, skip quiet moves when the static score plus this cannot reach alpha.
    pub fut: i32,
    /// At unscored nodes also keep this many quiet moves of each of the two dearest pieces the last move attacks.
    pub esc: usize,
    /// Rescore this many leading moves with the exact-threat networks loaded by `load_exact`.
    pub x8: usize,
    /// The same for the root.
    pub x8r: usize,
}
pub const OFF: Knobs = Knobs {
    on: false,
    sd: 3,
    rsd: 3,
    wide: 30,
    k: [10; 4],
    kr: 10,
    n4: 0,
    n5: 0,
    h: 10,
    red: 0,
    ra: 0.0,
    rb: 0.0,
    rmax: 3.0,
    rcap: false,
    free: false,
    at: 3,
    side: 3,
    gap: 0.0,
    nonull: false,
    qcap: 0,
    part: false,
    nohang: false,
    rnd: 0,
    nl: 0,
    i2: 0,
    i1: 0,
    ih: 0,
    fut: 0,
    esc: 0,
    x8: 0,
    x8r: 0,
};
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    /// Scoring calls and microseconds by remaining depth (capped at 7; 0 is the root).
    pub calls: [u64; 8],
    pub us: [u64; 8],
    pub moves: u64,
    pub free_us: u64,
}
thread_local! {
    pub static K: Cell<Knobs> = const { Cell::new(OFF) };
    pub static S: Cell<Stats> = const { Cell::new(Stats { calls: [0; 8], us: [0; 8], moves: 0, free_us: 0 }) };
    /// Score gaps of the list just selected, in list order.
    pub static GAPS: RefCell<Vec<(Move, f32)>> = const { RefCell::new(Vec::new()) };
}
thread_local! {
    /// Reservoir sample of interior positions the network was asked about: (wanted, seen, paths).
    #[allow(clippy::type_complexity)]
    pub static NODES: RefCell<(usize, u64, Vec<(u32, Vec<Move>, (i32, i32, i32))>)> = const { RefCell::new((0, 0, Vec::new())) };
}
pub(in crate::search) fn sample(ctx: &SearchContext, depth: u32) {
    let path = &ctx.policy_path.1;
    if path.is_empty() {
        return;
    }
    NODES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 == 0 {
            return;
        }
        c.1 += 1;
        if c.2.len() < c.0 {
            c.2.push((depth, path.clone(), ctx.win));
            return;
        }
        let mut z = c.1.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1234_5678;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z ^= z >> 31;
        let j = (z % c.1) as usize;
        if j < c.0 {
            c.2[j] = (depth, path.clone(), ctx.win);
        }
    });
}
pub fn want_nodes(n: usize) {
    NODES.with(|c| *c.borrow_mut() = (n, 0, Vec::new()));
}
/// Most visited root move, best-valued root move, root value, expansions, deepest line, and visits and value of every root move.
pub type BestFirst = (
    Option<Move>,
    Option<Move>,
    i32,
    usize,
    usize,
    Vec<(u32, i32)>,
);
/// Remaining depth, line from the root, and the window at a sampled node.
pub type SampledNode = (u32, Vec<Move>, (i32, i32, i32));
/// Scores of the candidates, the deepest finished iteration, and every iteration's scores.
pub type Judged = (Vec<i32>, u32, Vec<(u32, Vec<i32>)>);
pub fn got_nodes() -> (u64, Vec<SampledNode>) {
    NODES.with(|c| {
        let c = c.borrow();
        (c.1, c.2.clone())
    })
}
/// Dense features with the two expensive columns filled for every move, and the five identities.
pub fn export(st: &GameState, w: &EvalWeights, moves: &[Move]) -> (Vec<f32>, Vec<[u16; 5]>) {
    let mut f = features::features(st, w, moves, &features::from_history(st));
    let all: Vec<usize> = (0..moves.len()).collect();
    f.enrich(st, w, moves, &all);
    (f.dense, f.ids)
}
pub fn after(st: &GameState, w: &EvalWeights, moves: &[Move]) -> Vec<[f32; 8]> {
    features::after(st, w, moves)
}
/// Value of each listed legal move with `d` plies after it, best first, using a window
/// of `win` below the best so far. Values far below the best are upper bounds.
pub fn values(
    st: &GameState,
    weights: &EvalWeights,
    cfg: &SearchConfig,
    d: u32,
    win: i32,
    list: &[Move],
) -> Vec<i32> {
    gate_memo_new_search();
    let mut state = st.clone();
    state.ensure_eval_inc(weights);
    state.prepare_search();
    let base = state.get_move_history().len();
    let inf = i32::MAX - 1;
    let mut order: Vec<usize> = (0..list.len()).collect();
    let mut val = vec![i32::MIN + 2; list.len()];
    for dd in 0..=d {
        let mut ctx = SearchContext::root(cfg, base, None);
        ctx.search_depth = dd + 1;
        if weights.policy_v1.is_some() {
            ctx.policy_path.start(st);
        }
        let mut best = -inf;
        for &i in &order {
            let m = &list[i];
            let cap = move_captures_enemy(&state, m);
            let (c, w, l) = (
                move_loudness(&state, weights, m, cap, ctx.experiments.trial),
                quiesce_move_looks_path_or_multileg(&state, m),
                mover_is_large(&state, m),
            );
            let entry = (!cap).then(|| QuietEntry::new(m));
            let Some(u) = state.make_move_for_search_with_weights(m.clone(), weights) else {
                val[i] = -inf;
                continue;
            };
            ctx.policy_path.push(m, st.get_current_turn());
            ctx.experiments.quiet_entry = entry;
            ctx.last_ab_capture_enemy = c;
            ctx.last_ab_to = Some(m.to);
            ctx.last_ab_wipe = w;
            ctx.last_ab_mover_large = l;
            ctx.ply = base + 1;
            ctx.allow_null = true;
            ctx.phase = "search";
            let a = if best == -inf || dd == 0 {
                -inf
            } else {
                best.saturating_sub(win).max(-inf)
            };
            let v = -alphabeta(&mut state, weights, dd, -inf, -a, false, &mut ctx);
            state.unmake_move_for_search(u);
            ctx.policy_path.pop();
            val[i] = v;
            best = best.max(v);
        }
        order.sort_by_key(|&i| -val[i]);
    }
    val
}
pub fn set(k: Knobs) {
    K.with(|c| c.set(k));
}
pub fn get() -> Knobs {
    K.with(Cell::get)
}
pub fn stats() -> Stats {
    S.with(|c| c.replace(Stats::default()))
}
pub(in crate::search) fn note(d: usize, us: u64, n: usize, free: bool) {
    S.with(|c| {
        let mut s = c.get();
        s.calls[d.min(7)] += 1;
        s.us[d.min(7)] += us;
        s.moves += n as u64;
        if free {
            s.free_us += us;
        }
        c.set(s);
    });
}
thread_local! {
    /// A ranking of root moves made outside the engine, best first. Empty when unused.
    static RR: RefCell<Vec<Move>> = const { RefCell::new(Vec::new()) };
}
/// Research networks over the 49 released inputs, 8 exact capture-threat inputs and the identities.
struct Exact {
    mu: Vec<f32>,
    sd: Vec<f32>,
    pe: Vec<f32>,
    se: Vec<f32>,
    w1: Vec<f32>,
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
    w3: Vec<f32>,
    b3: f32,
}
static EXACT: std::sync::OnceLock<Vec<Exact>> = std::sync::OnceLock::new();
/// Reads little-endian f32 networks written back to back: weights are stored input-major.
pub fn load_exact(path: &str) {
    let b = std::fs::read(path).unwrap();
    let v: Vec<f32> = b
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    let mut at = 0;
    let mut nets = Vec::new();
    while at < v.len() {
        let mut t = |n: usize| {
            at += n;
            v[at - n..at].to_vec()
        };
        nets.push(Exact {
            mu: t(57),
            sd: t(57),
            pe: t(2048 * 24),
            se: t(1296 * 12),
            w1: t(153 * 128),
            b1: t(128),
            w2: t(128 * 32),
            b2: t(32),
            w3: t(32),
            b3: t(1)[0],
        });
    }
    assert!(EXACT.set(nets).is_ok());
}
impl Exact {
    fn score(&self, dense: &[f32], extra: &[f32; 8], ids: &[u16; 5]) -> f32 {
        let mut x = [0f32; 153];
        for (k, v) in dense.iter().chain(extra).enumerate() {
            x[k] = (v - self.mu[k]) / self.sd[k];
        }
        for k in 0..3 {
            let i = ids[k] as usize * 24;
            x[57 + 24 * k..81 + 24 * k].copy_from_slice(&self.pe[i..i + 24]);
        }
        for k in 0..2 {
            let i = ids[3 + k] as usize * 12;
            x[129 + 12 * k..141 + 12 * k].copy_from_slice(&self.se[i..i + 12]);
        }
        let mut h = [0f32; 128];
        h.copy_from_slice(&self.b1);
        for (v, row) in x.iter().zip(self.w1.chunks_exact(128)) {
            for (a, w) in h.iter_mut().zip(row) {
                *a += v * w;
            }
        }
        let mut g = [0f32; 32];
        g.copy_from_slice(&self.b2);
        for (v, row) in h.iter().zip(self.w2.chunks_exact(32)) {
            if *v > 0.0 {
                for (a, w) in g.iter_mut().zip(row) {
                    *a += v * w;
                }
            }
        }
        self.b3
            + g.iter()
                .zip(&self.w3)
                .map(|(a, w)| a.max(0.0) * w)
                .sum::<f32>()
    }
}
/// Scores of `list` by the exact-threat networks, averaged.
pub fn exact_scores(
    st: &GameState,
    w: &EvalWeights,
    moves: &[Move],
    list: &[usize],
    dense: &[f32],
    ids: &[[u16; 5]],
) -> Vec<f32> {
    let nets = EXACT.get().expect("load_exact");
    let picked: Vec<Move> = list.iter().map(|&i| moves[i].clone()).collect();
    let extra = after(st, w, &picked);
    list.iter()
        .zip(&extra)
        .map(|(&i, e)| {
            nets.iter()
                .map(|n| n.score(&dense[i * 49..i * 49 + 49], e, &ids[i]))
                .sum::<f32>()
                / nets.len() as f32
        })
        .collect()
}
thread_local! {
    /// The first list kept at the root by the last search.
    static RL: RefCell<Vec<Move>> = const { RefCell::new(Vec::new()) };
}
pub fn root_list() -> Vec<Move> {
    RL.with(|c| std::mem::take(&mut *c.borrow_mut()))
}
pub fn root_rank(r: Vec<Move>) {
    RR.with(|c| *c.borrow_mut() = r);
}
pub(in crate::search) fn take_gaps() -> Vec<(Move, f32)> {
    GAPS.with(|g| std::mem::take(&mut *g.borrow_mut()))
}

impl Policy {
    /// Scores for `eligible`: the first network everywhere, the second on the best `wide`,
    /// shifted so both agree on average over the moves they share.
    // One research entry point; grouping its inputs would only move them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lab_scores(
        &self,
        st: &GameState,
        w: &EvalWeights,
        moves: &[Move],
        eligible: &[usize],
        path: &[features::Step],
        wide: usize,
        exact: usize,
    ) -> (Vec<usize>, Vec<f32>) {
        let data = &self.0.data;
        let first = self.0.first.as_ref().expect("policy network");
        let fw = data.first.as_ref().unwrap();
        let mut f = features::features(st, w, moves, path);
        let mut s = vec![f32::NEG_INFINITY; moves.len()];
        let mut order = eligible.to_vec();
        if let (Some(second), Some(sw)) = (&self.0.second, &data.second) {
            for &i in eligible {
                s[i] = first.score::<32>(fw, &f, i);
            }
            order.sort_by(|&a, &b| s[b].total_cmp(&s[a]));
            let top = &order[..wide.min(order.len())];
            f.enrich(st, w, moves, top);
            let t: Vec<f32> = top
                .iter()
                .map(|&i| second.score::<128>(sw, &f, i))
                .collect();
            let shift = top.iter().map(|&i| s[i]).sum::<f32>() / top.len().max(1) as f32
                - t.iter().sum::<f32>() / t.len().max(1) as f32;
            let top = top.to_vec();
            for (i, v) in top.iter().zip(t) {
                s[*i] = v + shift;
            }
            let n = top.len();
            order[..n].sort_by(|&a, &b| s[b].total_cmp(&s[a]));
        } else {
            f.enrich(st, w, moves, eligible);
            for &i in eligible {
                s[i] = first.score::<32>(fw, &f, i);
            }
            order.sort_by(|&a, &b| s[b].total_cmp(&s[a]));
        }
        if exact > 0 {
            let top = order[..exact.min(order.len())].to_vec();
            f.enrich(st, w, moves, &top);
            let t = exact_scores(st, w, moves, &top, &f.dense, &f.ids);
            let shift = top.iter().map(|&i| s[i]).sum::<f32>() / top.len().max(1) as f32
                - t.iter().sum::<f32>() / t.len().max(1) as f32;
            for (i, v) in top.iter().zip(t) {
                s[*i] = v + shift;
            }
            let n = top.len();
            order[..n].sort_by(|&a, &b| s[b].total_cmp(&s[a]));
        }
        (order, s)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lab_select(
        &self,
        st: &GameState,
        w: &EvalWeights,
        ctx: &mut SearchContext,
        moves: &mut Vec<Move>,
        pins: Pins<'_>,
        depth: u32,
    ) {
        let kn = get();
        let root = matches!(pins, Pins::Root { .. });
        let mut seen = vec![false; moves.len()];
        let mut chosen: Vec<usize> = Vec::new();
        let mut take = |i: usize, chosen: &mut Vec<usize>| {
            if seen[i] {
                return false;
            }
            seen[i] = true;
            chosen.push(i);
            true
        };
        match pins {
            Pins::Root { best, proven } => {
                for m in proven.into_iter().chain([best]) {
                    if let Some(i) = moves.iter().position(|x| x == m) {
                        take(i, &mut chosen);
                    }
                }
            }
            Pins::Interior(Some(key)) => {
                if let Some(i) = moves.iter().position(|x| same_tt_move(x, key)) {
                    take(i, &mut chosen);
                }
            }
            Pins::Interior(None) => {}
        }
        let keep = if root {
            kn.kr
        } else {
            kn.k[(depth.clamp(2, 5) - 2) as usize]
        };
        let mut cache = LandingAttackCache::new();
        let mut eligible = Vec::with_capacity(moves.len());
        let mut quiets = Vec::new();
        for (i, m) in moves.iter().enumerate() {
            let cap = move_captures_enemy(st, m);
            if cap && capture_takes_enemy_royal(st, m) {
                take(i, &mut chosen);
            }
            if keep > 0
                && cap
                && !kn.nohang
                && capture_hangs_high_value_piece(st, w, m, root, &mut cache)
            {
                continue;
            }
            if !cap && !loud_promo(st, m, ctx.experiments.trial.shi_lmr()) {
                quiets.push(i);
            }
            eligible.push(i);
        }
        let (mut order, scores) = self.lab_scores(
            st,
            w,
            moves,
            &eligible,
            &ctx.policy_path.0,
            kn.wide,
            if root { kn.x8r } else { kn.x8 },
        );
        if root {
            RR.with(|r| {
                let r = r.borrow();
                if !r.is_empty() {
                    let mut o: Vec<usize> = r
                        .iter()
                        .filter_map(|m| eligible.iter().copied().find(|&i| moves[i] == *m))
                        .collect();
                    let rest: Vec<usize> =
                        order.iter().copied().filter(|i| !o.contains(i)).collect();
                    o.extend(rest);
                    order = o;
                }
            });
        }
        if kn.i1 + kn.i2 > 0 {
            let ply = ctx.ply;
            while ctx.inherit.last().is_some_and(|e| e.ply >= ply) {
                ctx.inherit.pop();
            }
            let own = self.quiet_list(st, w, moves, &order, kn.i2.max(kn.i1));
            ctx.inherit.push(Inherit {
                ply,
                own,
                opp: None,
                opp_state: Some((st.with_opponent_turn(), ctx.policy_path.0.clone())),
            });
        }
        let top = order.first().map_or(0.0, |&i| scores[i]);
        if keep == 0 {
            for &i in &order {
                take(i, &mut chosen);
            }
            for i in 0..moves.len() {
                take(i, &mut chosen);
            }
        } else {
            for &i in order.iter().take(keep) {
                if kn.gap > 0.0 && top - scores[i] > kn.gap && !chosen.is_empty() {
                    break;
                }
                take(i, &mut chosen);
            }
            if kn.h > 0 {
                quiets.sort_by_cached_key(|&i| {
                    let m = &moves[i];
                    std::cmp::Reverse((killer_rank(ctx, ctx.ply, m), history_score(ctx, m)))
                });
                let mut extra = 0;
                for &i in &quiets {
                    if extra >= kn.h {
                        break;
                    }
                    if take(i, &mut chosen) {
                        extra += 1;
                    }
                }
            }
            let mut z = st.hash() | 1;
            for _ in 0..kn.rnd {
                z ^= z << 13;
                z ^= z >> 7;
                z ^= z << 17;
                take((z >> 11) as usize % moves.len(), &mut chosen);
            }
        }
        if chosen.is_empty() {
            GAPS.with(|g| g.borrow_mut().clear());
            return;
        }
        let picked: Vec<Move> = chosen.iter().map(|&i| moves[i].clone()).collect();
        if root {
            RL.with(|c| c.borrow_mut().clone_from(&picked));
        }
        GAPS.with(|g| {
            *g.borrow_mut() = if kn.red == 3 {
                picked
                    .iter()
                    .cloned()
                    .zip(chosen.iter().map(|&i| {
                        if scores[i].is_finite() {
                            (top - scores[i]).max(0.0)
                        } else {
                            20.0
                        }
                    }))
                    .collect()
            } else {
                Vec::new()
            }
        });
        *moves = picked;
    }
}

/// Whole plies to take off now and the fraction carried down the line.
pub(in crate::search) fn reduction(
    gap: f32,
    index: usize,
    loud: bool,
    debt: f32,
    child_depth: u32,
) -> (u32, f32) {
    let kn = get();
    if index == 0 || (loud && !kn.rcap) {
        return (0, debt);
    }
    let total = debt + (kn.ra + kn.rb * gap).clamp(0.0, kn.rmax);
    let red = (total.floor() as u32).min(child_depth);
    (red, (total - red as f32).min(0.99))
}

/// Exact scores of the listed moves at the deepest iteration that finishes in time,
/// each with a full window, for the side to move. Returns scores and that depth.
pub fn judge(
    state: &GameState,
    weights: &EvalWeights,
    config: &SearchConfig,
    cands: &[Move],
    max_depth: u32,
) -> Judged {
    gate_memo_new_search();
    let started = Instant::now();
    let deadline = config
        .max_time_ms
        .map(|ms| started + Duration::from_millis(ms));
    let ply = state.get_move_history().len();
    let mut ctx = SearchContext::root(config, ply, deadline);
    let mut pos = state.clone();
    pos.ensure_eval_inc(weights);
    pos.prepare_search();
    if weights.policy_v1.is_some() {
        ctx.policy_path.start(state);
    }
    let mut last = (vec![], 0);
    let mut all = vec![];
    let mut took = Duration::ZERO;
    for d in 1..=max_depth {
        let t0 = Instant::now();
        // do not start what cannot plausibly finish
        if deadline.is_some_and(|x| x.saturating_duration_since(t0) < took.mul_f32(1.5)) {
            break;
        }
        experiments::age_continuation(&mut ctx);
        let mut v = vec![0; cands.len()];
        let mut order: Vec<usize> = (0..cands.len()).collect();
        if last.0.len() == cands.len() {
            order.sort_by_key(|&i| std::cmp::Reverse(last.0[i]));
        }
        // anything more than `JUDGE_WIDTH` behind the best only needs to be known as that bad
        let mut floor = i32::MIN + 2;
        for i in order {
            let mv = &cands[i];
            let is_capture = move_captures_enemy(state, mv);
            let quiet_entry = (!is_capture).then(|| QuietEntry::new(mv));
            ctx.last_ab_capture_enemy =
                move_loudness(state, weights, mv, is_capture, ctx.experiments.trial);
            ctx.last_ab_to = Some(mv.to);
            ctx.last_ab_wipe = quiesce_move_looks_path_or_multileg(state, mv);
            ctx.last_ab_mover_large = mover_is_large(state, mv);
            let undo = pos
                .make_move_for_search_with_weights(mv.clone(), weights)
                .expect("legal candidate");
            ctx.policy_path.push(mv, state.get_current_turn());
            ctx.experiments.quiet_entry = quiet_entry;
            ctx.ply = ply + 1;
            ctx.phase = "search";
            ctx.debt = 0.0;
            v[i] = -alphabeta(
                &mut pos,
                weights,
                d - 1,
                i32::MIN + 2,
                -floor,
                true,
                &mut ctx,
            );
            floor = floor
                .max(v[i].saturating_sub(JUDGE_WIDTH))
                .max(i32::MIN + 2);
            pos.unmake_move_for_search(undo);
            ctx.policy_path.pop();
            ctx.ply = ply;
            if ctx.abort {
                break;
            }
        }
        if ctx.abort {
            break;
        }
        took = t0.elapsed();
        all.push((d, v.clone()));
        last = (v, d);
    }
    (last.0, last.1, all)
}

/// Quiet moves worth trying below a scored position, for the side to move there and its opponent.
#[derive(Default)]
pub(in crate::search) struct Inherit {
    ply: usize,
    own: Vec<u32>,
    opp: Option<Vec<u32>>,
    opp_state: Option<(GameState, Vec<features::Step>)>,
}
fn quiet_key(m: &Move) -> u32 {
    endpoint_key(m) << 1 | u32::from(m.promoted)
}
impl Policy {
    fn quiet_list(
        &self,
        st: &GameState,
        w: &EvalWeights,
        moves: &[Move],
        order: &[usize],
        n: usize,
    ) -> Vec<u32> {
        let _ = (self, w);
        order
            .iter()
            .filter(|&&i| !move_captures_enemy(st, &moves[i]))
            .take(n)
            .map(|&i| quiet_key(&moves[i]))
            .collect()
    }
    /// Quiet moves to keep at an unscored node, or None when nothing above it was scored.
    pub(in crate::search) fn inherited(
        &self,
        w: &EvalWeights,
        ctx: &mut SearchContext,
        depth: u32,
    ) -> Option<Vec<u32>> {
        let kn = get();
        let n = if depth >= 2 { kn.i2 } else { kn.i1 };
        let ply = ctx.ply;
        let k = ctx.inherit.iter().rposition(|e| e.ply < ply)?;
        if ply - ctx.inherit[k].ply > 3 {
            return None;
        }
        let e = &mut ctx.inherit[k];
        if (ply - e.ply).is_multiple_of(2) {
            return Some(e.own[..n.min(e.own.len())].to_vec());
        }
        if e.opp.is_none() {
            let t0 = Instant::now();
            let (st, path) = e.opp_state.take()?;
            let moves = st.generate_legal_moves_mode(LegalMoveGen::All);
            let all: Vec<usize> = (0..moves.len()).collect();
            let (order, _) = self.lab_scores(&st, w, &moves, &all, &path, kn.wide, 0);
            let l = self.quiet_list(&st, w, &moves, &order, kn.i2.max(kn.i1));
            let cnt = moves.len();
            ctx.inherit[k].opp = Some(l);
            ctx.charge_free(t0.elapsed(), 1, cnt);
        }
        let l = ctx.inherit[k].opp.as_ref()?;
        Some(l[..n.min(l.len())].to_vec())
    }
}
pub(in crate::search) fn escapes(st: &GameState, w: &EvalWeights, moves: &[Move]) -> Vec<u32> {
    let n = get().esc;
    let Some(p) = st
        .get_move_history()
        .last()
        .and_then(|m| st.get_board().get_piece(m.to))
    else {
        return vec![];
    };
    if n == 0 {
        return vec![];
    }
    let b = st.get_board();
    let mut hit: Vec<(f32, Position)> = vec![];
    let mut caps = vec![];
    st.with_opponent_turn()
        .generate_legal_moves_for_pieces_mode(&[p], LegalMoveGen::CapturesOnly, &mut caps);
    for m in caps {
        if let Some(v) = b.get_piece(m.to) {
            let g = material_piece_value(&v, w);
            if g >= 60.0 && !hit.iter().any(|x| x.1 == m.to) {
                hit.push((g, m.to));
            }
        }
    }
    hit.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut keep = vec![];
    for (_, sq) in hit.into_iter().take(2) {
        keep.extend(
            moves
                .iter()
                .filter(|m| m.from == sq && !move_captures_enemy(st, m))
                .take(n)
                .map(quiet_key),
        );
    }
    keep
}
pub(in crate::search) fn trim(
    st: &GameState,
    ctx: &SearchContext,
    moves: &mut Vec<Move>,
    keep: &[u32],
    tt: Option<MoveKey>,
) {
    let shi = ctx.experiments.trial.shi_lmr();
    let ih = get().ih;
    let mut hist: Vec<(i32, u32)> = vec![];
    if ih > 0 {
        for m in moves.iter() {
            let h = history_score(ctx, m);
            if h > 0 {
                hist.push((h, quiet_key(m)));
            }
        }
        hist.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
        hist.truncate(ih);
    }
    moves.retain(|m| {
        let k = quiet_key(m);
        keep.contains(&k)
            || move_captures_enemy(st, m)
            || loud_promo(st, m, shi)
            || killer_rank(ctx, ctx.ply, m) > 0
            || tt.is_some_and(|t| same_tt_move(m, t))
            || hist.iter().any(|x| x.1 == k)
    });
}

struct BfNode {
    mv: Option<Move>,
    parent: usize,
    kids: Vec<usize>,
    p: f32,
    /// Value for the side to move at this node.
    v: i32,
    n: u32,
    open: bool,
}
/// Best-first minimax over policy shortlists: grow the tree one expansion at a time, always going
/// down the child with the best mix of value and unexplored prior. Leaves get an `ld`-ply search.
/// Returns the most visited root move, the best-valued one, the root value, expansions and deepest line.
pub fn best_first(
    state: &GameState,
    weights: &EvalWeights,
    config: &SearchConfig,
    ms: u64,
    ld: u32,
    c: f32,
    tau: f32,
) -> BestFirst {
    gate_memo_new_search();
    let started = Instant::now();
    let deadline = started + Duration::from_millis(ms);
    let base = state.get_move_history().len();
    let mut ctx = SearchContext::root(config, base, Some(deadline));
    ctx.search_depth = ld + 1;
    let policy = weights.policy_v1.as_ref().expect("policy");
    ctx.policy_path.start(state);
    let mut pos = state.clone();
    pos.ensure_eval_inc(weights);
    pos.prepare_search();
    let mut t = vec![BfNode {
        mv: None,
        parent: usize::MAX,
        kids: vec![],
        p: 1.0,
        v: 0,
        n: 0,
        open: true,
    }];
    let (mut exps, mut deepest) = (0usize, 0usize);
    'run: while Instant::now() < deadline {
        // walk down
        let (mut at, mut undo, mut len) = (0usize, vec![], 0usize);
        while !t[at].kids.is_empty() {
            let root_n = (t[at].n as f32).sqrt();
            let next = *t[at]
                .kids
                .iter()
                .max_by(|&&a, &&b| {
                    let f = |k: usize| {
                        -(t[k].v.clamp(-20_000, 20_000) as f32)
                            + c * t[k].p * root_n / (1.0 + t[k].n as f32)
                    };
                    f(a).total_cmp(&f(b))
                })
                .unwrap();
            let m = t[next].mv.clone().unwrap();
            let turn = pos.get_current_turn();
            undo.push(
                pos.make_move_for_search_with_weights(m.clone(), weights)
                    .expect("legal"),
            );
            ctx.policy_path.push(&m, turn);
            at = next;
            len += 1;
        }
        deepest = deepest.max(len);
        ctx.ply = base + len;
        if t[at].open && pos.get_winner().is_none() && !pos.is_repetition_draw_for_search() {
            // expand
            let mut moves = pos.generate_legal_moves_mode(LegalMoveGen::All);
            policy.lab_select(&pos, weights, &mut ctx, &mut moves, Pins::Interior(None), 5);
            let gaps = take_gaps();
            let mut z = 0.0;
            let mut fresh: Vec<BfNode> = Vec::with_capacity(moves.len());
            for (q, m) in moves.iter().enumerate() {
                let gap = gaps.get(q).map_or(20.0, |x| x.1);
                let cap = move_captures_enemy(&pos, m);
                let (lo, w, l) = (
                    move_loudness(&pos, weights, m, cap, ctx.experiments.trial),
                    quiesce_move_looks_path_or_multileg(&pos, m),
                    mover_is_large(&pos, m),
                );
                let entry = (!cap).then(|| QuietEntry::new(m));
                let turn = pos.get_current_turn();
                let u = pos
                    .make_move_for_search_with_weights(m.clone(), weights)
                    .expect("legal");
                ctx.policy_path.push(m, turn);
                ctx.experiments.quiet_entry = entry;
                ctx.last_ab_capture_enemy = lo;
                ctx.last_ab_to = Some(m.to);
                ctx.last_ab_wipe = w;
                ctx.last_ab_mover_large = l;
                ctx.ply = base + len + 1;
                ctx.allow_null = true;
                ctx.phase = "search";
                ctx.debt = 0.0;
                let v = alphabeta(
                    &mut pos,
                    weights,
                    ld,
                    i32::MIN + 2,
                    i32::MAX - 1,
                    true,
                    &mut ctx,
                );
                pos.unmake_move_for_search(u);
                ctx.policy_path.pop();
                ctx.ply = base + len;
                if ctx.abort {
                    break;
                }
                let p = (-gap * tau).exp();
                z += p;
                fresh.push(BfNode {
                    mv: Some(m.clone()),
                    parent: at,
                    kids: vec![],
                    p,
                    v,
                    n: 0,
                    open: true,
                });
            }
            if !ctx.abort {
                exps += 1;
                for mut k in fresh {
                    k.p /= z;
                    let id = t.len();
                    t.push(k);
                    t[at].kids.push(id);
                }
            }
        }
        for u in undo.into_iter().rev() {
            pos.unmake_move_for_search(u);
            ctx.policy_path.pop();
        }
        if ctx.abort {
            break 'run;
        }
        if t[at].kids.is_empty() {
            t[at].open = false;
        }
        // back up
        let mut q = at;
        loop {
            t[q].n += 1;
            if !t[q].kids.is_empty() {
                t[q].v = t[q].kids.iter().map(|&k| -t[k].v).max().unwrap();
            }
            if q == 0 {
                break;
            }
            q = t[q].parent;
        }
    }
    let r = &t[0];
    let most = r
        .kids
        .iter()
        .max_by_key(|&&k| (t[k].n, -t[k].v))
        .and_then(|&k| t[k].mv.clone());
    let best = r
        .kids
        .iter()
        .max_by_key(|&&k| (-t[k].v, t[k].n))
        .and_then(|&k| t[k].mv.clone());
    let tab = r.kids.iter().map(|&k| (t[k].n, -t[k].v)).collect();
    (most, best, r.v, exps, deepest, tab)
}

const JUDGE_WIDTH: i32 = 1000;
/// The policy's first `n` root moves.
pub fn shortlist(state: &GameState, weights: &EvalWeights, n: usize) -> Vec<Move> {
    let moves = state.generate_legal_moves_mode(LegalMoveGen::All);
    let policy = weights.policy_v1.as_ref().expect("policy");
    let all: Vec<usize> = (0..moves.len()).collect();
    let path = features::from_history(state);
    let (order, _) = policy.lab_scores(state, weights, &moves, &all, &path, get().wide, 0);
    order.iter().take(n).map(|&i| moves[i].clone()).collect()
}
