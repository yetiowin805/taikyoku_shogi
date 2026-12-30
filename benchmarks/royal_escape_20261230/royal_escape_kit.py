"""Read the frozen endings or reproduce the descriptive escape counts."""

import argparse
import csv
import json
import lzma
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent


def endings():
    with lzma.open(HERE / "endings.jsonl.xz", "rt") as f:
        for line in f:
            record = json.loads(line)
            yield record["meta"], record["game"]


def close(game):
    """Winner at most +500 around 25 turns before the final run of mate scores."""
    sign = 1 if game["result"] == "BlackWins" else -1
    values = [sign * (m.get("eval") or 0) for m in game["moves"]]
    end = len(values)
    while end and values[end - 1] >= 500000:
        end -= 1
    if end < 35:
        raise ValueError("Need more pre-mate history")
    return statistics.median(values[end - 35 : end - 15]) <= 500


def perpendicular(mask):
    return (mask & 3) == 3 or (mask & 12) == 12


def summary():
    by_slot = defaultdict(dict)
    with (HERE / "geometry.csv").open() as f:
        for row in csv.DictReader(f):
            if row["royals"] == "1":
                by_slot[int(row["slot"])][int(row["offset"])] = {k: int(v) for k, v in row.items() if k != "kind"}
    counts = defaultdict(int)
    for meta, game in endings():
        slot = meta["slot"]
        if game["result"] == "Draw":
            counts["draws"] += 1
            continue
        rows = by_slot[slot]
        reply = rows[1]
        if not reply["sh_at_source"]:
            counts["other finishes"] += 1
            counts["other opened"] += bool(reply["opened"])
            continue
        counts["Shitennou finishes"] += 1
        before = rows[2]
        if not (before["arrives"] and reply["ray"] and reply["in_check"]):
            continue
        axis = reply["ray"]
        cross = {1: 2, 2: 1, 4: 8, 8: 4}[axis]
        for group in ["all", "competitive"] if close(game) else ["all"]:
            counts[group] += 1
            counts[group + " no safe square"] += not before["safe"]
            counts[group + " one axis"] += before["safe"].bit_count() == 1
            counts[group + " perpendicular"] += perpendicular(before["safe"])
            counts[group + " any opening"] += bool(reply["opened"])
            counts[group + " perpendicular opening"] += bool(reply["opened"] & cross)
        for offset in (20, 10, 6, 2):
            if offset in rows:
                counts[f"{offset} plies eligible"] += 1
                counts[f"{offset} plies perpendicular"] += perpendicular(rows[offset]["safe"])
    print(json.dumps(dict(counts), indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group()
    options.add_argument("--extract", type=Path)
    options.add_argument("--slot", type=int)
    args = parser.parse_args()
    if args.extract:
        args.extract.mkdir(exist_ok=True, parents=True)
        for meta, game in endings():
            slot = meta["slot"]
            path = args.extract / f"{slot}.json"
            path.write_text(json.dumps(game))
            if game["result"] != "Draw":
                print(slot, path)
    elif args.slot is not None:
        for meta, game in endings():
            if meta["slot"] == args.slot:
                print(json.dumps(game))
                return
        parser.error("No such slot in the sample")
    else:
        summary()


if __name__ == "__main__":
    main()
