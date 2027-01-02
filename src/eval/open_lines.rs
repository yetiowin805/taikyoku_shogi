//! Experiment `missed_weaknesses_20270101`: credit for open lines, and for generals further forward.
//!
//! A piece shut in by its own side is worth less than its price. Delete this, or its opt-in, when
//! the tournament decides the experiment.
use super::{is_range_capturer, is_range_two_mover, v10::Trial, EvalWeights};
use crate::{
    board::open_lines::Table,
    piece::{Color, Piece, PieceType},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Points for each empty square a piece can slide or step to: forward, sideways and backward.
/// Light pieces are priced 12 to 60 and medium ones 60 to 300. Royals, walkers, range capturers
/// and two-movers get none.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenLines {
    pub light: [f32; 3],
    pub medium: [f32; 3],
    /// Points for a Great General for each rank past the eleventh, and against it for each before.
    pub general_rank: i16,
    /// Experiment `open_lines.ray_limit`: only reward the nearest empty squares per ray.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ray_limit: Option<u8>,
    #[serde(skip)]
    table: Option<Arc<Table>>,
}

impl OpenLines {
    /// Check the values and build the table. `prices` must be final.
    pub(super) fn prepare(
        &mut self,
        trial: Option<Trial>,
        prices: impl Fn(PieceType) -> f32,
    ) -> Result<(), String> {
        // Other v10 trials scale the sum that the general's points are added to.
        if trial != Some(Trial::Walk40P10) {
            return Err("open_lines requires a walk40_p10 agent".into());
        }
        let squares = self.light.iter().chain(&self.medium);
        if !squares.clone().all(|x| (0.0..=10.0).contains(x))
            || !(0..=50).contains(&self.general_rank)
        {
            return Err("open_lines points must be 0 to 10 a square and 0 to 50 a rank".into());
        }
        let (light, medium) = (self.light, self.medium);
        let limit = self.ray_limit.unwrap_or(35);
        if !(1..=35).contains(&limit) {
            return Err("open_lines ray_limit must be 1 to 35".into());
        }
        let points = |kind: PieceType| {
            if kind.is_royal()
                || super::formation::walks(kind)
                || is_range_capturer(kind)
                || is_range_two_mover(kind)
            {
                return [0.; 3];
            }
            match prices(kind) {
                v if (12. ..60.).contains(&v) => light,
                v if (60. ..300.).contains(&v) => medium,
                _ => [0.; 3],
            }
        };
        self.table = Some(Arc::new(Table::new(limit, points)));
        Ok(())
    }

    pub(crate) fn table(&self) -> Option<&Arc<Table>> {
        self.table.as_ref()
    }

    /// Points for where one piece stands.
    pub(super) fn points(&self, p: &Piece) -> i32 {
        if p.piece_type != PieceType::GreatGeneral {
            return 0;
        }
        let rank = match p.color {
            Color::Black => p.position.rank(),
            Color::White => 35 - p.position.rank(),
        };
        i32::from(self.general_rank) * (i32::from(rank) - 10)
    }
}

/// The credit, if the agent has one, for `weights.open_lines`.
pub(super) fn score(board: &crate::board::Board, weights: &EvalWeights) -> f32 {
    weights
        .open_lines
        .as_ref()
        .and_then(OpenLines::table)
        .map_or(0., |table| board.open_line_points(table))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        board::Board, eval::EvalCheckpoint, game_state::GameState, position::Position,
        search::large_victim_kinds,
    };

    fn weights() -> EvalWeights {
        let mut w = EvalCheckpoint::seed("open-lines").weights;
        w.v10 = Some(Trial::Walk40P10);
        for (kind, price) in [
            (PieceType::Pawn, 1.),
            (PieceType::Rook, 30.),
            (PieceType::GoldGeneral, 70.),
            (PieceType::GreatGeneral, 855.),
        ] {
            w.piece.insert(kind, price);
        }
        w.rebuild_piece_value_table();
        let mut lines = OpenLines {
            light: [1., 0.5, 0.25],
            medium: [2., 0., 0.],
            general_rank: 4,
            ray_limit: None,
            table: None,
        };
        lines.prepare(w.v10, |kind| w.piece_value(kind)).unwrap();
        w.open_lines = Some(lines);
        w
    }

    fn piece(kind: PieceType, color: Color, file: u8, rank: u8) -> Piece {
        Piece::new(kind, color, Position::new(file, rank).unwrap())
    }

    #[test]
    fn counts_open_squares_by_direction_for_both_colors() {
        let w = weights();
        let mut board = Board::new();
        board.place_piece(piece(PieceType::Rook, Color::Black, 5, 10));
        // 25 squares forward, 35 sideways and 10 backward.
        assert_eq!(score(&board, &w), 25. + 17.5 + 2.5);
        // A pawn four ranks ahead leaves three squares.
        board.place_piece(piece(PieceType::Pawn, Color::Black, 5, 14));
        assert_eq!(score(&board, &w), 3. + 17.5 + 2.5);
        let mut turned = Board::new();
        turned.place_piece(piece(PieceType::Rook, Color::White, 30, 25));
        turned.place_piece(piece(PieceType::Pawn, Color::White, 30, 21));
        assert_eq!(score(&turned, &w), -23.);
        // Three forward steps for a medium piece.
        let mut gold = Board::new();
        gold.place_piece(piece(PieceType::GoldGeneral, Color::Black, 5, 10));
        assert_eq!(score(&gold, &w), 6.);
    }

    #[test]
    fn ray_limit_applies_per_direction_and_respects_nearer_blockers() {
        let mut w = weights();
        let mut lines = w.open_lines.take().unwrap();
        lines.ray_limit = Some(4);
        lines.prepare(w.v10, |kind| w.piece_value(kind)).unwrap();
        w.open_lines = Some(lines);
        let mut board = Board::new();
        board.place_piece(piece(PieceType::Rook, Color::Black, 5, 10));
        assert_eq!(score(&board, &w), 9.);
        board.place_piece(piece(PieceType::Pawn, Color::Black, 5, 12));
        assert_eq!(score(&board, &w), 6.);
    }

    #[test]
    fn generals_gain_by_rank() {
        let w = weights();
        let lines = w.open_lines.as_ref().unwrap();
        let at = |color, rank| lines.points(&piece(PieceType::GreatGeneral, color, 3, rank));
        assert_eq!((at(Color::Black, 20), at(Color::White, 15)), (40, 40));
        assert_eq!(at(Color::Black, 1), -36);
        assert_eq!(
            lines.points(&piece(PieceType::Rook, Color::Black, 3, 20)),
            0
        );
    }

    #[test]
    fn kept_counts_match_a_fresh_one_after_every_opening_move_and_undo() {
        let w = weights();
        let table = w.open_lines.as_ref().unwrap().table().unwrap();
        let mut state = GameState::new();
        state.setup_initial_position();
        state.prepare_search(large_victim_kinds(&w), Some(table.clone()), None);
        let fresh = |s: &GameState| {
            let mut board = s.get_board().clone();
            board.track_open_lines(None);
            board.open_line_points(table)
        };
        let before = state.get_board().open_line_points(table);
        assert_eq!(before, fresh(&state));
        let (mut tried, mut changed) = (0, 0);
        for mv in state.generate_legal_moves() {
            // Sweeps clear several squares, and a second move follows each first one.
            let undo = state.make_move_for_search_with_weights(mv, &w).unwrap();
            // Without this, one update has to cover both moves.
            tried += 1;
            if tried % 2 == 0 {
                let middle = state.get_board().open_line_points(table);
                assert_eq!(middle, fresh(&state));
                changed += usize::from(middle != before);
            }
            let replies = state.generate_legal_moves();
            let reply = replies[tried * 37 % replies.len()].clone();
            let second = state.make_move_for_search_with_weights(reply, &w).unwrap();
            assert_eq!(state.get_board().open_line_points(table), fresh(&state));
            state.unmake_move_for_search(second);
            assert_eq!(state.get_board().open_line_points(table), fresh(&state));
            state.unmake_move_for_search(undo);
            assert_eq!(state.get_board().open_line_points(table), before);
        }
        assert!(changed > 100);
    }
}
