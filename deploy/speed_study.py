"""Freeze expectations, report, or authorize a bounded tranche of rolling-policy proposals."""

import argparse
import json
import math
from collections import Counter, defaultdict
from pathlib import Path

CLOCK = {"initial_ms": 60000, "increment_ms": 1000}
CONTROL = {"v10", "policy_v2"}
NQF = {"policy_v3", "policy_v4", "policy_v5", "policy_v5.1", "policy_v6"}
BATCH = 12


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


def evidence(state, base, engine):
    slots = {g["id"]: g for g in state["slots"]}
    pairs = state["adaptive"]["pairs"][base["first_pair"] :]
    results = []
    for pair in pairs:
        if pair["reason"] != "speed_study":
            continue
        a, b = pair["agents"]
        games = [slots[i] for i in pair["slot_ids"]]
        if any(g["status"] != "done" for g in games):
            # Never selectively count the faster return games.
            raise ValueError("Unresolved study pair. Wait for both games before reviewing.")
        if len(games) != 2 or {g["a_is_black"] for g in games} != {False, True}:
            raise ValueError("Expected a color-swapped pair")
        for g in games:
            if g["time_control"] != CLOCK or (g["model_a"], g["model_b"]) != (a, b):
                raise ValueError("Study clock or players changed")
            record = read(Path(g["game_path"]))
            if any(record[color]["engine_sha256"] != engine for color in ("black", "white")):
                raise ValueError("Mixed engine evidence. Review the study manually.")
        results.append((a, b, sum(g["score_a"] for g in games) / 2))
    return results


def estimate(base, current, results):
    # Each pair average is one [0,1] observation. Mix Hoeffding's exponential
    # supermartingales with lambda ~ N(0,1/rho). Invert at e = 1/alpha.
    n = len(results)
    if not n:
        return {"pairs": 0}, True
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
    # Small effects can settle in ordinary play. Even clear signals get a hard cap.
    if positive or negative:
        sign = 1 if positive else -1
        more = n < 300 and (center is None or sign * (center - drift) > 25)
    else:
        more = n < 96 or (n < 192 and center is not None and abs(center) >= 50)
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
    ), more


def shortlist(state, fit, base, results):
    ratings = fit["ratings"]
    groups = base["groups"]
    main = set(max(fit["components"], key=len))
    pool = set(base["ratings"]).intersection(main) - set(state.get("retired", []))
    members = defaultdict(list)
    for a in sorted(groups.keys() & ratings.keys(), key=lambda x: (-ratings[x], x)):
        members[groups[a]].append(a)
    endpoints = {a for row in members.values() for a in (row[0], row[-1])}
    volume, versus, meetings = Counter(), Counter(), Counter()
    for g in state["slots"]:
        a, b = g["model_a"], g["model_b"]
        if g.get("time_control") != CLOCK or g["status"] not in {"done", "pending", "running"}:
            continue
        if (
            a not in groups
            or b not in groups
            or a not in ratings
            or b not in ratings
            or abs(ratings[a] - ratings[b]) > 500
        ):
            continue
        if groups[b] in NQF:
            a, b = b, a
        volume[groups[a], groups[b]] += 1
        versus[a, groups[b]] += 1
        versus[b, groups[a]] += 1
        meetings[a, b] += 1

    exposure = Counter()
    links = Counter()
    repeats = Counter()
    for a, b, _ in results:
        exposure.update([a, b])
        links[groups[a], groups[b]] += 1
        repeats[a, b] += 1
    choices = {}
    for a in sorted(pool):
        if groups[a] not in NQF:
            continue
        for b in sorted(pool):
            gap = abs(ratings[a] - ratings[b])
            if groups[b] not in CONTROL or gap > 180:
                continue
            link = groups[a], groups[b]
            endpoint = sum(x in endpoints and versus[x, groups[y]] < 4 for x, y in ((a, b), (b, a)))
            bonus = 1 + 0.5 * (volume[link] < 100) + endpoint
            p = expected(gap, 0)
            choices[a, b] = bonus * (p * (1 - p)) ** 2 / (1 + meetings[a, b] / 6)

    def priority(pair):
        a, b = pair
        spread = (1 + exposure[a]) * (1 + exposure[b]) * (1 + links[groups[a], groups[b]])
        return choices[pair] / (math.sqrt(spread) * (1 + repeats[pair]) ** 2)

    selected = []
    while choices and len(selected) < BATCH:
        a, b = max(choices, key=priority)
        del choices[a, b]
        selected.append([a, b])
        exposure.update([a, b])
        links[groups[a], groups[b]] += 1
    return selected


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
    if target.exists() and read(target)["engine"] != engine:
        raise ValueError("Engine changed during study")
    results = evidence(state, base, engine)
    report, more = estimate(base, fit["ratings"], results)
    candidates = shortlist(state, fit, base, results) if more else []
    limit = 300 if report.get("signal") else (96 if len(results) < 96 else 192)
    candidates = candidates[: max(0, limit - len(results))]
    print(json.dumps(dict(report, recommend_more=more, candidates=candidates), indent=2))
    if args.action == "plan":
        # Refuse to authorize more work against a different ledger or build.
        if engine != read(control / "active-engine.json")["engine_sha256"] or len(
            read(args.run / "state.json")["adaptive"]["pairs"]
        ) != len(state["adaptive"]["pairs"]):
            raise ValueError("Run advanced during review. Retry.")
        first = len(state["adaptive"]["pairs"])
        plan = dict(seed=base["seed"], first_pair=first, engine=engine, candidates=candidates)
        tmp = target.with_suffix(".tmp")
        tmp.write_text(json.dumps(plan))
        tmp.replace(target)


if __name__ == "__main__":
    main()
