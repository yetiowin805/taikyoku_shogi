"""Read the match and choice results in results/.

checks.py scores [FILES]    paired match scores; a pair is one recorded start played with both colors
checks.py history           does an agent's answer depend on how a piece came about?
checks.py price             are the moves that a dearer Great General prefers any better?
"""

import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

RESULTS = Path(__file__).resolve().parent / "results"


def read(path):
    with open(path) as f:
        return list(csv.DictReader(f))


def mean(values):
    return f"{np.mean(values):.1f} ± {np.std(values, ddof=1) / len(values) ** 0.5:.1f}"


def scores(*files):
    for path in files or sorted(RESULTS.glob("match_*.csv")):
        games = read(path)
        starts = defaultdict(list)
        for g in games:
            starts[g["slot"], g["ply"]].append(100 * float(g["score"]))
        pairs = [np.mean(s) for s in starts.values() if len(s) == 2]
        taken = Counter(g["score"] for g in games if g["reason"] == "royal")
        ends = dict(Counter(g["reason"] for g in games))
        depth = [np.mean([float(g[k]) for g in games]) for k in ("da", "db")]
        print(f"{games[0]['a']} v {games[0]['b']}, {games[0]['ms']} ms, {len(pairs)} pairs: {mean(pairs)}%")
        print(
            f"  royal wins {taken['1.000']} to {taken['0.000']}, ends {ends}, depth {depth[0]:.2f} and {depth[1]:.2f}"
        )


def history():
    boards = defaultdict(dict)
    for r in read(RESULTS / "history.csv"):
        boards[r["agent"]].setdefault((r["slot"], r["ply"]), {})[r["history"]] = r
    for agent, pairs in boards.items():
        same = {
            k: np.mean([p["kept"][k] == p["swapped"][k] for p in pairs.values()]) for k in ("move", "score", "static")
        }
        print(f"{agent}, {len(pairs)} boards: unchanged " + ", ".join(f"{k} {100 * v:.0f}%" for k, v in same.items()))


def price():
    boards = defaultdict(lambda: defaultdict(list))
    for r in read(RESULTS / "choices.csv"):
        boards[r["slot"], r["ply"]][r["choice"]].append(r)
    groups = defaultdict(list)
    for b in boards.values():
        leads = {c: np.mean([[float(r[f"lead{p}"]) for p in (8, 16, 32, 60)] for r in b[c]], 0) for c in b}
        moved = [b[c][0]["mover"] == "GreatGeneral" for c in ("old", "new")]
        groups["all"].append(leads["new"] - leads["old"])
        if moved == [True, False]:
            groups["only the old agent moves its General"].append(leads["new"] - leads["old"])
    print("new choice minus old, mover's lead after 8, 16, 32 and 60 plies")
    for name, rows in groups.items():
        print(f"  {name}, {len(rows)} boards: " + " | ".join(mean(c) for c in np.array(rows).T))


if __name__ == "__main__":
    {"scores": scores, "history": history, "price": price}[sys.argv[1]](*sys.argv[2:])
