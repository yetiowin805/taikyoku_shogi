//! Experiment `generals_20261231`: count captures that are ready where the search stops.
use super::{attacked_memo, capture_floor, generate_captures_hitting_square};
use crate::{
    board::Board,
    eval::{material_piece_value, EvalWeights},
    game_state::{GameState, Move},
    move_simulation::{simulate_move, BoardLike},
    movement::{direction::Direction, MovementConfig},
    piece::{Color, Piece, PieceType},
    position::Position,
};
use serde::{Deserialize, Serialize};

/// No capture earns credit for more than this many points.
const MOST: f32 = 900.;
/// Sweeps that win less than this are ignored.
const FLOOR: f32 = 30.;
/// Smallest price of a major piece.
const MAJOR: f32 = 240.;
/// Capturers of one major whose safety is checked, cheapest first.
const CAPTURERS: usize = 3;
/// Landings per side whose safety is checked, best first.
const CHECKS: usize = 4;

/// Points added to a leaf per point of the best captures that are ready there. A sweep is a range
/// capturer's slide, which takes everything on its way.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadyCapture {
    /// For the best sweep of the side to move, which can play it at once.
    pub sweep: f32,
    /// Against the side to move, for the best sweep it may still answer.
    pub enemy_sweep: f32,
    /// For the side to move's best other capture of a piece worth `MAJOR` or more.
    pub major: f32,
    /// Count only Great Generals, not the five other pieces that capture everything on a line.
    pub generals_only: bool,
    /// Stop as soon as the search window is settled (#385). Faster, but it can change the move.
    /// Off, agents play as they did before that change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub early_stops: bool,
}

/// Landings of one slide between two blockers. All of them win `sum` points on the way.
struct Lane {
    sum: f32,
    capturer: Piece,
    direction: Direction,
    /// Distance of the next landing to check.
    next: u8,
    /// Distance of the last one.
    last: u8,
}

impl ReadyCapture {
    pub(crate) fn check(&self) -> Result<(), String> {
        if [self.sweep, self.enemy_sweep, self.major]
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
        {
            Ok(())
        } else {
            Err("ready_capture credits must be between 0 and 1".into())
        }
    }

    /// `score` with the credits, from the view of the side to move. Like any
    /// fail-soft search, returns only a bound when the result is outside `alpha..beta`.
    pub(crate) fn adjust(
        &self,
        state: &GameState,
        weights: &EvalWeights,
        score: i32,
        alpha: i32,
        beta: i32,
    ) -> i32 {
        let gain = |v: f32| (self.sweep * v.min(MOST)) as i32;
        let risk = |v: f32| (self.enemy_sweep * v.min(MOST)) as i32;
        let major = |v: f32| (self.major * v.min(MOST)) as i32;
        let sweeps = |color, credit: f32| match credit > 0. {
            true => self.lanes(state.get_board(), color, weights),
            false => Vec::new(),
        };
        // Each step narrows what the score can be, and stops once that settles the window. The
        // retake checks cost the most, so they come last.
        let high = score + gain(MOST) + major(MOST);
        if high <= alpha {
            return high;
        }
        let low = score - risk(MOST);
        if low >= beta {
            return low;
        }
        let (board, us) = (state.get_board(), state.get_current_turn());
        if !self.early_stops {
            let never = |_: f32, _: f32| false;
            let score = match self.major > 0. {
                true => score + major(best_major(state, weights, never).0),
                false => score,
            };
            let ours = sweeps(us, self.sweep);
            let high = score + gain(top(&ours));
            if high <= alpha {
                return high;
            }
            let theirs = sweeps(us.opposite(), self.enemy_sweep);
            let low = score - risk(top(&theirs));
            if low >= beta {
                return low;
            }
            let high = score + gain(best_sweep(board, ours, weights, never).0);
            if high <= alpha {
                return high;
            }
            return high - risk(best_sweep(board, theirs, weights, never).0);
        }
        let ours = sweeps(us, self.sweep);
        let high = score + gain(top(&ours));
        if high + major(MOST) <= alpha {
            return high + major(MOST);
        }
        let theirs = sweeps(us.opposite(), self.enemy_sweep);
        let threat = risk(top(&theirs));
        if score - threat >= beta {
            return score - threat;
        }
        let mut score = score;
        if self.major > 0. {
            let (least, most) = best_major(state, weights, |least, most| {
                high + major(most) <= alpha || score - threat + major(least) >= beta
            });
            if high + major(most) <= alpha {
                return high + major(most);
            }
            score += major(least);
            if score - threat >= beta {
                return score - threat;
            }
        }
        let (least, most) = best_sweep(board, ours, weights, |least, most| {
            score + gain(most) <= alpha || score + gain(least) - threat >= beta
        });
        if score + gain(most) <= alpha {
            return score + gain(most);
        }
        let score = score + gain(least);
        if score - threat >= beta {
            return score - threat;
        }
        let (least, most) = best_sweep(board, theirs, weights, |least, most| {
            score - risk(least) <= alpha || score - risk(most) >= beta
        });
        if score - risk(least) <= alpha {
            score - risk(least)
        } else {
            score - risk(most)
        }
    }

    /// Every capturing slide of `color` that wins at least `FLOOR` before any retake.
    fn lanes(&self, board: &Board, color: Color, weights: &EvalWeights) -> Vec<Lane> {
        let mut found = Vec::new();
        let capturers = match self.early_stops {
            true => large(board, color, weights),
            // Equal sweeps are checked in the order of the piece list.
            false => {
                let mut capturers = large(board, color, weights);
                capturers.retain(|p| !sweep_lines(p.piece_type)[0].is_empty());
                capturers.sort_by_key(|p| board.slot_at(p.position));
                capturers
            }
        };
        for g in &capturers {
            if self.generals_only && g.piece_type != PieceType::GreatGeneral {
                continue;
            }
            for &direction in sweep_lines(g.piece_type).into_iter().flatten() {
                let mut lane = |sum: f32, next: u8, last: u8| {
                    if sum >= FLOOR && next <= last {
                        found.push(Lane {
                            sum,
                            capturer: *g,
                            direction,
                            next,
                            last,
                        });
                    }
                };
                let (mut sum, mut next, mut open) = (0., 1, true);
                for (distance, p) in board.ray_pieces(g.position, direction) {
                    lane(sum, next, distance - 1);
                    if stops(g.piece_type, p.piece_type) {
                        open = false;
                        break;
                    }
                    let value = material_piece_value(&p, weights);
                    if p.color == color {
                        sum -= value;
                        next = distance + 1;
                    } else {
                        sum += value;
                        next = distance;
                    }
                }
                if open {
                    lane(sum, next, room(g.position, direction));
                }
            }
        }
        found
    }
}

/// The directions in which a piece captures everything on its way.
fn sweep_lines(kind: PieceType) -> [&'static [Direction]; 2] {
    use Direction::*;
    use PieceType::*;
    const STRAIGHT: &[Direction] = &[N, E, S, W];
    const DIAGONAL: &[Direction] = &[NE, SE, SW, NW];
    match kind {
        GreatGeneral => [STRAIGHT, DIAGONAL],
        ViceGeneral | BishopGeneral | FierceDragon => [DIAGONAL, &[]],
        FlyingGeneral | FlyingCrocodile => [STRAIGHT, &[]],
        _ => [&[], &[]],
    }
}

/// All pieces of `color` that are range capturers or worth `MAJOR`, and maybe others. The board
/// tracks them during a search.
fn large(board: &Board, color: Color, weights: &EvalWeights) -> Vec<Piece> {
    match board.large_victims(color) {
        Some(tracked) if capture_floor(weights) <= MAJOR => tracked.copied().collect(),
        _ => board.pieces_by_color(color).to_vec(),
    }
}

/// Squares from `from` to the edge.
fn room(from: Position, direction: Direction) -> u8 {
    let (dx, dy) = direction.to_offset();
    let along = |at: u8, step: i8| match step {
        0 => u8::MAX,
        1 => 35 - at,
        _ => at,
    };
    along(from.file(), dx).min(along(from.rank(), dy))
}

fn top(lanes: &[Lane]) -> f32 {
    lanes.iter().fold(0f32, |m, x| m.max(x.sum))
}

/// Can `slider` neither pass nor take `other`? Mirrors the blocker sets in `movement::pieces`.
fn stops(slider: PieceType, other: PieceType) -> bool {
    use PieceType::*;
    match other {
        King | CrownPrince | GreatGeneral => true,
        ViceGeneral => !matches!(slider, GreatGeneral | FlyingGeneral),
        FlyingGeneral | FlyingCrocodile => !matches!(slider, GreatGeneral | ViceGeneral),
        BishopGeneral | FierceDragon => {
            !matches!(slider, GreatGeneral | ViceGeneral | FlyingGeneral)
        }
        _ => false,
    }
}

/// The best sweep after subtracting the capturer wherever it could be retaken. Returns the least and
/// the most it can be, which are equal unless `settled` stopped the checks early.
fn best_sweep(
    board: &Board,
    mut lanes: Vec<Lane>,
    weights: &EvalWeights,
    settled: impl Fn(f32, f32) -> bool,
) -> (f32, f32) {
    let mut best = 0f32;
    for _ in 0..CHECKS {
        // The first of the largest: a capture comes before the empty squares behind it.
        let next = lanes
            .iter_mut()
            .filter(|x| x.next <= x.last)
            .reduce(|m, x| if x.sum > m.sum { x } else { m })
            .filter(|x| x.sum > best);
        let Some(lane) = next else { break };
        if settled(best, lane.sum) {
            return (best, lane.sum);
        }
        let g = lane.capturer;
        let to = along(g.position, lane.direction, lane.next);
        lane.next += 1;
        let retaken = board.sweep_is_retaken(g.position, to, g.color.opposite());
        best = best.max(if retaken {
            lane.sum - material_piece_value(&g, weights)
        } else {
            lane.sum
        });
    }
    (best, best)
}

/// The square `distance` steps from `from`, which must be on the board.
fn along(from: Position, direction: Direction, distance: u8) -> Position {
    let (dx, dy) = direction.to_offset();
    let step = |at: u8, d: i8| (at as i8 + d * distance as i8) as u8;
    Position::new(step(from.file(), dx), step(from.rank(), dy)).expect("lanes end at the edge")
}

/// The side to move's best capture of a major piece, less the capturer if it is retaken. Returns
/// the least and the most it can be, like `best_sweep`.
fn best_major(
    state: &GameState,
    weights: &EvalWeights,
    settled: impl Fn(f32, f32) -> bool,
) -> (f32, f32) {
    let (board, us) = (state.get_board(), state.get_current_turn());
    let mut targets: Vec<(f32, Position)> = large(board, us.opposite(), weights)
        .iter()
        .filter(|p| !p.piece_type.is_royal())
        .map(|p| (material_piece_value(p, weights), p.position))
        .filter(|x| x.0 >= MAJOR)
        .collect();
    targets.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut best = 0f32;
    for (value, at) in targets {
        if value <= best {
            break;
        }
        if settled(best, value) {
            return (best, value);
        }
        if !attacked_memo(state, at, us) {
            continue;
        }
        let mut hits: Vec<(f32, Move)> = generate_captures_hitting_square(state, at)
            .into_iter()
            .filter(|mv| mv.to == at)
            .filter_map(|mv| {
                let mover = board.get_piece(mv.from)?;
                // Sweeps have their own credit.
                (!MovementConfig::uses_capturing_range(&mover, mv.from, at))
                    .then(|| (material_piece_value(&mover, weights), mv))
            })
            .collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The cheapest capturers first.
        for (price, mv) in hits.into_iter().take(CAPTURERS) {
            let mover = board.get_piece(mv.from).unwrap();
            let after = simulate_move(board, &mv, &mover);
            let held = after.is_position_attacked_by_color(at, us.opposite());
            best = best.max(value - if held { price } else { 0. });
            if !held {
                break;
            }
        }
    }
    (best, best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        eval::EvalCheckpoint,
        movement::{MovementConfig, MovementGenerator},
    };
    use PieceType::*;

    fn at(file: u8, rank: u8) -> Position {
        Position::new(file, rank).unwrap()
    }
    fn board(pieces: &[(PieceType, Color, u8, u8)]) -> Board {
        let mut b = Board::new();
        for &(kind, color, file, rank) in pieces {
            b.place_piece(Piece::new(kind, color, at(file, rank)));
        }
        b
    }
    fn weights() -> EvalWeights {
        EvalCheckpoint::seed("ready-capture").weights
    }
    const CREDIT: ReadyCapture = ReadyCapture {
        sweep: 1.,
        enemy_sweep: 0.5,
        major: 0.,
        generals_only: false,
        early_stops: true,
    };
    fn state(b: &Board, us: Color) -> GameState {
        let mut s = GameState::new();
        for c in [Color::Black, Color::White] {
            for p in b.pieces_by_color(c) {
                s.place_piece(*p);
            }
        }
        s.set_current_turn(us);
        s
    }
    fn score(credit: &ReadyCapture, b: &Board, us: Color) -> i32 {
        credit.adjust(&state(b, us), &weights(), 0, i32::MIN / 2, i32::MAX / 2)
    }
    fn full(b: &Board, us: Color) -> i32 {
        score(&CREDIT, b, us)
    }

    #[test]
    fn credits_a_safe_sweep_to_its_owner_and_charges_the_other_side() {
        let b = board(&[
            (GreatGeneral, Color::Black, 5, 5),
            (FreeKing, Color::White, 5, 12),
            (FreeKing, Color::White, 5, 14),
        ]);
        let two = 2. * weights().piece_value(FreeKing);
        let two = two.min(MOST) as i32;
        assert_eq!(full(&b, Color::Black), two);
        assert_eq!(full(&b, Color::White), -(two as f32 * 0.5) as i32);
    }

    #[test]
    fn a_retaken_capturer_and_a_blocked_line_earn_nothing() {
        // The Gold General beside the only landing square retakes.
        let guarded = board(&[
            (GreatGeneral, Color::Black, 5, 5),
            (FreeKing, Color::White, 5, 35),
            (GoldGeneral, Color::White, 6, 35),
        ]);
        let blocked = board(&[
            (GreatGeneral, Color::Black, 5, 5),
            (King, Color::White, 5, 10),
            (FreeKing, Color::White, 5, 12),
        ]);
        let price = weights().piece_value(GreatGeneral);
        assert!(price > weights().piece_value(FreeKing));
        assert_eq!(full(&guarded, Color::Black), 0);
        assert_eq!(full(&blocked, Color::Black), 0);
    }

    #[test]
    fn generals_only_ignores_other_capturers() {
        let vice = board(&[
            (ViceGeneral, Color::Black, 5, 5),
            (FreeKing, Color::White, 12, 12),
        ]);
        let only = ReadyCapture {
            generals_only: true,
            ..CREDIT
        };
        assert!(full(&vice, Color::Black) > 0);
        assert_eq!(score(&only, &vice, Color::Black), 0);
    }

    #[test]
    fn a_major_counts_in_full_only_when_its_capturer_is_not_retaken() {
        let credit = ReadyCapture {
            sweep: 0.,
            enemy_sweep: 0.,
            major: 1.,
            generals_only: false,
            early_stops: true,
        };
        let mut pieces = vec![
            (FreeKing, Color::Black, 5, 5),
            (FlyingGeneral, Color::White, 5, 12),
        ];
        let safe = board(&pieces);
        pieces.push((GoldGeneral, Color::White, 6, 12));
        let guarded = board(&pieces);
        let w = weights();
        let (prize, price) = (w.piece_value(FlyingGeneral), w.piece_value(FreeKing));
        assert!(prize >= MAJOR);
        assert_eq!(score(&credit, &safe, Color::Black), prize.min(MOST) as i32);
        let left = (prize - price).max(0.) as i32;
        assert_eq!(score(&credit, &guarded, Color::Black), left);
        // The credit is for the side to move only.
        assert_eq!(score(&credit, &guarded, Color::White), 0);
    }

    #[test]
    fn a_narrow_window_returns_a_bound_on_the_full_score() {
        let b = board(&[
            (GreatGeneral, Color::Black, 5, 5),
            (FreeKing, Color::White, 5, 12),
            (ViceGeneral, Color::White, 20, 20),
            (FreeKing, Color::Black, 24, 24),
        ]);
        for us in [Color::Black, Color::White] {
            let exact = full(&b, us);
            for early_stops in [false, true] {
                let credit = ReadyCapture {
                    early_stops,
                    ..CREDIT
                };
                assert_eq!(score(&credit, &b, us), exact);
                for alpha in (-1000..1000).step_by(50) {
                    let v = credit.adjust(&state(&b, us), &weights(), 0, alpha, alpha + 1);
                    assert!(if v <= alpha { exact <= v } else { exact >= v });
                }
            }
        }
    }

    /// Landings must be the squares the move generator allows, also past every other capturer.
    #[test]
    fn landings_match_generated_targets() {
        let capturers = [
            GreatGeneral,
            ViceGeneral,
            FlyingGeneral,
            FlyingCrocodile,
            BishopGeneral,
            FierceDragon,
        ];
        for slider in capturers {
            for other in capturers.into_iter().chain([King, CrownPrince, FreeKing]) {
                for color in [Color::Black, Color::White] {
                    let g = Piece::new(slider, Color::Black, at(10, 10));
                    let mut b = Board::new();
                    b.place_piece(g);
                    for (dx, dy) in [(1, 1), (0, 1), (1, 0)] {
                        for (k, kind, c) in [(4, FreeKing, Color::White), (7, other, color)] {
                            b.place_piece(Piece::new(kind, c, at(10 + dx * k, 10 + dy * k)));
                        }
                    }
                    let legal = MovementGenerator::generate_targets(
                        &g,
                        &b,
                        &MovementConfig::for_piece(&g).capabilities,
                    );
                    let w = weights();
                    let found: Vec<_> = CREDIT
                        .lanes(&b, Color::Black, &w)
                        .iter()
                        .filter(|x| x.capturer.position == g.position)
                        .flat_map(|x| (x.next..=x.last).map(|k| along(g.position, x.direction, k)))
                        .collect();
                    assert!(
                        found.iter().all(|to| legal.contains(to)),
                        "{slider:?} {other:?}"
                    );
                    // Past the first Free King every legal landing is found unless it loses points.
                    if color == Color::White {
                        let far = |to: &&Position| {
                            to.file().max(to.rank()) >= 14 && to.file().min(to.rank()) >= 10
                        };
                        for to in legal.iter().filter(far) {
                            assert!(found.contains(to), "{slider:?} {other:?} {to:?}");
                        }
                    }
                }
            }
        }
    }
}
