"""Write the agents, games and job lists that lab.patch's `gaps` program reads.

lab.py OUT NETWORK [EARLY.f32 LATE.f32]

NETWORK is the 6Cm checkpoint. The two tables are the policy_v5.1 early and late files.
Then, in OUT: gaps match RUN.jobs games.tsv THREADS > RUN.csv
Runs b3 and b4 also need results/book.tsv in OUT.
"""

import copy
import hashlib
import json
import lzma
import sys
from array import array
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import kit  # noqa: E402 - the kit lives beside this directory

CREDITS = {
    "ready_capture": {"sweep": 0.85, "enemy_sweep": 0.2, "major": 0.75, "generals_only": False},
    "ready_promotion": {"mine": 0.5, "his": 0.3},
    "shitennou_price": {"last": 0, "spare": 0, "soldier": 200},
}


def save(out, name, model):
    model = copy.deepcopy(model)
    model["name"] = name
    model["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    (out / "models" / f"{name}.json").write_text(json.dumps(model))


def table(files, net, tempo):
    digests = [hashlib.sha256(Path(f).read_bytes()).hexdigest() for f in files]
    return {"files": [str(f) for f in files], "sha256": digests, "net": net, "tempo": tempo}


def main():
    out, network, *tables = [Path(a).resolve() for a in sys.argv[1:]]
    (out / "models").mkdir(parents=True)
    best = kit.model(1, network, mates=True)
    best["weights"] |= CREDITS
    best["weights"]["policy_v1"]["safe_promotions"] = True
    save(out, "best", best)
    for rank in (1, 4):
        save(out, f"rank{rank}", kit.model(rank, network, mates=False))
    if tables:
        halves = []
        for path in tables:
            halves.append(out / f"half_{path.name}")
            halves[-1].write_bytes(array("f", (x / 2 for x in array("f", path.read_bytes()))).tobytes())
        best["weights"]["phase_table"] = table(tables, 0, [50, 12])
        save(out, "tabbest", best)
        best["weights"]["phase_table"] = table(halves, 5, [25, 6])
        save(out, "mixbest", best)
    with (out / "games.tsv").open("w") as f:
        for meta, game in kit.games():
            game.pop("stats")
            f.write(f"{meta['slot']}\t{json.dumps(game)}\n")
    jobs = {}
    with lzma.open(HERE / "results" / "jobs.jsonl.xz", "rt") as f:
        for line in f:
            job = json.loads(line)
            jobs.setdefault(job.pop("run"), []).append(json.dumps(job))
    for run, lines in jobs.items():
        (out / f"{run}.jobs").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
