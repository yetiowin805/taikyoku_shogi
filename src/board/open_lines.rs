//! Experiment `missed_weaknesses_20270101`: a running, weighted count of the empty squares each
//! piece can slide or step to. Delete this with `eval::open_lines` when the experiment is decided.
//!
//! Filling or emptying a square changes the count of the piece on it and of the nearest piece in
//! each of the eight directions, and no other.
use super::{
    lines::{Lines, STEP},
    on_score::{squares, Journal, Kept, Running},
    Board, Edit,
};
use crate::{
    attack_utils::adjust_directions_for_color,
    movement::{direction::Direction, MovementCapability, MovementConfig},
    piece::{Color, Piece, PieceType},
    position::Position,
};
use std::sync::{Arc, OnceLock};

/// Counts are kept in this fraction of a point.
const UNIT: f32 = 64.;

/// What each direction is worth to a piece. Points are negative for White. The reach is 0 where a
/// direction earns nothing.
#[derive(Debug, Clone, Copy, Default)]
#[repr(align(32))]
struct Slides {
    points: [i16; 8],
    reach: [i16; 8],
}

/// Slides by kind, promotion and color. `EMPTY` and up earn nothing.
#[derive(Debug)]
pub(crate) struct Table(Vec<Slides>);

/// The running count of one search.
#[derive(Clone)]
pub(super) struct Count {
    table: Arc<Table>,
    /// Black minus White.
    sum: i32,
    /// The table entry of whatever was on each square at the last update, and the lines then.
    entries: Box<[u16; 1296]>,
    lines: Lines,
}

const EMPTY: usize = PieceType::COUNT * 4;
/// A power of two, so that lookups need no check.
const ENTRIES: usize = (EMPTY + 1).next_power_of_two();

fn key(p: &Piece) -> usize {
    (p.piece_type as usize * 2 + usize::from(p.is_promoted)) * 2
        + usize::from(p.color == Color::White)
}

/// Directions and reach of a plain step or slide, or of the first leg of a longer route.
/// Pieces in the way end the count even for movers that could pass them.
fn slide(capability: &MovementCapability) -> Option<(u8, u8)> {
    match capability {
        MovementCapability::Simple {
            directions,
            max_distance,
        } => Some((*directions, *max_distance)),
        MovementCapability::Range { directions, .. } => Some((*directions, 35)),
        MovementCapability::TwoStep { first, .. } => slide(first),
        _ => None,
    }
}

/// Squares from each square to the edge, by direction.
fn rooms() -> &'static [[i16; 8]] {
    static ROOMS: OnceLock<Vec<[i16; 8]>> = OnceLock::new();
    ROOMS.get_or_init(|| {
        (0..1296)
            .map(|square| {
                let at = Position::from_index(square).expect("on the board");
                Direction::ALL.map(|d| i16::from(Board::room(at, d)))
            })
            .collect()
    })
}

impl Table {
    /// `points` gives each kind its points for an open square forward, sideways and backward.
    pub(crate) fn new(limit: u8, points: impl Fn(PieceType) -> [f32; 3]) -> Self {
        let mut table = vec![Slides::default(); ENTRIES];
        for &kind in PieceType::ALL {
            let points = points(kind);
            for (is_promoted, color) in [
                (false, Color::Black),
                (false, Color::White),
                (true, Color::Black),
                (true, Color::White),
            ] {
                let mut piece = Piece::new(kind, color, Position::new(0, 0).expect("a corner"));
                piece.is_promoted = is_promoted;
                let row = &mut table[key(&piece)];
                let ahead = if color == Color::Black { 1 } else { -1 };
                let capabilities = &MovementConfig::for_piece(&piece).capabilities;
                for (directions, reach) in capabilities.iter().filter_map(slide) {
                    let reach = reach.min(limit);
                    let directions = adjust_directions_for_color(directions, color);
                    for d in Direction::ALL {
                        let points = points[(1 - d.to_offset().1 * ahead) as usize];
                        let d = d as usize;
                        row.points[d] = (points * UNIT).round() as i16 * i16::from(ahead);
                        if directions & (1 << d) != 0 && row.points[d] != 0 {
                            row.reach[d] = row.reach[d].max(i16::from(reach));
                        }
                    }
                }
            }
        }
        Self(table)
    }
}

/// Open squares in each direction, given the distance to the piece that ends them, or 0.
#[inline]
fn open_squares(at: usize, blockers: [u8; 8]) -> [i16; 8] {
    let room = &rooms()[at];
    std::array::from_fn(|i| match i16::from(blockers[i]) {
        0 => room[i],
        n => n - 1,
    })
}

impl Board {
    /// Keep this count from now on, or none.
    pub(crate) fn track_open_lines(&mut self, table: Option<Arc<Table>>) {
        let count = table.map(|table| self.count_open_lines(table));
        self.open_lines = Kept::new(count, self);
    }

    fn count_open_lines(&self, table: Arc<Table>) -> Count {
        let mut entries = Box::new([EMPTY as u16; 1296]);
        let pieces = self.black_pieces.iter().chain(&self.white_pieces);
        let sum = pieces
            .map(|piece| {
                let at = piece.position.to_index();
                let open = open_squares(at, self.lines.blockers(piece.position));
                entries[at] = key(piece) as u16;
                let own = &table.0[key(piece)];
                (0..8)
                    .map(|i| i32::from(own.points[i]) * i32::from(open[i].min(own.reach[i])))
                    .sum::<i32>()
            })
            .sum();
        Count {
            table,
            sum,
            entries,
            lines: self.lines.clone(),
        }
    }

    /// Black's points minus White's.
    pub(crate) fn open_line_points(&self, table: &Arc<Table>) -> f32 {
        let kept = self.open_lines.read(self, |count| {
            Arc::ptr_eq(&count.table, table).then_some(count.sum)
        });
        let sum = kept
            .flatten()
            .unwrap_or_else(|| self.count_open_lines(table.clone()).sum);
        sum as f32 / UNIT
    }
}

impl Running for Count {
    /// A table entry.
    type Square = u16;
    type Sum = i32;

    fn fresh(&self, board: &Board) -> Self {
        board.count_open_lines(self.table.clone())
    }

    fn update(&mut self, board: &Board, edits: &[Edit], journal: &mut Journal<u16>) {
        for at in squares(edits) {
            self.replace(board, at, journal);
        }
    }

    fn restore(&mut self, at: u16, entry: u16) {
        self.entries[usize::from(at)] = entry;
        let at = Position::from_index(usize::from(at)).expect("on the board");
        self.lines.set(at, entry != EMPTY as u16);
    }

    fn sum(&mut self) -> &mut i32 {
        &mut self.sum
    }
}

impl Count {
    /// Put what is on the board now on this square. Squares that are still to come keep their
    /// old pieces until their turn, so the order does not matter.
    fn replace(&mut self, board: &Board, at: Position, journal: &mut Journal<u16>) {
        let index = at.to_index();
        let (old, new) = (
            self.entries[index],
            board.squares[index].as_ref().map_or(EMPTY, key) as u16,
        );
        if old == new {
            return;
        }
        journal.push((index as u16, old));
        let blockers = self.lines.blockers(at);
        if old != EMPTY as u16 {
            self.sum -= self.worth(index, old, blockers);
        }
        if new != EMPTY as u16 {
            self.sum += self.worth(index, new, blockers);
        }
        self.entries[index] = new;
        if (old == EMPTY as u16) != (new == EMPTY as u16) {
            self.lines.set(at, new != EMPTY as u16);
        }
    }

    /// The points of a piece on this square, less those of the slides that it blocks there. This
    /// avoids branches that depend on the board.
    fn worth(&mut self, at: usize, own: u16, blockers: [u8; 8]) -> i32 {
        let open = open_squares(at, blockers);
        // Without a blocker, the loop reads the piece's own square, which must not count.
        self.entries[at] = EMPTY as u16;
        let table: &[Slides; ENTRIES] = self.table.0[..].try_into().expect("padded");
        let (mut points, mut reach) = ([0i16; 8], [0i16; 8]);
        for i in 0..8 {
            let square = at as i32 + STEP[i] * i32::from(blockers[i]);
            let slides = &table[usize::from(self.entries[square as usize]) % ENTRIES];
            points[i] = slides.points[(i + 4) % 8];
            reach[i] = slides.reach[(i + 4) % 8];
        }
        let slides = &table[usize::from(own) % ENTRIES];
        (0..8)
            .map(|i| {
                let longer = open[i] + 1 + open[(i + 4) % 8];
                let blocked = longer.min(reach[i]) - open[i].min(reach[i]);
                i32::from(slides.points[i]) * i32::from(open[i].min(slides.reach[i]))
                    - i32::from(points[i]) * i32::from(blocked)
            })
            .sum()
    }
}
