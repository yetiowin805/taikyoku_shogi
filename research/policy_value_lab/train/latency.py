"""Time one position at a time through each network, one CPU thread. Forward pass only, features excluded."""

import sys
import time

import numpy as np
import torch
from data import Data, split
from net import Net, collate

torch.set_num_threads(1)
da = Data()
tr, va, te = split(da)
idx = np.random.default_rng(3).choice(te, 40, replace=False)
print("mean legal moves", da.k[idx].mean())
for n in sys.argv[1:]:
    d = torch.load(f"out/{n}.pt")
    net = Net(**d["kv"])
    net.load_state_dict(d["sd"])
    net.eval()
    ts = []
    with torch.no_grad():
        for i in idx:
            x, _ = collate(da, np.array([i]), net.o)
            for _ in range(3):
                t = time.perf_counter()
                net(x)
                e = time.perf_counter() - t
            ts.append(e)
    ts = np.array(ts) * 1e3
    print(f"{n:12s} median {np.median(ts):.1f} ms  mean {ts.mean():.1f}  95% {np.percentile(ts, 95):.1f}")
