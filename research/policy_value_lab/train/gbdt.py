"""Boosted trees (LambdaRank / softmax-like) on the same per-move features, with piece types as categories."""

import json
import sys
import time

import lightgbm as lgb
import numpy as np
from data import CHEAP, Data, boot, dense, metrics, split

name, games, after = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
da = Data()
tr, va, te = split(da)
rng = np.random.default_rng(0)
if games:
    u = np.unique(da.slot[tr])
    np.random.default_rng(100).shuffle(u)
    tr = tr[np.isin(da.slot[tr], u[:games])]
tr = rng.permutation(tr)[: int(sys.argv[4]) if len(sys.argv) > 4 else 20000]


def feats(i, s=None):
    f = dense(da, i, s)
    m = da.moves(i)
    m = m if s is None else m[s]
    f = f if after else f[:, :CHEAP]
    return np.column_stack([f, m["mover"] % 1024, m["after"] % 1024])


def build(idx, M):
    X, y, q = [], [], []
    for i in idx:
        s = rng.permutation(da.k[i])[:M]
        s = np.unique(np.append(s, da.t[i]))
        X.append(feats(i, s))
        y.append(s == da.t[i])
        q.append(len(s))
    return np.concatenate(X).astype(np.float32), np.concatenate(y).astype(int), q


t = time.time()
X, y, q = build(tr, 60)
Xv, yv, qv = build(va[::4], 200)
nf = X.shape[1]
print("built", X.shape, time.time() - t, flush=True)
D = lgb.Dataset(X, y, group=q, categorical_feature=[nf - 2, nf - 1])
V = lgb.Dataset(Xv, yv, group=qv, reference=D)
b = lgb.train(
    dict(
        objective="rank_xendcg",
        metric="ndcg",
        eval_at=[10],
        learning_rate=0.08,
        num_leaves=63,
        min_data_in_leaf=200,
        num_threads=int(sys.argv[5]) if len(sys.argv) > 5 else 1,
        verbose=-1,
        cat_smooth=50,
    ),
    D,
    400,
    valid_sets=[V],
    callbacks=[lgb.early_stopping(30, verbose=False)],
)
b.save_model(f"out/{name}.lgb")
g = da.slot[te]
r = []
for i in te:
    s = b.predict(feats(i))
    t0 = s[da.t[i]]
    r.append(int((s > t0).sum() + rng.integers(0, max(1, (s == t0).sum()))))
r = np.array(r)
print(
    "RESULT",
    json.dumps(
        {
            "name": name,
            "train_pos": len(tr),
            "trees": b.best_iteration,
            "sec": int(time.time() - t),
            **metrics(r),
            "top10_ci": boot(r < 10, g),
            "top30_ci": boot(r < 30, g),
        }
    ),
    flush=True,
)
imp = b.feature_importance("gain")
print("gain", [(int(k), round(float(imp[k] / imp.sum()), 3)) for k in np.argsort(-imp)[:15]])
np.savez_compressed(f"out/{name}.npz", idx=te, rank=r)
