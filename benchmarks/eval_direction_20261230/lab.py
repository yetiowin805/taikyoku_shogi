#!/usr/bin/env python3
"""Inputs and fits for `value_lab`. Run from a work directory holding 6Cm.nnue; see README.md.

lab.py games                          games.jsonl, old/games.jsonl, panel_*.txt, swap.txt
lab.py readout                        sums and deltas output -> u_early.f32, u_late.f32
lab.py evidence                       track, dump, squares and net_*.f32 -> positions.csv.xz, placements.npz, states.csv
lab.py losses                         track output -> losses.csv.xz
lab.py tables                         net_*.f32 and the evidence -> smooth_*.f32, new_*.f32, fix_*.f32
lab.py cheap                          net_*.f32 and new_*.f32 -> share of small pieces worth less than nothing
lab.py boards                         takeover.txt, the boards for fresh players
lab.py models                         a checkpoint for every trial evaluation
lab.py jobs CANDIDATE OPPONENT MS N   jobs.jsonl: the first N openings, colours swapped (--depth 3: equal depth)
"""

import argparse
import csv
import glob
import hashlib
import io
import json
import lzma
import subprocess
import sys
from pathlib import Path

import numpy as np
import pandas as pd

import drift

HERE = Path(__file__).resolve().parent
KIT = HERE.parent / "policy_next_20261230"
HANDOFF = HERE.parent / "eval_handoff_20261229"
SQUARES, WIDTH = 1296, 256
RESULT = {"BlackWins": 1.0, "WhiteWins": 0.0, "Draw": 0.5}
FEATURES = """take attacked safe_major stuck_major major_back adv_major mob_mid promo_total royal_hits space"""
# name: (recipe, control), network scale in percent (None: the agent's own 10%), table, prices
FIVE = dict(GreatGeneral=1050.0, HookMover=1350.0, FierceDragon=350.0, ViceGeneral=600.0, Capricorn=1200.0)
V10, REPLY = ("parent",), ("Reply20H", "--control", "NQF")
TRIALS = {
    "v10": (V10, None, None, {}),
    "none": (V10, 0, None, {}),
    "table": (V10, 0, "net", {}),
    "new": (V10, 0, "new", {}),
    "five_prices": (V10, 0, None, FIVE),
    "gg1710": (V10, 0, None, {"GreatGeneral": 1710.0}),
    "reply_network": (REPLY, None, None, {}),
    "reply_none": (REPLY, 0, None, {}),
    "reply_table": (REPLY, 0, "net", {}),
    "reply_smooth": (REPLY, 0, "smooth", {}),
    "reply_new": (REPLY, 0, "new", {}),
    "reply_new_tempo": (REPLY, 0, "new", {}),
    "reply_fixed": (REPLY, 10, "fix", {}),
}


def pick(text, n):
    return int(hashlib.sha256(text.encode()).hexdigest(), 16) % n


def kit(*arguments):
    command = [sys.executable, KIT / "kit.py", *arguments]
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def games():
    with lzma.open(KIT / "games.jsonl.xz", "rt") as f:
        Path("games.jsonl").write_text(f.read())
    sys.path.insert(0, str(HANDOFF))
    import eval_handoff

    Path("old").mkdir(exist_ok=True)
    with open("old/games.jsonl", "w") as f:
        f.writelines(json.dumps(record) + "\n" for _, record in eval_handoff.replays())
    for split in ("study", "holdout"):
        rows = map(json.loads, kit("panel", split).splitlines())
        Path(f"panel_{split}.txt").write_text("".join(f"{r['slot']} {r['ply']}\n" for r in rows))
    with open("swap.txt", "w") as f:
        for g in json.loads(kit("index"))["games"]:
            for low, high in ((16, 60), (61, 140), (141, 260)):
                turn = low + pick(f"swap/{g['slot']}/{low}", high - low)
                if g["replay"] and turn <= g["plies"]:
                    f.write(f"{g['slot']} {turn}\n")


def meta():
    """Agents, ratings, split and result of every game. Ratings are controls, never predictors of play."""
    new = json.loads(kit("index"))
    old = json.loads((HANDOFF / "index.json").read_text())
    rows = {}
    for g in new["games"]:
        a, b = (new["ratings"][g[c]]["elo"] for c in ("black", "white"))
        rows["new", g["slot"]] = (g["split"], g["black"], g["white"], a - b, RESULT[g["result"]])
    for g in old["games"]:
        a, b = (old["ratings"][g[c]][1] or 1500 for c in ("black", "white"))
        rows["old", g["slot"]] = ("old", g["black"], g["white"], a - b, float(g["score"]))
    return rows


def smooth(table, seen, spread=3.0):
    """Average each state's cells over nearby squares, trusting squares by how often the piece stood there."""
    near = np.exp(-((np.arange(36)[:, None] - np.arange(36)) ** 2) / (2 * spread**2))
    blur = lambda x: np.einsum("ab,kbc,cd->kad", near, x.reshape(-1, 36, 36), near).reshape(-1, SQUARES)  # noqa: E731
    return blur(table * seen) / blur(seen)


def network_tables():
    return [np.fromfile(f"net_{phase}.f32", "<f4").reshape(-1, SQUARES).astype(float) for phase in ("early", "late")]


def evidence():
    price = json.loads(Path("v10.json").read_text())["weights"]["piece"]
    about, rows, cells = meta(), [], []
    for source, folder in (("old", "old/"), ("new", "")):
        track = pd.concat(map(pd.read_csv, sorted(glob.glob(f"{folder}track.*.csv"))))
        track["now"] = track.lead + track.walk
        lines = {slot: g.set_index("turn") for slot, g in track.groupby("slot")}
        for dump, squares in zip(
            sorted(glob.glob(f"{folder}dump.*.jsonl")), sorted(glob.glob(f"{folder}squares.*.bin")), strict=True
        ):
            part = np.fromfile(squares, [("row", "<u4"), ("state", "<u2"), ("square", "<u2"), ("n", "i1")])
            part["row"] += len(rows)
            cells.append(part)
            with open(dump) as f:
                names = json.loads(next(f))["names"]
                for r in map(json.loads, f):
                    game = lines[r["slot"]]
                    split, black, white, elo, result = about[source, r["slot"]]
                    row = dict(source=source, split=split, slot=r["slot"], turn=r["turn"])
                    row |= dict(black_to_move=int(r["black"]), pieces=r["pieces"], black=black, white=white)
                    row |= dict(elo=round(elo), result=result, search=game["eval"].get(r["turn"]))
                    row |= dict(material=round(r["lead"]), now=game.now[r["turn"]])
                    row |= {f"at{h}": game.now.get(r["turn"] + h) for h in (-60, 20, 80, 170, 320)}
                    row |= dict(net=sum(r["net"]) / 20, tempo=(r["net"][0] - r["net"][1]) / 20, walk=r["walk"])
                    own, other = (dict(zip(names, side, strict=True)) for side in r["f"])
                    rows.append(row | {n: round(own[n] - other[n], 1) for n in FEATURES.split()})
    states = drift.state_names(HERE.parents[1] / "src" / "piece.rs")
    value = np.array([80.0 if s == "FreeKing+" else price[s.rstrip("+")] for s in states])
    royal = np.array([s.rstrip("+") in ("King", "CrownPrince") for s in states])
    d, c = pd.DataFrame(rows), np.concatenate(cells)
    counts = np.zeros((len(d), len(states)), np.int8)
    np.add.at(counts, (c["row"], c["state"]), c["n"])
    group = {"n_major": (value >= 240) & ~royal, "n_mid": (value >= 30) & (value < 240) & ~royal}
    for name, member in (group | {"n_small": value < 30, "n_royal": royal}).items():
        d[name] = counts[:, member].sum(1)
    major = np.where(group["n_major"])[0]
    band = np.searchsorted([4, 10, 17, 24], c["square"] // 36)
    majors = np.zeros((len(d), len(states), drift.BANDS), np.int8)
    np.add.at(majors, (c["row"], c["state"], band), c["n"])
    small = np.zeros((len(d), 2, drift.BANDS), np.float32)
    rest = ~royal[c["state"]] & ~group["n_major"][c["state"]]
    kind = (value[c["state"]] < 30).astype(int)
    np.add.at(small, (c["row"][rest], kind[rest], band[rest]), (c["n"] * value[c["state"]])[rest])
    # The network's table, and that table smoothed over squares as the old-rule games visited them.
    cell, age = c["state"].astype(int) * SQUARES + c["square"], drift.late(d.pieces.values)[c["row"]]
    old = (d.source == "old").values[c["row"]]
    shape = (len(states), SQUARES)
    seen = [np.bincount(cell[old], w[old], len(states) * SQUARES).reshape(shape) + 1e-9 for w in (1 - age, age)]
    network = network_tables()
    blurred = [smooth(t, n) for t, n in zip(network, seen, strict=True)]
    for name, (early, end) in dict(table=network, smooth=blurred, early=(blurred[0], 0 * blurred[1])).items():
        value_of = early.ravel()[cell] * (1 - age) + end.ravel()[cell] * age
        d[name] = np.bincount(c["row"], c["n"] * value_of, len(d)).round(1)
    pack = io.BytesIO()
    major_cells, small_cells = (x.reshape(len(d), -1) for x in (majors[:, major], small))
    seen = np.array(seen, np.float32)
    np.savez_compressed(pack, counts=counts, majors=major_cells, small=small_cells, seen=seen)
    (HERE / "placements.npz").write_bytes(pack.getvalue())
    (HERE / "positions.csv.xz").write_bytes(lzma.compress(d.to_csv(index=False).encode(), preset=9))
    with (HERE / "states.csv").open("w") as f:
        f.write("state,price,royal\n")
        f.writelines(f"{s},{v:g},{int(r)}\n" for s, v, r in zip(states, value, royal, strict=True))


def losses():
    """A side falls 150 or more behind where it stood, and is still that far down six plies later.

    `believed` is what the search then says beyond the material, for the side that lost it.
    """
    about, rows = meta(), []
    for source, folder in (("old", "old/"), ("new", "")):
        track = pd.concat(map(pd.read_csv, sorted(glob.glob(f"{folder}track.*.csv"))))
        for slot, g in track.groupby("slot", sort=False):
            lead, score, last = (g.lead + g.walk).values, g["eval"].values, -99
            _, _, _, elo, result = about[source, slot]
            for i in range(1, len(lead) - 110):
                side = 1 if i % 2 == 0 else -1
                before, reply, settled = (lead[j] * side for j in (i, i + 2, i + 6))
                if i - last < 10 or max(reply, settled) - before >= -150 or max(abs(before), abs(settled)) >= 2000:
                    continue
                last = i
                row = dict(slot=slot, turn=i + 1, pieces=g.pieces.values[i], before=before, loss=settled - before)
                row |= dict(believed=score[i + 6] * side - settled)
                row |= {f"next{h}": lead[i + 6 + h] * side - settled for h in (24, 100)}
                rows.append(row | dict(mover_won=0.5 + (result - 0.5) * side, mover_elo=side * elo))
    text = pd.DataFrame(rows).to_csv(index=False)
    (HERE / "losses.csv.xz").write_bytes(lzma.compress(text.encode(), preset=9))


def readout():
    """Two linear readouts of the network's first layer, early and late, fitted on the study games.

    Half the target is the network's output on a board, half is how that output changes with a quiet move.
    """
    split = {str(g["slot"]): g["split"] for g in json.loads(kit("index"))["games"]}
    read = lambda name, width: np.concatenate(  # noqa: E731 - two uses, one line each
        [np.fromfile(f, "<i4").reshape(-1, width) for f in sorted(glob.glob(f"{name}.*.bin"))]
    )
    boards, moves = read("sums", 5 + 2 * WIDTH), read("deltas", 4 + WIDTH)
    x, y, n = boards[:, 5 : 5 + WIDTH] - boards[:, 5 + WIDTH :], (boards[:, 3] + boards[:, 4]) / 20, boards[:, 2]
    dx, dy, dn = moves[:, 4:].astype(np.float32), moves[:, 3] / 10, moves[:, 2]
    _, board = np.unique(moves[:, 0].astype(np.int64) * 100_000 + moves[:, 1], return_inverse=True)
    size = np.bincount(board)
    dy = dy - (np.bincount(board, dy) / size)[board]
    for j in range(WIDTH):
        dx[:, j] -= (np.bincount(board, dx[:, j]) / size)[board]

    def phases(a, pieces):
        age = drift.late(pieces)[:, None]
        return np.hstack([a * (1 - age), a * age]).astype(np.float64)

    x, dx = phases(x, n), phases(dx, dn)
    in_split = lambda slots, name: np.array([split[str(s)] == name for s in slots])  # noqa: E731
    a, b = in_split(boards[:, 0], "study"), in_split(moves[:, 0], "study")
    wa, wb = 1 / (y[a].var() * a.sum()), 3 / (dy[b].var() * b.sum())
    square = wa * x[a].T @ x[a] + wb * dx[b].T @ dx[b]
    right = wa * x[a].T @ y[a] + wb * dx[b].T @ dy[b]
    u = np.linalg.solve(square + 1e-3 * np.trace(square) / len(square) * np.eye(len(square)), right)
    a, b = in_split(boards[:, 0], "holdout"), in_split(moves[:, 0], "holdout")
    print(f"held-out boards: {1 - (y[a] - x[a] @ u).var() / y[a].var():.2f} of the network's variance")
    print(f"held-out quiet moves: correlation {np.corrcoef(dy[b], dx[b] @ u)[0, 1]:.2f}")
    u[:WIDTH].astype("<f4").tofile("u_early.f32")
    u[WIDTH:].astype("<f4").tofile("u_late.f32")


def tables():
    """The network's early table smoothed, plus prices and places fitted to later material.

    Everything but the prices fades with the pieces: after turn 400 neither the smoothed network
    nor the places predict anything in the old-rule games.
    """
    d = drift.positions()
    terms = drift.Terms(d)
    seen = np.load(HERE / "placements.npz")["seen"].astype(float)
    early, end = map(smooth, network_tables(), seen)
    price, place = terms.split(drift.corrections(d, terms))
    price = np.repeat(price[:, None], SQUARES, 1)
    place = place[:, np.searchsorted([4, 10, 17, 24], np.arange(SQUARES) // 36)]
    # Nothing may be worth less than a quarter of its price, or an agent would be glad to lose it.
    floor = -0.75 * terms.price[:, None]
    new = dict(new_early=np.maximum(early + price + place, floor), new_late=np.maximum(price, floor))
    raw = network_tables()
    # Added on top of the network, `fix` replaces the network's own table with the new one.
    fix = dict(fix_early=new["new_early"] - raw[0], fix_late=new["new_late"] - raw[1])
    for name, cells in (dict(smooth_early=early, smooth_late=end) | new | fix).items():
        cells.astype("<f4").tofile(f"{name}.f32")


def cheap():
    """How much of the board's small change each table makes worth less than nothing."""
    d = np.load(HERE / "placements.npz")
    price, king = drift.placements()[1:3]
    seen = d["seen"].astype(float)
    small = (price < 10) & ~king
    for name in ("net", "new"):
        for phase, visits in zip(("early", "late"), seen, strict=True):
            cells = np.fromfile(f"{name}_{phase}.f32", "<f4").reshape(-1, SQUARES)[small]
            worth = price[small][:, None] + cells
            print(name, phase, f"{np.average(worth < 0, weights=visits[small]):.0%} of pieces priced under 10")


def boards():
    """Up to six positions a game, picked by hash, with a lead under 1,500: fresh players take over from here."""
    d = drift.positions()
    ordinary = (d.source == "new") & (d.split != "holdout") & (d.now.abs() <= 1500) & d.turn.between(10, 500)
    d = d[ordinary]
    d = d.assign(order=[pick(f"takeover/{s}/{t}", 10**9) for s, t in zip(d.slot, d.turn, strict=True)])
    d = d.sort_values(["slot", "order"]).groupby("slot").head(6).sort_values(["slot", "turn"])
    Path("takeover.txt").write_text("".join(f"{s} {t}\n" for s, t in zip(d.slot, d.turn, strict=True)))


def models():
    for name, (recipe, network, table, prices) in TRIALS.items():
        model = json.loads(kit("model", recipe[0], "6Cm.nnue", *recipe[1:]))
        model["name"] = name
        model["weights"]["piece"].update(prices)
        if network is not None:
            model["weights"]["lab"] = {"net": network}
        if table:
            files = {"table": f"{table}_early.f32", "table_late": f"{table}_late.f32", "table_scale": 1.0}
            model["weights"]["lab"].update(files)
        if name.endswith("tempo"):
            # The network's bonus for the side to move, on a full and on a thin board.
            model["weights"]["lab"]["tempo"] = [50.0, 12.0]
        Path(f"{name}.json").write_text(json.dumps(model))


def jobs(candidate, opponent, ms, pairs, depth):
    """Openings leave a recorded game after 12 to 60 plies, where the recorded search called it level."""
    with (HERE / "openings.csv").open() as f:
        openings = list(csv.DictReader(f))[:pairs]
    with open("games.jsonl") as f:
        records = {game["game_id"]: game for game in map(json.loads, f)}
    with open("jobs.jsonl", "w") as out:
        for opening in openings:
            slot, plies = opening["slot"], int(opening["plies"])
            game = records[f"slot{slot}"]
            start = game | {"moves": game["moves"][:plies], "result": None, "game_id": f"slot{slot}@{plies}"}
            for black in (True, False):
                job = dict(record=start, candidate=f"{candidate}.json", opponent=f"{opponent}.json")
                limit = dict(ms=ms, cap=400) | ({"depth": depth} if depth else {})
                out.write(json.dumps(job | dict(candidate_black=black) | limit) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="action", required=True)
    for action in (games, readout, evidence, losses, tables, cheap, boards, models):
        commands.add_parser(action.__name__)
    match = commands.add_parser("jobs")
    match.add_argument("candidate")
    match.add_argument("opponent")
    match.add_argument("ms", type=int)
    match.add_argument("pairs", type=int)
    match.add_argument("--depth", type=int, help="search to this depth instead of for MS")
    arguments = vars(parser.parse_args())
    globals()[arguments.pop("action")](**arguments)


if __name__ == "__main__":
    main()
