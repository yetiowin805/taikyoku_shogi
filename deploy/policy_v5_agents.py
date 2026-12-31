"""Build the 50k policy trials from live 6CmW10 parents and exported networks."""

import argparse
import copy
import json
from pathlib import Path

from policy_v1_agents import load_network
from v10_agents import write_cohort

GENERATION = "policy_v5"
PARENTS = (
    ("Reply20H", "NQF", "Both"),
    ("Reply20H", "NQF", "Frontier"),
    ("Top10H", "NQF", None),
    ("Top10H", "NQ", "Root"),
    ("Top10X", "NQF", "Root"),
)
MODES = {"Full50": None, "ExactRoot": "Root", "ExactDeep": "Deep", "TinyExact": "Tiny"}


def exact_weights(directory, name, width):
    weights = load_network(directory / name)
    if weights.pop("exact") is not True or weights.pop("noid") is not False or weights.pop("hidden") != width:
        raise ValueError(f"Unexpected exact policy export {name}")
    return weights


def cohort(run, directory):
    entrants = json.loads((run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]) for entry in entrants}
    full = load_network(directory / "Full50-1.json")
    tiny = load_network(directory / "Tiny50-0.json")
    exact = exact_weights(directory, "Exact50-0.json", 128)
    tiny_exact = exact_weights(directory, "TinyExact50-0.json", 32)
    for recipe, control, giveaway in PARENTS:
        suffix = f"6CmW10_{recipe}_{control}"
        if giveaway:
            suffix += f"_{giveaway}"
        parent_id = ("pol4_" if giveaway else "pol3_") + suffix
        path = models[parent_id]
        parent = json.loads(path.read_text())
        policy = parent["weights"]["policy_v1"]
        if (
            parent["name"] != parent_id
            or policy["recipe"] != recipe
            or policy["control"] != control
            or policy.get("giveaway") != giveaway
            or policy.get("exact")
        ):
            raise ValueError(f"Unexpected policy parent {parent_id}")
        nnue = parent["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        for label, mode in MODES.items():
            model = copy.deepcopy(parent)
            model["name"] = f"pol5_{suffix}_{label}"
            trial = model["weights"]["policy_v1"]
            if mode == "Tiny":
                trial.pop("second")
                trial["first"] = tiny
            else:
                trial["second"] = full
            if mode:
                trial["exact"] = {"mode": mode, "weights": tiny_exact if mode == "Tiny" else exact}
            yield GENERATION, model


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("networks", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    write_cohort(args.output, cohort(args.run, args.networks), [GENERATION], indent=None)
