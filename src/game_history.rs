use crate::game_state::{GameState, Move, MoveData};
use crate::piece::{Color, Piece};
use crate::position::Position;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRecord {
    pub timestamp: u64,
    pub moves: Vec<MoveRecord>,
    pub result: Option<GameResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MoveRecordData {
    Standard,
    TwoStep {
        intermediate_file: u8,
        intermediate_rank: u8,
    },
    FreeEagle {
        path: Vec<Position>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_depth: Option<u32>,
    /// Present for a verified line chosen from a deeper incomplete root iteration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_depth: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub iteration_timings: Vec<crate::search::IterationTiming>,
    pub move_number: usize,
    pub color: Color,
    pub from_file: u8,
    pub from_rank: u8,
    pub to_file: u8,
    pub to_rank: u8,
    pub promoted: bool,
    pub data: MoveRecordData,
    /// Black-absolute search score for the chosen line (AB games).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eval: Option<i32>,
    /// Black-absolute stand-pat at the root before the move (AB games).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_eval: Option<i32>,
    /// Nodes searched when choosing this move (AB games).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GameResult {
    BlackWins,
    WhiteWins,
    Draw,
}

/// Rank labels shared by self-play and the text game viewer.
pub fn to_japanese_numeral(rank: u8) -> &'static str {
    const LABELS: [&str; 37] = [
        "零",
        "一",
        "二",
        "三",
        "四",
        "五",
        "六",
        "七",
        "八",
        "九",
        "十",
        "十一",
        "十二",
        "十三",
        "十四",
        "十五",
        "十六",
        "十七",
        "十八",
        "十九",
        "二十",
        "二十一",
        "二十二",
        "二十三",
        "二十四",
        "二十五",
        "二十六",
        "二十七",
        "二十八",
        "二十九",
        "三十",
        "三十一",
        "三十二",
        "三十三",
        "三十四",
        "三十五",
        "三十六",
    ];
    LABELS.get(usize::from(rank)).copied().unwrap_or("?")
}

pub struct GameHistory {
    current_game: Option<GameRecord>,
    games_dir: String,
}

impl GameHistory {
    pub fn new(games_dir: &str) -> GameHistory {
        // Create games directory if it doesn't exist
        if !Path::new(games_dir).exists() {
            fs::create_dir_all(games_dir).expect("Failed to create games directory");
        }

        GameHistory {
            current_game: None,
            games_dir: games_dir.to_string(),
        }
    }

    /// Start recording a new game
    pub fn start_game(&mut self) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        self.current_game = Some(GameRecord {
            timestamp,
            moves: Vec::new(),
            result: None,
        });
    }

    /// Record a move
    pub fn record_move(
        &mut self,
        mv: &Move,
        color: Color,
        move_number: usize,
        promoted: bool,
        intermediate: Option<Position>,
    ) {
        let Some(game) = &mut self.current_game else {
            return;
        };
        let mut record = Self::move_to_record(mv, color, move_number);
        // Older callers provide promotion and the intermediate square separately.
        // A path already encoded on the move takes precedence.
        record.promoted = promoted;
        if let (MoveData::Standard, Some(via)) = (&mv.data, intermediate) {
            record.data = MoveRecordData::TwoStep {
                intermediate_file: via.file(),
                intermediate_rank: via.rank(),
            };
        }
        game.moves.push(record);
    }

    /// End the game on a successful save. Keep the recording for a retry on error.
    pub fn end_game(&mut self, result: GameResult) -> Result<String, String> {
        let mut game = self
            .current_game
            .take()
            .ok_or_else(|| "No game in progress".to_string())?;
        game.result = Some(result);
        let saved = self.save_game(&game, None);
        if saved.is_err() {
            self.current_game = Some(game);
        }
        saved
    }

    /// Save an arbitrary game record (e.g. a branched debug session).
    /// If `filename` is None, uses `game_<timestamp>.json` under the games directory.
    pub fn save_game(&self, game: &GameRecord, filename: Option<&str>) -> Result<String, String> {
        let path = match filename {
            Some(name) => {
                let name = name.strip_prefix("games/").unwrap_or(name);
                format!("{}/{}", self.games_dir, name)
            }
            None => {
                let timestamp = if game.timestamp > 0 {
                    game.timestamp
                } else {
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs()
                };
                format!("{}/game_{}.json", self.games_dir, timestamp)
            }
        };

        let json = serde_json::to_vec_pretty(game)
            .map_err(|e| format!("Failed to serialize game: {}", e))?;

        crate::training::durable::write(Path::new(&path), &json, false)?;

        Ok(path)
    }

    /// Convert a live Move into a MoveRecord for persistence
    pub fn move_to_record(mv: &Move, color: Color, move_number: usize) -> MoveRecord {
        let data = match &mv.data {
            MoveData::Standard => MoveRecordData::Standard,
            MoveData::TwoStep { intermediate } => MoveRecordData::TwoStep {
                intermediate_file: intermediate.file(),
                intermediate_rank: intermediate.rank(),
            },
            MoveData::FreeEagle { path } => MoveRecordData::FreeEagle {
                path: path.to_vec(),
            },
        };

        MoveRecord {
            move_number,
            color,
            from_file: mv.from.file(),
            from_rank: mv.from.rank(),
            to_file: mv.to.file(),
            to_rank: mv.to.rank(),
            promoted: mv.promoted,
            data,
            eval: None,
            static_eval: None,
            nodes: None,
            completed_depth: None,
            selected_depth: None,
            iteration_timings: Vec::new(),
        }
    }

    /// Like [`Self::move_to_record`], attaching optional AB search telemetry.
    pub fn move_to_record_with_eval(
        mv: &Move,
        color: Color,
        move_number: usize,
        eval: Option<i32>,
        static_eval: Option<i32>,
        nodes: Option<u64>,
    ) -> MoveRecord {
        let mut rec = Self::move_to_record(mv, color, move_number);
        rec.eval = eval;
        rec.static_eval = static_eval;
        rec.nodes = nodes;
        rec
    }

    /// Convert a MoveRecord back into a live Move
    pub fn record_to_move(mv: &MoveRecord) -> Result<Move, String> {
        let from = Position::new(mv.from_file, mv.from_rank).ok_or_else(|| {
            format!(
                "Invalid from position: ({}, {})",
                mv.from_file, mv.from_rank
            )
        })?;
        let to = Position::new(mv.to_file, mv.to_rank)
            .ok_or_else(|| format!("Invalid to position: ({}, {})", mv.to_file, mv.to_rank))?;

        Ok(match &mv.data {
            MoveRecordData::Standard => Move::new_with_promotion(from, to, mv.promoted),
            MoveRecordData::TwoStep {
                intermediate_file,
                intermediate_rank,
            } => {
                let intermediate = Position::new(*intermediate_file, *intermediate_rank)
                    .ok_or_else(|| {
                        format!(
                            "Invalid intermediate position: ({}, {})",
                            intermediate_file, intermediate_rank
                        )
                    })?;
                Move::new_two_step_with_promotion(from, intermediate, to, mv.promoted)
            }
            MoveRecordData::FreeEagle { path } => {
                let mut move_obj = Move::new_free_eagle(from, to, path.clone());
                move_obj.promoted = mv.promoted;
                move_obj
            }
        })
    }

    /// Inspect a recorded move against its parent position, then play it with
    /// normal legality, history and draw handling. Return the inspection only
    /// after a successful move. A direct move returns no intermediate square,
    /// so the change of turn is the success signal.
    pub fn replay_record<T>(
        state: &mut GameState,
        game_id: &str,
        record: &MoveRecord,
        inspect: impl FnOnce(&GameState, &Move) -> T,
    ) -> Result<T, String> {
        let at = || format!("move {} in game {game_id}", record.move_number);
        let turn = state.get_current_turn();
        if record.color != turn {
            return Err(format!(
                "replay color mismatch at {}: expected {turn:?}, got {:?}",
                at(),
                record.color
            ));
        }
        let mv = Self::record_to_move(record).map_err(|e| format!("{}: {e}", at()))?;
        let result = inspect(state, &mv);
        state.make_move(mv);
        if state.get_current_turn() == turn {
            return Err(format!("replay failed at {}", at()));
        }
        Ok(result)
    }

    /// List JSON games under the primary directory (relative paths, recursive).
    pub fn list_games(&self) -> Result<Vec<String>, String> {
        Self::list_game_rel_paths(&self.games_dir, false)
    }

    /// List loadable games with directory prefixes (recursive under known roots).
    ///
    /// Roots: legacy `games/`, `data/raw/games/` (all nested `.json` except metadata),
    /// and `data/raw/tourney/` (`slot*.json` only).
    pub fn list_games_all(&self) -> Result<Vec<String>, String> {
        let mut games = Vec::new();
        for (dir, slots_only) in [
            (self.games_dir.as_str(), false),
            ("data/raw/games", false),
            ("data/raw/tourney", true),
        ] {
            let root = Path::new(dir);
            if root.is_dir() {
                Self::walk_game_json(None, root, slots_only, &mut games)?;
            }
        }
        games.sort_unstable_by(|a, b| b.cmp(a));
        Ok(games)
    }

    /// Relative paths of game JSON files under `dir` (recursive).
    ///
    /// When `tourney_slots_only`, only `slot*.json` are included (skips state/elo/…).
    pub fn list_game_rel_paths(dir: &str, tourney_slots_only: bool) -> Result<Vec<String>, String> {
        let root = Path::new(dir);
        if !root.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        Self::walk_game_json(Some(root), root, tourney_slots_only, &mut out)?;
        out.sort_unstable_by(|a, b| b.cmp(a));
        Ok(out)
    }

    fn walk_game_json(
        relative_to: Option<&Path>,
        dir: &Path,
        tourney_slots_only: bool,
        out: &mut Vec<String>,
    ) -> Result<(), String> {
        let entries = fs::read_dir(dir)
            .map_err(|e| format!("Failed to read games directory {}: {}", dir.display(), e))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("Failed to read directory entry: {}", e))?;
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("Failed to inspect {}: {e}", path.display()))?;
            if kind.is_dir() {
                Self::walk_game_json(relative_to, &path, tourney_slots_only, out)?;
                continue;
            }
            // Allow links to individual game files, but never recurse through
            // a directory symlink (which can point back to an ancestor).
            if !Self::is_listable_game_json(&path, tourney_slots_only)
                || !(kind.is_file() || (kind.is_symlink() && path.is_file()))
            {
                continue;
            }
            let rel = relative_to
                .and_then(|root| path.strip_prefix(root).ok())
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
        Ok(())
    }

    fn is_listable_game_json(path: &Path, tourney_slots_only: bool) -> bool {
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            return false;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        // Tourney / training metadata that is not a GameRecord.
        const SKIP: &[&str] = &[
            "state.json",
            "elo.json",
            "ratings.json",
            "manifest.json",
            "grid.json",
            "samples.json",
            "status.json",
        ];
        if SKIP.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            return false;
        }
        if tourney_slots_only {
            return name.starts_with("slot") && name.ends_with(".json");
        }
        true
    }

    /// Resolve library paths and bare names under the configured games root.
    /// Other explicit paths (including tournament slots) are relative to the
    /// working directory or absolute as supplied.
    pub fn resolve_game_path(&self, filename: &str) -> std::path::PathBuf {
        let root = Path::new(&self.games_dir);
        if let Some(relative) = filename.strip_prefix("games/") {
            return root.join(relative.trim_start_matches('/'));
        }
        let path = Path::new(filename);
        if path.is_absolute() || filename.contains('/') {
            path.to_path_buf()
        } else {
            root.join(path)
        }
    }

    /// Load a legacy v1 game by filename (extra JSON fields ignored by serde).
    pub fn load_game(&self, filename: &str) -> Result<GameRecord, String> {
        let (_, contents) = self.read_game_file(filename)?;
        let game: GameRecord = serde_json::from_str(&contents)
            .map_err(|e| format!("Failed to parse game file: {}", e))?;
        for (index, record) in game.moves.iter().enumerate() {
            Self::record_to_move(record)
                .map_err(|error| format!("Invalid move record {}: {error}", index + 1))?;
        }

        Ok(game)
    }

    /// Load raw JSON from a game path (v1 or v2).
    pub fn read_game_file(&self, filename: &str) -> Result<(std::path::PathBuf, String), String> {
        let path = self.resolve_game_path(filename);
        let contents = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read game file {}: {}", path.display(), e))?;
        Ok((path, contents))
    }

    /// Format board as a visual string representation
    /// Uses flipped coordinates: files (rightmost=1, leftmost=36), ranks (top=1一, bottom=36三十六)
    pub fn format_board(&self, state: &GameState) -> String {
        let board = state.get_board();
        let mut result = String::new();

        // Header with file numbers (flipped: rightmost is 1, leftmost is 36, showing every 6th for readability)
        for file_display in (1..=36).rev() {
            // Match the exact spacing pattern used in the board
            // Each file column is 3 characters wide
            if file_display % 6 == 1 || file_display == 36 {
                // Show the file number, centered in its 3-character column
                result.push_str(&format!("{:^3}", file_display));
            } else {
                // Empty space for files we don't show
                result.push_str("   ");
            }
            // Add spacing every 6 files (same as board)
            if file_display % 6 == 0 && file_display < 36 {
                result.push(' ');
            }
        }
        result.push('\n');

        // Board rows (top rank is 1一, bottom rank is 36三十六)
        // Iterate from top (rank 35 in 0-indexed = rank 1一 in display) to bottom (rank 0 in 0-indexed = rank 36三十六 in display)
        for rank_display in 1..=36 {
            // rank_display is the displayed rank (1-36, top to bottom)
            // Convert to 0-indexed internal rank: rank 1 (top) -> rank 35, rank 36 (bottom) -> rank 0
            let rank_internal = 36 - rank_display;

            // Files from right (file 1) to left (file 36)
            for file_display in 1..=36 {
                // file_display is the displayed file (1-36, rightmost to leftmost)
                // Convert to 0-indexed internal file: file 1 (rightmost) -> file 35, file 0 (leftmost) -> file 35
                let file_internal = file_display - 1;

                let pos = Position::new(file_internal, rank_internal).unwrap();
                if let Some(piece) = board.get_piece(pos) {
                    let symbol = self.piece_to_symbol(&piece);
                    result.push_str(&symbol);
                } else {
                    result.push_str("...");
                }
                // Add spacing every 6 files for readability
                if file_display % 6 == 0 && file_display < 36 {
                    result.push(' ');
                }
            }
            // Right side rank number with Japanese numeral
            let rank_jp = to_japanese_numeral(rank_display);
            result.push_str(&format!("  {}\n", rank_jp));
        }

        // Footer with file numbers (same as header)
        for file_display in (1..=36).rev() {
            // Match the exact spacing pattern used in the board
            // Each file column is 3 characters wide
            if file_display % 6 == 1 || file_display == 36 {
                // Show the file number, centered in its 3-character column
                result.push_str(&format!("{:^3}", file_display));
            } else {
                // Empty space for files we don't show
                result.push_str("   ");
            }
            // Add spacing every 6 files (same as board)
            if file_display % 6 == 0 && file_display < 36 {
                result.push(' ');
            }
        }
        result.push('\n');

        result
    }

    fn piece_to_symbol(&self, piece: &Piece) -> String {
        // Get the base piece type for display (unpromoted form)
        // For promoted pieces, show what they were before promotion
        // For unpromoted pieces, show the piece type itself
        // Use the base_type() method which uses stored base_piece_type if available
        let display_type = piece.base_type();

        let base = display_type.display_symbol();

        // Use uppercase for Black, lowercase for White
        let symbol = if piece.color == Color::Black {
            base.to_string()
        } else {
            base.to_lowercase()
        };

        // Add "+" at the start if promoted, pad to 3 characters
        if piece.is_promoted {
            format!("+{:<2}", symbol) // + at start, left-align symbol to 2 chars
        } else {
            format!("{:<3}", symbol) // Left-align symbol to 3 chars
        }
    }

    /// Return the last printed move number. Multi-leg moves have one record
    /// but can occupy several consecutive lines in the text viewer.
    fn write_move_lines(
        out: &mut String,
        board: &crate::board::Board,
        mv: &Move,
        number: usize,
        color: Color,
    ) -> usize {
        use std::fmt::Write;
        let piece = board.get_piece(mv.from);
        let symbol = piece.as_ref().map_or("?", Piece::base_symbol);
        let prefix = if piece.is_some_and(|p| p.is_promoted) {
            "+"
        } else {
            ""
        };
        let mut line = |step: usize, from: Position, to: Position, promote: bool| {
            let n = number.saturating_add(step);
            let suffix = if promote { "成" } else { "" };
            writeln!(
                out,
                "{n}. {color:?}: {}{}{prefix}{symbol}{}{}{suffix}",
                36 - to.file(),
                to_japanese_numeral(36 - to.rank()),
                36 - from.file(),
                to_japanese_numeral(36 - from.rank())
            )
            .unwrap();
            n
        };

        if let Some(p) = piece {
            if let Some(via) = mv.intermediate() {
                let config = crate::movement::MovementConfig::for_piece(&p);
                if config.capabilities.iter().any(|cap| {
                    matches!(
                        cap,
                        crate::movement::types::MovementCapability::TwoStep { .. }
                    )
                }) {
                    line(0, mv.from, via, false);
                    return line(1, via, mv.to, mv.promoted);
                }
            } else if let Some(path) = mv.free_eagle_path() {
                // Preserve repeated visits to the same capture or turning square.
                let mut stops = std::collections::HashSet::new();
                let mut previous = None;
                for step in path.windows(2) {
                    let (a, b) = (step[0], step[1]);
                    let direction = (b.file().cmp(&a.file()), b.rank().cmp(&a.rank()));
                    if board.get_piece(b).is_some() || previous.is_some_and(|d| d != direction) {
                        stops.insert(b);
                    }
                    previous = Some(direction);
                }
                if !stops.is_empty() || path.first() == path.last() {
                    stops.insert(mv.to);
                    let steps = path.windows(2).filter(|pair| stops.contains(&pair[1]));
                    let mut last = None;
                    for (i, pair) in steps.enumerate() {
                        last = Some(line(i, pair[0], pair[1], mv.promoted && pair[1] == mv.to));
                    }
                    if let Some(n) = last {
                        return n;
                    }
                }
            }
        }
        line(0, mv.from, mv.to, mv.promoted)
    }

    /// Get a formatted string representation of a game
    pub fn format_game(&self, game: &GameRecord) -> String {
        let mut result = format!("Game from {}\n", game.timestamp);
        result.push_str(&format!("Moves: {}\n", game.moves.len()));

        if let Some(ref game_result) = game.result {
            result.push_str(&format!("Result: {:?}\n", game_result));
        }

        // Show initial board
        result.push_str("\n=== Initial Position ===\n");
        let mut current_state = GameState::new();
        current_state.setup_initial_position();
        result.push_str(&self.format_board(&current_state));

        // Show board after each move (or every N moves for long games)
        let show_every = if game.moves.len() > 50 { 2 } else { 1 };

        result.push_str("\n=== Move list ===\n");
        for (idx, mv) in game.moves.iter().enumerate() {
            let move_obj = match Self::record_to_move(mv) {
                Ok(mv) => mv,
                Err(error) => {
                    result.push_str(&format!(
                        "ERROR: Invalid move record {}: {error}\n",
                        idx + 1
                    ));
                    return result;
                }
            };
            let display_move_number = Self::write_move_lines(
                &mut result,
                current_state.get_board(),
                &move_obj,
                mv.move_number,
                mv.color,
            );

            // Apply move to current state
            let turn_before = current_state.get_current_turn();
            let move_result = current_state.make_move(move_obj);
            let turn_after = current_state.get_current_turn();

            // Check if move succeeded:
            // - Two-step moves return Some(intermediate)
            // - Single moves return None but turn changes
            // - Failed moves return None and turn doesn't change
            let move_succeeded = move_result.is_some() || (turn_before != turn_after);

            if !move_succeeded {
                // Move failed - this shouldn't happen in a valid game, but log it
                result.push_str(&format!(
                    "WARNING: Move {} failed to apply!\n",
                    mv.move_number
                ));
            }

            if (idx + 1) % show_every == 0 || idx == game.moves.len() - 1 {
                result.push_str(&format!("\n=== After move {} ===\n", display_move_number));
                result.push_str(&self.format_board(&current_state));
            }
        }

        result
    }
}

#[cfg(test)]
mod notation_tests {
    use super::*;

    #[test]
    fn text_notation_numbers_steps_and_marks_only_the_final_promotion() {
        use crate::piece::PieceType;
        let mut state = GameState::new();
        let at = |n| Position::new(n, n).unwrap();
        let (from, via, to) = (at(0), at(16), at(26));
        let piece = Piece::new(PieceType::Tengu, Color::Black, from);
        state.place_piece(piece);
        let symbol = piece.base_symbol();
        let mut out = String::new();
        let mv = Move::new_two_step_with_promotion(from, via, to, true);
        assert_eq!(
            GameHistory::write_move_lines(&mut out, state.get_board(), &mv, 4, Color::Black),
            5
        );
        assert_eq!(
            out,
            format!("4. Black: 20二十{symbol}36三十六\n5. Black: 10十{symbol}20二十成\n")
        );

        out.clear();
        state.place_piece(Piece::new(PieceType::FreeEagle, Color::Black, from));
        state.place_piece(Piece::new(PieceType::Pawn, Color::White, via));
        let eagle = Move::new_free_eagle(from, from, vec![from, via, from]);
        assert_eq!(
            GameHistory::write_move_lines(&mut out, state.get_board(), &eagle, 6, Color::Black),
            7
        );
        assert_eq!(out.lines().count(), 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;
    use std::fs;

    #[test]
    fn nested_library_paths_round_trip_through_both_loaders() {
        let temp = TempDir::new();
        let root = temp.path();
        let history = GameHistory::new(root.to_str().unwrap());
        fs::create_dir_all(root.join("folder/sub")).unwrap();
        let game = GameRecord {
            timestamp: 42,
            moves: vec![],
            result: None,
        };
        let name = "games/folder/sub/example.json";
        history.save_game(&game, Some(name)).unwrap();
        let mut listed = Vec::new();
        GameHistory::walk_game_json(None, &root, false, &mut listed).unwrap();
        let (path, _) = history.read_game_file(name).unwrap();
        assert_eq!(listed, [path.display().to_string()]);
        assert_eq!(path, root.join("folder/sub/example.json"));
        assert_eq!(history.load_game(name).unwrap().timestamp, 42);
        for bare in ["file.json", "games/file.json"] {
            assert_eq!(history.resolve_game_path(bare), root.join("file.json"));
        }
        assert_eq!(history.resolve_game_path(path.to_str().unwrap()), path);
        for explicit in [
            "data/raw/tourney/slot1.json",
            "data/raw/games/nested/game.json",
            "./other/game.json",
        ] {
            assert_eq!(history.resolve_game_path(explicit), Path::new(explicit));
        }
    }

    #[test]
    fn malformed_legacy_coordinates_are_rejected_and_format_without_panicking() {
        let temp = TempDir::new();
        let history = GameHistory::new(temp.path().to_str().unwrap());
        let from = Position::new(0, 10).unwrap();
        let to = Position::new(0, 11).unwrap();
        for bad_coordinate in 0..3 {
            let mut record = GameHistory::move_to_record(&Move::new(from, to), Color::Black, 1);
            match bad_coordinate {
                0 => record.from_file = 255,
                1 => record.to_rank = 36,
                _ => {
                    record.data = MoveRecordData::TwoStep {
                        intermediate_file: 36,
                        intermediate_rank: 10,
                    }
                }
            }
            let game = GameRecord {
                timestamp: 0,
                moves: vec![record],
                result: None,
            };
            assert!(history
                .format_game(&game)
                .contains("ERROR: Invalid move record 1:"));
            let path = temp.path().join("malformed.json");
            fs::write(&path, serde_json::to_vec(&game).unwrap()).unwrap();
            assert!(history
                .load_game(path.to_str().unwrap())
                .unwrap_err()
                .contains("Invalid move record 1:"));
        }
        let game = GameRecord {
            timestamp: 0,
            moves: vec![GameHistory::move_to_record(
                &Move::new(from, to),
                Color::Black,
                1,
            )],
            result: None,
        };
        let path = temp.path().join("valid.json");
        fs::write(&path, serde_json::to_vec(&game).unwrap()).unwrap();
        assert!(history.load_game(path.to_str().unwrap()).is_ok());
        assert!(!history.format_game(&game).contains("ERROR:"));
    }

    #[test]
    fn game_listing_orders_nested_paths_and_filters_metadata_and_tournament_slots() {
        let dir = TempDir::new();
        let root = dir.path();
        fs::create_dir_all(root.join("nested/deep")).unwrap();
        for rel in [
            "top.json",
            "nested/deep/slot1.json",
            "nested/state.json",
            "nested/elo.json",
            "nested/ratings.json",
            "nested/other.txt",
        ] {
            fs::write(root.join(rel), "{}").unwrap();
        }
        let list = |slots| GameHistory::list_game_rel_paths(root.to_str().unwrap(), slots).unwrap();
        assert_eq!(list(false), ["top.json", "nested/deep/slot1.json"]);
        assert_eq!(list(true), ["nested/deep/slot1.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn game_walk_skips_directory_cycles_and_broken_links() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new();
        let root = dir.path();
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("game.json"), "{}").unwrap();
        symlink(&root, root.join("sub/back")).unwrap();
        symlink("missing", root.join("broken.json")).unwrap();
        symlink("game.json", root.join("alias.json")).unwrap();
        let paths = GameHistory::list_game_rel_paths(root.to_str().unwrap(), false).unwrap();
        assert_eq!(paths, ["game.json", "alias.json"]);
    }
}
