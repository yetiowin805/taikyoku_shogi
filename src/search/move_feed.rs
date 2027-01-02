//! Hand out a node's moves one at a time. Most nodes stop at an early move, so
//! tests that only place or admit later moves wait until the search asks for
//! them. The order is the one that sorting the tested list would give.
use super::{
    capture_lands_exposed, evasion, experiments, history_score, killer_rank,
    move_resolves_last_royal_check, policy_v3, prefer_tt_move, same_tt_move, EvalWeights,
    GameState, LandingAttackCache, Move, MoveKey, SearchContext,
};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Capture score, killer rank, history. Larger comes first.
type Key = (i32, i32, i32);

/// How a capture ranks if its landing is safe, and if it is not. Equal when
/// that makes no difference.
#[derive(Clone, Copy)]
pub(super) struct CaptureOrder {
    pub(super) safe: i32,
    pub(super) exposed: i32,
}

impl CaptureOrder {
    pub(super) fn settled(score: i32) -> Self {
        Self {
            safe: score,
            exposed: score,
        }
    }
}

pub(super) struct MoveFeed {
    pub(super) moves: Vec<Move>,
    next: usize,
    untested: Option<Box<Untested>>,
}

struct Untested {
    /// Unsearched moves by their best possible key. Ties keep generation order.
    heap: BinaryHeap<(Key, Reverse<usize>)>,
    /// Score of a move whose landing has not been tested, if it is exposed.
    exposed: Vec<Option<i32>>,
    attacks: LandingAttackCache,
    /// The hash move, to be searched before anything else is tested. It trades
    /// places with the best move, so the rest then needs the whole order.
    hash_move: Option<MoveKey>,
    /// Searched before the others if there is no hash move.
    refutation: Option<MoveKey>,
    /// Set if our last royal is in check: leave out moves that do not help.
    evading: Option<Option<evasion::Check>>,
}

impl MoveFeed {
    /// Moves that are already sorted and tested.
    pub(super) fn sorted(moves: Vec<Move>) -> Self {
        Self {
            moves,
            next: 0,
            untested: None,
        }
    }

    /// Every capture and promotion of a node that is not in check.
    pub(super) fn captures(
        state: &GameState,
        weights: &EvalWeights,
        moves: Vec<Move>,
        ctx: &SearchContext,
        hash_move: Option<MoveKey>,
    ) -> Self {
        let refutation = policy_v3::refutation(ctx, ctx.ply);
        Self::untested(state, weights, moves, ctx, hash_move, refutation, None)
    }

    /// The answers to a check.
    pub(super) fn evasions(
        state: &GameState,
        weights: &EvalWeights,
        ctx: &SearchContext,
        hash_move: Option<MoveKey>,
    ) -> Self {
        let check = evasion::Check::find(state);
        let moves = check
            .as_ref()
            .map_or_else(|| state.generate_legal_moves(), |check| check.moves(state));
        Self::untested(state, weights, moves, ctx, hash_move, None, Some(check))
    }

    fn untested(
        state: &GameState,
        weights: &EvalWeights,
        moves: Vec<Move>,
        ctx: &SearchContext,
        hash_move: Option<MoveKey>,
        refutation: Option<MoveKey>,
        evading: Option<Option<evasion::Check>>,
    ) -> Self {
        // Searching a move updates these scores, so take them all now.
        let mut exposed = Vec::with_capacity(moves.len());
        let heap = moves
            .iter()
            .enumerate()
            .map(|(i, mv)| {
                let capture = super::capture_order(state, weights, mv);
                let learned = experiments::capture_history_score(ctx, state, mv);
                let safe = capture.safe.saturating_add(learned);
                exposed.push(
                    (capture.safe != capture.exposed)
                        .then(|| capture.exposed.saturating_add(learned)),
                );
                let history = history_score(ctx, mv)
                    .saturating_add(experiments::continuation_score(ctx, state, mv))
                    .saturating_add(super::walk_order(state, weights, mv));
                ((safe, killer_rank(ctx, ctx.ply, mv), history), Reverse(i))
            })
            .collect();
        Self {
            moves,
            next: 0,
            untested: Some(Box::new(Untested {
                heap,
                exposed,
                attacks: LandingAttackCache::new(),
                hash_move,
                refutation,
                evading,
            })),
        }
    }

    /// Index of the next move to search. `state` must be the node's position.
    pub(super) fn next(&mut self, state: &mut GameState) -> Option<usize> {
        if let Some(untested) = self.untested.as_mut() {
            let named = |key: Option<MoveKey>| {
                let matches = |&(_, mv): &(usize, &Move)| key.is_some_and(|k| same_tt_move(mv, k));
                let mut found = self.moves.iter().enumerate().filter(matches);
                (found.next().map(|(i, _)| i), found.next().is_some())
            };
            if self.next > 0 {
                // The hash move did not cut.
                self.finish(state);
            } else if let (Some(i), shared) = named(untested.hash_move) {
                if shared {
                    // Two routes have this key, and the one sorted first counts.
                    self.finish(state);
                } else if untested.admits(state, &self.moves[i]) {
                    self.next = 1;
                    return Some(i);
                }
            }
        }
        let Some(untested) = self.untested.as_mut() else {
            self.next += 1;
            return (self.next <= self.moves.len()).then(|| self.next - 1);
        };
        untested.hash_move = None;
        if let Some(key) = untested.refutation {
            let same = |mv: &Move| same_tt_move(mv, key);
            if let Some(i) = self.moves.iter().position(same) {
                if self.moves[i + 1..].iter().any(same) {
                    self.finish(state);
                    return self.next(state);
                }
                untested.heap.retain(|&(_, Reverse(j))| j != i);
                untested.refutation = None;
                return Some(i);
            }
            untested.refutation = None;
        }
        untested.next(state, &self.moves)
    }

    /// Make the tests that are left and sort everything.
    fn finish(&mut self, state: &mut GameState) {
        let Some(mut untested) = self.untested.take() else {
            return;
        };
        let hash_move = untested.hash_move;
        let mut sorted = Vec::with_capacity(self.moves.len());
        while let Some(i) = untested.next(state, &self.moves) {
            sorted.push(self.moves[i].clone());
        }
        prefer_tt_move(&mut sorted, hash_move);
        policy_v3::put_refutation(&mut sorted, hash_move, untested.refutation);
        self.moves = sorted;
    }
}

impl Untested {
    fn admits(&self, state: &mut GameState, mv: &Move) -> bool {
        self.evading
            .as_ref()
            .is_none_or(|check| move_resolves_last_royal_check(state, mv, check.as_ref()))
    }

    fn next(&mut self, state: &mut GameState, moves: &[Move]) -> Option<usize> {
        loop {
            let (mut key, Reverse(i)) = self.heap.pop()?;
            if let Some(exposed) = self.exposed[i].take() {
                if capture_lands_exposed(state, &moves[i], &mut self.attacks) {
                    key.0 = exposed;
                    self.heap.push((key, Reverse(i)));
                    continue;
                }
            }
            if self.admits(state, &moves[i]) {
                return Some(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        moves_resolving_last_royal_check, order_moves_with_heuristics, stm_last_royal_in_check,
        with_quiesce_test_context,
    };
    use super::*;
    use crate::game_state::LegalMoveGen;
    use crate::piece::{Color, Piece, PieceType};
    use crate::position::Position;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn drain(mut feed: MoveFeed, state: &mut GameState) -> Vec<Move> {
        std::iter::from_fn(|| feed.next(state).map(|i| feed.moves[i].clone())).collect()
    }

    /// Crowded boards around a lone king, so that checks and exposed captures are common.
    #[test]
    fn a_feed_gives_the_order_of_the_tested_and_sorted_list() {
        let weights = EvalWeights::seed();
        let mut rng = StdRng::seed_from_u64(1);
        let (mut checks, mut retakes) = (0, 0);
        for board in 0..150 {
            let mut state = GameState::new();
            let center = Position::new(18, 18).unwrap();
            state.place_piece(Piece::new(PieceType::King, Color::Black, center));
            for piece in 0..70 {
                // The moves must not depend on what was learned before the last few pieces.
                if piece == 60 {
                    state.prepare_search(super::super::large_victim_kinds(&weights), None, None);
                }
                let at = Position::new(rng.gen_range(10..27), rng.gen_range(10..27)).unwrap();
                let kinds = crate::eval::ALL_PIECE_TYPES;
                let kind = kinds[rng.gen_range(0..kinds.len())];
                let color = [Color::Black, Color::White][rng.gen_range(0..2)];
                if state.get_board().is_empty(at) && !kind.is_royal() {
                    state.place_piece(Piece::new(kind, color, at));
                }
            }
            state.place_piece(Piece::new(
                PieceType::King,
                Color::White,
                Position::new(18, 30).unwrap(),
            ));
            let checked = stm_last_royal_in_check(&state);
            let all = if checked {
                state.generate_legal_moves()
            } else {
                state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly)
            };
            if all.is_empty() {
                continue;
            }
            let mut pick = || Some(super::super::move_tt_key(&all[rng.gen_range(0..all.len())]));
            let (hash, refutation) = (pick(), pick());
            for (hash, refutation) in [
                (None, None),
                (hash, None),
                (None, refutation),
                (hash, refutation),
                (hash, hash),
            ] {
                let learned = &state;
                with_quiesce_test_context(&state, &weights, 0, None, |state, ctx| {
                    *state = learned.clone_for_lookahead();
                    state.ensure_eval_inc(&weights);
                    ctx.control = Some(policy_v3::Control::Nqf);
                    ctx.refute = vec![refutation; ctx.ply + 1];
                    let mut want = if checked {
                        let mut moves = all.clone();
                        moves.retain(|mv| move_resolves_last_royal_check(state, mv, None));
                        assert_eq!(moves, moves_resolving_last_royal_check(state));
                        moves
                    } else {
                        all.clone()
                    };
                    let ply = ctx.ply;
                    order_moves_with_heuristics(state, &weights, &mut want, ctx, ply, false, false);
                    prefer_tt_move(&mut want, hash);
                    let feed = if checked {
                        checks += 1;
                        MoveFeed::evasions(state, &weights, ctx, hash)
                    } else {
                        policy_v3::prefer_refutation(&mut want, hash, ctx, ply);
                        let feed = MoveFeed::captures(state, &weights, all.clone(), ctx, hash);
                        let untested = feed.untested.as_ref().unwrap();
                        retakes += untested.exposed.iter().flatten().count();
                        feed
                    };
                    assert_eq!(
                        drain(feed, state),
                        want,
                        "board {board} {hash:?} {refutation:?}"
                    );
                });
            }
        }
        assert!(checks > 50 && retakes > 50, "{checks} {retakes}");
    }
}
