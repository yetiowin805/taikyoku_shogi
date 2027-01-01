"""Build three policy_v6 early-stop controls and 22 policy_v7 trials from live parents."""

import argparse
import hashlib
import json
from pathlib import Path

from policy_v6_agents import FORMATION, READY_PROMOTIONS
from v10_agents import write_cohort


def recipes():
    for base in ("FERTM_ReadyS12", "FERTM_Ready", "BEDT_Light"):
        yield base, "Early", {"early": True}
    for base in ("FERTM_Ready", "BEDT_Light"):
        yield base, "Form", {"last": 0}
        yield base, "FormE", {"last": 0, "early": True}
        yield base, "S12", {}
        yield base, "S12E", {"early": True}
        yield base, "S12NoP", {"promo": False}
        yield base, "S12EQ", {"early": True, "safe": True}
    base = "FERTM_Ready"
    yield base, "FormNoP", {"last": 0, "promo": False}
    yield base, "S12L3", {"spare": -300}
    yield base, "S12L15", {"spare": -150}
    yield base, "S12NoCS", {"soldier": 0}
    yield base, "S12CS4", {"soldier": 400}
    yield base, "S12L15EQ", {"spare": -150, "early": True, "safe": True}
    yield base, "S12Q", {"safe": True}
    yield "FERTM_Light", "S12", {}
    yield "BEDT_Ready", "S12", {}
    yield "BED_Ready", "Lab390", {"last": 0, "mates": True}


def trial(path, base, tag, *, early=False, promo=True, last=600, spare=0, soldier=200, safe=False, mates=False):
    model = json.loads(path.read_text())
    w = model["weights"]
    policy = w["policy_v1"]
    capture = w["ready_capture"]
    if model["name"] != f"pol6_{base}" or capture.get("early_stops") or policy.get("safe_promotions"):
        raise ValueError(f"Unexpected parent for {base}")
    w["nnue"]["file"] = str((path.parent / w["nnue"]["file"]).resolve(strict=True))
    generation = 6 if tag == "Early" else 7
    if early:
        capture["early_stops"] = True
    if generation == 7:
        if any(w.get(key) for key in ("formation", "ready_promotion", "shitennou_price")):
            raise ValueError(f"Expected an unadjusted parent for {base}")
        w["formation"] = FORMATION
        w["shitennou_price"] = dict(last=last, spare=spare, soldier=soldier)
        if promo:
            w["ready_promotion"] = READY_PROMOTIONS
        if safe:
            policy["safe_promotions"] = True
        if mates:
            policy["shitennou_mates"] = True
    name = model["name"] = f"pol{generation}_{base}_{tag}"
    w["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    return f"policy_v{generation}", model


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    paths = {e["id"]: Path(e["model"]).resolve() for e in entrants}
    entries = []
    for base, tag, options in recipes():
        parent = paths[f"pol6_{base}"]
        generation, model = trial(parent, base, tag, **options)
        entries.append((generation, model))
    write_cohort(args.output, entries, ["policy_v6", "policy_v7"], indent=None)
    for (base, _, _), (_, model) in zip(recipes(), entries, strict=True):
        name = model["name"]
        folder = (args.output / name).resolve()
        parent = f"pol6_{base}"
        pair = [(name, folder / "model.json"), (parent, paths[parent])]
        manifest = {"entrants": [{"id": agent, "model": str(path)} for agent, path in pair]}
        (folder / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
