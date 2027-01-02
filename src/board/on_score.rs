//! Values about the whole board that are brought up to date only when a position is scored.
//!
//! A search takes most moves back before that, and a capture of many pieces then changes each
//! square once. The value catches up from the edits that the board records for undoing moves.
use super::{Board, Edit};
use crate::position::Position;
use std::sync::{Mutex, MutexGuard};

/// Earlier squares, oldest first.
pub(super) type Journal<T> = Vec<(u16, T)>;

/// A value that [`Kept`] can keep.
pub(super) trait Running: Clone {
    /// What [`Self::restore`] needs to put back one square.
    type Square: Copy;
    type Sum: Copy;
    /// The same value worked out from the board alone.
    fn fresh(&self, board: &Board) -> Self;
    /// Follow these edits, whose end result is on the board. Note each square before changing it.
    fn update(&mut self, board: &Board, edits: &[Edit], journal: &mut Journal<Self::Square>);
    fn restore(&mut self, at: u16, square: Self::Square);
    fn sum(&mut self) -> &mut Self::Sum;
}

/// Squares that edits touched. A square can come more than once.
pub(super) fn squares(edits: &[Edit]) -> impl Iterator<Item = Position> + '_ {
    edits
        .iter()
        .flat_map(|edit| match edit {
            Edit::Placed(at) => [Some(*at), None],
            Edit::Removed(piece, _) => [Some(piece.position), None],
            Edit::Moved { from, to } => [Some(*from), Some(*to)],
        })
        .flatten()
}

#[derive(Clone)]
struct Tracked<T: Running> {
    value: T,
    journal: Journal<T::Square>,
    updates: Vec<Update<T::Sum>>,
    /// The board's edits that were already made when this value was first worked out.
    base: usize,
    /// The board changed in a way that no update covers.
    stale: bool,
}

/// What to go back to when the board takes back an edit that an update covered.
#[derive(Clone, Copy)]
struct Update<S> {
    /// How many of the board's edits are included.
    edits: usize,
    journal: usize,
    sum: S,
}

/// The value of a board, if a search wants one. Scoring brings it up to date, hence the lock.
pub(super) struct Kept<T: Running>(Mutex<Option<Box<Tracked<T>>>>);

impl<T: Running> Default for Kept<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T: Running> Clone for Kept<T> {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.lock().clone()))
    }
}

impl<T: Running> Kept<T> {
    /// Keep this value, which holds for the board now.
    pub(super) fn new(value: Option<T>, board: &Board) -> Self {
        let track = |value| Box::new(Tracked::new(value, board));
        Self(Mutex::new(value.map(track)))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Box<Tracked<T>>>> {
        self.0.lock().expect("updates do not panic")
    }

    fn tracked(&mut self) -> Option<&mut Tracked<T>> {
        let tracked = self.0.get_mut().expect("updates do not panic");
        tracked.as_deref_mut()
    }

    /// Bring the value up to date with its board and look at it.
    pub(super) fn read<R>(&self, board: &Board, look: impl FnOnce(&T) -> R) -> Option<R> {
        let mut kept = self.lock();
        let tracked = kept.as_deref_mut()?;
        tracked.catch_up(board);
        Some(look(&tracked.value))
    }

    /// The board changed without recording an edit.
    pub(super) fn spoil(&mut self) {
        if let Some(tracked) = self.tracked() {
            tracked.stale = true;
        }
    }

    /// The board is going back to its first `mark` edits.
    pub(super) fn take_back(&mut self, mark: usize) {
        if let Some(tracked) = self.tracked() {
            tracked.take_back(mark);
        }
    }

    #[cfg(test)]
    pub(super) fn is_stale(&self) -> bool {
        self.lock().as_ref().is_some_and(|tracked| tracked.stale)
    }
}

impl<T: Running> Tracked<T> {
    fn new(value: T, board: &Board) -> Self {
        Self {
            value,
            journal: Vec::new(),
            updates: Vec::new(),
            base: board.edits.len(),
            stale: false,
        }
    }

    fn catch_up(&mut self, board: &Board) {
        if self.stale {
            *self = Self::new(self.value.fresh(board), board);
        }
        let done = self.updates.last().map_or(self.base, |u| u.edits);
        if done == board.edits.len() {
            return;
        }
        self.updates.push(Update {
            edits: board.edits.len(),
            journal: self.journal.len(),
            sum: *self.value.sum(),
        });
        self.value
            .update(board, &board.edits[done..], &mut self.journal);
    }

    fn take_back(&mut self, mark: usize) {
        self.stale |= mark < self.base;
        while let Some(update) = self.updates.pop_if(|u| u.edits > mark) {
            while self.journal.len() > update.journal {
                let (at, square) = self.journal.pop().expect("length was checked");
                self.value.restore(at, square);
            }
            *self.value.sum() = update.sum;
        }
    }
}
