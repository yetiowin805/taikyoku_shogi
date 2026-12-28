import glob
import json
import math
import sys

for n in sys.argv[1:]:
    g = [json.loads(line) for f in glob.glob(f"m/{n}.*.jsonl") for line in open(f)]
    if not g:
        print(n, "no games")
        continue
    p = {}
    for x in g:
        p.setdefault(x["start"], []).append(x["a"])
    v = [sum(q) / len(q) for q in p.values()]
    m = sum(x["a"] for x in g) / len(g)
    sd = (sum((q - m) ** 2 for q in v) / max(1, len(v) - 1)) ** 0.5 / len(v) ** 0.5

    def elo(s):
        return -400 * math.log10(1 / min(max(s, 0.005), 0.995) - 1)

    def a(k, g=g):
        return sum(x[k] for x in g) / len(g)

    print(
        f"{n:16s} {len(g)} games  A scores {m:.1%} ± {1.96 * sd:.1%}  Elo {elo(m):+.0f} [{elo(m - 1.96 * sd):+.0f}, {elo(m + 1.96 * sd):+.0f}]  depth {a('da'):.2f}/{a('db'):.2f} nodes {a('na'):.0f}/{a('nb'):.0f} ms {a('ta'):.0f}/{a('tb'):.0f} plies {a('plies'):.0f} pol us/call {sum(x['pol'][1] + x['pol'][2] for x in g[-1:]) / max(1, g[-1]['pol'][0]) / 1000:.0f}",
        {w: sum(x["why"] == w for x in g) for w in set(x["why"] for x in g)},
    )
