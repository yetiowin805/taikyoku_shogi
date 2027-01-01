//! Optional, finite list of proposals next to an installed rolling policy.
//! No plan, stale plan or unreadable plan => normal scheduling. No side writes.
use super::{Clock, Reservations, TourneyState};
use serde::Deserialize;

#[derive(Deserialize)]
struct Plan {
    engine: String,
    seed: u64,
    first_pair: usize,
    candidates: Vec<[String; 2]>,
}

#[derive(Deserialize)]
struct Engine {
    engine_sha256: String,
}

fn due(total: usize, first: usize, last: Option<usize>) -> bool {
    // No catch-up bursts when connectivity or stale candidates blocked a pick.
    total.saturating_sub(first.max(last.map_or(0, |i| i + 1))) >= 31
}

pub(super) fn pick(
    state: &TourneyState,
    names: &[String],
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
    if !due(pairs.len(), plan.first_pair, last) {
        return None;
    }
    let recent = pairs.get(plan.first_pair..)?;
    let eligible = |id: &String| {
        !state.retired.contains(id)
            && state
                .entrants
                .iter()
                .any(|e| &e.id == id && e.engine.is_none())
    };
    for [a, b] in plan.candidates {
        let (Ok(i), Ok(j)) = (names.binary_search(&a), names.binary_search(&b)) else {
            continue;
        };
        if reserved.allows(i, j)
            && scheduler.coverage_components[0][i] == scheduler.coverage_components[0][j]
            && (ratings[i] - ratings[j]).abs() <= 180.
            && eligible(&a)
            && eligible(&b)
            && !recent
                .iter()
                .any(|p| p.agents.contains(&a) && p.agents.contains(&b))
        {
            return Some((i, j));
        }
    }
    None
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
