# Two questions for the next policy experiments

30 December 2026 · Start from `b8908ba` or its descendants. Both investigations work offline. Pick either one. Keep experiments on the current movement rules and outside the live tournament.

1. [Can a selective tree search buy better decisions with the same second?](search.md) Use the existing evaluation and policy. Look for an improvement that survives beyond the smallest budget.
2. [What would actually justify retraining the evaluator?](value.md) Separate piece prices, long-term positional signals and short tactical corrections. Decide whether we need new material, a residual NNUE, a cheaper feature, or none of these.

Both can start now. The 50k job is for **ranking moves**. A better ranking might help either search, but it is a separate variable. Keep those networks out of the initial comparisons. The [#361 giveaway experiments](https://github.com/yetiowin805/taikyoku_shogi/pull/362) have their own tournament cohort and no results in this sample.

## Start here

From the repository root with Python 3.10 or newer, no packages required.

```sh
kit=benchmarks/policy_next_20261230/kit.py
work=$(mktemp -d)
python3 "$kit" index > "$work/index.json"
python3 "$kit" panel study > "$work/study.jsonl"
python3 "$kit" replay 20995 > "$work/game.json"
```

For a live-strength control, use the already public [6Cm evaluator](https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue) (about 116 MiB). The helper checks its SHA-256 against the checkpoint. It combines that file with the [frozen parent and policy networks](../policy_v2_20261228/) via the [existing offline helper](../search_control_20261229/lab.py).

```sh
assets=https://github.com/yetiowin805/taikyoku_shogi/releases/download
curl -fL "$assets/policy-v1-lab-20261228/6Cm.nnue" -o "$work/6Cm.nnue"
python3 "$kit" model Reply20H "$work/6Cm.nnue" --control NQF > "$work/reply.json"
python3 "$kit" model Reply20H "$work/6Cm.nnue" > "$work/original.json"
python3 "$kit" model parent "$work/6Cm.nnue" > "$work/v10.json"
cargo build --release --locked --bin analyze_position
target/release/analyze_position "$work/game.json" 239 "$work/reply.json" 2 5000
```

This analyzes the board **before** Black's turn 239 in slot 20995. The smoke run returned `23,24-23,25+`, depth 2, 5,076 nodes, +211 for Black. The engine is searching afresh. The original players used different settings and had search history. Avoid treating exact timings or replaying a position cold as a reconstruction of a live search.

All sixteen v3 checkpoints reconstructed identically to their tournament JSON after resolving the evaluator path. Recipes are `Top10X`, `Top10H`, `Reply20H`, `Full60H`. Omit the control for their v1/v2 originals. The [four controls](../../src/search/policy_v3.rs) are `NQ`, `NN`, `RF` and `NQF`. Start with Reply20H_NQF, Top10X_NQF and Top10H_NQ to match the giveaway trials. They use the same 6CmW10 evaluation. Use `parent` for a conventional v10 control. The older lab's pinned engine predates the movement fixes. Port useful instrumentation onto the current engine.

## Data and split

- [Index](index.json.xz) contains the 775 entrant ratings when the tournament had 21,027 completed games at 22:10 UTC. It lists the 698 completed `piece_rules351` 1+1 games found in slots 20200 onward (first 20420, last 21120). Missing slots and unfinished games receive no results. Elo is a **post-game snapshot**. Using it to predict the outcomes here leaks information.
- [Full games](games.jsonl.xz) contains 166 JSON records, 122,767 turns, 83 complete color-reversed pairs and 68 distinct matchups. The sample includes 24 v3 vs v3 pairs, 36 v3 vs other pairs, 20 other pairs with policy entrants and all three earlier-only pairs. Within each stratum complete pairs containing a named example below came first, then pairs sorted by SHA-256 of the compact JSON array of slot IDs in scheduler order. No win, length or score filter. Treat the examples separately.
- Every unordered agent matchup stays in one split, including repeats. All matchups touching the nine selected example slots are in `example` (22 games). For the rest, the SHA-256 of the sorted two-name compact JSON array modulo four assigns zero to `holdout` (36 games), otherwise `study` (108). The same agent may appear in both. For claims about new styles, hold out entire families separately. The adaptive schedule oversamples leaders and specific rematches.
- `panel study` prints 285 positions. For each game it proposes one turn in each of 20–59, 160–199 and 520–559 using a deterministic offset from the slot and window start. It skips turns beyond the game. `panel holdout` has 93 positions and `panel example` has 58. Later windows are conditional on survival. Use the index's `replay` flag to find slots with full records, or import `kit.games()` to stream them.
- Replay records preserve starts, moves, results, clocks, search depths and timings. Agent IDs replace machine paths. Use the **one-based move array index**. A multi-leg turn can advance `move_number` twice. Preserve route, captures and promotion. `eval` is the searched score, `static_eval` is the root evaluation before moving. Both are Black-positive. Clock times are milliseconds and iteration times are microseconds. `selected_depth` can exceed `completed_depth`. A missing field is unknown.

The deliberately selected slots are 20653, 20815, 20859, 20864, 20875, 20920, 20975, 20995 and 21000. Use these to debug and challenge explanations. For example, compare 20995 around turns 217–239 with 20864 around turn 712. Does the proposed method distinguish a valuable promotion or forcing sacrifice from a superficially similar giveaway? Show the reply that changes the verdict.

## What to return

A short report with a recommendation, one or two positions that explain it, the strongest contrary example, reproducible commands and the smallest useful follow-up. Include wall time, sample sizes and uncertainty by game or matchup. A convincing reason to stop is useful. No need to enter agents, schedule games, buy compute or wait for the new labels.
