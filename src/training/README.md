# Training pipeline

Local Texel-style loop: generate starts, play games, featurize, fit, then compare agents in Swiss / knockout. Cloud deploy (systemd, VPS) is in [`deploy/README.md`](../../deploy/README.md). History freeze rules are in [`AGENTS.md`](../../AGENTS.md).

```bash
cargo run --            # prints training subcommands at the bottom of usage
```

Agents: `mi`, `random`, `royal`, `ab`. Starts: `opening` | `random` | `light` | a directory of pool JSON.

## Data layout

| Path | Role |
|---|---|
| `data/raw/games` | Played games (`GameRecordV2` JSON) |
| `data/raw/starts` | Start-position pool |
| `data/derived/positions` | Featurized rows (disposable) |
| `data/run/status.json` | Daemon progress |
| `data/run/STOP` | Cooperative daemon stop |

Constants live in [`paths.rs`](paths.rs).

## Typical loop

```bash
cargo run --release -- pool generate --count 128
cargo run --release -- worker daemon --batch 8 --jobs 4 --black ab --white ab --starts data/raw/starts
# SIGTERM / systemctl stop / touch data/run/STOP

cargo run --release -- featurize
cargo run --release -- texel-fit --features data/derived/positions --out models/texel.json
```

Inspect: `cat data/run/status.json`, or `serve` + SSH tunnel → `GET /api/training/status`.

`--time-ms` is a soft AB budget (last completed ID depth). Omit `--depth` → ceiling 8. `--seed-base 0` = per-game OS entropy.

## Subcommands (short)

| Command | Purpose |
|---|---|
| `worker run` / `batch` / `daemon` | One game, N games, or continuous batches |
| `pool generate` | Fischer shuffle + ablations (or `--from-play` legacy midgames) |
| `featurize` | Event-driven sampling into `data/derived/positions` |
| `eval-trace` | Rank interesting eval swings in saved games |
| `texel-fit` | Logistic Texel on featurized rows (default: range two-movers + capturers only) |
| `match` / `tournament` | Head-to-head; RR / Swiss / knockout (`--format`) |
| `scale-sample`, `*-grid` | Write checkpoint grids for Swiss (loud, PST, file-PST, two-mob, top4-mix, hang-q-ab, top11-c2, q-rs, …) |
| `mobility-seed` | Mobility-based init checkpoint |

Knockout is the tournament default (seeded 1v16 until stop). `--init-ratings` copies Glicko r/RD from a prior Swiss `ratings.json` or `state.json`.

Knockout matches start with color-swapped pairs. After ten tied games, sudden
death starts with a seeded random color for the first-listed agent, then follows
the Thue–Morse pattern `B W W B W B B W ...` or its color-reversed counterpart.
Every aligned two-game block swaps colors and reuses its start position. A
decisive sudden-death game still ends the match immediately; four consecutive
draws still favor the agent with the lower match-creation rating. The pattern
does not remove first-move advantage from an individual game or adjust fitted
ratings.

The first color is stored in `sudden_death_first_black`, so restart preserves
the sequence. Old states load without this optional field; a match that already
entered sudden death under the old rule finishes its original alternating
sequence. A coordinator upgrade is required; updating only game-engine binaries
does not change scheduling. Older coordinators can read the state but do not
continue the new Thue–Morse policy.

## Fitted ratings and color advantage

Ratings jointly estimate agent strength and **one shared Black advantage across
all start modes**. A game's expected score is logistic in the strength difference
plus the Black bonus (minus the bonus when the first-listed agent plays White).
Draws contribute half a point. The fit updates from completed results; it does
not need a previously settled rating list.

Only within-SCC results identify finite strength differences and color advantage.
One-way edges retain the existing provisional 100-Elo component embedding. After
embedding, each weakly connected group shifts uniformly so the pooled mean of
the historical entrants in `rating_reference.txt` is 800. The list freezes the
341 entrants on 2026-12-22 outside v3_search, v7.5, v8 and v8_experiments.
Future additions do not join the reference. Each reference entrant counts once,
including retirees. Groups with no references retain their 1500 mean. Historical
results against retired agents remain evidence. Rating JSON additionally exposes
`black_advantage_elo`, `color_fit_status`, and `color_fit_games`.

Neither agent strengths nor color advantage have a prior. The Black adjustment
is fixed at zero if all contributing games were won by Black (or all by White),
if no within-SCC games exist, or if a finite identifiable joint color fit cannot
be obtained. `color_fit_status` labels the reason; strengths are then refitted
with color fixed at zero. Ordinary identified fits use the unpenalized likelihood.

Retirement retains its coverage thresholds, rank/gap criteria, and generation
protections. Its model information and start-position-clustered sandwich
calculation include the fitted color parameter and its uncertainty, including
within-SCC evidence from other components. The finite-sample correction uses the
joint model's contributing games and parameter count. These remain empirical Wald
bounds, not anytime-valid guarantees. Results are deterministically aggregated;
input order and swapping the first/second agent labels cannot change the fit.

A coordinator upgrade recalculates ratings, retirements, generation representatives,
and future scheduling under this model. Already committed games and bracket
winners remain unchanged. Engine binaries and time controls are independent.

## Eval / search history

Major eval or search-behavior merges need a `kind: logic` freeze (parent of the merge) via `./deploy/freeze_history.sh`. Weight-only bakes are `kind: weights`. Details: [`AGENTS.md`](../../AGENTS.md).

## Live and order-neutral ratings

Knockout Glicko ratings now update both players when their entire match finishes,
including all tiebreak games. Both updates use the same pre-update opponent
ratings. A serialized per-tree match ledger prevents replay on resume. Old closed
rounds are recognized as already rated; completed matches in still-open rounds
are caught up once on the next coordinator resume. Closing a round only applies
one passive RD update to entrants who did not participate, even if they are
playing in another tree. Play-ins retain the existing combined first-round
inactivity period. Glicko remains the seeding rating and is still order-dependent.

Every state save also writes `order-neutral-ratings.json` and includes its results
in `standings.md`. It fits the shared-color Bradley–Terry model described above
with equal game weights; draws contribute
half a win in each direction. It does not model a separate draw probability,
import prior ratings, weight recent results more, or change bracket seeding.
Ratings use the conventional 400-point logistic scale with the historical reference above.
Different engine revisions under one entrant name are deliberately pooled.

Before fitting, wins create winner-to-loser edges and draws create both edges.
One-way separation can send cross-component strength differences to infinity.
The report retains strongly connected components and directed edges, fits their
internal results jointly with the shared color parameter, and embeds components
provisionally using the existing minimum-shift 100-Elo gaps. Those cross-component
display gaps are not finite MLE differences. Color-specific nonidentifiability
uses the explicitly reported zero fallback described above. See the [BradleyTerryScalable documentation](https://ellakaye.github.io/BradleyTerryScalable/articles/BradleyTerryScalable.html).

The deterministic Newton fit aggregates integer half-points first, verifies
convergence of predicted versus observed score totals, and reports failure rather
than outputting unconverged ratings. These are point estimates, not Glicko RD or
statistical evidence of strength differences. Repeated openings can correlate games.

For a read-only report from an existing run without restarting its coordinator:

```sh
cargo run --release --bin tournament_ratings -- path/to/state.json
```

Installing the live Glicko update behavior requires the tournament coordinator
to resume on the new build. Rolling game-engine updates alone do not replace the
running coordinator; do not edit its live state externally to simulate this.

### Dedicated top-two pairs

`deploy/tourney_analysis.py start|resume --top-two-worker ...` reserves worker 2
(the third configured CPU) for supplemental leader matches. The Rust tournament
CLI also accepts `--top-two-worker`; it requires knockout format and four workers.
Use the adaptive launcher for CPU affinity: CPUs 0–1 play brackets, CPU 2 plays
leader pairs, and CPU 3 remains shared between the analyzer and an idle-analysis
bracket worker. Before a converged order-neutral fit exists, CPU 2 plays brackets.

At each pair boundary in a strongly connected pool, select the highest-rated
active entrant and the most underrepresented opponent. Order opponents by their
completed score against the leader (draws count half): first 100% scorers, with
more games first; then mixed scorers, with higher score percentage first; then
0% scorers, with fewer games first. Higher order-neutral rating breaks ties in
each group. Unplayed opponents follow these groups in rating order, but their
zero coverage gives them selection priority over every played opponent.
Opponent weights are 1 for position 1, 1/2 each for positions 2–3, 1/4 each for
positions 4–7, and so on, normalized over active opponents. Minimize completed
head-to-head games divided by target weight; count both bracket and supplemental
games, with wins, draws, and losses each counting once. The empirical ordering
breaks equal coverage ratios. Counts follow identities when
rankings or the champion change. Pending/running games do not count. Existing
component-bridging selection remains in force until connectivity is established.
Play two opening games
with colors reversed, using the run's depth, clocks, move limits and original
agent bindings. A tied pair ends after two games. Each finished game immediately
enters the order-neutral fit, including teacher promotion decisions that consume
that fit, but never updates Glicko, Elo, passive rating ticks or bracket matches.
Normal bracket games still apply their usual Glicko and inactivity updates.
Rolling executable updates continue to apply at individual game boundaries.

`state.json` stores an auditable `top_two_pairs` ledger with slot IDs, selected
agents, ratings and evidence game count. Resume retries an interrupted game and
finishes its original pair before selecting again. Regular workers cannot claim
these slots. `tourney_status.py` shows the latest pair separately. Resume retains
the launcher setting; a saved pair ledger also keeps the dedicated worker enabled.

Activation requires a coordinator upgrade, not only `update-engine`: that operation
replaces game subprocess binaries but leaves the scheduler running. Do not use
`TOURNEY_STOP` expecting a graceful drain; it aborts in-flight games. Existing live
runs need an explicitly scheduled coordinator restart. Older coordinators do not
understand the ledger and must not resume a run after supplemental slots exist.

### Per-depth timing telemetry

New AB game moves include `iteration_timings`: a list of `{depth, elapsed_us,
completed}` entries. Each measures wall time for that depth's iteration, including
all aspiration-window retries. It excludes root setup before depth 1 and the
post-iteration callback/root reorder. A timed-out or cancelled iteration is stored
with `completed: false`; its duration is a lower bound, not a completed search
cost. Depths never started have no entry. Terminal/probe-only results and legacy
records can have no entries; do not infer missing timings from final depth.

For adjacent completed depths, estimate growth as `next.elapsed_us /
previous.elapsed_us` (exclude zero-duration denominators). Stratify by depth
transition and evaluator family/build, and report medians and upper quantiles.
Keep incomplete next-depth attempts as censored lower bounds: dropping them
would bias estimates down. Telemetry itself does not change admission rules or deadlines; the current
Fischer policy is described below. Move clock records remain the source for total turn time,
including setup and other work outside the iterations.

Rolling workers additionally retain `analysis/game-workers/slot-N.result.iterations.json`
(schema 1), with game ID, seed, engine/model identities, clocks, and per-move
measurements. This file survives older coordinators that strip unknown move fields
when saving the canonical game. It is written atomically at successful game end;
only use it when its game ID matches the completed slot's game record. Interrupted
games do not publish a new timing file. In-flight games retain their admitted build;
new telemetry begins with games admitted after the rolling update.

### Eight-CPU adaptive analysis

Resume the adaptive launcher with `--cpus 0,1,2,3,4,5,6,7 --top-two-worker
--sidecar none`. Run `dual_label_sidecar.py run` separately with its saved
`dual-label-config.json` set to `adaptive_pool: true` and the same eight `cpus`.
The service must have access to all eight CPUs (remove its old CPU-3-only affinity).
Start the analysis manager first while the tournament is stopped: it publishes
backlog demand and waits for the coordinator, so a populated queue receives CPUs
immediately on resume. Once it has seen a live coordinator, coordinator shutdown
also shuts down the pool. The legacy four-CPU setup remains supported.

Worker 0 always plays tournament games; worker 2 always runs the top-two role
(ordinary games before a finite ranking exists). Workers 1 and 3–7 play tournament
games unless analysis needs them. On each game boundary, a flexible worker lends
its CPU when the eligible unfinished-position count exceeds the current number
of analysis reservations, capped at six. The count includes in-flight analysis
positions and excludes failures. With no backlog the split is 7/1/0; a large
backlog produces 1/1/6. Existing games are never interrupted. A position means
its complete paired-teacher analysis, with each teacher result persisted as before.

The allocation lock serializes reservations; independent per-CPU flock leases
prevent overlap across game/analysis processes. Demand expires after 30 seconds
or manager exit, but stale demand never overrides a live CPU lease. The manager
keeps a heartbeat during scans. Unique position assignment and SQLite WAL keep
parallel results resumable. Parent-death guards terminate orphaned search trees.
Teacher changes/backfills wait for current analysis jobs to finish before altering
queued payloads; reservations can be briefly idle while that barrier completes.
Failed positions are visible and excluded from capacity demand. New game scans
run every ten seconds. `dual-label-status.json` lists actual analysis CPUs and
position IDs; launcher status reports reserved versus active capacity separately.

### Revised Fischer iteration budget

For remaining clock T measured at the start of a move, admit the next depth only
if elapsed move time plus three times the previous iteration duration fits within
5 seconds + 1% of T. Retain the existing single-extension rule: once an admitted
depth is predicted to exceed the increment-sized sustainable budget, no further
depth is admitted. The first depth has no preceding duration estimate.

The hard deadline for the entire move is 5 seconds + 10% of T, including setup
and aspiration retries. Both thresholds are capped by the original clock budget
that retains one second. Deadline checks are cooperative,
so expensive indivisible operations can cause overshoot. Fixed-time analysis
searches retain their current policy. Incomplete-depth move selection is unchanged:
use the last completed depth, or the existing partial depth-one fallback if none
completed.

### Dynamic active pool

For order-neutral tournaments, `retired` is a recomputed inactive set, not a
permanent exclusion. After completed games and on resume, retirement is evaluated
independently in **every SCC with at least nine agents**; no majority of the field
is required. Within that SCC, an entrant needs at least **20 completed games**
against **six covered opponents** (each with at least two games). Cross-SCC games
and opponents do not satisfy either coverage threshold. Require eight
rivals with positive lower rating-gap bounds, including three whose bounds exceed
50 Elo. For rival j and candidate i, the bound is
`rating[j] - rating[i] - 1.959963985 * SE(j-i)`. The joint standard error is the
larger of the Bradley–Terry information estimate and a cluster-sandwich estimate,
grouped by unordered pair, start seed and start mode, with finite-sample correction.
These are approximate pointwise bounds, not simultaneous or anytime-valid error
guarantees. The October 2026 preserved-outcome replay selected this rule; its
permanent-first-signal audit was more conservative than this reversible lifecycle.

Entrants in SCCs smaller than nine remain eligible for connectivity repair.
Rival comparisons are restricted to the candidate's own SCC. The report exposes
`minimum_scc_agents` and `eligible_components`; its legacy `core` field identifies
the largest nontrivial SCC for older consumers. All historical results are
retained; ordinary standings still count completed games against all opponents. Reactivation alone
does not change the reference group. No old retirement
is grandfathered past the new evidence requirements. `tournament_ratings STATE`
includes the policy ID, coverage and rival counts, and inactive set for inspection.

After that ordinary retirement calculation, retain the highest-rated registered
entrant from **each generation**, including a previously retired leader. The
four generations are handcrafted, combined v2/v3, combined v4/v4.5/v5, and
combined first- and second-wave search experiments. Search cohorts override the
underlying network version, and both waves share one cohort:
H/L/N/S/T/Q/HL/ST/QFIX are first wave;
HLF/HLFN/HLF_CH/HLF_HR/HLF_QR/HLFS/HLFN_V/FN and the two W384 HLF transfers are
second wave. Width does not create a generation. Other eligible agents remain
active normally; this is a minimum of one representative, not a quota of one.

Legacy roster IDs infer these cohorts in `generations.rs`. An optional entrant
`"generation": "next_training_method"` field overrides inference and supports future
cohorts; labels must be nonempty with no surrounding whitespace. Explicit labels
from the former seven-group scheme (`v2`, `v3`, `v4_v4.5`, `v5`,
`search_wave_1`, `search_wave_2`) normalize to their combined cohort as well.
Admission cannot rebind an existing identity to a different effective generation. Unknown IDs
without metadata still follow ordinary retirement and appear in the report's
`unclassified` list. Label future entrants explicitly rather than assuming a new
version or experiment suffix will be recognized. Old manifests and state files
need no rewrite. The report's `generations` includes sorted membership and the
representative; `retained_by_generation` identifies ordinary retirement candidates
rescued by the rule. Leaders are recomputed on every fit, with lexicographically
smaller IDs winning exact ties. Selection uses the same historical reference
regardless of retirement status. Ratings across disconnected
groups remain provisional and are not directly comparable; once connected, cohort
ranking is invariant to the common rating shift. All historical games
still enter the same equal-weight fit.

The canonical `training_admission.py --search-variants` path explicitly pins
generation-three entrants (`trial` other than `none`) to `generation: search` in
their coordinator requests and verifies the applied cohort. Ordinary trained
models and legacy `trial: none` search identities keep their existing metadata
and cohort inference.

Existing brackets and committed supplemental pairs finish with their original
entrants. Eligibility controls new brackets and new supplemental pairs. New
models must still be registered in the run's entrants and manifest; merely
writing a checkpoint does not register it.

## Adaptive pairing

`--format adaptive` replaces brackets with committed two-game, reversed-color
pairs. Every worker uses the same allocator. Strong connectivity takes priority:
the allocator adds both directed edges for every running or committed pending
game, as if it will draw, before choosing the next pair. It reserves each new
pair under the coordinator mutex before another worker can choose. Actual
decisive results can restore connectivity priority. Pending return legs always
finish, including after restart or a change in eligibility. Migration preserves
interrupted attempts and their return legs for retry; aborted attempts are not results.

The allocator tries the following stages in order. Allocation uses completed-game combined ratings. Reserved and running legs occupy scheduling volume and supply temporary connectivity edges. They never contribute a win, draw, or published rating.

1. Repair 1+1 connectivity. Connect the leaders of the two smallest nonempty weak groups by eligible population. Within a weak group, pair the lowest eligible member of the leader’s SCC with the highest eligible outsider. Historical agents can lie on connecting paths.
2. For basic 1+1 coverage, require 20 games, six opponents played twice and four games outside the largest opponent generation. Give each possible pair one point for each unmet count it advances on each side (up to six). Among participants in the highest-scoring pairs, choose the agent with the largest combined rating plus one standard deviation. The deviation comes from the same paired uncertainty fit used for top-five probabilities, relative to the component mean. Components with at most five members use the regularized scheduling estimate. Among partners that achieve the maximum with this agent, choose the one maximizing [p(1−p)]² / (max(1, absolute Elo difference) × (previous games + 2)). Break exact priority and weight ties by agent ID in ascending order. When no count can advance, a scoreless agent with complete counts targets an expected cumulative score closest to half.
3. Strengthen connections between generations with 1+1 games as described below.
4. Complete 1+1 comparisons as described below.
5. Top up generation leaders with 1+1 games (`fast_leaders`). Rank each full generation by current combined rating, breaking ties by ascending agent ID. The representative needs 100 fast games total and ranks two through five need 40 each. All previous fast coverage counts. Pick the idle, basic-ready player with the largest remaining shortfall, preferring an opponent who also needs games. Use the basic matchup weight within that pool, falling back to another idle basic-ready opponent when necessary.
6. Repair 15+5 connectivity using the same rule, among active agents with completed fast coverage and positive fast score.
7. Sample a slow-eligible agent short of two distinct slow opponents or without a positive slow score. Choose a previously unplayed slow opponent minimizing the expected post-pair score’s distance from half.
8. Allocate 15+5 using arithmetic target deficits. Rank weights are 1 for first, 1/2 for second and third, 1/4 for fourth through seventh, and so on. Count all slow games. For opponents, remove the selected agent, renormalize, and use its direct matchup counts only.

Coverage-needing players can have at most one unfinished pair, even as opponents. An unavailable stage yields to the next.

All registered agents participate. The first successful adaptive refresh also
clears retirements saved by older versions. Top-five estimates remain available
for analysis. They do not control eligibility.

### Generation connections

Use the highest-rated half of each generation, rounded up, for game and
participant targets. Sort by increasing rating, then agent ID, and discard
the first floor(N / 2) entries. A nine-agent generation contributes five agents.
Count the remaining cross-generation pairs where the favorite’s color-neutral
expected score is at most 95% (a gap of at most `400 × log10(19)`, about
511.5 Elo). Each adds four games to the target, capped at 40 games per
generation pair. Even if no pair qualifies, still check both endpoints.

Use the full rosters for endpoints, scheduling and evidence. Count every
completed game at either clock once, regardless
of rating gap. Pending and running legs reserve space until they finish or are
cancelled. Recompute targets from current ratings.

If N distinct agents on one side occur in qualifying pairs, that side needs
at least min(N, 4) participants. If either side has four or more qualifying
agents, require eight participants in total, capped by the two rosters' combined
size. Any member can count, even outside the rating window.

The `fast_generation` stage selects idle players with basic fast coverage.
First match the higher of the two minimum-rated agents and the lower of the
two maximum-rated agents against the closest-rated available player in the
opposite generation if they have no game against that generation. Use the formula to rank the available
endpoint matchups. Equal endpoints impose no obligation and ID breaks ties within a
generation. Recheck both ends on every selection, even outside the 800-point
window or after all quotas are met. Any prior game against that generation
satisfies the requirement for the current agent.

Next consider matchups that add a needed participant. Only when none are
available, consider matchups that add games toward an unmet volume target.
Within the selected tier maximize the basic coverage opponent formula,
counting prior meetings at both clocks. Break exact ties by the sorted pair of agent IDs.

### Extra 1+1 comparisons

Current combined ratings determine rank (ID breaks exact ties). Completed fast
games within the existing coverage component supply evidence, one game per leg.
Recompute after each result. Pick a random available source with outstanding
comparisons, respecting the existing limit on simultaneous coverage pairs.

* Below second place, earn credit against two distinct opponents. A losing
  head-to-head record earns credit at any rating, as do 24 games against a
  currently higher-rated opponent. Both credits can come from any generation,
  including the agent’s own. Pick the strongest unplayed higher-rated
  opponent first, then the longest unfinished series, then the higher rating.
  Second place needs only the leader, even in a rating tie.
* Everyone needs at least ten completed 1+1 games in total against at least
  two distinct rivals within 100 Elo. A single completed game counts toward
  both totals, so a 9–1 split qualifies. If short of rivals, add the neighbor
  on the missing side or walk inward at the ends of the ranking. Prefer fewer
  meetings, breaking ties by rating distance.
* The leader must play four games against each other generation representative.
  An opponent scoring at least 75% against the leader gets priority until the
  score falls below that mark or the series reaches 24 games. Prefer the highest
  opposing score, then fewer meetings, then lower rating.
* The new reasons are `fast_records`, `fast_nearby`, `fast_representatives`
  and `fast_counters`. The saved comparisons describe the next needed matchup
  before checking worker availability. Neither clock retires agents.

`adaptive-scheduler.json` records allocation counts, actual/assumed SCC counts,
exposure, comparison needs, archived assignments, and each pair's reason, seed and
assumed-draw slot IDs. The authoritative copy is in `state.json`. The adaptive
retirement report uses `adaptive_exposure`; legacy rival-count fields are zero
and are not evidence for this policy. Invalid fits stop new assignments and
fail the coordinator after running games drain.

Use `scheduler_audit SNAPSHOT` for a read-only migration/selection rehearsal and
`cargo test --release training::adaptive::tests::fifty_seed_policy_comparison --lib -- --ignored --nocapture`
for the reproducible synthetic comparison. See `deploy/LIVE_TOURNAMENT_TASKS.md`
for migration, future generation order, and rollback.
