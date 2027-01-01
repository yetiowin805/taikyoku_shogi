"""Print the tables of this study from results/. Standard library only."""

import collections
import csv
import json
import lzma
import math
import statistics
from pathlib import Path

RESULTS = Path(__file__).resolve().parent / "results"


def read(name):
    with (RESULTS / f"{name}.csv").open() as file:
        return list(csv.DictReader(file))


def searches(name, timed=False):
    table = collections.defaultdict(dict)
    versions = collections.defaultdict(list)
    for row in read(name):
        table[row["run"], row["slot"], row["ply"], row["agent"]][row["version"]] = row
        if row["version"] not in versions[row["agent"]]:
            versions[row["agent"]].append(row["version"])
    print(f"\n{name}")
    for agent, names in versions.items():
        for version in names:
            pairs = [
                (t["base"], t[version]) for (*_, a), t in table.items() if a == agent and {"base", version} <= set(t)
            ]
            line = f"  {agent:7s} {version:9s} n {len(pairs):3d}"
            if timed:
                # Every search stops on the clock, so compare how deep it got.
                line += f"  depth {statistics.mean(int(n['depth']) for _, n in pairs):.2f}"
                line += f"  stopped at 2 or less {sum(int(n['depth']) <= 2 for _, n in pairs)}"
            else:
                for key in ("nodes", "ms"):
                    ratio = sum(int(n[key]) for _, n in pairs) / sum(int(b[key]) for b, _ in pairs)
                    line += f"  {key} x{ratio:.2f}"
                line += f"  largest {max(int(n['nodes']) for _, n in pairs)}"
            same, score = (sum(b[key] == n[key] for b, n in pairs) for key in ("move", "score"))
            print(f"{line}  same move {same}, score {score}")
            kids = [(int(n["q_moves"]), int(n["q_promotions"])) for _, n in pairs if n.get("q_moves")]
            if kids and version == "base":
                print(
                    f"          promotions are {sum(p for _, p in kids) / sum(q for q, _ in kids):.0%} of capture moves"
                )


def probes():
    total = collections.defaultdict(collections.Counter)
    for row in read("root_probes"):
        for key, value in row.items():
            if key not in ("slot", "ply", "agent"):
                total[row["agent"]][key] += int(value)
    print("\nroot probes at depth 2")
    for agent, counts in total.items():
        print(f"  {agent:7s}", dict(counts))


def judged():
    gaps = collections.defaultdict(list)
    for row in read("judged"):
        gaps[row["agent"], row["judge"]].append(int(row["score_with"]) - int(row["score_without"]))
    print("\njudged moves, with the rule minus without")
    for (agent, judge), values in gaps.items():
        print(
            f"  {agent} judged by {judge}: n {len(values)} mean {statistics.mean(values):+.0f} median {statistics.median(values):+.0f}"
        )


def matches():
    games = collections.defaultdict(lambda: collections.defaultdict(list))
    with lzma.open(RESULTS / "matches.jsonl.xz", "rt") as file:
        for line in file:
            row = json.loads(line)
            games[row["v"], row["increment_ms"]][row["game"], row["ply"]].append(row)
    print("\nmatches, complete color pairs only")
    for (version, ms), starts in games.items():
        pairs = [rows for rows in starts.values() if len(rows) == 2]
        if len(pairs) < 2:
            continue
        scores = [statistics.mean(1 / (1 + math.exp(-r["end"] / 1400)) for r in rows) for rows in pairs]
        flat = [r for rows in pairs for r in rows]
        base, new = (statistics.mean(r["depth"][i] for r in flat) for i in (0, 1))
        ahead, behind = sum(r["end"] > 300 for r in flat), sum(r["end"] < -300 for r in flat)
        error = statistics.stdev(scores) / len(scores) ** 0.5
        print(
            f"  {version} +{ms} ms: {len(flat)} games, {100 * statistics.mean(scores):.1f} +- {100 * error:.1f},"
            f" ahead {ahead} behind {behind}, depth {new:.2f} against {base:.2f}"
        )


if __name__ == "__main__":
    for group in ("selected_depth2", "ordinary_depth3", "ordinary_depth3_main", "promotions_depth4"):
        searches(group)
    for group in ("selected_clock", "ordinary_1s"):
        searches(group, timed=True)
    probes()
    judged()
    matches()
