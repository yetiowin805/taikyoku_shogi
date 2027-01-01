"""Print the report's tables from results/. Standard library only."""

import collections
import json
import lzma
import math
import random
import statistics
import sys
from pathlib import Path

RESULTS = Path(__file__).resolve().parent / "results"
JUDGES = ("wide", "plain")
MATE = 500_000
# Times one of the five leaders played in the kit's 561 games.
LEADER_SIDES = 474


def rows(name):
    with lzma.open(RESULTS / f"{name}.jsonl.xz", "rt") as f:
        for line in f:
            yield json.loads(line)


def by_position(name):
    table = collections.defaultdict(dict)
    for r in rows(name):
        table[r["game"], r["ply"]][r["v"]] = r
    return table


def interval(values, groups, draws=2000):
    """95% interval of the mean, resampling whole pairings."""
    sums = collections.defaultdict(lambda: [0.0, 0])
    for value, group in zip(values, groups, strict=True):
        sums[group][0] += value
        sums[group][1] += 1
    pool = list(sums.values())
    rng = random.Random(3)
    means = []
    for _ in range(draws):
        pick = rng.choices(pool, k=len(pool))
        means.append(sum(p[0] for p in pick) / sum(p[1] for p in pick))
    means.sort()
    return f"[{means[int(0.025 * draws)]:+.1f}, {means[int(0.975 * draws)]:+.1f}]"


def verdicts(name):
    """Judge -> move -> score, averaged over its last two depths to cancel the odd-even swing."""
    table = collections.defaultdict(dict)
    for r in rows(name):
        last = r["rows"][-2:] if len(r["rows"]) >= 4 else r["rows"][-1:]
        if last:
            scores = {c: statistics.mean(d[1][i] for d in last) for i, c in enumerate(r["cands"])}
            table[r["game"], r["ply"]][r["v"]] = scores
    return table


def gain(judged, move, base):
    """Points move is better than base, capped at 300 per judge. None if a judge did not score it."""
    if move == base:
        return 0
    if any(m not in judged.get(j, {}) for j in JUDGES for m in (move, base)):
        return None
    return statistics.mean(max(-300, min(300, judged[j][move] - judged[j][base])) for j in JUDGES)


def compare(title, name, judged_name, base="base", only=None):
    table, judged = by_position(name), verdicts(judged_name)
    print(f"\n{title}")
    print(f"{'version':9s} {'n':>4s} depth    ms changed better/worse  gain [95% interval]")
    for version in dict.fromkeys(v for d in table.values() for v in d):
        found, groups, kept = [], [], []
        for key, d in table.items():
            if version not in d or base not in d or (only and d[base]["set"] != only):
                continue
            g = gain(judged[key], d[version]["move"], d[base]["move"])
            if g is not None:
                found.append(g)
                groups.append(d[base]["pair"])
                kept.append((d[version], d[version]["move"] != d[base]["move"]))
        if found:
            depth = statistics.mean(min(r["done"], 12) for r, _ in kept)
            ms = statistics.mean(r["ms"] for r, _ in kept)
            changed = statistics.mean(c for _, c in kept)
            better, worse = sum(g > 15 for g in found), sum(g < -15 for g in found)
            print(
                f"{version:9s} {len(found):4d} {depth:5.2f} {ms:5.0f} {changed:7.0%} {better:6d}/{worse:<5d}"
                f" {statistics.mean(found):+5.1f} {interval(found, groups)}"
            )


def ablation():
    compare("Same depth, one kind of pruning removed", "ablation", "judged")
    table = by_position("ablation")
    print("\nTime to finish the same depth, against the base")
    for version in next(iter(table.values())):
        both = [
            d
            for d in table.values()
            if d["base"]["done"] == d["base"]["depth"] and d[version]["done"] >= d["base"]["depth"]
        ]
        if version not in ("deep", "plain"):
            ratio = sum(d[version]["ms"] for d in both) / sum(d["base"]["ms"] for d in both)
            print(f"{version:9s} {len(both):4d} x{ratio:.2f}")


def root():
    compare(
        "The best move of a full-width depth-3 search of every legal move, against one second",
        "full_root",
        "full_root_judged",
    )


def equal():
    compare("Same clock", "equal_time", "judged")


def check():
    compare("Final check, all positions", "final_check", "final_check_judged")
    compare("Ordinary positions only", "final_check", "final_check_judged", only="fresh")


def iterations():
    table, judged = by_position("iterations"), verdicts("final_check_judged")
    print("\nWhat one more iteration is worth")
    for d in range(2, 7):
        found, groups, ms = [], [], []
        for key, v in table.items():
            if f"d{d}" in v and f"d{d + 1}" in v:
                old, new = v[f"d{d}"], v[f"d{d + 1}"]
                g = gain(judged[key], new["move"], old["move"])
                if g is not None:
                    found.append(g)
                    groups.append(old["pair"])
                    ms.append(new["ms"] - old["ms"])
        mean = statistics.mean(found)
        print(f"{d} to {d + 1}: {len(found):3d} {mean:+5.1f} {interval(found, groups)}  {statistics.mean(ms):.0f} ms")


def collapses():
    table = by_position("collapses")
    # Score of the played move at each depth, by version.
    scores = {k: {v: {d: s[0] for d, s in r["rows"]} for v, r in d.items()} for k, d in table.items()}
    for title, wanted in (("Collapses", True), ("Ordinary turns", False)):
        for depth in (None, 4, 5, 6):
            blind = []
            for key, d in table.items():
                r = d["base"]
                at = r["depth"]
                if ("fall" in r) != wanted or (depth and at != depth) or at not in scores[key]["base"]:
                    continue
                half = r.get("fall", 300) / 2
                if not wanted or scores[key]["base"][at] > r["said"] - half:
                    blind.append((key, at, half))
            print(f"\n{title}{f' at depth {depth}' if depth else ''}: {len(blind)} still blind in a fresh search")
            line = []
            for version in table[blind[0][0]]:
                hit = [
                    scores[k][version][at] <= scores[k]["base"][at] - half
                    for k, at, half in blind
                    if at in scores[k][version]
                ]
                if version != "base":
                    line.append(f"{version} {sum(hit)}/{len(hit)}")
            for more in (1, 2):
                hit = [
                    scores[k]["base"][at + more] <= scores[k]["base"][at] - half
                    for k, at, half in blind
                    if at + more in scores[k]["base"]
                ]
                line.append(f"+{more} ply {sum(hit)}/{len(hit)}")
            print("  sees it: " + ", ".join(line))


def replies():
    print("\nWhere the policy ranks the reply that was played, when that player had already seen the gain")
    for kind in ("capture", "quiet"):
        for version, label in (("first", "Full50 alone"), ("exact", "with exact reranking")):
            ranks = [r["rank"] for r in rows("replies") if r["kind"] == kind and r["saw"] and r["v"] == version]
            ranks = [r for r in ranks if r]
            share = ", ".join(f"top {k} {statistics.mean(r <= k for r in ranks):.0%}" for k in (1, 5, 10, 20, 30, 60))
            print(f"{kind:8s} {label:21s} {len(ranks):3d}  {share}")


def claims():
    table = by_position("claims")
    print("\nPositions where a search with one second claims a forced result")
    for claim in ("win", "loss"):
        for withdrawn in (True, False):
            group = [
                d
                for d in table.values()
                if d["base"]["claim"] == claim and (d["base"]["then"] == "withdrawn") == withdrawn
            ]
            sign = 1 if claim == "win" else -1
            text = ", ".join(f"{v} {sum(sign * d[v]['score'] >= MATE for d in group)}" for v in group[0])
            print(f"{claim}, {'withdrawn' if withdrawn else 'kept'} in the game: {len(group)} positions. {text}")


def losses():
    """Every turn on which a leader newly called its game lost, in all splits."""
    table = by_position("losses")
    lost = {k: d for k, d in table.items() if d["base"]["score"] <= -MATE}
    print(f"\nThe leader, asked again, calls {len(lost)} of {len(table)} claimed losses lost")
    for version in ("mr", "recheck", "mates", "mates_recheck"):
        print(f"{version:14s} finds a way out in {sum(d[version]['score'] > -MATE for d in lost.values())}")
    saved = []
    for r in rows("losses_judged"):
        truth = dict(zip(r["cands"], r["rows"][-1][1], strict=True))
        d = lost.get((r["game"], r["ply"]))
        if d and d["mr"]["move"] != d["base"]["move"] and truth.get(d["mr"]["move"], -MATE) > -MATE:
            saved.append((truth[d["mr"]["move"]], r["game"], r["ply"], d["base"]["move"], d["mr"]["move"]))
    for score, game, ply, old, new in sorted(saved, reverse=True):
        print(f"  {game[4:]}, {ply}: {old} loses by force, {new} keeps {score:+,}")
    worth = [1 / (1 + math.exp(-s[0] / 1400)) for s in saved] + [0] * (LEADER_SIDES - len(saved))
    print(
        f"{len(saved)} saved. Over {LEADER_SIDES} games played by a leader: {100 * statistics.mean(worth):.1f} points in 100"
        f" {interval([100 * w for w in worth], range(len(worth)))}"
    )


def matches():
    print("\nMatches from level starts, both colors, 80 plies on a running clock")
    table = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in rows("matches"):
        table[r["v"]][r["game"], r["ply"]].append(r)
    for version, starts in table.items():
        pairs = [p for p in starts.values() if len(p) == 2]
        played = [r for p in pairs for r in p]
        text = []
        for label, score in (
            ("expected", lambda e: 1 / (1 + math.exp(-e / 1400))),
            ("lead 300+", lambda e: 0.5 + 0.5 * ((e > 300) - (e < -300))),
        ):
            points = [100 * statistics.mean(score(r["end"]) for r in p) for p in pairs]
            text.append(f"{label} {statistics.mean(points):.1f}% {interval(points, range(len(points)))}")
        won, lost = sum(r["end"] > 300 for r in played), sum(r["end"] < -300 for r in played)
        base, new = (statistics.mean(r["depth"][i] for r in played) for i in (0, 1))
        bank, left = (statistics.mean(r["left"][i] for r in played) / 1000 for i in (0, 1))
        print(
            f"{version:7s} {len(played):3d} games  {'  '.join(text)}  ahead {won}, behind {lost}"
            f"  depth {new:.2f} against {base:.2f}  seconds left {left:.0f} against {bank:.0f}"
        )


def playouts():
    """Rank 1 against itself from the turns where the recheck changes the move. One side has the recheck."""

    def expected(r):
        if r["why"] == "cap":
            return 1 / (1 + math.exp(-r["end"] / 1400))
        return 0.5 if r["why"] == "draw" else float(r["end"] > 0)

    starts = collections.defaultdict(dict)
    for r in rows("recheck_playouts"):
        # Black moves at odd plies. Keep the games by whether the mover has the recheck.
        starts[r["game"], r["ply"]][r["black"] == (r["ply"] % 2 == 1)] = r
    new = [expected(d[True]) for d in starts.values()]
    old = [1 - expected(d[False]) for d in starts.values()]
    print(f"\nPlayed on from {len(starts)} turns: mover scores {sum(new):.2f} with the recheck, {sum(old):.2f} without")
    for name, has in (("with", True), ("without", False)):
        print(f"  {name}: {sum(d[has]['why'] == 'won' for d in starts.values())} decided within 100 plies")
    worth = [100 * (a - b) for a, b in zip(new, old, strict=True)] + [0] * (LEADER_SIDES - len(new))
    print(f"  {statistics.mean(worth):.1f} points in 100 per leader game {interval(worth, range(len(worth)))}")


SECTIONS = dict(
    ablation=ablation,
    root=root,
    equal=equal,
    collapses=collapses,
    replies=replies,
    check=check,
    iterations=iterations,
    claims=claims,
    losses=losses,
    matches=matches,
    playouts=playouts,
)


def main():
    for name in sys.argv[1:] or SECTIONS:
        SECTIONS[name]()


if __name__ == "__main__":
    main()
