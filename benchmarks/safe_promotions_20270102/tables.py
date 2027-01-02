"""Tournament record of safe promotions and the scores of results/matches.jsonl.xz."""

import collections
import json
import lzma
import math
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "policy_seven_20270101"))
import kit

HERE = Path(__file__).resolve().parent
POINTS = {"BlackWins": 1, "Draw": 0.5, "WhiteWins": 0}
# The last batch read for this report.
FEED = HERE.parent / "rolling_research" / "1798848202.jsonl.xz"


def summary(groups):
    means = [statistics.mean(group) for group in groups]
    return 100 * statistics.mean(means), 100 * statistics.stdev(means) / len(means) ** 0.5, len(means)


def tournament():
    settings = {n: m for n, m in kit.settings(include_update=True).items() if n.startswith("pol7_")}
    safe = {n for n, m in settings.items() if m["weights"]["policy_v1"].get("safe_promotions")}
    with lzma.open(FEED, "rt") as lines:
        later = [json.loads(line)["meta"] for line in lines]
    seen = set()
    everything = collections.defaultdict(list)
    for name, metas in (("To #401", kit.index()["games"] + kit.update.index()["games"]), ("Next batch", later)):
        record = collections.Counter()
        for meta in metas:
            black, white = meta["black"], meta["white"]
            if meta["slot"] in seen or not {black, white} <= set(settings) or (black in safe) == (white in safe):
                continue
            seen.add(meta["slot"])
            points = POINTS[meta["result"]]
            points = points if black in safe else 1 - points
            record[points] += 1
            everything[meta["pair"]].append(points)
        print(f"{name}: {record[1]}-{record[0.5]}-{record[0]}")
    score, error, pairs = summary(everything.values())
    print(f"Mean of {pairs} pairings: {score:.1f} ± {error:.1f}")


def matches():
    sets = collections.defaultdict(lambda: collections.defaultdict(list))
    with lzma.open(HERE / "results" / "matches.jsonl.xz", "rt") as lines:
        for line in lines:
            game = json.loads(line)
            end = max(-20_000, min(20_000, game["end"]))
            sets[game["set"]][game["game"], game["ply"]].append(1 / (1 + math.exp(-end / 1400)))
    for name, starts in sets.items():
        score, error, pairs = summary(games for games in starts.values() if len(games) == 2)
        print(f"{name:36}{pairs:4} pairs  {score:.1f} ± {error:.1f}")


if __name__ == "__main__":
    tournament()
    matches()
