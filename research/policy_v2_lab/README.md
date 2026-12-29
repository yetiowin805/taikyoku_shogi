# Policy v2 lab

The code, labels and networks behind [What policy_v2 should be](../../benchmarks/policy_v2_study_20261229/README.md). This branch is for research. **It is not meant to be merged or deployed.**

| Path | Contents |
| --- | --- |
| [`src/search/policy_v1/lab.rs`](../../src/search/policy_v1/lab.rs) | Every experimental switch (`Knobs`), the exact-capture inputs, and the judge, label and best-first searches |
| [`src/bin/lab.rs`](../../src/bin/lab.rs) | Command-line access to all of that |
| `lab.py` | Prepares games and inputs, labels positions, and runs the single-decision tests |
| `train.py` | Trains, scores and exports networks |
| `labels/` | A search score for every legal move in 12,040 positions |
| `networks/` | Four trained networks, and `x8big.bin`, the engine's copy of the two that use exact captures |

With no switches given, the engine is meant to play exactly as `main` does. The changes to `src/` outside `lab.rs` read the switches at the places in the search where they act. The exception is `src/nnue/`, which gains support for the newer evaluator format from the `codex/nnue-v7-full` branch. The study needed it to load the evaluator that labelled v1's training data. The agents here use the older format, which loads as before.

## Set up

From the repository root, with Rust and Python 3.10 or later. Training also needs NumPy and CPU PyTorch.

```sh
cargo build --release --bin lab
cd benchmarks/policy_v2_20261228
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue -o parents/6Cm.nnue
python3 parents/child.py 6CmW10 Top10H
python3 parents/child.py 6CmW10 Order
cd ../../research/policy_v2_lab
python3 lab.py games
```

The last command writes 448 games to `work/games` from the two archives already in the repository. Everything these scripts produce goes in `work/`, which git ignores.

## Try a search change

```sh
python3 lab.py decide top10h positions.jsonl
python3 lab.py decide funnel60 positions.jsonl
python3 lab.py judge positions.jsonl top10h funnel60
python3 lab.py compare top10h funnel60
```

Each line of `positions.jsonl` names a game and a number of plies, such as `{"slot": 19801, "i": 61}`. `decide` gives every position one second plus an 18-second bank. The opening tests used `--bank 60000`. Judging takes about 40 core-seconds for each position where the versions disagree. Leave a core free while timed searches run.

| Version | What it is |
| --- | --- |
| `parent`, `top10h`, `order` | The deployed agents |
| `nocut` | Top10H without the 30-move first cut: switch A in the report's plan |
| `funnel60` | The same, starting our own move with 60 moves: switches A and B |
| `fx8own` | `funnel60`, with the retrained networks reordering all of our own moves once |
| `fx8big` | `funnel60`, with the retrained networks reordering the best 30 moves of every list, and 60 of our own |

To combine other switches, add them after the positions, for example `python3 lab.py decide funnel60 positions.jsonl k=20 inc=2000`. Results are saved under the version's name, so a second run replaces the first. The switches `k=0 kr=60` should keep every reply and shorten only our own list (the plan's switch C), but I never tested that combination.

## Train a network

```sh
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/train.bin.xz -o train.bin.xz
xz -dc train.bin.xz > ../../benchmarks/policy_v2_20261228/training/train.bin
rm train.bin.xz
python3 lab.py features v1 gn0 gn1 gn2 gn3 op gta ot ita
python3 train.py fit mine --sets v1,gn0,gn1,gn2,gn3,op --exact
python3 train.py evaluate gta work/nets/mine networks/x8big_s0
```

`train.bin` holds v1's own training inputs, which came from an older evaluator. The other inputs are rebuilt by the engine. Together they take about 4 GB of disk and 15 minutes to build. Training takes one or two minutes. Leave out `--exact` for a network with v1's inputs.

| Labels | Positions | Use |
| --- | ---: | --- |
| `v1` | 4,030 | v1's training set, read from the [policy v2 brief](../../benchmarks/policy_v2_20261228/README.md) |
| `gn0` to `gn3` | 7,743 | Training: older tournament games, all stages |
| `op` | 1,897 | Training: the first 45 plies of older games |
| `gta` | 1,000 | Test: the 201 policy games, all stages |
| `ot` | 400 | Test: the first 45 plies of the policy games |
| `ita` | 1,000 | Test: positions inside Top10H's own searches. `x` lists the moves played after ply `i`, as legal-move indices |

In each row, `v` holds one score per legal move, in the engine's own order, from the side to move's point of view. `p` is the index of the move played. About 80 moves in each position were searched two replies deep, and the others are capped 150 points below the best of those.

`networks/gn_s0` and `gn_s1` use v1's inputs and were trained on `v1` and `gn0` to `gn3`. `x8big_s0` and `x8big_s1` add exact captures and the `op` positions. `python3 train.py export` turns two networks with exact captures into a file like `x8big.bin`. There is no exporter yet for putting a `gn` network into a checkpoint. [The released trainer](../../benchmarks/policy_v2_20261228/training/train.py) shows the checkpoint layout.

## Label more positions

```sh
python3 lab.py label more positions.jsonl
python3 train.py fit bigger --sets v1,gn0,gn1,gn2,gn3,op,more --exact
```

This costs about two core-seconds a position. A position index at or past the end of its game stops the run with an error.

## What was checked

This branch is a tidied version of the scratch code that produced the report, so I compared it with the original results:

- **Decisions.** Replayed to the same depth, `parent`, `top10h`, `funnel60` and `fx8own` gave the same move and score as the study's records in all 56 positions I tried.
- **Labels.** Relabelling 12 training positions gave identical scores for every move.
- **Inputs.** The rebuilt exact-capture inputs for `v1`, and all inputs for `ot`, match the originals byte for byte.
- **Networks.** `export` reproduces `x8big.bin` exactly, and `evaluate` gives the report's losses. Retraining `x8big_s0` from the files here gives a network with the same losses on `ot` and `gta`.
- **Tests.** `cargo clippy` with warnings as errors, `ruff`, all 630 Rust tests that run by default and the deploy tests pass.

The report's timed results depend on the machine: they came from one core of a cloud server for each search.
