"""Offline research helpers. All outputs go to stdout."""

import argparse
import csv
import hashlib
import json
import lzma
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
V1 = HERE.parent / "policy_v2_20261228"
sys.path.insert(0, str(HERE.parents[1] / "deploy"))
sys.path.insert(0, str(HERE.parent / "eval_handoff_20261229"))


def games():
    with lzma.open(HERE / "games.jsonl.xz", "rt") as source:
        for line in source:
            yield json.loads(line)


def model(family, recipe, network):
    from eval_handoff import checkpoint
    from policy_v1_agents import NETWORKS, PARENTS
    from policy_v2_agents import RECIPES

    name = PARENTS[family]
    if family == "AoW10":
        parent = checkpoint(name, network)
    else:
        parent = json.loads((V1 / "parents" / (name + ".json")).read_text())
        nn = parent["weights"]["nnue"]
        digest = hashlib.sha256()
        with network.open("rb") as f:
            for block in iter(lambda: f.read(1024 * 1024), b""):
                digest.update(block)
        if digest.hexdigest() != nn["sha256"]:
            raise ValueError(f"Wrong evaluator for {family}")
        nn["file"] = str(network.resolve())

    if recipe == "parent":
        return parent
    if recipe in NETWORKS:
        fields = dict(zip(("first", "second"), NETWORKS[recipe], strict=False))
        generation = "pol1"
    elif recipe in RECIPES[family]:
        fields = {"second": "full"}
        generation = "pol2"
    else:
        raise ValueError(f"Unknown recipe for {family}. Choose parent or one of {[*NETWORKS, *RECIPES[family]]}")
    policy = {"recipe": recipe}
    with lzma.open(V1 / "networks.json.xz", "rt") as f:
        nets = json.load(f)
    for field, key in fields.items():
        weights = nets[key]
        if weights.pop("approx") is not True or weights.pop("after") is not True:
            raise ValueError("Unexpected policy inputs")
        policy[field] = weights
    parent["name"] = f"{generation}_{family}_{recipe}"
    parent["weights"]["policy_v1"] = policy
    return parent


def summarize(lines):
    """Keep one row per completed root attempt, including aspiration retries."""
    writer = csv.writer(sys.stdout)
    writer.writerow(
        [
            "depth",
            "move",
            "index",
            "nodes",
            "qnodes",
            "reduction",
            "verified",
            "score",
            "alpha",
            "beta",
            "reply_lists",
            "replies",
            "cuts",
            "first_cut_move",
            "first_cut_index",
        ]
    )
    root = None
    for line in lines:
        if not line.startswith("SC "):
            continue
        row = json.loads(line[3:])
        if row["event"] == "root":
            root = row
            lists = replies = cuts = 0
            first = {}
        elif root is not None:
            if row["event"] == "list":
                lists += 1
            elif row["event"] == "reply":
                replies += 1
                if row["cut"]:
                    cuts += 1
                    first = first or row
            elif row["event"] == "end":
                if not row["aborted"]:
                    writer.writerow(
                        [
                            root["depth"],
                            root["move"],
                            root["index"],
                            row["nodes"],
                            row["qnodes"],
                            row["reduction"],
                            row["verified"],
                            row["score"],
                            root["alpha"],
                            root["beta"],
                            lists,
                            replies,
                            cuts,
                            first.get("move"),
                            first.get("index"),
                        ]
                    )
                root = None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("games")
    actions.add_parser("replay").add_argument("slot", type=int)
    build = actions.add_parser("model")
    build.add_argument("family", choices=["6CmW10", "6CmP03", "AoW10"])
    build.add_argument("recipe")
    build.add_argument("network", type=Path)
    probe = actions.add_parser("probe")
    probe.add_argument("ply", type=int, choices=[40, 240, 501])
    probe.add_argument("recipe", choices=["Top10H", "Reply20H"])
    actions.add_parser("summarize")
    args = parser.parse_args()
    if args.action == "model":
        print(json.dumps(model(args.family, args.recipe, args.network)))
    elif args.action == "probe":
        with lzma.open(HERE / "probes.jsonl.xz", "rt") as stream:
            for line in stream:
                sample = json.loads(line)
                if sample["ply"] == args.ply and sample["model"].endswith("_" + args.recipe):
                    print(json.dumps(sample["iterations"]), file=sys.stderr)
                    for event in sample["events"]:
                        print("SC", json.dumps(event))
                    return
        parser.error("Probe absent")
    elif args.action == "summarize":
        summarize(sys.stdin)
    elif args.action == "replay":
        game = next((g for g in games() if g["game_id"] == f"slot{args.slot}"), None)
        if game is None:
            parser.error("Slot absent from this sample")
        print(json.dumps(game))
    else:
        for g in games():
            print(g["game_id"], g["black"]["model"], g["white"]["model"], g["result"], len(g["moves"]))


if __name__ == "__main__":
    main()
