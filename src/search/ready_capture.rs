//! Experiment `generals_20261231`: count captures that are ready where the search stops.
use super::{attacked_memo, generate_captures_hitting_square};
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
}

/// Net points on the way, the capturer, and where it lands.
type Landing = (f32, Piece, Position);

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
        // Cheapest bounds first. Nearly every leaf stops before the retake checks.
        let (board, us) = (state.get_board(), state.get_current_turn());
        let major = |v: f32| (self.major * v.min(MOST)) as i32;
        let most = score + gain(MOST) + major(MOST);
        if most <= alpha {
            return most;
        }
        if score - risk(MOST) >= beta {
            return score - risk(MOST);
        }
        let score = if self.major > 0. {
            score + major(best_major(state, weights))
        } else {
            score
        };
        let top = |v: &[Landing]| v.iter().fold(0f32, |m, x| m.max(x.0));
        let ours = self.landings(board, us, weights);
        let high = score + gain(top(&ours));
        if high <= alpha {
            return high;
        }
        let theirs = self.landings(board, us.opposite(), weights);
        let low = score - risk(top(&theirs));
        if low >= beta {
            return low;
        }
        let high = score + gain(best(board, ours, weights));
        if high <= alpha {
            return high;
        }
        high - risk(best(board, theirs, weights))
    }

    /// Every capturing slide of `color` that wins at least `FLOOR` before any retake.
    fn landings(&self, board: &Board, color: Color, weights: &EvalWeights) -> Vec<Landing> {
        use Direction::*;
        use PieceType::*;
        let straight = &[N, E, S, W][..];
        let diagonal = &[NE, SE, SW, NW][..];
        let mut found = Vec::new();
        for g in board.pieces_by_color(color) {
            let lines = match g.piece_type {
                GreatGeneral => [straight, diagonal],
                _ if self.generals_only => continue,
                ViceGeneral | BishopGeneral | FierceDragon => [diagonal, &[]],
                FlyingGeneral | FlyingCrocodile => [straight, &[]],
                _ => continue,
            };
            for &direction in lines.into_iter().flatten() {
                let (dx, dy) = direction.to_offset();
                let (mut at, mut sum) = (g.position, 0.);
                loop {
                    let next = board.blocker_distance(at, direction);
                    let square = |k: i16| {
                        let x = i16::from(at.file()) + i16::from(dx) * k;
                        let y = i16::from(at.rank()) + i16::from(dy) * k;
                        ((0..36).contains(&x) && (0..36).contains(&y))
                            .then(|| Position::from_index((y * 36 + x) as usize))
                            .flatten()
                    };
                    if sum >= FLOOR {
                        let empty = (1..next.map_or(36, i16::from)).map_while(square);
                        found.extend(empty.map(|to| (sum, *g, to)));
                    }
                    let Some((to, p)) = next
                        .and_then(|d| square(i16::from(d)))
                        .and_then(|to| Some((to, board.get_piece(to)?)))
                    else {
                        break;
                    };
                    if stops(g.piece_type, p.piece_type) {
                        break;
                    }
                    at = to;
                    let value = material_piece_value(&p, weights);
                    if p.color == color {
                        sum -= value;
                    } else {
                        sum += value;
                        if sum >= FLOOR {
                            found.push((sum, *g, at));
                        }
                    }
                }
            }
        }
        found
    }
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

/// The best sweep after subtracting the capturer wherever it could be retaken.
fn best(board: &Board, mut found: Vec<Landing>, weights: &EvalWeights) -> f32 {
    let mut best = 0f32;
    for _ in 0..CHECKS {
        // The first of the largest: a capture comes before the empty squares behind it.
        let next = found
            .iter_mut()
            .reduce(|m, x| if x.0 > m.0 { x } else { m })
            .filter(|x| x.0 > best);
        let Some(landing) = next else { break };
        let (sum, g, to) = *landing;
        landing.0 = 0.;
        let after = simulate_move(board, &Move::new(g.position, to), &g);
        let retaken = after.is_position_attacked_by_color(to, g.color.opposite());
        best = best.max(if retaken {
            sum - material_piece_value(&g, weights)
        } else {
            sum
        });
    }
    best
}

/// The side to move's best capture of a major piece, less the capturer if it is retaken.
fn best_major(state: &GameState, weights: &EvalWeights) -> f32 {
    let (board, us) = (state.get_board(), state.get_current_turn());
    let mut targets: Vec<(f32, Position)> = board
        .pieces_by_color(us.opposite())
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
    best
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
            for alpha in (-1000..1000).step_by(50) {
                let v = CREDIT.adjust(&state(&b, us), &weights(), 0, alpha, alpha + 1);
                assert!(if v <= alpha { exact <= v } else { exact >= v });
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
                        .landings(&b, Color::Black, &w)
                        .into_iter()
                        .filter(|x| x.1.position == g.position)
                        .map(|x| x.2)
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
