"""Time fixed-depth searches of several engine builds on recorded positions.

python3 timing.py GAMES MODEL DEPTH REPEATS NAME=ANALYZE_POSITION...

GAMES is a folder of game files named SLOT.json, from the policy kit's `game` command. Builds search each
position at the same time, so a busy machine slows them alike. Prints one JSON line per position and build.
"""

import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

SLOTS = (21310, 21333, 21348, 21408, 21506, 21518, 21528, 21608, 21687, 21789, 21790, 21819)


def search(binary, game, ply, model, depth):
    command = [binary, game, str(ply), model, str(depth), "600000"]
    done = subprocess.run(command, capture_output=True, text=True, check=True)
    return json.loads(done.stdout.splitlines()[-1])


def main():
    games, model, depth, repeats, *builds = sys.argv[1:]
    builds = dict(build.split("=", 1) for build in builds)
    with ThreadPoolExecutor(len(builds)) as pool:
        for slot in SLOTS:
            game = Path(games) / f"{slot}.json"
            length = len(json.loads(game.read_text())["moves"])
            # Spread over the game, and away from forced finishes.
            for ply in (41 + (length - 80) * part // 5 for part in range(5)):
                best = {}
                for _ in range(int(repeats)):
                    jobs = {
                        name: pool.submit(search, binary, str(game), ply, model, depth)
                        for name, binary in builds.items()
                    }
                    for name, job in jobs.items():
                        row = job.result()
                        if name not in best or row["elapsed_ms"] < best[name]["elapsed_ms"]:
                            best[name] = row
                for name, row in best.items():
                    print(json.dumps({"slot": slot, "ply": ply, "build": name, **row}), flush=True)


if __name__ == "__main__":
    main()
