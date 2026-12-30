//! The Free Eagle's special move.
//!
//! The eagle makes one or more legs along a single line, forward or back. The
//! legs add up to at most 3 squares, or 4 on a forward diagonal, and each leg
//! is shorter than that total. It captures where it lands and jumps over
//! everything else, friend or enemy. Returning to the origin ends the move,
//! and passes the turn if nothing was captured, as a Lion can.

use crate::move_simulation::BoardLike;
use crate::movement::direction::Direction;
use crate::piece::{Color, Piece};
use crate::position::Position;
use std::sync::OnceLock;

/// Total length of the legs on a forward diagonal, and in other directions.
pub(crate) const LIMITS: [u8; 2] = [4, 3];

const MAX_LIMIT: usize = 4;

/// The distance from the origin at each landing.
type Walk = Vec<u8>;

/// All walks allowed by a total length of `limit`, fewest landings first.
fn walks(limit: u8) -> &'static [Walk] {
    fn extend(walk: &mut Walk, left: u8, limit: u8, all: &mut Vec<Walk>) {
        let at = walk.last().copied().unwrap_or(0);
        for to in 0..=limit {
            let leg = to.abs_diff(at);
            if leg == 0 || leg > left || leg >= limit {
                continue;
            }
            walk.push(to);
            all.push(walk.clone());
            if to != 0 {
                extend(walk, left - leg, limit, all);
            }
            walk.pop();
        }
    }
    static TABLES: OnceLock<[Vec<Walk>; MAX_LIMIT + 1]> = OnceLock::new();
    &TABLES.get_or_init(|| {
        std::array::from_fn(|limit| {
            let mut all = Vec::new();
            extend(&mut Vec::new(), limit as u8, limit as u8, &mut all);
            all.sort_by_key(Vec::len);
            all
        })
    })[usize::from(limit)]
}

fn limit_toward(direction: Direction, color: Color, [forward_diagonal, other]: [u8; 2]) -> u8 {
    let (df, dr) = direction.to_offset();
    let forward = if color == Color::Black { 1 } else { -1 };
    if df != 0 && dr == forward {
        forward_diagonal
    } else {
        other
    }
}

pub(crate) struct Route {
    from: Position,
    step: (i8, i8),
    walk: &'static [u8],
    pub(crate) to: Position,
    pub(crate) captures: bool,
    /// An ordinary slide has the same result.
    pub(crate) plain_slide: bool,
}

impl Route {
    /// Every landing in order, without the origin.
    pub(crate) fn landings(&self) -> impl Iterator<Item = Position> + '_ {
        self.walk.iter().map(|&distance| {
            square_at(self.from, self.step, distance).expect("landings are on the board")
        })
    }
}

fn square_at(from: Position, (df, dr): (i8, i8), distance: u8) -> Option<Position> {
    from.offset(df * distance as i8, dr * distance as i8)
}

/// Visit one route, with the fewest landings, for each combination of
/// destination and captured pieces. Passing the turn is one combination.
pub(crate) fn visit_routes<B: BoardLike>(
    piece: &Piece,
    board: &B,
    limits: [u8; 2],
    mut visit: impl FnMut(Route),
) {
    let mut passed = false;
    for direction in Direction::ALL {
        let step = direction.to_offset();
        let limit = limit_toward(direction, piece.color, limits);
        // Bit n stands for the square at distance n.
        let (mut enemies, mut closed) = (0u8, 0u8);
        for distance in 1..=limit {
            match square_at(piece.position, step, distance).map(|to| board.get_piece(to)) {
                Some(None) => {}
                Some(Some(other)) if other.color != piece.color => enemies |= 1 << distance,
                _ => closed |= 1 << distance,
            }
        }
        // By destination, the sets of captured squares already visited.
        let mut seen = [0u32; MAX_LIMIT + 1];
        for walk in walks(limit) {
            let landed = walk
                .iter()
                .fold(0u8, |bits, &distance| bits | 1 << distance);
            let captured = landed & enemies;
            let to = walk[walk.len() - 1];
            let result = 1u32 << (captured >> 1);
            let pass = to == 0 && captured == 0;
            if landed & closed != 0 || seen[usize::from(to)] & result != 0 || (pass && passed) {
                continue;
            }
            passed |= pass;
            seen[usize::from(to)] |= result;
            let before = (1u8 << to).wrapping_sub(2);
            visit(Route {
                from: piece.position,
                step,
                walk,
                to: square_at(piece.position, step, to).expect("landings are on the board"),
                captures: captured != 0,
                plain_slide: to != 0
                    && (enemies | closed) & before == 0
                    && captured == enemies & (1 << to),
            });
        }
    }
}

/// Whether some route ends on `target`, other than the origin.
pub(crate) fn reaches<B: BoardLike>(
    piece: &Piece,
    board: &B,
    limits: [u8; 2],
    target: Position,
) -> bool {
    let Some(direction) = crate::attack_utils::get_direction_toward(piece.position, target) else {
        return false;
    };
    let limit = limit_toward(direction, piece.color, limits);
    let distance = distance(piece.position, target);
    let open = |square| {
        board
            .get_piece(square)
            .is_none_or(|other| other.color != piece.color)
    };
    // One leg reaches every square but the last, which needs a stop on the way.
    distance <= limit
        && open(target)
        && (distance < limit
            || (1..limit)
                .filter_map(|n| square_at(piece.position, direction.to_offset(), n))
                .any(open))
}

/// Whether `path`, which starts with the origin, is an allowed route.
pub(crate) fn is_route<B: BoardLike>(
    piece: &Piece,
    board: &B,
    limits: [u8; 2],
    path: &[Position],
) -> bool {
    let [from, first, ..] = path else {
        return false;
    };
    let Some(direction) = crate::attack_utils::get_direction_toward(*from, *first) else {
        return false;
    };
    let step = direction.to_offset();
    let open = |square: &Position| {
        square == from
            || board
                .get_piece(*square)
                .is_none_or(|other| other.color != piece.color)
    };
    *from == piece.position
        && walks(limit_toward(direction, piece.color, limits))
            .iter()
            .any(|walk| {
                walk.len() == path.len() - 1
                    && walk
                        .iter()
                        .zip(&path[1..])
                        .all(|(&n, square)| square_at(*from, step, n) == Some(*square))
            })
        && path[1..].iter().all(open)
}

fn distance(a: Position, b: Position) -> u8 {
    a.file().abs_diff(b.file()).max(a.rank().abs_diff(b.rank()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::piece::PieceType;

    fn setup(color: Color, line: &str, step: (i8, i8)) -> (Piece, Board) {
        let eagle = Piece::new(PieceType::FreeEagle, color, Position::new(18, 18).unwrap());
        let mut board = Board::new();
        board.place_piece(eagle);
        for (n, mark) in (1..).zip(line.chars()) {
            let owner = match mark {
                'f' => color,
                'x' => color.opposite(),
                _ => continue,
            };
            let square = square_at(eagle.position, step, n).unwrap();
            board.place_piece(Piece::new(PieceType::Pawn, owner, square));
        }
        (eagle, board)
    }

    /// Results along one line: the final distance, then `x` and the distances
    /// of the captured pieces.
    fn results(color: Color, line: &str, step: (i8, i8)) -> String {
        let (eagle, board) = setup(color, line, step);
        let mut all = Vec::new();
        visit_routes(&eagle, &board, LIMITS, |route| {
            let pass = route.to == eagle.position && !route.captures;
            if route.step != step || pass {
                return;
            }
            let mut taken: Vec<u8> = route
                .landings()
                .filter(|&square| square != eagle.position && board.get_piece(square).is_some())
                .map(|square| distance(eagle.position, square))
                .collect();
            taken.sort();
            taken.dedup();
            assert_eq!(route.captures, !taken.is_empty());
            let taken: String = taken.iter().map(u8::to_string).collect();
            let mark = if taken.is_empty() { "" } else { "x" };
            all.push(format!(
                "{}{mark}{taken}",
                distance(eagle.position, route.to)
            ));
        });
        all.sort();
        let count = all.len();
        all.dedup();
        assert_eq!(all.len(), count, "{line}: a result was visited twice");
        all.join(" ")
    }

    /// The expected lists come from Shogitter's engine. `f` is a friend and
    /// `x` an enemy, starting next to the eagle.
    #[test]
    fn routes_follow_the_shogitter_rule() {
        let sideways = [
            ("....", "1 2 3"),
            ("f...", "2 3"),
            ("ff..", ""),
            (".f..", "1 3"),
            ("x...", "0x1 1x1 2 2x1 3 3x1"),
            (".x..", "1 1x2 2x2 3 3x2"),
            ("fx..", "2x2 3x2"),
            ("xx..", "0x1 1x1 1x12 2x12 2x2 3x1 3x12 3x2"),
            ("xxx.", "0x1 1x1 1x12 2x12 2x2 3x123 3x13 3x23"),
        ];
        let forward_diagonal = [
            ("f....", "2 3 4"),
            ("ff...", "3 4"),
            ("fff..", ""),
            ("fx...", "0x2 2x2 3 3x2 4 4x2"),
            ("..x..", "1 2 2x3 3x3 4 4x3"),
            (
                "xxxx.",
                "0x1 0x12 0x2 1x1 1x12 2x12 2x123 2x2 2x23 3x123 3x13 3x23 3x3 \
                 4x1234 4x124 4x134 4x14 4x234 4x24 4x34",
            ),
        ];
        for (color, forward) in [(Color::Black, 1), (Color::White, -1)] {
            for (line, expected) in sideways {
                for step in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -forward)] {
                    assert_eq!(results(color, line, step), expected, "{color:?} {line}");
                }
            }
            for (line, expected) in forward_diagonal {
                for step in [(1, forward), (-1, forward)] {
                    assert_eq!(results(color, line, step), expected, "{color:?} {line}");
                }
            }
        }
    }

    #[test]
    fn the_eagle_can_pass_once_if_it_can_leave_its_square() {
        let passes = |friends: &[(i8, i8)]| {
            let (eagle, mut board) = setup(Color::Black, "", (0, 1));
            for &(df, dr) in friends {
                let square = eagle.position.offset(df, dr).unwrap();
                board.place_piece(Piece::new(PieceType::Pawn, Color::Black, square));
            }
            let mut count = 0;
            visit_routes(&eagle, &board, LIMITS, |route| {
                count += usize::from(route.to == eagle.position && !route.captures);
            });
            count
        };
        let mut around: Vec<_> = Direction::ALL.iter().map(|d| d.to_offset()).collect();
        assert_eq!(passes(&[]), 1);
        // Only on a forward diagonal is there time to come back from two away.
        assert_eq!(passes(&around), 1);
        around.extend([(2, 2), (-2, 2)]);
        assert_eq!(passes(&around), 0);
    }

    #[test]
    fn probes_agree_with_the_visited_routes() {
        for color in [Color::Black, Color::White] {
            for direction in Direction::ALL {
                let step = direction.to_offset();
                for pattern in 0..3u32.pow(4) {
                    let line: String = (0..4)
                        .map(|n| ['.', 'f', 'x'][(pattern / 3u32.pow(n) % 3) as usize])
                        .collect();
                    let (eagle, board) = setup(color, &line, step);
                    let mut reached = Vec::new();
                    visit_routes(&eagle, &board, LIMITS, |route| {
                        let mut path = vec![eagle.position];
                        path.extend(route.landings());
                        assert!(is_route(&eagle, &board, LIMITS, &path), "{line} {path:?}");
                        reached.push(route.to);
                    });
                    for index in 0..1296 {
                        let to = Position::from_index(index).unwrap();
                        assert_eq!(
                            reaches(&eagle, &board, LIMITS, to),
                            to != eagle.position && reached.contains(&to),
                            "{color:?} {line} {to:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn explicit_routes_outside_the_rule_are_refused() {
        let (eagle, board) = setup(Color::Black, ".x", (1, 0));
        let allowed = |stops: &[i8]| {
            let path: Vec<_> = [0]
                .iter()
                .chain(stops)
                .map(|&n| eagle.position.offset(n, 0).unwrap())
                .collect();
            is_route(&eagle, &board, LIMITS, &path)
        };
        // The same result may be spelled out square by square.
        assert!(allowed(&[1, 2, 3]) && allowed(&[1, 3]) && allowed(&[2, 1]));
        // Too long, a leg of the full length, on past the origin, no legs.
        for stops in [&[1, 2, 3, 2][..], &[4], &[3], &[1, 0, 1], &[1, -1], &[]] {
            assert!(!allowed(stops), "{stops:?}");
        }
    }
}
