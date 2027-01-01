"""Build the policy_v6 trials: existing policy agents that also see a Shitennou's quiet mates (#366).

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
--price adds the conditional Shitennou price of #373. Its parent may already have the mates,
and then the pair tests the price alone.
--ready adds only the credit for captures that are ready where the search stops, from
benchmarks/generals_20261231, to any policy agent. --ready promotions adds the credit for
promotions that are ready, from benchmarks/development_denial_20261231, to an agent that
already has the one for captures.
"""

import argparse
import hashlib
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v6"
# The two agents the study tested.
PARENTS = ("pol3_6CmW10_Reply20H_NQF", "pol3_6CmW10_Top10H_NQ")
# Counted: every ready capture, or Great Generals' sweeps alone.
READY = {
    "all": ("Ready", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False}),
    "generals": ("ReadyGG", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.0, "generals_only": True}),
}

READY_PROMOTIONS = {"mine": 0.5, "his": 0.3}


def cohort(models, parents, price=None):
    for parent_id in parents:
        path = models[parent_id]
        model = json.loads(path.read_text())
        policy = model["weights"].get("policy_v1")
        if model["name"] != parent_id or not policy:
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        added = [] if policy.get("shitennou_mates") else ["Mates"]
        if price:
            added.append("Price{}s{}".format(*price).replace("-", "m"))
        if not added or model["weights"].get("shitennou_price"):
            raise ValueError(f"{parent_id} already has these settings")
        nnue = model["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        policy["shitennou_mates"] = True
        name = model["name"] = "_".join(["pol6", parent_id.split("_", 1)[1], *added])
        if price:
            model["weights"]["shitennou_price"] = dict(zip(("last", "spare"), price, strict=True))
            model["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
        yield GENERATION, model


def ready_cohort(models, parents, counted):
    promotions = counted == "promotions"
    name, setting = ("Promo", READY_PROMOTIONS) if promotions else READY[counted]
    for parent_id in parents:
        path = models[parent_id]
        model = json.loads(path.read_text())
        weights = model["weights"]
        if model["name"] != parent_id or not weights.get("policy_v1"):
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        # Ready promotions were tested on top of ready captures.
        if bool(weights.get("ready_capture")) != promotions or weights.get("ready_promotion"):
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
        weights["ready_promotion" if promotions else "ready_capture"] = setting
        model["name"] = f"pol6_{parent_id.split('_', 1)[1]}_{name}"
        yield GENERATION, model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="*", default=PARENTS, help="entrant IDs, by default the two tested")
    parser.add_argument(
        "--price",
        type=int,
        nargs=2,
        metavar=("LAST", "SPARE"),
        help="points for a Shitennou against a last royal, and for each one against a spare; tested at 600 -300",
    )
    parser.add_argument(
        "--ready", choices=(*READY, "promotions"), help="what to credit; tested on pol5's Both_ExactDeep"
    )
    args = parser.parse_args()
    if args.ready and args.price:
        parser.error("--ready and --price are separate trials")
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    if args.ready:
        trials = list(ready_cohort(models, args.parents, args.ready))
    else:
        trials = list(cohort(models, args.parents, args.price))
    write_cohort(args.output, trials, [GENERATION], indent=None)
    for parent_id, (_, model) in zip(args.parents, trials, strict=True):
        directory = (args.output / model["name"]).resolve()
        pair = {model["name"]: directory / "model.json", parent_id: models[parent_id]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (directory / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
