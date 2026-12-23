"""One evaluation of the frozen shortlist. Whole-game weights and matchup clusters."""

import json
from pathlib import Path

import numpy as np
import study as s

chosen = json.loads(Path("selection.json").read_text())


def check(name, p):
    e = s.game_errors(p)
    stats = []
    for q in [s.test, s.test & (s.v8 == 2), s.test & (s.v8 == 1)]:
        delta = e[q] - s.old_err[q]
        r = np.bincount(s.pair[q], weights=delta - delta.mean())
        stats.extend([e[q].mean(), delta.mean(), 1.96 * np.linalg.norm(r) / len(delta)])
    print(name, *[round(v, 7) for v in stats], sep="\t", flush=True)


check("Bal", s.old)
seen = []
sample = (s.ply == 100) & s.test[s.g]
parity = {}
for name, key in chosen.items():
    m = json.loads((s.root / (key + ".json")).read_text())
    raw = s.diff @ np.array([m["piece"][t] for t in s.names])
    for op, i, j, k in m["terms"]:
        raw += s.col(op, i, j).astype(float) * k
    np.testing.assert_allclose(raw[s.dev[s.g]], np.load(s.root / (key + ".npy")), rtol=0.00001, atol=0.04)
    check(name, s.calibrate(raw))
    seen.append(raw[s.test[s.g]])
    parity[name] = {str(slot): float(value) for slot, value in zip(s.slots[s.g[sample]], raw[sample], strict=True)}
Path("predictions.json").write_text(json.dumps(parity))
print("minimum pairwise MAE", min(np.mean(abs(b - a)) for i, a in enumerate(seen) for b in seen[i + 1 :]))
