"""Score of the clock plan as its games go on, from results/matches.jsonl.xz."""

import collections
import json
import lzma
import math
import statistics
from pathlib import Path

MATCHES = Path(__file__).resolve().parent / "results" / "matches.jsonl.xz"


def expected(score):
    return 100 / (1 + math.exp(-max(-20_000, min(20_000, score)) / 1400))


def pair_scores(games, ply=None):
    """Mean over both colors of each start. Without a ply, use the adjudicated end."""
    starts = collections.defaultdict(list)
    for game in games:
        sign = 1 if game["black"] else -1
        # Task ply 10 starts after nine moves, so the first move here is White's.
        black = [score if i % 2 else -score for i, (_, score, _) in enumerate(game["moves"])]
        if ply is None or ply + 6 > len(black):
            score = game["end"]
        else:
            score = sign * statistics.mean(black[ply : ply + 6])
        starts[game["game"]].append(expected(score))
    return [statistics.mean(scores) for scores in starts.values() if len(scores) == 2]


def main():
    with lzma.open(MATCHES, "rt") as lines:
        games = [json.loads(line) for line in lines]
    for name, plies in (("study", (20, 40, 60, 94)), ("holdout", (20, 40, 60, 94, 150, 200, 244))):
        mine = [game for game in games if game["set"] == name]
        for ply in (*plies, None):
            scores = pair_scores(mine, ply)
            error = statistics.stdev(scores) / len(scores) ** 0.5
            print(
                f"{name:8}{'end' if ply is None else ply:>4}  {len(scores)} pairs  {statistics.mean(scores):.1f} ± {error:.1f}"
            )


if __name__ == "__main__":
    main()
