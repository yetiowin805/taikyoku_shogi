"""Prepare inputs for `value_lab` and pack its output. Run in an empty working folder that holds 6Cm.nnue.

lab.py games              games.jsonl and the agents
lab.py pack               generals.csv.xz from gfeat.csv and holes.csv
lab.py boards             arms.txt and trades.txt, in the order they were played
lab.py jobs CANDIDATE N   jobs.jsonl: N starts against net.json, colours swapped. With --fresh, starts
                          from other games, after --skip of them. --ms and --cap set the time and length
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import kit  # noqa: E402  (lives in the shared research folder)

GENERALS = ("GreatGeneral", "ViceGeneral")
HORIZONS = (20, 60, 150)
FIRST = 190  # starts of the first matches


def prices():
    model = kit.model(1, Path("6Cm.nnue"))
    return model["weights"]["piece"]


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def games():
    with open("games.jsonl", "w") as out:
        for _, game in kit.games():
            out.write(json.dumps(game) + "\n")
    # `fast` is the same agent with the network replaced by a bonus for the side to move.
    trials = {
        "net": {},
        "fast": {"lab": {"net": 0.0, "tempo": [50.0, 12.0]}},
        "pressure": {"lab": {"net": 10.0, "pressure": 0.08}},
        "keep10": {"lab": {"net": 10.0, "general_root": 10}},
        # The ready sweep trials: credit for the side to move, and against it.
        "both": {"lab": {"net": 10.0, "sweep": [0.85, 0.2]}},
        "attack": {"lab": {"net": 10.0, "sweep": [0.85, 0.0]}},
        "defense": {"lab": {"net": 10.0, "sweep": [0.0, 0.2]}},
        "generals": {"lab": {"net": 10.0, "sweep": [0.85, 0.2], "sweep_generals_only": True}},
        "ready": {"lab": {"net": 10.0, "sweep": [0.85, 0.2], "major": 0.75}},
        "tempo": {"lab": {"net": 10.0, "tempo": [70.0, 70.0]}},
        "price1300": {"price": 1300.0},
        "price1800": {"price": 1800.0},
    }
    for name, change in trials.items():
        model = kit.model(1, Path("6Cm.nnue"))
        model["name"] = name
        if "lab" in change:
            model["weights"]["lab"] = change["lab"]
        if "price" in change:
            model["weights"]["piece"]["GreatGeneral"] = change["price"]
        Path(f"{name}.json").write_text(json.dumps(model))


def ledger(price):
    """One row a move: net enemy material taken, by which piece, and the running lead."""
    for (meta, game), (_, events) in zip(kit.games(), kit.events(), strict=True):
        rows = []
        for move, event in zip(game["moves"], events, strict=True):
            taken = [(price[v["piece"]], v["color"] != move["color"]) for v in event["removed"]]
            net = sum(v if enemy else -v for v, enemy in taken)
            count = sum(enemy for _, enemy in taken)
            lost = 0 if event["survives"] else price[event["piece"]]
            uid = event["uid"][1] * 36 + event["uid"][0]
            rows.append((event["ply"], 1 if move["color"] == "Black" else -1, event["piece"], uid, count, net, lost))
        yield meta, pd.DataFrame(rows, columns=["ply", "sign", "piece", "uid", "count", "net", "lost"])


def pack():
    """Join each general on a sampled board with what it and its side did next."""
    boards = pd.read_csv("gfeat.csv")
    holes = pd.read_csv("holes.csv")
    holes["color"] = holes.color.map({"Black": "White", "White": "Black"})
    boards = boards.merge(holes, on=["slot", "turn", "color"])
    out = []
    for meta, moves in ledger(prices()):
        part = boards[boards.slot == meta["slot"]].copy()
        lead = np.r_[0, np.cumsum(moves.sign * (moves.net - moves.lost))]
        for h in HORIZONS:
            take, count, change = [], [], []
            for row in part.itertuples():
                mine = moves[(moves.uid == row.uid) & moves.ply.between(row.turn, row.turn + h - 1)]
                take.append(mine.net.sum())
                count.append(mine["count"].sum())
                end = row.turn - 1 + h
                sign = 1 if row.color == "Black" else -1
                change.append(sign * (lead[end] - lead[row.turn - 1]) if end <= len(moves) else np.nan)
            part[f"take{h}"], part[f"count{h}"], part[f"change{h}"] = take, count, change
        part["split"] = meta["split"]
        out.append(part)
    pd.concat(out).round(1).to_csv("generals.csv.xz", index=False)


def boards():
    d = pd.read_csv("generals.csv.xz")
    d = d[(d.piece == "GreatGeneral") & d.turn.between(20, 450) & (d.lead.abs() < 2500)]
    d = d.drop_duplicates(["slot", "turn"])
    d = d.assign(order=[digest(f"{s}/{t}")[:8] for s, t in zip(d.slot, d.turn, strict=True)]).sort_values("order")
    d["round"] = d.groupby("slot").cumcount()
    d = d[d["round"] < 4].sort_values(["round", "order"])
    Path("arms.txt").write_text("".join(f"{s} {t}\n" for s, t in zip(d.slot, d.turn, strict=True)))

    # Trades: the general is taken by the very next move, after a sweep worth 500 to 1,700.
    price, rows = prices(), []
    for (meta, game), (_, events) in zip(kit.games(), kit.events(), strict=True):
        last = {}
        for move, event in zip(game["moves"], events, strict=True):
            for victim in event["removed"]:
                turn, net = last.get(victim["uid"], (0, 0))
                general = victim["piece"] == "GreatGeneral" and victim["color"] != move["color"]
                if general and turn == event["ply"] - 1 and 4 < turn <= 600 and 500 <= net <= 1700:
                    rows.append((meta["slot"], turn, net, digest(f"trade{meta['slot']}/{turn}")))
            value = sum(price[v["piece"]] * (1 if v["color"] != move["color"] else -1) for v in event["removed"])
            last[event["uid"]] = (event["ply"], value)
    t = pd.DataFrame(rows, columns=["slot", "turn", "net", "order"]).sort_values("order")
    t["round"] = t.groupby(pd.cut(t.turn, [4, 25, 60, 150, 600]), observed=True).cumcount()
    t = t.sort_values(["round", "order"])
    Path("trades.txt").write_text("".join(f"{s} {n}\n" for s, n in zip(t.slot, t.turn, strict=True)))

    # Turns where the side to move has a Great General, one a game.
    d = pd.read_csv("generals.csv.xz")
    d = d[(d.piece == "GreatGeneral") & (d.mover == d.color) & d.turn.between(20, 500) & (d.lead.abs() < 3000)]
    d = d.drop_duplicates(["slot", "turn"])
    d = d.assign(order=[digest(f"overlook{s}/{t}") for s, t in zip(d.slot, d.turn, strict=True)])
    d = d.sort_values("order").drop_duplicates("slot")
    Path("overlook.txt").write_text("".join(f"{s} {t}\n" for s, t in zip(d.slot, d.turn, strict=True)))


def starts(count, skip=0, fresh=False):
    """One start a game, from turn 20 to 300 with a lead under 1,500: a board with a Great General, or
    with fresh, any board of the games those starts do not use."""
    boards = pd.read_csv("generals.csv.xz").drop_duplicates(["slot", "turn", "piece"])
    boards = boards[boards.turn.between(20, 300) & (boards.lead.abs() < 1500)]

    def pick(d, word):
        d = d.drop_duplicates(["slot", "turn"])
        order = [digest(f"{word}{s}/{t}") for s, t in zip(d.slot, d.turn, strict=True)]
        return d.assign(order=order).sort_values("order").drop_duplicates("slot")

    used = {tuple(map(int, x.split())) for f in ("arms.txt", "trades.txt") for x in Path(f).read_text().splitlines()}
    d = boards[[pair not in used for pair in zip(boards.slot, boards.turn, strict=True)]]
    first = pick(d[d.piece == "GreatGeneral"], "start")
    if fresh:
        first = pick(boards[~boards.slot.isin(first.head(FIRST).slot)], "second")
    return first.iloc[skip : skip + count]


def jobs(candidate, count, skip, fresh, ms, cap, to_the_end):
    d = starts(count, skip, fresh)
    want = dict(zip(d.slot, d.turn, strict=True))
    with open("jobs.jsonl", "w") as out:
        for meta, game in kit.games():
            if meta["slot"] not in want:
                continue
            turn = want[meta["slot"]]
            record = game | {
                "moves": game["moves"][: turn - 1],
                "result": None,
                "game_id": f"slot{meta['slot']}@{turn}",
            }
            for black in (True, False):
                job = dict(record=record, candidate=candidate, opponent="net.json", candidate_black=black)
                out.write(json.dumps(job | dict(ms=ms, cap=cap, to_the_end=to_the_end)) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="action", required=True)
    for action in (games, pack, boards):
        commands.add_parser(action.__name__)
    match = commands.add_parser("jobs")
    match.add_argument("candidate")
    match.add_argument("count", type=int)
    match.add_argument("--skip", type=int, default=0)
    match.add_argument("--fresh", action="store_true")
    match.add_argument("--ms", type=int, default=200)
    match.add_argument("--cap", type=int, default=120)
    match.add_argument("--to-the-end", action="store_true", help="play on however large the lead is")
    arguments = vars(parser.parse_args())
    globals()[arguments.pop("action")](**arguments)


if __name__ == "__main__":
    main()
