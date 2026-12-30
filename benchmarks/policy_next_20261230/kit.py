"""Read the frozen policy research sample and reconstruct its 6CmW10 controls."""

import argparse
import hashlib
import json
import lzma
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "search_control_20261229"))


def index():
    with lzma.open(HERE / "index.json.xz", "rt") as source:
        return json.load(source)


def games():
    with lzma.open(HERE / "games.jsonl.xz", "rt") as source:
        for line in source:
            yield json.loads(line)


def panel(split):
    """Select without using result, final length as a fraction, or any recorded evaluation."""
    for row in index()["games"]:
        if not row["replay"] or row["split"] != split:
            continue
        for start in (20, 160, 520):
            key = f"{row['slot']}/{start}".encode()
            ply = start + int(hashlib.sha256(key).hexdigest(), 16) % 40
            if ply <= row["plies"]:
                yield {"slot": row["slot"], "ply": ply, "pair": row["pair"], "group": row["group"]}


def model(recipe, network, control=None):
    from lab import model as baseline
    from policy_v3_agents import CONTROLS, PARENTS

    if control and (control not in CONTROLS or recipe not in PARENTS):
        raise ValueError(f"Use {list(PARENTS)} with one of {CONTROLS}")
    checkpoint = baseline("6CmW10", recipe, network)
    if control:
        checkpoint["name"] = f"pol3_6CmW10_{recipe}_{control}"
        checkpoint["weights"]["policy_v1"]["control"] = control
    return checkpoint


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("index")
    commands.add_parser("replay").add_argument("slot", type=int)
    commands.add_parser("panel").add_argument("split", choices=["study", "holdout", "example"])
    m = commands.add_parser("model")
    m.add_argument("recipe")
    m.add_argument("network", type=Path)
    m.add_argument("--control")
    args = parser.parse_args()
    if args.action == "index":
        print(json.dumps(index()))
    elif args.action == "panel":
        for position in panel(args.split):
            print(json.dumps(position))
    elif args.action == "replay":
        for game in games():
            if game["game_id"] == f"slot{args.slot}":
                print(json.dumps(game))
                return
        parser.error("Slot has no replay in this sample. Check the replay flag in the index.")
    else:
        print(json.dumps(model(args.recipe, args.network, args.control)))


if __name__ == "__main__":
    main()
