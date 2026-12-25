# Where should the next big search efforts go?

**Ultimate Shogi · 25 December 2026**

This report asks what information our search should exploit, where its computation is worth most, and which assumptions deserve to be dropped. It is independent of the [24 December review](../search_review_20261224/README.md), and adds two things that review did not have: small experiments on an instrumented scratch copy of the engine, and an analysis of the 240 complete recent 1+1 games in [PR 320](https://github.com/yetiowin805/taikyoku_shogi/pull/320). No production code, agent or tournament setting was changed.

I separate three kinds of claim throughout. **Measured** means measured here, with the sample given. **Published** means a linked source. **Hypothesis** means my interpretation. For the published work I could read only abstracts and search extracts, because most paper hosts are blocked from this environment. Section 8 lists what that affects.

## 1. The short version

**At our depths, most of the search goes into showing, one move at a time, that hundreds of irrelevant moves do not help.** In 60 positions searched to depth 4, 90% of all moves were made one ply above the leaves, and 93% of those at positions where nothing worked and every move had to be tried. Better move ordering helps, but even perfect ordering would leave roughly 60% of the total work, and 80% in the median position.

What follows from that, and the other main findings:

- **Most quiet moves are worth the same as passing.** In the average position 71% of them are within 15 points of a pass (a Gold is 9, a Rook 37).
- **The 1% network could be skipped at most leaves.** It takes nearly half the time per position, yet at about three quarters of leaves it could not change the answer. One static bound near the leaves cut total time by about 40% and kept the same move in 57 of 60 positions at depth 3 and 54 of 60 at depth 4. In 96 very fast games it made no visible difference to results (51%), so it is not a proven gain.
- **Shrinking the network probably worked because search takes a maximum.** With 650 moves to choose from, the top score tends to go to the move with the largest network error. At full strength that error could be hundreds of points. At 1% it is under ten. This is my interpretation, not a measurement.
- **Scores are not comparable across depths, and the cause is the leaf score.** They swing by 60 to 100 points between odd and even depths, because a leaf counts one capture and no answer. Counting both sides' threats in turn cut the median swing from about 80 points to 17. My version is too slow to use, and its strength is unproven.
- **One game in eight is overturned by an attack on the last royal.** In about half of the upsets, that royal had been attacked repeatedly, from dozens of plies out, while the leader's score still read as winning.
- **More thinking pays, but very unevenly.** Four times the time scored 76% in a small match. Yet the fourth ply improved the average choice by only about 5 points, because a tenth of positions held 64% of the loss.

### Your four questions, briefly

- **What information should search exploit that it does not?** What the opponent threatens if we pass, and which moves touch that threat. Which valuable pieces are attacked and by whom. Whether the last royal keeps being attacked. What was already established last turn.
- **Where is computation most valuable?** In the one position in ten where the choice is unsettled, and in choosing the first reply two or more plies above the leaves. It is least valuable in evaluating the network at leaves far from the bound.
- **What are the fundamental limits?** Each extra ply costs five to eight times the last, and perfect move ordering would not remove most of that. At the depths we reach, the searched score also predicts the winner no better than the static score does.
- **Could another paradigm help?** Best-first minimax is the most plausible, because it has beaten alpha–beta at shallow depths in Othello. A specialist solver for royal attacks is worth having beside the main search. Neural Monte Carlo search is out of reach on this budget. Splitting the board into separate fights is a long shot with a cheap test.

### The six directions I would fund, in order

| | Direction | Evidence from our own games and positions | What could sink it |
|---|---|---|---|
| 0 | **Make scores comparable** by counting both sides' threats at the leaf | Strong on the cause and on consistency. 55.7% at equal depth, not significant | Cost: the prototype loses badly at equal time |
| 1 | **Reason about sets of moves**, using passing as the reference | Strong that the redundancy exists, no strength gain shown yet | Quiet moves that create threats look like a pass at first |
| 2 | **Spend effort where the decision is unsettled** | Moderate | Best-first search chases optimistic errors |
| 3 | **Build a tactical core** around the pieces that hold the value | Moderate, mostly indirect | Cost of keeping it up to date |
| 4 | **Treat danger to the last royal as its own problem** | Strong that it decides games, unknown whether it is curable | A ceiling of roughly 35 Elo |
| 5 | **Give learning a comparative job** | Moderate | Labels from our own shallow searches |
| 6 | **Remember more than a position** between moves | Suggestive | Stale conclusions |

Directions 0, 1, 3 and 6 share one missing object: an explicit record of *what the opponent threatens and which moves touch it*. If only one thing could be explored, I would explore that.

## 2. What the engine is spending its time on

### 2.1 The bottleneck is proving that nothing works

Alpha–beta alternates between two jobs. At a *refutation* node one good reply ends the work. At an *exhaustion* node nothing is good enough, and every move must be shown to fail. Better ordering, killers, history and a learned policy help the first job. They do little for the second.

| One ply above the leaves, depth-3 searches, 60 positions | Moves made | Share |
|---|---:|---:|
| Nodes where a move produced a cutoff | 104,079 | 3.3% |
| Nodes where no move did | 3,082,199 | 96.7% |
| Saving if every cutoff had come from the first move | 70,145 | 2.2% |
| Quiet moves made when the static score plus 10 was already too low to matter | 1,505,112 | 47.2% |

**Measured.** 75% of cutoffs already come from the first move tried. The saving from perfect ordering is 1.8% at the median position and 24% at the 90th percentile, so there are positions where ordering matters, but they are not the usual case. Five of the 60 positions account for 62% of the moves.

Depth 4 looks the same. That ply holds 90% of all moves made inside the tree, 93% of them at exhaustion nodes, and perfect ordering there would save 5%. The share of quiet moves that were already hopeless rises to 58%.

**Ordering still matters higher up.** One wrongly tried move three plies above the leaves costs a whole subtree. So I also counted all the work, quiescence included, that went into moves tried *before* the one that produced a cutoff.

| Work spent before the cutting move, as a share of all positions visited | Depth 3 | Depth 4 |
|---|---:|---:|
| All 60 positions together | 19% | 39% |
| Median position | 8% | 20% |
| 90th percentile | 38% | 60% |
| Share of cutoffs from the first move, one / two / three plies above the leaves | 75% / 77% / – | 73% / 87% / 68% |

That is a rough ceiling for perfect ordering. It is substantial at depth 4, and it is concentrated in a minority of positions. It also says where a costly ordering aid could be afforded. Across all 60 depth-4 searches there were only about a thousand cutoffs three plies above the leaves, against 260,000 one ply above.

This matches what is known about mature engines. [Plaat and colleagues](https://arxiv.org/abs/1404.1518v1) report that chess, checkers and Othello programs already build trees close to the theoretical minimum for alpha–beta. That minimum is still large here. With perfect ordering a uniform tree needs [about b^(d/2) leaves](https://arxiv.org/pdf/2403.13705), and our b is around 650.

**What follows.** Better ordering high in the tree is worth having, but it leaves most of the work untouched. A further ply has to come from one of three places: dismissing many moves with one argument, deciding not to look at them, or making each dismissal nearly free.

### 2.2 Most quiet moves are the same move

If hundreds of moves fail for the same reason, a search that examines them separately is repeating itself. I tested this directly. In 28 positions I searched every quiet move two plies beyond the move itself, then did the same for a *pass*.

| Measured over 28 positions, median 631 quiet moves each | Mean of positions | Median |
|---|---:|---:|
| Quiet moves whose value is within 15 points of passing | 71% | 71% |
| Quiet moves answered by the same best reply as a pass | 73% | 75% |
| Quiet moves answered by one of the three commonest replies | 83% | 84% |
| Quiet moves more than 30 points better than passing | 43 moves | 8.5 moves |
| Quiet moves more than 30 points worse than passing | 22% | 21% |

A Gold is worth 9 points here, a Rook 37 and a Great General 855, so 15 points is small.

When the best reply is the same as after a pass, the value is within 15 points of the pass 89% of the time. When the reply differs, that falls to 25%. So an unchanged best reply is a good sign that a move is equivalent to passing.

The exceptions have structure. Moving the piece that the pass-reply would capture beats passing by more than 30 points 57% of the time. For quiet moves with no obvious connection to that reply the figure is 2.4%. The moves that are *worse* than a pass (about a fifth) mostly uncover something. They matter less than they seem to, because a search only needs to know that they are not better.

**Hypothesis.** Only a median of 8.5 quiet moves (mean 43) beat a pass by more than 30 points. Adding the captures, I would guess that most positions offer tens of distinct options, not 650.

### 2.3 Why shrinking the network helped

The tournament evidence is clear that a 1% residual beats a full one: in the v7.5 sweep the median rating is 1,502 against 1,175. Its edge over no residual at all is smaller and less certain. The median there is 1,471, and matched pairs stand at 7 wins, 2 draws and 3 losses for the 1% agents. The usual explanations are cost and training quality. Neither explains why the *same network with the same cost* improves when its output is divided by 100. I think the more basic reason is what search does with noise.

| Residual, 60 positions, all quiet siblings of one position | At 100% | At 1% |
|---|---:|---:|
| Median standard deviation across sibling moves | 271 | 2.7 |
| Median gap between best and worst sibling | 2,059 | 20 |
| For scale | larger than a Hook Mover (1,624) | below a Lion (22.5) |

A search does not use the network's average accuracy. It takes a **maximum over about 650 siblings**, repeatedly. The expected maximum of 655 independent standard-normal errors is 3.1 standard deviations. If the sibling variation were pure noise, the full residual would add roughly 840 points of unearned optimism to the chosen move, about one Great General, at every maximizing node. At 1% it adds about 8.

That variation is not pure noise, so 840 is an upper illustration and not a measurement. The mechanism is well established elsewhere. Decision analysts call it the [optimizer's curse](https://statmodeling.stat.columbia.edu/2026/07/01/the-optimizers-curse/). In reinforcement learning, [van Hasselt and colleagues](https://arxiv.org/abs/1509.06461v1) show that taking a maximum over noisy estimates gives upward bias whatever the source of the error, and that the bias grows with the number of actions. The December review mentioned the same possibility in passing. I think it deserves to be the leading explanation.

It explains an awkward fact: the full residual was *better* at predicting winners across positions (fresh-game error 0.163 against 0.178 for one family) while making the agent much weaker. Cross-position accuracy and sibling accuracy are different properties, and we have trained and selected for the first.

It also has a second consequence that I have not seen discussed. **Shrinking the residual changed which search shortcuts are safe.** With quiet moves worth up to ±2,000, no static bound on them was possible. At 1% a quiet move rarely gains more than about 10 points, so such bounds become nearly exact.

Turning the same network up and down inside one engine shows the effect directly.

| Depth-3 search, 58 positions, same material and search | Residual off | 1% | 10% | 100% | Off, plus random ±7 |
|---|---:|---:|---:|---:|---:|
| Nodes, total relative to 1% | 0.86 | 1.00 | 1.06 | **2.31** | 0.68 |
| Nodes, median position relative to 1% | 0.96 | 1.00 | 1.10 | **1.83** | 1.04 |
| Median searched score minus static score | −33 | −35 | −54 | **−410** | −19 |
| Chosen move is a capture | 48% | 43% | 24% | 21% | 41% |
| Same move as the 1% version | 43% | – | 38% | 12% | 43% |

**Measured.** At full scale, the opponent's best of several hundred replies drags the score down by a median 410 points where the 1% version moves 35. The search costs about twice as much, and captures are chosen half as often. Switching the 1% network off changes the chosen move in 57% of positions. So does replacing it with random noise of similar size. Many moves are that close in value.

### 2.4 The score depends on who moves last

**Measured, same 60 positions at every depth.** The score swings around the static score in step with the depth.

| Completed depth | 1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|
| Mean searched score minus static | −22 | +38 | −44 | +56 |
| Median | −25 | +27 | −44 | +36 |

At even depths the line ends with the mover about to play, so the mover's best capture is counted and the reply to it is not. At odd depths it is the other way round. The direction is not the same everywhere. Depth 2 scored above both of its neighbours in 60% of the positions and below both in 25%.

**Measured in tournament games**, first 300 plies, each agent judged by its own evaluator, with 95% intervals from resampling games:

| Completed depth | Decisions | Searched score minus static | Own static two plies later, minus searched score |
|---|---:|---:|---:|
| 3 | 30,743 | −54 [−60, −49] | +18 [+11, +24] |
| 4 | 32,063 | +123 [+116, +130] | −94 [−99, −88] |

On average, three quarters of the gain a depth-4 search reports has not appeared in the player's own static score two plies later. Depth 4 is reached in easier positions, so the two rows are not like for like, but the fixed-position table shows the same alternation.

Two consequences. Tools that read score changes from game records will be misled: **45% of apparent 300-point collapses are simply a depth-4 score followed by a depth-3 score**, after which the player's own static score falls no further than usual. They occur after 7.0% of such pairs, against about 1.2% when both searches have the same depth. And inside the tree, moves searched one ply shallower are compared with moves whose lines end on the other side's turn. Section 4 opens with the cause and a possible cure.

### 2.5 Both players think they are winning

Each player's record contains its own static score, so two different evaluators comment on the same game. In the first 300 plies, **79% of players rate their own side higher than their opponent does**, by 217 points on average. Two unbiased evaluators would split evenly.

**Hypothesis.** This is the optimizer's curse at the scale of a game. An agent steers toward positions its evaluator overprices, trade after trade, and the error accumulates.

The size of this *self-flattery* appears to track strength. Across 98 agents with at least two games, its rank correlation with rating is −0.46. Treat that as a lead, not a finding. Losing players fall behind on both evaluators, agents share relatives, and ratings use the same games. Section 6 suggests a cleaner test.

### 2.6 Where games are decided

**Much of the material goes early.** 18% of all material is gone after 10 plies and 30% after 50. The first move is the same in 221 of 240 games, and 183 games still share their first five plies with another game. The engine's own median score goes +1,168, +1,077, +428, +231, +636, +6 over the first six plies (positive favours Black). It is re-calculating the same unresolved sequence every game on a one-second clock and getting a different answer each ply. I searched the first ten positions of the most common line for up to 45 seconds each. The swing is real and not only a shortage of time. From the first position, the score at depths 2 to 6 reads +1,543, +11, +1,402, +258, +431. The first three of those reappear one ply later in the line, each one depth earlier. At the deepest search completed, the first eight positions still range from −421 to +847. Only from the ninth position do successive depths roughly agree, at about +200 to +300 for Black.

**Medium swings decide games.** Up to ply 100, changes of 100 to 800 points supply about 69% of the eventual winner's net gain and changes above 800 about 21%. Between plies 101 and 300 the medium share is about 79%. Slow accumulation (changes of 50 or less) is under 10% until after ply 300.

**Value is concentrated.** The ten most valuable pieces on each side hold 41% of its material, and that share barely moves during the game. Hauls of 800 or more are under 5% of captures but 45% of captured value.

**An early lead is weak evidence.** A searched advantage of 1,000 to 2,000, up to a Hook Mover, wins 63% before ply 50, 75% at plies 101–200, 85% at 301–500 and 98% after 1,200. The winner's last losing score comes at ply 190 in the median game.

**Searching does not make the score a better predictor.** At every stage the static score predicts the winner as well as the searched score does (area under the curve 0.67 for both at ply 50, 0.80 at ply 200, 0.93 at ply 1,000).

### 2.7 One game in eight is overturned by an attack on the last royal

In 19 of the 216 decisive games, the eventual winner was *behind* in material ten plies before the end. The loser's own search showed no alarm. One loser's final scores ran +1,840, +1,846, +1,838, +1,379, +1,472, +1,513, −1,000,000. Across all decisive games, the median distance from the loser's last ordinary score to the end is seven plies.

Draws have the same cause. Of 24 draws, ten ended with one side at least 700 points ahead. I searched all ten near the end. In nine, the leader had only one or two moves that did not lose at once, each stepping its last royal out of a perpetual attack. The tenth still had better options three turns before the end.

Together that is 29 of 240 games, or 12%, where the side ahead in material failed to win because of its last royal.

**The danger is visible long before the search sees it.** I went back through each of these games and asked, at every turn of the player about to be overturned, whether its last royal was under attack.

| Turns 21 to 61 plies before the end, player on its last royal | Turns | Royal under attack | Games with three or more such turns |
|---|---:|---:|---:|
| The 19 upsets | 395 | 31% | 10 of 19 |
| The 10 draws | 167 | 27% | 3 of 10 |
| Leaders who went on to win, windows of the same length ending at random late points, 30 games | 630 | 0.8% | 0 of 30 |

In about half of the upsets the leader had to answer attacks on its last royal repeatedly, from dozens of plies out, while its score read as winning. In nine of those ten games its median score over the window was between +370 and +1,740. The other nine upsets came with little or no such warning. A leader in ordinary play is almost never attacked like this. The evaluator does not price it: the last-royal and royal-attack terms it has are set to zero in `BROAD1`.

I also wrote a small solver that follows only attacks on the last royal.

- **Attackers usually convert.** I scanned every turn after ply 150 in 20 random games of 300 to 1,100 plies. The winner missed a forced win of up to seven plies in five of them, and won anyway each time.
- **Proving safety is cheap.** I took 101 random late positions where the leader was to move on its last royal. In 91, the solver showed that even *passing* allows no forced loss by direct attacks within eleven plies. The median cost across all positions tested was 10 ms.
- **Proving danger is harder.** With four seconds per position it proved only 5 of the 19 upsets ten or more plies out.

An upper estimate of the prize: if an average agent is the victim in half of these games, avoiding all of them would be worth about 5 percentage points of score, or roughly 35 Elo.

### 2.8 What more thinking buys

**Measured**, 60 positions with up to 30 seconds each. I used the frontier bound from section 4.1 to reach further.

| From one depth to the next | 1 to 2 | 2 to 3 | 3 to 4 | 4 to 5 |
|---|---:|---:|---:|---:|
| Positions | 60 | 60 | 60 | 45 |
| Best move changes | 50% | 57% | 37% | 51% |
| Median change in score | 105 | 87 | 90 | 68 |
| Median time to finish the deeper one | 0.08 s | 0.35 s | 1.8 s | 14.7 s |
| Finished within 1.6 seconds | 100% | 88% | 47% | 4% |

Each ply costs five to eight times the last, so doubling the speed buys a third to two fifths of a ply. The preferred move is nowhere near settled at the depths we reach. Section 4.2 shows that most of these changes are between moves of similar worth, and that the ones that matter are concentrated in few positions.

More thinking does win games. In a small match between identical agents, the side with 400 ms a move scored 76% against the side with 100 ms (34 wins, 17 draws, 5 losses, from 28 mirrored starting positions). That is about 100 Elo per doubling, with a 95% range of roughly 65 to 145. I stopped games at 160 plies and judged them on the engine's own score, so treat it as a rough scale, and expect less at longer time controls. Small gains per move add up over hundreds of moves.

## 3. Where I disagree with earlier conclusions

| Earlier view | What I found | What changes |
|---|---|---|
| Better ordering and refutation prediction are the best fit for our resources ([review](../search_review_20261224/README.md), headline and §2) | Half right. Near the leaves, perfect ordering saves 2% to 5% of the moves. Higher up it could save much more, but in the median depth-4 position about four fifths of the work is beyond its reach | Aim first at dismissing sets of moves. Spend ordering effort only two or more plies above the leaves |
| Lazy move generation has a strong case (§2) | Generating and sorting at the ply above the leaves took 12% to 15% of time | A useful cleanup with a low ceiling. Generating *only captures* where quiets cannot matter is the valuable version |
| A learned policy is the strongest case for machine learning (§8) | One cheap search ply is already a strong policy. Trying only its top 30 moves costs nothing at the median position and 20 points on average (27 positions) | A policy must beat a 70 ms search at the root. Better uses are breaking ties, choosing what to reduce, and picking the first reply higher in the tree |
| The large residual failed through a particular balance of correction, material and compute (summary) | Its variation among siblings exceeded the value of any piece | The failure was probably about *selection*. If so, more data for the same target will not fix it |
| Proving wins sooner in dominated games says little about strength (§7) | True for the side that is ahead. But 12% of games are overturned by the side that is behind | Point the same tools at defence |
| Big score drops mark tactical errors worth studying (several earlier tools) | 45% of 300-point collapses are flips from a depth-4 score to a depth-3 score. Material afterwards falls no more than usual | Mine errors with a parity-neutral score or by material actually lost |

I agree with the review's two other main themes: quiescence as the boundary of calculation, and best-first allocation. Both appear below with different reasons.

## 4. The directions

### Before any of them: make scores comparable

**Summary.** Our scores swing because a leaf counts one capture by the side to move and nothing after it. I tested a leaf that counts the open threats of both sides, played out in turn, with no tuned number in it. It cut the median swing between depths 2 and 3 from 81 points to 17, and between depths 3 and 4 from 83 to 17. At equal depth it scored 55.7% over 96 fast games, which is not yet distinguishable from even. At equal time it lost badly, because my version rebuilds the whole threat list at every leaf and searches a ply less. Whether it can help depends on making that list cheap.

#### What goes wrong

**The cause.** The static score hardly depends on whose turn it is: flipping the turn changed it by a median of 15 points over 60 positions. Quiescence at depth one then lets the side to move make its best capture, and stops. The answer to that capture is not counted, and neither are the captures the opponent already had waiting. With this many pieces in contact, both sides usually have something to take, so a position scores well for whoever is to move. One more ply changes who that is.

**A direct test.** If a leaf score were right, a position's score would equal the best score one move later. The gap between the two can be measured without a deeper search and without a reference engine.

| Leaf score, 60 positions, every legal move | Median gap, signed | Median gap, size (95% interval) | Within 25 points |
|---|---:|---:|---:|
| Static score only | +179 | 179 [116, 215] | 5% |
| **Engine today**: one capture, no answer | −105 | 147 [90, 188] | 13% |
| Quiescence two plies deep | +31 | 40 [26, 55] | 37% |
| **Both sides' threats, played in turn** | +6 | **26 [16, 41]** | **50%** |

Quiescence four plies deep gave 36 on the 48 positions it finished in time, against 27 for the threat rule on the same ones. Counting no capture and counting one capture err in opposite directions, and following exchanges further shrinks the error. That is what one would expect if unanswered captures are the cause.

**Most of the swing cancels between moves.** In 28 positions I compared every legal move at child depths one and two, 21,131 moves in all. In the average position, 73% of moves shifted by the same amount as a pass, to within 15 points, and 81% to within 50. So moves searched to the *same* depth are mostly compared fairly.

**It does not cancel for moves searched one ply shallower.** At the root these are the quiet moves in places 4 to 12, plus some later ones that history protects. For the rest, from place 13 on, the reduction is two plies and both scores are on the same side of the swing. Counts are from the third iteration, 60 positions:

| Score compared with the previous iteration | Positions | Reduced one ply: given a full search | Reduced two plies: given a full search |
|---|---:|---:|---:|
| Fell by 50 or more | 32 | 83% of 783 | 0.5% of 19,091 |
| Within 50 | 21 | 4% of 272 | 3% of 15,218 |
| Rose by 50 or more | 7 | 0% of 82 | 0% of 5,412 |

When the score falls, almost every one of these moves gets a second look. When it rises, none does. A fall can also be real, and then a second look is right, so not all of the 83% is waste. The rule does affect the choice of move. Reducing every late quiet move by two plies instead changed the engine's move in 10% of positions at depth 3 and 20% at depth 4. It visited 14% fewer positions at depth 3, in the typical case, and as many at depth 4. The swing itself stayed the same size, since the leaves are still scored the old way.

#### How others have handled it

| Approach | Who | What they report | What our data says |
|---|---|---|---|
| Search only odd or only even depths | [BeBe](https://www.chessprogramming.org/Bebe) deepened two plies at a time, on odd depths only | Meant to stop the best move flip-flopping. [Heinz](https://people.csail.mit.edu/heinz/dt/node54.html) put such flips at 24.4% on average for DarkThought and 26.5% for Crafty | Too coarse at depth 3 or 4, where each ply costs five to eight times the last |
| Compare with the score two plies earlier | [Plaat](https://people.csail.mit.edu/plaat/mtdf.html), as the first guess for MTD(f) | Advice for programs with a strong odd–even oscillation | The score two plies back predicts depth 3 to within a median of 20 points, against 87 for the previous one. At depth 4 it is 16 against 90. Useful for aspiration windows, but it leaves the tree as it is |
| Fixed bonus for having the move | [Common in chess](https://www.chessprogramming.org/Tempo). Stockfish had one for about ten years | [Removed in 2021](https://nextchessmove.com/dev-builds/754fc8a8b5ca7466926d54465eeb1df4d4a481ac), since the network already knows whose turn it is | The swing changes direction between positions: depth 2 scored above both its neighbours in 60% and below both in 25%. A constant fitted to the same data only brought 87 down to 78. An offset measured in each position brought it to 22, but that hides the error after the fact and leaves every leaf as wrong as before |
| Average neighbouring depths | [Suggested for GNU Backgammon](https://lists.gnu.org/archive/html/bug-gnubg/2003-06/msg00163.html), whose odd plies read about 0.05 lower | A critic on the same list called it treating the symptom | Averaging the leaf over both turns gave the *worst* gap of all, 571 points (48 positions), because it counts a threat at half its value even when it can simply be parried |
| Compare only depths of equal parity | [Multi-ProbCut in chess](https://www.cs.ubc.ca/~jiang/papers/mpc_main.pdf) uses depth pairs such as (2,6), (3,7) and (4,8) | Every published pair I found differs by an even number. I found no stated reason | Consistent with the table above |
| Damp the effect | [Mongoose, a Hex program, 2003](https://icga.org/icga/games/hex/report-2003.pdf) | Its weak early play was blamed on the effect. Once it was muted, Mongoose "played a convincing game". The extract does not say how | |
| **Resolve all exchanges at the leaf** | [SUPER-SOMA](https://aifactory.co.uk/downloads/SUPER-SOMA.doc), in the shogi program Shotest | The side to play takes the highest-priority exchange, the table of exchanges is updated, and this repeats until both sides pass. The motive was that shogi has too many threats for a capture search | The closest precedent for what I tested |
| **Train the evaluator to agree with search** | [TreeStrap](https://papers.nips.cc/paper/3722-bootstrapping-from-game-tree-search) moves the static score of every node toward its searched value | Good weights from self-play alone, in chess | Not tested. Our network is 1% of the score, too small to absorb a 100-point swing |

The last two rows change the leaf score itself. The others work around it. That can be enough in chess, where the last ply is a small part of the line, although [Guid and Bratko](https://doi.org/10.1007/978-3-319-71649-7_10) find that even there scores from different depths are not directly comparable.

#### A score that means the same thing whoever moves

A leaf score should say what the position is worth *given whose turn it is*. The rule I tested:

1. List every capture and major promotion open to either side, with its net gain after one recapture.
2. The side to move deals with the largest one. If it is its own, it takes it. If it is the opponent's, it parries it.
3. The other side does the same with what is left, and so on until the list is empty.
4. The leaf score is the static score plus everything taken.

*Example.* I threaten to win 37 points and my opponent threatens to win 22. If I am to move, I take 37 and they take 22, so the leaf is worth +15 to me. If they are to move, they parry the 37 and I parry the 22, so it is worth 0. Our engine would say +37 and −22 for the same position. The two answers differ by 59 points today and by 15 with the rule. If those are the only two threats, 15 is what having the move is worth.

This is the standard treatment of a sum of [switches](https://arxiv.org/pdf/1908.08471) in combinatorial game theory, where playing the largest one first is optimal. I checked the rule against exhaustive play on 3,000 random sets of up to four threats a side, and it was exact every time. It is exact only while threats are independent and one move parries one threat. On a real board they interact. The prototype handles three interactions: a captured attacker loses its threat, a piece that moves away is no longer a target, and one attacker makes one capture. It ignores pins, forks, second attackers and threats that cannot be parried.

#### What happened in search

Same 60 positions, `BROAD1`, counting only positions that finished the depth with every method.

| | Engine today | Threats in turn | Quiescence two plies deep at every leaf |
|---|---:|---:|---:|
| Median swing, depth 2 to 3 (59 positions) | 81 [53, 116] | **17 [12, 32]** | 42 [27, 56] |
| Median swing, depth 3 to 4 (51 positions) | 83 [44, 113] | **17 [13, 36]** | 31 [21, 55] |
| Positions visited to depth 3, typical ratio | 1 | **0.36** | 2.5 |
| Time to depth 3, typical ratio | 1 | 3.7 | 2.5 |
| Root moves reduced by one ply that got a full search at iteration 3 | 58% | 2% | 1% |
| Same move as the engine at depth 3 | – | 19% | 51% |

Ratios are geometric means over positions. Two things follow. The re-search problem disappears without touching the reduction rule, because a reduced score now means the same as a full one. And the rule changes most of the engine's choices, so it has to be judged by games.

| Match, `BROAD1` on both sides, only the leaf differs | Games | Won / drawn / lost | Score (95% interval over opening pairs) | Mean depth |
|---|---:|---:|---:|---:|
| Both at depth 2 | 96 | 36 / 35 / 25 | 55.7% [48.0, 63.5] | 2.0 v 2.0 |
| Both at 400 ms a move | 64 | 3 / 14 / 47 | 15.6% [8.8, 22.5] | 1.5 v 2.6 |

Each pair of games started from a tournament position at plies 20 to 60, with colours swapped, and stopped after 100 further plies. The side ahead by 700 on the shared static score, averaged over the last eight plies, got the win. Most games ended that way, so "drawn" mostly means unfinished and close.

An earlier version of the rule left out promotions. It stood at 7 won, 16 drawn and 12 lost at depth 2 when I stopped it to add them. I made no other change to the rule after seeing results.

#### What I would do with this

1. **Keep the one-move-later gap as a standing check** for any change to the leaf, quiescence or evaluator. It needs no games and takes about a minute on 60 positions. A small gap does not prove a leaf is good, since a leaf that always returned zero would have none. It can rule candidates out before the tournament sees them.
2. **Make the threat list cheap.** The median position has 48 open threats. A quiet move changes a median of 3 entries, and 35% of quiet moves change none, yet the prototype rebuilds the whole list. Captures change most of it. At depth 3 it needs to run about four times faster just to match today's time. The same list is what directions 1 and 3 below ask for, so it could be built once for all three.
3. **Only then test it for strength**, at equal time, as one agent against `BROAD1`.
4. **Leave the reduction rule alone for now.** Forcing even reductions did not shrink the swing, and the leaf rule removes the reason for it.
5. **Later, let the network learn the remainder.** Pins, forks and threats that cannot be parried are what the rule misses. A network that is told whose turn it is, and trained toward searched scores, could supply them.

#### Parked for now, and a simpler option

The owner's decision on 25 December is to keep these ideas in mind and not build them yet. A simpler option is **a flat bonus for the side to move, stored as an evaluator parameter and adjusted over time**. The evaluator has no such parameter today. I estimated its best value from the one-move-later gaps above, without new searches:

| Leaf score | Best flat bonus (95% interval) | Median gap without it | With it | With it, fitted on half the positions and measured on the other half |
|---|---:|---:|---:|---:|
| **Engine today** | −32 [−104, −7] | 147 | 104 | 121 |
| Quiescence two plies deep | +11 [−6, +22] | 40 | 34 | 39 |
| Threats in turn | −6 [−10, +7] | 26 | 25 | 30 |

- **It should start out negative, at about −30.** Chess programs give a bonus, but our leaf already hands the side to move a free capture. Half the median swing between depths points the same way, at −24 to −36.
- **It helps some, not most.** It removes a fifth to a third of the typical gap, because the swing differs in size and direction between positions.
- **It belongs to the leaf method.** Any change to quiescence should trigger a new fit. A fitted value near zero is a sign that the leaf no longer favours either side on average.
- **Apply it to the finished leaf score**, which is what these numbers assume. Inside the static score it would also change how quiescence weighs a capture against standing pat.
- **It has not been tried in games.** The gap can suggest a starting value. The tournament has to decide whether it helps.

**What could defeat it.** Threats on this board may interact too much for the simple rule. The list may not get cheap enough, especially after captures. And a more consistent score may turn out no stronger, which the depth-2 match does not yet rule out.

### 4.1 Reason about sets of moves, not single moves

**The idea.** Ask first what the opponent threatens if we do nothing. Moves that do not affect that threat can be judged together, using the pass. Only moves that answer the threat, make a bigger one, or capture something deserve individual search.

This is a family of techniques running from nearly exact to speculative.

1. **Static bounds.** If no quiet move can gain more than a few points, none of them can rescue a position that is 500 short. At depth 1 this is ordinary [futility pruning](https://www.chessprogramming.org/Futility_Pruning). Chess needs a wide safety margin because a quiet move can change the evaluation a lot. Here a quiet move changes it only through the 1% residual. In the depth-4 searches, 43 of 7.4 million quiet moves that looked hopeless by more than 10 points turned out not to be.
2. **The pass as representative.** Search the pass properly. Its value stands for the class, and its best reply is tried first against every other quiet move.
3. **Threat-relative generation.** Generate only the moves that interact with the refutation: move the target, block the path, remove or pin the attacker, counterattack.
4. **Transferable refutations.** Store *why* a move failed, as squares and lines that must stay unchanged, so that the conclusion carries to other moves and other turns.

**What the simplest version does.** I tested only the first.

| Dropping quiet moves one ply above the leaves when static + 16 cannot reach alpha, 60 positions | Depth 3 | Depth 4 |
|---|---:|---:|
| Total time, relative to unchanged search | 0.57 | 0.60 |
| Median time ratio | 0.58 | 0.71 |
| Nodes | 0.66 | 0.49 |
| Same final move | 57 of 60 | 54 of 60 |
| Score within 5 points | 58 of 60 | 52 of 60 |

That is one conditional at one level of the tree, and it removes about 40% of the time.

It is also an example of an old conclusion that the breakthrough quietly reversed. An audit of a full-strength network found that material alone could settle only [17 of 166,395 evaluations](../nnue_followup/experiments/comprehensive/COVERAGE_AUDIT.md), and rightly dropped the idea. In my depth-4 searches the static score was more than 128 points from the bound at 74% of 14 million leaves, while the largest 1% residual at any of the 60 starting positions was 64. At about three quarters of leaves the network almost certainly could not have changed the answer.

That matters because the network is expensive. The same search with and without it, on 60 positions at depth 3, took 9.3 and 5.0 microseconds per position visited. **The 1% network uses about 46% of the time.** In the tournament the 1% agents still hold a small lead over the same agents without a network (section 2.3), while playing at about half the speed. If a doubling is worth anything like the 100 Elo of section 2.8, the guidance itself is worth much more than that small lead, and most of its cost may be avoidable. Stockfish went through the same step in August 2020: [using its network only when material was near balance](https://m.nextchessmove.com/dev-builds/sf14/3dca13a958cd0dfea1cdea91da230c5aac9e322f) was proposed as worth up to 10% in speed and about 20 Elo.

**It did not show up as strength.** In 96 short games at 200 ms a move, the version with the bound scored 51% against the one without (19 wins, 60 draws, 17 losses, 95% range about −18 to +32 Elo). It completed depth 2.08 on average against 1.98. At that speed most searches end around depth 2, where the bound saves little. Most games were also called drawn at 120 plies because neither side led by 700. So this experiment shows where time goes. It does not show that this bound wins games, and only the tournament at 1+1 can settle that.

**Precedent.** The idea is old. Kaissa's authors proposed a [method of analogy](https://link.springer.com/chapter/10.1007/978-1-4612-3796-9_3) in the 1970s to reuse one refutation across similar positions. Berliner's CAPS-II carried a [refutation description](https://chessprogrammingwiki.netlify.app/caps) up the tree so that only relevant replies were tried. It has gone further in games with large boards. [Thomsen's lambda search](https://content.iospress.com/articles/icga-journal/icg23402) builds on passes and threat orders, and [relevance-zone search](https://ir.lib.nycu.edu.tw/bitstream/11536/32262/1/000295471600004.pdf) in Connect6 passes first, then derives the region where the defender must play. A Go solver using relevance zones [solved 68 of 106 life-and-death problems where the earlier solver solved 11](https://ojs.aaai.org/index.php/AAAI/article/view/21278). Those are proof problems with yes-or-no goals. Ours have scores, so zones would guide and reduce, not prove.

**What could defeat it.** Range captures and clearances make "touches the threat" hard to define: a move far away can open a line. Two simultaneous threats break the single-representative picture. In 3 of 28 positions the pass was so bad that between 131 and 387 quiet moves beat it. Quiet moves that *create* threats are the ones most at risk of being wrongly treated as a pass.

**A first answer, and it is a warning.** I checked how often the move chosen by the deepest search available (depth 4 to 7) had looked the same as a pass earlier. After two plies it had in 19 of 59 positions, and after three plies in 5 of 28. Some of these will be near-ties, so the true share is lower. Even so, these moves cannot simply be left out. They could be tried last, each against the reply that refuted the pass, and searched in full only when that reply fails.

**The question to answer next.** What did those moves do that a pass does not? If most of them create a threat, then threat-creating moves need their own search, and detecting them needs the threat map in 4.3.

### 4.2 Spend effort where the decision is unsettled

**The idea.** Fixed-depth iterations spend almost everything giving equal treatment to moves that were never in contention. Direct effort by how much an answer could change the choice.

**Measured.** I took the move preferred at each depth in 59 positions and scored every candidate with a deeper reference: the position after it searched three and four further plies, averaged to cancel the odd–even swing.

| Completed depth | 1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|
| Mean loss against the best candidate, points | 110 | 53 | 29 | 25 |
| 95% interval | 69–159 | 34–75 | 16–45 | 12–39 |

The fourth ply takes about four times as long to reach as the third and improves the average choice by 5 points, with an interval from −4 to +15. In 73% of positions the depth-3 choice was already within 20 points of the best candidate. **The worst tenth of positions held 64% of the loss.**

Those positions give warnings. The mean loss at depth 3 was 43 where the choice had just changed and 11 where it had not. It was 45 where the score had just moved by 100 or more and 14 elsewhere. Those are small groups (34 against 25 positions, and 29 against 30), and the reference only judges moves some iteration proposed. Moves that no iteration considered are invisible to this test.

There are two ways to use this. At the root, search the few leading moves deeper, all to the same depth, and stop searching the hundreds that are far behind. Across a game, spend several times the usual clock on the roughly one position in ten that shows a warning sign, and less on the rest.

**Precedent.** This has the richest literature and a mixed record. [Russell and Wefald](https://ijcai.org/proceedings/1989/53) chose computations by expected value and beat alpha–beta at Othello with far fewer nodes. [Korf and Chickering's](https://www.microsoft.com/en-us/research/?p=342491) best-first minimax beat alpha–beta at shallow depths with equal computation, then lost at deeper ones, with a hybrid better than both. [McAllester's conspiracy numbers](https://portal.mardi4nfdi.de/wiki/Item:Q1102218) and [Berliner's B*](https://content.iospress.com/articles/icga-journal/icg25103) [did not displace alpha–beta in chess](https://www.scitepress.org/Papers/2016/57530/57530.pdf). Recently, [Cohen-Solal and Cazenave](https://arxiv.org/abs/2012.10700v2) report unbounded best-first minimax beating a strong AlphaZero-style system on several games with much less hardware.

Korf and Chickering's result is the closest to our case: the method won at shallow depths and lost at deeper ones. We reach 3 to 4 plies, so its failure in deep chess searches is weak evidence against it here.

**What could defeat it.** Best-first search keeps exploring whatever currently scores highest, so it is exposed to the inflated scores described in sections 2.3 to 2.5. I would fix the leaf score first.

### 4.3 Build a tactical core around the pieces that hold the value

**The idea.** Maintain, move by move, which valuable pieces are attacked, defended, trapped or about to be uncovered. Let search, quiescence, reductions and time allocation all read from it.

**Why here.** Games turn on 100-to-800-point exchanges. Ten pieces a side hold 41% of the material. Yet each part of the engine rediscovers threats separately, with different approximations: the leaf gate, the hanging test, the capture filter, the top-two quota.

With such a map the engine could answer questions it cannot answer now:

- *How many exchanges are unresolved, and what are they worth together?* Quiescence follows one square. With three majors loose, the static score is wrong by whatever the side to move can take and the opponent cannot answer.
- *Who is overloaded?* One defender guarding two majors is invisible to a per-square test.
- *What does this clearance change?* A range capture can open a line onto a piece 20 squares away.

**Precedent.** H. G. Muller, whose engines play the closest relatives of this game, uses the same idea. The Tenjiku engine Inferno [keeps an incremental attack map as its core](https://talkchess.com/viewtopic.php?p=708477), choosing tactical moves from it. Muller described the alternative, rebuilding the map in each node, as [very slow for a game as large as Taikyoku](https://talkchess.com/viewtopic.php?p=833059). Stockfish 18 reached a related place from the other side by [adding threat inputs to its network](https://stockfishchess.org/blog/2026/stockfish-18/), in a release reported as up to 46 Elo stronger overall.

**What could defeat it.** Keeping a full map incrementally may cost more than it saves when one range capture disturbs dozens of lines. Restricting it to the top 20 or 30 pieces a side is my suggested escape, and an untested one.

**The question to answer first.** Take positions where the static score is wrong four plies later. In what fraction does a list of attacked, under-defended majors already explain the error?

### 4.4 Treat danger to the last royal as its own problem

**The idea.** Material answers "who is ahead". It cannot answer "is the leader's royal safe", and 12% of games turn on the second question. Two tools are missing: a measure of danger that acts dozens of plies early, and a narrow solver for the last ten.

**Why here.** Section 2.7. The early signal separates the two groups well. In the upsets the last royal was under attack at 31% of the earlier turns, against 0.8% in ordinary won games. Counting recent attacks is cheap, so it could serve as a trigger. When it fires, the engine could spend more time, prefer trades that remove attackers, and give up some material for safety.

The solver has a natural defensive use too, borrowed from 4.1: ask whether *passing* would lose by force. If it would not, the whole class of quiet moves is safe from that threat at once. If it would, only the moves that meet the threat need attention. Ask before playing the chosen move, not at every leaf.

**Precedent.** Shogi treats the endgame as a separate discipline. Its [proof-number solvers](https://content.iospress.com/articles/icga-journal/icg24405) find mates hundreds of plies long. It also distinguishes a *threatmate*, where the opponent will mate if you pass, from a *brinkmate*, a threatmate with no defence. [Dual lambda search](https://www.springerprofessional.de/dual-lambda-search-and-shogi-endgames/1276038) was designed for shogi endgames.

**What could defeat it.** The ceiling is limited, at my estimate of 35 Elo for perfect defence. Being attacked often may be a symptom of a position already beyond saving. Earlier work in this repository found that a two-millisecond mate probe [returned no answer on real positions](../royal_eval_smoke/README.md), and that penalties for a cramped royal cost 5% to 10% of speed. In the ratings snapshot, the agents carrying different royal terms average 607 to 677, three to five agents per term, which shows no clear winner. My data suggests a different signal from either: a history of repeated attack.

**The question to answer first.** In the ten upsets with early warning, take the position when the third attack arrives. Can a much longer search still hold it? If yes, an alarm at that point is worth building. If no, it comes too late, and the evaluator needs to charge for an exposed last royal before the attacks begin.

### 4.5 Give learning a comparative job

**The idea.** Ask a network which of these siblings is better, not what this position is worth. Cap its effect at a few points, as the 1% scaling does now, and test it by whether the moves it changes hold up in a deeper search.

Section 2.3 suggests why this could succeed where a value residual failed. If the explanation there is right, four things should follow, and each can be tested:

1. A residual *centred within each sibling group* should tolerate a larger scale.
2. The harm from a large residual should grow with the number of alternatives, so it should be milder in recapture sequences.
3. Training on sibling comparisons should beat training on outcomes at equal size, even if its outcome error is worse.
4. A second, independent evaluator that only *checks* the first one's choice should help more than averaging the two. That is the [double-estimator remedy](https://arxiv.org/abs/1509.06461v1) used in reinforcement learning.

Section 2.1 also suggests where such a network could work inside the tree. A depth-4 search has about 18 cutoffs three plies above the leaves, and only 68% of them come from the first move tried. A millisecond of thought at each of those would cost almost nothing, and each correction saves a whole subtree.

**Precedent.** Training on comparisons is well established. Tesauro introduced it and used it on part of Deep Blue's evaluator, and Hoki's version drove Bonanza and then [most top shogi programs](https://arxiv.org/pdf/1801.07411). David Wu's Arimaa program, facing thousands of moves a turn, [learned a move ranking from expert games and pruned hard with it](https://econcs.seas.harvard.edu/resource/dwuthesispdf), and won the Arimaa Challenge against human players. Coulom reached [34.9% move prediction in Go from 652 games](https://www.remi-coulom.fr/Amsterdam2007/icgaj.pdf) with a small pattern model. We have far more games, but our own agents played them, so a network trained on them would learn their habits.

**What could defeat it.** Labels. Our own depth-4 choices are unsettled (section 2.8), so imitating them has a low ceiling. Labels from searches 10 to 50 times longer are affordable on the existing CPUs in modest quantity. Training fits the $50 GPU budget, since the network needed is small.

### 4.6 Remember more than a position

**The idea.** The engine forgets everything between moves. It clears its tables, history and killers and rebuilds its picture of a board on which two of several hundred pieces have moved.

**Measured** on 58 positions, comparing a player's turn with the same player's next turn two plies later:

| From one turn to the next | |
|---|---:|
| Legal moves that were already legal | 92% |
| Of those, moves whose value *relative to passing* changed by 15 points or less | 94% (median position 98%) |
| Median rank of the new best move (or one within 5 points) in the previous turn's ranking | 1 |
| Same, when ranked by static score instead | 200 |
| New best move found in the previous turn's top 30 | 78% |

These are two-ply values, so this is a statement about shallow conclusions. Those are cheap to recompute: the first two iterations take about 80 ms. Carrying over a move ranking would therefore save little by itself. The larger prize is in the deeper conclusions, where proofs cost seconds and, if this pattern holds, more than nine in ten are untouched by the last two moves. The aim would be to work out which conclusions the last two moves affect and recompute only those.

A position hash cannot carry this knowledge, because every move changes the hash. The things worth remembering are smaller: this reply punishes doing nothing, this major is trapped, this line opens if that pawn moves. These are the stored refutations of 4.1, reused on the next turn.

**Precedent.** Strong chess engines keep their transposition table and age their histories between moves, and tree-search programs keep the subtree under the move played. The incremental version proposed here, which works out what a move invalidated, is closer to Kaissa's analogy method than to anything in current engines.

**What could defeat it.** A stored score can be wrong once the position has changed, and the repetition rule makes that more likely. A stored move is safer, because it only decides what to try first.

## 5. More ideas worth keeping alive

**Speculative, high upside**

- **Fight-by-fight search.** Distant exchanges may be nearly independent, so values might add. Go endgames gained enormously from this in [Müller's decomposition search](https://ijcai.org/proceedings/1999/83), which handled solutions over 60 moves long where alpha–beta failed at about 15 remaining moves. Our sliders cross the whole board, so independence is doubtful. A cheap test: take pairs of distant captures and measure how often their joint value equals the sum. In these games 24–27% of moves in the first 300 plies land within five squares of the previous move, against 8.5% for random pairs, so play is local but not strictly so.
- **Is the 1% network better than noise?** [Beal and Smith](https://people.csail.mit.edu/heinz/iccaj_db/node7.html) found that purely random leaf values make chess search stronger with depth, because having more options raises the maximum. So part of what the 1% network adds could be the same effect. To test it, play the 1% network against random noise of the same size. If they score alike, the network is only breaking ties.
- **Plans as moves.** After ply 600 about 60% of the winner's gain comes from changes of 100 points or less. No search we can afford sees a 20-move redeployment. Searching over goals ("bring this piece to that sector") with cheap move-level execution might. I have no evidence for or against it.

**Established, narrower**

- **An opening reference set.** Section 2.6 shows the same few positions met in most games, at the hardest moment. A few hours of offline search on the first dozen plies would give better reference answers than the tournament searches do, and those could be used to test other changes.
- **Clock use.** The median bank falls from 57 seconds to about 12 by plies 200–300, so spending is already front-loaded. Allocating it by position instead, using the warning signs in 4.2, is untested.

**Where I would not go next**

- **Neural Monte Carlo search.** One network evaluation per simulation, hundreds of children to rank, and no strong prior to start from. It needs hardware well beyond the stated budget and a policy that does not exist. Revisit it if 4.5 produces one.
- **Larger value networks trained on the same outcomes.** If section 2.3 is right, they will fail for the same reason.
- **Further refinement of ordering near the leaves.** Perfect ordering there would save 2% to 5% of the moves (section 2.1).

## 6. Questions you may not have asked

1. **How much is already decided at ply 50?** The static score at ply 50 predicts the winner with an area under the curve of 0.67. We do not know how high that number could go. To find out, take about 50 positions from ply 50 and play each one 20 times between two copies of the same agent. If most positions give lopsided results, a better evaluator has a lot to gain there. If most split evenly, 0.67 may be near the limit, and evaluation work should target later positions.
2. **Do evaluators fail mostly on positions their own search chooses?** Ordinary validation error has already misled us once: the full-strength network predicted results better than the 1% version and played much worse. A more relevant test is to measure each evaluator's error twice, on positions from its own games and on positions from games between other agents. If the gap between the two tracks rating better than ordinary error does, it could be used to choose networks before spending tournament games on them.
3. **Do our reductions and pruning cost more than the ply they buy?** Compare the normal depth-3 search with a depth-2 search that has no reductions or pruning, and score both sets of moves with the longer reference from section 4.2. If the plain depth-2 choices are as good, the shortcuts are too aggressive.
4. **Do piece prices depend on search depth?** Prices were fitted on games between agents that see three or four plies. A Hook Mover may be worth 1,624 partly because opponents cannot see far enough to trap it. Refit the prices on longer-time games only and check whether the range capturers move relative to the rest. If they do, prices need refitting after each large search improvement.
5. **Could tournament games end sooner?** In these 240 games I tested stopping once both players had agreed on the same leader for 20 consecutive plies. With a 2,000-point threshold, 128 games end early and 29% of thinking time is saved, but 6 games get the wrong winner and 3 draws are lost. With 3,000 points, 68 games end early, 12% is saved and 3 get the wrong winner.
6. **When two agents disagree about a position, which one is right?** Every game record holds both players' static scores. Take the positions where they differ most, see which side the result favoured, and group them by the pieces on the board. That would show which piece prices are most likely wrong, using games we already have.

## 7. If the target becomes 15+5

Moving from 1+1 to 15+5 gives roughly five times the increment and fifteen times the bank. Each extra ply currently costs a factor of five to eight, so that buys about one ply, perhaps a little more. I measured nothing at 15+5. These are expectations from the results above.

- **Sets of moves and memory (4.1, 4.6) probably gain**, since a larger tree repeats more of the same work.
- **Comparable scores stay important.** One more ply flips the odd–even swing instead of removing it, and depths 3 and 4 still differ by a median of 83 points today.
- **Uneven effort (4.2) probably gains.** There is more time to move from easy positions to hard ones.
- **Royal danger (4.4) keeps its value.** The main search sees one ply further. The warning signs come dozens of plies before that.
- **Learned comparison (4.5) can use a larger network**, at the root and near it.

## 8. Method and limits

**Engine and games.** Experiments used a scratch copy of the engine at `d082f9e` with counters and switches added, built in release mode and run on a 4-core cloud machine. None of that code is in the repository. The games are the 240 recent 1+1 games (slots 17204–17445) among the 247 in PR 320, at commit `61ab855f`. The search agent was `BROAD1` with the Wide Balanced 1% network unless a table says otherwise. Per-position results are in [`evidence/`](evidence/).

| File in `evidence/` | Supports |
|---|---|
| `tree-depth3.csv`, `tree-depth4.csv`, `ordering-waste-depth3.csv`, `ordering-waste-depth4.csv` | 2.1 |
| `quiet-equivalence.csv` | 2.2 |
| `residual-scale.csv` | 2.3 |
| `opening.csv` | 2.6 |
| `royal-danger.csv` | 2.7 |
| `leaf-consistency.csv`, `score-swing.csv`, `offset-between-moves.csv`, `threat-list-changes.csv` | The opening part of section 4, on comparable scores. `score-swing.csv` also holds the all-minus-two reduction and the per-position offset |
| `convergence.csv` | 2.8 and 4.2. It also shows the swing in 2.4, with means of −22, +38, −40 and +55, because this run had the bound from 4.1 switched on |
| `mini-matches.csv` | 2.8, 4.1 and the opening part of section 4 (`turn_d2`, `turn_t400`) |
| `frontier-bound.csv`, `network-cost.csv` | 4.1 |

The remaining game statistics can be recomputed from the PR 320 games. The scores after every quiet move, and the turn-to-turn comparison in 4.6, are summarised here but not stored.

**Positions.** The tree, bound, residual and convergence experiments share 60 positions drawn from different games and stages. The slower "every quiet move" experiment used 30 of them. I stopped one that ran far too long and dropped one with a mate score, which leaves 28. Two of the 60 are missing from the residual-scale table. In 3 to 6 of the 60, the depth-4 search did not finish within its 30 to 40 seconds, and the partial work is counted. For those experiments the position is the unit, and a few large positions dominate the totals, so I give medians as well.

**Main limits**

- **The engine is its own judge.** "Best move" means best according to a deeper search by the same engine. Where the evaluator is blind, so are these tests. Nothing here measures playing strength in a way that could replace the tournament.
- **Fixed-depth time savings are not Elo.** The bound in section 4.1 saved 40% of the time and did not measurably change results in 96 fast games.
- **The mini-matches are rough.** The two in 2.8 and 4.1 used 100 to 400 ms a move, started from tournament positions at plies 20 to 60, and were cut off at 120 or 160 plies. A side leading by 700 on the average of both engines' scores was given the win. The two in the comparable-scores part are described there.
- **The threat rule was tested at shallow depth.** Its equal-depth match was at depth 2 only. The leaf-consistency test uses the engine's own values and prices, so it measures agreement with itself, not truth.
- **Royal danger was found by looking.** I chose the 21-to-61-ply window and the "three or more" cut after seeing the sequences. The contrast with the control games is large, but it should be confirmed on games not used here.
- **The solver follows direct attacks only.** It cannot see wins that begin with a quiet move. "No forced loss" means none of that kind.
- **Self-flattery and rating share the same games**, and many agents are close relatives. The correlation is a lead.
- **Game-record comparisons mix evaluators.** Different agents carry different material tables. The odd–even table judges each agent by its own evaluator to avoid this. The upset and opening counts use one neutral table (v9 prices).
- **Papers were read as abstracts and search extracts.** I could not open most full texts. Quoted results are as those extracts state them, and details of method may matter more than I can tell.

## 9. Sources

Links are given where each source is used. The ones that shaped the argument most:

- **Size of the minimal tree:** [Plaat and colleagues on chess, checkers and Othello](https://arxiv.org/abs/1404.1518v1).
- **One argument for many moves:** [Kaissa's method of analogy](https://link.springer.com/chapter/10.1007/978-1-4612-3796-9_3), [CAPS-II refutation descriptions](https://chessprogrammingwiki.netlify.app/caps), [lambda search](https://content.iospress.com/articles/icga-journal/icg23402), [Connect6 relevance zones](https://ir.lib.nycu.edu.tw/bitstream/11536/32262/1/000295471600004.pdf), [relevance zones for Go](https://ojs.aaai.org/index.php/AAAI/article/view/21278).
- **Maximum over noisy estimates:** [Double Q-learning](https://arxiv.org/abs/1509.06461v1), [the optimizer's curse](https://statmodeling.stat.columbia.edu/2026/07/01/the-optimizers-curse/).
- **Uneven effort:** [Russell and Wefald](https://ijcai.org/proceedings/1989/53), [Korf and Chickering](https://www.microsoft.com/en-us/research/?p=342491), [Cohen-Solal and Cazenave](https://arxiv.org/abs/2012.10700v2).
- **Comparable scores:** [SUPER-SOMA](https://aifactory.co.uk/downloads/SUPER-SOMA.doc), [Plaat on MTD(f)](https://people.csail.mit.edu/plaat/mtdf.html), [Heinz on odd–even instability](https://people.csail.mit.edu/heinz/dt/node54.html), [sums of switches](https://arxiv.org/pdf/1908.08471), [TreeStrap](https://papers.nips.cc/paper/3722-bootstrapping-from-game-tree-search).
- **Large shogi variants:** [H. G. Muller on Inferno](https://talkchess.com/viewtopic.php?p=708477) and [on attack maps at Taikyoku size](https://talkchess.com/viewtopic.php?p=833059).
- **Learning from comparisons and small data:** [comparison training](https://arxiv.org/pdf/1801.07411), [Wu's Arimaa thesis](https://econcs.seas.harvard.edu/resource/dwuthesispdf), [Coulom's Go patterns](https://www.remi-coulom.fr/Amsterdam2007/icgaj.pdf).
- **Endgame danger:** [proof-number search for tsume shogi](https://content.iospress.com/articles/icga-journal/icg24405), [dual lambda search](https://www.springerprofessional.de/dual-lambda-search-and-shogi-endgames/1276038).
