//! Paired clock-specific coverage and dyadic exposure targets.
use super::*;
use crate::training::clock::FischerControl as Clock;
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};

pub(super) fn slow(s: &TourneyState, g: &TourneySlot) -> bool {
    g.time_control.or(s.time_control) == Some(Clock::FIFTEEN_PLUS_FIVE)
}
#[derive(Debug, Default, Clone)]
pub(super) struct Record {
    pub games: usize,
    pub points: f64,
    pub opponents: BTreeMap<usize, usize>,
    margins: BTreeMap<usize, i32>,
    pub(super) needs_losses: bool,
    gens: BTreeMap<String, usize>,
}
impl Record {
    fn add(&mut self, b: usize, g: Option<&str>, n: usize, score: f64) {
        self.games += n;
        self.points += score;
        *self.opponents.entry(b).or_default() += n;
        if let Some(g) = g {
            *self.gens.entry(g.into()).or_default() += n;
        }
    }
    fn losing_records(&self, own: Option<&str>, labels: &[Option<&str>]) -> (usize, bool) {
        let mut count = 0;
        let mut external = false;
        for (&opponent, &margin) in &self.margins {
            if margin < 0 {
                count += 1;
                external |= own.zip(labels[opponent]).is_some_and(|(a, b)| a != b);
            }
        }
        (count, external)
    }

    pub(super) fn lacks_losses(&self, own: Option<&str>, labels: &[Option<&str>]) -> bool {
        let (count, external) = self.losing_records(own, labels);
        count < 2 || !external
    }

    pub(super) fn outside(&self) -> usize {
        self.gens.values().sum::<usize>() - self.gens.values().max().copied().unwrap_or(0)
    }
    fn shortfalls(&self) -> [usize; 3] {
        [
            40usize.saturating_sub(self.games),
            6usize.saturating_sub(self.opponents.values().filter(|&&n| n >= 2).count()),
            20usize.saturating_sub(self.outside()),
        ]
    }
    fn fast_ready(&self) -> bool {
        self.shortfalls() == [0; 3] && self.points > 0.
    }
    fn slow_ready(&self) -> bool {
        self.opponents.len() >= 2 && self.points > 0.
    }
}
pub(super) fn records(
    s: &TourneyState,
    p: &Posterior,
    component: &[usize],
    reserved: bool,
) -> Result<Vec<[Record; 2]>, String> {
    let labels = opponent_labels(s, p)?;
    let mut rec = vec![[Record::default(), Record::default()]; p.names.len()];
    for g in &s.slots {
        let score = match g.status {
            SlotStatus::Done => g.score_a,
            SlotStatus::Pending | SlotStatus::Running if reserved => None,
            _ => continue,
        };
        let a = p
            .names
            .binary_search(&g.model_a)
            .map_err(|_| "unknown agent")?;
        let b = p
            .names
            .binary_search(&g.model_b)
            .map_err(|_| "unknown opponent")?;
        if component[a] != component[b] {
            continue;
        }
        let c = usize::from(slow(s, g));
        if let Some(points) = score {
            let margin = (2. * points - 1.) as i32;
            *rec[a][c].margins.entry(b).or_default() += margin;
            *rec[b][c].margins.entry(a).or_default() -= margin;
        }
        rec[a][c].add(b, labels[b], 1, score.unwrap_or(0.));
        rec[b][c].add(a, labels[a], 1, score.map_or(0., |v| 1. - v));
    }
    Ok(rec)
}
// Weak connectivity includes historical paths, even through ineligible vertices.
fn bridge(g: &Graph, rank: &[usize], free: &[bool]) -> Option<(usize, usize)> {
    let n = g.component.len();
    let mut parent: Vec<_> = (0..n).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i]
        }
        i
    }
    for (i, row) in g.reach.iter().enumerate() {
        for (j, &edge) in row.iter().enumerate() {
            if edge {
                let a = root(&mut parent, i);
                let b = root(&mut parent, j);
                parent[a] = b;
            }
        }
    }
    let mut groups = BTreeMap::<usize, Vec<usize>>::new();
    for &i in rank {
        groups.entry(root(&mut parent, i)).or_default().push(i);
    }
    if groups.len() > 1 {
        let mut available: Vec<_> = groups
            .values()
            .filter_map(|v| Some((v.len(), *v.iter().find(|&&i| free[i])?)))
            .collect();
        available.sort_by_key(|x| x.0);
        return (available.len() > 1).then(|| (available[0].1, available[1].1));
    }
    let c = g.component[*rank.first()?];
    Some((
        *rank
            .iter()
            .rev()
            .find(|&&i| free[i] && g.component[i] == c)?,
        *rank.iter().find(|&&j| free[j] && g.component[j] != c)?,
    ))
}
fn expected_gap(rec: &Record, a: f64, b: f64) -> f64 {
    let win = 1. / (1. + 10f64.powf((b - a) / 400.));
    ((rec.points + 2. * win) / (rec.games + 2) as f64 - 0.5).abs()
}
/// Among equally useful 1+1 coverage opponents, favor informative pairs.
/// Use the underdog's probability to avoid rounding a large favorite to 1.
fn fast_opponent_weight(a: f64, b: f64, previous_games: usize) -> f64 {
    let gap = (a - b).abs();
    let p = model::sigmoid(-gap / SCALE);
    (p * (1. - p)).powi(2) / (gap.max(1.) * (previous_games as f64 + 2.))
}

fn deficit(
    order: &[usize],
    counts: impl Fn(usize) -> usize,
    allowed: impl Fn(usize) -> bool,
    rng: &mut StdRng,
) -> Option<usize> {
    let w = |n: usize| 1. / (1usize << (n + 1).ilog2()) as f64;
    let sum: f64 = (0..order.len()).map(w).sum();
    let total: usize = order.iter().copied().map(&counts).sum();
    order
        .iter()
        .enumerate()
        .filter(|&(_, i)| allowed(*i))
        .map(|(n, &i)| {
            (
                i,
                total as f64 * w(n) / sum - counts(i) as f64,
                rng.gen::<u64>(),
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)))
        .map(|x| x.0)
}
pub(super) fn select(
    s: &TourneyState,
    p: &Posterior,
    seed: u64,
) -> Result<Option<(usize, usize, &'static str, bool)>, String> {
    let mut rng = StdRng::seed_from_u64(seed);
    let sch = s.adaptive.as_ref().unwrap();
    let elo = |i: usize| sch.selection_ratings[&p.names[i]];
    let mut active = registered(s, p);
    active.retain(|&i| !s.retired.contains(&p.names[i]));
    active.shuffle(&mut rng);
    active.sort_by(|&a, &b| elo(b).total_cmp(&elo(a)));
    let actual = &sch.coverage_records;
    let rec = records(s, p, &sch.coverage_components, true)?;
    let busy: BTreeSet<_> = s
        .slots
        .iter()
        .filter(|g| matches!(g.status, SlotStatus::Running | SlotStatus::Pending))
        .flat_map(|g| [&g.model_a, &g.model_b])
        .collect();
    let free: Vec<_> = (0..p.names.len())
        .map(|i| {
            !busy.contains(&p.names[i])
                || actual[i][0].fast_ready()
                    && actual[i][1].slow_ready()
                    && !actual[i].iter().any(|record| record.needs_losses)
        })
        .collect();
    let labels = opponent_labels(s, p)?;
    for c in [0usize, 1] {
        let rank: Vec<_> = active
            .iter()
            .copied()
            .filter(|&i| c == 0 || actual[i][0].fast_ready())
            .collect();
        let g = Graph::clock(s, &p.names, true, Some(c == 1));
        if let Some((a, b)) = bridge(&g, &rank, &free) {
            return Ok(Some((
                a,
                b,
                if c == 0 {
                    "connectivity"
                } else {
                    "slow_connectivity"
                },
                c == 1,
            )));
        }
        let mut need: Vec<_> = rank
            .iter()
            .copied()
            .filter(|&i| {
                free[i]
                    && (actual[i][c].needs_losses
                        || if c == 0 {
                            !actual[i][0].fast_ready()
                        } else {
                            !actual[i][1].slow_ready()
                        })
            })
            .collect();
        need.shuffle(&mut rng);
        for a in need {
            let record = &actual[a][c];
            if record.needs_losses {
                let (_, external) = record.losing_records(labels[a], &labels);
                // Prefer a fresh test against a strong opponent. A tied series
                // can also turn negative, even when every opponent has played.
                let mut candidates: Vec<_> = rank
                    .iter()
                    .copied()
                    .filter(|&b| {
                        a != b
                            && free[b]
                            && record.margins.get(&b).copied().unwrap_or(0) >= 0
                            && (external || labels[a].zip(labels[b]).is_some_and(|(x, y)| x != y))
                    })
                    .collect();
                candidates.sort_by_key(|b| {
                    (
                        record.margins.get(b).copied().unwrap_or(0),
                        record.opponents.get(b).copied().unwrap_or(0),
                    )
                });
                if let Some(&b) = candidates.first() {
                    let reason = if c == 0 {
                        "fast_coverage"
                    } else {
                        "slow_coverage"
                    };
                    return Ok(Some((a, b, reason, c == 1)));
                }
                continue;
            }
            let v = &rec[a][c];
            let before = v.shortfalls();
            let mut opts: Vec<_> = rank
                .iter()
                .copied()
                .filter(|&b| a != b && free[b] && (c == 0 || !v.opponents.contains_key(&b)))
                .collect();
            opts.shuffle(&mut rng);
            if c == 1 || before == [0; 3] {
                if let Some(b) = opts.into_iter().min_by(|&x, &y| {
                    expected_gap(v, elo(a), elo(x)).total_cmp(&expected_gap(v, elo(a), elo(y)))
                }) {
                    return Ok(Some((
                        a,
                        b,
                        if c == 1 {
                            "slow_coverage"
                        } else {
                            "fast_zero_score"
                        },
                        c == 1,
                    )));
                }
            } else {
                let mut best = 0;
                let mut selected = None;
                let mut sum = 0.;
                for b in opts {
                    let mut next = v.clone();
                    next.add(b, labels[b], 2, 0.);
                    let gain = before
                        .iter()
                        .zip(next.shortfalls())
                        .filter(|(x, y)| **x > *y)
                        .count();
                    if gain < best || gain == 0 {
                        continue;
                    }
                    if gain > best {
                        best = gain;
                        sum = 0.;
                    }
                    let previous_games = v.opponents.get(&b).copied().unwrap_or(0);
                    let w = fast_opponent_weight(elo(a), elo(b), previous_games);
                    sum += w;
                    if rng.gen::<f64>() * sum < w {
                        selected = Some(b)
                    }
                }
                if let Some(b) = selected {
                    return Ok(Some((a, b, "fast_coverage", false)));
                }
            }
        }
        if c == 1 {
            let mut totals = vec![0; p.names.len()];
            let mut direct = BTreeMap::new();
            for g in s.slots.iter().filter(|g| {
                slow(s, g)
                    && matches!(
                        g.status,
                        SlotStatus::Done | SlotStatus::Pending | SlotStatus::Running
                    )
            }) {
                let a = p.names.binary_search(&g.model_a).unwrap();
                let b = p.names.binary_search(&g.model_b).unwrap();
                totals[a] += 1;
                totals[b] += 1;
                *direct.entry((a.min(b), a.max(b))).or_insert(0usize) += 1;
            }
            if rank.iter().filter(|&&i| free[i]).count() < 2 {
                return Ok(None);
            }
            let a = deficit(&rank, |i| totals[i], |i| free[i], &mut rng).unwrap();
            let others: Vec<_> = rank.into_iter().filter(|&i| i != a).collect();
            let b = deficit(
                &others,
                |i| direct.get(&(i.min(a), i.max(a))).copied().unwrap_or(0),
                |i| free[i],
                &mut rng,
            )
            .unwrap();
            return Ok(Some((a, b, "rank_target", true)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_weight_uses_squared_information_gap_and_game_count() {
        let even = fast_opponent_weight(1500., 1500., 0);
        assert!((even - 1. / 32.).abs() < 1e-12);
        let gap = fast_opponent_weight(1900., 1500., 0);
        // At 400 Elo the underdog scores 1/11, so p(1-p) = 10/121.
        let expected = (10_f64 / 121.).powi(2) / 800.;
        assert!((gap - expected).abs() < 1e-12);
        assert!((fast_opponent_weight(1500., 1900., 2) - gap / 2.).abs() < 1e-12);
    }

    #[test]
    fn uses_weakest_leader_component_member_against_best_outsider() {
        let g = Graph {
            reach: vec![
                vec![true, true, true],
                vec![true, true, true],
                vec![false, false, true],
            ],
            component: vec![0, 0, 1],
            groups: vec![vec![0, 1], vec![2]],
        };
        assert_eq!(bridge(&g, &[0, 1, 2], &[true; 3]), Some((1, 2)));
        let groups = Graph {
            reach: (0..4)
                .map(|i| (0..4).map(|j| i == j || i < 2 && j < 2).collect())
                .collect(),
            component: vec![0, 0, 1, 2],
            groups: vec![vec![0, 1], vec![2], vec![3]],
        };
        assert_eq!(bridge(&groups, &[0, 1, 2, 3], &[true; 4]), Some((2, 3)));
    }
    #[test]
    fn losing_records_require_distinct_opponents_and_an_external_loss() {
        let labels = [Some("a"), Some("a"), Some("b")];
        let mut record = Record::default();
        record.margins.insert(0, -3);
        record.margins.insert(1, -1);
        record.margins.insert(2, 0);
        assert!(record.lacks_losses(Some("a"), &labels));
        record.margins.insert(2, -1);
        assert!(!record.lacks_losses(Some("a"), &labels));
        assert!(record.lacks_losses(None, &labels));
        record.margins.insert(0, 0);
        record.margins.insert(1, 1);
        assert!(record.lacks_losses(Some("a"), &labels));
    }

    #[test]
    fn score_target_and_arithmetic_deficit() {
        let winning = Record {
            games: 4,
            points: 4.,
            ..Default::default()
        };
        assert!(expected_gap(&winning, 1500., 1700.) < expected_gap(&winning, 1500., 1300.));
        let mut rng = StdRng::seed_from_u64(23);
        assert_eq!(
            deficit(&[0, 1, 2], |i| [5, 0, 5][i], |_| true, &mut rng),
            Some(1)
        );
    }
}
