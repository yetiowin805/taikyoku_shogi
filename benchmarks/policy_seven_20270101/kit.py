"""Offline policy_v6/v7 records and portable models. Run with --help for commands."""

import argparse
import copy
import hashlib
import importlib.util
import json
import lzma
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "policy_four_20261231"


def _reader(directory=HERE):
    # Use a private module instance so the earlier kit still reads its own games.
    spec = importlib.util.spec_from_file_location("_policy_reader", PREVIOUS / "kit.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.HERE = directory
    return module


_reader7 = _reader()
index = _reader7.index
games = _reader7.games
events = _reader7.events
panel = _reader7.panel
update = _reader(HERE / "update")
LAB_Q = "pol7_BED_Ready_Lab390Q"


def settings(*, include_update=False):
    """Return live configurations stripped of shared weights and host paths."""
    with lzma.open(HERE / "models.json.xz", "rt") as f:
        models = json.load(f)
    if include_update:
        # The live Q variant uses a different name and seed from the earlier --safe control.
        cp = copy.deepcopy(models[LAB_Q.removesuffix("Q")])
        cp["name"] = LAB_Q
        cp["weights"]["policy_v1"]["safe_promotions"] = True
        cp["weights"]["weight_seed"] = int(hashlib.sha256(LAB_Q.encode()).hexdigest()[:12], 16)
        models[LAB_Q] = cp
    return models


def restore_table(digest, directory):
    path = directory / (digest + ".f32")
    if not path.exists():
        with lzma.open(HERE / (path.name + ".xz")) as f:
            data = f.read()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError("Corrupt phase table")
        directory.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError(f"Wrong phase table at {path}")
    return str(path.resolve())


def model(name, network, directory, *, safe=False):
    """Restore one live checkpoint. Optionally create the offline safe-promotions counterpart."""
    cp = settings(include_update=True)[name]
    w = cp["weights"]
    net = w["nnue"]
    h = hashlib.sha256()
    with network.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    if h.hexdigest() != net["sha256"]:
        raise ValueError("Expected the public 6Cm.nnue")
    net["file"] = str(network.resolve())
    if phase := w.get("phase_table"):
        phase["files"] = [restore_table(digest, directory) for digest in phase["sha256"]]
    with lzma.open(PREVIOUS / "controls.json.xz", "rt") as f:
        networks = json.load(f)["networks"]
    policy = w["policy_v1"]
    policy["second"] = networks["Full50-1"]
    policy["exact"]["weights"] = networks["Exact50-0"]
    if safe:
        if policy.get("safe_promotions"):
            raise ValueError(f"{name} already filters promotions")
        policy["safe_promotions"] = True
        cp["name"] = name + "_OfflineSafeP"
        w["weight_seed"] = int(hashlib.sha256(cp["name"].encode()).hexdigest()[:12], 16)
    return cp


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="use the supplementary games and rating snapshot")
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("index")
    commands.add_parser("list")
    commands.add_parser("panel").add_argument("split", choices=_reader7.SPLITS)
    for cmd in ("replay", "events"):
        commands.add_parser(cmd).add_argument("slot", type=int)
    model_cmd = commands.add_parser("model")
    model_cmd.add_argument("name")
    model_cmd.add_argument("network", type=Path)
    model_cmd.add_argument("directory", type=Path, help="cache for the two phase tables")
    model_cmd.add_argument("--safe", action="store_true", help="create an experimental safe-promotions arm")
    args = parser.parse_args()
    reader = update if args.update else _reader7
    if args.action == "index":
        print(json.dumps(reader.index()))
    elif args.action == "list":
        print(*sorted(settings(include_update=args.update)), sep="\n")
    elif args.action == "panel":
        for row in reader.panel(args.split):
            print(json.dumps(row))
    elif args.action == "model":
        if args.name not in settings(include_update=args.update):
            parser.error("Unknown checkpoint. Use list for the exact names.")
        print(json.dumps(model(args.name, args.network, args.directory, safe=args.safe)))
    else:
        stream = reader.games if args.action == "replay" else reader.events
        for _, data in stream(slot=args.slot):
            print(json.dumps(data))
            return
        parser.error("Slot outside the snapshot")


if __name__ == "__main__":
    main()
