"""Rebuild the agents, games and jobs behind the matches, for a `royal_lab` built with lab.patch."""

import argparse
import json
import lzma
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import kit  # noqa: E402  The path above has to be set first.

AGENTS = {
    "parent": {},
    "price": {"hunter": 600, "sh_spare": -300},
    "flat": {"hunter": 700, "chariot_last": 250},
    "solver": {"tsume": 3, "tsume_plies": 7, "tsume_nodes": 1500, "tsume_share": 10},
}
MATCHES = {
    "price": "+600 / -300",
    "repeat": "+600 / -300, fresh starts",
    "flat": "flat 700 + 250",
    "solver": "mate solver",
}


def rows(path):
    with lzma.open(path, "rt") as source:
        return [json.loads(line) for line in source]


def write(path, items):
    path.write_text("".join(json.dumps(item) + "\n" for item in items))


def games():
    for _, record in kit.games():
        yield record
    blank = {"format_version": 2, "seed": 0, "black": {"name": "ab"}, "white": {"name": "ab"}}
    for start in rows(HERE.parent / "royal_safety_20261231" / "starts.jsonl.xz"):
        board = {"kind": "position", "position": start["position"]}
        yield {**blank, "game_id": f"slot{start['id']}", "start": board, "moves": [], "result": None}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("network", type=Path, help="the public 6Cm.nnue")
    parser.add_argument("out", type=Path, help="a new directory")
    args = parser.parse_args()
    args.out.mkdir(parents=True)
    out = args.out.resolve()
    for name, lab in AGENTS.items():
        checkpoint = kit.model(1, args.network, mates=True)
        checkpoint["name"] = name
        checkpoint["weights"]["lab"] = lab
        (out / f"{name}.json").write_text(json.dumps(checkpoint))
    write(out / "games.jsonl", games())
    parent = str(out / "parent.json")

    def job(row, candidate):
        keep = {key: row[key] for key in ("slot", "turn", "black", "ms")}
        return {**keep, "cap": row["cap"], "candidate": str(out / f"{candidate}.json"), "opponent": parent}

    played = rows(HERE / "matches.jsonl.xz")
    for name, label in MATCHES.items():
        agent = "price" if name == "repeat" else name
        write(out / f"{name}.jobs", [job(r, agent) for r in played if r["match"] == label])
    removal = rows(HERE / "removal.jsonl.xz")
    write(out / "removal.jobs", [{**job(r, "parent"), "drop": r["drop"]} for r in removal])


if __name__ == "__main__":
    main()
