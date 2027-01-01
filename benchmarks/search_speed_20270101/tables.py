"""Compare the timed builds with main, for each model. Intervals resample whole games."""

import collections
import json
import lzma
import math
import random
from pathlib import Path

RESULTS = Path(__file__).parent / "results/timings.jsonl.xz"


def interval(by_game, draws=2000):
    rng = random.Random(1)
    games = list(by_game.values())
    means = []
    for _ in range(draws):
        values = [v for game in rng.choices(games, k=len(games)) for v in game]
        means.append(math.exp(sum(values) / len(values)))
    means.sort()
    values = [v for game in games for v in game]
    return f"{math.exp(sum(values) / len(values)):.2f} [{means[draws // 40]:.2f}, {means[-draws // 40]:.2f}]"


def main():
    models = collections.defaultdict(lambda: collections.defaultdict(dict))
    with lzma.open(RESULTS, "rt") as lines:
        for row in map(json.loads, lines):
            models[row["model"]][row["slot"], row["ply"]][row["build"]] = row
    for model, positions in models.items():
        print(f"{model}, {len(positions)} positions")
        for build in ("exact", "full"):
            same = {
                key: sum(d[build][key] == d["main"][key] for d in positions.values())
                for key in ("best_move", "score", "nodes")
            }
            # Below 30 ms the clock is too coarse.
            timed = {k: d for k, d in positions.items() if d["main"]["elapsed_ms"] >= 30}
            time, speed = collections.defaultdict(list), collections.defaultdict(list)
            for (slot, _), d in timed.items():
                took = math.log(d[build]["elapsed_ms"] / d["main"]["elapsed_ms"])
                time[slot].append(took)
                speed[slot].append(math.log(d[build]["nodes"] / d["main"]["nodes"]) - took)
            print(
                f"  {build:5s} time x{interval(time)}  positions/s x{interval(speed)}  {len(timed)} timed  same {same}"
            )


if __name__ == "__main__":
    main()
