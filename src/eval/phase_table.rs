//! Policy v5.1. Incrementally blend the early and late corrections from #368.
use crate::{
    board::Board,
    piece::{Color, Piece, PieceType},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Arc};

const UNIT: f32 = 64.;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseTable {
    /// Multiplier on the stored 1% network. Zero bypasses it entirely.
    pub net: f32,
    pub tempo: [f32; 2],
    pub files: [String; 2],
    pub sha256: [String; 2],
    #[serde(skip)]
    cells: [Arc<Vec<i32>>; 2],
}

pub(super) fn late(board: &Board) -> f32 {
    let pieces =
        board.pieces_by_color(Color::Black).len() + board.pieces_by_color(Color::White).len();
    ((700. - pieces as f32) / 500.).clamp(0., 1.)
}
impl PhaseTable {
    pub(super) fn load(&mut self, checkpoint: &Path) -> Result<(), String> {
        if !(0.0..=10.0).contains(&self.net) || self.tempo.iter().any(|x| x.abs() > 1000.) {
            return Err("Invalid phase table scale or tempo".into());
        }
        for (i, file) in self.files.iter().enumerate() {
            let path = checkpoint.parent().unwrap_or(Path::new(".")).join(file);
            let bytes = std::fs::read(&path).map_err(|e| format!("{path:?}: {e}"))?;
            if bytes.len() != PieceType::COUNT * 2 * 1296 * 4
                || format!("{:x}", Sha256::digest(&bytes)) != self.sha256[i]
            {
                return Err(format!("Bad phase table length or checksum: {path:?}"));
            }
            let mut cells = Vec::with_capacity(bytes.len() / 4);
            for b in bytes.chunks_exact(4) {
                let x = f32::from_le_bytes(b.try_into().unwrap());
                if !x.is_finite() || x.abs() > 20000. {
                    return Err(format!("Invalid entry in {path:?}"));
                }
                cells.push((x * UNIT).round() as i32);
            }
            self.cells[i] = Arc::new(cells);
        }
        Ok(())
    }
    pub(super) fn to_move(&self, board: &Board) -> i32 {
        let k = late(board);
        (self.tempo[0] * (1. - k) + self.tempo[1] * k).round() as i32
    }
    pub(super) fn contribution(&self, p: &Piece) -> [i32; 2] {
        let sq = p.position.to_index();
        let key = p.piece_type as usize * 2 + usize::from(p.is_promoted);
        let i = key * 1296
            + if p.color == Color::Black {
                sq
            } else {
                1295 - sq
            };
        [self.cells[0][i], self.cells[1][i]]
    }
    pub(super) fn score(&self, board: &Board, sums: [i32; 4]) -> f32 {
        let k = late(board);
        ((sums[0] - sums[1]) as f32 * (1. - k) + (sums[2] - sums[3]) as f32 * k) / UNIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{EvalInc, EvalWeights};
    use crate::game_state::GameState;

    #[test]
    fn phase_sums_match_a_fresh_walk_after_move_and_undo() {
        let mut state = GameState::new();
        state.setup_initial_position();
        let mut w = EvalWeights::seed();
        let cells = Arc::new(
            (0..PieceType::COUNT * 2 * 1296)
                .map(|i| (i % 997) as i32)
                .collect::<Vec<_>>(),
        );
        w.phase_table = Some(PhaseTable {
            net: 0.,
            tempo: [0.; 2],
            files: Default::default(),
            sha256: Default::default(),
            cells: [cells.clone(), cells],
        });
        state.ensure_eval_inc(&w);
        let before = state.eval_inc().unwrap().phase_table;
        let mv = state.generate_legal_moves()[0].clone();
        let undo = state.make_move_for_search_with_weights(mv, &w).unwrap();
        assert_eq!(
            state.eval_inc().unwrap().phase_table,
            EvalInc::from_board(state.get_board(), &w).phase_table
        );
        state.unmake_move_for_search(undo);
        assert_eq!(state.eval_inc().unwrap().phase_table, before);
    }
}
