"""Write one policy_v1 checkpoint beside the shared 6Cm.nnue evaluator."""

import argparse
import json
import lzma
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARENTS = {"6CmW10": "v10_6CmB_W40_P10", "6CmP03": "v8x5_6CmB_P03"}
RECIPES = {
    "Order": ("fast", "full"),
    "Top10H": ("fast", "full"),
    "Top10R": ("fast", "full"),
    "Top10X": ("fast", "full"),
    "Tiny10H": ("tiny",),
    "Quiet30": ("tiny",),
    "Exchange": (),
    "ThreatLMR": (),
}


def child(family, recipe):
    model = json.loads((HERE / (PARENTS[family] + ".json")).read_text())
    policy = {"recipe": recipe}
    if RECIPES[recipe]:
        with lzma.open(HERE.parent / "networks.json.xz", "rt") as stream:
            nets = json.load(stream)
        for field, name in zip(("first", "second"), RECIPES[recipe], strict=False):
            weights = nets[name]
            if weights.pop("after") is not True or weights.pop("approx") is not True:
                raise ValueError("Expected the v1 feature layout")
            policy[field] = weights
    model["weights"]["policy_v1"] = policy
    model["name"] = f"pol1_{family}_{recipe}"
    return model


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("family", choices=PARENTS)
    parser.add_argument("recipe", choices=RECIPES)
    args = parser.parse_args()
    checkpoint = child(args.family, args.recipe)
    path = HERE / (checkpoint["name"] + ".json")
    with path.open("x") as stream:
        json.dump(checkpoint, stream)
    print(path)
