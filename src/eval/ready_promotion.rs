//! Experiment `development_denial_20261231`: count a promotion that is ready to play.
//!
//! The static score otherwise sees a promotion only once it has happened. Delete this, or its
//! opt-in, when the tournament decides the experiment.
use super::{v10::Trial, EvalWeights};
use crate::{
    attack_utils::adjust_directions_for_color,
    board::Board,
    movement::{
        direction::{Direction, DirectionSet},
        types::PieceTypeSet,
        BlockingMode, MovementCapability, MovementConfig, MovementGenerator,
    },
    piece::{Color, Piece},
    position::Position,
};
use serde::{Deserialize, Serialize};

/// Share of the gain paid for each side's best promotion onto an empty square the enemy does not
/// attack. Credit the piece already has for walking there is taken off.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadyPromotion {
    /// For the side to move, which can play it at once.
    pub mine: f32,
    /// Against the side to move, which may still stop it.
    pub his: f32,
}

impl ReadyPromotion {
    pub(super) fn validate(self) -> Result<(), String> {
        if [self.mine, self.his]
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
        {
            Ok(())
        } else {
            Err("ready_promotion shares must be between 0 and 1".into())
        }
    }

    /// Points for the side to move.
    pub(super) fn score(self, board: &Board, weights: &EvalWeights, stm: Color) -> i32 {
        let Some(trial) = weights.v10 else {
            return 0;
        };
        let side = |share: f32, color| {
            if share > 0. {
                best(share, board, weights, trial, color)
            } else {
                0.
            }
        };
        (side(self.mine, stm) - side(self.his, stm.opposite())).round() as i32
    }
}

fn best(share: f32, board: &Board, weights: &EvalWeights, trial: Trial, color: Color) -> f32 {
    let mut best = 0f32;
    for p in board.loud_promoters(color) {
        let Some(to) = p.piece_type.promotes_to() else {
            continue;
        };
        let gain = weights.piece_value(to) - weights.piece_value(p.piece_type);
        let pay = share * gain - trial.contribution(p, weights) as f32;
        // Nearly every piece stops at one of the first two tests.
        if pay > best
            && crate::search::piece_might_loud_promote(board, p, true)
            && promotes_safely(board, p)
        {
            best = pay;
        }
    }
    best
}

/// Whether `piece` can promote on an empty square that the enemy does not attack. Listing all its
/// moves would cost several times more, because few of them promote.
fn promotes_safely(board: &Board, piece: &Piece) -> bool {
    let ahead = if piece.color == Color::Black { 1 } else { -1 };
    let landings = Landings {
        board,
        enemy: piece.color.opposite(),
        ahead,
        anywhere: ranks_to_zone(piece.position, ahead) <= 0,
    };
    let from = piece.position;
    let turned = |directions| adjust_directions_for_color(directions, piece.color);
    let capabilities = &MovementConfig::for_piece(piece).capabilities;
    capabilities.iter().any(|capability| match capability {
        MovementCapability::Simple {
            directions,
            max_distance,
        } => landings.slide(from, turned(*directions), *max_distance, None),
        MovementCapability::Range {
            directions,
            blocking: BlockingMode::NoJump,
            ..
        } => landings.slide(from, turned(*directions), u8::MAX, None),
        MovementCapability::Range {
            directions,
            blocking: BlockingMode::Capturing,
            cannot_jump_over,
        } => landings.slide(from, turned(*directions), u8::MAX, Some(cannot_jump_over)),
        MovementCapability::Jumping { offsets } => offsets
            .iter()
            .filter_map(|&(df, dr)| from.offset(df * ahead, dr * ahead))
            .any(|to| landings.safe(to)),
        _ => match capability.turning_slide() {
            Some([first, second]) => landings.turning_slide(from, turned(first), turned(second)),
            None => {
                MovementGenerator::generate_targets(piece, board, std::slice::from_ref(capability))
                    .into_iter()
                    .any(|to| landings.safe(to))
            }
        },
    })
}

/// Ranks that a piece must still advance to enter its promotion zone. Not positive inside it.
fn ranks_to_zone(from: Position, ahead: i8) -> i8 {
    if ahead > 0 {
        25 - from.rank() as i8
    } else {
        from.rank() as i8 - 10
    }
}

/// Tests the landings of one piece.
struct Landings<'a> {
    board: &'a Board,
    enemy: Color,
    /// Ranks that a step forward adds.
    ahead: i8,
    /// The piece starts in its promotion zone, so it promotes wherever it lands.
    anywhere: bool,
}

impl Landings<'_> {
    fn safe(&self, to: Position) -> bool {
        (self.anywhere || ranks_to_zone(to, self.ahead) <= 0)
            // An attack query says nothing about a square its own side holds.
            && self.board.is_empty(to)
            && !self.board.is_position_attacked_by_color(to, self.enemy)
    }

    /// Slides up to `reach` squares. With `stops`, a slide takes everything on its way except
    /// for these pieces.
    fn slide(
        &self,
        from: Position,
        directions: DirectionSet,
        reach: u8,
        stops: Option<&PieceTypeSet>,
    ) -> bool {
        let missing = if self.anywhere {
            0
        } else {
            ranks_to_zone(from, self.ahead)
        };
        Direction::ALL.into_iter().any(|direction| {
            let (df, dr) = direction.to_offset();
            if directions & direction.to_bit() == 0 || (missing > 0 && dr != self.ahead) {
                return false;
            }
            let first = missing.max(1);
            let last = reach.min(Board::room(from, direction)) as i8;
            if first > last {
                return false;
            }
            let end = if stops.is_none() {
                self.board.blocker_distance(from, direction)
            } else {
                let mut pieces = self.board.ray_pieces(from, direction);
                let stop = pieces.find(|(_, p)| stops.is_some_and(|s| s.contains(&p.piece_type)));
                stop.map(|(distance, _)| distance)
            };
            let last = end.map_or(last, |end| last.min(end as i8 - 1));
            (first..=last).any(|n| {
                let to = from.offset(df * n, dr * n);
                to.is_some_and(|to| self.safe(to))
            })
        })
    }

    /// A slide that may turn a right angle at an empty square.
    fn turning_slide(&self, from: Position, first: DirectionSet, second: DirectionSet) -> bool {
        self.slide(from, first, u8::MAX, None)
            || Direction::ALL.into_iter().any(|direction| {
                if first & direction.to_bit() == 0 {
                    return false;
                }
                let (df, dr) = direction.to_offset();
                let blocker = self.board.blocker_distance(from, direction);
                let end = blocker.unwrap_or_else(|| Board::room(from, direction) + 1);
                // A quarter turn either way.
                let bits = direction.to_bit();
                let turns = second & (bits.rotate_left(2) | bits.rotate_right(2));
                (1..end as i8).any(|n| {
                    let corner = from.offset(df * n, dr * n);
                    corner.is_some_and(|corner| self.slide(corner, turns, u8::MAX, None))
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        piece::{Piece, PieceType},
        position::Position,
    };
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn at(file: u8, rank: u8) -> Position {
        Position::new(file, rank).unwrap()
    }

    #[test]
    fn pays_either_side_only_for_a_safe_promotion() {
        let mut w = EvalWeights::seed();
        w.v10 = Some(Trial::Walk40P10);
        w.piece.insert(PieceType::FreeKing, 700.);
        w.piece.insert(PieceType::GreatGeneral, 900.);
        w.rebuild_piece_value_table();
        let term = ReadyPromotion {
            mine: 0.5,
            his: 0.25,
        };
        let mut board = Board::new();
        board.place_piece(Piece::new(PieceType::FreeKing, Color::Black, at(4, 20)));
        assert_eq!(term.score(&board, &w, Color::Black), 100);
        assert_eq!(term.score(&board, &w, Color::White), -50);

        // The same piece for White, turned around.
        let mut turned = Board::new();
        turned.place_piece(Piece::new(PieceType::FreeKing, Color::White, at(31, 15)));
        assert_eq!(term.score(&turned, &w, Color::White), 100);

        // Shut in by its own pieces, it has nothing ready.
        for dx in -1..=1i8 {
            for dy in -1..=1i8 {
                if (dx, dy) != (0, 0) {
                    let q = at(4, 20).offset(dx, dy).unwrap();
                    board.place_piece(Piece::new(PieceType::Pawn, Color::Black, q));
                }
            }
        }
        assert_eq!(term.score(&board, &w, Color::Black), 0);
    }

    #[test]
    fn an_attacked_landing_earns_nothing() {
        let mut w = EvalWeights::seed();
        w.v10 = Some(Trial::Walk40P10);
        w.piece.insert(PieceType::ChariotSoldier, 100.);
        w.piece.insert(PieceType::Shitennou, 600.);
        w.rebuild_piece_value_table();
        let term = ReadyPromotion { mine: 0.5, his: 0. };
        let mut board = Board::new();
        board.place_piece(Piece::new(
            PieceType::ChariotSoldier,
            Color::Black,
            at(18, 24),
        ));
        assert_eq!(term.score(&board, &w, Color::Black), 250);
        // White rooks cover every rank of the zone.
        for rank in 25..36 {
            board.place_piece(Piece::new(PieceType::Rook, Color::White, at(0, rank)));
            board.place_piece(Piece::new(PieceType::Rook, Color::White, at(35, rank)));
        }
        assert_eq!(term.score(&board, &w, Color::Black), 0);
    }

    /// The direct test must find a safe promotion exactly when one is among the generated moves.
    #[test]
    fn safe_promotions_match_the_generated_moves() {
        let mut rng = StdRng::seed_from_u64(20270101);
        let kinds = crate::eval::ALL_PIECE_TYPES;
        for density in [0.01, 0.06, 0.3] {
            for _ in 0..3 {
                let board = Board::random(&mut rng, density);
                for &kind in kinds {
                    for _ in 0..4 {
                        let square = Position::from_index(rng.gen_range(0..1296)).unwrap();
                        let color = [Color::Black, Color::White][rng.gen_range(0..2)];
                        let mut board = board.clone();
                        board.remove_piece(square);
                        let piece = Piece::new(kind, color, square);
                        board.place_piece(piece);
                        let inside = |p: Position| match color {
                            Color::Black => p.rank() >= 25,
                            Color::White => p.rank() <= 10,
                        };
                        let capabilities = &MovementConfig::for_piece(&piece).capabilities;
                        let expected =
                            MovementGenerator::generate_targets(&piece, &board, capabilities)
                                .into_iter()
                                .filter(|&to| inside(square) || inside(to))
                                .filter(|&to| board.is_empty(to))
                                .any(|to| {
                                    !board.is_position_attacked_by_color(to, color.opposite())
                                });
                        assert_eq!(promotes_safely(&board, &piece), expected, "{piece:?}");
                    }
                }
            }
        }
    }
}
