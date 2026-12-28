//! Internal win paths and undirected game counts between generations.
use super::{fast_opponent_weight, in_range, slow, Graph, SlotStatus, TourneyState};
use crate::training::adaptive::MAX_COVERAGE_GAP;
use std::collections::{BTreeMap, BTreeSet};

const LINK_GAMES: usize = 100;
const ENDPOINT_GAMES: usize = 4;

fn identity(n: usize) -> Vec<Vec<bool>> {
    (0..n).map(|i| (0..n).map(|j| i == j).collect()).collect()
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Priority {
    External(usize, usize),
    Internal,
    CloseCycle,
}

struct ExternalPolicy {
    limit: Vec<Vec<f64>>,
    possible: Vec<Vec<bool>>,
    bridges: BTreeSet<(usize, usize)>,
}

impl ExternalPolicy {
    fn new(members: &[Vec<usize>], endpoint: &[bool], elo: &[f64]) -> Self {
        let n = members.len();
        // Only an isolated endpoint gets a wider limit, determined by the full
        // opposing roster. A reservation cannot make a farther opponent eligible.
        let mut limit = vec![vec![MAX_COVERAGE_GAP; n]; elo.len()];
        let mut possible = vec![vec![false; n]; n];
        for (g, ids) in members.iter().enumerate() {
            for &i in ids {
                for (h, others) in members.iter().enumerate() {
                    if g == h || (possible[g][h] && !endpoint[i]) {
                        continue;
                    }
                    let nearest = others
                        .iter()
                        .map(|&j| (elo[i] - elo[j]).abs())
                        .fold(f64::INFINITY, f64::min);
                    possible[g][h] |= nearest <= MAX_COVERAGE_GAP;
                    if endpoint[i] {
                        limit[i][h] = nearest.max(MAX_COVERAGE_GAP);
                    }
                }
            }
        }

        // Discover isolation before adding any exceptions, so an incoming
        // bridge cannot suppress another generation's own designated pair.
        let isolated: Vec<_> = possible.iter().map(|row| !row.contains(&true)).collect();
        let mut bridges = BTreeSet::new();
        for (g, ids) in members.iter().enumerate() {
            if !isolated[g] {
                continue;
            }
            let Some((h, j)) = members
                .iter()
                .enumerate()
                .filter(|(h, _)| *h != g)
                .map(|(h, others)| (h, others[0]))
                .min_by(|&(_, a), &(_, b)| elo[b].total_cmp(&elo[a]).then(a.cmp(&b)))
            else {
                continue;
            };
            let i = ids[ids.len() - 1];
            bridges.insert((i.min(j), i.max(j)));
            possible[g][h] = true;
            possible[h][g] = true;
        }
        Self {
            limit,
            possible,
            bridges,
        }
    }
}

pub(super) fn select(
    state: &TourneyState,
    names: &[String],
    labels: &[Option<&str>],
    available: &[bool],
    elo: &[f64],
    reserved: &super::Reservations,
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
    // Rank the full roster, including agents already playing. A change in rank can reopen a link.
    let mut members = vec![Vec::new(); n];
    for (i, &g) in group.iter().enumerate() {
        if let Some(g) = g {
            members[g].push(i);
        }
    }
    let mut endpoint = vec![false; names.len()];
    for ids in &mut members {
        ids.sort_by(|&i, &j| elo[j].total_cmp(&elo[i]).then(i.cmp(&j)));
        endpoint[ids[0]] = true;
        endpoint[ids[ids.len() - 1]] = true;
    }
    let policy = ExternalPolicy::new(&members, &endpoint, elo);
    let counts_for =
        |i: usize, j: usize, h: usize| endpoint[i] && (elo[i] - elo[j]).abs() <= policy.limit[i][h];
    let volume = |i: usize, j: usize| {
        in_range(elo[i], elo[j]) || policy.bridges.contains(&(i.min(j), i.max(j)))
    };
    let mut against = vec![vec![0usize; n]; names.len()];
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
            against[i][h] += usize::from(counts_for(i, j, h));
            against[j][g] += usize::from(counts_for(j, i, g));
            if volume(i, j) {
                games[g][h] += 1;
                games[h][g] += 1;
            }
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
    let covered = |g: usize, h: usize| {
        members[g]
            .iter()
            .all(|&i| !endpoint[i] || against[i][h] >= ENDPOINT_GAMES)
    };
    for (g, row) in links.iter_mut().enumerate() {
        for (h, link) in row.iter_mut().enumerate() {
            *link |= games[g][h] >= LINK_GAMES && covered(g, h) && covered(h, g);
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
            let Some(h) = h.filter(|_| available[j] && reserved.allows(i, j)) else {
                continue;
            };
            let priority = if g == h && internal.component[i] != internal.component[j] {
                if closes(i, j) || closes(j, i) {
                    Priority::CloseCycle
                } else {
                    Priority::Internal
                }
            } else if external.component[g] != external.component[h] && policy.possible[g][h] {
                // More games first naturally puts every 100+ repair ahead of
                // volume work. Once full, only schedule useful endpoint games.
                let progress = usize::from(counts_for(i, j, h) && against[i][h] < ENDPOINT_GAMES)
                    + usize::from(counts_for(j, i, g) && against[j][g] < ENDPOINT_GAMES);
                if progress == 0 && (games[g][h] >= LINK_GAMES || !volume(i, j)) {
                    continue;
                }
                Priority::External(games[g][h], progress)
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
    fn only_the_nearest_distant_opponent_can_fill_an_endpoint() {
        let mut s = fixture(4);
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        let labels = [Some("a"), Some("a"), Some("b"), Some("b")];
        let elo = [1500., 1500. + MAX_COVERAGE_GAP + 1., 1300., 1400.];
        let pick =
            |s: &TourneyState| select(s, &names, &labels, &[true; 4], &elo, &Default::default());
        result(&mut s, 0, 1, 0.5, 0);
        result(&mut s, 2, 3, 0.5, 1);
        for k in 0..LINK_GAMES - 1 {
            result(&mut s, 0, 2 + k % 2, 1., k as u64);
        }
        for k in 0..ENDPOINT_GAMES as u64 {
            result(&mut s, 1, 2, 1., k);
        }
        let mut full = s.clone();
        result(&mut full, 0, 3, 1., 0);
        // Full volume and games against a farther rival still leave the endpoint short.
        assert!(pick(&full).is_some());
        for k in 0..ENDPOINT_GAMES as u64 {
            result(&mut s, 1, 3, 1., k);
        }
        // The far pair satisfies the endpoint alone. A sweep still qualifies.
        assert!(pick(&s).is_some());
        result(&mut s, 0, 3, 1., 0);
        assert_eq!(pick(&s), None);
    }

    #[test]
    fn internal_paths_stay_local_and_external_links_can_be_indirect() {
        let mut s = fixture(4);
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        let labels = [Some("a"), Some("a"), Some("b"), Some("c")];
        let pick = |s: &TourneyState| {
            select(
                s,
                &names,
                &labels,
                &[true; 4],
                &[1500.; 4],
                &Default::default(),
            )
        };
        result(&mut s, 0, 1, 1., 0);
        for k in 0..LINK_GAMES as u64 {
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

    #[test]
    fn a_new_endpoint_reopens_the_largest_link_first() {
        let mut s = fixture(5);
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        let labels = [Some("a"), Some("a"), Some("a"), Some("b"), Some("c")];
        result(&mut s, 0, 1, 0.5, 0);
        result(&mut s, 1, 2, 0.5, 1);
        for k in 0..LINK_GAMES as u64 {
            result(&mut s, (k as usize % 2) * 2, 3, 0.5, k);
            result(&mut s, (k as usize % 2) * 2, 4, 0.5, k);
        }
        result(&mut s, 0, 4, 0.5, 1);
        let pick = |s: &TourneyState, elo: &[f64]| {
            select(s, &names, &labels, &[true; 5], elo, &Default::default())
        };
        assert_eq!(pick(&s, &[5., 4., 3., 2., 1.]), None);
        let changed = [5., 2., 3., 2., 1.];
        for k in 0..ENDPOINT_GAMES as u64 {
            assert_eq!(pick(&s, &changed), Some((1, 4)));
            result(&mut s, 1, 4, 0.5, k);
        }
        assert_eq!(pick(&s, &changed), Some((1, 3)));
    }
}
