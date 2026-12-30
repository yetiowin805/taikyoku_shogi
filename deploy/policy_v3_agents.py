"""Build the policy_v3 search controls or policy_v4 giveaway trials on existing 6CmW10 policies."""

import argparse
import copy
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v3"
PARENTS = {"Top10X": 1, "Top10H": 1, "Reply20H": 2, "Full60H": 2}
CONTROLS = ("NQ", "NN", "RF", "NQF")

GIVEAWAY_GENERATION = "policy_v4"
GIVEAWAY_PARENTS = (("Reply20H", "NQF"), ("Top10X", "NQF"), ("Top10H", "NQ"))


def cohort(run, *, giveaways=False):
    entrants = json.loads((run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]) for entry in entrants}
    if giveaways:
        generation, field, values = GIVEAWAY_GENERATION, "giveaway", ("Root", "Frontier", "Both")
        parents = [(f"pol3_6CmW10_{recipe}_{control}", recipe, control) for recipe, control in GIVEAWAY_PARENTS]
    else:
        generation, field, values = GENERATION, "control", CONTROLS
        parents = [(f"pol{version}_6CmW10_{recipe}", recipe, None) for recipe, version in PARENTS.items()]
    for parent_id, recipe, control in parents:
        path = models[parent_id]
        parent = json.loads(path.read_text())
        policy = parent["weights"]["policy_v1"]
        if (
            parent["name"] != parent_id
            or policy["recipe"] != recipe
            or policy.get("control") != control
            or policy.get("giveaway")
        ):
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        nnue = parent["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        for value in values:
            model = copy.deepcopy(parent)
            prefix = f"pol4_6CmW10_{recipe}_{control}" if giveaways else f"pol3_6CmW10_{recipe}"
            model["name"] = f"{prefix}_{value}"
            model["weights"]["policy_v1"][field] = value
            yield generation, model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--giveaways", action="store_true", help="Build the nine policy_v4 trials on v3 parents")
    args = parser.parse_args()
    generation = GIVEAWAY_GENERATION if args.giveaways else GENERATION
    write_cohort(args.output, cohort(args.run, giveaways=args.giveaways), [generation], indent=None)


if __name__ == "__main__":
    main()
