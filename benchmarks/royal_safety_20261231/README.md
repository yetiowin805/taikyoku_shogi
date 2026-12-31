# Can we save the last royal?

31 December 2026 · Offline study at `2927bba`. No production code, agents or tournament settings changed.
Follows the [royal escape handoff](../royal_escape_20261230/README.md).

**Teach the search to see a Shitennou's mate, and leave the evaluation alone.** Our agents stop looking one
move too early. A quiet jump that mates is invisible to the leaf search, to the null move, and to the
frontier filter in `NQF`. Two small rules fix this:

1. **Jump.** At every node, ask whether a Shitennou can mate the last royal at once. If it can, the node is won, and a
   null move that allows it does not count.
2. **Check.** When `NQF` gives up on a quiet frontier node, still try our Shitennou's checks on a lone royal.

I played agents with these rules against themselves without them, from positions where a last royal first meets a
Shitennou in a close game.

| Agent | Rules | Time per move | Score | Starts, both colors |
|---|---|---:|---:|---:|
| `Reply20H_NQF` | Jump and check | 800 ms | **53.6% ± 0.9** | 156 |
| `Reply20H_NQF` | Jump and check | 200 ms | 54.4% ± 1.2 | 122 |
| `Top10H_NQ` | Jump | 200 ms | 52.7% ± 1.1 | 110 |

Live 1+1 games spend a median of 856 ms on a move, so the first row is the best guide. About a third of games reach such a
position. Expect **about one more point per hundred games, or 8 Elo**. Perfect defence of the last royal would be worth
about six. Outside those positions the rules are free.

**Perpendicular escapes are not worth paying for.** Once safe squares are counted they predict next to nothing, and the
danger shows too late for an evaluation term to act on it.

## What to run

Both rules are now in the engine as one opt-in policy setting, `shitennou_mates`. See [the engine version](#the-engine-version).
The measurements below come from the lab build, [`lab.patch`](lab.patch).

| Priority | Entrant | Parent | Where | Games |
|---|---|---|---|---:|
| 1 | `Reply20H_NQF` with jump and check | `Reply20H_NQF` | [The 435 starts](#a-targeted-match), 1+1 | 870 |
| 2 | `Top10H_NQ` with jump | `Top10H_NQ` | The same, if the first is ahead | 870 |
| 3 | Whichever won | Its parent | The ordinary pool | 100 |

**Use the starts, not the opening.** Over whole games I expect errors of about ±2.1 points after 400 games from these starts and
±1.4 after 870, against a gain of 3 or 4. The same rule is worth one point from the opening, which takes about 7,000
games to see. The third row can only catch a large loss.

Both rules live in the search, so they also fit newer agents with the same controls, such as those of `policy_v5`. If one of
those now leads, make it the parent. I have only tested the two above.

I would not spend games on a perpendicular bonus, a mobility bonus, a penalty for a mateable royal, or
reopening the shortlist when all looks lost. Each is [covered below](#what-did-not-help).

## Where games are lost

In the 410 corrected-rules games of the handoff, the Shitennou took the last royal in 85 of 371 finishes. It matters
more than that suggests, because it wins games that were not already won.

| Takes the last royal | Finishes | Winner's median static lead | Winner at +1,000 or worse | Points beyond the lead |
|---|---:|---:|---:|---:|
| Shitennou | 85 | 2,332 | 25 | 21.4 |
| Anything else | 286 | 4,150 | 27 | 31.2 |

The lead is the median over the 20 plies before mate came into sight, which happens a median of 6 plies before the
capture. The last column adds up what each win was worth beyond its static lead. In all it comes to 0.128 points a
game. An agent is on the losing side half the time, so **perfect defence is worth about 6 points per hundred games**. An
[earlier study](../search_directions_20261225/README.md) put it near 5.

A sole royal met a Shitennou for the first time with the lead within 3,000 in 435 of 1,348 complete games, or 32%.
Those positions are the starts used [below](#matches).

## Is the geometry predictive?

I measured both sides every five plies in 1,348 complete games, without looking at the finish. The table has turns
where the last royal faces a Shitennou, is not in check, and its side is at most 1,000 points behind.

| Safe squares | Lost within 20 plies, no perpendicular exits | With perpendicular exits |
|---|---:|---:|
| 0 | 10.0% of 310 | |
| 1 | 6.1% of 423 | |
| 2 | 2.6% of 348 | 3.0% of 132 |
| 3 | 2.3% of 130 | 1.3% of 305 |
| 4 | 0 of 22 | 2.6% of 351 |
| 5 or more | 0 of 52 | 1.3% of 1,414 |

**Perpendicularity adds little once safe squares are counted.** In a [logistic regression](regression.py) on the lead, the side to
move and the number of safe squares, it helps slightly over 10 plies (z = −2.1). That fades to −1.3 once exits on any two axes
are allowed for, and to nothing over 20 or 40 plies. What matters is having two or three safe squares, and only when the enemy
has a Shitennou. Without one, a last royal with at most one safe square is lost within 10 plies 0.1% of the time.

**A better question is whether a Shitennou landing on some undefended square would mate.** I call such a royal
mateable. It says far more than the count of safe squares (z = 13 against −1.7 over 20 plies).

| Last royal | Turns | Games | Lost within 10 plies | 20 | 40 |
|---|---:|---:|---:|---:|---:|
| Mateable | 321 | 135 | 12.5% | 17.4% | 24.3% |
| Not mateable | 3,166 | 237 | 0.5% | 1.5% | 4.0% |

**The warning comes late.** The sides that went on to lose looked like everyone else until about 20 plies before the end.

| Defender to move | Turns | Mateable | At most one safe square |
|---|---:|---:|---:|
| Loser, 1–6 plies left | 34 | 71% | 88% |
| 7–12 | 38 | 45% | 45% |
| 13–20 | 39 | 23% | 36% |
| 21–40 | 98 | 13% | 21% |
| 41–80 | 175 | 9% | 18% |
| Everyone else | 2,791 | 7% | 18% |

So a static term would mostly charge for danger that never arrives. This is a job for the search.

**Kings and Crown Princes do equally badly.** Against a Shitennou, a side down to a King scores 0.122 ± 0.026 less than its
static lead predicts, and a side down to a Crown Prince 0.142 ± 0.020 less.

| One royal left, lead within 3,000 | Sides | Score against prediction |
|---|---:|---:|
| Enemy has a Shitennou | 450 | −0.135 ± 0.016 |
| Enemy Chariot Soldier can promote now | 651 | −0.065 ± 0.016 |
| Enemy Chariot Soldier, not ready | 1,123 | −0.061 ± 0.012 |
| Neither | 975 | −0.001 ± 0.011 |

A Shitennou can only come from a Chariot Soldier, but a soldier ready to promote is no more dangerous than one that is
not. The prediction is 1 / (1 + e^(−lead / 1400)). These gaps include whatever else is true of players in such trouble.

## What the search misses

Take the last position in each lost game where the defender still had two moves left, and search it to depth 2. That is
just deep enough to see a move, the mating check, and that nothing answers it.

| Sees that it is lost | Shitennou finishes (85) | Other finishes (286) | Nodes |
|---|---:|---:|---:|
| `Reply20H_NQF` | 21 | 130 | 1,634 |
| with jump | 56 | 137 | 1,428 |
| with jump and check | 59 | 146 | 1,614 |
| `Top10H_NQ` | 61 | 262 | 7,380 |
| with jump | 62 | 262 | 4,878 |

There are three holes.

- **The leaf search tries only captures and loud promotions.** In the 52 finishes won from +1,000 or worse, 79% of the mating
  checks were quiet and half jumped over something. No capture search finds those.
- **A null move can end in a static score.** At depth 2 or 3 the reduced search has no depth left, so passing looks fine in a
  position where it allows mate.
- **`NQF` stops generating quiet moves** when even a free move would not reach alpha. Material cannot tell it that a quiet
  check mates. Among agents rated at least 2,200, a Shitennou caused 25 of 75 losses by `NQF` agents and 57 of 283 by the
  others (one-sided Fisher p = 0.014).

## The last turn that still held

I took all 85 Shitennou finishes and the 27 other upsets, and walked the loser's turns back with a 10-second search to the
last one that was not yet lost. It came a median of 6 plies before the end, and never more than 14. In 104 of the 112
the move played there loses by force, and in 70 of those a deeper search found one that holds.

**What saves a royal is rarely a perpendicular exit.** Of the 70 saving moves, 18 moved the royal, 17 moved another
piece and so freed a square, 4 covered a mating square, and 31 did something else, such as a counter-check or a capture. The royal
had perpendicular exits before 16 of them and after 23.

Each agent then had one second on the same positions. A move holds if a 5-second search does not see a forced loss after it.

| Agent, 1 second | Holds, of 70 | Upsets, of 36 | Claims a loss that is not there, of 78 | Mean depth |
|---|---:|---:|---:|---:|
| `Reply20H_NQF` | 22 | 11 | 12 | 5.73 |
| with jump | 35 | 16 | 6 | 5.52 |
| **with jump and check** | **47** | **22** | **6** | **5.31** |
| `Top10H_NQ` | 38 | 22 | 2 | 5.01 |
| **with jump** | **56** | **30** | **1** | **4.88** |
| No policy | 39 | 27 | 0 | 4.06 |
| with jump | 56 | 31 | 0 | 4.05 |

These positions were chosen because someone went wrong in them, so any change of agent looks good here. Compare the rows with each
other, not with 70. Against its parent, `Reply20H_NQF` with both rules held 26 more and lost one (slot 20685, original turn 849).

**How early?** Sixteen of the 26 came at least six plies before the capture, seven at least eight, and the earliest twelve. I found no
single move changed earlier than that.

**Examples.** Turns count from one in the original game. Scores are the mover's.

| Slot, turn | Played | Parent at 1 second | With jump and check |
|---|---|---|---|
| 20642, 422 | Lion 12,32-11,30, mated in two | The same move, claiming a forced loss | Fierce Ox 14,32-18,28, +1,614. It shuts file 18. The prince goes from two safe squares to five and can no longer be mated by a jump. The slower search's Neighboring King 19,35-18,34 also holds. |
| 20912, 445 | Great General 7,15-27,35, mated in two | The same move, claiming a forced loss | Gold General 17,0-16,0, +3,829. The prince had no safe square, and now has one. |
| 20704, 469 | Woodland Demon 30,16-21,25, winning a Flying Crocodile and mated in four | The same move, +1,274 | Prince 18,0-17,1, +700. Otherwise three quiet Shitennou checks in a row chase it into the corner. |
| 20742, 1430 | Prince 13,34-12,35, lost 12 plies later | The same move, −462 | Flying Dragon 8,30-10,32, −481 |
| 20431, 843 | Prince 16,3-15,4, mated in four | The same move, −121 | Prince 16,3-16,2, −119. From the other square, quiet checks by a Free Tiger and a Fire Ox drive the prince into the mate. |
| 20883, 540 | Neighboring King 18,34-17,34, mated in three | The same move, +2,708 | Bishop General 31,33-8,10+, +2,890 |

**20883 is the case against scoring exits.** The losing move gave the King a new diagonal exit, removed the immediate
mate and cut the squares from which a Shitennou could mate from 18 to 6. It lost by force. The move that holds
changed none of those numbers. It gives check to Black's own last royal.

## Matches

Each start is the first turn of a recorded game where a last royal, not in check, meets a Shitennou with the lead
within 3,000. Every game is played from both sides until a royal falls, the game is drawn, or 120 plies pass.
Errors are over starts.

| Agent against its own parent | Time | Score | Starts | Last royals taken | Lost |
|---|---:|---:|---:|---:|---:|
| **`Reply20H_NQF` with jump and check** | 800 ms | **53.6% ± 0.9** | 156 | 64 | 26 |
| `Reply20H_NQF` with jump and check | 200 ms | 54.4% ± 1.2 | 122 | 57 | 20 |
| `Reply20H_NQF` with jump and hunt | 200 ms | 53.8% ± 1.5 | 112 | 57 | 12 |
| `Top10H_NQ` with jump | 200 ms | 52.7% ± 1.1 | 110 | 38 | 22 |

No start in the first row was used anywhere else. The last two rows leave out 24 starts from games I had studied. With them the
scores are 53.6% ± 1.3 and 53.2% ± 0.9.

**The attacker gains most.** At 800 ms, holding the Shitennou, the candidate took the last royal in 61 of 156 games and the
parent in 24 of 156.

**These captures decide games.** Of the 64 royals taken at 800 ms, 25 were taken from a static lead of +500 or
worse 10 to 20 plies earlier.

**The defender gains too.** I replayed the lost games above with the loser's lead at −3,000 or better. The same attacker, with
jump and check, faced the parent and then the candidate.

| Replayed from | Games | Parent's score | Candidate's gain | Last royals lost |
|---|---:|---:|---:|---:|
| The last turn that held | 77 | 4.0% | +8.0 ± 2.6 | 69 → 55 |
| 10 plies earlier | 78 | 23.4% | +4.5 ± 3.0 | 40 → 31 |
| 20 plies earlier | 79 | 21.9% | +6.7 ± 3.1 | 41 → 29 |

**It is free elsewhere.** I searched 280 ordinary positions to depth 3 with the lead within 3,000.

| Position | Share of such turns | Jump and check: same tree | Time | Top10H with jump: same tree | Time |
|---|---:|---:|---:|---:|---:|
| Spare royals, no Shitennou | 27% | 60 of 60 | 0% | 60 of 60 | −10% |
| Spare royals, Shitennou | 2% | 29 of 40 | 0% | 29 of 40 | −4% |
| One royal, no Shitennou | 64% | 117 of 120 | −2% | 117 of 120 | 0% |
| One royal, Shitennou | 6% | 5 of 60 | +56% | 39 of 60 | +32% |

Identical trees took up to 10% less time, so that is the noise in these times. With its rules switched off, the patched engine chose
the same move with the same score and nodes as the unpatched one in all 200 depth-3 searches I compared.

## What did not help

| Idea | Result |
|---|---|
| Bonus for perpendicular exits or safe squares | Not built. Perpendicularity predicts little extra, and the useful warning comes under 20 plies before the end. |
| 500 points against a mateable royal | Added to jump, it held 46 of 70 against 35. But in play, added to jump and hunt, it scored 1.2 ± 2.3 points *less* than those two alone on the same 79 starts. |
| 700 points for a Shitennou facing a last royal | Held 38 of 70 against 37 without it. Not played. |
| Hunt: `NQF` tries every quiet move when the lone enemy royal has at most two safe squares | Held the most, 53 of 70, and sees other pieces' mates too. But depth 3 took 49% longer whenever a royal was alone, which is 64% of turns in close games. In play it scored 1.9 ± 2.1 points less than check on the 57 starts both played. |
| The same, only with a Shitennou on the board | 44 of 70, less than check, and no cheaper. |
| Reopen the shortlist before believing a forced loss | Removes every false claim, but alone it holds only 25 of 70, and it costs depth. |

**Shortlists also produce false wins.** In the live games, agents with a policy withdrew 79 of 501 claimed forced wins on
their next turn. Agents without one withdrew none of 22. It looks harmless: the static lead of the claimant kept growing afterwards.

## Limits

- **The clock.** These were fixed times per move on a shared four-core container, not a 1+1 clock. The gain may shrink with depth,
  because a deeper search finds some of these mates unaided. I have not tested `Top10H_NQ` above 200 ms.
- **Unfinished games.** After 120 plies I scored a game from its static lead, with the curve above. That curve knows
  nothing of a royal still in danger.
- **The starts.** They are first meetings in recorded games, 60 under corrected rules and 375 under the old ones, and all were
  played on under the corrected rules, with repetition history cleared. Twenty-four come from games whose last turns I had studied
  while writing the rules. No result for jump and check uses them.
- **Whole games.** I multiplied the gain at the first meeting by how often one happens. I did not measure the gain
  over whole games.
- **The replays** start from games that someone lost, so they favor any change of agent a little.
- **"Holds"** means that a 5-second search saw no forced loss. That search used the jump rule too, but no policy or shortlist.
  Some of these games are lost anyway, only later.
- **The regressions** describe what our agents do now. An agent that played for mateable royals could change them.
- **One-off counts.** The losses by agent family, the kinds of mating check and the withdrawn claims are not in the tables below.
- **Other finishers.** Hook Movers took the last royal in 81 of the 371 finishes, but in only 5 of the 52 upsets. The jump rule does not
  look for their mates.

## Reproduce

From the repo root, Python 3.10+ with the standard library. The tables need no build. The regression also needs
numpy, pandas and statsmodels.

```sh
python3 benchmarks/royal_safety_20261231/tables.py
python3 benchmarks/royal_safety_20261231/regression.py
```

[`lab.patch`](lab.patch) adds the rules, the evaluation trials and the probes to a disposable checkout of `2927bba`. It never belongs in a
tournament build. The [policy kit](../policy_next_20261230/README.md#start-here) says where to download the evaluator.

```sh
lab=$PWD/benchmarks/royal_safety_20261231
work=$(mktemp -d)
python3 benchmarks/policy_next_20261230/kit.py model Reply20H "$work/6Cm.nnue" --control NQF > "$work/parent.json"
python3 "$lab/lab.py" agent "$work/parent.json" "$work/candidate.json" jump+check
python3 "$lab/lab.py" jobs "$work/candidate.json" "$work/parent.json" "$work/match" --starts 100
git worktree add --detach "$work/repo" 2927bba
git -C "$work/repo" apply "$lab/lab.patch"
cargo build --manifest-path "$work/repo/Cargo.toml" --profile lab --bin royal_lab
mkdir "$work/out"
"$work/repo/target/lab/royal_lab" match "$work/match/games.jsonl" "$work/match/jobs.jsonl" "$work/out"
```

Several copies of the last command can share one output directory. Timed searches vary, so expect the averages and not the
exact games. The other commands of `royal_lab` are `panel` (the geometry of recorded games), `scan` (the last turn that held),
`choose` (one search per position) and `describe`.

### A targeted match

The round-robin format already takes a directory of starts, plays both colors from each, and supports the tournament clock.
`RUN` is a tournament run whose `state.json` lists the parents. `OUTPUT` is a new directory for the trials:

```sh
python3 benchmarks/royal_safety_20261231/lab.py starts data/raw/royal_starts
python3 deploy/policy_v6_agents.py RUN OUTPUT
target/release/taikyoku_shogi tournament --manifest OUTPUT/pol6_6CmW10_Reply20H_NQF_Mates/pair.json \
  --format round_robin --starts data/raw/royal_starts --games-per-pair 435 \
  --initial-time-ms 60000 --increment-ms 1000 --outdir OUTDIR
```

`--games-per-pair 435` plays every start once from each side. To try the rules on other policy agents, name them after `OUTPUT`.
I ran these commands with both agents and a 2-second clock, for eight games.

### The engine version

`src/search/jump_mate.rs` holds the first rule, and `frontier_node` in `src/search/policy_v3.rs` the second. A policy without the
setting searches exactly as before.

It differs from the lab build in one way. The lab build dropped every jump to a square the royal could itself step to,
even when the Shitennou was protected there. The engine keeps those. In 4,533 sampled turns of recorded games a
Shitennou had a mate in one 170 times. The lab rule saw 135 of them and the engine sees 162. Neither claimed one that was not there.

| Agent with the setting | Lab build | Engine |
|---|---:|---:|
| `Reply20H_NQF`: sees it is lost at depth 2, Shitennou finishes | 59 of 85 | 59 of 85 |
| the same, other finishes | 146 of 286 | 150 of 286 |
| `Reply20H_NQF`: holds the last turn that could be held, 1 second | 47 of 70 | 51 of 70 |
| `Top10H_NQ`: the same | 56 of 70 | 60 of 70 |
| `Reply20H_NQF` against its parent, 200 ms, 122 starts | 54.4% ± 1.2 | 54.6% ± 1.3 |
| `Top10H_NQ` against its parent, 200 ms, 110 starts | 52.7% ± 1.1 | Not played |

On the 122 starts the engine version scored 0.2 ± 1.3 points more than the lab build. The match shows that the gain survived the
port, not that the extra mates add to it. The 1-second counts vary by a few between runs: the parent held 22 and then 20.

### Files

- [exposed.csv.xz](exposed.csv.xz): every sampled turn from ply 200 where the last royal faces a Shitennou. `src` is `old`
  ([1,156 games](../eval_handoff_20261229/README.md)), `corr` (26 more from the same place) or `full`
  ([166 games](../policy_next_20261230/README.md)). `mates_now` counts jumps that mate at once, and `mating_squares` the
  squares from which a Shitennou would mate. `safe_axes` uses the masks of the handoff.
- [hazard.csv](hazard.csv) and [calibration.csv.xz](calibration.csv.xz): the same for all turns with one royal left, grouped, and one
  sampled turn per side.
- [last_reply.csv](last_reply.csv): the depth-2 searches. [cost.csv](cost.csv): the depth-3 searches of ordinary positions, in two runs. [critical.csv](critical.csv) and
  [critical_choices.csv](critical_choices.csv): the last turn that held, and each agent's choice there. `local_turn` counts from
  zero in the handoff's excerpt. A score of −1,000,000 is a forced loss.
- [starts.jsonl.xz](starts.jsonl.xz): the 435 first meetings. [matches.csv](matches.csv): one row per game. `lead` and `score` belong to
  `agent`, and `lead_before` is the lead 10 to 20 plies before the end.
