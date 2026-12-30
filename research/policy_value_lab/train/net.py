"""One move scorer with switchable inputs, so architectures differ only where stated."""

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from data import AFTER, CHEAP, DIRS

NB = torch.tensor(DIRS[:, 1] * 36 + DIRS[:, 0])  # index step per direction


class Res(nn.Module):
    def __init__(self, d, k=3):
        super().__init__()
        self.a, self.b = nn.Conv2d(d, d, k, padding=k // 2), nn.Conv2d(d, d, k, padding=k // 2)
        nn.init.zeros_(self.b.weight)

    def forward(self, x):
        return x + self.b(F.relu(self.a(F.relu(x))))


class RayLayer(nn.Module):
    """Each square reads the first piece met in each of eight directions (sparse sliding-line message passing)."""

    def __init__(self, d):
        super().__init__()
        self.msg = nn.Parameter(torch.randn(8, d, d // 2) / d**0.5)
        self.dist = nn.Parameter(torch.zeros(8, 37, d // 2))
        self.up = nn.Sequential(nn.LayerNorm(8 * (d // 2)), nn.Linear(8 * (d // 2), d), nn.ReLU(), nn.Linear(d, d))
        nn.init.zeros_(self.up[-1].weight)

    def forward(self, h, nbr, dist):  # h B,1296,d ; nbr B,1296,8 (index or 1296 = edge)
        B, S, d = h.shape
        hp = torch.cat([h, h.new_zeros(B, 1, d)], 1)
        out = []
        for k in range(8):
            m = hp @ self.msg[k]
            g = m.gather(1, nbr[:, :, k, None].expand(-1, -1, m.shape[-1])) + self.dist[k][dist[:, :, k]]
            out.append(g)
        return h + self.up(torch.cat(out, -1))


class Attn(nn.Module):
    def __init__(self, d, heads):
        super().__init__()
        self.h, self.qkv, self.o = heads, nn.Linear(d, 3 * d), nn.Linear(d, d)
        self.n1, self.n2 = nn.LayerNorm(d), nn.LayerNorm(d)
        self.ff = nn.Sequential(nn.Linear(d, 2 * d), nn.ReLU(), nn.Linear(2 * d, d))
        self.bias = nn.Parameter(torch.zeros(heads, 23 * 23))  # relative position of 12x12 patches
        c = torch.stack(torch.meshgrid(torch.arange(12), torch.arange(12), indexing="ij"), -1).reshape(-1, 2)
        r = c[:, None] - c[None] + 11
        self.register_buffer("rel", r[..., 0] * 23 + r[..., 1])

    def forward(self, x):
        B, N, d = x.shape
        q, k, v = self.qkv(self.n1(x)).view(B, N, 3, self.h, d // self.h).permute(2, 0, 3, 1, 4)
        y = F.scaled_dot_product_attention(q, k, v, attn_mask=self.bias[:, self.rel][None])
        x = x + self.o(y.transpose(1, 2).reshape(B, N, d))
        return x + self.ff(self.n2(x))


class Net(nn.Module):
    def __init__(
        self,
        after=True,
        ids=True,
        squares=True,
        rays=False,
        glob=False,
        board="",
        d=32,
        layers=3,
        hid=128,
        linear=False,
        value=False,
    ):
        super().__init__()
        self.o = dict(
            after=after, ids=ids, squares=squares, rays=rays, glob=glob, board=board, linear=linear, value=value
        )
        self.register_buffer("mu", torch.zeros(CHEAP + AFTER))
        self.register_buffer("sd", torch.ones(CHEAP + AFTER))
        n = CHEAP + (AFTER if after else 0)
        if linear:
            self.lin = nn.Linear(n, 1)
            return
        if ids:
            self.pe = nn.Embedding(2048, 24)
            n += 24 * 3
        if squares:
            self.se = nn.Embedding(1296, 12)
            n += 24
        if rays:
            self.re, self.rd = nn.Embedding(2048, 8), nn.Embedding(37, 8)
            self.rl = nn.Linear(2 * 8 * 8, 64)
            n += 64
        if glob:
            self.gp, self.gs = nn.Embedding(2048, 64), nn.Embedding(1296, 64)
            self.gl = nn.Linear(64, 64)
            self.gq = nn.Linear(n, 64)
            n += 64
        if board:
            self.bp, self.bs, self.bc = nn.Embedding(2048, d), nn.Embedding(1296, d), nn.Linear(6, d)
            if board == "cnn":
                self.bl = nn.ModuleList([Res(d) for _ in range(layers)])
            elif board == "ray":
                self.bl = nn.ModuleList([RayLayer(d) for _ in range(layers)])
            elif board == "vit":
                self.pat = nn.Linear(9 * d, 128)
                self.pos = nn.Parameter(torch.zeros(1, 144, 128))
                self.bl = nn.ModuleList([Attn(128, 4) for _ in range(layers)])
                self.unp = nn.Linear(128, 9 * d)
            n += 3 * d
        self.net = nn.Sequential(nn.Linear(n, hid), nn.ReLU(), nn.Linear(hid, 32), nn.ReLU(), nn.Linear(32, 1))
        if value and board:
            self.vh = nn.Sequential(nn.Linear(2 * d + 4, 64), nn.ReLU(), nn.Linear(64, value))

    def encode(self, x):
        B = x["occ"].shape[0]
        occ, side = x["occ"], x["side"]
        h = self.bp(occ) + self.bs.weight[None] + self.bc(side)
        k = self.o["board"]
        if k == "cnn":
            y = h.transpose(1, 2).reshape(B, -1, 36, 36)
            for b in self.bl:
                y = b(y)
            h = y.reshape(B, -1, 1296).transpose(1, 2)
        elif k == "ray":
            for b in self.bl:
                h = b(h, x["nbr"], x["rdist"])
        elif k == "vit":
            d = h.shape[-1]
            p = h.view(B, 12, 3, 12, 3, d).permute(0, 1, 3, 2, 4, 5).reshape(B, 144, 9 * d)
            p = self.pat(p) + self.pos
            for b in self.bl:
                p = b(p)
            q = self.unp(p).view(B, 12, 12, 3, 3, d).permute(0, 1, 3, 2, 4, 5).reshape(B, 1296, d)
            h = h + q
        return h

    def forward(self, x, enc=None):
        f = (x["dense"] - self.mu) / self.sd
        if not self.o["after"]:
            f = f[..., :CHEAP]
        if self.o["linear"]:
            return self.lin(f)[..., 0]
        B, M, _ = f.shape
        z = [f]
        fr, to = x["fr"], x["to"]
        if self.o["ids"]:
            tgt = x["occ"].gather(1, to)
            z += [self.pe(x["mover"]), self.pe(x["after"]), self.pe(tgt)]
        if self.o["squares"]:
            z += [self.se(fr), self.se(to)]
        if self.o["rays"]:
            r = self.re(x["rocc"]) + self.rd(x["rdist"])  # B,1296,8,8
            r = r.flatten(2)
            z.append(
                F.relu(
                    self.rl(
                        torch.cat(
                            [
                                r.gather(1, fr[..., None].expand(-1, -1, 64)),
                                r.gather(1, to[..., None].expand(-1, -1, 64)),
                            ],
                            -1,
                        )
                    )
                )
            )
        if self.o["glob"]:
            pc = (x["occ"] > 0)[..., None]
            g = (F.relu(self.gp(x["occ"]) + self.gs.weight[None]) * pc).sum(1) / 30.0
            g = torch.tanh(self.gl(g))[:, None]
            z.append(g * self.gq(torch.cat(z, -1)))
        if self.o["board"]:
            h = enc if enc is not None else self.encode(x)
            d = h.shape[-1]
            z += [
                h.gather(1, fr[..., None].expand(-1, -1, d)),
                h.gather(1, to[..., None].expand(-1, -1, d)),
                h.mean(1, keepdim=True).expand(-1, M, -1),
            ]
        return self.net(torch.cat(z, -1))[..., 0]


def collate(data, idx, need, sample=None, rng=None, dense=None, keep=None):
    """Batch of positions. sample = moves per position in training (played move first); keep[i] = moves that must be present."""
    from data import dense as dn

    sels = []
    for i in idx:
        k = data.k[i]
        if sample is None or (k <= sample and len(idx) == 1):
            sels.append(np.arange(k))
        else:
            t = data.t[i]
            if keep is not None and k <= sample:
                sels.append(np.concatenate([keep[i], np.delete(np.arange(k), keep[i])]))
            elif k > sample:
                must = np.array([t]) if keep is None else keep[i]
                q = rng.permutation(k)[: sample + len(must)]
                q = q[~np.isin(q, must)][: sample - len(must)]
                sels.append(np.concatenate([must, q]))
            else:
                sels.append(np.concatenate([[t], np.delete(np.arange(k), t)]))
    M = max(len(s) for s in sels)
    B = len(idx)
    x = {"dense": np.zeros((B, M, CHEAP + AFTER), np.float32), "mask": np.zeros((B, M), bool)}
    for n in ("fr", "to", "mover", "after"):
        x[n] = np.zeros((B, M), np.int64)
    if need["board"] or need["ids"] or need["glob"]:
        x["occ"] = np.zeros((B, 1296), np.int64)
    if need["board"]:
        x["side"] = np.zeros((B, 1296, 6), np.float32)
    if need["rays"] or need["board"] == "ray":
        x["rocc"], x["rdist"] = np.zeros((B, 1296, 8), np.int64), np.zeros((B, 1296, 8), np.int64)
    for j, (i, s) in enumerate(zip(idx, sels, strict=False)):
        m = data.moves(i)[s]
        n = len(s)
        x["dense"][j, :n] = dn(data, i, s)
        x["mask"][j, :n] = True
        for c in ("fr", "to", "mover", "after"):
            x[c][j, :n] = m[c]
        if "occ" in x:
            b = data.board(i)
            x["occ"][j] = b["occ"]
        if "side" in x:
            for c, (nm, sc) in enumerate((("c0", 0), ("c1", 0), ("m0", 1), ("m1", 1))):
                x["side"][j, :, c] = b[nm] / 100.0 if sc else np.log1p(b[nm])
            x["side"][j, :, 4] = b["c0"] > 0
            x["side"][j, :, 5] = b["c1"] > 0
        if "rocc" in x:
            r = data.rays(i)
            x["rocc"][j] = r["o"]
            x["rdist"][j] = r["d"]
    if "rdist" in x and need["board"] == "ray":
        sq = np.arange(1296)[None, :, None]
        nb = sq + x["rdist"] * NB.numpy()[None, None]
        x["nbr"] = np.where(x["rocc"] > 0, nb, 1296)
    return {k: torch.from_numpy(v) for k, v in x.items()}, sels
