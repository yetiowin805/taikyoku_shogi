#[cfg(test)]
use crate::board::Board;
use crate::position::Position;

/// True for two nonzero legs meeting at a right angle. Magnitudes may differ.
pub fn is_perpendicular_turn(from: Position, via: Position, to: Position) -> bool {
    let first = (
        i16::from(via.file()) - i16::from(from.file()),
        i16::from(via.rank()) - i16::from(from.rank()),
    );
    let second = (
        i16::from(to.file()) - i16::from(via.file()),
        i16::from(to.rank()) - i16::from(via.rank()),
    );
    first != (0, 0) && second != (0, 0) && first.0 * second.0 + first.1 * second.1 == 0
}

/// Return the squares after the origin, through the destination. For an
/// off-ray pair, preserve the historical walk up to the shorter component.
pub fn get_path_positions(from: Position, to: Position) -> Vec<Position> {
    path_positions(from, to).collect()
}

pub fn path_positions(from: Position, to: Position) -> impl Iterator<Item = Position> {
    let df = to.file() as i8 - from.file() as i8;
    let dr = to.rank() as i8 - from.rank() as i8;
    let steps = if df == 0 || dr == 0 {
        df.abs().max(dr.abs())
    } else {
        df.abs().min(dr.abs())
    };
    let (dx, dy) = (df.signum(), dr.signum());
    (1..=steps).map(move |n| {
        from.offset(dx * n, dy * n)
            .expect("steps stay between endpoints")
    })
}

/// Check only the interior squares of an orthogonal or diagonal ray.
pub fn is_path_clear_for_boardlike<B: crate::move_simulation::BoardLike>(
    board: &B,
    from: Position,
    to: Position,
) -> bool {
    let df = from.file().abs_diff(to.file());
    let dr = from.rank().abs_diff(to.rank());
    if df != 0 && dr != 0 && df != dr {
        return false;
    }
    clear_interior(board, from, to)
}

pub fn is_diagonal_path_clear_for_boardlike<B: crate::move_simulation::BoardLike>(
    board: &B,
    from: Position,
    to: Position,
) -> bool {
    from.file().abs_diff(to.file()) == from.rank().abs_diff(to.rank())
        && clear_interior(board, from, to)
}

pub fn is_orthogonal_path_clear_for_boardlike<B: crate::move_simulation::BoardLike>(
    board: &B,
    from: Position,
    to: Position,
) -> bool {
    ((from.file() == to.file()) ^ (from.rank() == to.rank())) && clear_interior(board, from, to)
}

/// Callers pass aligned squares. Equal squares have no interior.
#[inline]
fn clear_interior<B: crate::move_simulation::BoardLike>(
    board: &B,
    from: Position,
    to: Position,
) -> bool {
    crate::attack_utils::get_direction_toward(from, to).is_none_or(|direction| {
        let steps = from
            .file()
            .abs_diff(to.file())
            .max(from.rank().abs_diff(to.rank()));
        board
            .blocker_distance(from, direction)
            .is_none_or(|distance| distance >= steps)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::{Color, Piece, PieceType};

    fn p(file: u8, rank: u8) -> Position {
        Position::new(file, rank).unwrap()
    }

    #[test]
    fn path_uses_unit_steps_and_stops_on_the_shorter_axis() {
        let from = p(3, 3);
        for (to, expected) in [
            (from, vec![]),
            (p(4, 3), vec![p(4, 3)]),
            (p(1, 3), vec![p(2, 3), p(1, 3)]),
            (p(3, 5), vec![p(3, 4), p(3, 5)]),
            (p(5, 1), vec![p(4, 2), p(5, 1)]),
            (p(8, 1), vec![p(4, 2), p(5, 1)]),
            (p(1, 9), vec![p(2, 4), p(1, 5)]),
        ] {
            assert_eq!(get_path_positions(from, to), expected, "{to:?}");
        }
    }

    #[test]
    fn clearance_obeys_geometry_and_ignores_both_endpoints() {
        let from = p(3, 3);
        let mut board = Board::new();
        for square in [from, p(1, 3), p(3, 5), p(5, 1)] {
            board.place_piece(Piece::new(PieceType::Pawn, Color::Black, square));
        }
        for (to, any, diagonal, orthogonal) in [
            (from, true, true, false),
            (p(1, 3), true, false, true),
            (p(3, 5), true, false, true),
            (p(5, 1), true, true, false),
            (p(0, 3), false, false, false),
            (p(3, 6), false, false, false),
            (p(6, 0), false, false, false),
            (p(5, 4), false, false, false),
        ] {
            assert_eq!(is_path_clear_for_boardlike(&board, from, to), any, "{to:?}");
            assert_eq!(
                is_diagonal_path_clear_for_boardlike(&board, from, to),
                diagonal,
                "{to:?}"
            );
            assert_eq!(
                is_orthogonal_path_clear_for_boardlike(&board, from, to),
                orthogonal,
                "{to:?}"
            );
        }
    }
}
