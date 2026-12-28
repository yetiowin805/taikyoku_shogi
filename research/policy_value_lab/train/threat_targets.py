"""How often does the opponent's best capture land on one of our most valuable pieces? threat_targets.py"""

import numpy as np
from data import Data

da = Data()
picked = np.random.default_rng(0).choice(len(da.meta), 5000, replace=False)
price = np.zeros(2048)
for i in picked:
    m = da.moves(i)
    price[m["mover"]] = m["mv0"]
price[1024:] = np.maximum(price[1024:], price[:1024])
rank, gain = [], []
for i in picked:
    g, where = da.meta[i]["pass"][:2]
    if g <= 20 or not where:
        continue
    occ = da.board(i)["occ"]
    ours = price[occ[(occ > 0) & (occ < 1024)]]
    rank.append((ours > price[occ[where[1]]]).sum())
    gain.append(min(g, 1500))
rank, gain = np.array(rank), np.array(gain)
print(len(rank), "positions with a threat over 20 points")
for k in (10, 20, 30, 50):
    print(k, f"targets: {(rank < k).mean():.0%} of threats, {gain[rank < k].sum() / gain.sum():.0%} by points")
