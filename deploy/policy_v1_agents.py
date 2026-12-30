"""Build the policy_v1 cohort. Each checkpoint embeds only the networks it needs."""

import argparse
import copy
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v1"
PARENTS = {
    "6CmW10": "v10_6CmB_W40_P10",
    "AoW10": "v10_AoShiL_W40_P10",
    "6CmP03": "v8x5_6CmB_P03",
}
NETWORKS = {
    "Order": ("fast", "full"),
    "Top10H": ("fast", "full"),
    "Tiny10H": ("tiny",),
    "Quiet30": ("tiny",),
    "Exchange": (),
    "ThreatLMR": (),
    "Top10X": ("fast", "full"),
    "Top10R": ("fast", "full"),
}


def load_network(path):
    data = json.loads(path.read_text())
    if data.pop("approx") is not True or data.pop("after") is not True:
        raise ValueError(f"Expected approximate reply features in {path}")
    return data


def parents(run):
    entrants = json.loads((run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]) for entry in entrants}
    for label, parent_id in PARENTS.items():
        path = models[parent_id]
        parent = json.loads(path.read_text())
        weights = parent["weights"]
        if parent["name"] != parent_id or weights.get("policy_v1") or not weights.get("v10"):
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        nnue = weights["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        yield label, parent


def cohort(run, network_dir):
    networks = {n: load_network(network_dir / f"{n}.json") for n in ("fast", "full", "tiny")}
    for label, parent in parents(run):
        for recipe, names in NETWORKS.items():
            model = copy.deepcopy(parent)
            model["name"] = f"pol1_{label}_{recipe}"
            policy = {"recipe": recipe}
            for key, name in zip(("first", "second"), names, strict=False):
                policy[key] = networks[name]
            model["weights"]["policy_v1"] = policy
            yield GENERATION, model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("network_dir", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    write_cohort(args.output, cohort(args.run, args.network_dir), [GENERATION], indent=None)


if __name__ == "__main__":
    main()
