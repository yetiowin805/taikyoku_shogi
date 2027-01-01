"""Build the agents, boards and jobs for the `ctx` binary of lab.patch. Run from a work directory holding 6Cm.nnue.

lab.py setup                 models/, games.tsv, meta.jsonl, level.json and boards.jobs
lab.py removals              screen.jobs, from boards.jsonl (the output of `ctx dump boards.jobs games.tsv 4`)
lab.py again                 rows_study.jobs, rows_holdout.jobs, history.jobs and choices.jobs, from results/
lab.py shared                the clean agents, from shared/
lab.py jobs TAG SPLIT STARTS MS CAP SEED A:B     TAG.jobs, one start from each recorded game, both colors

`ctx rows`, `ctx probe` and `ctx replay` run the jobs of `again`: for the networks, the swapped histories and the choices.
"""

import copy
import csv
import hashlib
import json
import lzma
import random
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_seven_20270101"))
import kit  # noqa: E402  The path above has to be set first.

PARENT = "pol7_FERTM_Ready_S12Q"
GENERAL = "GreatGeneral"
# Agents with prices that depend on the board: kind, when, points.
CONTEXT = {
    "gd230": [(GENERAL, "density", 230)],
    "inter": [
        (GENERAL, "second", -80),
        ("FreeKing", {"enemy": GENERAL}, -80),
        ("FreeKing", "always", 64),
        ("FierceDragon", {"enemy": GENERAL}, -85),
        ("FierceDragon", "always", 68),
        ("FlyingGeneral", {"enemy": GENERAL}, -65),
        ("FlyingGeneral", {"own": GENERAL}, 70),
        ("Capricorn", "density", -170),
    ],
}


def save(name, model):
    model = copy.deepcopy(model)
    model["name"] = name
    model["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    Path(f"models/{name}.json").write_text(json.dumps(model))


def setup():
    Path("models").mkdir(exist_ok=True)
    network, here = Path("6Cm.nnue"), Path(".")
    parent = kit.model(PARENT, network, here)
    for name in (PARENT, "judge"):
        save(name, parent)
    save("Lab390safe", kit.model("pol7_BED_Ready_Lab390", network, here, safe=True))
    for name, rules in CONTEXT.items():
        parent["weights"]["context"] = [dict(kind=k, when=w, points=float(p)) for k, w, p in rules]
        save(name, parent)
    level, meta = {}, []
    with open("games.tsv", "w") as out:
        for about, game in kit.games():
            game.pop("stats", None)
            out.write(f"{about['slot']}\t{json.dumps(game)}\n")
            moves = game["moves"]
            meta.append(about | {"len": len(moves)})
            level[about["slot"]] = [
                i for i in range(50, min(240, len(moves) - 20)) if abs(moves[i].get("eval") or 9999) < 500
            ]
    Path("meta.jsonl").write_text("".join(json.dumps(m) + "\n" for m in meta))
    Path("level.json").write_text(json.dumps(level))
    random.seed(4)
    boards = []
    for m in meta:
        for low, high in ((20, 110), (110, 240), (240, 480)):
            high = min(high, m["len"] - 30)
            if m["split"] == "study" and high > low:
                boards.append(dict(slot=m["slot"], ply=random.randrange(low, high)))
    random.shuffle(boards)
    Path("boards.jobs").write_text("".join(json.dumps(b) + "\n" for b in boards))


def removals():
    """Take each major off with chance 1 in 5 and each royal 3 in 20. On half the boards, thin the rest as well."""
    from values import MAJORS, ROYALS, price, read_boards

    boards = read_boards("boards.jsonl")
    order = [json.loads(line) for line in open("boards.jobs")]
    random.seed(11)
    number = 0
    with open("screen.jobs", "w") as out:
        for _ in range(3):
            for b in order:
                pieces = boards[b["slot"], b["ply"]]["pieces"]
                for _attempt in range(60):
                    thin = random.uniform(0.1, 0.5) if random.random() < 0.5 else 0
                    off, lead, royals = [], 0, [0, 0]
                    for kind, square, white, promoted, *_ in pieces:
                        chance = 0.2 if kind in MAJORS else 0.15 if kind in ROYALS else thin
                        if random.random() < chance:
                            off.append(square)
                            continue
                        lead += (1 - 2 * white) * (price(kind, promoted) + 500 * (kind in ROYALS))
                        royals[white] += kind in ROYALS
                    if min(royals) > 0 and abs(lead) < 1800:
                        break
                else:
                    continue
                number += 1
                sides = [random.choice((PARENT, "Lab390safe")) for _ in range(2)]
                job = dict(id=number, slot=b["slot"], ply=b["ply"], a=sides[0], b=sides[1], ms=100, cap=60)
                out.write(json.dumps(job | dict(tag=f"{thin:.3f}", off=off)) + "\n")


def again():
    def rows(name):
        with open(HERE / "results" / f"{name}.csv") as f:
            return list(csv.DictReader(f))

    jobs = defaultdict(list)
    for r in rows("network_boards"):
        jobs["rows_" + r["split"]].append(dict(slot=int(r["slot"]), ply=int(r["ply"]), a="judge"))
    for r in rows("history"):
        # Both arms lift the pieces and put them back, so that only their history differs.
        flip = {"kept": 2, "swapped": 1}[r["history"]]
        place = dict(slot=int(r["slot"]), ply=int(r["ply"]))
        jobs["history"].append(place | dict(a=r["agent"], depth=3, flip=flip, tag=r["history"]))
    for r in rows("choices"):
        place = dict(slot=int(r["slot"]), ply=int(r["ply"]))
        jobs["choices"].append(place | dict(a=PARENT, b=PARENT, ms=100, cap=60, first=r["move"], tag=r["choice"]))
    for name, lines in jobs.items():
        Path(f"{name}.jobs").write_text("".join(json.dumps(j) + "\n" for j in lines))


def shared():
    networks = {}
    for name in ("second", "exact"):
        with lzma.open(HERE / "shared" / f"{name}.json.xz", "rt") as f:
            networks[name] = json.load(f)
    for source in (PARENT, "Lab390safe"):
        model = json.loads(Path(f"models/{source}.json").read_text())
        weights = model["weights"]
        weights["policy_v1"]["second"] = networks["second"]
        weights["policy_v1"]["exact"]["weights"] = networks["exact"]
        if table := weights.get("phase_table"):
            for i, phase in enumerate(("early", "late")):
                with lzma.open(HERE / "shared" / f"{phase}.f32.xz") as f:
                    data = f.read()
                path = Path(f"shared_{phase}.f32").resolve()
                path.write_bytes(data)
                table["files"][i], table["sha256"][i] = str(path), hashlib.sha256(data).hexdigest()
        save("clean_" + source.removeprefix("pol7_FERTM_Ready_"), model)
        if source == PARENT:
            del weights["formation"]
            save("clean_nf", model)


def jobs(tag, split, starts, ms, cap, seed, pair):
    level = json.loads(Path("level.json").read_text())
    games = [json.loads(line) for line in open("meta.jsonl")]
    chance = random.Random(int(seed))
    games = [g for g in games if g["split"] == split and g["len"] > 260]
    chance.shuffle(games)
    games = [g for g in games if level[str(g["slot"])]]
    a, b = pair.split(":")
    with open(f"{tag}.jobs", "w") as out:
        for g in games[: int(starts)]:
            ply = chance.choice(level[str(g["slot"])])
            for black in (True, False):
                job = dict(slot=g["slot"], ply=ply, a=a, b=b, a_black=black, ms=int(ms), cap=int(cap), tag=tag)
                out.write(json.dumps(job) + "\n")


if __name__ == "__main__":
    {"setup": setup, "removals": removals, "again": again, "shared": shared, "jobs": jobs}[sys.argv[1]](*sys.argv[2:])
