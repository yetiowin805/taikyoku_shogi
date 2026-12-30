"""Build the two batches from frozen v8 parents and v9 finalists. No tournament writes."""

import copy
import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "deploy"))
from v8_experiments import variants

search_parents = {
    "BalAo": "v8_wide_balanced_S3Ao_P01",
    "Bal240": "v8_wide_balanced_Q240_v6Cm_P01",
    "Sett235": "v8_wide_settled_Q235_v6Cm_P01",
    "LateMat": "v8_ids_late_Q170",
}
tactical_parents = {
    "IDs200": "v8_ids_Q200_S3E_P01",
    "Sett235": "v8_wide_settled_Q235_v6Cm_P01",
    "Late170": "v8_ids_late_Q170_v6Cm_P01",
}


def load(name):
    return json.loads(Path(name + ".json").read_text())


def prices(tactical, partial):
    # Fill identities never seen in training from the parent. Promoted FK stays 80 in the engine.
    values = tactical.copy()
    values.update({k: v for k, v in partial.items() if k != "FreeKingPromoted"})
    assert values.keys() == tactical.keys()
    return values


def model(parent, spec):
    child = copy.deepcopy(parent)
    w = child["weights"]
    w["v9"] = dict(spec, piece=prices(w["piece"], spec["piece"]))
    # EvalInc is reused on seed equality. Distinct strategic evaluators must never share a seed.
    w["weight_seed"] = int(hashlib.sha256(json.dumps(w["v9"], sort_keys=True).encode()).hexdigest()[:15], 16)
    return child


def entrants():
    chosen = json.loads(Path(__file__).with_name("selection.json").read_text())
    bal = load("v8_wide_balanced")
    ao = load("v8_wide_balanced_S3Ao_P01")
    broad = dict(variants(ao))["v8x_wide_balanced_S3Ao_P01_BROAD1"]
    assert bal["weights"]["piece"] == ao["weights"]["piece"]
    for name, label in chosen.items():
        spec = load("fits/" + label)
        for kind, baseline in [("Mat", bal), ("P01", ao), ("B1", broad)]:
            yield "v9", f"v9_{name}_{kind}", model(baseline, spec)
    for tag, key in search_parents.items():
        parent = load(key)
        recipes = {k.rsplit("_", 1)[1]: v for k, v in variants(parent)}
        for mode in ["HANG", "CF", "NOHR"]:
            c = copy.deepcopy(recipes[mode])
            c["search_defaults"].update(q_own_large_only=False, quiescence_depth=1)
            yield "v8_experiments_2", f"v8x2_{tag}_B1{mode}", c
    tactical = load("fits/tactical")
    for tag, key in tactical_parents.items():
        parent = load(key)
        for name, table in [
            ("Bal", bal["weights"]["piece"]),
            ("Tac", prices(bal["weights"]["piece"], tactical["piece"])),
        ]:
            c = model(parent, dict(piece=parent["weights"]["piece"], identities=tactical["identities"], terms=[]))
            c["weights"]["piece"] = table
            yield "v8_experiments_2", f"v8x2_{tag}_{name}", c


def signature(cp):
    w = cp["weights"].copy()
    w.pop("weight_seed", None)
    return json.dumps([w, cp["search_defaults"]], sort_keys=True)


def prepare(output):
    seen = set()
    for f in Path(".").glob("v8_*.json"):
        p = json.loads(f.read_text())
        seen.add(signature(p))
        if p["name"] in set(search_parents.values()) | set(tactical_parents.values()):
            seen.update(signature(x) for _, x in variants(p))
    roster = {"v9": [], "v8_experiments_2": []}
    for gen, name, cp in entrants():
        cp["name"] = name
        sig = signature(cp)
        if sig in seen:
            raise ValueError("duplicate " + name)
        seen.add(sig)
        roster[gen].append(name)
        dest = output / name
        dest.mkdir(parents=True, exist_ok=True)
        (dest / "model.json").write_text(json.dumps(cp, sort_keys=True, allow_nan=False, indent=2) + "\n")
    assert [len(v) for v in roster.values()] == [54, 18]
    (output / "roster.json").write_text(json.dumps(roster, indent=2) + "\n")
    return roster


if __name__ == "__main__":
    print({k: len(v) for k, v in prepare(Path("agents")).items()})
