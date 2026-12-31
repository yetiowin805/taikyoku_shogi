"""Build the policy_v6 trials: existing policy agents that also see a Shitennou's quiet mates (#366).

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
"""

import argparse
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v6"
# The two agents the study tested.
PARENTS = ("pol3_6CmW10_Reply20H_NQF", "pol3_6CmW10_Top10H_NQ")


def cohort(models, parents):
    for parent_id in parents:
        path = models[parent_id]
        model = json.loads(path.read_text())
        policy = model["weights"].get("policy_v1")
        if model["name"] != parent_id or not policy or policy.get("shitennou_mates"):
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        nnue = model["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        policy["shitennou_mates"] = True
        model["name"] = f"pol6_{parent_id.split('_', 1)[1]}_Mates"
        yield GENERATION, model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="*", default=PARENTS, help="entrant IDs, by default the two tested")
    args = parser.parse_args()
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    trials = list(cohort(models, args.parents))
    write_cohort(args.output, trials, [GENERATION], indent=None)
    for parent_id, (_, model) in zip(args.parents, trials, strict=True):
        directory = (args.output / model["name"]).resolve()
        pair = {model["name"]: directory / "model.json", parent_id: models[parent_id]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (directory / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
