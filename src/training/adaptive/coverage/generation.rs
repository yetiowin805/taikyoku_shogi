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
    games: usize,
    eligible: [BTreeSet<usize>; 2],
}

impl Demand {
    // Keep the full rosters for evidence, endpoints and opponent selection.
    // Only the calculation of demand uses trimmed ratings or a median.
    fn new(left: &[usize], right: &[usize], elo: &[f64]) -> Option<Self> {
        const TRIM: usize = 5;
        let interior = |side: &[usize]| {
            let mut ids = side.to_vec();
            ids.sort_by(|&i, &j| elo[i].total_cmp(&elo[j]).then(i.cmp(&j)));
            let n = ids.len();
            if n <= 2 * TRIM {
                let median = (elo[ids[(n - 1) / 2]] + elo[ids[n / 2]]) / 2.;
                vec![(None, median)]
            } else {
                ids[TRIM..n - TRIM]
                    .iter()
                    .map(|&i| (Some(i), elo[i]))
                    .collect()
            }
        };
        let a = interior(left);
        let b = interior(right);
        // Color-neutral expected score of 95% means 19:1 odds.
        let max_gap = SCALE * 19_f64.ln();
        let mut result = Self::default();
        for &(i, x) in &a {
            for &(j, y) in &b {
                if (x - y).abs() <= max_gap {
                    let (Some(i), Some(j)) = (i, j) else {
                        return Some(result);
                    };
                    result.games = (result.games + 4).min(40);
                    // Keep counting eligible players after reaching the game cap.
                    result.eligible[0].insert(i);
                    result.eligible[1].insert(j);
                }
            }
        }
        // Large rosters always check endpoints, even without overlap.
        (left.len() > 2 * TRIM && right.len() > 2 * TRIM).then_some(result)
    }
}

impl Demand {
    // Remaining games, distinct agents from each side, and combined breadth.
    fn missing(&self, seen: &Evidence) -> [usize; 4] {
        let [a, b] = self.eligible.each_ref().map(BTreeSet::len);
        let [x, y] = seen.participants.each_ref().map(BTreeSet::len);
        let total = if a >= 4 || b >= 4 { 8 } else { a + b };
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
            let Some(target) = Demand::new(left, right, elo) else {
                continue;
            };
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
    fn trimming_changes_demand_but_preserves_endpoint_checks() {
        let mut ratings = [1500.; 22];
        let left: Vec<_> = (0..11).collect();
        let right: Vec<_> = (11..22).collect();
        ratings[5] = 3000.;
        ratings[10] = 300.;
        let demand = Demand::new(&left, &right, &ratings).unwrap();
        assert!(demand.games > 0);
        assert!(!demand.eligible[0].contains(&5));
        ratings[..10].fill(3000.);
        assert_eq!(Demand::new(&left, &right, &ratings).unwrap().games, 0);
    }

    #[test]
    fn median_checks_ignore_trimmed_outliers_and_never_create_volume() {
        let mut ratings = [1500.; 14];
        let large: Vec<_> = (2..14).collect();
        ratings[0] = 500.;
        ratings[1] = 2500.;
        let demand = Demand::new(&[0, 1], &large, &ratings).unwrap();
        assert_eq!(demand.missing(&Evidence::default()), [0; 4]);
        ratings[2] = 500.;
        assert!(Demand::new(&[0], &large, &ratings).is_none());
        assert!(Demand::new(&[0], &[1], &ratings).is_none());
    }

    #[test]
    fn endpoints_follow_ratings_and_skip_busy_opponents() {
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
    }
}
