"""Build the policy_v6 tournament roster or individual policy trials.

Use RUN OUTPUT --roster for the 18 ready-capture entrants. Without --roster,
the default trial adds a Shitennou's quiet mates (#366).

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
--price adds the conditional Shitennou price of #373. Its parent may already have the mates,
and then the pair tests the price alone.
--ready adds only the credit for captures that are ready where the search stops, from
benchmarks/generals_20261231, to any policy agent.
"""

import argparse
import hashlib
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v6"
# The two agents the study tested.
PARENTS = ("pol3_6CmW10_Reply20H_NQF", "pol3_6CmW10_Top10H_NQ")
BASES = {
    "FERTM": "pol5.1_R20_F_ER_TempM",
    "BEDT": "pol5.1_R20_B_ED_Temp",
    "BED": "pol5_6CmW10_Reply20H_NQF_Both_ExactDeep",
    "FERTab": "pol5.1_R20_F_ER_Tab",
}
# Credits for our best sweep, their best sweep (subtracted), and our best other major capture.
READY = {
    "all": ("Ready", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False}),
    "light": ("Light", {"sweep": 0.55, "enemy_sweep": 0.13, "major": 0.5, "generals_only": False}),
    "attack": ("Attack", {"sweep": 0.85, "enemy_sweep": 0.0, "major": 0.75, "generals_only": False}),
    "sweep": ("Sweep", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.0, "generals_only": False}),
    "major": ("Major", {"sweep": 0.0, "enemy_sweep": 0.0, "major": 0.75, "generals_only": False}),
    "generals": ("ReadyGG", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.0, "generals_only": True}),
}


def cohort(models, parents, price=None):
    for parent_id in parents:
        path = models[parent_id]
        model = json.loads(path.read_text())
        policy = model["weights"].get("policy_v1")
        if model["name"] != parent_id or not policy:
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        added = [] if policy.get("shitennou_mates") else ["Mates"]
        if price:
            last, spare, soldier = price
            added.append(f"Price{last}s{spare}c{soldier}".replace("-", "m"))
        if not added or model["weights"].get("shitennou_price"):
            raise ValueError(f"{parent_id} already has these settings")
        nnue = model["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        policy["shitennou_mates"] = True
        name = model["name"] = "_".join(["pol6", parent_id.split("_", 1)[1], *added])
        if price:
            model["weights"]["shitennou_price"] = dict(last=last, spare=spare, soldier=soldier)
            model["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
        yield GENERATION, model


def ready_model(models, parent_id, counted, short=None):
    name, setting = READY[counted]
    path = models[parent_id]
    model = json.loads(path.read_text())
    weights = model["weights"]
    if model["name"] != parent_id or not weights.get("policy_v1") or weights.get("ready_capture"):
        raise ValueError(f"Unexpected policy parent: {parent_id}")
    weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
    weights["ready_capture"] = setting
    model["name"] = f"pol6_{short or parent_id.split('_', 1)[1]}_{name}"
    return model


def tournament_roster(models):
    """Yield each parent ID with its trial so repeated bases keep the right pair manifest."""
    for short, parent in BASES.items():
        variants = ["all"] if short == "FERTab" else ["all", "light", "attack", "sweep", "major"]
        for counted in variants:
            yield parent, (GENERATION, ready_model(models, parent, counted, short))

    # #373 adds a single last-royal bonus and a per-piece adjustment against a spare.
    parent = BASES["FERTM"]
    for suffix, spare in [("S12", 0), ("S12L3", -300)]:
        model = ready_model(models, parent, "all", "FERTM")
        weights = model["weights"]
        if not weights["policy_v1"].get("shitennou_mates") or weights.get("shitennou_price"):
            raise ValueError(f"Expected an unpriced mate-aware parent: {parent}")
        model["name"] += suffix
        weights["shitennou_price"] = {"last": 600, "spare": spare}
        weights["weight_seed"] = int(hashlib.sha256(model["name"].encode()).hexdigest()[:12], 16)
        yield parent, (GENERATION, model)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="*", help="entrant IDs, by default the two tested")
    parser.add_argument(
        "--price",
        type=int,
        nargs=3,
        metavar=("LAST", "SPARE", "SOLDIER"),
        help="points for a Shitennou against a last royal, for each one against a spare, "
        "and for each Chariot Soldier against a last royal; tested at 600 -300 200",
    )
    parser.add_argument("--ready", choices=READY, help="captures to credit; tested on pol5's Both_ExactDeep")
    parser.add_argument("--roster", action="store_true", help="generate the complete policy_v6 tournament cohort")
    args = parser.parse_args()
    if args.roster and (args.parents or args.price or args.ready):
        parser.error("--roster selects its own parents and settings")
    if args.ready and args.price:
        parser.error("--ready and --price are separate trials")
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    parents = args.parents or PARENTS
    if args.roster:
        parents, trials = zip(*tournament_roster(models), strict=True)
    elif args.ready:
        trials = [(GENERATION, ready_model(models, parent, args.ready)) for parent in parents]
    else:
        trials = list(cohort(models, parents, args.price))
    write_cohort(args.output, trials, [GENERATION], indent=None)
    for parent_id, (_, model) in zip(parents, trials, strict=True):
        directory = (args.output / model["name"]).resolve()
        pair = {model["name"]: directory / "model.json", parent_id: models[parent_id]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (directory / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
