//! Additional 1+1 evidence after basic coverage. Recompute against today's
//! combined ranking, using completed fast games only.
use super::{Deserialize, Record, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeSet;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Comparisons {
    pub credits: usize,
    pub required: usize,
    /// Always false on refresh. Older rolling coordinators require this field.
    pub external_missing: bool,
    pub nearby_games: usize,
    pub nearby_opponents: usize,
    pub missing_representatives: usize,
    pub counters: usize,
    pub next: Option<(Check, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Records,
    Nearby,
    Representatives,
    Counters,
}

impl Check {
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Records => "fast_records",
            Self::Nearby => "fast_nearby",
            Self::Representatives => "fast_representatives",
            Self::Counters => "fast_counters",
        }
    }
}

pub(super) struct Field<'a> {
    pub names: &'a [String],
    pub ratings: &'a [f64],
    pub rank: &'a [usize],
    pub representatives: BTreeSet<usize>,
}

// Head-to-head performance of the agent seeking credit. With g games and
// margin m, the score fraction is (g+m)/(2g). A perfect record gives +∞.
fn record_priority(games: usize, margin: i32, opponent_elo: f64) -> (u8, Reverse<usize>, f64) {
    // The candidate list already runs strongest first. Equal keys retain that order.
    if games == 0 {
        return (0, Reverse(0), 0.);
    }
    if margin == 0 {
        return (1, Reverse(0), 0.);
    }
    let n = games as f64;
    let m = f64::from(margin);
    let performance = opponent_elo + 400. * ((n + m) / (n - m)).log10();
    if margin == 1 {
        (2, Reverse(0), performance)
    } else {
        (3, Reverse(games), -performance)
    }
}

impl Field<'_> {
    fn nearby(&self, place: usize) -> Vec<usize> {
        let a = self.rank[place];
        let mut peers: Vec<_> = self
            .rank
            .iter()
            .copied()
            .filter(|&b| b != a && (self.ratings[b] - self.ratings[a]).abs() <= 100.)
            .collect();
        // With one neighbor the adjacent rank on the other side is absent
        // from the set. At either extreme walk inward instead.
        if peers.len() < 2 {
            for pos in [
                place.checked_sub(1),
                Some(place + 1),
                place.checked_sub(2),
                Some(place + 2),
            ]
            .into_iter()
            .flatten()
            {
                if let Some(&i) = self.rank.get(pos) {
                    if !peers.contains(&i) {
                        peers.push(i);
                        if peers.len() == 2 {
                            break;
                        }
                    }
                }
            }
        }
        peers
    }

    pub(super) fn assess(
        &self,
        place: usize,
        record: &Record,
        reserved: &super::Reservations,
    ) -> Comparisons {
        let a = self.rank[place];
        let games = |b: usize| record.opponents.get(&b).copied().unwrap_or(0);
        let margin = |b: usize| record.margins.get(&b).copied().unwrap_or(0);
        let above = &self.rank[..place];
        let higher = |b: usize| self.ratings[b] > self.ratings[a];
        let credited = |b: usize| {
            margin(b) < 0 || (games(b) >= 24 && (higher(b) || (place == 1 && b == self.rank[0])))
        };
        let mut report = Comparisons {
            required: place.min(2),
            ..Default::default()
        };
        let mut next = None;
        if place > 0 {
            for &b in self.rank {
                if a != b && (place != 1 || b == self.rank[0]) && credited(b) {
                    report.credits += 1;
                }
            }
            let limit = if place == 1 { 1 } else { 2 };
            let in_flight = reserved.record_pairs.get(&a).copied().unwrap_or(0);
            if report.credits < report.required && in_flight < limit {
                let key = |b: usize| record_priority(games(b), margin(b), self.ratings[b]);
                let candidate = above
                    .iter()
                    .copied()
                    .filter(|&b| (higher(b) || place == 1) && !credited(b) && reserved.allows(a, b))
                    .min_by(|&i, &j| {
                        let (ti, ni, pi) = key(i);
                        let (tj, nj, pj) = key(j);
                        (ti, ni).cmp(&(tj, nj)).then_with(|| pi.total_cmp(&pj))
                    });
                if let Some(b) = candidate {
                    next = Some((Check::Records, b));
                }
            }
        }
        let peers = self.nearby(place);
        report.nearby_games = peers.iter().map(|&b| games(b)).sum();
        report.nearby_opponents = peers.iter().filter(|&&b| games(b) > 0).count();
        if next.is_none() && (report.nearby_games < 10 || report.nearby_opponents < 2) {
            // Fewest games first also picks a new rival if only one has been faced.
            let gap = |n: usize| (self.ratings[a] - self.ratings[n]).abs();
            let target = peers
                .into_iter()
                .filter(|&b| reserved.allows(a, b) && (report.nearby_games < 10 || games(b) == 0))
                .min_by(|&i, &j| {
                    games(i)
                        .cmp(&games(j))
                        .then_with(|| gap(i).total_cmp(&gap(j)))
                });
            if let Some(b) = target {
                next = Some((Check::Nearby, b));
            }
        }
        if place == 0 {
            let mut counters = vec![];
            for &b in &self.rank[1..] {
                if reserved.allows(a, b) && self.representatives.contains(&b) && games(b) < 4 {
                    report.missing_representatives += 1;
                    next.get_or_insert((Check::Representatives, b));
                }
                // Opponent score = (games - leader margin) / (2 * games).
                if reserved.allows(a, b)
                    && (1..24).contains(&games(b))
                    && -2 * i64::from(margin(b)) >= games(b) as i64
                {
                    counters.push(b);
                }
            }
            report.counters = counters.len();
            if let Some(&b) = counters.iter().min_by(|&&i, &&j| {
                (i64::from(margin(i)) * games(j) as i64)
                    .cmp(&(i64::from(margin(j)) * games(i) as i64))
                    .then_with(|| games(i).cmp(&games(j)))
                    .then_with(|| self.ratings[i].total_cmp(&self.ratings[j]))
            }) {
                // Take the strongest counter first, including when that opponent
                // also satisfies the leader's other requirements.
                next = Some((Check::Counters, b));
            }
        }
        report.next = next.map(|(why, b)| (why, self.names[b].clone()));
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assess(rank: &[usize], place: usize, scores: &[(usize, usize, i32)]) -> Comparisons {
        let names: Vec<_> = (0..6).map(|i| i.to_string()).collect();
        let mut ratings = vec![0.; 6];
        for (n, &i) in rank.iter().enumerate() {
            ratings[i] = 1500. - n as f64 * 20.;
        }
        let mut r = Record::default();
        for &(b, n, m) in scores {
            r.opponents.insert(b, n);
            r.margins.insert(b, m);
        }
        Field {
            names: &names,
            ratings: &ratings,
            rank,
            representatives: BTreeSet::from([0, 2]),
        }
        .assess(place, &r, &Default::default())
    }
    const ORDER: &[usize] = &[0, 1, 2, 3, 4, 5];

    #[test]
    fn records_recheck_rank_without_generation_restrictions() {
        let next =
            |place, scores: &[(usize, usize, i32)]| assess(ORDER, place, scores).next.unwrap().1;
        assert_eq!(next(4, &[(0, 22, 0), (1, 4, 0)]), "2");
        assert_eq!(
            next(4, &[(0, 12, 0), (1, 20, 0), (2, 20, 0), (3, 4, 0)]),
            "0"
        );
        assert_eq!(next(4, &[(0, 24, 0)]), "1");
        assert_eq!(next(5, &[(0, 24, 0)]), "1");
        let both = assess(ORDER, 5, &[(0, 24, -2), (1, 4, -2)]);
        assert_eq!(both.credits, 2);
        assert!(!both.external_missing);
        assert_eq!(both.next, None);
        assert_eq!(assess(ORDER, 5, &[(0, 24, 0), (1, 24, 0)]).next, None);
        let mixed = assess(ORDER, 4, &[(0, 24, 0), (5, 2, -2)]);
        assert_eq!(mixed.credits, 2);
        assert!(!mixed.external_missing);
        let changed = assess(&[1, 2, 3, 4, 0, 5], 3, &[(0, 24, 0), (5, 2, -2)]);
        assert_eq!(changed.credits, 1);
        assert_eq!(changed.next.unwrap().1, "1");
        let second = assess(ORDER, 1, &[(2, 24, -4)]);
        assert!(!second.external_missing);
        assert_eq!(second.next.unwrap().1, "0");
        assert_eq!(
            assess(ORDER, 1, &[(0, 24, 0)]).next,
            Some((Check::Nearby, "2".into()))
        );
        assert_eq!(assess(ORDER, 1, &[(0, 24, 0), (2, 4, 0)]).next, None);
    }

    #[test]
    fn records_use_the_seeking_agents_performance_after_even_series() {
        let pick = |scores: &[(usize, usize, i32)]| assess(ORDER, 3, scores).next.unwrap().1;
        assert_eq!(pick(&[(0, 2, 1), (1, 4, 0), (2, 8, 0)]), "1");
        assert_eq!(pick(&[(0, 2, 1), (1, 10, 1), (2, 2, 1)]), "1");
        assert_eq!(pick(&[(0, 6, 2), (1, 8, 2), (2, 8, 4)]), "2");
        assert_eq!(pick(&[(0, 22, 2), (1, 18, 6), (2, 4, 4)]), "0");
    }

    #[test]
    fn peers_include_boundary_and_fill_the_missing_side() {
        let names: Vec<_> = (0..6).map(|i| i.to_string()).collect();
        let f = Field {
            names: &names,
            ratings: &[2000., 1800., 1700., 1400., 1100., 1090.],
            rank: ORDER,
            representatives: BTreeSet::new(),
        };
        assert_eq!(f.nearby(0), [1, 2]);
        assert_eq!(f.nearby(1), [2, 0]);
        assert_eq!(f.nearby(2), [1, 3]);
        assert_eq!(f.nearby(3), [2, 4]);
        assert_eq!(f.nearby(5), [4, 3]);
        assert_eq!(assess(ORDER, 3, &[(0, 4, -2), (1, 4, -2)]).nearby_games, 8);
        assert!(assess(ORDER, 3, &[(0, 4, -2), (1, 4, -2)]).next.is_some());
        assert!(assess(ORDER, 3, &[(0, 6, -2), (1, 4, -2)]).next.is_none());
    }

    #[test]
    fn nearby_counts_distinct_rivals_without_a_per_rival_minimum() {
        for split in [1, 2, 5] {
            let c = assess(ORDER, 3, &[(0, 10 - split, -1), (1, split, -1)]);
            assert_eq!((c.nearby_games, c.nearby_opponents), (10, 2));
            assert_eq!(c.next, None);
        }
        let short = assess(ORDER, 3, &[(0, 8, -2), (1, 1, -1)]);
        assert_eq!(short.next, Some((Check::Nearby, "2".into())));
    }

    #[test]
    fn leader_checks_representatives_and_prioritizes_counters() {
        let pick = |scores: &[(usize, usize, i32)]| assess(ORDER, 0, scores).next.unwrap();
        assert_eq!(pick(&[(3, 2, -2)]), (Check::Counters, "3".into()));
        assert_eq!(pick(&[]), (Check::Nearby, "1".into()));
        assert_eq!(
            pick(&[(1, 6, 0), (3, 4, 0)]),
            (Check::Representatives, "2".into())
        );
        assert_eq!(
            pick(&[(1, 4, -2), (2, 6, -6), (3, 4, -4), (4, 4, -4)]),
            (Check::Counters, "4".into())
        );
        assert_eq!(
            pick(&[(1, 4, -2), (2, 24, -24), (3, 6, -2)]),
            (Check::Counters, "1".into())
        );
        assert!(assess(ORDER, 0, &[(1, 6, -2), (2, 24, -24)]).next.is_none());
    }
}
