"""Offline policy game records, per-piece histories and five live-strength controls."""

import argparse
import hashlib
import json
import lzma
from pathlib import Path

HERE = Path(__file__).resolve().parent
SPLITS = ("study", "holdout", "example")


def index():
    with lzma.open(HERE / "index.json.xz", "rt") as f:
        return json.load(f)


def records(name):
    with lzma.open(HERE / f"{name}.jsonl.xz", "rt") as f:
        for line in f:
            yield json.loads(line)


def decode(meta, raw, fields):
    start = {"kind": "opening"}
    if raw["start"]:
        pieces = [
            dict(piece_type=p, color=c, position=dict(file=x, rank=y), is_promoted=False, base_piece_type=None)
            for p, c, x, y in raw["start"]
        ]
        position = dict(pieces=pieces, turn=raw["turn"], draw_counter=raw["draw_counter"])
        start = dict(kind="position", position=position)
    moves = []
    for values, timings in zip(zip(*raw["cols"], strict=True), raw["timings"], strict=True):
        move = {k: v for k, v in zip(fields, values, strict=True) if v is not None}
        move["iteration_timings"] = [dict(depth=d, elapsed_us=t, completed=bool(c)) for d, t, c in timings]
        moves.append(move)
    times = [dict(elapsed_ms=t, remaining_ms=r) for t, r in raw["clock"]]
    if len(moves) != meta["plies"] or len(times) != len(moves):
        raise ValueError(f"Length mismatch at {meta['slot']}")
    return dict(
        format_version=2,
        rules_version="piece_rules351",
        game_id=f"slot{meta['slot']}",
        seed=raw["seed"],
        start=start,
        black=raw["players"][0],
        white=raw["players"][1],
        moves=moves,
        result=meta["result"],
        stats=dict(
            clock=dict(control=meta["time_control"], moves=times),
            elapsed_ms=raw["elapsed_ms"],
            move_count=len(moves),
        ),
    )


def games(split=None, slot=None):
    """Stream (metadata, replayable record), with optional filtering."""
    data = index()
    for meta, raw in zip(data["games"], records("games"), strict=True):
        if meta["slot"] != raw["slot"]:
            raise ValueError("Mismatched game index")
        if (slot is None or slot == meta["slot"]) and (split is None or split == meta["split"]):
            yield meta, decode(meta, raw, data["fields"])
            if slot is not None:
                return


def events(split=None, slot=None):
    """Stream (metadata, list of events). A piece ID is its square at the start of this game."""
    for meta, (number, rows) in zip(index()["games"], records("events"), strict=True):
        if meta["slot"] != number or len(rows) != meta["plies"]:
            raise ValueError(f"Mismatched event stream at {number}")
        if (slot is not None and slot != number) or (split and meta["split"] != split):
            continue
        history = []
        for ply, (piece, route, x, y, survives, removed) in enumerate(rows, 1):
            victims = [dict(piece=p, color=c, square=(a, b), uid=(u, v)) for p, c, a, b, u, v in removed]
            history.append(
                dict(ply=ply, piece=piece, route=route, uid=(x, y), survives=bool(survives), removed=victims)
            )
        yield meta, history
        if slot is not None:
            return


def panel(split):
    """One prespecified probe per window if reached, no filtering on actions or eval."""
    for row in index()["games"]:
        if row["split"] != split:
            continue
        for start in (15, 75, 135, 235, 405, 605):
            digest = hashlib.sha256(f"{row['pair']}/{start}".encode()).digest()
            ply = start + digest[0] % 40
            if ply <= row["plies"]:
                yield dict(slot=row["slot"], ply=ply, pair=row["pair"])


def model(rank, network, mates=False):
    with lzma.open(HERE / "controls.json.xz", "rt") as f:
        controls = json.load(f)
    name = index()["leaders"][rank - 1]
    cp = controls["models"][name]
    nnue = cp["weights"]["nnue"]
    h = hashlib.sha256()
    with network.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    if h.hexdigest() != nnue["sha256"]:
        raise ValueError("Expected the public 6Cm.nnue")
    nnue["file"] = str(network.resolve())
    policy = cp["weights"]["policy_v1"]
    policy["second"] = controls["networks"]["Full50-1"]
    if "exact" in policy:
        policy["exact"]["weights"] = controls["networks"]["Exact50-0"]
    if mates:
        cp["name"] = name + "_Mates"
        policy["shitennou_mates"] = True
    return cp


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("index")
    commands.add_parser("panel").add_argument("split", choices=SPLITS)
    for cmd in ("replay", "events"):
        commands.add_parser(cmd).add_argument("slot", type=int)
    m = commands.add_parser("model")
    m.add_argument("rank", type=int, choices=range(1, 6))
    m.add_argument("network", type=Path)
    m.add_argument("--mates", action="store_true")
    args = parser.parse_args()
    if args.action == "index":
        print(json.dumps(index()))
    elif args.action == "panel":
        for row in panel(args.split):
            print(json.dumps(row))
    elif args.action == "model":
        print(json.dumps(model(args.rank, args.network, args.mates)))
    else:
        stream = games if args.action == "replay" else events
        for _, data in stream(slot=args.slot):
            print(json.dumps(data))
            return
        parser.error("Slot outside the snapshot")


if __name__ == "__main__":
    main()
