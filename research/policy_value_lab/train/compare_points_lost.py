import numpy as np
from data import Data

da = Data()
z = np.load("out/regret3.npz")
pos_ids = z["pos_ids"]
g = da.slot[pos_ids]
u = np.unique(g)
ix = [np.nonzero(g == x)[0] for x in u]
r = np.random.default_rng(0)
B = [np.concatenate([ix[j] for j in r.integers(0, len(u), len(u))]) for _ in range(2000)]
for a, b in (
    ("av_ids", "mlp_ids"),
    ("av_ids", "im4k_ids"),
    ("av_ids", "exchange_p_0.1_threat"),
    ("av_approx", "exchange_p_0.1_threat"),
    ("av_approx", "mlp_ids"),
    ("av_approx", "av_ids"),
    ("av_ids", "av_lin"),
    ("av_ids", "av_cheap"),
    ("av_ids", "av_noids"),
    ("av_ids", "av_ids_1k"),
    ("av_ids", "av1_ids"),
    ("av_ft", "av_ft_cnn"),
    ("av_ft", "av_ft_vit"),
    ("av_ids", "av_cnn"),
    ("av_ids", "search_2_plies_after_move"),
    ("av_ids", "search_1_ply_after_move"),
    ("mlp_ids", "cnn"),
    ("mlp_ids", "exchange_p_0.1_threat"),
):
    s = []
    for k, n in ((0, 1), (3, 10), (5, 30)):
        d = z[a][:, k] - z[b][:, k]
        ok = ~np.isnan(d)
        d = np.where(ok, d, 0)
        q = [d[c].mean() for c in B]
        s.append(f"@{n} {d.mean():+.0f} [{np.quantile(q, 0.025):+.0f}, {np.quantile(q, 0.975):+.0f}]")
    print(f"{a} minus {b}: " + "  ".join(s))
