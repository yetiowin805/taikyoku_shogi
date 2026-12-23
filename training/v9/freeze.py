import hashlib
import json
import os
from pathlib import Path

root = Path(os.environ["RUN"])
s = json.loads((root / "state.json").read_bytes())
a = {e["id"]: e for e in s["entrants"]}
p = Path(next(v["model"] for k, v in a.items() if k.endswith("_S3_Ao_P00")))
Path("parent.json").write_bytes(p.read_bytes())
with open("games.tsv", "x") as f:
    for g in sorted(s["slots"], key=lambda g: g["id"]):
        if g["status"] != "done":
            continue
        x, y, z = g["model_a"], g["model_b"], g["score_a"]
        if not g["a_is_black"]:
            x, y, z = y, x, 1 - z
        t = (g.get("time_control") or s["time_control"])["initial_ms"] // 60000
        assert t in (1, 15) and z in (0, 0.5, 1)
        print(g["id"], t, g["start_seed"], x, y, z, g["start_mode"], g["game_path"], sep="\t", file=f)
print(hashlib.sha256(Path("games.tsv").read_bytes()).hexdigest())
for e in s["entrants"]:
    if e["id"].startswith("v8_"):
        Path(e["id"] + ".json").write_bytes(Path(e["model"]).read_bytes())
