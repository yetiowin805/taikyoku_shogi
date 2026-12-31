"""Print the study's tables from the stored results. Needs Python 3.10+ and numpy."""

import argparse
import collections
import json
import lzma
from pathlib import Path

import numpy as np

RESULTS = Path(__file__).resolve().parent / "results"
BUDGETS = [250, 1000, 4000]
CAP = 300
THRESHOLDS = [300, 700, 1500]
# Batches judged together share one file, so their moves are scored against the same best move.
JUDGES = {"a": "ab", "b": "ab", "c": "cd", "d": "cd", "e": "de", "h": "h", "o": "o", "g": "g"}


def load(name):
    with lzma.open(RESULTS / f"{name}.jsonl.xz", "rt") as source:
        return [json.loads(line) for line in source]


def clock_move(iterations, increment):
    """The iteration a tournament clock would stop at: `increment` a move and 60 of them banked."""
    bank = 60 * increment
    hard = bank - 1000 if increment >= 250 else bank
    soft = min(increment, hard)
    admission = min(soft + (hard + 1000) / 100, hard)
    limit = min(soft + (hard + 1000) / 10, hard)
    chosen = None
    last = None
    spent = 0
    extended = False
    for iteration in iterations:
        end = iteration[4] / 1000
        if last is not None:
            estimate = last * 3
            if extended or estimate > admission - spent:
                break
            extended = estimate > soft - spent
            if end > limit:
                return chosen[2], limit
        chosen = iteration
        last = end - spent
        spent = end
    return (chosen[2], chosen[4] / 1000) if chosen else None


def moves(row, steps=False):
    """{budget: (move, milliseconds used)}. With `steps`, budgets count expanded nodes."""
    if "its" in row:
        found = {b: clock_move(row["its"], b) for b in BUDGETS}
        return {b: m for b, m in found.items() if m}
    return {s["ms"]: (s["mv"], s["ms"]) for s in row["steps" if steps else "shots"]}


def judged(name):
    """{judge: {position: {move: score}}}, averaged over the last two depths to cover odd and even."""
    out = collections.defaultdict(dict)
    for row in load(f"judge_{JUDGES[name]}"):
        depths = [scores for depth, scores in row["its"] if depth >= 3]
        depths = depths or [scores for _, scores in row["its"]]
        if depths:
            scores = np.mean(depths[-2:], axis=0)
            out[row["v"]][row["game"], row["ply"]] = dict(zip(row["cands"], scores, strict=True))
    return out


def source(position):
    """The archive game a position comes from. Boards from matches carry a longer tag."""
    return position[0].split("/")[0]


def by_game(positions, draws=1000, seed=0):
    """Bootstrap index sets that resample whole games."""
    games = np.array([source(p) for p in positions])
    names = np.unique(games)
    groups = [np.where(games == g)[0] for g in names]
    rng = np.random.default_rng(seed)
    return [np.concatenate([groups[i] for i in rng.integers(0, len(names), len(names))]) for _ in range(draws)]


def interval(values, samples):
    low, high = np.percentile([values[s].mean() for s in samples], [2.5, 97.5])
    return f"{values.mean():+6.1f} [{low:+.0f}, {high:+.0f}]"


def regret(name, base, budgets=None, steps=False):
    budgets = budgets or BUDGETS
    chosen = collections.defaultdict(dict)
    used = collections.defaultdict(list)
    for row in load(name):
        for budget, (move, ms) in moves(row, steps).items():
            if budget in budgets:
                chosen[row["v"], budget][row["game"], row["ply"]] = move
                used[row["v"], budget].append(ms)
    versions = list(dict.fromkeys(v for v, _ in chosen))
    shared = set.intersection(*[set(c) for c in chosen.values()])
    for judge, scores in judged(name).items():
        positions = sorted(p for p in shared if p in scores and all(c[p] in scores[p] for c in chosen.values()))
        loss = {
            key: np.array([min(CAP, max(scores[p].values()) - scores[p][c[p]]) for p in positions])
            for key, c in chosen.items()
        }
        samples = by_game(positions)
        games = len({source(p) for p in positions})
        print(f"\n{name}, judge {judge}: {len(positions)} positions, {games} games")
        print(f"mean loss in points, capped at {CAP}, at budgets {budgets}, and the time used")
        for v in versions:
            keys = [(v, b) for b in budgets if (v, b) in loss]
            cells = " ".join(f"{loss[k].mean():6.1f}" for k in keys)
            times = " ".join(f"{np.mean(used[k]):5.0f}" for k in keys)
            line = f"  {v:10s} {cells}   {times}"
            if base and v != base:
                line += "   minus " + base + ": "
                line += "  ".join(interval(loss[k] - loss[base, k[1]], samples) for k in keys if (base, k[1]) in loss)
            print(line)


def inside():
    """Changes inside alpha-beta: difference in loss, averaged over the two judges."""
    for name, versions in (("b", ["fade40", "fade80", "single80"]), ("c", ["fade40e", "early", "keep"])):
        chosen = collections.defaultdict(dict)
        for row in load(name):
            for budget, (move, _) in moves(row).items():
                chosen[row["v"], budget][row["game"], row["ply"]] = move
        tables = list(judged(name).values())
        for v in versions:
            cells = []
            for budget in BUDGETS:
                new, old = chosen[v, budget], chosen["cache", budget]
                positions = sorted(p for p in new if p in old and all(p in t for t in tables))
                gaps = [
                    [
                        min(CAP, max(t[p].values()) - t[p][new[p]]) - min(CAP, max(t[p].values()) - t[p][old[p]])
                        for p in positions
                    ]
                    for t in tables
                ]
                cells.append(interval(np.mean(gaps, axis=0), by_game(positions)))
            print(f"  {v:10s} {'  '.join(cells)}")


def trees(name):
    """What each tree did with its time."""
    groups = collections.defaultdict(list)
    for row in load(name):
        if "shots" in row:
            groups[row["v"]].append(row)
    print(f"\n{name}: medians a search, shares of time are means")
    print("  version    nodes opened  moves valued  policy %  leaf %  mean depth  deepest")
    for v, rows in groups.items():
        opened = np.median([r["exp"] for r in rows])
        valued = np.median([r["valued"] for r in rows])
        policy = np.mean([100 * r["pus"] / r["us"] for r in rows])
        leaf = np.mean([100 * r["lus"] / r["us"] for r in rows])
        mean = np.mean([r["mdepth"] for r in rows])
        deepest = np.mean([r["depth"] for r in rows])
        print(f"  {v:10s} {opened:8.0f} {valued:13.0f} {policy:9.0f} {leaf:7.0f} {mean:11.1f} {deepest:8.1f}")


def diagnosis():
    """Where a tree's opinion of its own move first parts from a 1.5 s alpha-beta search."""
    counts = collections.defaultdict(collections.Counter)
    ranks = collections.defaultdict(list)
    for row in load("why"):
        if not row.get("why"):
            continue
        last = row["why"][-1]
        counts[row["v"]][last.get("why")] += 1
        if last.get("why") == "unlisted":
            ranks[row["v"]].append(last["reply_rank"])
    for v, count in counts.items():
        print(f"  {v:10s} {dict(count)}  policy rank of the missing reply: {sorted(ranks[v])}")


def price():
    """Exact value against a yes-or-no answer, for the policy's first 20 moves."""
    print("  leaf depth   exact ms/move   bound ms/move   ratio of the totals")
    for depth in range(4):
        rows = np.array([r["r"] for r in load("price") if r["depth"] == depth], float)
        n, exact, bound = rows[:, 0], rows[:, 1], rows[:, 2]
        print(
            f"  {depth:10d} {np.median(exact / n) / 1000:15.3f}"
            f" {np.median(bound / n) / 1000:15.3f} {exact.sum() / bound.sum():12.1f}"
        )


def policy():
    """How rarely alpha-beta calls the network, and what each call costs."""
    rows = [r for r in load("c") if r["v"] == "ab"]
    columns = {
        "positions searched": [r["nodes"] for r in rows],
        "network calls": [r["lab"]["policy_calls"] for r in rows],
        "ms a call": [r["lab"]["policy_ns"] / r["lab"]["policy_calls"] / 1e6 for r in rows],
        "% of the time": [r["lab"]["policy_ns"] / r["us"] / 10 for r in rows],
    }
    print(f"  {len(rows)} searches of up to 7 s: 10th percentile, median, 90th percentile")
    for label, values in columns.items():
        low, middle, high = np.percentile(values, [10, 50, 90])
        print(f"  {label:20s} {low:10.1f} {middle:10.1f} {high:10.1f}")


def missing(name, version, base):
    """Loss the tree cannot avoid because no better move is on its root list."""
    scores = judged(name)
    rows = load(name)
    roots = {(r["game"], r["ply"]): {m[0] for m in r["root"]} for r in rows if r["v"] == version}
    total = []
    forced = []
    for table in scores.values():
        for r in rows:
            position = (r["game"], r["ply"])
            if r["v"] != version or position not in table:
                continue
            s = table[position]
            best = max(s.values())
            listed = max((x for m, x in s.items() if m in roots[position]), default=-1e9)
            total.append(min(CAP, best - s[moves(r)[4000][0]]))
            forced.append(min(CAP, best - listed))
    print(
        f"  {name}/{version}: loss {np.mean(total):.1f} a move, {np.mean(forced):.1f} of it because"
        f" the better move was never on the root list"
    )


def floor():
    """How much each judge dislikes the other's favourite: loss below this level means little."""
    for name in ("a", "d", "e", "h"):
        tables = judged(name)
        one, two = tables.values()
        for label, x, y in ((" then ".join(tables), one, two), ("reversed", two, one)):
            loss = [min(CAP, max(y[p].values()) - y[p][max(x[p], key=x[p].get)]) for p in x if p in y]
            print(f"  {name} {label}: {np.mean(loss):.1f}")


def match(name):
    """Paired games. Score at several thresholds on the final judgement of games cut short."""
    pairs = collections.defaultdict(lambda: collections.defaultdict(list))
    rows = load(name)
    for r in rows:
        end = r["end"] if r["black"] else -r["end"]
        pairs[r["v"]][r["game"], r["ply"]].append((end, r["ms"], r["why"], len(r["log"])))
    for v, starts in pairs.items():
        positions = [p for p, g in starts.items() if len(g) == 2]
        ends = np.array([[g[0] for g in starts[p]] for p in positions], float)
        samples = by_game(positions)
        flat = [g for p in positions for g in starts[p]]
        ms = np.mean([g[1] for g in flat], axis=0)
        natural = [g[0] for g in flat if g[2] != "cap"]
        print(
            f"\n{name}: {v} against alpha-beta, {len(flat)} games, {len(positions)} starts,"
            f" {len({p[0] for p in positions})} source games"
        )
        for t in THRESHOLDS:
            score = 100 * ((ends > t) + 0.5 * (abs(ends) <= t)).mean(1)
            low, high = np.percentile([score[s].mean() for s in samples], [2.5, 97.5])
            wins = int((ends > t).sum())
            losses = int((ends < -t).sum())
            print(
                f"  beyond {t:4d} points: {score.mean():.1f}% [{low:.0f}, {high:.0f}]"
                f"  {wins} won, {ends.size - wins - losses} level, {losses} lost"
            )
        print(f"  mean margin, capped at 3000: {interval(np.clip(ends, -3000, 3000).mean(1), samples)}")
        print(
            f"  ms a move: alpha-beta {ms[0]:.0f}, other side {ms[1]:.0f}."
            f" Finished games: {sum(e > 0 for e in natural)} won, {sum(e < 0 for e in natural)} lost"
        )


def compare(one, two):
    """Two versions that played the control from the same starts."""
    scores = []
    for name in (one, two):
        ends = collections.defaultdict(list)
        for r in load(name):
            ends[r["game"], r["ply"]].append(r["end"] if r["black"] else -r["end"])
        scores.append({p: 50 + 50 * np.mean([(e > 300) - (e < -300) for e in v]) for p, v in ends.items()})
    positions = [p for p in scores[0] if p in scores[1]]
    gaps = np.array([scores[0][p] - scores[1][p] for p in positions])
    print(f"\n{one} minus {two}, percentage points: {interval(gaps, by_game(positions))}")


def drift(name):
    """How alpha-beta's own score moves from one of its turns to the next, in its favour."""
    changes = []
    for r in load(name):
        # Black moves on odd turns, and scores in the log are Black-positive.
        first = r["ply"] % 2 == 1
        scores = [
            entry[1] * (-1 if r["black"] else 1)
            for i, entry in enumerate(r["log"])
            if (first ^ (i % 2 == 1)) != r["black"]
        ]
        changes += list(np.diff(np.clip(scores, -6000, 6000)))
    changes = np.array(changes)
    print(f"{name}: {len(changes)} turns, median {np.median(changes):+.0f}, mean {changes.mean():+.1f}")
    for low, high in ((0, 30), (30, 100), (100, 300), (300, 600), (600, 1e9)):
        size = abs(changes)
        inside = (size >= low) & (size < high)
        share = changes[inside].sum() / len(changes)
        print(f"  changes from {low:3d} points: {inside.sum():5d}, net {share:+5.1f} a turn")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "table",
        choices=[
            "scaling",
            "diagnosis",
            "price",
            "policy",
            "inside",
            "fixes",
            "expansions",
            "missing",
            "floor",
            "holdout",
            "drift",
            "match",
        ],
    )
    table = parser.parse_args().table
    if table == "scaling":
        regret("a", "ab")
        trees("a")
    elif table == "diagnosis":
        diagnosis()
    elif table == "price":
        price()
    elif table == "policy":
        policy()
    elif table == "inside":
        inside()
    elif table == "fixes":
        for name in ("b", "c", "d", "e"):
            regret(name, "cache")
            trees(name)
    elif table == "expansions":
        regret("o", None, [25, 50, 100, 200, 400, 800], steps=True)
    elif table == "missing":
        for version in ("l2m0", "cut", "c40"):
            missing("d", version, "cache")
    elif table == "floor":
        floor()
    elif table == "holdout":
        regret("h", "cache")
        trees("h")
    elif table == "drift":
        drift("match_1000")
        regret("g", "cache", [1000])
    else:
        for path in sorted(RESULTS.glob("match_*.jsonl.xz")):
            match(path.name.removesuffix(".jsonl.xz"))
        compare("match_1000_net", "match_1000")


if __name__ == "__main__":
    main()
