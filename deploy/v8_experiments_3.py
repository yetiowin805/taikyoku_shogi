"""Build the v8x3 search cohort from the live tournament's frozen v8x parents.

Run with RUN_DIR OUTPUT_DIR, then use training_admission.admit_checkpoints
with generation=GENERATION on the checkpoint directories in roster.json.
"""

import argparse
import copy
import json
from pathlib import Path

GENERATION = "v8_experiments_3"
PARENTS = {
    "Sett235B1": "v8x_wide_settled_Q235_v6Cm_P01_BROAD1",
    "BalAoB1": "v8x_wide_balanced_S3Ao_P01_BROAD1",
    "BalAoHANG": "v8x_wide_balanced_S3Ao_P01_HANG",
}
TRIALS = {
    "ShiL": "shi_l",
    "ShiQ": "shi_q",
    "Shi": "shi",
    "RetD": "ret_d",
    "RetX": "ret_x",
    "Retry2": "retry2",
    "Sweep": "sweep",
    "ShiRetX": "shi_ret_x",
}


def cohort(run):
    entrants = json.loads((run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]) for entry in entrants}
    for label, parent in PARENTS.items():
        path = run / models[parent]
        model = json.loads(path.read_text())
        search = model["search_defaults"]
        if model["name"] != parent or search.get("trial", "none") != "none":
            raise ValueError(f"Expected an unmodified search parent for {parent}")
        nnue = model["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        for suffix, trial in TRIALS.items():
            child = copy.deepcopy(model)
            child["name"] = f"v8x3_{label}_{suffix}"
            child["search_defaults"]["trial"] = trial
            yield child


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    roster = []
    for model in cohort(args.run):
        name = model["name"]
        dest = args.output / name / "model.json"
        dest.parent.mkdir(parents=True, exist_ok=True)
        if dest.exists() and json.loads(dest.read_text()) != model:
            raise ValueError(f"Refusing to replace a different checkpoint at {dest}")
        dest.write_text(json.dumps(model, indent=2) + "\n")
        roster.append(name)
    (args.output / "roster.json").write_text(json.dumps({GENERATION: roster}, indent=2) + "\n")


if __name__ == "__main__":
    main()
