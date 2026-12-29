"""Prepare games and features, label positions, and run the single-decision tests with the research engine.

Run from this directory after building the engine with `cargo build --release --bin lab`:

    python3 lab.py games                              # work/games/SLOT.json from the two game archives
    python3 lab.py features gn0 gn1 gn2 gn3 op gta    # inputs for training, from labels/*.jsonl.xz
    python3 lab.py label NAME POSITIONS.jsonl         # score every legal move, as v1's labels were made
    python3 lab.py decide VERSION POSITIONS.jsonl     # one tournament-speed decision per position
    python3 lab.py judge POSITIONS.jsonl VERSION...   # score every move that those versions chose
    python3 lab.py compare REFERENCE VERSION...       # mean loss of each version against the reference

POSITIONS.jsonl holds one {"slot": 17345, "i": 40} per line: the board after `i` plies of that game.
"""

import argparse
import json
import lzma
import os
import random
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = HERE / "work"
SETS = WORK / "sets"
BRIEF = ROOT / "benchmarks/policy_v2_20261228"
CORPUS = ROOT / "benchmarks/search_review_20261224/corpus"
PARENT = BRIEF / "parents/v10_6CmB_W40_P10.json"
TOP10H = BRIEF / "parents/pol1_6CmW10_Top10H.json"
ORDER = BRIEF / "parents/pol1_6CmW10_Order.json"
LAB = ROOT / "target/release/lab"

FUNNEL = ["on=1", "wide=5000", "kr=60", "n4=20", "n5=10"]
EXACT = [f"xw={HERE / 'networks/x8big.bin'}"]
# Checkpoint and switches of the versions that matter most in the report. `Knobs` in lab.rs explains every switch.
VERSIONS = {
    "parent": (PARENT, []),
    "top10h": (TOP10H, ["on=1"]),
    "order": (ORDER, []),
    "nocut": (TOP10H, ["on=1", "wide=5000"]),
    "funnel60": (TOP10H, FUNNEL),
    "fx8big": (TOP10H, [*FUNNEL, *EXACT, "x8=30", "x8r=60"]),
    "fx8own": (TOP10H, [*FUNNEL, *EXACT, "x8=0", "x8r=5000"]),
}
JUDGES = {
    "full_list": (PARENT, ["ms=25000"]),
    "policy": (TOP10H, ["on=1", "k=30", "h=10", "wide=5000", "ms=14000"]),
}


def read_jsonl(path):
    opener = lzma.open if str(path).endswith(".xz") else open
    with opener(path, "rt") as f:
        return [json.loads(line) for line in f]


def write_jsonl(path, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w") as f:
        f.writelines(json.dumps(r) + "\n" for r in rows)


def key(row):
    return row["slot"], row["i"], tuple(row.get("x") or ())


def engine(mode, positions, checkpoint, args, cores):
    """Run one lab mode, one process per core, and return its output lines."""
    n = len(cores)
    command = [str(LAB), mode, str(positions), str(checkpoint), f"games={WORK / 'games'}", *args, f"shards={n}"]
    outputs = [tempfile.TemporaryFile("w+") for _ in cores]
    processes = [
        subprocess.Popen(["taskset", "-c", str(c), *command, f"shard={s}"], stdout=f)
        for s, (c, f) in enumerate(zip(cores, outputs, strict=True))
    ]
    codes = [p.wait() for p in processes]
    if any(codes):
        sys.exit(f"lab {mode} failed on {positions}: exit codes {codes}")
    rows = []
    for f in outputs:
        f.seek(0)
        rows += [json.loads(line) for line in f]
        f.close()
    return rows


def games(_):
    """Write one record per game from the archives already in the repository."""
    out = WORK / "games"
    out.mkdir(parents=True, exist_ok=True)
    sys.path[:0] = [str(BRIEF), str(CORPUS)]
    import read_games

    import explore

    count = 0
    for source in (read_games.iter_games(), explore.replays()):
        for game in source:
            (out / f"{game['slot']}.json").write_text(json.dumps(game))
            count += 1
    print(count, "games in", out)


def labels(name):
    """Label rows of a set: v1's released labels, one of labels/, or one made by `label`."""
    if name == "v1":
        rows = read_jsonl(BRIEF / "training/train.out.xz")
        return [{"slot": r["slot"], "i": r["i"], "x": None, "v": r["v"]} for r in rows]
    shipped = HERE / f"labels/{name}.jsonl.xz"
    return read_jsonl(shipped if shipped.exists() else SETS / f"{name}.jsonl")


def make_features(name, rows):
    """NAME.bin: 49 inputs, 3 piece and 2 square identities per move. NAME.x8: 8 exact-capture inputs per move."""
    SETS.mkdir(parents=True, exist_ok=True)
    positions = SETS / f"{name}.positions"
    write_jsonl(positions, [{k: r.get(k) for k in ("slot", "i", "x")} for r in rows])
    exact = engine("after", positions, PARENT, [f"bin={SETS / f'{name}.x8'}"], [0])
    if name != "v1":
        return engine("feat", positions, PARENT, [f"bin={SETS / f'{name}.bin'}"], [0])
    # v1's inputs came from an older evaluator, so take them from the release instead of recomputing them
    with open(BRIEF / "training/train.bin", "rb") as source, open(SETS / "v1.bin", "wb") as out:
        while block := source.read(55 * 4 * 65536):
            table = memoryview(block)
            out.write(b"".join(table[k : k + 54 * 4] for k in range(0, len(block), 55 * 4)))
    return exact


def features(args):
    for name in args.sets:
        if name == "v1" and not (BRIEF / "training/train.bin").exists():
            sys.exit("v1 needs train.bin: see README.md")
        rows = labels(name)
        found = make_features(name, rows)
        if [r["n"] for r in found] != [len(r["v"]) for r in rows]:
            sys.exit(f"{name}: the engine's legal moves do not match the labels")
        print(name, len(rows), "positions", sum(r["n"] for r in found), "moves")


def label(args):
    """Score every move one reply deep, then rescore about 80 of them two replies deep."""
    import numpy as np

    rows = read_jsonl(args.positions)
    positions = SETS / f"{args.name}.in"
    write_jsonl(positions, rows)
    first = {key(r): r for r in engine("values", positions, PARENT, ["d=1", "win=400", "qcap=30"], args.cores)}
    found = make_features(args.name, rows)
    inputs = np.memmap(SETS / f"{args.name}.bin", mode="r", dtype="<f4").reshape(-1, 54)
    ends = np.cumsum([r["n"] for r in found])
    rng = np.random.default_rng(3)
    chosen = []
    for r, end in zip(found, ends, strict=True):
        v = np.array(first[key(r)]["v"], float)
        n = len(v)
        x = inputs[end - n : end]
        ties = rng.random(n)
        hand = x[:, 45] + 0.03 * x[:, 42]
        pick = set(np.lexsort((ties, -v))[:40]) | set(np.lexsort((ties, -hand))[:30]) | set(rng.integers(0, n, 8))
        if r["p"] is not None:
            pick.add(r["p"])
        chosen.append({"slot": r["slot"], "i": r["i"], "x": r["x"], "c": sorted(int(k) for k in pick)})
    refine = SETS / f"{args.name}.refine"
    write_jsonl(refine, chosen)
    second = {key(r): r for r in engine("values", refine, PARENT, ["d=2", "win=400", "qcap=30"], args.cores)}
    out = []
    for r in found:
        v = np.array(first[key(r)]["v"], float)
        better = second[key(r)]
        w = np.array(better["v"], float)
        v = np.minimum(v, w.max() - 150)
        v[better["c"]] = w
        out.append({"slot": r["slot"], "i": r["i"], "x": r["x"], "p": r["p"], "v": [int(t) for t in v]})
    write_jsonl(SETS / f"{args.name}.jsonl", out)
    seconds = sum(r["ms"] for rows in (first, second) for r in rows.values()) / 1000
    print(args.name, len(out), "positions", round(seconds, 1), "core-seconds")


def decide(args):
    checkpoint, switches = VERSIONS[args.version]
    rows = engine("decide", args.positions, checkpoint, [*switches, f"bank={args.bank}", *args.switches], args.cores)
    write_jsonl(WORK / f"decisions/{args.version}.jsonl", rows)
    print(args.version, len(rows), "positions, mean depth", round(sum(r["d"] for r in rows) / len(rows), 2))


def judge(args):
    choices = defaultdict(set)
    for version in args.versions:
        for r in read_jsonl(WORK / f"decisions/{version}.jsonl"):
            if r["m"] is not None:
                choices[r["slot"], r["i"]].add(r["m"])
    wanted = [(r["slot"], r["i"]) for r in read_jsonl(args.positions)]
    disputed = [{"slot": s, "i": i, "c": sorted(choices[s, i])} for s, i in wanted if len(choices[s, i]) > 1]
    positions = WORK / "decisions/disputed.in"
    write_jsonl(positions, disputed)
    for name, (checkpoint, switches) in JUDGES.items():
        rows = engine("judge", positions, checkpoint, switches, args.cores)
        write_jsonl(WORK / f"decisions/judge_{name}.jsonl", rows)
        print(name, len(rows), "positions where the versions disagree")


def compare(args):
    """Differences in mean loss, capped at 1,000 points, with 95% intervals that resample whole games."""
    choice = {
        v: {(r["slot"], r["i"]): r["m"] for r in read_jsonl(WORK / f"decisions/{v}.jsonl")}
        for v in (args.reference, *args.versions)
    }
    rng = random.Random(1)
    for name in JUDGES:
        judged = {}
        for r in read_jsonl(WORK / f"decisions/judge_{name}.jsonl"):
            judged[r["slot"], r["i"]] = {m: min(1000, max(r["v"]) - v) for m, v in zip(r["c"], r["v"], strict=True)}

        def loss(version, k, judged=judged):
            return judged[k][choice[version][k]] if k in judged else 0

        for version in args.versions:
            by_game = defaultdict(list)
            for k in choice[version]:
                by_game[k[0]].append(loss(version, k) - loss(args.reference, k))
            blocks = [(sum(d), len(d)) for d in by_game.values()]
            draws = []
            for _ in range(2000):
                sample = rng.choices(blocks, k=len(blocks))
                draws.append(sum(b[0] for b in sample) / sum(b[1] for b in sample))
            draws.sort()
            mean = sum(b[0] for b in blocks) / sum(b[1] for b in blocks)
            print(f"{name:10} {version:9} {mean:+6.1f} [{draws[50]:+.1f}, {draws[1949]:+.1f}]")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cores", type=lambda s: [int(c) for c in s.split(",")], default=list(range(os.cpu_count())))
    commands = parser.add_subparsers(required=True)
    commands.add_parser("games").set_defaults(run=games)
    p = commands.add_parser("features")
    p.add_argument("sets", nargs="+")
    p.set_defaults(run=features)
    p = commands.add_parser("label")
    p.add_argument("name")
    p.add_argument("positions")
    p.set_defaults(run=label)
    p = commands.add_parser("decide")
    p.add_argument("version", choices=VERSIONS)
    p.add_argument("positions")
    p.add_argument("switches", nargs="*", help="extra engine switches such as inc=2000")
    p.add_argument("--bank", type=int, default=18000, help="clock in ms; the opening tests used 60000")
    p.set_defaults(run=decide)
    p = commands.add_parser("judge")
    p.add_argument("positions")
    p.add_argument("versions", nargs="+")
    p.set_defaults(run=judge)
    p = commands.add_parser("compare")
    p.add_argument("reference")
    p.add_argument("versions", nargs="+")
    p.set_defaults(run=compare)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
