"""Build new agents that add the table learned from our own searches to their phase tables.

See benchmarks/neural_evaluator_20270102. The table holds points for each piece, 3x3 region and phase. It was fitted to
pol7_FERTM_Ready_S12Q. Any parent with phase tables and no neural network can take it. Everything else stays as in the
parent, and the parent itself is not touched.

--facts also gives every piece points for being able to move and for being attacked, with the table that was fitted
together with them. It needs an engine with #417. An older one ignores the setting and plays without those points.
--facts 3 takes both from the third round of learning, which was fitted on top of open lines. Use it with --open-lines.

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
"""

import argparse
import hashlib
import json
import lzma
from array import array
from pathlib import Path

from policy_v6_agents import OPEN_LINES
from v10_agents import write_cohort

GENERATION = "policy_v7"
STUDY = Path(__file__).resolve().parent.parent / "benchmarks" / "neural_evaluator_20270102"
LEARNED = STUDY / "learned.f32.xz"
# The table and the facts fitted together, by learning round.
WITH_FACTS = {
    2: (STUDY / "learned_with_facts.f32.xz", STUDY / "facts.i16"),
    3: (STUDY / "learned_with_facts_3.f32.xz", STUDY / "facts_3.i16"),
}
SQUARES, REGIONS, PHASES = 1296, 144, 2


def learned_points(path=None):
    """Points by piece, region and phase, then the points for having the move in each phase."""
    return array("f", lzma.decompress((path or LEARNED).read_bytes()))


def add_points(table, points, phase):
    """A phase table with the learned points on top. Both number squares from the owner's side."""
    if len(table) % SQUARES or len(table) // SQUARES * REGIONS * PHASES + PHASES != len(points):
        raise ValueError("The learned table does not match this phase table")
    return array(
        "f",
        (
            value + points[(i // SQUARES * REGIONS + i % SQUARES // 36 // 3 * 12 + i % 36 // 3) * PHASES + phase]
            for i, value in enumerate(table)
        ),
    )


def learned_model(path, parent_id, store, *, open_lines=False, facts=None):
    model = json.loads(path.read_text())
    weights = model["weights"]
    if model["name"] != parent_id:
        raise ValueError(f"Unexpected parent: {parent_id}")
    phases = weights.get("phase_table")
    if not phases or phases["net"]:
        raise ValueError(f"{parent_id} does not score with phase tables alone")
    if open_lines:
        if weights.get("open_lines"):
            raise ValueError(f"{parent_id} already has open lines")
        weights["open_lines"] = OPEN_LINES
    table, facts_file = WITH_FACTS[facts] if facts else (LEARNED, None)
    points = learned_points(table)
    store.mkdir(parents=True, exist_ok=True)
    if facts:
        if weights.get("piece_facts"):
            raise ValueError(f"{parent_id} already has piece facts")
        data = facts_file.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        target = store / f"{digest}.i16"
        target.write_bytes(data)
        weights["piece_facts"] = {"file": str(target), "sha256": digest}
    for phase in range(PHASES):
        data = (path.parent / phases["files"][phase]).read_bytes()
        if hashlib.sha256(data).hexdigest() != phases["sha256"][phase]:
            raise ValueError(f"Corrupt phase table of {parent_id}")
        data = add_points(array("f", data), points, phase).tobytes()
        digest = hashlib.sha256(data).hexdigest()
        target = store / f"{digest}.f32"
        target.write_bytes(data)
        phases["files"][phase], phases["sha256"][phase] = str(target), digest
        phases["tempo"][phase] = round(phases["tempo"][phase] + points[phase - PHASES], 1)
    weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
    suffix = ("Lines" if open_lines else "") + "Learned" + {None: "", 2: "Facts", 3: "Facts3"}[facts]
    name = model["name"] = f"pol7_{parent_id.split('_', 1)[1]}_{suffix}"
    # Running sums are kept per seed, so the trial may not share its parent's.
    weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    return model


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="+", help="entrant IDs")
    parser.add_argument(
        "--open-lines", action="store_true", help="credit open lines too, which needs an engine with #402"
    )
    parser.add_argument(
        "--facts",
        type=int,
        nargs="?",
        const=2,
        choices=WITH_FACTS,
        help="score mobility and attacks too, from this learning round (default 2). Needs an engine with #417",
    )
    args = parser.parse_args()
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    paths = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    store = args.run.resolve() / "analysis" / "phase_tables"
    options = {"open_lines": args.open_lines, "facts": args.facts}
    models = [learned_model(paths[parent], parent, store, **options) for parent in args.parents]
    write_cohort(args.output, [(GENERATION, model) for model in models], [GENERATION], indent=None)
    for parent, model in zip(args.parents, models, strict=True):
        folder = (args.output / model["name"]).resolve()
        pair = {model["name"]: folder / "model.json", parent: paths[parent]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (folder / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
