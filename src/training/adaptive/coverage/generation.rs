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
    fn adds_participant(seen: &Evidence, missing: [usize; 4], i: usize, j: usize) -> bool {
        let [_, left, right, total] = missing;
        ((left > 0 || total > 0) && !seen.participants[0].contains(&i))
            || ((right > 0 || total > 0) && !seen.participants[1].contains(&j))
    }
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
    let mut participants = None;
    let mut volume = None;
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
                    let best = if Demand::adds_participant(seen, missing, i, j) {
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
    participants.or(volume).map(|(_, pair)| pair)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_participants_come_before_closer_repeats() {
        use crate::training::adaptive::tests::{fixture, result};
        let mut state = fixture(3);
        result(&mut state, 0, 1, 0.5, 1);
        let names: Vec<_> = state.entrants.iter().map(|e| e.id.clone()).collect();
        let labels = [Some("a"), Some("b"), Some("b")];
        let pick = |s: &TourneyState, free: &[bool]| {
            select(s, &names, &labels, free, &[1500., 1500., 1700.])
        };
        assert_eq!(pick(&state, &[true; 3]), Some((0, 2)));
        assert_eq!(pick(&state, &[true, true, false]), Some((0, 1)));
        result(&mut state, 2, 0, 0.5, 2);
        state.slots[1].status = SlotStatus::Pending;
        state.slots[1].score_a = None;
        assert_eq!(pick(&state, &[true; 3]), Some((0, 1)));
    }
}
