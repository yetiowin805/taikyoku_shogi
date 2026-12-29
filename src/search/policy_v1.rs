//! Opt-in policy_v1 tournament cohort. Move selection runs above the
//! quiescence horizon, independently of the parent's evaluation and trial.
pub(crate) mod features;
pub mod lab;
pub(crate) mod net;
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
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    recipe: Recipe,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first: Option<net::Weights>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    second: Option<net::Weights>,
}

struct Loaded {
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
        let expected = match data.recipe {
            Recipe::Exchange | Recipe::ThreatLMR => (false, false),
            Recipe::Tiny10H | Recipe::Quiet30 => (true, false),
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
        Ok(Self(Arc::new(Loaded {
            data,
            first,
            second,
        })))
    }
}

#[derive(Default)]
pub(super) struct Path(Vec<features::Step>, Vec<Move>);
impl Path {
    pub(super) fn start(&mut self, st: &GameState) {
        self.0 = features::from_history(st);
        self.1.clear();
    }
    pub(super) fn push(&mut self, mv: &Move, side: Color) {
        self.0.push((mv.from, mv.to, side));
        self.1.push(mv.clone());
    }
    pub(super) fn pop(&mut self) {
        self.0.pop();
        self.1.pop();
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
    fn recipe(&self) -> Recipe {
        self.0.data.recipe
    }
    pub(super) fn active(&self, d: u32, ctx: &SearchContext) -> bool {
        let kn = lab::get();
        if kn.on {
            let root = ctx.phase == "root";
            let own = (ctx.ply - ctx.root_ply).is_multiple_of(2);
            return ctx.allow_null
                && !ctx.experiments.verifying_null
                && d >= if root { kn.rsd } else { kn.sd }
                && kn.at & if root { 1 } else { 2 } != 0
                && kn.side & if own { 1 } else { 2 } != 0;
        }
        ctx.allow_null && !ctx.experiments.verifying_null && d >= self.start_depth()
    }
    pub(super) fn start_depth(&self) -> u32 {
        let kn = lab::get();
        if kn.on {
            return if kn.at & 1 == 0 { 99 } else { kn.rsd };
        }
        match self.recipe() {
            Recipe::Exchange | Recipe::ThreatLMR => 2,
            _ => 3,
        }
    }
    pub(super) fn selects(&self) -> bool {
        if lab::get().on {
            return true;
        }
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
        let kn = lab::get();
        if kn.on {
            return match kn.red {
                1 => 0,
                2 => {
                    if index < 5 {
                        0
                    } else {
                        red.min(1)
                    }
                }
                _ => red,
            };
        }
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
        ctx: &mut SearchContext,
        moves: &mut Vec<Move>,
        pins: Pins<'_>,
        depth: u32,
    ) {
        if moves.is_empty() {
            return;
        }
        lab::sample(ctx, depth);
        if lab::get().on {
            return self.lab_select(st, w, ctx, moves, pins, depth);
        }
        let recipe = self.recipe();
        let root = matches!(pins, Pins::Root { .. });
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
            let first = self.0.first.as_ref().expect("validated first policy");
            let first_weights = data.first.as_ref().unwrap();
            let mut f = features::features(st, w, moves, &ctx.policy_path.0);
            if let (Some(second), Some(weights)) = (&self.0.second, &data.second) {
                rank(&mut ranked, |i| first.score::<32>(first_weights, &f, i));
                ranked.truncate(30);
                f.enrich(st, w, moves, &ranked);
                rank(&mut ranked, |i| second.score::<128>(weights, &f, i));
            } else {
                f.enrich(st, w, moves, &ranked);
                rank(&mut ranked, |i| first.score::<32>(first_weights, &f, i));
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
                    for i in ranked.into_iter().take(10) {
                        take(i);
                    }
                    if recipe == Recipe::Top10X {
                        rank(&mut eligible, |i| f.exchange(i));
                        for i in eligible.into_iter().take(10) {
                            take(i);
                        }
                        for i in quiets {
                            if killer_rank(ctx, ctx.ply, &moves[i]) > 0 {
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
    let control = r#"{"recipe":"ThreatLMR"}"#;
    assert_eq!(
        serde_json::to_string(&load(control).unwrap()).unwrap(),
        control
    );
}
