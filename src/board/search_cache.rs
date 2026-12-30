//! Reuse root geometry while searching nearby positions. A deterministic probe
//! must follow the same branches if every square it read still holds the same
//! piece (or is still empty). This includes blockers and indirect two-leg paths.
//! Attacks additionally depend on the set of candidate origins, handled below.
use super::{is_position_attacked_by_piece_iter, Board, Color, Piece, Position};
use crate::move_simulation::BoardLike;
use crate::movement::{MovementConfig, MovementGenerator};
use std::borrow::Cow;
use std::cell::Cell;
use std::sync::OnceLock;

const SQUARES: usize = 36 * 36;
type Mask = [u64; 21];
type Entry<T> = OnceLock<Box<Recorded<T>>>;

pub(super) struct SearchCache {
    root: Board,
    changed: Mask,
    targets: Vec<Entry<Vec<Position>>>,
    attacks: Vec<Entry<bool>>,
}

impl Board {
    /// Install only on the working copy. Board::clone drops any previous cache.
    pub(crate) fn prepare_search_cache(&mut self) {
        self.search_cache = Some(Box::new(SearchCache {
            root: self.clone(),
            changed: [0; 21],
            targets: (0..SQUARES).map(|_| OnceLock::new()).collect(),
            attacks: (0..4 * SQUARES).map(|_| OnceLock::new()).collect(),
        }));
    }

    /// Recompute the bit on every square write, including replacements,
    /// promotions and unmake. No assumptions about the sequence of edits.
    pub(super) fn update_change(&mut self, square: usize) {
        if let Some(cache) = self.search_cache.as_mut() {
            let bit = 1u64 << (square % 64);
            let word = &mut cache.changed[square / 64];
            if self.squares[square] == cache.root.squares[square] {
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
    fn targets(&self, piece: &Piece) -> Option<&[Position]> {
        let index = piece.position.to_index();
        if self.root.squares[index] != Some(*piece) {
            return None;
        }
        let entry = self.targets[index].get_or_init(|| {
            let config = MovementConfig::for_piece(piece);
            let view = RecordingBoard::new(&self.root, [0; 21]);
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
        let entry = self.attacks[index].get_or_init(|| {
            // The initial iterator reads from the root's bitboards directly.
            // Cover all possible origins, including empty ones and removed
            // global movers, even if the scan stopped at the first attacker.
            let mut origins = crate::attack_utils::candidate_square_masks()[pos.to_index()];
            for (word, global) in origins
                .iter_mut()
                .zip(self.root.global_attackers_by_color(color))
            {
                *word |= global;
            }
            let view = RecordingBoard::new(&self.root, origins);
            let answer = is_position_attacked_by_piece_iter(
                &view,
                pos,
                self.root.candidates(pos, color),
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
        state.prepare_search(crate::search::large_victim_kinds(
            &crate::eval::EvalWeights::seed(),
        ));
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
                    board.squares[i] != cache.root.squares[i]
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
            assert_eq!(
                state.generate_legal_moves_mode(LegalMoveGen::WithoutQuietMultiLeg),
                plain.generate_legal_moves_mode(LegalMoveGen::WithoutQuietMultiLeg)
            );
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
