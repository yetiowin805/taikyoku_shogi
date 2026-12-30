"""Reproduce the first v8_experiments batch from the six admitted parent checkpoints."""

import copy
import json

GENERATION = "v8_experiments"
HLF = "history_tactical_lmr_q_fix"
HR = HLF + "_history_reduction"

# Parent -> hanging mover minimum, broad ATKHI minimum, narrow ATKHI minimum.
# The first restores eligibility for the cheap range capturers. The other two
# approximate the old high-value set and its top four respectively.
PARENTS = {
    "v8_wide_balanced_Q240_v6Cm_P01": (240, 430, 650),
    "v8_ids_Q200_S3E_P01": (200, 390, 630),
    "v8_wide_settled_Q235_v6Cm_P01": (175, 335, 560),
    "v8_ids_late_Q170_v6Cm_P01": (170, 395, 620),
    "v8_wide_balanced_S3Ao_P01": (240, 430, 650),
    "v8_ids_late_Q170": (170, 395, 620),
}


def variants(parent):
    """Yield name, checkpoint. The material prices and NNUE descriptor stay identical."""
    name = parent["name"]
    hang, high, narrow = PARENTS[name]
    defaults = parent["search_defaults"]
    weights = parent["weights"]
    if not (
        defaults["experiment"] == HR
        and defaults.get("trial", "none") == "none"
        and defaults["quiescence_depth"] == 2
        and defaults["q_own_large_only"]
        and not defaults["q_recapture_only"]
        and "v8_hang" not in weights
        and "v8_threat_floor" not in weights
    ):
        raise ValueError(f"Unexpected search defaults for {name}")

    attack = {"trial": "major_threat_lmr"}
    broad = {"q_own_large_only": False}
    recipes = {
        "HANG": ({}, {"v8_hang": {"floor": hang}}),
        "CAT": ({}, {"v8_hang": "range_majors"}),
        "CF": ({"trial": "context_retry"}, {}),
        "QH": ({"trial": "q_history"}, {}),
        "RFQH": ({"trial": "q_refill_history"}, {}),
        "ATK": (attack, {}),
        "ATKHI": (attack, {"v8_threat_floor": high}),
        "ATKN": (attack, {"v8_threat_floor": narrow}),
        "ATKHIPR": ({"trial": "partial_root"}, {"v8_threat_floor": high}),
        "S": ({"experiment": HLF + "_sacrifice"}, {}),
        "NOHR": ({"experiment": HLF}, {}),
        "QD1": ({"quiescence_depth": 1}, {}),
        "QD3": ({"quiescence_depth": 3}, {}),
        "BROAD": (broad, {}),
        "RECAP": ({"q_recapture_only": True}, {}),
        "BROAD1": ({**broad, "quiescence_depth": 1}, {}),
    }
    for label, (search, gates) in recipes.items():
        child = copy.deepcopy(parent)
        child["name"] = f"v8x_{name.removeprefix('v8_')}_{label}"
        child["search_defaults"].update(search)
        child["weights"].update(gates)
        yield child["name"], child


def batch(parents):
    """Reject missing parents, aliases and accidental duplicates before admission."""
    candidates = {}
    seen = set()
    for key in PARENTS:
        parent = parents[key]
        if parent["name"] != key:
            raise ValueError(f"Wrong parent for {key}")
        for name, child in variants(parent):
            signature = json.dumps([child["weights"], child["search_defaults"]], sort_keys=True)
            if signature in seen or name in candidates:
                raise ValueError(f"Duplicate candidate {name}")
            seen.add(signature)
            candidates[name] = child
    return candidates
