# Faster policy search

The leading agent searches **36% more positions a second** [30%, 42%] and reaches depth 5 in 30% less time. At about 38 Elo for each
doubling of speed [18, 60], that should be worth **about 17 Elo**. That figure is a conversion, not a match result. No agent setting changes, so
running agents would gain it with an engine update. They gain by different amounts, so
[check the gaps between generations](#after-the-update-check-the-gaps-between-generations) afterwards.

## What changed

1. **Reuse captures found at the root.** The search remembers each piece's captures at the root and repeats the work only for pieces whose squares have
   changed. Policy inputs and frontier nodes now use this too, and the policy's network adds 32 units at a time. Moves, scores and node counts are **identical at all 60
   positions** for all eight generations.
2. **Test a move only when the search reaches it.** The search used to check every move for attackers and for answering a check before trying the first one. Most were never tried.
   Taking a move back now also restores the order of the piece lists, which it used to shuffle.

**The second step can change the move chosen.** Equal moves are tried in piece-list order, and that order no longer depends on which moves were tested earlier. The leader picks the
same move at depth 5 in 48 of 60 positions, with the same score in 37. With the order restored in both versions, node counts matched exactly at 12 of 12 positions, so the late testing itself
changes nothing. I have no reason to expect either order to be stronger, and no matches were played.

## What each generation gains

Same 60 positions, 12 games × 5 plies each. Time and speed are against main, and intervals resample whole games.

| Generation, setting timed | Depth | Time, step 1 | Time, both | Positions a second | Rough Elo |
|---|---|---|---|---|---|
| v10, no policy | 2 | ×0.99 | ×0.97 [0.93, 1.00] | ×1.04 [1.01, 1.07] | 2 |
| policy_v2, `Reply20H` | 4 | ×0.99 | ×1.00 [0.94, 1.07] | ×1.04 [1.01, 1.08] | 2 |
| policy_v3, adds `NQF` | 5 | ×0.89 | ×0.78 [0.74, 0.83] | ×1.27 [1.23, 1.32] | 13 |
| policy_v4, adds `Both` | 5 | ×0.87 | ×0.78 [0.73, 0.83] | ×1.30 [1.26, 1.35] | 15 |
| policy_v5, `ExactRoot` | 5 | ×0.85 | ×0.73 [0.69, 0.78] | ×1.36 [1.30, 1.41] | 17 |
| **policy_v5, `ExactDeep` (leader)** | 5 | ×0.82 | **×0.70 [0.66, 0.75]** | **×1.36 [1.30, 1.42]** | **17** |
| policy_v5.1, Shitennou mates | 5 | ×0.82 | ×0.70 [0.66, 0.75] | ×1.36 [1.31, 1.42] | 17 |
| policy_v6, ready captures | 5 | ×0.85 | ×0.72 [0.66, 0.77] | ×1.31 [1.27, 1.35] | 15 |

The gain starts with policy_v3 because its `NQF` setting lists captures separately near the end of the search. Policy_v1 was timed only at 12 positions with `Exchange`, which gained nothing. Its
`Top10X` uses a network that is not in the repository, so it is untimed. Settings are all built on the 6CmW10 evaluation, and others may differ.

## After the update, check the gaps between generations

Policy_v3 and later should gain about 11 to 15 Elo on policy_v1 and v2. Ratings mix games from before and after, so they will show this slowly and blurred.

1. **Confirm the speed first.** Compare recorded depth and positions a second for the same agents before and after. This takes few games and answers most of the question.
2. **Queue 200 games by hand**, 25 color-swapped pairs for each pairing below. If an agent has retired, use the closest live one of its generation.
3. **Keep the two engines apart.** Each game records its `engine`. Fit the gap from the new games alone and compare it with the gap from the old ones. Don't pool them.

| Slower to gain | Faster to gain | Rating gap in the December snapshot | Expected shift |
|---|---|---|---|
| `pol2_6CmW10_Reply20H` 2421 | `pol3_6CmW10_Top10X_NQF` 2442 | 21 | 11 |
| `pol2_6CmW10_Reply20H` 2421 | `pol3_6CmW10_Reply20H_NQF` 2448 | 27 | 11 |
| `pol2_6CmW10_Reply20H` 2421 | `pol5_6CmW10_Top10X_NQF_Root_ExactDeep` 2463 | 42 | 15 |
| `pol1_6CmW10_Top10X` 2456 | `pol4_6CmW10_Top10X_NQF_Both` 2504 | 48 | about 13, v1 untimed |

**What 200 games can show.** Pooled, the margin is about ±48 Elo, before counting the doubt in the old gap. A shift of 70 would probably show. The expected 12 or so would not: that takes
about 6,500 games even with the old gap known exactly. So the first batch asks whether something much larger than expected happened. If it shows nothing, trust the
measured speed. If it points to a shift above 50, add games to the same pairings before acting.

A more direct test is one agent on the new engine against itself on the old. It has no old gap to subtract, and its expected shift is the full 17.

## Second round: answering checks

When a side is down to its last royal and that royal is attacked, the search must try every move that could save it. It listed all legal moves, often more than 1,000, and threw most away. It now
looks up which squares block that attack and lists only moves that land there, take the attacker or move the royal. **Moves, scores and node counts are identical at all 60 positions for all three agents timed.**

| Agent | Depth | Time, all 60 | Level positions | Decided positions | Fastest case |
|---|---|---|---|---|---|
| Leader | 5 | ×0.90 [0.85, 0.95] | ×0.95 [0.91, 0.99] | ×0.86 [0.77, 0.96] | ×0.31 |
| policy_v2 `Reply20H` | 4 | ×0.89 [0.83, 0.95] | ×0.95 [0.89, 0.99] | ×0.83 [0.72, 0.94] | ×0.25 |
| v10, no policy | 3 | ×0.92 [0.85, 0.98] | ×0.97 [0.89, 1.01] | ×0.87 [0.75, 0.99] | ×0.28 |

**The average hides two kinds of position.** Most gain nothing: the median is ×0.99 for the leader. In 8 of 60, where a last royal is being hunted, the search takes 31% to 84% of the time. Level means a score
within 1,800. The extra depth comes when a mate is near, but usually for a game already decided, so I would expect less than the 6 Elo that the average converts to. Every generation gains about the same.

Main is `5232c90` and the candidate has the same engine source as this report's commit. The leader keeps the faster of two runs. `tables.py check_answers` prints the table.

## What did not help

- **Keeping each piece's attacks from the root** to answer "is this square attacked?" gave the right answers but was 1% to 4% slower in two versions. Most checks end at the first attacker.
- **Taking the static score of a leaf before looking for captures** saved about 10% of nodes but no measurable time, and changed one of 60 results, so I dropped it.
- **In level games no single large cost is left.** After the two rounds the largest are quiescence's capture lists (17%), attack tests (13%) and making moves (12%), each spread over many small steps.

## Where to look next

- **Skip more work in the capture search.** A parallel study is testing a rule that skips most loud promotions there. It removes some of the captures made faster here, so the two gains won't multiply in full.
- **Extend what the root remembers to deeper nodes.** Pieces far from the last few moves still have their captures listed again at each node once a square they read changes.

## Method

Main is `4ebc944`, step 1 `e13bed2` and both steps `5594884`. Builds were release with `target-cpu=native`, without the tournament's profile-guided build, on a shared 4-core Xeon at 2.1 GHz. The three builds searched each position
side by side, so noise hit them alike. The leader's row keeps the faster of two runs and the others have one run. An earlier version of the same change, timed on a quieter machine, gave ×1.44 for the leader. Positions that took
under 30 ms are left out of the v10 timing (14 of 60).

```sh
python3 benchmarks/search_speed_20270101/tables.py                                             # the table, from results/
python3 benchmarks/search_speed_20270101/timing.py GAMES MODEL 5 2 main=OLD/analyze_position full=NEW/analyze_position
```

`results/timings.jsonl.xz` has every position, build and generation, with slot and ply.
