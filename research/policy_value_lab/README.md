# Policy and value experiment code

Code behind [the architecture report](../../benchmarks/policy_value_architectures_20261228/README.md) and its
[implementation details](../../benchmarks/policy_value_architectures_20261228/details.md). It is experimental, not part of the engine
build, and compact rather than polished.

## Set up

```sh
research/policy_value_lab/setup.sh /path/to/work
cd /path/to/work
python3 -m venv venv && . venv/bin/activate
pip install numpy torch lightgbm
```

`setup.sh` checks out engine revision `8f769b8`, applies the patch, builds the tools and unpacks the 240 games.
The agent file also needs `s3ao-p01.nnue`, about 495 MiB, in the work directory. The
[offline lab](../../benchmarks/search_review_20261224/lab/README.md) explains how to fetch it.
Run everything below from the work directory, with `T` set to this directory's `train`.

## What is here

| Path | Contents |
|---|---|
| `engine/src/labnn.rs` | Move features, the fast reply estimate (`approx`), network inference |
| `engine/src/lab.rs` | Search switches |
| `engine/engine.patch` | Changes to existing engine files: `lab_policy` (shortlists), `lab_values` (labels), `lab_mcts` (tree search), and switches from the earlier search and piece-price studies |
| `engine/src/bin/` | `nnx` export, `nny` fast features, `nnj` move values, `nnp` network check and speed, `nnv` material by ply, `nnq` threat timings, `duel` matches |
| `train/` | Data loading, networks, training, judging and comparisons |
| `positions/` | The label, judge, after-a-mistake and match-start positions |

## Reproduce

The export takes roughly 5 to 10 minutes on four cores and about 5 GB of disk.

```sh
ls games/*.json > all && split -n r/4 -d -a 1 all list
for s in 0 1 2 3; do bin/nnx agent.json d/p$s 250 $(cat list$s) && bin/nny agent.json d/p$s & done; wait
bin/nnv agent.json games/*.json > d/mat.jsonl
```

Labels, about two core-hours, then the judge positions:

```sh
python $T/score_moves.py 1 d/label.jsonl d/label1.out 30 4
python $T/pick_second_pass.py
python $T/score_moves.py 2 d/lab2c.jsonl d/lab2.out 30 4
python $T/merge_labels.py
for k in 0 1 2; do python $T/score_moves.py $k d/judge.jsonl d/judge$k.out 60 4; done
```

Train, export for the engine, and judge:

```sh
python $T/train.py av_ids labels=label2 epochs=20
python $T/train.py av_approx labels=label2 approx=1 epochs=20
python $T/export.py av_approx
python $T/points_lost.py judge2 av_ids av_approx
```

| Model | Arguments to `train.py` |
|---|---|
| `mlp_ids`, `mlp_approx`, `mlp_ids_cheap` | `epochs=3`, plus `approx=1` or `after=0` |
| `mlp_after`, `lin_after`, `lin_cheap` | `epochs=3`, plus `ids=0 squares=0`, `linear=1`, or `linear=1 after=0` |
| `cnn`, `ray`, `vit` | `epochs=3 layers=3`, plus `board=cnn d=32`, `board=ray d=32` or `board=vit d=16` |
| `mlp_ids_g21`, `_g42`, `_g84` | `games=21 epochs=6`, `games=42 epochs=5`, `games=84 epochs=4` |
| `av_cheap`, `av_noids`, `av_lin` | `labels=label2 epochs=20`, plus `after=0`, `ids=0 squares=0` or `linear=1` |
| `av_ids_1k`, `av_ids_2k` | `labels=label2`, plus `npos=1000 epochs=40` or `npos=2000 epochs=30` |
| `av1_ids`, `im4k_ids` | `labels=label1 epochs=20`, or `labels=label2 hard=1 epochs=20` (played moves in the same positions) |
| `av_ft`, `av_ft_cnn`, `av_ft_vit` | `labels=label2 lr=0.0005 epochs=10 init=mlp_ids`, or `init=cnn` or `vit` with that model's arguments |

Value models: `python $T/value.py base`, `dense`, `nnue`, `cnn` or `nnue 42`, then `python $T/value_ablation.py 1`. For the capture-search rows,
first write `out/quiescence.jsonl` with `bin/nnq agent.json d/pS games 1` for each shard S.

## Matches

Side `a` is the experiment and side `b` the capped search. Results are one JSON line a game.

```sh
C="d/starts.jsonl agent.json agent.json sel=1 selk=30 stg=1 fut=16 fc=16 depth=12 maxply=400"
bin/duel $C pairs=20 a.net=out/av_approx.json a.polk=10 a.polh=10 a.polr=30 a.pold=2 a.nl=45000 b.nl=45000 > m/avh_n45.0.jsonl
bin/duel $C pairs=20 a.net=out/av_approx.json a.mcts=1 a.mm=1.0 a.w=32 a.c=0.5 a.ms=400 b.ms=400 > m/mctsmm400.0.jsonl
python $T/match_score.py avh_n45 mctsmm400
```

| Switch | Meaning |
|---|---|
| `polk`, `polr` | Moves kept by the network inside the tree and at the root |
| `pold` | Least remaining depth at which the network chooses |
| `polh` | Killer and history moves kept as well |
| `nl`, `ms` | Node or time limit a move. With `nl`, network time is free |
| `mcts`, `mm`, `w`, `c` | Tree search, best-line share of the backup, moves kept a position, exploration |
| `shard`, `shards` | Split a match across processes |

## Limits

- `setup.sh` was run from start to finish. Its tools gave the same two-ply labels on five positions and the same network scores on 40 as the originals.
- After the experiments, the Python was reformatted, scripts were renamed and paths changed. `value_ablation.py` and `threat_targets.py` ran in this form. The others passed lint only.
- `duel` does not save moves. `points_lost_three_ply.py` needs candidate lists from `judge_candidates.py`.
