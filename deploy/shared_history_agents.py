"""Build new agents that score a piece the same however it came about.

A Great General that started the game and one made by promotion move alike, and neither can promote.
The policy_v5.1 tables and the move-choosing networks gave them different values anyway. This swaps in
the versions from benchmarks/piece_context_20270101, where such pairs share their entries. Everything
else stays as in the parent, and the parent itself is not touched.

Each trial comes with pair.json, a tournament manifest of the trial and its parent.
"""

import argparse
import hashlib
import json
import lzma
from pathlib import Path

from v10_agents import write_cohort

GENERATION = "policy_v7"
SHARED = Path(__file__).resolve().parent.parent / "benchmarks" / "piece_context_20270101" / "shared"
# What the shared versions replace. Another table or network would need its own refit.
TABLES = {
    "early": "d8abcb102c2a3e6694301d78bd4caf7e4942c9e44bbe21b8497896560bd23ce9",
    "late": "8f970e82f5a332390326553d4e3ca68caa8b24f59323d2839211705980354980",
}
NETWORKS = {
    "second": "36879fe1e44e7787b3604b8f521e07f6e171b8dcd2da3b36cdac4f21d4785fbd",
    "exact": "8c31b6a4364cfc95b7327add55c467c61c2278a7d0ce4d69fb800fbfc55c3db6",
}


def digest(network):
    return hashlib.sha256(json.dumps(network, sort_keys=True).encode()).hexdigest()


def unpack(name):
    with lzma.open(SHARED / f"{name}.xz") as f:
        return f.read()


def shared_model(path, parent_id, store):
    model = json.loads(path.read_text())
    weights = model["weights"]
    policy = weights.get("policy_v1") or {}
    exact = policy.get("exact") or {}
    if model["name"] != parent_id:
        raise ValueError(f"Unexpected parent: {parent_id}")
    if [digest(policy.get("second")), digest(exact.get("weights"))] != list(NETWORKS.values()):
        raise ValueError(f"{parent_id} uses other move-choosing networks")
    policy["second"] = json.loads(unpack("second.json"))
    exact["weights"] = json.loads(unpack("exact.json"))
    if table := weights.get("phase_table"):
        if table["sha256"] != list(TABLES.values()):
            raise ValueError(f"{parent_id} uses other phase tables")
        store.mkdir(parents=True, exist_ok=True)
        for i, phase in enumerate(TABLES):
            data = unpack(f"{phase}.f32")
            table["sha256"][i] = hashlib.sha256(data).hexdigest()
            target = store / f"{table['sha256'][i]}.f32"
            if not target.exists():
                target.write_bytes(data)
            if target.read_bytes() != data:
                raise ValueError(f"Corrupt phase table {target}")
            table["files"][i] = str(target)
    weights["nnue"]["file"] = str((path.parent / weights["nnue"]["file"]).resolve(strict=True))
    name = model["name"] = f"pol7_{parent_id.split('_', 1)[1]}_Shared"
    # Running sums are kept per seed, so the trial may not share its parent's.
    weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    return model


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("run", type=Path, help="tournament run whose state.json lists the parents")
    parser.add_argument("output", type=Path)
    parser.add_argument("parents", nargs="+", help="entrant IDs")
    args = parser.parse_args()
    entrants = json.loads((args.run / "state.json").read_text())["entrants"]
    paths = {entry["id"]: Path(entry["model"]).resolve() for entry in entrants}
    store = args.run.resolve() / "analysis" / "phase_tables"
    models = [shared_model(paths[parent], parent, store) for parent in args.parents]
    write_cohort(args.output, [(GENERATION, model) for model in models], [GENERATION], indent=None)
    for parent, model in zip(args.parents, models, strict=True):
        folder = (args.output / model["name"]).resolve()
        pair = {model["name"]: folder / "model.json", parent: paths[parent]}
        manifest = {"entrants": [{"id": name, "model": str(path)} for name, path in pair.items()]}
        (folder / "pair.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
