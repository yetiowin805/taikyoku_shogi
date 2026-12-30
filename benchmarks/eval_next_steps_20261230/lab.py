#!/usr/bin/env python3
"""Write the inputs of eval_lab: game records, trial models and match jobs.

python3 lab.py games games.jsonl [--corrected]
python3 lab.py models 6Cm.nnue models/
python3 lab.py jobs models/same_horizon.json models/base.json 200 jobs.jsonl
"""

import argparse
import csv
import json
import lzma
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
HANDOFF = HERE.parent / "eval_handoff_20261229"
sys.path.insert(0, str(HANDOFF))

import eval_handoff  # noqa: E402 - found through the path added above

BASE = "v10_6CmB_W40_P10"
DRIFT = dict(GreatGeneral=1150.0, HookMover=1380.0, ChariotSoldier=235.0, BishopGeneral=245.0, ViceGeneral=530.0)
# name -> (weights to set, prices to set)
TRIALS = {
    "base": ({}, {}),
    "network_1": ({"v10": "walk40"}, {}),
    "no_walk": ({"v10": "p10"}, {}),
    "same_horizon": ({"lab_same_horizon": True}, {}),
    "frontier_240": ({"lab_frontier_floor": 240.0}, {}),
    "both_rules": ({"lab_same_horizon": True, "lab_frontier_floor": 240.0}, {}),
    "residual_taper": ({"lab_residual_taper": [640, 440, 0.2]}, {}),
    "chariot_235": ({}, {"ChariotSoldier": 235.0}),
    "drift_prices": ({}, DRIFT),
}


def games(corrected):
    if corrected:
        with lzma.open(HANDOFF / "corrected.jsonl.xz", "rt") as lines:
            yield from map(json.loads, lines)
    else:
        for _, record in eval_handoff.replays():
            yield record


def models(network, out):
    out.mkdir(parents=True, exist_ok=True)
    for number, (name, (weights, prices)) in enumerate(TRIALS.items()):
        model = eval_handoff.checkpoint(BASE, network)
        model["name"] = name
        model["weights"].update(weights, weight_seed=20261230 + number)
        model["weights"]["piece"].update(prices)
        (out / f"{name}.json").write_text(json.dumps(model))


def jobs(candidate, opponent, ms, depth):
    """One colour-swapped pair from every opening position used in matches.csv."""
    with (HERE / "matches.csv").open() as f:
        starts = sorted({row["start"] for row in csv.DictReader(f)})
    records = {r["game_id"].removeprefix("slot"): r for r in games(False)}
    for start in starts:
        slot, plies = start.split("_")
        record = dict(records[slot], game_id=start, moves=records[slot]["moves"][: int(plies)])
        for black in (True, False):
            yield dict(record=record, candidate=candidate, opponent=opponent, candidate_black=black, ms=ms, depth=depth)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest="action", required=True)
    action = actions.add_parser("games")
    action.add_argument("out", type=Path)
    action.add_argument("--corrected", action="store_true")
    action = actions.add_parser("models")
    action.add_argument("network", type=Path)
    action.add_argument("out", type=Path)
    action = actions.add_parser("jobs")
    action.add_argument("candidate")
    action.add_argument("opponent")
    action.add_argument("ms", type=int)
    action.add_argument("--depth", type=int, help="search to this depth and ignore ms")
    action.add_argument("out", type=Path)
    args = parser.parse_args()
    if args.action == "models":
        models(args.network, args.out)
    else:
        if args.action == "games":
            rows = games(args.corrected)
        else:
            rows = jobs(args.candidate, args.opponent, args.ms, args.depth)
        with args.out.open("w") as f:
            for row in rows:
                print(json.dumps(row), file=f)
