"""Small read-only tools for the December 2026 policy v1 snapshot."""

import argparse
import json
import lzma
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent


def records(name):
    with lzma.open(HERE / name, "rt", encoding="utf-8") as stream:
        for line in stream:
            yield json.loads(line)


def positions():
    return records("positions.jsonl.xz")


def replays():
    for game in records("games.columns.jsonl.xz"):
        for section in (game, game["stats"]["clock"]):
            cols = section["moves"]
            section["moves"] = [
                {k: v for k, v in zip(cols, row, strict=True) if v is not None}
                for row in zip(*cols.values(), strict=True)
            ]
        yield game


def loss(pos, indices):
    values = pos["values"]
    return min(400, max(values) - max(values[i] for i in indices))


def measure():
    totals = defaultdict(list)
    for pos in positions():
        for name, indices in pos["rank"].items():
            totals[name].append([loss(pos, indices[:k]) for k in (1, 10, 20, 30)])
    print("Mean capped loss at 1 / 10 / 20 / 30")
    for name, rows in totals.items():
        print(f"{name:10}", *(f"{statistics.mean(c):6.1f}" for c in zip(*rows, strict=True)))


def score(net, features, *, fast=False):
    """Return one logit per move. Optional NumPy dependency."""
    import numpy as np

    x = np.asarray(features, dtype=np.float32)
    dense = x[:, :49].copy()
    if fast:
        dense[:, [42, 48]] = 0
    ids = x[:, 49:54].astype(np.int32)
    w = {k: np.asarray(v, dtype=np.float32) for k, v in net.items()}
    piece = w["pe"].reshape(2048, 24)[ids[:, :3]]
    square = w["se"].reshape(1296, 12)[ids[:, 3:]]
    h = np.concatenate(((dense - w["mu"]) / w["sd"], piece.reshape(len(x), -1), square.reshape(len(x), -1)), axis=1)
    for i in (1, 2, 3):
        h = h @ w[f"w{i}"].reshape(-1, h.shape[1]).T + w[f"b{i}"]
        if i < 3:
            h = np.maximum(h, 0)
    return h.ravel()


def rescore():
    import numpy as np

    with lzma.open(HERE / "networks.json.xz", "rt") as stream:
        nets = json.load(stream)
    diffs = defaultdict(int)
    n = 0
    for pos in positions():
        n += 1
        scores = {k: score(v, pos["features"], fast=k == "fast") for k, v in nets.items()}
        ranks = {k: np.argsort(-v, kind="stable") for k, v in scores.items()}
        for width in (30, 100):
            pool = ranks["fast"][:width]
            ranks[f"learn{width}"] = pool[np.argsort(-scores["full"][pool], kind="stable")]
        for k, order in ranks.items():
            diffs[k] += int(set(order[:10]) != set(pos["rank"][k][:10]))
    print("Top-ten sets differing from saved ranks across", n, "positions", dict(diffs))


def parents():
    """List direct comparisons with the original evaluator and search."""
    snap = json.loads((HERE / "tournament.json").read_text())
    for g in snap["games"]:
        if g["own_parent"]:
            print(g["slot"], g["black"], g["white"], g["result"], g["plies"])


def matches():
    snap = json.loads((HERE / "matches.json").read_text())
    groups = defaultdict(list)
    depths = []
    for g in snap["games"]:
        a, b = g["black"], g["white"]
        q = {"BlackWins": 1, "WhiteWins": 0, "Draw": 0.5}[g["result"]]
        for x, y, points, side, other in ((a, b, q, "black", "white"), (b, a, 1 - q, "white", "black")):
            if not x.startswith("pol1_"):
                continue
            _, family, recipe = x.split("_")
            if not y.startswith("pol1_"):
                groups["external"].append(points)
                if snap["ratings"][y] >= 2100:
                    groups["external 2100+"].append(points)
                continue
            if family != y.split("_")[1]:
                continue
            groups[recipe].append(points)
            if recipe.startswith("Top10") and not y.split("_")[2].startswith("Top10"):
                groups["Top10 vs rest"].append(points)
                groups["Top10 on " + family].append(points)
                groups["Top10 vs " + y.split("_")[2]].append(points)
                if g[side + "_depth"] is not None and g[other + "_depth"] is not None:
                    depths.append((g[side + "_depth"], g[other + "_depth"]))
    print(len(snap["games"]), "games. Same-parent records unless marked external. W-D-L")
    for name, values in sorted(groups.items()):
        print(f"{name:22}", "-".join(str(values.count(q)) for q in (1, 0.5, 0)))
    print("Top10 / rest mean completed depth", *(round(statistics.mean(v), 3) for v in zip(*depths, strict=True)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["parents", "matches", "measure", "rescore", "replay"])
    parser.add_argument("slot", type=int, nargs="?")
    args = parser.parse_args()
    if args.action == "replay":
        for g in replays():
            if g["slot"] == args.slot:
                print(json.dumps(g))
                return
        parser.error("Select a completed slot from tournament.json.")
    else:
        {"parents": parents, "measure": measure, "matches": matches, "rescore": rescore}[args.action]()


if __name__ == "__main__":
    main()
