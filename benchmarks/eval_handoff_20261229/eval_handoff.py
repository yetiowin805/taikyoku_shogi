"""Offline inspection helpers. No tournament commands or network access."""

import argparse
import hashlib
import json
import lzma
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "deploy"))


def models():
    import v10_agents

    with tempfile.TemporaryDirectory() as scratch:
        entrants = [
            dict(id=name, model=str(HERE / "parents" / (k + ".json"))) for k, name in v10_agents.PARENTS.items()
        ]
        run = Path(scratch)
        (run / "state.json").write_text(json.dumps(dict(entrants=entrants)))
        for followup in (False, True):
            for generation, model in v10_agents.cohort(run, experiments=followup):
                if generation in ("v10", "v10_experiments"):
                    yield model


def checkpoint(name, network):
    model = next(m for m in models() if m["name"] == name)
    descriptor = model["weights"]["nnue"]
    digest = hashlib.sha256()
    with network.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != descriptor["sha256"]:
        raise ValueError(f"Wrong evaluator for {name}")
    descriptor["file"] = str(network.resolve())
    return model


def replays():
    games = json.loads((HERE / "index.json").read_text())["games"]
    with lzma.open(HERE / "moves.jsonl.xz", "rt") as stream:
        for game, line in zip(games, stream, strict=True):
            row = json.loads(line)
            cols = row["moves"]
            if row["slot"] != game["slot"] or any(len(col) != game["plies"] for col in cols.values()):
                raise ValueError(f"Game mismatch at {game['slot']}")
            moves = []
            number = 1
            for i in range(game["plies"]):
                move = {k: v[i] for k, v in cols.items() if v[i] is not None and k != "elapsed_ms"}
                moves.append(dict(move, move_number=number, color="White" if i % 2 else "Black"))
                # The record counter advances twice for a two-leg turn.
                number += 2 if "TwoStep" in move["data"] else 1
            yield (
                game,
                dict(
                    format_version=2,
                    game_id=f"slot{game['slot']}",
                    seed=game["start_seed"],
                    black=dict(name="ab", model=game["black"]),
                    white=dict(name="ab", model=game["white"]),
                    start=row["start"],
                    moves=moves,
                    result={0: "WhiteWins", 0.5: "Draw", 1: "BlackWins"}[game["score"]],
                    stats=dict(move_count=len(moves)),
                ),
            )


def replay(slot):
    with lzma.open(HERE / "corrected.jsonl.xz", "rt") as stream:
        for line in stream:
            record = json.loads(line)
            if record["game_id"] == f"slot{slot}":
                return record
    return next((r for g, r in replays() if g["slot"] == slot), None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("replay").add_argument("slot", type=int)
    model_parser = actions.add_parser("model")
    model_parser.add_argument("name", choices=sorted(m["name"] for m in models()))
    model_parser.add_argument("network", type=Path)
    args = parser.parse_args()
    if args.action == "model":
        print(json.dumps(checkpoint(args.name, args.network)))
    else:
        record = replay(args.slot)
        if record is None:
            parser.error("Slot absent from this sample")
        print(json.dumps(record))
