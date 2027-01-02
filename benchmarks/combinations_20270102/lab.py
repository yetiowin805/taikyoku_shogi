"""Build this study's agents, games and match lists.

python3 lab.py 6Cm.nnue WORK writes WORK/models/*.json, WORK/games.tsv and WORK/m11.jobs to m17.jobs.
Play them in WORK with `combo match m11.jobs games.tsv THREADS`. The program is src/bin/combo.rs from
../combinations_20270101/lab.patch, which builds unchanged on main:
git apply --include=src/bin/combo.rs benchmarks/combinations_20270101/lab.patch
"""

import hashlib
import json
import random
import sys
from array import array
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "benchmarks" / "policy_seven_20270101"), str(ROOT / "deploy")]
import kit  # noqa: E402 - needs the paths above
from learned_table_agents import FACTS, LEARNED, LEARNED_WITH_FACTS, add_points, learned_points  # noqa: E402
from policy_v6_agents import OPEN_LINES  # noqa: E402

PARENTS = {"Q": "pol7_FERTM_Ready_S12Q", "N": "pol7_BED_Ready_Lab390Q", "D": "pol7_BEDT_Light_S12EQ"}
NONE = {"light": [0, 0, 0], "medium": [0, 0, 0]}
DISCLOSED = {22841, 22842}


def number(text):
    return int(hashlib.sha256(text.encode()).hexdigest(), 16)


class Lab:
    def __init__(self, network, work):
        self.network, self.work, self.parents, self.built = network, work, {}, set()
        for name in ("models", "phase"):
            (work / name).mkdir(parents=True, exist_ok=True)

    def agent(self, parent, parts):
        """C captures, P promotions, c soldier, F front line, X safe promotions: all in the parents.
        L open lines, G generals forward, T learned table, A its attack and mobility facts: new."""
        name = f"{parent}.{parts}"
        if name in self.built:
            return name
        self.built.add(name)
        if parent not in self.parents:
            self.parents[parent] = json.dumps(kit.model(PARENTS[parent], self.network, self.work / "phase"))
        model = json.loads(self.parents[parent])
        weights = model["weights"]
        for part, key in (("C", "ready_capture"), ("P", "ready_promotion"), ("F", "formation")):
            if part not in parts:
                weights.pop(key)
        if "c" not in parts:
            weights["shitennou_price"]["soldier"] = 0
        weights["policy_v1"]["safe_promotions"] = "X" in parts
        if "L" in parts or "G" in parts:
            lines = OPEN_LINES if "L" in parts else NONE
            weights["open_lines"] = lines | {"general_rank": 4 if "G" in parts else 0}
        if "T" in parts:
            self.learn(weights["phase_table"], LEARNED_WITH_FACTS if "A" in parts else LEARNED)
        if "A" in parts:
            weights["piece_facts"] = {"file": str(FACTS), "sha256": hashlib.sha256(FACTS.read_bytes()).hexdigest()}
        model["name"] = name
        weights["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
        (self.work / "models" / f"{name}.json").write_text(json.dumps(model))
        return name

    def learn(self, table, source):
        points = learned_points(source)
        for phase in (0, 1):
            data = add_points(array("f", Path(table["files"][phase]).read_bytes()), points, phase).tobytes()
            digest = hashlib.sha256(data).hexdigest()
            path = self.work / "phase" / f"{digest}.f32"
            path.write_bytes(data)
            table["files"][phase], table["sha256"][phase] = str(path), digest
            table["tempo"][phase] = round(table["tempo"][phase] + points[phase - 2], 1)

    def jobs(self, number, pairings, **options):
        with open(self.work / f"m{number}.jobs", "w") as out:
            for (slot, ply), a, b in pairings:
                for black in (True, False):
                    job = {"slot": slot, "ply": ply, "a": a, "b": b, "a_black": black, **options}
                    out.write(json.dumps(job) + "\n")


def starts(split, tag, rounds):
    """Level boards after 60 to 240 plies, at most one from each pair of games in a round."""
    pairs = {}
    for source in (kit, kit.update):
        for meta, game in source.games(split):
            if meta["slot"] not in DISCLOSED:
                pairs.setdefault(meta["pair"], []).append((meta, game))
    found = {}
    for r in range(rounds):
        for pair in sorted(pairs, key=lambda p: number(f"{tag}/{r}/{p}")):
            meta, game = pairs[pair][r % len(pairs[pair])]
            ply = 60 + number(f"{tag}/{r}/{meta['slot']}") % 180
            if ply < meta["plies"] - 40 and abs(game["moves"][ply - 1].get("eval", 9999)) <= 500:
                found[meta["slot"], ply] = None
    return list(found)


def main():
    lab = Lab(Path(sys.argv[1]), Path(sys.argv[2]).resolve())
    with open(lab.work / "games.tsv", "w") as out:
        for source in (kit, kit.update):
            for meta, game in source.games():
                game["moves"] = [{k: v for k, v in m.items() if k != "iteration_timings"} for m in game["moves"]]
                game.pop("stats", None)
                out.write(f"{meta['slot']}\t{json.dumps(game)}\n")
    study, holdout = starts("study", "v7parts", 3), starts("holdout", "v7conf", 8)
    pick, pairings = random.Random(11), []
    for start in study[:300]:
        a = b = ""
        while a == b:
            a, b = ("".join(p for p in "CPcFLG" if pick.random() < 0.7) + "X" for _ in range(2))
        pairings.append((start, lab.agent("Q", a), lab.agent("Q", b)))
    lab.jobs(11, pairings, ms=300, cap=500)
    for round_, parent, a, b, boards, options in (
        (12, "N", "CPcFLX", "CPcFX", holdout[:36], {"ms": 1000, "cap": 1000, "z": 4.0}),
        (13, "Q", "CPcFLTX", "CPcFLX", holdout[36:72], {"ms": 1000, "cap": 1000, "z": 4.0}),
        (14, "Q", "CPcFLTAX", "CLTAX", holdout[72:108], {"ms": 1000, "cap": 1000, "z": 4.0}),
        (16, "Q", "CPcFLTAX", "CPcFLX", holdout[108:144], {"ms": 1000, "cap": 1000, "z": 4.0}),
        (15, "D", "CPcFLTX", "CPcFLX", study[183:234], {"ms": 300, "cap": 500}),
        (17, "D", "CPcFLTX", "CPcFLX", study[183:234], {"ms": 300, "cap": 5000, "z": 99.0}),
    ):
        lab.jobs(round_, [(start, lab.agent(parent, a), lab.agent(parent, b)) for start in boards], **options)


if __name__ == "__main__":
    main()
