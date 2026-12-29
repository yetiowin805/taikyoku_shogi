# Policy v1 games, parent checkpoints and training inputs

This extends the [original handoff](README.md) from PR #342. Commands below start in this directory. You can read the games with Python 3.10+ and its standard library. Download the evaluator only to run searches, and the training matrix only to train.

## All completed policy games

At **20:44:07 Pacific on 28 December 2026**, 19,797 tournament games were complete. The [index](tournament.json) and `games.columns.jsonl.xz` cover **all 201 completed policy_v1 games** at that cutoff. They contain 99 complete pairs and one leg each of pairs 19873, 19883 and 19885. All games were 1+1. There were 70 connectivity games and 131 coverage games.

```sh
python3 explore.py parents
python3 explore.py replay 19874 > /tmp/slot19874.json
```

**Twelve games tested a policy directly against its own parent.** All were against v10_6CmB_W40_P10. Tiny10H won both 19741–42. Order won 19759–60 and split 19773–74. Quiet30 won 19869–70 and split 19877–78. Top10R lost 19874 and Top10X won 19885. Their reverse games were pending. That makes nine wins and three losses. Neither 6CmP03 nor AoW10 has a direct parent comparison yet. A 6CmW10 policy playing the P03 parent is a cross-family game.

Each game in `tournament.json` has an `own_parent` flag, slot, first slot of its pair, assignment reason, opening mode, players, result, plies, iteration count and time control. The same file gives fitted Elo for **all 717 entrants** at the cutoff. Generation is null where older entrants lack an explicit tag. These are post-game ratings, so using them to predict the included games would leak outcomes. The earlier `matches.json` and `explore.py matches` reproduce the original 187-game analysis.

To stream only the direct tests and separate completed from interrupted iterations, run this in Python.

```python
import json
from pathlib import Path
from explore import replays

index = json.loads(Path("tournament.json").read_text())
direct = {g["slot"] for g in index["games"] if g["own_parent"]}
for game in replays():
    if game["slot"] not in direct:
        continue
    for move in game["moves"]:
        player = game[move["color"].lower()]["model"]
        for it in move["iteration_timings"]:
            print(game["slot"], player, move["move_number"], it["depth"],
                  it["elapsed_us"], it["completed"])
```

All **183,901 plies** retain their iteration lists, totaling **823,725 iterations**. [Search](../../src/search.rs) records microseconds spent in each iteration, including unfinished attempts. The per-move clock uses milliseconds. Sum iteration durations only when you want time inside those iterations. Use the recorded clock for actual time charged. Evaluations use Black's perspective. Board state, seed, move data, results, game ID, timestamp, engine hashes and clocks are preserved. The export adds `slot`, substitutes agent IDs for private model paths and omits server build descriptions. The engine did not save full variations or lists of rejected candidates.

## Run the two requested families

Both [6CmW10](parents/v10_6CmB_W40_P10.json) and [6CmP03](parents/v8x5_6CmB_P03.json) use the same 256-wide residual network. Keep their distinct JSON files for their evaluation and search settings. Each checkpoint resolves the network relative to its own directory. The [research release](https://github.com/yetiowin805/taikyoku_shogi/releases/tag/policy-v1-lab-20261228) holds the large files. Use this PR checkout for the scripts.

```sh
assets=https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228
curl -fL "$assets/6Cm.nnue" -o parents/6Cm.nnue
echo 'b0d8c96c4e9f28f189ed3ad55e3e3772a2b0b4602c4822bc60a48a15607c1be0  parents/6Cm.nnue' | sha256sum -c -
python3 parents/child.py 6CmW10 Order
python3 parents/child.py 6CmP03 Top10R
```

[child.py](parents/child.py) writes a new checkpoint beside the parent and refuses to overwrite it. It combines the frozen parent with the original policy exports using the [tournament recipe mapping](../../deploy/policy_v1_agents.py). All 16 reconstructed models matched the deployed JSON after normalizing the NNUE location. Use each family's own unmodified parent as the control. The [pilot match runner](../../src/bin/nnue_pilot_match.rs) can start both sides from a replay prefix with a fixed time per move. Reverse colors on the same prefix and report unresolved games separately. A fixed per-move budget differs from a tournament clock.

## Reproduce the training inputs

The [portable trainer](training/train.py) retains the production sampling, initialization order, normalization, optimizer, schedule, loss and export layout. It inlines the active MLP from the [earlier lab](https://github.com/yetiowin805/taikyoku_shogi/tree/ed0e8ed3598ea28b930b6b418b7f71d44295f1ca/research/policy_value_lab), reads the supplied compressed labels and checks held-out slots using the saved positions. The training environment used Python 3.14.4, NumPy 2.5.2 and CPU PyTorch 2.14.0. The original trained exports remain in `networks.json.xz`. Exact retraining across environments has not been verified.

The 4,030 production prefixes differ from the earlier study's 4,029. **Use the released feature rows and labels together in file order.** The slot-to-prefix map in `training-split.json` is for identifying positions. Do not use its sorted order to lay out the matrix.

- `training/train.out.xz` holds the actual training JSON lines. For each `slot` and already-played prefix `i`, consume `len(v)` consecutive rows of the matrix. The `v` array already incorporates the refinement pass. The retained first-pass fields `d` and `ms` describe only the original search.
- `training/lab2.out.xz` gives the 273,987 deeper labels for the same 4,030 positions. Join on `(slot, i)`. Each `c` entry is a zero-based legal move index corresponding to one refined value in `v`. The production picker combined the played move, 40 by first-pass score, 30 by heuristic score and eight draws with replacement. NumPy seed 3 broke ties using a shared random key before drawing the extras. Unrefined scores were capped 150 points below the best refined score.
- The optional `train.bin` has 3,308,457 rows of 55 little-endian float32 values. Use columns 0–48 as dense features, 49–51 as piece IDs and 52–53 as square IDs. The trainer ignores column 54. The full and tiny fits run before fast masks columns 42 and 48 in place. The [handoff](README.md#what-taught-the-networks) describes the targets and training schedule.

On a machine with NumPy, CPU PyTorch, several GiB of RAM and space for the 695 MiB decompressed matrix, run the following from the package directory. The last command runs all three fits and writes to `training/out/`.

```sh
cd training
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/train.bin.xz -o train.bin.xz
echo 'f0b1e8208af63b23d5669c433fae759f98bf2266d44266fe81110f14be9a9613  train.bin.xz' | sha256sum -c -
xz -dk train.bin.xz
echo '1b1a1f16a93784d22203fc73736c093e481a44b0cc62dd305c4c1995969eddfb  train.bin' | sha256sum -c -
OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 python3 train.py
```
