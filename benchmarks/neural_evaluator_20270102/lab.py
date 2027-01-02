"""Train and judge the small learned corrections. Works in the current directory, next to `mini_lab` and `trainer`.

python3 lab.py setup NETWORK              study.jsonl, holdout.jsonl, base.json and same_pieces.csv
python3 lab.py train NAME MIX FILES...    NAME.mini (lab engine file) and NAME.json (the agent)
python3 lab.py predict FILE               how much of the error each input and data size removes, on unseen games
python3 lab.py sources SELF TOURNAMENT MIX  whether what one source teaches holds on the other
python3 lab.py score [MATCH.csv ...]      results of matches, by default the ones stored here

FILES are records of `mini_lab gen` or `mini_lab conv`. Write FILE@NAME if the games were played by the learned agent NAME:
its correction is then taken out of the recorded scores. Needs numpy and pandas.
"""

import argparse
import hashlib
import importlib.util
import json
import lzma
import subprocess
import sys
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
KIT = HERE.parent / "policy_seven_20270101/kit.py"
PARENT = "pol7_FERTM_Ready_S12Q"
KINDS = 303  # piece types
SLOTS = 700  # rows the trainer keeps for piece keys: two for each kind, plain and promoted
WIDTH = 64  # columns of a trainer row: hidden units, then the two phases
UNIT = 300.0  # points per unit of the trainer
MAGIC = 0x4D4C4142
ROWS = {"k": 1, "r": 144, "s": 16, "q": 1296}  # kind alone, 3x3 regions, attack and mobility state, exact square
# Labels: the average search score this many plies later. `leaf` uses the parent's own leaf score on later boards.
MIXES = {
    "search": [4, 8, 16, 32],
    "relabeled": [6, 12, 18, 30],
    "now": [0],
    "leaf": [6, 12, 18, 30],
}
HORIZONS = [0, 4, 6, 8, 12, 16, 18, 30, 32, 60, 64, 90, 100]
# How the twelve states merge: mobility class times three, plus 0 safe, 1 taken by a cheap piece, 2 by a dearer one.
FLAGS = {
    "all": list(range(12)),
    "move": [3 * (i >= 3) for i in range(12)],
    "attacked": [i % 3 for i in range(12)],
    "yesno": [3 * (i >= 3) + (i % 3 > 0) for i in range(12)],
}


# ---- records ----
def read(path):
    """One row per ply, with the pieces of every recorded board one after another."""
    raw = np.fromfile(path, np.uint32)
    at, boards, spans, i = [], [], [], 0
    while i + 12 <= len(raw):
        assert raw[i] == MAGIC, i
        end = i + 12
        if (raw[i + 3] >> 4) & 1:
            if end >= len(raw) or end + 1 + 2 * int(raw[end]) > len(raw):
                break  # the last record was cut off
            n = int(raw[end])
            boards.append(len(at))
            spans.append((end + 1, n))
            end += 1 + 2 * n
        at.append(i)
        i = end
    at = np.array(at)
    head = raw[at[:, None] + np.arange(8)].astype(np.int64)
    values = raw.view(np.float32)[at[:, None] + np.arange(8, 12)]
    flags = head[:, 3]
    return {
        "game": head[:, 1],
        "ply": head[:, 2],
        "black": flags & 1,
        "winner": (flags >> 1) & 3,
        "done": (flags >> 3) & 1,
        "start": head[:, 4],
        "leaf": values[:, 2],
        "score": values[:, 3],
        "board": np.array(boards),
        "offsets": np.concatenate([[0], np.cumsum([n for _, n in spans])]),
        "pieces": np.concatenate([raw[a : a + n] for a, n in spans]),
        "facts": np.concatenate([raw[a + n : a + 2 * n] for a, n in spans]),
    }


def later_scores(d, clip=4000.0):
    """Black's search score some plies after each board. A finished game keeps its last value."""
    order = np.lexsort((d["ply"], d["game"]))
    game = d["game"][order]
    starts = np.flatnonzero(np.r_[True, game[1:] != game[:-1]])
    ends = np.r_[starts[1:], len(game)]
    last = np.repeat(ends - 1, ends - starts)
    score, winner = d["score"][order].copy(), d["winner"][order]
    final = np.where(d["done"][order] == 1, np.select([winner == 1, winner == 2], [clip, -clip], 0.0), np.nan)
    score = np.where(np.isnan(score), final, score).clip(-clip, clip)
    done = d["done"][order]
    place = np.empty(len(game), int)
    place[order] = np.arange(len(game))
    here = place[d["board"]]
    out = {}
    for h in HORIZONS:
        end = last[here]
        known = (here + h <= end) | (done[end] == 1)
        out[h] = np.where(known, score[np.minimum(here + h, end)], np.nan).astype(np.float32)
    return out


def same_pieces():
    """For each piece key, the first key with the same moves, price and remaining promotion."""
    keys = np.arange(1024)
    for line in open("same_pieces.csv"):
        a, b = line.split(",")[:2]
        keys[int(a)] = int(b)
    return keys


def states(facts, flags, step=10**7):
    """The state of every piece, in steps because the boards of a round barely fit in memory."""
    merge, out = np.array(FLAGS[flags], np.uint8), np.empty(len(facts), np.uint8)
    for a in range(0, len(facts), step):
        moves, takers, cheapest = facts[a : a + step].view(np.uint8).reshape(-1, 4)[:, :3].T
        danger = np.where(takers == 0, 0, np.where(cheapest < 96, 1, 2))  # 96 stands for 64 points
        out[a : a + step] = merge[np.digitize(moves, [1, 4, 12]) * 3 + danger]
    return out


class Boards:
    def __init__(self, files, flags="all"):
        parts, keys = [], same_pieces().astype(np.uint32)
        for g, spec in enumerate(files):
            d = read(spec.split("@")[0])
            b = d["board"]
            count = np.diff(d["offsets"])
            one = {
                "game": d["game"][b] + g * 10**7,
                # Boards that share a tournament game or a shuffled start stay on one side of the split.
                "group": np.where(d["start"][b] > 0, d["start"][b] // 2, 10**6 + d["game"][b]),
                "ply": d["ply"][b],
                "leaf": d["leaf"][b].copy(),
                "black": d["black"][b],
                "late": ((700.0 - count) / 500.0).clip(0, 1).astype(np.float32),
                "file": np.full(len(b), g),
                "count": count,
                "pieces": (d["pieces"] & 4095) | (keys[d["pieces"] >> 12] << 12),
                "state": states(d.pop("facts"), flags),
            }
            one |= {f"later{h}": v for h, v in later_scores(d).items()}
            parts.append(one)
        for name in list(parts[0]):
            setattr(self, name, np.concatenate([p.pop(name) for p in parts]))
        self.offsets = np.concatenate([[0], np.cumsum(self.count)])
        self.sign = (self.black * 2 - 1).astype(np.float32)
        self.test = self.group * 2654435761 % 2**32 % 5 == 0
        self.write()
        for g, spec in enumerate(files):
            if "@" in spec:
                only = self.file == g
                self.leaf[only] -= (self.correction(spec.split("@")[1]) * self.sign)[only]
        # The later scores keep that correction, so the target is always the whole gap to the parent's leaf score.
        self.usable = (np.abs(self.leaf) < 3000) & (self.ply >= 3)

    def write(self):
        """The trainer's input files."""
        Path("boards").mkdir(exist_ok=True)
        self.offsets.astype(np.uint64).tofile("boards/off.u64")
        self.pieces.tofile("boards/pcs.u32")
        self.state.tofile("boards/state.u8")
        np.stack([1 - self.black, self.late], 1).astype(np.float32).tofile("boards/head.f32")

    def target(self, mix):
        """What the later score adds to the parent's leaf score, for the side to move."""
        columns = [self.later_leaf(h) if mix == "leaf" else getattr(self, f"later{h}") for h in MIXES[mix]]
        return self.gap(np.stack(columns))

    def gap(self, columns):
        known = ~np.isnan(columns)
        n = known.sum(0)
        mean = np.where(known, columns, 0).sum(0) / np.maximum(n, 1)
        return np.where(n > 0, (mean - self.leaf) * self.sign, np.nan).astype(np.float32)

    def later_leaf(self, h, clip=4000.0):
        ids = self.game * 10000 + self.ply
        order = np.argsort(ids)
        i = np.searchsorted(ids[order], ids + h)
        i[i == len(ids)] = 0
        hit = ids[order][i] == ids + h
        return np.where(hit, self.leaf[order][i].clip(-clip, clip), np.nan)

    def correction(self, name):
        meta = json.loads(Path(f"{name}.meta").read_text())
        return fit(np.full(len(self.leaf), np.nan), tabs=meta["tabs"], w=meta["w"], ep=0, init=name)


def fit(labels, out="fit", **settings):
    """Run the trainer on the boards with a label, and return its correction for every board."""
    (labels / UNIT).astype(np.float32).tofile("labels.f32")
    command = ["./trainer", "boards", "labels.f32", out] + [f"{k}={v}" for k, v in settings.items()]
    subprocess.run(command, check=True)
    return np.fromfile(f"{out}.pred", np.float32) * UNIT


def removed(target, guess, group):
    """Percent of the squared error removed, and its standard error over groups of related boards."""
    before, after = target**2, (target - guess) ** 2
    _, i = np.unique(group, return_inverse=True)
    a, b = np.bincount(i, before), np.bincount(i, after)
    r = 1 - b.sum() / a.sum()
    return 100 * r, 100 * np.sqrt(((a * (1 - r) - b) ** 2).sum()) / a.sum()


def report(boards, guess, among=True, horizons=(6, 18, 30, 60, 90)):
    cells = []
    for h in horizons:
        y = boards.gap(getattr(boards, f"later{h}")[None])
        k = np.flatnonzero(boards.usable & boards.test & among & ~np.isnan(y))
        cells.append("{}: {:.1f}±{:.1f}".format(h, *removed(y[k], guess[k], boards.group[k])))
    return "  ".join(cells)


# ---- the engine's file ----
def export(name, tabs, w):
    """Tables k, r and q become one row for each piece and square. Table s stays apart."""
    flat = np.fromfile(f"{name}.tab", np.float32).reshape(-1, WIDTH)
    small = np.fromfile(f"{name}.net", np.float32)
    table, at = {}, 0
    for t in tabs:
        table[t] = flat[at : at + SLOTS * 2 * ROWS[t]].reshape(SLOTS * 2, ROWS[t], WIDTH)
        at += SLOTS * 2 * ROWS[t]
    square = np.arange(1296)
    region = square // 36 // 3 * 12 + square % 36 // 3
    keys = same_pieces()[: KINDS * 2]
    source = np.stack([keys * 2, keys * 2 + 1], 1).ravel()

    def packed(x):
        out = np.zeros((*x.shape[:2], 32), np.float32)
        out[:, :, : min(w, 30)] = x[:, :, :w] * 1024
        out[:, :, 30:] = x[:, :, 62:] * UNIT * 16
        return out[source]

    rows = np.zeros((KINDS * 4, 1296, 32), np.float32)
    for t in tabs.replace("s", ""):
        rows += packed({"k": lambda x: x[:, :1], "r": lambda x: x[:, region], "q": lambda x: x}[t](table[t]))
    head = np.zeros(1042, np.float32)
    if w:
        assert w == 30, "the engine has room for 0 or 30 hidden units"
        head[0] = 1
        head[1:1007] = small[:1006]
        head[1007:1023] = small[1006:1022]
        head[1023:1040] = small[1022:1039] * UNIT
    head[1040:] = small[-2:] * UNIT
    with open(f"{name}.mini", "wb") as f:
        head.tofile(f)
        for block in [rows] + ([packed(table["s"])] if "s" in tabs else []):
            assert np.abs(block).max() < 32767
            block.round().astype(np.int16).tofile(f)


def agent(name):
    out = json.loads(Path("base.json").read_text())
    out["name"] = name
    out["weights"]["phase_table"]["mini"] = [str(Path(f"{name}.mini").resolve()), 1.0]
    out["weights"]["weight_seed"] = int(hashlib.sha256(name.encode()).hexdigest()[:12], 16)
    Path(f"{name}.json").write_text(json.dumps(out))


def tie(name, tabs):
    """Give a piece the same points whoever is to move, in place. Each side sees the board turned round."""
    flat = np.fromfile(f"{name}.tab", np.float32).reshape(-1, WIDTH)
    at = 0
    for t in tabs:
        x = flat[at : at + SLOTS * 2 * ROWS[t]].reshape(SLOTS, 2, ROWS[t], WIDTH)
        enemy = x[:, 1] if t == "s" else x[:, 1, ::-1]
        both = (x[:, 0] - enemy) / 2
        x[:, 0] = both
        x[:, 1] = -both if t == "s" else -both[:, ::-1]
        at += SLOTS * 2 * ROWS[t]
    flat.tofile(f"{name}.tab")


def fold(name, tabs):
    """Save a tied table as points for each piece key, region and phase, with the points for the move last.

    The facts go to NAME.i16, as the engine's piece_facts reads them: stuck, free, stuck and attacked, free and attacked.
    """
    flat = np.fromfile(f"{name}.tab", np.float32).reshape(-1, WIDTH)[:, 62:] * UNIT
    assert tabs in ("kr", "krs")
    kind = flat[: SLOTS * 2].reshape(SLOTS, 2, 1, 2)[:, 0]
    region = flat[SLOTS * 2 : SLOTS * 2 * 145].reshape(SLOTS, 2, 144, 2)[:, 0]
    points = (kind + region)[same_pieces()[: KINDS * 2]]
    tempo = np.fromfile(f"{name}.net", np.float32)[-2:] * UNIT
    data = np.concatenate([points.ravel(), tempo]).astype(np.float32).tobytes()
    Path(f"{name}.f32.xz").write_bytes(lzma.compress(data))
    Path(f"{name}.i16").unlink(missing_ok=True)
    if "s" in tabs:  # merged as in FLAGS["yesno"]
        facts = flat[SLOTS * 2 * 145 :].reshape(SLOTS, 2, 16, 2)[:, 0, [0, 3, 1, 4]][same_pieces()[: KINDS * 2]] * 16
        assert np.abs(facts).max() < 32767
        facts.round().astype(np.int16).tofile(f"{name}.i16")


def deploy(name):
    """The same agent as deploy/learned_table_agents.py makes, with the table NAME."""
    sys.path.insert(0, str(HERE.parents[1] / "deploy"))
    import learned_table_agents

    learned_table_agents.LEARNED = Path(f"{name}.f32.xz").resolve()
    out = learned_table_agents.learned_model(Path("base.json").resolve(), PARENT, Path.cwd())
    out["name"] = name
    facts = Path(f"{name}.i16").resolve()
    if facts.exists():
        out["weights"]["phase_table"]["facts"] = str(facts)  # the lab engine's setting, before #417
    Path(f"{name}.json").write_text(json.dumps(out))


def draw(y, boards, tournament, quota):
    """Keep about so many training boards from self-play and from tournament games, by whole games."""
    rng = np.random.default_rng(3)
    for part, most in zip((~tournament, tournament), quota, strict=True):
        rows = np.flatnonzero(part & ~np.isnan(y))
        games, i = np.unique(boards.game[rows], return_inverse=True)
        place = rng.permutation(len(games))
        total = np.cumsum(np.bincount(place[i], minlength=len(games)))
        y[rows[total[place[i]] > most]] = np.nan


# ---- commands ----
def setup(args):
    spec = importlib.util.spec_from_file_location("policy_seven_kit", KIT)
    kit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(kit)
    with open("study.jsonl", "w") as study, open("holdout.jsonl", "w") as holdout:
        for meta, record in kit.games():
            out = {"study": study, "holdout": holdout}.get(meta["split"])
            if out:
                record["game_id"] = f"slot{meta['slot']}"
                out.write(json.dumps(record) + "\n")
    made = kit.model(PARENT, Path(args.network).resolve(), Path.cwd())
    Path("base.json").write_text(made if isinstance(made, str) else json.dumps(made))
    with open("same_pieces.csv", "w") as out:
        subprocess.run(["./mini_lab", "canon", "base.json"], stdout=out, check=True)


def train(args):
    b = Boards(args.files, args.flags)
    y = b.target(args.mix)
    y[~b.usable | b.test] = np.nan
    if args.quota:
        draw(y, b, b.file == len(args.files) - 1, args.quota)
    tabs = args.tabs + ("s" if args.flags_used else "")
    guess = fit(y, args.name, tabs=tabs, w=args.hidden, ep=args.epochs, lr=args.rate, wd=0.02, th=2, save=1)
    print(args.name, int((~np.isnan(y)).sum()), "boards. Percent of error removed, by plies ahead:")
    for g, f in enumerate(args.files):
        print(" ", f, report(b, guess, b.file == g))
    if args.flags_used and args.flags != "all":  # merged states share one row
        path = f"{args.name}.tab"
        flat = np.fromfile(path, np.float32).reshape(-1, WIDTH)
        states = flat[-SLOTS * 2 * 16 :].reshape(SLOTS * 2, 16, WIDTH)
        states[:, :12] = states[:, FLAGS[args.flags]].copy()
        flat.tofile(path)
    Path(f"{args.name}.meta").write_text(json.dumps({"tabs": tabs, "w": args.hidden}))
    if args.fold:
        tie(args.name, tabs)
        print("  tied:")
        for g, f in enumerate(args.files):
            print(" ", f, report(b, b.correction(args.name), b.file == g))
        fold(args.name, tabs)
        deploy(args.name)
    else:
        export(args.name, tabs, args.hidden)
        agent(args.name)


def predict(args):
    b = Boards([args.file])
    y = b.target("search")
    y[~b.usable | b.test] = np.nan
    full = b.state
    for name, merge in {"no facts": [0] * 12, **FLAGS}.items():
        b.state = np.array(merge, np.uint8)[full]
        b.write()
        print(name.ljust(10), report(b, fit(y, tabs="krs", w=0, ep=5, th=2)), flush=True)
    for hidden in (0, 30):
        for share in (0.125, 0.25, 0.5, 1):
            some = np.where(b.game * 40503 % 997 < share * 997, y, np.nan)
            n = int((~np.isnan(some)).sum())
            guess = fit(some, tabs="kr", w=hidden, ep=int(min(12, round(5 / share**0.5))), wd=0.02, th=2)
            print(f"hidden {hidden}, {n} boards".ljust(24), report(b, guess), flush=True)


def sources(args):
    b = Boards([args.self_play, args.tournament])
    rng = np.random.default_rng(1)
    y = b.target(args.mix)
    y[~b.usable | b.test] = np.nan
    known = ~np.isnan(y)
    theirs = known & (b.file == 1)
    ours = known & (b.file == 0)
    games = rng.permutation(np.unique(b.game[ours]))[: len(np.unique(b.game[theirs]))]
    for name, use in [
        ("self-play", ours),
        ("self-play, as many games", ours & np.isin(b.game, games)),
        ("tournament", theirs),
        ("both", known),
    ]:
        epochs = int(np.clip(3 * (100000 / use.sum()) ** 0.5, 3, 10))
        guess = fit(np.where(use, y, np.nan), tabs="kr", w=0, ep=epochs, wd=0.02, th=2)
        cells = [report(b, guess, b.file == g, (30, 90)) for g in (0, 1)]
        print(name.ljust(28), "on self-play", cells[0], "| on tournament", cells[1], flush=True)


def score(args):
    """Real results count as they are. Unfinished games are judged on material, 1.12 logits for 1,000 points."""
    columns = "pair leg slot ply length result draw lead pieces depth_a depth_b ms_a ms_b leads".split()
    for path in args.matches or sorted(HERE.glob("matches/*.csv")):
        d = pd.read_csv(path, names=columns)
        judged = 1 / (1 + np.exp(-1.12 * d.lead / 1000))
        d["points"] = np.select([d.result != 0, d.draw == 1], [(d.result + 1) / 2, 0.5], judged)
        pairs = d.groupby("pair").points.agg(["mean", "size"])
        pairs = pairs["mean"][pairs["size"] == 2]
        d = d[d.pair.isin(pairs.index)]
        print(
            f"{Path(path).stem:26} {len(pairs):3} pairs  {100 * pairs.mean():.1f}% ± {100 * pairs.sem():.1f}"
            f"  last royals {(d.result > 0).sum()}-{(d.result < 0).sum()}  draws {d.draw.sum()}"
            f"  depth {d.depth_a.mean():.2f} {d.depth_b.mean():.2f}  ms {d.ms_a.mean():.0f} {d.ms_b.mean():.0f}"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)

    def command(run, *names):
        c = commands.add_parser(run.__name__)
        c.set_defaults(run=run)
        for n in names:
            c.add_argument(n)
        return c

    command(setup, "network")
    c = command(train, "name")
    c.add_argument("mix", choices=MIXES)
    c.add_argument("files", nargs="+")
    c.add_argument("--tabs", default="kr", help="tables: k kind, r region, q square")
    c.add_argument("--hidden", type=int, default=0, help="0 for the plain table, 30 for the network")
    c.add_argument("--flags", choices=FLAGS, help="add the attack and mobility facts, merged this way")
    c.add_argument("--fold", action="store_true", help="write a plain table as phase table files for today's engine")
    c.add_argument("--quota", type=int, nargs=2, help="boards from self-play and from the last file, tournament games")
    c.add_argument("--epochs", type=int, default=3)
    c.add_argument("--rate", type=float, default=0.002)
    command(predict, "file")
    command(sources, "self_play", "tournament").add_argument("mix", choices=MIXES)
    command(score).add_argument("matches", nargs="*")
    args = parser.parse_args()
    if args.run is train:
        args.flags_used, args.flags = bool(args.flags), args.flags or "all"
    args.run(args)


if __name__ == "__main__":
    main()
