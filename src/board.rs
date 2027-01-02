use crate::move_simulation;
use crate::piece::{Color, Piece};
use crate::position::Position;
use crate::tengu_attack;

mod lines;
pub(crate) mod open_lines;
mod search_cache;
pub(crate) use search_cache::{KnownCaptures, SquareSet};

/// One bit per square, plus padding.
type Mask = [u64; 21];

/// Sets of pieces that the board tracks by square, so that queries which only
/// concern a few pieces need not visit the whole army. Membership depends on
/// the piece alone, never on its surroundings, so it survives a move.
#[derive(Clone, Copy, Debug)]
enum Group {
    /// Movers that need unaligned attack probes.
    Global,
    /// Movers that `line_attackers` does not cover. Includes `Global`.
    Probed,
    /// Unpromoted pieces whose promotion any search policy counts as loud.
    LoudPromoter,
    /// Pieces in the running search's [`VictimKinds`]. Empty outside a search.
    LargeVictim,
}

/// Piece types, plain and promoted, that a search treats as large hanging
/// victims. This depends on the evaluation weights, unlike the other groups.
pub(crate) type VictimKinds = std::sync::Arc<[[bool; 2]]>;

impl Group {
    const ALL: [Self; 4] = [
        Self::Global,
        Self::Probed,
        Self::LoudPromoter,
        Self::LargeVictim,
    ];

    fn contains(self, piece: &Piece, victims: Option<&VictimKinds>) -> bool {
        match self {
            Self::Global => crate::attack_utils::needs_global_scan(piece),
            Self::Probed => lines::needs_probe(piece),
            Self::LoudPromoter => {
                !piece.is_promoted && crate::search::promotion_type(piece.piece_type, true)
            }
            Self::LargeVictim => victims.is_some_and(|kinds| {
                kinds[piece.piece_type as usize][usize::from(piece.is_promoted)]
            }),
        }
    }
}

/// One change to the piece lists, kept so that a search can take it back.
#[derive(Clone, Copy)]
enum Edit {
    Placed(Position),
    /// The piece and its index in the list of its color.
    Removed(Piece, u16),
    Moved {
        from: Position,
        to: Position,
    },
}

/// Represents the 36x36 board
/// Uses a flat vector for efficient access
/// Maintains separate piece lists by color for fast iteration
pub struct Board {
    search_cache: Option<Box<search_cache::SearchCache>>,
    piece_slots: Box<[u16]>, // square → index in its color list; empty = u16::MAX
    occupied: [Mask; 2],     // occupied squares by color
    groups: [[Mask; Group::ALL.len()]; 2], // by color, then `Group`
    victim_kinds: Option<VictimKinds>, // set for the duration of a search
    lines: lines::Lines,     // both colors, by rank, file and diagonal
    royal_count: [u16; 2],   // kings and crown princes by color
    royal_squares: [Vec<Position>; 2], // sparse index for royal-only queries
    single_royal: [Option<Position>; 2], // royal square when count is exactly one
    squares: Vec<Option<Piece>>, // 36 * 36 = 1296 squares
    black_pieces: Vec<Piece>, // Fast iteration over black pieces
    white_pieces: Vec<Piece>, // Fast iteration over white pieces
    edits: Vec<Edit>,        // since the first open search move
    open_moves: u32,         // search moves made and not yet taken back
    open_lines: Option<open_lines::Count>, // kept only for a search that scores them
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    /// A board where about this share of the squares hold random pieces.
    #[cfg(test)]
    pub(crate) fn random(rng: &mut impl rand::Rng, density: f64) -> Board {
        let mut board = Board::new();
        for square in 0..1296 {
            if rng.gen_bool(density) {
                let kinds = crate::eval::ALL_PIECE_TYPES;
                let kind = kinds[rng.gen_range(0..kinds.len())];
                let color = [Color::Black, Color::White][rng.gen_range(0..2)];
                let square = Position::from_index(square).expect("on the board");
                board.place_piece(Piece::new(kind, color, square));
            }
        }
        board
    }

    pub fn new() -> Board {
        Board {
            search_cache: None,
            piece_slots: vec![u16::MAX; 1296].into_boxed_slice(),
            occupied: [[0; 21]; 2],
            groups: [[[0; 21]; Group::ALL.len()]; 2],
            victim_kinds: None,
            lines: lines::Lines::new(),
            royal_count: [0; 2],
            royal_squares: [Vec::new(), Vec::new()],
            single_royal: [None; 2],
            squares: vec![None; 1296],
            black_pieces: Vec::new(),
            white_pieces: Vec::new(),
            edits: Vec::new(),
            open_moves: 0,
            open_lines: None,
        }
    }

    /// Get piece at position, if any
    pub fn get_piece(&self, pos: Position) -> Option<Piece> {
        self.squares.get(pos.to_index()).copied().flatten()
    }

    /// Index of the piece on `pos` within its colour's piece list.
    pub(crate) fn slot_at(&self, pos: Position) -> Option<usize> {
        match self.piece_slots.get(pos.to_index()) {
            Some(&slot) if slot != u16::MAX => Some(slot as usize),
            _ => None,
        }
    }

    pub(crate) fn occupied_by_color(&self, color: Color) -> &[u64; 21] {
        &self.occupied[(color == Color::White) as usize]
    }

    fn group(&self, group: Group, color: Color) -> &Mask {
        &self.groups[(color == Color::White) as usize][group as usize]
    }

    pub(crate) fn global_attackers_by_color(&self, color: Color) -> &Mask {
        self.group(Group::Global, color)
    }

    pub(crate) fn probed_attackers_by_color(&self, color: Color) -> &Mask {
        self.group(Group::Probed, color)
    }

    /// Unpromoted pieces whose promotion any search policy counts as loud, in
    /// board order. Callers narrow this down to their own policy.
    pub(crate) fn loud_promoters(&self, color: Color) -> impl Iterator<Item = &Piece> {
        self.pieces_on(*self.group(Group::LoudPromoter, color), color)
    }

    /// Follow the pieces of these kinds from now on, for [`Self::large_victims`].
    pub(crate) fn track_large_victims(&mut self, kinds: VictimKinds) {
        for (color, groups) in [Color::Black, Color::White]
            .into_iter()
            .zip(&mut self.groups)
        {
            let army = match color {
                Color::Black => &self.black_pieces,
                Color::White => &self.white_pieces,
            };
            let mask = &mut groups[Group::LargeVictim as usize];
            *mask = [0; 21];
            for piece in army {
                if Group::LargeVictim.contains(piece, Some(&kinds)) {
                    let square = piece.position.to_index();
                    mask[square / 64] |= 1u64 << (square % 64);
                }
            }
        }
        self.victim_kinds = Some(kinds);
    }

    /// Tracked large victims of `color` in board order, or `None` outside a search.
    pub(crate) fn large_victims(&self, color: Color) -> Option<impl Iterator<Item = &Piece>> {
        self.victim_kinds.as_ref()?;
        Some(self.pieces_on(*self.group(Group::LargeVictim, color), color))
    }

    pub(crate) fn royal_count(&self, color: Color) -> u16 {
        self.royal_count[(color == Color::White) as usize]
    }

    pub(crate) fn royal_squares(&self, color: Color) -> &[Position] {
        &self.royal_squares[(color == Color::White) as usize]
    }

    pub(crate) fn single_royal(&self, color: Color) -> Option<Position> {
        self.single_royal[(color == Color::White) as usize]
    }

    /// Place a piece on the board
    /// If a piece already exists at this position, it will be removed first
    pub fn place_piece(&mut self, piece: Piece) {
        let index = piece.position.to_index();
        if index >= self.squares.len() {
            return;
        }
        if let Some(old) = self.squares[index] {
            self.remove_from_list(old);
        }
        let list = match piece.color {
            Color::Black => &mut self.black_pieces,
            Color::White => &mut self.white_pieces,
        };
        self.piece_slots[index] = list.len() as u16;
        self.occupied[(piece.color == Color::White) as usize][index / 64] |= 1u64 << (index % 64);
        for group in Group::ALL {
            if group.contains(&piece, self.victim_kinds.as_ref()) {
                self.groups[(piece.color == Color::White) as usize][group as usize][index / 64] |=
                    1u64 << (index % 64);
            }
        }
        self.lines.set(piece.position, true);
        if piece.piece_type.is_royal() {
            let color = (piece.color == Color::White) as usize;
            self.royal_count[color] += 1;
            self.royal_squares[color].push(piece.position);
            self.single_royal[color] = if self.royal_count[color] == 1 {
                Some(piece.position)
            } else {
                None
            };
        }
        list.push(piece);
        self.squares[index] = Some(piece);
        self.update_change(index);
        self.count_open_lines(&piece, 1);
        self.record(Edit::Placed(piece.position));
    }

    /// Constant-time removal. Deliberately changes traversal order after captures.
    fn remove_from_list(&mut self, piece: Piece) {
        self.count_open_lines(&piece, -1);
        let list = match piece.color {
            Color::Black => &mut self.black_pieces,
            Color::White => &mut self.white_pieces,
        };
        let square = piece.position.to_index();
        let index = self.piece_slots[square] as usize;
        debug_assert_eq!(list.get(index), Some(&piece));
        list.swap_remove(index);
        if let Some(moved) = list.get(index) {
            self.piece_slots[moved.position.to_index()] = index as u16;
        }
        self.piece_slots[square] = u16::MAX;
        self.record(Edit::Removed(piece, index as u16));
        self.occupied[(piece.color == Color::White) as usize][square / 64] &=
            !(1u64 << (square % 64));
        for mask in &mut self.groups[(piece.color == Color::White) as usize] {
            mask[square / 64] &= !(1u64 << (square % 64));
        }
        self.lines.set(piece.position, false);
        if piece.piece_type.is_royal() {
            let color = (piece.color == Color::White) as usize;
            self.royal_count[color] -= 1;
            let royals = &mut self.royal_squares[color];
            let royal = royals
                .iter()
                .position(|&position| position == piece.position)
                .expect("royal square index follows board contents");
            royals.swap_remove(royal);
            self.single_royal[color] = if self.royal_count[color] == 1 {
                royals.first().copied()
            } else {
                None
            };
        }
    }

    /// Remove piece from position. Returns the removed piece, if any.
    pub fn remove_piece(&mut self, pos: Position) -> Option<Piece> {
        let piece = self.squares.get_mut(pos.to_index())?.take()?;
        self.remove_from_list(piece);
        self.update_change(pos.to_index());
        Some(piece)
    }

    /// Check if a square is empty
    pub fn is_empty(&self, pos: Position) -> bool {
        self.get_piece(pos).is_none()
    }

    /// Check if a square contains a piece of the given color
    pub fn has_piece_of_color(&self, pos: Position, color: Color) -> bool {
        self.get_piece(pos)
            .map(|p| p.color == color)
            .unwrap_or(false)
    }

    /// Get all pieces of a given color
    /// Uses the optimized piece lists for fast access
    pub fn get_pieces_by_color(&self, color: Color) -> Vec<Piece> {
        match color {
            Color::Black => self.black_pieces.clone(),
            Color::White => self.white_pieces.clone(),
        }
    }

    /// Iterate over pieces of a given color without cloning
    /// Uses the optimized piece lists for fast iteration
    pub fn iter_pieces_by_color(&self, color: Color) -> impl Iterator<Item = Piece> + '_ {
        match color {
            Color::Black => self.black_pieces.iter().copied(),
            Color::White => self.white_pieces.iter().copied(),
        }
    }

    /// Borrow the piece list for a color (no clone).
    pub fn pieces_by_color(&self, color: Color) -> &[Piece] {
        match color {
            Color::Black => &self.black_pieces,
            Color::White => &self.white_pieces,
        }
    }

    /// Move a piece from one position to another
    /// Returns the captured piece if any
    pub fn move_piece(&mut self, from: Position, to: Position) -> Option<Piece> {
        // GameState handles return-to-origin routes itself; a board-only no-op
        // must not remove its own list entry or make the square index stale.
        if from == to {
            return None;
        }
        let mut piece = self.get_piece(from)?;
        let captured = self.remove_piece(to);
        self.count_open_lines(&piece, -1);
        let index = self.piece_slots[from.to_index()] as usize;
        let list = match piece.color {
            Color::Black => &mut self.black_pieces,
            Color::White => &mut self.white_pieces,
        };
        piece.position = to;
        list[index] = piece;
        if piece.piece_type.is_royal() {
            let color = (piece.color == Color::White) as usize;
            let royal = self.royal_squares[color]
                .iter_mut()
                .find(|position| **position == from)
                .expect("royal square index follows board contents");
            *royal = to;
            if self.royal_count[color] == 1 {
                self.single_royal[color] = Some(to);
            }
        }
        self.squares[from.to_index()] = None;
        self.squares[to.to_index()] = Some(piece);
        self.update_change(from.to_index());
        self.update_change(to.to_index());
        self.piece_slots[from.to_index()] = u16::MAX;
        self.piece_slots[to.to_index()] = index as u16;
        let mask = &mut self.occupied[(piece.color == Color::White) as usize];
        mask[from.to_index() / 64] &= !(1u64 << (from.to_index() % 64));
        mask[to.to_index() / 64] |= 1u64 << (to.to_index() % 64);
        let color = (piece.color == Color::White) as usize;
        for mask in &mut self.groups[color] {
            let was_set = mask[from.to_index() / 64] & (1u64 << (from.to_index() % 64)) != 0;
            mask[from.to_index() / 64] &= !(1u64 << (from.to_index() % 64));
            if was_set {
                mask[to.to_index() / 64] |= 1u64 << (to.to_index() % 64);
            }
        }
        self.lines.set(from, false);
        self.lines.set(to, true);
        self.count_open_lines(&piece, 1);
        self.record(Edit::Moved { from, to });
        captured
    }

    fn record(&mut self, edit: Edit) {
        if self.open_moves > 0 {
            self.edits.push(edit);
        }
    }

    /// Start recording a search move. [`Self::take_back`] needs the result.
    pub(crate) fn open_move(&mut self) -> usize {
        self.open_moves += 1;
        if let Some(count) = &mut self.open_lines {
            count.save();
        }
        self.edits.len()
    }

    /// Undo every edit since [`Self::open_move`]. This also restores the order
    /// of the piece lists, which decides between equal moves. Otherwise a probe
    /// could change what the search finds after it.
    pub(crate) fn take_back(&mut self, mark: usize) {
        let still_open = self.open_moves - 1;
        self.open_moves = 0;
        let mut count = self.open_lines.take();
        while self.edits.len() > mark {
            match self.edits.pop().expect("length was checked") {
                Edit::Placed(position) => {
                    self.remove_piece(position);
                    if let Some(count) = &mut count {
                        count.put_back(position, None);
                    }
                }
                Edit::Moved { from, to } => {
                    self.move_piece(to, from);
                    if let Some(count) = &mut count {
                        count.put_back(to, None);
                        count.put_back(from, self.squares[from.to_index()].as_ref());
                    }
                }
                Edit::Removed(piece, slot) => {
                    self.place_piece(piece);
                    if let Some(count) = &mut count {
                        count.put_back(piece.position, Some(&piece));
                    }
                    let list = match piece.color {
                        Color::Black => &mut self.black_pieces,
                        Color::White => &mut self.white_pieces,
                    };
                    let last = list.len() - 1;
                    list.swap(slot as usize, last);
                    self.piece_slots[list[last].position.to_index()] = last as u16;
                    self.piece_slots[piece.position.to_index()] = slot;
                }
            }
        }
        self.open_moves = still_open;
        if let Some(count) = &mut count {
            count.restore();
        }
        self.open_lines = count;
    }

    /// Check if a position is attacked by pieces of a given color
    /// Uses early termination and optimized functions for specialized pieces
    /// Returns true immediately when first attacker is found
    pub fn is_position_attacked_by_color(&self, position: Position, attacker_color: Color) -> bool {
        #[cfg(feature = "search-profile")]
        let _prof = crate::profile_timers::atk_scope();
        self.is_position_attacked_by_color_filtered(position, attacker_color, false)
    }

    /// Check if a position is attacked by pieces of a given color, optimized for check detection
    /// This treats pieces with only capturing range movement as short-range only
    /// Uses early termination and optimized functions for specialized pieces
    /// Returns true immediately when first attacker is found
    pub fn is_position_attacked_by_color_for_check(
        &self,
        position: Position,
        attacker_color: Color,
    ) -> bool {
        self.is_position_attacked_by_color_filtered(position, attacker_color, true)
    }

    fn is_position_attacked_by_color_filtered(
        &self,
        position: Position,
        attacker_color: Color,
        for_check: bool,
    ) -> bool {
        if let Some(cache) = self.search_cache.as_ref() {
            if let Some(answer) = cache.attack(self, position, attacker_color, for_check) {
                return answer;
            }
        }
        // A line mover cannot land on its own color. The remaining movers apply
        // their own landing rules.
        if !self.has_piece_of_color(position, attacker_color)
            && self
                .line_attackers(position, attacker_color)
                .next()
                .is_some()
        {
            return true;
        }
        is_position_attacked_by_piece_iter(
            self,
            position,
            self.probed_candidates(position, attacker_color),
            for_check,
        )
    }

    /// The part of [`Self::candidates`] that [`Self::line_attackers`] leaves out.
    pub(crate) fn probed_candidates(
        &self,
        position: Position,
        attacker_color: Color,
    ) -> impl Iterator<Item = &Piece> {
        let probed = self.probed_attackers_by_color(attacker_color);
        self.candidates_in(position, attacker_color, probed)
    }

    pub(crate) fn candidates(
        &self,
        position: Position,
        attacker_color: Color,
    ) -> impl Iterator<Item = &Piece> {
        let occupied = self.occupied_by_color(attacker_color);
        self.candidates_in(position, attacker_color, occupied)
    }

    fn candidates_in<'a>(
        &'a self,
        position: Position,
        attacker_color: Color,
        among: &'a [u64; 21],
    ) -> impl Iterator<Item = &'a Piece> {
        let region = &crate::attack_utils::candidate_square_masks()[position.to_index()];
        let global = self.global_attackers_by_color(attacker_color);
        let squares = std::array::from_fn(|word| (region[word] & among[word]) | global[word]);
        self.pieces_on(squares, attacker_color)
    }

    /// Pieces of `color` on `squares`, all of which that color must occupy.
    fn pieces_on(&self, squares: Mask, color: Color) -> impl Iterator<Item = &Piece> {
        let army = self.pieces_by_color(color);
        let mut word = 0;
        let mut rest = squares[0];
        std::iter::from_fn(move || {
            while rest == 0 {
                word += 1;
                rest = *squares.get(word)?;
            }
            let square = word * 64 + rest.trailing_zeros() as usize;
            rest &= rest - 1;
            let slot = self.piece_slots[square] as usize;
            debug_assert!(slot < army.len());
            Some(&army[slot])
        })
    }
}

impl Clone for Board {
    fn clone(&self) -> Board {
        Board {
            search_cache: None,
            piece_slots: self.piece_slots.clone(),
            occupied: self.occupied,
            groups: self.groups,
            victim_kinds: self.victim_kinds.clone(),
            lines: self.lines.clone(),
            royal_count: self.royal_count,
            royal_squares: self.royal_squares.clone(),
            single_royal: self.single_royal,
            squares: self.squares.clone(),
            black_pieces: self.black_pieces.clone(),
            white_pieces: self.white_pieces.clone(),
            edits: self.edits.clone(),
            open_moves: self.open_moves,
            open_lines: self.open_lines.clone(),
        }
    }
}

/// Internal implementation of attack detection that works with BoardLike trait
/// This allows both Board and VirtualBoard to use the same logic
pub(crate) fn is_position_attacked_by_color_impl<B: move_simulation::BoardLike>(
    board: &B,
    position: Position,
    attacker_color: Color,
    for_check: bool,
) -> bool {
    let pieces = board.get_pieces_by_color(attacker_color);
    is_position_attacked_by_pieces(board, position, &pieces, for_check)
}

/// Attack scan over a borrowed attacker list (no extra clone of the army).
pub(crate) fn is_position_attacked_by_pieces<B: move_simulation::BoardLike>(
    board: &B,
    position: Position,
    attacker_pieces: &[Piece],
    for_check: bool,
) -> bool {
    is_position_attacked_by_piece_iter(board, position, attacker_pieces.iter(), for_check)
}

pub(crate) fn is_position_attacked_by_piece_iter<'a, B, I>(
    board: &B,
    position: Position,
    attacker_pieces: I,
    for_check: bool,
) -> bool
where
    B: move_simulation::BoardLike,
    I: IntoIterator<Item = &'a Piece>,
{
    use crate::attack_utils;

    for piece in attacker_pieces {
        if !attack_utils::should_check_piece_for_target_position(piece, position, for_check) {
            continue;
        }

        if attack_utils::is_tengu_or_promoted_peacock(piece) {
            if tengu_attack::can_tengu_attack_target(piece, position, board) {
                return true;
            }
            continue;
        }
        if attack_utils::is_unpromoted_peacock(piece) {
            if tengu_attack::can_peacock_attack_target(piece, position, board) {
                return true;
            }
            continue;
        }
        if attack_utils::is_hook_mover_like_piece(piece) {
            if tengu_attack::can_hook_mover_attack_target(piece, position, board) {
                return true;
            }
            continue;
        }
        if attack_utils::is_lion_hawk(piece) {
            if tengu_attack::can_lion_hawk_attack_target(piece, position, board) {
                return true;
            }
            continue;
        }
        if attack_utils::is_cannon_soldier(piece) {
            if tengu_attack::can_cannon_soldier_attack_target(piece, position, board) {
                return true;
            }
            continue;
        }

        if piece.can_reach_boardlike(position, board) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::PieceType;

    #[test]
    fn test_board_creation() {
        let board = Board::new();
        assert!(board.is_empty(Position::new(0, 0).unwrap()));
        assert!(board.is_empty(Position::new(35, 35).unwrap()));
    }

    #[test]
    fn test_place_and_get_piece() {
        let mut board = Board::new();
        let pos = Position::new(10, 10).unwrap();
        let piece = Piece::new(PieceType::King, Color::Black, pos);

        board.place_piece(piece);
        assert_eq!(board.get_piece(pos), Some(piece));
        assert!(!board.is_empty(pos));
    }

    #[test]
    fn test_move_piece() {
        let mut board = Board::new();
        let from = Position::new(10, 10).unwrap();
        let to = Position::new(11, 11).unwrap();
        let piece = Piece::new(PieceType::King, Color::Black, from);

        board.place_piece(piece);
        board.move_piece(from, to);

        assert!(board.is_empty(from));
        assert_eq!(board.get_piece(to).unwrap().position, to);
    }

    #[test]
    fn test_tengu_two_step_attack_with_virtual_board() {
        use crate::game_state::Move;
        use crate::move_simulation::{simulate_move, BoardLike};

        let mut board = Board::new();

        // Place a Tengu at (10, 10)
        let tengu_pos = Position::new(10, 10).unwrap();
        let tengu = Piece::new(PieceType::Tengu, Color::Black, tengu_pos);
        board.place_piece(tengu);

        // Place a target piece at (15, 15) - two-step diagonal move away
        // First step: (10, 10) -> (12, 12) (diagonal range)
        // Second step: (12, 12) -> (15, 15) (diagonal range)
        let target_pos = Position::new(15, 15).unwrap();
        let target = Piece::new(PieceType::King, Color::White, target_pos);
        board.place_piece(target);

        // Test that Tengu can attack the target (two-step move)
        assert!(board.is_position_attacked_by_color(target_pos, Color::Black));

        // Test with VirtualBoard: simulate moving a piece and check if Tengu still attacks
        let other_piece_pos = Position::new(5, 5).unwrap();
        let other_piece = Piece::new(PieceType::Pawn, Color::White, other_piece_pos);
        board.place_piece(other_piece);

        let move_to = Position::new(6, 6).unwrap();
        let mv = Move::new_with_promotion(other_piece_pos, move_to, false);
        let virtual_board = simulate_move(&board, &mv, &other_piece);

        // Tengu should still be able to attack the target through VirtualBoard
        assert!(BoardLike::is_position_attacked_by_color(
            &virtual_board,
            target_pos,
            Color::Black
        ));
    }

    #[test]
    fn test_peacock_two_step_attack_with_virtual_board() {
        use crate::game_state::Move;
        use crate::move_simulation::{simulate_move, BoardLike};

        let mut board = Board::new();

        // Place an unpromoted Peacock at (10, 10)
        let peacock_pos = Position::new(10, 10).unwrap();
        let mut peacock = Piece::new(PieceType::Peacock, Color::Black, peacock_pos);
        peacock.is_promoted = false;
        board.place_piece(peacock);

        // Place a target piece at (13, 11) - two-step L-shaped move away
        // First step: forward diagonal range NE to (12, 12) (intermediate)
        // Second step: any diagonal range from (12, 12) SE to (13, 11)
        let target_pos = Position::new(13, 11).unwrap();
        let target = Piece::new(PieceType::King, Color::White, target_pos);
        board.place_piece(target);

        // Test that Peacock can attack the target (two-step move)
        // Note: This tests the two-step capability, which should work via can_reach_boardlike
        // The optimized tengu_attack function may not catch this specific case, but
        // can_reach_boardlike should handle it via TwoStep capability
        assert!(board.is_position_attacked_by_color(target_pos, Color::Black));

        // Test with VirtualBoard
        let other_piece_pos = Position::new(5, 5).unwrap();
        let other_piece = Piece::new(PieceType::Pawn, Color::White, other_piece_pos);
        board.place_piece(other_piece);

        let move_to = Position::new(6, 6).unwrap();
        let mv = Move::new_with_promotion(other_piece_pos, move_to, false);
        let virtual_board = simulate_move(&board, &mv, &other_piece);

        // Peacock should still be able to attack the target through VirtualBoard
        assert!(BoardLike::is_position_attacked_by_color(
            &virtual_board,
            target_pos,
            Color::Black
        ));
    }

    #[test]
    fn test_hook_mover_two_step_attack_with_virtual_board() {
        use crate::game_state::Move;
        use crate::move_simulation::{simulate_move, BoardLike};

        let mut board = Board::new();

        // Place a Hook Mover at (10, 10)
        let hook_mover_pos = Position::new(10, 10).unwrap();
        let hook_mover = Piece::new(PieceType::HookMover, Color::Black, hook_mover_pos);
        board.place_piece(hook_mover);

        // Place a target piece at (15, 10) - two-step orthogonal move away
        // First step: (10, 10) -> (12, 10) (orthogonal range)
        // Second step: (12, 10) -> (15, 10) (orthogonal range)
        let target_pos = Position::new(15, 10).unwrap();
        let target = Piece::new(PieceType::King, Color::White, target_pos);
        board.place_piece(target);

        // Test that Hook Mover can attack the target (two-step move)
        assert!(board.is_position_attacked_by_color(target_pos, Color::Black));

        // Test with VirtualBoard
        let other_piece_pos = Position::new(5, 5).unwrap();
        let other_piece = Piece::new(PieceType::Pawn, Color::White, other_piece_pos);
        board.place_piece(other_piece);

        let move_to = Position::new(6, 6).unwrap();
        let mv = Move::new_with_promotion(other_piece_pos, move_to, false);
        let virtual_board = simulate_move(&board, &mv, &other_piece);

        // Hook Mover should still be able to attack the target through VirtualBoard
        assert!(BoardLike::is_position_attacked_by_color(
            &virtual_board,
            target_pos,
            Color::Black
        ));
    }

    // ===== Attack Detection Test Suite =====

    #[test]
    fn test_adjacent_simple_attack() {
        // Test: Adjacent piece with Simple movement attacking royal piece
        let mut board = Board::new();

        // Place Crown Prince at (10, 10)
        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place enemy piece adjacent (to the right)
        let attacker_pos = Position::new(11, 10).unwrap();
        let attacker = Piece::new(PieceType::King, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Should detect attack
        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_adjacent_simple_attack_diagonal() {
        // Test: Adjacent diagonal attack
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place enemy piece diagonally adjacent
        let attacker_pos = Position::new(11, 11).unwrap();
        let attacker = Piece::new(PieceType::King, Color::White, attacker_pos);
        board.place_piece(attacker);

        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_simple_attack_blocked() {
        // Test: Simple attack blocked by friendly piece
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place friendly blocker
        let blocker_pos = Position::new(11, 10).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::Black, blocker_pos);
        board.place_piece(blocker);

        // Place enemy piece beyond blocker (should not be able to attack)
        let attacker_pos = Position::new(12, 10).unwrap();
        let attacker = Piece::new(PieceType::King, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Should NOT detect attack (blocked by friendly piece)
        assert!(!board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_simple_attack_can_capture_blocker() {
        // Test: Simple attack when enemy blocker is at target position
        // For Simple movement, if there's an enemy piece at the target position,
        // the attacker can capture it, so it can attack that position.
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place enemy piece at royal position (can be captured by attacker)
        let blocker_at_royal = Piece::new(PieceType::Pawn, Color::Black, royal_pos);
        board.place_piece(blocker_at_royal);

        // Place attacker at distance 1 (adjacent, can capture piece at royal position)
        let attacker_pos = Position::new(11, 10).unwrap();
        let attacker = Piece::new(PieceType::King, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Attacker can capture piece at royal position
        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_range_attack_adjacent() {
        // Test: Range movement piece adjacent to royal
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Rook (range orthogonal) adjacent
        let attacker_pos = Position::new(11, 10).unwrap();
        let attacker = Piece::new(PieceType::Rook, Color::White, attacker_pos);
        board.place_piece(attacker);

        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_range_attack_from_distance() {
        // Test: Range movement piece attacking from distance
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Rook 5 spaces away
        let attacker_pos = Position::new(15, 10).unwrap();
        let attacker = Piece::new(PieceType::Rook, Color::White, attacker_pos);
        board.place_piece(attacker);

        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_range_attack_blocked() {
        // Test: Range attack blocked by piece
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place blocker
        let blocker_pos = Position::new(12, 10).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::Black, blocker_pos);
        board.place_piece(blocker);

        // Place Rook beyond blocker
        let attacker_pos = Position::new(15, 10).unwrap();
        let attacker = Piece::new(PieceType::Rook, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Should NOT detect attack (blocked)
        assert!(!board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_range_attack_jump_mode() {
        // Test: Range attack with Jump mode (can jump over pieces)
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place blocker (should be jumped over)
        let blocker_pos = Position::new(12, 10).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::Black, blocker_pos);
        board.place_piece(blocker);

        // Place piece with Jump range movement (need to find a piece with Jump mode)
        // For now, test that blocking works correctly - Jump mode pieces are rare
        // This test verifies the blocking logic works
    }

    #[test]
    fn test_tengu_attack_adjacent() {
        // Test: Tengu attacking from adjacent position (should use two-step)
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Tengu adjacent (can't attack directly, but can via two-step)
        let tengu_pos = Position::new(11, 11).unwrap();
        let tengu = Piece::new(PieceType::Tengu, Color::White, tengu_pos);
        board.place_piece(tengu);

        // Tengu adjacent to royal - should be able to attack via two-step
        // (First step: diagonal range, second step: diagonal range)
        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_tengu_attack_from_distance() {
        // Test: Tengu attacking from distance
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Tengu 5 spaces away diagonally
        let tengu_pos = Position::new(15, 15).unwrap();
        let tengu = Piece::new(PieceType::Tengu, Color::White, tengu_pos);
        board.place_piece(tengu);

        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_hook_mover_attack() {
        // Test: Hook Mover attacking royal
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Hook Mover (two-step orthogonal)
        let hook_mover_pos = Position::new(12, 12).unwrap();
        let hook_mover = Piece::new(PieceType::HookMover, Color::White, hook_mover_pos);
        board.place_piece(hook_mover);

        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_unpin_scenario_1() {
        // Test: Piece pinned to royal, moving it would expose royal
        use crate::game_state::Move;
        use crate::move_simulation::BoardLike;

        let mut board = Board::new();

        // Place royal at (10, 10)
        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place friendly piece at (11, 10) - pinned
        let pinned_pos = Position::new(11, 10).unwrap();
        let pinned = Piece::new(PieceType::Pawn, Color::Black, pinned_pos);
        board.place_piece(pinned);

        // Place enemy Rook at (15, 10) - can attack royal if pinned piece moves
        let rook_pos = Position::new(15, 10).unwrap();
        let rook = Piece::new(PieceType::Rook, Color::White, rook_pos);
        board.place_piece(rook);

        // Simulate moving the pinned piece
        let mv = Move::new_with_promotion(pinned_pos, Position::new(11, 11).unwrap(), false);
        let virtual_board = crate::move_simulation::simulate_move(&board, &mv, &pinned);

        // Royal should now be under attack
        assert!(BoardLike::is_position_attacked_by_color_for_check(
            &virtual_board,
            royal_pos,
            Color::White
        ));
    }

    #[test]
    fn test_unpin_scenario_2() {
        // Test: Piece pinned diagonally
        use crate::game_state::Move;
        use crate::move_simulation::BoardLike;

        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place friendly piece diagonally between royal and enemy
        let pinned_pos = Position::new(11, 11).unwrap();
        let pinned = Piece::new(PieceType::Pawn, Color::Black, pinned_pos);
        board.place_piece(pinned);

        // Place enemy Bishop (diagonal range) beyond
        let bishop_pos = Position::new(15, 15).unwrap();
        let bishop = Piece::new(PieceType::Bishop, Color::White, bishop_pos);
        board.place_piece(bishop);

        // Move pinned piece
        let mv = Move::new_with_promotion(pinned_pos, Position::new(11, 12).unwrap(), false);
        let virtual_board = crate::move_simulation::simulate_move(&board, &mv, &pinned);

        // Royal should now be under attack
        assert!(BoardLike::is_position_attacked_by_color_for_check(
            &virtual_board,
            royal_pos,
            Color::White
        ));
    }

    #[test]
    fn test_unpin_scenario_3_no_threat() {
        // Test: Piece not actually pinned (no threat beyond)
        use crate::game_state::Move;
        use crate::move_simulation::BoardLike;

        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place friendly piece
        let piece_pos = Position::new(11, 10).unwrap();
        let piece = Piece::new(PieceType::Pawn, Color::Black, piece_pos);
        board.place_piece(piece);

        // No enemy piece beyond - not actually pinned
        // Move should be safe
        let mv = Move::new_with_promotion(piece_pos, Position::new(11, 11).unwrap(), false);
        let virtual_board = crate::move_simulation::simulate_move(&board, &mv, &piece);

        // Royal should NOT be under attack
        assert!(!BoardLike::is_position_attacked_by_color_for_check(
            &virtual_board,
            royal_pos,
            Color::White
        ));
    }

    #[test]
    fn test_simple_attack_max_distance_2() {
        // Test: Simple movement with max_distance=2 attacking royal
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place piece with Simple max_distance=2 at distance 2
        // Using a piece that has Simple movement with max_distance=2
        // For example, a piece that can move 2 spaces in a direction
        let attacker_pos = Position::new(12, 10).unwrap();
        // Need to find a piece with Simple max_distance=2 - using King (max_distance=2 in some directions)
        let attacker = Piece::new(PieceType::King, Color::White, attacker_pos);
        board.place_piece(attacker);

        assert!(board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_simple_attack_max_distance_2_blocked() {
        // Test: Simple movement max_distance=2 blocked at distance 1
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place blocker at distance 1
        let blocker_pos = Position::new(11, 10).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::Black, blocker_pos);
        board.place_piece(blocker);

        // Place attacker at distance 2 (should not be able to attack)
        let attacker_pos = Position::new(12, 10).unwrap();
        let attacker = Piece::new(PieceType::King, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Should NOT detect attack (blocked)
        assert!(!board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_friendly_piece_blocking_attack() {
        // Test: Friendly piece between attacker and royal blocks attack
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place friendly blocker
        let blocker_pos = Position::new(11, 10).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::Black, blocker_pos);
        board.place_piece(blocker);

        // Place enemy Rook beyond blocker
        let attacker_pos = Position::new(15, 10).unwrap();
        let attacker = Piece::new(PieceType::Rook, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Should NOT detect attack (blocked by friendly piece)
        assert!(!board.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_enemy_piece_blocking_attack() {
        // Test: Range attack with enemy blocker - attacker can capture blocker to reach royal
        // For Range movement with NoJump, the path must be clear, but if there's an enemy blocker,
        // the piece can capture it. However, the piece can only reach the blocker's position, not beyond.
        // So if blocker is between attacker and royal, attacker cannot reach royal in one move.
        // This test should actually check: can Range piece attack when it can capture blocker at royal position?
        let mut board = Board::new();

        let royal_pos = Position::new(10, 10).unwrap();
        let royal = Piece::new(PieceType::CrownPrince, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place enemy blocker (Black = enemy to White attacker, can be captured)
        let blocker_pos = Position::new(11, 10).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::Black, blocker_pos);
        board.place_piece(blocker);

        // Place White Rook beyond blocker
        let attacker_pos = Position::new(15, 10).unwrap();
        let attacker = Piece::new(PieceType::Rook, Color::White, attacker_pos);
        board.place_piece(attacker);

        // Rook can capture blocker at (11, 10), but royal is at (10, 10)
        // So Rook cannot reach royal in one move (blocked by blocker)
        // The path from (15, 10) to (10, 10) goes through (11, 10) which has the blocker
        // So attack should NOT be detected
        assert!(!board.is_position_attacked_by_color_for_check(royal_pos, Color::White));

        // But if blocker is at royal position, Rook can attack
        let mut board2 = Board::new();
        board2.place_piece(royal);
        let blocker_at_royal = Piece::new(PieceType::Pawn, Color::Black, royal_pos);
        board2.place_piece(blocker_at_royal);
        board2.place_piece(attacker);

        // Rook can capture piece at royal position
        assert!(board2.is_position_attacked_by_color_for_check(royal_pos, Color::White));
    }

    #[test]
    fn test_shitenno_jumping_range_attack_same_rank() {
        // Test: Shitenno (Range with Jump mode in all directions) attacking on same rank
        // with many pieces in between - should be able to jump over them
        let mut board = Board::new();

        let royal_pos = Position::new(20, 10).unwrap();
        let royal = Piece::new(PieceType::King, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Shitenno far away on the same rank
        let shitenno_pos = Position::new(5, 10).unwrap();
        let shitenno = Piece::new(PieceType::Shitennou, Color::White, shitenno_pos);
        board.place_piece(shitenno);

        // Place many pieces in between (both friendly and enemy)
        for i in 6..20 {
            let blocker_pos = Position::new(i, 10).unwrap();
            let blocker = Piece::new(
                PieceType::Pawn,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                blocker_pos,
            );
            board.place_piece(blocker);
        }

        // Shitenno should be able to attack the king by jumping over all pieces
        assert!(
            board.is_position_attacked_by_color_for_check(royal_pos, Color::White),
            "Shitenno should be able to attack king on same rank with jumping range"
        );
    }

    #[test]
    fn test_shitenno_jumping_range_attack_same_file() {
        // Test: Shitenno attacking on same file (vertical)
        let mut board = Board::new();

        let royal_pos = Position::new(10, 25).unwrap();
        let royal = Piece::new(PieceType::King, Color::Black, royal_pos);
        board.place_piece(royal);

        let shitenno_pos = Position::new(10, 5).unwrap();
        let shitenno = Piece::new(PieceType::Shitennou, Color::White, shitenno_pos);
        board.place_piece(shitenno);

        // Place pieces in between
        for i in 6..25 {
            let blocker_pos = Position::new(10, i).unwrap();
            let blocker = Piece::new(
                PieceType::Pawn,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                blocker_pos,
            );
            board.place_piece(blocker);
        }

        assert!(
            board.is_position_attacked_by_color_for_check(royal_pos, Color::White),
            "Shitenno should be able to attack king on same file with jumping range"
        );
    }

    #[test]
    fn test_shitenno_jumping_range_attack_diagonal() {
        // Test: Shitenno attacking diagonally
        let mut board = Board::new();

        let royal_pos = Position::new(20, 20).unwrap();
        let royal = Piece::new(PieceType::King, Color::Black, royal_pos);
        board.place_piece(royal);

        let shitenno_pos = Position::new(5, 5).unwrap();
        let shitenno = Piece::new(PieceType::Shitennou, Color::White, shitenno_pos);
        board.place_piece(shitenno);

        // Place pieces in between on the diagonal
        for i in 1..15 {
            let blocker_pos = Position::new(5 + i, 5 + i).unwrap();
            let blocker = Piece::new(
                PieceType::Pawn,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                blocker_pos,
            );
            board.place_piece(blocker);
        }

        assert!(
            board.is_position_attacked_by_color_for_check(royal_pos, Color::White),
            "Shitenno should be able to attack king diagonally with jumping range"
        );
    }

    #[test]
    fn test_great_eagle_jumping_range_attack_forward_diagonal() {
        // Test: Great Eagle (promoted Flying Eagle) has jumping range in forward diagonals
        // For White: forward diagonals are SE and SW (rank decreases)
        let mut board = Board::new();

        // Use proper diagonal: from (5, 25) to (20, 10) is SE diagonal (file+, rank-)
        // Both positions are 15 spaces apart in both file and rank
        let royal_pos = Position::new(20, 10).unwrap();
        let royal = Piece::new(PieceType::King, Color::Black, royal_pos);
        board.place_piece(royal);

        // Place Great Eagle (White) at position where it can attack via forward diagonal
        // Forward diagonal for White is SE (file+, rank-) or SW (file-, rank-)
        let great_eagle_pos = Position::new(5, 25).unwrap();
        let great_eagle = Piece::new(PieceType::GreatEagle, Color::White, great_eagle_pos);
        board.place_piece(great_eagle);

        // Place pieces in between on the SE diagonal
        // From (5, 25) to (20, 10): file increases, rank decreases
        for i in 1..15 {
            let blocker_pos = Position::new(5 + i, 25 - i).unwrap();
            let blocker = Piece::new(
                PieceType::Pawn,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                blocker_pos,
            );
            board.place_piece(blocker);
        }

        // Great Eagle should be able to attack via jumping range in forward diagonal
        assert!(
            board.is_position_attacked_by_color_for_check(royal_pos, Color::White),
            "Great Eagle should be able to attack king via forward diagonal jumping range"
        );
    }

    #[test]
    fn test_great_eagle_no_jump_range_attack_other_directions() {
        // Test: Great Eagle has normal range (NoJump) in other directions
        // Should be blocked by pieces
        let mut board = Board::new();

        let royal_pos = Position::new(20, 5).unwrap(); // Same file, different rank
        let royal = Piece::new(PieceType::King, Color::Black, royal_pos);
        board.place_piece(royal);

        let great_eagle_pos = Position::new(5, 5).unwrap();
        let great_eagle = Piece::new(PieceType::GreatEagle, Color::Black, great_eagle_pos);
        board.place_piece(great_eagle);

        // Place a blocker between them (same file, different rank)
        let blocker_pos = Position::new(10, 5).unwrap();
        let blocker = Piece::new(PieceType::Pawn, Color::White, blocker_pos);
        board.place_piece(blocker);

        // Great Eagle should NOT be able to attack (blocked, not a forward diagonal)
        assert!(!board.is_position_attacked_by_color_for_check(royal_pos, Color::Black),
                "Great Eagle should NOT be able to attack when blocked in non-forward-diagonal direction");
    }

    #[test]
    fn test_shitenno_jumping_range_attack_empty_target() {
        // Test: Shitenno can attack empty square with jumping range
        let mut board = Board::new();

        let target_pos = Position::new(20, 10).unwrap();
        // No piece at target - empty square

        let shitenno_pos = Position::new(5, 10).unwrap();
        let shitenno = Piece::new(PieceType::Shitennou, Color::White, shitenno_pos);
        board.place_piece(shitenno);

        // Place pieces in between
        for i in 6..20 {
            let blocker_pos = Position::new(i, 10).unwrap();
            let blocker = Piece::new(
                PieceType::Pawn,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                blocker_pos,
            );
            board.place_piece(blocker);
        }

        assert!(
            board.is_position_attacked_by_color(target_pos, Color::White),
            "Shitenno should be able to attack empty square with jumping range"
        );
    }

    #[test]
    fn test_shitenno_jumping_range_attack_enemy_target() {
        // Test: Shitenno can attack enemy piece with jumping range
        let mut board = Board::new();

        let target_pos = Position::new(20, 10).unwrap();
        let enemy = Piece::new(PieceType::Pawn, Color::Black, target_pos);
        board.place_piece(enemy);

        let shitenno_pos = Position::new(5, 10).unwrap();
        let shitenno = Piece::new(PieceType::Shitennou, Color::White, shitenno_pos);
        board.place_piece(shitenno);

        // Place pieces in between
        for i in 6..20 {
            let blocker_pos = Position::new(i, 10).unwrap();
            let blocker = Piece::new(
                PieceType::Pawn,
                if i % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                },
                blocker_pos,
            );
            board.place_piece(blocker);
        }

        assert!(
            board.is_position_attacked_by_color(target_pos, Color::White),
            "Shitenno should be able to attack enemy piece with jumping range"
        );
    }
}

#[cfg(test)]
mod dense_list_tests {
    use super::*;
    use crate::piece::PieceType;
    fn check(b: &Board) {
        let mut count = 0;
        for color in [Color::Black, Color::White] {
            assert_eq!(
                b.royal_count(color) as usize,
                b.pieces_by_color(color)
                    .iter()
                    .filter(|p| p.piece_type.is_royal())
                    .count()
            );
            let royals: Vec<_> = b
                .pieces_by_color(color)
                .iter()
                .filter(|p| p.piece_type.is_royal())
                .collect();
            let mut indexed = b.royal_squares(color).to_vec();
            indexed.sort_unstable();
            let mut expected: Vec<_> = royals.iter().map(|piece| piece.position).collect();
            expected.sort_unstable();
            assert_eq!(indexed, expected);
            assert_eq!(
                b.single_royal(color),
                if royals.len() == 1 {
                    Some(royals[0].position)
                } else {
                    None
                }
            );
            for (i, p) in b.pieces_by_color(color).iter().enumerate() {
                assert_eq!(b.get_piece(p.position), Some(*p));
                assert_eq!(b.piece_slots[p.position.to_index()] as usize, i);
                count += 1;
            }
        }
        assert_eq!(b.squares.iter().flatten().count(), count);
        for (i, sq) in b.squares.iter().enumerate() {
            for color in [Color::Black, Color::White] {
                let marked = b.occupied_by_color(color)[i / 64] & (1u64 << (i % 64)) != 0;
                assert_eq!(
                    marked,
                    sq.is_some_and(|p| p.color == color),
                    "square {i} {color:?}"
                );
                for group in Group::ALL {
                    let marked = b.group(group, color)[i / 64] & (1u64 << (i % 64)) != 0;
                    assert_eq!(
                        marked,
                        sq.is_some_and(
                            |p| p.color == color && group.contains(&p, b.victim_kinds.as_ref())
                        ),
                        "{group:?} square {i} {color:?}"
                    );
                }
            }
            if sq.is_none() {
                assert_eq!(b.piece_slots[i], u16::MAX);
            }
        }
    }

    #[test]
    fn attack_candidate_iteration_matches_full_army_scan() {
        let mut board = Board::new();
        for (i, &kind) in crate::eval::ALL_PIECE_TYPES.iter().enumerate() {
            let pos = Position::from_index((i * 37) % (36 * 36)).unwrap();
            let color = if i % 2 == 0 {
                Color::Black
            } else {
                Color::White
            };
            let mut piece = Piece::new(kind, color, pos);
            piece.is_promoted = i % 3 == 0;
            board.place_piece(piece);
        }
        for square in (0..36 * 36).step_by(7) {
            let pos = Position::from_index(square).unwrap();
            for color in [Color::Black, Color::White] {
                for for_check in [false, true] {
                    assert_eq!(
                        board.is_position_attacked_by_color_filtered(pos, color, for_check),
                        is_position_attacked_by_color_impl(&board, pos, color, for_check),
                        "square {square}, {color:?}, for_check={for_check}"
                    );
                }
            }
        }
    }
    #[test]
    fn square_indices_survive_replacements_moves_removals_and_clone() {
        let mut b = Board::new();
        for i in 0..500 {
            if i == 100 {
                assert!(b.large_victims(Color::Black).is_none());
                let mut kinds = vec![[false; 2]; crate::eval::ALL_PIECE_TYPES.len()];
                kinds[PieceType::Tengu as usize] = [true; 2];
                b.track_large_victims(kinds.into());
                assert!(b.large_victims(Color::Black).unwrap().next().is_some());
            }
            let from = Position::new((i % 36) as u8, ((i / 36) % 10) as u8).unwrap();
            let to = Position::new(((i * 7) % 36) as u8, 14).unwrap();
            let color = if i % 2 == 0 {
                Color::Black
            } else {
                Color::White
            };
            let kind = if i % 17 == 0 {
                PieceType::King
            } else if i % 5 == 0 {
                PieceType::Tengu
            } else {
                PieceType::Pawn
            };
            b.place_piece(Piece::new(kind, color, from));
            b.place_piece(Piece::new(PieceType::Rook, color.opposite(), to));
            check(&b);
            b.move_piece(from, to);
            check(&b);
            let mut copy = b.clone();
            copy.remove_piece(to);
            check(&copy);
            check(&b);
            if i % 3 == 0 {
                b.remove_piece(to);
            }
        }
        check(&b);
    }
    #[test]
    fn royal_indices_survive_friendly_replacement_and_independent_clones() {
        for color in [Color::Black, Color::White] {
            let from = Position::new(8, 8).unwrap();
            let to = Position::new(9, 9).unwrap();
            let king = Piece::new(PieceType::King, color, from);
            let prince = Piece::new(PieceType::CrownPrince, color, to);
            let mut board = Board::new();
            board.place_piece(king);
            board.place_piece(prince);
            check(&board);
            assert_eq!(board.royal_count(color), 2);
            assert_eq!(board.single_royal(color), None);
            let before = board.clone();

            // Board's low-level API permits this replacement, although normal
            // GameState move validation rejects landing on a friendly piece.
            assert_eq!(board.move_piece(from, to), Some(prince));
            check(&board);
            assert_eq!(board.royal_squares(color), &[to]);
            assert_eq!(board.royal_count(color), 1);
            assert_eq!(board.single_royal(color), Some(to));
            assert_eq!(board.get_piece(to).unwrap().piece_type, PieceType::King);
            check(&before);
            assert_eq!(before.royal_count(color), 2);
            assert_eq!(before.get_piece(from), Some(king));
            assert_eq!(before.get_piece(to), Some(prince));

            // Replacing the remaining royal with the opposite color updates
            // both indices; mutating its clone must not alter the original.
            board.place_piece(Piece::new(PieceType::CrownPrince, color.opposite(), to));
            check(&board);
            assert!(board.royal_squares(color).is_empty());
            assert_eq!(board.royal_count(color), 0);
            assert_eq!(board.single_royal(color), None);
            assert_eq!(board.royal_squares(color.opposite()), &[to]);
            assert_eq!(board.single_royal(color.opposite()), Some(to));
            let mut copied = board.clone();
            copied.remove_piece(to);
            check(&copied);
            check(&board);
            assert_eq!(copied.royal_count(color.opposite()), 0);
            assert_eq!(board.royal_squares(color.opposite()), &[to]);
        }
    }

    #[test]
    fn same_square_move_keeps_index_consistent() {
        let mut b = Board::new();
        let pos = Position::new(0, 0).unwrap();
        b.place_piece(Piece::new(PieceType::King, Color::Black, pos));
        assert_eq!(b.move_piece(pos, pos), None);
        check(&b);
    }
}
