"""Rebuild the agents, games and jobs of the combination study, for the `combo` binary of lab.patch.

Writes models/, games.tsv and round1.jobs to round9.jobs to the current directory. The network is the public
6Cm.nnue. The phase tables come from eval_direction_20261230, through its `lab.py tables`. Then `combo match round1.jobs games.tsv 4`.
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path

import pandas as pd

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import kit  # noqa: E402  The path above has to be set first.

CAPTURES = {"ready_capture": {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False}}
PROMOTIONS = {"ready_promotion": {"mine": 0.5, "his": 0.3}}
PRICE = {"shitennou_price": {"last": 600, "spare": -300, "soldier": 200}}
FORMATION = {"formation": {"light_front": 30, "medium_front": 15, "medium_next": 12, "walk_cut": 0.5}}
SOLDIER = {"shitennou_price": {"last": 0, "spare": 0, "soldier": 200}}


# Plies, and the lead at which a game counts as settled. The one-second rounds were played further.
SHORT = dict(cap=500, z=2.5)
LENGTH = {6: dict(cap=1000, z=4.0), 8: dict(cap=1000, z=4.0)}


def promotions(**switch):
    return {"ready_promotion": PROMOTIONS["ready_promotion"] | switch}


PARTS = {"captures": CAPTURES, "promotions": PROMOTIONS, "price": PRICE, "soldier": SOLDIER, "formation": FORMATION}
REPAIRS = {
    "captures+promotions, better of the two": CAPTURES | promotions(either=True),
    "captures+promotions+price, promotions priced": CAPTURES | PRICE | promotions(priced=True),
}


def agent(name, network, tables):
    """NAME is parts joined with +, or parent. "tables: " puts them on the phase-table parent."""
    on_tables = name.startswith("tables: ")
    parts = name.removeprefix("tables: ").split("+")
    model = kit.model(3 if on_tables else 1, network, mates=True)
    weights = model["weights"]
    if on_tables:
        files = [tables.resolve() / f"new_{phase}.f32" for phase in ("early", "late")]
        digests = [hashlib.sha256(f.read_bytes()).hexdigest() for f in files]
        weights["phase_table"] = dict(files=list(map(str, files)), sha256=digests, net=0, tempo=[50, 12])
    if name in REPAIRS:
        weights |= REPAIRS[name]
    else:
        for part in parts:
            weights |= PARTS.get(part, {})
        if "safe" in parts:
            weights["policy_v1"]["safe_promotions"] = True
        if "early stops" in parts:
            weights["ready_capture"] = CAPTURES["ready_capture"] | {"early_stops": True}
    model["name"] = name
    weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    return model


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("network", type=Path)
    parser.add_argument("tables", type=Path, help="directory with new_early.f32 and new_late.f32")
    args = parser.parse_args()
    matches = pd.read_csv(HERE / "matches.csv")
    Path("models").mkdir(exist_ok=True)
    for name in sorted({*matches.candidate, *matches.opponent}):
        Path(f"models/{name}.json").write_text(json.dumps(agent(name, args.network, args.tables)))
    with open("games.tsv", "w") as out:
        for meta, game in kit.games():
            game.pop("stats")
            out.write(f"{meta['slot']}\t{json.dumps(game)}\n")
    for number, games in matches.groupby("round"):
        with open(f"round{number}.jobs", "w") as out:
            for g in games.itertuples():
                job = dict(slot=g.slot, ply=g.ply, a=g.candidate, b=g.opponent, a_black=bool(g.candidate_black))
                out.write(json.dumps(job | LENGTH.get(number, SHORT) | dict(ms=g.ms_per_move)) + "\n")


if __name__ == "__main__":
    main()
