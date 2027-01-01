//! Paired clock-specific coverage and dyadic exposure targets.
mod comparisons;
mod generation;
mod speed_study;
use super::*;
use crate::training::clock::FischerControl as Clock;
pub use comparisons::Comparisons;
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};

pub(super) fn slow(s: &TourneyState, g: &TourneySlot) -> bool {
    g.time_control.or(s.time_control) == Some(Clock::FIFTEEN_PLUS_FIVE)
}
#[derive(Debug, Default, Clone)]
pub(super) struct Record {
    pub games: usize,
    pub points: f64,
    pub opponents: BTreeMap<usize, usize>,
    gens: BTreeMap<String, usize>,
    // Exceptions are directional. A game may advance one player's coverage only.
    extra: Vec<usize>,
    outside_only: Option<usize>,
    outside_credit: usize,
    pub opponent_target: Option<usize>,
}
impl Record {
    fn accepts(&self, a: f64, b: f64, opponent: usize) -> bool {
        in_range(a, b) || self.extra.contains(&opponent)
    }

    fn observe(&mut self, b: usize, label: Option<&str>, close: bool, score: f64) {
        if close || self.extra.contains(&b) {
            self.add(b, label, 1, score);
        } else if self.outside_only == Some(b) {
            self.outside_credit = (self.outside_credit + 1).min(MIN_OUTSIDE);
        }
    }

    fn add(&mut self, b: usize, g: Option<&str>, n: usize, score: f64) {
        self.games += n;
        self.points += score;
        *self.opponents.entry(b).or_default() += n;
        if let Some(g) = g {
            *self.gens.entry(g.into()).or_default() += n;
        }
    }
    pub(super) fn outside(&self) -> usize {
        self.gens.values().sum::<usize>() - self.gens.values().max().copied().unwrap_or(0)
            + self.outside_credit
    }
    fn shortfalls(&self) -> [usize; 3] {
        [
            MIN_FAST_GAMES.saturating_sub(self.games),
            self.opponent_target
                .unwrap_or(6)
                .saturating_sub(self.opponents.values().filter(|&&n| n >= 2).count()),
            MIN_OUTSIDE.saturating_sub(self.outside()),
        ]
    }
    fn fast_ready(&self) -> bool {
        self.shortfalls() == [0; 3] && self.points > 0.
    }
    fn slow_ready(&self) -> bool {
        self.opponents.len() >= 2 && self.points > 0.
    }
}
fn in_range(a: f64, b: f64) -> bool {
    (a - b).abs() <= MAX_COVERAGE_GAP
}

// Use the full registered roster, including reserved opponents. Ratings and
// names are indexed in ID order, giving stable ties at the edge of the pool.
fn coverage_pools(active: &[usize], elo: &[f64], labels: &[Option<&str>]) -> Vec<[Record; 2]> {
    let mut rec = vec![[Record::default(), Record::default()]; elo.len()];
    let mut rivals = Vec::new();
    for &i in active {
        let close = |j: usize| in_range(elo[i], elo[j]);
        let by_gap = |&a: &usize, &b: &usize| {
            (elo[i] - elo[a])
                .abs()
                .total_cmp(&(elo[i] - elo[b]).abs())
                .then(a.cmp(&b))
        };
        rivals.clear();
        rivals.extend(active.iter().copied().filter(|&j| j != i && close(j)));
        let [fast, slow] = &mut rec[i];
        let count = rivals.len();
        if count < 6 {
            rivals.clear();
            rivals.extend(active.iter().copied().filter(|&j| j != i));
            rivals.sort_by(by_gap);
            // Slow coverage still needs two different opponents.
            slow.extra
                .extend(rivals.iter().take(2).copied().filter(|&j| !close(j)));
            rivals.truncate(if count == 0 { 1 } else { 6 });
            fast.extra
                .extend(rivals.iter().copied().filter(|&j| !close(j)));
            fast.opponent_target = Some(rivals.len());
        }
        if let Some(&first) = rivals.first() {
            let generation = labels[first];
            if rivals.iter().all(|&j| labels[j] == generation) {
                fast.outside_only = active
                    .iter()
                    .copied()
                    .filter(|&j| j != i && labels[j].is_some() && labels[j] != generation)
                    .min_by(by_gap);
            }
        }
    }
    rec
}

#[derive(Default, Clone)]
pub(super) struct ComparisonRecord {
    opponents: BTreeMap<usize, usize>,
    margins: BTreeMap<usize, i32>,
}

pub(super) struct Records {
    pub coverage: Vec<[Record; 2]>,
    pub comparisons: Vec<ComparisonRecord>,
}

pub(super) fn records(
    s: &TourneyState,
    p: &Posterior,
    components: &[Vec<usize>; 2],
    ratings: &BTreeMap<String, f64>,
    reserved: bool,
) -> Result<Records, String> {
    let labels = opponent_labels(s, p)?;
    let mut comparisons = vec![ComparisonRecord::default(); p.names.len()];
    let elo = p
        .names
        .iter()
        .map(|id| ratings.get(id).copied().ok_or("missing coverage rating"))
        .collect::<Result<Vec<_>, _>>()?;
    let mut rec = coverage_pools(&registered(s, p), &elo, &labels);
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
        let c = usize::from(slow(s, g));
        if components[c][a] != components[c][b] {
            continue;
        }
        // Comparisons use every in-component fast game, even across large gaps.
        if c == 0 {
            *comparisons[a].opponents.entry(b).or_default() += 1;
            *comparisons[b].opponents.entry(a).or_default() += 1;
            if let Some(points) = score {
                let margin = (2. * points - 1.) as i32;
                *comparisons[a].margins.entry(b).or_default() += margin;
                *comparisons[b].margins.entry(a).or_default() -= margin;
            }
        }
        let close = in_range(elo[a], elo[b]);
        rec[a][c].observe(b, labels[b], close, score.unwrap_or(0.));
        rec[b][c].observe(a, labels[a], close, score.map_or(0., |v| 1. - v));
    }
    Ok(Records {
        coverage: rec,
        comparisons,
    })
}
/// Only unfinished matchups are exclusive. Either orientation and either clock
/// reserve the same pair, without blocking either player's other opponents.
#[derive(Default)]
pub(super) struct Reservations {
    matchups: BTreeSet<(usize, usize)>,
    // Count each source's record probes once, even with both legs in flight.
    record_pairs: BTreeMap<usize, usize>,
}

impl Reservations {
    fn new(s: &TourneyState, names: &[String]) -> Result<Self, String> {
        let mut pairs = Self::default();
        let mut open = BTreeSet::new();
        let index = |id: &String| {
            names
                .binary_search(id)
                .map_err(|_| "unknown reserved agent")
        };
        for slot in &s.slots {
            if matches!(slot.status, SlotStatus::Running | SlotStatus::Pending) {
                let a = index(&slot.model_a)?;
                let b = index(&slot.model_b)?;
                pairs.matchups.insert((a.min(b), a.max(b)));
                open.insert(slot.id);
            }
        }
        if let Some(scheduler) = &s.adaptive {
            for pair in &scheduler.pairs {
                if pair.reason == comparisons::Check::Records.reason()
                    && pair.slot_ids.iter().any(|id| open.contains(id))
                {
                    let source = index(&pair.agents[0])?;
                    *pairs.record_pairs.entry(source).or_default() += 1;
                }
            }
        }
        Ok(pairs)
    }

    fn allows(&self, a: usize, b: usize) -> bool {
        a != b && !self.matchups.contains(&(a.min(b), a.max(b)))
    }
}

pub(super) fn assess_all(
    s: &TourneyState,
    p: &Posterior,
    ratings: &BTreeMap<String, f64>,
    actual: &[ComparisonRecord],
    reserved: &Reservations,
) -> Result<BTreeMap<String, Comparisons>, String> {
    let mut rank = registered(s, p);
    let mut elo = vec![0.; p.names.len()];
    for &i in &rank {
        elo[i] = *ratings
            .get(&p.names[i])
            .ok_or("missing comparison rating")?;
    }
    rank.sort_by(|&a, &b| elo[b].total_cmp(&elo[a]).then(a.cmp(&b)));
    let representatives = generation_champions(s, ratings)
        .values()
        .map(|id| {
            p.names
                .binary_search(id)
                .map_err(|_| "missing representative")
        })
        .collect::<Result<_, _>>()?;
    let field = comparisons::Field {
        names: &p.names,
        ratings: &elo,
        rank: &rank,
        representatives,
    };
    Ok(rank
        .iter()
        .enumerate()
        .map(|(place, &i)| {
            (
                p.names[i].clone(),
                field.assess(place, &actual[i], reserved),
            )
        })
        .collect())
}

fn bridge(g: &Graph, rank: &[usize], reserved: &Reservations) -> Option<(usize, usize)> {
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
        let mut groups: Vec<_> = groups.into_values().collect();
        groups.sort_by_key(Vec::len);
        for (pos, left) in groups.iter().enumerate() {
            for right in &groups[pos + 1..] {
                for &a in left {
                    if let Some(&b) = right.iter().find(|&&b| reserved.allows(a, b)) {
                        return Some((a, b));
                    }
                }
            }
        }
        return None;
    }
    let c = g.component[*rank.first()?];
    rank.iter()
        .rev()
        .filter(|&&i| g.component[i] == c)
        .find_map(|&i| {
            rank.iter()
                .find(|&&j| g.component[j] != c && reserved.allows(i, j))
                .map(|&j| (i, j))
        })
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

/// Cache the expensive counts once per available agent. A pair may advance
/// up to three basic criteria per side. A covered participant contributes zero.
struct FastCandidate<'a> {
    id: usize,
    record: &'a Record,
    label: Option<&'a str>,
    elo: f64,
    priority: f64,
    missing: [usize; 3],
    largest: usize,
}

impl<'a> FastCandidate<'a> {
    fn new(
        id: usize,
        record: &'a Record,
        label: Option<&'a str>,
        elo: f64,
        deviation: f64,
    ) -> Self {
        Self {
            id,
            record,
            label,
            elo,
            priority: elo + deviation,
            missing: record.shortfalls(),
            largest: record.gens.values().copied().max().unwrap_or(0),
        }
    }

    fn gain(&self, other: &Self) -> usize {
        let [games, opponents, outside] = self.missing;
        if !self.record.accepts(self.elo, other.elo, other.id) {
            return usize::from(outside > 0 && self.record.outside_only == Some(other.id));
        }
        let first_pair = self.record.opponents.get(&other.id).copied().unwrap_or(0) < 2;
        // Adding two games increases the outside count iff this generation
        // is strictly below the maximum, including when it overtakes it.
        let adds_diversity = other
            .label
            .is_some_and(|g| self.record.gens.get(g).copied().unwrap_or(0) < self.largest);
        usize::from(games > 0)
            + usize::from(opponents > 0 && first_pair)
            + usize::from(outside > 0 && adds_diversity)
    }
}

/// Maximize combined progress, then the first player's own progress.
/// Rating plus deviation breaks ties for first player. Only then do we
/// compare opponent weights among partners preserving both progress counts.
fn fast_pair(pool: &mut [FastCandidate<'_>], reserved: &Reservations) -> Option<(usize, usize)> {
    use std::cmp::Reverse;

    if pool.iter().all(|a| a.missing == [0; 3]) {
        return None;
    }
    pool.sort_by(|a, b| b.priority.total_cmp(&a.priority).then(a.id.cmp(&b.id)));
    let mut best = None;
    let mut choices = Vec::new();
    for (i, a) in pool.iter().enumerate() {
        for (j, b) in pool.iter().enumerate().skip(i + 1) {
            if !reserved.allows(a.id, b.id) {
                continue;
            }
            let (left, right) = (a.gain(b), b.gain(a));
            if left + right == 0 {
                continue;
            }
            // Earlier in the sorted pool wins when both players gain equally.
            let (first, partner) = if left >= right { (i, b) } else { (j, a) };
            let key = (left + right, left.max(right), Reverse(first));
            if best.is_none_or(|old| key > old) {
                best = Some(key);
                choices.clear();
            }
            if best == Some(key) {
                choices.push(partner);
            }
        }
    }
    let (_, _, Reverse(first)) = best?;
    let a = &pool[first];
    choices
        .into_iter()
        .map(|b| {
            let previous = a.record.opponents.get(&b.id).copied().unwrap_or(0);
            (b.id, fast_opponent_weight(a.elo, b.elo, previous))
        })
        .max_by(|(i, x), (j, y)| x.total_cmp(y).then(j.cmp(i)))
        .map(|(id, _)| (a.id, id))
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

// The first member under this ordering is generation_champions' representative.
// Rank the entire generation before checking pairing eligibility.
fn leader_targets(active: &[usize], labels: &[Option<&str>], ratings: &[f64]) -> Vec<usize> {
    let mut order = active.to_vec();
    order.sort_by(|&a, &b| ratings[b].total_cmp(&ratings[a]).then(a.cmp(&b)));
    let mut places = BTreeMap::new();
    let mut targets = vec![0; labels.len()];
    for i in order {
        if let Some(label) = labels[i] {
            let place = places.entry(label).or_insert(0usize);
            targets[i] = match *place {
                0 => 100,
                1..=4 => 40,
                _ => 0,
            };
            *place += 1;
        }
    }
    targets
}

fn leader_pair(
    targets: &[usize],
    records: &[[Record; 2]],
    ready: &[bool],
    ratings: &[f64],
    reserved: &Reservations,
) -> Option<(usize, usize)> {
    let deficit = |i: usize| targets[i].saturating_sub(records[i][0].games);
    let available = (0..targets.len()).filter(|&i| ready[i]);
    let eligible = |i: usize, j: usize| {
        records[i][0].accepts(ratings[i], ratings[j], j) && reserved.allows(i, j)
    };
    let a = available
        .clone()
        .filter(|&i| deficit(i) > 0 && available.clone().any(|j| eligible(i, j)))
        .max_by_key(|&i| (deficit(i), std::cmp::Reverse(i)))?;
    let weight = |b: usize| {
        fast_opponent_weight(
            ratings[a],
            ratings[b],
            records[a][0].opponents.get(&b).copied().unwrap_or(0),
        )
    };
    let b = available.filter(|&b| eligible(a, b)).max_by(|&i, &j| {
        (deficit(i) > 0 && eligible(i, a))
            .cmp(&(deficit(j) > 0 && eligible(j, a)))
            .then_with(|| weight(i).total_cmp(&weight(j)))
            .then(j.cmp(&i))
    })?;
    Some((a, b))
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

    active.shuffle(&mut rng);
    active.sort_by(|&a, &b| elo(b).total_cmp(&elo(a)));
    let actual = &sch.coverage_records;
    let records = records(s, p, &sch.coverage_components, &sch.selection_ratings, true)?;
    let rec = &records.coverage;
    let reserved = Reservations::new(s, &p.names)?;
    let labels = opponent_labels(s, p)?;
    let ratings: Vec<_> = (0..p.names.len()).map(elo).collect();
    let targets = leader_targets(&active, &labels, &ratings);
    for c in [0usize, 1] {
        let rank: Vec<_> = active
            .iter()
            .copied()
            .filter(|&i| c == 0 || actual[i][0].fast_ready())
            .collect();
        let g = Graph::clock(s, &p.names, true, Some(c == 1));
        if let Some((a, b)) = bridge(&g, &rank, &reserved) {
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
        let priority = |i: usize| elo(i) + sch.coverage_deviations[i];
        if c == 0 {
            if let Some((a, b)) = speed_study::pick(s, &p.names, &ratings, &reserved) {
                return Ok(Some((a, b, "speed_study", false)));
            }
            let mut pool: Vec<_> = rank
                .iter()
                .copied()
                .map(|i| {
                    FastCandidate::new(i, &rec[i][0], labels[i], elo(i), sch.coverage_deviations[i])
                })
                .collect();
            if let Some((a, b)) = fast_pair(&mut pool, &reserved) {
                return Ok(Some((a, b, "fast_coverage", false)));
            }
        }
        // A positive score cannot be guaranteed by reserving a pair. Keep the
        // score-target rule for agents missing only a positive fast score.
        let mut need: Vec<_> = rank
            .iter()
            .copied()
            .filter(|&i| {
                if c == 0 {
                    actual[i][0].points == 0. && rec[i][0].shortfalls() == [0; 3]
                } else {
                    !rec[i][1].slow_ready()
                }
            })
            .collect();
        need.shuffle(&mut rng);
        if c == 0 {
            need.sort_by(|&i, &j| priority(j).total_cmp(&priority(i)));
        }
        for a in need {
            let v = &rec[a][c];
            let mut opts: Vec<_> = rank
                .iter()
                .copied()
                .filter(|&b| {
                    v.accepts(elo(a), elo(b), b)
                        && reserved.allows(a, b)
                        && (c == 0 || !v.opponents.contains_key(&b))
                })
                .collect();
            opts.shuffle(&mut rng);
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
        }
        if c == 0 {
            // Reserve volume, but never publish provisional comparison results.
            let comparisons = assess_all(
                s,
                p,
                &sch.selection_ratings,
                &records.comparisons,
                &reserved,
            )?;
            let mut sources: Vec<_> = rank
                .iter()
                .copied()
                .filter(|&i| actual[i][0].fast_ready())
                .collect();
            // Match assess_all's combined ranking, including the ID tiebreak.
            sources.sort_by(|&a, &b| elo(b).total_cmp(&elo(a)).then(a.cmp(&b)));
            for a in sources {
                if let Some((check, opponent)) = comparisons[&p.names[a]].next.as_ref() {
                    let b = p
                        .names
                        .binary_search(opponent)
                        .map_err(|_| "unknown comparison opponent")?;
                    return Ok(Some((a, b, check.reason(), false)));
                }
            }
            let ready: Vec<_> = (0..p.names.len())
                .map(|i| actual[i][0].fast_ready())
                .collect();
            if let Some((a, b)) =
                generation::select(s, &p.names, &labels, &ready, &ratings, &reserved)
            {
                return Ok(Some((a, b, "fast_generation", false)));
            }
            if let Some((a, b)) = leader_pair(&targets, rec, &ready, &ratings, &reserved) {
                return Ok(Some((a, b, "fast_leaders", false)));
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
            let Some(a) = deficit(
                &rank,
                |i| totals[i],
                |i| rank.iter().any(|&j| reserved.allows(i, j)),
                &mut rng,
            ) else {
                return Ok(None);
            };
            let others: Vec<_> = rank.into_iter().filter(|&i| i != a).collect();
            let b = deficit(
                &others,
                |i| direct.get(&(i.min(a), i.max(a))).copied().unwrap_or(0),
                |i| reserved.allows(a, i),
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
    fn each_unfinished_record_pair_reserves_once_for_its_source() {
        let mut s = super::super::tests::fixture(5);
        s.adaptive = Some(Default::default());
        let names: Vec<_> = s.entrants.iter().map(|e| e.id.clone()).collect();
        for b in [0, 1] {
            commit_pair(
                &mut s,
                [names[3].clone(), names[b].clone()],
                "fast_records".into(),
                SlotStartMode::Light,
                None,
            );
        }
        s.slots[0].status = SlotStatus::Done;
        let reserved = Reservations::new(&s, &names).unwrap();
        assert_eq!(reserved.record_pairs, BTreeMap::from([(3, 2)]));
        assert!(!reserved.allows(0, 3));
        s.slots[1].status = SlotStatus::Done;
        let reserved = Reservations::new(&s, &names).unwrap();
        assert_eq!(reserved.record_pairs, BTreeMap::from([(3, 1)]));
        assert!(reserved.allows(0, 3));
    }

    #[test]
    fn leader_coverage_tracks_rank_and_counts_only_fast_games() {
        let labels = [Some("a"), Some("a"), Some("b")];
        let ratings = [1600., 1700., 1601.];
        let targets = leader_targets(&[0, 1, 2], &labels, &ratings);
        assert!(targets[1] > targets[0] && targets[1] == targets[2]);
        let mut records = vec![[Record::default(), Record::default()]; 3];
        records[0][0].games = targets[0];
        records[2][1].games = targets[2];
        assert_eq!(
            leader_pair(
                &targets,
                &records,
                &[true; 3],
                &ratings,
                &Reservations::default()
            ),
            Some((1, 2))
        );
        let occupied = Reservations {
            matchups: BTreeSet::from([(1, 2)]),
            ..Default::default()
        };
        assert_eq!(
            leader_pair(&targets, &records, &[true; 3], &ratings, &occupied),
            Some((1, 0))
        );
        records[1][0].games = targets[1];
        records[2][0].games = targets[2];
        assert_eq!(
            leader_pair(
                &targets,
                &records,
                &[true; 3],
                &ratings,
                &Reservations::default()
            ),
            None
        );
    }

    #[test]
    fn joint_progress_precedes_priority_and_only_the_opponent_is_weighted() {
        let reserved = Reservations::default();
        let mut covered = Record::default();
        for i in 10..16 {
            covered.add(i, Some(if i < 13 { "x" } else { "y" }), 7, 1.);
        }
        let mut fresh = Record::default();
        fresh.add(10, Some("x"), 2, 1.);
        let mut pool = [
            FastCandidate::new(0, &covered, Some("y"), 1900., 20.),
            FastCandidate::new(1, &fresh, Some("y"), 1500., 250.),
            FastCandidate::new(2, &fresh, Some("y"), 1500., 10.),
            FastCandidate::new(3, &fresh, Some("y"), 1510., 10.),
        ];
        // 1 wins on uncertainty. Both 2 and 3 yield six points, but
        // the smaller gap beats 3 even though 3 has the higher rating.
        assert_eq!(fast_pair(&mut pool, &reserved), Some((1, 2)));
        pool.reverse();
        assert_eq!(fast_pair(&mut pool, &reserved), Some((1, 2)));
        // Give 3 the same weight and higher priority than 2. The lower
        // stable ID still breaks the tie.
        pool[2] = FastCandidate::new(3, &fresh, Some("y"), 1500., 15.);
        assert_eq!(fast_pair(&mut pool, &reserved), Some((1, 2)));
        // Only 1 gains coverage here. The higher-rated 0 can still be its opponent.
        assert_eq!(fast_pair(&mut pool[..2], &reserved), Some((1, 0)));
        let mut done = [
            FastCandidate::new(0, &covered, Some("x"), 1500., 10.),
            FastCandidate::new(1, &covered, Some("y"), 1600., 10.),
        ];
        assert_eq!(fast_pair(&mut done, &reserved), None);
    }

    #[test]
    fn fast_gain_matches_reserving_two_games() {
        for prior in [0, 1, 2, MIN_OUTSIDE - 1, MIN_OUTSIDE, MIN_OUTSIDE + 1] {
            let mut r = Record::default();
            r.add(1, Some("x"), MIN_FAST_GAMES - MIN_OUTSIDE, 1.);
            if prior > 0 {
                r.add(2, Some("y"), prior, 0.);
            }
            for (id, label) in [(1, Some("x")), (2, Some("y")), (3, Some("z")), (4, None)] {
                let mut next = r.clone();
                next.add(id, label, 2, 0.);
                let expected = r
                    .shortfalls()
                    .into_iter()
                    .zip(next.shortfalls())
                    .filter(|(before, after)| before > after)
                    .count();
                let a = FastCandidate::new(0, &r, None, 1300., 20.);
                let b = FastCandidate::new(id, &r, label, 1400., 50.);
                assert_eq!(a.gain(&b), expected);
            }
        }
    }

    #[test]
    fn fast_weight_prefers_close_and_unfamiliar_opponents() {
        let even = fast_opponent_weight(1500., 1500., 0);
        let gap = fast_opponent_weight(1900., 1500., 0);
        assert!(even > gap && gap > 0.);
        assert!(gap > fast_opponent_weight(1900., 1500., 2));
        assert_eq!(gap, fast_opponent_weight(1500., 1900., 0));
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
        assert_eq!(
            bridge(&g, &[0, 1, 2], &Reservations::default()),
            Some((1, 2))
        );
        let groups = Graph {
            reach: (0..4)
                .map(|i| (0..4).map(|j| i == j || i < 2 && j < 2).collect())
                .collect(),
            component: vec![0, 0, 1, 2],
            groups: vec![vec![0, 1], vec![2], vec![3]],
        };
        assert_eq!(
            bridge(&groups, &[0, 1, 2, 3], &Reservations::default()),
            Some((2, 3))
        );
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
