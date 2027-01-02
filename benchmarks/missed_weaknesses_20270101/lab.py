"""Rebuild the inputs of the `lab` binary of lab.patch, and the features behind the drift table.

python3 lab.py games                     games.tsv, positions.txt and later.csv from the policy_v7 kit
python3 lab.py model NETWORK [AGENT]     base.json, by default the policy_v7 agent with safe promotions
python3 lab.py terms                     s1.bin, s2.bin, s3.bin and final.bin, the terms of each round
python3 lab.py jobs TAG                  TAG.jobs, the games of games.csv with that tag
python3 lab.py features DUMP SCORES OUT  one row per position from `lab dump` and `lab score`

Needs numpy and pandas. Everything is written to the current directory.
"""

import argparse
import importlib.util
import json
import re
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
KIT = ROOT / "benchmarks/policy_seven_20270101/kit.py"
PARENT = "pol7_FERTM_Ready_S12Q"
CAP = {"s1": 300, "s2": 300, "s3": 300, "m1": 400, "h1": 500, "b1": 400} | dict.fromkeys(["i1", "i2", "j1", "j2"], 400)
TERMS = {"s1": "s1.bin", "s2": "s2.bin", "s3": "s3.bin", "m1": "s2.bin", "h1": "final.bin", "b1": "final.bin"}
TERMS |= dict.fromkeys(["i1", "i2", "j1", "j2"], "final.bin")

source = (ROOT / "src/piece.rs").read_text()
KINDS = re.findall(
    r'^\s+(\w+)(?: "[^"]*")?(?: => \w+)?,',
    source[source.index("\npiece_types! {") + 15 :].split("\n}")[0],
    re.M,
)


def kit():
    spec = importlib.util.spec_from_file_location("policy_seven_kit", KIT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# ---- pieces ----
def named(names):
    return np.isin(KINDS, names.split())


PRICES = kit().settings()[PARENT]["weights"]["piece"]
VALUE = np.array([PRICES.get(k, 1.0) for k in KINDS])
ROYAL = named("King CrownPrince")
GENERAL = named("GreatGeneral")
CAPTURER = named("GreatGeneral ViceGeneral FlyingGeneral BishopGeneral FierceDragon FlyingCrocodile")
OTHER = CAPTURER & ~GENERAL
TWO_MOVER = named("HookMover Capricorn Tengu Peacock")
FREE_KING = named("FreeKing")
WALKER = named("PoisonousSerpent FireGeneral WaterGeneral OldKite DrunkenElephant WesternBarbarian FierceEagle")
CHEAP = (VALUE < 12) & ~ROYAL
LIGHT = (VALUE >= 12) & (VALUE < 60) & ~ROYAL
MEDIUM = (VALUE >= 60) & (VALUE < 300) & ~ROYAL
MAJOR = (VALUE >= 300) & ~ROYAL
RANK, FILE = np.arange(1296) // 36, np.arange(1296) % 36
FORWARD, SIDEWAYS, BACKWARD = (0, 1, 7), (2, 6), (3, 4, 5)


# ---- terms: points by square, and points by open square ----
def place(kinds, points, plain=True, promoted=False, early=1, late=1):
    table = np.zeros((2, len(KINDS), 2, 1296), "f4")
    for phase, scale in enumerate((early, late)):
        for side, on in enumerate((plain, promoted)):
            if on:
                table[phase, kinds, side] = points * scale
    return table, np.zeros((len(KINDS), 2, 8, 2), "f4")


def lines(kinds, points, directions=range(8), plain=True, near=1, far=1):
    """Directions are N, NE, E, SE, S, SW, W, NW with north forward. Near is the first three squares."""
    table = np.zeros((len(KINDS), 2, 8, 2), "f4")
    for side in (0, 1) if plain else (1,):
        for d in directions:
            table[kinds, side, d] = points * near, points * far
    return np.zeros((2, len(KINDS), 2, 1296), "f4"), table


def both(*terms):
    return tuple(sum(parts) for parts in zip(*terms, strict=True))


def band(first, last, points):
    return np.where((first <= RANK) & (last >= RANK), points, 0.0)


def rounds(tables):
    small = (LIGHT | MEDIUM) & ~CAPTURER & ~WALKER
    light, cheap = LIGHT & ~WALKER, CHEAP & ~WALKER
    medium = MEDIUM & ~CAPTURER & ~TWO_MOVER
    near_royals = np.where((RANK <= 4) & (FILE >= 14) & (FILE <= 21), -8.0, 0)
    middle = np.minimum(FILE, 35 - FILE) - 9
    forward = RANK - 10.0
    guards = (CHEAP | LIGHT | MEDIUM) & ~CAPTURER & ~WALKER
    return {
        "s1": [
            lines(cheap | light, 0.5),
            lines(medium, 0.5),
            lines(CAPTURER, 1),
            lines(TWO_MOVER, 2),
            lines(FREE_KING, 2),
            place(light, band(18, 24, 30)),
            place(MEDIUM & ~CAPTURER, band(18, 24, 40)),
            place(small, band(14, 17, 15)),
            place(CAPTURER, 3 * forward, promoted=True),
            place(TWO_MOVER, 4 * forward, promoted=True),
            place(small, band(0, 3, -8)),
            place(guards, near_royals),
            place(light, band(8, 10, 15)),
            place(MAJOR, band(11, 17, -40), promoted=True),
            place((LIGHT | MEDIUM) & ~CAPTURER, 2.0 * (RANK - 25), plain=False, promoted=True),
            place(cheap, forward),
        ],
        "s2": [
            lines(cheap, 0.5),
            lines(light, 0.5),
            lines(medium, 0.25),
            place(GENERAL, 3 * forward, promoted=True),
            place(OTHER, 3 * forward, promoted=True),
            place(CAPTURER, band(0, 4, -40), promoted=True),
            place(CAPTURER, 3 * forward, promoted=True, early=-1),
            place(MEDIUM & ~CAPTURER, band(18, 24, 40)),
            place(light, band(8, 10, 15)),
            place(guards, near_royals),
            place(TWO_MOVER, 4 * forward, promoted=True),
            (tables * 0.25, np.zeros((len(KINDS), 2, 8, 2), "f4")),
            lines(TWO_MOVER, 2),
        ],
        "s3": [
            lines(light, 0.5, far=0),
            lines(light, 0.5, near=0),
            lines(medium, 0.75, far=0),
            lines(medium, 0.25, near=0),
            lines(light | medium, 0.4, FORWARD),
            lines(light | medium, 0.4, BACKWARD),
            lines(light | medium, 0.4, plain=False),
            lines(TWO_MOVER, 2),
            lines(FREE_KING, 5, far=0),
            place(GENERAL, 3 * forward, promoted=True),
            place(OTHER, 1.5 * forward, promoted=True),
            place(light | medium, band(4, 7, -8)),
            place(light | medium, 1.5 * middle),
            place(ROYAL, -3.0 * RANK, promoted=True),
        ],
        "final": [
            both(
                lines(light, 0.75),
                lines(medium, 0.375),
                place(GENERAL, 3 * forward, promoted=True),
                place(OTHER, 1.5 * forward, promoted=True),
            ),
            both(
                lines(light, 1.2, FORWARD),
                lines(light, 0.5, SIDEWAYS),
                lines(medium, 0.8, FORWARD),
                lines(medium, 0.3, SIDEWAYS),
            ),
            place(GENERAL, 4 * forward, promoted=True),
        ],
    }


def write_terms():
    files = json.loads(Path("base.json").read_text())["weights"]["phase_table"]["files"]
    tables = np.stack([np.fromfile(f, "<f4").reshape(len(KINDS), 2, 1296) for f in files])
    for name, terms in rounds(tables).items():
        with open(name + ".bin", "wb") as out:
            for term in terms:
                for part in term:
                    out.write(part.astype("<f4").tobytes())


# ---- positions and games ----
def write_games():
    """Every position once per twelve plies within 1,500 points, and where its score went."""
    rng = np.random.default_rng(1)
    rows = []
    with open("games.tsv", "w") as out:
        for meta, game in kit().games():
            game.pop("stats", None)
            out.write(f"{meta['slot']}\t{json.dumps(game)}\n")
            score = np.array([m["eval"] for m in game["moves"]], float).clip(-3000, 3000)
            score = (score[:-1] + score[1:]) / 2  # one search from each side
            end = {"BlackWins": 3000, "WhiteWins": -3000}.get(meta["result"], 0)
            for t in range(6 + rng.integers(0, 12), min(len(score) - 2, 500), 12):
                if abs(score[t]) <= 1500:
                    later = [score[t + h] if t + h < len(score) else end for h in (20, 60, 150)]
                    rows.append([meta["slot"], t + 1, score[t], *later])
    later = pd.DataFrame(rows, columns=["slot", "ply", "now", "in20", "in60", "in150"])
    later.to_csv("later.csv", index=False)
    later[["slot", "ply"]].to_csv("positions.txt", sep=" ", header=False, index=False)


def write_jobs(tag):
    games = pd.read_csv(HERE / "games.csv")
    with open(tag + ".jobs", "w") as out:
        for g in games[games.tag == tag].itertuples():
            job = dict(slot=g.slot, ply=g.ply, ms=g.ms, cap=CAP[tag], a_black=bool(g.a_black), tag=tag)
            job |= dict(a=json.loads(g.a), b=json.loads(g.b), track=tag[0] == "s", z=3.0 if tag == "h1" else 2.5)
            out.write(json.dumps(job) + "\n")
    print(f"lab match base.json games.tsv {tag}.jobs {TERMS[tag]} {tag}.out")


# ---- features ----
ROW = np.dtype(
    [
        ("kind", "<u2"),
        ("flags", "u1"),
        ("file", "u1"),
        ("rank", "u1"),
        ("moves", "u1"),
        ("safe", "u1"),
        ("pad", "u1"),
        ("attacker", "<f4"),
        ("value", "<f4"),
    ]
)


def side(own):
    """Facts about one side. flags: 1 promoted, 2 White, 4 attacked, 8 defended."""
    attacked, plain = (own["flags"] & 4) > 0, (own["flags"] & 1) == 0
    rank = np.where(own["flags"] & 2, 35 - own["rank"], own["rank"]).astype(int)
    value, kind = own["value"], own["kind"]
    royal = ROYAL[kind]
    light, medium = (value >= 12) & (value < 60) & ~royal, (value >= 60) & (value < 300) & ~royal
    major = (value >= 300) & ~royal
    capturer, two_mover = CAPTURER[kind], TWO_MOVER[kind]
    moves = own["moves"].astype(float)
    return dict(
        light=light.sum(),
        medium=medium.sum(),
        major=major.sum(),
        capturers=capturer.sum(),
        two_movers=two_mover.sum(),
        royals=royal.sum(),
        light_mobility=moves[light].sum(),
        medium_mobility=moves[medium].sum(),
        major_mobility=moves[major].sum(),
        light_front=(light & plain & (rank >= 8) & (rank <= 10)).sum(),
        light_advanced=(light & plain & (rank >= 18) & (rank <= 24)).sum(),
        medium_advanced=(medium & plain & (rank >= 18) & (rank <= 24)).sum(),
        capturer_ranks=rank[capturer].sum(),
        two_mover_ranks=rank[two_mover].sum(),
        majors_without_safe_moves=(major & (own["safe"] == 0)).sum(),
        safe_major_intruders=(major & (rank >= 25) & ~attacked).sum(),
        medium_stuck=(medium & (own["moves"] == 0)).sum(),
    )


def write_features(dump, scores, out):
    rows = []
    for path in sorted(Path().glob(dump + ".[0-9]")):
        data, at = path.read_bytes(), 0
        while at < len(data):
            slot, ply, count = np.frombuffer(data, "<u4", 3, at).tolist()
            pieces = np.frombuffer(data, ROW, count, at + 16)
            at += 16 + 16 * count
            white = (pieces["flags"] & 2) > 0
            black, other = side(pieces[~white]), side(pieces[white])
            rows.append(dict(slot=slot, ply=ply, pieces=count) | {k: black[k] - other[k] for k in black})
    found = []
    for path in sorted(Path().glob(scores + ".[0-9]")):
        for line in path.read_text().splitlines():
            if line.count(",") < 5:
                continue  # the run was stopped here
            slot, ply, score, static, _ = line.split(",", 4)
            sign = 1 if int(ply) % 2 else -1
            found.append((int(slot), int(ply), int(score) * sign, int(static) * sign))
    table = pd.DataFrame(rows).merge(pd.DataFrame(found, columns=["slot", "ply", "search", "static"]))
    table.merge(pd.read_csv("later.csv")).to_csv(out, index=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("action", choices=["games", "model", "terms", "jobs", "features"])
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    if args.action == "games":
        write_games()
    elif args.action == "model":
        network, *agent = args.names
        Path("base.json").write_text(json.dumps(kit().model(*(agent or [PARENT]), Path(network), Path())))
    elif args.action == "terms":
        write_terms()
    elif args.action == "jobs":
        write_jobs(*args.names)
    else:
        write_features(*args.names)


if __name__ == "__main__":
    main()
