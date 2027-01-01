//! Experiment `missed_weaknesses_20270101`: a running, weighted count of the empty squares each
//! piece can slide or step to. Delete this with `eval::open_lines` when the experiment is decided.
//!
//! Filling or emptying a square changes the count of the piece on it and of the nearest piece in
//! each of the eight directions, and no other.
use super::{lines::STEP, Board};
use crate::{
    attack_utils::adjust_directions_for_color,
    movement::{direction::Direction, MovementCapability, MovementConfig},
    piece::{Color, Piece, PieceType},
    position::Position,
};
use std::sync::{Arc, OnceLock};

/// Counts are kept in this fraction of a point.
const UNIT: f32 = 64.;

/// What one direction is worth to a piece. The reach is 0 where it earns nothing.
#[derive(Debug, Clone, Copy, Default)]
struct Slide {
    per_square: i32,
    reach: u8,
}

impl Slide {
    fn points(self, open: u8) -> i32 {
        self.per_square * i32::from(open.min(self.reach))
    }
}

/// Slides by kind, promotion and color.
#[derive(Debug)]
pub(crate) struct Table(Vec<[Slide; 8]>);

/// The running count of one search.
#[derive(Debug, Clone)]
pub(super) struct Count {
    table: Arc<Table>,
    /// Black, White.
    sums: [i32; 2],
    /// The sums before each open search move.
    saved: Vec<[i32; 2]>,
}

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
fn rooms() -> &'static [[u8; 8]] {
    static ROOMS: OnceLock<Vec<[u8; 8]>> = OnceLock::new();
    ROOMS.get_or_init(|| {
        (0..1296)
            .map(|square| {
                let at = Position::from_index(square).expect("on the board");
                Direction::ALL.map(|d| Board::room(at, d))
            })
            .collect()
    })
}

impl Table {
    /// `points` gives each kind its points for an open square forward, sideways and backward.
    pub(crate) fn new(points: impl Fn(PieceType) -> [f32; 3]) -> Self {
        let mut table = vec![[Slide::default(); 8]; PieceType::COUNT * 4];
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
                    let directions = adjust_directions_for_color(directions, color);
                    for d in Direction::ALL {
                        let per_square = points[(1 - d.to_offset().1 * ahead) as usize];
                        let entry = &mut row[d as usize];
                        entry.per_square = (per_square * UNIT).round() as i32;
                        if directions & d.to_bit() != 0 && entry.per_square != 0 {
                            entry.reach = entry.reach.max(reach);
                        }
                    }
                }
            }
        }
        Self(table)
    }
}

impl Board {
    /// Open squares from `at` in each direction, and whether a piece ends them.
    #[inline]
    fn open_squares(&self, at: Position) -> ([u8; 8], [u8; 8]) {
        let blockers = self.lines.blockers(at);
        let room = &rooms()[at.to_index()];
        let open = std::array::from_fn(|i| match blockers[i] {
            0 => room[i],
            n => n - 1,
        });
        (open, blockers)
    }

    /// Count `piece` in (`sign` 1) or out (-1) on its square, with the slides it blocks there.
    #[inline]
    pub(super) fn count_open_lines(&mut self, piece: &Piece, sign: i32) {
        let Some(count) = &self.open_lines else {
            return;
        };
        let table = &count.table.0;
        let (open, blockers) = self.open_squares(piece.position);
        let own = key(piece);
        let mut change = [0; 2];
        change[own & 1] = (0..8).map(|i| table[own][i].points(open[i])).sum::<i32>();
        for i in 0..8 {
            if blockers[i] == 0 {
                continue;
            }
            let square = piece.position.to_index() as i32 + STEP[i] * i32::from(blockers[i]);
            let Some(other) = self.squares[square as usize] else {
                continue;
            };
            let back = (i + 4) % 8;
            let slide = table[key(&other)][back];
            if slide.reach > open[i] {
                change[key(&other) & 1] -=
                    slide.points(open[i] + 1 + open[back]) - slide.points(open[i]);
            }
        }
        let count = self.open_lines.as_mut().expect("checked above");
        count.sums[0] += sign * change[0];
        count.sums[1] += sign * change[1];
    }

    /// Keep this count from now on, or none.
    pub(crate) fn track_open_lines(&mut self, table: Option<Arc<Table>>) {
        self.open_lines = None;
        let Some(table) = table else {
            return;
        };
        let mut sums = [0; 2];
        for piece in self.black_pieces.iter().chain(&self.white_pieces) {
            let (open, _) = self.open_squares(piece.position);
            let k = key(piece);
            sums[k & 1] += (0..8).map(|i| table.0[k][i].points(open[i])).sum::<i32>();
        }
        self.open_lines = Some(Count {
            table,
            sums,
            saved: Vec::new(),
        });
    }

    /// Black's points minus White's.
    pub(crate) fn open_line_points(&self, table: &Arc<Table>) -> f32 {
        match &self.open_lines {
            Some(count) if Arc::ptr_eq(&count.table, table) => {
                (count.sums[0] - count.sums[1]) as f32 / UNIT
            }
            _ => {
                let mut board = self.clone();
                board.track_open_lines(Some(table.clone()));
                board.open_line_points(table)
            }
        }
    }
}

impl Count {
    pub(super) fn save(&mut self) {
        self.saved.push(self.sums);
    }

    pub(super) fn restore(&mut self) {
        self.sums = self.saved.pop().expect("one for each open move");
    }
}
