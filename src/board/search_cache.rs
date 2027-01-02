//! Reuse root geometry while searching nearby positions. A deterministic probe
//! must follow the same branches if every square it read still holds the same
//! piece (or is still empty). This includes blockers and indirect two-leg paths.
//! Attacks additionally depend on the set of candidate origins, handled below.
use super::{is_position_attacked_by_piece_iter, Board, Color, Piece, Position};
use crate::move_simulation::BoardLike;
use crate::movement::{MovementConfig, MovementGenerator};
use std::borrow::Cow;
use std::cell::Cell;
use std::sync::{Arc, OnceLock};

const SQUARES: usize = 36 * 36;
type Mask = [u64; 21];
/// A set of board squares.
#[derive(Clone)]
pub(crate) struct SquareSet(Mask);

impl SquareSet {
    pub(crate) fn contains(&self, pos: Position) -> bool {
        let index = pos.to_index();
        self.0[index / 64] >> (index % 64) & 1 != 0
    }

    fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(word, &bits)| {
            let rest = |bits: u64| (bits != 0).then_some(bits);
            std::iter::successors(rest(bits), move |bits| rest(bits & (bits - 1)))
                .map(move |bits| word * 64 + bits.trailing_zeros() as usize)
        })
    }
}

type Entry<T> = OnceLock<Box<Recorded<T>>>;

/// Copies of a working board share what was learned about the root. Each keeps
/// its own record of the squares that differ from it.
#[derive(Clone)]
pub(super) struct SearchCache {
    root: Arc<Root>,
    changed: Mask,
}

struct Root {
    board: Board,
    targets: Vec<Entry<Vec<Position>>>,
    attacks: Vec<Entry<bool>>,
    captures: OnceLock<RootCaptures>,
    reach: OnceLock<RootReach>,
}

/// For each square, the root pieces that can land on it or sweep over it, and
/// those whose moves depend on it. Both are sets of origins.
struct RootReach {
    arrivals: Vec<Mask>,
    readers: Vec<Mask>,
    /// Multi-leg movers, which are not followed here.
    unlisted: Mask,
}

/// Capturing landings of every root piece that moves in a single leg, and for
/// each square the origins of the pieces whose answer depends on it.
struct RootCaptures {
    landings: Vec<Box<[Position]>>,
    /// Multi-leg movers, which have no list here.
    unlisted: Mask,
    readers: Vec<Mask>,
}

/// Root capture lists that still hold on the current board.
pub(crate) struct KnownCaptures<'a> {
    landings: &'a [Box<[Position]>],
    stale: Mask,
}

impl KnownCaptures<'_> {
    /// The capturing landings of a piece of the current board, or `None` if
    /// they must be generated.
    pub(crate) fn of(&self, piece: &Piece) -> Option<&[Position]> {
        let index = piece.position.to_index();
        (self.stale[index / 64] & (1u64 << (index % 64)) == 0).then(|| &*self.landings[index])
    }
}

impl Board {
    /// Install only on the working copy. Board::clone drops any previous cache.
    pub(crate) fn prepare_search_cache(&mut self) {
        self.search_cache = Some(Box::new(SearchCache {
            root: Arc::new(Root {
                board: self.clone(),
                targets: (0..SQUARES).map(|_| OnceLock::new()).collect(),
                attacks: (0..4 * SQUARES).map(|_| OnceLock::new()).collect(),
                captures: OnceLock::new(),
                reach: OnceLock::new(),
            }),
            changed: [0; 21],
        }));
    }

    /// A copy that keeps using the cache of the board it was made from.
    pub(crate) fn clone_with_cache(&self) -> Board {
        Board {
            search_cache: self.search_cache.clone(),
            ..self.clone()
        }
    }

    pub(crate) fn known_captures(&self) -> Option<KnownCaptures<'_>> {
        self.search_cache.as_ref().map(|cache| cache.captures())
    }

    /// The squares that `piece` looks at when it attacks `target`. While they
    /// all stay as they are, so does the attack.
    pub(crate) fn squares_behind_check(&self, piece: &Piece, target: Position) -> SquareSet {
        let view = RecordingBoard::new(self, [0; 21]);
        let attacks =
            is_position_attacked_by_piece_iter(&view, target, std::iter::once(piece), true);
        debug_assert!(attacks);
        let found = view.record(());
        SquareSet(if found.reusable {
            found.reads
        } else {
            [u64::MAX; 21]
        })
    }

    /// Origins of all pieces that may be able to land on one of these squares
    /// or take what stands there. Some of them cannot.
    pub(crate) fn pieces_reaching(
        &self,
        squares: &SquareSet,
        others: &[Position],
    ) -> Option<SquareSet> {
        let cache = self.search_cache.as_ref()?;
        let known = cache
            .root
            .reach
            .get_or_init(|| RootReach::new(&cache.root.board));
        let mut able = cache.readers_changed(&known.readers, known.unlisted);
        let others = others.iter().map(Position::to_index);
        for square in squares.indices().chain(others) {
            for (a, b) in able.iter_mut().zip(&known.arrivals[square]) {
                *a |= b;
            }
        }
        Some(SquareSet(able))
    }

    /// Recompute the bit on every square write, including replacements,
    /// promotions and unmake. No assumptions about the sequence of edits.
    pub(super) fn update_change(&mut self, square: usize) {
        if let Some(cache) = self.search_cache.as_mut() {
            let bit = 1u64 << (square % 64);
            let word = &mut cache.changed[square / 64];
            if self.squares[square] == cache.root.board.squares[square] {
                *word &= !bit;
            } else {
                *word |= bit;
            }
        }
    }

    pub(crate) fn standard_targets(&self, piece: &Piece) -> Cow<'_, [Position]> {
        if let Some(targets) = self
            .search_cache
            .as_ref()
            .and_then(|cache| cache.targets(piece))
        {
            return Cow::Borrowed(targets);
        }
        Cow::Owned(piece.get_potential_targets(self))
    }
}

impl SearchCache {
    fn captures(&self) -> KnownCaptures<'_> {
        let known = self
            .root
            .captures
            .get_or_init(|| RootCaptures::new(&self.root.board));
        KnownCaptures {
            landings: &known.landings,
            stale: self.readers_changed(&known.readers, known.unlisted),
        }
    }

    /// `stale` and every origin that depends on a square that has changed.
    fn readers_changed(&self, readers: &[Mask], mut stale: Mask) -> Mask {
        for (word, &changed) in self.changed.iter().enumerate() {
            let mut rest = changed;
            while rest != 0 {
                let square = word * 64 + rest.trailing_zeros() as usize;
                rest &= rest - 1;
                for (a, b) in stale.iter_mut().zip(&readers[square]) {
                    *a |= b;
                }
            }
        }
        stale
    }

    fn targets(&self, piece: &Piece) -> Option<&[Position]> {
        let index = piece.position.to_index();
        if self.root.board.squares[index] != Some(*piece) {
            return None;
        }
        let entry = self.root.targets[index].get_or_init(|| {
            let config = MovementConfig::for_piece(piece);
            let view = RecordingBoard::new(&self.root.board, [0; 21]);
            let targets = MovementGenerator::generate_targets(piece, &view, &config.capabilities);
            view.record(targets)
        });
        let overlap = self
            .changed
            .iter()
            .zip(&entry.reads)
            .fold(0, |bits, (a, b)| bits | (a & b));
        (entry.reusable && overlap == 0).then_some(&entry.value)
    }

    pub(super) fn attack(
        &self,
        board: &Board,
        pos: Position,
        color: Color,
        check: bool,
    ) -> Option<bool> {
        let index = (color as usize * 2 + usize::from(check)) * SQUARES + pos.to_index();
        let entry = self.root.attacks[index].get_or_init(|| {
            // The initial iterator reads from the root's bitboards directly.
            // Cover all possible origins, including empty ones and removed
            // global movers, even if the scan stopped at the first attacker.
            let mut origins = crate::attack_utils::candidate_square_masks()[pos.to_index()];
            for (word, global) in origins
                .iter_mut()
                .zip(self.root.board.global_attackers_by_color(color))
            {
                *word |= global;
            }
            let view = RecordingBoard::new(&self.root.board, origins);
            let answer = is_position_attacked_by_piece_iter(
                &view,
                pos,
                self.root.board.candidates(pos, color),
                check,
            );
            view.record(answer)
        });
        // A new global mover can attack from outside the original region.
        let global = board.global_attackers_by_color(color);
        let overlap = self
            .changed
            .iter()
            .zip(&entry.reads)
            .zip(global)
            .fold(0, |bits, ((changed, read), new)| {
                bits | (changed & (read | new))
            });
        (entry.reusable && overlap == 0).then_some(entry.value)
    }
}

/// Whatever stands on a changed square is not the piece that was there.
fn own_squares() -> Vec<Mask> {
    (0..SQUARES)
        .map(|square| {
            let mut own = [0; 21];
            own[square / 64] = 1 << (square % 64);
            own
        })
        .collect()
}

/// Add an origin to the readers of every square that its answer depends on.
fn add_reader(readers: &mut [Mask], reads: &Mask, origin: usize) {
    for (i, &reads) in reads.iter().enumerate() {
        let mut rest = reads;
        while rest != 0 {
            readers[i * 64 + rest.trailing_zeros() as usize][origin / 64] |= 1 << (origin % 64);
            rest &= rest - 1;
        }
    }
}

impl RootReach {
    fn new(root: &Board) -> Self {
        let mut reach = Self {
            arrivals: vec![[0; 21]; SQUARES],
            readers: own_squares(),
            unlisted: [0; 21],
        };
        for piece in root.squares.iter().flatten() {
            let origin = piece.position.to_index();
            let (word, bit) = (origin / 64, 1u64 << (origin % 64));
            let config = MovementConfig::for_piece(piece);
            let view = RecordingBoard::new(root, [0; 21]);
            let multi_leg = crate::game_state::has_multi_leg_moves(piece);
            let targets = if multi_leg {
                Vec::new()
            } else {
                MovementGenerator::generate_targets(piece, &view, &config.capabilities)
            };
            let found = view.record(targets);
            if multi_leg || !found.reusable {
                reach.unlisted[word] |= bit;
                continue;
            }
            add_reader(&mut reach.readers, &found.reads, origin);
            for &to in &found.value {
                reach.arrivals[to.to_index()][word] |= bit;
                if MovementConfig::uses_capturing_range(piece, piece.position, to) {
                    for over in crate::path_utils::path_positions(piece.position, to) {
                        reach.arrivals[over.to_index()][word] |= bit;
                    }
                }
            }
        }
        reach
    }
}

impl RootCaptures {
    fn new(root: &Board) -> Self {
        let mut landings = vec![Box::default(); SQUARES];
        let mut unlisted = [0; 21];
        let mut readers = own_squares();
        for piece in root.squares.iter().flatten() {
            let square = piece.position.to_index();
            let (word, bit) = (square / 64, 1u64 << (square % 64));
            if crate::game_state::has_multi_leg_moves(piece) {
                unlisted[word] |= bit;
                continue;
            }
            let config = MovementConfig::for_piece(piece);
            let view = RecordingBoard::new(root, [0; 21]);
            let targets = MovementGenerator::generate_targets_filtered(
                piece,
                &view,
                &config.capabilities,
                true,
            );
            let found = view.record(targets);
            if !found.reusable {
                unlisted[word] |= bit;
                continue;
            }
            add_reader(&mut readers, &found.reads, square);
            landings[square] = found.value.into();
        }
        Self {
            landings,
            unlisted,
            readers,
        }
    }
}

struct Recorded<T> {
    reads: Mask,
    reusable: bool,
    value: T,
}

/// Run the existing movement rules against the root without duplicating their
/// geometry. Bulk queries can depend on piece-list order, so disable reuse if
/// a movement rule ever uses one.
struct RecordingBoard<'a> {
    board: &'a Board,
    reads: [Cell<u64>; 21],
    reusable: Cell<bool>,
}

impl<'a> RecordingBoard<'a> {
    fn new(board: &'a Board, mask: Mask) -> Self {
        Self {
            board,
            reads: mask.map(Cell::new),
            reusable: Cell::new(true),
        }
    }

    fn record<T>(self, value: T) -> Box<Recorded<T>> {
        Box::new(Recorded {
            reads: self.reads.map(Cell::into_inner),
            reusable: self.reusable.get(),
            value,
        })
    }
}

impl BoardLike for RecordingBoard<'_> {
    fn get_piece(&self, pos: Position) -> Option<Piece> {
        let i = pos.to_index();
        let word = &self.reads[i / 64];
        word.set(word.get() | (1u64 << (i % 64)));
        self.board.get_piece(pos)
    }

    fn is_empty(&self, pos: Position) -> bool {
        self.get_piece(pos).is_none()
    }

    fn has_piece_of_color(&self, pos: Position, color: Color) -> bool {
        self.get_piece(pos)
            .is_some_and(|piece| piece.color == color)
    }

    fn get_pieces_by_color(&self, color: Color) -> Vec<Piece> {
        self.reusable.set(false);
        self.board.get_pieces_by_color(color)
    }

    fn is_position_attacked_by_color(&self, pos: Position, color: Color) -> bool {
        self.reusable.set(false);
        self.board.is_position_attacked_by_color(pos, color)
    }

    fn is_position_attacked_by_color_for_check(&self, pos: Position, color: Color) -> bool {
        self.reusable.set(false);
        self.board
            .is_position_attacked_by_color_for_check(pos, color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_state::{GameState, LegalMoveGen};
    use crate::piece::PieceType;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn pos(file: u8, rank: u8) -> Position {
        Position::new(file, rank).unwrap()
    }

    #[test]
    fn targets_follow_blockers_replacements_and_undo() {
        let mut board = Board::new();
        let rook = Piece::new(PieceType::Rook, Color::Black, pos(1, 1));
        let blocker = Piece::new(PieceType::Pawn, Color::Black, pos(1, 7));
        board.place_piece(rook);
        board.place_piece(blocker);
        board.prepare_search_cache();
        let original = board.standard_targets(&rook).into_owned();
        assert!(!original.contains(&blocker.position));
        board.place_piece(Piece::new(PieceType::Pawn, Color::White, pos(9, 27)));
        assert!(matches!(board.standard_targets(&rook), Cow::Borrowed(_)));
        board.place_piece(Piece {
            color: Color::White,
            ..blocker
        });
        assert!(board.standard_targets(&rook).contains(&blocker.position));
        board.move_piece(blocker.position, pos(2, 8));
        assert!(board.standard_targets(&rook).contains(&pos(1, 32)));
        board.place_piece(blocker);
        assert!(matches!(board.standard_targets(&rook), Cow::Borrowed(_)));
        assert_eq!(&*board.standard_targets(&rook), &original);
        let bishop = Piece::new(PieceType::Bishop, Color::Black, rook.position);
        board.place_piece(bishop);
        assert_eq!(
            &*board.standard_targets(&bishop),
            bishop.get_potential_targets(&board)
        );
    }

    #[test]
    fn attacks_follow_distant_turns_and_new_global_attackers() {
        let mut board = Board::new();
        let target = pos(30, 22);
        let hook = Piece::new(PieceType::HookMover, Color::Black, pos(2, 2));
        let blocker = Piece::new(PieceType::Pawn, Color::White, pos(2, 10));
        board.place_piece(Piece::new(PieceType::Pawn, Color::White, pos(8, 2)));
        board.prepare_search_cache();
        assert!(!board.is_position_attacked_by_color(target, Color::Black));
        board.place_piece(hook);
        assert!(board.is_position_attacked_by_color(target, Color::Black));
        board.prepare_search_cache();
        assert!(board.is_position_attacked_by_color(target, Color::Black));
        // The first-leg blocker is neither near nor aligned with the target.
        // Only tracking the squares read on the bent route can catch it.
        board.place_piece(blocker);
        assert!(!board.is_position_attacked_by_color(target, Color::Black));
        board.remove_piece(blocker.position);
        assert!(board.is_position_attacked_by_color(target, Color::Black));
        board.remove_piece(hook.position);
        assert!(!board.is_position_attacked_by_color(target, Color::Black));
    }

    #[test]
    fn cached_and_plain_boards_agree_across_search_paths() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let victims = crate::search::large_victim_kinds(&crate::eval::EvalWeights::seed());
        state.prepare_search(victims, None, None);
        let mut rng = StdRng::seed_from_u64(19122026);
        let mut path = Vec::new();
        for step in 0..48 {
            let plain = state.clone();
            let board = state.get_board();
            assert!(plain.get_board().search_cache.is_none());
            let cache = board.search_cache.as_ref().unwrap();
            for i in 0..SQUARES {
                assert_eq!(
                    cache.changed[i / 64] & (1 << (i % 64)) != 0,
                    board.squares[i] != cache.root.board.squares[i]
                );
            }
            for color in [Color::White, Color::Black] {
                for i in (0..SQUARES).step_by(47) {
                    let target = Position::from_index(i).unwrap();
                    for check in [false, true] {
                        assert_eq!(
                            board.is_position_attacked_by_color_filtered(target, color, check),
                            plain
                                .get_board()
                                .is_position_attacked_by_color_filtered(target, color, check),
                            "step {step} square {i} {color:?} check {check}"
                        );
                    }
                }
            }
            let moves = state.generate_legal_moves();
            assert_eq!(moves, plain.generate_legal_moves());
            assert_eq!(
                crate::search::generate_loud_promotions(&state),
                crate::search::generate_loud_promotions(&plain)
            );
            let mut ahead = state.clone_for_lookahead();
            let mut passed = plain.clone();
            for side in [
                state.get_current_turn().opposite(),
                state.get_current_turn(),
            ] {
                ahead.set_current_turn(side);
                passed.set_current_turn(side);
                for mode in [
                    LegalMoveGen::WithoutQuietMultiLeg,
                    LegalMoveGen::CapturesOnly,
                ] {
                    assert_eq!(
                        ahead.generate_legal_moves_mode(mode),
                        passed.generate_legal_moves_mode(mode),
                        "step {step} {side:?} {mode:?}"
                    );
                }
            }
            // A probe leaves no trace, not even in the order of the pieces.
            for mv in moves.iter().step_by(7) {
                let undo = state.make_move_for_search(mv.clone()).unwrap();
                state.unmake_move_for_search(undo);
            }
            for color in [Color::White, Color::Black] {
                assert_eq!(
                    state.get_board().pieces_by_color(color),
                    plain.get_board().pieces_by_color(color)
                );
            }
            if step % 12 < 6 {
                let choice = moves[rng.gen_range(0..moves.len())].clone();
                path.push(state.make_move_for_search(choice).unwrap());
            } else {
                state.unmake_move_for_search(path.pop().unwrap());
            }
        }
        assert_eq!(
            state.get_board().search_cache.as_ref().unwrap().changed,
            [0; 21]
        );
    }
}
