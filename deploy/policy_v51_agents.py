"""Build policy_v5.1 from live parents and #368's new/fix early/late f32 files.

Follow benchmarks/eval_direction_20261230 through 'lab.py tables'.
Pass the resulting directory as tables. The checkpoint references persistent,
content-addressed copies under the tournament's analysis directory.
"""

import argparse
import hashlib
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v5.1"
PARENTS = {
    "R20_B_ED": "pol5_6CmW10_Reply20H_NQF_Both_ExactDeep",
    "R20_F_ED": "pol5_6CmW10_Reply20H_NQF_Frontier_ExactDeep",
    "R20_F_ER": "pol5_6CmW10_Reply20H_NQF_Frontier_ExactRoot",
    "R20_F_Full": "pol5_6CmW10_Reply20H_NQF_Frontier_Full50",
    "R20_B_ER": "pol5_6CmW10_Reply20H_NQF_Both_ExactRoot",
    "R20_B": "pol4_6CmW10_Reply20H_NQF_Both",
    "T10": "pol3_6CmW10_Top10H_NQF",
    "R20": "pol3_6CmW10_Reply20H_NQF",
    "T10_NQ": "pol3_6CmW10_Top10H_NQ",
}
EVAL_PARENTS = {"R20_B_ED", "R20_F_ED", "R20_F_ER"}


def tables_for(run, tables, mode):
    import numpy as np

    store = run.resolve() / "analysis" / "phase_tables"
    store.mkdir(exist_ok=True)
    files, hashes = [], []
    for phase in ("early", "late"):
        data = (tables / f"new_{phase}.f32").read_bytes()
        if mode in ("Fix", "Half"):
            fix = (tables / f"fix_{phase}.f32").read_bytes()
            if mode == "Half":
                data = ((np.frombuffer(data, "<f4") + np.frombuffer(fix, "<f4")) * 0.5).astype("<f4").tobytes()
            else:
                data = fix
        digest = hashlib.sha256(data).hexdigest()
        path = store / (digest + ".f32")
        if not path.exists():
            with path.open("xb") as f:
                f.write(data)
        if path.read_bytes() != data:
            raise ValueError(f"Corrupt phase table {path}")
        files.append(str(path))
        hashes.append(digest)
    # Half is the midpoint of Temp and Fix, including the implicit NNUE tempo.
    tempo = {"Temp": [50, 12], "Half": [25, 6]}.get(mode, [0, 0])
    net = {"Fix": 10, "Half": 5}.get(mode, 0)
    return dict(files=files, sha256=hashes, net=net, tempo=tempo)


def cohort(run, tables):
    models = {e["id"]: Path(e["model"]) for e in json.loads((run / "state.json").read_text())["entrants"]}
    configs = {m: tables_for(run, tables, m) for m in ("Tab", "Temp", "Fix", "Half")}
    configs["TempM"] = configs["Temp"]
    for short, parent in PARENTS.items():
        path = models[parent]
        for mode in ["M", *(configs if short in EVAL_PARENTS else [])]:
            model = json.loads(path.read_text())
            weights = model["weights"]
            policy = weights["policy_v1"]
            if model["name"] != parent or policy.get("shitennou_mates") or weights.get("phase_table"):
                raise ValueError(f"Unexpected parent {parent}")
            nnue = weights["nnue"]
            nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
            name = model["name"] = f"pol5.1_{short}_{mode}"
            if mode.endswith("M"):
                policy["shitennou_mates"] = True
            if mode != "M":
                weights["phase_table"] = configs[mode]
                weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
            yield GENERATION, model


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("run", "tables", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    write_cohort(args.output, cohort(args.run, args.tables), [GENERATION], indent=None)
