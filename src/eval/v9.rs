//! V9 evaluation experiments. Search still uses EvalWeights::piece for tactical prices.
//! The feature layout and transformations are shared with training/v9/study.py.
use super::{color_idx, is_fast_piece, is_range_capturer, is_range_two_mover, ALL_PIECE_TYPES};
use crate::{
    board::Board,
    piece::{Color, Piece, PieceType},
    position::Position,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[path = "v9_geometry.rs"]
mod geometry;

const SCALE: f64 = 65536.;
const GROUPS: usize = 22;
// Royal, turning slider, range capturer, Shitennou, other fast, other slow,
// all pieces, turning sliders + range capturers, then 14 named identities.
const MAX_COUNTS: [f64; 8] = [4., 10., 16., 10., 200., 600., 700., 26.];

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Op {
    First,
    Second,
    Adv,
    Only,
    Phase,
    Own,
    Opp,
    Enemy,
    Geo,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    piece: HashMap<PieceType, f64>,
    identities: [PieceType; 14],
    terms: Vec<(Op, usize, usize, f64)>,
}
#[derive(Debug, Clone, Copy, Default)]
struct Entry {
    price: i64,
    family: usize,
    identity: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "Spec")]
pub struct Model {
    #[serde(flatten)]
    spec: Spec,
    #[serde(skip)]
    lookup: Vec<Entry>,
    #[serde(skip)]
    promoted_free_king: Entry,
    #[serde(skip)]
    placement: [[i64; 5]; 6],
    #[serde(skip)]
    neighbours: [[f64; 3]; 4],
    #[serde(skip)]
    local: bool,
    #[serde(skip)]
    has_placement: bool,
    #[serde(skip)]
    counts: Vec<(Op, usize, usize, f64)>,
}

fn family(t: PieceType, promoted_fk: bool) -> usize {
    if t.is_royal() {
        0
    } else if is_range_two_mover(t) {
        1
    } else if !promoted_fk && is_range_capturer(t) {
        2
    } else if t == PieceType::Shitennou {
        3
    } else if is_fast_piece(t) {
        4
    } else {
        5
    }
}
impl TryFrom<Spec> for Model {
    type Error = String;
    fn try_from(spec: Spec) -> Result<Self, String> {
        let mut lookup =
            vec![Entry::default(); ALL_PIECE_TYPES.iter().map(|t| *t as usize).max().unwrap() + 1];
        for &t in ALL_PIECE_TYPES {
            let &value = spec
                .piece
                .get(&t)
                .ok_or_else(|| format!("v9 missing {t:?}"))?;
            if !(0.0..=100_000.).contains(&value) {
                return Err(format!("bad v9 value for {t:?}"));
            }
            lookup[t as usize] = Entry {
                price: (value * SCALE).round() as i64,
                family: family(t, false),
                identity: None,
            };
        }
        for (index, t) in spec.identities.iter().enumerate() {
            let e = &mut lookup[*t as usize];
            if e.family > 3 || e.identity.replace(index + 8).is_some() {
                return Err(format!("bad v9 identity {t:?}"));
            }
        }
        let mut out = Self {
            spec,
            lookup,
            promoted_free_king: Entry {
                price: (f64::from(super::PROMOTED_FREE_KING_VALUE) * SCALE) as i64,
                family: family(PieceType::FreeKing, true),
                identity: None,
            },
            placement: [[0; 5]; 6],
            neighbours: [[0.; 3]; 4],
            local: false,
            has_placement: false,
            counts: vec![],
        };
        for &(op, i, j, v) in &out.spec.terms {
            if !v.is_finite() || v.abs() > 10000. || i >= GROUPS || j >= GROUPS {
                return Err("invalid v9 term".into());
            }
            match op {
                Op::Geo if i < 6 && j < 5 => {
                    out.has_placement = true;
                    out.placement[i][j] += (v * SCALE).round() as i64;
                }
                Op::Geo if i < 4 && (5..8).contains(&j) => {
                    out.local = true;
                    out.neighbours[i][j - 5] += v;
                }
                Op::Geo => return Err("invalid v9 geometry".into()),
                Op::Phase | Op::Enemy if j >= 8 => return Err("invalid v9 phase".into()),
                _ => out.counts.push((op, i, j, v)),
            }
        }
        Ok(out)
    }
}

// Fixed point avoids accumulating floating-point drift over long games.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Accumulator {
    balance: i64,
    counts: [[u16; GROUPS]; 2],
}
impl Model {
    fn entry(&self, p: &Piece) -> Entry {
        if p.piece_type == PieceType::FreeKing && p.is_promoted {
            self.promoted_free_king
        } else {
            self.lookup[p.piece_type as usize]
        }
    }
    pub(crate) fn price(&self, p: &Piece) -> f32 {
        self.entry(p).price as f32 / SCALE as f32
    }
    pub(super) fn update(&self, acc: &mut Accumulator, p: &Piece, add: bool) {
        let side = color_idx(p.color);
        let e = self.entry(p);
        let mut price = e.price;
        if self.has_placement {
            let y = if side == 0 {
                p.position.rank()
            } else {
                35 - p.position.rank()
            };
            for (k, value) in geometry::placement(p.position.file(), y)
                .into_iter()
                .enumerate()
            {
                price += self.placement[e.family][k] * i64::from(value);
            }
        }
        if add == (side == 0) {
            acc.balance += price
        } else {
            acc.balance -= price
        }
        if !self.counts.is_empty() {
            let c = &mut acc.counts[side];
            let adjust = |n: &mut u16| if add { *n += 1 } else { *n -= 1 };
            adjust(&mut c[e.family]);
            adjust(&mut c[6]);
            if matches!(e.family, 1 | 2) {
                adjust(&mut c[7]);
            }
            if let Some(k) = e.identity {
                adjust(&mut c[k]);
            }
        }
    }
    pub(super) fn score(&self, board: &Board, acc: &Accumulator) -> i32 {
        let [black, white] = &acc.counts;
        let mut score = acc.balance as f64 / SCALE;
        for &(op, i, j, coefficient) in &self.counts {
            let (a, b, u, v) = (black[i], white[i], black[j], white[j]);
            let d = f64::from(a) - f64::from(b);
            let diff = |x: bool, y: bool| f64::from(i32::from(x) - i32::from(y));
            let f = match op {
                Op::First => diff(a > 0, b > 0),
                Op::Second => diff(a > 1, b > 1),
                Op::Adv => diff(a > b, b > a),
                Op::Only => diff(a > 0 && b == 0, b > 0 && a == 0),
                Op::Own => diff(a > 0 && u > 0, b > 0 && v > 0),
                Op::Opp => diff(a > 0 && v > 0, b > 0 && u > 0),
                Op::Phase => d * ((f64::from(u + v) / MAX_COUNTS[j]).min(1.) - 0.5),
                Op::Enemy => {
                    f64::from(a) * (2. * f64::from(v) / MAX_COUNTS[j]).min(1.)
                        - f64::from(b) * (2. * f64::from(u) / MAX_COUNTS[j]).min(1.)
                }
                Op::Geo => unreachable!(),
            };
            score += coefficient * f;
        }
        if self.local {
            for color in [Color::Black, Color::White] {
                let sign = if color == Color::Black { 1. } else { -1. };
                for p in board.pieces_by_color(color) {
                    let i = self.entry(p).family;
                    if i >= 4 || self.neighbours[i] == [0.; 3] {
                        continue;
                    }
                    for dx in -1i8..=1 {
                        for dy in -1i8..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            if let Some(pos) = Position::new(
                                p.position.file().wrapping_add_signed(dx),
                                p.position.rank().wrapping_add_signed(dy),
                            ) {
                                let k = match board.get_piece(pos) {
                                    None => 0,
                                    Some(q) if q.color == color => 1,
                                    _ => 2,
                                };
                                score += sign * self.neighbours[i][k];
                            }
                        }
                    }
                }
            }
        }
        score.round() as i32
    }
    pub(super) fn fresh(&self, b: &Board) -> i32 {
        let mut acc = Accumulator::default();
        for c in [Color::Black, Color::White] {
            for p in b.pieces_by_color(c) {
                self.update(&mut acc, p, true);
            }
        }
        self.score(b, &acc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{evaluate, EvalWeights};
    use crate::game_state::GameState;

    #[test]
    fn v9_roundtrip_and_search_deltas_match_fresh_evaluation() {
        let mut weights = EvalWeights::seed();
        let identities: Vec<_> = ALL_PIECE_TYPES
            .iter()
            .copied()
            .filter(|&t| family(t, false) < 4)
            .collect();
        let spec = Spec {
            piece: ALL_PIECE_TYPES.iter().map(|&t| (t, 10.)).collect(),
            identities: identities.try_into().unwrap(),
            terms: vec![
                (Op::Geo, 5, 0, 3.),
                (Op::Geo, 0, 6, 11.),
                (Op::First, 1, 0, 31.),
                (Op::Phase, 2, 6, 40.),
            ],
        };
        let model = Model::try_from(spec).unwrap();
        let encoded = serde_json::to_vec(&model).unwrap();
        weights.v9 = Some(serde_json::from_slice(&encoded).unwrap());
        let mut state = GameState::new();
        state.setup_initial_position();
        state.ensure_eval_inc(&weights);
        let before = state.eval_inc().cloned();
        let moves = state.generate_legal_moves();
        for mv in moves.into_iter().take(12) {
            let undo = state
                .make_move_for_search_with_weights(mv, &weights)
                .unwrap();
            let fresh = weights.v9.as_ref().unwrap().fresh(state.get_board());
            assert_eq!(evaluate(&state, &weights), -fresh);
            state.unmake_move_for_search(undo);
            assert_eq!(state.eval_inc(), before.as_ref());
        }
    }
}
