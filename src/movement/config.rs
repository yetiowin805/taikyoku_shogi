pub(crate) mod legacy;
use crate::movement::pieces;
use crate::movement::types::MovementCapability;
use crate::piece::{Piece, PieceType};
use crate::position::Position;
use std::sync::OnceLock;

/// Movement configuration for a piece type
/// Contains a list of movement capabilities that the piece can use
#[derive(Debug, Clone)]
pub struct MovementConfig {
    pub capabilities: Vec<MovementCapability>,
}

impl MovementConfig {
    pub fn new(capabilities: Vec<MovementCapability>) -> MovementConfig {
        MovementConfig { capabilities }
    }

    /// Whether a legal single-leg move uses a capturing ray in this direction.
    /// Having a capturing capability elsewhere does not make the piece's other
    /// moves sweeps: e.g. a Vice General's orthogonal jump leaves its midpoint.
    /// This classifies the route; callers still validate reach and blockers.
    pub fn uses_capturing_range(piece: &Piece, from: Position, to: Position) -> bool {
        let dirs = crate::attack_utils::capturing_range_directions(piece);
        dirs != 0
            && crate::attack_utils::get_direction_toward(from, to)
                .is_some_and(|dir| dirs & dir.to_bit() != 0)
    }

    /// Get movement config for a piece. Three pieces move differently once promoted.
    pub fn for_piece(piece: &Piece) -> &'static MovementConfig {
        static RAIN_DRAGON: OnceLock<MovementConfig> = OnceLock::new();
        static CLOUD_EAGLE: OnceLock<MovementConfig> = OnceLock::new();
        static WHALE: OnceLock<MovementConfig> = OnceLock::new();
        match piece.piece_type {
            PieceType::RainDragon if piece.is_promoted => {
                RAIN_DRAGON.get_or_init(|| Self::new(pieces::promoted_rain_dragon()))
            }
            PieceType::CloudEagle if piece.is_promoted => {
                CLOUD_EAGLE.get_or_init(|| Self::new(pieces::promoted_cloud_eagle()))
            }
            // One promoted from Silver Rabbit moves like the starting piece.
            PieceType::Whale if piece.base_piece_type == Some(PieceType::ReverseChariot) => {
                WHALE.get_or_init(|| Self::new(pieces::promoted_whale()))
            }
            other => Self::for_piece_type(other),
        }
    }

    /// Get movement config for a piece type (lock-free, no clone).
    pub fn for_piece_type(piece_type: PieceType) -> &'static MovementConfig {
        static CACHE: [OnceLock<MovementConfig>; PieceType::COUNT] =
            [const { OnceLock::new() }; PieceType::COUNT];
        CACHE[piece_type as usize].get_or_init(|| Self::new(pieces::moves(piece_type)))
    }
}

#[cfg(test)]
mod corrected_rule_tests {
    use super::*;
    use crate::board::Board;
    use crate::movement::MovementGenerator;
    use crate::piece::{Color, Piece};
    use crate::position::Position;

    /// Landings on an 11x11 window seen from the mover's side, forward at the top.
    /// `#` marks the piece, `o` a landing, `.` none.
    fn diagram(piece: Piece, blockers: &[(i8, i8, Color)]) -> Vec<String> {
        let sign = if piece.color == Color::Black { 1 } else { -1 };
        let at = |x: i8, y: i8| piece.position.offset(sign * x, sign * y).unwrap();
        let mut board = Board::new();
        board.place_piece(piece);
        for &(x, y, color) in blockers {
            board.place_piece(Piece::new(PieceType::Pawn, color, at(x, y)));
        }
        let config = MovementConfig::for_piece(&piece);
        let landings = MovementGenerator::generate_targets(&piece, &board, &config.capabilities);
        (-5..=5i8)
            .rev()
            .map(|y| {
                (-5..=5i8)
                    .map(|x| match (x, y) {
                        (0, 0) => '#',
                        _ if landings.contains(&at(x, y)) => 'o',
                        _ => '.',
                    })
                    .collect()
            })
            .collect()
    }

    fn center() -> Position {
        Position::new(17, 17).unwrap()
    }

    #[test]
    fn corrected_pieces_move_as_agreed_on_an_empty_board() {
        use PieceType::*;
        let all = "o....o....o .o...o...o. ..o..o..o.. ...o.o.o... ....ooo.... ooooo#ooooo";
        let cases = [
            (RoaringDog, format!("{all} ....ooo.... ...o.o.o... ..o..o..o.. .....o..... .....o.....")),
            (MountainHawk, format!("{all} ....ooo.... ...o.o.o... .....o..... .....o..... .....o.....")),
            (Cavalier, format!("{all} .....o..... .....o..... .....o..... .....o..... .....o.....")),
            (StrongBear, format!("{all} ....ooo.... ...o.o.o... ..o.....o.. .o.......o. o.........o")),
            (GreatMaster, format!("{all} ....ooo.... ...o.o.o... ..o..o..o.. .o...o...o. o....o....o")),
            (KingOfTeachings, format!("{all} ....ooo.... ...o.o.o... ..o..o..o.. .o...o...o. o....o....o")),
            (FreeBird, format!("{all} ....ooo.... ...o.o.o... ..o..o..o.. .....o..... .....o.....")),
            (GoldBird, "o....o....o .o...o...o. ..o..o..o.. ...o.o.o... ....ooo.... ..ooo#ooo.. ....ooo.... ...o.o.o... ..o..o..o.. .....o..... .....o.....".into()),
            (GreatElephant, ".....o..... .....o..... ..o..o..o.. ...o.o.o... ....ooo.... ooooo#ooooo ....ooo.... ...o.o.o... ..o..o..o.. .o...o...o. o....o....o".into()),
            (FlyingChicken, "........... ........... ........... ........... ....o.o.... ....o#o.... ........... ........... ........... ........... ...........".into()),
            (RaidingHawk, ".....o..... .....o..... .....o..... .....o..... ....ooo.... ....o#o.... ........... ........... ........... ........... ...........".into()),
            (WhiteTiger, "o.......... .o......... ..o........ ...o.o..... ....oo..... ooooo#ooooo .....o..... .....o..... ........... ........... ...........".into()),
            (DivineTiger, "o....o..... .o...o..... ..o..o..... ...o.o..... ....oo..... ooooo#ooooo .....o..... .....o..... ........... ........... ...........".into()),
            (SquareMover, ".....o..... .....o..... .....o..... .....o..... .....o..... ooooo#ooooo .....o..... .....o..... .....o..... .....o..... .....o.....".into()),
        ];
        for (kind, expected) in cases {
            for color in [Color::Black, Color::White] {
                let rows = diagram(Piece::new(kind, color, center()), &[]);
                assert_eq!(rows.join(" "), expected, "{kind:?} {color:?}");
            }
        }
    }

    #[test]
    fn exact_jumps_clear_a_full_ring_of_blockers() {
        use PieceType::*;
        for color in [Color::Black, Color::White] {
            let ring: Vec<_> = crate::movement::direction::Direction::ALL
                .iter()
                .map(|d| d.to_offset())
                .map(|(x, y)| (x, y, color))
                .collect();
            for (kind, expected) in [
                (
                    RoaringDog,
                    vec!["..o..o..o..", "..o..#..o..", ".....o....."],
                ),
                (GreatMaster, vec!["..o..o..o.."]),
                (MountainHawk, vec![".....o....."]),
            ] {
                let mut rows = diagram(Piece::new(kind, color, center()), &ring);
                rows.retain(|row| row.contains('o'));
                assert_eq!(rows, expected, "{kind:?} {color:?}");
            }
        }
    }

    /// A limited jumper passes over three pieces of either color, may capture
    /// the fourth, and never goes past it.
    #[test]
    fn limited_jumpers_stop_at_the_fourth_piece() {
        use PieceType::*;
        for (kind, x, y) in [
            (GreatElephant, 0, 1),
            (GreatElephant, 1, -1),
            (GoldBird, 1, 1),
            (FreeBird, -1, 1),
            (KingOfTeachings, 0, -1),
        ] {
            for color in [Color::Black, Color::White] {
                let sign = if color == Color::Black { 1 } else { -1 };
                let enemy = color.opposite();
                let piece = Piece::new(kind, color, center());
                let caps = &MovementConfig::for_piece(&piece).capabilities;
                let at = |n: i8| center().offset(sign * x * n, sign * y * n).unwrap();
                for fourth in [color, enemy] {
                    let mut board = Board::new();
                    board.place_piece(piece);
                    for (n, owner) in [(1, color), (4, enemy), (6, color), (9, fourth)] {
                        board.place_piece(Piece::new(Pawn, owner, at(n)));
                    }
                    let landings = MovementGenerator::generate_targets(&piece, &board, caps);
                    for n in 1..=12 {
                        let expected = match n {
                            1 | 6 => false,
                            9 => fourth == enemy,
                            _ => n < 9,
                        };
                        assert_eq!(
                            landings.contains(&at(n)),
                            expected,
                            "{kind:?} {color:?} {n}"
                        );
                        assert_eq!(
                            MovementGenerator::can_reach_target(&piece, &board, caps, at(n)),
                            expected,
                            "{kind:?} {color:?} {n}"
                        );
                    }
                    assert_eq!(
                        board.is_position_attacked_by_color(at(9), color),
                        fourth == enemy
                    );
                    assert!(!board.is_position_attacked_by_color(at(11), color));
                }
            }
        }
    }

    #[test]
    fn promoted_cloud_eagle_has_shorter_diagonals() {
        let forward_diagonal = Position::new(20, 20).unwrap();
        let mut promoted = Piece::new(PieceType::OwlMover, Color::Black, center());
        promoted.promote();
        for (piece, expected) in [
            (
                Piece::new(PieceType::CloudEagle, Color::Black, center()),
                true,
            ),
            (promoted, false),
        ] {
            assert_eq!(piece.piece_type, PieceType::CloudEagle);
            let mut board = Board::new();
            board.place_piece(piece);
            assert_eq!(
                board.is_position_attacked_by_color(forward_diagonal, Color::Black),
                expected
            );
        }
    }
}
