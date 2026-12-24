use crate::attack_utils::get_direction_toward;
use crate::board::Board;
use crate::game_state::Move;
use crate::movement::direction::Direction;
use crate::movement::MovementConfig;
use crate::path_utils;
use crate::piece::{Color, Piece, PieceType};
use crate::position::Position;

/// Represents changes made by a single move
/// This structured representation enables efficient move simulation without cloning the board
#[derive(Clone, Debug, Default)]
pub struct MoveDelta {
    /// Piece that moved: (from_position, to_position, original_piece)
    /// None if no piece moved (e.g., only captures)
    pub piece_moved: Option<(Position, Position, Piece)>,

    /// Pieces removed along path (for capturing range moves)
    /// Vec of (position, removed_piece)
    pub pieces_removed: Vec<(Position, Piece)>,

    /// Promotion: (position, old_piece_type, new_piece_type)
    /// None if no promotion occurred
    pub piece_promoted: Option<(Position, PieceType, PieceType)>,
}

impl MoveDelta {
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if delta is empty (no changes)
    pub fn is_empty(&self) -> bool {
        self.piece_moved.is_none()
            && self.pieces_removed.is_empty()
            && self.piece_promoted.is_none()
    }

    /// Get all positions affected by this delta
    pub fn affected_positions(&self) -> Vec<Position> {
        let mut positions = Vec::new();

        if let Some((from, to, _)) = &self.piece_moved {
            positions.push(*from);
            positions.push(*to);
        }

        for (pos, _) in &self.pieces_removed {
            positions.push(*pos);
        }

        if let Some((pos, _, _)) = &self.piece_promoted {
            positions.push(*pos);
        }

        positions
    }

    /// Resolve the promoted identity once for square, list and attack queries.
    fn mover_after(&self) -> Option<Piece> {
        let (_, to, mut mover) = self.piece_moved?;
        mover.position = to;
        if let Some((_, _, new_type)) = self.piece_promoted.filter(|(pos, _, _)| *pos == to) {
            mover.base_piece_type.get_or_insert(mover.piece_type);
            mover.piece_type = new_type;
            mover.is_promoted = true;
        }
        Some(mover)
    }

    fn keeps(&self, piece: &Piece) -> bool {
        !self
            .piece_moved
            .is_some_and(|(from, _, mover)| piece.position == from && piece.color == mover.color)
            && !self
                .pieces_removed
                .iter()
                .any(|(pos, victim)| piece.position == *pos && piece.color == victim.color)
    }
}

/// Virtual board that applies a delta to a base board
/// This allows simulating moves without cloning the entire board
pub struct VirtualBoard<'a> {
    base_board: &'a Board,
    previous: Option<&'a VirtualBoard<'a>>,
    delta: MoveDelta,
}

impl<'a> VirtualBoard<'a> {
    /// Create a new virtual board from a base board and delta
    pub fn new(base_board: &'a Board, delta: MoveDelta) -> Self {
        VirtualBoard {
            base_board,
            previous: None,
            delta,
        }
    }

    /// Apply a delta describing the next move on this view. Borrow the earlier
    /// view: a single MoveDelta cannot represent moves by distinct pieces or
    /// promotions/captures at several different stages.
    pub fn compose(&self, other_delta: MoveDelta) -> VirtualBoard<'_> {
        VirtualBoard {
            base_board: self.base_board,
            previous: Some(self),
            delta: other_delta,
        }
    }

    fn attacked(&self, target: Position, color: Color, for_check: bool) -> bool {
        // A composed view may have several moved pieces missing from the
        // original board index. Use its full overlay in that case.
        if self.previous.is_some() {
            return crate::board::is_position_attacked_by_color_impl(
                self, target, color, for_check,
            );
        }

        let remaining = self
            .base_board
            .candidates(target, color)
            .filter(|p| self.delta.keeps(p));
        // Always test the new square separately, including promotion into a
        // long-range piece that wasn't in the original candidate mask.
        let moved = self.delta.mover_after().filter(|p| p.color == color);
        crate::board::is_position_attacked_by_piece_iter(
            self,
            target,
            remaining.chain(moved.iter()),
            for_check,
        )
    }

    /// Latest delta only; earlier composed changes belong to the borrowed parent.
    pub fn delta(&self) -> &MoveDelta {
        &self.delta
    }

    /// Get the base board (for debugging/inspection)
    pub fn base_board(&self) -> &'a Board {
        self.base_board
    }
}

/// Trait for board-like structures that can be queried
/// Allows Board, VirtualBoard, and future implementations to be used interchangeably
pub trait BoardLike {
    /// Get piece at position, if any
    fn get_piece(&self, pos: Position) -> Option<Piece>;

    /// Check if position is empty
    fn is_empty(&self, pos: Position) -> bool;

    /// Check if position has a piece of given color
    fn has_piece_of_color(&self, pos: Position, color: Color) -> bool;

    /// Distance to the first occupied square, or `None` if the ray is empty.
    fn blocker_distance(&self, from: Position, direction: Direction) -> Option<u8> {
        let (df, dr) = direction.to_offset();
        let mut square = from;
        for distance in 1.. {
            square = square.offset(df, dr)?;
            if !self.is_empty(square) {
                return Some(distance);
            }
        }
        None
    }

    /// Get all pieces of a given color
    /// Note: This is less efficient for VirtualBoard, but needed for compatibility
    fn get_pieces_by_color(&self, color: Color) -> Vec<Piece>;

    /// Check if a position is attacked by pieces of a given color
    /// This is the primary query used in move simulation
    fn is_position_attacked_by_color(&self, pos: Position, attacker_color: Color) -> bool;

    /// Check if a position is attacked, optimized for check detection (treats capturing-only pieces as short-range)
    fn is_position_attacked_by_color_for_check(&self, pos: Position, attacker_color: Color)
        -> bool;
}

/// Occupancy after the first leg of a multi-step move, without copying a board.
/// The origin is empty and the mover replaces any victim at the intermediate.
/// A fixed trait-object base also permits nested capabilities without recursively
/// instantiating a new generic board type for every hypothetical leg.
pub(crate) struct BoardAfterStep<'a> {
    base: &'a dyn BoardLike,
    from: Position,
    mover: Piece,
}

impl<'a> BoardAfterStep<'a> {
    pub(crate) fn new(base: &'a dyn BoardLike, mut mover: Piece, to: Position) -> Self {
        let from = mover.position;
        mover.position = to;
        Self { base, from, mover }
    }
}

impl BoardLike for BoardAfterStep<'_> {
    fn get_piece(&self, pos: Position) -> Option<Piece> {
        if pos == self.mover.position {
            Some(self.mover)
        } else if pos == self.from {
            None
        } else {
            self.base.get_piece(pos)
        }
    }

    fn is_empty(&self, pos: Position) -> bool {
        self.get_piece(pos).is_none()
    }

    fn has_piece_of_color(&self, pos: Position, color: Color) -> bool {
        self.get_piece(pos)
            .is_some_and(|piece| piece.color == color)
    }

    fn blocker_distance(&self, from: Position, direction: Direction) -> Option<u8> {
        let mut distance = self.base.blocker_distance(from, direction);
        // Look past the square that the mover left.
        if get_direction_toward(from, self.from) == Some(direction)
            && distance == Some(steps(from, self.from))
        {
            distance = self
                .base
                .blocker_distance(self.from, direction)
                .map(|beyond| steps(from, self.from) + beyond);
        }
        if get_direction_toward(from, self.mover.position) == Some(direction) {
            let landing = steps(from, self.mover.position);
            distance = Some(distance.map_or(landing, |distance| distance.min(landing)));
        }
        distance
    }

    fn get_pieces_by_color(&self, color: Color) -> Vec<Piece> {
        let mut pieces = self.base.get_pieces_by_color(color);
        pieces.retain(|piece| piece.position != self.from && piece.position != self.mover.position);
        if self.mover.color == color {
            pieces.push(self.mover);
        }
        pieces
    }

    fn is_position_attacked_by_color(&self, pos: Position, color: Color) -> bool {
        crate::board::is_position_attacked_by_color_impl(self, pos, color, false)
    }

    fn is_position_attacked_by_color_for_check(&self, pos: Position, color: Color) -> bool {
        crate::board::is_position_attacked_by_color_impl(self, pos, color, true)
    }
}

// Implement for Board
/// King steps between two squares.
fn steps(from: Position, to: Position) -> u8 {
    from.file()
        .abs_diff(to.file())
        .max(from.rank().abs_diff(to.rank()))
}

impl BoardLike for Board {
    fn blocker_distance(&self, from: Position, direction: Direction) -> Option<u8> {
        Board::blocker_distance(self, from, direction)
    }

    fn get_piece(&self, pos: Position) -> Option<Piece> {
        Board::get_piece(self, pos)
    }

    fn is_empty(&self, pos: Position) -> bool {
        Board::is_empty(self, pos)
    }

    fn has_piece_of_color(&self, pos: Position, color: Color) -> bool {
        Board::has_piece_of_color(self, pos, color)
    }

    fn get_pieces_by_color(&self, color: Color) -> Vec<Piece> {
        Board::get_pieces_by_color(self, color)
    }

    fn is_position_attacked_by_color(&self, pos: Position, attacker_color: Color) -> bool {
        Board::is_position_attacked_by_color(self, pos, attacker_color)
    }

    fn is_position_attacked_by_color_for_check(
        &self,
        pos: Position,
        attacker_color: Color,
    ) -> bool {
        Board::is_position_attacked_by_color_for_check(self, pos, attacker_color)
    }
}

// Implement for VirtualBoard
impl<'a> BoardLike for VirtualBoard<'a> {
    fn get_piece(&self, pos: Position) -> Option<Piece> {
        if let Some((from, to, _)) = &self.delta.piece_moved {
            if pos == *to {
                return self.delta.mover_after();
            }
            if pos == *from {
                return None; // Piece moved away
            }
        }

        // 2. Check if piece was removed (capturing range move)
        for (removed_pos, _) in &self.delta.pieces_removed {
            if pos == *removed_pos {
                return None;
            }
        }

        // 3. Fall back to base board
        match self.previous {
            Some(previous) => previous.get_piece(pos),
            None => self.base_board.get_piece(pos),
        }
    }

    fn is_empty(&self, pos: Position) -> bool {
        self.get_piece(pos).is_none()
    }

    fn has_piece_of_color(&self, pos: Position, color: Color) -> bool {
        self.get_piece(pos)
            .map(|p| p.color == color)
            .unwrap_or(false)
    }

    fn get_pieces_by_color(&self, color: Color) -> Vec<Piece> {
        // Get pieces from base board
        let mut pieces = match self.previous {
            Some(previous) => previous.get_pieces_by_color(color),
            None => self.base_board.get_pieces_by_color(color),
        };

        pieces.retain(|p| self.delta.keeps(p));
        pieces.extend(self.delta.mover_after().filter(|p| p.color == color));
        pieces
    }

    fn is_position_attacked_by_color(&self, pos: Position, attacker_color: Color) -> bool {
        self.attacked(pos, attacker_color, false)
    }

    fn is_position_attacked_by_color_for_check(
        &self,
        pos: Position,
        attacker_color: Color,
    ) -> bool {
        self.attacked(pos, attacker_color, true)
    }
}

/// Convert a Move to a MoveDelta by analyzing what would change
/// This is the core function that enables move simulation
pub fn move_to_delta(board: &Board, mv: &Move, moving_piece: &Piece) -> MoveDelta {
    let mut delta = MoveDelta::new();

    // 1. Track piece movement
    delta.piece_moved = Some((mv.from, mv.to, *moving_piece));

    // 2. Handle capturing range movements (pieces cleared along the path, not endpoints)
    let uses_capturing = MovementConfig::uses_capturing_range(moving_piece, mv.from, mv.to);

    if uses_capturing {
        let path_positions = path_utils::path_positions(mv.from, mv.to);
        for pos in path_positions {
            if pos != mv.from && pos != mv.to {
                if let Some(piece) = board.get_piece(pos) {
                    delta.pieces_removed.push((pos, piece));
                }
            }
        }
    }

    // 3. Capture at destination — must be recorded so VirtualBoard piece-lists
    // drop the captured piece (get_piece alone is not enough for attack checks).
    if let Some(captured) = board.get_piece(mv.to) {
        if captured.color != moving_piece.color {
            delta.pieces_removed.push((mv.to, captured));
        }
    }

    // 4. Two-step intermediate capture (if present)
    if let Some(intermediate) = mv.intermediate() {
        if let Some(captured) = board.get_piece(intermediate) {
            if captured.color != moving_piece.color {
                delta.pieces_removed.push((intermediate, captured));
            }
        }
    }

    // Free Eagle paths can capture before the final landing and revisit a
    // previously captured square on the way back. Record each victim once.
    if let Some(path) = mv.free_eagle_path() {
        for pos in path.iter().skip(1) {
            if let Some(captured) = board.get_piece(*pos) {
                if captured.color != moving_piece.color
                    && !delta.pieces_removed.iter().any(|(seen, _)| seen == pos)
                {
                    delta.pieces_removed.push((*pos, captured));
                }
            }
        }
    }

    // 5. Handle promotion
    if mv.promoted {
        if let Some(new_type) = moving_piece.piece_type.promotes_to() {
            delta.piece_promoted = Some((mv.to, moving_piece.piece_type, new_type));
        }
    }

    delta
}

/// Create a VirtualBoard by simulating a move
pub fn simulate_move<'a>(
    base_board: &'a Board,
    mv: &Move,
    moving_piece: &Piece,
) -> VirtualBoard<'a> {
    let delta = move_to_delta(base_board, mv, moving_piece);
    VirtualBoard::new(base_board, delta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocker_distance_after_a_step_matches_a_square_walk() {
        use rand::{rngs::StdRng, Rng, SeedableRng};
        let mut rng = StdRng::seed_from_u64(36);
        for _ in 0..200 {
            let mut board = Board::new();
            // A small area, so that rays often cross both ends of the step.
            let mut square = || Position::new(rng.gen_range(0..7), rng.gen_range(0..7)).unwrap();
            let mover = Piece::new(PieceType::King, Color::Black, square());
            for _ in 0..4 {
                board.place_piece(Piece::new(PieceType::Pawn, Color::White, square()));
            }
            board.place_piece(mover);
            let after = BoardAfterStep::new(&board, mover, square());
            for index in 0..1296 {
                let from = Position::from_index(index).unwrap();
                for direction in Direction::ALL {
                    let (df, dr) = direction.to_offset();
                    let walked = (1..36)
                        .map_while(|n| from.offset(df * n, dr * n).map(|p| (n as u8, p)))
                        .find(|&(_, p)| after.get_piece(p).is_some())
                        .map(|(n, _)| n);
                    assert_eq!(after.blocker_distance(from, direction), walked);
                }
            }
        }
    }

    #[test]
    fn composed_views_preserve_distinct_movers_promotions_and_later_captures() {
        use crate::game_state::GameState;

        fn advance(state: &mut GameState, mv: Move) -> MoveDelta {
            let mover = state.get_board().get_piece(mv.from).unwrap();
            let delta = move_to_delta(state.get_board(), &mv, &mover);
            let turn = state.get_current_turn();
            state.make_move(mv);
            assert_eq!(state.get_current_turn(), turn.opposite());
            delta
        }

        fn compare(view: &impl BoardLike, actual: &GameState) {
            for i in 0..1296 {
                let square = Position::from_index(i).unwrap();
                assert_eq!(view.get_piece(square), actual.get_board().get_piece(square));
            }
            for color in [Color::Black, Color::White] {
                let mut virtual_pieces = view.get_pieces_by_color(color);
                let mut real_pieces = actual.get_board().get_pieces_by_color(color);
                virtual_pieces.sort_by_key(|p| p.position);
                real_pieces.sort_by_key(|p| p.position);
                assert_eq!(virtual_pieces, real_pieces);
                for square in [
                    Position::new(18, 24).unwrap(),
                    Position::new(18, 25).unwrap(),
                    Position::new(18, 26).unwrap(),
                ] {
                    assert_eq!(
                        view.is_position_attacked_by_color(square, color),
                        actual
                            .get_board()
                            .is_position_attacked_by_color(square, color)
                    );
                }
            }
        }

        let p = |rank| Position::new(18, rank).unwrap();
        let mut base = GameState::new();
        base.place_piece(Piece::new(PieceType::Pawn, Color::Black, p(24)));
        base.place_piece(Piece::new(PieceType::Rook, Color::White, p(30)));
        let mut actual = base.clone();
        let first = VirtualBoard::new(
            base.get_board(),
            advance(&mut actual, Move::new_with_promotion(p(24), p(25), true)),
        );
        compare(&first, &actual);
        let second = first.compose(advance(&mut actual, Move::new(p(30), p(29))));
        compare(&second, &actual);
        assert!(second.get_piece(p(24)).is_none());
        assert_eq!(
            second.get_piece(p(25)).unwrap().piece_type,
            PieceType::GoldGeneral
        );
        let third = second.compose(advance(&mut actual, Move::new(p(25), p(26))));
        compare(&third, &actual);
        let promoted = third.get_piece(p(26)).unwrap();
        assert_eq!(promoted.base_piece_type, Some(PieceType::Pawn));
        assert!(promoted.is_promoted);
        let fourth = third.compose(advance(&mut actual, Move::new(p(29), p(26))));
        compare(&fourth, &actual);
        assert!(fourth.get_pieces_by_color(Color::Black).is_empty());
        assert!(std::ptr::eq(fourth.base_board(), base.get_board()));
    }
    use crate::piece::PieceType;

    #[test]
    fn test_move_delta_new() {
        let delta = MoveDelta::new();
        assert!(delta.is_empty());
        assert!(delta.affected_positions().is_empty());
    }

    #[test]
    fn test_move_delta_piece_moved() {
        let mut delta = MoveDelta::new();
        let from = Position::new(0, 0).unwrap();
        let to = Position::new(1, 1).unwrap();
        let piece = Piece::new(PieceType::King, Color::Black, from);
        delta.piece_moved = Some((from, to, piece));

        assert!(!delta.is_empty());
        let positions = delta.affected_positions();
        assert_eq!(positions.len(), 2);
        assert!(positions.contains(&from));
        assert!(positions.contains(&to));
    }

    #[test]
    fn test_virtual_board_get_piece() {
        let mut board = Board::new();
        let pos = Position::new(10, 10).unwrap();
        let piece = Piece::new(PieceType::King, Color::Black, pos);
        board.place_piece(piece);

        // Create delta that moves the piece
        let mut delta = MoveDelta::new();
        let new_pos = Position::new(11, 11).unwrap();
        delta.piece_moved = Some((pos, new_pos, piece));

        let virtual_board = VirtualBoard::new(&board, delta);

        // Old position should be empty
        assert!(virtual_board.is_empty(pos));
        // New position should have the piece
        let moved_piece = virtual_board.get_piece(new_pos);
        assert!(moved_piece.is_some());
        assert_eq!(moved_piece.unwrap().position, new_pos);
    }

    #[test]
    fn test_virtual_board_promotion() {
        let mut board = Board::new();
        let pos = Position::new(10, 10).unwrap();
        let piece = Piece::new(PieceType::Pawn, Color::Black, pos);
        board.place_piece(piece);

        // Create delta that moves and promotes the piece
        let mut delta = MoveDelta::new();
        let new_pos = Position::new(11, 11).unwrap();
        delta.piece_moved = Some((pos, new_pos, piece));
        delta.piece_promoted = Some((new_pos, PieceType::Pawn, PieceType::GoldGeneral));

        let virtual_board = VirtualBoard::new(&board, delta);
        let moved_piece = virtual_board.get_piece(new_pos);
        assert!(moved_piece.is_some());
        assert_eq!(moved_piece.unwrap().piece_type, PieceType::GoldGeneral);
        assert!(moved_piece.unwrap().is_promoted);
    }

    #[test]
    fn test_virtual_board_capturing_range() {
        let mut board = Board::new();
        let from = Position::new(10, 10).unwrap();
        let to = Position::new(15, 15).unwrap();
        let moving_piece = Piece::new(PieceType::King, Color::Black, from);
        board.place_piece(moving_piece);

        // Place pieces along the path
        let captured1 = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(12, 12).unwrap(),
        );
        let captured2 = Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(13, 13).unwrap(),
        );
        board.place_piece(captured1);
        board.place_piece(captured2);

        // Create delta with capturing range move
        let mut delta = MoveDelta::new();
        delta.piece_moved = Some((from, to, moving_piece));
        delta
            .pieces_removed
            .push((Position::new(12, 12).unwrap(), captured1));
        delta
            .pieces_removed
            .push((Position::new(13, 13).unwrap(), captured2));

        let virtual_board = VirtualBoard::new(&board, delta);

        // Check that captured pieces are gone
        assert!(virtual_board.is_empty(Position::new(12, 12).unwrap()));
        assert!(virtual_board.is_empty(Position::new(13, 13).unwrap()));
        // Check that moving piece is at destination
        assert!(!virtual_board.is_empty(to));
    }

    #[test]
    fn test_move_to_delta() {
        let mut board = Board::new();
        let from = Position::new(10, 10).unwrap();
        let to = Position::new(11, 11).unwrap();
        let piece = Piece::new(PieceType::King, Color::Black, from);
        board.place_piece(piece);

        let mv = Move::new(from, to);
        let delta = move_to_delta(&board, &mv, &piece);

        assert!(!delta.is_empty());
        assert!(delta.piece_moved.is_some());
        assert_eq!(delta.pieces_removed.len(), 0);
        assert!(delta.piece_promoted.is_none());
    }

    #[test]
    fn test_virtual_board_get_pieces_by_color() {
        let mut board = Board::new();
        let pos1 = Position::new(10, 10).unwrap();
        let pos2 = Position::new(11, 11).unwrap();
        let piece1 = Piece::new(PieceType::King, Color::Black, pos1);
        let piece2 = Piece::new(PieceType::Pawn, Color::Black, pos2);
        board.place_piece(piece1);
        board.place_piece(piece2);

        // Move piece1
        let mut delta = MoveDelta::new();
        let new_pos = Position::new(12, 12).unwrap();
        delta.piece_moved = Some((pos1, new_pos, piece1));

        let virtual_board = VirtualBoard::new(&board, delta);
        let black_pieces = virtual_board.get_pieces_by_color(Color::Black);

        assert_eq!(black_pieces.len(), 2);
        assert!(black_pieces.iter().any(|p| p.position == new_pos));
        assert!(black_pieces.iter().any(|p| p.position == pos2));
        assert!(!black_pieces.iter().any(|p| p.position == pos1));
    }

    #[test]
    fn test_move_to_delta_records_destination_capture() {
        let mut board = Board::new();
        let from = Position::new(10, 10).unwrap();
        let to = Position::new(11, 10).unwrap();
        let mover = Piece::new(PieceType::GoldGeneral, Color::White, from);
        let victim = Piece::new(PieceType::Lance, Color::Black, to);
        board.place_piece(mover);
        board.place_piece(victim);

        let mv = Move::new(from, to);
        let delta = move_to_delta(&board, &mv, &mover);

        assert!(
            delta
                .pieces_removed
                .iter()
                .any(|(pos, p)| *pos == to && p.piece_type == PieceType::Lance),
            "destination capture must be in pieces_removed"
        );

        let vb = simulate_move(&board, &mv, &mover);
        let black = vb.get_pieces_by_color(Color::Black);
        assert!(
            !black.iter().any(|p| p.position == to),
            "captured piece must leave the color piece-list"
        );
        assert_eq!(vb.get_piece(to).map(|p| p.color), Some(Color::White));
    }

    #[test]
    fn test_capturing_checker_clears_check_in_simulation() {
        // White king checked vertically by a Black lance; adjacent White gold
        // captures the lance. Simulation must report the king safe afterward.
        let mut board = Board::new();
        let king_pos = Position::new(10, 20).unwrap();
        let checker_pos = Position::new(10, 10).unwrap();
        let capturer_pos = Position::new(11, 10).unwrap();

        board.place_piece(Piece::new(PieceType::King, Color::White, king_pos));
        board.place_piece(Piece::new(PieceType::Lance, Color::Black, checker_pos));
        let capturer = Piece::new(PieceType::GoldGeneral, Color::White, capturer_pos);
        board.place_piece(capturer);

        assert!(
            board.is_position_attacked_by_color_for_check(king_pos, Color::Black),
            "precondition: king is in check from lance"
        );
        assert!(
            board.is_position_attacked_by_color(king_pos, Color::Black),
            "precondition: also attacked under full attack rules"
        );

        let mv = Move::new(capturer_pos, checker_pos);
        let vb = simulate_move(&board, &mv, &capturer);

        assert!(
            !vb.is_position_attacked_by_color_for_check(king_pos, Color::Black),
            "after capturing the checker, king must not be in check"
        );
        assert!(
            !vb.get_pieces_by_color(Color::Black)
                .iter()
                .any(|p| p.piece_type == PieceType::Lance),
            "checker must be gone from black piece list"
        );
    }
}
