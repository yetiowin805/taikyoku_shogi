# Search throughput on December 19, 2026

Native release throughput rose **29.1% at depth 2** and **10.8% at depth 3** on ten held-out tournament positions. At depth 2 the builds searched the same 4,777,640 nodes in 26.86 and 20.80 seconds, respectively. That is 22.6% less search time. The portable build gained 25.5% at depth 2.

A is main `23a0f922bd9d2dea5eacb5b93be9305e353f0181`. B uses the production code in `601135a76626f9dda4c1a8ac367dc531d8af397a`. The measured sources differ from that commit only by the absence of the `#[cfg(test)]` module in `src/board/search_cache.rs`.

## Fixed work

All **864 measured pairs** below matched on the complete chosen route, score, static evaluation, node and quiescence counts, completed depth and ordered root lines. Both builds finished the requested depth and chose legal moves. Each searched 17,272,096 nodes including 6,414,770 quiescence nodes. B was faster in 817 pairs. This count excludes warmups, controls and component comparisons. Some runs share positions.

| Run | Work per build | Pairs | A nodes/s | B nodes/s | Change | 95% interval | B faster |
|---|---|---:|---:|---:|---:|---:|---:|
| `native2` | 10 roots × 8 models × 4 passes | 320 | 177,884 | 229,697 | +29.1% | +17.7% to +51.7% | 319 |
| `portable` | 10 roots × 8 models × 2 passes at depth 2 | 160 | 164,623 | 206,525 | +25.5% | +14.7% to +46.4% | 158 |
| `native3` | 10 roots × 4 models × 2 passes | 80 | 129,463 | 143,493 | +10.8% | +5.9% to +23.1% | 79 |
| `native1` | 10 roots × 8 models × 2 passes | 160 | 115,639 | 120,262 | +4.0% | +2.7% to +12.2% | 118 |
| `seq` | 6 games × 6 turns × 2 models × 2 passes at depth 2 | 144 | 245,474 | 336,798 | +37.2% | +25.3% to +67.8% | 143 |

The number in each native run name gives the depth. The sequence run also used the native build. Models 0–3 and 5–8 form the eight-model set. Depth 3 used 0, 6, 7 and 8. The sequence used 6 and 7.

Each row uses total nodes divided by the total wall time inside search. Across the same native depth-2 cases, total process CPU throughput went from 178,386 to 230,518 nodes/s (+29.2%). A separate 60-pair control used the native A binary on both sides, ten roots, models 0, 6 and 7, and two repetitions at depth 2. It measured 165,460 vs 165,038 nodes/s (−0.3%, interval −1.7% to +0.8%).

The long searches matter. At native depth 3, slot 9227 at ply 713 accounted for 51% of A's elapsed time and gained only 3.4%. The other nine roots gained 16.1–30.0% each after combining models and repetitions. Giving every pair equal weight instead yields a geometric mean speedup of 25.1%. The aggregate above includes all 29.36 baseline seconds for that position.

### Native depth 2 by evaluator and policy

All rows use ten positions and four repetitions (40 pairs each). The model indices correspond to [inputs.json](inputs.json). The final three models apply only the two search settings recorded in that file to older networks. They exercise policies from [the v6 selection](../v6_search_20261109/selection.json). The runs used locally available v3 and v4.5 networks. The v6 and v7 weights were unavailable.

| ID | Evaluator and search policy | A nodes/s | B nodes/s | Change | 95% interval |
|---:|---|---:|---:|---:|---:|
| 0 | W256 v3 | 187,584 | 260,842 | +39.1% | +18.5% to +81.1% |
| 1 | W384 v4.5 | 198,374 | 264,081 | +33.1% | +13.2% to +74.2% |
| 2 | W512 v3 | 173,057 | 240,207 | +38.8% | +18.6% to +84.9% |
| 3 | W1536 v3 | 140,393 | 174,530 | +24.3% | +12.3% to +50.3% |
| 5 | Classical AB seed | 232,607 | 327,516 | +40.8% | +24.0% to +52.2% |
| 6 | W256 v3 + HLFS_G3PR | 136,490 | 176,007 | +29.0% | +17.3% to +66.2% |
| 7 | W384 v4.5 + HLF_G3ATK | 178,816 | 223,724 | +25.1% | +16.3% to +51.2% |
| 8 | W512 v3 + HLF_G3PVSPV | 170,044 | 204,731 | +20.4% | +15.2% to +52.2% |

### One-second clocks

With a 1,000 ms budget with a depth ceiling of 32, aggregate throughput rose from **170,949 to 201,091 nodes/s** (+17.6%, interval +12.3% to +23.3%). Models 6 and 7 each searched ten roots twice, in reversed pair order on the second pass. B had higher throughput in all 40 pairs.

The engine may decline to start a new iteration. A searched 5,715,111 nodes in 33.43 s and B searched 6,442,165 in 32.04 s. The timeout flag was set on 24 and 23 requests respectively. All choices were legal. B completed one extra depth on both visits to slot 9285 with model 7. The other 38 pairs completed the same depth. Different moves occurred on both visits to slot 9199 with model 6. Equal clocks can produce different trees and moves. These data do not measure playing strength.

### Tournament game process

The production `tournament-game` child played from six saved starts in three source games. Each build played two repetitions at depth 2 per start with a move-number cap of 64. Two-leg moves can count twice toward that cap. W512 v3 faced W384 v4.5, W512 v4.5 and W1536 v3 in both color assignments. The second repetition reversed process order.

Across the 12 runs per build, elapsed time summed from process start to exit fell from **38.59 to 32.30 s** (16.3% less). B was faster in 12 of 12 pairs. Summed CPU time fell from 38.49 to 32.18 s. Grouped by source game, wall-time reductions ranged from 13.0% to 18.4%. This includes startup, loading, play and writing the result. The harness compared all 740 moves per build, excluding iteration timings, and checked results and abort reasons. Every paired record matched.

The first four seconds of the worker run overlapped a release test on other CPUs. The host was otherwise shared, and there were only three independent source games.

## What changed

The original root sort scanned the previously scored moves for both operands at each comparison. Full route equality makes this particularly expensive at wide roots. Recording each route's first score once and sorting stably by cached keys retains duplicate, tie and previous-best behavior.

The NNUE feature cache now lets eight keys share each set within the existing 16,384 rows. The accumulator rechecks full keys before applying prepared rows, even when another row displaced one during a single move. Movement metadata and sibling threat lists avoid repeated capability and army scans. The geometric filter and post-move attack tests still run per move.

The working board can reuse root targets and attacks only when the recorded board reads still match. Attack probes also account for candidate origins and global attackers in both positions. Changes to blockers, captures, promoted pieces and undos update the difference mask. Each search pays for a root copy and 6,480 entry headers (about 101 KiB on this build, from 16 bytes each), plus read masks and results as needed. Clones drop the cache. Short searches can lose time to setup and individual cases can regress.

### Component checks

- **Root order alone.** Portable main vs `12cd2c3e8c7a5cc6bd0320e301f472f46a6108da`, six tuning positions, models 0, 1 and 5, four repetitions at depth 2. Across 72 matched pairs the rate per CPU second rose from 110,237 to 121,042 nodes (+9.8%, interval +5.2% to +14.2%). This early screen overlapped other work on the host, so CPU time is more useful here than elapsed time.
- **Other experiments.** During tuning, expanding the NNUE row sets beat direct mapping and the smaller sets on the development sample. A separate neural-score cache gave mixed width-specific results. A change to SIMD call boundaries and a broader move-delta cache on top of eight-way rows showed little benefit. Those variants were dropped. Component comparisons use different builds and workloads. Their gains cannot be added.

### How much the board cache adds

I also compared the final engine with its immediate parent, `8f2deb7b861a09080a0f056a05e74fa90fb4570d`, which already contains the other optimizations. Both arms used native release builds with ten held-out roots and two repetitions. These observations use the same inputs as above and are excluded from the 864 pairs.

| Run | Models | Pairs | Without cache nodes/s | With cache nodes/s | Change | 95% interval | With cache faster |
|---|---|---:|---:|---:|---:|---:|---:|
| `geometry` | 8 at depth 2 | 160 | 218,595 | 225,344 | +3.1% | −2.5% to +11.2% | 111 |
| `geom3` | 4 at depth 3 | 80 | 141,033 | 139,765 | −0.9% | −4.8% to +9.2% | 58 |
| `geoclock` | 2 with 1 s clocks | 40 | 200,146 | 207,619 | +3.7% | +1.1% to +6.5% | 26 |

All 240 fixed-depth pairs in this comparison matched on search signatures. The clocked comparison returned legal moves in all cases and the same choice in 38 of 40 pairs. The depth-2 and depth-3 intervals include zero. At depth 3 the cache lowered throughput by 5.6% on slot 9227, which took half of the uncached time. I kept the cache in a separate commit because it helped most fixed-depth requests and improved aggregate throughput on the one-second workload. Its value depends on the position mix and search budget.

### Remaining costs

A 1 ms process CPU sampler on the portable benchmark server helped locate the root-sort cost. On the six tuning positions with models 0 and 1 at depth 2, stable quicksort accounted for 9.6% of 2,797 baseline samples and 0.7% of 2,124 candidate samples. The candidate's largest remaining symbols were NNUE residual evaluation (12.4%) and making search moves (9.2%). Sampling included the server's post-search checks, and inlining affects attribution. The timed runs used no sampler.

## Method and reproduction

- Linux 6.8 x86-64, Intel Core i7-1255U, Rust 1.92.0, repository release profile with ThinLTO and one codegen unit. Each benchmark process was pinned to logical CPU 2. The host was shared and its clock frequency was unmanaged. Native builds used `RUSTFLAGS="-C target-cpu=native"`. Portable builds used the default target.
- The six tuning positions are the first turns from [the earlier player-cache workload](../player_cache_20261119/inputs.json). The ten other games came from `recent-15plus5-through-9342`. Before comparing implementations, I selected alternating files in name order and sampled increasing fractions of their games. The roots span plies 35–1,204, with 219–604 pieces and 537–1,516 legal moves. The sequence run uses each of the first six held-out roots and its next five recorded plies, in order.
- Each run started two persistent copies of [nnue_tournament_bench](../../examples/nnue_tournament_bench.rs). The server reuses a player per model and side. It times only `player.search` with a monotonic clock and process CPU counters. Replay, model loading, output and the legal-move check are outside this timer. The engine's node count includes quiescence nodes. No extra nodes are added for quiescence.
- Each model ran two depth-2 warmups per build. Each pair ran serially with the first build reversed on alternate repetitions. The case order was shuffled with Python's `Random(143)` each pass except for the chronological sequence. The CSV files preserve the actual order. Signatures use the benchmark server's SHA-256 digest. Fixed-depth signatures matched even on warmups.
- Intervals use 10,000 paired bootstrap samples of source games drawn with replacement, keeping all turns, models and repetitions for each sampled game. The statistic is the change in aggregate throughput, recomputed per sample. Games were sorted by slot and Python's `Random(19122026)` was reset for each interval. The endpoints are the linearly interpolated 2.5th and 97.5th percentiles. The small samples describe sensitivity to these games on this host.

Build in separate checkouts at the revisions above. Keep separate target directories or save a copy of each executable.

```sh
cargo build --locked --release --example nnue_tournament_bench --bin taikyoku_shogi
RUSTFLAGS="-C target-cpu=native" cargo build --locked --release --example nnue_tournament_bench --bin taikyoku_shogi
```

[inputs.json](inputs.json) identifies the local game records and checkpoint files by relative path and SHA-256. The raw archives and network files are external to Git. For each overlay copy the indicated base descriptor, update only the listed keys in `search_defaults` and keep its referenced network beside it. Model 4 is used in the game process workload only.

[search.csv](search.csv) contains the fixed-depth requests in execution order, including the `control`, `r-root`, `geometry` and `geom3` runs. Node counts and signatures are shared by both arms. [clock.csv](clock.csv) records both sides of each timed pair. For `geometry`, `geom3` and `geoclock`, arm A is the immediate parent. In `r-root`, arm B includes only the root-order change. Both control arms use main. To replay a run, start each server with a JSON corpus of `models` (name, path) and `positions` (name, game, ply). The position name combines the slot and zero-based ply, such as `slot9087-35`. Send each row's model, position index, depth and optional budget in milliseconds as one JSON line to both processes, starting with the arm in `first`. For example, the first held-out root with model 0 at depth 2 uses `{"model":0,"position":0,"depth":2}`. Keep rows with `rep = -1` for warmup and omit them from summaries.

Reproduce [worker.csv](worker.csv) with the native game binaries from the two revisions. In this existing harness `--owned` supplies B. The snapshots and the model identifiers come from that harness's own manifest.

```sh
python3 benchmarks/player_cache_20261119/game_worker.py --repo "$PWD" --assets "$ASSETS" \
  --cpu 2 --limit 64 --out worker.jsonl --stock "$BASE_GAME" --owned "$CANDIDATE_GAME"
```
