"""Compare versions on the single-decision tests in decisions.csv.gz.

    python3 compare.py                                   # every version against top10h, mixed positions
    python3 compare.py --reference parent --sets opening_1,opening_2

A loss is how many points a version's move falls behind the best judged move, capped at 1,000.
Intervals resample whole games, because positions from one game are related.
"""

import argparse
import csv
import gzip
import random
from collections import defaultdict
from pathlib import Path

JUDGES = {"full-list": "loss_full_list_judge", "policy": "loss_policy_judge"}


def load(path, sets):
    """Return losses[judge][version][(set, slot, ply)] and mean depth per version."""
    losses = {name: defaultdict(dict) for name in JUDGES}
    depth = defaultdict(list)
    with gzip.open(path, "rt", newline="") as f:
        for row in csv.DictReader(f):
            if row["position_set"] not in sets:
                continue
            key = (row["position_set"], int(row["slot"]), int(row["ply"]))
            depth[row["version"]].append(float(row["depth"]))
            for name, column in JUDGES.items():
                if row[column]:
                    losses[name][row["version"]][key] = float(row[column])
    return losses, {v: sum(d) / len(d) for v, d in depth.items()}


def interval(pairs, rng, draws):
    """95% interval of the mean difference, resampling games."""
    games = defaultdict(list)
    for key, d in pairs:
        games[key[1]].append(d)
    blocks = [(sum(v), len(v)) for v in games.values()]
    means = []
    for _ in range(draws):
        sample = rng.choices(blocks, k=len(blocks))
        means.append(sum(b[0] for b in sample) / sum(b[1] for b in sample))
    means.sort()
    return means[int(0.025 * draws)], means[int(0.975 * draws)]


def main():
    here = Path(__file__).parent
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--file", default=here / "decisions.csv.gz")
    ap.add_argument("--reference", default="top10h")
    ap.add_argument("--sets", default="mixed_1,mixed_2,mixed_3")
    ap.add_argument("--draws", type=int, default=1000)
    args = ap.parse_args()
    losses, depth = load(args.file, set(args.sets.split(",")))
    rng = random.Random(1)
    for name, by_version in losses.items():
        ref = by_version.get(args.reference)
        if not ref:
            continue
        print(f"{name} judge, difference from {args.reference}")
        for version, mine in by_version.items():
            pairs = [(k, mine[k] - ref[k]) for k in mine if k in ref]
            if not pairs or version == args.reference:
                continue
            mean = sum(d for _, d in pairs) / len(pairs)
            lo, hi = interval(pairs, rng, args.draws)
            loss = sum(mine[k] for k, _ in pairs) / len(pairs)
            print(
                f"  {version:12} positions {len(pairs):4d}  depth {depth[version]:.2f}  "
                f"loss {loss:6.1f}  difference {mean:+6.1f} [{lo:+6.1f}, {hi:+6.1f}]"
            )


if __name__ == "__main__":
    main()
