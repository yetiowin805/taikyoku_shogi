use crate::movement::direction::DirectionSet;
use crate::piece::PieceType;

const PIECE_TYPE_SET_WORDS: usize = PieceType::COUNT.div_ceil(64);

/// Capturing-ray blocker membership. Replaces `HashSet<PieceType>` on the
/// per-square path check. `Debug` stays set-shaped so nested two-step NNUE
/// feature names keep the empty-set text `{}`.
#[derive(Clone, Copy, PartialEq)]
pub struct PieceTypeSet {
    bits: [u64; PIECE_TYPE_SET_WORDS],
}

impl std::fmt::Debug for PieceTypeSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

impl Default for PieceTypeSet {
    fn default() -> Self {
        Self::new()
    }
}

impl PieceTypeSet {
    pub const fn new() -> Self {
        Self {
            bits: [0; PIECE_TYPE_SET_WORDS],
        }
    }

    pub const fn of(pieces: &[PieceType]) -> Self {
        let mut set = Self::new();
        let mut n = 0;
        while n < pieces.len() {
            let i = pieces[n] as usize;
            set.bits[i / 64] |= 1 << (i % 64);
            n += 1;
        }
        set
    }

    pub fn insert(&mut self, piece: PieceType) -> bool {
        let i = piece as usize;
        let word = i / 64;
        let mask = 1u64 << (i % 64);
        let fresh = self.bits[word] & mask == 0;
        self.bits[word] |= mask;
        fresh
    }

    pub fn contains(&self, piece: &PieceType) -> bool {
        let i = *piece as usize;
        self.bits[i / 64] & (1u64 << (i % 64)) != 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &'static PieceType> + '_ {
        crate::eval::ALL_PIECE_TYPES
            .iter()
            .filter(move |p| self.contains(p))
    }
}

/// Blocking mode for range movement
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockingMode {
    /// NoJump: Blocked by any piece in the path (standard range movement)
    NoJump,
    /// Jump: Can jump over pieces without capturing them (pieces remain on board)
    Jump,
    /// JumpUpTo(n): Like Jump, but passes over at most `n` pieces of either color.
    /// The next piece can be captured if it is an enemy, and always ends the slide.
    JumpUpTo(u8),
    /// Capturing: Jumps over and captures all pieces in path (both enemy and friendly),
    /// but cannot land on a friendly piece
    Capturing,
}

/// Movement capability - defines how a piece can move
#[derive(Debug, Clone)]
pub enum MovementCapability {
    /// Simple movement: Move 1 to max_distance squares in specified directions
    Simple {
        directions: DirectionSet,
        max_distance: u8,
    },
    /// Range movement: Unlimited range in specified directions with blocking mode
    /// For Capturing mode, cannot_jump_over specifies piece types that cannot be jumped over
    Range {
        directions: DirectionSet,
        blocking: BlockingMode,
        /// Set of piece types that cannot be jumped over (only used for Capturing mode)
        /// Empty set means all pieces can be jumped over
        cannot_jump_over: PieceTypeSet,
    },
    /// Jumping movement: Jump to relative positions (not direction-based)
    /// Offsets are (file_delta, rank_delta) relative to starting position
    Jumping { offsets: Vec<(i8, i8)> },
    /// Two-step movement: First move, then second move from intermediate position
    /// Both moves are full MovementCapability instances
    /// When both legs are Range (Hook Mover / Tengu / Capricorn / Peacock),
    /// the second leg must turn 90 degrees and the first leg must not capture.
    TwoStep {
        first: Box<MovementCapability>,
        second: Box<MovementCapability>,
    },
    /// Conditional diagonal jump (Wooden Dove): jump base_jump spaces over anything, or
    /// conditional_jumps distances when the squares from 3 up to the landing square are empty
    /// (the generator hardcodes that rule).
    ConditionalDiagonalJump {
        directions: DirectionSet,   // Diagonal directions only
        base_jump: u8,              // Base jump distance (e.g., 3)
        conditional_jumps: Vec<u8>, // Conditional jump distances (e.g., [4, 5])
    },
    /// Free Eagle: several legs along one line, forward or back. The
    /// `movement::free_eagle` module has the rule.
    FreeEagleMultiMove {
        max_distance_forward_diagonal: u8, // total length of the legs, 4
        max_distance_other: u8,            // the same for the other directions, 3
    },
}

impl MovementCapability {
    pub(crate) fn is_range_two_step(&self) -> bool {
        matches!(self, Self::TwoStep { first, second }
            if matches!(first.as_ref(), Self::Range { .. })
                && matches!(second.as_ref(), Self::Range { .. }))
    }

    /// The directions of both legs if this is a slide that may turn once at an empty square.
    pub(crate) fn turning_slide(&self) -> Option<[DirectionSet; 2]> {
        let Self::TwoStep { first, second } = self else {
            return None;
        };
        let slide = |leg: &Self| match leg {
            Self::Range {
                directions,
                blocking: BlockingMode::NoJump,
                ..
            } => Some(*directions),
            _ => None,
        };
        Some([slide(first)?, slide(second)?])
    }

    /// Route restriction in addition to each leg's reach/blocker validation.
    /// Short two-movers retain their capture-and-continue / return abilities.
    pub(crate) fn allows_two_step_continuation<B: crate::move_simulation::BoardLike>(
        &self,
        board: &B,
        from: crate::position::Position,
        via: crate::position::Position,
        to: crate::position::Position,
    ) -> bool {
        matches!(self, Self::TwoStep { .. })
            && (!self.is_range_two_step()
                || (board.is_empty(via) && crate::path_utils::is_perpendicular_turn(from, via, to)))
    }
}

#[cfg(test)]
mod piece_type_set_tests {
    use super::*;

    #[test]
    fn discriminants_match_the_piece_list() {
        assert_eq!(crate::eval::ALL_PIECE_TYPES.len(), PieceType::COUNT);
        let mut seen = vec![false; PIECE_TYPE_SET_WORDS * 64];
        for (n, &piece) in crate::eval::ALL_PIECE_TYPES.iter().enumerate() {
            let i = piece as usize;
            assert_eq!(i, n);
            assert!(!seen[i]);
            seen[i] = true;
        }
    }

    #[test]
    fn membership_and_debug_match_a_hash_set() {
        assert_eq!(format!("{:?}", PieceTypeSet::new()), "{}");
        for modulus in 1..=11 {
            let mut fast = PieceTypeSet::new();
            let mut old = std::collections::HashSet::new();
            for &piece in crate::eval::ALL_PIECE_TYPES {
                if (piece as usize).is_multiple_of(modulus) {
                    assert_eq!(fast.insert(piece), old.insert(piece));
                    assert_eq!(fast.insert(piece), old.insert(piece));
                }
            }
            for piece in crate::eval::ALL_PIECE_TYPES {
                assert_eq!(fast.contains(piece), old.contains(piece));
            }
            let names: Vec<_> = fast.iter().map(|p| format!("{p:?}")).collect();
            let mut expected: Vec<_> = old.iter().map(|p| format!("{p:?}")).collect();
            expected.sort();
            let mut from_bits = names.clone();
            from_bits.sort();
            assert_eq!(from_bits, expected);
            let rendered = format!("{fast:?}");
            assert!(rendered.starts_with('{') && rendered.ends_with('}'));
            assert!(!rendered.contains("bits"));
        }
    }
}
