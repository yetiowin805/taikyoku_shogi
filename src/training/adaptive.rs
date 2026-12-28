//! Continuous paired sampling. Connectivity overrides every budget; unfinished
//! commitments are draws in selection only, never in ratings or lifecycle evidence.
use super::scheduling_model::{self as model, Posterior, SCALE};
use super::tournament::{
    next_slot_id, SlotStartMode, SlotStatus, TourneyFormat, TourneySlot, TourneyState,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

mod coverage;
pub use coverage::Comparisons;
pub mod generation_matchups;

const DRAWS: usize = 8192;
const TOP_K: usize = 5;

pub(super) const MIN_FAST_GAMES: usize = 20;
pub(super) const MIN_OUTSIDE: usize = 4;
/// Inclusive current combined Elo gap for coverage and external generation links.
pub const MAX_COVERAGE_GAP: f64 = 500.;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pair {
    pub slot_ids: [usize; 2],
    pub agents: [String; 2],
    pub reason: String,
    pub evidence_games: usize,
    pub assumed_draw_slots: Vec<usize>,
    pub seed: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Exposure {
    #[serde(default)]
    pub long_opponents: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparisons: Option<Comparisons>,
    #[serde(default)]
    pub needs_long_games: bool,
    #[serde(default)]
    pub fast_score_positive: bool,
    #[serde(default)]
    pub slow_score_positive: bool,
    pub games: usize,
    pub opponents: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_opponent_target: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered_generations: Option<usize>, // previous checkpoint format
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_largest: Option<usize>,
    #[serde(default)]
    pub needs_generation_opponents: bool,
    pub top_five_probability: f64,
    pub probability_upper: f64,
    pub protected_by: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RetirementThreshold {
    /// Registered entrants eligible at the start of this evidence update.
    pub active_agents: usize,
    pub probability: f64,
    /// Missing in older checkpoints, which used a fixed 5% reactivation cutoff.
    #[serde(default)]
    pub reactivation_probability: Option<f64>,
    /// Reuse the same denominator after a restart with unchanged evidence.
    pub evidence_key: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Confirmation {
    pub leader: String,
    pub opponent: String,
    pub pair_slots: Vec<[usize; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scheduler {
    pub version: u32,
    /// The last external policy that successfully fitted this state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_build: Option<String>,
    #[serde(skip)]
    pub(super) publication: Option<Arc<super::rolling_policy::Publication>>,
    pub generation_order: Vec<String>,
    pub pairs: Vec<Pair>,
    pub allocation_credit: [i64; 3],
    pub lane_pairs: [usize; 3],
    pub learning_picks: usize,
    pub anchor_picks: usize,
    pub confirmations: Vec<Confirmation>,
    pub exposure: BTreeMap<String, Exposure>,
    #[serde(default)]
    pub retirement_threshold: Option<RetirementThreshold>,
    #[serde(default)]
    pub generation_matchups: generation_matchups::State,
    #[serde(default)]
    pub scc_local_retirement: bool,
    #[serde(default)]
    pub held_out_retirement: bool,
    #[serde(default)]
    pub long_game_retirement: bool,
    #[serde(default)]
    pub clock_coverage_policy: bool,
    #[serde(default)]
    pub clock_majority_retirement: bool,
    #[serde(default)]
    pub losing_record_retirement: bool,
    pub completed_games: usize,
    pub actual_components: usize,
    pub assumed_components: usize,
    pub archived_knockouts: Vec<usize>,
    #[serde(default)]
    pub archived_slots: Vec<usize>,
    pub error: Option<String>,
    #[serde(skip)]
    selection_ratings: BTreeMap<String, f64>,
    #[serde(skip)]
    coverage_deviations: Vec<f64>,
    #[serde(skip)]
    coverage_components: [Vec<usize>; 2],
    #[serde(skip)]
    coverage_records: Vec<[coverage::Record; 2]>,
    #[serde(skip)]
    cache: Option<(u64, Arc<Posterior>)>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self {
            version: 1,
            policy_build: None,
            publication: None,
            generation_order: ["handcrafted", "v2_v3", "v4_v5", "search", "v6", "v6_search"]
                .map(String::from)
                .to_vec(),
            pairs: vec![],
            allocation_credit: [0; 3],
            lane_pairs: [0; 3],
            learning_picks: 0,
            anchor_picks: 0,
            confirmations: vec![],
            exposure: BTreeMap::new(),
            retirement_threshold: None,
            generation_matchups: generation_matchups::State::default(),
            scc_local_retirement: false,
            held_out_retirement: false,
            long_game_retirement: false,
            clock_coverage_policy: false,
            clock_majority_retirement: false,
            losing_record_retirement: false,
            completed_games: 0,
            actual_components: 0,
            assumed_components: 0,
            archived_knockouts: vec![],
            archived_slots: vec![],
            error: None,
            selection_ratings: Default::default(),
            coverage_deviations: vec![],
            coverage_components: Default::default(),
            coverage_records: vec![],
            cache: None,
        }
    }
}

pub fn migrate(state: &mut TourneyState) -> Result<(), String> {
    if state.slots.iter().any(|s| s.status == SlotStatus::Running) {
        return Err("adaptive migration requires running games to finish first".into());
    }
    if state.format == TourneyFormat::Adaptive {
        return Ok(());
    }
    if state.format != TourneyFormat::Knockout {
        return Err("adaptive migration requires a knockout run".into());
    }
    let archived: Vec<_> = state
        .knockouts
        .iter()
        .filter(|t| !t.complete)
        .map(|t| t.id)
        .collect();
    let scheduler = state.adaptive.get_or_insert_with(Default::default);
    for id in archived {
        if !scheduler.archived_knockouts.contains(&id) {
            scheduler.archived_knockouts.push(id);
        }
    }
    scheduler.cache = None;
    scheduler.error = None;
    if state
        .runtime_control
        .pause_reason
        .starts_with("adaptive scheduling failed:")
    {
        state.runtime_control.assignments_paused = false;
        state.runtime_control.pause_reason.clear();
    }
    state.format = TourneyFormat::Adaptive;
    // Finish the return leg of every started pair, but do not carry a whole
    // unstarted bracket round into the replacement sampler. Preserve cancelled
    // assignments explicitly rather than deleting history or retrying them.
    let pair_key = |s: &TourneySlot| {
        let (a, b) = if s.model_a < s.model_b {
            (&s.model_a, &s.model_b)
        } else {
            (&s.model_b, &s.model_a)
        };
        (
            a.clone(),
            b.clone(),
            s.start_seed,
            s.start_mode == SlotStartMode::Opening,
        )
    };
    let started: BTreeSet<_> = state
        .slots
        .iter()
        .filter(|s| matches!(s.status, SlotStatus::Done | SlotStatus::Aborted))
        .map(pair_key)
        .collect();
    for slot in &mut state.slots {
        if matches!(slot.status, SlotStatus::Pending | SlotStatus::Aborted)
            && !started.contains(&pair_key(slot))
        {
            slot.status = SlotStatus::Cancelled;
            state
                .adaptive
                .as_mut()
                .unwrap()
                .archived_slots
                .push(slot.id);
        }
    }
    state.retired.clear();
    refresh(state)
}

pub fn rollback(state: &mut TourneyState) -> Result<(), String> {
    if state.format == TourneyFormat::Knockout && state.adaptive.is_some() {
        return Ok(());
    }
    if state.slots.iter().any(|s| s.status == SlotStatus::Running) {
        return Err("scheduler rollback requires running games to finish".into());
    }
    if state.adaptive.is_none() {
        return Err("this run has no adaptive scheduler to roll back".into());
    }
    state.format = TourneyFormat::Knockout;
    state.adaptive.as_mut().unwrap().error = None;
    if state
        .runtime_control
        .pause_reason
        .starts_with("adaptive scheduling failed:")
    {
        state.runtime_control.assignments_paused = false;
        state.runtime_control.pause_reason.clear();
    }
    Ok(())
}

pub(super) fn evidence_key(state: &TourneyState) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in &state.entrants {
        e.id.hash(&mut h);
        e.generation.hash(&mut h);
    }
    for s in state.slots.iter().filter(|s| s.status == SlotStatus::Done) {
        s.id.hash(&mut h);
        s.model_a.hash(&mut h);
        s.model_b.hash(&mut h);
        s.score_a.map(f64::to_bits).hash(&mut h);
        if s.rating_weight() != 1 {
            s.rating_weight().hash(&mut h);
        }
        s.a_is_black.hash(&mut h);
        s.start_seed.hash(&mut h);
        (s.start_mode == SlotStartMode::Opening).hash(&mut h);
    }
    if let Some(a) = &state.adaptive {
        a.generation_order.hash(&mut h);
    }
    h.finish()
}

pub struct Graph {
    pub reach: Vec<Vec<bool>>,
    pub component: Vec<usize>,
    pub groups: Vec<Vec<usize>>,
}
impl Graph {
    pub fn new(state: &TourneyState, names: &[String], draws: bool) -> Self {
        Self::clock(state, names, draws, None)
    }
    fn clock(state: &TourneyState, names: &[String], draws: bool, slow: Option<bool>) -> Self {
        let n = names.len();
        let index: BTreeMap<_, _> = names
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), i))
            .collect();
        let mut reach = vec![vec![false; n]; n];
        for (i, row) in reach.iter_mut().enumerate() {
            row[i] = true;
        }
        for s in &state.slots {
            if slow.is_some_and(|c| c != coverage::slow(state, s)) {
                continue;
            }
            let score = match s.status {
                SlotStatus::Done => s.score_a,
                SlotStatus::Pending | SlotStatus::Running if draws => Some(0.5),
                _ => None,
            };
            if let (Some(score), Some(&a), Some(&b)) = (
                score,
                index.get(s.model_a.as_str()),
                index.get(s.model_b.as_str()),
            ) {
                if score > 0. {
                    reach[a][b] = true;
                }
                if score < 1. {
                    reach[b][a] = true;
                }
            }
        }
        Self::from_adjacency(reach)
    }

    // Input includes the reflexive edges.
    fn from_adjacency(mut reach: Vec<Vec<bool>>) -> Self {
        let n = reach.len();
        for k in 0..n {
            let row = reach[k].clone();
            for ri in &mut reach {
                if ri[k] {
                    for (v, w) in ri.iter_mut().zip(&row) {
                        *v |= w;
                    }
                }
            }
        }
        let mut component = vec![usize::MAX; n];
        let mut groups = vec![];
        for i in 0..n {
            if component[i] != usize::MAX {
                continue;
            }
            let mut group = vec![];
            for j in i..n {
                if reach[i][j] && reach[j][i] {
                    component[j] = groups.len();
                    group.push(j);
                }
            }
            groups.push(group);
        }
        Self {
            reach,
            component,
            groups,
        }
    }
}

fn registered(state: &TourneyState, p: &Posterior) -> Vec<usize> {
    let ids: BTreeSet<_> = state.entrants.iter().map(|e| &e.id).collect();
    p.names
        .iter()
        .enumerate()
        .filter_map(|(i, s)| ids.contains(s).then_some(i))
        .collect()
}

fn opponent_labels<'a>(
    state: &'a TourneyState,
    p: &Posterior,
) -> Result<Vec<Option<&'a str>>, String> {
    let mut labels = vec![None; p.names.len()];
    for e in &state.entrants {
        if let Ok(i) = p.names.binary_search(&e.id) {
            labels[i] = super::generations::label(e)?;
        }
    }
    Ok(labels)
}

fn generation_champions(
    state: &TourneyState,
    ratings: &BTreeMap<String, f64>,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::<String, String>::new();
    for e in &state.entrants {
        let Some(label) = super::generations::label(e).ok().flatten() else {
            continue;
        };
        let candidate = out.entry(label.to_string()).or_insert_with(|| e.id.clone());
        if ratings[&e.id] > ratings[candidate]
            || (ratings[&e.id] == ratings[candidate] && e.id < *candidate)
        {
            *candidate = e.id.clone();
        }
    }
    out
}

fn normal_cdf(x: f64) -> f64 {
    let t = 1. / (1. + 0.2316419 * x.abs());
    let density = (-0.5 * x * x).exp() / (2. * std::f64::consts::PI).sqrt();
    let tail = density
        * t
        * (0.319381530
            + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    if x >= 0. {
        1. - tail
    } else {
        tail
    }
}

fn wilson_upper(success: usize, total: usize) -> f64 {
    let n = total as f64;
    let z = 1.959963985;
    let p = success as f64 / n;
    (p + z * z / (2. * n) + z * (p * (1. - p) / n + z * z / (4. * n * n)).sqrt()) / (1. + z * z / n)
}

pub fn refresh(state: &mut TourneyState) -> Result<(), String> {
    if state.format != TourneyFormat::Adaptive {
        return Ok(());
    }
    state.adaptive.get_or_insert_with(Default::default);
    if state.adaptive.as_ref().unwrap().version != 1 {
        return Err("unsupported adaptive scheduler version".into());
    }
    let key = evidence_key(state);
    if state
        .adaptive
        .as_ref()
        .unwrap()
        .cache
        .as_ref()
        .is_some_and(|(k, _)| *k == key)
    {
        return Ok(());
    }
    let p = Arc::new(model::fit(state, false)?);
    let published = super::order_neutral::from_state(state);
    if let Some(error) = published.error {
        state.runtime_control.ratings_error = Some(error);
        return Ok(());
    }
    let registered = registered(state, &p);
    let graph = Graph::new(state, &p.names, false);
    let mut groups = vec![Vec::new(); graph.groups.len()];
    for &i in &registered {
        groups[graph.component[i]].push(i);
    }
    let fast_graph = Graph::clock(state, &p.names, false, Some(false));
    let mut counts = vec![0; p.names.len()];
    let mut deviations = vec![0.; p.names.len()];
    for group in &groups {
        if group.len() <= TOP_K {
            for &i in group {
                counts[i] = DRAWS;
                // Tiny components skip the top-five fit. Use the regularized
                // scheduling posterior until enough agents are connected.
                deviations[i] = p.covariance[i][i].sqrt() * SCALE;
            }
            continue;
        }
        let members: BTreeSet<_> = group.iter().map(|&i| &p.names[i]).collect();
        let mut local = state.clone();
        local.entrants.retain(|e| members.contains(&e.id));
        local.slots.retain(|g| {
            g.status == SlotStatus::Done
                && members.contains(&g.model_a)
                && members.contains(&g.model_b)
        });
        let posterior = model::retirement_uncertainty::fit(&local, &published)?;
        // The paired fit adds a common offset with variance 1/n purely for
        // invertibility. Use uncertainty relative to the component mean.
        for (j, &i) in group.iter().enumerate() {
            debug_assert_eq!(posterior.names[j], p.names[i]);
            deviations[i] = (posterior.covariance[j][j] - 1. / group.len() as f64)
                .max(0.)
                .sqrt()
                * SCALE;
        }
        let mut rank: Vec<_> = (0..group.len()).collect();
        for draw in posterior.draws(DRAWS, state.seed_base ^ evidence_key(&local)) {
            rank.sort_unstable_by(|&i, &j| draw[j].total_cmp(&draw[i]).then(i.cmp(&j)));
            for &i in rank.iter().take(TOP_K) {
                counts[group[i]] += 1;
            }
        }
    }
    // Fast evidence cannot rely on a return path through a slow game.
    // Preserve the existing combined-component boundary for slow coverage.
    let components = [fast_graph.component, graph.component];
    let records = coverage::records(state, &p, &components, &published.ratings, false)?;
    let mut comparisons = coverage::assess_all(
        state,
        &p,
        &published.ratings,
        &records.comparisons,
        &Default::default(),
    )?;
    // Keep matchup diagnostics for analysis, without excluding anyone from play.
    generation_matchups::refresh(state, &p, &published.ratings)?;
    let mut report = BTreeMap::new();
    for i in registered {
        let [fast, slow] = &records.coverage[i];
        let outside = fast.outside();
        report.insert(
            p.names[i].clone(),
            Exposure {
                games: fast.games,
                fast_opponent_target: fast.opponent_target,
                opponents: fast.opponents.values().filter(|&&n| n >= 2).count(),
                fast_score_positive: fast.points > 0.,
                long_opponents: slow.opponents.len(),
                slow_score_positive: slow.points > 0.,
                needs_long_games: slow.opponents.len() < 2 || slow.points == 0.,
                outside_largest: Some(outside),
                needs_generation_opponents: outside < MIN_OUTSIDE,
                top_five_probability: counts[i] as f64 / DRAWS as f64,
                probability_upper: wilson_upper(counts[i], DRAWS),
                comparisons: comparisons.remove(&p.names[i]),
                ..Default::default()
            },
        );
    }
    state.retired.clear();
    let assumed_components = Graph::clock(state, &p.names, true, Some(false))
        .groups
        .len();
    let actual_components = fast_graph.groups.len();
    let a = state.adaptive.as_mut().unwrap();
    a.completed_games = p.games;
    a.actual_components = actual_components;
    a.assumed_components = assumed_components;
    a.scc_local_retirement = false;
    a.held_out_retirement = false;
    a.long_game_retirement = false;
    a.clock_coverage_policy = true;
    a.clock_majority_retirement = false;
    a.losing_record_retirement = false;
    a.exposure = report;
    a.retirement_threshold = None;
    a.error = None;
    a.selection_ratings = published.ratings;
    a.coverage_deviations = deviations;
    a.coverage_records = records.coverage;
    a.coverage_components = components;
    a.cache = Some((key, p));
    Ok(())
}

pub fn draw_completed(state: &TourneyState) -> TourneyState {
    let mut copy = state.clone();
    for slot in &mut copy.slots {
        if matches!(slot.status, SlotStatus::Pending | SlotStatus::Running) {
            slot.status = SlotStatus::Done;
            slot.score_a = Some(0.5);
            slot.time_control = None; // A pending result is only one hypothetical draw.
        }
    }
    copy
}

/// Reserve a standard pair on the first meeting and again at 15+5 if
/// that matchup has only played fast or shuffled starts so far.
pub fn start_mode(
    state: &TourneyState,
    a: &str,
    b: &str,
    time_control: Option<super::clock::FischerControl>,
) -> SlotStartMode {
    let slow = time_control == Some(super::clock::FischerControl::FIFTEEN_PLUS_FIVE);
    if state.slots.iter().any(|s| {
        matches!(
            s.status,
            SlotStatus::Done | SlotStatus::Pending | SlotStatus::Running
        ) && (!slow || (s.time_control == time_control && s.start_mode == SlotStartMode::Opening))
            && ((s.model_a == a && s.model_b == b) || (s.model_a == b && s.model_b == a))
    }) {
        SlotStartMode::Light
    } else {
        SlotStartMode::Opening
    }
}

fn pair_seed(state: &TourneyState, id: usize) -> u64 {
    state
        .seed_base
        .wrapping_add((id as u64).wrapping_mul(0x9e3779b97f4a7c15))
}

pub fn claim(state: &mut TourneyState) -> Result<Option<usize>, String> {
    refresh(state)?;
    // The oldest committed leg wins regardless of lane, worker, or retirement.
    if let Some(s) = state
        .slots
        .iter_mut()
        .find(|s| s.status == SlotStatus::Pending)
    {
        s.status = SlotStatus::Running;
        return Ok(Some(s.id));
    }
    let p = state
        .adaptive
        .as_ref()
        .and_then(|a| a.cache.as_ref())
        .ok_or("scheduler ratings unavailable")?
        .1
        .clone();
    let id = next_slot_id(state);
    let seed = pair_seed(state, id);
    let Some((i, j, reason, slow)) = coverage::select(state, &p, seed)? else {
        return Ok(None);
    };
    let (a, b) = (p.names[i].clone(), p.names[j].clone());
    let time_control = if slow {
        Some(super::clock::FischerControl::FIFTEEN_PLUS_FIVE)
    } else {
        state.time_control
    };
    let mode = start_mode(state, &a, &b, time_control);
    commit_pair(
        state,
        [a.clone(), b.clone()],
        reason.into(),
        mode,
        time_control,
    );
    let assumed_components = Graph::clock(state, &p.names, true, Some(false))
        .groups
        .len();
    generation_matchups::record(state, &a, &b);
    state.adaptive.as_mut().unwrap().assumed_components = assumed_components;
    Ok(Some(id))
}

/// The coordinator owns IDs, seeds, colors, slot status and pair history even
/// when a separate executable chooses the pairing.
pub(super) fn commit_pair(
    state: &mut TourneyState,
    [a, b]: [String; 2],
    reason: String,
    mode: SlotStartMode,
    time_control: Option<super::clock::FischerControl>,
) -> usize {
    let id = next_slot_id(state);
    let seed = pair_seed(state, id);
    let assumed = state
        .slots
        .iter()
        .filter(|s| matches!(s.status, SlotStatus::Pending | SlotStatus::Running))
        .map(|s| s.id)
        .collect();
    let first_black = super::tournament::assign_a_is_black(state, &a, &b, id);
    for offset in 0..2 {
        state.slots.push(TourneySlot {
            time_control,
            id: id + offset,
            model_a: a.clone(),
            model_b: b.clone(),
            start_seed: seed,
            a_is_black: if offset == 0 {
                first_black
            } else {
                !first_black
            },
            status: if offset == 0 {
                SlotStatus::Running
            } else {
                SlotStatus::Pending
            },
            game_path: None,
            score_a: None,
            round: 0,
            start_mode: mode,
        });
    }
    let scheduler = state.adaptive.as_mut().unwrap();
    scheduler.pairs.push(Pair {
        slot_ids: [id, id + 1],
        agents: [a, b],
        reason,
        evidence_games: scheduler.completed_games,
        assumed_draw_slots: assumed,
        seed,
    });
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::training::tournament::{
        build_schedule, claim_for_worker, TourneyConfig, TourneyEntrant,
    };

    pub(super) fn fixture(n: usize) -> TourneyState {
        let mut s = build_schedule(&TourneyConfig {
            format: TourneyFormat::Adaptive,
            entrants: (0..n)
                .map(|i| TourneyEntrant {
                    id: format!("agent{i:02}"),
                    model: "unused".into(),
                    engine: None,
                    generation: None,
                })
                .collect(),
            ..Default::default()
        });
        s.order_neutral_only = true;
        s
    }

    pub(super) fn result(s: &mut TourneyState, a: usize, b: usize, score: f64, seed: u64) {
        s.slots.push(TourneySlot {
            time_control: None,
            id: next_slot_id(s),
            model_a: format!("agent{a:02}"),
            model_b: format!("agent{b:02}"),
            start_seed: seed,
            a_is_black: seed.is_multiple_of(2),
            status: SlotStatus::Done,
            game_path: None,
            score_a: Some(score),
            round: 0,
            start_mode: SlotStartMode::Light,
        });
    }

    #[test]
    fn slow_opening_ignores_fast_and_shuffled_history_but_counts_reservations() {
        use super::super::clock::FischerControl as Clock;
        use SlotStartMode::{Light, Opening};

        let mut s = fixture(2);
        let slow = Some(Clock::FIFTEEN_PLUS_FIVE);
        let mode = |s: &TourneyState, clock| start_mode(s, "agent00", "agent01", clock);
        result(&mut s, 0, 1, 1., 0);
        s.slots[0].start_mode = Opening;
        assert_eq!(mode(&s, Some(Clock::ONE_PLUS_ONE)), Light);
        assert_eq!(mode(&s, slow), Opening);
        result(&mut s, 1, 0, 0., 1);
        s.slots[1].time_control = slow;
        assert_eq!(mode(&s, slow), Opening);
        s.slots[1].start_mode = Opening;
        for status in [SlotStatus::Pending, SlotStatus::Running, SlotStatus::Done] {
            s.slots[1].status = status;
            assert_eq!(mode(&s, slow), Light);
        }
        for status in [SlotStatus::Aborted, SlotStatus::Cancelled] {
            s.slots[1].status = status;
            assert_eq!(mode(&s, slow), Opening);
        }
    }

    #[test]
    fn stages_follow_clock_specific_completed_evidence() {
        use super::super::clock::FischerControl as Clock;
        let mut s = fixture(8);
        s.time_control = Some(Clock::ONE_PLUS_ONE);
        for (i, e) in s.entrants.iter_mut().enumerate() {
            e.generation = Some(format!("cohort{}", i % 2));
        }
        for a in 0..8 {
            for b in a + 1..8 {
                result(&mut s, a, b, 0.5, 0);
            }
        }
        let pick = |s: &mut TourneyState| {
            refresh(s).unwrap();
            let p = &s.adaptive.as_ref().unwrap().cache.as_ref().unwrap().1;
            coverage::select(s, p, 42).unwrap().unwrap()
        };
        assert_eq!(pick(&mut s).2, "fast_coverage");
        // A well-covered fast pool must still establish slow connectivity.
        for a in 0..8 {
            for b in a + 1..8 {
                for k in 1..40 {
                    result(&mut s, a, b, 0.5, k);
                }
            }
        }
        assert_eq!(pick(&mut s).2, "slow_connectivity");
        for b in 1..8 {
            result(&mut s, 0, b, 0.5, 10);
            s.slots.last_mut().unwrap().time_control = Some(Clock::FIFTEEN_PLUS_FIVE);
        }
        let (a, b, why, _) = pick(&mut s);
        assert_eq!(why, "slow_coverage");
        assert!(a != 0 && b != 0);
        for a in 1..8 {
            result(&mut s, a, 1 + a % 7, 0.5, 11);
            s.slots.last_mut().unwrap().time_control = Some(Clock::FIFTEEN_PLUS_FIVE);
        }
        assert_eq!(pick(&mut s).2, "rank_target");
    }
    #[test]
    fn every_worker_repairs_connectivity_without_repeating_reserved_connections() {
        let mut s = fixture(8);
        let cfg = TourneyConfig {
            jobs: 8,
            ..Default::default()
        };
        for worker in 0..8 {
            assert!(claim_for_worker(&mut s, &cfg, worker, true).is_some());
        }
        let a = s.adaptive.as_ref().unwrap();
        assert_eq!(a.pairs.len(), 4);
        assert!(a.pairs.iter().all(|p| p.reason == "connectivity"));
        assert_eq!(a.lane_pairs, [0; 3]);
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        assert_eq!(Graph::new(&s, &names, false).groups.len(), 8);
        assert_eq!(Graph::new(&s, &names, true).groups.len(), 4);
        assert!(s.slots.iter().all(|g| g.score_a.is_none()));
        assert_eq!(s.adaptive.as_ref().unwrap().completed_games, 0);
    }

    #[test]
    fn concurrent_coverage_reuses_players_but_not_unfinished_matchups() {
        let mut s = fixture(3);
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            result(&mut s, a, b, 0.5, 0);
        }
        for _ in 0..6 {
            assert!(claim(&mut s).unwrap().is_some());
        }
        assert_eq!(claim(&mut s).unwrap(), None);
        let pairs = &s.adaptive.as_ref().unwrap().pairs;
        let distinct: BTreeSet<_> = pairs
            .iter()
            .map(|pair| {
                let mut ids = pair.agents.clone();
                ids.sort();
                ids
            })
            .collect();
        assert_eq!(distinct.len(), 3);
        // Finishing only one leg still reserves that matchup.
        s.slots[3].status = SlotStatus::Done;
        s.slots[3].score_a = Some(0.5);
        assert_eq!(claim(&mut s).unwrap(), None);
        s.slots[4].status = SlotStatus::Done;
        s.slots[4].score_a = Some(0.5);
        assert!(claim(&mut s).unwrap().is_some());
    }

    #[test]
    fn decisive_completion_restores_connectivity_priority() {
        let mut s = fixture(2);
        claim(&mut s).unwrap();
        claim(&mut s).unwrap();
        assert_eq!(s.adaptive.as_ref().unwrap().pairs[0].reason, "connectivity");
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        assert_eq!(Graph::new(&s, &names, true).groups.len(), 1);
        for slot in &mut s.slots {
            slot.status = SlotStatus::Done;
            slot.score_a = Some(1.);
        }
        claim(&mut s).unwrap();
        assert_eq!(s.adaptive.as_ref().unwrap().pairs[1].reason, "connectivity");
        assert_eq!(s.slots[2].start_mode, SlotStartMode::Light);
    }

    #[test]
    fn fantasy_fit_equals_an_explicit_draw_completion_without_mutation() {
        let mut s = fixture(3);
        result(&mut s, 0, 1, 1., 0);
        claim(&mut s).unwrap();
        let before = serde_json::to_value(&s.slots).unwrap();
        let fantasy = model::fit(&s, true).unwrap();
        let explicit = model::fit(&draw_completed(&s), false).unwrap();
        assert_eq!(fantasy.mean, explicit.mean);
        assert_eq!(fantasy.covariance, explicit.covariance);
        assert_eq!(serde_json::to_value(&s.slots).unwrap(), before);
        assert_eq!(model::fit(&s, false).unwrap().games, 1);
    }

    #[test]
    fn pending_return_leg_survives_restart_and_retirement() {
        let mut s = fixture(3);
        let first = claim(&mut s).unwrap().unwrap();
        s.slots[first].status = SlotStatus::Done;
        s.slots[first].score_a = Some(0.);
        let mut restored: TourneyState =
            serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        restored.retired.insert(s.slots[first].model_a.clone());
        assert_eq!(claim(&mut restored).unwrap(), Some(first + 1));
        assert_eq!(restored.adaptive.as_ref().unwrap().pairs.len(), 1);
        assert_eq!(
            restored.slots[first + 1].start_seed,
            s.slots[first].start_seed
        );
        assert_ne!(
            restored.slots[first + 1].a_is_black,
            s.slots[first].a_is_black
        );
    }

    #[test]
    fn migration_keeps_slots_and_refuses_running_games() {
        let mut s = fixture(3);
        s.format = TourneyFormat::Knockout;
        result(&mut s, 0, 1, 0.5, 0);
        let done = serde_json::to_value(&s.slots).unwrap();
        migrate(&mut s).unwrap();
        assert_eq!(serde_json::to_value(&s.slots).unwrap(), done);
        assert_eq!(s.format, TourneyFormat::Adaptive);
        s.slots[0].status = SlotStatus::Running;
        assert!(migrate(&mut s).unwrap_err().contains("finish first"));
    }

    #[test]
    fn symmetric_exposure_does_not_inactivate_and_restart_is_reproducible() {
        let mut s = fixture(7);
        for a in 0..7 {
            for b in a + 1..7 {
                for k in 0..8 {
                    result(&mut s, a, b, 0.5, k);
                }
            }
        }
        refresh(&mut s).unwrap();
        assert!(s.retired.is_empty());
        assert!(s
            .adaptive
            .as_ref()
            .unwrap()
            .exposure
            .values()
            .all(|e| e.games == 48 && e.opponents == 6 && e.top_five_probability > 0.6));
        let mut restored: TourneyState =
            serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        claim(&mut s).unwrap();
        claim(&mut restored).unwrap();
        assert_eq!(
            serde_json::to_value(&s.adaptive.as_ref().unwrap().pairs).unwrap(),
            serde_json::to_value(&restored.adaptive.as_ref().unwrap().pairs).unwrap()
        );
    }

    #[test]
    fn retired_agents_rejoin_and_cross_scc_games_remain_outside_coverage() {
        let mut s = fixture(10);
        for a in 0..7 {
            for b in a + 1..7 {
                for k in 0..8 {
                    result(&mut s, a, b, 0.5, k);
                }
            }
        }
        // Keep all seven rivals comfortably in range. Otherwise a shift of
        // the disconnected groups can change the nearest-rival fallback.
        for a in 0..7 {
            for k in 0..30 {
                result(&mut s, a, 7, if k % 2 == 0 { 0.5 } else { 1. }, k);
            }
        }
        refresh(&mut s).unwrap();
        assert!(!s.retired.contains("agent07"));
        let original = s.adaptive.as_ref().unwrap().exposure["agent07"].clone();
        assert_eq!(original.games, 7 * 30);
        result(&mut s, 7, 9, 1., 100);
        refresh(&mut s).unwrap();
        let current = &s.adaptive.as_ref().unwrap().exposure["agent07"];
        assert_eq!(current.games, original.games);
        assert_eq!(current.top_five_probability, original.top_five_probability);
        s.retired.insert("agent07".into());
        let mut restored: TourneyState =
            serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        refresh(&mut restored).unwrap();
        assert!(restored.retired.is_empty());
        let scheduler = restored.adaptive.as_ref().unwrap();
        assert!(scheduler.retirement_threshold.is_none());
        assert!(scheduler.exposure["agent07"].comparisons.is_some());
        let report = super::super::order_neutral::from_state(&restored)
            .retirement
            .unwrap();
        assert_eq!(report.policy, "adaptive-comparisons-v12");
        assert!(report.inactive.is_empty());
    }

    #[test]
    fn normal_probabilities_and_monte_carlo_guard_are_conservative() {
        assert!((normal_cdf(0.) - 0.5).abs() < 1e-6);
        assert!(normal_cdf(1.96) > 0.974 && normal_cdf(1.96) < 0.976);
        assert!(wilson_upper(82, DRAWS) > 0.01);
        assert!(wilson_upper(0, DRAWS) < 0.01);
    }

    #[test]
    fn migration_archives_unstarted_assignments_and_rollback_keeps_evidence() {
        let mut s = fixture(4);
        claim(&mut s).unwrap();
        claim(&mut s).unwrap();
        claim(&mut s).unwrap();
        s.slots[0].status = SlotStatus::Done;
        s.slots[0].score_a = Some(1.);
        for g in s.slots.iter_mut().skip(1) {
            g.status = SlotStatus::Pending;
        }
        s.format = TourneyFormat::Knockout;
        s.adaptive = None;
        let completed = serde_json::to_value(&s.slots[0]).unwrap();
        migrate(&mut s).unwrap();
        assert_eq!(s.slots[1].status, SlotStatus::Pending);
        assert_eq!(s.slots[2].status, SlotStatus::Cancelled);
        assert_eq!(s.slots[3].status, SlotStatus::Cancelled);
        assert_eq!(s.adaptive.as_ref().unwrap().archived_slots, vec![2, 3]);
        rollback(&mut s).unwrap();
        assert_eq!(s.format, TourneyFormat::Knockout);
        assert_eq!(serde_json::to_value(&s.slots[0]).unwrap(), completed);
        assert_eq!(
            claim_for_worker(&mut s, &TourneyConfig::default(), 0, false),
            Some(1)
        );
        rollback(&mut s).unwrap(); // The persisted flag permits normal crash recovery.
        s.slots[1].status = SlotStatus::Done;
        s.slots[1].score_a = Some(0.);
        assert!(claim_for_worker(&mut s, &TourneyConfig::default(), 0, false).is_some());
        assert!(!s.knockouts.is_empty());
    }

    #[test]
    fn migration_retries_interrupted_games_and_their_return_legs() {
        let mut s = fixture(4);
        for _ in 0..4 {
            claim(&mut s).unwrap();
        }
        for slot in &mut s.slots {
            slot.status = SlotStatus::Pending;
        }
        s.slots[0].status = SlotStatus::Aborted;
        s.format = TourneyFormat::Knockout;
        s.adaptive = None;
        migrate(&mut s).unwrap();
        assert_eq!(s.slots[0].status, SlotStatus::Aborted);
        assert_eq!(s.slots[1].status, SlotStatus::Pending);
        assert_eq!(s.slots[2].status, SlotStatus::Cancelled);
        assert_eq!(s.adaptive.as_ref().unwrap().completed_games, 0);
        assert!(s.slots.iter().all(|s| s.score_a.is_none()));
        // Resume converts interrupted attempts to pending before workers claim.
        s.slots[0].status = SlotStatus::Pending;
        assert_eq!(claim(&mut s).unwrap(), Some(0));
        assert_eq!(claim(&mut s).unwrap(), Some(1));
    }

    #[test]
    #[ignore = "50-seed adaptive-policy validation; run explicitly with --release --ignored --nocapture"]
    fn fifty_seed_policy_comparison() {
        use crate::training::tournament::{ensure_ratings, rate_finished_slot};
        use rand::{Rng, SeedableRng};
        let mut rows = vec![];
        let first_seed = std::env::var("SCHEDULER_SEED_START")
            .map(|s| s.parse::<u64>().expect("invalid simulation seed"))
            .unwrap_or(0);
        for scenario in ["sparse", "admission", "correlated"] {
            if std::env::var("SCHEDULER_SCENARIO").is_ok_and(|s| s != scenario) {
                continue;
            }
            for seed in first_seed..first_seed + 50 {
                for adaptive in [false, true] {
                    let mut s = fixture(12);
                    s.seed_base = seed + 1;
                    s.format = if adaptive {
                        TourneyFormat::Adaptive
                    } else {
                        TourneyFormat::Knockout
                    };
                    let strength = |i: usize| (((i * 7) % 12) as f64 - 5.5) * 0.35;
                    let mut truth: Vec<_> = (0..12).collect();
                    truth.sort_by(|&a, &b| strength(b).total_cmp(&strength(a)));
                    let true_top: BTreeSet<_> = truth
                        .into_iter()
                        .take(5)
                        .map(|i| format!("agent{i:02}"))
                        .collect();
                    let entrants = s.entrants.clone();
                    if scenario == "admission" {
                        s.entrants.truncate(8);
                    }
                    // Sparse initial evidence: two internally connected groups,
                    // with no cross-group results. These observations are shared
                    // by both policies and are excluded from the game budget.
                    for a in 0..s.entrants.len() {
                        let b = if a % 4 == 3 { a - 3 } else { a + 1 };
                        result(&mut s, a, b, 0.5, a as u64);
                    }
                    let initial = s.slots.len();
                    let cfg = TourneyConfig {
                        jobs: 8,
                        ..Default::default()
                    };
                    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ 0x514c);
                    let mut workers = [None; 8];
                    let mut false_inactive = false;
                    for played in 0..320 {
                        if scenario == "admission" && played == 80 {
                            s.entrants = entrants.clone();
                        }
                        // Simulate game-boundary CPU withdrawal and restoration.
                        let capacity = if (120..200).contains(&played) { 2 } else { 8 };
                        for (worker, slot) in workers.iter_mut().enumerate() {
                            // The real eight-CPU gate retains workers 0 and 2.
                            if slot.is_none() && (capacity == 8 || worker == 0 || worker == 2) {
                                *slot = claim_for_worker(&mut s, &cfg, worker, !adaptive);
                            }
                        }
                        let busy: Vec<_> = workers
                            .iter()
                            .enumerate()
                            .filter_map(|(i, s)| s.map(|_| i))
                            .collect();
                        let worker = busy[rng.gen_range(0..busy.len())];
                        let id = workers[worker].take().unwrap();
                        let index = s.slots.iter().position(|g| g.id == id).unwrap();
                        let g = &s.slots[index];
                        let ai = g.model_a[5..].parse::<usize>().unwrap();
                        let bi = g.model_b[5..].parse::<usize>().unwrap();
                        let opening = if scenario == "correlated" {
                            if g.start_seed.is_multiple_of(2) {
                                0.65
                            } else {
                                -0.65
                            }
                        } else {
                            0.
                        };
                        let probability = model::sigmoid(
                            strength(ai) - strength(bi)
                                + if g.a_is_black { 0.15 } else { -0.15 }
                                + opening,
                        );
                        let draw = 0.08_f64.min(2. * probability.min(1. - probability));
                        let u = rng.gen::<f64>();
                        let score = if u < probability - draw / 2. {
                            1.
                        } else if u < probability + draw / 2. {
                            0.5
                        } else {
                            0.
                        };
                        let (a, b) = (g.model_a.clone(), g.model_b.clone());
                        s.slots[index].status = SlotStatus::Done;
                        s.slots[index].score_a = Some(score);
                        rate_finished_slot(&mut s, id, &a, &b, score);
                        false_inactive |= s.retired.iter().any(|i| true_top.contains(i));
                    }
                    ensure_ratings(&mut s);
                    let mut ranking: Vec<_> = s.ratings.iter().collect();
                    ranking.sort_by(|(a, x), (b, y)| y.r.total_cmp(&x.r).then(a.cmp(b)));
                    let recovered = ranking
                        .iter()
                        .take(5)
                        .filter(|(id, _)| true_top.contains(*id))
                        .count();
                    rows.push(serde_json::json!({"scenario":scenario,"seed":seed,"adaptive":adaptive,"games":320,"initial_games":initial,"top_five_recovered":recovered,"false_top_five_inactivity":false_inactive}));
                }
            }
        }
        println!(
            "SCHEDULER_SIMULATION {}",
            serde_json::to_string(&rows).unwrap()
        );
        for scenario in ["sparse", "admission", "correlated"] {
            for mode in [false, true] {
                let subset: Vec<_> = rows
                    .iter()
                    .filter(|r| r["scenario"] == scenario && r["adaptive"] == mode)
                    .collect();
                if subset.is_empty() {
                    continue;
                }
                let recovered: usize = subset
                    .iter()
                    .map(|r| r["top_five_recovered"].as_u64().unwrap() as usize)
                    .sum();
                let false_inactive = subset
                    .iter()
                    .filter(|r| r["false_top_five_inactivity"] == true)
                    .count();
                println!("{scenario} adaptive={mode} mean_top5={} false_inactive_runs={false_inactive}/50",recovered as f64/50.);
            }
        }
    }
}
