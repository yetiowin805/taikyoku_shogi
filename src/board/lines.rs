//! Occupancy words for every rank, file and diagonal, and the movers they answer for.
//!
//! Every line on a 36×36 board fits in one `u64`, so the first occupied square
//! in a direction is a single bit scan. Pieces that only step or slide until
//! they are blocked ("line movers", over 90% of an army) can attack a square
//! only as the first occupied square on one of its eight rays. An attack query
//! therefore looks at up to eight line movers plus the few pieces that jump,
//! capture along a path or move twice.
use super::{Color, Piece, Position};
use crate::attack_utils;
use crate::movement::direction::{Direction, DirectionSet};
use crate::movement::{BlockingMode, MovementCapability, MovementConfig};
use crate::piece::PieceType;
use std::sync::OnceLock;

const SIDE: usize = 36;
/// Square index change for one step, in [`Direction::ALL`] order.
pub(super) const STEP: [i32; 8] = [36, 37, 1, -35, -36, -37, -1, 35];

#[derive(Clone)]
pub(super) struct Lines {
    /// Indexed by rank, bit = file.
    ranks: [u64; SIDE],
    /// Indexed by file, bit = rank.
    files: [u64; SIDE],
    /// Indexed by `file - rank + 35`, bit = file.
    rising: [u64; 2 * SIDE - 1],
    /// Indexed by `file + rank`, bit = file.
    falling: [u64; 2 * SIDE - 1],
}

impl Lines {
    pub(super) const fn new() -> Self {
        Self {
            ranks: [0; SIDE],
            files: [0; SIDE],
            rising: [0; 2 * SIDE - 1],
            falling: [0; 2 * SIDE - 1],
        }
    }

    pub(super) fn set(&mut self, pos: Position, occupied: bool) {
        let (file, rank) = (usize::from(pos.file()), usize::from(pos.rank()));
        for (word, bit) in [
            (&mut self.ranks[rank], file),
            (&mut self.files[file], rank),
            (&mut self.rising[file + SIDE - 1 - rank], file),
            (&mut self.falling[file + rank], file),
        ] {
            *word = (*word & !(1 << bit)) | (u64::from(occupied) << bit);
        }
    }

    /// Distance to the first occupied square in each direction, in
    /// [`Direction::ALL`] order. Zero when the ray is empty up to the edge.
    #[inline]
    pub(super) fn blockers(&self, pos: Position) -> [u8; 8] {
        let (file, rank) = (usize::from(pos.file()), usize::from(pos.rank()));
        let scan = |word, bit| {
            (
                Ray::above(word, bit).next().unwrap_or(0),
                Ray::below(word, bit).next().unwrap_or(0),
            )
        };
        let (e, w) = scan(self.ranks[rank], file);
        let (n, s) = scan(self.files[file], rank);
        let (ne, sw) = scan(self.rising[file + SIDE - 1 - rank], file);
        let (se, nw) = scan(self.falling[file + rank], file);
        [n, ne, e, se, s, sw, w, nw]
    }

    /// Distances from `pos` to the occupied squares in one direction, nearest first.
    #[inline]
    pub(super) fn ray(&self, pos: Position, direction: Direction) -> Ray {
        let (file, rank) = (usize::from(pos.file()), usize::from(pos.rank()));
        let rising = || self.rising[file + SIDE - 1 - rank];
        let falling = || self.falling[file + rank];
        match direction {
            Direction::N => Ray::above(self.files[file], rank),
            Direction::S => Ray::below(self.files[file], rank),
            Direction::E => Ray::above(self.ranks[rank], file),
            Direction::W => Ray::below(self.ranks[rank], file),
            Direction::NE => Ray::above(rising(), file),
            Direction::SW => Ray::below(rising(), file),
            Direction::SE => Ray::above(falling(), file),
            Direction::NW => Ray::below(falling(), file),
        }
    }
}

/// Occupied squares of a line on one side of an origin bit.
pub(super) struct Ray {
    word: u64,
    origin: u32,
    up: bool,
}

impl Ray {
    #[inline]
    fn above(line: u64, origin: usize) -> Self {
        Self {
            word: line >> origin >> 1 << origin << 1,
            origin: origin as u32,
            up: true,
        }
    }

    #[inline]
    fn below(line: u64, origin: usize) -> Self {
        Self {
            word: line & ((1 << origin) - 1),
            origin: origin as u32,
            up: false,
        }
    }
}

impl Iterator for Ray {
    type Item = u8;

    #[inline]
    fn next(&mut self) -> Option<u8> {
        if self.word == 0 {
            return None;
        }
        let bit = if self.up {
            self.word.trailing_zeros()
        } else {
            63 - self.word.leading_zeros()
        };
        self.word ^= 1 << bit;
        Some(bit.abs_diff(self.origin) as u8)
    }
}

/// Longest unobstructed reach of a line mover along each board direction.
/// `None` for every other piece.
type Reach = Option<[u8; 8]>;

fn reach_of(piece: &Piece) -> Reach {
    let mut reach = [0u8; 8];
    for capability in &MovementConfig::for_piece(piece).capabilities {
        let (directions, distance) = match capability {
            MovementCapability::Simple {
                directions,
                max_distance,
            } => (*directions, *max_distance),
            MovementCapability::Range {
                directions,
                blocking: BlockingMode::NoJump,
                ..
            } => (*directions, u8::MAX),
            _ => return None,
        };
        let directions = attack_utils::adjust_directions_for_color(directions, piece.color);
        for (index, longest) in reach.iter_mut().enumerate() {
            if directions & Direction::ALL[index].to_bit() != 0 {
                *longest = (*longest).max(distance);
            }
        }
    }
    Some(reach)
}

fn reach_index(kind: PieceType, promoted: bool, color: Color) -> usize {
    kind as usize * 4 + usize::from(promoted) * 2 + color as usize
}

fn reach_table() -> &'static [Reach] {
    static TABLE: OnceLock<Vec<Reach>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let square = Position::new(0, 0).expect("corner is on the board");
        let mut table = Vec::new();
        for &kind in crate::eval::ALL_PIECE_TYPES {
            for promoted in [false, true] {
                for color in [Color::Black, Color::White] {
                    let mut piece = Piece::new(kind, color, square);
                    piece.is_promoted = promoted;
                    let index = reach_index(kind, promoted, color);
                    if table.len() <= index {
                        table.resize(index + 1, None);
                    }
                    table[index] = reach_of(&piece);
                }
            }
        }
        table
    })
}

/// Reach of a line mover, or `None` if the piece needs an individual probe.
fn line_reach(piece: &Piece) -> Reach {
    // The Whale is the one type whose moves also depend on its original piece.
    if piece.piece_type == PieceType::Whale && piece.base_piece_type.is_some() {
        return None;
    }
    let index = reach_index(piece.piece_type, piece.is_promoted, piece.color);
    reach_table().get(index).copied().flatten()
}

/// True if attacks by this piece are not covered by [`super::Board::line_attackers`].
pub(super) fn needs_probe(piece: &Piece) -> bool {
    line_reach(piece).is_none() || attack_utils::needs_global_scan(piece)
}

impl super::Board {
    /// Distance to the first occupied square, or `None` if the ray is empty.
    #[inline]
    pub(crate) fn blocker_distance(&self, from: Position, direction: Direction) -> Option<u8> {
        self.lines.ray(from, direction).next()
    }

    /// Squares between `from` and the edge of the board.
    pub(super) fn room(from: Position, direction: Direction) -> u8 {
        let (df, dr) = direction.to_offset();
        let along = |delta: i8, at: u8| match delta {
            0 => u8::MAX,
            1 => 35 - at,
            _ => at,
        };
        along(df, from.file()).min(along(dr, from.rank()))
    }

    /// Whether an unlimited slide for `color` can land `distance` or more
    /// squares from `from`.
    #[inline]
    fn slides(&self, from: Position, color: Color, direction: Direction, distance: u8) -> bool {
        if Self::room(from, direction) < distance {
            return false;
        }
        match self.blocker_distance(from, direction) {
            Some(blocker) if blocker == distance => {
                let origin = from.to_index() as i32;
                let square = origin + STEP[direction as usize] * i32::from(blocker);
                self.squares[square as usize].is_some_and(|other| other.color != color)
            }
            Some(blocker) => blocker > distance,
            None => true,
        }
    }

    /// Whether a line mover can land `distance` or more squares away in any of
    /// `directions`. `None` if the piece is not a line mover.
    #[inline]
    pub(crate) fn line_mover_lands(
        &self,
        piece: &Piece,
        directions: &[Direction],
        distance: u8,
    ) -> Option<bool> {
        let reach = line_reach(piece)?;
        Some(directions.iter().any(|&direction| {
            reach[direction as usize] >= distance
                && self.slides(piece.position, piece.color, direction, distance)
        }))
    }

    /// Whether a slide in one of `first`, optionally followed by a slide at a
    /// right angle in one of `second`, can land `ranks` or more ranks ahead.
    pub(crate) fn turning_slide_advances(
        &self,
        piece: &Piece,
        first: DirectionSet,
        second: DirectionSet,
        ranks: u8,
    ) -> bool {
        let ahead = if piece.color == Color::Black { 1 } else { -1 };
        let along = |set: DirectionSet| {
            Direction::ALL
                .into_iter()
                .filter(move |direction| set & direction.to_bit() != 0)
        };
        along(first).any(|leg| {
            let (df, dr) = leg.to_offset();
            if dr == ahead && self.slides(piece.position, piece.color, leg, ranks) {
                return true;
            }
            let open = match self.blocker_distance(piece.position, leg) {
                Some(blocker) => blocker - 1,
                None => Self::room(piece.position, leg),
            };
            (1..=open as i8).any(|step| {
                let Some(corner) = piece.position.offset(df * step, dr * step) else {
                    return false;
                };
                let remaining = ranks as i8 - dr * ahead * step;
                along(second).any(|turn| {
                    let (tf, tr) = turn.to_offset();
                    df * tf + dr * tr == 0
                        && tr == ahead
                        && self.slides(corner, piece.color, turn, remaining.max(1) as u8)
                })
            })
        })
    }

    /// Pieces strictly between two aligned squares, nearest to `from` first.
    /// Empty if the squares are equal or not aligned.
    #[inline]
    pub(crate) fn pieces_between(
        &self,
        from: Position,
        to: Position,
    ) -> impl Iterator<Item = Piece> + '_ {
        let distance = from
            .file()
            .abs_diff(to.file())
            .max(from.rank().abs_diff(to.rank()));
        attack_utils::get_direction_toward(from, to)
            .into_iter()
            .flat_map(move |direction| {
                let step = STEP[direction as usize];
                self.lines
                    .ray(from, direction)
                    .take_while(move |&n| n < distance)
                    .filter_map(move |n| {
                        self.squares[(from.to_index() as i32 + step * i32::from(n)) as usize]
                    })
            })
    }

    /// Every piece in one direction from `from`, nearest first, with its distance.
    #[inline]
    pub(crate) fn ray_pieces(
        &self,
        from: Position,
        direction: Direction,
    ) -> impl Iterator<Item = (u8, Piece)> + '_ {
        let (origin, step) = (from.to_index() as i32, STEP[direction as usize]);
        self.lines
            .ray(from, direction)
            .filter_map(move |n| Some((n, self.squares[(origin + step * i32::from(n)) as usize]?)))
    }

    /// Line movers of `color` that can step or slide onto `target`. The caller
    /// checks that `target` does not hold a piece of the same color.
    #[inline]
    pub(crate) fn line_attackers(
        &self,
        target: Position,
        color: Color,
    ) -> impl Iterator<Item = Piece> + '_ {
        let blockers = self.lines.blockers(target);
        let origin = target.to_index() as i32;
        (0..8usize).filter_map(move |direction| {
            let distance = blockers[direction];
            if distance == 0 {
                return None;
            }
            let square = (origin + STEP[direction] * i32::from(distance)) as usize;
            if self.occupied_by_color(color)[square / 64] >> (square % 64) & 1 == 0
                || self.probed_attackers_by_color(color)[square / 64] >> (square % 64) & 1 != 0
            {
                return None;
            }
            let piece = self.squares[square]?;
            // The attacker moves back along the ray that found it.
            (line_reach(&piece)?[direction ^ 4] >= distance).then_some(piece)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{is_position_attacked_by_pieces, Board};
    use super::*;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    #[test]
    fn blockers_match_a_square_by_square_walk() {
        let mut rng = StdRng::seed_from_u64(24122026);
        for density in [0.0, 0.02, 0.3, 1.0] {
            let mut lines = Lines::new();
            let mut occupied = [false; 1296];
            for _ in 0..2 {
                for (index, square) in occupied.iter_mut().enumerate() {
                    *square = rng.gen_bool(density);
                    lines.set(Position::from_index(index).unwrap(), *square);
                }
            }
            for index in 0..1296 {
                let pos = Position::from_index(index).unwrap();
                let expected = Direction::ALL.map(|direction| {
                    let (df, dr) = direction.to_offset();
                    (1..36)
                        .map_while(|n| pos.offset(df * n, dr * n).map(|p| (n, p)))
                        .find(|(_, p)| occupied[p.to_index()])
                        .map_or(0, |(n, _)| n as u8)
                });
                assert_eq!(lines.blockers(pos), expected, "{pos:?}");
                for direction in Direction::ALL {
                    let (df, dr) = direction.to_offset();
                    let walked: Vec<u8> = (1..36)
                        .map_while(|n| pos.offset(df * n, dr * n).map(|p| (n as u8, p)))
                        .filter(|(_, p)| occupied[p.to_index()])
                        .map(|(n, _)| n)
                        .collect();
                    assert_eq!(lines.ray(pos, direction).collect::<Vec<_>>(), walked);
                }
            }
        }
    }

    #[test]
    fn line_mover_landings_match_generated_targets() {
        let mut rng = StdRng::seed_from_u64(1296);
        for &kind in crate::eval::ALL_PIECE_TYPES {
            for density in [0.02, 0.3] {
                let mut board = Board::new();
                for index in 0..1296 {
                    if rng.gen_bool(density) {
                        let color = if rng.gen() {
                            Color::Black
                        } else {
                            Color::White
                        };
                        let square = Position::from_index(index).unwrap();
                        board.place_piece(Piece::new(PieceType::Pawn, color, square));
                    }
                }
                for _ in 0..20 {
                    let color = if rng.gen() {
                        Color::Black
                    } else {
                        Color::White
                    };
                    let square = Position::from_index(rng.gen_range(0..1296)).unwrap();
                    let mut piece = Piece::new(kind, color, square);
                    piece.is_promoted = rng.gen();
                    if line_reach(&piece).is_none() {
                        continue;
                    }
                    let mut expected = [0u8; 8];
                    for target in piece.get_potential_targets(&board) {
                        let direction = attack_utils::get_direction_toward(square, target).unwrap();
                        let distance = square
                            .file()
                            .abs_diff(target.file())
                            .max(square.rank().abs_diff(target.rank()));
                        let longest = &mut expected[direction as usize];
                        *longest = (*longest).max(distance);
                    }
                    for (direction, longest) in Direction::ALL.into_iter().zip(expected) {
                        for distance in 1..36 {
                            assert_eq!(
                                board.line_mover_lands(&piece, &[direction], distance),
                                Some(longest >= distance),
                                "{piece:?} {direction:?} {distance}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Every piece form at every offset, alone and behind a blocker of each color.
    #[test]
    fn attacks_match_the_piece_scan_for_all_piece_forms() {
        let target = Position::new(17, 18).unwrap();
        let mut board = Board::new();
        for &kind in crate::eval::ALL_PIECE_TYPES {
            for (promoted, base) in [
                (false, None),
                (true, None),
                (true, Some(PieceType::Pawn)),
                (true, Some(PieceType::ReverseChariot)),
            ] {
                for color in [Color::Black, Color::White] {
                    for square in 0..1296 {
                        let from = Position::from_index(square).unwrap();
                        let (df, dr) = (
                            i16::from(from.file()) - i16::from(target.file()),
                            i16::from(from.rank()) - i16::from(target.rank()),
                        );
                        if from == target || (df != 0 && dr != 0 && df.abs() != dr.abs()) {
                            continue;
                        }
                        let mut piece = Piece::new(kind, color, from);
                        piece.is_promoted = promoted;
                        piece.base_piece_type = base;
                        let near = Position::new(
                            (i16::from(target.file()) + df.signum()) as u8,
                            (i16::from(target.rank()) + dr.signum()) as u8,
                        )
                        .unwrap();
                        for blocker in [None, Some(Color::Black), Some(Color::White)] {
                            board.place_piece(piece);
                            if let Some(blocker) = blocker.filter(|_| near != from) {
                                board.place_piece(Piece::new(PieceType::Pawn, blocker, near));
                            }
                            for check in [false, true] {
                                assert_eq!(
                                    board.is_position_attacked_by_color_filtered(
                                        target, color, check
                                    ),
                                    is_position_attacked_by_pieces(
                                        &board,
                                        target,
                                        board.pieces_by_color(color),
                                        check
                                    ),
                                    "{piece:?} blocker {blocker:?} check {check}"
                                );
                            }
                            board.remove_piece(from);
                            board.remove_piece(near);
                        }
                    }
                }
            }
        }
    }
}
