//! Opt-in calibration. Recompute the marginal value of each legal matchup at claim time.
use super::{model, Clock, Posterior, Reservations, SlotStatus, TourneyState, SCALE};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Plan {
    engine: String,
    seed: u64,
    first_pair: usize,
    baseline_pair: usize,
    nqf: BTreeSet<String>,
    controls: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Engine {
    engine_sha256: String,
}

fn due(total: usize, first: usize, last: Option<usize>) -> bool {
    // No catch-up bursts when connectivity or stale candidates blocked a pick.
    total.saturating_sub(first.max(last.map_or(0, |i| i + 1))) >= 7
}

// Fisher information in units of one evenly matched game. Use both colors.
fn information(gap: f64, black: f64) -> f64 {
    let p = model::sigmoid(gap / SCALE + black);
    4. * p * (1. - p)
}

#[derive(Default, Clone, Copy)]
struct Evidence {
    old: f64,
    new: f64,
}

impl Evidence {
    fn add(&mut self, recent: bool, information: f64) {
        if recent {
            self.new += information;
        } else {
            self.old += information;
        }
    }

    // Log precision gain on current play plus the reduction in historical
    // share. Two units regularize empty cells by one competitive pair.
    fn gain(self, extra: f64) -> f64 {
        let current = 2. + self.new;
        let total = current + self.old;
        (extra / current).ln_1p() + self.old * extra / (total * (total + extra))
    }
}

pub(super) fn pick(
    state: &TourneyState,
    p: &Posterior,
    ratings: &[f64],
    reserved: &Reservations,
) -> Option<(usize, usize)> {
    if state.time_control != Some(Clock::ONE_PLUS_ONE) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    if !exe.file_name()?.to_str()?.starts_with("policy-") {
        return None;
    }
    let read = |name| std::fs::read(exe.with_file_name(name)).ok();
    let plan: Plan = serde_json::from_slice(&read("speed-study.json")?).ok()?;
    let active: Engine = serde_json::from_slice(&read("active-engine.json")?).ok()?;
    if plan.engine != active.engine_sha256 || state.seed_base != plan.seed {
        return None;
    }
    let scheduler = state.adaptive.as_ref()?;
    let pairs = &scheduler.pairs;
    let last = pairs.iter().rposition(|p| p.reason == "speed_study");
    if plan.baseline_pair > plan.first_pair
        || !due(pairs.len(), plan.first_pair, last)
        || !plan.nqf.is_disjoint(&plan.controls)
    {
        return None;
    }

    let names = &p.names;
    let black = *p.mean.get(names.len())?;
    let mut generation = vec![None; names.len()];
    let mut fast = Vec::new();
    let mut controls = Vec::new();
    for e in &state.entrants {
        if e.engine.is_some() || state.retired.contains(&e.id) {
            continue;
        }
        let Ok(i) = names.binary_search(&e.id) else {
            continue;
        };
        generation[i] = e.generation.as_deref();
        if plan.nqf.contains(&e.id) {
            fast.push(i);
        } else if plan.controls.contains(&e.id) {
            controls.push(i);
        }
    }

    let slots: BTreeMap<_, _> = state.slots.iter().map(|g| (g.id, g)).collect();
    let mut exposure = vec![Evidence::default(); names.len()];
    let mut links = BTreeMap::new();
    let mut meetings = BTreeMap::new();
    for (k, pair) in pairs.iter().enumerate() {
        let (mut a, mut b) = (&pair.agents[0], &pair.agents[1]);
        if plan.controls.contains(a) {
            std::mem::swap(&mut a, &mut b);
        }
        if !plan.nqf.contains(a) || !plan.controls.contains(b) {
            continue;
        }
        let i = names.binary_search(a).ok()?;
        let j = names.binary_search(b).ok()?;
        for id in pair.slot_ids {
            let Some(g) = slots.get(&id) else { continue };
            if g.time_control.or(state.time_control) != Some(Clock::ONE_PLUS_ONE)
                || !matches!(
                    g.status,
                    SlotStatus::Done | SlotStatus::Running | SlotStatus::Pending
                )
            {
                continue;
            }
            // Count commitments as exposure only. They never supply an outcome.
            let color = if g.a_is_black == (&g.model_a == a) {
                black
            } else {
                -black
            };
            let info = information(ratings[i] - ratings[j], color);
            let recent = k >= plan.baseline_pair;
            exposure[i].add(recent, info);
            exposure[j].add(recent, info);
            links
                .entry((generation[i], generation[j]))
                .or_insert_with(Evidence::default)
                .add(recent, info);
            meetings
                .entry((i, j))
                .or_insert_with(Evidence::default)
                .add(recent, 1.);
        }
    }

    let components = &scheduler.coverage_components[0];
    let mut best = None;
    let mut highest = 0.;
    for i in fast {
        for &j in &controls {
            let gap = ratings[i] - ratings[j];
            if components[i] != components[j] || gap.abs() > 180. || !reserved.allows(i, j) {
                continue;
            }
            let extra = information(gap, black) + information(gap, -black);
            let link = links
                .get(&(generation[i], generation[j]))
                .copied()
                .unwrap_or_default();
            let games = meetings.get(&(i, j)).copied().unwrap_or_default();
            let gain = exposure[i].gain(extra) + exposure[j].gain(extra) + link.gain(extra);
            let value = gain / (1. + games.new / 2. + games.old / 6.);
            if value > highest {
                highest = value;
                best = Some((i, j));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    #[test]
    fn missed_budget_does_not_accumulate() {
        assert!(super::due(100, 0, None));
        assert!(!super::due(101, 0, Some(100)));
        assert!(!super::due(105, 105, Some(0)));
    }
}
