"""Run four search controls on each of four existing 6CmW10 policies."""

import argparse
import copy
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v3"
PARENTS = {"Top10X": 1, "Top10H": 1, "Reply20H": 2, "Full60H": 2}
CONTROLS = ("NQ", "NN", "RF", "NQF")


def cohort(run):
    entrants = json.loads((run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]) for entry in entrants}
    for recipe, version in PARENTS.items():
        parent_id = f"pol{version}_6CmW10_{recipe}"
        path = models[parent_id]
        parent = json.loads(path.read_text())
        policy = parent["weights"]["policy_v1"]
        if parent["name"] != parent_id or policy["recipe"] != recipe or policy.get("control"):
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        nnue = parent["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        for control in CONTROLS:
            model = copy.deepcopy(parent)
            model["name"] = f"pol3_6CmW10_{recipe}_{control}"
            model["weights"]["policy_v1"]["control"] = control
            yield GENERATION, model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    write_cohort(args.output, cohort(args.run), [GENERATION], indent=None)


if __name__ == "__main__":
    main()
