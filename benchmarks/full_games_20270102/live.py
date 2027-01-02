"""What the offline cutoff rules would have said about the first 407 tournament games between v6 and v7 agents.

live.py prepare WORK    writes WORK/live.jsonl and WORK/live/, to trace with the full_game program of lab.patch
live.py score WORK      reads WORK/live.csv, that trace, and writes live.csv here
"""

import collections
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "research" / "program"))
sys.path.insert(0, str(HERE.parent / "policy_seven_20270101"))
import feed  # noqa: E402 (found through the path above)

import kit  # noqa: E402
import results  # noqa: E402

LAST_SLOT = 22934
BLACK = {"BlackWins": 1.0, "Draw": 0.5, "WhiteWins": 0.0}


def prepare(work):
    (work / "live").mkdir(parents=True, exist_ok=True)
    seen = set()
    with open(work / "live.jsonl", "w") as out:
        for meta, game in [*kit.games(), *kit.update.games(), *feed.feed(None, whole=True)]:
            slot, sides = meta["slot"], {meta["black"][:5], meta["white"][:5]}
            if slot in seen or slot > LAST_SLOT or not sides <= {"pol6_", "pol7_"}:
                continue
            seen.add(slot)
            (work / f"live/{slot}.json").write_text(json.dumps({"timestamp": 0} | game))
            job = {key: meta[key] for key in ("pair", "black", "white", "result")}
            out.write(json.dumps(job | dict(id=str(slot), source="", ply=0)) + "\n")


def score(work):
    boards = collections.defaultdict(list)
    with open(work / "live.csv") as file:
        for row in csv.DictReader(file):
            boards[row["id"]].append(row)
    with open(HERE / "live.csv", "w", newline="") as file:
        out = csv.writer(file, lineterminator="\n")
        out.writerow("slot pair black white black_score short short_reason long long_reason".split())
        for job in map(json.loads, open(work / "live.jsonl")):
            black = BLACK[job["result"]]
            said = [results.cutoff(boards[job["id"]], black, *rule)[:2] for rule in results.RULES.values()]
            cells = [cell for score, reason in said for cell in (round(score, 3), reason)]
            out.writerow([job["id"], job["pair"], job["black"], job["white"], black, *cells])


if __name__ == "__main__":
    {"prepare": prepare, "score": score}[sys.argv[1]](Path(sys.argv[2]))
