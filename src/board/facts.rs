//! Experiment `neural_evaluator_20270101`: for every piece, whether it can move and whether an
//! enemy that just steps or slides can take it, kept during a search with a learned score for each
//! combination.
//!
//! Filling or emptying a square changes one direction of the nearest piece in each of eight
//! directions. Only boxed-in pieces that can jump need a second look when something else changes.
use super::{
    lines::{line_reach, needs_probe, STEP},
    on_score::{squares, Journal, Kept, Running},
    Board, Edit,
};
use crate::{
    attack_utils::adjust_directions_for_color,
    movement::{
        direction::Direction, types::PieceTypeSet, BlockingMode, MovementCapability, MovementConfig,
    },
    piece::{Color, Piece, PieceType},
    position::Position,
};
use std::sync::Arc;

const EMPTY: usize = PieceType::COUNT * 4;
const KEYS: usize = (EMPTY + 1).next_power_of_two();
/// The state of an empty square.
const NONE: u8 = 4;

/// A piece as a table index. White pieces are odd.
pub(crate) fn key(p: &Piece) -> usize {
    (p.piece_type as usize * 2 + usize::from(p.is_promoted)) * 2
        + usize::from(p.color == Color::White)
}

/// The facts' view of how a piece moves. This is read for every changed line, so it is small.
#[derive(Debug, Clone, Copy, Default)]
struct Slides {
    /// Squares it can attack along each direction, or 0 if it does more than step and slide.
    reach: [u8; 8],
    /// Directions it can step in.
    steps: u8,
    /// `JUMPS` or `PASSES` if it may move even if no step is open.
    extra: u8,
}

/// Which slides over pieces stop at which pieces. Each list of such pieces has one bit.
#[derive(Debug, Clone, Copy, Default)]
struct Stops {
    /// The lists that this piece is in.
    listed: u8,
    /// The list that stops this piece's slides, and their directions.
    by: u8,
    directions: u8,
}

const JUMPS: u8 = 1;
const PASSES: u8 = 2;

/// Ways to move when no step is open.
#[derive(Debug, Clone, Default)]
struct Extra {
    jumps: Vec<(i8, i8)>,
    /// Slides over pieces: directions, the pieces that stop it, and how many it may pass.
    passes: Vec<(u8, PieceTypeSet, usize)>,
}

#[derive(Debug)]
pub(crate) struct Table {
    slides: Vec<Slides>,
    extras: Vec<Extra>,
    stops: Vec<Stops>,
    /// Early and late points, Black minus White. The state is 1 if it can move, plus 2 if attacked.
    points: Vec<[i32; 2]>,
}

fn first_leg(capability: &MovementCapability) -> Option<u8> {
    match capability {
        MovementCapability::Simple { directions, .. }
        | MovementCapability::Range { directions, .. } => Some(*directions),
        MovementCapability::TwoStep { first, .. } => first_leg(first),
        _ => None,
    }
}

impl Table {
    /// `points` takes a piece and its state, and gives early and late points for its owner.
    pub(crate) fn new(points: impl Fn(&Piece, usize) -> [i32; 2]) -> Self {
        let mut table = Self {
            slides: vec![Slides::default(); KEYS],
            extras: vec![Extra::default(); KEYS],
            stops: vec![Stops::default(); KEYS],
            points: vec![[0; 2]; KEYS * 8],
        };
        for &kind in PieceType::ALL {
            for n in 0..4 {
                let color = [Color::Black, Color::White][n % 2];
                let mut piece = Piece::new(kind, color, Position::new(0, 0).expect("a corner"));
                piece.is_promoted = n > 1;
                table.add(&piece, &points);
            }
        }
        let mut lists: Vec<PieceTypeSet> = Vec::new();
        for (extra, row) in table.extras.iter().zip(&mut table.stops) {
            for (directions, list, _) in &extra.passes {
                if !PieceType::ALL.iter().any(|kind| list.contains(kind)) {
                    continue;
                }
                let n = lists.iter().position(|l| l == list).unwrap_or_else(|| {
                    lists.push(*list);
                    lists.len() - 1
                });
                assert!(n < 8 && (row.by == 0 || row.by == 1 << n), "one list each");
                row.by = 1 << n;
                row.directions |= directions;
            }
        }
        for &kind in PieceType::ALL {
            for row in &mut table.stops[kind as usize * 4..][..4] {
                for (n, list) in lists.iter().enumerate() {
                    row.listed |= u8::from(list.contains(&kind)) << n;
                }
            }
        }
        table
    }

    fn add(&mut self, piece: &Piece, points: &impl Fn(&Piece, usize) -> [i32; 2]) {
        let k = key(piece);
        let ahead = if piece.color == Color::Black { 1 } else { -1 };
        for state in 0..4 {
            self.points[k * 8 + state] = points(piece, state).map(|x| i32::from(ahead) * x);
        }
        let (row, extra) = (&mut self.slides[k], &mut self.extras[k]);
        // A promoted Whale moves by its original kind too, so it is never a plain slider.
        if !needs_probe(piece) && !(piece.piece_type == PieceType::Whale && piece.is_promoted) {
            row.reach = line_reach(piece).expect("a line mover");
        }
        let turn = |directions| adjust_directions_for_color(directions, piece.color);
        for capability in &MovementConfig::for_piece(piece).capabilities {
            if let Some(directions) = first_leg(capability) {
                row.steps |= turn(directions);
            }
            match capability {
                MovementCapability::Jumping { offsets } => {
                    let offsets = offsets.iter().map(|(x, y)| (x * ahead, y * ahead));
                    extra.jumps.extend(offsets);
                }
                MovementCapability::Range {
                    directions,
                    blocking,
                    cannot_jump_over,
                } => match blocking {
                    BlockingMode::NoJump => {}
                    BlockingMode::JumpUpTo(n) => {
                        let most = usize::from(*n);
                        let none = PieceTypeSet::default();
                        extra.passes.push((turn(*directions), none, most));
                    }
                    BlockingMode::Jump | BlockingMode::Capturing => {
                        let stops = *cannot_jump_over;
                        extra.passes.push((turn(*directions), stops, usize::MAX));
                    }
                },
                MovementCapability::ConditionalDiagonalJump {
                    directions,
                    base_jump,
                    ..
                } => {
                    // The longer jumps need this landing square to be empty.
                    for (x, y) in offsets(turn(*directions)) {
                        let n = *base_jump as i8;
                        extra.jumps.push((x * n, y * n));
                    }
                }
                MovementCapability::FreeEagleMultiMove {
                    max_distance_forward_diagonal,
                    max_distance_other,
                } => {
                    for (x, y) in offsets(u8::MAX) {
                        // One leg is shorter than the whole move.
                        let forward = x != 0 && y == ahead;
                        let limit = [max_distance_other, max_distance_forward_diagonal];
                        let limit = *limit[usize::from(forward)] as i8;
                        extra.jumps.extend((1..limit).map(|n| (x * n, y * n)));
                    }
                }
                MovementCapability::Simple { .. } | MovementCapability::TwoStep { .. } => {}
            }
        }
        row.extra = if extra.jumps.is_empty() { 0 } else { JUMPS }
            | if extra.passes.is_empty() { 0 } else { PASSES };
    }
}

fn offsets(directions: u8) -> impl Iterator<Item = (i8, i8)> {
    let all = Direction::ALL.into_iter();
    all.filter(move |d| directions & d.to_bit() != 0)
        .map(|d| d.to_offset())
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Square {
    key: u16,
    /// Directions from which an enemy slider attacks it.
    attacked: u8,
    /// Directions in which the next square exists and does not hold a piece of the same color.
    open: u8,
    state: u8,
}

const VACANT: Square = Square {
    key: EMPTY as u16,
    attacked: 0,
    open: 0,
    state: NONE,
};

/// The facts of one search.
#[derive(Clone)]
pub(super) struct Facts {
    table: Arc<Table>,
    squares: Box<[Square; 1296]>,
    /// Pieces with no open step that might jump.
    boxed: [[u64; 21]; 2],
    sums: [i32; 2],
}

impl Board {
    /// Keep these facts from now on, or none.
    pub(crate) fn track_facts(&mut self, table: Option<Arc<Table>>) {
        let facts = table.map(|table| self.all_facts(table));
        self.facts = Kept::new(facts, self);
    }

    fn all_facts(&self, table: Arc<Table>) -> Facts {
        let mut facts = Facts {
            table,
            squares: Box::new([VACANT; 1296]),
            boxed: [[0; 21]; 2],
            sums: [0; 2],
        };
        let pieces = || self.black_pieces.iter().chain(&self.white_pieces);
        for piece in pieces() {
            facts.squares[piece.position.to_index()].key = key(piece) as u16;
        }
        for piece in pieces() {
            let at = piece.position.to_index();
            facts.survey(at, self.lines.blockers(piece.position));
            facts.refresh(at);
        }
        for piece in pieces() {
            facts.look_again(self, piece.position.to_index(), &mut Vec::new());
        }
        facts
    }

    /// Early and late points, Black minus White.
    pub(crate) fn fact_points(&self, table: &Arc<Table>) -> [i32; 2] {
        let kept = self.facts.read(self, |facts| {
            Arc::ptr_eq(&facts.table, table).then_some(facts.sums)
        });
        kept.flatten()
            .unwrap_or_else(|| self.all_facts(table.clone()).sums)
    }
}

impl Running for Facts {
    type Square = Square;
    type Sum = [i32; 2];

    fn fresh(&self, board: &Board) -> Self {
        board.all_facts(self.table.clone())
    }

    fn update(&mut self, board: &Board, edits: &[Edit], journal: &mut Journal<Square>) {
        let first = journal.len();
        for at in squares(edits) {
            self.replace(board, at, journal);
        }
        // The changed squares, each once.
        let changed = first..journal.len();
        for n in changed.clone() {
            let at = usize::from(journal[n].0);
            self.look_around(at, board.lines.blockers(position(at)), journal);
        }
        let passing = self.boxed[1].iter().any(|&word| word != 0);
        for n in changed {
            let at = usize::from(journal[n].0);
            let [near, aligned] = &regions()[at];
            // Jumps span at most seven ranks.
            let first = (at / 36).saturating_sub(3) * 36 / 64;
            for (word, near) in near.iter().enumerate().skip(first).take(5) {
                self.look_at(board, word, self.boxed[0][word] & near, journal);
            }
            if passing {
                for (word, aligned) in aligned.iter().enumerate() {
                    self.look_at(board, word, self.boxed[1][word] & aligned, journal);
                }
            }
        }
    }

    fn restore(&mut self, at: u16, square: Square) {
        self.squares[usize::from(at)] = square;
        self.mark_boxed(usize::from(at));
    }

    fn sum(&mut self) -> &mut [i32; 2] {
        &mut self.sums
    }
}

impl Facts {
    #[inline]
    fn slides(&self, key: u16) -> &Slides {
        &self.table.slides[usize::from(key) % KEYS]
    }

    /// Whether `by` can slide `distance` squares in `direction` and take `on` there.
    #[inline]
    fn takes(&self, by: u16, direction: usize, distance: u8, on: u16) -> bool {
        (by ^ on) & 1 != 0 && self.slides(by).reach[direction] >= distance
    }

    /// Whether `by` can step onto the adjacent piece `on`.
    #[inline]
    fn steps_onto(&self, by: u16, direction: usize, on: u16) -> bool {
        (by ^ on) & 1 != 0 && {
            let row = self.stops(by);
            row.by == 0
                || row.by & self.stops(on).listed == 0
                || row.directions >> direction & 1 == 0
        }
    }

    #[inline]
    fn stops(&self, key: u16) -> Stops {
        self.table.stops[usize::from(key) % KEYS]
    }

    /// The attacks on a piece and its open steps.
    fn survey(&mut self, at: usize, blockers: [u8; 8]) {
        let own = self.squares[at].key;
        let (mut attacked, mut open) = (0, 0);
        let edges = open_edges(at);
        for (i, &distance) in blockers.iter().enumerate() {
            if distance == 0 {
                continue;
            }
            let other = self.squares[step(at, i, distance)].key;
            attacked |= u8::from(self.takes(other, i ^ 4, distance, own)) << i;
            open |= u8::from(distance == 1 && !self.steps_onto(own, i, other)) << i;
        }
        let square = &mut self.squares[at];
        square.attacked = attacked;
        square.open = edges & !open;
    }

    /// Put the piece that is on the board now on this square, without looking around yet.
    fn replace(&mut self, board: &Board, at: Position, journal: &mut Journal<Square>) {
        let at = at.to_index();
        let now = board.squares[at].as_ref().map_or(EMPTY, key) as u16;
        let before = self.squares[at];
        if before.key == now {
            return;
        }
        journal.push((at as u16, before));
        self.set_state(at, NONE);
        self.squares[at] = VACANT;
        if self.slides(before.key).extra != 0 {
            self.mark_boxed(at);
        }
        self.squares[at].key = now;
    }

    /// Work out a changed square, and what the nearest pieces see in its direction.
    fn look_around(&mut self, at: usize, blockers: [u8; 8], journal: &mut Journal<Square>) {
        let own = self.squares[at].key;
        let filled = own != EMPTY as u16;
        let reach = self.slides(own).reach;
        let (mut attacked, mut shut) = (0, 0);
        for i in 0..8 {
            let distance = blockers[i];
            if distance == 0 {
                continue;
            }
            let other = step(at, i, distance);
            let (back, behind) = (i ^ 4, blockers[i ^ 4]);
            let before = self.squares[other];
            let hit = if filled {
                let enemies = (own ^ before.key) & 1 != 0;
                let hits_back = enemies && self.slides(before.key).reach[back] >= distance;
                attacked |= u8::from(hits_back) << i;
                shut |= u8::from(distance == 1 && !self.steps_onto(own, i, before.key)) << i;
                enemies && reach[i] >= distance
            } else {
                let by = self.squares[step(at, back, behind)].key;
                behind != 0 && self.takes(by, i, distance + behind, before.key)
            };
            let mut after = before;
            after.attacked = before.attacked & !(1 << back) | u8::from(hit) << back;
            if distance == 1 {
                let open = !filled || self.steps_onto(before.key, back, own);
                after.open = before.open & !(1 << back) | u8::from(open) << back;
            }
            if (after.attacked, after.open) != (before.attacked, before.open) {
                journal.push((other as u16, before));
                self.squares[other] = after;
                // Most changes only add an attacker to others, or take one of several away.
                if after.open != before.open || (after.attacked == 0) != (before.attacked == 0) {
                    self.refresh(other);
                }
            }
        }
        if filled {
            let square = &mut self.squares[at];
            square.attacked = attacked;
            square.open = open_edges(at) & !shut;
            self.refresh(at);
        }
    }

    /// Update the state after the attacks or open steps of a piece changed.
    fn refresh(&mut self, at: usize) {
        let square = self.squares[at];
        let slides = self.slides(square.key);
        let steps = square.open & slides.steps != 0;
        let may_jump = slides.extra != 0 && self.mark_boxed(at);
        // A boxed-in jumper keeps its old answer until `look_again`.
        let moves = steps || may_jump && square.state != NONE && square.state & 1 != 0;
        self.set_state(at, u8::from(moves) | u8::from(square.attacked != 0) << 1);
    }

    /// Note whether the piece has no open step but might jump.
    fn mark_boxed(&mut self, at: usize) -> bool {
        let square = self.squares[at];
        let slides = *self.slides(square.key);
        let extra = if square.open & slides.steps == 0 {
            slides.extra
        } else {
            0
        };
        let (word, bit) = (at / 64, 1 << (at % 64));
        for (boxed, flag) in self.boxed.iter_mut().zip([JUMPS, PASSES]) {
            boxed[word] = boxed[word] & !bit | if extra & flag != 0 { bit } else { 0 };
        }
        extra != 0
    }

    fn set_state(&mut self, at: usize, state: u8) {
        let square = &mut self.squares[at];
        if square.state == state {
            return;
        }
        let points = &self.table.points[usize::from(square.key) % KEYS * 8..][..8];
        let old = points[usize::from(square.state) % 8];
        let new = points[usize::from(state) % 8];
        square.state = state;
        for (sum, (new, old)) in self.sums.iter_mut().zip(new.iter().zip(old)) {
            *sum += new - old;
        }
    }

    fn look_at(
        &mut self,
        board: &Board,
        word: usize,
        mut squares: u64,
        journal: &mut Journal<Square>,
    ) {
        while squares != 0 {
            self.look_again(
                board,
                word * 64 + squares.trailing_zeros() as usize,
                journal,
            );
            squares &= squares - 1;
        }
    }

    fn look_again(&mut self, board: &Board, at: usize, journal: &mut Journal<Square>) {
        if self.boxed.iter().all(|b| b[at / 64] >> (at % 64) & 1 == 0) {
            return;
        }
        let extra = &self.table.extras[usize::from(self.squares[at].key) % KEYS];
        let from = Position::from_index(at).expect("on the board");
        let own = board.squares[at].expect("only pieces are boxed in").color;
        let lands = |to| !board.has_piece_of_color(to, own);
        let moves = extra
            .jumps
            .iter()
            .any(|&(x, y)| from.offset(x, y).is_some_and(lands))
            || extra
                .passes
                .iter()
                .any(|pass| passes(board, from, own, pass));
        let state = self.squares[at].state & 2 | u8::from(moves);
        if state != self.squares[at].state {
            journal.push((at as u16, self.squares[at]));
            self.set_state(at, state);
        }
    }
}

fn position(at: usize) -> Position {
    Position::from_index(at).expect("on the board")
}

fn step(at: usize, direction: usize, distance: u8) -> usize {
    (at as i32 + STEP[direction] * i32::from(distance)) as usize
}

/// Whether a slide that passes over pieces has somewhere to land.
fn passes(
    board: &Board,
    from: Position,
    own: Color,
    (directions, stops, most): &(u8, PieceTypeSet, usize),
) -> bool {
    let along = Direction::ALL.into_iter();
    along
        .filter(|d| directions & d.to_bit() != 0)
        .any(|direction| {
            let mut next = 1;
            for (passed, (distance, piece)) in board.ray_pieces(from, direction).enumerate() {
                if distance > next {
                    return true;
                }
                if stops.contains(&piece.piece_type) {
                    return false;
                }
                if piece.color != own {
                    return true;
                }
                if passed == *most {
                    return false;
                }
                next = distance + 1;
            }
            next <= Board::room(from, direction)
        })
}

/// Squares from which a jump, or a slide over pieces, could depend on this one.
fn regions() -> &'static [[[u64; 21]; 2]] {
    static REGIONS: std::sync::OnceLock<Vec<[[u64; 21]; 2]>> = std::sync::OnceLock::new();
    REGIONS.get_or_init(|| {
        let mut all = vec![[[0; 21]; 2]; 1296];
        for (at, regions) in all.iter_mut().enumerate() {
            for other in 0..1296 {
                let x = (at % 36).abs_diff(other % 36);
                let y = (at / 36).abs_diff(other / 36);
                let bit = 1 << (other % 64);
                // No jump is longer than 3 squares.
                regions[0][other / 64] |= if x.max(y) <= 3 { bit } else { 0 };
                regions[1][other / 64] |= if x == 0 || y == 0 || x == y { bit } else { 0 };
            }
        }
        all
    })
}

/// Directions in which the board goes on.
fn open_edges(at: usize) -> u8 {
    static EDGES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    EDGES.get_or_init(|| {
        (0..1296)
            .map(|at| {
                let at = Position::from_index(at).expect("on the board");
                Direction::ALL
                    .iter()
                    .filter(|&&d| Board::room(at, d) > 0)
                    .fold(0, |bits, d| bits | d.to_bit())
            })
            .collect()
    })[at]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game_state::GameState, movement::MovementGenerator, search::large_victim_kinds};
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn table() -> Arc<Table> {
        Arc::new(Table::new(|p, state| {
            let x = (key(p) / 2 * 7 + state * 31) as i32 % 101;
            [x, 2 * x + state as i32]
        }))
    }

    fn check(board: &Board, table: &Arc<Table>) {
        assert!(!board.facts.is_stale(), "updates should be enough");
        let mut sums = [0; 2];
        for color in [Color::Black, Color::White] {
            for p in board.pieces_by_color(color) {
                let capabilities = &MovementConfig::for_piece(p).capabilities;
                let moves = !MovementGenerator::generate_targets(p, board, capabilities).is_empty();
                let attackers = &mut board.line_attackers(p.position, color.opposite());
                let state = usize::from(moves) + 2 * usize::from(attackers.next().is_some());
                let kept = board
                    .facts
                    .read(board, |f| f.squares[p.position.to_index()].state);
                let kept = kept.expect("tracked");
                assert_eq!(usize::from(kept), state, "{p:?}");
                for (sum, x) in sums.iter_mut().zip(table.points[key(p) * 8 + state]) {
                    *sum += x;
                }
            }
        }
        assert_eq!(board.fact_points(table), sums);
    }

    #[test]
    fn kept_facts_match_a_recount_through_random_games_and_undos() {
        let table = table();
        let mut rng = StdRng::seed_from_u64(2);
        for (density, generals) in [(0., false), (0.3, false), (0.1, false), (0.4, true)] {
            let mut state = GameState::new();
            if density == 0. {
                state.setup_initial_position();
            } else {
                let board = Board::random(&mut rng, density);
                for color in [Color::Black, Color::White] {
                    for &(mut p) in board.pieces_by_color(color) {
                        if generals {
                            // They cannot take or pass each other.
                            let kinds = [
                                PieceType::GreatGeneral,
                                PieceType::ViceGeneral,
                                PieceType::FlyingGeneral,
                                PieceType::BishopGeneral,
                                PieceType::FlyingCrocodile,
                                PieceType::King,
                            ];
                            p.piece_type = kinds[rng.gen_range(0..kinds.len())];
                        }
                        state.place_piece(p);
                    }
                }
            }
            let w = crate::eval::EvalWeights::seed();
            state.prepare_search(large_victim_kinds(&w), None, Some(table.clone()));
            check(state.get_board(), &table);
            let mut undos = Vec::new();
            for turn in 0..800 {
                if undos.len() > 4 && rng.gen_bool(0.5) {
                    state.unmake_move_for_search(undos.pop().unwrap());
                } else {
                    // Captures are rare among all moves, and sweeps among captures.
                    let moves = state.generate_legal_moves();
                    let pick = |rng: &mut StdRng| moves[rng.gen_range(0..moves.len())].clone();
                    if moves.is_empty() {
                        break;
                    }
                    let mut mv = pick(&mut rng);
                    for _ in 0..turn % 30 {
                        if state.get_board().is_empty(mv.to) {
                            mv = pick(&mut rng);
                        }
                    }
                    undos.push(state.make_move_for_search(mv).unwrap());
                }
                // Searches take most moves back without scoring them.
                if rng.gen_bool(0.5) {
                    check(state.get_board(), &table);
                }
            }
            while let Some(undo) = undos.pop() {
                state.unmake_move_for_search(undo);
            }
            check(state.get_board(), &table);
        }
    }
}
