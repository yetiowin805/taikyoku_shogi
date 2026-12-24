//! Replay recorded games through checked play so history, repetition and
//! progress counters are preserved for training and tactical analysis.
use super::record::GameRecordV2;
use crate::game_history::{GameHistory, MoveRecord};
use crate::game_state::GameState;

pub fn replay_to_end(record: &GameRecordV2) -> Result<GameState, String> {
    replay_to_ply(record, record.moves.len())
}

/// Snapshot after exactly `ply` moves. Zero denotes the start position.
pub fn replay_to_ply(record: &GameRecordV2, ply: usize) -> Result<GameState, String> {
    let prefix = record.moves.get(..ply).ok_or_else(|| {
        format!(
            "game {} has {} plies, requested {ply}",
            record.game_id,
            record.moves.len()
        )
    })?;
    let mut state = record.start.to_state()?;
    replay_moves(&mut state, &record.game_id, prefix)?;
    Ok(state)
}

/// Position before an existing one-based move, as used by the analysis CLIs.
pub fn before_move(record: &GameRecordV2, ply: usize) -> Result<GameState, String> {
    let index = ply.checked_sub(1).ok_or("move numbers start at 1")?;
    let target = record.moves.get(index).ok_or("move number out of range")?;
    let state = replay_to_ply(record, index)?;
    if state.get_current_turn() != target.color {
        return Err(format!(
            "target color mismatch at move {ply} in game {}",
            record.game_id
        ));
    }
    Ok(state)
}

/// Advance an existing replay. On error, the successfully played prefix remains.
pub fn replay_moves(
    state: &mut GameState,
    game_id: &str,
    moves: &[MoveRecord],
) -> Result<(), String> {
    for record in moves {
        GameHistory::replay_record(state, game_id, record, |_, _| ())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board_position::BoardPosition;

    fn fixture() -> GameRecordV2 {
        super::super::record::load_game_json(include_str!(
            "../../tests/fixtures/progress_draw_free_tiger.json"
        ))
        .unwrap()
    }

    #[test]
    fn incremental_replay_matches_fresh_positions_and_draw_state() {
        let game = fixture();
        let mut state = game.start.to_state().unwrap();
        let mut previous = 0;
        for ply in [0, 5, 17, game.moves.len()] {
            replay_moves(&mut state, &game.game_id, &game.moves[previous..ply]).unwrap();
            let fresh = replay_to_ply(&game, ply).unwrap();
            assert_eq!(
                BoardPosition::from_state(&state),
                BoardPosition::from_state(&fresh)
            );
            assert_eq!(
                state.is_draw_by_fivefold_repetition(),
                fresh.is_draw_by_fivefold_repetition()
            );
            assert_eq!(fresh.get_move_history().len(), ply);
            if ply < game.moves.len() {
                assert_eq!(before_move(&game, ply + 1).unwrap().hash(), fresh.hash());
            }
            previous = ply;
        }
        assert!(state.is_draw_by_progress_rule());
    }

    #[test]
    fn reject_out_of_range_plies_and_contradictory_turns() {
        let mut game = fixture();
        assert!(before_move(&game, 0).is_err());
        assert!(before_move(&game, game.moves.len() + 1).is_err());
        assert!(replay_to_ply(&game, usize::MAX).is_err());
        let first = replay_to_ply(&game, 1).unwrap();
        game.moves[1].color = game.moves[0].color;
        assert!(before_move(&game, 2).is_err());
        let mut state = game.start.to_state().unwrap();
        let error = replay_moves(&mut state, &game.game_id, &game.moves[..2]).unwrap_err();
        assert!(error.contains("color mismatch") && error.contains(&game.game_id));
        assert_eq!(state.hash(), first.hash());
        assert_eq!(state.get_move_history(), first.get_move_history());
    }
}
