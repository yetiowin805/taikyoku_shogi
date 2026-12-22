//! Equal-game-weight Bradley–Terry fit; draws contribute half a win each way.
//! No temporal weighting or synthetic games. Separated SCCs use a provisional
//! minimum-adjustment embedding with 100-point gaps; disconnected groups center independently.
use super::tournament::{SlotStatus, TourneyState};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
pub struct Fit {
    pub method: &'static str,
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub games: usize,
    /// Shared nuisance parameter, jointly fitted across all start modes.
    pub black_advantage_elo: f64,
    pub color_fit_status: &'static str,
    pub color_fit_games: usize,
    pub components: Vec<Vec<String>>,
    pub weak_components: Vec<Vec<String>>,
    pub component_edges: Vec<(usize, usize)>,
    pub ratings: BTreeMap<String, f64>,
    pub iterations: usize,
    pub max_score_residual: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retirement: Option<super::retirement::Report>,
}

pub fn from_state(state: &TourneyState) -> Fit {
    let mut names: BTreeSet<String> = state.entrants.iter().map(|e| e.id.clone()).collect();
    let mut games = Vec::new();
    for slot in &state.slots {
        if slot.status != SlotStatus::Done {
            continue;
        }
        names.insert(slot.model_a.clone());
        names.insert(slot.model_b.clone());
        games.push((
            slot.model_a.clone(),
            slot.model_b.clone(),
            slot.score_a.unwrap_or(f64::NAN),
            slot.rating_weight() as u64,
        ));
    }
    let mut result = fit(&names.into_iter().collect::<Vec<_>>(), &games);
    if let Err(error) = fit_color(state, &mut result) {
        result.error = Some(error);
        result.ratings.clear();
        return result;
    }
    if result.components.len() > 1 {
        result = embed_components(result);
        if result.status == "not_converged" {
            result.error = Some("component embedding did not converge".into());
            return result;
        }
    }
    anchor_ratings(state, &mut result);
    result.method = "Bradley-Terry + shared Black advantage; 15+5 weight=30; within SCCs; minimum squared shifts, edge gap >=100; handcrafted + v2_v3 mean=600 per connected group, otherwise mean=1500";
    if state.order_neutral_only {
        match super::retirement::evaluate(state, &result) {
            Ok(report) => result.retirement = Some(report),
            Err(error) => {
                result.error = Some(error);
                result.ratings.clear();
                return result;
            }
        }
    }
    result
}

// Translate only after embedding. This preserves fitted differences and
// provisional gaps, even when reference agents span several SCCs.
fn anchor_ratings(state: &TourneyState, result: &mut Fit) {
    let anchors: BTreeSet<_> = state
        .entrants
        .iter()
        .filter(|e| {
            matches!(
                super::generations::label(e),
                Ok(Some("handcrafted" | "v2_v3"))
            )
        })
        .map(|e| &e.id)
        .collect();
    for group in &result.weak_components {
        let mut sum = 0.0;
        let mut count = 0;
        for id in group {
            if anchors.contains(id) {
                sum += result.ratings[id];
                count += 1;
            }
        }
        if count > 0 {
            let shift = 600.0 - sum / f64::from(count);
            for id in group {
                *result.ratings.get_mut(id).unwrap() += shift;
            }
        }
    }
}

fn fit_color(state: &TourneyState, result: &mut Fit) -> Result<(), String> {
    if !["converged", "disconnected", "separated"].contains(&result.status) {
        return Err(format!("strength fit: {}", result.status));
    }
    let mut model = super::color_model::Model::new(state, result)?;
    let (iterations, residual) = model.estimate()?;
    result.ratings = model.ratings(result);
    result.black_advantage_elo = model.beta.last().unwrap() * super::color_model::SCALE;
    result.color_fit_status = model.status;
    result.color_fit_games = model.games;
    result.iterations = iterations;
    result.max_score_residual = Some(residual);
    Ok(())
}

pub(crate) fn inactive_agents(fit: &Fit) -> BTreeSet<String> {
    fit.retirement
        .as_ref()
        .map(|report| report.inactive.clone())
        .unwrap_or_default()
}

// Allow roundoff in the summed log likelihood near a stationary point. The
// gradient (and, for estimated color, the Newton step) still decides convergence.
pub(super) fn loss_roundoff(loss: f64) -> f64 {
    (32.0 * f64::EPSILON * loss.abs()).max(1e-12)
}

fn fit(names: &[String], games: &[(String, String, f64, u64)]) -> Fit {
    let n = names.len();
    let mut out = Fit {
        method: "Bradley-Terry; 15+5 weight=30; draws=half; mean=1500",
        status: "disconnected",
        error: None,
        games: games.len(),
        black_advantage_elo: 0.,
        color_fit_status: "not_fitted",
        color_fit_games: 0,
        components: vec![],
        weak_components: vec![],
        component_edges: vec![],
        ratings: BTreeMap::new(),
        iterations: 0,
        max_score_residual: None,
        retirement: None,
    };
    let index: BTreeMap<_, _> = names.iter().enumerate().map(|(i, s)| (s, i)).collect();
    // Integer half-points make aggregation exactly independent of input order.
    let mut points = vec![vec![0u64; n]; n];
    for (a, b, score, weight) in games {
        let (Some(&i), Some(&j)) = (index.get(a), index.get(b)) else {
            out.status = "invalid_results";
            return out;
        };
        if i == j || ![0.0, 0.5, 1.0].contains(score) {
            out.status = "invalid_results";
            return out;
        }
        let p = (score * 2.0) as u64;
        points[i][j] += p * weight;
        points[j][i] += (2 - p) * weight;
    }
    let mut reach: Vec<Vec<bool>> = (0..n)
        .map(|i| (0..n).map(|j| i == j || points[i][j] > 0).collect())
        .collect();
    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                reach[i][j] |= reach[i][k] && reach[k][j];
            }
        }
    }
    let mut component = vec![usize::MAX; n];
    for i in 0..n {
        if component[i] != usize::MAX {
            continue;
        }
        let id = out.components.len();
        let mut group = Vec::new();
        for j in 0..n {
            if reach[i][j] && reach[j][i] {
                component[j] = id;
                group.push(names[j].clone());
            }
        }
        out.components.push(group);
    }
    let mut edges = BTreeSet::new();
    for i in 0..n {
        for j in 0..n {
            if points[i][j] > 0 && component[i] != component[j] {
                edges.insert((component[i], component[j]));
            }
        }
    }
    out.component_edges = edges.into_iter().collect();
    let mut remaining: BTreeSet<usize> = (0..n).collect();
    while let Some(&first) = remaining.iter().next() {
        remaining.remove(&first);
        let mut members = vec![first];
        let mut cursor = 0;
        while cursor < members.len() {
            let i = members[cursor];
            cursor += 1;
            let neighbors: Vec<_> = remaining
                .iter()
                .copied()
                .filter(|&j| points[i][j] + points[j][i] > 0)
                .collect();
            for j in neighbors {
                remaining.remove(&j);
                members.push(j);
            }
        }
        members.sort_unstable();
        out.weak_components
            .push(members.iter().map(|&i| names[i].clone()).collect());
    }
    if n == 1 {
        out.ratings.insert(names[0].clone(), 1500.0);
        out.status = "converged";
        return out;
    }
    if n == 0 {
        return out;
    }
    if out.components.len() != 1 {
        return separated_fit(out, games);
    }
    let pairs: Vec<_> = (0..n)
        .flat_map(|i| {
            (i + 1..n).filter_map({
                let points = &points;
                move |j| {
                    let count = (points[i][j] + points[j][i]) as f64 / 2.0;
                    (count > 0.0).then_some((i, j, count, points[i][j] as f64 / 2.0))
                }
            })
        })
        .collect();
    let loss = |x: &[f64]| -> f64 {
        pairs
            .iter()
            .map(|&(i, j, c, w)| {
                let d = x[i] - x[j];
                c * (d.max(0.0) + (-d.abs()).exp().ln_1p()) - w * d
            })
            .sum()
    };
    let mut x: Vec<f64> = vec![0.0; n];
    out.status = "not_converged";
    for iteration in 0..100 {
        out.iterations = iteration;
        let mut gradient = vec![0.0; n];
        let mut h = vec![vec![0.0; n - 1]; n - 1];
        for &(i, j, c, w) in &pairs {
            let p = 1.0 / (1.0 + (-(x[i] - x[j])).exp());
            let g = c * p - w;
            let v = c * p * (1.0 - p);
            gradient[i] += g;
            gradient[j] -= g;
            if i < n - 1 {
                h[i][i] += v;
            }
            if j < n - 1 {
                h[j][j] += v;
            }
            if i < n - 1 && j < n - 1 {
                h[i][j] -= v;
                h[j][i] -= v;
            }
        }
        let residual = gradient.iter().map(|g| g.abs()).fold(0.0, f64::max);
        out.max_score_residual = Some(residual);
        if residual < 1e-8 {
            let mean = x.iter().sum::<f64>() / n as f64;
            out.ratings = names
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    (
                        name.clone(),
                        1500.0 + (x[i] - mean) * 400.0 / std::f64::consts::LN_10,
                    )
                })
                .collect();
            out.status = "converged";
            return out;
        }
        let Some(step) = solve(h, gradient[..n - 1].to_vec()) else {
            return out;
        };
        let current = loss(&x);
        let descent = gradient.iter().zip(&step).map(|(g, s)| g * s).sum::<f64>();
        let mut scale = 1.0;
        let mut accepted = false;
        for _ in 0..40 {
            let mut next = x.clone();
            for i in 0..n - 1 {
                next[i] -= scale * step[i];
            }
            if loss(&next) <= current - 1e-4 * scale * descent + loss_roundoff(current) {
                x = next;
                accepted = true;
                break;
            }
            scale *= 0.5;
        }
        if !accepted {
            return out;
        }
    }
    out
}

/// Weighted projection of zero shifts onto all DAG difference constraints.
/// Hildreth's dual coordinate ascent solves the strictly convex minimum-change
/// problem; deterministic edge order and half-point input preserve order neutrality.
fn separated_fit(mut out: Fit, games: &[(String, String, f64, u64)]) -> Fit {
    for group in &out.components {
        let inner: Vec<_> = games
            .iter()
            .filter(|(a, b, _, _)| group.contains(a) && group.contains(b))
            .cloned()
            .collect();
        let fitted = fit(group, &inner);
        if fitted.status != "converged" {
            out.ratings.clear();
            out.status = "not_converged";
            return out;
        }
        out.ratings.extend(fitted.ratings);
    }
    embed_components(out)
}

fn embed_components(mut out: Fit) -> Fit {
    let n = out.components.len();
    let weights: Vec<_> = out.components.iter().map(|g| g.len() as f64).collect();
    let edges: Vec<_> = out
        .component_edges
        .iter()
        .map(|&(a, b)| {
            let low = out.components[a]
                .iter()
                .map(|id| out.ratings[id])
                .fold(f64::INFINITY, f64::min);
            let high = out.components[b]
                .iter()
                .map(|id| out.ratings[id])
                .fold(f64::NEG_INFINITY, f64::max);
            (a, b, 100.0 + high - low)
        })
        .collect();
    let mut shifts = vec![0.; n];
    let mut lambda = vec![0.; edges.len()];
    let mut converged = edges.is_empty();
    for iteration in 0..100_000 {
        let mut change: f64 = 0.;
        for (e, &(a, b, gap)) in edges.iter().enumerate() {
            let step = ((gap - shifts[a] + shifts[b]) / (1. / weights[a] + 1. / weights[b]))
                .max(-lambda[e]);
            lambda[e] += step;
            shifts[a] += step / weights[a];
            shifts[b] -= step / weights[b];
            change = change.max(step.abs());
        }
        out.iterations = iteration;
        if change < 1e-8
            && edges
                .iter()
                .all(|&(a, b, gap)| shifts[a] - shifts[b] >= gap - 1e-7)
        {
            converged = true;
            break;
        }
    }
    if !converged {
        out.ratings.clear();
        out.status = "not_converged";
        return out;
    }
    for (i, group) in out.components.iter().enumerate() {
        for id in group {
            *out.ratings.get_mut(id).unwrap() += shifts[i];
        }
    }
    out.method = "Bradley-Terry within SCCs; minimum squared agent shifts; edge gap >=100; all-member mean=1500 per connected group";
    out.status = if out.weak_components.len() > 1 {
        "disconnected"
    } else {
        "separated"
    };
    out
}

pub(super) fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let pivot = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[pivot][k].abs() < 1e-14 {
            return None;
        }
        a.swap(k, pivot);
        b.swap(k, pivot);
        for i in k + 1..n {
            let factor = a[i][k] / a[k][k];
            #[allow(clippy::needless_range_loop)] // row update reads row k while writing row i
            for j in k..n {
                a[i][j] -= factor * a[k][j];
            }
            b[i] -= factor * b[k];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (b[i] - (i + 1..n).map(|j| a[i][j] * x[j]).sum::<f64>()) / a[i][i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

#[cfg(test)]
mod tests {
    #[test]
    fn resume_refreshes_old_retirement_without_dropping_results() {
        use crate::training::tournament::*;
        let cfg = TourneyConfig {
            format: TourneyFormat::RoundRobin,
            entrants: ["a", "b"]
                .iter()
                .map(|n| TourneyEntrant {
                    id: n.to_string(),
                    model: format!("{n}.json"),
                    engine: None,
                    generation: None,
                })
                .collect(),
            ..Default::default()
        };
        let mut state = build_schedule(&cfg);
        state.order_neutral_only = true;
        state.retired.insert("b".into());
        state.slots[0].status = SlotStatus::Done;
        state.slots[0].score_a = Some(0.5);
        let original = serde_json::to_value(&state.slots).unwrap();
        ensure_ratings(&mut state);
        assert!(state.retired.is_empty());
        assert_eq!(serde_json::to_value(&state.slots).unwrap(), original);
        assert_eq!(state.ratings["a"].r, 1500.);
        assert_eq!(state.ratings["b"].r, 1500.);
    }
    #[test]
    fn retirement_does_not_move_the_rating_scale() {
        use crate::training::tournament::*;
        let cfg = TourneyConfig {
            format: TourneyFormat::RoundRobin,
            entrants: ["agent00", "agent01"]
                .iter()
                .map(|n| TourneyEntrant {
                    id: n.to_string(),
                    model: format!("{n}.json"),
                    engine: None,
                    generation: None,
                })
                .collect(),
            ..Default::default()
        };
        let mut state = build_schedule(&cfg);
        state.order_neutral_only = false;
        let mut g = state.slots[0].clone();
        g.model_a = "agent00".into();
        g.model_b = "agent01".into();
        g.status = SlotStatus::Done;
        g.score_a = Some(0.5);
        state.slots = vec![g.clone()];
        g.id += 1;
        g.score_a = Some(1.);
        g.a_is_black = !g.a_is_black;
        state.slots.push(g);
        let flipped: Vec<_> = state
            .slots
            .iter()
            .cloned()
            .map(|mut s| {
                s.id += 2;
                s.a_is_black = !s.a_is_black;
                s
            })
            .collect();
        state.slots.extend(flipped);
        let before = from_state(&state);
        assert!(before.ratings["agent00"] > 1500.);
        state.retired.insert("agent01".into());
        assert_eq!(before.ratings, from_state(&state).ratings);
    }
    #[test]
    fn historical_anchor_counts_each_agent_once_and_preserves_gaps() {
        use crate::training::tournament::*;
        let mut state = build_schedule(&TourneyConfig {
            format: TourneyFormat::RoundRobin,
            entrants: ["SEEDS2", "NNUE_W384_v3", "other", "new", "isolated"]
                .iter()
                .map(|id| TourneyEntrant {
                    id: id.to_string(),
                    model: format!("{id}.json"),
                    engine: None,
                    generation: (*id == "other").then(|| "v2".into()),
                })
                .collect(),
            ..Default::default()
        });
        state.order_neutral_only = false;
        for slot in &mut state.slots {
            if slot.model_a != "isolated" && slot.model_b != "isolated" {
                slot.status = SlotStatus::Done;
                slot.score_a = Some(if slot.model_a == "SEEDS2" {
                    1.0
                } else if slot.model_b == "SEEDS2" {
                    0.0
                } else {
                    0.5
                });
            }
        }
        let anchored = from_state(&state).ratings;
        let sum = anchored["SEEDS2"] + anchored["NNUE_W384_v3"] + anchored["other"];
        assert!((sum - 1800.0).abs() < 1e-7);
        assert_eq!(anchored["isolated"], 1500.0);
        state.retired.insert("SEEDS2".into());
        assert_eq!(anchored, from_state(&state).ratings);
        for entrant in &mut state.entrants {
            entrant.generation = Some("future".into());
        }
        let original = from_state(&state).ratings;
        for id in ["SEEDS2", "NNUE_W384_v3", "other"] {
            let gap = original[id] - original["new"];
            assert!((anchored[id] - anchored["new"] - gap).abs() < 1e-7);
        }
    }
    use super::*;
    fn run(g: &[(&str, &str, f64)], names: &[&str]) -> Fit {
        fit(
            &names.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            &g.iter()
                .map(|&(a, b, s)| (a.into(), b.into(), s, 1))
                .collect::<Vec<_>>(),
        )
    }
    #[test]
    fn analytic_ratio_draw_and_order_invariance() {
        let games = [
            ("a", "b", 1.0),
            ("a", "b", 1.0),
            ("a", "b", 1.0),
            ("a", "b", 0.0),
        ];
        let f = run(&games, &["a", "b"]);
        assert_eq!(f.status, "converged");
        assert!((f.ratings["a"] - f.ratings["b"] - 400.0 * 3f64.log10()).abs() < 1e-5);
        assert_eq!(
            f.ratings,
            run(&games.into_iter().rev().collect::<Vec<_>>(), &["a", "b"]).ratings
        );
        let d = run(&[("a", "b", 0.5)], &["a", "b"]);
        assert_eq!(d.ratings["a"], 1500.0);
    }
    #[test]
    fn strong_connectivity_not_just_each_agent_has_won_and_lost() {
        let f = run(
            &[("a", "b", 0.5), ("c", "d", 0.5), ("a", "c", 1.0)],
            &["a", "b", "c", "d"],
        );
        assert_eq!(f.status, "separated");
        assert_eq!(f.ratings.len(), 4);
        assert_eq!(f.components.len(), 2);
        assert_eq!(f.component_edges, vec![(0, 1)]);
        assert_eq!(run(&[("a", "b", 1.0)], &["a", "b"]).status, "separated");
        assert_eq!(
            run(&[("a", "b", 0.5)], &["a", "b", "unplayed"]).status,
            "disconnected"
        );
    }
    #[test]
    fn cycle_has_finite_fit_and_invalid_results_are_not_silently_draws() {
        let f = run(
            &[("a", "b", 1.0), ("b", "c", 1.0), ("c", "a", 1.0)],
            &["a", "b", "c"],
        );
        assert_eq!(f.status, "converged");
        assert!(f.ratings.values().all(|r| (*r - 1500.0).abs() < 1e-8));
        assert_eq!(
            run(&[("a", "b", f64::NAN)], &["a", "b"]).status,
            "invalid_results"
        );
    }
    #[test]
    fn provisional_dag_preserves_internal_fit_and_centers_disconnected_groups() {
        let g = [
            ("a", "b", 1.),
            ("a", "b", 0.5),
            ("b", "c", 1.),
            ("b", "d", 1.),
        ];
        let f = run(&g, &["a", "b", "c", "d", "new"]);
        assert_eq!(f.status, "disconnected");
        assert_eq!(f.weak_components.len(), 2);
        assert_eq!(f.ratings["new"], 1500.);
        assert!((f.ratings["c"] - f.ratings["d"]).abs() < 1e-7);
        assert!(f.ratings["b"] - f.ratings["c"] >= 100. - 1e-6);
        assert!((f.ratings["a"] - f.ratings["b"] - 400. * 3f64.log10()).abs() < 1e-6);
        assert!((f.ratings.values().sum::<f64>() / 5. - 1500.).abs() < 1e-7);
        let mut reversed = g.to_vec();
        reversed.reverse();
        assert_eq!(
            f.ratings,
            run(&reversed, &["a", "b", "c", "d", "new"]).ratings
        );
        let chain = run(&[("a", "b", 1.), ("b", "c", 1.)], &["a", "b", "c"]);
        for (id, wanted) in [("a", 1600.), ("b", 1500.), ("c", 1400.)] {
            assert!((chain.ratings[id] - wanted).abs() < 1e-6);
        }
    }
}
