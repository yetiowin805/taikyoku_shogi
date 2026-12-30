# Line occupancy and promotion gate, December 24, 2026

Fixed-depth searches take **26% less CPU time** (about 1.36× the nodes per second) and
return the same moves, scores and node counts.

Baseline: `97ecb5dfe708379b061d144e275d4782f7cfe714`, which is main `de2571b` with the open refactors #281, #282, #283, #286,
#288, #289, #290 and #294 merged. Candidate: `1c3870f1b2bc393bac18195f143bc9e0c447f794`. The measured binary also contained one
compile-time switch that was off and has since been deleted.

## Fixed work

Native builds, one pinned CPU of a shared 4-vCPU Xeon 2.80 GHz container, rustc 1.97.0.
Six positions from `benchmarks/non_search_speed_20261102/positions` and four models give 24
cases at depth 2 and 8 at depth 3. Builds ran interleaved in six passes. Each case uses its
fastest pass. Ratios are candidate CPU time over baseline, as geometric means over cases.
Intervals are 95% bootstraps over cases and passes.

| Build | Ratio | 95% interval | Seed AB | W512 HLF | W256 HLF_G3ATK | W512 HLFS_G3PR |
|---|---:|---:|---:|---:|---:|---:|
| Baseline again (control) | 1.000 | 0.997–1.004 | 1.005 | 0.999 | 1.000 | 0.997 |
| Candidate, system allocator | 0.787 | 0.765–0.810 | 0.750 | 0.828 | 0.784 | 0.782 |
| **Candidate** | **0.736** | **0.718–0.754** | **0.732** | **0.748** | **0.724** | **0.741** |

All 192 case-passes matched on the full search signature.

Cumulative ratio after each step, from separate runs of the same cases:

| Step | Ratio |
|---|---:|
| Line attacks and word hashing | 0.93 |
| Direction-aware promotion reach | 0.82 |
| Loud-promoter squares and turning slides | 0.78 |
| mimalloc | 0.74 |

## Whole games

Four self-play games with `models/ab-seed.json` at depth 2 from generated starts
(`pool generate --count 4 --seed-base 7`, `worker run --seed 5`), four processes at a time.

| Start | Moves | Baseline CPU s | Candidate CPU s |
|---|---:|---:|---:|
| 0 | 1007 | 163.4 | 120.7 |
| 1 | 1105 | 126.2 | 91.1 |
| 2 | 715 | 128.5 | 89.2 |
| 3 | 1541 | 160.5 | 113.4 |
| Total | 4368 | 578.6 | 414.4 (−28.4%) |

Every saved field except timings and game IDs matched. Peak memory rose from about 42 MB to 59 MB.

## Tried and not kept

- **Skipping evasions that cannot block a slider, with an order-preserving unmake:** 0.7% faster,
  within noise. It also changes the order of equal moves, so 44 of 64 case-passes differed.
- **Dropping the cached root attacks:** 1–2% slower or level across runs.
- **Dropping the cached root targets:** several percent slower.
- **Dropping the attack memo:** level or slightly slower.
- **jemalloc:** faster than the system allocator, slower than mimalloc.

## Limits

- The W256 and W512 networks have **random weights**, because trained ones are not in git. Their
  inference cost is realistic, their search trees are not. Repeat with real networks.
- Six positions and one shared host. No timed games, portable build, W1536 or PGO build was measured.
- No playing strength was measured. Timed agents should search more nodes in the same time.
