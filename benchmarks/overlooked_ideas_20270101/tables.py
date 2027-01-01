"""Print the tables in README.md from the files in results/."""

import sys
from collections import Counter
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).parent / "results"


def matches():
    d = pd.read_csv(HERE / "matches.csv")
    print("setting | time a move | pairs | score | mean depth | lead after 30 and 100 plies")
    for (setting, ms), g in d.groupby(["setting", "ms"]):
        pairs = g.groupby(["run", "slot", "ply"]).agg(
            s=("score", "mean"), n=("score", "size"), a=("lead30", "mean"), b=("lead100", "mean")
        )
        pairs = pairs[pairs.n == 2]
        print(
            f"{setting} | {ms:.0f} ms | {len(pairs)} | {100 * pairs.s.mean():.1f}% ± {100 * pairs.s.sem():.1f} | "
            f"{g.da.mean():.2f} / {g.db.mean():.2f} | {pairs.a.mean():+.0f} ± {pairs.a.sem():.0f}, {pairs.b.mean():+.0f} ± {pairs.b.sem():.0f}"
        )


def book():
    d = pd.read_csv(HERE / "book_lines.csv")
    print(
        "run | setting | games | score, clustered on the first 12 plies | White, Black | moves from the store | lines after 8, 12, 20 plies | lead after 30, 100"
    )
    for name in ("b1", "b2", "b3", "b4"):
        g = d[d.run == name]
        for setting, x in [(s, g[g.setting == s]) for s in g.setting.unique()] + [("all", g)]:
            if x.empty:
                continue
            line = x.first_plies.str.split(" ")
            first = line.str[:12].str.join(" ")
            m = x.score.mean()
            se = np.sqrt(((x.score - m).groupby(first).sum() ** 2).sum()) / len(x)
            sides = x.groupby("a_black").score.mean() * 100
            lines = [line.str[:n].str.join(" ").nunique() for n in (8, 12, 20)]
            print(
                f"{name} | {setting} | {len(x)} | {100 * m:.1f}% ± {100 * se:.1f} | {sides[0]:.0f}, {sides[1]:.0f} | {x.stored.mean():.1f} | "
                f"{lines} | {x.lead30.mean():+.0f}, {x.lead100.mean():+.0f}"
            )
    old = (
        d[d.run == "b4"]
        .pivot_table(index="opponent", columns="setting", values="score", aggfunc=["mean", "size"])
        .dropna()
    )
    old = old[(old["size"] == 2).all(axis=1)]["mean"]
    gain = 100 * (old.old_book - old.old_plain)
    print(
        f"b4, same opponents with and without the book: {gain.mean():+.1f} ± {gain.sem():.1f} over {len(gain)} opponents"
    )


def choices():
    d = pd.read_csv(HERE / "choices.csv")
    for run, r in d.groupby("run", sort=False):
        names = list(r.setting.unique())
        base = names[0] if "base" not in names else "base"
        key = ["slot", "ply"]
        b = r[r.setting == base].set_index(key)
        for name in names:
            if name == base:
                continue
            x = r[r.setting == name].set_index(key).loc[b.index]
            same = x.move == b.move
            gain = (x.judged - b.judged).clip(-600, 600).where(~same, 0.0)
            per_pair = gain.groupby(b.pair.values).mean()
            late = b.index.get_level_values("ply")
            bands = []
            for lo, hi in ((0, 5), (5, 10), (10, 20), (20, 40), (40, 60), (60, 400)):
                v = gain[(late >= lo) & (late < hi)]
                if len(v) > 9:
                    bands.append(f"{lo}-{hi - 1}: {v.mean():+.0f} ± {v.sem():.0f}")
            print(
                f"{run} | {name} | {len(b)} positions | {per_pair.mean():+.1f} ± {per_pair.sem():.1f} | changed {(~same).sum()} | "
                f"depth {x.depth.mean():.2f} / {b.depth.mean():.2f} | {'; '.join(bands)}"
            )


def leaves():
    d = pd.read_csv(HERE / "leaves.csv")
    d = d[(d[["one_ply", "two_plies", "score"]].abs() < 5e5).all(axis=1)]
    group = [d.slot, d.own_side]
    print(f"{len(d)} leaves of {d.groupby(['slot', 'ply']).ngroups} searches")
    for name in ("one_ply", "two_plies"):
        error = (d[name] - d.score).clip(-800, 800)
        within = error - error.groupby(group).transform("mean")
        square = d.square_offset - d.square_offset.groupby(group).transform("mean")
        print(
            f"{name}: {100 * (1 - within.var() / error.var()):.0f}% of the error is common to one side's leaves in a search; "
            f"the rest correlates {np.corrcoef(within, square)[0, 1]:.2f} with errors on the same square"
        )


def openings():
    """How often recorded games repeat each other. Reads the kit in policy_four_20261231."""
    sys.path.insert(0, str(HERE.parents[1] / "policy_four_20261231"))
    import kit

    lines = []
    for meta, game in kit.games():
        if meta["start_mode"] == "opening":
            lines.append(
                [
                    (m["from_file"], m["from_rank"], m["to_file"], m["to_rank"], m["promoted"], str(m["data"]))
                    for m in game["moves"][:30]
                ]
            )
    print(f"{len(lines)} games start from the one standard position")
    for plies in (1, 4, 8, 10, 15, 20, 30):
        seen = Counter(tuple(line[:plies]) for line in lines)
        again = sum(n for n in seen.values() if n > 1)
        print(
            f"after {plies} plies: {len(seen)} different lines, {100 * again / len(lines):.0f}% of games share theirs with another game"
        )


if __name__ == "__main__":
    sections = {f.__name__: f for f in (matches, book, choices, leaves, openings)}
    for name in sys.argv[1:] or sections:
        print(f"\n== {name}")
        sections[name]()
