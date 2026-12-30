//! Research-only knobs and counters (scratch build, never production).
use std::cell::{Cell, RefCell};
#[derive(Clone, Copy, Debug)]
pub struct Knobs {
    pub res_scale: f32,
    pub noise_amp: i32,
    pub node_limit: u64,
    /// >=0: at remaining depth 1, skip quiets when static + margin <= alpha.
    pub fut: i32,
    /// At remaining depth 1 with static >= beta, verify by passing into q first.
    pub pass1: bool,
    pub keep_tt: bool,
    pub stats: bool,
    /// Reduction rule: 0 engine, 1 even only (none when only one ply is left), 2 all late quiets by two, 3 engine without the one-ply class.
    pub lmr: u8,
    /// Leaf side-to-move correction: 0 none, 1 fixed `tp`, 2 half the depth-1/depth-2 swing of this root.
    pub tpm: u8,
    pub tp: i32,
    /// Aspiration: centre on the score two iterations ago; window half-width (0 = 500).
    pub asp2: bool,
    pub aspw: i32,
    /// Leaf value = mean of the leaf seen with either side to move.
    pub lm: bool,
    /// Leaf: 0 engine, 1 static only, 2 both sides' captures played out in turn.
    pub lf: u8,
    /// Quiescence depth cap for non-PV leaves (engine 1).
    pub qcap: u32,
    /// Inside the tree: 0 full width, 1 keep the first `selk` quiets per list, 2 same plus a pass standing for the rest.
    pub sel: u8,
    pub selk: usize,
    /// Keep quiets by movers worth at least this much (0 = off).
    pub selv: i32,
    /// Forget earlier positions for repetition once a null move is made.
    pub nf: bool,
    /// Weights of threats made and of escapes when choosing quiets.
    pub wt: f32,
    pub wf: f32,
    /// Re-think multiplier when the last iteration changed its mind (duel only).
    pub adapt: u32,
    /// Root narrowing: after iteration `rkd`, keep every capture, every loud promotion and the best `rk` quiet moves (0 = off).
    pub rk: usize,
    pub rkd: u32,
    /// Rank root moves for narrowing including captures (1) or only quiets (0).
    pub rka: bool,
    /// Staged lists: captures and loud promotions first, quiet moves only if nothing cut (same order otherwise).
    pub stg: bool,
    /// With `stg` at one ply left: skip a capture when static + its material gain + this margin cannot reach alpha (-1 = off).
    pub fc: i32,
    /// Reduce late captures too: 1 at the root (from move 9, iteration 3 on), 2 also inside the tree.
    pub lc: u8,
    /// Price of being on the last royal while the other side has a spare one.
    pub lr: i32,
    /// Points per rank walked by a side's Drunken Elephant while that side is on its last royal.
    pub dw: i32,
    /// Percent of a slow piece's promotion gain credited in proportion to how far it has walked to the zone.
    pub rw: i32,
    /// Percent of `lead / pieces` credited per piece that has left the board since the root (100 = a lead worth 1/pieces).
    pub sc: i32,
    /// 1 = credit only the leader's captures, not every piece that leaves the board.
    pub scm: u8,
    /// Use a partly finished iteration when it already found something better.
    pub part: bool,
    /// Learned move scorer at remaining depth >= `pold`: keep the best `polk` moves (0 = off); root keeps `polr` (0 = all, ordered by the scorer).
    pub polk: usize,
    pub pold: u32,
    /// share of the scorer's time given back to the clock (0 = charged in full)
    pub polc: f32,
    /// killer and history moves kept next to the scorer's own choice
    pub polh: usize,
    pub polr: usize,
}
/// Per iteration: nodes and microseconds by root move class (loud, first 12 by index, later, second looks), then counts
thread_local! { pub static RC: RefCell<Vec<[u64; 12]>> = const { RefCell::new(Vec::new()) }; }
thread_local! { pub static TEMPO: Cell<i32> = const { Cell::new(0) }; pub static ROOT: RefCell<Vec<[i64; 6]>> = const { RefCell::new(Vec::new()) }; }
thread_local! { static FLOOR: Cell<usize> = const { Cell::new(0) }; pub static NULLREP: Cell<[u64; 3]> = const { Cell::new([0; 3]) }; }
thread_local! { static N2: Cell<[i32; 2]> = const { Cell::new([0; 2]) }; }
pub fn n2() -> [i32; 2] {
    N2.with(Cell::get)
}
pub fn set_n2(n: [i32; 2]) {
    N2.with(|c| c.set(n));
}
thread_local! { static N0: Cell<i32> = const { Cell::new(0) }; }
/// Pieces on the board at the root of the current search.
pub fn n0() -> i32 {
    N0.with(Cell::get)
}
pub fn set_n0(n: i32) {
    N0.with(|c| c.set(n));
}
pub fn rep_floor() -> usize {
    FLOOR.with(Cell::get)
}
/// Start a null move at history length `n`; returns the floor to restore.
pub fn null_floor(n: usize) -> usize {
    if k().nf {
        FLOOR.with(|c| c.replace(n))
    } else {
        0
    }
}
pub fn set_floor(n: usize) {
    FLOOR.with(|c| c.set(n));
}
pub fn tempo() -> i32 {
    TEMPO.with(Cell::get)
}
pub fn set_tempo(t: i32) {
    TEMPO.with(|c| c.set(t));
}
pub fn salt() -> u64 {
    let t = tempo();
    if t == 0 {
        0
    } else {
        (t as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }
}
/// Reduction for a late quiet at move index `i` with `child` plies left below it.
pub fn red(i: usize, child: u32) -> u32 {
    match k().lmr {
        1 => {
            if child >= 2 {
                2
            } else {
                0
            }
        }
        2 => 2.min(child),
        3 => {
            if i >= 12 {
                2.min(child)
            } else {
                0
            }
        }
        _ => (if i >= 12 { 2 } else { 1 }).min(child),
    }
}
pub const OFF: Knobs = Knobs {
    res_scale: 1.0,
    noise_amp: 0,
    node_limit: 0,
    fut: -1,
    pass1: false,
    keep_tt: false,
    stats: false,
    lmr: 0,
    tpm: 0,
    tp: 0,
    asp2: false,
    aspw: 0,
    lm: false,
    lf: 0,
    qcap: 1,
    sel: 0,
    selk: 0,
    selv: 0,
    nf: false,
    wt: 1.0,
    wf: 0.0,
    adapt: 0,
    rk: 0,
    rkd: 2,
    rka: false,
    stg: false,
    fc: -1,
    lc: 0,
    lr: 0,
    dw: 0,
    rw: 0,
    sc: 0,
    scm: 0,
    part: false,
    polk: 0,
    pold: 2,
    polc: 0.0,
    polh: 0,
    polr: 0,
};
/// captures at one ply left: [seen, skipped by the bound, bound exceeded by the real static value], and largest excess
thread_local! { pub static FCS: Cell<[i64; 6]> = const { Cell::new([0; 6]) }; }
pub fn fcs(f: impl FnOnce(&mut [i64; 6])) {
    if k().stats {
        FCS.with(|c| {
            let mut v = c.get();
            f(&mut v);
            c.set(v);
        })
    }
}
#[derive(Default, Clone, Debug)]
pub struct Stats {
    /// quiet moves ordered, those with any history or killer credit
    pub q_seen: [u64; 12],
    pub q_known: [u64; 12],
    /// nodes cut by a quiet move, by its rank among quiets: 0, 1-4, 5-9, 10-29, 30-99, 100+
    pub q_rank: [[u64; 6]; 12],
    pub q_cut_known: [u64; 12],
    pub ab: [u64; 12],
    pub gens: [u64; 12],
    pub moves: [u64; 12],
    pub made: [u64; 12],
    pub made_quiet: [u64; 12],
    pub cut: [u64; 12],
    pub cut_first: [u64; 12],
    pub cut_quiet: [u64; 12],
    pub gen_ns: [u64; 12],
    pub ord_ns: [u64; 12],
    pub null_try: [u64; 12],
    pub null_cut: [u64; 12],
    pub tt_cut: [u64; 12],
    pub tt_move: [u64; 12],
    pub leaf: u64,
    pub leaf_q: u64,
    pub d1_fut_nodes: u64,
    pub d1_fut_quiets: u64,
    pub d1_fut_viol: u64,
    pub d1_quiets: u64,
    pub d1_static_ge_beta: u64,
    pub d1_static_ge_beta_cut: u64,
    pub fut_saved: u64,
    /// d1 nodes: [cut by capture, cut by quiet/promo, no cut] x [nodes, captures made, quiets made]
    pub d1_end: [[u64; 3]; 3],
    /// cut nodes by moves made: 1, 2-3, 4-10, 11-30, 31-100, >100
    pub d1_hist: [u64; 6],
    /// |static - alpha| at leaves: <=16, <=32, <=64, <=128, <=256, <=1000, more
    pub leaf_gap: [u64; 7],
    /// work spent before the cutting move at cut nodes (outermost only): all depths, depth >= 2
    pub waste: [u64; 2],
    pub pass1_try: u64,
    pub pass1_cut: u64,
    /// (iteration depth, root index, refuter key, is_quiet)
    pub refute: Vec<(u32, u32, u64, bool)>,
}
thread_local! {
    pub static K: Cell<Knobs> = const { Cell::new(OFF) };
    pub static ST: RefCell<Stats> = RefCell::new(Stats::default());
}
#[inline]
pub fn k() -> Knobs {
    K.with(|c| c.get())
}
pub fn set(k: Knobs) {
    K.with(|c| c.set(k))
}
#[inline]
pub fn st(f: impl FnOnce(&mut Stats)) {
    if k().stats {
        ST.with(|s| f(&mut s.borrow_mut()))
    }
}
pub fn take() -> Stats {
    ST.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

thread_local! { pub static SLOT: Cell<u8> = const { Cell::new(0) }; }
pub fn set_slot(i: u8) {
    SLOT.with(|c| c.set(i));
}
pub fn slot() -> u8 {
    SLOT.with(Cell::get)
}

type Key5 = (u8, u8, u8, u8, bool);
thread_local! { static REPLY: Cell<Option<Key5>> = const { Cell::new(None) }; static FULL: Cell<bool> = const { Cell::new(false) }; }
pub fn set_reply(k: Option<Key5>) {
    REPLY.with(|c| c.set(k));
}
pub fn reply() -> Option<Key5> {
    REPLY.with(Cell::get)
}
pub fn set_full(b: bool) {
    FULL.with(|c| c.set(b));
}
pub fn full() -> bool {
    FULL.with(Cell::get)
}

thread_local! { static THR: RefCell<Vec<i16>> = const { RefCell::new(Vec::new()) }; }
/// Threat table: what a piece type attacks from a square, filled on first use and kept for the whole search.
pub fn thr_reset() {
    THR.with(|t| {
        let mut t = t.borrow_mut();
        t.clear();
        t.resize(1024 * 1296, -1);
    });
}
pub fn thr_get(i: usize) -> i16 {
    THR.with(|t| t.borrow().get(i).copied().unwrap_or(-1))
}
pub fn thr_put(i: usize, v: i16) {
    THR.with(|t| {
        if let Some(x) = t.borrow_mut().get_mut(i) {
            *x = v;
        }
    });
}

pub static NSEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
