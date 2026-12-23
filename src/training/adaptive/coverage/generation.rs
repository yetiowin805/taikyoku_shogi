//! Coverage between generations uses the current combined ratings to determine
//! demand. Earlier games still count if either player's rating has since moved.
use super::{fast_opponent_weight, SlotStatus, TourneyState, SCALE};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Evidence {
    games: usize,
    participants: [BTreeSet<usize>; 2],
}

impl Evidence {
    // The higher minimum and lower maximum each need a game against
    // the other generation. Re-evaluate both even when volume is complete.
    fn missing_extremes(&self, left: &[usize], right: &[usize], elo: &[f64]) -> BTreeSet<usize> {
        let mut due = BTreeSet::new();
        for high in [false, true] {
            // Rosters are in ID order, so min_by breaks rating ties by ID.
            let value = |i: usize| if high { -elo[i] } else { elo[i] };
            let endpoint = |side: &[usize]| {
                *side
                    .iter()
                    .min_by(|&&a, &&b| value(a).total_cmp(&value(b)))
                    .unwrap()
            };
            let (i, j) = (endpoint(left), endpoint(right));
            if value(i) > value(j) && !self.participants[0].contains(&i) {
                due.insert(i);
            }
            if value(j) > value(i) && !self.participants[1].contains(&j) {
                due.insert(j);
            }
        }
        due
    }

    fn add(&mut self, i: usize, j: usize) {
        self.games += 1;
        self.participants[0].insert(i);
        self.participants[1].insert(j);
    }
}

#[derive(Default)]
struct Demand {
    roster_size: usize,
    games: usize,
    eligible: [BTreeSet<usize>; 2],
}

impl Demand {
    fn new(left: &[usize], right: &[usize], elo: &[f64]) -> Self {
        let mut result = Self {
            roster_size: left.len() + right.len(),
            ..Self::default()
        };
        // Color-neutral expected score of 95% means 19:1 odds.
        let max_gap = SCALE * 19_f64.ln();
        // Exclude only the bottom five from demand. Evidence, endpoints and
        // opponent selection still use both full rosters.
        let ranked = |side: &[usize]| {
            let mut ids = side.to_vec();
            ids.sort_by(|&i, &j| elo[i].total_cmp(&elo[j]).then(i.cmp(&j)));
            ids
        };
        let left = ranked(left);
        let right = ranked(right);
        for &i in left.iter().skip(5) {
            for &j in right.iter().skip(5) {
                if (elo[i] - elo[j]).abs() <= max_gap {
                    result.games = (result.games + 4).min(40);
                    // Keep counting eligible players after reaching the game cap.
                    result.eligible[0].insert(i);
                    result.eligible[1].insert(j);
                }
            }
        }
        result
    }
}

impl Demand {
    // Remaining games, distinct agents from each side, and combined breadth.
    fn missing(&self, seen: &Evidence) -> [usize; 4] {
        let [a, b] = self.eligible.each_ref().map(BTreeSet::len);
        let [x, y] = seen.participants.each_ref().map(BTreeSet::len);
        let total = if a >= 4 || b >= 4 {
            8usize.min(self.roster_size)
        } else {
            a + b
        };
        [
            self.games.saturating_sub(seen.games),
            a.min(4).saturating_sub(x),
            b.min(4).saturating_sub(y),
            total.saturating_sub(x + y),
        ]
    }
    fn adds_participant(seen: &Evidence, missing: [usize; 4], i: usize, j: usize) -> bool {
        let [_, left, right, total] = missing;
        ((left > 0 || total > 0) && !seen.participants[0].contains(&i))
            || ((right > 0 || total > 0) && !seen.participants[1].contains(&j))
    }
}

fn closest(agent: usize, opponents: &[usize], elo: &[f64], available: &[bool]) -> Option<usize> {
    let gap = |i: usize| (elo[i] - elo[agent]).abs();
    opponents
        .iter()
        .copied()
        .filter(|&i| available[i])
        .min_by(|&i, &j| gap(i).total_cmp(&gap(j)))
}

pub(super) fn select(
    state: &TourneyState,
    names: &[String],
    labels: &[Option<&str>],
    available: &[bool],
    elo: &[f64],
) -> Option<(usize, usize)> {
    let mut groups = BTreeMap::<&str, Vec<usize>>::new();
    for (i, label) in labels.iter().enumerate() {
        if let Some(g) = label {
            groups.entry(g).or_default().push(i);
        }
    }
    let mut evidence = BTreeMap::new();
    let mut meetings = BTreeMap::new();
    // Both clocks contribute one game per leg, including across components.
    // Reserve unfinished legs here only, without assigning them a result.
    for slot in &state.slots {
        if !matches!(
            slot.status,
            SlotStatus::Done | SlotStatus::Running | SlotStatus::Pending
        ) {
            continue;
        }
        let (Ok(i), Ok(j)) = (
            names.binary_search(&slot.model_a),
            names.binary_search(&slot.model_b),
        ) else {
            continue;
        };
        let (Some(g), Some(h)) = (labels[i], labels[j]) else {
            continue;
        };
        if g == h {
            continue;
        }
        let (key, x, y) = if g < h {
            ((g, h), i, j)
        } else {
            ((h, g), j, i)
        };
        evidence
            .entry(key)
            .or_insert_with(Evidence::default)
            .add(x, y);
        *meetings.entry((x, y)).or_insert(0usize) += 1;
    }
    // Keep the best volume-only fallback for times when all useful new
    // participants are busy. Within each tier the matchup formula decides.
    let mut extremes = None;
    let mut participants = None;
    let mut volume = None;
    for (&g, left) in &groups {
        for (&h, right) in &groups {
            if g >= h {
                continue;
            }
            let target = Demand::new(left, right, elo);
            let seen = evidence.entry((g, h)).or_default();
            let due = seen.missing_extremes(left, right, elo);
            let missing = target.missing(seen);
            if due.is_empty() && missing == [0; 4] {
                continue;
            }
            let endpoint_pairs: BTreeSet<_> = due
                .iter()
                .filter_map(|&k| {
                    if labels[k] == Some(g) {
                        Some((k, closest(k, right, elo, available)?))
                    } else {
                        Some((closest(k, left, elo, available)?, k))
                    }
                })
                .collect();
            for &i in left {
                if !available[i] {
                    continue;
                }
                for &j in right {
                    if !available[j] {
                        continue;
                    }
                    let best = if endpoint_pairs.contains(&(i, j)) {
                        &mut extremes
                    } else if due.contains(&i) || due.contains(&j) {
                        continue;
                    } else if Demand::adds_participant(seen, missing, i, j) {
                        &mut participants
                    } else if missing[0] > 0 {
                        &mut volume
                    } else {
                        continue;
                    };
                    let prior = meetings.get(&(i, j)).copied().unwrap_or(0);
                    let weight = fast_opponent_weight(elo[i], elo[j], prior);
                    let pair = (i.min(j), i.max(j));
                    if best.is_none_or(|(w, ids)| weight > w || (weight == w && pair < ids)) {
                        *best = Some((weight, pair));
                    }
                }
            }
        }
    }
    extremes.or(participants).or(volume).map(|(_, pair)| pair)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demand_retains_the_leaders_and_excludes_low_outliers() {
        let mut ratings = [1000.; 12];
        ratings[0] = 2500.;
        ratings[6] = 2500.;
        let left = [0, 1, 2, 3, 4, 5];
        let right = [6, 7, 8, 9, 10, 11];
        let demand = Demand::new(&left, &right, &ratings);
        assert!(demand.games > 0);
        assert_eq!(demand.eligible, [BTreeSet::from([0]), BTreeSet::from([6])]);
        ratings[6] = 4000.;
        assert_eq!(Demand::new(&left, &right, &ratings).games, 0);
    }

    #[test]
    fn endpoints_follow_ratings_and_respect_reservations() {
        use crate::training::adaptive::tests::{fixture, result};
        let mut state = fixture(3);
        assert_eq!(
            closest(
                0,
                &[1, 2, 3],
                &[1500., 1300., 1500.8, 1500.1],
                &[true, true, true, false]
            ),
            Some(2)
        );
        let mut seen = Evidence::default();
        let due = |seen: &Evidence, r: [f64; 4]| seen.missing_extremes(&[0, 1], &[2, 3], &r);
        assert_eq!(due(&seen, [0., 300., 100., 200.]), BTreeSet::from([2, 3]));
        seen.add(0, 2);
        assert_eq!(due(&seen, [0., 300., 100., 200.]), BTreeSet::from([3]));
        assert_eq!(due(&seen, [0., 150., 100., 200.]), BTreeSet::from([1]));
        let names: Vec<_> = state.entrants.iter().map(|e| e.id.clone()).collect();
        let labels = [Some("a"), Some("b"), Some("b")];
        let pick = |s: &TourneyState, free: &[bool]| {
            select(s, &names, &labels, free, &[1600., 1500., 1700.])
        };
        assert_eq!(pick(&state, &[true, true, false]), Some((0, 1)));
        result(&mut state, 2, 0, 0.5, 2);
        state.slots[0].status = SlotStatus::Pending;
        state.slots[0].score_a = None;
        assert_eq!(pick(&state, &[true; 3]), None);
    }
}
