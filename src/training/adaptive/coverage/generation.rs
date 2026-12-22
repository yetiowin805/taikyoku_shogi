//! Coverage between generations uses the current combined ratings to determine
//! demand. Earlier games still count if either player's rating has since moved.
use super::{fast_opponent_weight, SlotStatus, TourneyState};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Evidence {
    games: usize,
    participants: [BTreeSet<usize>; 2],
}

impl Evidence {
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
        for &i in left {
            for &j in right {
                if (elo[i] - elo[j]).abs() <= 800. {
                    result.games = (result.games + 10).min(100);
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
        let total = if a >= 5 || b >= 5 {
            10usize.min(self.roster_size)
        } else {
            a + b
        };
        [
            self.games.saturating_sub(seen.games),
            a.min(5).saturating_sub(x),
            b.min(5).saturating_sub(y),
            total.saturating_sub(x + y),
        ]
    }
    fn progress(&self, seen: &Evidence, missing: [usize; 4], i: usize, j: usize) -> usize {
        let left = usize::from(!seen.participants[0].contains(&i));
        let right = usize::from(!seen.participants[1].contains(&j));
        // Each new participant counts once even when it helps both the
        // per-generation minimum and the combined participation target.
        usize::from(missing[0] > 0)
            + (left.min(missing[1]) + right.min(missing[2])).max((left + right).min(missing[3]))
    }
}

#[derive(Clone, Copy)]
struct Choice {
    progress: usize,
    priority: f64,
    weight: f64,
    players: (usize, usize),
}

impl Choice {
    fn better_than(&self, other: &Self) -> bool {
        self.progress
            .cmp(&other.progress)
            .then_with(|| self.priority.total_cmp(&other.priority))
            .then_with(|| other.players.0.cmp(&self.players.0))
            .then_with(|| self.weight.total_cmp(&other.weight))
            .then_with(|| other.players.1.cmp(&self.players.1))
            .is_gt()
    }
}

pub(super) fn select(
    state: &TourneyState,
    names: &[String],
    labels: &[Option<&str>],
    available: &[bool],
    elo: &[f64],
    deviations: &[f64],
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
    let mut best: Option<Choice> = None;
    for (&g, left) in &groups {
        for (&h, right) in &groups {
            if g >= h {
                continue;
            }
            let target = Demand::new(left, right, elo);
            if target.games == 0 {
                continue;
            }
            let seen = evidence.entry((g, h)).or_default();
            let missing = target.missing(seen);
            if missing == [0; 4] {
                continue;
            }
            for &i in left {
                if !available[i] {
                    continue;
                }
                for &j in right {
                    if !available[j] {
                        continue;
                    }
                    let progress = target.progress(seen, missing, i, j);
                    if progress == 0 {
                        continue;
                    }
                    let score = |k: usize| elo[k] + deviations[k];
                    let players = if score(i) > score(j) || (score(i) == score(j) && i < j) {
                        (i, j)
                    } else {
                        (j, i)
                    };
                    let prior = meetings.get(&(i, j)).copied().unwrap_or(0);
                    let choice = Choice {
                        progress,
                        priority: score(players.0),
                        weight: fast_opponent_weight(elo[i], elo[j], prior),
                        players,
                    };
                    if best.as_ref().is_none_or(|prev| choice.better_than(prev)) {
                        best = Some(choice);
                    }
                }
            }
        }
    }
    best.map(|c| c.players)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dynamic_window_and_cap_count_distinct_cross_pairs() {
        let mut elo = [0.; 14];
        elo[1] = 800.;
        elo[2] = 800.1;
        assert_eq!(Demand::new(&[0], &[1, 2], &elo).games, 10);
        assert_eq!(Demand::new(&[0], &[2], &elo).games, 0);
        elo[2] = 799.;
        assert_eq!(Demand::new(&[0], &[1, 2], &elo).games, 20);
        let target = Demand::new(&[0, 1, 2, 3, 4, 5, 6], &[7, 8, 9, 10, 11, 12, 13], &elo);
        assert_eq!(target.games, 100);
        assert_eq!(target.eligible[0].len(), 7);
        let mut seen = Evidence::default();
        for _ in 0..100 {
            seen.add(0, 7);
        }
        let missing = target.missing(&seen);
        assert_eq!(missing, [0, 4, 4, 8]);
        assert_eq!(target.progress(&seen, missing, 0, 7), 0);
        assert_eq!(target.progress(&seen, missing, 1, 8), 2);
        for i in 1..5 {
            seen.add(i, i + 7);
        }
        assert_eq!(target.missing(&seen), [0; 4]);
    }
    #[test]
    fn asymmetric_representation_needs_ten_across_both_sides() {
        let mut elo = [0.; 12];
        elo[2] = 1200.;
        let target = Demand::new(&[0, 1, 2], &(3..12).collect::<Vec<_>>(), &elo);
        let mut seen = Evidence::default();
        for j in 3..10 {
            seen.add(0, j);
        }
        for _ in 0..93 {
            seen.add(1, 3);
        }
        assert_eq!(target.missing(&seen), [0, 0, 0, 1]);
        seen.add(0, 10);
        assert_eq!(target.missing(&seen), [0; 4]);
    }

    #[test]
    fn small_groups_count_any_participant_even_outside_the_window() {
        let target = Demand::new(&[0, 1], &[2, 3], &[0., 1000., 0., 0.]);
        let mut seen = Evidence::default();
        for _ in 0..20 {
            seen.add(1, 2);
        }
        assert_eq!(target.missing(&seen), [0, 0, 1, 1]);
        seen.add(1, 3);
        assert_eq!(target.missing(&seen), [0; 4]);
    }
}
