use crate::board::Board;
use crate::move_simulation::{BoardAfterStep, BoardLike};
use crate::movement::MovementConfig;
use crate::path_utils;
use crate::piece::{Color, Piece, PieceType};
use crate::position::Position;
use std::sync::{Arc, OnceLock};

/// Stage B only needs Free Eagles and pieces with a TwoStep capability.
/// Base-type variants keep the dynamic path because their movement identity
/// need not match the displayed piece type.
fn has_multi_leg_moves(piece: &Piece) -> bool {
    if piece.piece_type == PieceType::FreeEagle {
        return true;
    }
    if piece.base_piece_type.is_some() {
        return MovementConfig::for_piece(piece)
            .capabilities
            .iter()
            .any(|cap| {
                matches!(
                    cap,
                    crate::movement::types::MovementCapability::TwoStep { .. }
                )
            });
    }
    static TABLE: OnceLock<Vec<[bool; 2]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut flags = vec![[false; 2]; 303];
        for &kind in crate::eval::ALL_PIECE_TYPES {
            let idx = kind as usize;
            if idx >= flags.len() {
                continue;
            }
            let mut candidate = Piece::new(kind, Color::Black, Position::new(0, 0).unwrap());
            for promoted in [false, true] {
                candidate.is_promoted = promoted;
                flags[idx][promoted as usize] = MovementConfig::for_piece(&candidate)
                    .capabilities
                    .iter()
                    .any(|cap| {
                        matches!(
                            cap,
                            crate::movement::types::MovementCapability::TwoStep { .. }
                        )
                    });
            }
        }
        flags
    });
    table
        .get(piece.piece_type as usize)
        .map(|entry| entry[piece.is_promoted as usize])
        .unwrap_or(true)
}

/// First-step directions of pieces that only have Simple / non-jumping Range
/// moves, per piece type and colour (`None` for anything that can leap, jump,
/// sweep, or move in two legs, and for the promotion-dependent Whale / Rain
/// Dragon configs).
fn step_only_dirs(piece: &Piece) -> Option<u8> {
    use crate::movement::types::{BlockingMode, MovementCapability};
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<[Option<u8>; 2]>> = OnceLock::new();
    if matches!(piece.piece_type, PieceType::Whale | PieceType::RainDragon) {
        return None;
    }
    let table = TABLE.get_or_init(|| {
        let mut t = vec![[None; 2]; 303];
        for &pt in crate::eval::ALL_PIECE_TYPES {
            let mut dirs = 0u8;
            let mut ok = true;
            for cap in &MovementConfig::for_piece_type(pt).capabilities {
                match cap {
                    MovementCapability::Simple { directions, .. }
                    | MovementCapability::Range {
                        directions,
                        blocking: BlockingMode::NoJump,
                        ..
                    } => dirs |= *directions,
                    _ => ok = false,
                }
            }
            if ok && (pt as usize) < t.len() {
                for (i, c) in [Color::Black, Color::White].into_iter().enumerate() {
                    t[pt as usize][i] = Some(
                        crate::movement::MovementGenerator::adjust_directions_for_color(dirs, c),
                    );
                }
            }
        }
        t
    });
    table
        .get(piece.piece_type as usize)?
        .get((piece.color == Color::White) as usize)
        .copied()
        .flatten()
}

#[cfg(test)]
mod two_step_dedup_tests {
    use super::*;

    #[test]
    fn stage_b_filter_matches_movement_configurations() {
        for &kind in crate::eval::ALL_PIECE_TYPES {
            for color in [Color::Black, Color::White] {
                for promoted in [false, true] {
                    let mut piece = Piece::new(kind, color, Position::new(18, 18).unwrap());
                    piece.is_promoted = promoted;
                    for base in [None, Some(PieceType::Pawn)] {
                        piece.base_piece_type = base;
                        let expected = kind == PieceType::FreeEagle
                            || MovementConfig::for_piece(&piece)
                                .capabilities
                                .iter()
                                .any(|cap| {
                                    matches!(
                                        cap,
                                        crate::movement::types::MovementCapability::TwoStep { .. }
                                    )
                                });
                        assert_eq!(
                            has_multi_leg_moves(&piece),
                            expected,
                            "{kind:?} {color:?} {promoted} base={base:?}"
                        );
                    }
                }
            }
        }
    }

    fn raw_two_step_moves(state: &GameState, piece: &Piece) -> Vec<Move> {
        let mut out = Vec::new();
        for capability in &MovementConfig::for_piece(piece).capabilities {
            if let crate::movement::types::MovementCapability::TwoStep { first, second } =
                capability
            {
                for mid in crate::movement::MovementGenerator::capability_landings(
                    piece,
                    &state.board,
                    first.as_ref(),
                ) {
                    let mut at_mid = *piece;
                    at_mid.position = mid;
                    let after_first = BoardAfterStep::new(&state.board, *piece, mid);
                    for target in crate::movement::MovementGenerator::capability_landings(
                        &at_mid,
                        &after_first,
                        second.as_ref(),
                    ) {
                        if capability.allows_two_step_continuation(
                            &state.board,
                            piece.position,
                            mid,
                            target,
                        ) {
                            state.push_two_step_moves(&mut out, piece, mid, target, None);
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn omitted_empty_routes_reach_the_same_search_state() {
        for kind in [
            PieceType::HookMover,
            PieceType::Tengu,
            PieceType::Capricorn,
            PieceType::Peacock,
        ] {
            let mut state = GameState::new();
            let piece = Piece::new(kind, Color::Black, Position::new(18, 18).unwrap());
            state.place_piece(piece);
            state.place_piece(Piece::new(
                PieceType::Pawn,
                Color::White,
                Position::new(22, 22).unwrap(),
            ));
            state.set_turns_without_capture_or_promotion(PROGRESS_DRAW_LIMIT - 1);
            let kept = state.generate_legal_moves_for_pieces(&[piece]);
            let raw = raw_two_step_moves(&state, &piece);
            let mut omitted = 0;
            for mv in raw {
                if kept.contains(&mv) {
                    continue;
                }
                omitted += 1;
                assert!(
                    state.board.get_piece(mv.intermediate().unwrap()).is_none(),
                    "capturing intermediate was omitted: {mv:?}"
                );
                let mut omitted_state = state.clone();
                omitted_state
                    .make_move_for_search(mv.clone())
                    .expect("raw route applies");
                assert!(
                    kept.iter().any(|candidate| {
                        if candidate.from != mv.from
                            || candidate.to != mv.to
                            || candidate.promoted != mv.promoted
                        {
                            return false;
                        }
                        let mut kept_state = state.clone();
                        if kept_state.make_move_for_search(candidate.clone()).is_none() {
                            return false;
                        }
                        kept_state.hash == omitted_state.hash
                            && kept_state.current_turn == omitted_state.current_turn
                            && kept_state.turns_without_capture_or_promotion
                                == omitted_state.turns_without_capture_or_promotion
                            && kept_state.rep_history == omitted_state.rep_history
                            && kept_state.board.pieces_by_color(Color::Black)
                                == omitted_state.board.pieces_by_color(Color::Black)
                            && kept_state.board.pieces_by_color(Color::White)
                                == omitted_state.board.pieces_by_color(Color::White)
                    }),
                    "no equivalent route kept for {mv:?}"
                );
            }
            assert!(omitted > 0, "fixture did not exercise dedup for {kind:?}");
        }
    }
}

/// True when a step/slide-only piece has no empty or enemy square on any of its
/// first steps, so it has no moves. Exact shortcut for move generation.
fn is_boxed_in(piece: &Piece, board: &Board) -> bool {
    let Some(dirs) = step_only_dirs(piece) else {
        return false;
    };
    for dir in crate::movement::direction::direction_iter(dirs) {
        let (df, dr) = dir.to_offset();
        if let Some(sq) = piece.position.offset(df, dr) {
            match board.get_piece(sq) {
                Some(q) if q.color == piece.color => {}
                _ => return false,
            }
        }
    }
    true
}

/// Generated Free Eagle routes fit inline. The boxed fallback retains the
/// existing ability to deserialize or construct arbitrarily long routes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MovePath {
    storage: MovePathStorage,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
// Inline padding is zero-filled and private; overflow starts strictly above
// five squares. These canonical forms make derived equality logical equality.
enum MovePathStorage {
    Inline {
        positions: [Position; 5],
        len: u8,
    },
    // A single pointer keeps Move at 24 B. Vec or Box<[Position]> would enlarge
    // the common inline variant and every Move to 32 B; the lint assumption
    // that this extra indirection is wasteful does not apply to this fallback.
    #[allow(clippy::box_collection)]
    Overflow(Box<Vec<Position>>),
}

impl MovePath {
    fn push(&mut self, position: Position) {
        match &mut self.storage {
            MovePathStorage::Inline { positions, len } if (*len as usize) < positions.len() => {
                positions[*len as usize] = position;
                *len += 1;
            }
            MovePathStorage::Overflow(positions) => positions.push(position),
            MovePathStorage::Inline { .. } => {
                let mut positions = self.to_vec();
                positions.push(position);
                self.storage = MovePathStorage::Overflow(Box::new(positions));
            }
        }
    }
}

impl std::ops::Deref for MovePath {
    type Target = [Position];
    fn deref(&self) -> &[Position] {
        match &self.storage {
            MovePathStorage::Inline { positions, len } => &positions[..*len as usize],
            MovePathStorage::Overflow(positions) => positions,
        }
    }
}

impl From<&[Position]> for MovePath {
    fn from(path: &[Position]) -> Self {
        if path.len() <= 5 {
            let mut positions = [Position::new(0, 0).unwrap(); 5];
            positions[..path.len()].copy_from_slice(path);
            Self {
                storage: MovePathStorage::Inline {
                    positions,
                    len: path.len() as u8,
                },
            }
        } else {
            Self {
                storage: MovePathStorage::Overflow(Box::new(path.to_vec())),
            }
        }
    }
}

impl<const N: usize> From<[Position; N]> for MovePath {
    fn from(path: [Position; N]) -> Self {
        Self::from(path.as_slice())
    }
}

impl From<Vec<Position>> for MovePath {
    fn from(path: Vec<Position>) -> Self {
        if path.len() <= 5 {
            Self::from(path.as_slice())
        } else {
            Self {
                storage: MovePathStorage::Overflow(Box::new(path)),
            }
        }
    }
}

impl<'a> IntoIterator for &'a MovePath {
    type Item = &'a Position;
    type IntoIter = std::slice::Iter<'a, Position>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl serde::Serialize for MovePath {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self[..].serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for MovePath {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<Position>::deserialize(deserializer).map(Self::from)
    }
}

impl PartialEq<Vec<Position>> for MovePath {
    fn eq(&self, other: &Vec<Position>) -> bool {
        &self[..] == other.as_slice()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MoveData {
    Standard,
    TwoStep { intermediate: Position },
    FreeEagle { path: MovePath },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Move {
    pub from: Position,
    pub to: Position,
    pub promoted: bool, // Whether this move resulted in promotion
    pub data: MoveData,
}

impl Move {
    pub fn new(from: Position, to: Position) -> Move {
        Move {
            from,
            to,
            promoted: false,
            data: MoveData::Standard,
        }
    }

    pub fn new_with_promotion(from: Position, to: Position, promoted: bool) -> Move {
        Move {
            from,
            to,
            promoted,
            data: MoveData::Standard,
        }
    }

    pub fn new_two_step(from: Position, intermediate: Position, to: Position) -> Move {
        Move {
            from,
            to,
            promoted: false,
            data: MoveData::TwoStep { intermediate },
        }
    }

    pub fn new_two_step_with_promotion(
        from: Position,
        intermediate: Position,
        to: Position,
        promoted: bool,
    ) -> Move {
        Move {
            from,
            to,
            promoted,
            data: MoveData::TwoStep { intermediate },
        }
    }

    pub fn new_free_eagle(from: Position, to: Position, path: impl Into<MovePath>) -> Move {
        Move {
            from,
            to,
            promoted: false,
            data: MoveData::FreeEagle { path: path.into() },
        }
    }

    // Helper methods for accessing enum data
    pub fn intermediate(&self) -> Option<Position> {
        match &self.data {
            MoveData::TwoStep { intermediate } => Some(*intermediate),
            _ => None,
        }
    }

    pub fn free_eagle_path(&self) -> Option<&[Position]> {
        match &self.data {
            MoveData::FreeEagle { path } => Some(path),
            _ => None,
        }
    }

    pub fn is_two_step(&self) -> bool {
        matches!(self.data, MoveData::TwoStep { .. })
    }

    pub fn is_free_eagle(&self) -> bool {
        matches!(self.data, MoveData::FreeEagle { .. })
    }
}

/// Undo token for [`GameState::make_move_for_search`] / [`GameState::unmake_move_for_search`].
#[derive(Debug, Clone)]
pub struct SearchUndo {
    final_to: Position,
    original_mover: Piece,
    removed: Vec<(Position, Piece)>,
    prev_turn: Color,
    prev_draw: u32,
    prev_hash: u64,
    /// Length of `rep_history` before this move was pushed.
    prev_rep_len: usize,
    prev_eval_inc: Option<crate::eval::EvalInc>,
    nnue_snapshot: Option<crate::nnue::Snapshot>,
}

/// Occurrences of the same position (pieces + STM) that adjudicate a draw.
pub const FIVEFOLD_REPETITION: usize = 5;
/// In search, score as draw once a position has occurred this many times on the path.
pub const SEARCH_REPETITION_DRAW: usize = 2;
/// Consecutive turns without capture, promotion, or irreversible progress
/// that adjudicate a draw.
pub const PROGRESS_DRAW_LIMIT: u32 = 100;

/// Filters for [`GameState::generate_legal_moves_mode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegalMoveGen {
    /// Full pseudo-legal move list.
    All,
    /// Only moves that capture an enemy (for quiescence).
    CapturesOnly,
    /// All moves except quiet two-step / quiet FreeEagle multi-leg (main-search stage A).
    WithoutQuietMultiLeg,
    /// Only quiet two-step / quiet FreeEagle multi-leg (main-search stage B).
    QuietMultiLegOnly,
}

#[derive(Clone)]
pub struct GameState {
    board: Board,
    current_turn: Color,
    move_history: Vec<Move>,
    turns_without_capture_or_promotion: u32, // progress-draw: resets on capture/promo/irreversible
    /// Incremental Zobrist key (see [`crate::zobrist`]).
    hash: u64,
    /// Repetition keys after each position (including the current one).
    rep_history: Vec<u64>,
    /// Immutable history prefix indexed once at a search root. The short
    /// search suffix remains in `rep_history`, so make/unmake needs no map work.
    rep_prefix: Option<Arc<RepetitionPrefix>>,
    /// Search-only incremental material/PST; `None` outside a bound search.
    eval_inc: Option<crate::eval::EvalInc>,
    pub(crate) nnue: Option<crate::nnue::Accumulator>,
}

/// Mutable board edit whose completion refreshes position-dependent state.
/// Dereferences to [`Board`]; dropping a mutated guard rebuilds the hash and
/// seeds repetition for the edited position, as [`GameState::place_piece`] does.
pub struct BoardEdit<'a> {
    state: &'a mut GameState,
    dirty: bool,
}

impl std::ops::Deref for BoardEdit<'_> {
    type Target = Board;

    fn deref(&self) -> &Self::Target {
        &self.state.board
    }
}

impl std::ops::DerefMut for BoardEdit<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.dirty = true;
        &mut self.state.board
    }
}

impl Drop for BoardEdit<'_> {
    fn drop(&mut self) {
        if self.dirty {
            self.state.eval_inc = None;
            self.state.nnue = None;
            self.state.recompute_hash();
            self.state.reset_rep_history();
        }
    }
}

struct RepetitionPrefix {
    len: usize,
    counts: Vec<(u64, usize)>,
    /// Zobrist low bits cheaply rule out most keys before the binary search.
    /// Collisions only cause a full-key lookup; they never establish a repeat.
    present: [u64; 256],
}

impl RepetitionPrefix {
    fn count(&self, key: u64) -> usize {
        let bit = key as usize & (256 * 64 - 1);
        if self.present[bit / 64] & (1 << (bit % 64)) == 0 {
            return 0;
        }
        self.counts
            .binary_search_by_key(&key, |&(hash, _)| hash)
            .map_or(0, |index| self.counts[index].1)
    }
}

enum ApplyOutcome {
    Failed,
    Ok {
        intermediate: Option<Position>,
        final_to: Position,
    },
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

impl GameState {
    pub fn new() -> GameState {
        let mut state = GameState {
            board: Board::new(),
            current_turn: Color::Black,
            move_history: Vec::new(),
            turns_without_capture_or_promotion: 0,
            hash: 0,
            rep_history: Vec::new(),
            rep_prefix: None,
            eval_inc: None,
            nnue: None,
        };
        state.recompute_hash();
        state.reset_rep_history();
        state
    }

    /// Current Zobrist key (maintained incrementally across search make/unmake).
    #[inline]
    pub fn hash(&self) -> u64 {
        self.hash
    }

    /// Pieces + side-to-move key used for fivefold / search repetition.
    #[inline]
    pub fn repetition_key(&self) -> u64 {
        crate::zobrist::repetition_key(self)
    }

    pub fn recompute_hash(&mut self) {
        self.hash = crate::zobrist::compute(self);
    }

    /// Clear and seed `rep_history` with the current position key.
    pub fn reset_rep_history(&mut self) {
        self.rep_prefix = None;
        self.rep_history.clear();
        self.rep_history.push(self.repetition_key());
    }

    /// Push the current repetition key (after a move or null-move side flip).
    pub fn push_repetition_key(&mut self) {
        self.rep_history.push(self.repetition_key());
    }

    /// Pop the last repetition key (search unmake / null-move undo).
    pub fn pop_repetition_key(&mut self) {
        self.rep_history.pop();
        self.invalidate_shortened_repetition_prefix();
    }

    fn invalidate_shortened_repetition_prefix(&mut self) {
        if self
            .rep_prefix
            .as_ref()
            .is_some_and(|prefix| prefix.len > self.rep_history.len())
        {
            self.rep_prefix = None;
        }
    }

    /// Prepare position-dependent caches on the search's private working copy.
    pub(crate) fn prepare_search(&mut self) {
        self.board.prepare_search_cache();
        self.prepare_search_repetition();
    }

    /// Index a long immutable game history before exploring a search tree.
    /// This includes every prior position, irrespective of progress resets.
    pub(crate) fn prepare_search_repetition(&mut self) {
        if self.rep_history.len() < 128 {
            return;
        }
        let mut keys = self.rep_history.clone();
        keys.sort_unstable();
        let mut counts: Vec<(u64, usize)> = Vec::with_capacity(keys.len());
        let mut present = [0u64; 256];
        for key in keys {
            if let Some(last) = counts.last_mut().filter(|last| last.0 == key) {
                last.1 += 1;
            } else {
                counts.push((key, 1));
                let bit = key as usize & (256 * 64 - 1);
                present[bit / 64] |= 1 << (bit % 64);
            }
        }
        self.rep_prefix = Some(Arc::new(RepetitionPrefix {
            len: self.rep_history.len(),
            counts,
            present,
        }));
    }

    /// How many times the current position key appears in `rep_history`.
    pub fn repetition_count(&self) -> usize {
        let key = self.repetition_key();
        if let Some(prefix) = &self.rep_prefix {
            prefix.count(key)
                + self.rep_history[prefix.len..]
                    .iter()
                    .filter(|&&k| k == key)
                    .count()
        } else {
            self.rep_history.iter().filter(|&&k| k == key).count()
        }
    }

    /// Draw when the same position (pieces + STM) has occurred five times.
    pub fn is_draw_by_fivefold_repetition(&self) -> bool {
        self.repetition_count() >= FIVEFOLD_REPETITION
    }

    /// Search: treat as draw once this position has occurred twice on the path.
    pub fn is_repetition_draw_for_search(&self) -> bool {
        self.repetition_count() >= SEARCH_REPETITION_DRAW
    }

    pub fn get_board(&self) -> &Board {
        &self.board
    }

    /// Edit the board, refreshing caches/hash/repetition when the guard drops.
    /// Keep the guard in a scope to batch multiple edits into one refresh.
    pub fn get_board_mut(&mut self) -> BoardEdit<'_> {
        BoardEdit {
            state: self,
            dirty: false,
        }
    }

    /// Incremental eval cache used by search make/unmake.
    pub fn eval_inc(&self) -> Option<&crate::eval::EvalInc> {
        self.eval_inc.as_ref()
    }

    /// Run a make/unmake legality probe without updating either evaluator.
    /// The callback must restore the position and must not evaluate it. Board
    /// mutation and undo still follow the usual path, including traversal order.
    pub(crate) fn with_rule_only_probe<R>(&mut self, probe: impl FnOnce(&mut Self) -> R) -> R {
        let eval_inc = self.eval_inc.take();
        let nnue = self.nnue.take();
        let result = probe(self);
        self.eval_inc = eval_inc;
        self.nnue = nnue;
        result
    }

    /// Rebuild incremental eval if missing or built for a different weight seed.
    pub fn ensure_eval_inc(&mut self, weights: &crate::eval::EvalWeights) {
        match &weights.nnue_runtime {
            Some(net) if !self.nnue.as_ref().is_some_and(|a| a.matches(net)) => {
                self.nnue = Some(crate::nnue::Accumulator::new(net.clone(), &self.board));
            }
            None => self.nnue = None,
            _ => {}
        }
        if self
            .eval_inc
            .as_ref()
            .is_some_and(|inc| inc.matches(weights))
        {
            return;
        }
        self.eval_inc = Some(crate::eval::EvalInc::from_board(&self.board, weights));
    }

    pub fn get_current_turn(&self) -> Color {
        self.current_turn
    }

    pub fn set_current_turn(&mut self, turn: Color) {
        if turn == self.current_turn {
            return;
        }
        self.hash ^= crate::zobrist::side_key(self.current_turn);
        self.hash ^= crate::zobrist::side_key(turn);
        self.current_turn = turn;
    }

    /// Place a piece on the board (for initial setup)
    pub fn place_piece(&mut self, piece: Piece) {
        self.board.place_piece(piece);
        self.eval_inc = None;
        self.nnue = None;
        self.recompute_hash();
        self.reset_rep_history();
    }

    /// Remove a piece from the board, if any
    pub fn remove_piece(&mut self, pos: Position) -> Option<Piece> {
        let piece = self.board.get_piece(pos);
        if piece.is_some() {
            self.board.remove_piece(pos);
            self.eval_inc = None;
            self.nnue = None;
            self.recompute_hash();
            self.reset_rep_history();
        }
        piece
    }

    /// Clear all pieces from the board (keeps turn / history / draw counter)
    pub fn clear_board(&mut self) {
        self.board = Board::new();
        self.eval_inc = None;
        self.nnue = None;
        self.recompute_hash();
        self.reset_rep_history();
    }

    pub fn get_turns_without_capture_or_promotion(&self) -> u32 {
        self.turns_without_capture_or_promotion
    }

    pub fn set_turns_without_capture_or_promotion(&mut self, turns: u32) {
        if turns == self.turns_without_capture_or_promotion {
            return;
        }
        self.hash ^= crate::zobrist::draw_key(self.turns_without_capture_or_promotion);
        self.hash ^= crate::zobrist::draw_key(turns);
        self.turns_without_capture_or_promotion = turns;
    }

    /// Replace board and turn from a snapshot, clearing in-engine move history
    pub fn restore_position(&mut self, board: Board, turn: Color, draw_counter: u32) {
        self.board = board;
        self.current_turn = turn;
        self.move_history.clear();
        self.turns_without_capture_or_promotion = draw_counter;
        self.eval_inc = None;
        self.nnue = None;
        self.recompute_hash();
        self.reset_rep_history();
    }

    /// Mirror a position across both axes (for White setup)
    /// Black position (file, rank) -> White position (35 - file, 35 - rank)
    fn mirror_position(file: u8, rank: u8) -> (u8, u8) {
        (35 - file, 35 - rank)
    }

    /// Place a piece for Black and its mirrored version for White
    /// This ensures White's setup is an exact mirror of Black's
    fn place_piece_mirrored(&mut self, piece_type: PieceType, file: u8, rank: u8) {
        // Place Black piece (board-only; hash refreshed at end of setup).
        let black_piece = Piece::new(piece_type, Color::Black, Position::new(file, rank).unwrap());
        self.board.place_piece(black_piece);

        // Place White piece at mirrored position
        let (white_file, white_rank) = Self::mirror_position(file, rank);
        let white_piece = Piece::new(
            piece_type,
            Color::White,
            Position::new(white_file, white_rank).unwrap(),
        );
        self.board.place_piece(white_piece);
    }

    /// Place pieces from a list, automatically mirroring for White
    /// Takes a vector of (file, rank, Option<PieceType>) for Black positions
    fn place_pieces_mirrored(&mut self, pieces: Vec<(u8, u8, Option<PieceType>)>) {
        for (file, rank, piece_type_opt) in pieces {
            if let Some(piece_type) = piece_type_opt {
                self.place_piece_mirrored(piece_type, file, rank);
            }
        }
    }

    /// Set up the initial board position with kings and pawns
    /// - Kings: file 16 (17th from left), on back ranks (rank 0 for Black, rank 35 for White)
    /// - Pawns: on rank 10 for Black, rank 25 for White, all files
    pub fn setup_initial_position(&mut self) {
        // Clear the board and any position-dependent evaluation caches first.
        self.board = Board::new();
        self.eval_inc = None;
        self.nnue = None;

        // Place back rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Note: This includes King, CrownPrince, GoldGenerals, LeftGeneral, RightGeneral, and RearStandards
        // Order: L, TS, RR, W, DM, ML, LO, BC, HR, FR, ED, CD, FB, Q, RS, LG, G, K, CP, G, RG, RS, Q, FB, WO, ED, FR, HR, BC, LO, MR, DM, W, RR, WT, L
        let back_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 0, Some(PieceType::Lance)),               // L
            (1, 0, Some(PieceType::TurtleSnake)),         // TS
            (2, 0, Some(PieceType::RunningRabbit)),       // RR
            (3, 0, Some(PieceType::Whale)),               // W
            (4, 0, Some(PieceType::FireDemon)),           // DM
            (5, 0, Some(PieceType::LeftMountainEagle)),   // ML
            (6, 0, Some(PieceType::Tengu)),               // LO
            (7, 0, Some(PieceType::BeastCadet)),          // BC
            (8, 0, Some(PieceType::RunningHorse)),        // HR
            (9, 0, Some(PieceType::FreeDemon)),           // FR
            (10, 0, Some(PieceType::EarthDragon)),        // ED
            (11, 0, Some(PieceType::CeramicDove)),        // CD
            (12, 0, Some(PieceType::FreeBaku)),           // FB
            (13, 0, Some(PieceType::FreeKing)),           // Q
            (14, 0, Some(PieceType::RearStandard)),       // RS
            (15, 0, Some(PieceType::LeftGeneral)),        // LG
            (16, 0, Some(PieceType::GoldGeneral)),        // G
            (17, 0, Some(PieceType::King)),               // K
            (18, 0, Some(PieceType::CrownPrince)),        // CP
            (19, 0, Some(PieceType::GoldGeneral)),        // G
            (20, 0, Some(PieceType::RightGeneral)),       // RG
            (21, 0, Some(PieceType::RearStandard)),       // RS
            (22, 0, Some(PieceType::FreeKing)),           // Q
            (23, 0, Some(PieceType::FreeBaku)),           // FB
            (24, 0, Some(PieceType::WoodenDove)),         // WO
            (25, 0, Some(PieceType::EarthDragon)),        // ED
            (26, 0, Some(PieceType::FreeDemon)),          // FR
            (27, 0, Some(PieceType::RunningHorse)),       // HR
            (28, 0, Some(PieceType::BeastCadet)),         // BC
            (29, 0, Some(PieceType::Tengu)),              // LO
            (30, 0, Some(PieceType::RightMountainEagle)), // MR
            (31, 0, Some(PieceType::FireDemon)),          // DM
            (32, 0, Some(PieceType::Whale)),              // W
            (33, 0, Some(PieceType::RunningRabbit)),      // RR
            (34, 0, Some(PieceType::WhiteTiger)),         // WT
            (35, 0, Some(PieceType::Lance)),              // L
        ];

        self.place_pieces_mirrored(back_rank);

        // Place 2nd rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: RV, WE, TD, FS, CO, RA, FO, MS, RP, RU, SS, GR, RT, BA, BD, WR, S, NK, DE, S, GU, YA, BA, RT, GR, SS, RU, RP, MS, FO, RA, CO, FS, TD, FG, RV
        let second_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 1, Some(PieceType::ReverseChariot)),    // RV
            (1, 1, Some(PieceType::WhiteElephant)),     // WE
            (2, 1, Some(PieceType::Turtledove)),        // TD
            (3, 1, Some(PieceType::FlyingSwallow)),     // FS
            (4, 1, Some(PieceType::FowlOfficer)),       // CO
            (5, 1, Some(PieceType::RainDragon)),        // RA
            (6, 1, Some(PieceType::ForestDemon)),       // FO
            (7, 1, Some(PieceType::MountainStag)),      // MS
            (8, 1, Some(PieceType::RunningPup)),        // RP
            (9, 1, Some(PieceType::RunningSerpent)),    // RU
            (10, 1, Some(PieceType::SideSerpent)),      // SS
            (11, 1, Some(PieceType::GreatDove)),        // GR
            (12, 1, Some(PieceType::RunningTiger)),     // RT
            (13, 1, Some(PieceType::RunningBear)),      // BA
            (14, 1, Some(PieceType::Rasetsu)),          // BD
            (15, 1, Some(PieceType::Rikishi)),          // WR
            (16, 1, Some(PieceType::SilverGeneral)),    // S
            (17, 1, Some(PieceType::NeighboringKing)),  // NK
            (18, 1, Some(PieceType::DrunkenElephant)),  // DE
            (19, 1, Some(PieceType::SilverGeneral)),    // S
            (20, 1, Some(PieceType::Kongou)),           // GU
            (21, 1, Some(PieceType::Yasha)),            // YA
            (22, 1, Some(PieceType::RunningBear)),      // BA
            (23, 1, Some(PieceType::RunningTiger)),     // RT
            (24, 1, Some(PieceType::GreatDove)),        // GR
            (25, 1, Some(PieceType::SideSerpent)),      // SS
            (26, 1, Some(PieceType::RunningSerpent)),   // RU
            (27, 1, Some(PieceType::RunningPup)),       // RP
            (28, 1, Some(PieceType::MountainStag)),     // MS
            (29, 1, Some(PieceType::ForestDemon)),      // FO
            (30, 1, Some(PieceType::RainDragon)),       // RA
            (31, 1, Some(PieceType::FowlOfficer)),      // CO
            (32, 1, Some(PieceType::FlyingSwallow)),    // FS
            (33, 1, Some(PieceType::Turtledove)),       // TD
            (34, 1, Some(PieceType::FragrantElephant)), // FG
            (35, 1, Some(PieceType::ReverseChariot)),   // RV
        ];

        self.place_pieces_mirrored(second_rank);

        // Place 3rd rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: GC, SI, RN, RW, BG, RO, LT, LE, BO, WD, FP, RB, OK, PC, WA, FI, C, KM, PM, C, FI, WA, PC, OK, RB, FP, WD, BO, RI, TT, RO, BG, RW, RN, SI, GC
        let third_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 2, Some(PieceType::GoldenChariot)),  // GC
            (1, 2, Some(PieceType::SideDragon)),     // SI
            (2, 2, Some(PieceType::RunningStag)),    // RN
            (3, 2, Some(PieceType::RunningWolf)),    // RW
            (4, 2, Some(PieceType::BishopGeneral)),  // BG
            (5, 2, Some(PieceType::FlyingGeneral)),  // RO
            (6, 2, Some(PieceType::LeftTiger)),      // LT
            (7, 2, Some(PieceType::LeftDragon)),     // LE
            (8, 2, Some(PieceType::BeastOfficer)),   // BO
            (9, 2, Some(PieceType::WindDragon)),     // WD
            (10, 2, Some(PieceType::FreePup)),       // FP
            (11, 2, Some(PieceType::RushingBird)),   // RB
            (12, 2, Some(PieceType::OldKite)),       // OK
            (13, 2, Some(PieceType::Peacock)),       // PC
            (14, 2, Some(PieceType::WaterDragon)),   // WA
            (15, 2, Some(PieceType::FireDragon)),    // FI
            (16, 2, Some(PieceType::CopperGeneral)), // C
            (17, 2, Some(PieceType::KirinMaster)),   // KM
            (18, 2, Some(PieceType::PhoenixMaster)), // PM
            (19, 2, Some(PieceType::CopperGeneral)), // C
            (20, 2, Some(PieceType::FireDragon)),    // FI
            (21, 2, Some(PieceType::WaterDragon)),   // WA
            (22, 2, Some(PieceType::Peacock)),       // PC
            (23, 2, Some(PieceType::OldKite)),       // OK
            (24, 2, Some(PieceType::RushingBird)),   // RB
            (25, 2, Some(PieceType::FreePup)),       // FP
            (26, 2, Some(PieceType::WindDragon)),    // WD
            (27, 2, Some(PieceType::BeastOfficer)),  // BO
            (28, 2, Some(PieceType::RightDragon)),   // RI
            (29, 2, Some(PieceType::RightTiger)),    // TT
            (30, 2, Some(PieceType::FlyingGeneral)), // RO
            (31, 2, Some(PieceType::BishopGeneral)), // BG
            (32, 2, Some(PieceType::RunningWolf)),   // RW
            (33, 2, Some(PieceType::RunningStag)),   // RN
            (34, 2, Some(PieceType::SideDragon)),    // SI
            (35, 2, Some(PieceType::GoldenChariot)), // GC
        ];

        self.place_pieces_mirrored(third_rank);

        // Place 4th rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: SV, VE, N, PI, CG, PG, H, O, CN, SA, SR, GL, LN, CT, GS, VD, WL, GG, VG, WL, VD, GS, CT, LN, GL, SR, SA, CN, O, H, PG, CG, PI, N, VE, SV
        let fourth_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 3, Some(PieceType::SilverChariot)),  // SV - Silver Chariot
            (1, 3, Some(PieceType::VerticalBear)),   // VE - Vertical Bear
            (2, 3, Some(PieceType::Knight)),         // N - Knight
            (3, 3, Some(PieceType::PigGeneral)),     // PI - Pig General
            (4, 3, Some(PieceType::ChickenGeneral)), // CG - Chicken General
            (5, 3, Some(PieceType::PupGeneral)),     // PG - Pup General
            (6, 3, Some(PieceType::HorseGeneral)),   // H - Horse General
            (7, 3, Some(PieceType::OxGeneral)),      // O - Ox General
            (8, 3, Some(PieceType::CenterStandard)), // CN - Center Standard
            (9, 3, Some(PieceType::SideBoar)),       // SA - Side Boar
            (10, 3, Some(PieceType::SilverRabbit)),  // SR - Silver Rabbit
            (11, 3, Some(PieceType::GoldStag)),      // GL - Gold Stag
            (12, 3, Some(PieceType::Lion)),          // LN - Lion
            (13, 3, Some(PieceType::FowlCadet)),     // CT - Fowl Cadet
            (14, 3, Some(PieceType::GreatStag)),     // GS - GreatStag
            (15, 3, Some(PieceType::FierceDragon)),  // VD - Fierce Dragon
            (16, 3, Some(PieceType::WoodlandDemon)), // WL - Woodland Demon
            (17, 3, Some(PieceType::GreatGeneral)),  // GG - GreatGeneral
            (18, 3, Some(PieceType::ViceGeneral)),   // VG - ViceGeneral
            (19, 3, Some(PieceType::WoodlandDemon)), // WL - Woodland Demon
            (20, 3, Some(PieceType::FierceDragon)),  // VD - Fierce Dragon
            (21, 3, Some(PieceType::GreatStag)),     // GS - GreatStag
            (22, 3, Some(PieceType::FowlCadet)),     // CT - Fowl Cadet
            (23, 3, Some(PieceType::Lion)),          // LN - Lion
            (24, 3, Some(PieceType::GoldStag)),      // GL - Gold Stag
            (25, 3, Some(PieceType::SilverRabbit)),  // SR - Silver Rabbit
            (26, 3, Some(PieceType::SideBoar)),      // SA - Side Boar
            (27, 3, Some(PieceType::CenterStandard)), // CN - Center Standard
            (28, 3, Some(PieceType::OxGeneral)),     // O - Ox General
            (29, 3, Some(PieceType::HorseGeneral)),  // H - Horse General
            (30, 3, Some(PieceType::PupGeneral)),    // PG - Pup General
            (31, 3, Some(PieceType::ChickenGeneral)), // CG - Chicken General
            (32, 3, Some(PieceType::PigGeneral)),    // PI - Pig General
            (33, 3, Some(PieceType::Knight)),        // N - Knight
            (34, 3, Some(PieceType::VerticalBear)),  // VE - Vertical Bear
            (35, 3, Some(PieceType::SilverChariot)), // SV - Silver Chariot
        ];
        self.place_pieces_mirrored(fourth_rank);

        // Place 5th rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: CI, CE, B, R, WF, FC, MF, VT, SO, LS, CL, CR, RH, HE, VO, GD, GO, DV, DS, GO, GD, VO, HE, RH, CR, CL, LS, SO, VT, MF, FC, WF, R, B, CE, CI
        let fifth_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 4, Some(PieceType::StoneChariot)),    // CI - Stone Chariot
            (1, 4, Some(PieceType::CloudEagle)),      // CE - Cloud Eagle
            (2, 4, Some(PieceType::Bishop)),          // B - Bishop
            (3, 4, Some(PieceType::Rook)),            // R - Rook
            (4, 4, Some(PieceType::SideWolf)),        // WF - Side Wolf
            (5, 4, Some(PieceType::FlyingCat)),       // FC - Flying Cat
            (6, 4, Some(PieceType::MountainHawk)),    // MH - Mountain Hawk
            (7, 4, Some(PieceType::VerticalTiger)),   // VT - Vertical Tiger
            (8, 4, Some(PieceType::Soldier)),         // SO - Soldier
            (9, 4, Some(PieceType::LittleStandard)),  // LS - Little Standard
            (10, 4, Some(PieceType::CloudDragon)),    // CL - Cloud Dragon
            (11, 4, Some(PieceType::CopperChariot)),  // CR - Copper Chariot
            (12, 4, Some(PieceType::RunningChariot)), // RH - Running Chariot
            (13, 4, Some(PieceType::SheepSoldier)),   // HE - Sheep Soldier
            (14, 4, Some(PieceType::FierceOx)),       // VO - Fierce Ox
            (15, 4, Some(PieceType::GreatDragon)),    // GD - Great Dragon
            (16, 4, Some(PieceType::GoldBird)),       // GO - Gold Bird
            (17, 4, Some(PieceType::Daiba)),          // DV - Daiba
            (18, 4, Some(PieceType::DarkSpirit)),     // DS - Dark Spirit
            (19, 4, Some(PieceType::GoldBird)),       // GO - Gold Bird (mirrored)
            (20, 4, Some(PieceType::GreatDragon)),    // GD - Great Dragon (mirrored)
            (21, 4, Some(PieceType::FierceOx)),       // VO - Fierce Ox (mirrored)
            (22, 4, Some(PieceType::SheepSoldier)),   // HE - Sheep Soldier (mirrored)
            (23, 4, Some(PieceType::RunningChariot)), // RH - Running Chariot (mirrored)
            (24, 4, Some(PieceType::CopperChariot)),  // CR - Copper Chariot (mirrored)
            (25, 4, Some(PieceType::CloudDragon)),    // CL - Cloud Dragon (mirrored)
            (26, 4, Some(PieceType::LittleStandard)), // LS - Little Standard (mirrored)
            (27, 4, Some(PieceType::Soldier)),        // SO - Soldier (mirrored)
            (28, 4, Some(PieceType::VerticalTiger)),  // VT - Vertical Tiger (mirrored)
            (29, 4, Some(PieceType::MountainHawk)),   // MH - Mountain Hawk (mirrored)
            (30, 4, Some(PieceType::FlyingCat)),      // FC - Flying Cat (mirrored)
            (31, 4, Some(PieceType::SideWolf)),       // WF - Side Wolf (mirrored)
            (32, 4, Some(PieceType::Rook)),           // R - Rook (mirrored)
            (33, 4, Some(PieceType::Bishop)),         // B - Bishop (mirrored)
            (34, 4, Some(PieceType::CloudEagle)),     // CE - Cloud Eagle (mirrored)
            (35, 4, Some(PieceType::StoneChariot)),   // CI - Stone Chariot (mirrored)
        ];
        self.place_pieces_mirrored(fifth_rank);

        // Place 6th rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: WC, WH, DL, SM, PR, WB, FL, EG, FD, PS, FY, ST, BI, WG, F, KR, CA, GT, LL, HM, PH, F, WG, BI, ST, FY, PS, FD, EG, FL, WB, PR, SM, DR, WH, WC
        let sixth_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 5, Some(PieceType::WoodChariot)),       // WC - Wood Chariot
            (1, 5, Some(PieceType::WhiteFoal)),         // WH - White Foal
            (2, 5, Some(PieceType::LeftHowlingDog)),    // DL - Left Howling Dog
            (3, 5, Some(PieceType::SideMover)),         // SM - Side Mover
            (4, 5, Some(PieceType::DancingStag)),       // PR - Dancing Stag
            (5, 5, Some(PieceType::WaterOx)),           // WB - Water Ox
            (6, 5, Some(PieceType::FierceLeopard)),     // FL - Fierce Leopard
            (7, 5, Some(PieceType::FierceEagle)),       // EG - Fierce Eagle
            (8, 5, Some(PieceType::FlyingDragon)),      // FD - Flying Dragon
            (9, 5, Some(PieceType::PoisonousSerpent)),  // PS - Poisonous Serpent
            (10, 5, Some(PieceType::FlyingGoose)),      // FY - Flying Goose
            (11, 5, Some(PieceType::CrowMover)),        // ST - Crow Mover
            (12, 5, Some(PieceType::BlindDog)),         // BI - Blind Dog
            (13, 5, Some(PieceType::WaterGeneral)),     // WG - Water General
            (14, 5, Some(PieceType::FireGeneral)),      // F - Fire General
            (15, 5, Some(PieceType::Kirin)),            // KR - Kirin
            (16, 5, Some(PieceType::Capricorn)),        // CA - Capricorn
            (17, 5, Some(PieceType::GreatTurtle)),      // GT - Great Turtle
            (18, 5, Some(PieceType::LittleTurtle)),     // LL - Little Turtle
            (19, 5, Some(PieceType::HookMover)),        // HM - Hook Mover
            (20, 5, Some(PieceType::Phoenix)),          // PH - Phoenix
            (21, 5, Some(PieceType::FireGeneral)),      // F - Fire General (mirrored)
            (22, 5, Some(PieceType::WaterGeneral)),     // WG - Water General (mirrored)
            (23, 5, Some(PieceType::BlindDog)),         // BI - Blind Dog
            (24, 5, Some(PieceType::CrowMover)),        // ST - Crow Mover
            (25, 5, Some(PieceType::FlyingGoose)),      // FY - Flying Goose
            (26, 5, Some(PieceType::PoisonousSerpent)), // PS - Poisonous Serpent
            (27, 5, Some(PieceType::FlyingDragon)),     // FD - Flying Dragon
            (28, 5, Some(PieceType::FierceEagle)),      // EG - Fierce Eagle
            (29, 5, Some(PieceType::FierceLeopard)),    // FL - Fierce Leopard
            (30, 5, Some(PieceType::WaterOx)),          // WB - Water Ox
            (31, 5, Some(PieceType::DancingStag)),      // PR - Dancing Stag
            (32, 5, Some(PieceType::SideMover)),        // SM - Side Mover
            (33, 5, Some(PieceType::RightHowlingDog)),  // DR - Right Howling Dog
            (34, 5, Some(PieceType::WhiteFoal)),        // WH - White Foal
            (35, 5, Some(PieceType::WoodChariot)),      // WC - Wood Chariot (mirrored)
        ];
        self.place_pieces_mirrored(sixth_rank);

        // Place 7th rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: TC, VW, SX, DO, FH, VB, AB, EW, WI, CK, OM, CC, WS, ES, VS, NT, TF, PE, MT, TF, NT, VS, SU, NB, CC, OM, CK, WI, EW, AB, VB, FH, DO, SX, VW, TC
        let seventh_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 6, Some(PieceType::TileChariot)),        // TC - Tile Chariot
            (1, 6, Some(PieceType::VerticalWolf)),       // VW - Vertical Wolf
            (2, 6, Some(PieceType::SideOx)),             // SX - Side Ox
            (3, 6, Some(PieceType::Donkey)),             // DO - Donkey
            (4, 6, Some(PieceType::FlyingHorse)),        // FH - Flying Horse
            (5, 6, Some(PieceType::FierceBear)),         // VB - Fierce Bear
            (6, 6, Some(PieceType::AngryBoar)),          // AB - Angry Boar
            (7, 6, Some(PieceType::EvilWolf)),           // EW - Evil Wolf
            (8, 6, Some(PieceType::WindHorse)),          // WI - Wind Horse
            (9, 6, Some(PieceType::FlyingChicken)),      // CK - Flying Chicken
            (10, 6, Some(PieceType::OldMonkey)),         // OM - Old Monkey
            (11, 6, Some(PieceType::HuaiChicken)),       // CC - Huai Chicken
            (12, 6, Some(PieceType::WesternBarbarian)),  // WS - Western Barbarian
            (13, 6, Some(PieceType::EasternBarbarian)),  // ES - Eastern Barbarian
            (14, 6, Some(PieceType::FierceStag)),        // VS - Fierce Stag
            (15, 6, Some(PieceType::FierceWolf)),        // NT - Fierce Wolf
            (16, 6, Some(PieceType::TreacherousFox)),    // TF - Treacherous Fox
            (17, 6, Some(PieceType::PengMaster)),        // PE - Peng Master
            (18, 6, Some(PieceType::CenterMaster)),      // MT - Center Master
            (19, 6, Some(PieceType::TreacherousFox)),    // TF - Treacherous Fox
            (20, 6, Some(PieceType::FierceWolf)),        // NT - Fierce Wolf
            (21, 6, Some(PieceType::FierceStag)),        // VS - Fierce Stag
            (22, 6, Some(PieceType::SouthernBarbarian)), // SU - Southern Barbarian
            (23, 6, Some(PieceType::NorthernBarbarian)), // NB - Northern Barbarian
            (24, 6, Some(PieceType::HuaiChicken)),       // CC - Huai Chicken
            (25, 6, Some(PieceType::OldMonkey)),         // OM - Old Monkey
            (26, 6, Some(PieceType::FlyingChicken)),     // CK - Flying Chicken
            (27, 6, Some(PieceType::WindHorse)),         // WI - Wind Horse
            (28, 6, Some(PieceType::EvilWolf)),          // EW - Evil Wolf
            (29, 6, Some(PieceType::AngryBoar)),         // AB - Angry Boar
            (30, 6, Some(PieceType::FierceBear)),        // VB - Fierce Bear
            (31, 6, Some(PieceType::FlyingHorse)),       // FH - Flying Horse
            (32, 6, Some(PieceType::Donkey)),            // DO - Donkey
            (33, 6, Some(PieceType::SideOx)),            // SX - Side Ox
            (34, 6, Some(PieceType::VerticalWolf)),      // VW - Vertical Wolf
            (35, 6, Some(PieceType::TileChariot)),       // TC - Tile Chariot
        ];
        self.place_pieces_mirrored(seventh_rank);

        // Place 8th rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: EC, BL, EB, HO, OW, CM, CS, SW, BM, BT, OC, SF, BB, OR, SQ, SN, RD, LI, FE, RD, SN, SQ, OR, BB, SF, OC, BT, BM, SW, CS, CM, OW, HO, EB, VI, EC
        let eighth_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 7, Some(PieceType::EarthChariot)),     // EC - Earth Chariot
            (1, 7, Some(PieceType::BlueDragon)),       // BL - Blue Dragon
            (2, 7, Some(PieceType::Tanuki)),           // EB - Tanuki
            (3, 7, Some(PieceType::Horseman)),         // HO - Horseman
            (4, 7, Some(PieceType::OwlMover)),         // OW - Owl Mover
            (5, 7, Some(PieceType::ClimbingMonkey)),   // CM - Climbing Monkey
            (6, 7, Some(PieceType::CatSword)),         // CS - Cat Sword
            (7, 7, Some(PieceType::SwallowsWings)),    // SW - Swallow's Wings
            (8, 7, Some(PieceType::BlindMonkey)),      // BM - Blind Monkey
            (9, 7, Some(PieceType::BlindTiger)),       // BT - Blind Tiger
            (10, 7, Some(PieceType::OxChariot)),       // OC - Ox Chariot
            (11, 7, Some(PieceType::SideFlyer)),       // SF - Side Flyer
            (12, 7, Some(PieceType::BlindBear)),       // BB - Blind Bear
            (13, 7, Some(PieceType::OldRat)),          // OR - Old Rat
            (14, 7, Some(PieceType::SquareMover)),     // SQ - Square Mover
            (15, 7, Some(PieceType::CoiledSerpent)),   // SN - Coiled Serpent
            (16, 7, Some(PieceType::RecliningDragon)), // RD - Reclining Dragon
            (17, 7, Some(PieceType::LionHawk)),        // LI - Lion Hawk
            (18, 7, Some(PieceType::FreeEagle)),       // FE - Free Eagle
            (19, 7, Some(PieceType::RecliningDragon)), // RD - Reclining Dragon
            (20, 7, Some(PieceType::CoiledSerpent)),   // SN - Coiled Serpent
            (21, 7, Some(PieceType::SquareMover)),     // SQ - Square Mover
            (22, 7, Some(PieceType::OldRat)),          // OR - Old Rat
            (23, 7, Some(PieceType::BlindBear)),       // BB - Blind Bear
            (24, 7, Some(PieceType::SideFlyer)),       // SF - Side Flyer
            (25, 7, Some(PieceType::OxChariot)),       // OC - Ox Chariot
            (26, 7, Some(PieceType::BlindTiger)),      // BT - Blind Tiger
            (27, 7, Some(PieceType::BlindMonkey)),     // BM - Blind Monkey
            (28, 7, Some(PieceType::SwallowsWings)),   // SW - Swallow's Wings
            (29, 7, Some(PieceType::CatSword)),        // CS - Cat Sword
            (30, 7, Some(PieceType::ClimbingMonkey)),  // CM - Climbing Monkey
            (31, 7, Some(PieceType::OwlMover)),        // OW - Owl Mover
            (32, 7, Some(PieceType::Horseman)),        // HO - Horseman
            (33, 7, Some(PieceType::Tanuki)),          // EB - Tanuki
            (34, 7, Some(PieceType::VermillionSparrow)), // VI - Vermillion Sparrow
            (35, 7, Some(PieceType::EarthChariot)),    // EC - Earth Chariot
        ];
        self.place_pieces_mirrored(eighth_rank);

        // Place 9th rank pieces in order (files 0-35 for Black, automatically mirrored for White)
        // Order: CH, SL, VR, WN, RE, M, SD, HS, GN, OS, EA, BS, SG, LP, T, BE, I, GM, GE, I, BE, T, LP, SG, BS, EA, OS, GN, HS, SD, M, RE, WN, VR, SL, CH
        let ninth_rank: Vec<(u8, u8, Option<PieceType>)> = vec![
            (0, 8, Some(PieceType::ChariotSoldier)), // CH - chariot soldier
            (1, 8, Some(PieceType::SideSoldier)),    // SL - Side Soldier
            (2, 8, Some(PieceType::VerticalSoldier)), // VR - Vertical Soldier
            (3, 8, Some(PieceType::WindGeneral)),    // WN - Wind General
            (4, 8, Some(PieceType::RiverGeneral)),   // RE - River General
            (5, 8, Some(PieceType::MountainGeneral)), // M - Mountain General
            (6, 8, Some(PieceType::FrontStandard)),  // SD - Front Standard
            (7, 8, Some(PieceType::HorseSoldier)),   // HS - Horse Soldier
            (8, 8, Some(PieceType::WoodGeneral)),    // GN - Wood General
            (9, 8, Some(PieceType::OxSoldier)),      // OS - Ox Soldier
            (10, 8, Some(PieceType::EarthGeneral)),  // EA - Earth General
            (11, 8, Some(PieceType::BoarSoldier)),   // BS - Boar Soldier
            (12, 8, Some(PieceType::StoneGeneral)),  // SG - Stone General
            (13, 8, Some(PieceType::LeopardSoldier)), // LP - Leopard Soldier
            (14, 8, Some(PieceType::TileGeneral)),   // T - Tile General
            (15, 8, Some(PieceType::BearSoldier)),   // BE - Bear Soldier
            (16, 8, Some(PieceType::IronGeneral)),   // I - Iron General
            (17, 8, Some(PieceType::GreatMaster)),   // GM - Great Master
            (18, 8, Some(PieceType::GreatStandard)), // GE - Great Standard
            (19, 8, Some(PieceType::IronGeneral)),   // I - Iron General
            (20, 8, Some(PieceType::BearSoldier)),   // BE - Bear Soldier
            (21, 8, Some(PieceType::TileGeneral)),   // T - Tile General
            (22, 8, Some(PieceType::LeopardSoldier)), // LP - Leopard Soldier
            (23, 8, Some(PieceType::StoneGeneral)),  // SG - Stone General
            (24, 8, Some(PieceType::SideGeneral)),   // BS - Side General
            (25, 8, Some(PieceType::EarthGeneral)),  // EA - Earth General
            (26, 8, Some(PieceType::OxSoldier)),     // OS - Ox Soldier
            (27, 8, Some(PieceType::WoodGeneral)),   // GN - Wood General
            (28, 8, Some(PieceType::HorseSoldier)),  // HS - Horse Soldier
            (29, 8, Some(PieceType::FrontStandard)), // SD - Front Standard
            (30, 8, Some(PieceType::MountainGeneral)), // M - Mountain General
            (31, 8, Some(PieceType::RiverGeneral)),  // RE - River General
            (32, 8, Some(PieceType::WindGeneral)),   // WN - Wind General
            (33, 8, Some(PieceType::VerticalSoldier)), // VR - Vertical Soldier
            (34, 8, Some(PieceType::SideSoldier)),   // SL - Side Soldier
            (35, 8, Some(PieceType::ChariotSoldier)), // CH - Chariot Soldier
        ];
        self.place_pieces_mirrored(ninth_rank);

        // Tenth rank (rank 9, 0-indexed) - Final rank with pieces
        let tenth_rank = vec![
            (0, 9, Some(PieceType::LeftChariot)),      // LC - Left Chariot
            (1, 9, Some(PieceType::SideMonkey)),       // MK - Side Monkey
            (2, 9, Some(PieceType::VerticalMover)),    // VM - Vertical Mover
            (3, 9, Some(PieceType::FlyingOx)),         // OX - Flying Ox
            (4, 9, Some(PieceType::LongbowSoldier)),   // LB - Longbow Soldier
            (5, 9, Some(PieceType::VerticalPup)),      // VP - Vertical Pup
            (6, 9, Some(PieceType::VerticalHorse)),    // VH - Vertical Horse
            (7, 9, Some(PieceType::CannonSoldier)),    // BN - Cannon Soldier
            (8, 9, Some(PieceType::DragonHorse)),      // DH - Dragon Horse
            (9, 9, Some(PieceType::DragonKing)),       // DK - Dragon King
            (10, 9, Some(PieceType::SwordSoldier)),    // SE - Sword Soldier
            (11, 9, Some(PieceType::HornedHawk)),      // HF - Horned Hawk
            (12, 9, Some(PieceType::FlyingEagle)),     // EL - Flying Eagle
            (13, 9, Some(PieceType::SpearSoldier)),    // SP - Spear Soldier
            (14, 9, Some(PieceType::VerticalLeopard)), // VL - Vertical Leopard
            (15, 9, Some(PieceType::FierceTiger)),     // TG - Fierce Tiger
            (16, 9, Some(PieceType::CrossbowSoldier)), // SC - Crossbow Soldier
            (17, 9, Some(PieceType::LionDog)),         // LD - Lion Dog
            (18, 9, Some(PieceType::RoaringDog)),      // DG - Roaring Dog
            (19, 9, Some(PieceType::CrossbowSoldier)), // SC - Crossbow Soldier
            (20, 9, Some(PieceType::FierceTiger)),     // TG - Fierce Tiger
            (21, 9, Some(PieceType::VerticalLeopard)), // VL - Vertical Leopard
            (22, 9, Some(PieceType::SpearSoldier)),    // SP - Spear Soldier
            (23, 9, Some(PieceType::FlyingEagle)),     // EL - Flying Eagle
            (24, 9, Some(PieceType::HornedHawk)),      // HF - Horned Hawk
            (25, 9, Some(PieceType::SwordSoldier)),    // SE - Sword Soldier
            (26, 9, Some(PieceType::DragonKing)),      // DK - Dragon King
            (27, 9, Some(PieceType::DragonHorse)),     // DH - Dragon Horse
            (28, 9, Some(PieceType::CannonSoldier)),   // BN - Cannon Soldier
            (29, 9, Some(PieceType::VerticalHorse)),   // VH - Vertical Horse
            (30, 9, Some(PieceType::VerticalPup)),     // VP - Vertical Pup
            (31, 9, Some(PieceType::LongbowSoldier)),  // LB - Longbow Soldier
            (32, 9, Some(PieceType::FlyingOx)),        // OX - Flying Ox
            (33, 9, Some(PieceType::VerticalMover)),   // VM - Vertical Mover
            (34, 9, Some(PieceType::SideMonkey)),      // MK - Side Monkey
            (35, 9, Some(PieceType::RightChariot)),    // RC - Right Chariot
        ];
        self.place_pieces_mirrored(tenth_rank);

        // Place pawns (mirrored automatically)
        // Black pawns: rank 10, all files (0-35)
        for file in 0..36 {
            self.place_piece_mirrored(PieceType::Pawn, file, 10);
        }

        // Place dogs (mirrored automatically)
        // Black dogs: rank 11, files 5, 14, 21, 30
        let dog_files = [5, 14, 21, 30];
        for file in dog_files.iter() {
            self.place_piece_mirrored(PieceType::Dog, *file, 11);
        }

        // Place go-betweens (mirrored automatically)
        // Black go-betweens: rank 11, files 10 and 25
        let go_between_files = [10, 25];
        for file in go_between_files.iter() {
            self.place_piece_mirrored(PieceType::GoBetween, *file, 11);
        }
        self.recompute_hash();
        self.reset_rep_history();
    }

    /// Generate all legal moves for the current player
    pub fn generate_legal_moves(&self) -> Vec<Move> {
        self.generate_legal_moves_mode(LegalMoveGen::All)
    }

    /// Generate legal moves with a search-oriented filter (see [`LegalMoveGen`]).
    pub fn generate_legal_moves_mode(&self, mode: LegalMoveGen) -> Vec<Move> {
        let mut moves = Vec::new();
        self.generate_legal_moves_mode_into(mode, &mut moves);
        moves
    }

    /// Fill `out` with legal moves (clears first). Reuses `out`'s allocation.
    pub fn generate_legal_moves_mode_into(&self, mode: LegalMoveGen, out: &mut Vec<Move>) {
        out.clear();
        self.generate_legal_moves_for_pieces_mode(
            self.board.pieces_by_color(self.current_turn),
            mode,
            out,
        );
    }

    /// Generate legal moves only for the specified pieces
    pub fn generate_legal_moves_for_pieces(&self, pieces: &[Piece]) -> Vec<Move> {
        let mut moves = Vec::new();
        self.generate_legal_moves_for_pieces_mode(pieces, LegalMoveGen::All, &mut moves);
        moves
    }

    /// Generate legal moves for pieces under [`LegalMoveGen`] filtering.
    pub fn generate_legal_moves_for_pieces_mode(
        &self,
        pieces: &[Piece],
        mode: LegalMoveGen,
        moves: &mut Vec<Move>,
    ) {
        #[cfg(feature = "search-profile")]
        let _prof = crate::profile_timers::gen_scope();
        let captures_only = matches!(mode, LegalMoveGen::CapturesOnly);

        for piece in pieces {
            if matches!(mode, LegalMoveGen::QuietMultiLegOnly) && !has_multi_leg_moves(piece) {
                continue;
            }
            if is_boxed_in(piece, &self.board) {
                continue;
            }
            if piece.piece_type == PieceType::FreeEagle {
                #[cfg(feature = "search-profile")]
                let _fe = crate::profile_timers::fe_gen_scope();
                if matches!(mode, LegalMoveGen::QuietMultiLegOnly) {
                    moves.extend(
                        self.generate_free_eagle_moves_filtered(piece, false)
                            .into_iter()
                            .filter(|mv| !self.move_captures_enemy_piece(piece, mv)),
                    );
                } else {
                    let fe = self.generate_free_eagle_moves_filtered(
                        piece,
                        captures_only || matches!(mode, LegalMoveGen::WithoutQuietMultiLeg),
                    );
                    // WithoutQuietMultiLeg still wants capturing FE; CapturesOnly already filtered.
                    if matches!(mode, LegalMoveGen::WithoutQuietMultiLeg) {
                        moves.extend(
                            fe.into_iter()
                                .filter(|mv| self.move_captures_enemy_piece(piece, mv)),
                        );
                    } else {
                        moves.extend(fe);
                    }
                }
                continue;
            }

            let config = MovementConfig::for_piece(piece);
            let has_two_step = config.capabilities.iter().any(|cap| {
                matches!(
                    cap,
                    crate::movement::types::MovementCapability::TwoStep { .. }
                )
            });

            if has_two_step {
                #[cfg(feature = "search-profile")]
                let _ts = crate::profile_timers::two_step_scope();
                let emit_two_step_quiets =
                    matches!(mode, LegalMoveGen::All | LegalMoveGen::QuietMultiLegOnly);
                let emit_two_step_captures = !matches!(mode, LegalMoveGen::QuietMultiLegOnly);
                let emit_first_leg_and_other = !matches!(mode, LegalMoveGen::QuietMultiLegOnly);
                // Two empty-intermediate routes with the same destination,
                // promotion and progress-clock effect reach the same state.
                // One byte per board square tracks those four outcomes for
                // this mover. Capturing intermediates are never coalesced.
                let mut seen_empty_routes = [0u8; 36 * 36];

                for capability in &config.capabilities {
                    if let crate::movement::types::MovementCapability::TwoStep { first, .. } =
                        capability
                    {
                        let first_targets = crate::movement::MovementGenerator::capability_landings(
                            piece,
                            &self.board,
                            first.as_ref(),
                        );

                        if emit_first_leg_and_other {
                            for target in &first_targets {
                                if captures_only
                                    && !self
                                        .board
                                        .get_piece(*target)
                                        .is_some_and(|p| p.color != piece.color)
                                {
                                    continue;
                                }
                                self.push_standard_moves(moves, piece, *target);
                                self.mark_standard_route_seen(
                                    piece,
                                    *target,
                                    &mut seen_empty_routes,
                                );
                            }
                        } else {
                            // Stage A has already searched these plain moves.
                            // Do not revisit their equivalent quiet multi-leg routes in B.
                            for target in &first_targets {
                                if self.board.get_piece(*target).is_none() {
                                    self.mark_standard_route_seen(
                                        piece,
                                        *target,
                                        &mut seen_empty_routes,
                                    );
                                }
                            }
                        }

                        if emit_two_step_captures || emit_two_step_quiets {
                            for intermediate in first_targets {
                                let inter_cap = self
                                    .board
                                    .get_piece(intermediate)
                                    .is_some_and(|p| p.color != piece.color);
                                if inter_cap
                                    && (capability.is_range_two_step()
                                        || matches!(mode, LegalMoveGen::QuietMultiLegOnly))
                                {
                                    continue;
                                }
                                // If intermediate already captures, every continuation is loud —
                                // need full second-leg targets. Otherwise only capturing landings.
                                let second_captures_only = !inter_cap
                                    && (captures_only
                                        || matches!(mode, LegalMoveGen::WithoutQuietMultiLeg));
                                crate::movement::MovementGenerator::visit_second_leg_landings(
                                    piece,
                                    &self.board,
                                    capability,
                                    intermediate,
                                    second_captures_only,
                                    |target| {
                                        if !capability.allows_two_step_continuation(
                                            &self.board,
                                            piece.position,
                                            intermediate,
                                            target,
                                        ) {
                                            return;
                                        }
                                        let dest_cap = self
                                            .board
                                            .get_piece(target)
                                            .is_some_and(|p| p.color != piece.color);
                                        let is_capture = inter_cap || dest_cap;
                                        if is_capture && !emit_two_step_captures {
                                            return;
                                        }
                                        if !is_capture && !emit_two_step_quiets {
                                            return;
                                        }
                                        if matches!(mode, LegalMoveGen::CapturesOnly) && !is_capture
                                        {
                                            return;
                                        }
                                        if matches!(mode, LegalMoveGen::WithoutQuietMultiLeg)
                                            && !is_capture
                                        {
                                            return;
                                        }
                                        if matches!(mode, LegalMoveGen::QuietMultiLegOnly)
                                            && is_capture
                                        {
                                            return;
                                        }
                                        self.push_two_step_moves(
                                            moves,
                                            piece,
                                            intermediate,
                                            target,
                                            Some(&mut seen_empty_routes),
                                        );
                                    },
                                );
                            }
                        }
                    }
                }

                if emit_first_leg_and_other {
                    for capability in &config.capabilities {
                        if !matches!(
                            capability,
                            crate::movement::types::MovementCapability::TwoStep { .. }
                        ) {
                            let potential_targets =
                                crate::movement::MovementGenerator::capability_landings_filtered(
                                    piece,
                                    &self.board,
                                    capability,
                                    captures_only,
                                );
                            for target in potential_targets {
                                self.push_standard_moves(moves, piece, target);
                            }
                        }
                    }
                }
            } else if !matches!(mode, LegalMoveGen::QuietMultiLegOnly) {
                #[cfg(feature = "search-profile")]
                let _std = crate::profile_timers::standard_gen_scope();
                let potential_targets = if captures_only {
                    let config = MovementConfig::for_piece(piece);
                    crate::movement::MovementGenerator::generate_targets_filtered(
                        piece,
                        &self.board,
                        &config.capabilities,
                        true,
                    )
                    .into()
                } else {
                    self.board.standard_targets(piece)
                };
                for &target in potential_targets.iter() {
                    self.push_standard_moves(moves, piece, target);
                }
            }
        }
    }

    /// Emit promotion variants of a standard move to `target` (assumes reachable).
    pub(crate) fn emit_standard_moves_to(
        &self,
        piece: &Piece,
        target: Position,
        moves: &mut Vec<Move>,
    ) {
        self.push_standard_moves(moves, piece, target);
    }

    /// Generate only the promotion variants of an ordinary (non-two-step) mover.
    /// A move may promote if either its start or destination is in the zone.
    pub(crate) fn emit_standard_promotions_for_piece(&self, piece: &Piece, moves: &mut Vec<Move>) {
        debug_assert!(!piece.is_promoted && piece.piece_type.promotes_to().is_some());
        if is_boxed_in(piece, &self.board) {
            return;
        }
        let in_zone = |rank: u8| match piece.color {
            Color::Black => rank >= 25,
            Color::White => rank <= 10,
        };
        let starts_in_zone = in_zone(piece.position.rank());
        for &target in self.board.standard_targets(piece).iter() {
            if starts_in_zone || in_zone(target.rank()) {
                moves.push(Move::new_with_promotion(piece.position, target, true));
            }
        }
    }

    pub(crate) fn emit_two_step_moves_to(
        &self,
        piece: &Piece,
        intermediate: Position,
        target: Position,
        moves: &mut Vec<Move>,
    ) {
        if !MovementConfig::for_piece(piece)
            .capabilities
            .iter()
            .any(|cap| {
                cap.allows_two_step_continuation(&self.board, piece.position, intermediate, target)
            })
        {
            return;
        }
        if !self.is_legal_move_assuming_reachable(piece, piece.position, intermediate, false) {
            return;
        }
        let mut temp = *piece;
        temp.position = intermediate;
        let after_first = BoardAfterStep::new(&self.board, *piece, intermediate);
        if after_first
            .get_piece(target)
            .is_some_and(|p| p.color == temp.color)
        {
            return;
        }
        self.push_two_step_moves(moves, piece, intermediate, target, None);
    }

    fn push_standard_moves(&self, moves: &mut Vec<Move>, piece: &Piece, target: Position) {
        let can_promote = self.can_promote(piece, piece.position, target);
        if !can_promote {
            moves.push(Move::new_with_promotion(piece.position, target, false));
        } else {
            let must_promote = piece
                .piece_type
                .must_promote_on_rank(target.rank(), piece.color);
            if must_promote {
                moves.push(Move::new_with_promotion(piece.position, target, true));
            } else {
                moves.push(Move::new_with_promotion(piece.position, target, true));
                moves.push(Move::new_with_promotion(piece.position, target, false));
            }
        }
    }

    fn push_two_step_moves(
        &self,
        moves: &mut Vec<Move>,
        piece: &Piece,
        intermediate: Position,
        target: Position,
        mut seen_empty_routes: Option<&mut [u8; 36 * 36]>,
    ) {
        let can_promote = self.can_promote(piece, piece.position, target)
            || self.can_promote(piece, piece.position, intermediate);
        if !can_promote {
            self.push_two_step_variant(
                moves,
                piece,
                intermediate,
                target,
                false,
                seen_empty_routes.as_deref_mut(),
            );
        } else {
            let must_promote = piece
                .piece_type
                .must_promote_on_rank(target.rank(), piece.color);
            if must_promote {
                self.push_two_step_variant(
                    moves,
                    piece,
                    intermediate,
                    target,
                    true,
                    seen_empty_routes.as_deref_mut(),
                );
            } else {
                self.push_two_step_variant(
                    moves,
                    piece,
                    intermediate,
                    target,
                    true,
                    seen_empty_routes.as_deref_mut(),
                );
                self.push_two_step_variant(
                    moves,
                    piece,
                    intermediate,
                    target,
                    false,
                    seen_empty_routes,
                );
            }
        }
    }

    fn mark_standard_route_seen(&self, piece: &Piece, target: Position, seen: &mut [u8; 36 * 36]) {
        let capture = self
            .board
            .get_piece(target)
            .is_some_and(|p| p.color != piece.color);
        let irreversible =
            crate::movement::move_is_directionally_irreversible(piece, piece.position, target);
        let mark = |promoted: bool, seen: &mut [u8; 36 * 36]| {
            let reset = capture || promoted || irreversible;
            seen[target.to_index()] |= 1 << ((promoted as u8) * 2 + reset as u8);
        };
        if self.can_promote(piece, piece.position, target) {
            mark(true, seen);
            if !piece
                .piece_type
                .must_promote_on_rank(target.rank(), piece.color)
            {
                mark(false, seen);
            }
        } else {
            mark(false, seen);
        }
    }

    fn push_two_step_variant(
        &self,
        moves: &mut Vec<Move>,
        piece: &Piece,
        intermediate: Position,
        target: Position,
        promoted: bool,
        seen_empty_routes: Option<&mut [u8; 36 * 36]>,
    ) {
        if let Some(seen) = seen_empty_routes {
            if self.board.get_piece(intermediate).is_none() {
                let capture = self
                    .board
                    .get_piece(target)
                    .is_some_and(|p| p.color != piece.color);
                let reset = capture
                    || promoted
                    || crate::movement::move_is_directionally_irreversible(
                        piece,
                        piece.position,
                        intermediate,
                    )
                    || crate::movement::move_is_directionally_irreversible(
                        piece,
                        intermediate,
                        target,
                    );
                let bit = 1 << ((promoted as u8) * 2 + reset as u8);
                let slot = &mut seen[target.to_index()];
                if *slot & bit != 0 {
                    return;
                }
                *slot |= bit;
            }
        }
        moves.push(Move::new_two_step_with_promotion(
            piece.position,
            intermediate,
            target,
            promoted,
        ));
    }

    /// Lightweight enemy-capture check used during move generation filtering.
    fn move_captures_enemy_piece(&self, piece: &Piece, mv: &Move) -> bool {
        let enemy = piece.color.opposite();
        if self
            .board
            .get_piece(mv.to)
            .is_some_and(|p| p.color == enemy)
        {
            return true;
        }
        if let Some(inter) = mv.intermediate() {
            if self
                .board
                .get_piece(inter)
                .is_some_and(|p| p.color == enemy)
            {
                return true;
            }
        }
        if let Some(path) = mv.free_eagle_path() {
            return path
                .iter()
                .skip(1)
                .any(|pos| self.board.get_piece(*pos).is_some_and(|p| p.color == enemy));
        }
        false
    }

    /// Check if a move is legal
    fn is_legal_move(&self, from: Position, to: Position) -> bool {
        // Get the piece making the move
        let Some(piece) = self.board.get_piece(from) else {
            return false;
        };

        // Must be the current player's piece
        if piece.color != self.current_turn {
            return false;
        }

        // This gate validates a Standard move. Full two-step reachability can
        // require a turn or an intermediate capture which Standard does not
        // execute, so only the first leg is available without an explicit route.
        let config = MovementConfig::for_piece(&piece);
        let reachable = config.capabilities.iter().any(|capability| {
            let capability = match capability {
                crate::movement::MovementCapability::TwoStep { first, .. } => first.as_ref(),
                other => other,
            };
            crate::movement::MovementGenerator::can_reach_target(
                &piece,
                &self.board,
                std::slice::from_ref(capability),
                to,
            )
        });
        if !reachable {
            return false;
        }

        // Cannot capture own pieces (skip this check for return-to-start moves)
        if from != to {
            if let Some(target_piece) = self.board.get_piece(to) {
                if target_piece.color == piece.color {
                    return false;
                }
            }
        }

        // Movement-specific rules (pawn forward-only, dog capture rules, etc.) are handled
        // by the movement generator, so we don't need explicit checks here

        true
    }

    /// Optimized legality check that assumes:
    /// - The piece at `from` exists and belongs to the current player
    /// - The piece can reach `to` (target was generated from movement generator)
    ///
    /// Only checks: not capturing own piece, and optionally if move leaves king in check
    /// Uses VirtualBoard for efficient check detection
    fn is_legal_move_assuming_reachable(
        &self,
        piece: &Piece,
        from: Position,
        to: Position,
        check_for_check: bool,
    ) -> bool {
        // Cannot capture own pieces (skip this check for return-to-start moves)
        if from != to {
            if let Some(target_piece) = self.board.get_piece(to) {
                if target_piece.color == piece.color {
                    return false;
                }
            }
        }

        // Optionally check if move leaves own king in check
        if check_for_check {
            use crate::game_state::Move;
            use crate::move_simulation::{simulate_move, BoardLike};

            // Create a move for simulation
            let mv = Move::new_with_promotion(from, to, false);
            let virtual_board = simulate_move(&self.board, &mv, piece);

            // Check if any royal piece is under attack after the move
            let royal_pieces = self.board.get_pieces_by_color(piece.color);
            for royal_piece in royal_pieces {
                if royal_piece.piece_type.is_royal() {
                    // Check if this royal piece would be under attack after the move
                    // If the royal piece moved, check its new position; otherwise check its current position
                    let check_pos = if royal_piece.position == from {
                        to // Royal piece moved
                    } else {
                        royal_piece.position // Royal piece didn't move
                    };

                    if virtual_board
                        .is_position_attacked_by_color_for_check(check_pos, piece.color.opposite())
                    {
                        return false; // Move leaves king in check
                    }
                }
            }
        }

        true
    }

    /// Check if a piece can promote (starts OR ends in promotion zone)
    fn can_promote(&self, piece: &Piece, from: Position, to: Position) -> bool {
        // Already promoted pieces cannot promote again
        if piece.is_promoted {
            return false;
        }

        // Only pieces that can promote (pawns, dogs, go-betweens, crown prince, etc.)
        if piece.piece_type.promotes_to().is_none() {
            return false;
        }

        // Promotion zone is opponent's 11th rank
        // For Black: ranks 25-35 (opponent's 11th rank)
        // For White: ranks 0-10 (opponent's 11th rank)
        match piece.color {
            Color::Black => {
                // Can promote if starts OR ends in promotion zone (rank >= 25)
                from.rank() >= 25 || to.rank() >= 25
            }
            Color::White => {
                // Can promote if starts OR ends in promotion zone (rank <= 10)
                from.rank() <= 10 || to.rank() <= 10
            }
        }
    }

    /// Apply a checked move, including route and promotion validation.
    /// Executes a move and returns the intermediate position if this was a two-step move, None otherwise
    pub fn make_move(&mut self, mv: Move) -> Option<Position> {
        match self.apply_move(mv, true, true, None) {
            ApplyOutcome::Failed => None,
            ApplyOutcome::Ok { intermediate, .. } => {
                self.eval_inc = None;
                self.nnue = None;
                self.recompute_hash();
                self.push_repetition_key();
                intermediate
            }
        }
    }

    /// Apply a move produced by `generate_legal_moves` during search.
    ///
    /// Skips reachability re-validation and does not append to `move_history`
    /// (eval noise should use an explicit ply). Board updates, captures,
    /// promotions, and turn flip match `make_move`.
    ///
    /// Returns a [`SearchUndo`] token for [`unmake_move_for_search`].
    /// Invalidates material/PST evaluation for the child position; use
    /// [`Self::make_move_for_search_with_weights`] to maintain it incrementally.
    pub fn make_move_for_search(&mut self, mv: Move) -> Option<SearchUndo> {
        self.make_move_for_search_impl(mv, None)
    }

    /// Like [`Self::make_move_for_search`], maintaining incremental evaluation
    /// with weights borrowed only for this move. No ambient binding is retained.
    pub fn make_move_for_search_with_weights(
        &mut self,
        mv: Move,
        weights: &crate::eval::EvalWeights,
    ) -> Option<SearchUndo> {
        self.make_move_for_search_impl(mv, Some(weights))
    }

    fn make_move_for_search_impl(
        &mut self,
        mv: Move,
        weights: Option<&crate::eval::EvalWeights>,
    ) -> Option<SearchUndo> {
        #[cfg(feature = "search-profile")]
        let _make = crate::profile_timers::make_scope();
        let prev_hash = self.hash;
        let prev_turn = self.current_turn;
        let prev_draw = self.turns_without_capture_or_promotion;
        let prev_rep_len = self.rep_history.len();
        let prev_eval_inc = self.eval_inc.clone();
        let original_mover = self.board.get_piece(mv.from)?;
        let mut removed = Vec::new();
        let final_to = match self.apply_move(mv, false, false, Some(&mut removed)) {
            ApplyOutcome::Failed => return None,
            ApplyOutcome::Ok { final_to, .. } => final_to,
        };

        // Incremental Zobrist: XOR out prior side/draw/mover/captures; XOR in
        // final piece + new side/draw. Path shape does not matter.
        let mut h = prev_hash;
        h ^= crate::zobrist::side_key(prev_turn);
        h ^= crate::zobrist::draw_key(prev_draw);
        h ^= crate::zobrist::piece_key(&original_mover);
        for (_pos, piece) in &removed {
            h ^= crate::zobrist::piece_key(piece);
        }
        if let Some(final_piece) = self.board.get_piece(final_to) {
            h ^= crate::zobrist::piece_key(&final_piece);
        }
        h ^= crate::zobrist::side_key(self.current_turn);
        h ^= crate::zobrist::draw_key(self.turns_without_capture_or_promotion);
        self.hash = h;
        self.push_repetition_key();

        if let (Some(inc), Some(weights)) = (self.eval_inc.as_mut(), weights) {
            let final_piece = self.board.get_piece(final_to);
            crate::eval::apply_search_make_eval_inc(
                inc,
                weights,
                &original_mover,
                &removed,
                final_piece.as_ref(),
            );
        } else {
            self.eval_inc = None;
        }

        let nnue_snapshot = if let Some(acc) = self.nnue.as_mut() {
            let subs = std::iter::once(&original_mover).chain(removed.iter().map(|(_, p)| p));
            let added = self.board.get_piece(final_to);
            Some(acc.save_and_apply(subs, added.as_ref()))
        } else {
            None
        };
        Some(SearchUndo {
            final_to,
            original_mover,
            removed,
            prev_turn,
            prev_draw,
            prev_hash,
            prev_rep_len,
            prev_eval_inc,
            nnue_snapshot,
        })
    }

    /// Reverse a move applied by [`make_move_for_search`].
    pub fn unmake_move_for_search(&mut self, undo: SearchUndo) {
        #[cfg(feature = "search-profile")]
        let _make = crate::profile_timers::make_scope();
        if let Some(acc) = self.nnue.as_mut() {
            if let Some(snapshot) = undo.nnue_snapshot {
                if !acc.restore_sums(snapshot) {
                    self.nnue = None;
                }
            } else {
                // A caller initialized NNUE only after making this move.
                // Invalidate it rather than keep sums for the child position.
                self.nnue = None;
            }
        }
        self.board.remove_piece(undo.final_to);
        self.board.place_piece(undo.original_mover);
        for (_pos, piece) in undo.removed {
            self.board.place_piece(piece);
        }
        self.current_turn = undo.prev_turn;
        self.turns_without_capture_or_promotion = undo.prev_draw;
        self.hash = undo.prev_hash;
        self.rep_history.truncate(undo.prev_rep_len);
        self.invalidate_shortened_repetition_prefix();
        self.eval_inc = undo.prev_eval_inc;
    }

    fn apply_move(
        &mut self,
        mut mv: Move,
        validate: bool,
        record_history: bool,
        mut removed_out: Option<&mut Vec<(Position, Piece)>>,
    ) -> ApplyOutcome {
        let Some(piece) = self.board.get_piece(mv.from) else {
            return ApplyOutcome::Failed;
        };
        if validate && piece.color != self.current_turn {
            return ApplyOutcome::Failed;
        }

        if piece.piece_type == PieceType::FreeEagle && mv.is_two_step() {
            // An explicit intermediate is part of the route, not a hint to
            // choose any Free Eagle move with the same destination.
            mv.data = MoveData::FreeEagle {
                path: [mv.from, mv.intermediate().unwrap(), mv.to].into(),
            };
        } else if piece.piece_type == PieceType::FreeEagle
            && !mv.is_free_eagle()
            && (validate || record_history)
        {
            // Checked/recorded destination-only callers retain legacy route
            // normalization. Trusted generated Standard ranges can apply
            // directly: any equivalent multi-leg prefix has empty squares.
            let free_eagle_moves = self.generate_free_eagle_moves(&piece);
            if let Some(matching_move) = free_eagle_moves.iter().find(|m| m.to == mv.to) {
                if let Some(path) = matching_move.free_eagle_path() {
                    mv.data = MoveData::FreeEagle { path: path.into() };
                }
            } else {
                return ApplyOutcome::Failed;
            }
        } else if validate
            // Multi-leg moves are validated per leg below; direct from→to is often unreachable.
            && !mv.is_two_step()
            && !mv.is_free_eagle()
            && !self.is_legal_move(mv.from, mv.to)
        {
            return ApplyOutcome::Failed;
        }

        if validate {
            let can_promote = self.can_promote(&piece, mv.from, mv.to)
                || mv
                    .intermediate()
                    .is_some_and(|via| self.can_promote(&piece, mv.from, via));
            if (mv.promoted && !can_promote)
                || (!mv.promoted
                    && can_promote
                    && piece
                        .piece_type
                        .must_promote_on_rank(mv.to.rank(), piece.color))
            {
                return ApplyOutcome::Failed;
            }
        }

        if let Some(intermediate) = mv.intermediate() {
            let config = MovementConfig::for_piece(&piece);
            // Also enforce the route policy on the search fast path. It must
            // never execute an old capture-and-continue range move, or a
            // Buddhist Spirit two-step after that capability has been removed.
            if !config.capabilities.iter().any(|cap| {
                cap.allows_two_step_continuation(&self.board, mv.from, intermediate, mv.to)
            }) {
                return ApplyOutcome::Failed;
            }
            if validate {
                // Validate each leg via the TwoStep capability pair. Full
                // `can_reach` from the intermediate is wrong: it would require
                // starting a fresh multi-leg move (e.g. Peacock cannot
                // `can_reach` a pure second-leg diagonal landing).
                let after_first = BoardAfterStep::new(&self.board, piece, intermediate);
                let legs_ok = config.capabilities.iter().any(|cap| {
                    if let crate::movement::types::MovementCapability::TwoStep { first, second } =
                        cap
                    {
                        if !cap.allows_two_step_continuation(
                            &self.board,
                            mv.from,
                            intermediate,
                            mv.to,
                        ) {
                            return false;
                        }
                        let mut at_mid = piece;
                        at_mid.position = intermediate;
                        crate::movement::MovementGenerator::can_reach_target(
                            &piece,
                            &self.board,
                            std::slice::from_ref(first.as_ref()),
                            intermediate,
                        ) && crate::movement::MovementGenerator::can_reach_target(
                            &at_mid,
                            &after_first,
                            std::slice::from_ref(second.as_ref()),
                            mv.to,
                        )
                    } else {
                        false
                    }
                });
                if !legs_ok {
                    return ApplyOutcome::Failed;
                }
                if let Some(target_piece) = after_first.get_piece(mv.to) {
                    if target_piece.color == piece.color {
                        return ApplyOutcome::Failed;
                    }
                }
            }

            let first_move = Move::new(mv.from, intermediate);
            let (first_success, first_capture, _) =
                self.execute_single_move(first_move, record_history, removed_out.as_deref_mut());
            if !first_success {
                return ApplyOutcome::Failed;
            }

            let second_move = Move::new_with_promotion(intermediate, mv.to, mv.promoted);
            let (second_success, second_capture, second_promotion) =
                self.execute_single_move(second_move, record_history, removed_out.as_deref_mut());
            if !second_success {
                self.board.move_piece(intermediate, mv.from);
                return ApplyOutcome::Failed;
            }

            if first_capture
                || second_capture
                || second_promotion
                || crate::movement::move_is_directionally_irreversible(
                    &piece,
                    mv.from,
                    intermediate,
                )
                || crate::movement::move_is_directionally_irreversible(&piece, intermediate, mv.to)
            {
                self.turns_without_capture_or_promotion = 0;
            } else {
                self.turns_without_capture_or_promotion += 1;
            }

            self.current_turn = self.current_turn.opposite();
            return ApplyOutcome::Ok {
                intermediate: Some(intermediate),
                final_to: mv.to,
            };
        }

        if let Some(path) = mv.free_eagle_path() {
            // Validate the entire route before mutating any square. Otherwise
            // an invalid later landing can leave earlier victims captured.
            if validate
                && (piece.piece_type != PieceType::FreeEagle
                    || !self.generate_free_eagle_moves(&piece).contains(&mv))
            {
                return ApplyOutcome::Failed;
            }
            let mut had_capture = false;
            let mut had_promotion = false;

            for i in 1..path.len() {
                let from_pos = path[i - 1];
                let to_pos = path[i];

                let Some(current_piece) = self.board.get_piece(from_pos) else {
                    return ApplyOutcome::Failed;
                };

                if let Some(target_piece) = self.board.get_piece(to_pos) {
                    if target_piece.color == current_piece.color {
                        return ApplyOutcome::Failed;
                    }
                    had_capture = true;
                    if let Some(out) = removed_out.as_deref_mut() {
                        out.push((to_pos, target_piece));
                    }
                    self.board.remove_piece(to_pos);
                }

                self.board.move_piece(from_pos, to_pos);

                if i == path.len() - 1 && mv.promoted {
                    if let Some(mut p) = self.board.get_piece(to_pos) {
                        if p.piece_type.promotes_to().is_some() {
                            p.promote();
                            self.board.remove_piece(to_pos);
                            self.board.place_piece(p);
                            had_promotion = true;
                        }
                    }
                }
            }

            if record_history {
                // Like TwoStep history, record every physical leg, including
                // the final landing or a capture-and-return to the origin.
                for (i, leg) in path.windows(2).enumerate() {
                    self.move_history.push(Move::new_with_promotion(
                        leg[0],
                        leg[1],
                        mv.promoted && i + 2 == path.len(),
                    ));
                }
            }

            if had_capture
                || had_promotion
                || crate::movement::path_has_irreversible_leg(&piece, path)
            {
                self.turns_without_capture_or_promotion = 0;
            } else {
                self.turns_without_capture_or_promotion += 1;
            }

            self.current_turn = self.current_turn.opposite();
            let final_to = path.last().copied().unwrap_or(mv.to);
            return ApplyOutcome::Ok {
                intermediate: None,
                final_to,
            };
        }

        let (execute_result, had_capture, had_promotion) =
            self.execute_single_move(mv.clone(), record_history, removed_out);

        if !execute_result {
            return ApplyOutcome::Failed;
        }

        if had_capture
            || had_promotion
            || crate::movement::move_is_directionally_irreversible(&piece, mv.from, mv.to)
        {
            self.turns_without_capture_or_promotion = 0;
        } else {
            self.turns_without_capture_or_promotion += 1;
        }
        self.current_turn = self.current_turn.opposite();
        ApplyOutcome::Ok {
            intermediate: None,
            final_to: mv.to,
        }
    }

    /// Execute a single move (helper for make_move)
    /// Does not change the turn
    /// Returns (success, had_capture, had_promotion)
    fn execute_single_move(
        &mut self,
        mv: Move,
        record_history: bool,
        mut removed_out: Option<&mut Vec<(Position, Piece)>>,
    ) -> (bool, bool, bool) {
        // Get the piece making the move
        let Some(piece) = self.board.get_piece(mv.from) else {
            return (false, false, false);
        };

        // Check if there's a capture at the destination
        let had_capture_dest = self.board.get_piece(mv.to).is_some();

        // Defensive check: cannot capture friendly piece
        if had_capture_dest {
            if let Some(target_piece) = self.board.get_piece(mv.to) {
                if target_piece.color == piece.color {
                    return (false, false, false); // Cannot capture friendly piece
                }
                if let Some(out) = removed_out.as_deref_mut() {
                    out.push((mv.to, target_piece));
                }
            }
        }

        // Check if this piece uses capturing range movement
        let uses_capturing = MovementConfig::uses_capturing_range(&piece, mv.from, mv.to);

        // Track if any captures occurred in the path
        let mut had_capture_path = false;

        // If using capturing range movement, capture all pieces in the path
        if uses_capturing {
            let path_positions = path_utils::path_positions(mv.from, mv.to);
            // Remove all pieces in the path (excluding start and destination)
            // Start is excluded because that's where the moving piece is
            // Destination is excluded because move_piece will handle it
            for pos in path_positions {
                if pos != mv.from && pos != mv.to {
                    if let Some(removed) = self.board.remove_piece(pos) {
                        had_capture_path = true;
                        if let Some(out) = removed_out.as_deref_mut() {
                            out.push((pos, removed));
                        }
                    }
                }
            }
        }

        // Move the piece (destination capture already recorded above)
        self.board.move_piece(mv.from, mv.to);

        // Verify the piece was actually moved
        if self.board.get_piece(mv.from).is_some() {
            // Piece is still at from - move failed
            return (false, false, false);
        }
        if self.board.get_piece(mv.to).is_none() {
            // Piece is not at destination - move failed
            return (false, false, false);
        }

        // Handle promotion if the move indicates promotion
        let had_promotion = mv.promoted;
        if mv.promoted {
            if let Some(mut piece) = self.board.get_piece(mv.to) {
                piece.promote();
                // Update the piece on the board
                self.board.remove_piece(mv.to);
                self.board.place_piece(piece);
            }
        }

        if record_history {
            self.move_history.push(mv);
        }
        let had_capture = had_capture_dest || had_capture_path;
        (true, had_capture, had_promotion)
    }

    /// Executed physical legs (TwoStep and Free Eagle routes have multiple entries).
    pub fn get_move_history(&self) -> &Vec<Move> {
        &self.move_history
    }

    /// Get a copy of the board state (for analysis)
    pub fn clone_board(&self) -> Board {
        self.board.clone()
    }

    /// Create a temporary GameState with the opponent's turn set
    /// Used for attack detection - same board state but opponent's perspective
    pub fn with_opponent_turn(&self) -> GameState {
        let mut state = GameState {
            board: self.board.clone(),
            current_turn: self.current_turn.opposite(),
            move_history: Vec::new(), // Don't copy history for attack checking
            turns_without_capture_or_promotion: self.turns_without_capture_or_promotion, // Preserve counter
            hash: self.hash,
            rep_history: Vec::new(),
            rep_prefix: None,
            eval_inc: None,
            nnue: None,
        };
        state.hash ^= crate::zobrist::side_key(self.current_turn);
        state.hash ^= crate::zobrist::side_key(state.current_turn);
        state.reset_rep_history();
        state
    }

    /// Check if a player has lost (all their royal pieces are captured)
    /// A player loses when ALL their royal pieces (King and Crown Prince) are captured
    pub fn has_lost(&self, color: Color) -> bool {
        self.board.royal_count(color) == 0
    }

    /// Check if a piece type is King, CrownPrince, GreatGeneral, or can promote into one of these
    /// Pieces that count: King, CrownPrince, GreatGeneral, DrunkenElephant (promotes to CrownPrince), FreeKing (promotes to GreatGeneral)
    fn is_king_crownprince_or_greatgeneral(piece_type: PieceType) -> bool {
        matches!(
            piece_type,
            PieceType::King |
            PieceType::CrownPrince |
            PieceType::GreatGeneral |
            PieceType::DrunkenElephant |  // Promotes to CrownPrince
            PieceType::FreeKing // Promotes to GreatGeneral
        )
    }

    /// Draw when [`PROGRESS_DRAW_LIMIT`] consecutive turns had no
    /// irreversible progress (capture, promotion, or permanent directional
    /// advancement that the piece cannot undo by any quiet route).
    pub fn is_draw_by_progress_rule(&self) -> bool {
        self.turns_without_capture_or_promotion >= PROGRESS_DRAW_LIMIT
    }

    /// Check if the game should be adjudicated as a draw
    /// Draw occurs when only Kings, Crown Princes, and Great Generals (including pieces that promote into these) remain
    /// Note: This only applies if there are pieces on the board (empty board is a win, not a draw)
    pub fn is_draw_by_insufficient_material(&self) -> bool {
        let black_pieces = self.board.pieces_by_color(Color::Black);
        let white_pieces = self.board.pieces_by_color(Color::White);

        // If either side has no pieces, it's not a draw (game would have ended already)
        if black_pieces.is_empty() || white_pieces.is_empty() {
            return false;
        }

        // Check if all pieces are King, CrownPrince, GreatGeneral, or can promote into one of these
        black_pieces
            .iter()
            .all(|piece| Self::is_king_crownprince_or_greatgeneral(piece.piece_type))
            && white_pieces
                .iter()
                .all(|piece| Self::is_king_crownprince_or_greatgeneral(piece.piece_type))
    }

    /// Check if the game is over (one player has lost, or draw by insufficient material)
    /// Returns Some(Color) if that color has won, None if game continues
    pub fn get_winner(&self) -> Option<Color> {
        if self.has_lost(Color::Black) {
            Some(Color::White)
        } else if self.has_lost(Color::White) {
            Some(Color::Black)
        } else {
            None
        }
    }

    /// Generate Free Eagle moves with full paths
    pub fn generate_free_eagle_moves(&self, piece: &Piece) -> Vec<Move> {
        self.generate_free_eagle_moves_filtered(piece, false)
    }

    /// Free Eagle moves; when `captures_only`, drop quiet (non-capturing) paths.
    pub fn generate_free_eagle_moves_filtered(
        &self,
        piece: &Piece,
        captures_only: bool,
    ) -> Vec<Move> {
        let mut moves = self.generate_free_eagle_moves_unfiltered(piece);
        if captures_only {
            moves.retain(|mv| self.move_captures_enemy_piece(piece, mv));
        }
        moves
    }

    /// The Free Eagle path builders below already check reach, blockers and
    /// the destination. This preserves the two remaining `is_legal_move`
    /// conditions without regenerating every potential target per candidate.
    fn free_eagle_candidate_allowed(&self, piece: &Piece, target: Position) -> bool {
        piece.color == self.current_turn
            && (target == piece.position
                || !self
                    .board
                    .get_piece(target)
                    .is_some_and(|p| p.color == piece.color))
    }

    fn generate_free_eagle_moves_unfiltered(&self, piece: &Piece) -> Vec<Move> {
        use crate::movement::direction::Direction;

        let mut moves = Vec::new();

        // Forward diagonals for this color
        let forward_diagonals = match piece.color {
            Color::Black => [Direction::NE, Direction::NW],
            Color::White => [Direction::SE, Direction::SW],
        };

        // Other directions (orthogonal and backward diagonals)
        let other_directions = match piece.color {
            Color::Black => [
                Direction::N,
                Direction::S,
                Direction::E,
                Direction::W,
                Direction::SE,
                Direction::SW,
            ],
            Color::White => [
                Direction::N,
                Direction::S,
                Direction::E,
                Direction::W,
                Direction::NE,
                Direction::NW,
            ],
        };

        // Pattern 1: Forward diagonal multi-move (up to 4 spaces)
        for direction in &forward_diagonals {
            let (file_delta, rank_delta) = direction.to_offset();
            let mut path = MovePath::from([piece.position]);
            let mut current = piece.position;

            for _ in 1..=4 {
                let Some(next) = current.offset(file_delta, rank_delta) else {
                    break;
                };

                if let Some(p) = self.board.get_piece(next) {
                    if p.color == piece.color {
                        break; // Blocked by friendly
                    }
                    // Enemy piece - capture and continue
                    path.push(next);
                    current = next;
                    // Generate move to this position
                    if self.free_eagle_candidate_allowed(piece, next) {
                        moves.push(Move::new_free_eagle(piece.position, next, path.clone()));
                    }
                } else {
                    // Empty square
                    path.push(next);
                    current = next;
                    // Generate move to this position
                    if self.free_eagle_candidate_allowed(piece, next) {
                        moves.push(Move::new_free_eagle(piece.position, next, path.clone()));
                    }
                }
            }
        }

        // Pattern 2: Other directions multi-move (up to 3 spaces)
        for direction in &other_directions {
            let (file_delta, rank_delta) = direction.to_offset();
            let mut path = MovePath::from([piece.position]);
            let mut current = piece.position;

            for _ in 1..=3 {
                let Some(next) = current.offset(file_delta, rank_delta) else {
                    break;
                };

                if let Some(p) = self.board.get_piece(next) {
                    if p.color == piece.color {
                        break; // Blocked by friendly
                    }
                    // Enemy piece - capture and continue
                    path.push(next);
                    current = next;
                    // Generate move to this position
                    if self.free_eagle_candidate_allowed(piece, next) {
                        moves.push(Move::new_free_eagle(piece.position, next, path.clone()));
                    }
                } else {
                    // Empty square
                    path.push(next);
                    current = next;
                    // Generate move to this position
                    if self.free_eagle_candidate_allowed(piece, next) {
                        moves.push(Move::new_free_eagle(piece.position, next, path.clone()));
                    }
                }
            }
        }

        // Pattern 3: Forward diagonal special (3 forward + 1 back) - only if capture on 3rd space
        for direction in &forward_diagonals {
            let (file_delta, rank_delta) = direction.to_offset();
            let back_delta = (-file_delta, -rank_delta);

            // Build forward path
            let mut forward_path = MovePath::from([piece.position]);
            let mut pos3 = piece.position;
            let mut valid = true;

            for _ in 0..3 {
                let Some(next) = pos3.offset(file_delta, rank_delta) else {
                    valid = false;
                    break;
                };
                if let Some(p) = self.board.get_piece(next) {
                    if p.color == piece.color {
                        valid = false;
                        break;
                    }
                }
                forward_path.push(next);
                pos3 = next;
            }

            if !valid {
                continue;
            }

            // Check if there's a capture on the 3rd space
            if let Some(p) = self.board.get_piece(pos3) {
                if p.color != piece.color {
                    // Pattern is valid - move 1 space back
                    if let Some(final_pos) = pos3.offset(back_delta.0, back_delta.1) {
                        if let Some(p) = self.board.get_piece(final_pos) {
                            if p.color == piece.color {
                                continue; // Cannot land on friendly
                            }
                        }

                        let mut path = forward_path.clone();
                        path.push(final_pos);

                        if self.free_eagle_candidate_allowed(piece, final_pos) {
                            moves.push(Move::new_free_eagle(piece.position, final_pos, path));
                        }
                    }
                }
            }
        }

        // Pattern 4: Any direction special (2 forward + 1 back) - only if capture on 2nd space
        let all_directions = Direction::ALL;
        for direction in all_directions {
            let (file_delta, rank_delta) = direction.to_offset();
            let back_delta = (-file_delta, -rank_delta);

            // Build forward path
            let mut forward_path = MovePath::from([piece.position]);
            let mut pos2 = piece.position;
            let mut valid = true;

            for _ in 0..2 {
                let Some(next) = pos2.offset(file_delta, rank_delta) else {
                    valid = false;
                    break;
                };
                if let Some(p) = self.board.get_piece(next) {
                    if p.color == piece.color {
                        valid = false;
                        break;
                    }
                }
                forward_path.push(next);
                pos2 = next;
            }

            if !valid {
                continue;
            }

            // Check if there's a capture on the 2nd space
            if let Some(p) = self.board.get_piece(pos2) {
                if p.color != piece.color {
                    // Pattern is valid - move 1 space back
                    if let Some(final_pos) = pos2.offset(back_delta.0, back_delta.1) {
                        if let Some(p) = self.board.get_piece(final_pos) {
                            if p.color == piece.color {
                                continue; // Cannot land on friendly
                            }
                        }

                        let mut path = forward_path.clone();
                        path.push(final_pos);

                        if self.free_eagle_candidate_allowed(piece, final_pos) {
                            moves.push(Move::new_free_eagle(piece.position, final_pos, path));
                        }
                    }
                }
            }
        }

        // Pattern 5: Every adjacent capture-and-return route matters: identical
        // endpoints can remove different victims. Do not stop at the first one.
        for direction in Direction::ALL {
            let (df, dr) = direction.to_offset();
            let Some(victim) = piece.position.offset(df, dr) else {
                continue;
            };
            if self
                .board
                .get_piece(victim)
                .is_some_and(|p| p.color != piece.color)
                && self.free_eagle_candidate_allowed(piece, piece.position)
            {
                moves.push(Move::new_free_eagle(
                    piece.position,
                    piece.position,
                    [piece.position, victim, piece.position],
                ));
            }
        }

        // Pattern 6: Both forward diagonals can supply a two-square return
        // capture, provided the first square is empty or an enemy.
        for direction in &forward_diagonals {
            let (df, dr) = direction.to_offset();
            let Some(first) = piece.position.offset(df, dr) else {
                continue;
            };
            let Some(second) = first.offset(df, dr) else {
                continue;
            };
            if self
                .board
                .get_piece(first)
                .is_some_and(|p| p.color == piece.color)
            {
                continue;
            }
            if self
                .board
                .get_piece(second)
                .is_some_and(|p| p.color != piece.color)
                && self.free_eagle_candidate_allowed(piece, piece.position)
            {
                moves.push(Move::new_free_eagle(
                    piece.position,
                    piece.position,
                    [piece.position, first, second, piece.position],
                ));
            }
        }

        // Also generate standard range moves (Pattern 0)
        let config = MovementConfig::for_piece(piece);
        for capability in &config.capabilities {
            if let crate::movement::types::MovementCapability::Range { .. } = capability {
                let potential_targets = crate::movement::MovementGenerator::generate_targets(
                    piece,
                    &self.board,
                    std::slice::from_ref(capability),
                );

                for target in potential_targets {
                    if self.free_eagle_candidate_allowed(piece, target) {
                        // Standard range move - no path needed
                        moves.push(Move::new(piece.position, target));
                    }
                }
            }
        }

        moves
    }
}

#[cfg(test)]
mod free_eagle_gate_tests {
    use super::*;

    #[test]
    fn trusted_free_eagle_ranges_match_legacy_normalization_on_seeded_boards() {
        use rand::{Rng, SeedableRng};
        let mut rng = rand::rngs::StdRng::seed_from_u64(0x000f_4eee_a61e);
        for color in [Color::Black, Color::White] {
            for fixture in 0..64 {
                let mut board = Board::new();
                let from = Position::new(rng.gen_range(0..36), rng.gen_range(0..36)).unwrap();
                let eagle = Piece::new(PieceType::FreeEagle, color, from);
                board.place_piece(eagle);
                for _ in 0..if fixture % 2 == 0 { 32 } else { 800 } {
                    let square = Position::new(rng.gen_range(0..36), rng.gen_range(0..36)).unwrap();
                    if square != from {
                        board.place_piece(Piece::new(
                            PieceType::Pawn,
                            if rng.gen_bool(0.5) {
                                color
                            } else {
                                color.opposite()
                            },
                            square,
                        ));
                    }
                }
                let mut state = GameState::new();
                state.restore_position(board, color, 17);
                let generated = state.generate_free_eagle_moves(&eagle);
                for mv in generated.iter().filter(|mv| !mv.is_free_eagle()) {
                    // Reproduce the previous trusted endpoint normalization,
                    // including the first matching route rather than choosing
                    // an arbitrary route with the same endpoint.
                    let mut legacy = mv.clone();
                    if let Some(path) = generated
                        .iter()
                        .find(|candidate| candidate.to == mv.to)
                        .and_then(Move::free_eagle_path)
                    {
                        legacy.data = MoveData::FreeEagle { path: path.into() };
                    }
                    let mut reference = state.clone();
                    reference.make_move_for_search(legacy).unwrap();
                    let before_hash = state.hash();
                    let undo = state.make_move_for_search(mv.clone()).unwrap();
                    assert_eq!(state.hash(), reference.hash());
                    assert_eq!(state.hash(), crate::zobrist::compute(&state));
                    assert_eq!(
                        crate::notation::tsfen_encode(
                            &crate::board_position::BoardPosition::from_state(&state),
                        ),
                        crate::notation::tsfen_encode(
                            &crate::board_position::BoardPosition::from_state(&reference),
                        )
                    );
                    state.unmake_move_for_search(undo);
                    assert_eq!(state.hash(), before_hash);
                    assert_eq!(state.hash(), crate::zobrist::compute(&state));
                }
            }
        }
    }

    #[test]
    fn trusted_free_eagle_standard_ranges_match_checked_route_normalization() {
        for color in [Color::Black, Color::White] {
            for origin in [(0, 0), (18, 18), (35, 35)] {
                for pattern in 0..16 {
                    let mut state = GameState::new();
                    let from = Position::new(origin.0, origin.1).unwrap();
                    state.place_piece(Piece::new(PieceType::FreeEagle, color, from));
                    for (bit, (df, dr)) in [(1, 1), (2, 2), (-1, 0), (0, 4)].into_iter().enumerate()
                    {
                        if let Some(to) = from.offset(df, dr) {
                            state.place_piece(Piece::new(
                                PieceType::Pawn,
                                if pattern & (1 << bit) == 0 {
                                    color.opposite()
                                } else {
                                    color
                                },
                                to,
                            ));
                        }
                    }
                    state.set_current_turn(color);
                    state.set_turns_without_capture_or_promotion(17);
                    state.reset_rep_history();
                    let snapshot = crate::notation::tsfen_encode(
                        &crate::board_position::BoardPosition::from_state(&state),
                    );
                    let before_hash = state.hash();
                    for mv in state
                        .generate_legal_moves()
                        .into_iter()
                        .filter(|mv| mv.from == from && !mv.is_free_eagle() && !mv.is_two_step())
                    {
                        let mut checked = state.clone();
                        checked.make_move(mv.clone());
                        assert_eq!(checked.get_current_turn(), color.opposite());
                        let undo = state.make_move_for_search(mv).expect("generated range");
                        assert_eq!(
                            crate::board_position::BoardPosition::from_state(&state),
                            crate::board_position::BoardPosition::from_state(&checked)
                        );
                        assert_eq!(state.hash(), checked.hash());
                        assert_eq!(state.hash(), crate::zobrist::compute(&state));
                        assert_eq!(state.repetition_count(), checked.repetition_count());
                        state.unmake_move_for_search(undo);
                        assert_eq!(state.hash(), before_hash);
                        assert_eq!(
                            crate::notation::tsfen_encode(
                                &crate::board_position::BoardPosition::from_state(&state),
                            ),
                            snapshot
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn constructed_free_eagle_paths_apply_including_capture_and_return() {
        let origins = [(0, 0), (1, 34), (18, 18), (30, 5)];
        for color in [Color::Black, Color::White] {
            for (file, rank) in origins {
                for pattern in 0..64 {
                    let mut state = GameState::new();
                    let origin = Position::new(file, rank).unwrap();
                    let eagle = Piece::new(PieceType::FreeEagle, color, origin);
                    state.place_piece(eagle);
                    for (i, (df, dr)) in [
                        (1, 1),
                        (2, 2),
                        (-1, 0),
                        (0, 2),
                        (3, -3),
                        (-2, -2),
                        (0, -1),
                        (2, 0),
                        (-3, 3),
                        (3, 3),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if let Some(pos) = origin.offset(df, dr) {
                            if (pattern >> (i % 6)) & 1 != 0 {
                                let occupant = if i % 3 == 0 { color } else { color.opposite() };
                                state.place_piece(Piece::new(PieceType::Pawn, occupant, pos));
                            }
                        }
                    }
                    state.set_current_turn(color);
                    for mv in state.generate_free_eagle_moves(&eagle) {
                        // A destination-only reach probe rejects the origin;
                        // complete capture-and-return paths must bypass it.
                        if mv.from != mv.to {
                            assert!(state.is_legal_move(mv.from, mv.to));
                        }
                        let mut child = state.clone();
                        child.make_move(mv.clone());
                        assert_eq!(
                            child.get_current_turn(),
                            color.opposite(),
                            "{color:?} {origin:?} {pattern} {mv:?}"
                        );
                        assert_eq!(child.hash(), crate::zobrist::compute(&child));
                    }
                    state.set_current_turn(color.opposite());
                    assert!(state.generate_free_eagle_moves(&eagle).is_empty());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::PieceType;

    #[test]
    fn mutable_board_edits_refresh_hash_repetition_and_both_caches() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let mv = state.generate_legal_moves()[0].clone();
        state.make_move(mv);
        let mut weights = crate::eval::EvalWeights::seed();
        weights.nnue_runtime = Some(crate::nnue::tests::net(32, "board-edit"));
        state.ensure_eval_inc(&weights);
        let history = state.move_history.clone();
        {
            let mut board = state.get_board_mut();
            board.remove_piece(Position::new(0, 0).unwrap());
            board.place_piece(Piece::new(
                PieceType::Rook,
                Color::Black,
                Position::new(15, 15).unwrap(),
            ));
        }
        assert_eq!(state.hash(), crate::zobrist::compute(&state));
        assert_eq!(state.rep_history, vec![state.repetition_key()]);
        assert_eq!(state.move_history, history);
        assert!(state.eval_inc.is_none());
        assert!(state.nnue.is_none());
        state.ensure_eval_inc(&weights);
        assert_eq!(
            state.eval_inc(),
            Some(&crate::eval::EvalInc::from_board(
                state.get_board(),
                &weights
            ))
        );
        assert!(state
            .nnue
            .as_ref()
            .unwrap()
            .matches_rebuild(state.get_board()));
        let before_hash = state.hash();
        let before_rep = state.rep_history.clone();
        // A read through the guard does not erase valid caches/history.
        assert!(state
            .get_board_mut()
            .get_piece(Position::new(15, 15).unwrap())
            .is_some());
        assert!(state.eval_inc.is_some());
        assert!(state.nnue.is_some());
        assert_eq!(state.hash(), before_hash);
        assert_eq!(state.rep_history, before_rep);
    }

    #[test]
    fn invalid_promotion_flags_are_rejected_without_mutating_state() {
        for color in [Color::Black, Color::White] {
            let rank = |black_rank| {
                if color == Color::Black {
                    black_rank
                } else {
                    35 - black_rank
                }
            };
            for (kind, from_rank, to_rank, already_promoted, promote) in [
                (PieceType::Pawn, 8, 9, false, true),
                (PieceType::Pawn, 34, 35, false, false),
                (PieceType::Knight, 32, 34, false, false),
                (PieceType::Pawn, 26, 27, true, true),
                (PieceType::King, 8, 9, false, true),
            ] {
                let from = Position::new(8, rank(from_rank)).unwrap();
                let to =
                    Position::new(if kind == PieceType::Knight { 9 } else { 8 }, rank(to_rank))
                        .unwrap();
                let mut piece = Piece::new(kind, color, from);
                if already_promoted {
                    piece.promote();
                }
                let mut state = GameState::new();
                state.place_piece(piece);
                state.set_current_turn(color);
                state.set_turns_without_capture_or_promotion(99);
                state.reset_rep_history();
                state.ensure_eval_inc(&crate::eval::EvalWeights::seed());
                let before = state.clone();
                assert!(state
                    .make_move(Move::new_with_promotion(from, to, promote))
                    .is_none());
                assert_eq!(state.current_turn, before.current_turn);
                assert_eq!(state.hash, before.hash);
                assert_eq!(state.turns_without_capture_or_promotion, 99);
                assert_eq!(state.move_history, before.move_history);
                assert_eq!(state.rep_history, before.rep_history);
                assert_eq!(state.eval_inc, before.eval_inc);
                assert_eq!(
                    crate::board_position::BoardPosition::from_state(&state),
                    crate::board_position::BoardPosition::from_state(&before)
                );
            }
        }
    }

    #[test]
    fn two_step_promotion_can_use_an_intermediate_in_the_zone() {
        for color in [Color::Black, Color::White] {
            let rank = |black_rank| {
                if color == Color::Black {
                    black_rank
                } else {
                    35 - black_rank
                }
            };
            let from = Position::new(18, rank(24)).unwrap();
            let to = Position::new(19, rank(24)).unwrap();
            let mut state = GameState::new();
            state.place_piece(Piece::new(PieceType::Lion, color, from));
            state.set_current_turn(color);
            let mv = state
                .generate_legal_moves()
                .into_iter()
                .find(|mv| mv.to == to && mv.promoted)
                .expect("promotion through an intermediate in the zone");
            let via = mv.intermediate().unwrap();
            assert_eq!(via.rank(), rank(25));
            assert_eq!(state.make_move(mv), Some(via));
            let promoted = state.get_board().get_piece(to).unwrap();
            assert_eq!(promoted.piece_type, PieceType::FuriousFiend);
            assert!(promoted.is_promoted);
        }
    }

    #[test]
    fn free_eagle_history_records_every_executed_leg() {
        for color in [Color::Black, Color::White] {
            let mut state = GameState::new();
            let from = Position::new(18, 18).unwrap();
            let eagle = Piece::new(PieceType::FreeEagle, color, from);
            state.place_piece(eagle);
            state.place_piece(Piece::new(
                PieceType::Pawn,
                color.opposite(),
                Position::new(19, 19).unwrap(),
            ));
            let prefix_from = Position::new(5, 5).unwrap();
            let prefix_to = prefix_from
                .offset(0, if color == Color::Black { -1 } else { 1 })
                .unwrap();
            state.place_piece(Piece::new(PieceType::Pawn, color.opposite(), prefix_from));
            state.set_current_turn(color.opposite());
            let prefix = Move::new(prefix_from, prefix_to);
            state.make_move(prefix.clone());
            assert_eq!(state.get_current_turn(), color);

            let mut lengths = [false; 6];
            let mut saw_return = false;
            for mv in state.generate_free_eagle_moves(&eagle) {
                let Some(path) = mv.free_eagle_path() else {
                    continue;
                };
                lengths[path.len()] = true;
                saw_return |= mv.to == from;
                let mut child = state.clone();
                child.make_move(mv.clone());
                assert_eq!(child.get_current_turn(), color.opposite());
                let history = child.get_move_history();
                assert_eq!(history.len(), path.len(), "{mv:?}");
                assert_eq!(history[0], prefix);
                for (record, leg) in history[1..].iter().zip(path.windows(2)) {
                    assert_eq!((record.from, record.to), (leg[0], leg[1]));
                }
                assert_eq!(history.last().unwrap().to, mv.to);
                assert!(child.get_board().get_piece(mv.to).is_some());
                assert_eq!(child.hash(), crate::zobrist::compute(&child));
            }
            assert!(lengths[2..=5].iter().all(|&seen| seen));
            assert!(saw_return);
        }
    }

    #[test]
    fn restoring_a_position_invalidates_and_rebuilds_both_evaluators() {
        let mut weights = crate::eval::EvalWeights::seed();
        weights.noise_scale = 0.0;
        weights.nnue_runtime = Some(crate::nnue::tests::net(32, "restore-position"));
        let mut state = GameState::new();
        state.setup_initial_position();
        state.ensure_eval_inc(&weights);
        assert!(state.eval_inc.is_some());
        assert!(state.nnue.is_some());

        let mut replacement = GameState::new();
        for (kind, color, file, rank) in [
            (PieceType::King, Color::Black, 0, 0),
            (PieceType::King, Color::White, 35, 35),
            (PieceType::Pawn, Color::White, 10, 20),
        ] {
            replacement.place_piece(Piece::new(kind, color, Position::new(file, rank).unwrap()));
        }
        replacement.set_current_turn(Color::White);
        replacement.set_turns_without_capture_or_promotion(42);
        replacement.reset_rep_history();
        state.restore_position(replacement.clone_board(), Color::White, 42);
        assert!(state.eval_inc.is_none());
        assert!(state.nnue.is_none());
        assert!(state.get_move_history().is_empty());
        assert_eq!(state.hash(), replacement.hash());
        assert_eq!(state.repetition_count(), 1);
        let uncached = crate::eval::evaluate(&state, &weights);
        state.ensure_eval_inc(&weights);
        assert_eq!(
            state.eval_inc(),
            Some(&crate::eval::EvalInc::from_board(
                state.get_board(),
                &weights
            ))
        );
        assert!(state
            .nnue
            .as_ref()
            .unwrap()
            .matches_rebuild(state.get_board()));
        assert_eq!(crate::eval::evaluate(&state, &weights), uncached);
    }

    #[test]
    fn test_initial_state() {
        let state = GameState::new();
        assert_eq!(state.get_current_turn(), Color::Black);
        assert_eq!(state.generate_legal_moves().len(), 0); // Empty board
    }

    #[test]
    fn test_king_move_generation() {
        let mut state = GameState::new();
        let king = Piece::new(
            PieceType::King,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );
        state.place_piece(king);

        let moves = state.generate_legal_moves();
        // King can move up to 2 squares in 8 directions
        // In center of board: 24 squares (8 directions * 2 steps + 8 intermediate + 8 immediate)
        // Actually, it's all squares within 2 steps: 5x5 - 1 = 24 squares
        assert!(moves.len() >= 8); // At least 8 immediate adjacent squares
        assert!(moves.len() <= 24); // At most 24 squares (5x5 grid minus center)
                                    // All moves should not be promoted (kings don't promote)
        for mv in moves {
            assert!(!mv.promoted);
        }
    }

    #[test]
    fn test_pawn_move_generation() {
        let mut state = GameState::new();
        let pawn = Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );
        state.place_piece(pawn);

        let moves = state.generate_legal_moves();
        // Pawn can move forward (1) or diagonally (2), but only if legal
        assert!(!moves.is_empty()); // At least forward move
    }

    #[test]
    fn test_pawn_cannot_move_diagonally_to_empty() {
        let mut state = GameState::new();
        let pawn = Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );
        state.place_piece(pawn);

        let moves = state.generate_legal_moves();
        // Pawns can only move forward (same file)
        for mv in moves {
            assert_eq!(
                mv.from.file(),
                mv.to.file(),
                "Pawn must move forward (same file)"
            );
            // Pawn should move forward (increasing rank for Black)
            assert!(mv.to.rank() > mv.from.rank(), "Pawn must move forward");
        }
    }

    #[test]
    fn test_initial_position_setup() {
        let mut state = GameState::new();
        state.setup_initial_position();

        // Check kings are in place
        assert!(state
            .board
            .get_piece(Position::new(17, 0).unwrap())
            .is_some());
        assert_eq!(
            state
                .board
                .get_piece(Position::new(17, 0).unwrap())
                .unwrap()
                .piece_type,
            PieceType::King
        );
        assert_eq!(
            state
                .board
                .get_piece(Position::new(17, 0).unwrap())
                .unwrap()
                .color,
            Color::Black
        );

        assert!(state
            .board
            .get_piece(Position::new(18, 35).unwrap())
            .is_some());
        assert_eq!(
            state
                .board
                .get_piece(Position::new(18, 35).unwrap())
                .unwrap()
                .piece_type,
            PieceType::King
        );
        assert_eq!(
            state
                .board
                .get_piece(Position::new(18, 35).unwrap())
                .unwrap()
                .color,
            Color::White
        );

        // Check pawns are in place
        for file in 0..36 {
            assert!(state
                .board
                .get_piece(Position::new(file, 10).unwrap())
                .is_some());
            assert_eq!(
                state
                    .board
                    .get_piece(Position::new(file, 10).unwrap())
                    .unwrap()
                    .piece_type,
                PieceType::Pawn
            );
            assert_eq!(
                state
                    .board
                    .get_piece(Position::new(file, 10).unwrap())
                    .unwrap()
                    .color,
                Color::Black
            );

            assert!(state
                .board
                .get_piece(Position::new(file, 25).unwrap())
                .is_some());
            assert_eq!(
                state
                    .board
                    .get_piece(Position::new(file, 25).unwrap())
                    .unwrap()
                    .piece_type,
                PieceType::Pawn
            );
            assert_eq!(
                state
                    .board
                    .get_piece(Position::new(file, 25).unwrap())
                    .unwrap()
                    .color,
                Color::White
            );
        }

        // Check that there are legal moves from initial position
        let moves = state.generate_legal_moves();
        assert!(!moves.is_empty());
    }

    #[test]
    fn test_king_path_blocking() {
        let mut state = GameState::new();
        let king = Piece::new(
            PieceType::King,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );
        state.place_piece(king);

        // Place a blocking piece one square away
        let blocker = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(12, 10).unwrap(),
        );
        state.place_piece(blocker);

        let moves = state.generate_legal_moves();
        // King should be able to move to the blocking piece (capture) but not beyond
        // Should be able to move to (11, 10) and (12, 10) but not (13, 10)
        let can_capture_blocker = moves.iter().any(|m| m.to == Position::new(12, 10).unwrap());
        let cannot_jump_over = !moves.iter().any(|m| m.to == Position::new(13, 10).unwrap());

        assert!(can_capture_blocker);
        assert!(cannot_jump_over);
    }

    #[test]
    fn test_pawn_promotion() {
        let mut state = GameState::new();
        // Place a black pawn near promotion zone (rank 24, moving to rank 25)
        let pawn = Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(10, 24).unwrap(),
        );
        state.place_piece(pawn);

        let moves = state.generate_legal_moves();
        // Should have a move to rank 25 that is promoted
        let promotion_move = moves.iter().find(|m| m.to.rank() == 25);
        assert!(promotion_move.is_some());
        assert!(promotion_move.unwrap().promoted);

        // Place a white pawn near promotion zone (rank 11, moving to rank 10)
        let mut state2 = GameState::new();
        // Make a dummy move to switch to White's turn
        let dummy_piece = Piece::new(PieceType::King, Color::Black, Position::new(0, 0).unwrap());
        state2.place_piece(dummy_piece);
        let dummy_move = Move::new(Position::new(0, 0).unwrap(), Position::new(0, 1).unwrap());
        state2.make_move(dummy_move); // This switches to White's turn

        let pawn2 = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(10, 11).unwrap(),
        );
        state2.place_piece(pawn2);

        let moves2 = state2.generate_legal_moves();
        // Should have a move to rank 10 that is promoted
        let promotion_move2 = moves2.iter().find(|m| m.to.rank() == 10);
        assert!(promotion_move2.is_some());
        assert!(promotion_move2.unwrap().promoted);
    }

    #[test]
    fn test_capturing_range_movement() {
        let mut state = GameState::new();

        // Place a Great General (promoted Free King with capturing range movement)
        let great_general = Piece::new(
            PieceType::GreatGeneral,
            Color::Black,
            Position::new(10, 10).unwrap(),
        );
        state.place_piece(great_general);

        // Place enemy pieces in the path (diagonal)
        let enemy1 = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(11, 11).unwrap(),
        );
        state.place_piece(enemy1);
        let enemy2 = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(12, 12).unwrap(),
        );
        state.place_piece(enemy2);
        let enemy3 = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(13, 13).unwrap(),
        );
        state.place_piece(enemy3);

        // Place a friendly piece in the path (should be captured, but movement continues)
        let friendly = Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(14, 14).unwrap(),
        );
        state.place_piece(friendly);

        // Place an enemy piece at the destination (after the friendly piece)
        let enemy_dest = Piece::new(
            PieceType::Pawn,
            Color::White,
            Position::new(15, 15).unwrap(),
        );
        state.place_piece(enemy_dest);

        // Test that we cannot land on the friendly piece
        let mv1 = Move::new_with_promotion(
            Position::new(10, 10).unwrap(),
            Position::new(14, 14).unwrap(),
            false,
        );
        // This should fail because we can't land on a friendly piece
        assert!(state.make_move(mv1).is_none());

        // But we can move past it to the enemy piece
        let mv = Move::new_with_promotion(
            Position::new(10, 10).unwrap(),
            Position::new(15, 15).unwrap(),
            false,
        );
        // make_move returns None for regular moves (Some(intermediate) only for two-step moves)
        assert!(state.make_move(mv).is_none());

        // Verify all pieces in the path are gone (including the friendly piece)
        assert!(
            state.board.is_empty(Position::new(11, 11).unwrap()),
            "Enemy piece 1 should be captured"
        );
        assert!(
            state.board.is_empty(Position::new(12, 12).unwrap()),
            "Enemy piece 2 should be captured"
        );
        assert!(
            state.board.is_empty(Position::new(13, 13).unwrap()),
            "Enemy piece 3 should be captured"
        );
        assert!(
            state.board.is_empty(Position::new(14, 14).unwrap()),
            "Friendly piece should be captured"
        );

        // Verify the Great General is at the destination (destination is not empty, it has the Great General)
        let moved_piece = state.board.get_piece(Position::new(15, 15).unwrap());
        assert!(
            moved_piece.is_some(),
            "Great General should be at destination"
        );
        assert_eq!(moved_piece.unwrap().piece_type, PieceType::GreatGeneral);
        assert_eq!(moved_piece.unwrap().color, Color::Black);

        // Verify the original position is now empty
        assert!(
            state.board.is_empty(Position::new(10, 10).unwrap()),
            "Original position should be empty"
        );
    }

    #[test]
    fn make_move_accepts_peacock_two_step_second_leg_only() {
        // Peacock: first leg forward-diagonal range, second any-diagonal range.
        // Block forward diagonals from the intermediate so a fresh full `can_reach`
        // from there fails, while the recorded second-leg SE ray is still legal.
        // Validated `make_move` used to reject this (search still accepted it).
        let mut state = GameState::new();
        let from = Position::new(10, 10).unwrap();
        let mid = Position::new(12, 12).unwrap(); // NE 2 (Black forward diagonal)
        let to = Position::new(17, 7).unwrap(); // SE 5 from mid (second leg only)
        state.place_piece(Piece::new(PieceType::Peacock, Color::Black, from));
        // Occupy adjacent forward-diagonal squares so Peacock cannot start a new
        // TwoStep from `mid` (first leg is forward-diagonal only).
        state.place_piece(Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(13, 13).unwrap(),
        ));
        state.place_piece(Piece::new(
            PieceType::Pawn,
            Color::Black,
            Position::new(11, 13).unwrap(),
        ));

        let at_mid = Piece::new(PieceType::Peacock, Color::Black, mid);
        assert!(
            !at_mid.can_reach(to, &state.board),
            "precondition: full can_reach from intermediate must fail"
        );

        let mv = Move::new_two_step(from, mid, to);
        assert!(
            state
                .generate_legal_moves()
                .iter()
                .any(|m| { m.from == from && m.to == to && m.intermediate() == Some(mid) }),
            "move must be in legal generation"
        );

        let intermediate = state.make_move(mv);
        assert_eq!(intermediate, Some(mid));
        assert_eq!(state.get_current_turn(), Color::White);
        let piece = state.board.get_piece(to).expect("Peacock at destination");
        assert_eq!(piece.piece_type, PieceType::Peacock);
        assert!(state.board.is_empty(from));
        assert!(state.board.is_empty(mid));
    }

    #[test]
    fn progress_draw_at_limit_not_before() {
        let mut state = GameState::new();
        state.setup_initial_position();
        assert!(!state.is_draw_by_progress_rule());
        state.set_turns_without_capture_or_promotion(PROGRESS_DRAW_LIMIT - 1);
        assert!(!state.is_draw_by_progress_rule());
        state.set_turns_without_capture_or_promotion(PROGRESS_DRAW_LIMIT);
        assert!(state.is_draw_by_progress_rule());
    }

    #[test]
    fn fivefold_repetition_draw_after_five_occurrences() {
        let mut state = GameState::new();
        state.clear_board();
        let b_from = Position::new(10, 10).unwrap();
        let b_to = Position::new(10, 11).unwrap();
        let w_from = Position::new(20, 20).unwrap();
        let w_to = Position::new(20, 21).unwrap();
        state.place_piece(Piece::new(PieceType::King, Color::Black, b_from));
        state.place_piece(Piece::new(PieceType::King, Color::White, w_from));
        state.set_current_turn(Color::Black);
        state.reset_rep_history();
        assert_eq!(state.repetition_count(), 1);
        assert!(!state.is_draw_by_fivefold_repetition());

        let play_cycle = |state: &mut GameState| {
            let t0 = state.get_current_turn();
            let _ = state.make_move(Move::new(b_from, b_to));
            assert_ne!(state.get_current_turn(), t0, "black out");
            let _ = state.make_move(Move::new(w_from, w_to));
            let _ = state.make_move(Move::new(b_to, b_from));
            let _ = state.make_move(Move::new(w_to, w_from));
            assert_eq!(state.get_current_turn(), Color::Black);
        };

        // After reset, count=1 at start. Each full cycle returns to start.
        for n in 2..=4 {
            play_cycle(&mut state);
            assert_eq!(state.repetition_count(), n, "occurrence {}", n);
            assert!(!state.is_draw_by_fivefold_repetition());
        }
        play_cycle(&mut state);
        assert_eq!(state.repetition_count(), 5);
        assert!(state.is_draw_by_fivefold_repetition());
    }

    #[test]
    fn boxed_in_shortcut_only_skips_pieces_without_moves() {
        use rand::{rngs::StdRng, Rng, SeedableRng};
        let mut state = GameState::new();
        state.setup_initial_position();
        let mut rng = StdRng::seed_from_u64(7);
        let (mut skipped, mut checked) = (0, 0);
        for ply in 0..150 {
            for color in [Color::Black, Color::White] {
                let pieces = state.get_board().pieces_by_color(color).to_vec();
                for piece in &pieces {
                    checked += 1;
                    if is_boxed_in(piece, state.get_board()) {
                        skipped += 1;
                        let config = MovementConfig::for_piece(piece);
                        let targets = crate::movement::MovementGenerator::generate_targets(
                            piece,
                            state.get_board(),
                            &config.capabilities,
                        );
                        assert!(targets.is_empty(), "ply {ply}: {piece:?} has {targets:?}");
                    }
                }
            }
            let moves = state.generate_legal_moves();
            if moves.is_empty() {
                break;
            }
            let mv = moves[rng.gen_range(0..moves.len())].clone();
            state.make_move(mv);
        }
        assert!(
            skipped > checked / 4,
            "shortcut should fire often: {skipped}/{checked}"
        );
    }

    #[test]
    fn royal_promotion_make_unmake_preserves_indices_and_clones() {
        fn check_royals(board: &Board, color: Color, expected: &[Position]) {
            let mut actual = board.royal_squares(color).to_vec();
            actual.sort_unstable();
            let mut expected = expected.to_vec();
            expected.sort_unstable();
            assert_eq!(actual, expected);
            assert_eq!(board.royal_count(color) as usize, expected.len());
            assert_eq!(
                board.single_royal(color),
                (expected.len() == 1).then(|| expected[0]),
            );
        }

        for color in [Color::Black, Color::White] {
            for kind in [PieceType::DrunkenElephant, PieceType::CrownPrince] {
                for spare_royal in [false, true] {
                    let (from_rank, to_rank) = match color {
                        Color::Black => (24, 25),
                        Color::White => (11, 10),
                    };
                    let from = Position::new(12, from_rank).unwrap();
                    let to = Position::new(12, to_rank).unwrap();
                    let spare = Position::new(4, 4).unwrap();
                    let enemy = Position::new(35, 35).unwrap();
                    let mover = Piece::new(kind, color, from);
                    let mut state = GameState::new();
                    state.place_piece(mover);
                    if spare_royal {
                        state.place_piece(Piece::new(PieceType::King, color, spare));
                    }
                    state.place_piece(Piece::new(PieceType::King, color.opposite(), enemy));
                    state.set_current_turn(color);
                    state.reset_rep_history();
                    let before_hash = state.hash();
                    let before_history = state.rep_history.clone();
                    let mut before = Vec::new();
                    if kind.is_royal() {
                        before.push(from);
                    }
                    if spare_royal {
                        before.push(spare);
                    }
                    check_royals(&state.board, color, &before);
                    let original = state.clone();
                    let mv = Move::new_with_promotion(from, to, true);
                    assert!(state.generate_legal_moves().contains(&mv));
                    let undo = state.make_move_for_search(mv).expect("legal promotion");
                    let promoted = state.board.get_piece(to).unwrap();
                    assert_eq!(promoted.piece_type, kind.promotes_to().unwrap());
                    assert!(promoted.is_promoted);
                    assert_eq!(promoted.base_piece_type, Some(kind));
                    let mut after = vec![to];
                    if spare_royal {
                        after.push(spare);
                    }
                    check_royals(&state.board, color, &after);
                    check_royals(&state.board, color.opposite(), &[enemy]);
                    check_royals(&original.board, color, &before);

                    let mut copied_child = state.clone();
                    copied_child.unmake_move_for_search(undo.clone());
                    check_royals(&copied_child.board, color, &before);
                    assert_eq!(copied_child.board.get_piece(from), Some(mover));
                    assert_eq!(copied_child.hash(), before_hash);
                    assert_eq!(copied_child.rep_history, before_history);
                    check_royals(&state.board, color, &after);

                    state.unmake_move_for_search(undo);
                    check_royals(&state.board, color, &before);
                    check_royals(&state.board, color.opposite(), &[enemy]);
                    assert_eq!(state.board.get_piece(from), Some(mover));
                    assert!(state.board.is_empty(to));
                    assert_eq!(state.get_current_turn(), color);
                    assert_eq!(state.hash(), before_hash);
                    assert_eq!(state.rep_history, before_history);
                }
            }
        }
    }

    #[test]
    fn make_unmake_restores_rep_history() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let before_len = state.rep_history.len();
        let before_key = state.repetition_key();
        let mv = state.generate_legal_moves()[0].clone();
        let undo = state.make_move_for_search(mv).expect("legal");
        assert_eq!(state.rep_history.len(), before_len + 1);
        state.unmake_move_for_search(undo);
        assert_eq!(state.rep_history.len(), before_len);
        assert_eq!(state.repetition_key(), before_key);
        assert_eq!(state.repetition_count(), 1);
    }

    #[test]
    fn repetition_prefix_matches_full_history_including_filter_collisions() {
        let mut state = GameState::new();
        let current = state.repetition_key();
        // Every key shares the absence-filter bit. Only exact keys count.
        state.rep_history = (0..2000)
            .map(|i| current.wrapping_add((i % 137) * 16384))
            .collect();
        state.prepare_search_repetition();
        assert!(state.rep_prefix.is_some());
        for extra in [current, current.wrapping_add(16384), current ^ 1] {
            state.rep_history.push(extra);
        }
        for i in 0..140 {
            let key = current.wrapping_add(i * 16384);
            state.hash = key ^ crate::zobrist::draw_key(state.turns_without_capture_or_promotion);
            assert_eq!(
                state.repetition_count(),
                state.rep_history.iter().filter(|&&k| k == key).count()
            );
        }
        let mut branch = state.clone();
        branch.pop_repetition_key();
        branch.pop_repetition_key();
        branch.pop_repetition_key();
        assert!(branch.rep_prefix.is_some());
        branch.pop_repetition_key();
        assert!(branch.rep_prefix.is_none());
        assert!(
            state.rep_prefix.is_some(),
            "a cloned branch must not invalidate its parent"
        );
        branch.reset_rep_history();
        assert!(branch.rep_prefix.is_none());
        assert_eq!(branch.repetition_count(), 1);
    }

    #[test]
    fn repetition_prefix_rebuilt_in_child_is_invalidated_by_unmake() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let key = state.repetition_key();
        state.rep_history = (0..200).map(|i| key.wrapping_add(i)).collect();
        state.prepare_search_repetition();
        let before = state.repetition_count();
        let mv = state.generate_legal_moves()[0].clone();
        let undo = state.make_move_for_search(mv).unwrap();
        assert_eq!(
            state.repetition_count(),
            state
                .rep_history
                .iter()
                .filter(|&&k| k == state.repetition_key())
                .count()
        );
        state.prepare_search_repetition();
        state.unmake_move_for_search(undo);
        assert!(state.rep_prefix.is_none());
        assert_eq!(state.repetition_count(), before);
    }

    #[test]
    fn repetition_prefix_tracks_null_push_pop_and_independent_clone_suffixes() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let black = state.repetition_key();
        state.set_current_turn(Color::White);
        let white = state.repetition_key();
        state.set_current_turn(Color::Black);
        let mut filler = black.wrapping_add(1);
        if filler == white {
            filler = filler.wrapping_add(1);
        }
        state.rep_history = vec![filler; 180];
        state.rep_history[0] = white;
        state.rep_history[179] = black;
        state.prepare_search_repetition();
        let naive_count = |position: &GameState| {
            position
                .rep_history
                .iter()
                .filter(|&&key| key == position.repetition_key())
                .count()
        };
        let before_history = state.rep_history.clone();
        let before_hash = state.hash();
        assert_eq!(state.repetition_count(), 1);

        // Match the null-move protocol in alphabeta_impl: flip STM, push,
        // probe the child, then pop before restoring the original STM.
        let prev_turn = state.get_current_turn();
        state.set_current_turn(prev_turn.opposite());
        state.push_repetition_key();
        assert_eq!(state.repetition_count(), naive_count(&state));
        assert_eq!(state.repetition_count(), 2);
        assert!(state.is_repetition_draw_for_search());
        assert!(!state.is_draw_by_fivefold_repetition());
        state.pop_repetition_key();
        assert_eq!(state.repetition_count(), naive_count(&state));
        assert_eq!(state.repetition_count(), 1);
        state.set_current_turn(prev_turn);
        assert_eq!(state.hash(), before_hash);
        assert_eq!(state.rep_history, before_history);
        assert_eq!(state.repetition_count(), naive_count(&state));

        let mut branch = state.clone();
        assert!(Arc::ptr_eq(
            state.rep_prefix.as_ref().unwrap(),
            branch.rep_prefix.as_ref().unwrap()
        ));
        // Shared immutable prefixes must not combine two independent suffixes.
        state.push_repetition_key();
        state.push_repetition_key();
        branch.set_current_turn(Color::White);
        branch.push_repetition_key();
        assert_ne!(state.rep_history, branch.rep_history);
        assert_eq!(state.repetition_count(), naive_count(&state));
        assert_eq!(branch.repetition_count(), naive_count(&branch));
        assert_eq!(state.repetition_count(), 3);
        assert_eq!(branch.repetition_count(), 2);
        branch.pop_repetition_key();
        assert_eq!(branch.repetition_count(), naive_count(&branch));
        assert_eq!(branch.repetition_count(), 1);
        assert_eq!(state.repetition_count(), 3);
        assert!(state.rep_prefix.is_some() && branch.rep_prefix.is_some());
    }

    #[test]
    fn repetition_prefix_threshold_and_draw_counts_survive_suffix_push_pop() {
        let mut state = GameState::new();
        let current = state.repetition_key();
        state.rep_history = vec![current.wrapping_add(1); 127];
        state.rep_history[126] = current;
        state.prepare_search_repetition();
        assert!(state.rep_prefix.is_none());
        assert_eq!(state.repetition_count(), 1);
        assert!(!state.is_repetition_draw_for_search());

        state.push_repetition_key();
        state.prepare_search_repetition();
        assert_eq!(state.rep_prefix.as_ref().unwrap().len, 128);
        assert_eq!(state.repetition_count(), 2);
        assert!(state.is_repetition_draw_for_search());
        assert!(!state.is_draw_by_fivefold_repetition());
        for expected in 3..=5 {
            state.push_repetition_key();
            assert_eq!(state.repetition_count(), expected);
        }
        assert!(state.is_draw_by_fivefold_repetition());
        for expected in (2..=4).rev() {
            state.pop_repetition_key();
            assert_eq!(state.repetition_count(), expected);
            assert!(!state.is_draw_by_fivefold_repetition());
            assert!(state.rep_prefix.is_some());
        }
        state.pop_repetition_key();
        assert!(state.rep_prefix.is_none());
        assert_eq!(state.rep_history.len(), 127);
        assert_eq!(state.repetition_count(), 1);
        assert!(!state.is_repetition_draw_for_search());
        state.push_repetition_key();
        state.prepare_search_repetition();
        assert_eq!(state.rep_prefix.as_ref().unwrap().len, 128);
        assert_eq!(state.repetition_count(), 2);
    }
}

#[cfg(test)]
#[path = "multileg_occupancy_tests.rs"]
mod multileg_occupancy_tests;

#[cfg(test)]
#[path = "move_generation_audit_tests.rs"]
mod move_generation_audit_tests;

#[cfg(test)]
#[path = "range_two_mover_rules_tests.rs"]
mod range_two_mover_rules_tests;

#[cfg(test)]
mod move_path_storage_tests {
    use super::*;
    #[test]
    fn inline_and_overflow_routes_preserve_the_existing_json_shape() {
        for len in [0, 1, 5, 6, 40] {
            let positions: Vec<_> = (0..len).map(|i| Position::from_index(i).unwrap()).collect();
            let path = MovePath::from(positions.clone());
            assert_eq!(&path[..], positions.as_slice());
            let json = serde_json::to_string(&path).unwrap();
            assert_eq!(json, serde_json::to_string(&positions).unwrap());
            assert_eq!(serde_json::from_str::<MovePath>(&json).unwrap(), path);
            assert_eq!(path.clone(), path);
            if let Some(&first) = positions.first() {
                let mut pushed = MovePath::from([first]);
                for &position in &positions[1..] {
                    pushed.push(position);
                }
                assert_eq!(pushed, path);
            }
            assert_eq!(
                matches!(path.storage, MovePathStorage::Inline { .. }),
                len <= 5
            );
        }
        let from = Position::new(18, 18).unwrap();
        let mut path = MovePath::from([from]);
        for i in 0..12 {
            path.push(Position::from_index(i).unwrap());
        }
        assert!(matches!(path.storage, MovePathStorage::Overflow(_)));
        assert_eq!(path.len(), 13);
    }
}
