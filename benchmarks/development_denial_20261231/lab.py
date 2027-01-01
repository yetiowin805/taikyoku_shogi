"""Rebuild the inputs of the development and denial study. Needs numpy and pandas, and the kit from #371.

KIT (environment) is that kit's directory. Everything is written to the current directory.
Run `games` first. The Rust probe `dev_lab` comes from lab.patch.
"""

import argparse
import glob
import hashlib
import json
import os
import pickle
import random
import sys
from pathlib import Path

import numpy as np
import pandas as pd

WALKERS = ("PoisonousSerpent", "FireGeneral", "WaterGeneral", "OldKite")
NEVER = 10**6
# Moves whose class the engine must judge near-equal, or better, to be played out.
TACTICAL = ("deny", "promote_fk", "promote_cs")


def corpus():
    with open("all.pkl", "rb") as f:
        return pickle.load(f)


def games():
    """Replayable records by split, plus one pickle with the piece histories."""
    sys.path.insert(0, os.environ["KIT"])
    import kit

    every = {}
    files = {split: open(f"games_{split}.jsonl", "w") for split in kit.SPLITS}
    for (meta, game), (_, events) in zip(kit.games(), kit.events(), strict=True):
        every[meta["slot"]] = (meta, game, events)
        files[meta["split"]].write(json.dumps(game) + "\n")
    for f in files.values():
        f.close()
    with open("all.pkl", "wb") as f:
        pickle.dump(every, f, protocol=5)


def models(parent):
    """The candidates, from the kit's rank-1 control. CAP adds the ready captures of #372."""
    base = json.loads(Path(parent).read_text())
    for name, keep, ready in (("route33", 0.33, 0.0), ("ready50", 1.0, 0.5), ("both", 0.33, 0.5)):
        model = json.loads(json.dumps(base))
        model["name"] = name
        model["weights"]["route"] = {"keep": keep, "from": 12, "ready": ready}
        Path(f"{name}.json").write_text(json.dumps(model))
    captures = {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False}
    promotions = {"keep": 1.0, "from": 12, "ready": 0.0, "turn": [0.5, 0.3]}
    for name, extra in (("cap", {}), ("cap_promo", {"route": promotions})):
        model = json.loads(json.dumps(base))
        model["name"] = name
        model["weights"] |= {"ready_capture": captures} | extra
        Path(f"{name}.json").write_text(json.dumps(model))


def lives():
    """(slot, start square) -> [ply it promoted, ply it was taken]."""
    out = {}
    for slot, (_, game, events) in corpus().items():
        for move, event in zip(game["moves"], events, strict=True):
            ply = event["ply"]
            for victim in event["removed"]:
                life = out.setdefault((slot, tuple(victim["uid"])), [NEVER, NEVER])
                life[1] = min(life[1], ply)
            life = out.setdefault((slot, tuple(event["uid"])), [NEVER, NEVER])
            if move["promoted"]:
                life[0] = min(life[0], ply)
            if not event["survives"]:
                life[1] = min(life[1], ply)
    return out


def join():
    """Attach what later happened to each piece to scan_SPLIT.csv."""
    known = lives()
    plies = {slot: meta["plies"] for slot, (meta, _, _) in corpus().items()}
    for split in ("study", "holdout"):
        d = pd.read_csv(f"scan_{split}.csv")
        rows = [
            known.get((s, (f, r)), [NEVER, NEVER]) for s, f, r in zip(d.slot, d.home_file, d.home_rank, strict=True)
        ]
        d["promo_at"] = [x[0] for x in rows]
        d["dead_at"] = [x[1] for x in rows]
        d["last"] = d.slot.map(plies)
        d.to_pickle(f"sc_{split}.pkl")


def positions():
    """Turns to search for each class of move, study games only."""
    d = pd.read_pickle("sc_study.pkl")
    d = d[(d.turn_black == d.black) & (d.ply < d["last"] - 10)]
    t = pd.read_csv("threats_study.csv").sort_values(["slot", "piece", "file", "rank", "ply"])
    new = t.groupby(["slot", "piece", "file", "rank", "black"]).ply.diff() != 2
    rng = np.random.default_rng(1231)

    def write(name, rows, per_game, cap):
        rows = rows[["slot", "ply"]].drop_duplicates().sample(frac=1, random_state=int(rng.integers(1e9)))
        rows = rows.groupby("slot").head(per_game).head(cap).sort_values(["slot", "ply"])
        rows.to_csv(f"c_{name}.txt", sep=" ", header=False, index=False)

    middle = d[d.ply.between(30, 500)]
    write("fk_clear", middle[(middle.piece == "FreeKing") & (middle.route > 2)], 8, 2200)
    write("cs_clear", middle[(middle.piece == "ChariotSoldier") & (middle.route > 2)], 3, 900)
    write("walk", middle, 1, 330)
    write("deny", t[new & (t.in_check == 0) & (t.gain >= 160)], 2, 420)
    write("guard", middle, 6, 1000)
    ready = t[t.remains == 1].assign(ply=lambda x: x.ply + 1)
    write("promote_fk", ready[ready.piece == "FreeKing"], 3, 260)
    write("promote_cs", ready[ready.piece == "ChariotSoldier"], 3, 260)


def branches():
    """arms/CLASS.SHARD (output of `dev_lab arms`) -> branches.jsonl for `dev_lab branches`."""
    random.seed(5)
    found = {}
    for path in glob.glob("arms/*.?"):
        for line in open(path):
            row = json.loads(line)
            found.setdefault((row["class"], row["slot"], row["ply"]), {})[row["arm"]] = row
    pairs = [
        (key, pair)
        for key, pair in found.items()
        if len(pair) == 2 and (key[0] in TACTICAL or pair["in"]["score"] - pair["out"]["score"] >= -100)
    ]
    random.shuffle(pairs)
    with open("branches.jsonl", "w") as out:
        for (kind, slot, ply), pair in pairs:
            for arm in ("in", "out"):
                row = dict(slot=slot, ply=ply, arm=f"{kind}/{arm}", first=pair[arm]["first"], track=pair[arm]["track"])
                out.write(json.dumps(row) + "\n")


def pick(text):
    return int(hashlib.sha256(text.encode()).hexdigest(), 16)


def jobs(candidate, opponent, ms, starts, split, tag, out):
    """Matches from turns 60 to 240 of recorded games that the players called level, both colors."""
    every = corpus()
    pairs = {}
    for slot, (meta, _, _) in every.items():
        if meta["split"] == split:
            pairs.setdefault(meta["pair"], []).append(slot)
    chosen = []
    for r in range(3):
        for pair in sorted(pairs, key=lambda p, r=r: pick(f"{tag}/{r}/{p}")):
            slot = pairs[pair][r % len(pairs[pair])]
            meta, game, _ = every[slot]
            ply = 60 + pick(f"{tag}/{r}/{slot}/ply") % 180
            if ply < meta["plies"] - 40 and abs(game["moves"][ply - 1].get("eval", 9999)) <= 500:
                chosen.append((slot, ply))
    with open(out, "w") as f:
        for slot, ply in chosen[:starts]:
            game = {k: v for k, v in every[slot][1].items() if k != "stats"}
            game |= {"moves": game["moves"][:ply], "result": None, "game_id": f"slot{slot}@{ply}"}
            for black in (True, False):
                job = dict(record=game, candidate=f"{candidate}.json", opponent=f"{opponent}.json")
                f.write(json.dumps(job | dict(candidate_black=black, ms=ms, cap=300)) + "\n")


PREFERENCES = """infantry promoter walker soldier free_king vice slider light centre guard unblock deep
vigilance""".split()
SWITCHES = ("tempo", "ready", "route")
LEADERS = """ChariotSoldier FreeKing ViceGeneral HookMover Capricorn GreatGeneral King CrownPrince DrunkenElephant
WesternBarbarian FierceEagle""".split()


def shards(name):
    return [open(f"{name}.{k}.jsonl", "w") for k in range(4)]


def screen(starts, ms):
    """Both players are the parent, each with its own random preferences. Colors are swapped for every start."""
    r = random.Random(1)
    every = corpus()
    slots = [slot for slot, (meta, _, _) in every.items() if meta["split"] == "study"]
    files, n = shards("screen"), 0
    while n < starts:
        slot = r.choice(slots)
        meta, game, _ = every[slot]
        ply = r.randint(8, 150)
        if ply > meta["plies"] - 40 or abs(game["moves"][ply - 1].get("eval", 9999)) > 500:
            continue
        tastes = [
            {p: r.choice([-1, 1]) for p in PREFERENCES} | {p: r.choice([0, 1]) for p in SWITCHES} for _ in range(2)
        ]
        record = {k: v for k, v in game.items() if k != "stats"}
        record |= dict(moves=game["moves"][:ply], result=None, game_id=f"slot{slot}@{ply}#{n}")
        for black in (True, False):
            job = dict(record=record, candidate="rank1.json", opponent="rank1.json", candidate_black=black)
            files[n % 4].write(json.dumps(job | dict(ms=ms, cap=220, tastes=tastes)) + "\n")
        n += 1


def rerun(name):
    """The games of a later screen, or of the formation match, from the published starts and doses."""
    every, here, files = corpus(), Path(__file__).resolve().parent, shards(name)
    if name == "formation":
        d = pd.read_csv(here / "matches.csv")
        d = d[d.candidate == name].rename(columns={"candidate_black": "a_black"})
        ms, cap = 300, 300
    else:
        d = pd.read_csv(here / "screen2.csv.xz")
        d = d[d["round"] == name].dropna(axis=1, how="all")
        ms, cap = 120, 220
    for n, row in enumerate(d.to_dict("records")):
        slot, ply = row["start"][4:].split("#")[0].split("@")
        game = {k: v for k, v in every[int(slot)][1].items() if k != "stats"}
        game |= dict(moves=game["moves"][: int(ply)], result=None, game_id=row["start"])
        if name == "formation":
            # Points per piece, then a dose of walking credit worth half of it.
            tastes = [{"light_front": 30, "medium_front": 15, "medium_next": 12, "walker": -1}, {}]
        else:
            doses = [k[:-2] for k in row if k.endswith("_a") and k not in ("lead_a", "depth_a")]
            tastes = [{k: row[f"{k}_{side}"] for k in doses} for side in "ab"]
        job = dict(record=game, candidate="tab_promo.json", opponent="tab_promo.json", ms=ms, cap=cap, tastes=tastes)
        files[n // 2 % 4].write(json.dumps(job | dict(candidate_black=bool(row["a_black"]))) + "\n")


def unpromoted():
    d = pd.concat(map(pd.read_csv, sorted(glob.glob("dump.?.csv"))), ignore_index=True)
    return d[d.promoted == 0]


def front():
    """Take six light pieces off one side's front line and six of the same price from the other side's rear."""
    d, r, files, n = unpromoted(), random.Random(5), shards("front"), 0
    d = d[(d.value >= 12) & (d.value < 60) & (d.hit == 0)]
    for start, g in d.groupby("start"):
        slot, ply, number = start[4:].replace("#", "@").split("@")
        if int(number) % 3:
            continue
        sets = {}
        for black in (0, 1):
            own = g[g.black == black]
            line, rear = own[own.height.between(8, 10)], own[own.height <= 6].copy()
            if len(line) < 10 or len(rear) < 10:
                break
            line, match = line.sample(6, random_state=r.randint(0, 9**9)), []
            for value in line.value:
                i = (rear.value - value).abs().idxmin()
                match.append(rear.loc[i])
                rear = rear.drop(i)
            sets[black] = (line, pd.DataFrame(match))
        if len(sets) < 2:
            continue
        for arm, (black, white) in dict(b=(0, 1), w=(1, 0)).items():
            off = []
            for side, chosen in ((1, sets[1][black]), (0, sets[0][white])):
                off += [[int(f), int(h if side else 35 - h)] for f, h in zip(chosen.file, chosen.height, strict=True)]
            row = dict(slot=slot, ply=int(ply) + 1, arm=f"front_off:{arm}", off=off)
            files[n % 4].write(json.dumps(row) + "\n")
        n += 1


# Which pieces move, how many, and how many ranks forward.
SHIFTS = {
    "cheap": (lambda g: g[(g.value < 12) & g.height.between(3, 12)], 12, 3, 3),
    "light": (lambda g: g[(g.value >= 12) & (g.value < 60) & (g.height <= 6)], 6, 3, 6),
    "slider": (lambda g: g[(g.value >= 60) & (g.value < 300) & (g.height <= 6)], 4, 5, 9),
    "free_king": (lambda g: g[(g.piece == "FreeKing") & (g.height <= 7)], 1, 6, 14),
    "vice": (lambda g: g[(g.piece == "ViceGeneral") & (g.height <= 7)], 1, 6, 14),
    "walker": (lambda g: g[g.piece.isin(WALKERS) & (g.height <= 12)], 2, 6, 6),
    "soldier": (lambda g: g[(g.piece == "ChariotSoldier") & (g.height <= 14)], 1, 6, 8),
}


def surgery():
    """Move a few unattacked pieces of one side, then of the other, to empty squares the enemy does not attack."""
    d, r = unpromoted(), random.Random(11)
    free = {j["start"]: j["free"] for j in map(json.loads, open("safe.jsonl"))}
    boards, done, rows = list(d.groupby("start")), dict.fromkeys([*SHIFTS, "tempo"], 0), []
    r.shuffle(boards)

    def plan(g, side, start, kind):
        rule, count, least, most = SHIFTS[kind]
        own = g[(g.black == side) & (g.hit == 0)]
        if kind in ("cheap", "light", "slider"):
            own = own[~own.piece.isin([*WALKERS, *LEADERS])]
        own = rule(own).sample(frac=1, random_state=r.randint(0, 9**9))
        empty, moves = {tuple(q) for q in free[start][side]}, []
        for p in own.itertuples():
            to = [(f, h) for f, h in empty if least <= h - p.height <= most and abs(f - p.file) <= 3]
            if to:
                f, h = r.choice(to)
                empty.discard((f, h))
                moves.append(
                    [int(p.file), int(p.height if side else 35 - p.height), int(f), int(h if side else 35 - h)]
                )
            if len(moves) == count:
                return moves
        return None

    for start, g in boards:
        slot, ply = start.split("#")[0][4:].split("@")
        for kind in sorted(done, key=lambda c: (done[c], c)):
            if kind == "tempo":
                arms = dict(b=dict(gift=[2, 0]), w=dict(gift=[0, 2]))
            else:
                black, white = plan(g, 1, start, kind), plan(g, 0, start, kind)
                if not black or not white:
                    continue
                arms = dict(b=dict(trades=black), w=dict(trades=white))
            rows.append((done[kind], kind, slot, int(ply) + 1, arms))
            done[kind] += 1
            break
    files = shards("surgery")
    for i, (_, kind, slot, ply, arms) in enumerate(sorted(rows, key=lambda x: x[:2])):
        for side, change in arms.items():
            files[i % 4].write(json.dumps(dict(slot=slot, ply=ply, arm=f"{kind}:{side}") | change) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="action", required=True)
    for action in (games, join, positions, branches, front, surgery):
        commands.add_parser(action.__name__)
    commands.add_parser("models").add_argument("parent")
    fast = commands.add_parser("screen")
    fast.add_argument("starts", type=int)
    fast.add_argument("ms", type=int)
    commands.add_parser("rerun").add_argument("name", choices=("credits", "front", "formation"))
    match = commands.add_parser("jobs")
    match.add_argument("candidate")
    match.add_argument("opponent")
    match.add_argument("ms", type=int)
    match.add_argument("starts", type=int)
    match.add_argument("split")
    match.add_argument("tag")
    match.add_argument("out")
    arguments = vars(parser.parse_args())
    globals()[arguments.pop("action")](**arguments)


if __name__ == "__main__":
    main()
