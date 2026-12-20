//! JSON-friendly session views and commands for the HTTP / GUI layer.
use crate::debug_tool::DebugTool;
use crate::game_history::{GameHistory, MoveRecord};
use crate::game_state::Move;
use crate::piece::Color;
use crate::position::Position;
use crate::training::eval_trace::{GameTrace, DEFAULT_EVAL_CLIP, DEFAULT_OUT_DIR};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PieceDto {
    pub file: u8,
    pub rank: u8,
    pub color: String,
    pub piece_type: String,
    pub symbol: String,
    /// Display symbol of the type this piece promotes to, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promotion_symbol: Option<String>,
    pub promoted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveDto {
    pub index: usize,
    pub from_file: u8,
    pub from_rank: u8,
    pub to_file: u8,
    pub to_rank: u8,
    pub promoted: bool,
    pub label: String,
    /// First landing of a two-step move, in shogi coordinates. Absent for direct moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via_file: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via_rank: Option<u8>,
}

/// One ply's recorded AB telemetry from a saved game (black-absolute scores).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedMoveEval {
    /// 1-based ply index of this move in the effective timeline.
    pub ply: usize,
    pub side: String,
    pub label: String,
    /// All landings including the origin, in one-based shogi coordinates.
    #[serde(default)]
    pub path: Vec<(u8, u8)>,
    #[serde(default)]
    pub promoted: bool,
    /// Pre-move type, resolved while building the complete game record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece_type: Option<String>,
    pub eval: Option<i32>,
    pub static_eval: Option<i32>,
    pub nodes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecordedEvals {
    /// Move that produced the current position (`None` at ply 0).
    pub last: Option<RecordedMoveEval>,
    /// Next move still ahead in the game (`None` at the end).
    pub next: Option<RecordedMoveEval>,
}

/// One sample on the eval chart (black-absolute; positive = Black better).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalPointDto {
    pub ply: usize,
    pub eval: f32,
    /// Agent that produced a recorded score; absent for a single-model eval trace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// Present for eval-trace samples (`true` = quiet / non-loud ply).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<bool>,
}

/// Eval trajectory for the loaded game (recorded AB scores or offline eval-trace).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalSeriesDto {
    /// `"recorded"` (per-move AB) or `"eval_trace"` (offline scan).
    pub source: String,
    pub game_id: String,
    pub points: Vec<EvalPointDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub focus_plies: Vec<usize>,
}

impl EvalSeriesDto {
    /// Prefer search `eval`, else `static_eval`. Plotted at ply = move index + 1
    /// (position after the move). Soft-clipped so mate-ish scores don't crush the chart.
    pub fn from_recorded_moves(moves: &[MoveRecord], game_id: &str) -> Option<Self> {
        let cap = DEFAULT_EVAL_CLIP;
        let points: Vec<EvalPointDto> = moves
            .iter()
            .enumerate()
            .filter_map(|(i, mv)| {
                mv.eval.or(mv.static_eval).map(|score| {
                    let v = (score as f32).clamp(-cap, cap);
                    EvalPointDto {
                        ply: i + 1,
                        eval: v,
                        side: Some(color_name(mv.color)),
                        quiet: None,
                    }
                })
            })
            .collect();
        if points.is_empty() {
            return None;
        }
        Some(Self {
            source: "recorded".into(),
            game_id: game_id.to_string(),
            points,
            focus_plies: Vec::new(),
        })
    }

    pub fn from_eval_trace_file(game_id: &str) -> Option<Self> {
        let path = Path::new(DEFAULT_OUT_DIR).join(format!("{game_id}.json"));
        if !path.is_file() {
            return None;
        }
        let text = fs::read_to_string(&path).ok()?;
        let trace: GameTrace = serde_json::from_str(&text).ok()?;
        if trace.points.is_empty() {
            return None;
        }
        Some(Self {
            source: "eval_trace".into(),
            game_id: trace.game_id,
            points: trace
                .points
                .iter()
                .map(|p| EvalPointDto {
                    ply: p.ply,
                    eval: p.eval_clipped,
                    side: None,
                    quiet: Some(p.quiet),
                })
                .collect(),
            focus_plies: trace.focus_plies,
        })
    }

    /// Recorded move evals win when present; otherwise companion eval-trace JSON.
    pub fn resolve_for_game(moves: &[MoveRecord], game_id: &str) -> Option<Self> {
        Self::from_recorded_moves(moves, game_id).or_else(|| Self::from_eval_trace_file(game_id))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSnapshot {
    pub cursor: usize,
    pub timeline_len: usize,
    pub turn: String,
    pub pieces: Vec<PieceDto>,
    pub black_in_check: bool,
    pub white_in_check: bool,
    pub winner: Option<String>,
    pub draw: Option<String>,
    pub legal_move_count: usize,
    pub status_text: String,
    #[serde(default)]
    pub recorded: RecordedEvals,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub ok: bool,
    pub message: String,
    pub snapshot: SessionSnapshot,
    pub moves: Option<Vec<MoveDto>>,
    /// Hydrate the whole record on state/load only. Navigation includes the
    /// adjacent moves in snapshot.recorded and live play supplies the new tip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_record: Option<Vec<RecordedMoveEval>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<crate::search::SearchInfo>,
    /// Always serialized (including `null`) so the GUI can clear a prior chart on load/new.
    #[serde(default)]
    pub eval_series: Option<EvalSeriesDto>,
}

fn color_name(c: Color) -> String {
    match c {
        Color::Black => "Black".to_string(),
        Color::White => "White".to_string(),
    }
}

impl DebugTool {
    pub fn snapshot(&self) -> SessionSnapshot {
        let board = self.game_state_ref().get_board();
        let mut pieces = Vec::new();
        for color in [Color::Black, Color::White] {
            for piece in board.pieces_by_color(color) {
                pieces.push(PieceDto {
                    file: Self::to_shogi_file(piece.position.file()),
                    rank: Self::to_shogi_rank(piece.position.rank()),
                    color: color_name(piece.color),
                    piece_type: format!("{:?}", piece.piece_type),
                    symbol: piece.base_symbol().to_string(),
                    promotion_symbol: piece
                        .piece_type
                        .promotes_to()
                        .map(|kind| kind.display_symbol().to_string()),
                    promoted: piece.is_promoted,
                });
            }
        }

        let black_in_check = self.check_color(Color::Black);
        let white_in_check = self.check_color(Color::White);
        let legal_move_count = self.game_state_ref().generate_legal_moves().len();
        let winner = self.game_state_ref().get_winner().map(color_name);
        let draw = if self.game_state_ref().is_draw_by_progress_rule() {
            Some("100-move rule".to_string())
        } else if self.game_state_ref().is_draw_by_fivefold_repetition() {
            Some("fivefold repetition".to_string())
        } else if self.game_state_ref().is_draw_by_insufficient_material() {
            Some("insufficient material".to_string())
        } else {
            None
        };

        SessionSnapshot {
            cursor: self.cursor_ply(),
            timeline_len: self.timeline_length(),
            turn: color_name(self.game_state_ref().get_current_turn()),
            pieces,
            black_in_check,
            white_in_check,
            winner,
            draw,
            legal_move_count,
            status_text: self.status_summary_with(black_in_check, white_in_check, legal_move_count),
            recorded: self.recorded_evals(),
        }
    }

    fn recorded_from_move(record: &MoveRecord, ply: usize, mv: Option<&Move>) -> RecordedMoveEval {
        let square = |pos: Position| {
            (
                Self::to_shogi_file(pos.file()),
                Self::to_shogi_rank(pos.rank()),
            )
        };
        let mut path = Vec::new();
        let label = if let Some(mv) = mv {
            if let Some(route) = mv.free_eagle_path() {
                path.extend(route.iter().copied().map(square));
            } else {
                path.push(square(mv.from));
                path.extend(mv.intermediate().map(square));
                path.push(square(mv.to));
            }
            Self::format_move_public(mv)
        } else {
            format!(
                "{},{} -> {},{}",
                record.from_file, record.from_rank, record.to_file, record.to_rank
            )
        };
        RecordedMoveEval {
            ply,
            side: color_name(record.color),
            label,
            path,
            promoted: record.promoted,
            piece_type: None,
            eval: record.eval,
            static_eval: record.static_eval,
            nodes: record.nodes,
        }
    }

    fn move_record(&self) -> Vec<RecordedMoveEval> {
        // Identify movers on an independent board, including setup games and
        // promoted pieces. An invalid historical move must not break loading
        // the playable prefix or attach guessed names to later moves.
        if self.timeline_length() == 0 {
            return Vec::new();
        }
        let mut replay = Some(self.initial_state());
        let mut rows = Vec::with_capacity(self.timeline_length());
        for index in 0..self.timeline_length() {
            let Some(record) = self.effective_move_at(index) else {
                break;
            };
            let mv = GameHistory::record_to_move(record).ok();
            let mut row = Self::recorded_from_move(record, index + 1, mv.as_ref());
            if let (Some(state), Some(mv)) = (&mut replay, mv) {
                row.piece_type = state
                    .get_board()
                    .get_piece(mv.from)
                    .map(|piece| format!("{:?}", piece.piece_type));
                state.set_current_turn(record.color);
                state.make_move(mv);
                if state.get_current_turn() == record.color {
                    replay = None;
                }
            } else {
                replay = None;
            }
            rows.push(row);
        }
        rows
    }

    pub fn recorded_evals(&self) -> RecordedEvals {
        let cursor = self.cursor_ply();
        let row = |index| {
            let record = self.effective_move_at(index)?;
            let mv = GameHistory::record_to_move(record).ok();
            Some(Self::recorded_from_move(record, index + 1, mv.as_ref()))
        };
        RecordedEvals {
            last: cursor.checked_sub(1).and_then(row),
            next: row(cursor),
        }
    }

    pub fn legal_moves_dto(&self, from: Option<(u8, u8)>) -> Result<Vec<MoveDto>, String> {
        let moves = if let Some((sf, sr)) = from {
            let pos = self.parse_shogi_position(sf, sr)?;
            if let Some(piece) = self.game_state_ref().get_board().get_piece(pos) {
                if piece.color == self.game_state_ref().get_current_turn() {
                    self.game_state_ref()
                        .generate_legal_moves_for_pieces(&[piece])
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            self.game_state_ref().generate_legal_moves()
        };

        Ok(moves
            .into_iter()
            .enumerate()
            .map(|(index, mv)| {
                let via = mv.intermediate().map(|pos| {
                    (
                        Self::to_shogi_file(pos.file()),
                        Self::to_shogi_rank(pos.rank()),
                    )
                });
                MoveDto {
                    index,
                    from_file: Self::to_shogi_file(mv.from.file()),
                    from_rank: Self::to_shogi_rank(mv.from.rank()),
                    to_file: Self::to_shogi_file(mv.to.file()),
                    to_rank: Self::to_shogi_rank(mv.to.rank()),
                    promoted: mv.promoted,
                    label: Self::format_move_public(&mv),
                    via_file: via.map(|v| v.0),
                    via_rank: via.map(|v| v.1),
                }
            })
            .collect())
    }

    pub fn apply_human_move(
        &mut self,
        (from_file, from_rank): (u8, u8),
        (to_file, to_rank): (u8, u8),
        promote: Option<bool>,
        path_index: Option<usize>,
        via: Option<(u8, u8)>,
        direct: bool,
    ) -> Result<String, String> {
        let from = self.parse_shogi_position(from_file, from_rank)?;
        let to = self.parse_shogi_position(to_file, to_rank)?;
        let via = match via {
            Some((file, rank)) => Some(self.parse_shogi_position(file, rank)?),
            None => None,
        };
        let matches = self.find_matching_moves_pub(from, to, promote, via, direct);
        if matches.is_empty() {
            return Err("No legal move matches those squares".to_string());
        }
        let chosen = if matches.len() == 1 {
            matches[0].clone()
        } else if let Some(i) = path_index {
            matches
                .get(i)
                .cloned()
                .ok_or_else(|| format!("Path index {} out of range", i))?
        } else {
            let mut msg = format!("{} matching moves; pass path_index:\n", matches.len());
            for (i, mv) in matches.iter().enumerate() {
                msg.push_str(&format!("  [{}] {}\n", i, Self::format_move_public(mv)));
            }
            return Err(msg);
        };
        self.apply_live_move_pub(chosen)
    }

    pub fn suggest_agent(&self, name: &str) -> Result<String, String> {
        self.suggest_agent_with_options(name, &crate::player::AgentOptions::default())
            .map(|(msg, _)| msg)
    }

    pub fn suggest_agent_with_options(
        &self,
        name: &str,
        opts: &crate::player::AgentOptions,
    ) -> Result<(String, Option<crate::search::SearchInfo>), String> {
        if matches!(name, "ab" | "search") {
            let player = crate::alphabeta_player::AlphaBetaPlayer::from_options(opts);
            let info = player.search_info(self.game_state_ref());
            let msg = match &info.best_move {
                Some(label) => format!(
                    "ab suggests: {} (eval {} → search {}, nodes {})",
                    label, info.static_eval, info.score, info.nodes
                ),
                None => "ab has no legal moves".to_string(),
            };
            return Ok((msg, Some(info)));
        }

        let player = crate::player::player_by_name_with_options(name, opts)?;
        match player.choose_move(self.game_state_ref()) {
            Some(mv) => Ok((
                format!(
                    "{} suggests: {}",
                    player.name(),
                    Self::format_move_public(&mv)
                ),
                None,
            )),
            None => Ok((format!("{} has no legal moves", player.name()), None)),
        }
    }

    pub fn play_agent(&mut self, name: &str) -> Result<String, String> {
        self.play_agent_with_options(name, &crate::player::AgentOptions::default())
            .map(|(msg, _)| msg)
    }

    pub fn play_agent_with_options(
        &mut self,
        name: &str,
        opts: &crate::player::AgentOptions,
    ) -> Result<(String, Option<crate::search::SearchInfo>), String> {
        if matches!(name, "ab" | "search") {
            let player = crate::alphabeta_player::AlphaBetaPlayer::from_options(opts);
            let side = match self.game_state_ref().get_current_turn() {
                Color::Black => "Black",
                Color::White => "White",
            };
            let result = player.analyze(self.game_state_ref());
            let info = crate::search::search_info_for_display(
                "ab",
                side,
                self.game_state_ref(),
                player.config().depth,
                &result,
            );
            let Some(mv) = result.best_move else {
                return Err("ab has no legal moves".to_string());
            };
            let msg = self.apply_live_move_pub(mv)?;
            let msg = format!(
                "ab: {} (eval {} → search {}, nodes {})",
                msg, info.static_eval, info.score, info.nodes
            );
            return Ok((msg, Some(info)));
        }

        let player = crate::player::player_by_name_with_options(name, opts)?;
        let pname = player.name().to_string();
        match player.choose_move(self.game_state_ref()) {
            Some(mv) => {
                let msg = self.apply_live_move_pub(mv)?;
                Ok((format!("{}: {}", pname, msg), None))
            }
            None => Err(format!("{} has no legal moves", pname)),
        }
    }

    pub fn ok_result_with_record(&self, message: impl Into<String>) -> CommandResult {
        CommandResult {
            move_record: Some(self.move_record()),
            ..self.ok_result(message)
        }
    }

    pub fn ok_result(&self, message: impl Into<String>) -> CommandResult {
        CommandResult {
            ok: true,
            message: message.into(),
            snapshot: self.snapshot(),
            moves: None,
            search: None,
            move_record: None,
            eval_series: self.eval_series(),
        }
    }

    pub fn ok_result_with_search(
        &self,
        message: impl Into<String>,
        search: crate::search::SearchInfo,
    ) -> CommandResult {
        CommandResult {
            ok: true,
            message: message.into(),
            snapshot: self.snapshot(),
            moves: None,
            search: Some(search),
            move_record: None,
            eval_series: self.eval_series(),
        }
    }

    pub fn ok_result_with_moves(
        &self,
        message: impl Into<String>,
        moves: Vec<MoveDto>,
    ) -> CommandResult {
        CommandResult {
            ok: true,
            message: message.into(),
            snapshot: self.snapshot(),
            moves: Some(moves),
            search: None,
            move_record: None,
            eval_series: self.eval_series(),
        }
    }

    pub fn err_result(&self, message: impl Into<String>) -> CommandResult {
        CommandResult {
            ok: false,
            message: message.into(),
            snapshot: self.snapshot(),
            moves: None,
            search: None,
            move_record: None,
            eval_series: self.eval_series(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_history::{MoveRecord, MoveRecordData};
    use crate::training::record::{AgentSpec, GameRecordV2, GameStart, GameStats, FORMAT_VERSION};

    #[test]
    fn snapshot_exposes_actual_promotion_symbol() {
        let tool = DebugTool::new();
        let snapshot = tool.snapshot();
        let pawn = snapshot
            .pieces
            .iter()
            .find(|p| p.piece_type == "Pawn")
            .unwrap();
        assert_eq!(pawn.symbol, "P");
        assert_eq!(pawn.promotion_symbol.as_deref(), Some("G"));
        let king = snapshot
            .pieces
            .iter()
            .find(|p| p.piece_type == "King")
            .unwrap();
        assert!(king.promotion_symbol.is_none());
    }

    #[test]
    fn snapshot_exposes_recorded_evals_at_cursor() {
        // Legal opening pawn push from a real AB game (internal coords).
        let mv = MoveRecord {
            move_number: 1,
            color: Color::Black,
            from_file: 17,
            from_rank: 9,
            to_file: 17,
            to_rank: 12,
            promoted: false,
            data: MoveRecordData::Standard,
            eval: Some(42),
            static_eval: Some(10),
            nodes: Some(99),
            completed_depth: None,
            selected_depth: None,
            iteration_timings: Vec::new(),
        };
        let v2 = GameRecordV2 {
            format_version: FORMAT_VERSION,
            game_id: "t".into(),
            seed: 0,
            black: AgentSpec::new("ab"),
            white: AgentSpec::new("ab"),
            start: GameStart::Opening,
            moves: vec![mv],
            result: None,
            stats: GameStats::default(),
            timestamp: 0,
            abort_reason: None,
        };
        let mut tool = DebugTool::new();
        tool.load_game_record_v2(v2).unwrap();
        let at0 = tool.recorded_evals();
        assert!(at0.last.is_none());
        assert_eq!(at0.next.as_ref().and_then(|m| m.eval), Some(42));
        tool.forward(1).unwrap();
        let at1 = tool.recorded_evals();
        assert_eq!(at1.last.as_ref().and_then(|m| m.eval), Some(42));
        assert_eq!(at1.last.as_ref().and_then(|m| m.static_eval), Some(10));
        assert!(at1.next.is_none());
        let series = tool.eval_series().expect("series");
        assert_eq!(series.source, "recorded");
        assert_eq!(series.points.len(), 1);
        assert_eq!(series.points[0].eval, 42.0);
    }

    #[test]
    fn complete_record_uses_setup_and_effective_line_without_moving_cursor() {
        let mut game = crate::training::record::load_game_json(include_str!(
            "../tests/fixtures/progress_draw_free_tiger.json"
        ))
        .unwrap();
        for (n, record) in game.moves.iter_mut().enumerate() {
            record.eval = Some(n as i32);
        }
        let mut tool = DebugTool::new();
        tool.load_game_record_v2(game).unwrap();
        tool.goto_move(3).unwrap();
        let result = tool.ok_result_with_record("ok");
        let rows = result.move_record.unwrap();
        assert_eq!(tool.cursor_ply(), 3);
        assert_eq!(rows.len(), 100);
        assert_eq!(rows[0].ply, 1);
        assert_eq!(rows[0].side, "White");
        assert_eq!(rows[0].path, [(2, 13), (17, 28)]);
        assert!(rows.iter().all(|row| row.piece_type.is_some()));
        assert_eq!(rows[2].label, result.snapshot.recorded.last.unwrap().label);
        assert_eq!(rows[3].label, result.snapshot.recorded.next.unwrap().label);
        assert!(serde_json::to_value(tool.ok_result("step"))
            .unwrap()
            .get("move_record")
            .is_none());

        let mv = tool.game_state_ref().generate_legal_moves()[0].clone();
        tool.apply_live_move_pub(mv).unwrap();
        let branched = tool.ok_result_with_record("ok");
        let record = branched.move_record.unwrap();
        assert_eq!(record.len(), 4);
        assert_eq!(record[2].eval, Some(2));
        assert_eq!(record[3].eval, None);
        assert_eq!(branched.eval_series.unwrap().points.len(), 3);
    }

    #[test]
    fn record_keeps_all_landings_and_promotion_in_one_ply() {
        let start = Position::new(4, 5).unwrap();
        let via = Position::new(6, 7).unwrap();
        let end = Position::new(8, 9).unwrap();
        let two = Move::new_two_step_with_promotion(start, via, end, true);
        let eagle = Move::new_free_eagle(start, start, vec![start, via, end, start]);
        for mv in [two, eagle] {
            let record = GameHistory::move_to_record(&mv, Color::White, 1);
            let row = DebugTool::recorded_from_move(&record, 1, Some(&mv));
            assert_eq!(row.promoted, mv.promoted);
            assert_eq!(row.path[..3], [(32, 31), (30, 29), (28, 27)]);
            if mv.is_free_eagle() {
                assert_eq!(row.path[3], (32, 31));
            }
        }
    }

    #[test]
    fn recorded_series_prefers_search_eval() {
        let moves = vec![
            MoveRecord {
                move_number: 1,
                color: Color::White,
                from_file: 0,
                from_rank: 0,
                to_file: 0,
                to_rank: 1,
                promoted: false,
                data: MoveRecordData::Standard,
                eval: Some(100),
                static_eval: Some(50),
                nodes: None,
                completed_depth: None,
                selected_depth: None,
                iteration_timings: Vec::new(),
            },
            MoveRecord {
                move_number: 2,
                color: Color::Black,
                from_file: 0,
                from_rank: 1,
                to_file: 0,
                to_rank: 2,
                promoted: false,
                data: MoveRecordData::Standard,
                eval: None,
                static_eval: Some(20),
                nodes: None,
                completed_depth: None,
                selected_depth: None,
                iteration_timings: Vec::new(),
            },
        ];
        let s = EvalSeriesDto::from_recorded_moves(&moves, "g1").unwrap();
        assert_eq!(s.source, "recorded");
        assert_eq!(s.points.len(), 2);
        assert_eq!(s.points[0].ply, 1);
        assert_eq!(s.points[0].eval, 100.0);
        assert_eq!(s.points[0].side.as_deref(), Some("White"));
        assert_eq!(s.points[1].ply, 2);
        assert_eq!(s.points[1].eval, 20.0);
        assert_eq!(s.points[1].side.as_deref(), Some("Black"));
    }

    #[test]
    fn recorded_series_empty_without_scores() {
        let moves = vec![MoveRecord {
            move_number: 1,
            color: Color::Black,
            from_file: 0,
            from_rank: 0,
            to_file: 0,
            to_rank: 1,
            promoted: false,
            data: MoveRecordData::Standard,
            eval: None,
            static_eval: None,
            nodes: None,
            completed_depth: None,
            selected_depth: None,
            iteration_timings: Vec::new(),
        }];
        assert!(EvalSeriesDto::from_recorded_moves(&moves, "g1").is_none());
    }
}
