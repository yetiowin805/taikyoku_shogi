"""Build the policy_v6 trials: existing policy agents that also see a Shitennou's quiet mates (#366),
or with --ready, captures that are ready where the search stops (benchmarks/generals_20261231).

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
"""

import argparse
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v6"
# The two agents the study tested.
PARENTS = ("pol3_6CmW10_Reply20H_NQF", "pol3_6CmW10_Top10H_NQ")
READY = {
    "Ready": {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False},
    "ReadyGG": {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.0, "generals_only": True},
}
READY_PARENTS = ("pol5_6CmW10_Reply20H_NQF_Both_ExactDeep",)


def cohort(models, parents, trials=("Mates",)):
    for parent_id in parents:
        path = models[parent_id]
        for trial in trials:
            model = json.loads(path.read_text())
            weights = model["weights"]
            policy = weights.get("policy_v1")
            if model["name"] != parent_id or not policy:
                raise ValueError(f"Unexpected policy parent: {parent_id}")
            if policy.get("shitennou_mates") if trial == "Mates" else weights.get("ready_capture"):
                raise ValueError(f"{parent_id} already has the {trial} change")
            nnue = weights["nnue"]
            nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
            if trial == "Mates":
                policy["shitennou_mates"] = True
            else:
                weights["ready_capture"] = READY[trial]
            model["name"] = f"pol6_{parent_id.split('_', 1)[1]}_{trial}"
            yield parent_id, model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="*", help="entrant IDs, by default the tested parents")
    parser.add_argument("--ready", action="store_true", help="build the ready capture trials")
    args = parser.parse_args()
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    parents = args.parents or (READY_PARENTS if args.ready else PARENTS)
    trials = list(cohort(models, parents, tuple(READY) if args.ready else ("Mates",)))
    write_cohort(args.output, [(GENERATION, model) for _, model in trials], [GENERATION], indent=None)
    for parent_id, model in trials:
        directory = (args.output / model["name"]).resolve()
        pair = {model["name"]: directory / "model.json", parent_id: models[parent_id]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (directory / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
