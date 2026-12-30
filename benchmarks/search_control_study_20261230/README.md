# Where a one-second search loses value

This study answers the [search handoff](../search_control_20261229/README.md). It asks where the
policy agents lose value within a move's time, and which changes win some of it back. Nothing here
changes the engine or adds an agent.

## Short answer

**The next gains are below the root, not in the shortlist.** Full60H's chosen move is worth about 32
points less than the best move any of five searches found. Only about 2 of the 32 come from a better
move missing from the root list. Most of the rest is depth, or a move misjudged a few plies down.

| | Direction | Evidence | Next step |
| ---: | --- | --- | --- |
| 1 | [**Find escapes from check faster**](#2-in-check-half-the-time-goes-to-finding-legal-escapes) | Slow positions went from 3.28 to 3.89 plies in the same time. Same escapes in about 30,000 comparisons | Build it, ideally by generating escapes directly |
| 2 | [**Check tactics after a pass, and pay for it at the last two plies**](#3-the-null-move-trusts-a-score-that-ignores-hanging-pieces) | +6.1 points a move [+1.5, +10.7] in the same time, 600 positions. 59% [54, 64] in 96 short games | One agent in the tournament. Watch its last royal |
| 3 | [**A clock that buys depth, not seconds**](#4-the-clock-pays-the-same-for-shallow-and-deep-searches) | The iteration from depth 2 to 3 is worth 65 points a second, from 4 to 5 about 5. A depth-3 floor chose about equally good moves in 28% less time | Replay on full games, then one agent |
| 4 | [**Learn from regrets**](#continuing-improvement-through-iterative-learning) | The worst tenth of positions holds most of the loss. Searches that stopped early hold 63% of it on the holdout, from 42% of positions | One small batch from existing games, to see if it finds enough |

**What I would not do now:** wider or dynamic root lists, a network for refutations, a new reduction
rule for the odd-even swing, or cheaper last plies for depth alone. [Details](#what-did-not-work).

Brackets are 95% intervals. For scale, a Hook Mover is worth about 1,600 points.

## How I measured things

- **Agents.** Full60H, Reply20H and their parent, all with the 6CmW10 evaluator.
- **Positions.** Development used the 26 [corrected games](../eval_handoff_20261229/README.md) played before
  [the promotion change of PR 351](https://github.com/yetiowin805/taikyoku_shogi/pull/351), searched with today's rules. The holdout used the 18
  [timed games](../search_control_20261229/README.md) played after it. I ran the holdout only after choosing what to test.
- **Same time.** Each version searched each position once under the real clock rule with 18 s in the
  bank, one search per core. Versions of one position ran back to back.
- **Judging.** Longer searches scored the position after each chosen move. The difference between two
  versions is averaged over two judges and capped at 300 points per position.
- **Two judges with different habits.** `J_full` is the parent with no policy. `J_mat` drops the network
  too, and uses the check from finding 3, which may favour that change. For finding 1 and the development
  half of finding 4, the second judge was Full60H itself (`J_pol`), which may favour policy agents.
- **Intervals** resample whole games, because positions from one game are related.

Judged points are not wins. A shared evaluator has shared blind spots, and only games settle
strength.

## Findings

### 1. Most of the loss is below the root

I ran five searches on 140 positions and scored every move they chose. Then I asked, for each loss,
whether the better move was on the list, and whether a full-width search of the same depth would
have preferred it.

| Where Full60H's loss comes from | Points a move | Share |
| --- | ---: | ---: |
| On the list, misjudged below the root | 12.1 | 38% |
| Horizon: a full-width search of the same depth makes the same mistake | 11.5 | 36% |
| Stopped at depth 1 or 2, before the policy is used (3 positions) | 4.7 | 15% |
| Never on the root list | 1.6 | 5% |
| Narrowed away at depth 4 or 5 | 0.7 | 2% |
| Not classified | 1.0 | 3% |
| **Total** | **31.6** | |

This limits what dynamic root widths can win. It is a lower bound on the shortlist problem, because
a good move that none of the five searches chose is not counted. Two of the five searches were the
parent's, which uses no policy.

With six seconds, Full60H's loss falls to 12.9. That gain is concentrated. I compared the move
today's clock would play with the move after six seconds:

| | Development, 139 | Holdout, 200 |
| --- | ---: | ---: |
| Longer search 50 or more points better | 12.9% | 5.5% |
| Longer search 50 or more points worse | 2.9% | 3.0% |
| Share of the loss in the worst tenth of positions | 78% | 88% |
| Stopped at depth 3 or less: share of positions, share of the loss | 41%, 90% | 42%, 63% |
| Better by 50 or more, if stopped at depth 3 or less / deeper | 28% / 2% | 7% / 4% |

Stopping shallow looked like an excellent warning sign on development games. On the holdout it is a
weak one.

### 2. In check, half the time goes to finding legal escapes

When the last royal is in check, the engine searches only moves that resolve it. To find them,
`moves_resolving_last_royal_check` generates every legal move, often 700 to 1,500, and makes and
unmakes each one. In most positions that is rare. In some it is nearly all the search does.

In the [timed games](../search_control_20261229/README.md), 4.4% of policy moves took more than five
times the median time per node of the policy agents. They came from 16 of 18 games and completed
2.65 plies on average, against 4.49 overall. Of the 394 policy moves that stopped at depth 1 or 2,
255 cost more than twice the median per node.

I tested a filter that runs before the make and unmake. It finds the attacker, then keeps only moves
of the royal, promotions, moves that land where they could block, and moves whose path hits the
attacker or the enemy's last royal.

| Same clock, 18 s in the bank | Slow moves (96) before | after | Other moves (96) before | after |
| --- | ---: | ---: | ---: | ---: |
| Time spent finding escapes, mean | 52% | 34% | 14% | 8% |
| Completed depth, mean | 3.28 | 3.89 | 3.83 | 3.94 |
| Stopped at depth 1 or 2 | 44% | 20% | 10% | 9% |

It returned the same list as the old code in about 30,000 comparisons with both run side by side.
Ties between equal moves can still resolve differently, because undoing a move reorders the piece
list. At depth 4 the chosen move was the same in 43 of 47 ordinary positions. The change adds no
judgement about moves, so it is the safest one here. An [earlier evasion
filter](../line_occupancy_20261224/README.md) gained only 0.7% on six positions. The cost sits in a
few percent of positions, so a small benchmark can miss it.

**A filter is not enough for the worst case.** In slot 20429 a policy agent was 2,200 points ahead
and under repeated checks. It answered about ten of them with searches that completed only two or
three plies, and the game was drawn by repetition. On those positions the filter cut the typical
time by 39%, but escapes still took 75% of it, and 11 of the 13 searches stopped at depth 2, as
before. Building escapes directly, from the attacker's line and the pieces that can reach it, should
help much more.

### 3. The null move trusts a score that ignores hanging pieces

With two or three plies left, the engine tries passing. If the static score after the pass still
beats beta, it cuts the branch. It does not ask whether the opponent can now take something. The
[code notes](../../src/README.md) list this as a known cost, and an [earlier
review](../search_review_20261224/README.md) doubted that score more than the pass itself.

I tested a quiescence search at that point, run only when the static score would have cut. Alone, it
takes a third more time to reach depth 4. So I paired it with a cheaper way through the last two
plies, close to the ["pass and rescues"
search](../search_directions_20261225/README.md#41-search-only-the-moves-that-matter) tried before:

1. Search captures and major promotions.
2. Score a pass. If the pass is 20 points short of alpha (40 with two plies left), search only
   moves of attacked pieces, killers, and moves with good history.
3. Try the reply that refuted the previous sibling first.

| Same clock as the base | Positions | Depth, base 3.7 | Gain a move | Better / worse |
| --- | ---: | ---: | ---: | ---: |
| Quiescence after a pass, development | 282 | 3.64 | +4.1 [−1.6, +9.8] | 21 / 12 |
| Quiescence after a pass, holdout | 318 | 3.64 | +2.7 [+0.2, +5.5] | 18 / 14 |
| Cheaper last two plies only, development | 282 | 4.72 | −3.4 [−9.1, +1.9] | 37 / 46 |
| **Both, development** | 282 | 4.50 | +5.4 [−1.9, +12.9] | 44 / 44 |
| **Both, holdout** | 318 | 4.60 | **+6.6 [+1.2, +12.2]** | 46 / 34 |
| **Both, all** | 600 | | **+6.1 [+1.5, +10.7]** | |

**The check is what helps.** The cheaper plies add almost a full ply, and by themselves the moves
got no better. Adding the check to them gained 9.3 points a move [+3.2, +15.6] on the same
positions. The check without the cheaper plies gained +3.3 [+0.1, +6.4] over all 600. More depth is
worth little while the search still trusts a bad shortcut.

The gain was largest in the first 100 turns, +16.6 [−1.0, +34.8], on only 124 positions.

**A simpler fix may do.** On 300 other opening positions, not passing at all at those two depths
gained +7.9 [+1.7, +15.6], and the quiescence check alone +6.4 [−0.7, +14.7]. That was for Full60H.
In the parent I tried the check only together with a correction from finding 5, and the pair gained
nothing, −0.6 [−5.1, +3.5].

**Short games agree, with a warning.** Both parts together played the base from 48 level positions,
colours swapped, for 100 plies on a running clock.

| 96 games | Ahead / level / behind | Score |
| --- | ---: | ---: |
| By 700 points or more | 40 / 34 / 22 | 59.4% [54.3, 63.5] |
| By 1,500 points or more | 14 / 73 / 9 | 52.6% [47.6, 57.8] |
| Ended by capturing the last royal | 1 won, 3 lost | |

It reached 4.45 plies against 3.60 with the same time left. I then replayed the four openings that
had ended by capture, eight times each. The new version won one and lost four of the games that
ended that way. Two of its losses and its one win came from the same quiet threat, about six plies
deep, so the base falls for it too.

**A warning from our own history.** An earlier [cap on quiet
moves](../policy_v2_study_20261229/README.md#more-depth-did-not-mean-better-moves) also made the
last plies cheaper. It scored about 66% in short scratch matches, and then its 15 agents averaged
1,866 in the tournament against 2,013 for their parents. The cheaper plies here are the same kind of
idea, kept safer by the check and the rescue moves. The check itself is the part I trust more.

I also tested both parts on real danger: the loser's last six decisions before each forced win in
the 40 decided games, 240 positions.

| Version | Moved into a forced loss | New / avoided against the base |
| --- | ---: | ---: |
| Base | 26.2% | |
| Quiescence after a pass | 27.1% | 4 / 2 |
| No pass at those depths | 28.3% | 6 / 1 |
| Cheaper last two plies only | 24.6% | 7 / 11 |
| Both | 24.6% | 7 / 11 |

That gives no sign of extra danger, −1.7 percentage points [−5.0, +1.7]. The test leans towards any
version that differs from the base, because the base's relatives chose these losing lines. The
larger finding is shared: the base saw only 9 of its 63 forced losses coming. In 6 of the 40 games
the loser rated itself no worse than −1,000 one move before the winner saw a forced win. The search
directions report [found the same
pattern](../search_directions_20261225/README.md#27-one-game-in-eight-is-overturned-by-an-attack-on-the-last-royal).

### 4. The clock pays the same for shallow and deep searches

The clock rule starts another iteration if three times the last one fits in about a second. It never
looks at how deep the search is. In the timed games the policy agents spent a median of 0.54 s on
moves that stopped at depth 2, and 0.76 s on moves that reached depth 6.

| Iteration | Gain, points | Mean time | Points a second | Share of the clock in games |
| --- | ---: | ---: | ---: | ---: |
| Depth 2 to 3 | +27.1 [+19.5, +35.2] | 0.42 s | 65 | 17% |
| Depth 3 to 4 | +7.7 [+3.8, +11.8] | 0.77 s | 10 | 32% |
| Depth 4 to 5 | +7.3 [+1.0, +14.1] | 1.36 s | 5 | 26% |
| Depth 5 to 6 | −2.2 [−7.7, +1.9] | 1.86 s | about 0 | 14% |

These are iterations that finished within 6 s in 340 positions. The judges typically look as deep as
a depth-5 search, so they may miss much of the value of the last two rows.

Meanwhile 25% of the policy agents' moves stopped at depth 3 or less, and they had a median of 80 s
left at the end of the game. I replayed clock rules on the same searches:

| Rule | Time a move, dev / holdout | Stopped below 3 | Saved, development | Saved, holdout |
| --- | ---: | ---: | ---: | ---: |
| **Today, 60 s in the bank** | 1.09 / 1.10 s | 6% / 8% | 0 | 0 |
| Today, 18 s in the bank | 0.92 / 0.87 s | 9% / 11% | −4.0 [−7.0, −1.5] | −2.8 [−5.4, −0.8] |
| Finish depth 3, then stop near 0.7 s | 0.72 / 0.79 s | 1% / 2% | +1.1 [−6.0, +9.4] | +1.4 [−2.3, +5.5] |
| Finish depth 4 if 4 s allows, then stop near 0.7 s | 1.21 / 1.26 s | 2% / 2% | +7.1 [−0.5, +14.8] | +3.2 [−1.8, +8.4] |
| Today with three times the time | 2.24 / 2.29 s | 2% / 2% | +11.2 [+5.5, +17.7] | +5.4 [−0.6, +11.4] |

**What this supports.** I added the 60 s row after seeing the others, because games usually have
that much, and it makes the floors look less good. A floor at depth 3 gave up nothing measurable and
used about 0.3 s a move less. A floor at depth 4 looks better than today, and the holdout does not
establish it. When I ran a depth-4 floor live on the holdout instead of replaying it, it gained +2.7
[−1.5, +7.2] over the base, or +1.3 [−2.4, +5.4] beyond the escape filter it included.

The obvious warning signs, a changed move or a moving score, [did not beat equal depth
before](../search_directions_20261225/README.md#44-uneven-effort). A floor is simpler: it asks for
equal depth, where today's rule asks for equal time.

### 5. Scores swing between odd and even depths, mostly in the opening

The [search directions
report](../search_directions_20261225/README.md#24-the-score-depends-on-who-moves-last) found this
swing and explained it: the last mover's best capture is counted and the answer to it is not. It
also noted that moves reduced by one ply are compared across the swing. Two things are new here.

**The swing is an opening effect.** I compared even-depth and odd-depth scores of the same
positions.

| Turn | Even minus odd depth, points | Standard error | Positions |
| --- | ---: | ---: | ---: |
| 0–49 | +127 | 16 | 28 |
| 50–249 | +25 | about 7 | 92 |
| 250–399 | +8 | about 6 | 59 |
| 400 and later | −11 | 4 | 102 |

**Correcting it for reduced moves did not help.** I tested three fixes at equal time on 300 fresh
opening positions, turns 6 to 60, for Full60H and for its parent.

| Change | Full60H, gain a move | Parent, gain a move |
| --- | ---: | ---: |
| Never reduce by one ply with three or more plies left | +1.5 [−3.7, +6.5] | +0.7 [−2.9, +4.2] |
| Reduce by two plies instead of one | **−9.3 [−18.0, −1.5]** | +0.6 [−2.7, +3.9] |
| Shift the bar by the swing measured at the root | −2.9 [−7.0, +0.9] | −0.8 [−4.3, +2.3] |

So the earlier advice to leave the reduction rule alone stands. The swing still misleads anything
that compares scores from different depths, such as a clock rule that reacts to a falling score.

### 6. Which replies refute a move

A trace of a normal search shows only the first refutation found. To see all of them I took 30
positions, played up to six of our candidate moves in each, and searched **every** reply with no
cutoffs. That gave 102 moves which are refuted because an earlier candidate was better.

- **Refutations are rare.** The median refuted move has 741 legal replies, of which 6 refute it.
- **They are mostly found quickly already**, once the last sibling's refutation is tried first.

| Order of replies | First try | Within 3 | Within 10 | Within 20 |
| --- | ---: | ---: | ---: | ---: |
| The engine's generator order | 39% | 52% | 56% | 59% |
| Policy network | 60% | 70% | 80% | 85% |
| The policy's ranking for the first sibling, reused | 42% | 55% | 67% | 68% |
| Last refutation, then generator order | 61% | 75% | 76% | 77% |
| Last refutation, then policy | 65% | 84% | 89% | 93% |
| Last refutation, two replies that touch the move, other earlier refutations, policy | 62% | 84% | 95% | 97% |

The last two orders are cheap, since the policy already runs. Full60H gets part of the benefit
today, because its list adds killers and up to ten history moves to the policy's ten.

**There is little time to save.** Work spent on replies tried before the one that cut off is 5% of
search time at the depths where the policy runs, 12% two plies above the leaves and 12% one ply
above (`control_tables.py cost`). Trying the last sibling's refutation first, at every depth, cut the nodes
needed to reach depth 4 by 8%. One ply above the leaves, [96.7% of nodes have no refutation to
find](../search_directions_20261225/README.md#21-the-bottleneck-is-proving-that-nothing-works).

A dedicated refutation network would have to beat 65% at the first try and 95% within ten, for at
most 5% of the time. I would not train one now.

## What did not work

| Tried | Result |
| --- | --- |
| Cheaper last two plies without the check after a pass | 0.6 to 0.9 plies deeper, moves no better: −2.1, −2.8 and −3.4 in three versions |
| The same, spending the time on 20 replies instead of 10 | −1.8 [−8.0, +4.1] |
| The same, spending it on a wider root (120/40/20) | −6.4 [−15.0, +1.7] |
| The same, spending it on softer reductions | −7.1 [−14.9, −0.3] |
| Principal variation search inside the tree | No saving. Same typical time to depth 4 |
| Not counting forced escapes from check as a ply | Half a ply shallower near four perpetual draws. It saw one of the four a turn sooner |
| Reusing the policy's reply ranking for sibling moves | 42% first-try refutations against 60% |

Doubling the time gave −0.1 [−5.3, +4.9] on the development positions. That judge looked barely
deeper than the doubled search, so I read it as a limit of the judge and gave the holdout judge
longer.

## What to run next

1. **Ship faster escapes from check.** Add in-check positions to the speed benchmark first, slot 20429
   among them. Then generate escapes directly, and check that both ways return the same moves in the same order.
2. **One agent: Full60H with finding 3, both parts.** Pair it with Full60H, colours swapped. If there is
   room for a second, make it the check alone, so a loss can be traced to the cheaper plies. By our
   [earlier estimate](../policy_v2_study_20261229/README.md#what-to-run-in-order), 100 games give an 80%
   chance of confirming 100 Elo, and 384 games 50 Elo. If it does
   not win, drop it, because the offline gain is small.
   Count games lost by the side that was ahead separately, since that is the known risk.
3. **One agent: finding 3 plus the depth-3 floor**, once 2 has a result. Put the saved time
   into unfinished depth-3 and depth-4 iterations. Before that, replay whole games and check that the
   bank never runs low.
4. **One batch of regrets** from games already played. If the flags find no more regrets than random
   positions do, stop there.
5. **Keep the 240 danger positions as a standing check** for any change to search. It takes about
   20 minutes on four cores, and the main measure here caps a lost royal at 300 points, so it cannot see this.

## Continuing improvement through iterative learning

The [loop proposed for the policy](../policy_v2_study_20261229/README.md#the-feedback-loop) takes
positions from new games and trains one thing, our own move. But most of the loss sits in a few
positions, and most of it is not about the shortlist. A second loop could go after those positions.

**The loop I would build: find regrets, then learn from them.** After each tournament batch:

1. **Flag** moves where the search stopped at depth 3 or less. This needs only the game records.
2. **Search each flagged position again** for 10 to 30 seconds with a full-width search. At 10 s on
   four cores that is about 1,400 positions an hour.
3. **Keep the regrets**: positions where the longer search prefers another move by 50 points or
   more. Compare scores from depths of equal parity. Otherwise the odd-even swing fakes them, as it
   did for [45% of the 300-point collapses](../search_directions_20261225/README.md#24-the-score-depends-on-who-moves-last).
4. **Label why.** The better move was missing, reduced, or searched too shallowly. The first case is
   training data for the policy. The second is data for the reduction rule. The third is data for
   the clock.
5. **Add as many unflagged positions, drawn at random.** Without them nobody can measure what the
   flag misses, and here it missed over a third of the holdout loss.

**Three models it could feed, cheapest first:**

| Model | Decides | Trained on | Must beat |
| --- | --- | --- | --- |
| Risk | Whether to pay for another iteration | Did the deeper search change the move, and by how much? | The fixed depth floor |
| Reduction | How many plies a late move loses | Moves given a full search at random, with the score they got | The fixed 1 and 2 plies |
| Refutation | Which replies stay in the list of ten | Every reply valued, as in finding 6 | Last refutation plus the policy |

**What decides whether it is worth it.** The yield. Flagged positions gave a regret 28% of the time
on development and 7% on the holdout, and about 3% of all comparisons point the wrong way. At 7%, an
hour gives about 100 regrets, and up to half could be noise. So start with one batch of about 1,500
positions, check each regret with a second, longer search, and build a model only if several hundred
survive.

**How it avoids learning its own blind spots:**

- Search a small random share of moves in full, whatever the model says. A normal trace shows only
  the first cutoff and never shows a wrongly reduced move.
- Judge with a search that prunes differently from the one being trained. I used two for that reason.
- Keep whole games out of training, and keep one fixed set of positions for every generation.
- Track the share of regrets that the flags missed, from the random draw in step 5.

**Stop when it stops paying.** If a generation's regrets shrink on the fixed set and games against
the previous generation do not improve, the evaluator is the limit and not the search.

**Further out.** Proofs that carry over between moves could remove whole groups of replies. If a
reply refutes a pass, it usually refutes every move that does not touch the squares it relies on. Go
programs prove this with [relevance zones](https://arxiv.org/pdf/2112.02563). In my data, when a
pass failed by 40 points or more, unrelated quiet moves raised alpha at most 0.04% of the time. That
is the statistical version of the same idea, and finding 3 already uses it at the last two plies.
The next step is to test it three and four plies from the leaves, where each skipped move saves far
more.

## Limits

- **Few games.** 44 games supply every position. Intervals account for that, not for how
  unusual those games might be.
- **One evaluator family.** Nothing here was tested with AoW10 or 6CmP03.
- **Our own yardstick.** Both judges share piece values with the agents. `J_mat` differs in search
  and drops the network, but it is not an outside opinion.
- **18 s in the bank.** Same-time tests assumed less spare time than the agents had in most games.
- **Many versions.** I tried about 20 variants across all sets. The holdout intervals for finding 3 are
  the cleanest, because I chose that version beforehand. The opening set was one round of eight.
- **Timed runs vary.** Two runs of the same version can choose different moves near the time limit.
- **Short games.** The match stopped after 100 plies and used the base's own score to call the result.
  Earlier scratch matches [misled us](../policy_v2_study_20261229/README.md#how-i-measured-things) about tournament strength.

## Reproduce

Tables come from the stored results. This needs Python 3.10+ and numpy, and takes a few seconds:

```sh
python3 control_tables.py anatomy      # finding 1
python3 control_tables.py evasions     # finding 2
python3 control_tables.py regrets      # finding 1, what a longer search would change
python3 control_tables.py cost         # where the time goes, and how rarely late quiet moves matter
python3 control_tables.py fixed_depth  # cost of each switch to a fixed depth
python3 control_tables.py equal        # finding 3 and most of "what did not work"
python3 control_tables.py pooled       # finding 3, both splits together and by turn
python3 control_tables.py match        # finding 3, paired games
python3 control_tables.py danger       # finding 3, moves before forced losses
python3 control_tables.py iterations   # finding 4, value of each iteration
python3 control_tables.py clockrule    # finding 4, replayed rules
python3 control_tables.py clock        # findings 2 and 4, from the timed games
python3 control_tables.py parity       # finding 5
python3 control_tables.py early        # findings 3 and 5, opening positions
python3 control_tables.py check_extension  # "what did not work"
python3 control_tables.py replies      # finding 6
```

To run new searches, apply [engine.patch](engine.patch) in a throwaway worktree. It adds switches to
the search and a bench, `sclab`. Never use a patched binary in the tournament.

```sh
set -eu
work=$(mktemp -d)
git worktree add --detach "$work/repo" 4ade40d
git -C "$work/repo" apply "$PWD/engine.patch"
cd "$work/repo"
cargo build --locked --release --bin sclab
target/release/sclab GAMES.jsonl TASKS.jsonl VERSIONS.json 0 1 > out.jsonl
target/release/sclab match GAMES.jsonl TASKS.jsonl VERSIONS.json 0 1 100 > match.jsonl
```

- `GAMES.jsonl` is one game record per line: unpack `../search_control_20261229/games.jsonl.xz` (holdout)
  and `../eval_handoff_20261229/corrected.jsonl.xz` (development).
- `TASKS.jsonl` holds `{"game": id, "ply": n}`, plus `"cands": [moves]` to score chosen moves.
- `VERSIONS.json` lists `{"name", "model", "sw", "bank" or "ms", "depth"}`. Build the models with
  the [handoff's helper](../search_control_20261229/README.md#reproduce-and-extend). `J_mat` is the
  parent with `weights.nnue` and `weights.v10` set to null.
- The main switches are `ev=1` (escape filter), `nq=1` (quiescence after a pass), `fp=20,fp2=40,ref=1`
  (cheaper last plies) and `tf`, `ta`, `th`, `ts` (clock floor). `src/search/lab.rs` describes them all.

With no switches set, the patched engine matched the unpatched one in 64 of 64 searches: same move,
score, depth and node count, at depth 4 on 32 positions with Full60H and the parent.