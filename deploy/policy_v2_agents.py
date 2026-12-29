"""Build the first policy_v2 wave using the released full policy_v1 network."""

import argparse
import copy
from pathlib import Path

from policy_v1_agents import load_network, parents
from v10_agents import write_cohort

GENERATION = "policy_v2"
COMMON = ("Full10H", "Full60H")
TRANSFER = ("Full10X", "Full60X", "FullOrder")
RECIPES = {
    "6CmW10": COMMON + TRANSFER + ("Full30H", "Full100H", "Root60H", "ReplyOrder60H", "Reply20H", "Phase60H"),
    "AoW10": COMMON + TRANSFER,
    "6CmP03": COMMON,
}


def cohort(run, network_dir):
    full = load_network(network_dir / "full.json")
    for label, parent in parents(run):
        for recipe in RECIPES[label]:
            model = copy.deepcopy(parent)
            model["name"] = f"pol2_{label}_{recipe}"
            model["weights"]["policy_v1"] = {"recipe": recipe, "second": full}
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
