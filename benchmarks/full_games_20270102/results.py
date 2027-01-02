"""Print the numbers of the report from games.csv and live.csv, one row a game.

`results.py build WORKDIR GAMES TRACE` makes games.csv, and live.py makes live.csv.
"""

import collections
import csv
import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
NEW = "pol7_FERTM_Ready_S12"
# The two offline rules: plies played at most, and the lead (z) that ends a game when it lasts eight turns.
RULES = {"short": (500, 2.5), "long": (1000, 4.0)}
CHECKPOINTS = (100, 200, 300, 500, 700, 1000)


def lead(row):
    """Black's lead and its z, as in the match runner of combinations_20270101."""
    points = float(row["black"]) - float(row["white"]) + 500 * (int(row["black_royals"]) - int(row["white_royals"]))
    return points, 0.6714 * points / (int(row["black_pieces"]) + int(row["white_pieces"]) + 288)


def cutoff(trace, score, cap, limit):
    """Black's score and the ply at which the offline rule would have stopped this game."""
    settled = 0
    for ply, row in enumerate(trace):
        z = lead(row)[1]
        settled = settled + 1 if abs(z) > limit else 0
        if ply == len(trace) - 1:
            return score, "finished", ply
        if settled >= 8 or ply >= cap:
            return 1 / (1 + math.exp(-z)), "lead" if settled >= 8 else "cap", ply


def build(work, games, trace):
    boards = collections.defaultdict(list)
    with open(trace) as file:
        for row in csv.DictReader(file):
            boards[row["id"]].append(row)
    with open(HERE / "games.csv", "w", newline="") as file:
        out = None
        for job in map(json.loads, open(work / "jobs.jsonl")):
            path = games / f"{job['id']}.json"
            if not path.exists():
                continue
            game = json.loads(path.read_text())
            black = {"BlackWins": 1.0, "Draw": 0.5, "WhiteWins": 0.0}[game["result"]]
            new_black = job["black"] == NEW
            sign = 1 if new_black else -1
            side = [
                [m for m in game["moves"] if (m["color"] == "Black") == color] for color in (new_black, not new_black)
            ]
            row = dict(
                start=int(job["id"][:2]), kind=job["kind"], slot=job["slot"], ply=job["ply"], new_black=int(new_black)
            )
            row |= dict(
                score=0.5 + sign * (black - 0.5),
                plies=len(game["moves"]),
                flag=game["stats"]["clock"].get("flag_fell") or "",
            )
            for name, rule in RULES.items():
                score, reason, ply = cutoff(boards[job["id"]], black, *rule)
                row |= {name: round(0.5 + sign * (score - 0.5), 3), f"{name}_reason": reason, f"{name}_plies": ply}
            for ply in CHECKPOINTS:
                points = lead(boards[job["id"]][ply])[0] if ply < len(game["moves"]) else None
                row[f"lead_{ply}"] = "" if points is None else round(sign * points)
            for name, moves in zip(("depth", "old_depth"), side, strict=True):
                row[name] = round(sum(m.get("completed_depth") or 0 for m in moves) / len(moves), 2)
            if out is None:
                out = csv.DictWriter(file, row, lineterminator="\n")
                out.writeheader()
            out.writerow(row)


def summary(values):
    mean = sum(values) / len(values)
    error = math.sqrt(sum((v - mean) ** 2 for v in values) / (len(values) - 1) / len(values))
    return f"{100 * mean:5.1f}% ± {100 * error:.1f}"


def pairs(rows, value):
    by_start = collections.defaultdict(list)
    for row in rows:
        by_start[row["start"]].append(value(row))
    return [sum(v) / 2 for v in by_start.values() if len(v) == 2]


def report():
    with open(HERE / "games.csv") as file:
        rows = list(csv.DictReader(file))
    groups = {"all": rows, "openings": [r for r in rows if r["kind"] != "holdout"]}
    groups |= {kind: [r for r in rows if r["kind"] == kind] for kind in ("standard", "light", "holdout")}
    print(
        f"{'':10}{'pairs':>6}{'full game':>15}{'500 plies':>15}{'1,000 plies':>15}{'500 - full':>15}{'1,000 - full':>15}"
    )
    for name, group in groups.items():
        cells = [pairs(group, lambda r, k=k: float(r[k])) for k in ("score", *RULES)]
        cells += [pairs(group, lambda r, k=k: float(r[k]) - float(r["score"])) for k in RULES]
        if len(cells[0]) > 1:
            print(f"{name:10}{len(cells[0]):6}" + "".join(f"{summary(c):>15}" for c in cells))
    print(
        "\nResults for the new agent:",
        collections.Counter(r["score"] for r in rows),
        "flags:",
        [r["flag"] for r in rows if r["flag"]],
    )
    lengths = sorted(int(r["plies"]) for r in rows)
    print("Plies: median", lengths[len(lengths) // 2], "longest", lengths[-1])
    print(
        "Mean depth, new and old:",
        *(round(sum(float(r[k]) for r in rows) / len(rows), 2) for k in ("depth", "old_depth")),
    )
    for name in RULES:
        print(f"\n{name} rule")
        for reason in ("finished", "lead", "cap"):
            part = [r for r in rows if r[f"{name}_reason"] == reason]
            if part:
                said, real = (sum(float(r[k]) for r in part) / len(part) for k in (name, "score"))
                ahead = [float(r["score"]) if float(r[name]) > 0.5 else 1 - float(r["score"]) for r in part]
                sure = [max(float(r[name]), 1 - float(r[name])) for r in part]
                print(
                    f"  {reason:9}{len(part):4} games  new agent: rule {100 * said:.0f}%, real {100 * real:.0f}%"
                    f"   leader: rule {100 * sum(sure) / len(sure):.0f}%, real {100 * sum(ahead) / len(ahead):.0f}%"
                )
    print("\nLead of the new agent, points")
    for ply in CHECKPOINTS:
        live = [(float(r[f"lead_{ply}"]), float(r["score"])) for r in rows if r[f"lead_{ply}"]]
        if live:
            ahead = [s if x > 0 else 1 - s for x, s in live]
            print(
                f"  ply {ply:4}{len(live):4} games  mean {sum(x for x, _ in live) / len(live):+6.0f}"
                f"   new agent ahead in {100 * sum(x > 0 for x, _ in live) / len(live):.0f}%, leader scores {100 * sum(ahead) / len(ahead):.0f}%"
            )


def live():
    """The same two rules on recorded tournament games."""
    with open(HERE / "live.csv") as file:
        rows = list(csv.DictReader(file))
    print(f"\n{len(rows)} tournament games between v6 and v7 agents")
    for rule in RULES:
        for reason in ("finished", "lead", "cap"):
            part = [(float(r[rule]), float(r["black_score"])) for r in rows if r[f"{rule}_reason"] == reason]
            said, real = [max(s, 1 - s) for s, _ in part], [y if s > 0.5 else 1 - y for s, y in part]
            print(f"  {rule:6}{reason:9}{len(part):4} games  leader: rule {summary(said)}, real {summary(real)}")
        for safe in (False, True):
            by_pair = collections.defaultdict(list)
            for r in rows:
                new, old, sign = r["black"], r["white"], 1
                if old.startswith("pol7_"):
                    new, old, sign = old, new, -1
                if new[:5] != old[:5] and new.endswith("Q") == safe:
                    by_pair[r["pair"]].append([0.5 + sign * (float(r[k]) - 0.5) for k in (rule, "black_score")])
            said, real = ([sum(x[i] for x in v) / len(v) for v in by_pair.values()] for i in (0, 1))
            gap = summary([a - b for a, b in zip(said, real, strict=True)])
            print(
                f"  {rule:6}v7 {'with' if safe else 'without'} Q against v6, {len(said)} pairings:"
                f" rule {summary(said)}, real {summary(real)}, rule - real {gap}"
            )


if __name__ == "__main__":
    if sys.argv[1:2] == ["build"]:
        build(*map(Path, sys.argv[2:]))
    report()
    live()
