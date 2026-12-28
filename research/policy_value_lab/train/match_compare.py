import glob
import json
import random


def L(n):
    p = {}
    for f in glob.glob(f"m/{n}.*.jsonl"):
        for line in open(f):
            x = json.loads(line)
            p.setdefault(x["start"], []).append(x["a"])
    return p


def boot(v, B=4000):
    r = random.Random(1)
    n = len(v)
    s = sorted(sum(r.choice(v) for _ in v) / n for _ in range(B))
    return s[int(0.025 * B)], s[int(0.975 * B)]


def cmp(a, b):
    A, B = L(a), L(b)
    k = [s for s in A if s in B]
    d = [sum(A[s]) / len(A[s]) - sum(B[s]) / len(B[s]) for s in k]
    lo, hi = boot(d)
    print(f"{a:10s} - {b:10s} shared {len(k):3d} diff {100 * sum(d) / len(d):+.1f} [{100 * lo:+.1f},{100 * hi:+.1f}]")


for a, b in [
    ("avh_n45", "av2_n45"),
    ("avh_n45", "av40_n45"),
    ("av40_n45", "av2_n45"),
    ("avh_400", "avt400"),
    ("avh_400", "avt2_400"),
    ("avt400", "avt2_400"),
    ("av10", "rule10"),
    ("av10", "av2_n45"),
    ("av10", "avh_n45"),
    ("mm100", "mctsmm400"),
    ("mctsmm400", "mcts400"),
    ("av10", "mm100"),
]:
    cmp(a, b)


def pool(ns):
    P = {}
    n = 0
    t = 0
    for q in ns:
        for s, v in L(q).items():
            P.setdefault(s, []).extend(v)
            n += len(v)
            t += sum(v)
    ks = list(P)
    r = random.Random(2)
    o = []
    for _ in range(4000):
        c = [P[r.choice(ks)] for _ in ks]
        o.append(sum(map(sum, c)) / sum(map(len, c)))
    o.sort()
    print("pool", ns, n, f"{100 * t / n:.1f} [{100 * o[100]:.1f},{100 * o[3900]:.1f}]")


pool(["avh_n45", "avh_400"])
pool(["avh_n45", "avh_400", "av40_n45"])
pool(["avh_n45", "avh_400", "av40_n45", "av2_n45", "avt400"])
pool(["avt400", "avh_400"])
