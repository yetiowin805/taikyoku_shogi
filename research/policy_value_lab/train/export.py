import json
import sys

import torch

for n in sys.argv[1:]:
    d = torch.load(f"out/{n}.pt")
    s = d["sd"]
    n0 = s["net.0.weight"].shape[1]
    if "pe.weight" not in s:
        s["pe.weight"], s["se.weight"] = torch.zeros(2048, 24), torch.zeros(1296, 12)
        s["net.0.weight"] = torch.cat([s["net.0.weight"], torch.zeros(s["net.0.weight"].shape[0], 96)], 1)

    def f(k, s=s):
        return [round(float(x), 6) for x in s[k].flatten()]

    json.dump(
        {
            "after": bool(d["cfg"]["after"]),
            "approx": "approx" in n,
            "mu": f("mu"),
            "sd": f("sd"),
            "pe": f("pe.weight"),
            "se": f("se.weight"),
            "w1": f("net.0.weight"),
            "b1": f("net.0.bias"),
            "w2": f("net.2.weight"),
            "b2": f("net.2.bias"),
            "w3": f("net.4.weight"),
            "b3": f("net.4.bias"),
        },
        open(f"out/{n}.json", "w"),
    )
    print(n)
