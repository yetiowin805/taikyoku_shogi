//! Necessary conditions only. The ordinary make/unmake still verifies every survivor.
use super::{capture_hits_square, captures::square_on_capture_path, GameState, Move, Position};

/// One verified attacker is enough even in double check: every escape must stop it.
pub(super) struct Check {
    royal: Position,
    attacker: Position,
    line: bool,
}

impl Check {
    pub(super) fn find(state: &GameState) -> Option<Self> {
        let board = state.get_board();
        let us = state.get_current_turn();
        let them = us.opposite();
        let royal = board.single_royal(us)?;
        if let Some(piece) = board.line_attackers(royal, them).next() {
            return Some(Self {
                royal,
                attacker: piece.position,
                line: true,
            });
        }
        // Resolve special movers with the same royal-specific rules as the check probe.
        let piece = board.probed_candidates(royal, them).find(|piece| {
            crate::board::is_position_attacked_by_piece_iter(
                board,
                royal,
                std::iter::once(*piece),
                true,
            )
        })?;
        Some(Self {
            royal,
            attacker: piece.position,
            line: false,
        })
    }

    fn could_block(&self, to: Position) -> bool {
        if self.line {
            return square_on_capture_path(self.royal, self.attacker, to);
        }
        // Orthogonal turns stay inside the file/rank box; diagonal turns stay
        // inside the corresponding box in diagonal coordinates. Allow four
        // extra steps for short multi-leg routes, doubled on diagonal axes.
        let xy = |p: Position| (i32::from(p.file()), i32::from(p.rank()));
        let ((x, y), (ax, ay), (bx, by)) = (xy(to), xy(self.attacker), xy(self.royal));
        let within = |v: i32, a: i32, b: i32, m: i32| v >= a.min(b) - m && v <= a.max(b) + m;
        (within(x, ax, bx, 4) && within(y, ay, by, 4))
            || (within(x + y, ax + ay, bx + by, 8) && within(x - y, ax - ay, bx - by, 8))
    }

    // Immediate wins (including multiple royal captures) have already been accepted.
    pub(super) fn may_resolve(&self, state: &GameState, mv: &Move) -> bool {
        mv.from == self.royal
            || mv.promoted
            || self.could_block(mv.to)
            || capture_hits_square(state, mv, self.attacker)
    }
}
