# Which quiet moves does the search miss?

31 December 2026 · Offline study at `cfa65c7`, answering question 4 of the
[policy kit](https://github.com/yetiowin805/taikyoku_shogi/pull/371). No engine code, agents or tournament settings changed.

## Short answer

**The opponent's quiet replies are the blind spot, and more search is not the cheap way to fix it.** The deeper our best
agent looks, the more its mistakes come from a reply that its shortlist left out. Every general search rule I tried
broke even at best once it had to pay for its own time.

| | Direction | Verdict | Evidence |
|---:|---|---|---|
| 1 | [**Doubt a forced mate until every reply is tried**](#3-false-mates) | Test now | False wins fell from 24 to 6 of 34 positions. With `shitennou_mates` on, 40 of 42 real ones survived |
| 2 | [**Teach the policy quiet refutations**](#the-training-round-i-would-run) | Best larger investment | 28% of the quiet replies that punished us rank outside the 20 we search, against 9% of captures |
| 3 | [**Give the side to move credit for its best capture**](#2-the-odd-even-swing) | Do it in the evaluator | In the first 100 plies, depth 4 promises 212 points too much and depth 5 116 too little |
| 4 | [**A longer list of opponent replies**](#4-what-i-tried) | Do not enter it yet | MATCHLINE |
| 5 | [**Check the chosen move one ply deeper**](#4-what-i-tried) | Drop | 46.1% [44, 48] in 40 games at equal time |

Brackets are 95% intervals from resampling whole pairings or starts. For scale, a Hook Mover is worth about 1,600 points.

## 1. Where a real mistake comes from

I took turns from recorded games where a top-five agent's score fell by 200 or more by its next turn, and 150 or more had
left the board seven plies later. In the study games that is 573 of 51,077 turns. I searched 226 of them again, scoring the move
that was played, with one kind of pruning removed at a time. In 200 a fresh search was still blind at the depth
the game had reached. The table counts how many of those see at least half of the fall.

| Removed, at the same depth | Stopped at 4 | At 5 | At 6 | Ordinary turns, all depths |
|---|---:|---:|---:|---:|
| Limit on the opponent's replies (all legal, not 20) | 3 of 135 | 7 of 31 | **13 of 25** | 5 of 137 |
| The same, 60 replies | 2 of 135 | 5 of 31 | 7 of 27 | 3 of 141 |
| Limit on our own later moves (30, not 10) | 5 of 135 | 4 of 31 | 3 of 27 | 0 of 141 |
| Reductions below the root | 10 of 135 | 7 of 31 | 5 of 26 | 4 of 140 |
| Hopeless-pass filter at the last two plies | 6 of 135 | 7 of 31 | 4 of 26 | 0 of 140 |
| Null move | 0 of 135 | 2 of 31 | 0 of 27 | 2 of 141 |
| Skipped captures, or the giveaway rules | 0 of 135 | 0 of 31 | 0 of 27 | 0 of 141 |
| **Nothing, but one ply deeper** | **121 of 135** | 12 of 31 | 14 of 26 | 20 of 140 |

"Ordinary turns" were drawn without looking at what happened next, and count a fall of 150.

- **At depth 6, missing replies are the largest cause.** Half of those mistakes disappear when every reply is allowed.
- **At depth 4 the table misleads.** One more ply reveals 90% of them, but it also "reveals" a fall in 19 of 38 ordinary
  turns that stopped at 4, and in none of the 85 that stopped at 5 or 6. Most of this is a [swing in the score](#2-the-odd-even-swing).
- **Our own moves and the null move matter less.** The null-move check added with `NQ` seems to have done its job.

**Quiet replies are the weak class.** Of the 226 turns, 161 were followed by an opponent who had already seen half of the gain. This is
where the policy ranks the reply they played:

| Reply | Turns | First | Top 5 | Top 10 | Top 20 | Top 30 | Top 60 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Capture, with exact reranking | 70 | 47% | 81% | 87% | 91% | 94% | 97% |
| Quiet, with exact reranking | 89 | 10% | 47% | 63% | 72% | 81% | 87% |
| Quiet, Full50 alone | 89 | 12% | 36% | 56% | 67% | 74% | 83% |

This flatters the policy, because the replies were chosen by agents that use it. In 28 turns, opening the reply
list lowered the score of the move we had played by half the fall. The best reply then ranked beyond 30 in 15 of them, and beyond 100 in 9:

| Slot, ply, depth | Our move | Reply | Policy rank | Our score drops by |
|---|---|---|---:|---:|
| 21613, 474, 6 | 27,12-27,11 | Great General 31,16-31,11 | 382 of 835 | 968 |
| 21671, 471, 6 | 4,20-8,24-12,20 | Running Rabbit 32,34-24,26 | 165 of 516 | 719 |
| 21696, 173, 5 | 13,17-13,20 | Vice General 18,31-10,23 | 442 of 609 | 633 |
| 21667, 83, 5 | 32,3-33,4 | Vice General 18,31-0,13 | 419 of 630 | 567 |
| 21760, 336, 6 | 24,12-23,11 | Strong Chariot 22,25-23,26 | 43 of 742 | 1,492 |

[All 28](results/omitted_replies.json). The opponent found the same reply in 13.

## 2. The odd-even swing

| Leaders' recorded scores, plies 1–100 | Depth 3 | 4 | 5 | 6 |
|---|---:|---:|---:|---:|
| Search score minus the board now | −80 | +272 | −59 | +218 |
| Search score minus the board seven plies later | −84 | **+212** | **−116** | +56 |

The same comparison for plies 101–300 gives +85 at depth 4 and −39 at depth 5. After 300 it is under 20 everywhere.
[Earlier work](../search_control_study_20261230/README.md#5-scores-swing-between-odd-and-even-depths-mostly-in-the-opening) found the swing at half
this size in older agents. The static score at a quiet leaf ignores whatever the side to move could take next.

**It does not make depth 5 choose better moves than depth 4.** I scored the best move after each iteration on 240 fresh
ordinary positions:

| Iteration | Gain, points | Mean time |
|---|---:|---:|
| 2 to 3 | +41.9 [+32.6, +52.2] | 0.2 s |
| 3 to 4 | +4.1 [−1.4, +10.2] | 0.4 s |
| 4 to 5 | +0.8 [−4.5, +6.5] | 1.3 s |
| 5 to 6 | −5.7 [−14.8, +2.2] | 2.1 s |

The judges look about as far as depth 4 or 5 themselves, so they can miss what the last rows are worth. Even so, a clock that pays
for odd depths and skips even ones gained nothing clear, +1.8 [−2.5, +6.4].

The repair belongs in the evaluator. `policy_v5.1` already tests a tempo bonus (`Temp`), and the range capturer study is testing
a credit for capturing slides at quiet leaves. Measure this table again on whichever wins.

## 3. False mates

**Slot 21592 is not a search bug.** After White's Tengu goes `16,10-26,20-29,17` at ply 870, Black's quiet Shitennou move
`27,10-29,12` is reported as a forced win at depths 4 to 7. It is not one. With every reply allowed, the same move at depth 4 is worth
−3,779 to Black. The defences start with the quiet Great General move `3,21-9,15`, which the policy ranks
372nd of 1,245. White did not find one either, and lost five plies later. The mate score that vanished at greater depth in the mate-aware agent
came from the same gap: another reply entered the list.

This is common. The five leaders made 353 new claims of a forced win in all splits, and took back 45 of them, 13%, on their next turn. The rule
`mv` does one thing: when every listed move loses by force, it tries the omitted ones until one survives.

| Positions, 1 second | Leader | Leader, `mv` | With `shitennou_mates` | With both |
|---|---:|---:|---:|---:|
| Claimed win, withdrawn in the game (34): still claims it | 24 | 6 | 21 | **8** |
| Claimed win, kept in the game (50): still claims it | 39 | 32 | 42 | **40** |
| Claimed loss, withdrawn (9): still claims it | 5 | 3 | 2 | 2 |

**Expect little Elo.** Most false wins come from a side already about 5,400 points ahead. The [royal study](../royal_safety_20261231/README.md#what-did-not-help)
found the same rule saved few royals by itself. It never fires unless a whole list loses by force, so it is nearly free. On 219 ordinary and
tactical positions it changed 3% of moves, for −0.8 points [−1.6, −0.2], so it does need the match below before it ships.

## 4. What I tried

On 217 positions, 100 ordinary and 117 around a quiet move that prepared a large capture, I removed each kind of pruning at the depth the live clock had reached. Two longer
searches with different pruning then judged every chosen move.

| Removed, same depth | Better / worse | Gain a move | Time |
|---|---:|---:|---:|
| **Reductions at the root** | 35 / 12 | **+6.7 [+0.6, +12.4]** | ×1.6 |
| Limit on opponent's replies (60) | 8 / 4 | +1.9 [−3.1, +7.1] | ×1.2 |
| Narrowing of the root list | 25 / 15 | +1.7 [−3.2, +6.0] | ×1.4 |
| Hopeless-pass filter | 23 / 20 | +1.6 [−3.3, +6.9] | ×2.2 |
| Root shortlist | 41 / 26 | +1.5 [−4.6, +7.5] | ×2.4 |
| Limit on our own later moves (30) | 7 / 4 | +0.4 [−1.2, +2.2] | ×1.1 |
| Reductions below the root | 16 / 24 | −1.6 [−8.6, +5.9] | ×1.9 |
| Null move | 2 / 10 | −3.2 [−6.5, −0.7] | ×1.1 |

Only root reductions cost something measurable, and they are worth what they cost. The rest of the table is the same clock for every version:

| Same clock | Gain a move |
|---|---:|
| No reductions at the root | −1.9 [−10.4, +6.6] |
| No reductions for the first 8 root moves | +2.3 [−1.9, +7.6] |
| All legal opponent replies | +3.8 [−2.2, +10.5] |
| 150 more opponent replies, searched three plies shallower (`tail`) | +2.3 [−1.4, +7.0] |
| Six best captures always in the reply list | +2.1 [−0.1, +5.1] |
| No reduction for quiet moves that make a new threat of 150 | −2.9 [−8.4, +2.2] |
| No reduction for quiet moves that meet one | −0.6 [−2.1, +0.8] |
| After a failed pass, add four moves that meet its refutation | −1.4 [−2.9, −0.2] |
| Null move must survive the opponent's best capture | −0.4 [−2.9, +2.5] |

Making or meeting a threat is the usual reason to look harder at a quiet move, and the last four rows are the standard forms of it. Here
they did not help: threats are so common that protecting them costs about a quarter of a ply.

**A final check looked good until it paid for its time.** It searches the chosen move one ply deeper, and looks for another if the score
falls by more than 60 below the last score of the same parity. Given 0.56 s extra it gained +4.7 [0.0, +10.1]. Giving the plain search
1.0 s extra gained +5.8 [−0.5, +13.0]. In matches I cut its ordinary budget to 60% to pay for it, which cost 0.36 plies.

| Match against rank 1, same clock | Mean depth, new / base | Games | Expected score | Ahead / behind by 300 |
|---|---:|---:|---:|---:|
| `tail` | 4.17 / 4.26 | 40 | 50.1% [47, 54] | 13 / 16 |
| MATCHROW2 |
| Final check | 3.88 / 4.24 | 40 | **46.1% [44, 48]** | 7 / 16 |
| Both | 3.78 / 4.23 | 38 | 46.3% [44, 49] | 11 / 15 |

Starts are level positions from different pairings, both colors, 80 plies on a running clock. A broader three-second search scores the end, turned into an
expected score by 1 / (1 + e^(−lead / 1400)). Another study suggested re-searching the reply to a chosen general move. This is that
idea for every piece, and it did not pay.

## What to run

| Priority | Entrant | Parent | Games |
|---:|---|---|---:|
| 1 | Rank 1 with `shitennou_mates` and `mv` | `pol5.1_R20_B_ED_M` | 100 from the opening as a safety check, then the [435 royal starts](../royal_safety_20261231/README.md#a-targeted-match) |
| 2 | Rank 1 with a policy retrained as below | Rank 1 | 200 |

I would not enter `tail` with today's policy, any threat-based reduction rule, the final check, or a parity clock.

### The training round I would run

The policy learns from scored alternatives for the side to move. It sees few positions where a quiet reply decides something and it
ranked that reply low. Those can be found cheaply:

1. **Mine.** Take a played move from ordinary turns, never chosen by what happened later. Score it at depth 5 or 6 with today's reply list and with all legal replies.
   Keep it if the score falls by 150 or more. That happened in 5 of 137 ordinary turns.
2. **Label.** Search the position after the move with every reply allowed, and store the scores of the best reply, the policy's
   top 30 and 30 random others. The reply that was missed is the positive, and the top 30 are the hard negatives.
3. **Mix.** Add nine ordinary positions for each mined one, so the policy does not learn that quiet moves usually win.
4. **Stop early.** Continue only if quiet replies in the top 20 rise from 72% to 85% on the holdout collapses, while captures stay above 90%.

At about 6 s a turn for both searches, four cores check 2,400 turns an hour and find about 90 examples. Two nights give roughly 1,500. A second source is
where the leaf disagrees: the big quiet moves missed above are often by Great, Vice and Bishop Generals. If the range capturer
credit works, give the same quantity to the policy as an input.

**Further out.** Let a small network choose how much depth a reply gets, trained on whether that reply was a refutation. Do this only after the round
above, because a [similar rule](../tree_search_20261231/README.md#4-using-the-policy-more-inside-alphabeta) driven by today's policy gained nothing.

## Examples from the brief

- **21592**, plies 870 and 871: a false mate, [explained above](#3-false-mates).
- **21545**, plies 152–156: Black could see it. At 153 the leader's fresh search prefers `21,9-21,12` and expects about −395 at depth 6. With 60 replies the
  score is −553 and the choice is `13,9-13,24`. The missing knowledge is what White has after the first sweep, two quiet moves further on.
- **Setups in general.** I followed 1,850 quiet setups that ended up winning 150 or more. When the sweep came two plies later, the defender's score one turn
  before the setup already held half of the loss 33% of the time, and right after it 61%. With eight to twelve plies to go, it was 19% and 26%.
  These were selected by their outcome, so read them as an upper bound on how much was there to see.

## Limits

- **One evaluator.** Agents, judges and the final scoring share 6Cm and its prices. A quiet move that all of them undervalue is invisible here.
- **Shallow judges.** They completed depth 5.0 and 4.2 on average. In 217 positions, eight times the thinking time did not look better to them (+0.5 [−7.7, +8.0]).
- **Small matches.** 40 games can show a loss of four points in a hundred and cannot show a gain of two. Games stop after 80 plies.
- **A slower machine.** On a four-core 2.1 GHz container, one second reaches 4.2 to 4.7 plies. The leaders reach about 5.1 in the tournament, where missing replies matter
  more. MACHINELINE
- **Mistakes were selected by outcome.** The ordinary turns are the control. Their count of falls uses a fixed 150 instead of half of the fall.
- **The holdout** was used for nothing except the count of false mate claims, which pools all splits. No candidate earned a confirmation run.
- **Many versions.** I tried 17 on overlapping positions, so one interval that just excludes zero means little.

## Reproduce

`python3 tables.py` prints the tables from [results](results), or name a section: `ablation`, `equal`, `collapses`, `replies`, `check`, `iterations`, `swing`, `claims`,
`matches`. Standard library only. `swing` also needs the policy kit from #371 beside this folder.

[lab.patch](lab.patch) adds the switches and a bench, `quiet_lab`. With no switches set it chose the same move with the same node count as
the unpatched engine in 12 of 12 depth-4 searches. Never use it in the tournament.

```sh
here=$PWD/benchmarks/quiet_search_20261231
work=$(mktemp -d)
git worktree add --detach "$work/repo" cfa65c7
git -C "$work/repo" apply "$here/lab.patch"
(cd "$work/repo" && cargo build --locked --profile lab --bin quiet_lab)
python3 "$here/lab.py" games study > "$work/games.jsonl"
python3 "$here/lab.py" collapses study > "$work/tasks.jsonl"
bench=$work/repo/target/lab/quiet_lab
"$bench" run "$work/games.jsonl" "$work/tasks.jsonl" VERSIONS.json 0 1 > runs.jsonl
"$bench" judge "$work/games.jsonl" CANDIDATES.jsonl JUDGES.json 0 1 > judged.jsonl
"$bench" match "$work/games.jsonl" STARTS.jsonl VERSIONS.json 0 1 80 > games.out
```

`VERSIONS.json` lists `{"name", "model", "sw", "bank" or "ms", "depth"}`. [versions.json](versions.json) has the ones used here. Models come from the kit's `model` command. The two judges are
rank 1 with control `NQ` and wide lists, and recipe `ThreatLMR` with control `NQ`, which has no shortlist. `src/search/lab.rs` in the patch describes every switch.
In a match the first version is the base and the second scores the final position.
