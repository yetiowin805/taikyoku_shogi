//! Internal win paths and undirected game counts between generations.
use super::{fast_opponent_weight, slow, Graph, SlotStatus, TourneyState};
use std::collections::BTreeMap;

const LINK_GAMES: usize = 40;

fn identity(n: usize) -> Vec<Vec<bool>> {
    (0..n).map(|i| (0..n).map(|j| i == j).collect()).collect()
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Priority {
    External(usize),
    Internal,
    CloseCycle,
}

pub(super) fn select(
    state: &TourneyState,
    names: &[String],
    labels: &[Option<&str>],
    available: &[bool],
    elo: &[f64],
) -> Option<(usize, usize)> {
    let mut generations = BTreeMap::new();
    let group: Vec<_> = labels
        .iter()
        .map(|label| {
            label.map(|g| {
                let next = generations.len();
                *generations.entry(g).or_insert(next)
            })
        })
        .collect();
    let n = generations.len();
    let mut wins = identity(names.len());
    let mut games = vec![vec![0usize; n]; n];
    let mut meetings = BTreeMap::new();
    for slot in &state.slots {
        if slow(state, slot) {
            continue;
        }
        // Reserve possible paths only for selection, never for reporting.
        let score = match slot.status {
            SlotStatus::Done => slot.score_a,
            SlotStatus::Pending | SlotStatus::Running => Some(0.5),
            _ => None,
        };
        let (Some(score), Ok(i), Ok(j)) = (
            score,
            names.binary_search(&slot.model_a),
            names.binary_search(&slot.model_b),
        ) else {
            continue;
        };
        let (Some(g), Some(h)) = (group[i], group[j]) else {
            continue;
        };
        *meetings.entry((i.min(j), i.max(j))).or_insert(0) += 1;
        if g == h {
            wins[i][j] |= score > 0.;
            wins[j][i] |= score < 1.;
        } else {
            games[g][h] += 1;
            games[h][g] += 1;
        }
    }

    // No cross-generation edges enter this closure, even as intermediate steps.
    let internal = Graph::from_adjacency(wins);
    let mut source = vec![true; names.len()];
    let mut sink = source.clone();
    for (i, row) in internal.reach.iter().enumerate() {
        for (j, &reachable) in row.iter().enumerate() {
            if reachable && internal.component[i] != internal.component[j] {
                sink[i] = false;
                source[j] = false;
            }
        }
    }
    let mut links = identity(n);
    for (row, counts) in links.iter_mut().zip(&games) {
        for (link, &count) in row.iter_mut().zip(counts) {
            *link |= count >= LINK_GAMES;
        }
    }
    let external = Graph::from_adjacency(links);
    let closes = |i: usize, j: usize| source[i] && sink[j] && internal.reach[i][j];
    let mut best = None;
    for (i, &g) in group.iter().enumerate() {
        let Some(g) = g.filter(|_| available[i]) else {
            continue;
        };
        for (j, &h) in group.iter().enumerate().skip(i + 1) {
            let Some(h) = h.filter(|_| available[j]) else {
                continue;
            };
            let priority = if g == h && internal.component[i] != internal.component[j] {
                if closes(i, j) || closes(j, i) {
                    Priority::CloseCycle
                } else {
                    Priority::Internal
                }
            } else if external.component[g] != external.component[h] {
                Priority::External(games[g][h])
            } else {
                continue;
            };
            let prior = meetings.get(&(i, j)).copied().unwrap_or(0);
            let weight = fast_opponent_weight(elo[i], elo[j], prior);
            // Iteration in ascending ID order preserves the first exact tie.
            let key = (priority, weight);
            if best.as_ref().is_none_or(|(old, _)| key > *old) {
                best = Some((key, (i, j)));
            }
        }
    }
    best.map(|(_, pair)| pair)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::training::adaptive::tests::{fixture, result};
    use crate::training::clock::FischerControl;

    #[test]
    fn internal_paths_stay_local_and_external_links_can_be_indirect() {
        let mut s = fixture(4);
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        let labels = [Some("a"), Some("a"), Some("b"), Some("c")];
        let pick = |s: &TourneyState| select(s, &names, &labels, &[true; 4], &[1500.; 4]);
        result(&mut s, 0, 1, 1., 0);
        for k in 0..40 {
            result(&mut s, k as usize % 2, 2, 0.5, k);
            result(&mut s, 2, 3, 0.5, k);
        }
        s.slots.last_mut().unwrap().time_control = Some(FischerControl::FIFTEEN_PLUS_FIVE);
        result(&mut s, 1, 0, 1., 1);
        s.slots.last_mut().unwrap().time_control = Some(FischerControl::FIFTEEN_PLUS_FIVE);
        assert_eq!(pick(&s), Some((0, 1)));
        result(&mut s, 0, 1, 0.5, 2);
        assert_eq!(pick(&s), Some((2, 3)));
        result(&mut s, 3, 2, 1., 3);
        assert_eq!(pick(&s), None);
    }
}
