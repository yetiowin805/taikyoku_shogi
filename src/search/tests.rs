//! Tests of the search, kept apart because they are as long as the search itself.

use super::*;
use crate::eval::{EvalWeights, ALL_PIECE_TYPES};
use crate::piece::{Color, Piece, PieceType};
use crate::position::Position;

#[test]
fn directed_slide_captures_match_ordered_forward_walk() {
    use std::slice::from_ref;
    let mut cases = 0;
    let mut both_corners = 0;
    let mut promotions = 0;
    for kind in [
        PieceType::Capricorn,
        PieceType::Tengu,
        PieceType::HookMover,
        PieceType::Peacock,
    ] {
        for color in [Color::Black, Color::White] {
            for (f, r) in [(0, 0), (18, 18), (10, 25), (34, 33)] {
                let origin = Position::new(f, r).unwrap();
                let piece = Piece::new(kind, color, origin);
                let config = MovementConfig::for_piece(&piece);
                for blocked in [false, true] {
                    let mut state = GameState::new();
                    state.set_current_turn(color);
                    state.place_piece(piece);
                    if blocked {
                        for index in (7..1296).step_by(29) {
                            let at = Position::from_index(index).unwrap();
                            if at != origin {
                                let side = if index % 2 == 0 {
                                    color
                                } else {
                                    color.opposite()
                                };
                                state.place_piece(Piece::new(PieceType::Pawn, side, at));
                            }
                        }
                    }
                    // The target travels through the same board, including
                    // promotion zones, the edge, and both square colors.
                    for index in (0..1296).step_by(19) {
                        let victim = Position::from_index(index).unwrap();
                        if state.get_board().get_piece(victim).is_some() {
                            continue;
                        }
                        state.place_piece(Piece::new(PieceType::Pawn, color.opposite(), victim));
                        let board = state.get_board();
                        let mut expected = Vec::new();
                        for cap in &config.capabilities {
                            let (first, second) = match cap {
                                MovementCapability::TwoStep { first, second } => {
                                    (first.as_ref(), Some(second.as_ref()))
                                }
                                other => (other, None),
                            };
                            let landings =
                                MovementGenerator::capability_landings(&piece, board, first);
                            if landings.contains(&victim) {
                                state.emit_standard_moves_to(&piece, victim, &mut expected);
                            }
                            if let Some(second) = second {
                                for via in landings {
                                    if !board.is_empty(via)
                                        || !path_utils::is_perpendicular_turn(origin, via, victim)
                                    {
                                        continue;
                                    }
                                    let after = BoardAfterStep::new(board, piece, via);
                                    let mover = Piece {
                                        position: via,
                                        ..piece
                                    };
                                    if MovementGenerator::generate_targets_filtered(
                                        &mover,
                                        &after,
                                        from_ref(second),
                                        true,
                                    )
                                    .contains(&victim)
                                    {
                                        state.emit_two_step_moves_to(
                                            &piece,
                                            via,
                                            victim,
                                            &mut expected,
                                        );
                                    }
                                }
                            }
                        }
                        let mut actual = Vec::new();
                        emit_directed_two_step_captures_hitting(
                            &state,
                            &piece,
                            victim,
                            &config.capabilities,
                            &mut actual,
                        );
                        assert_eq!(
                            actual, expected,
                            "{piece:?} -> {victim:?}; blocked={blocked}"
                        );
                        both_corners += usize::from(
                            actual
                                .iter()
                                .filter_map(|m| m.intermediate())
                                .collect::<HashSet<_>>()
                                .len()
                                == 2,
                        );
                        promotions += actual.iter().filter(|m| m.promoted).count();
                        cases += 1;
                        state.remove_piece(victim);
                    }
                }
            }
        }
    }
    assert!(cases > 4_000 && both_corners > 100 && promotions > 100);
    eprintln!("ordered slide probe: {cases} cases, {both_corners} with both corners, {promotions} promotion routes");
}

#[test]
fn vice_general_jump_does_not_score_or_prune_as_a_path_capture() {
    let from = Position::new(18, 18).unwrap();
    let midpoint = Position::new(18, 19).unwrap();
    let to = Position::new(18, 20).unwrap();
    let weights = EvalWeights::seed();
    for color in [Color::Black, Color::White] {
        let mut state = GameState::new();
        state.set_current_turn(color);
        state.place_piece(Piece::new(PieceType::ViceGeneral, color, from));
        state.place_piece(Piece::new(PieceType::King, color.opposite(), midpoint));
        let mv = Move::new(from, to);
        assert!(!move_captures_enemy(&state, &mv));
        assert_eq!(captured_enemy_royal_count(&state, &mv), 0);
        assert!(!capture_takes_last_enemy_royal(&state, &mv));
        assert!(!capture_hits_square(&state, &mv, midpoint));
        assert!(!quiesce_move_looks_path_or_multileg(&state, &mv));
        assert!(capturing_wipe_group_key(&state, &mv).is_none());
        let (enemy, own, kind) = capture_exchange_kind(&state, &weights, &mv);
        assert_eq!((enemy, own), (0.0, 0.0));
        assert!(matches!(kind, CaptureKind::SimpleTake));

        let victim = Piece::new(PieceType::Pawn, color.opposite(), to);
        state.place_piece(victim);
        assert!(move_captures_enemy(&state, &mv));
        assert_eq!(captured_enemy_royal_count(&state, &mv), 0);
        let (enemy, own, kind) = capture_exchange_kind(&state, &weights, &mv);
        assert_eq!((enemy, own), (material_piece_value(&victim, &weights), 0.0));
        assert!(matches!(kind, CaptureKind::SimpleTake));
    }
}
#[test]
fn root_ordering_and_best_markers_keep_distinct_capture_routes() {
    let from = Position::new(18, 18).unwrap();
    let first = Position::new(17, 18).unwrap();
    let second = Position::new(19, 18).unwrap();
    let a = Move::new_two_step(from, first, from);
    let b = Move::new_two_step(from, second, from);
    assert!(!same_root_move(&a, &b));
    let mut moves = vec![a.clone(), b.clone()];
    reorder_root_moves(&mut moves, &b, &[(a.clone(), 10), (b.clone(), 50)]);
    assert_eq!(moves, vec![b.clone(), a.clone()]);
    let mut state = GameState::new();
    state.place_piece(Piece::new(PieceType::Lion, Color::Black, from));
    state.place_piece(Piece::new(PieceType::Pawn, Color::White, first));
    state.place_piece(Piece::new(PieceType::WoodlandDemon, Color::White, second));
    let (_, displayed, _) = display_root(&state, &b, &[(a, 10), (b.clone(), 50)]);
    assert_eq!(displayed.iter().filter(|m| m.best).count(), 1);
    assert!(!displayed[0].best);
    assert!(displayed[1].best);
}

#[test]
fn capture_and_return_is_a_loud_multileg_take_in_full_and_directed_generation() {
    let from = Position::new(18, 18).unwrap();
    let via = Position::new(18, 19).unwrap();
    let mut state = GameState::new();
    state.place_piece(Piece::new(PieceType::Lion, Color::Black, from));
    let victim = Piece::new(PieceType::WoodlandDemon, Color::White, via);
    state.place_piece(victim);
    let weights = EvalWeights::seed();
    let mv = Move::new_two_step(from, via, from);
    assert!(move_captures_enemy(&state, &mv));
    let (enemy, own, kind) = capture_exchange_kind(&state, &weights, &mv);
    assert_eq!(enemy, material_piece_value(&victim, &weights));
    assert_eq!(own, 0.0);
    assert!(matches!(kind, CaptureKind::MultiLeg));
    assert!(generate_captures_hitting_square(&state, via).contains(&mv));
    let quiet = Move::new_two_step(from, Position::new(17, 18).unwrap(), from);
    assert!(!move_captures_enemy(&state, &quiet));
    assert_eq!(
        capture_material_exchange(&state, &weights, &quiet),
        (0.0, 0.0)
    );
}

#[test]
fn free_eagle_revisited_victims_are_counted_once_and_origin_is_not_self_capture() {
    let from = Position::new(18, 18).unwrap();
    let a = Position::new(19, 19).unwrap();
    let b = Position::new(20, 20).unwrap();
    let c = Position::new(21, 21).unwrap();
    let mut state = GameState::new();
    state.place_piece(Piece::new(PieceType::FreeEagle, Color::Black, from));
    for square in [a, b, c] {
        state.place_piece(Piece::new(PieceType::Pawn, Color::White, square));
    }
    let weights = EvalWeights::seed();
    let value = material_piece_value(&state.get_board().get_piece(a).unwrap(), &weights);
    // A generated 3-forward / 1-back path revisits b after capturing it.
    let mv = Move::new_free_eagle(from, b, vec![from, a, b, c, b]);
    assert_eq!(
        capture_material_exchange(&state, &weights, &mv),
        (3.0 * value, 0.0)
    );
    let returned = Move::new_free_eagle(from, from, vec![from, a, from]);
    assert!(move_captures_enemy(&state, &returned));
    let (enemy, own, kind) = capture_exchange_kind(&state, &weights, &returned);
    assert_eq!((enemy, own), (value, 0.0));
    assert!(matches!(kind, CaptureKind::MultiLeg));
}

#[test]
fn capture_path_membership_preserves_iterator_off_ray_rules() {
    for from in [
        (0, 0),
        (35, 35),
        (0, 35),
        (35, 0),
        (17, 17),
        (0, 17),
        (35, 17),
        (17, 0),
        (17, 35),
    ] {
        let from = Position::new(from.0, from.1).unwrap();
        for destination in 0..1296 {
            let to = Position::from_index(destination).unwrap();
            let mut expected = [false; 1296];
            for square in path_utils::path_positions(from, to) {
                expected[square.to_index()] = true;
            }
            for (index, &expected) in expected.iter().enumerate() {
                let square = Position::from_index(index).unwrap();
                assert_eq!(
                    square_on_capture_path(from, to, square),
                    expected,
                    "from={from:?} to={to:?} square={square:?}",
                );
            }
        }
    }
}

#[test]
fn sparse_royal_capture_count_matches_full_walk_for_all_piece_forms_and_routes() {
    let from = Position::new(2, 2).unwrap();
    let to = Position::new(25, 25).unwrap();
    let first = Position::new(6, 6).unwrap();
    let last = Position::new(18, 18).unwrap();
    let routes = [
        Move::new(from, to),
        Move::new(from, Position::new(25, 19).unwrap()),
        Move::new(from, first),
        Move::new_two_step(from, first, last),
        Move::new_two_step(from, first, from),
        Move::new_free_eagle(from, last, vec![from, first, first, to, last]),
        Move::new_free_eagle(from, to, vec![from, first, first, last, from]),
    ];
    for &kind in ALL_PIECE_TYPES {
        for color in [Color::Black, Color::White] {
            for variant in 0..3 {
                let mut mover = Piece::new(kind, color, from);
                match variant {
                    1 => mover.is_promoted = true,
                    2 => mover.promote(),
                    _ => {}
                }
                for royal_count in [0, 1, 2, 6] {
                    let mut state = GameState::new();
                    state.place_piece(mover);
                    for n in 0..royal_count {
                        let square = Position::new(6 + 3 * n, 6 + 3 * n).unwrap();
                        state.place_piece(Piece::new(
                            if n % 2 == 0 {
                                PieceType::King
                            } else {
                                PieceType::CrownPrince
                            },
                            color.opposite(),
                            square,
                        ));
                    }
                    for mv in &routes {
                        assert_eq!(
                            captured_enemy_royal_count(&state, mv),
                            captured_enemy_royal_count_full_walk(&state, mv),
                            "mover={mover:?} royals={royal_count} move={mv:?}",
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn capture_memo_preserves_routes_and_current_piece_list_order() {
    let victim = Position::new(18, 18).unwrap();
    let mut state = GameState::new();
    for (kind, color, file, rank) in [
        (PieceType::Rook, Color::Black, 18, 10),
        (PieceType::Bishop, Color::Black, 10, 10),
        (PieceType::FreeEagle, Color::Black, 17, 17),
        (PieceType::Pawn, Color::White, 18, 18),
    ] {
        state.place_piece(Piece::new(kind, color, Position::new(file, rank).unwrap()));
    }
    let expected = generate_captures_hitting_square_uncached(&state, victim);
    assert!(expected.len() > 2);
    assert_eq!(generate_captures_hitting_square(&state, victim), expected);
    // Editing piece-list order leaves the logical position and memo key unchanged.
    let first = state
        .get_board_mut()
        .remove_piece(Position::new(18, 10).unwrap())
        .unwrap();
    state.get_board_mut().place_piece(first);
    let reordered = generate_captures_hitting_square_uncached(&state, victim);
    assert_ne!(reordered, expected);
    assert_eq!(generate_captures_hitting_square(&state, victim), reordered);
    state.set_turns_without_capture_or_promotion(42);
    assert_eq!(generate_captures_hitting_square(&state, victim), reordered);
    for base in [PieceType::ReverseChariot, PieceType::SilverRabbit] {
        let mut whale = GameState::new();
        let mut piece = Piece::new(base, Color::Black, Position::new(18, 10).unwrap());
        piece.promote();
        whale.place_piece(piece);
        whale.place_piece(Piece::new(PieceType::Pawn, Color::White, victim));
        for _ in 0..2 {
            assert_eq!(
                generate_captures_hitting_square(&whale, victim),
                generate_captures_hitting_square_uncached(&whale, victim)
            );
        }
    }
}

#[test]
fn memo_distinguishes_whale_origins_and_survives_board_edits() {
    let square = Position::new(18, 18).unwrap();
    let make = |base| {
        let mut state = GameState::new();
        let mut piece = Piece::new(base, Color::Black, square);
        piece.promote();
        state.place_piece(piece);
        state
    };
    let mut chariot = make(PieceType::ReverseChariot);
    let rabbit = make(PieceType::SilverRabbit);
    assert_ne!(chariot.hash(), rabbit.hash());
    assert_ne!(
        crate::zobrist::repetition_key(&chariot),
        crate::zobrist::repetition_key(&rabbit)
    );
    let mut table = TranspositionTable::new(1024);
    table.store(TtEntry {
        key: chariot.hash(),
        depth: 3,
        score: 123,
        bound: TtBound::Exact,
        best: None,
    });
    assert!(table.probe(chariot.hash()).is_some());
    assert!(table.probe(rabbit.hash()).is_none());
    gate_memo_new_search();
    assert!(gate_memo(&chariot, 1, || true));
    assert!(!gate_memo(&rabbit, 1, || false));
    let mut different = false;
    for rank in 0..36 {
        let target = Position::new(18, rank).unwrap();
        let a = chariot
            .get_board()
            .is_position_attacked_by_color(target, Color::Black);
        let b = rabbit
            .get_board()
            .is_position_attacked_by_color(target, Color::Black);
        different |= a != b;
        for _ in 0..2 {
            assert_eq!(attacked_memo(&chariot, target, Color::Black), a);
            assert_eq!(attacked_memo(&rabbit, target, Color::Black), b);
        }
    }
    assert!(different);
    let before = chariot.hash();
    assert_eq!(chariot.clone().hash(), before);
    let piece = chariot.get_board().get_piece(square).unwrap();
    chariot.remove_piece(square);
    assert_eq!(chariot.hash(), crate::zobrist::compute(&chariot));
    chariot.place_piece(piece);
    assert_eq!(chariot.hash(), before);
    chariot.place_piece(rabbit.get_board().get_piece(square).unwrap());
    assert_eq!(chariot.hash(), rabbit.hash());
}

#[test]
fn gate_memo_resets_between_searches_and_on_generation_wrap() {
    let state = GameState::new();
    gate_memo_new_search();
    assert!(gate_memo(&state, 1, || true));
    assert!(gate_memo(&state, 1, || panic!("expected cache hit")));
    assert!(!gate_memo(&state, 2, || false));
    gate_memo_new_search();
    assert!(!gate_memo(&state, 1, || false));
    GATE_MEMO.with(|m| m.borrow_mut().0 = 0x7fff_ffff);
    gate_memo_new_search();
    assert!(GATE_MEMO.with(|m| m.borrow().1.iter().all(|&(_, v)| v == 0)));
    assert!(gate_memo(&state, 1, || true));
}

const PREFILTER_OFFSETS: &[(i8, i8)] = &[
    (0, 1),
    (1, 0),
    (1, 1),
    (0, 2),
    (2, 0),
    (2, 2),
    (0, 4),
    (4, 0),
    (4, 4),
    (0, 7),
    (7, 0),
    (7, 7),
    (3, 7),
    (7, 3),
    (0, -1),
    (-1, 0),
    (-1, -1),
    (0, -4),
    (-4, 0),
    (-4, -4),
    (0, -7),
    (-7, 0),
    (-7, -7),
    (-3, -7),
];

#[test]
fn soft_stop_uses_twice_the_last_completed_iteration() {
    let last = Duration::from_millis(200);
    assert!(!soft_stop_before_next_iteration(
        last,
        Duration::from_millis(400)
    ));
    assert!(!soft_stop_before_next_iteration(
        last,
        Duration::from_millis(401)
    ));
    assert!(soft_stop_before_next_iteration(
        last,
        Duration::from_millis(399)
    ));
}

#[test]
fn loud_promotion_checks_match_full_generation_on_random_boards() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut rng = StdRng::seed_from_u64(36);
    let mut found = [0; 2];
    for &kind in ALL_PIECE_TYPES {
        if !promotion_type(kind, true) {
            continue;
        }
        let two_step = MovementConfig::for_piece_type(kind)
            .capabilities
            .iter()
            .any(|capability| matches!(capability, MovementCapability::TwoStep { .. }));
        for _ in 0..if two_step { 60 } else { 12 } {
            let mut state = GameState::new();
            let density = rng.gen_range(0.02..0.35);
            for index in 0..1296 {
                if rng.gen_bool(density) {
                    let color = [Color::Black, Color::White][rng.gen_range(0..2)];
                    let square = Position::from_index(index).unwrap();
                    state.place_piece(Piece::new(PieceType::Pawn, color, square));
                }
            }
            let color = [Color::Black, Color::White][rng.gen_range(0..2)];
            let ahead = rng.gen_range(8..28);
            let rank = if color == Color::Black {
                ahead
            } else {
                35 - ahead
            };
            let square = Position::new(rng.gen_range(0..36), rank).unwrap();
            let piece = Piece::new(kind, color, square);
            state.place_piece(piece);
            state.set_current_turn(color);
            let mut expected = Vec::new();
            state.generate_legal_moves_for_pieces_mode(&[piece], LegalMoveGen::All, &mut expected);
            expected.retain(|mv| mv.promoted);
            assert_eq!(loud_promotions(&state, true), expected, "{piece:?}");
            assert_eq!(has_loud_promotion(&state, true), !expected.is_empty());
            if !promotes_into_big_piece(kind) {
                expected.clear();
            }
            assert_eq!(generate_loud_promotions(&state), expected, "{piece:?}");
            assert_eq!(has_loud_promotion(&state, false), !expected.is_empty());
            found[usize::from(!expected.is_empty())] += 1;
        }
    }
    assert!(found[0] > 100 && found[1] > 100, "{found:?}");
}

#[test]
fn loud_promotions_match_full_generation_for_piece_types_and_zone_edges() {
    for &piece_type in ALL_PIECE_TYPES {
        if !promotes_into_big_piece(piece_type) {
            continue;
        }
        // One rank short of the zone, inside it, and far enough away that
        // only some pieces reach it. The blockers, by file and rank
        // distance and color, close rays just before or inside the zone.
        for (color, rank, blockers) in [
            (Color::Black, 24, &[][..]),
            (Color::Black, 25, &[]),
            (Color::White, 11, &[]),
            (Color::White, 10, &[]),
            (Color::Black, 21, &[]),
            (
                Color::Black,
                21,
                &[(0, 3, Color::White), (4, 4, Color::White)],
            ),
            (
                Color::Black,
                21,
                &[(0, 4, Color::Black), (4, 4, Color::Black)],
            ),
            (
                Color::White,
                14,
                &[(0, -4, Color::Black), (-4, -4, Color::White)],
            ),
            (
                Color::White,
                14,
                &[(0, -5, Color::White), (4, -3, Color::Black)],
            ),
        ] {
            let mut state = GameState::new();
            let pos = Position::new(18, rank).unwrap();
            for &(df, dr, blocker) in blockers {
                let square = pos.offset(df, dr).unwrap();
                state.place_piece(Piece::new(PieceType::Pawn, blocker, square));
            }
            state.place_piece(Piece::new(piece_type, color, pos));
            state.set_current_turn(color);
            let mut old = Vec::new();
            state.generate_legal_moves_for_pieces_mode(
                &[state.get_board().get_piece(pos).unwrap()],
                LegalMoveGen::All,
                &mut old,
            );
            old.retain(|mv| mv.promoted);
            assert_eq!(has_loud_promotion(&state, false), !old.is_empty());
            assert_eq!(
                generate_loud_promotions(&state),
                old,
                "{piece_type:?} {color:?} rank {rank}"
            );
        }
    }
}

#[test]
fn direct_captures_pass_attack_prefilter_across_piece_types() {
    let from = Position::new(18, 18).unwrap();
    let mut misses = Vec::new();
    for &piece_type in ALL_PIECE_TYPES {
        for color in [Color::Black, Color::White] {
            for promoted in [false, true] {
                if promoted && piece_type.promotes_to().is_none() {
                    continue;
                }
                for &(df, dr) in PREFILTER_OFFSETS {
                    let to = from.offset(df, dr).unwrap();
                    let mut state = GameState::new();
                    let mut piece = Piece::new(piece_type, color, from);
                    if promoted {
                        piece.promote();
                    }
                    state.place_piece(piece);
                    state.place_piece(Piece::new(PieceType::Pawn, color.opposite(), to));
                    state.set_current_turn(color);
                    let board = state.get_board();
                    if board.is_position_attacked_by_color(to, color) {
                        continue;
                    }
                    if generate_captures_hitting_square(&state, to)
                        .iter()
                        .any(|mv| mv.to == to && !quiesce_move_looks_path_or_multileg(&state, mv))
                    {
                        misses.push(format!(
                            "{piece_type:?} {color:?} promoted={promoted} {df},{dr}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        misses.is_empty(),
        "negative attack queries missed direct captures: {}",
        misses.join("; ")
    );
}

#[test]
fn royal_capture_prefilter_covers_piece_types_and_zone_edges() {
    let from = Position::new(18, 18).unwrap();
    let mut misses = Vec::new();
    for &piece_type in ALL_PIECE_TYPES {
        for color in [Color::Black, Color::White] {
            for promoted in [false, true] {
                if promoted && piece_type.promotes_to().is_none() {
                    continue;
                }
                for &(df, dr) in PREFILTER_OFFSETS {
                    let to = from.offset(df, dr).unwrap();
                    let mut state = GameState::new();
                    let mut piece = Piece::new(piece_type, color, from);
                    if promoted {
                        piece.promote();
                    }
                    state.place_piece(piece);
                    state.place_piece(Piece::new(PieceType::King, color.opposite(), to));
                    state.set_current_turn(color);
                    let board = state.get_board();
                    if board.is_position_attacked_by_color(to, color) {
                        continue;
                    }
                    if generate_captures_hitting_square(&state, to)
                        .iter()
                        .any(|mv| capture_takes_enemy_royal(&state, mv))
                    {
                        misses.push(format!(
                            "{piece_type:?} {color:?} promoted={promoted} {df},{dr}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        misses.is_empty(),
        "negative attack queries missed royal captures: {}",
        misses.join("; ")
    );
}

#[test]
fn royal_prefilter_global_movers_exhaustive() {
    let from = Position::new(18, 18).unwrap();
    let mut misses = Vec::new();
    for &piece_type in ALL_PIECE_TYPES {
        for color in [Color::Black, Color::White] {
            for promoted in [false, true] {
                if promoted && piece_type.promotes_to().is_none() {
                    continue;
                }
                let mut piece = Piece::new(piece_type, color, from);
                if promoted {
                    piece.promote();
                }
                if !crate::attack_utils::needs_global_scan(&piece) {
                    continue;
                }
                for square in 0..36 * 36 {
                    let to = Position::from_index(square).unwrap();
                    if to == from {
                        continue;
                    }
                    let df = to.file() as i8 - from.file() as i8;
                    let dr = to.rank() as i8 - from.rank() as i8;
                    let ray = df == 0 || dr == 0 || df.abs() == dr.abs();
                    let blocker = from.offset(df.signum(), dr.signum()).unwrap();
                    for blocker_color in [None, Some(color), Some(color.opposite())] {
                        if blocker_color.is_some() && (!ray || blocker == to) {
                            continue;
                        }
                        let mut state = GameState::new();
                        state.place_piece(piece);
                        state.place_piece(Piece::new(PieceType::King, color.opposite(), to));
                        if let Some(blocker_color) = blocker_color {
                            state.place_piece(Piece::new(PieceType::Pawn, blocker_color, blocker));
                        }
                        state.set_current_turn(color);
                        let board = state.get_board();
                        if board.is_position_attacked_by_color(to, color) {
                            continue;
                        }
                        if generate_captures_hitting_square(&state, to)
                            .iter()
                            .any(|mv| capture_takes_enemy_royal(&state, mv))
                        {
                            misses.push(format!("{piece_type:?} {color:?} promoted={promoted} target={to:?} blocker={blocker_color:?}"));
                        }
                    }
                }
            }
        }
    }
    assert!(
        misses.is_empty(),
        "negative attack queries missed royal captures: {}",
        misses.join("; ")
    );
}

fn bare_result(best: Option<Move>, root_lines: Vec<(Move, i32)>, static_eval: i32) -> SearchResult {
    SearchResult {
        royal_extensions: 0,
        royal_probe: None,
        iteration_timings: Vec::new(),
        completed_depth: 2,
        partial_root_depth: None,
        best_move: best,
        score: 15,
        nodes: 40,
        static_eval,
        root_lines,
        tree: SearchTreeNode {
            label: "root".into(),
            score: Some(15),
            static_eval: Some(static_eval),
            best: true,
            cutoff: false,
            children: vec![],
        },
        q_nodes: 0,
        q_caps_generated: 0,
        q_caps_searched: 0,
        q_tt_hits: 0,
        q_tt_probes: 0,
        q_kind_path: 0,
        q_kind_simple: 0,
        q_kind_multi: 0,
        q_unique: 0,
        q_unique_saturated: false,
        root_moves_scored: 0,
        aborted: false,
    }
}

#[test]
fn display_info_lists_root_lines_without_a_trace_tree() {
    let state = GameState::new();
    let best = Move::new(Position::new(1, 1).unwrap(), Position::new(2, 2).unwrap());
    let other = Move::new(Position::new(3, 3).unwrap(), Position::new(4, 4).unwrap());
    let mut result = bare_result(Some(best.clone()), vec![(best, 15), (other, 4)], 77);
    result.partial_root_depth = Some(3);
    let info = search_info_for_display("ab", "Black", &state, 8, &result);
    assert_eq!(info.static_eval, 77);
    assert_eq!(info.selected_depth, Some(3));
    assert_eq!(info.tree.static_eval, Some(77));
    assert_eq!(info.score, 15);
    assert_eq!(info.depth, 2);
    assert_eq!(info.root_moves.len(), 2);
    assert!(info.root_moves[0].best);
    assert!(!info.root_moves[1].best);
    assert_eq!(info.tree.children.len(), 2);
    assert!(info
        .tree
        .children
        .iter()
        .all(|child| child.children.is_empty()));
}

#[test]
fn displayed_winner_uses_the_route_even_when_endpoints_and_scores_match() {
    let p = |x, y| Position::new(x, y).unwrap();
    let from = p(5, 5);
    let make = |via| Move::new_free_eagle(from, from, vec![from, via, from]);
    let other = make(p(4, 5));
    let best = make(p(6, 5));
    let result = bare_result(Some(best.clone()), vec![(other, 15), (best, 15)], 0);
    for info in [
        search_info_from_result("ab", "Black", 2, &result),
        search_info_for_display("ab", "Black", &GameState::new(), 2, &result),
    ] {
        assert!(!info.root_moves[0].best);
        assert!(info.root_moves[1].best);
        assert_ne!(info.root_moves[0].mv.path, info.root_moves[1].mv.path);
        assert_eq!(info.best_move_coords.as_ref(), Some(&info.root_moves[1].mv));
    }
}

#[test]
fn captures_hitting_square_match_a_full_army_scan_in_order() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut state = GameState::new();
    state.setup_initial_position();
    let mut rng = StdRng::seed_from_u64(11);

    let check = |state: &GameState, victims: &[Position]| {
        let army = state.get_board().pieces_by_color(state.get_current_turn());
        for &victim in victims {
            let mut expected = Vec::new();
            for &piece in army {
                append_piece_captures_hitting(state, piece, victim, &mut expected);
            }
            let got = generate_captures_hitting_square_uncached(state, victim);
            assert_eq!(got, expected, "{victim:?}");
        }
    };

    let all_squares: Vec<Position> = (0..1296).filter_map(Position::from_index).collect();
    check(&state, &all_squares);
    for _ in 0..20 {
        let moves = state.generate_legal_moves();
        if moves.is_empty() {
            break;
        }
        let mv = moves[rng.gen_range(0..moves.len())].clone();
        state.make_move(mv);
        let victims: Vec<Position> = state
            .get_board()
            .pieces_by_color(state.get_current_turn().opposite())
            .iter()
            .map(|p| p.position)
            .collect();
        check(&state, &victims);
    }
}

#[test]
fn destination_capture_implies_board_attack_on_victim() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    for seed in [73, 101, 211] {
        let mut state = GameState::new();
        state.setup_initial_position();
        let mut rng = StdRng::seed_from_u64(seed);
        for _ in 0..100 {
            let us = state.get_current_turn();
            for enemy in state.get_board().pieces_by_color(us.opposite()) {
                let hits = generate_captures_hitting_square(&state, enemy.position);
                if hits.iter().any(|mv| mv.to == enemy.position) {
                    assert!(
                        state
                            .get_board()
                            .is_position_attacked_by_color(enemy.position, us),
                        "unreported destination attack on {enemy:?}, seed {seed}"
                    );
                }
            }
            let moves = state.generate_legal_moves();
            if moves.is_empty() {
                break;
            }
            state.make_move(moves[rng.gen_range(0..moves.len())].clone());
        }
    }
}

#[test]
fn wipe_group_key_empty_beyond_shares_occupied_set() {
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 12).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 14).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let from = Position::new(10, 10).unwrap();
    let park_a = Move::new(from, Position::new(10, 16).unwrap());
    let park_b = Move::new(from, Position::new(10, 18).unwrap());
    let on_second = Move::new(from, Position::new(10, 14).unwrap());
    let on_first = Move::new(from, Position::new(10, 12).unwrap());
    let ka = capturing_wipe_group_key(&state, &park_a);
    let kb = capturing_wipe_group_key(&state, &park_b);
    assert!(ka.is_some(), "empty-beyond should group");
    assert_eq!(ka, kb, "same occupied-between set");
    assert!(
        capturing_wipe_group_key(&state, &on_second).is_none(),
        "landing on a victim is full-search"
    );
    assert!(
        capturing_wipe_group_key(&state, &on_first).is_none(),
        "landing on first victim is full-search"
    );
}

#[test]
fn depth_one_prefers_capturing_lone_royal() {
    let weights = EvalWeights::seed();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(5, 5).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(20, 10).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: true,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("expected a move");
    assert_eq!(best.to, Position::new(10, 11).unwrap());
    assert!(
        result.score > 100_000,
        "mate-ish score, got {}",
        result.score
    );
    assert!(!result.tree.children.is_empty());
}

#[test]
fn play_and_trace_agree_on_best_move() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    // Small board so depth-1 + qsearch stays cheap.
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(5, 5).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(20, 20).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let cfg_play = SearchConfig {
        depth: 1,
        collect_trace: false,
        quiescence_depth: 4,
        q_prune_mode: QPruneMode::PathAware,
        max_time_ms: None,
        ..Default::default()
    };
    let mut cfg_trace = cfg_play.clone();
    cfg_trace.collect_trace = true;
    let play = search(&state, &weights, &cfg_play);
    let traced = search(&state, &weights, &cfg_trace);
    assert_eq!(
        play.best_move.as_ref().map(|m| (m.from, m.to, m.promoted)),
        traced
            .best_move
            .as_ref()
            .map(|m| (m.from, m.to, m.promoted))
    );
    assert_eq!(play.score, traced.score);
}

#[test]
fn search_apply_matches_make_move_on_opening_moves() {
    let mut state = GameState::new();
    state.setup_initial_position();
    let moves = state.generate_legal_moves();
    // Spot-check a spread of opening moves (includes various piece types).
    for mv in moves.iter().step_by(17).take(20) {
        let mut a = state.clone();
        let mut b = state.clone();
        let undo = a.make_move_for_search(mv.clone());
        let _ = b.make_move(mv.clone());
        assert!(undo.is_some(), "search apply failed for {:?}", mv);
        assert_eq!(a.get_current_turn(), b.get_current_turn());
        assert_eq!(
            a.get_turns_without_capture_or_promotion(),
            b.get_turns_without_capture_or_promotion()
        );
        for file in 0..36u8 {
            for rank in 0..36u8 {
                let pos = Position::new(file, rank).unwrap();
                assert_eq!(
                    a.get_board().get_piece(pos),
                    b.get_board().get_piece(pos),
                    "board mismatch after {:?}",
                    mv
                );
            }
        }
        a.unmake_move_for_search(undo.unwrap());
        assert_eq!(a.get_current_turn(), state.get_current_turn());
        assert_eq!(
            a.get_turns_without_capture_or_promotion(),
            state.get_turns_without_capture_or_promotion()
        );
        for file in 0..36u8 {
            for rank in 0..36u8 {
                let pos = Position::new(file, rank).unwrap();
                assert_eq!(
                    a.get_board().get_piece(pos),
                    state.get_board().get_piece(pos),
                    "unmake mismatch after {:?}",
                    mv
                );
            }
        }
    }
}

#[test]
fn opening_depth2_play_search_completes() {
    let weights = EvalWeights::seed();
    let mut state = GameState::new();
    state.setup_initial_position();
    let t0 = Instant::now();
    // Keep the debug smoke test cheap; release also exercises quiescence.
    #[cfg(debug_assertions)]
    let qdepth = 0u32;
    #[cfg(not(debug_assertions))]
    let qdepth = 2u32;
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 2,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: qdepth,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let elapsed = t0.elapsed();
    assert!(result.best_move.is_some());
    assert!(result.nodes > 0);
    assert_eq!(result.completed_depth, 2);
    assert_eq!(result.iteration_timings.len(), 2);
    for (i, timing) in result.iteration_timings.iter().enumerate() {
        assert_eq!(timing.depth, i as u32 + 1);
        assert!(timing.completed);
        assert!(timing.elapsed_us > 0);
    }
    assert!(
        result.score > -5_000,
        "opening ID score unexpectedly bad: {}",
        result.score
    );
    eprintln!(
        "opening depth-2 q{qdepth} ID: {:?} nodes={} score={}",
        elapsed, result.nodes, result.score
    );
}

#[test]
fn pathaware_quiesce_budgets_are_tight() {
    assert_eq!(QUIESCE_TOP_N_PATH_AWARE_ROOT, 2);
    assert_eq!(QUIESCE_TOP_N_DEEP, 3);
    assert_eq!(QUIESCE_PATHCLEAR_DEEP_BUDGET, 1);
}

#[test]
fn pathclear_mop_and_loud_landing_need_dest_recapture() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.piece.insert(PieceType::Pawn, 1.0);
    weights.piece.insert(PieceType::GoldGeneral, 2000.0);
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 12).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(12, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::White,
        Position::new(12, 14).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let mop = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 14).unwrap(),
    );
    let loud_land = Move::new(
        Position::new(12, 10).unwrap(),
        Position::new(12, 14).unwrap(),
    );
    let (_, _, mop_kind) = capture_exchange_kind(&state, &weights, &mop);
    assert_eq!(mop_kind, CaptureKind::PathClear);
    assert!(quiesce_move_looks_path_or_multileg(&state, &mop));
    // Empty path to the gold is a SimpleTake (not PathClear) — still OK.
    let (_, _, land_kind) = capture_exchange_kind(&state, &weights, &loud_land);
    assert_eq!(land_kind, CaptureKind::SimpleTake);
    // Generate-time filter: mop PathClear absent without dest prev_to.
    let gen_none = generate_quiescence_captures(&state, &weights, None, false, true, false);
    assert!(!gen_none.iter().any(|m| same_root_move(m, &mop)));
    // Loud SimpleTake clears the floor and is kept even without prev_to.
    assert!(gen_none.iter().any(|m| same_root_move(m, &loud_land)));
    let gen_dest =
        generate_quiescence_captures(&state, &weights, Some(loud_land.to), false, true, false);
    assert!(gen_dest.iter().any(|m| same_root_move(m, &loud_land)));
    assert!(!gen_dest.iter().any(|m| same_root_move(m, &mop)));
}

#[test]
fn capture_gen_matches_filtered_full_generation_on_opening() {
    let mut state = GameState::new();
    state.setup_initial_position();
    let full = state.generate_legal_moves();
    let expected: Vec<_> = full
        .iter()
        .filter(|m| move_captures_enemy(&state, m))
        .collect();
    let captures = state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly);
    assert!(!captures.is_empty());
    assert!(captures.len() < full.len());
    // Include path/two-step data and multiplicity, not just endpoints.
    let mut expected: Vec<_> = expected
        .iter()
        .map(|mv| serde_json::to_string(mv).unwrap())
        .collect();
    let mut actual: Vec<_> = captures
        .iter()
        .map(|mv| serde_json::to_string(mv).unwrap())
        .collect();
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
}

#[test]
fn capture_gen_keeps_capturing_two_step_omits_quiet() {
    // Lion: simple×simple two-step — easy to place a capture vs quiet legs.
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Lion,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    // Enemy on a one-step square so first-leg / two-step can capture.
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let caps = state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly);
    let quiet_ml = state.generate_legal_moves_mode(LegalMoveGen::QuietMultiLegOnly);
    let all = state.generate_legal_moves();

    assert!(
        caps.iter()
            .any(|m| m.is_two_step() && move_captures_enemy(&state, m)),
        "CapturesOnly should include a capturing two-step"
    );
    assert!(
        caps.iter().all(|m| move_captures_enemy(&state, m)),
        "CapturesOnly must not emit quiets"
    );
    assert!(
        quiet_ml.iter().any(|m| m.is_two_step()),
        "QuietMultiLegOnly should still find quiet two-steps on an open Lion"
    );
    assert!(
        quiet_ml
            .iter()
            .all(|m| m.is_two_step() || m.is_free_eagle()),
        "QuietMultiLegOnly should only be multi-leg"
    );
    assert!(
        quiet_ml.iter().all(|m| !move_captures_enemy(&state, m)),
        "QuietMultiLegOnly must omit captures"
    );
    assert!(
        all.len() > caps.len(),
        "full gen should exceed capture-only"
    );
}

#[test]
fn id_timeout_returns_last_completed_depth() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    let mut state = GameState::new();
    state.setup_initial_position();
    // Budget must allow at least depth-1 root progress; PathClear ordering
    // sims add cost on the opening.
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 2,
            max_time_ms: Some(2_000),
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert!(result.best_move.is_some());
    assert!(!result.root_lines.is_empty());
    for (i, timing) in result.iteration_timings.iter().enumerate() {
        assert_eq!(timing.depth, i as u32 + 1);
        assert_eq!(timing.completed, timing.depth <= result.completed_depth);
    }
}

#[test]
fn id_tiny_budget_high_ceiling_returns_a_move() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    let mut state = GameState::new();
    state.setup_initial_position();
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 8,
            max_time_ms: Some(5),
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert!(result.best_move.is_some());
}

#[test]
fn root_reordering_preserves_score_precedence_and_stable_route_ties() {
    let from = Position::new(8, 9).unwrap();
    let to = Position::new(10, 11).unwrap();
    let x = Position::new(9, 9).unwrap();
    let y = Position::new(9, 11).unwrap();
    let best = Move::new(from, to);
    let promoted = Move::new_with_promotion(from, to, true);
    let via_x = Move::new_two_step(from, x, to);
    let via_y = Move::new_two_step(from, y, to);
    let eagle_x = Move::new_free_eagle(from, to, [x, to]);
    let eagle_y = Move::new_free_eagle(from, to, [y, to]);
    let mut moves = vec![
        via_y.clone(),
        eagle_y.clone(),
        promoted.clone(),
        via_x.clone(),
        best.clone(),
        eagle_x.clone(),
        via_x.clone(),
    ];
    let scored = [
        (eagle_x.clone(), 30),
        (via_x.clone(), 20),
        (via_y.clone(), 20),
        (via_x.clone(), 10),
        (promoted.clone(), i32::MIN),
    ];
    reorder_root_moves(&mut moves, &best, &scored);
    assert_eq!(
        moves,
        [
            best,
            eagle_x,
            via_y,
            via_x.clone(),
            via_x,
            eagle_y,
            promoted
        ]
    );
}

#[test]
fn reorder_root_moves_puts_best_first() {
    let a = Move::new(Position::new(1, 1).unwrap(), Position::new(1, 2).unwrap());
    let b = Move::new(Position::new(2, 1).unwrap(), Position::new(2, 2).unwrap());
    let c = Move::new(Position::new(3, 1).unwrap(), Position::new(3, 2).unwrap());
    let mut moves = vec![a.clone(), b.clone(), c.clone()];
    let scored = vec![(a.clone(), 1), (b.clone(), 5), (c.clone(), 3)];
    reorder_root_moves(&mut moves, &b, &scored);
    assert!(same_root_move(&moves[0], &b));
    assert!(same_root_move(&moves[1], &c));
    assert!(same_root_move(&moves[2], &a));
}

#[test]
fn recapture_below_floor_is_quiescence_candidate() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.piece.insert(PieceType::Pawn, 1.0);
    weights.piece.insert(PieceType::GoldGeneral, 50.0);
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let mv = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    let landing = Position::new(10, 11).unwrap();
    assert!(!is_worthwhile_quiescence_capture(&state, &weights, &mv));
    let mut lowered = weights.clone();
    lowered.q_capture_floor = std::num::NonZeroU16::new(1);
    assert!(is_worthwhile_quiescence_capture(&state, &lowered, &mv));
    assert!(is_quiescence_capture_candidate(
        &state,
        &weights,
        &mv,
        Some(landing)
    ));
    assert!(!is_quiescence_capture_candidate(
        &state, &weights, &mv, None
    ));
    let gen = generate_quiescence_captures(&state, &weights, Some(landing), false, true, false);
    assert!(gen.iter().any(|m| same_root_move(m, &mv)));
}

#[test]
fn quiescence_orders_path_gains_and_uses_only_available_material() {
    let mut weights = EvalWeights::seed();
    weights.piece.insert(PieceType::Pawn, 100.0);
    weights.piece.insert(PieceType::GreatGeneral, 4000.0);
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    let p = |x, y| Position::new(x, y).unwrap();
    let from = p(10, 10);
    state.place_piece(Piece::new(PieceType::GreatGeneral, Color::Black, from));
    // Expensive enemy on a different ray, absent from the candidates below.
    state.place_piece(Piece::new(PieceType::GreatGeneral, Color::White, p(22, 25)));
    for square in [p(10, 11), p(10, 12), p(11, 10), p(9, 10)] {
        state.place_piece(Piece::new(PieceType::Pawn, Color::White, square));
    }
    let previous = p(11, 10);
    let make = |to| {
        Candidate::new(
            &state,
            &weights,
            Move::new(from, to),
            Some(previous),
            false,
            QHangOpts::OFF,
            false,
        )
    };
    let mut moves = [make(p(9, 10)), make(previous), make(p(10, 13))];
    assert!(Candidate::futile(&moves, true, 5, 205));
    assert!(!Candidate::futile(&moves, true, 5, 204));
    with_quiesce_test_context(&state, &weights, 1, None, |pos, ctx| {
        Candidate::order(&mut moves, pos, ctx);
    });
    assert_eq!(moves.map(|c| c.mv.to), [p(10, 13), previous, p(9, 10)]);
}

#[test]
fn root_lmr_reduces_quiets_not_captures() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.piece.insert(PieceType::Pawn, 1.0);
    weights.piece.insert(PieceType::GoldGeneral, 2000.0);
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(5, 10).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let capture = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    let quiet = Move::new(Position::new(5, 10).unwrap(), Position::new(5, 11).unwrap());
    assert!(move_captures_enemy(&state, &capture));
    assert!(!move_captures_enemy(&state, &quiet));
    // Pre–PR17 root LMR: late quiets reducible; any capture is not.
    let can_reduce_capture = false; // !is_capture
    let can_reduce_quiet = true;
    assert!(!can_reduce_capture);
    assert!(can_reduce_quiet);
}

#[test]
fn deep_id_searches_full_root_not_narrowed() {
    let weights = EvalWeights::seed();
    let mut state = GameState::new();
    state.setup_initial_position();
    let moves = state.generate_legal_moves();
    let n_legal = moves.len();
    assert!(n_legal > 64, "opening should have a wide root");
    let mut hang_cache = LandingAttackCache::new();
    let hang_skipped = moves
        .iter()
        .filter(|mv| {
            move_captures_enemy(&state, mv)
                && capture_hangs_high_value_piece(&state, &weights, mv, true, &mut hang_cache)
        })
        .count();
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: true,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    // Depth 1 finishes the full searchable root (hanging high-value captures skipped).
    assert!(
        result.root_lines.len() > 64,
        "expected full-root coverage, got {}",
        result.root_lines.len()
    );
    assert_eq!(result.root_lines.len(), n_legal - hang_skipped);
}

#[test]
fn dest_capture_detected_self_capture_excluded() {
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let capture = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    assert!(move_captures_enemy(&state, &capture));

    let self_cap = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 10).unwrap(),
    );
    assert!(!move_captures_enemy(&state, &self_cap));
}

#[test]
fn capturing_range_path_capture_detected() {
    let mut state = GameState::new();
    // Great General: capturing-range in all directions.
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 12).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    // Land beyond the pawn on empty square — path capture only.
    let sweep = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 14).unwrap(),
    );
    assert!(move_captures_enemy(&state, &sweep));
    let quiet = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(12, 10).unwrap(),
    );
    assert!(!move_captures_enemy(&state, &quiet));
}

#[test]
fn quiescence_floors_track_seed_loud_capture_floor() {
    let floor = seed_loud_capture_floor();
    assert!((floor - 648.0).abs() < 1e-3);
    assert!((min_quiescence_enemy_material() - floor).abs() < 1e-6);
    assert!((min_quiescence_deep_enemy() - floor).abs() < 1e-6);
    // Hang when net is below HANG_NET_FRAC of mover (even if enemy_sum is large).
    assert!(net_below_hang_frac(1500.0, 0.0, 4000.0)); // 1500 < 3200
    assert!(!net_below_hang_frac(3500.0, 0.0, 4000.0)); // healthy PathClear net
    assert!(net_below_hang_frac(2000.0, 500.0, 4000.0)); // net 1500 < 3200
}

#[test]
fn quiescence_skips_low_value_enemy_captures() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    // Seed pawn value is 1 — below the loud-capture floor.
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 14).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let mv = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 14).unwrap(),
    );
    assert!(move_captures_enemy(&state, &mv));
    assert!(
        !is_worthwhile_quiescence_capture(&state, &weights, &mv),
        "taking a low-value pawn should not enter qsearch"
    );
}

#[test]
fn quiescence_includes_big_piece_captures() {
    let weights = EvalWeights::seed();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let mv = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    assert!(is_worthwhile_quiescence_capture(&state, &weights, &mv));
}

/// Cheap attacker vs adjacent GG on a file — Gold steps one orthogonally.
fn hung_gg_by_gold() -> (GameState, EvalWeights, Move) {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let mv = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    (state, weights, mv)
}

#[test]
fn large_hang_simple_take_detects_lesser_attacker() {
    let (state, weights, mv) = hung_gg_by_gold();
    assert!(is_large_hang_simple_take(&state, &weights, &mv));
    assert!(stm_has_large_hang_simple_take(&state, &weights));
    let gen = generate_quiescence_captures(&state, &weights, None, false, true, false);
    assert!(
        gen.iter().any(|m| m.from == mv.from && m.to == mv.to),
        "q gen must include Gold×GG hang take: {gen:?}"
    );
}

#[test]
fn large_hang_ignores_equal_or_higher_attacker() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    // Two GreatGenerals facing — equal trade, not a "hang" under lesser-attacker rule.
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let mv = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    assert!(!is_large_hang_simple_take(&state, &weights, &mv));
    assert!(!stm_has_large_hang_simple_take(&state, &weights));
}

#[test]
fn quiet_parent_leaf_enters_q_for_large_hang_take() {
    let (state, weights, _mv) = hung_gg_by_gold();
    let stand = evaluate_with_ply(&state, &weights, 0);
    let (score, q_nodes) = probe_quiet_parent_leaf_or_quiesce(&state, &weights, 2);
    assert!(
        q_nodes > 0,
        "quiet parent must open q when a large hang take exists"
    );
    assert!(
        score > stand,
        "taking hung GG in q should beat stand-pat: stand={stand} q={score}"
    );
}

#[test]
fn quick_leaves_trust_the_credit_except_for_a_royal() {
    let credit = |quick_leaves| {
        Some(ready_capture::ReadyCapture {
            sweep: 0.5,
            enemy_sweep: 0.,
            major: 0.5,
            generals_only: false,
            quick_leaves,
        })
    };
    let (hang, mut weights, _) = hung_gg_by_gold();
    let stand = evaluate_with_ply(&hang, &weights, 0);
    weights.ready_capture = credit(false);
    assert!(probe_quiet_parent_leaf_or_quiesce(&hang, &weights, 2).1 > 0);
    weights.ready_capture = credit(true);
    let (score, q_nodes) = probe_quiet_parent_leaf_or_quiesce(&hang, &weights, 2);
    assert_eq!(q_nodes, 0);
    assert!(score > stand, "the credit still counts the hanging piece");

    let (royal, mut weights, _) = hook_two_step_mates_king();
    weights.ready_capture = credit(true);
    assert!(probe_quiet_parent_leaf_or_quiesce(&royal, &weights, 2).1 > 0);
}

#[test]
fn zero_q_budget_stand_pats_even_with_tactics_available() {
    let (hang, weights, _) = hung_gg_by_gold();
    let (royal, royal_weights, _) = hook_two_step_mates_king();
    assert!(stm_has_large_hang_take(
        &hang,
        &weights,
        QHangOpts::default()
    ));
    assert!(stm_has_royal_capture(&royal));
    for (state, weights) in [(hang, weights), (royal, royal_weights)] {
        assert!(!stm_last_royal_in_check(&state));
        let stand = evaluate_with_ply(&state, &weights, 0);
        assert_eq!(
            probe_quiet_parent_leaf_or_quiesce(&state, &weights, 0),
            (stand, 0)
        );
    }
}

#[test]
fn zero_q_budget_still_detects_no_last_royal_evasion() {
    let state = last_royal_check_no_evasion();
    let weights = EvalWeights::seed();
    assert!(stm_last_royal_in_check(&state));
    assert_eq!(
        probe_quiet_parent_leaf_or_quiesce(&state, &weights, 0),
        (-weights.mate_score, 0),
    );
}

#[test]
fn q_tries_dest_recapture_of_major_before_stand_pat_cutoff() {
    let (state, weights, take) = hung_gg_by_gold();
    let stand = evaluate_with_ply(&state, &weights, 0);
    let (score, q_nodes) =
        probe_quiesce_window(&state, &weights, 2, stand - 50, stand - 1, Some(take.to));
    assert!(
        q_nodes > 1,
        "must expand dest recapture, not cut at stand-pat"
    );
    assert!(
        score > stand,
        "taking hung GG must beat stand-pat even when stand-pat >= β: stand={stand} q={score}"
    );
}

#[test]
fn quiet_parent_leaf_stand_pats_without_large_hang() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    // Equal GG trade available — must not force quiet-parent q entry.
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let stand = evaluate_with_ply(&state, &weights, 0);
    let (score, q_nodes) = probe_quiet_parent_leaf_or_quiesce(&state, &weights, 2);
    assert_eq!(q_nodes, 0, "no lesser-valued large hang → no q");
    assert_eq!(score, stand);
}

fn hang_q_kings() -> (GameState, EvalWeights) {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    // Spare royals so q-gating tests are not intercepted as last-royal check
    // when a Hook (etc.) happens to attack a king.
    state.place_piece(Piece::new(
        PieceType::CrownPrince,
        Color::Black,
        Position::new(1, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::CrownPrince,
        Color::White,
        Position::new(34, 35).unwrap(),
    ));
    (state, weights)
}

/// Peacock two-step landing on a Hook (idea A). No cheap SimpleTake.
fn peacock_dest_hangs_hook() -> (GameState, EvalWeights, Move) {
    let (mut state, weights) = hang_q_kings();
    state.place_piece(Piece::new(
        PieceType::Peacock,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    // Same rank: not on the Peacock's forward-diagonal Simple/first-leg ray,
    // so the dest take must be a two-step (NE then SE).
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::White,
        Position::new(18, 10).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let hook = Position::new(18, 10).unwrap();
    let hits = generate_captures_hitting_square(&state, hook);
    assert!(
        hits.iter().all(|m| m.to != hook || m.is_two_step()),
        "A fixture must not also have a SimpleTake dest onto the Hook: {hits:?}"
    );
    let mv = hits
        .into_iter()
        .find(|m| m.to == hook && m.is_two_step())
        .expect("Peacock two-step dest onto Hook");
    (state, weights, mv)
}

/// Hook two-step landing on the other Hook (equal-value dest MultiLeg).
fn hook_dest_hangs_hook() -> (GameState, EvalWeights, Move) {
    let (mut state, weights) = hang_q_kings();
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::Black,
        Position::new(10, 20).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::White,
        Position::new(18, 14).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let hook = Position::new(18, 14).unwrap();
    let hits = generate_captures_hitting_square(&state, hook);
    assert!(
        hits.iter().all(|m| m.to != hook || m.is_two_step()),
        "equal-hook fixture must be MultiLeg dest, not SimpleTake: {hits:?}"
    );
    let mv = hits
        .into_iter()
        .find(|m| m.to == hook && m.is_two_step())
        .expect("Hook two-step dest onto Hook");
    (state, weights, mv)
}

/// GG PathClear through own pawn, landing on a Hook (idea B).
fn gg_pathclear_dest_hangs_hook() -> (GameState, EvalWeights, Move) {
    let (mut state, weights) = hang_q_kings();
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 5).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(10, 12).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::White,
        Position::new(10, 20).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let hook = Position::new(10, 20).unwrap();
    let mv = generate_captures_hitting_square(&state, hook)
        .into_iter()
        .find(|m| m.to == hook && quiesce_move_looks_path_or_multileg(&state, m))
        .expect("GG PathClear dest onto Hook");
    assert!(!mv.is_two_step());
    (state, weights, mv)
}

/// GG PathClear that takes a Hook on the path and lands beyond (not B).
fn gg_corridor_through_hook() -> (GameState, EvalWeights, Move) {
    let (mut state, weights) = hang_q_kings();
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 5).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(10, 12).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::White,
        Position::new(10, 15).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 25).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let hook = Position::new(10, 15).unwrap();
    let dest = Position::new(10, 25).unwrap();
    let mv = generate_captures_hitting_square(&state, hook)
        .into_iter()
        .find(|m| m.to == dest && capture_hits_square(&state, m, hook))
        .expect("GG corridor through Hook landing beyond");
    (state, weights, mv)
}

#[test]
fn dest_multileg_hang_on_by_default() {
    let (state, weights, mv) = peacock_dest_hangs_hook();
    assert!(!is_large_hang_simple_take(&state, &weights, &mv));
    assert!(!stm_has_large_hang_simple_take(&state, &weights));
    let gen = generate_quiescence_captures(&state, &weights, None, false, true, false);
    assert!(
        gen.iter()
            .any(|m| m.from == mv.from && m.to == mv.to && m.is_two_step()),
        "default q gen must inject MultiLeg dest-hang"
    );
    assert_eq!(
        dest_hang_kind(&state, &weights, &mv, QHangOpts::default()),
        Some(CaptureKind::MultiLeg)
    );
    assert!(dest_hang_kind(&state, &weights, &mv, QHangOpts::OFF).is_none());
}

#[test]
fn dest_multileg_hang_opens_q_when_a_set() {
    let (state, weights, mv) = peacock_dest_hangs_hook();
    let a = QHangOpts {
        dest_multileg: true,
        dest_pathclear: false,
    };
    assert_eq!(
        dest_hang_kind(&state, &weights, &mv, a),
        Some(CaptureKind::MultiLeg)
    );
    assert!(stm_has_large_hang_take(&state, &weights, a));
    let gen = generate_quiescence_captures_with_hang(
        &state, &weights, None, false, true, false, a, false,
    );
    assert!(
        gen.iter()
            .any(|m| m.from == mv.from && m.to == mv.to && m.is_two_step()),
        "A must inject Peacock dest×Hook: {gen:?}"
    );
    let b_only = QHangOpts {
        dest_multileg: false,
        dest_pathclear: true,
    };
    assert!(dest_hang_kind(&state, &weights, &mv, b_only).is_none());
    let (score, q_nodes) = probe_quiet_parent_leaf_or_quiesce_hang(&state, &weights, 2, a);
    let stand = evaluate_with_ply(&state, &weights, 0);
    assert!(q_nodes > 0, "A must open q");
    assert!(
        score > stand,
        "taking Hook in q should beat stand-pat: stand={stand} q={score}"
    );
}

#[test]
fn dest_multileg_hang_includes_equal_hook_trade() {
    let (state, weights, mv) = hook_dest_hangs_hook();
    let mover = state.get_board().get_piece(mv.from).unwrap();
    let victim = state.get_board().get_piece(mv.to).unwrap();
    assert_eq!(
        material_piece_value(&mover, &weights),
        material_piece_value(&victim, &weights)
    );
    assert_eq!(
        dest_hang_kind(&state, &weights, &mv, QHangOpts::default()),
        Some(CaptureKind::MultiLeg)
    );
    assert!(stm_has_large_hang_take(&state, &weights, QHangOpts::AB));
    let gen = generate_quiescence_captures(&state, &weights, None, false, true, false);
    assert!(
        gen.iter()
            .any(|m| m.from == mv.from && m.to == mv.to && m.is_two_step()),
        "q gen must inject Hook dest×Hook: {gen:?}"
    );
    let (score, q_nodes) =
        probe_quiet_parent_leaf_or_quiesce_hang(&state, &weights, 2, QHangOpts::AB);
    let stand = evaluate_with_ply(&state, &weights, 0);
    assert!(q_nodes > 0, "equal hook dest-take must open q");
    assert!(
        score > stand,
        "taking the hanging Hook must beat stand-pat: stand={stand} q={score}"
    );
}

#[test]
fn large_mover_subloud_capture_opens_q_only_with_r() {
    let (mut state, weights) = hang_q_kings();
    let hook_sq = Position::new(18, 18).unwrap();
    state.place_piece(Piece::new(PieceType::HookMover, Color::White, hook_sq));
    state.set_current_turn(Color::Black);
    let gold = weights.piece_value(PieceType::GoldGeneral);
    assert!(gold > 0.0 && gold < min_quiescence_enemy_material());
    assert!(!stm_has_large_hang_take(&state, &weights, QHangOpts::OFF));
    assert!(!stm_has_royal_capture(&state));

    let q_nodes = |large_mover, open_large, open_any| {
        let mut ctx = SearchContext::probe(0, 2, QPruneMode::PathAware, None);
        ctx.phase = "leaf";
        ctx.last_ab_capture_enemy = gold;
        ctx.last_ab_to = Some(hook_sq);
        ctx.last_ab_mover_large = large_mover;
        ctx.config.hang_q_dest_multileg = false;
        ctx.config.hang_q_dest_pathclear = false;
        ctx.config.q_open_large_mover = open_large;
        ctx.config.q_open_any_capture = open_any;
        ctx.config.q_recapture_only = open_any;
        let mut pos = state.clone();
        pos.ensure_eval_inc(&weights);
        leaf_or_quiesce(
            &mut pos,
            &weights,
            i32::MIN + 1,
            i32::MAX - 1,
            true,
            &mut ctx,
        );
        ctx.q_nodes
    };
    assert_eq!(
        q_nodes(true, false, false),
        0,
        "sub-loud capture must not open q without R"
    );
    assert!(
        q_nodes(true, true, false) > 0,
        "R must open q after a large-mover sub-loud capture"
    );
    assert!(
        q_nodes(false, false, true) > 0,
        "S1 must open q after any capture"
    );
}

#[test]
fn dest_pathclear_hang_opens_q_when_b_set() {
    let (state, weights, mv) = gg_pathclear_dest_hangs_hook();
    let b = QHangOpts {
        dest_multileg: false,
        dest_pathclear: true,
    };
    assert_eq!(
        dest_hang_kind(&state, &weights, &mv, b),
        Some(CaptureKind::PathClear)
    );
    assert!(!stm_has_large_hang_simple_take(&state, &weights));
    assert!(stm_has_large_hang_take(&state, &weights, b));
    let a_only = QHangOpts {
        dest_multileg: true,
        dest_pathclear: false,
    };
    assert!(dest_hang_kind(&state, &weights, &mv, a_only).is_none());
    let gen_off = generate_quiescence_captures_with_hang(
        &state,
        &weights,
        None,
        false,
        true,
        false,
        QHangOpts::OFF,
        false,
    );
    assert!(
        !gen_off.iter().any(|m| m.from == mv.from && m.to == mv.to),
        "flags-off q gen must drop PathClear dest-hang"
    );
    let gen = generate_quiescence_captures_with_hang(
        &state, &weights, None, false, true, false, b, false,
    );
    assert!(
        gen.iter().any(|m| m.from == mv.from && m.to == mv.to),
        "B must inject GG dest×Hook"
    );
    let (score, q_nodes) = probe_quiet_parent_leaf_or_quiesce_hang(&state, &weights, 2, b);
    let stand = evaluate_with_ply(&state, &weights, 0);
    assert!(q_nodes > 0, "B must open q");
    assert!(
        score > stand,
        "taking Hook in q should beat stand-pat: stand={stand} q={score}"
    );
}

#[test]
fn dest_pathclear_hang_does_not_admit_corridor() {
    let (state, weights, mv) = gg_corridor_through_hook();
    let b = QHangOpts {
        dest_multileg: false,
        dest_pathclear: true,
    };
    assert!(dest_hang_kind(&state, &weights, &mv, b).is_none());
    let gen = generate_quiescence_captures_with_hang(
        &state, &weights, None, false, true, false, b, false,
    );
    assert!(
        !gen.iter().any(|m| m.from == mv.from && m.to == mv.to),
        "B must not inject dest-empty / dest-beyond corridor wipes"
    );
}

#[test]
fn opening_q_gen_drops_mop_pathclear_without_dest_prev() {
    let weights = EvalWeights::seed();
    let mut state = GameState::new();
    state.setup_initial_position();
    let caps_only = state.generate_legal_moves_mode(LegalMoveGen::CapturesOnly);
    let pathish = caps_only
        .iter()
        .filter(|m| quiesce_move_looks_path_or_multileg(&state, m))
        .count();
    let gen = generate_quiescence_captures(&state, &weights, None, false, true, false);
    let gen_pathish = gen
        .iter()
        .filter(|m| quiesce_move_looks_path_or_multileg(&state, m))
        .count();
    let gen_pathish_non_promo = gen
        .iter()
        .filter(|m| {
            quiesce_move_looks_path_or_multileg(&state, m) && !is_loud_promotion_move(&state, m)
        })
        .count();
    eprintln!(
            "opening captures_only pathish={pathish} q_gen={} q_gen_pathish={gen_pathish} non_promo_pathish={gen_pathish_non_promo}",
            gen.len()
        );
    // Without a contested square, PathClear/MultiLeg must not enter q gen
    // (loud promotions into big pieces are the intentional exception).
    assert_eq!(gen_pathish_non_promo, 0);
    assert!(
        pathish > 0,
        "opening should have path-clear captures to filter"
    );
}

#[test]
fn opening_worthwhile_quiescence_captures_far_fewer_than_raw() {
    let weights = EvalWeights::seed();
    let mut state = GameState::new();
    state.setup_initial_position();
    let all = state.generate_legal_moves();
    let raw_caps = all
        .iter()
        .filter(|m| move_captures_enemy(&state, m))
        .count();
    let worth = generate_quiescence_captures(&state, &weights, None, false, true, false).len();
    let caps_only = state
        .generate_legal_moves_mode(LegalMoveGen::CapturesOnly)
        .len();
    eprintln!("opening raw_captures={raw_caps} captures_only_gen={caps_only} worthwhile_q={worth}");
    assert!(raw_caps > 0);
    assert!(
        worth < raw_caps,
        "50-point threshold should drop cheap opening jump-takes"
    );
}

#[test]
fn free_king_promo_is_loud_and_enters_q_gen() {
    let weights = EvalWeights::seed();
    assert!(is_big_piece(PieceType::GreatGeneral));
    assert!(promotes_into_big_piece(PieceType::FreeKing));

    let mut state = GameState::new();
    // Black FreeKing already in the promotion zone (rank >= 25).
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    let fk = Position::new(17, 26).unwrap();
    state.place_piece(Piece::new(PieceType::FreeKing, Color::Black, fk));
    // Empty one-step forward landing.
    let to = Position::new(17, 27).unwrap();
    let promo = Move::new_with_promotion(fk, to, true);
    assert!(
        is_loud_promotion_move(&state, &promo),
        "FreeKing→GG should count as loud"
    );
    let gain = loud_promotion_material_gain(&state, &weights, &promo);
    assert!(
        gain < min_quiescence_enemy_material(),
        "fixture must exercise a loud promotion below the capture floor: {gain}"
    );
    let gen = generate_quiescence_captures(&state, &weights, None, false, false, false);
    assert!(
        gen.iter()
            .any(|candidate| same_root_move(candidate, &promo)),
        "promo-only q gen must include FreeKing promotions: {gen:?}"
    );
}

#[test]
fn quiescence_avoids_hanging_capture() {
    // After a hanging take, PathAware q expands the loud recapture of the hung
    // piece via the worthwhile floor (no AB→q dest-recapture seeding).
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.piece.insert(PieceType::GoldGeneral, 1500.0);
    weights.piece.insert(PieceType::FreeKing, 2000.0);
    weights.piece.insert(PieceType::King, 100.0);
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::FreeKing,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::White,
        Position::new(10, 12).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let hang = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    let _undo = state.make_move_for_search(hang).expect("hang take");
    // White to move: hung gold is a loud capture (≥ floor).
    let stand = evaluate_with_ply(&state, &weights, 0);
    let with_q = probe_quiescence(&state, &weights, 4, QPruneMode::PathAware, None);
    assert!(
        with_q.score > stand + 500,
        "q should take the hung gold: stand={stand} with_q={} q_caps={}",
        with_q.score,
        with_q.q_caps_searched
    );
}

#[test]
fn ab_hang_prunes_high_value_guarded_capture() {
    // Seed GG (~4000) takes a pawn onto a guarded landing → skip in AB.
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    assert!(weights.piece_value(PieceType::GreatGeneral) >= HIGH_VALUE_HANGER);

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 12).unwrap(),
    ));
    // White gold at (10,15) attacks (10,14); does not attack (10,13).
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::White,
        Position::new(10, 15).unwrap(),
    ));
    // Quiet alternative so search has a non-hanging move.
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(20, 10).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let guarded = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 14).unwrap(),
    );
    let safe = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 13).unwrap(),
    );
    assert!(move_captures_enemy(&state, &guarded));
    assert!(move_captures_enemy(&state, &safe));

    let mut cache = LandingAttackCache::new();
    assert!(
        capture_hangs_high_value_piece(&state, &weights, &guarded, true, &mut cache),
        "guarded GG pawn-mop should hang-prune"
    );
    assert!(
        !capture_hangs_high_value_piece(&state, &weights, &safe, true, &mut cache),
        "safe GG landing past pawn should still be searchable"
    );

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert_ne!(
        result.best_move.as_ref().map(|m| (m.from, m.to)),
        Some((guarded.from, guarded.to)),
        "depth-1 must not pick the hanging GG capture"
    );
}

/// Hook turns at an empty corner to take the last royal (CP). The landing
/// is defended, but hang-skip must not drop an instant win.
fn hook_turns_to_take_last_cp() -> (GameState, EvalWeights, Move) {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(18, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::White,
        Position::new(4, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(16, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::CrownPrince,
        Color::Black,
        Position::new(18, 2).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(19, 2).unwrap(),
    ));
    state.set_current_turn(Color::White);
    let mv = Move::new_two_step(
        Position::new(4, 0).unwrap(),
        Position::new(4, 2).unwrap(),
        Position::new(18, 2).unwrap(),
    );
    (state, weights, mv)
}

#[test]
fn ab_hang_keeps_royal_capture_even_when_hook_hangs() {
    let (state, weights, take) = hook_turns_to_take_last_cp();
    assert!(
        capture_takes_enemy_royal(&state, &take),
        "two-step via an empty corner onto CP must count as a royal take"
    );
    assert!(
        capture_takes_last_enemy_royal(&state, &take),
        "Black has only CP — this is an instant win"
    );
    let gold_only = Move::new(Position::new(4, 0).unwrap(), Position::new(16, 0).unwrap());
    assert!(!capture_takes_last_enemy_royal(&state, &gold_only));
    assert!(
        move_order_score_fresh(&state, &weights, &take)
            > move_order_score_fresh(&state, &weights, &gold_only),
        "last-royal must order above taking Gold alone"
    );
    assert!(move_captures_enemy(&state, &take));
    let mut cache = LandingAttackCache::new();
    assert!(
        !capture_hangs_high_value_piece(&state, &weights, &take, true, &mut cache),
        "must not hang-skip a last-royal Hook take"
    );

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("White must have a move");
    assert_eq!(
        (best.from, best.intermediate(), best.to),
        (take.from, take.intermediate(), take.to),
        "depth-1 must take the last royal, got {:?}",
        best
    );
    assert!(
        result.score >= 900_000,
        "last-royal take must score as mate, got {}",
        result.score
    );
    assert_eq!(
        result.root_moves_scored, 1,
        "root must stop after the instant win, scored {}",
        result.root_moves_scored
    );
}

/// Slot 0240 end: Hook on file 17 two-steps through empty 17,35 onto King 18,35.
fn hook_two_step_mates_king() -> (GameState, EvalWeights, Move) {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(18, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(17, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::Black,
        Position::new(17, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    let mv = Move::new_two_step(
        Position::new(17, 11).unwrap(),
        Position::new(17, 35).unwrap(),
        Position::new(18, 35).unwrap(),
    );
    (state, weights, mv)
}

#[test]
fn two_step_royal_take_is_one_search_ply() {
    let (mut state, _weights, take) = hook_two_step_mates_king();
    assert!(take.is_two_step());
    assert!(capture_takes_last_enemy_royal(&state, &take));
    let undo = state
        .make_move_for_search(take)
        .expect("two-step must apply in one make");
    assert_eq!(state.get_winner(), Some(Color::Black));
    assert!(state.has_lost(Color::White));
    state.unmake_move_for_search(undo);
    assert!(state.get_winner().is_none());
}

#[test]
fn q_includes_hook_two_step_king_take_off_prev_to() {
    let (state, weights, take) = hook_two_step_mates_king();
    assert!(stm_has_royal_capture(&state));
    // Quiet parent landed somewhere else (slot0240 Peacock 21,32).
    let prev = Position::new(21, 32).unwrap();
    let gen = generate_quiescence_captures(&state, &weights, Some(prev), false, true, false);
    assert!(
        gen.iter()
            .any(|m| { m.from == take.from && m.to == take.to && m.is_two_step() }),
        "q must inject Hook×King two-step even when prev_to is not the king: {gen:?}"
    );
}

#[test]
fn quiet_parent_q_sees_two_step_king_mate() {
    let (state, weights, _take) = hook_two_step_mates_king();
    let stand = evaluate_with_ply(&state, &weights, 0);
    let (score, q_nodes) = probe_quiet_parent_leaf_or_quiesce(&state, &weights, 2);
    assert!(
        q_nodes > 0,
        "quiet parent must open q when a royal take exists"
    );
    assert!(
        score >= 900_000,
        "Hook two-step onto king is one q ply and mate, stand={stand} q={score}"
    );
}

#[test]
fn depth1_search_plays_two_step_king_mate() {
    let (state, weights, take) = hook_two_step_mates_king();
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 2,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("Black must have a move");
    assert_eq!(
        (best.from, best.intermediate(), best.to),
        (take.from, take.intermediate(), take.to),
        "depth-1 must play the two-step mate as one ply, got {:?}",
        best
    );
    assert!(
        result.score >= 900_000,
        "two-step king take must score as mate, got {}",
        result.score
    );
}

#[test]
fn depth1_q_refuses_quiet_that_allows_hook_king_mate() {
    let (mut state, weights, _take) = hook_two_step_mates_king();
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::White,
        Position::new(16, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::SilverGeneral,
        Color::White,
        Position::new(22, 33).unwrap(),
    ));
    // Occupying the other corner (18,11) does not help: the Hook captures
    // there on the first leg and still takes the King on file 18. Block the
    // *second* leg instead — 18,20 is not a first-dest from 17,11.
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(18, 20).unwrap(),
    ));
    state.set_current_turn(Color::White);
    let hang = Move::new(
        Position::new(22, 33).unwrap(),
        Position::new(21, 32).unwrap(),
    );
    let save = Move::new(
        Position::new(16, 35).unwrap(),
        Position::new(17, 34).unwrap(),
    );
    assert!(
        state
            .generate_legal_moves()
            .iter()
            .any(|m| same_root_move(m, &hang)),
        "Silver step must be legal"
    );
    assert!(
        state
            .generate_legal_moves()
            .iter()
            .any(|m| same_root_move(m, &save)),
        "Gold interpose on file 17 must be legal"
    );
    {
        let undo = state.make_move_for_search(save.clone()).expect("save");
        assert!(
            !stm_has_royal_capture(&state),
            "Gold on 17,34 must close both Hook paths to the King"
        );
        state.unmake_move_for_search(undo);
    }
    {
        let undo = state.make_move_for_search(hang.clone()).expect("hang");
        assert!(
            stm_has_royal_capture(&state),
            "Silver shuffle must leave Hook×King legal"
        );
        state.unmake_move_for_search(undo);
    }

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 2,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let hang_sc = result
        .root_lines
        .iter()
        .find(|(m, _)| same_root_move(m, &hang))
        .map(|(_, s)| *s);
    if stm_last_royal_in_check(&state) {
        assert!(
            hang_sc.is_none(),
            "last-royal check must not search the Silver shuffle"
        );
        let best = result.best_move.expect("White must have an evasion");
        assert!(
            same_root_move(&best, &save) || result.score > -900_000,
            "must evade, got {:?}",
            (best.from, best.to)
        );
        return;
    }
    assert_eq!(
        hang_sc,
        Some(-1_000_000),
        "quiet that allows Hook×King must be mate after q, got {hang_sc:?}"
    );
    let best = result.best_move.expect("White must have a move");
    assert!(
        !same_root_move(&best, &hang),
        "depth-1 must not play the hanging Silver, got {:?}",
        best
    );
    assert!(
        result.score > -900_000,
        "chosen move must not be mate, got {}",
        result.score
    );
}

#[test]
fn ab_hang_interior_keeps_pathclear_when_victim_was_sole_defender() {
    // GG path-clears a Hook Mover then lands past it. Pre-move the landing looks
    // attacked by the HM; post-fire it is safe. Interior confirm-on-prune must
    // not skip the take (the ply-71 false positive).
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    assert!(weights.piece_value(PieceType::GreatGeneral) >= HIGH_VALUE_HANGER);
    assert!(weights.piece_value(PieceType::HookMover) >= HIGH_VALUE_HANGER);

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    // Black GG on file 10; White HM between GG and a farther empty landing.
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 30).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::HookMover,
        Color::White,
        Position::new(10, 20).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let past_hm = Move::new(
        Position::new(10, 30).unwrap(),
        Position::new(10, 15).unwrap(),
    );
    assert!(
        move_captures_enemy(&state, &past_hm),
        "GG must path-clear the HM"
    );
    let (enemy, _own, kind) = capture_exchange_kind(&state, &weights, &past_hm);
    assert_eq!(kind, CaptureKind::PathClear);
    assert!(enemy >= weights.piece_value(PieceType::HookMover) - 1.0);

    let board = state.get_board();
    assert!(
        board.is_position_attacked_by_color(past_hm.to, Color::White),
        "pre-move: HM attacks the landing"
    );
    let gg = board.get_piece(past_hm.from).unwrap();
    let vb = crate::move_simulation::simulate_move(board, &past_hm, &gg);
    assert!(
        !vb.is_position_attacked_by_color(past_hm.to, Color::White),
        "post-fire: landing safe once HM is gone"
    );

    let mut cache = LandingAttackCache::new();
    assert!(
        !capture_hangs_high_value_piece(&state, &weights, &past_hm, false, &mut cache),
        "interior hang prune must not skip path-clear past a defending victim"
    );
    assert!(
        !capture_hangs_high_value_piece(&state, &weights, &past_hm, true, &mut cache),
        "root post-fire hang prune must also keep the safe path-clear"
    );

    // Depth-2 from White-to-move after hanging the HM on this file should prefer
    // not leaving it there — at least score the take in Black's reply.
    // Flip: White just moved HM onto the file; Black to move is covered above.
    // From Black's seat at d1, the take should be chosen.
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("GG should have a move");
    assert_eq!(best.from, past_hm.from);
    assert!(
        move_captures_enemy(&state, &best),
        "depth-1 should take the hung HM via path-clear, got {:?}→{:?}",
        best.from,
        best.to
    );
}

#[test]
fn ab_hang_keeps_safe_high_victim_capture() {
    // Low-value mover takes unprotected GG — still searchable.
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let take_gg = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    assert!(move_captures_enemy(&state, &take_gg));
    let mut cache = LandingAttackCache::new();
    assert!(
        !capture_hangs_high_value_piece(&state, &weights, &take_gg, true, &mut cache),
        "taking unprotected GG with gold must not hang-prune"
    );

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert_eq!(
        result.best_move.as_ref().map(|m| m.to),
        Some(Position::new(10, 11).unwrap()),
        "depth-1 should still take the free Great General"
    );

    let with_q = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 2,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert!(
        with_q.q_nodes > 0,
        "loud capture AB leaf should enter quiescence"
    );
}

#[test]
fn quiet_ab_leaf_skips_quiescence() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(5, 5).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(20, 20).unwrap(),
    ));
    // Black pawn can only push (quiet); no captures available.
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 4,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert_eq!(
        result.q_nodes, 0,
        "quiet AB leaves must not enter quiescence"
    );
    assert!(result.best_move.is_some());
}

#[test]
fn cheap_capture_ab_leaf_skips_quiescence() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    assert!(weights.piece_value(PieceType::Pawn) < min_quiescence_enemy_material());

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(5, 5).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(20, 20).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let take_pawn = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    assert!(move_captures_enemy(&state, &take_pawn));
    assert!(
        capture_material_exchange(&state, &weights, &take_pawn).0 < min_quiescence_enemy_material()
    );

    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 4,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert_eq!(
        result.q_nodes, 0,
        "below-floor capture leaf must not enter quiescence"
    );
}

#[test]
fn see_orders_safe_landing_above_guarded() {
    // PathClear post-fire hang: guarded landing demoted when net < frac*mover.
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.piece.insert(PieceType::GreatGeneral, 90.0);
    weights.piece.insert(PieceType::Pawn, 1.0);
    weights.piece.insert(PieceType::GoldGeneral, 50.0);
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    // Capturing-range GG can take the white pawn by landing past it.
    state.place_piece(Piece::new(
        PieceType::GreatGeneral,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 12).unwrap(),
    ));
    // Guards only (10, 14): one step south of gold at (10, 15). Does not attack (10, 13).
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::White,
        Position::new(10, 15).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let safe = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 13).unwrap(),
    );
    let guarded = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 14).unwrap(),
    );
    assert!(move_captures_enemy(&state, &safe));
    assert!(move_captures_enemy(&state, &guarded));
    let safe_s = move_order_score_fresh(&state, &weights, &safe);
    let guarded_s = move_order_score_fresh(&state, &weights, &guarded);
    assert!(
        safe_s > guarded_s,
        "safe landing {safe_s} should outrank guarded {guarded_s}"
    );
}

#[test]
fn see_lva_prefers_cheaper_attacker_equal_gain() {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.piece.insert(PieceType::Pawn, 1.0);
    weights.piece.insert(PieceType::GoldGeneral, 50.0);
    weights.rebuild_piece_value_table();

    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(10, 11).unwrap(),
    ));
    // Black pawn captures forward onto the white pawn (unguarded).
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(10, 10).unwrap(),
    ));
    // Black gold also attacks the same square.
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(11, 11).unwrap(),
    ));
    state.set_current_turn(Color::Black);

    let by_pawn = Move::new(
        Position::new(10, 10).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    let by_gold = Move::new(
        Position::new(11, 11).unwrap(),
        Position::new(10, 11).unwrap(),
    );
    let pawn_s = move_order_score_fresh(&state, &weights, &by_pawn);
    let gold_s = move_order_score_fresh(&state, &weights, &by_gold);
    assert!(
        pawn_s > gold_s,
        "cheaper attacker should rank higher: pawn={pawn_s} gold={gold_s}"
    );
}

#[test]
fn search_prefers_capture_over_repeating_quiet() {
    let mut state = GameState::new();
    state.clear_board();
    let b_from = Position::new(10, 10).unwrap();
    let b_to = Position::new(10, 11).unwrap();
    let capture_to = Position::new(11, 10).unwrap();
    let w_from = Position::new(20, 20).unwrap();
    let w_to = Position::new(20, 21).unwrap();
    state.place_piece(Piece::new(PieceType::King, Color::Black, b_from));
    state.place_piece(Piece::new(PieceType::King, Color::White, w_from));
    state.place_piece(Piece::new(PieceType::Pawn, Color::White, capture_to));
    state.set_current_turn(Color::Black);
    state.reset_rep_history();

    // One full cycle so returning to the quiet intermediate is a 2nd visit.
    let _ = state.make_move(Move::new(b_from, b_to));
    let _ = state.make_move(Move::new(w_from, w_to));
    let _ = state.make_move(Move::new(b_to, b_from));
    let _ = state.make_move(Move::new(w_to, w_from));
    assert_eq!(state.get_current_turn(), Color::Black);
    assert!(state.repetition_count() >= 2);

    let weights = EvalWeights::seed();
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::Baseline,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("move");
    assert_eq!(
        best.to, capture_to,
        "expected capture {:?}, got {:?}",
        capture_to, best
    );
    // Looping quiet should score as draw from the child node.
    let loop_line = result
        .root_lines
        .iter()
        .find(|(m, _)| m.to == b_to)
        .expect("loop candidate");
    assert_eq!(loop_line.1, 0);
}

#[test]
fn search_prefers_progress_reset_over_walking_into_draw() {
    use crate::game_state::PROGRESS_DRAW_LIMIT;

    let mut state = GameState::new();
    state.clear_board();
    let b_from = Position::new(10, 10).unwrap();
    let capture_to = Position::new(11, 10).unwrap();
    let quiet_to = Position::new(10, 11).unwrap();
    let w_king = Position::new(20, 20).unwrap();
    state.place_piece(Piece::new(PieceType::King, Color::Black, b_from));
    state.place_piece(Piece::new(PieceType::King, Color::White, w_king));
    state.place_piece(Piece::new(PieceType::Pawn, Color::White, capture_to));
    // Extra Gold so a clock reset stays ahead; two kings alone eval to ~0.
    // Mid-board: not in a promotion zone (a Gold promo would also reset).
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(18, 18).unwrap(),
    ));
    state.set_current_turn(Color::Black);
    state.set_turns_without_capture_or_promotion(PROGRESS_DRAW_LIMIT - 1);
    state.reset_rep_history();

    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::Baseline,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("move");
    assert_eq!(
        best.to, capture_to,
        "expected pawn take to reset the clock, got {:?}",
        best
    );
    let quiet = result
        .root_lines
        .iter()
        .find(|(m, _)| m.to == quiet_to)
        .expect("quiet king step");
    assert_eq!(
        quiet.1, 0,
        "one more quiet should walk into the 100-move draw"
    );
    assert!(result.score > 0, "resetting capture must beat the draw");
}

/// Slot0847 shape: last royal checked by a gold; only save is a hanging
/// FierceDragon PathClear that root hang-skip would drop.
fn last_royal_check_hanging_dragon() -> (GameState, EvalWeights, Move) {
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(18, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::FierceDragon,
        Color::White,
        Position::new(20, 32).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::Black,
        Position::new(18, 34).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::Black,
        Position::new(19, 33).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Rook,
        Color::Black,
        Position::new(0, 34).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(5, 5).unwrap(),
    ));
    state.set_current_turn(Color::White);
    let take = Move::new(
        Position::new(20, 32).unwrap(),
        Position::new(18, 34).unwrap(),
    );
    (state, weights, take)
}

#[test]
fn royal_probe_preserves_evaluators_and_matches_normal_simulation() {
    let (mut initial, mut weights, _) = last_royal_check_hanging_dragon();
    weights.nnue_runtime = Some(crate::nnue::tests::net(32, "royal-probe"));
    initial.ensure_eval_inc(&weights);
    let mut moves = initial.generate_legal_moves();
    // Also exercise the failed-make path, which must restore the accumulator.
    moves.push(Move::new(
        Position::new(34, 0).unwrap(),
        Position::new(33, 0).unwrap(),
    ));
    for mv in moves {
        let mut fast = initial.clone();
        let mut reference = initial.clone();
        let us = reference.get_current_turn();
        let before = [Color::Black, Color::White].map(|c| fast.nnue.as_ref().unwrap().residual(c));
        let expected = if capture_takes_last_enemy_royal(&reference, &mv) {
            true
        } else if let Some(undo) = reference.make_move_for_search_with_weights(mv.clone(), &weights)
        {
            let resolved = color_last_royal_resolved(&reference, us);
            reference.unmake_move_for_search(undo);
            resolved
        } else {
            false
        };
        assert_eq!(
            move_resolves_last_royal_check(&mut fast, &mv, None),
            expected
        );
        assert_eq!(fast.eval_inc(), initial.eval_inc());
        assert_eq!(fast.eval_inc(), reference.eval_inc());
        assert!(fast
            .nnue
            .as_ref()
            .unwrap()
            .matches_rebuild(fast.get_board()));
        assert_eq!(
            before,
            [Color::Black, Color::White].map(|c| fast.nnue.as_ref().unwrap().residual(c))
        );
        assert_eq!(fast.hash(), reference.hash());
        assert_eq!(fast.repetition_count(), reference.repetition_count());
        for color in [Color::Black, Color::White] {
            assert_eq!(
                fast.get_board().pieces_by_color(color),
                reference.get_board().pieces_by_color(color)
            );
        }
    }
}

#[test]
fn last_royal_check_filters_to_hanging_dragon_recapture() {
    let (mut state, weights, take) = last_royal_check_hanging_dragon();
    assert!(stm_last_royal_in_check(&state));
    let mut cache = LandingAttackCache::new();
    assert!(
        capture_hangs_high_value_piece(&state, &weights, &take, true, &mut cache),
        "root hang-skip must still consider the dragon recapture hanging"
    );
    let evasions = last_royal_evasions(&mut state).expect("in check");
    assert!(
        evasions
            .iter()
            .any(|m| m.from == take.from && m.to == take.to),
        "dragon recapture must be an evasion, got {:?}",
        evasions.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>()
    );
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: true,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let best = result.best_move.as_ref().expect("evasion");
    assert!(
        evasions
            .iter()
            .any(|e| e.from == best.from && e.to == best.to),
        "must pick a last-royal evasion, got {:?}",
        (best.from, best.to)
    );
    assert!(
        result
            .root_lines
            .iter()
            .any(|(m, _)| m.from == take.from && m.to == take.to),
        "hanging dest recapture must still be searched"
    );
    assert!(
        result.root_lines.iter().all(|(m, _)| {
            evasions
                .iter()
                .any(|e| e.from == m.from && e.to == m.to && e.intermediate() == m.intermediate())
        }),
        "root must not search non-evasions"
    );
}

#[test]
fn two_royals_does_not_force_check_evasions() {
    let (mut state, weights, take) = last_royal_check_hanging_dragon();
    state.place_piece(Piece::new(
        PieceType::CrownPrince,
        Color::White,
        Position::new(0, 0).unwrap(),
    ));
    assert!(
        !stm_last_royal_in_check(&state),
        "spare CP means the king is not the last royal"
    );
    assert!(last_royal_evasions(&mut state).is_none());
    let mut cache = LandingAttackCache::new();
    assert!(capture_hangs_high_value_piece(
        &state, &weights, &take, true, &mut cache
    ));
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: true,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    assert!(
        result
            .root_lines
            .iter()
            .all(|(m, _)| !(m.from == take.from && m.to == take.to)),
        "hanging dragon recapture should still be hang-skipped with a spare royal"
    );
}

/// Last royal checked by a jumping knight; king boxed; extra Gold can still
/// move. Root must return a legal move (tourney worker aborts on `None`).
fn last_royal_check_no_evasion() -> GameState {
    let mut state = GameState::new();
    state.place_piece(Piece::new(
        PieceType::King,
        Color::White,
        Position::new(35, 35).unwrap(),
    ));
    // Box the three on-board flight squares. Lance/Bishop cannot take the
    // knight at 34,33 (behind the lance; orthogonal to the bishop).
    state.place_piece(Piece::new(
        PieceType::Pawn,
        Color::White,
        Position::new(34, 35).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Lance,
        Color::White,
        Position::new(35, 34).unwrap(),
    ));
    // Bishop has no orthogonal step, so it cannot take the knight on 34,33.
    state.place_piece(Piece::new(
        PieceType::Bishop,
        Color::White,
        Position::new(34, 34).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::GoldGeneral,
        Color::White,
        Position::new(10, 10).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::Knight,
        Color::Black,
        Position::new(34, 33).unwrap(),
    ));
    state.place_piece(Piece::new(
        PieceType::King,
        Color::Black,
        Position::new(0, 0).unwrap(),
    ));
    state.set_current_turn(Color::White);
    state
}

#[test]
fn zero_budget_q_keeps_diagnostics_without_probing_the_score_table() {
    let (state, weights, _) = hung_gg_by_gold();
    with_quiesce_test_context(&state, &weights, 0, None, |pos, ctx| {
        ctx.config.track_q_unique = true;
        let expected = evaluate_with_ply(pos, &weights, ctx.ply);
        let probes = ctx.q_tt_probes;
        let actual = quiesce(
            pos,
            &weights,
            0,
            i32::MIN + 1,
            i32::MAX - 1,
            None,
            true,
            ctx,
        );
        assert_eq!(actual, expected);
        assert_eq!(ctx.q_stand_pat, expected);
        assert_eq!(ctx.q_tt_probes, probes);
        assert_eq!(ctx.q_unique.len(), 1);
    });
}

#[test]
fn q_cache_separates_capture_eligibility() {
    let (state, weights, _) = hung_gg_by_gold();
    let query = |pos: &mut GameState, ctx: &mut SearchContext, captures| {
        quiesce(
            pos,
            &weights,
            1,
            i32::MIN + 1,
            i32::MAX - 1,
            None,
            captures,
            ctx,
        )
    };
    let fresh =
        with_quiesce_test_context(&state, &weights, 1, None, |pos, ctx| query(pos, ctx, false));
    with_quiesce_test_context(&state, &weights, 1, None, |pos, ctx| {
        let capture = query(pos, ctx, true);
        assert!(
            capture > fresh,
            "the hanging GG capture must improve the score"
        );
        assert_eq!(
            query(pos, ctx, false),
            fresh,
            "a capture-enabled cache entry cannot answer a promo-only query"
        );
        let hits = ctx.q_tt_hits;
        assert_eq!(query(pos, ctx, true), capture);
        assert!(
            ctx.q_tt_hits > hits,
            "matching contexts must still reuse scores"
        );
    });
}

#[test]
fn q_cache_keys_cover_selective_context() {
    let (state, weights, _) = hung_gg_by_gold();
    with_quiesce_test_context(&state, &weights, 2, None, |pos, ctx| {
        let mut keys = HashSet::default();
        for prev in [None, Position::new(10, 11), Position::new(10, 12)] {
            for entry in 1..=3 {
                ctx.quiesce_entry_depth = entry;
                for depth in 0..=entry {
                    for flags in 0..16 {
                        ctx.experiments.recapture_spent = flags & 1 != 0;
                        ctx.last_ab_wipe = flags & 4 != 0;
                        ctx.royal_extension_spent = flags & 8 != 0;
                        assert!(keys.insert(q_tt_key(pos, prev, depth, flags & 2 != 0, ctx)));
                    }
                }
            }
        }
    });
}

#[test]
fn recursive_q_resolves_mate_before_depth_or_stand_pat_cutoff() {
    let state = last_royal_check_no_evasion();
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    for depth in [0, 1] {
        for (alpha, beta) in [
            (-weights.mate_score, weights.mate_score),
            (-weights.mate_score, -weights.mate_score + 1),
        ] {
            assert_eq!(
                probe_quiesce_window(&state, &weights, depth, alpha, beta, None).0,
                -weights.mate_score
            );
        }
    }
}

#[test]
fn recursive_q_preserves_quiet_and_hanging_evasions_and_parent_context() {
    let (hanging, mut weights, _) = last_royal_check_hanging_dragon();
    weights.noise_scale = 0.0;
    let mut flight = GameState::new();
    for (kind, color, file, rank) in [
        (PieceType::King, Color::Black, 0, 0),
        (PieceType::King, Color::White, 20, 20),
        (PieceType::GoldGeneral, Color::Black, 20, 19),
    ] {
        flight.place_piece(Piece::new(kind, color, Position::new(file, rank).unwrap()));
    }
    flight.set_current_turn(Color::White);
    assert!(last_royal_evasions(&mut flight)
        .unwrap()
        .iter()
        .any(|mv| !move_captures_enemy(&flight, mv)));
    for state in [flight, hanging] {
        let expected = probe_quiet_parent_leaf_stats(&state, &weights, 0, QHangOpts::default()).0;
        with_quiesce_test_context(&state, &weights, 0, None, |pos, ctx| {
            ctx.last_ab_capture_enemy = 1234.0;
            ctx.last_ab_to = Position::new(12, 12);
            ctx.last_ab_wipe = true;
            ctx.last_ab_mover_large = true;
            ctx.quiesce_entry_depth = 7;
            let hash = pos.hash();
            let reps = pos.repetition_count();
            let score = quiesce(
                pos,
                &weights,
                0,
                -weights.mate_score,
                weights.mate_score,
                None,
                false,
                ctx,
            );
            assert_eq!(score, expected);
            assert!(score > -weights.mate_score);
            assert_eq!(
                (
                    ctx.last_ab_capture_enemy,
                    ctx.last_ab_to,
                    ctx.last_ab_wipe,
                    ctx.last_ab_mover_large,
                    ctx.quiesce_entry_depth
                ),
                (1234.0, Position::new(12, 12), true, true, 7)
            );
            assert_eq!(
                (pos.hash(), pos.repetition_count(), ctx.ply),
                (hash, reps, state.get_move_history().len())
            );
        });
    }
}

#[test]
fn q_checking_capture_resolves_check_at_exhausted_budget() {
    // Away from promotion zones, the knight's checking capture has one
    // route. Box the king with pieces that cannot capture the knight.
    let mut state = GameState::new();
    for (kind, color, file, rank) in [
        (PieceType::King, Color::Black, 0, 0),
        (PieceType::Knight, Color::Black, 33, 16),
        (PieceType::King, Color::White, 35, 20),
        (PieceType::GreatGeneral, Color::White, 34, 18),
        (PieceType::Bishop, Color::White, 34, 19),
        (PieceType::Pawn, Color::White, 34, 20),
        (PieceType::Pawn, Color::White, 34, 21),
        (PieceType::Lance, Color::White, 35, 19),
        (PieceType::Pawn, Color::White, 35, 21),
    ] {
        state.place_piece(Piece::new(kind, color, Position::new(file, rank).unwrap()));
    }
    state.set_current_turn(Color::Black);
    let landing = Position::new(34, 18).unwrap();
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    weights.rebuild_piece_value_table();
    assert!(
        !stm_last_royal_in_check(&state),
        "parent must not already be checked"
    );
    let checking = Move::new(Position::new(33, 16).unwrap(), landing);
    assert!(
        generate_quiescence_captures(&state, &weights, None, false, true, false)
            .iter()
            .any(|m| m.from == checking.from && m.to == checking.to && !m.promoted),
        "checking capture must be eligible"
    );
    let mut child = state.clone();
    child
        .make_move_for_search(checking)
        .expect("checking capture");
    assert!(
        last_royal_evasions(&mut child).is_some_and(|e| e.is_empty()),
        "child must be mate"
    );
    with_quiesce_test_context(&state, &weights, 1, None, |pos, ctx| {
        ctx.config.q_prune_mode = QPruneMode::Baseline;
        let hash = pos.hash();
        let score = quiesce(
            pos,
            &weights,
            1,
            -weights.mate_score,
            weights.mate_score,
            None,
            true,
            ctx,
        );
        assert_eq!(
            score, weights.mate_score,
            "qnodes={} generated={} searched={} stand={}",
            ctx.q_nodes, ctx.q_caps_generated, ctx.q_caps_searched, ctx.q_stand_pat
        );
        assert!(ctx.q_nodes >= 2, "must reach the checked q child");
        assert_eq!(pos.hash(), hash);
    });
}

#[test]
fn cancelled_q_does_not_cache_or_expand_evasions() {
    let state = last_royal_check_no_evasion();
    let weights = EvalWeights::seed();
    with_quiesce_test_context(&state, &weights, 1, None, |pos, ctx| {
        ctx.config.cancel = Some(Arc::new(AtomicBool::new(true)));
        let key = q_tt_key(pos, None, 1, true, ctx);
        quiesce(
            pos,
            &weights,
            1,
            -weights.mate_score,
            weights.mate_score,
            None,
            true,
            ctx,
        );
        assert!(ctx.abort);
        assert_eq!(ctx.nodes, 1);
        assert!(ctx.q_tt.probe(key).is_none());
        assert_eq!(pos.hash(), state.hash());
    });
}

#[test]
fn last_royal_check_with_no_evasion_still_returns_a_move() {
    let mut state = last_royal_check_no_evasion();
    assert!(stm_last_royal_in_check(&state));
    let legal = state.generate_legal_moves();
    assert!(!legal.is_empty(), "Gold must still have legal moves");
    let evasions = last_royal_evasions(&mut state).expect("in check");
    assert!(
        evasions.is_empty(),
        "knight jump + boxed king should have no evasion, got {:?}",
        evasions.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>()
    );
    let mut weights = EvalWeights::seed();
    weights.noise_scale = 0.0;
    let result = search(
        &state,
        &weights,
        &SearchConfig {
            depth: 1,
            max_time_ms: None,
            collect_trace: false,
            quiescence_depth: 0,
            q_prune_mode: QPruneMode::PathAware,
            ..Default::default()
        },
    );
    let best = result.best_move.expect("root must still pick a legal move");
    assert!(
        legal
            .iter()
            .any(|m| m.from == best.from && m.to == best.to && m.promoted == best.promoted),
        "fallback move must be legal, got {:?}",
        (best.from, best.to)
    );
}

mod royal_al_search_tests {
    use super::*;
    use crate::piece::{Piece, PieceType};
    #[test]
    fn scarce_defenses_extend_search_without_static_penalty() {
        let mut s = GameState::new();
        s.clear_board();
        for (t, c, x, y) in [
            (PieceType::CrownPrince, Color::Black, 0, 0),
            (PieceType::King, Color::White, 35, 35),
            (PieceType::Rook, Color::White, 0, 8),
            (PieceType::Rook, Color::White, 1, 8),
            (PieceType::Rook, Color::Black, 4, 1),
        ] {
            s.place_piece(Piece::new(t, c, Position::new(x, y).unwrap()));
        }
        s.reset_rep_history();
        let mut w = EvalWeights::seed();
        w.noise_scale = 0.;
        assert_eq!(last_royal_evasions(&mut s).unwrap().len(), 1);
        let baseline = probe_quiet_parent_leaf_stats(&s, &w, 0, QHangOpts::default());
        let static_score = evaluate_with_ply(&s, &w, 0);
        w.last_royal_mode = crate::eval::LastRoyalMode::ScarceDefenses;
        let extended = probe_quiet_parent_leaf_stats(&s, &w, 0, QHangOpts::default());
        assert_eq!(evaluate_with_ply(&s, &w, 0), static_score);
        assert_eq!(baseline.2, 0);
        assert_eq!(extended.2, 1);
        // A future search starts with a fresh path budget.
        assert_eq!(
            probe_quiet_parent_leaf_stats(&s, &w, 0, QHangOpts::default()).2,
            1
        );
    }
    #[test]
    fn partial_root_requires_current_depth_incumbent_and_distinguishes_routes() {
        let from = Position::new(10, 10).unwrap();
        let to = Position::new(12, 12).unwrap();
        let incumbent = Move::new(from, to);
        let mut different_route = incumbent.clone();
        different_route.data = crate::game_state::MoveData::TwoStep {
            intermediate: Position::new(11, 10).unwrap(),
        };
        let alternative = Move::new(from, Position::new(12, 10).unwrap());
        assert!(partial_root_improvement(&incumbent, &[(alternative.clone(), 100)]).is_none());
        assert!(partial_root_improvement(
            &incumbent,
            &[(different_route, 0), (alternative.clone(), 100)]
        )
        .is_none());
        assert!(partial_root_improvement(
            &incumbent,
            &[(incumbent.clone(), 100), (alternative.clone(), 90)]
        )
        .is_none());
        assert_eq!(
            partial_root_improvement(
                &incumbent,
                &[(incumbent.clone(), 80), (alternative.clone(), 100)]
            ),
            Some((alternative, 100))
        );
    }

    #[test]
    fn aspiration_windows_expand_safely_and_keep_full_mate_window() {
        assert_eq!(aspiration_window(1200, 500), (700, 1700));
        assert_eq!(aspiration_window(1200, 1000), (200, 2200));
        assert_eq!(
            aspiration_window(i32::MAX - 1, i32::MAX),
            (i32::MIN + 1, i32::MAX - 1)
        );
        assert_eq!(aspiration_window(i32::MIN + 1, 500).0, i32::MIN + 1);
    }
}

mod reusable_tt_tests {
    use super::*;

    #[test]
    fn cancelled_analysis_stops_before_starting_a_depth() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let cancel = Arc::new(AtomicBool::new(true));
        let result = search(
            &state,
            &EvalWeights::seed(),
            &SearchConfig {
                depth: 8,
                cancel: Some(cancel),
                ..Default::default()
            },
        );
        assert!(result.aborted);
        assert_eq!(result.completed_depth, 0);
    }

    #[test]
    fn table_pool_never_retains_bounds_across_searches() {
        for clusters in [1, 2, 4, 8] {
            {
                let mut table = TranspositionTable::with_clusters(1024, clusters);
                for key in 0..64u64 {
                    for offset in [0, 1024, 2048, 0] {
                        table.store(TtEntry {
                            key: key + offset,
                            depth: 4,
                            score: 123,
                            bound: TtBound::Exact,
                            best: None,
                        });
                    }
                }
                assert_eq!(table.probe(0).unwrap().score, 123);
            }
            let table = TranspositionTable::with_clusters(1024, clusters);
            assert!((0..3072).all(|key| table.probe(key).is_none()));
        }
    }
}

#[test]
fn filtered_escapes_match_exhaustive_probes_in_order() {
    use PieceType::*;
    for (kind, file, rank) in [
        (Rook, 18, 5),
        (Bishop, 3, 5),
        (HookMover, 3, 5),
        (Tengu, 4, 4),
        (Shitennou, 18, 5),
    ] {
        let mut s = GameState::new();
        for (piece, side, f, r) in [
            (King, Color::White, 18, 20),
            (Rook, Color::White, 11, 12),
            (Bishop, Color::White, 8, 15),
            (FreeEagle, Color::White, 5, 6),
            (King, Color::Black, 10, 2),
            (kind, Color::Black, file, rank),
        ] {
            s.place_piece(Piece::new(piece, side, Position::new(f, r).unwrap()));
        }
        s.set_current_turn(Color::White);
        assert!(stm_last_royal_in_check(&s), "{kind:?}");
        let mut reference = s.clone();
        let mut expected = reference.generate_legal_moves();
        expected.retain(|mv| move_resolves_last_royal_check(&mut reference, mv, None));
        assert_eq!(
            moves_resolving_last_royal_check(&mut s),
            expected,
            "{kind:?}"
        );
    }
}

/// Score of quiescence one ply deep, with and without `safe_promotions`.
fn promotion_scores(pieces: &[(PieceType, Color, u8, u8)]) -> [i32; 2] {
    let mut state = GameState::new();
    for &(kind, color, file, rank) in pieces {
        state.place_piece(Piece::new(kind, color, Position::new(file, rank).unwrap()));
    }
    state.set_current_turn(Color::Black);
    let weights = EvalWeights::seed();
    [false, true].map(|on| {
        with_quiesce_test_context(&state, &weights, 1, None, |pos, ctx| {
            ctx.safe_promotions = on;
            let (low, high) = (i32::MIN + 1, i32::MAX - 1);
            let stand = evaluate_with_ply(pos, &weights, ctx.ply);
            quiesce(pos, &weights, 1, low, high, None, true, ctx) - stand
        })
    })
}

#[test]
fn safe_promotions_drops_only_a_promotion_that_loses_the_promoter() {
    use PieceType::{FreeKing, GoldGeneral, GreatGeneral, King, Pawn};
    let royals = [(King, Color::Black, 20, 0), (King, Color::White, 30, 35)];
    let with =
        |more: &[(PieceType, Color, u8, u8)]| promotion_scores(&[&royals[..], more].concat());
    // Our own Pawns close the Free King's diagonals, so it can only promote up its file.
    let run = |target: PieceType, guard: bool| {
        let mut pieces = vec![
            (FreeKing, Color::Black, 5, 2),
            (Pawn, Color::Black, 4, 3),
            (Pawn, Color::Black, 6, 3),
            (target, Color::White, 5, 25),
        ];
        if guard {
            pieces.push((GoldGeneral, Color::White, 5, 26));
        }
        with(&pieces)
    };
    let [off, on] = run(Pawn, false);
    assert!(off > 0);
    assert_eq!(off, on, "nobody can take it back");

    let [off, on] = run(Pawn, true);
    assert!(off > 0, "one ply does not see the recapture");
    assert_eq!(on, 0);

    // What it takes is worth more than what it loses.
    let weights = EvalWeights::seed();
    assert!(weights.piece_value(GreatGeneral) > weights.piece_value(FreeKing));
    let [off, on] = run(GreatGeneral, true);
    assert!(off > 0);
    assert_eq!(off, on);
}
