"""Shared loading and per-move features for the policy experiments."""

import json

import numpy as np

D = "d/"  # every script runs from the work directory made by setup.sh
MV = np.dtype(
    [
        ("fr", "<u2"),
        ("to", "<u2"),
        ("via", "<u2"),
        ("mover", "<u2"),
        ("after", "<u2"),
        ("flags", "u1"),
        ("ne", "u1"),
        ("no", "u1"),
        ("pad", "u1", (3,)),
        ("enemy", "<f4"),
        ("own", "<f4"),
        ("mv0", "<f4"),
        ("mv1", "<f4"),
        ("order", "<f4"),
        ("t1", "<f4"),
        ("t2", "<f4"),
        ("reply", "<f4"),
    ]
)
BD = np.dtype([("occ", "<u2"), ("c0", "u1"), ("c1", "u1"), ("m0", "u1"), ("m1", "u1")])
RY = np.dtype([("d", "u1"), ("o", "<u2")])
DIRS = np.array([(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)])


APPROX = False  # use the once-per-board estimates in place of the after-move features


class Data:
    def __init__(self, prefix="p", shards=4):
        self.meta, self.shard, self.row, self.mv, self.bd, self.ry = [], [], [], [], [], []
        for s in range(shards):
            m = [json.loads(x) for x in open(f"{D}{prefix}{s}.meta.jsonl")]
            self.meta += m
            self.shard += [s] * len(m)
            self.row += range(len(m))
            self.mv.append(np.memmap(f"{D}{prefix}{s}.moves", MV, "r"))
            self.bd.append(np.memmap(f"{D}{prefix}{s}.board", BD, "r").reshape(-1, 1296))
            self.ry.append(np.memmap(f"{D}{prefix}{s}.rays", RY, "r").reshape(-1, 1296, 8))
        self.ap = (
            [np.memmap(f"{D}{prefix}{s}.approx", "<f4", "r").reshape(-1, 2) for s in range(shards)] if APPROX else None
        )
        self.slot = np.array([m["slot"] for m in self.meta])
        self.k = np.array([m["k"] for m in self.meta])
        self.t = np.array([m["t"] for m in self.meta])

    def moves(self, i):
        m = self.meta[i]
        return self.mv[self.shard[i]][m["off"] : m["off"] + m["k"]]

    def board(self, i):
        return self.bd[self.shard[i]][self.row[i]]

    def rays(self, i):
        return self.ry[self.shard[i]][self.row[i]]


def split(data, seed=0):
    """168/24/48 games; neighbouring slots stay together."""
    b = np.unique(data.slot // 4)
    r = np.random.default_rng(seed)
    r.shuffle(b)
    g = {x: np.unique(data.slot[data.slot // 4 == x]) for x in b}
    out, test, val = [[], [], []], 0, 0
    for x in b:
        n = len(g[x])
        if test < 48:
            out[2].append(x)
            test += n
        elif val < 24:
            out[1].append(x)
            val += n
        else:
            out[0].append(x)
    q = data.slot // 4
    return [np.flatnonzero(np.isin(q, o)) for o in out]


def lg(v):
    return np.sign(v) * np.log1p(np.abs(v)) / 3.0


CHEAP, AFTER = 40, 9


def dense(data, i, sel=None):
    """Per-move dense features: cheap (no make-move) then after-move ones."""
    meta = data.meta[i]
    m = data.moves(i)
    if sel is not None:
        m = m[sel]
    b = data.board(i)
    n = len(m)
    f = np.zeros((n, CHEAP + AFTER), np.float32)
    fr, to = m["fr"].astype(int), m["to"].astype(int)
    fl = m["flags"]
    bf, bt = b[fr], b[to]
    cap = (fl >> 3) & 1
    f[:, 0] = cap
    f[:, 1] = fl & 1
    f[:, 2] = (fl >> 1) & 1
    f[:, 3] = (fl >> 2) & 1
    f[:, 4] = (fl >> 4) & 1
    f[:, 5] = (fl >> 6) & 1
    f[:, 6] = lg(m["enemy"])
    f[:, 7] = lg(m["own"])
    f[:, 8] = lg(m["mv0"])
    f[:, 9] = lg(m["mv1"] - m["mv0"])
    ta, fa = bt["c1"] > 0, bf["c1"] > 0
    td, fd = bt["c0"] > 1, bf["c0"] > 0
    f[:, 10] = ta
    f[:, 11] = fa
    f[:, 12] = td
    f[:, 13] = fd
    f[:, 14] = bt["m1"] / 100.0
    f[:, 15] = bf["m1"] / 100.0
    f[:, 16] = np.log1p(bt["c1"])
    f[:, 17] = np.log1p(bt["c0"])
    f[:, 18] = np.log1p(bf["c1"])
    net = m["enemy"] - m["own"] - np.where(ta, m["mv1"], 0)
    f[:, 19] = lg(net)
    f[:, 20] = lg(
        np.where(fa & ~fd, m["mv0"], 0)
        + np.where(fa & fd, np.maximum(m["mv0"] - np.expm1((bf["m1"].astype(np.float32) - 1).clip(0) / 20), 0), 0)
    )
    fx, fy, tx, ty = fr % 36, fr // 36, to % 36, to // 36
    f[:, 21] = (ty - fy) / 10.0
    f[:, 22] = np.abs(tx - fx) / 10.0
    f[:, 23] = np.log1p(np.maximum(np.abs(tx - fx), np.abs(ty - fy)))
    f[:, 24] = fy / 18.0 - 1
    f[:, 25] = ty / 18.0 - 1
    f[:, 26] = np.abs(tx - 17.5) / 18.0
    p, p2 = meta["prev"], meta["prev2"]
    if p:
        f[:, 27] = to == p[1]
        d = np.maximum(np.abs(tx - p[1] % 36), np.abs(ty - p[1] // 36))
        f[:, 28] = 1 / (1.0 + d)
        d = np.maximum(np.abs(fx - p[1] % 36), np.abs(fy - p[1] // 36))
        f[:, 29] = 1 / (1.0 + d)
    if p2:
        f[:, 30] = fr == p2[1]
        f[:, 31] = (fr == p2[1]) & (to == p2[0])
        d = np.maximum(np.abs(tx - p2[1] % 36), np.abs(ty - p2[1] // 36))
        f[:, 32] = 1 / (1.0 + d)
    ps = meta["pass"]
    f[:, 33] = lg(np.float32(min(ps[0], 1500)))
    if ps[1]:
        f[:, 34] = (fr == ps[1][1]) * lg(np.float32(min(ps[0], 1500)))
        f[:, 35] = (to == ps[1][0]) * lg(np.float32(min(ps[0], 1500)))
    f[:, 36] = np.clip(meta["stat"], -3000, 3000) / 1000.0
    f[:, 37] = (meta["np"][0] + meta["np"][1]) / 400.0 - 1
    f[:, 38] = meta["roy"][0] - 1
    f[:, 39] = meta["roy"][1] - 1
    c = CHEAP
    if data.ap is not None:
        a = data.ap[data.shard[i]][meta["off"] : meta["off"] + meta["k"]]
        a = a if sel is None else a[sel]
        rp, safe = np.minimum(a[:, 0], 1500), ~ta
        f[:, 5] = 0
        f[:, c] = safe
        f[:, c + 2] = lg(a[:, 1])
        f[:, c + 3] = lg(rp)
        f[:, c + 4] = lg(min(ps[0], 1500) - rp)
        f[:, c + 5] = lg(m["enemy"] - m["own"] - rp)
        f[:, c + 6] = a[:, 0] >= 5000
        f[:, c + 7] = (a[:, 0] > ps[0] + 5) & (cap == 0)
        f[:, c + 8] = (a[:, 1] > 30) * safe
        return f
    f[:, c] = (fl >> 5) & 1
    f[:, c + 1] = lg(m["t1"])
    f[:, c + 2] = lg(m["t2"])
    f[:, c + 3] = lg(np.minimum(m["reply"], 1500))
    f[:, c + 4] = lg(min(ps[0], 1500) - np.minimum(m["reply"], 1500))
    f[:, c + 5] = lg(m["enemy"] - m["own"] - np.minimum(m["reply"], 1500))
    f[:, c + 6] = (fl >> 7) & 1
    f[:, c + 7] = (m["reply"] > ps[0] + 5) & (cap == 0)
    f[:, c + 8] = (m["t2"] > 30) * ((fl >> 5) & 1)
    return f


def threat_rescue(data, i):
    """The hand rule of the earlier study: material taken, minus what the best reply takes, plus half of the new safe threat."""
    m = data.moves(i)
    return (
        m["enemy"] - m["own"] - np.minimum(m["reply"], 5000) + 0.5 * m["t2"] + 1e-4 * m["order"].clip(-1e5, 1e5) / 100
    )


def metrics(ranks, ks=(1, 3, 10, 30, 100)):
    ranks = np.asarray(ranks)
    return {f"top{k}": float((ranks < k).mean()) for k in ks}


def boot(x, groups, n=1000, seed=0):
    """Half-width of the 95% interval for the mean, resampling games."""
    x, groups = np.asarray(x, float), np.asarray(groups)
    u, inv = np.unique(groups, return_inverse=True)
    s, c = np.bincount(inv, x), np.bincount(inv)
    r = np.random.default_rng(seed).integers(0, len(u), (n, len(u)))
    v = s[r].sum(1) / c[r].sum(1)
    return float((np.quantile(v, 0.975) - np.quantile(v, 0.025)) / 2)
