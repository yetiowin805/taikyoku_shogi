# Which quiet moves does the search miss, and what would fixing it be worth?

31 December 2026 · Offline study answering question 4 of the
[policy kit](../policy_four_20261231/quiet.md). Experiments ran on `cfa65c7`. One finding became an opt-in engine setting, `recheck_losses`.

## Short answer

**Another ply of search is worth more than any selection rule I could find.** Rank 1 with four times the thinking time scored
60.8% [55, 67] against itself, and that bought one ply. Our agents do miss quiet replies, and the deeper they look the more that matters,
but missing replies cost at most about 16 Elo. Sixteen search rules and a retrained policy won nothing at equal time.

| | Direction | What it could be worth | Status |
|---:|---|---:|---|
| 1 | [**Make the search faster**](#1-what-a-ply-is-worth) | About 38 Elo for each doubling | Largest lever, and mostly engineering |
| 2 | [**Recheck a forced loss before giving up**](#2-games-given-away) | **About 5 Elo** [2, 9] | Ready to test. Opt-in setting `recheck_losses` |
| 3 | [**Spend the whole clock**](#1-what-a-ply-is-worth) | About 10 Elo | [Tested since](../search_limits_20270101/README.md#the-clock): no gain on holdout games. The leaders finish with 30 of their 60 seconds unused |
| 4 | [Find every quiet reply](#3-where-a-real-mistake-comes-from) | At most 16 Elo | A ceiling. Nothing I tried came close to it |
| 5 | [Retrain the policy with better inputs](#5-can-the-policy-be-better) | Under 20 Elo by this route | Better on paper, not in games |
| 6 | [Fix the defended-capture bug](#5-can-the-policy-be-better) | About 0 | Real, but retraining with the fix gained nothing |
| 7 | [New search rules](#6-search-rules) | 0 or less | Drop |

Of the first four rows, only row 1 was measured in games. It comes from 16 games of 80 plies, so the doubling could be worth 18 to 60. Rows 2 to 4 are estimates from recorded games and explained below.
Brackets are 95% intervals from resampling whole pairings or starts. For scale, a Hook Mover is worth about 1,600 points.

## 1. What a ply is worth

| Rank 1 against itself, from 8 level starts | Mean depth | Games | Expected score | Ahead / behind by 300 |
|---|---:|---:|---:|---:|
| 4 s added a move, against 1 s | 5.10 / 4.00 | 16 | **60.8% [55, 67]** | 8 / 2 |

Recorded games point the same way. In the study games a top-five agent's score collapses 573 times, as defined [below](#3-where-a-real-mistake-comes-from). Each collapse
turned into lost expected score adds up to 18.6 points in 100 for every game one of them played. That is what an agent
with no such mistakes could gain at most, about 135 Elo. Allowing for how often each cure reveals the collapse:

| Cure | Ceiling, points in 100 | Elo |
|---|---:|---:|
| One more ply everywhere, after removing the odd-even swing at depth 4 | 7.1 | 50 |
| Every legal reply at the same depth | 2.4 | 16 |

**Where the time goes.** In two depth-5 searches the last two plies took most of the work, and the policy took a quarter. So even a
free policy would be worth only about 1.3 times the speed. Limiting quiet moves to 15 in the last two plies gave 1.2 times.
There is no single large saving left in the selection rules. The larger steps are cheaper capture generation and attack tests.

**The clock is an easy part of this.** The median leader ends its game with 30 of its 60 seconds left, and a typical move takes 0.95 s early and 0.8 s late.
Spending those 30 s over the first 120 moves would give each about 1.2 times the time. I did not play this, because it needs whole games to judge
and is too small for the matches I can run here.

## 2. Games given away

**The leader sometimes believes a false forced loss and plays a move that really does lose.** From depth 3 the root searches a shortlist.
If everything on it loses by force, the agent reports a lost game and plays one of those moves, though the saving move may simply not be on the list.

The five leaders called their game lost 130 times in the 561 games. Asked again with one second, rank 1 repeats the claim on 109 of them. Searching the
omitted root moves found a way out in 28. I checked 22 with a six-second search that has no shortlist. In 17 the move the leader plays does
lose by force, and the new one does not:

| Slot, ply | The leader plays, mated | With the recheck | Worth to the mover |
|---|---|---|---:|
| 21661, 574 | 25,12-25,0 | 25,12-17,20 | +3,668 |
| **21592, 872** | 29,17-18,6 | 3,21-9,15 | +3,418 |
| 21801, 66 | 2,33-2,34 | 2,27-1,27 | +2,308 |
| 21679, 297 | 5,27-20,27 | 22,26-22,28 | +527 |
| 21357, 306 | 16,6-16,5 | 18,34-19,34 | −35 |
| 12 others | | | −516 to −6,676 |

In 16 of the 17 the recorded game has the same losing move and ends within five plies. Turned into expected score, the saved positions are worth 1.3 points in 100 for
each of the 474 games a leader played [0.6, 2.2], or about 9 Elo.

**Playing on halves that estimate.** I took all 28 turns where the recheck changes the move and let rank 1 play itself for up to 100 plies, with the recheck on one side and
then on the other. Without it the mover was mated in 27 of 28, 18 of them within five plies and all within 14. With it the mover was still standing after 100 plies in 14, usually behind, and was
mated in the other 14. That is a total score of 4.4 against 0.7, or **0.8 points in 100 a game [0.3, 1.4], about 5 Elo**. Slot 21592 is among those still lost.

`recheck_losses` repeats the depth once with every legal root move when the listed ones all lose by force. Otherwise it does nothing, so ordinary moves cost
no time. On those 109 turns it took 1.35 s a move instead of 1.09 s. Of the other five I checked, the new move loses as well in four, and is the same move in one.

**The same idea was tried in the [royal attack study](../royal_attack_20261231/README.md#the-defender)**, which saw it hold more positions and gain nothing in matches
(49.4% ± 0.8) from starts just after a Shitennou promotes. Those starts rarely contain this mistake and the side that finds the move is usually far behind. Over whole games
the gain is too small to see without about 5,000 of them, so judge it by the count of believed losses, not by rating.

**Slot 21592 is this mistake, not a search bug.** After White's Tengu goes `16,10-26,20-29,17` at ply 870, Black's quiet Shitennou move
`27,10-29,12` is reported as a forced win at depths 4 to 7. It is not one. With every reply allowed it is worth −3,779 to Black at depth 4. The defences
start with the quiet Great General move `3,21-9,15`, which the policy ranks 372nd of 1,245. White, one of the leaders and far ahead, could not see them either. It
believed the mate, played `29,17-18,6` and was mated three plies later. The mate score that vanished at greater depth in the mate-aware agent came from the same gap: another
reply entered the list.

**False wins are common too.** The leaders made 353 new claims of a forced win and took back 45 of them, 13%, on their next turn. A second rule, `mv`, doubts losses inside the tree as well.
With one second it cut false wins from 24 to 6 of 34, but it also lost 7 of 39 real ones, and on ordinary positions it cost 0.8 points a move [0.2, 1.6]. I would leave it out.

## 3. Where a real mistake comes from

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
  turns that stopped at 4, and in none of the 85 that stopped at 5 or 6. Most of this is a [swing in the score](#4-the-odd-even-swing).
- **Our own moves and the null move matter less.** The null-move check added with `NQ` seems to have done its job.

**Quiet replies are the weak class.** Of the 226 turns, 161 were followed by an opponent who had already seen half of the gain. This is
where the policy ranks the reply they played:

| Reply | Turns | First | Top 5 | Top 10 | Top 20 | Top 30 | Top 60 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Capture, with exact reranking | 70 | 47% | 81% | 87% | 91% | 94% | 97% |
| Quiet, with exact reranking | 89 | 10% | 47% | 63% | 72% | 81% | 87% |
| Quiet, Full50 alone | 89 | 12% | 36% | 56% | 67% | 74% | 83% |

This flatters the policy, because the replies were chosen by agents that use it. In 28 turns, opening the reply
list lowered the score of the move we had played by half the fall. The best reply then ranked beyond 30 in 14 of them, and beyond 100 in 9:

| Slot, ply, depth | Our move | Reply | Policy rank | Our score drops by |
|---|---|---|---:|---:|
| 21613, 474, 6 | 27,12-27,11 | Great General 31,16-31,11 | 382 of 835 | 968 |
| 21671, 471, 6 | 4,20-8,24-12,20 | Running Rabbit 32,34-24,26 | 165 of 516 | 719 |
| 21696, 173, 5 | 13,17-13,20 | Vice General 18,31-10,23 | 442 of 609 | 633 |
| 21667, 83, 5 | 32,3-33,4 | Vice General 18,31-0,13 | 419 of 630 | 567 |
| 21760, 336, 6 | 24,12-23,11 | Strong Chariot 22,25-23,26 | 43 of 742 | 1,492 |

[All 28](results/omitted_replies.json). The opponent found the same reply in 13.

## 4. The odd-even swing

| Leaders' recorded scores, plies 1–100 | Depth 3 | 4 | 5 | 6 |
|---|---:|---:|---:|---:|
| Search score minus the board now | +47 | +306 | −27 | +251 |
| Search score minus the board seven plies later | −29 | **+219** | **−109** | +53 |

The same comparison for plies 101–300 gives +94 at depth 4 and −41 at depth 5. After 300 it stays within about 40.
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

## 5. Can the policy be better?

**The defended-capture bug is real.** `is_position_attacked_by_color` answers no whenever the asking side's own piece stands on the square. The policy uses it to
ask whether a piece is defended, so it has never seen one that is: in its training data, "the moving piece is defended" is true in 3% of rows. The development study found this.

**Do not fix it on its own.** Today's networks learned around it. With correct inputs and no retraining, the root list's misses double.

**Retraining with the fix gained nothing.** I labelled 3,164 positions with a depth-3 search of every legal move. Half are turns from games, and
half come after a move the leader ranked in its top 25, which is what a search meets. Of them, 85 follow a real collapse. Then I trained the last
network eight ways and tested on 260 positions from other pairings, labelled one ply deeper:

| Inputs to the network | Misses at 10 moves | At 20 | Gain at 20 |
|---|---:|---:|---:|
| Leader, as it is | 17.6 | 10.3 | |
| Leader, fix switched on without retraining | 32.5 | 20.1 | −9.8 [−15.1, −4.7] |
| Retrained, same inputs | 13.7 | 9.4 | +0.9 [−1.0, +3.1] |
| Retrained, sees defended pieces | 14.6 | 9.2 | +1.1 [−1.0, +3.5] |
| **Retrained, with `probe`** | 14.1 | **8.1** | **+2.2 [+0.1, +4.7]** |
| Retrained, with both | 13.6 | 8.4 | +1.9 [−0.3, +4.5] |
| From zero, same inputs | 24.7 | 13.4 | |
| From zero, sees defended pieces | 23.7 | 14.4 | |
| From zero, with `probe` | 21.3 | 12.8 | |
| From zero, with both | 20.7 | 11.3 | |

"Points missed" is the gap between the best move and the best one on the list, capped at 300.

**The useful inputs are the engine's own.** `probe` makes each candidate move, and records the change in the position score, the result of the capture search, and
what the mover threatens if the opponent passes. It costs about as much as the capture counts the leader already uses.

**It still did not win games:**

| Match against rank 1, same clock | Mean depth, new / base | Games | Expected score | Ahead / behind by 300 |
|---|---:|---:|---:|---:|
| Retrained with `probe` | 4.43 / 4.25 | 44 | 48.3% [43.8, 52.7] | 13 / 19 |
| The same, with faster settings | 4.33 / 4.20 | 40 | 48.4% [44.4, 52.4] | 13 / 18 |

The faster version also lists 15 replies, tries 15 quiet moves in the last two plies and uses the recheck. So a better list by a depth-3 teacher is not a better player. Two other
facts agree. A depth-3 search of every legal root move chose no better than the leader's one second, +4.6 points [−8.4, +18.5] on 98 turns. And in the tournament, the five agents
whose only change was a network trained on 50,000 positions instead of 4,000 average about 100 points below their parents, though those ratings are noisy. **More labels of this kind are not the
way forward.**

## 6. Search rules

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
| `tail`, both with 2 s a move | 4.72 / 4.87 | 16 | 47.5% [42, 54] | 5 / 8 |
| Final check | 3.88 / 4.24 | 40 | **46.1% [44, 48]** | 7 / 16 |
| Both | 3.78 / 4.23 | 38 | 46.3% [44, 49] | 11 / 15 |

Starts are level positions from different pairings, both colors, 80 plies on a running clock. A broader three-second search scores the end, turned into an
expected score by 1 / (1 + e^(−lead / 1400)). Another study suggested re-searching the reply to a chosen general move. This is that
idea for every piece, and it did not pay.

## What to run

| Priority | What | How |
|---:|---|---|
| 1 | Rank 1 with `recheck_losses` and `shitennou_mates` | 100 games from the opening as a safety check, then keep it in every new agent. Count believed losses that a slow search escapes |
| 2 | Spend the bank faster, for example 1/40 of it a move instead of 1/100 | 400 games against the same agent |
| 3 | Measure speed changes by games at 1, 2 and 4 seconds first | 100 games a pair would show whether a doubling is worth 20 or 60 Elo |

I would not enter the retrained policy, `tail`, any threat-based reduction rule, the final check, or a parity clock.

**Larger ideas, in the order I would try them**

1. **Speed as a project.** One ply is worth about 75 Elo and costs four to five times the nodes. Captures and attack tests near the leaves are the target. A change that keeps
   every move and node count needs no strength test.
2. **Teach the policy from results, not from shallow scores.** Play both the policy's first choice and its rivals on from the same position, and train on which one scored better. That
   measures what the depth-3 teacher cannot see. Compare it on positions first: it must beat the leader's one-second move there, which my teacher did not.
3. **Let a network set the depth of each reply**, trained on which replies changed the result of a deeper search. A [similar rule](../tree_search_20261231/README.md#4-using-the-policy-more-inside-alphabeta)
   driven by today's policy gained nothing, so this needs the second idea first.

## Examples from the brief

- **21592**, plies 870 to 872: two false mates in a row, [explained above](#2-games-given-away).
- **21545**, plies 152–156: Black could see it. At 153 the leader's fresh search prefers `21,9-21,12` and expects about −395 at depth 6. With 60 replies the
  score is −553 and the choice is `13,9-13,24`. The missing knowledge is what White has after the first sweep, two quiet moves further on.
- **Setups in general.** I followed 1,850 quiet setups that ended up winning 150 or more. When the sweep came two plies later, the defender's score one turn
  before the setup already held half of the loss 33% of the time, and right after it 61%. With eight to twelve plies to go, it was 19% and 26%.
  These were selected by their outcome, so read them as an upper bound on how much was there to see.

## Limits

- **One evaluator.** Agents, judges and the final scoring share 6Cm and its prices. A quiet move that all of them undervalue is invisible here.
- **Shallow judges.** They completed depth 5.0 and 4.2 on average. In 217 positions, eight times the thinking time did not look better to them (+0.5 [−7.7, +8.0]),
  though four times the time clearly won games. So the tables of points a move can miss a real gain, and the matches count for more.
- **Small matches.** I planned more games for several rows and stopped early when a result looked settled or the machine restarted.
  40 games can show a loss of four points in a hundred and cannot show a gain of two. Games stop after 80 plies.
- **A slower machine.** On a four-core 2.1 GHz container, one second reaches 4.2 to 4.7 plies. The leaders reach about 5.1 in the tournament, where missing replies matter
  more.
- **Mistakes were selected by outcome.** The ordinary turns are the control. Their count of falls uses a fixed 150 instead of half of the fall.
- **The holdout** was used for nothing except the count of false mate claims, which pools all splits, and the losses in section 2, which do too. No candidate earned a confirmation run.
- **Many versions.** I tried 16 rules on overlapping positions, so one interval that just excludes zero means little.

## Reproduce

`python3 tables.py` prints the tables from [results](results), or name a section: `ablation`, `equal`, `collapses`, `replies`, `check`, `iterations`, `claims`,
`losses`, `root`, `matches`, `playouts`. Standard library only. `lab.py` prints the rest from the policy kit: `swing`, `setups`, `budget` and `clock`, each followed by `study`.
`policy.py train` repeats section 5 in about ten minutes and needs NumPy and PyTorch.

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
