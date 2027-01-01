# Policy v7 research kit

[Preliminary tournament update](update/README.md) adds later games, the live Lab390Q configuration and replay examples. The original snapshot below remains available without flags.

Use the [coordinated research brief](BRIEF.md) for questions, prior evidence and deliverables. This is a frozen offline sample. It needs neither the tournament server nor its credentials. The [earlier kit](../policy_four_20261231/README.md) supplies the shared decoder and two published policy networks. Keep both directories in the same checkout.

**Snapshot** · 1 January 2027 at 19:19 UTC · 22,683 finished tournament games · 871 entrants · source `1e4c14e` (#396).

## Get a position or a model

From the repository root, use Python 3.10+ with the standard library. No network or engine build is needed to read the data.

```sh
kit=benchmarks/policy_seven_20270101
work=$(mktemp -d)
(cd "$kit" && sha256sum -c SHA256SUMS)
python3 "$kit/kit.py" index > "$work/index.json"
python3 "$kit/kit.py" list
python3 "$kit/kit.py" panel study > "$work/positions.jsonl"
python3 "$kit/kit.py" replay 22090 > "$work/game.json"
python3 "$kit/kit.py" events 22090 > "$work/events.json"
```

For fresh searches, reuse the public 6Cm evaluator or download it once. The helper verifies its SHA-256, reattaches Full50-1 and Exact50-0 from the earlier kit and restores the two phase tables where used. Keep the cache and the network in place while using the models. The phase tables are the early/late arrays from [the table study](../eval_direction_20261230/README.md), saved here to avoid rebuilding them on a different sample. Agents with `phase_table.net = 0` bypass NNUE in evaluation even though the checkpoint still references its file.

```sh
assets=https://github.com/yetiowin805/taikyoku_shogi/releases/download
curl -fL "$assets/policy-v1-lab-20261228/6Cm.nnue" -o "$work/6Cm.nnue"
python3 "$kit/kit.py" model pol6_FERTM_ReadyS12 "$work/6Cm.nnue" "$work" > "$work/leader.json"
python3 "$kit/kit.py" model pol7_BED_Ready_Lab390 "$work/6Cm.nnue" "$work" > "$work/combo.json"
python3 "$kit/kit.py" model pol7_BED_Ready_Lab390 "$work/6Cm.nnue" "$work" --safe > "$work/safe.json"
```

On a suitable research machine, use existing compatible binaries or build once. One thread per search. Ply 120 requests the decision **before** the 120th recorded move. The last two arguments are maximum depth and milliseconds. The analyzer emits iteration records. Check completed depth before comparing.

```sh
cargo build --release --locked -j1 --bin tactical_replay --bin analyze_position
target/release/tactical_replay "$work/game.json" 120 > "$work/replay.jsonl"
for m in leader combo safe; do
    target/release/analyze_position "$work/game.json" 120 "$work/$m.json" 3 5000
done
```

[Game analysis](../../src/bin/analyze_position.rs) restores game history. It starts a fresh search. It does not restore the original transposition table, clock policy, machine speed or binary. Production used a pinned engine with ports and profile-guided optimization. Record the source and clock used in new tests. [Tactical replay](../../src/bin/tactical_replay.rs) reports seed material, which differs from the live evaluation.

## What is in the sample?

- **896 complete games, 569,219 plies.** Every finished game involving policy_v5.1, v6 or v7 absent from the earlier kit. The kits together contain 1,457 distinct records. Here 433 involve v5.1, 615 involve v6, 7 involve v7. Counts overlap. Six of the seven v7 games are internal. Use v7 settings to run experiments. Its initial record cannot establish playing strength.
- **445 complete pairs and six single legs** in this sample, 336 unordered matchups. All games used 60 seconds plus 1 second per move. There are 666 standard and 230 lightly shuffled starts, 429 Black wins, 389 White wins and 78 draws. Use the stored initial position for each game.
- **23 rating components** at extraction, with 846 agents in the largest. The overall fit includes earlier games at both clocks and a shared Black adjustment. Do not compare disconnected groups as if their relative strength were measured. These are post-game ratings, unsuitable as predictive features for the same results. Use the actual opponents, sides and scheduler reasons to describe imbalances.
- **Four builds.** The engine hash prefixes are `01b524e1` (239 games), `442c13cc` (85), `126b5d55` (563, #380) and `bbbb8e0d` (9, v7 rollout). Use the hashes for speed comparisons. Slot ordering alone can misclassify games that crossed a rollout.
- **47 live models.** All 21 v6 and 22 v7 entrants plus their four upstream parents. `--safe` creates an additional offline arm with a fresh name and weight seed. Its settings reproduce the safe-promotions intervention from [#397](https://github.com/yetiowin805/taikyoku_shogi/pull/397). It was absent from this snapshot.

## Reading and splitting

Import this directory's `kit.py` as a module. The [previous data dictionary](../policy_four_20261231/README.md#sample-and-data-dictionary) describes the common record and event formats.

- `index()` gives metadata, ratings keyed by agent ID with `r`, `component` and optional generation labels, and a list of games. A missing legacy generation label is unknown. The index uses `pair` for the smaller scheduled slot number, `engine` and `white_engine` for the two hashes and `reason` for scheduling. Player IDs live in metadata. Host paths, timestamps and binary bundles are omitted.
- `games(split=None, slot=None)` streams metadata and a replayable record. Scores are Black-positive. Static eval is pre-move, search eval is for the chosen line. Separate terminal scores (absolute value at least 500,000). Coordinates are zero-based. Index decisions by **one-based position in the moves array**. A two-step move can advance the stored move number by two. Iteration times are in microseconds, move times and clocks in milliseconds. Rejected alternatives and search trees must be measured afresh.
- `events(...)` returns matching metadata and a trajectory of moving pieces, routes, survival and all removals including friendly casualties. Piece type is before the move. A UID is the piece's starting square in that game and survives promotion. Stream once for bulk analysis. Slot lookup scans from the beginning.
- `settings()` returns portable model parameters with paths and shared networks stripped. `model(name, network, directory, safe=False)` accepts two pathlib paths and restores a usable checkpoint. See the [v6](../../deploy/policy_v6_agents.py) and [v7](../../deploy/policy_v7_agents.py) builders.
- **Study 700, holdout 187, examples 9.** Unordered matchups stay together, including across kits. Prior assignments carry over. New matchups use SHA-256 of the two sorted names joined by a pipe, with remainder zero modulo four held out. The matchups containing 22013, 22127, 22533 and 22768 are examples only. They illustrate a royal attack, a missed escape, an exposed royal and an opening repetition. Avoid tuning on them.
- `panel(split)` applies the earlier pair-based offsets in six windows starting at plies 15, 75, 135, 235, 405 and 605. This yields 3,394 study and 892 holdout decisions. Later windows select for long games. Avoid weighting a 3,000-ply game as if it were many independent wins. Repeated openings can also cross matchups. Deduplicate shared positions and reserve fresh openings or families for confirmation when feasible.

Each original starting position, seed, move, score, iteration timing, clock and result was compared with its decoded record. Every decoded game passed tactical replay. All 47 restored checkpoints matched the tournament models after normalizing file locations. Checksums cover the six compressed artifacts.
