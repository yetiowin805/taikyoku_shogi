"""Rebuild the tables of the report. Needs numpy."""

import json
import lzma
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def rows(name):
    with lzma.open(HERE / name, "rt") as source:
        return [json.loads(line) for line in source]


def score(game, spare=500):
    """Unfinished games go to the side ahead, with SPARE points for a side that still has two royals."""
    if game["reason"] != "cap":
        return game["result"]
    lead = game["lead"] + spare * ((game["own"][0] > 1) - (game["other"][0] > 1))
    return 1 / (1 + np.exp(-lead / 1400))


def line(games, spare=500):
    starts = defaultdict(list)
    for game in games:
        starts[game["slot"], game["turn"]].append(score(game, spare))
    x = np.array([np.mean(v) for v in starts.values() if len(v) == 2])
    return f"{100 * x.mean():.1f} ± {100 * x.std(ddof=1) / len(x) ** 0.5:.1f} over {len(x)} starts"


def main():
    matches = defaultdict(list)
    for game in rows("matches.jsonl.xz"):
        matches[game["match"], game["ms"]].append(game)
    for (name, ms), games in matches.items():
        royal = Counter(g["result"] for g in games if g["reason"] == "royal")
        ends = Counter(g["reason"] for g in games)
        kept = [np.mean([g[side][0] for g in games]) for side in ("own", "other")]
        print(f"{name}, {ms} ms: {line(games)}, {line(games, 0)} without the spare bonus")
        print(f"  last royals taken/lost {royal[1]}/{royal[0]}, {dict(ends)}, royals left {kept[0]:.2f}/{kept[1]:.2f}")
        if "phases" in games[0]:
            share = np.sum([g["phases"] for g in games], axis=0)
            print(f"  plies with two spares, last royal, hunted last royal: {np.round(share / share.sum(), 2)}")

    spares = rows("spares.jsonl.xz")
    close = [r for r in spares if abs(r["static"]) < 1500]
    print(
        f"\n{len(spares)} games where one side lost its spare first, median ply {np.median([r['i'] for r in spares]):.0f}"
    )
    print(f"  the taker was taken back in {sum(r['retaken'] for r in spares)}")
    print(f"  median price of the taker {np.median([r['price'] for r in spares if r['retaken']]):.0f}")
    print(f"  median change in material {np.median([r['net'] for r in spares]):.0f}")
    print(f"  {len(close)} within 1,500 points: loser scored {np.mean([r['win'] for r in close]):.3f}, ", end="")
    print(f"the lead predicts {np.mean([1 / (1 + np.exp(-r['static'] / 1000)) for r in close]):.3f}")


if __name__ == "__main__":
    main()
