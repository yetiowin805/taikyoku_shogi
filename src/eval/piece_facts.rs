//! Experiment `neural_evaluator_20270101`: learned points for whether each piece can move and
//! whether an enemy that just steps or slides attacks it.
//!
//! Delete this with `board::facts`, or its opt-in, when the tournament decides the experiment.
use super::phase_table::{late, PhaseTable};
use crate::{
    board::facts::Table,
    game_state::GameState,
    piece::{Color, PieceType},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Arc};

/// The file counts in this fraction of a point.
const UNIT: f32 = 16.;
const BYTES: usize = PieceType::COUNT * 2 * 4 * 2 * 2;

/// The file holds little-endian `i16` points for the piece's owner, by kind, then promotion, then
/// state, then early and late. The state is 1 if the piece can move, plus 2 if it is attacked.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceFacts {
    pub file: String,
    pub sha256: String,
    #[serde(skip)]
    table: Option<Arc<Table>>,
}

impl PieceFacts {
    pub(super) fn load(
        &mut self,
        checkpoint: &Path,
        phases: Option<&PhaseTable>,
    ) -> Result<(), String> {
        // Only the score with phase tables and no network adds these points.
        if phases.is_none_or(|p| p.net != 0.) {
            return Err("piece_facts requires phase tables with net 0".into());
        }
        let folder = checkpoint.parent().unwrap_or(Path::new("."));
        let path = folder.join(&self.file);
        let bytes = std::fs::read(&path).map_err(|e| format!("{path:?}: {e}"))?;
        if bytes.len() != BYTES || format!("{:x}", Sha256::digest(&bytes)) != self.sha256 {
            return Err(format!("Bad piece facts length or checksum: {path:?}"));
        }
        let points: Vec<i32> = bytes
            .chunks_exact(2)
            .map(|b| i32::from(i16::from_le_bytes([b[0], b[1]])))
            .collect();
        self.table = Some(Arc::new(Table::new(|piece, state| {
            let key = piece.piece_type as usize * 2 + usize::from(piece.is_promoted);
            let i = (key * 4 + state) * 2;
            [points[i], points[i + 1]]
        })));
        Ok(())
    }

    pub(crate) fn table(&self) -> Option<&Arc<Table>> {
        self.table.as_ref()
    }

    /// Points for the side to move.
    pub(super) fn score(&self, state: &GameState) -> i32 {
        let Some(table) = &self.table else { return 0 };
        let board = state.get_board();
        let [early, end] = board.fact_points(table);
        let k = late(board);
        let black = (early as f32 * (1. - k) + end as f32 * k) / UNIT;
        let side = match state.get_current_turn() {
            Color::Black => 1.,
            Color::White => -1.,
        };
        (side * black).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{piece::Piece, position::Position};

    #[test]
    fn reads_checked_points_by_piece_state_and_phase() {
        let folder = std::env::temp_dir().join(format!("piece-facts-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let checkpoint = folder.join("model.json");
        let mut bytes = vec![0u8; BYTES];
        let mut set = |kind: PieceType, state: usize, points: [i16; 2]| {
            let at = (kind as usize * 2 * 4 + state) * 4;
            bytes[at..at + 2].copy_from_slice(&points[0].to_le_bytes());
            bytes[at + 2..at + 4].copy_from_slice(&points[1].to_le_bytes());
        };
        set(PieceType::Rook, 1, [1000, 160]);
        set(PieceType::Rook, 3, [1000, -320]);
        set(PieceType::Pawn, 3, [1000, 48]);
        std::fs::write(folder.join("facts.i16"), &bytes).unwrap();
        let phases: PhaseTable = serde_json::from_value(serde_json::json!({
            "net": 0, "tempo": [0, 0], "files": ["", ""], "sha256": ["", ""],
        }))
        .unwrap();
        let mut facts = PieceFacts {
            file: "facts.i16".into(),
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            table: None,
        };
        assert!(facts.load(&checkpoint, None).is_err());
        facts.load(&checkpoint, Some(&phases)).unwrap();

        let mut state = GameState::new();
        let mut place = |kind, color, file, rank| {
            let at = Position::new(file, rank).unwrap();
            state.place_piece(Piece::new(kind, color, at));
        };
        // A nearly empty board counts as late. The rook attacks the pawn, which cannot take it.
        place(PieceType::Rook, Color::Black, 5, 5);
        place(PieceType::Pawn, Color::White, 5, 20);
        assert_eq!(facts.score(&state), 10 - 3);
        assert_eq!(facts.score(&state.with_opponent_turn()), 3 - 10);
        // Now each rook attacks the other.
        let at = Position::new(20, 5).unwrap();
        state.place_piece(Piece::new(PieceType::Rook, Color::White, at));
        assert_eq!(facts.score(&state), -20 - 3 + 20);

        facts.sha256 = "0".repeat(64);
        assert!(facts.load(&checkpoint, Some(&phases)).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
