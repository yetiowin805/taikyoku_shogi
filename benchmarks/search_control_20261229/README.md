# Where should the next search node go?

We want better decisions at **1 minute + 1 second per move** on a 36×36 board.
A typical search finishes only a few iterations. Sometimes the engine has
hundreds of legal moves and barely gets to apply a neural policy to the first
reply. Which mistakes could we prevent by redistributing the time we already
spend? Is there a cheap way to tell when that would help?

This is independent of the 50k-position policy retraining and the
[conventional evaluation study](../eval_handoff_20261229/README.md).
Use the existing weights. No VPS, new entrants, production changes, or model
training are required. A finding that a simple heuristic beats learning, or
that this is the wrong bottleneck, is welcome.

## Start with an actual disagreement

The following are **fresh offline searches**, not the trees that were played.
Same board from slot 20431, same 6CmW10 evaluation, different selection rules.
Each ran once at depth 4 with a generous 30 s safety limit. Nodes are cumulative
through depth 4, including quiescence. The traced and clean builds agreed on
the move, score and node count at each completed depth in all six runs.

| Turn before move | Legal list at policy selection | Top10H nodes | Reply20H nodes | Same final move? |
|---:|---:|---:|---:|:---|
| 40 | 569 | 539,802 | 283,531 | No |
| 240 | 947 | 129,282 | 277,267 | Yes |
| 501 | 330 | 74,946 | 69,448 | No |

At turn 240 both end at +1295 for Black and both change their top move from
depth 3 to 4. Was the extra work redundant, or useful insurance? At turn 40
the chosen moves share a first leg but one continues. Keep the entire route.
At 501, what would discriminate the two choices? These are examples for
debugging and forming hypotheses, not independent observations of strength.

From this directory, Python 3.10+ and no dependencies or weights:

```sh
python3 lab.py games
python3 lab.py replay 20431 > /tmp/slot20431.json
python3 lab.py probe 240 Reply20H > /tmp/reply.trace
python3 lab.py summarize < /tmp/reply.trace > /tmp/reply.csv
python3 lab.py probe 240 Top10H > /tmp/top.trace
python3 lab.py summarize < /tmp/top.trace > /tmp/top.csv
```

## What to investigate

- **Refutations.** Is a move that crosses beta cheaply predictable from the
  parent move, threats, exchange geometry, or history? Compare to the first
  move, hash move, capture order and killers already available. What fraction
  of the budget even reaches a reply list with room to save work?
- **Depth and width.** Which late moves recover when given a normal search?
  Can policy margins, agreement with other ordering signals or instability
  between iterations identify where to widen or reduce less? Separate a move
  never admitted from one admitted but reduced, cut off or timed out.
- **Transfer.** Does any effect persist outside the opening, on a second base,
  or on positions reached inside the search? In particular, distinguish a
  gain in our own ordering from a gain in anticipating the other side.

These are starting questions. Follow a better lead if you find one. Rank the
most promising mechanisms, give specific counterexamples and say what could
falsify them. Estimate the time or nodes at stake, where the signal is available
before making the decision, and the cheapest informative next test.

**Selection bias is central here.** Many moves could produce a cutoff. Only
the first found is observed, later candidates are censored, and the window
depends on prior work. A cutoff indicates a sufficient reply for that window,
not the uniquely best move or necessarily a tactical blunder. Consider sampling
sibling moves under a common window, forcing a few excluded moves back in, or
using independent deeper checks. A larger search can share the same blind spot.
Compare equal time on clean binaries as well as equal depth. Separate search
cost from scoring cost. Hold out complete pairs when fitting and report the
number of distinct positions and games. Repeated probes of one board are paired
comparisons.

## Relevant controls

Read the [previous policy study](../policy_v2_study_20261229/README.md)
for the opening gain, much weaker late results and prior negative tests.
The [policy code](../../src/search/policy_v1.rs) and
[search loops](../../src/search.rs) are authoritative.

- `parent` uses no policy. Policy v1 `Top10H` uses a fast screen to 30, then
  the full network. Policy v2 reuses those **same full weights** directly
  on eligible moves. Neither is the pending retrain.
- `Full10H` vs `Top10H` helps isolate screening. `Full60H` vs `Full10H`
  changes the root neural quota to 60/20/10 at depths 3/4/5+.
  `Reply20H` vs `Full60H` changes the opponent quota from 10 to 20.
  The two demonstration policies therefore differ in several respects.
- `Root60H` omits interior selection. `ReplyOrder60H` orders opponent moves
  without the policy cut. `FullOrder` orders throughout. Search still has
  other filters. X variants use different backup moves. These are quotas,
  not final list lengths. Protected moves, history and tactical additions,
  duplicate removal, and aspiration retries matter.
- For these neural policies selection begins at **local remaining depth 3**.
  At root depth 3 ordinary direct replies have depth 2. At depth 4 a reduced
  child may still miss selection. Check, verification, transposition hits and
  other early exits also matter. Report how often a proposed rule can fire.

## Reproduce and extend

Start in a disposable checkout of this PR. Build the normal analyzer first.
The optional [patch](trace.patch) is specific to the search sources at
`de8f0d3`. It makes the analyzer verbose and assumes one search per process.
Never install a patched binary for games. The following commands start at the
repository root and leave the original checkout untouched.

```sh
set -eu
work=$(mktemp -d)
git worktree add --detach "$work/repo" HEAD
cd "$work/repo"
lab=benchmarks/search_control_20261229
cargo build --locked --release -j1 --bin analyze_position
cp target/release/analyze_position "$work/clean"
git apply --check "$lab/trace.patch"
git apply "$lab/trace.patch"
cargo build --locked --release -j1 --bin analyze_position
cp target/release/analyze_position "$work/traced"
cd "$lab"
assets=https://github.com/yetiowin805/taikyoku_shogi/releases/download
curl -fL "$assets/policy-v1-lab-20261228/6Cm.nnue" -o "$work/6Cm.nnue"
python3 lab.py model 6CmW10 Reply20H "$work/6Cm.nnue" > "$work/model.json"
python3 lab.py replay 20431 > "$work/game.json"
"$work/clean" "$work/game.json" 240 "$work/model.json" 4 30000
"$work/traced" "$work/game.json" 240 "$work/model.json" 4 30000 2>"$work/run.trace"
python3 lab.py summarize < "$work/run.trace" > "$work/run.csv"
```

Use the PR head as HEAD. The model helper checks the network hash. The same
file serves 6CmP03. For AoW10 use the public
[S3Ao evaluator](https://github.com/yetiowin805/taikyoku_shogi/releases/download/search-lab-20261224/s3ao-p01.nnue).
See [v1 recipes](../../deploy/policy_v1_agents.py) and
[v2 recipes](../../deploy/policy_v2_agents.py) for valid combinations.
Use `parent` in place of the recipe for a control. No private model paths
are needed. The supplied probes used x86-64-v3 release builds. Expect timings
to vary by machine. Tracing and recomputing policy scores for logging cost time.

## Data and conventions

- `games.jsonl.xz` contains 18 complete games (11,367 turns), slots 20421–38,
  nine consecutive reversed-color pairs under piece_rules351. Five pairs
  against earlier generations and four within policy_v2. This is an adaptive
  coverage sample, not a balanced experiment. Agent IDs replace model paths.
  The actual start, rule tag, result, per-turn moves, available scores, nodes,
  iteration timings in microseconds and clocks in milliseconds are retained.
  Use the one-based array position, not move_number, for a turn. A two-leg
  turn advances the old counter twice. Recorded evaluations are Black-positive.
- `probes.jsonl.xz` contains one JSON object per search. The iterations array
  has Black-positive scores. The events array is the same stream as stderr
  lines prefixed with `SC `. The probe command prints iterations to stderr.
  Scores **inside** events are local to the mover at that node. Indices are
  zero-based. Use the depth and event order, not move notation alone, to
  identify each attempt.
- `ranking` gives the second network's sorted move/score pairs before final
  selection, all at the root and up to 20 at an immediate reply. Input size
  precedes eligibility filters. Ranked size follows any initial screen.
  A ranking is not necessarily emitted at each depth or node.
- `root` starts an attempted move with the current window and ordered index.
  `end` gives score, initial reduction, engine verification flag, static
  shortcut flag, abort flag and node deltas. Fail-low/high scores can be
  bounds. Discard aborted work when interpreting values and account for it
  separately when measuring cost. Repeated attempts include retries.
- `list` starts an immediate reply list, potentially a second generation
  stage or re-search. `reply` reports a scored move, its current window,
  reduction, main full-depth retry flag, static shortcut, nodes and cutoff.
  The index is within that list. Gaps can reflect pruning. No list can mean
  a leaf, a hash hit or another early exit. Quiescence replies, recursive
  descendants, and skipped moves are not enumerated. Reply costs are already
  included in root costs. The CSV is a summary per non-aborted root attempt.
- For breadth see [older policy games and labels](../policy_v2_20261228/FULL_RECORDS.md)
  and [13 additional #349 pairs](../eval_handoff_20261229/README.md).
  Use version-aware replay. Historical moves may be illegal under current rules.
