# Research program

Read this first in every cycle. It is the memory of the program: what we believe, why, what failed and what comes next.
Keep it under 150 lines. Replace old statements when evidence changes, and leave details in the linked reports.

**Goal.** Much stronger play at 60 s + 1 s, then a plain self-learning cycle in which agents improve from their own search results,
and in the end the strategic logic of the game.

Last updated 2 January 2027, after feed batch `1798863124` (22,988 games).

## Each cycle

Every four hours from 01:27 UTC, soon after the feed usually publishes. Most are light checks, steps 1 to 3: read the batch and anything the development
agent opened, merged or launched, and confirm that it fits our recommendations. The 05:27 and 17:27 cycles are full ones. If `latest.json` gives an estimate
that the next check would miss by more than an hour, schedule one extra check 15 minutes after it.

1. `git fetch origin codex/rolling-research:refs/remotes/origin/codex/rolling-research`, then `python3 research/program/feed.py`.
   If `latest.json` names the batch above, skip to step 3.
2. Compare the new games with the [predictions](#predictions-to-check). Judge pairs of games, not single ones, and group timed games by engine digest.
3. Read the PRs changed since the last cycle and the open investigations.
4. Update this file. If a belief, a priority or a recommendation changed, update the open program PR or open a new one. Otherwise stop.

**Claude usage.** Ken's limit, 2 January 2027: keep at least 2% of the weekly allowance for each day left until it resets. Close to that line, start or restart no
investigations and keep checks minimal. Ken also suggested a cheaper model. We cannot read the figure, so each Monday summary asks for it. Fine for the week of 2 January.

**No new generations.** Ken's instruction to the development agent: launch no generation after 2 January 2027, 17:00 UTC (9:00 AM Pacific), until Ken says otherwise.
Recommendations made while this stands must say that they wait for Ken. Keep the notice among the 20 most recent PRs: publish it again once about 15 newer ones exist.

**Merging.** Ken decided on 2 January 2027 that research merges its own safe PRs: only reports, speedups with identical play and settings that are
off by default, once checks pass. Anything else waits for Ken. Tournament infrastructure, game rules and launching agents stay off limits.

**The feed.** It is now #408, an open draft, after merging #403 stopped the publisher. Never merge or close it. Its index lists every result, but from the second batch
on only up to 12 games have moves, and those are picked partly for upsets. Use the index for win rates, and replays only to study moves.

**Engine updates.** Ken confirmed on 2 January 2027 that the development agent can update the tournament engine. Code on main is then enough for a
recommendation, but **an older engine silently ignores a new top-level weight**, such as `formation` or `open_lines`, and plays the agent as its parent under a new
name. `--validate-model` passes too. Say so in each such recommendation, with this test: a copy of the model with `"open_lines": {"bogus": 1}` must be refused.
The sign of an update is a new live engine digest in `feed.py`. It was `f9d8a7a2` when this was written, which predates #402.

**Rules learned the hard way**

- Early leads shrink. Q looked like 14–3–4 and then went 1–2–6. Open lines went from 68% to 62% in one match. Fix the length of a match before it starts.
- Ratings of new agents rest on 2 to 20 games. Do not choose a parent by its rank alone.
- Do not read rating gaps between generations as strength. At 22,988 games v7 and the three v6 Early agents were tied to all older agents by 24 games, 16 of them
  against far weaker ones. The Early agents, which should play level with their v6 originals, were rated 217 to 562 above them. Ken does not want
  games scheduled just to settle this.
- Play learned tables to the end before believing them. Stopped early, the table looked level on BEDT Light beside open lines (52.4% ± 3.4). Played on, the same
  starts gave 43.3% ± 4.2 at 300 ms, last royals 42 to 55. It wins some games early and loses more long ones. Agent 1 of #421 needs the same check.
- A result at 100 to 300 ms is a screen. Confirm at 1 s or longer, from holdout starts, with both colors.
- Facts that predict recorded games often fail when agents are paid for them. Games between altered agents, or boards altered by hand, decide.
- Judge a learned correction at one second as well as at depth 2. Gains that the search finds by itself fade.
- Labels must come from one evaluator. Scores saved in tournament games come from many.
- Never use slots 22815, 22816, 22841 or 22842 as blind tests. Their report discusses them.

## What the tournament says now

534 games between v6 and v7 agents, adaptive pairing, from `feed.py`. Effects are Elo with one standard error, shrunk toward zero.

| Setting | Live effect | Offline, same change | Reading |
|---|---:|---|---|
| Safe promotions (Q) | +99 ± 57 | 58.9% ± 4.5 at 1 s on the v7 terms, 49.8% ± 1.5 on plain Ready | Real but small offline, 51.9% ± 0.5 over 504 sibling games (#415). Keep it on by default and don't choose parents by it. Counting each live pairing once gives 54% ± 9 |
| Front line credit | +117 ± 88 | 53.8% ± 2.0 and 56.7% ± 2.5 at 300 ms | No live answer |
| Ready promotions | +31 ± 59 | 57.2% ± 2.6 at 500 ms, less inside the combination | No live answer |
| Chariot Soldier +200 | −32 ± 61 | 57.0% ± 3.8 at 100 ms, +3.1 ± 2.6 points in the combination | No live answer |
| Shitennou 600 against a last royal | +53 ± 37 | 49.4% ± 2.9 with the −300 for a spare, never played without it | Open |
| Early stops (E) | +20 ± 45 | 48.8% ± 2.8, saves no time after #399 | Drop |

**The v7 terms look better than they first did.** Offline they scored 63% to 71% against v6 parents. Live, v7 without Q now scores **61% ± 5** over 37 pairings
with v6. It was 51% ± 6 after 21. With Q it is 92% ± 5 over 13. Against `pol6_FERTM_ReadyS12_Early` alone it has only 42% ± 9 over 9, so the question is not closed.

**How far to trust an unfinished game** (`feed.py --leads`). In the first 407 of those games the median length is 553 plies. At ply 300 a side ahead by under 1,000 points
scored about 66%, and by over 2,000 points 93%. Small leads at the cutoff say little.

**How long a test match must be** (#422). 48 reversed pairs at 60 s + 1 s, played to the end, scored 66.7% ± 4.3 for the v7 terms. Stopped by the 1,000-ply rule
the same games say 65.4%, by the 500-ply rule only 57.5%, and least from openings, because the new agent is behind on material early and leads late. So screen
with the 500-ply rule from middle-game positions only, and confirm with the 1,000-ply rule. Short matches can hide gains that come late.

## Priorities

| | What | State | Who |
|---:|---|---|---|
| 1 | **Open lines** in the next generation, after #402 and an engine update | Ready. 67.3% ± 3.8 at 1 s, 61.7% ± 2.7 on a second family. Among random sets of the v7 parts, the lines add +14.4 ± 2.7 points, more than any other part. On `Lab390Q` 71.7% ± 4.3 at 1 s over 72 games | Development |
| 2 | **Keep the v7 terms, and find which of them matter.** | They pay beside open lines, the table and the facts: 70.8% ± 4.3 at 1 s over 72 games, last royals 25 to 9. In full games without those, 66.7% ± 4.3 (#422). Not yet separated | Live agents 3 and 8 of #421 |
| 3 | **The self-learning cycle.** Enter the learned table of #411 on `pol7_FERTM_Ready_S12Q`, and run round three | Ready, no engine update needed. 59.7% ± 3.3 at 1 s on holdout. On top of open lines 65.3% ± 4.2 at 300 ms, **but 49.8% ± 4.2 at 1 s** over 72 games, so the two seem to overlap | Development, and "Decide whether to train a new neural evaluator" |
| 4 | **Attack and mobility facts** on the learned table, with and without open lines | Ready, needs an engine with #417. 61.8% ± 2.6 at 1 s, and 56.3% ± 2.7 at 300 ms beside open lines. **Table and facts together, beside open lines: 60.7% ± 4.1 at 1 s** over 70 games, so the facts seem to carry the gain. Costs about 2% | Development |
| 5 | Repeat the altered-agent screen from the newest agent | After open lines settles. About three core-hours a round | Open |

Bigger bets, in order. Each waits for a cheap answer first.

- **Repeated learning rounds.** Go on while each round beats the last by 3 points or more at equal time. Stop after two that do not. Round three against
  round two: 56.7% ± 4.7 at 1 s over 80 games, 52.2% ± 1.4 at depth 2 (#424), so it passes, barely. More boards of the same kind pay less each round.
  **Paused after round three until live games confirm it** (#426). Each doubling of the boards pays about 2.5 points at depth 2, and nothing cheaper worked.
  Go on, with twice the data and about 24 core-hours, if agent 1b of #421 scores 55% or more over 40 live games against agent 3. Stop at 50% or less.
- **Learn which moves to search.** Policies trained on better inputs gained nothing in December, when the evaluator was weaker. Retry with labels from a
  learned evaluator, once priority 3 is settled.
- **Strategy from agents that disagree.** If successive agents all make the same plans, use [persistent preferences](strategic-discovery.md) to generate other games.

## Predictions to check

| Claim | Made in | Supports it | Undermines it | So far |
|---|---|---|---|---|
| The facts beat the same agent without them | #419 | 55% or more over 40 games | 50% or less over 40 | Not entered |
| Learning round three beats round two | #424 | 55% or more over 40 games, 1b against 1 in #421 | 50% or less over 40 | Not entered |
| The learned table beats its parent | #411 | 55% or more over 40 games | 50% or less over 40 | Not entered |
| Q beats its exact parent a little | #415 | 52% to 58% over 100 sibling games or more | Under 50% over 100 | 3.5 of 5 points. At 52%, only thousands of games would prove it |
| v7 terms beat v6 without Q | #390 | 57% or more over 40 pairings | 52% or less over 40 | 61% ± 5 over 37. Offline in full games, 66.7% ± 4.3 over 48 pairs |
| S12NoP and FormNoP score below S12 and Form | #397 | Siblings, 40 games | Level | No sibling games |
| E is level | #397 | Level | 45% or less, or 55% or more, over 40 games | 1 of 2 points |
| Dropping the soldier price costs little | #397 | S12NoCS level with S12 | S12NoCS clearly below | No sibling games |
| v7 terms still pay beside Q and open lines | this file | 55% or more over 60 games, v7 against v6 parent with both | 50% or less over 60 | Not entered |
| Open lines beat their parent at 60 s + 1 s | #402 | 58% or more over 100 games | 52% or less over 100 | Not entered. First check that the engine includes #402 |
| The #399 engine searches deeper in live games | #399 | Same agents, deeper under the new digest | Equal depth | Not yet compared. Its 6 to 9 Elo is too small to see |

## What we believe

- **The evaluation at the end of a line matters more than search rules.** The gains came from seeing ready captures, ready promotions and open lines.
  Another ply is worth about 75 Elo, and doubling the speed about 38.
- **The promotion fight decides games, not the finish.** Three times the thinking time is worth about 105 Elo while a side is on its last royal and no
  Shitennou faces it, and 18 after. ([report](../benchmarks/royal_gains_20270101/README.md))
- **At least 90% of quiescence moves are promotions that are mostly taken back.** Q halves the time at every depth from 3 to 5, and its gain does not grow with
  thinking time.
- **A learned table of piece kind, side and region beats our hand-made score at equal depth**, and a second round beat the first.
  A small network is slightly better than the table. Handcrafted square terms can then go. It kept its gain at one second. ([#411](https://github.com/yetiowin805/taikyoku_shogi/pull/411))
- **Sudden score drops are evaluation errors.** Four times the time rarely found a better move. ([#402](https://github.com/yetiowin805/taikyoku_shogi/pull/402))

## What did not work

Do not repeat these without a new reason.

| Idea | Result | Where |
|---|---|---|
| Credit for Great Generals further forward, beside open lines | −1.1 ± 2.6 points, 48.5% ± 4.5 alone | [combinations 2](../benchmarks/combinations_20270102/README.md), #410 |
| Great General price by board density; six weaker context effects | 46.0% ± 2.0; 48.6% ± 2.0 | [piece_context](../benchmarks/piece_context_20270101/README.md) |
| Training on differences between moves of one board | 58.4% ± 1.9 at depth 2, then 52.3% ± 2.1 at 1 s on holdout. Retry only with depth 3 or 4 labels | #412 |
| Round four ideas: depth 3 labels; small networks and exact squares; finer piece states; defended or not | 47.8% ± 1.5 at depth 2 for six times the cost; no better prediction; at most half a point | #426 |
| Attack facts that also count jumping and sweeping attackers | No better prediction, not played | #418 |
| Hook Mover cheaper late; fuller late values; dearer spare royal | 49.5% ± 3.5; 50.4% ± 4.0; no gain | [royal_values](../benchmarks/royal_values_20270101/README.md) |
| Full Shitennou price (600 / −300) with ready promotions | 50.6% ± 2.5 | [combinations](../benchmarks/combinations_20270101/README.md) |
| Credit for attacking a royal at the leaf | 43.5% ± 2.1 | [development_denial](../benchmarks/development_denial_20261231/README.md) |
| Long-term value from simple counts | Explains 2% on unseen games | The same |
| Advanced pieces, trapped majors, royal guards, stronger front line | No clear gain | #402 |
| Spending the clock early | 57.4% short, then 49.4% ± 2.3 on holdout | [search_limits](../benchmarks/search_limits_20270101/README.md) |
| Exchange count for captures; sixteen quiet-search rules | Changes 4 moves in 100; no gain | The same, and [quiet_search](../benchmarks/quiet_search_20261231/README.md) |
| Filtering losing captures near the leaves as Q does promotions | 49.7% ± 1.2, 50.7% ± 1.0 | [safe_promotions](https://github.com/yetiowin805/taikyoku_shogi/pull/415), #415 |
| No capture search at quiet leaves; early stops | 49.5% ± 1.4; 48.8% ± 2.8 | [generals](../benchmarks/generals_20261231/README.md), combinations |
| Eleven overlooked ideas, including refitted tables and learned search corrections | None worth an agent | [overlooked_ideas](../benchmarks/overlooked_ideas_20270101/README.md) |
| `recheck_losses` on top of the combination | About 1 Elo | combinations |
| Vivid mate tools: solver, perpetual detector | No gain | [royal_attack](../benchmarks/royal_attack_20261231/README.md) |

**Decided by Ken.** No opening book in play. Aspiration windows (perhaps 5 Elo) and clock ideas wait until search is deeper or the learned evaluator settles.

## Open questions

- Do gains against a sibling carry over to the field? Full games confirm the sibling result, but not this.
- Which v7 term matters most beside open lines, the table and the facts? Only the three together have been tested at one second.
- Can learned corrections replace the handcrafted terms one by one, so that later rounds do not inherit their mistakes?

## Log

- **2 January 2027, 13:30 UTC.** Self-learning paused after round three (#426). The feed is over an hour late, still at 23,162 games.
- **2 January 2027, 13:10 UTC.** The learned table loses full games on BEDT Light. Withdrew agent 7 of #421. Full-length check of agent 1 against 3 due about 15:30 UTC.
- **2 January 2027, 12:30 UTC.** Round three gained a little (#424). Added it to #421 as agent 1b. No new feed batch.
- **2 January 2027, 11:10 UTC.** The v7 terms still pay beside everything newer. Keep v7 parents.
- **2 January 2027, 09:00 UTC.** Open lines, table and facts together hold at 1 s. 23,162 games, no new generation or engine update. Live, v7's lead is shrinking by about 200 as
  it meets more agents, and Q is at +90 ± 52.
- **2 January 2027, 06:50 UTC.** Beside open lines the learned table gained nothing at 1 s. Judge the learning cycle from an agent that has open lines.
- **2 January 2027, 06:25 UTC.** Full games confirmed the v7 terms and showed that the 500-ply cutoff understates late gains (#422).
- **2 January 2027, 05:30 UTC.** 149 new games. The v7 terms recovered to 61% ± 5, and Q fell to +99. Facts ready (#419). One candidate list in the program PR of this date.
- **2 January 2027, 03:50 UTC.** Learned table ready (#411), move differences closed (#412), Q settled as small (#415). Dropped the trials of Q alone and replaced
  them with v6 parents that carry Q and open lines. No new feed batch yet.
- **2 January 2027.** Memory created from #387 to #405 and six open investigations. Q revised down from +223 to +136. Raised the v7 transfer question.
