"""Write the two agents, the start positions and the fixed list of 96 games. Usage: plan.py 6Cm.nnue WORKDIR"""

import hashlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_seven_20270101"))
import kit  # noqa: E402 (found through the path above)

NEW, OLD = "pol7_FERTM_Ready_S12", "pol6_FERTM_ReadyS12"
DISCLOSED = {22815, 22816, 22841, 22842}
STANDARD, LIGHT, HOLDOUT = 8, 16, 24


def order(text):
    return int(hashlib.sha256(f"full-games/{text}".encode()).hexdigest(), 16)


def main():
    network, work = Path(sys.argv[1]), Path(sys.argv[2])
    for folder in ("models", "phase", "sources"):
        (work / folder).mkdir(parents=True, exist_ok=True)
    for name in (NEW, OLD):
        (work / f"models/{name}.json").write_text(json.dumps(kit.model(name, network, work / "phase")))
    games = [row for source in (kit, kit.update) for row in source.games("holdout")]
    matchup = {m["slot"]: frozenset((m["black"], m["white"])) for m, _ in games}
    hidden = {matchup[slot] for slot in DISCLOSED & set(matchup)}
    games = [(m, g) for m, g in games if matchup[m["slot"]] not in hidden]
    games.sort(key=lambda row: order(row[0]["slot"]))

    light, middle, used = [], [], set()
    for m, g in games:
        board = json.dumps(g["start"], sort_keys=True)
        if m["start_mode"] == "light" and board not in used and len(light) < LIGHT:
            used |= {board, matchup[m["slot"]]}
            light.append((m, g, 0))
    for m, g in games:
        # Plies 60 to 240 and a score within 500 points, as in the offline studies.
        ply = 60 + order(f"ply/{m['slot']}") % 180
        level = abs(g["moves"][min(ply, m["plies"]) - 1].get("eval", 9999)) <= 500
        if matchup[m["slot"]] not in used and ply < m["plies"] - 40 and level and len(middle) < HOLDOUT:
            used.add(matchup[m["slot"]])
            middle.append((m, g, ply))
    standard = [(m, g, 0) for m, g in games if m["start_mode"] == "opening"][:1] * STANDARD
    assert (len(standard), len(light), len(middle)) == (STANDARD, LIGHT, HOLDOUT)

    rows = [("standard", *s) for s in standard] + [("light", *s) for s in light] + [("holdout", *s) for s in middle]
    numbered = sorted(enumerate(rows), key=lambda row: order(f"queue/{row[0]}"))
    with open(work / "jobs.jsonl", "w") as out:
        for i, (kind, m, g, ply) in numbered:
            source = work.resolve() / f"sources/{m['slot']}.json"
            source.write_text(json.dumps(g | {"timestamp": 0}))
            for black, white in ((NEW, OLD), (OLD, NEW)):
                name = f"{i:02}_{kind}_{'new' if black == NEW else 'old'}_black"
                job = dict(id=name, kind=kind, slot=m["slot"], ply=ply, source=str(source), black=black, white=white)
                out.write(json.dumps(job) + "\n")


if __name__ == "__main__":
    main()
