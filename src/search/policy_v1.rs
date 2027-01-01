//! Opt-in policy_v1 and policy_v2 tournament cohorts. Move selection runs above the
//! quiescence horizon, independently of the parent's evaluation and trial.
mod features;
mod net;
use super::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Recipe {
    Order,
    Top10H,
    Tiny10H,
    Quiet30,
    Exchange,
    ThreatLMR,
    Top10X,
    Top10R,
    // policy_v2 wave 1. These score all eligible moves with the full network.
    Full10H,
    Full10X,
    Full30H,
    Full60H,
    Full60X,
    Full100H,
    FullOrder,
    Root60H,
    ReplyOrder60H,
    Reply20H,
    Phase60H,
}

impl Recipe {
    fn full_only(self) -> bool {
        !matches!(
            self,
            Self::Order
                | Self::Top10H
                | Self::Tiny10H
                | Self::Quiet30
                | Self::Exchange
                | Self::ThreatLMR
                | Self::Top10X
                | Self::Top10R
        )
    }

    // Return the backup strategy and neural widths from depth 3 onwards.
    fn plan(self, root: bool, reply: bool, st: &GameState) -> (Self, [usize; 3]) {
        let mut style = match self {
            Self::FullOrder => Self::Order,
            Self::Full10X | Self::Full60X => Self::Top10X,
            Self::ReplyOrder60H if reply => Self::Order,
            _ if self.full_only() => Self::Top10H,
            _ => self,
        };
        let mut widths = match self {
            Self::Full30H if root => [30, 15, 10],
            Self::Full100H if root => [100, 30, 15],
            Self::Full60H
            | Self::Full60X
            | Self::Root60H
            | Self::ReplyOrder60H
            | Self::Reply20H
            | Self::Phase60H
                if root =>
            {
                [60, 20, 10]
            }
            Self::Reply20H if reply => [20; 3],
            _ => [10; 3],
        };
        if self == Self::Phase60H {
            let b = st.get_board();
            let n = b.pieces_by_color(Color::Black).len() + b.pieces_by_color(Color::White).len();
            if n <= 160 {
                style = Self::Order;
            } else if n < 320 {
                for width in &mut widths {
                    *width = (*width).max(10 + (320 - n) * 90 / 160);
                }
            }
        }
        (style, widths)
    }
}

// Keep the original ranking across aspiration retries and deeper iterations.
// Only unpinned neural picks can expire. Compare entire routes, never endpoints.
#[derive(Default)]
pub(super) struct RootCuts(Vec<(Move, u32)>);
impl RootCuts {
    pub(super) fn narrow(&self, d: u32, moves: &mut Vec<Move>, best: &Move) {
        if !self.0.is_empty() && d >= 4 {
            moves.retain(|m| m == best || !self.0.iter().any(|(mv, until)| d > *until && m == mv));
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exact: Option<ExactPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    control: Option<super::policy_v3::Control>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    giveaway: Option<super::Giveaway>,
    /// Royal safety study, #366. See a Shitennou's mate of the last royal at every node.
    /// Under NQF, also try its quiet checks at hopeless frontier nodes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    shitennou_mates: bool,
    /// Quiet search study, benchmarks/quiet_search_20261231. When every listed root move loses by force, search the legal
    /// moves the shortlist left out before believing it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    recheck_losses: bool,
    /// Tree blowup study, benchmarks/tree_blowups_20270101. In quiescence, skip a promotion to a range
    /// capturer or two-mover when the enemy can take it back and the promoter was worth more than it took.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    safe_promotions: bool,
    recipe: Recipe,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first: Option<net::Weights>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    second: Option<net::Weights>,
}

/// Policy v5 exact capture reranking. Tiny uses a single small interior policy.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExactPolicy {
    mode: ExactMode,
    weights: net::Weights,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
enum ExactMode {
    Root,
    Deep,
    Tiny,
}

struct Loaded {
    exact: Option<net::Net>,
    data: Descriptor,
    first: Option<net::Net>,
    second: Option<net::Net>,
}

/// Cloneable handle. Neither the game record nor deployment needs a second
/// mutable file path. Reject incomplete networks when the checkpoint loads.
#[derive(Clone)]
pub struct Policy(Arc<Loaded>);
impl std::fmt::Debug for Policy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.data.recipe.fmt(f)
    }
}
impl Serialize for Policy {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.data.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Policy {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let data = Descriptor::deserialize(d)?;
        let mode = data.exact.as_ref().map(|x| x.mode);
        if mode.is_some()
            && !matches!(
                data.recipe,
                Recipe::Top10H | Recipe::Top10X | Recipe::Reply20H
            )
        {
            return Err(D::Error::custom("invalid exact policy recipe"));
        }
        let expected = match data.recipe {
            _ if mode == Some(ExactMode::Tiny) => (true, false),
            Recipe::Exchange | Recipe::ThreatLMR => (false, false),
            Recipe::Tiny10H | Recipe::Quiet30 => (true, false),
            r if r.full_only() => (false, true),
            _ => (true, true),
        };
        if expected != (data.first.is_some(), data.second.is_some()) {
            return Err(D::Error::custom("policy_v1 recipe/network mismatch"));
        }
        let first = data
            .first
            .as_ref()
            .map(|w| w.prepare(32))
            .transpose()
            .map_err(D::Error::custom)?;
        let second = data
            .second
            .as_ref()
            .map(|w| w.prepare(128))
            .transpose()
            .map_err(D::Error::custom)?;
        let exact = data
            .exact
            .as_ref()
            .map(|x| {
                x.weights.prepare_dense(
                    if x.mode == ExactMode::Tiny { 32 } else { 128 },
                    features::DENSE + 10,
                )
            })
            .transpose()
            .map_err(D::Error::custom)?;
        Ok(Self(Arc::new(Loaded {
            exact,
            data,
            first,
            second,
        })))
    }
}

#[derive(Default)]
pub(super) struct Path(Vec<features::Step>, Option<Color>);
impl Path {
    pub(super) fn start(&mut self, st: &GameState) {
        self.0 = features::from_history(st);
        self.1 = Some(st.get_current_turn());
    }
    pub(super) fn push(&mut self, mv: &Move, side: Color) {
        self.0.push((mv.from, mv.to, side));
    }
    pub(super) fn pop(&mut self) {
        self.0.pop();
    }
}

fn rank(indices: &mut [usize], score: impl Fn(usize) -> f32) {
    let mut pairs: Vec<_> = indices.iter().map(|&i| (i, score(i))).collect();
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, (index, _)) in indices.iter_mut().zip(pairs) {
        *i = index;
    }
}

impl Policy {
    pub(super) fn control(&self) -> Option<super::policy_v3::Control> {
        self.0.data.control
    }

    pub(super) fn giveaway(&self) -> Option<super::Giveaway> {
        self.0.data.giveaway
    }

    pub(super) fn shitennou_mates(&self) -> bool {
        self.0.data.shitennou_mates
    }

    pub(super) fn recheck_losses(&self) -> bool {
        self.0.data.recheck_losses
    }

    pub(super) fn safe_promotions(&self) -> bool {
        self.0.data.safe_promotions
    }

    fn recipe(&self) -> Recipe {
        self.0.data.recipe
    }
    pub(super) fn active(&self, d: u32, ctx: &SearchContext) -> bool {
        ctx.allow_null && !ctx.experiments.verifying_null && d >= self.start_depth()
    }
    pub(super) fn start_depth(&self) -> u32 {
        match self.recipe() {
            Recipe::Exchange | Recipe::ThreatLMR => 2,
            _ => 3,
        }
    }
    pub(super) fn interior(&self) -> bool {
        self.recipe() != Recipe::Root60H
    }
    pub(super) fn selects(&self) -> bool {
        self.recipe() != Recipe::ThreatLMR
    }
    pub(super) fn defenses(&self, st: &GameState, w: &EvalWeights, moves: &[Move]) -> Vec<bool> {
        if self.selects() {
            Vec::new()
        } else {
            features::defenses(st, w, moves)
        }
    }
    pub(super) fn reduce(&self, red: u32, index: usize, saved: bool) -> u32 {
        match self.recipe() {
            Recipe::Top10R => {
                if index < 5 {
                    0
                } else {
                    red.min(1)
                }
            }
            Recipe::ThreatLMR if saved => red.saturating_sub(1),
            _ => red,
        }
    }

    /// Start with the parent's order. Keep exact move routes when taking
    /// unions: two moves with identical endpoints can have different victims.
    pub(super) fn select(
        &self,
        st: &GameState,
        w: &EvalWeights,
        ctx: &SearchContext,
        moves: &mut Vec<Move>,
        pins: Pins<'_>,
    ) -> RootCuts {
        let mut cuts = RootCuts::default();
        if moves.is_empty() {
            return cuts;
        }
        let root = matches!(pins, Pins::Root { .. });
        let reply = !root && ctx.policy_path.1 != Some(st.get_current_turn());
        let (recipe, widths) = self.recipe().plan(root, reply, st);
        let mut seen = vec![false; moves.len()];
        let mut chosen = Vec::with_capacity(moves.len());
        let mut take = |i: usize| {
            if !seen[i] {
                seen[i] = true;
                chosen.push(moves[i].clone());
                true
            } else {
                false
            }
        };
        match pins {
            Pins::Root { best, proven } => {
                for m in proven.into_iter().chain([best]) {
                    if let Some(i) = moves.iter().position(|x| x == m) {
                        take(i);
                    }
                }
            }
            Pins::Interior(Some(key)) => {
                if let Some(i) = moves.iter().position(|x| same_tt_move(x, key)) {
                    take(i);
                }
            }
            Pins::Interior(None) => {}
        }
        let narrow = matches!(
            recipe,
            Recipe::Top10H | Recipe::Tiny10H | Recipe::Top10X | Recipe::Top10R
        );
        let mut eligible = Vec::with_capacity(moves.len());
        let mut cache = LandingAttackCache::new();
        let mut quiets = Vec::new();
        for (i, m) in moves.iter().enumerate() {
            let cap = move_captures_enemy(st, m);
            if cap && capture_takes_enemy_royal(st, m) {
                take(i);
            }
            if narrow && cap && capture_hangs_high_value_piece(st, w, m, root, &mut cache) {
                continue;
            }
            if !cap && !loud_promo(st, m, ctx.experiments.trial.shi_lmr()) {
                quiets.push(i);
            }
            eligible.push(i);
        }
        let mut ranked = eligible.clone();
        if recipe == Recipe::Exchange {
            let scores = features::exchanges(st, w, moves);
            rank(&mut ranked, |i| scores[i]);
            for i in ranked {
                take(i);
            }
        } else {
            let data = &self.0.data;
            let mut f = features::features(st, w, moves, &ctx.policy_path.0);
            let exact = self.0.exact.as_ref().zip(data.exact.as_ref());
            if root && exact.is_some() {
                // Don't let the fast policy discard candidates before exact root scoring.
                f.enrich(st, w, moves, &ranked);
            } else {
                if let (Some(first), Some(weights)) = (&self.0.first, &data.first) {
                    if self.0.second.is_some() {
                        rank(&mut ranked, |i| first.score::<32>(weights, &f, i));
                        ranked.truncate(30);
                    } else {
                        f.enrich(st, w, moves, &ranked);
                        rank(&mut ranked, |i| first.score::<32>(weights, &f, i));
                    }
                }
                if let (Some(second), Some(weights)) = (&self.0.second, &data.second) {
                    f.enrich(st, w, moves, &ranked);
                    rank(&mut ranked, |i| second.score::<128>(weights, &f, i));
                }
            }
            if let Some((net, spec)) =
                exact.filter(|(_, spec)| root || spec.mode == ExactMode::Deep)
            {
                if !root {
                    ranked.truncate(30);
                }
                let extra = features::exact(st, w, moves, &ranked);
                rank(&mut ranked, |i| {
                    if spec.mode == ExactMode::Tiny {
                        net.score_extra::<32>(&spec.weights, &f, i, &extra[i])
                    } else {
                        net.score_extra::<128>(&spec.weights, &f, i, &extra[i])
                    }
                });
            }
            match recipe {
                Recipe::Order => {
                    for i in ranked.into_iter().chain(eligible) {
                        take(i);
                    }
                }
                Recipe::Quiet30 => {
                    let mut left = 30;
                    for i in ranked {
                        let m = &moves[i];
                        if move_captures_enemy(st, m)
                            || loud_promo(st, m, ctx.experiments.trial.shi_lmr())
                            || killer_rank(ctx, ctx.ply, m) > 0
                        {
                            take(i);
                        } else if left > 0 && take(i) {
                            left -= 1;
                        }
                    }
                }
                Recipe::Top10H | Recipe::Tiny10H | Recipe::Top10X | Recipe::Top10R => {
                    for (n, i) in ranked.into_iter().take(widths[0]).enumerate() {
                        if take(i) && root && n >= widths[2] {
                            cuts.0
                                .push((moves[i].clone(), if n >= widths[1] { 3 } else { 4 }));
                        }
                    }
                    if recipe == Recipe::Top10X {
                        rank(&mut eligible, |i| f.exchange(i));
                        for i in eligible.into_iter().take(10) {
                            cuts.0.retain(|(m, _)| m != &moves[i]);
                            take(i);
                        }
                        for i in quiets {
                            if killer_rank(ctx, ctx.ply, &moves[i]) > 0 {
                                cuts.0.retain(|(m, _)| m != &moves[i]);
                                take(i);
                            }
                        }
                    } else {
                        quiets.sort_by_cached_key(|&i| {
                            let m = &moves[i];
                            std::cmp::Reverse((
                                killer_rank(ctx, ctx.ply, m),
                                history_score(ctx, m)
                                    .saturating_add(experiments::continuation_score(ctx, st, m)),
                            ))
                        });
                        let mut extra = 0;
                        for i in quiets {
                            if extra >= 10 {
                                break;
                            }
                            if take(i) {
                                extra += 1;
                            }
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        if !chosen.is_empty() {
            *moves = chosen;
        }
        cuts
    }
}
pub(super) enum Pins<'a> {
    Root {
        best: &'a Move,
        proven: Option<&'a Move>,
    },
    Interior(Option<MoveKey>),
}

#[test]
fn policy_descriptor_rejects_missing_or_incompatible_networks() {
    let load = serde_json::from_str::<Policy>;
    assert!(load(r#"{"recipe":"Top10H"}"#).is_err());
    assert!(load(r#"{"recipe":"Tiny10H","first":{}}"#).is_err());
    assert!(load(r#"{"recipe":"Exchange","second":{}}"#).is_err());
    // Options round-trip, and an unset one leaves older checkpoints unchanged.
    for policy in [
        r#"{"recipe":"ThreatLMR"}"#,
        r#"{"shitennou_mates":true,"recipe":"ThreatLMR"}"#,
        r#"{"recheck_losses":true,"recipe":"ThreatLMR"}"#,
        r#"{"safe_promotions":true,"recipe":"ThreatLMR"}"#,
    ] {
        assert_eq!(
            serde_json::to_string(&load(policy).unwrap()).unwrap(),
            policy
        );
    }
}

#[test]
fn a_loss_is_rechecked_with_the_moves_the_shortlist_left_out() {
    use crate::piece::PieceType::{Bishop, CrownPrince, GoldGeneral, King, Lance, Rook};
    use Color::{Black, White};
    let at = |file, rank| Position::new(file, rank).unwrap();
    let mut state = GameState::new();
    for (kind, color, file, rank) in [
        (King, Black, 5, 3),
        (CrownPrince, White, 0, 35),
        // Too far away to help, and enough of them to fill the shortlist.
        (GoldGeneral, White, 20, 20),
        (GoldGeneral, White, 24, 20),
        (GoldGeneral, White, 28, 20),
        (GoldGeneral, White, 32, 20),
        (GoldGeneral, White, 0, 34),
        (Bishop, Black, 0, 28),
        (Lance, Black, 2, 32),
        (Rook, Black, 1, 31),
    ] {
        state.place_piece(Piece::new(kind, color, at(file, rank)));
    }
    state.set_current_turn(White);
    // A network of zeros keeps the first moves it is given.
    let zeros = |n: usize| vec![0f32; n];
    let network = serde_json::json!({
        "mu": zeros(49), "sd": vec![1f32; 49], "pe": zeros(2048 * 24), "se": zeros(1296 * 12),
        "w1": zeros(128 * 145), "b1": zeros(128), "w2": zeros(32 * 128), "b2": zeros(32),
        "w3": zeros(32), "b3": zeros(1),
    });
    let config = SearchConfig {
        depth: 4,
        max_time_ms: None,
        ..Default::default()
    };
    let play = |recheck: bool| {
        let mut weights = EvalWeights::seed();
        let policy = serde_json::json!({
            "recipe": "Full10H", "second": network, "recheck_losses": recheck,
        });
        weights.policy_v1 = Some(serde_json::from_value(policy).unwrap());
        let result = search(&state, &weights, &config);
        (result.score, result.best_move.unwrap())
    };
    let (score, given_up) = play(false);
    assert!(score <= -MATE_SCORE_BAND);
    let (score, defense) = play(true);
    assert!(score > -MATE_SCORE_BAND);
    assert_eq!((defense.from, defense.to), (at(0, 34), at(1, 34)));
    assert_ne!(given_up, defense);
}
