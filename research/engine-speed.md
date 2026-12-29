# Engine speed: where it stands

Most of the big savings are in. Check this page before trying a speed idea: many
were measured and dropped. The [dated log](../benchmarks/engine_speed_history/README.md)
has the details behind every line below that has no link of its own.

## In the engine now

| Change | Measured effect |
|---|---|
| Candidate squares, occupancy masks and cached royal squares (September) | 33% less time than the engine before them |
| [NNUE row and move-delta caches, shared rows, AVX-VNNI](../benchmarks/nnue_followup/COMPREHENSIVE.md) (October) | 1.4–2.0× faster on consecutive positions of a game |
| [Line words, a cheaper promotion gate, mimalloc](../benchmarks/line_occupancy_20261224/README.md) (December) | 26% less CPU time |
| Capture targets and promoters tracked on the board, then fewer repeated royal checks (December) | 8–9% less CPU time, then 3% more; 6% in portable builds |
| PGO release builds (`deploy/build_pgo.sh`) | 6–7% less time for networks, 11–13% for handcrafted agents |

Each effect was measured against the engine of its time, so do not multiply them.

## Tried and dropped

- **Allocation:** undo pools, reused target buffers and jemalloc.
- **Layout:** walking piece slots directly, a flat from/to history table and a
  mask for quiet two-step moves were level or saved at most 0.5%.
- **Caches:** dropping the root attack, root target or attack memo caches made
  search slower or left it level.
- **NNUE:** lazy evaluation, an evaluation cache and lazy accumulator updates
  can save too little. Trained first layers have under 1% zero inputs, so sparse
  kernels do not help.
- **Memory:** handcrafted search is limited by computation, not by cache misses.

## Worth trying

- **Reuse attack answers between sibling nodes.** The children of a node ask the
  same questions about the same large pieces. An answer stays valid unless a changed
  square touches that piece's candidate region. Estimated 5–10%, not measured.
- **A narrower network, or the pairwise-product layer.** Width sets the cost of an
  NNUE agent, but only games can show whether a smaller network is stronger.

## Measuring

Use `src/bin/search_speed.rs` or `examples/nnue_speed_check.rs`. Run the old and new
builds in turn on the same positions. For a change that should not affect play, also
require identical moves, scores and node counts. A change that alters the search tree
needs games.
