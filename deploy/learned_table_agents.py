"""Build new agents that add the table learned from our own searches to their phase tables.

See benchmarks/neural_evaluator_20270102. The table holds points for each piece, 3x3 region and phase. It was fitted to
pol7_FERTM_Ready_S12Q. Any parent with phase tables and no neural network can take it. Everything else stays as in the
parent, and the parent itself is not touched.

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
LEARNED = Path(__file__).resolve().parent.parent / "benchmarks" / "neural_evaluator_20270102" / "learned.f32.xz"
SQUARES, REGIONS, PHASES = 1296, 144, 2


def learned_points():
    """Points by piece, region and phase, then the points for having the move in each phase."""
    return array("f", lzma.decompress(LEARNED.read_bytes()))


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


def learned_model(path, parent_id, store, *, open_lines=False):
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
    points = learned_points()
    store.mkdir(parents=True, exist_ok=True)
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
    name = model["name"] = f"pol7_{parent_id.split('_', 1)[1]}_{'Lines' if open_lines else ''}Learned"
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
    args = parser.parse_args()
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    paths = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    store = args.run.resolve() / "analysis" / "phase_tables"
    models = [learned_model(paths[parent], parent, store, open_lines=args.open_lines) for parent in args.parents]
    write_cohort(args.output, [(GENERATION, model) for model in models], [GENERATION], indent=None)
    for parent, model in zip(args.parents, models, strict=True):
        folder = (args.output / model["name"]).resolve()
        pair = {model["name"]: folder / "model.json", parent: paths[parent]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (folder / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
