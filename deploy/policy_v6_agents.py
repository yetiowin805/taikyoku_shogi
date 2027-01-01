"""Build the policy_v6 tournament roster or individual policy trials.

Use RUN OUTPUT --roster for the 18 ready-capture entrants. Without --roster,
the default trial adds a Shitennou's quiet mates (#366).

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
--price adds the conditional Shitennou price of #373. Its parent may already have the mates,
and then the pair tests the price alone.
--ready adds only the credit for captures that are ready where the search stops, from
benchmarks/generals_20261231, to any policy agent. --ready promotions adds the credit for
promotions that are ready, from benchmarks/development_denial_20261231, to an agent that
already has the one for captures.
--recheck adds only the second look at forced losses, from benchmarks/quiet_search_20261231, to
any policy agent, including one of this roster.
--safe-promotions makes the capture search skip promotions that are simply taken back, from
benchmarks/tree_blowups_20270101. It applies to any policy agent, including one of this roster.
--combine adds one tested setting and can be repeated. It skips those the parent already has.
soldier is the Chariot Soldier part of --price, which combines better without the Shitennou part,
see benchmarks/combinations_20270101. open-lines credits open lines and Great Generals further forward,
from benchmarks/missed_weaknesses_20270101. Its parent is a walk40_p10 agent, such as any policy_v7 one.
--formation credits an intact front line and halves the walking credit, from
benchmarks/development_denial_20261231. Its parent already has both ready credits.
"""

import argparse
import hashlib
import json
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v6"
# The two agents the study tested.
PARENTS = ("pol3_6CmW10_Reply20H_NQF", "pol3_6CmW10_Top10H_NQ")
BASES = {
    "FERTM": "pol5.1_R20_F_ER_TempM",
    "BEDT": "pol5.1_R20_B_ED_Temp",
    "BED": "pol5_6CmW10_Reply20H_NQF_Both_ExactDeep",
    "FERTab": "pol5.1_R20_F_ER_Tab",
}
# Credits for our best sweep, their best sweep (subtracted), and our best other major capture.
READY = {
    "all": ("Ready", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False}),
    "light": ("Light", {"sweep": 0.55, "enemy_sweep": 0.13, "major": 0.5, "generals_only": False}),
    "attack": ("Attack", {"sweep": 0.85, "enemy_sweep": 0.0, "major": 0.75, "generals_only": False}),
    "sweep": ("Sweep", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.0, "generals_only": False}),
    "major": ("Major", {"sweep": 0.0, "enemy_sweep": 0.0, "major": 0.75, "generals_only": False}),
    "generals": ("ReadyGG", {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.0, "generals_only": True}),
}

READY_PROMOTIONS = {"mine": 0.5, "his": 0.3}
COMBINABLE = ("captures", "promotions", "soldier", "formation", "recheck", "safe-promotions", "open-lines")
# Points for each open square forward, sideways and backward, and for a Great General by rank.
OPEN_LINES = {"light": [1.2, 0.5, 0], "medium": [0.8, 0.3, 0], "general_rank": 4}
FORMATION = {"light_front": 30, "medium_front": 15, "medium_next": 12, "walk_cut": 0.5}


def cohort(models, parents, price=None):
    for parent_id in parents:
        path = models[parent_id]
        model = json.loads(path.read_text())
        policy = model["weights"].get("policy_v1")
        if model["name"] != parent_id or not policy:
            raise ValueError(f"Unexpected policy parent: {parent_id}")
        added = [] if policy.get("shitennou_mates") else ["Mates"]
        if price:
            last, spare, soldier = price
            added.append(f"Price{last}s{spare}c{soldier}".replace("-", "m"))
        if not added or model["weights"].get("shitennou_price"):
            raise ValueError(f"{parent_id} already has these settings")
        nnue = model["weights"]["nnue"]
        nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
        policy["shitennou_mates"] = True
        name = model["name"] = "_".join(["pol6", parent_id.split("_", 1)[1], *added])
        if price:
            model["weights"]["shitennou_price"] = dict(last=last, spare=spare, soldier=soldier)
            model["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
        yield GENERATION, model


def ready_model(models, parent_id, counted, short=None):
    promotions = counted == "promotions"
    name, setting = ("Promo", READY_PROMOTIONS) if promotions else READY[counted]
    path = models[parent_id]
    model = json.loads(path.read_text())
    weights = model["weights"]
    if model["name"] != parent_id or not weights.get("policy_v1"):
        raise ValueError(f"Unexpected policy parent: {parent_id}")
    # Ready promotions were tested on top of ready captures.
    if bool(weights.get("ready_capture")) != promotions or weights.get("ready_promotion"):
        raise ValueError(f"Unexpected policy parent: {parent_id}")
    weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
    weights["ready_promotion" if promotions else "ready_capture"] = setting
    model["name"] = f"pol6_{short or parent_id.split('_', 1)[1]}_{name}"
    return model


def formation_model(models, parent_id):
    """Tested on a parent that already has ready captures and ready promotions."""
    path = models[parent_id]
    model = json.loads(path.read_text())
    weights = model["weights"]
    if model["name"] != parent_id or not weights.get("ready_promotion") or weights.get("formation"):
        raise ValueError(f"Unexpected policy parent: {parent_id}")
    weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
    weights["formation"] = FORMATION
    model["name"] = f"pol6_{parent_id.split('_', 1)[1]}_Form"
    # Running sums are kept per seed, so the trial may not share its parent's.
    weights["weight_seed"] = int(hashlib.sha256(model["name"].encode()).hexdigest()[:12], 16)
    return model


def switched_model(models, parent_id, setting, suffix):
    """The parent with one of its policy's on-off settings turned on."""
    path = models[parent_id]
    model = json.loads(path.read_text())
    policy = model["weights"].get("policy_v1")
    if model["name"] != parent_id or not policy or policy.get(setting):
        raise ValueError(f"Unexpected policy parent: {parent_id}")
    nnue = model["weights"]["nnue"]
    nnue["file"] = str((path.parent / nnue["file"]).resolve(strict=True))
    policy[setting] = True
    model["name"] = f"pol6_{parent_id.split('_', 1)[1]}_{suffix}"
    return model


def combined_model(models, parent_id, settings):
    path = models[parent_id]
    model = json.loads(path.read_text())
    weights = model["weights"]
    policy = weights.get("policy_v1")
    if model["name"] != parent_id or not policy:
        raise ValueError(f"Unexpected policy parent: {parent_id}")
    places = {
        "captures": ("Ready", weights, "ready_capture", READY["all"][1]),
        "promotions": ("Promo", weights, "ready_promotion", READY_PROMOTIONS),
        "soldier": ("Soldier", weights, "shitennou_price", dict(last=0, spare=0, soldier=200)),
        "formation": ("Form", weights, "formation", FORMATION),
        "recheck": ("Recheck", policy, "recheck_losses", True),
        "safe-promotions": ("SafeP", policy, "safe_promotions", True),
        "open-lines": ("Lines", weights, "open_lines", OPEN_LINES),
    }
    added = []
    for setting, (name, block, key, value) in places.items():
        if setting in settings and block.get(key) != value:
            if block.get(key):
                raise ValueError(f"{parent_id} has another {key}")
            block[key] = value
            added.append(name)
    if not added:
        raise ValueError(f"{parent_id} already has these settings")
    weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
    name = model["name"] = "_".join(["pol6", parent_id.split("_", 1)[1], *added])
    weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    return model


def tournament_roster(models):
    """Yield each parent ID with its trial so repeated bases keep the right pair manifest."""
    for short, parent in BASES.items():
        variants = ["all"] if short == "FERTab" else ["all", "light", "attack", "sweep", "major"]
        for counted in variants:
            yield parent, (GENERATION, ready_model(models, parent, counted, short))

    # #373 adds a single last-royal bonus and a per-piece adjustment against a spare.
    parent = BASES["FERTM"]
    for suffix, spare in [("S12", 0), ("S12L3", -300)]:
        model = ready_model(models, parent, "all", "FERTM")
        weights = model["weights"]
        if not weights["policy_v1"].get("shitennou_mates") or weights.get("shitennou_price"):
            raise ValueError(f"Expected an unpriced mate-aware parent: {parent}")
        model["name"] += suffix
        weights["shitennou_price"] = {"last": 600, "spare": spare}
        weights["weight_seed"] = int(hashlib.sha256(model["name"].encode()).hexdigest()[:12], 16)
        yield parent, (GENERATION, model)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="*", help="entrant IDs, by default the two tested")
    parser.add_argument(
        "--price",
        type=int,
        nargs=3,
        metavar=("LAST", "SPARE", "SOLDIER"),
        help="points for a Shitennou against a last royal, for each one against a spare, "
        "and for each Chariot Soldier against a last royal; tested at 600 -300 200",
    )
    parser.add_argument(
        "--ready", choices=(*READY, "promotions"), help="what to credit; tested on pol5's Both_ExactDeep"
    )
    parser.add_argument("--recheck", action="store_true", help="check a forced loss against every root move")
    parser.add_argument("--safe-promotions", action="store_true", help="skip promotions that are taken back")
    parser.add_argument(
        "--combine", choices=COMBINABLE, action="append", help="add one tested setting; repeat for several"
    )
    parser.add_argument("--formation", action="store_true", help="credit the front line and halve the walking credit")
    parser.add_argument("--roster", action="store_true", help="generate the complete policy_v6 tournament cohort")
    args = parser.parse_args()
    single = (args.ready, args.price, args.recheck, args.safe_promotions, args.formation, args.combine)
    if args.roster and (args.parents or any(single)):
        parser.error("--roster selects its own parents and settings")
    if sum(map(bool, single)) > 1:
        parser.error("each of these options is a separate trial; use --combine for several settings")
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    models = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    parents = args.parents or PARENTS
    if args.roster:
        parents, trials = zip(*tournament_roster(models), strict=True)
    elif args.ready:
        trials = [(GENERATION, ready_model(models, parent, args.ready)) for parent in parents]
    elif args.combine:
        trials = [(GENERATION, combined_model(models, parent, args.combine)) for parent in parents]
    elif args.recheck:
        trials = [(GENERATION, switched_model(models, parent, "recheck_losses", "Recheck")) for parent in parents]
    elif args.formation:
        trials = [(GENERATION, formation_model(models, parent)) for parent in parents]
    elif args.safe_promotions:
        trials = [(GENERATION, switched_model(models, parent, "safe_promotions", "SafeP")) for parent in parents]
    else:
        trials = list(cohort(models, parents, args.price))
    write_cohort(args.output, trials, [GENERATION], indent=None)
    for parent_id, (_, model) in zip(parents, trials, strict=True):
        directory = (args.output / model["name"]).resolve()
        pair = {model["name"]: directory / "model.json", parent_id: models[parent_id]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (directory / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
