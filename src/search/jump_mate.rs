//! Can a Shitennou mate the last royal at once? It jumps any distance over anything, so
//! neither the capture search nor a material margin sees the quiet jump that ends the game.
use super::*;
use crate::board::{is_position_attacked_by_piece_iter, Board};
use crate::piece::PieceType;

/// The two squares share a file, rank or diagonal, so a Shitennou on one attacks the other.
pub(super) fn aligned(a: Position, b: Position) -> bool {
    let x = i32::from(a.file()) - i32::from(b.file());
    let y = i32::from(a.rank()) - i32::from(b.rank());
    a != b && (x == 0 || y == 0 || x.abs() == y.abs())
}

pub(super) fn shitennou(state: &GameState, color: Color) -> impl Iterator<Item = Position> + '_ {
    let army = state.get_board().pieces_by_color(color).iter();
    army.filter(|p| p.piece_type == PieceType::Shitennou)
        .map(|p| p.position)
}

/// The side to move has a Shitennou that can mate the last enemy royal now.
/// Every answer is checked, so a mate is never invented. A few can be missed: a defender
/// that could only recapture by exposing its royal still counts, and so does a step onto a
/// line that only the jump opens. A royal that we can already take is left to the captures.
pub(super) fn jump_mate(state: &mut GameState) -> bool {
    let us = state.get_current_turn();
    let Some(royal) = state.get_board().single_royal(us.opposite()) else {
        return false;
    };
    let hunters: Vec<Position> = shitennou(state, us).collect();
    if hunters.is_empty() {
        return false;
    }
    if let Some(known) = gate_memo_get(state, JUMP_MATE_GATE) {
        return known;
    }
    let found = mating_jumps(state.get_board(), &hunters, royal, us)
        .into_iter()
        .any(|jump| mates(state, jump, royal));
    gate_memo_set(state, JUMP_MATE_GATE, found)
}

/// Checks that no free step of the royal escapes, judged without making a move.
/// One safe step rules out every jump that leaves it uncovered, so a few attack
/// queries settle most positions.
fn mating_jumps(board: &Board, hunters: &[Position], royal: Position, us: Color) -> Vec<Move> {
    let them = us.opposite();
    let mut jumps: Vec<(Position, Position)> = Vec::new();
    for direction in Direction::ALL {
        let (file, rank) = direction.to_offset();
        let mut at = royal;
        while let Some(to) = at.offset(file, rank) {
            at = to;
            if !board.has_piece_of_color(to, us) {
                jumps.extend(
                    hunters
                        .iter()
                        .filter(|&&h| aligned(h, to))
                        .map(|&h| (h, to)),
                );
            }
        }
    }
    let king = board
        .get_piece(royal)
        .is_some_and(|p| p.piece_type == PieceType::King);
    for steps in 1..=if king { 2 } else { 1 } {
        for direction in Direction::ALL {
            let (file, rank) = direction.to_offset();
            let Some(flight) = royal.offset(file * steps, rank * steps) else {
                continue;
            };
            let blocked = steps == 2
                && royal
                    .offset(file, rank)
                    .is_some_and(|mid| !board.is_empty(mid));
            if blocked
                || board.has_piece_of_color(flight, them)
                || jumps.iter().all(|&(_, to)| aligned(flight, to))
                || board.line_attackers(flight, us).next().is_some()
            {
                continue;
            }
            // A jumping Shitennou stops guarding its old lines, so one alone holds
            // this square only against the jumps of the others.
            let mut guards = board.probed_candidates(flight, us).filter(|p| {
                is_position_attacked_by_piece_iter(board, flight, std::iter::once(*p), true)
            });
            let guard = guards.next().map(|p| p.position);
            if guard.is_some_and(|g| !hunters.contains(&g)) || guards.next().is_some() {
                continue;
            }
            jumps.retain(|&(from, to)| aligned(flight, to) || guard.is_some_and(|g| g != from));
            if jumps.is_empty() {
                return Vec::new();
            }
        }
    }
    jumps.retain(|&(_, to)| !recaptured(board, to, royal, them));
    jumps
        .into_iter()
        .map(|(from, to)| Move::new(from, to))
        .collect()
}

/// Something other than the royal attacks this square.
fn recaptured(board: &Board, at: Position, royal: Position, by: Color) -> bool {
    board
        .candidates(at, by)
        .filter(|p| p.position != royal)
        .any(|p| is_position_attacked_by_piece_iter(board, at, std::iter::once(p), false))
}

fn mates(state: &mut GameState, jump: Move, royal: Position) -> bool {
    if stm_last_royal_in_check(state) && !move_resolves_last_royal_check(state, &jump, None) {
        return false;
    }
    let to = jump.to;
    state.with_rule_only_probe(|state| {
        let Some(undo) = state.make_move_for_search(jump) else {
            return false;
        };
        let mate = !state.is_draw_by_progress_rule()
            && !recaptured(state.get_board(), to, royal, state.get_current_turn())
            && royal_is_stuck(state, royal)
            && last_royal_evasions(state).is_some_and(|answers| answers.is_empty());
        state.unmake_move_for_search(undo);
        mate
    })
}

/// Steps of the royal refute most candidates. Try them before generating the whole army.
fn royal_is_stuck(state: &mut GameState, royal: Position) -> bool {
    let Some(piece) = state.get_board().get_piece(royal) else {
        return false;
    };
    let steps = state.generate_legal_moves_for_pieces(&[piece]);
    !steps
        .iter()
        .any(|m| move_resolves_last_royal_check(state, m, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::EvalWeights;
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use Color::{Black, White};
    use PieceType::{
        Bishop, CrownPrince, GoldGeneral, GreatGeneral, King, Lance, Pawn, Rook, Shitennou,
    };

    fn at(file: u8, rank: u8) -> Position {
        Position::new(file, rank).unwrap()
    }

    /// Black to move, with a King far from the fight.
    fn board(pieces: &[(PieceType, Color, u8, u8)]) -> GameState {
        let mut state = GameState::new();
        state.place_piece(Piece::new(King, Black, at(5, 3)));
        for &(kind, color, file, rank) in pieces {
            state.place_piece(Piece::new(kind, color, at(file, rank)));
        }
        state.set_current_turn(Black);
        state
    }

    /// The corner prince is boxed in by its own pawns, and any jump to its diagonal mates.
    const BOXED: [(PieceType, Color, u8, u8); 5] = [
        (CrownPrince, White, 0, 35),
        (Pawn, White, 0, 34),
        (Pawn, White, 1, 35),
        (Pawn, White, 10, 20),
        (Shitennou, Black, 10, 3),
    ];

    fn mated_with(extra: &[(PieceType, Color, u8, u8)]) -> bool {
        jump_mate(&mut board(&[&BOXED, extra].concat()))
    }

    #[test]
    fn sees_quiet_and_supported_mates_and_their_refutations() {
        assert!(mated_with(&[]));
        // A spare royal, or a check on the only royal that the jump does not answer.
        assert!(!mated_with(&[(King, White, 35, 35)]));
        assert!(!mated_with(&[(Rook, White, 5, 20)]));
        // All three landing squares can be retaken.
        let guards = [
            (Rook, White, 10, 30),
            (Rook, White, 32, 10),
            (Rook, White, 21, 20),
        ];
        assert!(!mated_with(&guards));
        assert!(mated_with(&guards[..2]));
        // A free step off the diagonal.
        let mut open = board(&BOXED);
        open.remove_piece(at(1, 35));
        assert!(!jump_mate(&mut open));
        // Only the square next to the prince mates here, and only with support.
        let mut bare = vec![(CrownPrince, White, 0, 35), (Shitennou, Black, 1, 5)];
        assert!(!jump_mate(&mut board(&bare)));
        bare.push((GoldGeneral, Black, 2, 33));
        assert!(jump_mate(&mut board(&bare)));
    }

    #[test]
    fn agrees_with_trying_every_jump_on_random_boards() {
        let mut rng = StdRng::seed_from_u64(366);
        let (mut mates, mut found) = (0, 0);
        for trial in 0..1200 {
            let royal = at(rng.gen_range(0..36), rng.gen_range(28..36));
            let mut state = board(&[(
                [King, CrownPrince][rng.gen_range(0..2)],
                White,
                royal.file(),
                royal.rank(),
            )]);
            let mut drop = |kind, color, square: Option<Position>| {
                if let Some(square) = square.filter(|&p| state.get_board().is_empty(p)) {
                    state.place_piece(Piece::new(kind, color, square));
                }
            };
            for _ in 0..rng.gen_range(6..36) {
                let kind = [Pawn, Rook, Bishop, GoldGeneral, Lance][rng.gen_range(0..5)];
                let color = if rng.gen_bool(0.85) { White } else { Black };
                let square = royal.offset(rng.gen_range(-2..=2), rng.gen_range(-2..=2));
                drop(kind, color, square);
            }
            for _ in 0..rng.gen_range(1..3) {
                let square = at(rng.gen_range(0..36), rng.gen_range(0..36));
                drop(Shitennou, Black, Some(square));
            }
            if color_has_last_royal_in_check(&state, White) {
                continue; // Black can simply take the royal.
            }
            let before = state.hash();
            let hunters: Vec<Piece> = shitennou(&state, Black)
                .filter_map(|p| state.get_board().get_piece(p))
                .collect();
            let jumps = state.generate_legal_moves_for_pieces(&hunters);
            let truth = jumps.into_iter().any(|jump| {
                if !move_resolves_last_royal_check(&mut state, &jump, None) {
                    return false;
                }
                let undo = state.make_move_for_search(jump).unwrap();
                let mate = last_royal_evasions(&mut state).is_some_and(|e| e.is_empty());
                state.unmake_move_for_search(undo);
                mate
            });
            gate_memo_new_search();
            let answer = jump_mate(&mut state);
            assert_eq!(answer, jump_mate(&mut state), "memoized answer");
            assert_eq!(state.hash(), before);
            assert!(truth || !answer, "invented a mate on board {trial}");
            mates += usize::from(truth);
            found += usize::from(answer);
        }
        assert!(mates > 100 && found * 20 > mates * 19, "{found} of {mates}");
    }

    #[test]
    fn search_with_the_setting_never_walks_into_an_avoidable_jump_mate() {
        // A hanging Great General tempts the Rook, but Black threatens to mate.
        let mut state = board(&BOXED);
        state.place_piece(Piece::new(Rook, White, at(20, 30)));
        state.place_piece(Piece::new(GreatGeneral, Black, at(20, 10)));
        state.set_current_turn(White);
        let mut weights = EvalWeights::seed();
        let policy = r#"{"recipe":"ThreatLMR","shitennou_mates":true}"#;
        weights.policy_v1 = Some(serde_json::from_str(policy).unwrap());
        for depth in 1..=3 {
            let config = SearchConfig {
                depth,
                max_time_ms: None,
                ..Default::default()
            };
            let result = search(&state, &weights, &config);
            let mut after = state.clone();
            after.make_move(result.best_move.unwrap());
            assert!(!jump_mate(&mut after), "depth {depth}");
        }
    }

    #[test]
    fn a_pass_that_allows_the_mate_cannot_cut() {
        // Smothered, and no White move frees a square in time.
        let mut state = board(&[
            (CrownPrince, White, 0, 35),
            (Pawn, White, 0, 34),
            (Pawn, White, 0, 33),
            (Pawn, White, 1, 35),
            (Pawn, White, 1, 34),
            (Pawn, White, 1, 33),
            (Shitennou, Black, 10, 3),
        ]);
        state.set_current_turn(White);
        let weights = EvalWeights::seed();
        let config = SearchConfig {
            max_time_ms: None,
            ..Default::default()
        };
        let mut ctx = SearchContext::root(&config, 0, None);
        ctx.shitennou_mates = true;
        // The static score clears beta, so an ordinary pass would end the node.
        let beta = evaluate_with_ply(&state, &weights, 0) - 1000;
        let score = alphabeta(&mut state, &weights, 2, beta - 1, beta, false, &mut ctx);
        assert_eq!(score, -weights.mate_score);
    }

    #[test]
    fn hopeless_frontier_still_finds_a_quiet_check_that_mates_next() {
        let mut state = board(&[
            (CrownPrince, White, 0, 34),
            (Bishop, White, 0, 33),
            (Bishop, White, 0, 35),
            (Rook, White, 0, 32),
            (GoldGeneral, Black, 2, 33),
            (Shitennou, Black, 26, 14),
        ]);
        assert!(!jump_mate(&mut state));
        let weights = EvalWeights::seed();
        let config = SearchConfig {
            max_time_ms: None,
            ..Default::default()
        };
        let mut ctx = SearchContext::root(&config, 0, None);
        ctx.control = Some(Control::Nqf);
        ctx.shitennou_mates = true;
        // Far more than any quiet move could win by material.
        let alpha = 100_000;
        let score = alphabeta(&mut state, &weights, 2, alpha, alpha + 1, false, &mut ctx);
        assert_eq!(score, weights.mate_score);
    }
}
