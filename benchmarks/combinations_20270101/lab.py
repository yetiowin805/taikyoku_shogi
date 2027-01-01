"""Rebuild the agents, games and jobs of the combination study, for the `combo` binary of lab.patch.

Writes models/, games.tsv and round{1,2,3,4}.jobs to the current directory. The network is the public
6Cm.nnue. Then `combo match round1.jobs games.tsv 4`.
"""

import argparse
import copy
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


def promotions(**switch):
    return {"ready_promotion": PROMOTIONS["ready_promotion"] | switch}


AGENTS = {
    "parent": {},
    "captures": CAPTURES,
    "price": PRICE,
    "captures+promotions": CAPTURES | PROMOTIONS,
    "captures+price": CAPTURES | PRICE,
    "captures+promotions+price": CAPTURES | PROMOTIONS | PRICE,
    "captures+promotions+soldier": CAPTURES | PROMOTIONS | SOLDIER,
    "captures+promotions+soldier+safe": CAPTURES | PROMOTIONS | SOLDIER,
    "captures+promotions+soldier+formation": CAPTURES | PROMOTIONS | SOLDIER | FORMATION,
    "captures+promotions, better of the two": CAPTURES | promotions(either=True),
    "captures+promotions+price, promotions priced": CAPTURES | PRICE | promotions(priced=True),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("network", type=Path)
    args = parser.parse_args()
    base = kit.model(1, args.network, mates=True)
    Path("models").mkdir(exist_ok=True)
    for name, settings in AGENTS.items():
        model = copy.deepcopy(base)
        model["name"] = name
        model["weights"] |= settings
        model["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
        if name.endswith("+safe"):
            model["weights"]["policy_v1"]["safe_promotions"] = True
        Path(f"models/{name}.json").write_text(json.dumps(model))
    with open("games.tsv", "w") as out:
        for meta, game in kit.games():
            game.pop("stats")
            out.write(f"{meta['slot']}\t{json.dumps(game)}\n")
    for number, games in pd.read_csv(HERE / "matches.csv").groupby("round"):
        with open(f"round{number}.jobs", "w") as out:
            for g in games.itertuples():
                job = dict(slot=g.slot, ply=g.ply, a=g.candidate, b=g.opponent, a_black=bool(g.candidate_black))
                out.write(json.dumps(job | dict(ms=g.ms_per_move, cap=500)) + "\n")


if __name__ == "__main__":
    main()
