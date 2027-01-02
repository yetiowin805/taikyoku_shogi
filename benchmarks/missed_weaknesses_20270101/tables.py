"""Print the tables of this study. Name a section to print only that: drift, screens, matches, thinking or newer."""

import importlib.util
import json
import sys
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
ELO = 400 / np.log(10) * 4  # Elo per unit of score, near 50%
NAMES = {
    "s1": """open lines of light and cheap pieces, 0.5|open lines of medium pieces, 0.5
        open lines of range capturers, 1|open lines of two-movers, 2|open lines of Free Kings, 2
        light pieces on ranks 18-24, 30|medium pieces on ranks 18-24, 40
        light and medium pieces on ranks 14-17, 15|range capturers forward, 3 a rank
        two-movers forward, 4 a rank|light and medium pieces off ranks 0-3, 8
        fewer guards round the royals, 8|front line, 15 more|major pieces off ranks 11-17, 40
        promoted small pieces deeper, 2 a rank|cheap pieces forward, 1 a rank""",
    "s2": """open lines of cheap pieces, 0.5|open lines of light pieces, 0.5
        open lines of medium pieces, 0.25|Great Generals forward, 3 a rank
        other range capturers forward, 3 a rank|range capturers off ranks 0-4, 40
        range capturers forward late and back early, 3|medium pieces on ranks 18-24, 40
        front line, 15 more|fewer guards round the royals, 8|two-movers forward, 4 a rank
        phase tables 25% stronger|open lines of two-movers, 2""",
    "s3": """light pieces, first three squares, 0.5|light pieces, further squares, 0.5
        medium pieces, first three squares, 0.75|medium pieces, further squares, 0.25
        light and medium forward, 0.4|light and medium backward, 0.4
        light and medium once promoted, 0.4|two-movers, 2|Free Kings, first three squares, 5
        Great Generals forward, 3 a rank|other range capturers forward, 1.5 a rank
        light and medium pieces off ranks 4-7, 8|light and medium pieces towards the middle, 1.5 a file
        royals further back, 3 a rank""",
}


def regress(design, target, groups):
    """Least squares with errors clustered by group."""
    inverse = np.linalg.pinv(design.T @ design)
    fit = inverse @ design.T @ target
    sums = np.zeros((groups.max() + 1, design.shape[1]))
    np.add.at(sums, groups, design * (target - design @ fit)[:, None])
    return fit, np.sqrt(np.diag(inverse @ sums.T @ sums @ inverse))


def load_kit():
    spec = importlib.util.spec_from_file_location("kit", HERE.parent / "policy_seven_20270101/kit.py")
    kit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(kit)
    return kit


def drift():
    kit = load_kit()
    index = kit.index()
    games = {g["slot"]: g for g in index["games"]}
    rating = {name: r["r"] for name, r in index["ratings"].items()}
    d = pd.read_csv(HERE / "drift.csv.xz")
    d = d[d.slot.map(lambda s: games[s]["split"] == "study") & (d.search.abs() < 3000)]
    gap = d.slot.map(lambda s: rating.get(games[s]["black"], 0) - rating.get(games[s]["white"], 0))
    late = ((700 - d.pieces) / 500).clip(0, 1)
    turn = np.where(d.ply % 2, 1, -1)
    counts = ["light", "medium", "major", "capturers", "two_movers", "royals"]
    known = [d.search, d.search * late, d.now - d.search, d.static - d.search, gap, gap * late, turn, turn * late]
    known = np.column_stack([*known, d[counts]])
    groups = pd.factorize(d.slot)[0]
    first = d.columns.get_loc("light_mobility")
    facts = d.columns[first : d.columns.get_loc("search")]
    print(f"{len(d)} positions, {d.slot.nunique()} study games. Points per unit (t)")
    print(f"{'':28s}" + "".join(f"{h:>18s}" for h in ("in 20 plies", "in 60", "in 150")))
    for fact in facts:
        cells = []
        for later in ("in20", "in60", "in150"):
            change = (d[later] - d.search).clip(-1500, 1500).to_numpy(float)
            fit, error = regress(np.column_stack([d[fact], known]), change, groups)
            cells.append(f"{fit[0]:+.2f} ({fit[0] / error[0]:+.1f})")
        print(f"{fact:28s}" + "".join(f"{c:>18s}" for c in cells))


def screens():
    games = pd.read_csv(HERE / "games.csv")
    for tag, names in NAMES.items():
        g = games[games.tag == tag]
        names = [x.strip() for x in names.replace("\n", "|").split("|")]
        doses = np.array([np.array(json.loads(a)) - json.loads(b) for a, b in zip(g.a, g.b, strict=True)])
        start = np.array([float(x.split()[0]) for x in g.leads_by_50]) / 1000
        groups = pd.factorize(g.slot.astype(str) + " " + g.ply.astype(str) + g.a)[0]
        fit, error = regress(np.column_stack([doses, start, np.ones(len(g))]), g.score.to_numpy() - 0.5, groups)
        depth = (g.depth_a.mean() + g.depth_b.mean()) / 2
        print(f"\n{tag}: {len(g)} games, {g.ms.iloc[0]} ms a move, mean depth {depth:.1f}. Elo per dose")
        for i in np.argsort(-fit[: len(names)]):
            print(f"  {names[i]:52s}{fit[i] * ELO:+6.0f} ± {error[i] * ELO:.0f}")


def matches():
    games = pd.read_csv(HERE / "games.csv")
    for tag in ("m1", "h1", "b1", "j1", "j2", "i1", "i2"):
        g = games[games.tag == tag]
        pairs = g.groupby(["slot", "ply"]).score.agg(["size", "mean"])
        pairs = pairs[pairs["size"] == 2]["mean"]
        g = g[pd.MultiIndex.from_frame(g[["slot", "ply"]]).isin(pairs.index)]
        mean, error = pairs.mean(), pairs.sem()
        low, mid, high = (-400 * np.log10(1 / p - 1) for p in (mean - 1.96 * error, mean, mean + 1.96 * error))
        print(f"\n{tag}: {len(pairs)} pairs at {g.ms.iloc[0]} ms, {mean:.1%} ± {error:.1%}", end="")
        print(f", Elo {mid:+.0f} ({low:+.0f} to {high:+.0f}), plies {g.plies.mean():.0f}")
        print(f"  depth {g.depth_a.mean():.2f} against {g.depth_b.mean():.2f}")
        royals = g[g.ending == "royal"]
        print(f"  last royals taken {(royals.score > 0.5).sum()}, lost {(royals.score < 0.5).sum()}")
        ends = g.groupby("ending").score.agg(["size", "mean"])
        print("  " + ", ".join(f"{k} {int(r['size'])} games {r['mean']:.1%}" for k, r in ends.iterrows()))


def thinking():
    t = pd.read_csv(HERE / "thinking.csv")
    t = t[(t[["score", "long_score", "judged", "long_judged"]].abs() < 50000).all(axis=1)]
    for drop, g in t.groupby("before_drop"):
        gain, over = g.long_judged - g.judged, g.score - g.judged
        print(f"{'before a large drop' if drop else 'ordinary turns':20s} {len(g)} turns,", end=" ")
        print(
            f"move changed {(g.move != g.long_move).mean():.0%}, gained {gain.mean():.0f} ± {gain.sem():.0f},", end=" "
        )
        print(
            f"overrated {over.mean():.0f} ± {over.sem():.0f}, depth {g.depth.mean():.1f} and {g.long_depth.mean():.1f}"
        )


def newer():
    """How often an agent's score falls by 400 before its next turn, in the 131 games added later."""
    kit = load_kit()
    settings = kit.settings(include_update=True)
    changes = {}
    for meta, game in kit.update.games():
        score = np.array([m["eval"] for m in game["moves"]], float)
        for t in range(len(score) - 2):
            if max(abs(score[t]), abs(score[t + 2])) > 5000:
                continue
            name, sign = (meta["white"], -1) if t % 2 else (meta["black"], 1)
            group = "others"
            if name.startswith("pol7"):
                safe = settings[name]["weights"]["policy_v1"].get("safe_promotions")
                group = "v7 with safe promotions" if safe else "v7 without"
            later = score[t + 10 : t + 14]
            lasting = len(later) > 0 and sign * (later.mean() - score[t]) <= -300
            changes.setdefault(group, []).append((sign * (score[t + 2] - score[t]), lasting))
    for group, rows in changes.items():
        change, lasting = np.array(rows).T
        drop = change <= -400
        print(f"{group:24s} {len(drop)} turns, drop {drop.mean():.2%}, lasting {(drop & (lasting > 0)).mean():.2%}")


if __name__ == "__main__":
    for name in sys.argv[1:] or ("drift", "screens", "matches", "thinking", "newer"):
        globals()[name]()
