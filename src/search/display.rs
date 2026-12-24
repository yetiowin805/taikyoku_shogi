//! Display-only search labels, board routes and API responses.
use super::{same_root_move, SearchResult, MAX_TREE_ROOT_CHILDREN};
use crate::eval::{evaluate_with_ply, EvalWeights};
use crate::game_state::{GameState, Move};
use crate::piece::Piece;
use crate::position::Position;
use serde::{Deserialize, Serialize};

/// One root candidate after search (STM perspective).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootMoveInfo {
    pub label: String,
    pub score: i32,
    pub best: bool,
    pub mv: MoveCoordinates,
}

/// Board-space coordinates for drawing a search move in the GUI.
///
/// The engine stores zero-based array coordinates; the HTTP workbench uses
/// one-based shogi coordinates (file 1 is the right edge of the board).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MoveCoordinates {
    pub from_file: u8,
    pub from_rank: u8,
    pub to_file: u8,
    pub to_rank: u8,
    pub promoted: bool,
    /// First landing of a two-step move. Absent for a direct move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via_file: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via_rank: Option<u8>,
    /// Full Free Eagle route in board coordinates, including the origin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<(u8, u8)>,
}

/// Compact node for GUI tree visualization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchTreeNode {
    pub label: String,
    pub score: Option<i32>,
    pub static_eval: Option<i32>,
    pub best: bool,
    pub cutoff: bool,
    pub children: Vec<SearchTreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchInfo {
    pub agent: String,
    /// Side that performed this search (Black / White).
    pub side: String,
    /// Deepest fully completed iterative-deepening iteration.
    pub depth: u32,
    /// Depth ceiling requested by the caller.
    pub requested_depth: u32,
    /// Present when a verified deeper root line was selected from an incomplete iteration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_depth: Option<u32>,
    pub nodes: u64,
    /// Static eval before the move (side-to-move perspective).
    pub static_eval: i32,
    /// Search score of the chosen move (STM perspective).
    pub score: i32,
    pub best_move: Option<String>,
    pub best_move_coords: Option<MoveCoordinates>,
    /// Root candidates, best first, capped for display.
    pub root_moves: Vec<RootMoveInfo>,
    pub tree: SearchTreeNode,
}

pub(super) struct LazyMoveLabel {
    piece: Option<Piece>,
    from: Position,
    to: Position,
    promoted: bool,
}

impl LazyMoveLabel {
    pub(super) fn new(state: &GameState, mv: &Move) -> Self {
        Self {
            piece: state.get_board().get_piece(mv.from),
            from: mv.from,
            to: mv.to,
            promoted: mv.promoted,
        }
    }

    pub(super) fn format(&self) -> String {
        move_label_parts(self.piece.as_ref(), self.from, self.to, self.promoted)
    }
}

pub(super) fn move_label(state: &GameState, mv: &Move) -> String {
    move_label_parts(
        state.get_board().get_piece(mv.from).as_ref(),
        mv.from,
        mv.to,
        mv.promoted,
    )
}

fn move_label_parts(piece: Option<&Piece>, from: Position, to: Position, promoted: bool) -> String {
    let sym = piece
        .map(|p| {
            let s = p.base_symbol();
            if p.is_promoted {
                format!("+{}", s)
            } else {
                s.to_string()
            }
        })
        .unwrap_or_else(|| "?".into());
    let promo = if promoted { "+" } else { "" };
    format!(
        "{} {},{}→{},{}{}",
        sym,
        36 - from.file(),
        36 - from.rank(),
        36 - to.file(),
        36 - to.rank(),
        promo
    )
}

fn move_coordinates(mv: &Move) -> MoveCoordinates {
    let via = mv
        .intermediate()
        .map(|pos| (36 - pos.file(), 36 - pos.rank()));
    MoveCoordinates {
        from_file: 36 - mv.from.file(),
        from_rank: 36 - mv.from.rank(),
        to_file: 36 - mv.to.file(),
        to_rank: 36 - mv.to.rank(),
        promoted: mv.promoted,
        via_file: via.map(|v| v.0),
        via_rank: via.map(|v| v.1),
        path: mv
            .free_eagle_path()
            .unwrap_or_default()
            .iter()
            .map(|p| (36 - p.file(), 36 - p.rank()))
            .collect(),
    }
}

pub(super) fn display_root(
    state: &GameState,
    best_move: &Move,
    root_lines: &[(Move, i32)],
) -> (String, Vec<RootMoveInfo>, Vec<SearchTreeNode>) {
    let best_move_label = move_label(state, best_move);
    let root_moves: Vec<RootMoveInfo> = root_lines
        .iter()
        .take(MAX_TREE_ROOT_CHILDREN)
        .map(|(mv, candidate_score)| RootMoveInfo {
            label: move_label(state, mv),
            score: *candidate_score,
            best: same_root_move(mv, best_move),
            mv: move_coordinates(mv),
        })
        .collect();
    let tree_children = root_moves
        .iter()
        .map(|candidate| SearchTreeNode {
            label: candidate.label.clone(),
            score: Some(candidate.score),
            static_eval: None,
            best: candidate.best,
            cutoff: false,
            children: vec![],
        })
        .collect();
    (best_move_label, root_moves, tree_children)
}

struct RootView<'a> {
    depth: u32,
    selected_depth: Option<u32>,
    score: i32,
    static_eval: i32,
    best_move: &'a Move,
    nodes: u64,
    root_lines: &'a [(Move, i32)],
    complete: bool,
}

impl RootView<'_> {
    fn info(self, agent: &str, side: &str, state: &GameState, requested_depth: u32) -> SearchInfo {
        let (best_move_label, root_moves, tree_children) =
            display_root(state, self.best_move, self.root_lines);
        SearchInfo {
            agent: agent.to_string(),
            side: side.to_string(),
            depth: self.depth,
            requested_depth,
            selected_depth: self.selected_depth,
            nodes: self.nodes,
            static_eval: self.static_eval,
            score: self.score,
            best_move: Some(best_move_label),
            best_move_coords: Some(move_coordinates(self.best_move)),
            root_moves,
            tree: SearchTreeNode {
                label: "root".into(),
                score: Some(self.score),
                static_eval: self.complete.then_some(self.static_eval),
                best: true,
                cutoff: false,
                children: tree_children,
            },
        }
    }
}

/// Build the live GUI payload for one completed iterative-deepening pass.
/// Reply-tree expansion is deferred until the search ends; root candidates and
/// the best-move arrow are available immediately at every completed depth.
#[allow(clippy::too_many_arguments)] // one field per GUI info column
pub fn search_info_from_iteration(
    agent: &str,
    side: &str,
    state: &GameState,
    weights: &EvalWeights,
    requested_depth: u32,
    depth: u32,
    score: i32,
    best_move: &Move,
    nodes: u64,
    root_lines: &[(Move, i32)],
) -> SearchInfo {
    RootView {
        depth,
        selected_depth: None,
        score,
        static_eval: evaluate_with_ply(state, weights, state.get_move_history().len()),
        best_move,
        nodes,
        root_lines,
        complete: false,
    }
    .info(agent, side, state, requested_depth)
}

/// GUI payload for Play and Suggest. Uses root lines from the main search and
/// does not require a reply-tree trace. `static_eval` is the search's value.
pub fn search_info_for_display(
    agent: &str,
    side: &str,
    state: &GameState,
    requested_depth: u32,
    result: &SearchResult,
) -> SearchInfo {
    let Some(best_move) = result.best_move.as_ref() else {
        return search_info_from_result(agent, side, requested_depth, result);
    };
    RootView {
        depth: result.completed_depth,
        selected_depth: result.partial_root_depth,
        score: result.score,
        static_eval: result.static_eval,
        best_move,
        nodes: result.nodes,
        root_lines: &result.root_lines,
        complete: true,
    }
    .info(agent, side, state, requested_depth)
}

/// Convert a search result into a GUI/API payload.
pub fn search_info_from_result(
    agent: &str,
    side: &str,
    depth: u32,
    result: &SearchResult,
) -> SearchInfo {
    let best_move_coords = result.best_move.as_ref().map(move_coordinates);
    let best_move = result
        .tree
        .children
        .iter()
        .find(|c| c.best)
        .map(|c| c.label.clone())
        .or_else(|| {
            result.best_move.as_ref().map(|mv| {
                format!(
                    "{},{}→{},{}",
                    36 - mv.from.file(),
                    36 - mv.from.rank(),
                    36 - mv.to.file(),
                    36 - mv.to.rank()
                )
            })
        });

    let root_moves = if result.tree.children.is_empty() {
        result
            .root_lines
            .iter()
            .take(MAX_TREE_ROOT_CHILDREN)
            .map(|(mv, score)| RootMoveInfo {
                label: format!(
                    "{},{}→{},{}",
                    36 - mv.from.file(),
                    36 - mv.from.rank(),
                    36 - mv.to.file(),
                    36 - mv.to.rank()
                ),
                score: *score,
                best: result.best_move.as_ref() == Some(mv),
                mv: move_coordinates(mv),
            })
            .collect()
    } else {
        result
            .tree
            .children
            .iter()
            .zip(result.root_lines.iter())
            .map(|(c, (mv, _))| RootMoveInfo {
                label: c.label.clone(),
                score: c.score.unwrap_or(0),
                best: c.best,
                mv: move_coordinates(mv),
            })
            .collect()
    };

    SearchInfo {
        agent: agent.to_string(),
        side: side.to_string(),
        depth: result.completed_depth,
        requested_depth: depth,
        selected_depth: result.partial_root_depth,
        nodes: result.nodes,
        static_eval: result.static_eval,
        score: result.score,
        best_move,
        best_move_coords,
        root_moves,
        tree: result.tree.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_coordinates_use_gui_shogi_axes() {
        let mv = Move::new_with_promotion(
            Position::new(0, 35).unwrap(),
            Position::new(35, 0).unwrap(),
            true,
        );
        assert_eq!(
            move_coordinates(&mv),
            MoveCoordinates {
                from_file: 36,
                from_rank: 1,
                to_file: 1,
                to_rank: 36,
                promoted: true,
                via_file: None,
                via_rank: None,
                path: vec![],
            }
        );
    }

    #[test]
    fn move_coordinates_include_two_step_via() {
        let mv = Move::new_two_step(
            Position::new(0, 0).unwrap(),
            Position::new(1, 0).unwrap(),
            Position::new(1, 2).unwrap(),
        );
        let coords = move_coordinates(&mv);
        assert_eq!(coords.via_file, Some(35));
        assert_eq!(coords.via_rank, Some(36));
        assert_eq!(coords.to_file, 35);
        assert_eq!(coords.to_rank, 34);
    }

    #[test]
    fn free_eagle_returns_keep_their_complete_route() {
        let p = |x, y| Position::new(x, y).unwrap();
        let from = p(2, 3);
        let coords = move_coordinates(&Move::new_free_eagle(
            from,
            from,
            vec![from, p(3, 3), p(4, 3), p(3, 3), from],
        ));
        assert_eq!(
            coords.path,
            [(34, 33), (33, 33), (32, 33), (33, 33), (34, 33)]
        );
        let mut old = serde_json::to_value(&coords).unwrap();
        old.as_object_mut().unwrap().remove("path");
        assert!(serde_json::from_value::<MoveCoordinates>(old)
            .unwrap()
            .path
            .is_empty());
    }
}
