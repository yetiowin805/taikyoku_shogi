# Four questions for stronger policy play

31 December 2026 · Engine source at `cfa65c7` · Snapshot at 21,742 completed tournament games. Everything needed to mine the games is here. For fresh searches, add the public 6Cm evaluator linked below. No VPS access needed.

Choose one investigation. Each can proceed independently.

1. [Range capturers](generals.md) — Can we predict and improve a general's future activity or prevent infiltration once it exists?
2. [Development and denial](development.md) — Which moves help create, prevent or delay an effective promotion?
3. [Royal attacks](royals.md) — When is a Shitennou worth much more than its price, and how can either player exploit that knowledge?
4. [Quiet threats](quiet.md) — Where does selective search miss preparations or defenses, and which misses are cheap to fix?

## Start with a game

From the repository root, Python 3.10+ with standard library only. Redirect large outputs. For repeated queries, stream once using the functions below.

```sh
kit=benchmarks/policy_four_20261231
work=$(mktemp -d)
python3 "$kit/kit.py" index > "$work/index.json"
python3 "$kit/kit.py" replay 21592 > "$work/game.json"
python3 "$kit/kit.py" events 21592 > "$work/events.json"
python3 "$kit/kit.py" panel study > "$work/panel.jsonl"
python3 "$kit/cases.py" promotion example --slot 21558
```

The pre-move position at ply 870 is White's decision before a Shitennou attack. The original Tengu move allows the sequence that ends at 875. To try both versions, build the two binaries below on a suitable research machine or use existing release binaries. One thread per search. A compatible 6Cm file can be reused. The helper checks its digest.

```sh
assets=https://github.com/yetiowin805/taikyoku_shogi/releases/download
curl -fL "$assets/policy-v1-lab-20261228/6Cm.nnue" -o "$work/6Cm.nnue"
python3 "$kit/kit.py" model 5 "$work/6Cm.nnue" > "$work/parent.json"
python3 "$kit/kit.py" model 5 "$work/6Cm.nnue" --mates > "$work/mates.json"
cargo build -j1 --release --locked --bin tactical_replay --bin analyze_position
target/release/tactical_replay "$work/game.json" 845,870,871 > "$work/positions.jsonl"
for model in parent mates; do
  target/release/analyze_position "$work/game.json" 870 "$work/$model.json" 4 5000
done
```

The final arguments are maximum depth and milliseconds. This fresh search on the tournament build gave `16,10-26,20-29,17` and `16,10-23,17-15,25` respectively at depth 4. Cold start, hash history, machine speed, clock and the live build can change choices. The game contains no stored principal variations, candidate rankings, attack maps or rejected moves. Instrument the engine to measure them.

## Controls and versions

The five frozen ranks all use `pol5_6CmW10_Reply20H_NQF_` followed by the suffix below. The ratings are snapshot estimates, not pre-game strengths. Rank 1 is a useful default. Rank 4 has no exact reranker. Ranks 2 and 3 change where it is used.

| Rank | Suffix | Rating |
|---:|---|---:|
| 1 | Both_ExactDeep | 2685 |
| 2 | Frontier_ExactDeep | 2675 |
| 3 | Frontier_ExactRoot | 2654 |
| 4 | Frontier_Full50 | 2650 |
| 5 | Both_ExactRoot | 2594 |

[Builder](../../deploy/policy_v5_agents.py) · [Policy selection](../../src/search/policy_v1.rs) · [Features](../../src/search/policy_v1/features.rs) · [Search controls](../../src/search/policy_v3.rs) · [Evaluation](../../src/eval/v10.rs)

- These are policy-guided alpha–beta agents sharing walk40_p10 and a 10% residual. The Full50-1 and Exact50-0 move-ranking weights are embedded once in the kit. All five reconstructed checkpoints match the frozen live JSON after normalizing the evaluator path. They share blind spots. Keep an older or substantially different judge where feasible. The [older kit](../policy_next_20261230/README.md) has v10 and policy_v3 controls.
- Both and Frontier refer to the [giveaway checks](../eval_next_steps_20261230/README.md). Full50 uses the retrained policy. ExactRoot reranks at the root and ExactDeep also reranks a shortlist below it. An exact capture feature is not an exact search.
- The [mate switch](../../src/search/jump_mate.rs) from [#369](https://github.com/yetiowin805/taikyoku_shogi/pull/369) defaults off. `--mates` is the same settings change as the corresponding policy_v5.1 M entrant. The original builder called the trials v6. The live generation is **policy_v5.1**.
- [#370](https://github.com/yetiowin805/taikyoku_shogi/pull/370) also tests Tab (phase tables), Temp (tables and tempo), TempM (plus mates), Fix (corrected NNUE) and Half (blend). Those tables are separate from the move-ranking networks and unnecessary for these four projects. This kit has games from those trials but only reconstructs the five v5 controls and their M switches. Do not load table checkpoints on an older engine. The live deployment carries compatible training/record changes on a pinned base, not a byte-identical build of main.

## Sample and data dictionary

All 561 completed games featuring v5 or v5.1 at extraction, including 57 draws, 407,553 plies, 280 complete pairs and one single game. Of these, 550 involve v5 and 11 are early v5.1 games. 365 standard and 196 lightly shuffled starts, all 60 seconds + 1 second per player per move. Selection is adaptive. Neither raw win rates nor the first few v5.1 results estimate a causal effect.

- `kit.index()` has all 828 entrants with available ratings and deviations, leaders, and one row per game. Pair is the lower scheduled slot ID. Agent names and the Black engine hash are in metadata. Games omit host paths, timestamps and build bundles.
- `kit.games(split=None, slot=None)` yields (metadata, GameRecordV2). The decoder restores starting layouts, routes, results, clock, nodes, completed and optional selected depth, iteration timings and scores. Both scores are Black-positive. Static is before moving. Search is for the chosen line. Separate terminal scores (absolute value ≥500,000) from ordinary estimates. Plies are one-based list indices, **not** move_number. Coordinates are zero-based. Preserve intermediate squares and promotion choices.
- `kit.events(...)` yields (metadata, events) in identical order. UID is a piece's original (file, rank) within this slot. A promotion changes type but keeps the UID. Piece type is before moving. Removed includes friendly casualties and their UIDs. Check mover survival separately. Use exact engine rules for attacks, checks and promotion eligibility. The tactical replay binary's seed material is not the live evaluation.
- `kit.panel(split)` samples one ply per reached window starting at 15, 75, 135, 235, 405 and 605, using the pair ID for offsets. Use this for ordinary controls. Later windows condition on survival. `cases.py` instead selects on future events. Its output is suitable for diagnosis, never as pre-move features or population frequencies.
- Study 331, holdout 116, example 114. Discussed examples and their entire opponent matchups are set aside. Remaining unordered matchups were deterministically hashed into study and holdout. The holdout has no top-five head-to-head games. It tests transfer to different matchups. Prior exploratory summaries saw the entire sample, so reserve genuinely fresh starts for confirmation. Keep color reversals together and avoid treating plies as independent observations.

## What to return

Start with a small comparison. Show when a candidate could have changed a real decision, how often comparable positions occur, what it costs, and where it backfires. Include reproducible slots and plies, negative results, and a recommendation for the smallest useful tournament test or a reason to stop. Separate equal-depth diagnostics, equal-time play and material adjudications from real finishes. Use the same clock for competing approaches. For counterfactuals retain the history, turn and clocks when possible and report resets. If learning looks useful, specify the target, the cheapest source of labels, leakage risks and rough compute. These are independent offline investigations. No live deployment, paid jobs or large training runs required.
