"""Freeze expectations, report cross-generation evidence, or enable adaptive calibration."""

import argparse
import json
import math
from collections import Counter, defaultdict
from pathlib import Path

CLOCK = {"initial_ms": 60000, "increment_ms": 1000}
CONTROL = {"v10", "policy_v2"}
NQF = {"policy_v3", "policy_v4", "policy_v5", "policy_v5.1", "policy_v6"}


def read(path):
    return json.loads(path.read_bytes())


def freeze(state, fit, engine):
    # Check the actual frontier setting, including abbreviated policy names.
    groups = {}
    eligible = set()
    for entry in state["entrants"]:
        gen = entry.get("generation")
        if gen not in CONTROL | NQF:
            continue
        groups[entry["id"]] = gen
        if entry.get("engine"):
            continue
        policy = read(Path(entry["model"]))["weights"].get("policy_v1") or {}
        if (gen in NQF and policy.get("control") == "NQF") or (gen in CONTROL and not policy.get("control")):
            eligible.add(entry["id"])
    # Don't compare provisional SCC offsets as though they were fitted gaps.
    main = set(max(fit["components"], key=len))
    return dict(
        seed=state["seed_base"],
        engine=engine,
        first_pair=len(state["adaptive"]["pairs"]),
        groups=groups,
        ratings={a: fit["ratings"][a] for a in sorted(eligible & main)},
        black=fit["black_advantage_elo"],
    )


def expected(gap, black):
    return sum(0.5 / (1 + 10 ** (-(gap + color) / 400)) for color in (black, -black))


def evidence(state, base, engine, followup):
    """Only open records for relevant fast games. The engine can roll between legs."""
    slots = {g["id"]: g for g in state["slots"]}
    groups = base["groups"]
    cohort = base["ratings"]
    history = defaultdict(list)
    links = defaultdict(list)
    counts = Counter()
    for i, pair in enumerate(state["adaptive"]["pairs"]):
        study = pair["reason"] == "speed_study" and i >= base["first_pair"]
        a, b = pair["agents"]
        if groups.get(a) in CONTROL:
            a, b = b, a
        eligible = a in cohort and b in cohort
        if groups.get(a) not in NQF or groups.get(b) not in CONTROL:
            if study:
                raise ValueError("Unexpected study generations")
            continue
        legs = []
        for slot in pair["slot_ids"]:
            g = slots[slot]
            if g["status"] != "done":
                continue
            if g.get("time_control") != CLOCK:
                if study:
                    raise ValueError("Study clock changed")
                continue
            if {g["model_a"], g["model_b"]} != {a, b}:
                raise ValueError(f"Player mismatch in slot {slot}")
            record = read(Path(g["game_path"]))
            hashes = {record[color].get("engine_sha256") for color in ("black", "white")}
            if hashes == {engine}:
                era = "new"
            elif len(hashes) == 1 and None not in hashes and (i < base["first_pair"] or hashes == {base["engine"]}):
                era = "old"
            else:
                era = "unknown"
            if study and (era != "new" or not eligible):
                raise ValueError(f"Unexpected study engine or roster in slot {slot}")
            score = g["score_a"] if g["model_a"] == a else 1 - g["score_a"]
            black = g["a_is_black"] == (g["model_a"] == a)
            links[groups[a], groups[b], era].append((a, b, score))
            legs.append((era, black, score))
        if study:
            counts["assigned"] += 1
            counts["pending"] += len(legs) != 2
        if not eligible or not legs:
            continue
        if len(legs) != 2 or len({leg[0] for leg in legs}) != 1:
            counts["unpaired_games"] += len(legs)
            continue
        if legs[0][1] == legs[1][1]:
            raise ValueError(f"Missing color swap in pair {i}")
        era = legs[0][0]
        result = a, b, (legs[0][2] + legs[1][2]) / 2
        history[era].append(result)
        if era == "new":
            history["scheduled" if study else "ordinary"].append(result)
            if i >= followup:
                history["followup"].append(result)
    return history, links, counts


def summary(games):
    return dict(
        games=len(games),
        points=sum(s for _, _, s in games),
        wins=sum(s == 1 for _, _, s in games),
        draws=sum(s == 0.5 for _, _, s in games),
        losses=sum(s == 0 for _, _, s in games),
        agents=[len({row[j] for row in games}) for j in (0, 1)],
    )


def fit_shift(results, ratings, black):
    """Descriptive logistic offset and fixed-sample profile interval, conditional on the supplied ratings."""
    if not results:
        return {}
    scale = math.log(10) / 400
    gaps = [ratings[a] - ratings[b] + color for a, b, _ in results for color in (black, -black)]
    points = 2 * sum(s for _, _, s in results)

    def forecast(shift):
        return [1 / (1 + math.exp(-scale * (gap + shift))) for gap in gaps]

    def likelihood(shift):
        return points * scale * shift - sum(math.log1p(math.exp(scale * (gap + shift))) for gap in gaps)

    def bisect(lo, hi, below):
        for _ in range(45):
            mid = (lo + hi) / 2
            if below(mid):
                lo = mid
            else:
                hi = mid
        return (lo + hi) / 2

    bound = 20000
    center = bisect(-bound, bound, lambda x: sum(forecast(x)) < points)
    cutoff = likelihood(center) - 1.92073
    low = bisect(-bound, center, lambda x: likelihood(x) < cutoff) if points else None
    high = bisect(center, bound, lambda x: likelihood(x) > cutoff) if points < len(gaps) else None
    predicted = forecast(0)
    return dict(
        games=len(gaps),
        points=points,
        expected_points=sum(predicted),
        shift_elo=center if 0 < points < len(gaps) else None,
        approximate_95=[low, high],
        even_game_equivalents=sum(4 * p * (1 - p) for p in predicted),
    )


def review(history, links, base, fit):
    def diagnostics(results):
        return dict(
            frozen=fit_shift(results, base["ratings"], base["black"]),
            live=fit_shift(results, fit["ratings"], fit["black_advantage_elo"]),
        )

    report = {k: diagnostics(history[k]) for k in ("old", "new", "ordinary", "scheduled", "followup")}
    report["generation_games"] = {" / ".join(key): summary(games) for key, games in sorted(links.items())}
    report["by_generation"] = {}
    for era in ("old", "new", "unknown"):
        all_games = [g for key, games in links.items() if key[2] == era for g in games]
        report[era + "_all"] = summary(all_games)
        by_link = defaultdict(list)
        for row in history[era]:
            by_link[base["groups"][row[0]], base["groups"][row[1]]].append(row)
        for link, rows in by_link.items():
            report["by_generation"][" / ".join(link + (era,))] = diagnostics(rows)

    old = report["old"]["live"].get("even_game_equivalents", 0)
    new = report["new"]["live"].get("even_game_equivalents", 0)
    report["new_information_share"] = new / (old + new) if old + new else None
    return report


def estimate(base, current, results):
    # Each pair average is one [0,1] observation. Mix Hoeffding's exponential
    # supermartingales with lambda ~ N(0,1/rho). Invert at e = 1/alpha.
    n = len(results)
    if not n:
        return {"pairs": 0}
    rho = 10
    variance = rho + n / 4
    radius = math.sqrt(2 * variance * math.log(math.sqrt(variance / rho) / 0.05))
    old = base["ratings"]
    gaps = [old[a] - old[b] for a, b, _ in results]
    points = sum(score for _, _, score in results)

    def invert(target):
        if not 0 < target < n:
            return None
        lo, hi = -5000, 5000
        for _ in range(45):
            mid = (lo + hi) / 2
            if sum(expected(g + mid, base["black"]) for g in gaps) < target:
                lo = mid
            else:
                hi = mid
        return (lo + hi) / 2

    low, center, high = (invert(points + x) for x in (-radius, 0, radius))
    drift = sum(current[a] - current[b] - gap for (a, b, _), gap in zip(results, gaps, strict=True)) / n
    positive = low is not None and low > 0
    negative = high is not None and high < 0
    appearances = Counter(x for a, b, _ in results for x in (a, b))
    return dict(
        pairs=n,
        score=points / n,
        agents=len(appearances),
        largest_agent_share=max(appearances.values()) / n,
        expected_score=sum(expected(g, base["black"]) for g in gaps) / n,
        shift_elo=center,
        conditional_95=[low, high],
        current_gap_movement=drift,
        signal=positive or negative,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("action", choices=["freeze", "report", "plan"])
    args = parser.parse_args()
    control = args.run / "analysis"
    snapshot = control / "speed-baseline.json"
    target = control / "speed-study.json"
    engine = read(control / "active-engine.json")["engine_sha256"]
    state = read(args.run / "state.json")
    fit = read(args.run / "order-neutral-ratings.json")
    if fit["games"] != sum(g["status"] == "done" for g in state["slots"]):
        raise ValueError("Rating fit and checkpoint out of sync. Retry after refresh.")
    if args.action == "freeze":
        baseline = freeze(state, fit, engine)
        with snapshot.open("x") as out:
            json.dump(baseline, out)
        return
    base = read(snapshot)
    if state["seed_base"] != base["seed"] or base["engine"] == engine:
        raise ValueError("Expected the same tournament on the new engine")
    previous = read(target) if target.exists() else {}
    if previous and previous["engine"] != engine:
        raise ValueError("Engine changed during study")
    first = len(state["adaptive"]["pairs"])
    followup = previous["first_pair"] if "baseline_pair" in previous else first
    history, links, counts = evidence(state, base, engine, followup)
    report = review(history, links, base, fit)
    report["scheduled_sequence"] = estimate(base, fit["ratings"], history["scheduled"])
    report["ledger"] = dict(counts)
    report["adaptive_enabled"] = "baseline_pair" in previous
    report["followup_pair"] = followup
    report["through_pair_count"] = first
    print(json.dumps(report, indent=2))
    if args.action == "plan":
        if counts["pending"] or report["unknown_all"]["games"]:
            raise ValueError("Resolve unfinished study pairs or unknown builds before replacing the plan")
        # Refuse to authorize more work against a different ledger or build.
        latest = read(args.run / "state.json")
        if (
            engine != read(control / "active-engine.json")["engine_sha256"]
            or len(latest["adaptive"]["pairs"]) != first
            or sum(g["status"] == "done" for g in latest["slots"]) != fit["games"]
            or latest["seed_base"] != base["seed"]
        ):
            raise ValueError("Run advanced during review. Retry.")
        plan = dict(
            seed=base["seed"],
            first_pair=followup,
            engine=engine,
            baseline_pair=base["first_pair"],
            nqf=sorted(a for a in base["ratings"] if base["groups"][a] in NQF),
            controls=sorted(a for a in base["ratings"] if base["groups"][a] in CONTROL),
        )
        tmp = target.with_suffix(".tmp")
        tmp.write_text(json.dumps(plan))
        tmp.replace(target)


if __name__ == "__main__":
    main()
