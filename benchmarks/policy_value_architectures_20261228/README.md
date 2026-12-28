# Neural networks for choosing moves and judging positions

28 December 2026. Engine at `8f769b8` plus experiment code, with the same movement rules as `d1f89aa`. This answers the
[architecture brief](../../research/policy-value-architecture.md) from PR #336. All experiments ran in a scratch
copy on four CPU cores. Nothing was rented, and the engine and tournament are unchanged.

**Update, later the same day.** [Implementation details](details.md) defines every input and gives timings. It also lowers my estimate of the threat
evaluator: most of its signal comes from an exact two-ply exchange, too slow for a leaf. Hold the evaluator until the
move network has been tested. The [code](../../research/policy_value_lab/README.md) is now in the repository.

## 1. Short answer

**Start with a small network that scores each legal move, trained on scores from our own search.**
In 240 unseen positions I compared the best of its first ten moves with the best move on the board.
It fell 36 points short, and 49 with the faster features used in the matches below. Our best hand rule fell 75 short
and the engine's present ordering 182. The network learned from 4,029 positions, whose labels took under two core-hours.

**It has not yet made a stronger player.** Used to shorten the move lists, it scored 87.5% ± 6
against our capped search at 14,000 nodes a move. At 45,000 nodes the best version scored 56.2% ± 15,
and at 400 ms with everything counted 55.5% ± 10. Finding out why should be the first use of the money.

**Three results should shape the plan:**

- **What the network learns from matters.** Search scores in place of played moves cut the points lost
  by about 50. Forty thousand played moves did worse than one thousand search-scored positions.
- **What it is told matters as much.** Knowing the opponent's best reply to each move is also worth about
  50 points. An approximate version costs about 3 µs a move, and a better approximation is the clearest feature work.
- **The type of network has mattered least.** Convolutional, attention and ray networks added at most
  about one percentage point when predicting played moves. With search-scored labels, the convolutional and attention
  networks were no better than the small network.

| Direction | Verdict | Main reason |
|---|---|---|
| [Move network on search scores](#51-move-network-with-reply-features-trained-on-search-scores) | **First** | Largest measured gain in move choice, trains in two minutes on one core |
| [NNUE-style evaluator with threat inputs](#52-incremental-evaluator-with-threat-inputs) | **Second, after the move network** | It could see what search has no time to reach. Threat and other summaries explained 28% of the material change four plies ahead, against 1% for material, but the affordable part explained 14%. Piece placement added nothing measurable on 168 games |
| [Convolutional or attention network](#53-convolutional-or-attention-network-first-as-an-offline-teacher) | One comparison, on more labels | Small gain on quiet moves that grew with data |
| [Tree search guided by the move network](#54-tree-search-guided-by-the-move-network-not-yet) | Not yet | A first prototype scored 60%, 42.5% and 34% against our search at 100, 400 and 1,600 ms a move |
| [Ray network](#55-ray-network) | Not now | Built for our sliders, but gained nothing measurable |
| [General graph network](#56-general-graph-networks-not-yet) | Not yet | Its edges must be rebuilt after every move, and the ray network already tested the cheap version |
| [AlphaZero-style training from scratch](#57-alphazero-style-training-from-scratch-no) | No | About $370 for 20,000 games, where chess needed 44 million |

**[The first $50](#9-a-first-round-of-experiments):** about $20 on how the search should use a shortlist, $12 on the
evaluator, $8 on more labels and one board network, $5 on checks and $5 held for retesting tree search. Nearly all of it is CPU time.
Nothing here yet justifies $200 a month. [Section 9](#9-a-first-round-of-experiments) lists the results that would.

## 2. Where a network can run

I counted the positions where the capped search lists every move, over 40 positions with 130,000
nodes each. Each search took about 1.1 seconds.

| Plies above the leaves | Positions per search | Time each if the network may use 10% of the clock |
|---|---:|---:|
| 1 | 4,545 | 0.02 ms |
| 2 | 351 | 0.3 ms |
| 3 | 78 | 1.4 ms |
| 4 or more | 30 | 3.7 ms |
| The root | 1 | 110 ms |

| Scorer, one CPU core | Time for one position | Includes features? |
|---|---:|---|
| Move network, cheap features | 1.6 ms | Yes |
| Move network, once-per-board reply features | 3.0 ms | Yes |
| Move network, exact reply features | 23 ms | Yes |
| Convolutional, 32 channels, three blocks | 3.1 ms | No |
| Attention over 144 regions, three layers | 4.7 ms | No |
| Ray network, 32 channels, three layers | 5.5 ms | No |

The first three ran in Rust at about 830 moves a position. The last three ran in PyTorch at 925
moves, and each also needs the move features.

- **At the leaves and one ply above,** only tables or a few additions per move are affordable.
- **Two plies above,** today's move network roughly halves the nodes searched in a fixed time. It
  needs to be about ten times faster.
- **Three or more plies above,** it costs about 30% of the nodes.
- **At the root,** anything here fits.

A small board network costs about as much as the move network's features. Speed is not a reason to
rule it out above the leaves. A tree search has the same limit: at 3 ms a position it can
open at most about 330 positions a second on one core.

## 3. What I measured

I exported 58,141 positions from the 240 recent tournament games in the repository, with every
legal move and its features. Models trained on 168 games (40,701 positions) and were tested on 48
others (11,579 positions). Both games of an opening pair stayed on the same side of the split.

### 3.1 The label matters more than the network

A policy is useful here if its shortlist contains a good move. To measure that, I searched **every**
legal move in 240 unseen positions, then two plies beyond each. The tables give the points
lost by the best move in the shortlist, compared with the best move on the board, capped at 400.
For scale, a Rook is priced at 37 and a Hook Mover at 1,624.

The networks below trained on one of two labels. "Played moves" means copying the move from the
game. "Search-scored" means matching the scores that a short search gave to every candidate, in
4,029 positions from the training games. Those labels took under two core-hours.

This second judge searches one ply deeper than the search that made the labels:

| Shortlist from | Best of 1 | Best of 10 | Best of 30 |
|---|---:|---:|---:|
| Moves played in the games | 128 | | |
| Engine's present ordering | 238 | 182 | 152 |
| Hand rule: exchange plus 0.1 × threat | 159 | 75 | 47 |
| Move network, 40,701 played moves | 151 | 83 | 61 |
| Convolutional, 40,701 played moves | 150 | 81 | 61 |
| **Move network, 4,029 search-scored positions** | 121 | **36** | **19** |
| Same, once-per-board reply features | 150 | 49 | 20 |
| Convolutional, played moves first, then the scored positions | 130 | 33 | 20 |
| Attention, same two steps | 125 | 38 | 24 |
| Move network, same two steps | 122 | 36 | 18 |
| The two-ply search that made the labels | 76 | 27 | 17 |

| Difference, best of 10 | Points | 95% interval |
|---|---:|---:|
| Search-scored labels, against 40,701 played moves | −48 | −69 to −28 |
| Search-scored labels, against played moves in the same positions | −51 | −72 to −33 |
| Move network on search labels, against the hand rule | −39 | −56 to −23 |
| Once-per-board version, against the hand rule | −26 | −45 to −8 |
| Reply features, against cheap features | −53 | −69 to −37 |
| Move network, against linear on the same features | −29 | −45 to −14 |
| 4,029 scored positions, against 1,000 | −13 | −25 to −3 |
| Move network, against convolutional, both trained in two steps | +3 | −5 to +11 |
| Move network, against attention, both trained in two steps | −2 | −11 to +5 |

- Changing the label is worth about 50 points. Changing the architecture made no difference I could detect.
- The network's ten candidates are nearly as good as its teacher's (+9, −6 to +25). Its single
  first choice is 45 points worse (24 to 67). It can choose what to search. It cannot replace the search.
- On 194 positions one plausible bad move away from those games, the best of ten loses 40 points
  for the search-trained network, 74 for the hand rule and 88 for the network trained on played moves.

**Labels and reply features help about equally, and the gains nearly add up.** This is the best of ten
under the two-ply judge, which scored every move. Lower is better.

| Move network with | Trained on 40,701 played moves | Trained on 4,029 search-scored positions | Gain from the labels |
|---|---:|---:|---:|
| Cheap features | 107 | 68 | 39 (24 to 55) |
| Exact reply features | 69 | 36 | 33 (19 to 47) |
| Gain from the features | 38 (27 to 50) | 32 (18 to 48) | |

### 3.2 Inputs matter more than architecture for predicting played moves too

| Model | Weights | First choice | In first 10 | In first 30 | Training, one core |
|---|---:|---:|---:|---:|---:|
| Engine's present ordering | | 10.0% | 27.5% | 32.0% | |
| Hand rule: exchange plus 0.1 × threat | | 11.9% | 37.6% | 51.7% | |
| Linear, cheap features | 41 | 11.5% | 34.4% | 46.8% | 45 s |
| Linear, all features | 50 | 18.2% | 47.2% | 59.6% | 46 s |
| Move network, cheap features | 86,401 | 16.7% | 43.0% | 55.1% | 104 s |
| Move network, once-per-board reply features | 87,553 | 17.9% | 49.6% | 63.4% | 106 s |
| **Move network, exact reply features** | 87,553 | **22.3%** | **54.7%** | **67.2%** | 106 s |
| Same without piece or square identities | 10,561 | 21.4% | 53.8% | 65.5% | 73 s |
| Same plus a pooled board vector | 323,265 | 22.2% | 55.1% | 67.5% | 5 min |
| Boosted trees, all features, 20,000 positions | | 20.5% | 54.5% | 65.4% | |
| Convolutional, all features | 262,561 | 22.4% | 55.7% | 68.7% | 20 min |
| Attention over 144 regions, all features | 606,669 | 22.4% | 55.8% | 68.8% | 54 min |
| Ray network, all features | 249,889 | 22.0% | 55.1% | 67.9% | 48 min |
| Convolutional, cheap features only | 261,409 | 16.8% | 45.3% | 57.8% | 17 min |

Each figure has a 95% interval of about ±3 points. Paired differences on the same positions are tighter:

| Difference, in first 10 | Points | 95% interval |
|---|---:|---:|
| Exact reply features, over cheap features | +11.7 | 10.3 to 13.1 |
| Move network, over linear on the same features | +7.5 | 6.5 to 8.5 |
| Identities, over none | +0.8 | 0.3 to 1.4 |
| Convolutional, over the move network | +1.0 | 0.4 to 1.6 |
| Attention, over the move network | +1.1 | 0.5 to 1.8 |
| Ray network, over the move network | +0.4 | −0.1 to 1.1 |
| Convolutional, over the move network, **42 training games** | −1.0 | −2.1 to 0.0 |

The board networks' gain is almost all in quiet moves, and it grew with data. That is the best
argument for trying them again on a larger set.

From 21 to 168 training games, agreement in the first 10 rose from 50.9% to 54.7%. The points lost by
the best of ten, under the two-ply judge, went from 75 to 69 (difference 6 ± 8). More games of the same kind improve
the copy without a clear gain in the shortlist.

### 3.3 Better shortlists have not yet won games at equal time

Every match below is against our capped search, which keeps all captures and 30 quiet moves per
list. The policy side keeps only the best moves of any kind, and more at the root. "Free" means the time
spent choosing moves is not charged.

| Policy side | Limit for each side | Games | Score | Plies searched, against ours |
|---|---|---:|---:|---:|
| Network's best 10, from 2 plies up | 14,000 nodes, network free | 64 | 87.5% ± 6 | 3.7 against 2.4 |
| Hand rule's best 10, from 2 plies up | 14,000 nodes, rule free | 40 | 56.2% ± 18 | 4.6 against 2.6 |
| Network's best 10, from 2 plies up | 45,000 nodes, network free | 24 | 45.8% ± 13 | 5.0 against 3.6 |
| Same, plus up to 10 killer and history moves | 45,000 nodes, network free | 40 | 55.0% ± 10 | 4.8 against 3.6 |
| Network's best 40, from 2 plies up | 45,000 nodes, network free | 32 | 56.2% ± 15 | 4.2 against 3.6 |
| Network's best 10, from 2 plies up | 400 ms, everything counted | 64 | 41.4% ± 8 | 4.4 against 3.6 |
| Network's best 10, from 3 plies up | 400 ms, everything counted | 60 | 52.5% ± 12 | 4.3 against 3.6 |
| Same, plus up to 10 killer and history moves | 400 ms, everything counted | 64 | 55.5% ± 10 | 4.3 against 3.6 |
| Tree search, average of all lines | 400 ms, everything counted | 40 | 22.5% ± 9 | 16.6 against 3.6 |
| Tree search, best line | 400 ms, everything counted | 40 | 42.5% ± 13 | 6.7 against 3.4 |
| Tree search, best line | 100 ms, everything counted | 40 | 60.0% ± 11 | 4.9 against 2.6 |
| Tree search, best line | 1,600 ms, everything counted | 40 | 33.8% ± 7 | 9.4 against 4.6 |

Some of these matches share starting positions, which allows tighter comparisons:

| Comparison on shared starting positions | Starts | Difference in score | 95% interval |
|---|---:|---:|---:|
| 14,000 nodes: network's best 10, against hand rule's best 10 | 20 | +30 | 10 to 50 |
| Network's best 10: 14,000 nodes, against 45,000 | 12 | +40 | 23 to 58 |
| 45,000 nodes: with killer and history moves, against without | 12 | +15 | 4 to 27 |
| 400 ms, from 3 plies up: with killer and history moves, against without | 29 | +1 | −8 to +9 |
| 400 ms: network from 3 plies up, against from 2 | 29 | +12 | −2 to +26 |
| Tree search at 400 ms: best line, against average of all lines | 20 | +20 | 6 to 35 |
| Tree search, best line: 100 ms, against 400 ms | 20 | +18 | 2 to 30 |
| Tree search, best line: 400 ms, against 1,600 ms | 20 | +9 | −6 to +24 |
| Tree search, best line: 100 ms, against 1,600 ms | 20 | +26 | 13 to 40 |

- **At 14,000 nodes the network's choices matter.** The hand rule searched even deeper with the same
  number of moves and scored much less.
- **At 45,000 nodes that lead is gone.** One second a move is about 120,000 to 130,000.
- **Part of the loss was my own mistake.** The capped search always tries its killer and history
  moves, which are quiet replies that refuted something nearby. My first version dropped them. Two
  plies above the leaves, putting back up to ten of them helped.
- **The two versions with those moves score 55.3% together,** over 104 games (48% to 62%). That is
  consistent with no gain and with 85 Elo.
- **Tree search gets worse, relative to ours, as time grows.** It scored 60.0%, 42.5% and 33.8% at 100, 400 and 1,600 ms.
  At 1,600 ms it looked 9.4 plies ahead against 4.6 and still lost. It keeps the same best 32 moves at
  every position however long it runs, so more time only goes deeper into those lists. That may be the cause. I have not tested it.

**The offline measure predicts far more than this.** The table shows what each search's own
shortlist gives away, under the two-ply judge.

| Shortlist | Moves, ordinary positions | Points lost | Moves, after a mistake | Points lost |
|---|---:|---:|---:|---:|
| Captures and 30 quiet moves, engine order | 108 | 75 ± 15 | | |
| Captures and 30 random quiet moves | | | 74 | 118 ± 21 |
| Captures and 30 quiet moves, hand rule | 108 | 15 ± 7 | 74 | 30 ± 12 |
| Captures and 30 quiet moves, network | 108 | 12 ± 6 | 74 | 21 ± 10 |
| Network's best 10 | 10 | 38 ± 11 | 10 | 43 ± 13 |
| Network's best 40 | 40 | 15 ± 7 | 40 | 24 ± 9 |

The network's ten moves give away half as much as today's list and leave time for about one
more ply. In [my earlier report](../search_directions_20261225/README.md) a ply bought with extra time was worth
roughly 200 Elo or more. Here 1.2 extra plies came with +35 Elo (−38 to +111). Three explanations
fit, and I have not separated them:

1. **Mistakes add up with depth.** A missing reply can only make the move before it look better than it is. The
   search then prefers the moves whose refutation was left out. A deeper tree offers more of them.
   This fits the fall from 14,000 to 45,000 nodes.
2. **Some captures are dropped.** Today's list keeps every capture. After a mistake, the best answer is a capture in 36% of positions.
3. **The judge is too kind.** It scores one choice at a time and cannot see errors combining along a line.

### 3.4 Judging positions: threats help, piece placement has not yet

I trained small models to predict how material changes 4, 16, 64 and 256 plies later, and who wins,
on the same split. The table shows the share of variance explained on unseen games.

| Inputs | 4 plies | 16 plies | 64 plies | 256 plies | Log loss, winner |
|---|---:|---:|---:|---:|---:|
| Material and piece counts | 1% | 0% | 0% | 3% | 0.433 |
| Plus [26 board summaries](details.md#1-the-26-value-inputs), mostly threats and exchanges | 28% | 16% | 8% | 6% | 0.400 |
| Plus piece on square (NNUE style) | 26% | 16% | 8% | 7% | 0.396 |
| Plus a convolutional board | 23% | 15% | 7% | 7% | 0.402 |

- **Threat summaries** add 26 points at 4 plies (95% interval 20 to 33), 16 at 16 plies (10 to 23)
  and 7 at 64 plies (4 to 12). At 256 plies the gain is not clear (−4 to +8).
- **On who wins,** they improve the log loss by 0.033 (0.000 to 0.069).
- **Piece placement** adds nothing measurable beyond them. With only 168 results to learn from, this
  does not show that placement is irrelevant.
- **Training on 42 games instead of 168** made the NNUE-style model worse at every horizon from 4
  plies on, so more data should still help it.

A leaf search already sees some of what the threat summaries capture, so part of this gain is not
new to the engine.

## 4. Where I disagree with our existing reports

**"Train the policy on the moves played in tournament games."** (Brief and
[MCTS plan](../../research/neural-mcts.md)) This is the wrong main source of labels. A thousand
positions scored by search made a better shortlist than forty thousand played moves. Use the
archive to choose positions, and a search to label them.

**"Report recall of the teacher's move."** (Brief) The played move gives away 128 points on average
and is within 20 points of the best in 37% of positions. The hand rule finds the played move much
less often than the move network trained on played moves, yet its shortlists are at least as good. Report points lost.

**"Exposed lines and best replies are expensive, so keep them for teaching."** (Brief) They help as
much as changing the labels does, and an approximate version costs about 3 µs a move.

**"Consider renting a GPU for training."** (Brief) The move network trains in two minutes on one
CPU core. Labels and matches cost the money, and both run on CPUs.

**"A learned ranker kept 78–79% of useful moves, against 90% for the threat and rescue rule."**
(Quoted in the brief) That comparison had 47 positions and no reply features. With those features and 4,029 positions,
the network beats a similar hand rule by 39 points at ten candidates.

**"Better shortlists should win games."** (My own assumption here) Not so far. At 45,000 nodes and at 400 ms the
best versions score about 55%, which is not clearly better than even.

**One conclusion I expected to overturn and could not** is that full neural tree search
[belongs near the bottom](../search_directions_20261225/README.md) for now. The prototype did well at 100 ms, evaluating
far fewer positions than our search, then lost ground each time the clock was lengthened. This is one prototype with untuned settings, a small network and
the material evaluator. It does not rule out a stronger version. It does say not to start self-play yet.

## 5. The architectures, ranked

The order reflects what each could add to playing strength in the next few months, given the cost of running
and training it.

### 5.1 Move network with reply features, trained on search scores

- **Inputs:** the 49 numbers in [§6](#6-a-first-feature-set-for-the-move-network).
- **Information flow:** each legal move passes through the same small network, 128 → 32 → 1. Moves
  do not see each other. Everything about the board arrives through the features.
- **Action score:** one number per legal move, so routes, promotions and two-step moves need no
  special treatment.
- **Value output:** none.
- **Position where it should win:** an attractive capture uncovers a line to a larger piece behind
  the mover. Present ordering puts the capture first. The network sees the reply.
- **What would change my mind:** none of the four ways of using it in
  [experiment A](#experiment-a-how-should-the-search-use-a-shortlist) beats the capped search over
  1,000 games at 45,000 nodes. The evaluator would then come first.

### 5.2 Incremental evaluator with threat inputs

- **Inputs:** piece on square, and attacker takes victim ([§7](#7-an-incremental-network-for-the-evaluator)).
- **Information flow:** two running sums, one per side, updated as pieces move, then small layers.
- **Action score:** a later addition. Give each move a small vector built from its mover, squares and
  victim, and multiply it with a 32-number summary of the board. Monty scores chess moves in a similar way.
- **Value output:** material plus a bounded correction.
- **Position where it should win:** material is level, and one side has several loose pieces
  attacked, more than it can save in one move. The material count sees nothing, and the capture
  search sees only the first loss.
- **What would change my mind:** on sibling positions from unseen games, threat inputs do not
  order moves better than material plus today's capture search. That costs a few dollars to find out.

### 5.3 Convolutional or attention network, first as an offline teacher

- **Inputs:** piece, attack counts and cheapest attackers for every square.
- **Information flow:** the convolutional version used three residual blocks of 3×3 filters, so each
  square sees 13 squares across. The attention version cut the board into 144 regions of 3×3 squares, each
  reading all the others. Attention between single pieces costs more: 425 pieces make 181,000 pairs
  a layer.
- **Action score:** board vectors at the origin, destination and captured square, joined to
  the move features.
- **Value output:** averages over own pieces and enemy pieces.
- **Position where it should win:** a quiet developing move with no threat on either side. On 855 of those
  the convolutional network had the played move in its first 10 in 18.4%, against 15.9% for the
  move network (difference 1.1 to 3.9 points).
- **What would change my mind:** a gain of 5 points or more in the shortlist over the move network
  at 100,000 search-scored positions. With 4,029 the difference was within noise.

### 5.4 Tree search guided by the move network: not yet

- **Inputs, information flow and action score:** those of 5.1. The value comes from the present capture search.
- **Difference from textbook MCTS:** pass the best line up the tree, not the average of all lines.
  On the same starting positions that scored 20 points more (6 to 35).
- **Position where it should win:** a forcing line of six or more plies in which each side has one
  or two sensible moves. Alpha–beta stops at four plies. The tree search reached 6.7 on average at 400 ms and 9.4 at 1,600 ms.
- **What happened so far:** its score against alpha–beta fell from 60% at 100 ms to 34% at 1,600 ms.
- **What would change my mind:** a version whose score holds or rises from 400 to 1,600 ms. Let each position's list
  grow as it is visited more, and add whatever experiment A finds.

### 5.5 Ray network

- **Inputs:** same as 5.3.
- **Information flow:** in each layer, every square reads the first piece it meets in each of the
  eight directions, with its distance. This is a graph network whose edges are the board's open
  lines, so three layers connect a slider, its blocker and the piece behind.
- **Action score and value output:** same as 5.3.
- **Position where it should win:** a sweep through several pieces opens lines on the far side of
  the board.
- **What would change my mind:** I expected this to suit the game best. It gained nothing
  measurable over the move network and was the slowest to run. I would return to it if most ranking errors turn
  out to be uncovered lines two steps deep.

### 5.6 General graph networks: not yet

An edge for every attack or defence means rebuilding the graph after each move, and a sweep can
change dozens of edges. The gain would have to come from chains of relations, and the ray network
tested a cheap version of that. The published advantage of
[graph networks in chess](https://arxiv.org/abs/2410.23753) is moving from small boards to large ones,
and we have no smaller board with the same pieces.

### 5.7 AlphaZero-style training from scratch: no

A game lasts about 1,190 plies. At 100 simulations a move that is 119,000 network calls a game. If a rented
RTX 4090 managed 1,600 calls a second, one game would take 75 seconds, and 20,000 games
would cost about $370. [AlphaZero](https://arxiv.org/abs/1712.01815) played 44 million games to learn chess. Our
call rate is a guess, and the rest is arithmetic.

### Other approaches worth a place on the list

- **Let the network set the depth.** Search each move to a depth set by its probability, as
  [Giraffe](https://arxiv.org/abs/1509.01549) did, in place of a fixed cut. A move the network
  dislikes is then searched less, not dropped.
- **Harvest labels from the search itself.** Every search compares many siblings.
  [TreeStrap](https://proceedings.nips.cc/paper_files/paper/2009/file/389bc7bb1e1c2a5e7e147703232a88f6-Paper.pdf)
  trained on all of those. Most values in our tree are bounds, so the loss has to accept "at most this".
- **Compare moves with each other.** Let the best 60 candidates read one another before the final
  score. That is 3,600 pairs, far cheaper than attention over the board. Try it if errors are
  mostly between two similar threats.
- **A patch around the last move:** I would skip it. Only 21% of quiet moves in the test games started or
  ended within six squares of the opponent's last move.

## 6. A first feature set for the move network

All of these run in my scratch copy of the engine. Costs are per legal move on one core, at about
830 moves a position.

**Cheap: 0.9 µs a move, 40 numbers**

- *What the move does.* Captures anything, promotes, two-step, Free Eagle path, takes a royal,
  enemy material removed, own material removed.
- *Who moves.* Price before the move and the gain from promoting.
- *Safety of both squares.* Whether the origin and destination are attacked and defended, how many
  attackers and defenders, the cheapest attacker, and the exchange if the mover is taken back.
- *Geometry.* Forward and sideways distance, longest leg, rank of both squares, distance from the
  centre file.
- *What just happened.* Landing on the square the opponent just moved to, distance of both squares
  from it, moving the same piece again, undoing the last move.
- *What the opponent threatens.* The best capture if we passed, whether this move saves that
  victim, and whether it takes that attacker.
- *Position.* Static score, piece count, royals on each side.

**After the move: 9 numbers**

- The opponent's best reply capture, how much smaller it is than after a pass, and the exchange
  after subtracting it.
- Whether the reply takes the last royal, and whether a quiet move made things worse.
- Whether the landing square is safe, the largest piece now attacked, the largest undefended piece
  now attacked, and whether a safe move makes a real threat.

| How to compute the second group | Cost per move | Method |
|---|---:|---|
| Exact | 26 µs | Make the move, list the replies, undo it |
| Once per board | 2.6 µs, cheap features included | List the opponent's captures once after a pass. For each move, drop the captures it dodges, blocks or removes, add taking the mover where it lands, and add lines the mover uncovers |

The once-per-board version gives the exact reply value within one point for 90% of moves. It
catches 57% of the moves that change the reply by more than 20 points. Closing that gap is the
clearest feature work available.

**Identities.** Learned 24-number vectors for the moving piece before and after the move and for
the piece captured, and 12-number vectors for the two squares. They made no measurable difference with search
labels, so leave them out of the first version.

**Still missing.** Whether a piece is still entitled to promote, the number of other moves that also answer the main
threat, and whether the move repeats a position.

**To separate inputs from architecture,** train a linear scorer, the move network and one board
network on the same features and labels, then repeat all three without the reply features.

## 7. An incremental network for the evaluator

**Inputs,** both seen from the side to move.

1. *Piece on square*, with a row for every piece type. In training, build each row as the sum of a
   type vector, an ability vector, a square vector and a type-by-zone vector, then collapse the sum
   into one table for the engine. In a quarter of the training positions, 89% of the
   piece-and-square rows that occurred came from five games or fewer, so most rows need to share
   what they learn. The encoder in [`src/nnue/features.rs`](../../src/nnue/features.rs) shares by ability alone, so it cannot tell
   apart two piece types that move alike, and it has no input for the right to promote.
2. *Attacker takes victim*, as pairs of piece groups with a flag for whether the victim is defended.
   An average position has about 50 such attacks on enemy pieces, and 95% have fewer than 100,
   compared with 425 pieces on the board. Adding 50 rows is cheap. Finding them is the cost, and
   the capture search already lists most of them.

**Shape.** Two accumulators of 256 numbers, multiplied in pairs, then layers of 16 and 32, with
separate final layers for eight piece-count ranges.

**Outputs.** Material plus a bounded correction. Two more outputs, used only in training, predict the
change in material 4 and 16 plies ahead, and one predicts the result.

**Training.** Put most of the weight on ordering sibling positions, meaning positions reached by
different moves from the same parent, with a deeper search as the reference. Put the rest on matching that search's
score. Our old network predicted winners better across positions while making the agent weaker, so
judge the new one on siblings.

**Defer** the incremental engine code, wider layers and quantisation until a from-scratch version
gains at equal nodes.

## 8. What the logs cannot teach, and how to measure progress

**Missing from the logs**

- *The alternatives.* A record holds one move out of about 830, with no value for the rest.
- *Replies to bad moves.* Inside a search, most positions follow a move no player would choose.
- *The size of a mistake.* A record cannot say whether the played move was the only good one or one
  of forty.
- *Many independent results.* 40,000 positions from 168 games hold 168 results.

**Three test sets**

| Set | Contents | Tells us | Status |
|---|---|---|---|
| Ordinary | 240 positions from 48 unseen games, every legal move judged | Whether a shortlist keeps a good move | Built in scratch |
| After a mistake | 194 positions, each one plausible bad move away from the first set | Whether the policy knows refutations | Built in scratch |
| Long plans | About 100 level positions with no capture worth 20 points, each candidate played out by short games | Whether it understands development | Not built. At 100 ms a move, 20 games for each of five candidates is about 10,000 games |

**Measures, in this order**

1. Points lost by the best of the first 1, 10 and 30, with intervals from resampling whole games.
2. Matches at equal nodes, **at the node count a real move gets**. The same setting
   scored 87.5% at 14,000 nodes and 45.8% at 45,000. Use at least 45,000, and confirm at 130,000.
3. Matches at equal time.

**Points lost can reject a model but cannot approve one.** I also scored the single move chosen by eight
search settings on 238 judged positions. The settings differed by 21 points at most, with intervals
of ±25, and the measure did not show the large match result in [§3.3](#33-better-shortlists-have-not-yet-won-games-at-equal-time).
The judge sees about four plies ahead and shares our evaluator's mistakes.

**Splits.** Keep both games of an opening pair together, hold out whole games, and hold out one
agent family as a second test.

## 9. A first round of experiments

Everything here runs offline, away from the tournament. Costs assume a 48-vCPU machine at about
$1.70 an hour doing the work of 30 of my test cores. **Measure that ratio in the first ten
minutes,** because every figure below depends on it.

### Before renting anything

1. **Freeze the exporter.** Current movement rules, a version number and a mapping fingerprint in
   every file. Check both colours against the legal move list, including the three
   encoder traps in the brief.
2. **Add the missing inputs:** the right to promote, repetition, and how many moves answer the main threat.
3. **Pick label positions.** Half from tournament games, spread over agent families and phases. Half
   one to three plausible moves away from those games.

### Experiment A: how should the search use a shortlist?

Four versions, each playing the capped search for 1,000 games at 45,000 nodes:

1. The network's best 10, plus up to 10 killer and history moves. This is the best version so far.
2. The same with the network's best 20.
3. Every capture, plus 30 quiet moves chosen by the network. This changes today's engine least.
4. Version 1 with a check at the root. Before a move becomes the new choice, search it again with today's
   wide lists, and keep the old choice if the new move no longer looks better. A missing reply can only flatter the
   move before it, so this spends the extra work where such an error would change the move played.

The best version then plays 1,000 games at one second a move with everything counted. Each match costs about $4 and measures
to within about 20 Elo.

**Decide.** Versions 1 and 2 against 3 show whether dropping captures hurts. Version 4 against 1 shows whether flattered
moves are the problem. If only version 4 wins, checking matters more than a better network.

### Experiment B: do more search labels or more board context improve the shortlist?

- **Labels.** 100,000 positions. A one-ply search on every legal move, then a two-ply search on the
  best 40 plus the first 30 of the hand rule. At 1.6 seconds a position this is about 44 core-hours, or $3.
- **Models.** Linear, move network and convolutional network, all with the same features.
- **Sizes.** 5,000, 20,000 and 100,000 positions, three seeds each.
- **Judge.** Points lost at 10 and 30 on the ordinary and after-a-mistake sets.
- **Decide.** If the convolutional network beats the move network by less than 5 points at 100,000
  positions, stop board networks for policy. If the curve is flat from 20,000 to 100,000, use deeper
  labels or better features instead of more positions.

### Experiment C: can an evaluator order sibling positions better than material?

- **Labels.** One million siblings, in groups of 16 taken from inside our searches, each scored three plies deeper.
  At about 35 ms each this is about 10 core-hours, or $0.60.
- **Models.** Material, material plus piece on square, and the same with threat
  inputs. Train each on sibling order and on plain score matching.
- **Judge.** How often the better sibling is ranked first on unseen games, grouped by the size of the gap.
  Then matches at equal nodes with the correction bounded at 25, 50 and 100 points.
- **Decide.** Write the incremental engine version only if a from-scratch version scores at least
  53% at equal nodes.

### Experiment D, only if a version of A wins: does tree search stop losing ground?

- **Why wait.** At 100, 400 and 1,600 ms the prototype scored 60.0% ± 11, 42.5% ± 13 and 33.8% ± 7, over 40 games each.
  Running the same version again would add little.
- **Setup.** Two changes, tried separately: lists that grow as a position is visited more, and the winning rule from A.
  Each plays the capped search at 400 and 1,600 ms, about 330 games per time limit.
- **Decide.** Return to neural tree search if the score at 1,600 ms is at least the score at 400 ms. Self-play before
  that would train the network inside a search that gets worse with time.

### Spending

| Item | Estimate |
|---|---:|
| Checks, throughput measurement and mistakes | $5 |
| A: four matches at 45,000 nodes and one at one second a move | $20 |
| B: labels, plus one confirming match | $8 |
| C: labels, 10 GPU hours on an RTX A5000, two matches | $12 |
| D: about 1,300 games at two time limits, or held for C | $5 |
| **Total** | **$50** |

**Run A first.** If none of its four versions is ahead after 1,000 games each, about $21 is spent
including the checks. Skip the timed match and D, and put what is left into C.

**Going beyond $50** needs one of these, confirmed by a second match on fresh openings:

- a policy search that beats the capped search at equal time by 30 Elo or more;
- an evaluator that beats material at equal nodes by 30 Elo or more, with a costed plan for the
  incremental version;
- a tree search whose score rises with time and passes 50% at one second a move.

## 10. Infrastructure and cost

| Step | Cost | Basis |
|---|---|---|
| Replay games and write move, board and ray records | 15–30 ms per position on one core | Measured |
| Search labels, one ply on every move and two plies on about 68 candidates | 1.6 s per position on one core | Measured |
| Storage | 40 KB of move records and 8 KB of board per position. About 13 KB with 16-byte move records | First measured, second computed |
| Train a move network | 1,150–1,770 positions a second on one core | Measured |
| Train the small convolutional network | About 100 positions a second on one core | Measured |
| Train an NNUE on a GPU | 18,000–20,000 samples a second for a 15×15 Gomoku network on an RTX 4080 Super. Scaling by board area gives 3,000–3,500 | Borrowed, then scaled |
| Run the policy in search | 3 ms per position on one core | Measured |

Three passes over 100,000 positions take the move network about five minutes on one core.
A GPU becomes useful for the evaluator and for board networks beyond 100,000 positions.

| Machine, December 2026 | Price per hour | Use |
|---|---:|---|
| Runpod RTX A5000, secure cloud | $0.27 | Any network in this report |
| Runpod RTX 3090, secure cloud | $0.50 | Same |
| Vast RTX 4090 | about $0.41–0.45 | Larger board networks |
| Runpod RTX 4090, secure cloud | $0.89 | Same |
| Hetzner CCX63, 48 dedicated vCPUs | about $1.50–1.90 | Labels and matches |

At $200 a month the CPU machine gives about 118 hours, or 3,500 of my core-hours. That is about eight million
search-labelled policy positions, or 150,000 games at 400 ms a move.

## 11. What other projects did

"Read" means I read the project's own page or source. "Extract" means I only saw search extracts
of the paper, so check the source before relying on a number.

| Project | What it did | What it suggests here | Basis |
|---|---|---|---|
| [ChuStockfish](https://github.com/jh85/chustockfish), 12×12 Chu Shogi | Alpha–beta with an incremental network, trained on 926,262 search-leaf positions labelled by a transformer, plus 40,000 groups of sibling moves. Reports +104 Elo from the sibling loss (48 games) and +73 from 64 hand-made features (48 games). Material stays frozen and corrections are capped | The closest relative of our game. Compares siblings, keeps material fixed, and used under a million positions | Read. The author's own small matches |
| [Monty](https://github.com/official-monty/Monty), chess | Monte Carlo search on ordinary CPUs. The move score is one shared board vector times a row of weights per move. Inputs say which pieces are attacked and defended | A CPU-only neural tree search can work, and threat inputs feed both networks | Read, source code |
| [Rapfi](https://arxiv.org/abs/2503.13178), Gomoku | Alpha–beta on CPU with small networks distilled from convolutional ones. The policy orders moves and adjusts depth | Large networks as teachers, small ones in the search | Extract, trainer docs read |
| [Giraffe](https://arxiv.org/abs/1509.01549), chess, 2015 | A network predicts how likely each move is to be best, and the search spends nodes in proportion. +48 ± 12 Elo with network time excluded, over 3,000 games. A second figure of about +20 ± 12 probably includes it | The nearest precedent for a move network inside alpha–beta | Extract |
| [TreeStrap](https://proceedings.nips.cc/paper_files/paper/2009/file/389bc7bb1e1c2a5e7e147703232a88f6-Paper.pdf), chess, 2009 | Trained the evaluator on every node of the search tree. [Reported ratings](https://www.chessprogramming.org/Meep) are 2157 for that, 1362 for training on roots only, 1068 for the older TD-Leaf | Labels from inside our own search are plentiful and informative | Extract |
| [Stockfish](https://github.com/official-stockfish/Stockfish/commit/8e5392d79a36aba5b997cf6fb590937e3e624e80), [Devre](https://github.com/OmerFarukTutkun/Devre/pull/79) | Added attacker-and-victim pairs to the incremental network. Devre measured +30.6 ± 7.4 over 1,958 games, together with other changes to the network | Threat pairs helped mature engines | Read |
| [stockfih](https://github.com/BOBMilesROBKilometers/stockfih/pull/22), a hobby chess engine | From 2.3 to 11.7 million positions, +137 ± 30 Elo. Then [+68 ± 25](https://github.com/BOBMilesROBKilometers/stockfih/pull/25) at 22.9 million and about [+23 ± 19](https://github.com/BOBMilesROBKilometers/stockfih/pull/26) at 29.9 million. [Labels from search scores were worse](https://github.com/BOBMilesROBKilometers/stockfih/pull/17) than another engine's static scores, on 766,000 positions | An evaluator wants millions of positions, and the choice of label can matter more than the training error | Read. The author's own matches |
| [KataGo](https://github.com/lightvector/KataGo/blob/master/docs/KataGoMethods.md), Go | Extra outputs predict the near future, and a softened policy target speeds up learning | Short-horizon outputs are cheap to add | Read |
| [Gumbel AlphaZero](https://openreview.net/forum?id=bERaNdoegnO) | Improves on its policy with as few as two simulations a move | Use it if a tree search gets few visits here | Extract |
| [Polygames](https://arxiv.org/abs/2001.09832), [AlphaGateau](https://arxiv.org/abs/2410.23753) | Networks trained on small boards and moved to larger ones | We have no smaller board with the same pieces, so this advantage mostly disappears | Extract |

I found no published Elo figure for a small move network ordering moves inside a modern
alpha–beta engine.

## 12. Questions to answer before committing to an implementation

1. **Why do better shortlists not win at equal time?** [§3.3](#33-better-shortlists-have-not-yet-won-games-at-equal-time)
   gives three possible reasons, and experiment A separates them.
2. **Which mistakes cost games?** Nobody has traced lost games back to a move the search dropped, a
   move it misjudged, or a position it misvalued. A hundred lost games, re-searched deeper at each
   turning point, would show which of policy or value deserves the next dollar.
3. **Do labels from our own search have a ceiling?** They inherit the evaluator's mistakes.
   Retrain on labels one ply deeper and see whether the shortlist still improves under a judge deeper again.
4. **Does one second a move change the answer?** The shortlist's lead vanished
   between 14,000 and 45,000 nodes, and the tree search kept falling up to 1,600 ms. The shortlist versions have not been tried
   above 400 ms. The timed match in A does that.
5. **Can the policy and the evaluator share inputs?** Both want the same attack lists. If those can
   be kept up to date as moves are made, both become cheaper.

## 13. How this was done, and its limits

- **Code.** A scratch copy of the engine at `8f769b8` with the capped search, plus Python training
  scripts. Nothing in the production engine or the tournament changed, and nothing was rented.
- **Machine.** Four shared cloud CPU cores. Timings vary by perhaps 20% between runs.
- **Judges share our evaluator.** Both judges use the material evaluator with a 1% network and the
  30-quiet cap below the root. They cannot reward plans that evaluator does not see.
- **Match starts.** Each match uses positions 21 to 60 plies into the same 240 games, played once
  with each colour. About half came from games used to train the network.
- **Match rules.** A side wins if it holds a 2,000-point lead for eight plies in a row, or an average lead
  above 700 when play stops at 400 plies. Intervals treat each starting position as one
  sample, so they are rough below about 40 games.
- **One seed.** Each network was trained once. Differences under one point in §3.2 could be seed noise.
- **Search limits.** Two of the 240 positions hit the deeper judge's time limit and were left out.

**Evidence tables**

| File | Contents |
|---|---|
| [imitation.csv](evidence/imitation.csv) | Every model's agreement with played moves |
| [points_lost_two_ply_judge.csv](evidence/points_lost_two_ply_judge.csv) | Points lost at eight shortlist sizes |
| [points_lost_three_ply_judge.csv](evidence/points_lost_three_ply_judge.csv) | The same under the deeper judge |
| [labels_and_features.csv](evidence/labels_and_features.csv) | Label and feature gains, with paired intervals |
| [shortlist_width.csv](evidence/shortlist_width.csv) | What each search's own shortlist gives away |
| [shortlist_width_after_mistake.csv](evidence/shortlist_width_after_mistake.csv) | The same on 194 positions one bad move off the games |
| [matches.csv](evidence/matches.csv) | Every match, with settings |
| [value.csv](evidence/value.csv) | Material-change and result prediction |
| [value_ablation.csv](evidence/value_ablation.csv) | Which board summaries carry the signal |
| [nodes_by_depth.csv](evidence/nodes_by_depth.csv), [latency.csv](evidence/latency.csv) | Where the search spends its nodes, and network timings |
