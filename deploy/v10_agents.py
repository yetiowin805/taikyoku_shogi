"""Build the original v10 waves or the follow-up conventional promotion trials."""

import argparse
import copy
import hashlib
import json
from pathlib import Path

PARENTS = {
    "AoB1": "v8x_wide_balanced_S3Ao_P01_BROAD1",
    "6CmB": "v8x_wide_balanced_Q240_v6Cm_P01_BROAD",
    "AoShiL": "v8x3_BalAoHANG_ShiL",
}
# Extra term and optional material table override. Price edits are intentionally
# visible to tactical search. Promotion/phase credit is evaluation-only.
V10 = {
    "GG1300": (None, {"GreatGeneral": 1300}),
    "GG1700": (None, {"GreatGeneral": 1700}),
    "GG2200": (None, {"GreatGeneral": 2200}),
    "Prince": ("prince", {}),
    "PrincePhase": ("prince_phase", {}),
    "FK950": (None, {"FreeKing": 950}),
    "HookOpen": ("hook_opening", {}),
    "W20": ("walk20", {}),
    "W40": ("walk40", {}),
    "W80": ("walk80", {}),
    "W40Q": ("walk_quadratic", {}),
    "W40M": ("walk_major", {}),
    "W40C": ("walk_chariot", {}),
    "GG1700_W40": ("walk40", {"GreatGeneral": 1700}),
    "GG1700_P10": ("p10", {"GreatGeneral": 1700}),
    "W40_P10": ("walk40_p10", {}),
    "GG1700_W40_P10": ("walk40_p10", {"GreatGeneral": 1700}),
}
V8X5 = {
    "P03": ("p03", {}),
    "P10": ("p10", {}),
    "W40Order": ("order_only", {}),
}
WAVES = {"v10": ("v10", V10), "v8_experiments_5": ("v8x5", V8X5)}


EXPERIMENTS = "v10_experiments"
FOLLOW_UP = {
    "C40_P10": "chariot_p10",
    "Q40_P10": "quadratic_p10",
    "CQ40_P10": "chariot_quadratic_p10",
    "C20_P10": "chariot_half_p10",
    "FG60_P10": "generals_p10",
    "S20_P10": "serpent_p10",
    "W40_P03": "walk40_p03",
}


def follow_up(label):
    terms = FOLLOW_UP.copy()
    if label in {"6CmB", "AoShiL"}:
        terms["BLOCK"] = "block_p10"
    if label == "6CmB":
        terms["DENSE"] = "dense_p10"
    return {EXPERIMENTS: ("v10x", {name: (term, {}) for name, term in terms.items()})}


def cohort(run, *, experiments=False):
    entrants = json.loads((run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]) for entry in entrants}
    for label, parent_id in PARENTS.items():
        path = models[parent_id]
        parent = json.loads(path.read_text())
        w = parent["weights"]
        if (
            parent["name"] != parent_id
            or w.get("v9")
            or w.get("v10")
            or w["nnue"]["output_mode"] != "residual"
            or round(w["piece"]["GreatGeneral"]) != 855
        ):
            raise ValueError(f"Unexpected v10 parent: {parent_id}")
        waves = follow_up(label) if experiments else WAVES
        for generation, (prefix, recipes) in waves.items():
            for suffix, (term, prices) in recipes.items():
                child = copy.deepcopy(parent)
                name = f"{prefix}_{label}_{suffix}"
                child["name"] = name
                weights = child["weights"]
                # EvalInc identifies compatible accumulators by weight_seed.
                weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
                weights["nnue"]["file"] = str((path.parent / w["nnue"]["file"]).resolve())
                weights["piece"].update(prices)
                if term:
                    weights["v10"] = term
                yield generation, child


def write_cohort(output, entries, generations, *, indent=2):
    roster = {generation: [] for generation in generations}
    for generation, model in entries:
        directory = output / model["name"]
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "model.json").write_text(json.dumps(model, indent=indent, allow_nan=False) + "\n")
        roster[generation].append(model["name"])
    (output / "roster.json").write_text(json.dumps(roster, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--experiments", action="store_true", help="Build only the 24 v10_experiments agents")
    args = parser.parse_args()
    write_cohort(
        args.output, cohort(args.run, experiments=args.experiments), [EXPERIMENTS] if args.experiments else WAVES
    )


if __name__ == "__main__":
    main()
