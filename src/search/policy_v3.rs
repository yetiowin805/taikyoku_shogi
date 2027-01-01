//! Policy v3 trials from the search control study. Each control is opt-in.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub(super) enum Control {
    /// Quiesce a shallow null move only if its static score would cut.
    Nq,
    /// Skip null moves whose reduced search would have no depth left.
    Nn,
    /// Try the last sibling cutoff after the hash move.
    Rf,
    /// Combine NQ and RF with pass-based quiet selection at depth one and two.
    Nqf,
}

impl Control {
    pub(super) fn uses_refutation(self) -> bool {
        matches!(self, Self::Rf | Self::Nqf)
    }
}

#[derive(Default)]
pub(super) struct Frontier {
    pub(super) pass: i32,
    pub(super) margin: i32,
    pub(super) threatened: Vec<Position>,
    hopeless: bool,
}

fn same_tt_opt(mv: &Move, key: Option<MoveKey>) -> bool {
    key.is_some_and(|k| same_tt_move(mv, k))
}

/// Put the sibling refutation right after the hash move.
pub(super) fn prefer_refutation(
    moves: &mut [Move],
    tt: Option<MoveKey>,
    ctx: &SearchContext,
    ply: usize,
) {
    put_refutation(moves, tt, refutation(ctx, ply));
}

/// The move that last cut a sibling, if this agent uses it.
pub(super) fn refutation(ctx: &SearchContext, ply: usize) -> Option<MoveKey> {
    if !ctx.control.is_some_and(Control::uses_refutation) {
        return None;
    }
    ctx.refute.get(ply).copied().flatten()
}

pub(super) fn put_refutation(
    moves: &mut [Move],
    tt: Option<MoveKey>,
    refutation: Option<MoveKey>,
) {
    let Some(k) = refutation else {
        return;
    };
    if tt == Some(k) {
        return;
    }
    let at = usize::from(moves.first().is_some_and(|m| same_tt_opt(m, tt)));
    if let Some(i) = moves.iter().position(|m| same_tt_move(m, k)) {
        if i > at {
            moves[at..=i].rotate_right(1);
        }
    }
}

/// At depth one or two, use a pass to decide which quiet moves merit a search.
/// Captures and loud promotions first. Then value a pass. If a pass is hopeless,
/// generate quiets only from threatened pieces and remembered move origins.
pub(super) fn frontier_node(
    state: &mut GameState,
    weights: &EvalWeights,
    depth: u32,
    window: (i32, i32),
    is_pv: bool,
    ctx: &mut SearchContext,
    tt_move: Option<MoveKey>,
) -> (i32, Option<MoveKey>) {
    let (alpha, beta) = window;
    let margin = if depth == 1 { 20 } else { 40 };
    let ply = ctx.ply;
    let mut loud = state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly);
    for m in loud_promotions(state, ctx.experiments.trial.shi_lmr()) {
        if !loud.contains(&m) {
            loud.push(m);
        }
    }
    let base = loud.len();
    // A policy that protects defenses looks at the whole sorted list.
    let wants_list = weights
        .policy_v1
        .as_ref()
        .is_some_and(|p| p.active(depth, ctx) && !p.selects());
    let loud = if wants_list {
        order_moves_with_heuristics(state, weights, &mut loud, ctx, ply, false, false);
        prefer_tt_move(&mut loud, tt_move);
        prefer_refutation(&mut loud, tt_move, ctx, ply);
        MoveFeed::sorted(loud)
    } else {
        MoveFeed::captures(state, weights, loud, ctx, tt_move)
    };
    let (mut best, mut key, mut a, cut, _) = search_move_list(
        state, weights, depth, alpha, beta, is_pv, ctx, ply, loud, 0, None, false, None,
    );
    if cut || ctx.abort {
        return (best, key);
    }
    let us = state.get_current_turn();
    let mut front = Frontier {
        margin,
        pass: i32::MAX - 100_000,
        ..Default::default()
    };
    if a < MATE_SCORE_BAND && a > -MATE_SCORE_BAND && ctx.allow_null {
        let bound = a - margin;
        front.pass = pass_window(state, weights, depth, bound, bound + 1, ctx);
        if ctx.abort {
            return (best, key);
        }
        front.hopeless = front.pass + margin <= a;
    } else if a < MATE_SCORE_BAND && a > -MATE_SCORE_BAND {
        // Two passes in a row: the static score stands.
        front.pass = evaluate_with_ply(state, weights, ctx.ply);
        front.hopeless = front.pass + margin <= a;
    }
    let mut quiets;
    if front.hopeless {
        front.threatened = state
            .get_board()
            .iter_pieces_by_color(us)
            .filter(|p| {
                material_piece_value(p, weights) >= 5.0
                    && attacked_memo(state, p.position, us.opposite())
            })
            .map(|p| p.position)
            .collect();
        let mut from: Vec<Position> = front.threatened.clone();
        let mut add = |k: MoveKey| {
            let p = Position::new(k.0, k.1);
            if let Some(p) = p {
                if !from.contains(&p) {
                    from.push(p);
                }
            }
        };
        if let Some(k) = tt_move {
            add(k);
        }
        if let Some(ks) = ctx.killers.get(ply) {
            for k in ks.iter().flatten() {
                add(*k);
            }
        }
        if let Some(k) = ctx.refute.get(ply).copied().flatten() {
            add(k);
        }
        // Material cannot tell that a quiet jump will mate a lone royal, so
        // keep the checks of our Shitennou, and none of its other moves.
        let target = state
            .get_board()
            .single_royal(us.opposite())
            .filter(|_| ctx.shitennou_mates);
        let hunters: Vec<Position> = target.map_or_else(Vec::new, |_| {
            jump_mate::shitennou(state, us)
                .filter(|p| !from.contains(p))
                .collect()
        });
        from.extend(&hunters);
        front.threatened.extend(&hunters);
        let pieces: Vec<Piece> = from
            .iter()
            .filter_map(|p| state.get_board().get_piece(*p))
            .filter(|p| p.color == us)
            .collect();
        quiets = Vec::new();
        state.generate_legal_moves_for_pieces_mode(&pieces, LegalMoveGen::All, &mut quiets);
        if let Some(royal) = target {
            quiets.retain(|m| !hunters.contains(&m.from) || jump_mate::aligned(m.to, royal));
        }
    } else {
        quiets = state.generate_legal_moves_mode(LegalMoveGen::WithoutQuietMultiLeg);
    }
    quiets.retain(|m| {
        !move_captures_enemy(state, m) && !loud_promo(state, m, ctx.experiments.trial.shi_lmr())
    });
    order_moves_with_heuristics(state, weights, &mut quiets, ctx, ply, false, false);
    prefer_tt_move(&mut quiets, tt_move);
    prefer_refutation(&mut quiets, tt_move, ctx, ply);
    let hopeless = front.hopeless;
    if hopeless {
        best = best.max(front.pass);
    }
    let searched = base + quiets.len();
    let (b, k, a2, cut, _) = search_move_list(
        state,
        weights,
        depth,
        a,
        beta,
        is_pv,
        ctx,
        ply,
        MoveFeed::sorted(quiets),
        base,
        tt_move,
        false,
        Some(&front),
    );
    if b > best {
        best = b;
        key = k;
    }
    a = a.max(a2);
    if cut || ctx.abort || hopeless {
        return (best, key);
    }
    // Quiet two-step moves, as in the ordinary second stage.
    if front.pass + margin > a {
        let mut later = state.generate_legal_moves_mode(LegalMoveGen::QuietMultiLegOnly);
        order_moves_with_heuristics(state, weights, &mut later, ctx, ply, true, false);
        prefer_tt_move(&mut later, tt_move);
        let (b, k, _, _, _) = search_move_list(
            state,
            weights,
            depth,
            a,
            beta,
            is_pv,
            ctx,
            ply,
            MoveFeed::sorted(later),
            searched,
            tt_move,
            false,
            Some(&front),
        );
        if b > best {
            best = b;
            key = k;
        }
    }
    (best, key)
}

fn pass_window(
    state: &mut GameState,
    weights: &EvalWeights,
    depth: u32,
    alpha: i32,
    beta: i32,
    ctx: &mut SearchContext,
) -> i32 {
    let parent_ply = ctx.ply;
    let prev_turn = state.get_current_turn();
    let saved_quiet = ctx.experiments.quiet_entry.take();
    let saved_prev = ctx.experiments.previous_move.take();
    let saved = (
        ctx.last_ab_capture_enemy,
        ctx.last_ab_to,
        ctx.last_ab_wipe,
        ctx.last_ab_mover_large,
        ctx.quiesce_entry_depth,
        ctx.allow_null,
    );
    ctx.last_ab_capture_enemy = 0.0;
    ctx.last_ab_to = None;
    ctx.last_ab_wipe = false;
    ctx.last_ab_mover_large = false;
    ctx.allow_null = false;
    state.set_current_turn(prev_turn.opposite());
    state.push_repetition_key();
    ctx.ply = parent_ply + 1;
    let score = -alphabeta(state, weights, depth - 1, -beta, -alpha, false, ctx);
    ctx.ply = parent_ply;
    state.pop_repetition_key();
    state.set_current_turn(prev_turn);
    ctx.experiments.quiet_entry = saved_quiet;
    ctx.experiments.previous_move = saved_prev;
    (
        ctx.last_ab_capture_enemy,
        ctx.last_ab_to,
        ctx.last_ab_wipe,
        ctx.last_ab_mover_large,
        ctx.quiesce_entry_depth,
        ctx.allow_null,
    ) = saved;
    score
}
