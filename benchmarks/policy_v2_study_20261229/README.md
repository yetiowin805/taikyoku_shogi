# What policy_v2 should be

This study follows the [policy v2 brief](../policy_v2_20261228/README.md). It looks at why v1 is stronger, what holds it back, and what to build next. Nothing here changes the engine.

## Short answer

**Where v1's gain comes from.** v1 chooses its own move better in the opening. In the first 40 plies, using the network only for our own move recovers the whole gain, and *sorting* moves with it is enough. Dropping moves adds nothing there. Our search looks one or two plies less deep at quiet moves that come late in its list, and the network brings the good ones to the front. Greater depth is not the reason: three times the thinking time gained the parent 9 to 14 points a move, and sorting gained 45 to 52 on the same positions.

**Where v1 gains nothing.** After ply 400, where 58% of all moves are played, it chooses no better than its parent. About half of what it loses there is a better move that never made its list. More time helps the parent there, and does not help v1.

**What to do first.** Two changes that need no retraining: let the better network score every move, instead of the 30 a weaker network keeps, and start our own move with 60 moves before narrowing. Together they chose moves 15 and 21 points better than Top10H in 480 opening positions, and about 8 points better over whole games. Each pair of figures is from two separate judges.

**What to do next.** Retrain once, on many more positions, and show the network the exact captures each move makes possible. With 3.4 times the positions and those inputs, the points its ten best moves miss fell from 52 to 35 on game positions and from 41 to 14 in the opening. v1's Top10 agents, as released, miss 72 and 63. Inside the engine the gain was smaller: 5 to 9 points a move over the same search with v1's network, in the opening and after ply 400 alike. Most of those intervals still include zero. After ply 400 the retrained network came out 5 points ahead of the parent, where v1 is 3 to 5 behind. That is not established either.

**What to change in the feedback loop.** Keep labelling with the plain full search. A search guided by the policy cost four times as much and gave no better labels. New games and more positions are what each round should add.

**What I would not do now.** Tree search guided by the policy, bigger networks, longer training, and passing the shortlist down to the last two plies. Each did no better or clearly worse here.

### The ideas, in the order I would do them

| | Idea | When | Evidence | Cost and risk |
| ---: | --- | --- | --- | --- |
| 1 | [Remove the first cut](#removing-the-first-cut-beats-doubling-v1s-time) | Now | Against Top10H: 7 and 5 points better on 1,172 mixed positions, 9 and 16 in 480 openings | A setting. About 2% of the time |
| 2 | [Start our own move with 60 moves](#removing-the-first-cut-beats-doubling-v1s-time) | Now | Four or five points more than idea 1 alone, not established | A small change to the first iterations |
| 3 | [Many more labelled positions](#two-changes-to-the-training-halve-what-the-network-misses) | Next | Three times the positions cut the network's loss at every stage of the game, by 7 points on average. With idea 4 added, the engine chose 5 to 9 points better than with v1's network | About $4 per 100,000 positions |
| 4 | [Exact captures as inputs, for our own move](#two-changes-to-the-training-halve-what-the-network-misses) | Next | Halves the network's loss in the opening, little effect late in the game. In the engine it was only tested together with idea 3 | 45 ms once a search with simple code. Using it at every node needs attack lists that update move by move |
| 5 | [Repeat with games from the new agents](#the-feedback-loop) | If 3 and 4 win games | Worked in Hex and Go. One turn tested here: a policy-guided teacher did not help | Under $10 a round, plus about 17 hours of tournament time. The policy must never choose which moves get labels |
| 6 | [A threat-based evaluator](#other-approaches) | Longer term, on its own track | #338: threat summaries explained 28% of later material change, material alone 1% | Weeks of work. The policy can only find moves the evaluator likes |
| 7 | [A separate, very cheap model for replies in the last two plies](#the-last-two-plies-need-a-different-kind-of-list) | Longer term | Most search time goes there, and every shortcut I tried there made moves worse | Untested. It has to run at every node |

After ply 400, ideas 1 and 2 did nothing and ideas 3 and 4 passed the parent by less than the uncertainty. I expect ideas 6 and 7 to matter most there.

### How sure I am

I played no games for this. The evidence is the 201 tournament games, plus tests where each version chooses one move at tournament speed and much longer searches score the choice. Those searches use our own evaluator, so they can show better moves by our own standards but not more wins. Every strength claim here still has to be tested in the tournament, and [the plan](#what-to-run-in-order) says how many games that takes.

v1 itself is only established in one evaluator family. It is rated above its parents with 6CmW10, and below them with AoW10 and 6CmP03, where no direct games have been played.

## How I measured things

I played no new games. Short local games had misled us before: my earlier scratch matches had a 30-quiet-move cap winning 65.6% at 400 ms a move, but in the tournament `BalAoB1_QC30` is rated 1,802 against its parent's 2,056. The figures in #338, such as 55.5% ± 10 for the policy, also come from short matches and do not establish strength.

Instead I used three kinds of evidence:

1. **The 201 real policy games** at 1+1, with their timings.
2. **One decision at a time.** Each version chose a move in the same positions from those games, with one second a move plus an 18-second bank, about where real clocks settle, or the full 60-second bank in the opening tests. Two much longer searches then scored every move that any version chose. The *full-list judge* searches every move, as the parent does. The *policy judge* follows v1's network but keeps 30 moves and skips the first cut. A version's *loss* is how far its move falls behind the best judged move, capped at 1,000 points. The tests cover 1,172 positions spread over whole games, 640 from the first 40 plies and 240 from after ply 400, in seven separate rounds of new positions.
3. **How good the network's lists are.** I scored every legal move in 1,000 game positions, 400 openings and 1,000 positions from inside v1's searches, then checked how much the network's first ten moves give up.

**What this cannot show:**

- **Both judges use our own evaluator.** They show that a version picks better moves by our own standards. They cannot show that it wins more games, and they cannot see a mistake the evaluator itself makes.
- **The policy judge shares v1's network**, so it may favour moves that network likes. I trust a result more when both judges agree.
- **The test disagrees with the tournament in one place.** Outside the opening, Top10H's moves score about the same as its parent's and slightly behind Order's. In the tournament Top10H is rated 101 above Order, with a standard error of 80. Either that rating gap is partly luck, or Top10H gains something in real games that this test does not measure, such as time saved for later.
- **It only half agrees with the tournament about the 30-quiet-move cap.** Adding the cap to a policy agent made its moves worse, by 12 to 14 points in the cleanest comparison. Adding it to the parent made no difference in 372 positions, although the 15 capped agents in the tournament average 147 points below their parents.

Every strength claim below is a proposal for the tournament.

## Why v1 is stronger, and how sure we are

### The gain is supported in one evaluator family and unproven in the other two

I fitted ratings to the 201 games, giving each recipe and each evaluator family its own additive effect. Recipes are measured against `Order`, which uses the network only to sort moves.

| Recipe | Against Order, Elo | Standard error |
| --- | ---: | ---: |
| Top10H | +101 | 80 |
| Top10X | +59 | 76 |
| Quiet30 | +16 | 74 |
| Top10R | −3 | 74 |
| Tiny10H | −22 | 74 |
| ThreatLMR | −227 | 83 |
| Exchange | −238 | 87 |

| Evaluator family | Average v1 recipe against its own parent, Elo | Standard error |
| --- | ---: | ---: |
| 6CmW10 | +48 (+139 for the three Top10 recipes) | 77 |
| AoW10 | −209 | 113 |
| 6CmP03 | −356 | 117 |

- **The top five recipes cannot be told apart yet.** The gaps between them are within about one standard error.
- **ThreatLMR and Exchange look worse.** They use rules built from the network's ingredients, without the network.
- **All 12 direct games against a parent were in 6CmW10.** The policy agents won nine and lost three. In the other two families they mostly beat weak opponents and lost their few games against strong ones, so those ratings rest on very little.

### What changed in real games

Full-list searches often start an iteration that they cannot finish, and that time is thrown away. Shortlist searches rarely do.

| Recipe, plies 20–320 | Mean finished depth | Thinking time thrown away |
| --- | ---: | ---: |
| Top10X | 4.22 | 4% |
| Tiny10H | 4.19 | 2% |
| Top10H | 4.12 | 4% |
| Top10R | 3.93 | 4% |
| Quiet30 | 3.92 | 8% |
| Parent | 3.43 | 34% |
| Order | 3.42 | 29% |
| Exchange | 3.39 | 36% |
| ThreatLMR | 3.35 | 38% |
| Older agents | 3.16 | 42% |

Each extra ply is also cheaper. Going from depth 3 to 4 takes 6.5 times as long for the full-list agents (median) and 3.2 times for the Top10 recipes and Tiny10H.

### The advantage is a better choice of our own move in the opening

v1's lead appears within ten plies, and agents that only *sort* moves with the network get the same lead as agents that drop moves. The table averages both sides' own scores in the games against opponents without a network (the parents, Exchange and ThreatLMR).

| Ply | 5 | 10 | 25 | 50 | 100 | 200 | 400 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Top10H, Top10X, Top10R, Tiny10H (47 games) | +486 | +778 | +885 | +915 | +853 | +641 | +582 |
| Order, which drops nothing (18 games) | +404 | +804 | +969 | +807 | +697 | +761 | +1,039 |

At ply 25 the standard errors are 127 and 234.

Single decisions say the same and show which part matters. I took 480 positions from the first 40 plies in two separate rounds, gave each version a full clock, and had both judges score the choices. Five versions played both rounds. The other four played only the first, where the parent's own loss was higher (123 / 131).

| Version | Positions | Depth | Points lost per move | Against the parent, full-list judge | Against the parent, policy judge |
| --- | ---: | ---: | ---: | ---: | ---: |
| Parent | 480 | 3.33 | 103 / 109 | | |
| Parent with three seconds a move | 240 | 3.76 | 109 / 122 | −14 (−30 to −2) | −9 (−26 to +4) |
| Network used only below our own move | 240 | 3.48 | 112 / 124 | −11 (−23 to −1) | −6 (−18 to +4) |
| **Network used only for our own move** | 240 | 3.75 | 81 / 81 | **−42 (−68 to −17)** | **−49 (−74 to −25)** |
| Top10H (both) | 480 | 3.77 | 69 / 75 | −34 (−51 to −18) | −35 (−51 to −20) |
| **Order (sorts, drops nothing)** | 480 | 3.40 | 58 / 72 | **−45 (−62 to −29)** | **−37 (−52 to −22)** |
| Tiny10H | 240 | 4.06 | 61 / 69 | −62 (−88 to −37) | −62 (−88 to −38) |
| Top10H without the first cut | 480 | 3.93 | 59 / 59 | −44 (−62 to −26) | −51 (−67 to −33) |
| Same, starting our own move with 60 moves | 480 | 3.86 | 54 / 54 | −49 (−68 to −32) | −56 (−72 to −39) |

An earlier set of 160 opening positions, scored by the full-list judge, gave Top10H the same gain over its parent: −35 (−60 to −13).

- **Choosing our own move gives the whole gain.** On the same 240 positions Top10H gained 39 and 37. Using the network only for the replies gives about a quarter of it with one judge and a sixth with the other.
- **Sorting is enough.** Dropping moves made the choices no better: Order and Top10H cannot be told apart (−10.8 and −2.3, both intervals include zero). Dropping saved time: 1.1 seconds a move against 1.6 for Order.
- **Depth is not the reason.** Three times the thinking time gained the parent 9 to 14 points. On the same positions, sorting gained 45 to 52.

**Why sorting matters so much.** Our search does not treat a sorted list equally. On our own move, quiet moves after the third are searched one ply less, and after the twelfth two plies less, unless that shorter look already beats the best move ([`search.rs`](../../src/search.rs)). In the opening the parent usually finishes depth 3, so a quiet move far down its list is judged with almost no look at what happens next. The network puts the promising quiet moves near the front, where they get the full depth. In the first round, Order and the parent chose differently in 101 positions. In 70 of them Order's own search scored its move higher, and those 70 hold nearly all of the gain.

A lead is not a win. Over all 201 games, the side ahead by 400 to 800 points at ply 100 went on to score 51%, and the side ahead by more than 800 scored 71%.

### After ply 400, v1 chooses no better than its parent

Games run long: the 201 games average 915 plies, and 58% of all moves are played after ply 400. On 721 positions from that part of the game, Top10H's choices were no better than its parent's, although it searched deeper. The last 240 of them were a fresh repeat and said the same.

| After ply 400 | Positions | Full-list judge | Policy judge |
| --- | ---: | ---: | ---: |
| Top10H against the parent | 721 | +4.7 (−1.6 to +11.0) | +2.5 (−4.8 to +9.9) |
| Order against Top10H | 280 | **−9.3 (−18.2 to −2.1)** | −7.8 (−18.8 to +1.5) |
| Parent with twice the time, against the parent | 280 | **−10.3 (−19.7 to −3.2)** | **−8.2 (−16.6 to −2.1)** |
| Top10H with twice the time, against Top10H | 280 | +0.5 (−4.9 to +5.9) | −0.1 (−4.5 to +5.1) |
| Share of Top10H's loss that is a better move missing from its first list | 280 | 51% (35–66%) | 51% (35–66%) |

Late in the game more thinking helps the parent and does nothing for v1. The likely reason is the last row: half of what v1 loses there is a move it never looked at. Order, which drops nothing, chose better moves than Top10H. In the first 45 plies that share is only 14–22%. In the 1,000 positions where I scored every move, the best one was a quiet move by an attacked piece in 32% of late positions and 12% of openings.

So v1 helps where our old move order was worst, early in the game. Later on, the time it saves and the moves it misses roughly cancel out. A retrained network [may fix this](#the-retrained-networks-help-the-search-less-than-they-help-the-lists).

### Fewer large mistakes

Against its own parent, a policy agent's score fell by more than 300 points between two of its own moves on 1.32% of moves (standard error 0.44). The parent's fell on 4.12% (0.40). Smaller falls were about as common on both sides.

I then took 200 real moves by policy agents that were followed by a fall of more than 300, and searched the position after each one for much longer.

| Would a longer search have seen the fall coming? | Share (95% range) |
| --- | ---: |
| Yes, both with and without the network's lists | 55% (48–62) |
| Only a full-list search | 18% (12–23) |
| Only a network-guided search, which went about two plies deeper | 13% (9–17) |
| Neither | 14% (10–19) |

"Seen" means the longer search scored the move closer to the later, lower score than to the agent's own score. The longer searches ran 3 and 4.7 plies deeper than the agent had. **Most of v1's big mistakes are too deep for it. About one in five is a reply the network's lists leave out.**

### About 40% of what v1 still loses is a better move that was not on its list

On our own move, v1's first list holds about 20 moves: ten from the network, up to ten from the killer and history tables, and the best move so far. I recorded that list for all 772 positions and checked whether it contained the better move.

| Top10H, 772 positions | Full-list judge | Policy judge |
| --- | ---: | ---: |
| Points lost per move | 51.2 | 55.7 |
| Of which the better move was not on the list | 19.0, or 37% (28–45%) | 23.3, or 42% (34–49%) |

Thinking longer cannot recover those points, because the list is fixed when the search reaches depth 3. With twice the time, Top10H still lost 49.3 and 53.8.

A longer list can, if the better network fills it. This is what remains lost if we always pick the best of the network's moves:

| Network moves kept on our own move | v1's two stages | `full` scores every move |
| ---: | ---: | ---: |
| 10 | 27.2 / 30.2 | 25.3 / 30.2 |
| 20 | 24.3 / 27.3 | 17.7 / 22.3 |
| 30 | 23.2 / 25.0 | 13.3 / 18.7 |
| 60 | 19.2 / 20.8 | 7.0 / 12.1 |

Each cell gives the full-list judge, then the policy judge. The judges only scored moves that some version chose, so the true figures are higher.

## What limits the policy

The measure here is *loss at 10*: how many points the best of a method's first ten moves falls behind the best legal move, averaged over positions, with each position capped at 400. Lower is better.

I scored every legal move in three new sets of positions from the 201 policy games, the way v1's training labels were scored but with our current evaluator. No network in this section was trained on them:

- **1,000 game positions** from all parts of the game. This is the main test set.
- **400 opening positions** from the first 45 plies.
- **1,000 positions v1 reached inside its own searches.**

### v1's first cut throws good moves away

Top10H, Top10R and Top10X choose moves in two stages. The `fast` network scores every move and keeps 30. The `full` network then ranks those 30 and keeps ten. The `fast` network does not see what the moved piece threatens next, because that input was too slow to compute for every move. So a quiet move that makes a big threat can be gone before the better network sees it.

| How the ten moves are chosen (released networks) | 1,000 game positions | 400 openings | 1,000 inside the search |
| --- | ---: | ---: | ---: |
| `fast` keeps 30, `full` picks ten (v1's Top10 recipes) | 71.7 | 62.9 | 60.5 |
| `fast` keeps 100, `full` picks ten | 56.3 | 48.1 | 48.6 |
| `fast` keeps 200, `full` picks ten | 54.1 | 43.5 | 43.0 |
| `full` scores every move | 50.0 | 41.4 | 38.3 |
| `tiny` scores every move (Tiny10H, Quiet30) | 51.1 | 41.6 | 40.8 |

Scoring everything beats the 30-move cut by about 22 points on all three sets (the 95% intervals run from 14 to 30). The cut saves about 0.9 ms per call, and Top10H made about 21 calls per one-second search, so removing it costs about 2% of the time. **This needs no retraining.**

### Two changes to the training halve what the network misses

I labelled 9,640 more positions from older tournament games with v1's method and the current evaluator, and trained the same small network on them. I also gave some networks an extra input: **the exact captures available to both sides after each move.** Every network below scores every move, and each figure is the mean of two seeds.

| Network | Training positions | 1,000 game positions | 400 openings | 1,000 inside the search |
| --- | ---: | ---: | ---: | ---: |
| v1's recipe, retrained | 4,030 | 51.7 | 40.8 | 39.8 |
| More positions | 11,773 | 44.5 | 34.8 | 35.5 |
| Exact captures | 4,030 | 40.4 | 22.2 | 33.7 |
| **Both** | 11,773 | **36.0** | **17.8** | **27.6** |
| **Both, plus 1,897 more openings** | 13,670 | **35.3** | **14.3** | **25.6** |

The best network misses half as much as v1's Top10 recipes do on game positions (35 points against 72) and less than a quarter as much in the opening (14 against 63).

The two changes help in different parts of the game:

| Loss at 10 on the 1,000 game positions | Plies 0–44 | 45–199 | 200–399 | 400 on |
| --- | ---: | ---: | ---: | ---: |
| v1's recipe, retrained | 58.0 | 54.8 | 52.9 | 44.5 |
| More positions | 45.2 | 47.8 | 45.3 | 39.6 |
| Exact captures | 34.6 | 35.8 | 45.4 | 43.4 |
| Both | 28.0 | 33.9 | 43.1 | 35.0 |
| Both, plus 1,897 more openings | 21.1 | 33.9 | 39.7 | 38.5 |

**Exact captures help early and more positions help everywhere.** After ply 400, where v1 gains nothing in games, exact captures do little by themselves. With three times the positions as well, the loss falls from 44.5 to between 35 and 39.

**Extra openings are a small bonus.** Only 6% of v1's training positions are from the first 45 plies. Adding 1,897 openings improved the opening set by another 3.5 points (−0.3 to +7.6) and changed the average over whole games by less than a point.

### Every other change I tried

These networks were all trained on v1's 4,030 positions, and all score every move on the 1,000 game positions. Differences are paired with the first row.

| Change to v1's recipe | Loss at 10 | Difference (95% interval) |
| --- | ---: | ---: |
| v1's `full` recipe, retrained | 50.3 | |
| Same, second seed | 53.2 | +3.0 (−1.3 to +7.2) |
| Quarter-width network (`tiny`), two seeds | 50.0, 51.2 | −0.3, +0.9 |
| Four times wider network | 51.7 | +1.4 (−2.9 to +5.0) |
| Three times longer training | 54.9 | +4.6 (+0.1 to +8.6) |
| Pooled view of the other moves | 59.8 | +9.5 (+4.7 to +14.2) |
| Sharper targets (temperature 15) | 48.2 | −2.0 (−6.1 to +1.9) |
| Softer targets (temperature 100) | 53.6 | +3.3 (−1.7 to +7.7) |
| Extra training on v1's worst positions, two seeds | 56.5, 56.1 | +6.3, +5.9 |
| **Exact capture threats after each move**, two seeds | **41.6, 39.1** | **−8.6 (−14.0 to −4.0), −11.1 (−16.3 to −6.7)** |
| Without piece and square identities | 48.6 | −1.7 (−6.1 to +1.9) |
| Without move history | 51.0 | +0.8 (−3.1 to +4.6) |
| Without opponent-reply inputs | 50.0 | −0.2 (−4.0 to +3.4) |
| **Without the next-threat inputs** | **90.1** | **+39.9 (+33.1 to +46.0)** |
| Engine's old move order | 133.9 | +83.7 (+75.3 to +91.4) |
| Hand rule | 161.9 | +111.6 (+99.6 to +120.8) |

**Inputs about threats matter most.** Removing v1's rough threat inputs costs 40 points, and the exact captures gain about ten. Network size, targets, move history and piece identities hardly matter. More data did not change that for size: four times the width, trained on all 13,670 positions, lost 33.3, 11.2 and 27.3 on the three sets (one seed), against 35.3, 14.3 and 25.6 for the small network.

v1 estimates only what the moved piece itself could take next. The exact version plays each move on the board and lists what both sides can then capture. That includes attacks opened for another piece, a second threat, and what the reply can take. My version costs about 55 µs a move, or 45 ms for a full list. That is far too slow for every call, but affordable once per search, for our own move, where v1's gain comes from:

| Where the exact captures are used (network from the last row of the first table) | Cost | Loss on 1,000 game positions | 400 openings |
| --- | ---: | ---: | ---: |
| Nowhere (released `full` network) | | 50.0 | 41.4 |
| On `full`'s best 30 moves | 1.7 ms | 42.6 | 24.5 |
| On `full`'s best 60 moves | 3.3 ms | 39.9 | 20.0 |
| On every move | 45 ms | 35.3 | 14.3 |

A version that updates its attack lists after a move, instead of rebuilding them, could make the last row affordable everywhere.

**More positions help steadily.**

| Training positions | 500 | 1,000 | 2,000 | 4,030 | 11,773 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Loss at 10, v1's inputs | 67.9 | 62.7 | 56.4 | 51.7 | 44.5 |
| Loss at 10, with exact captures | | | | 40.4 | 36.0 |

Each doubling still takes off about five points with v1's inputs and three with exact captures. If that continued, 100,000 positions would bring the second row to about 27. That is an extrapolation.

**The age of the evaluator behind the labels did not matter much.** v1's labels came from an older evaluator. On 160 separate game positions, networks trained on 1,000 positions labelled by our current one averaged 51.8 (two seeds). Networks trained on 1,000 of v1's positions averaged 52.8.

**A few positions hold most of the loss.** I looked at v1's worst misses in 235 separate positions: 16 of them (7%) account for 62% of the loss. In 12 of those 16 the missed move wins something, and usually it is the only move that does. Typical causes were a large new threat that v1's one-move threat estimate undervalued, often through a line that the move opens, and plain misranking of a rare kind of capture.

## Using the policy in the search

Every version below chose a move in the same positions with the same clock. A lower loss is better, so a minus sign means better moves than Top10H. "Full-list" and "policy" are the two judges described above.

| Version | Positions | Depth | Against Top10H, full-list judge | Against Top10H, policy judge |
| --- | ---: | ---: | ---: | ---: |
| **No first cut**: `full` scores every move | 1,172 | 4.38 | **−7.1 (−11.9 to −2.6)** | **−4.7 (−9.2 to −0.4)** |
| **No first cut, own move starts with 60** and narrows to 20, then 10 | 800 | 4.28 | **−7.6 (−13.7 to −2.0)** | **−7.7 (−13.5 to −2.6)** |
| Same, plus exact captures on the best 30 moves of each list (60 for our own move), trained on v1's positions | 400 | 4.25 | **−7.5 (−15.1 to −0.6)** | **−6.1 (−11.6 to −1.0)** |
| Same as the last row, plus a full-list check of the chosen move | 400 | 4.21 | **−9.2 (−16.2 to −3.2)** | **−6.5 (−12.1 to −1.3)** |
| No first cut, 30 moves for our own move | 400 | 4.42 | **−8.7 (−18.0 to −0.8)** | **−11.1 (−20.7 to −2.7)** |
| No first cut, plus a full-list check of the chosen move | 400 | 4.29 | **−9.0 (−16.4 to −2.3)** | **−7.6 (−16.0 to −0.7)** |
| Tiny10H | 772 | 4.37 | **−8.9 (−16.3 to −1.7)** | −2.9 (−9.9 to +3.7) |
| Order | 772 | 3.69 | −4.5 (−9.8 to +0.6) | −5.1 (−12.6 to +1.9) |
| Parent | 1,172 | 3.75 | +0.8 (−3.7 to +5.1) | +1.3 (−4.6 to +7.0) |
| No first cut, shortlist also used for the last two plies | 772 | 5.07 | −0.6 (−8.4 to +7.1) | +1.5 (−6.2 to +8.7) |
| Top10H, 30-quiet-move cap for the last two plies | 772 | 5.36 | +1.9 (−4.4 to +8.5) | +7.6 (−0.4 to +16.0) |
| No first cut, same cap | 400 | 5.22 | +7.3 (−1.0 to +16.1) | +5.2 (−3.3 to +14.7) |
| Top10H, twice the time | 772 | 5.03 | −1.9 (−5.7 to +1.9) | −1.9 (−5.7 to +1.8) |
| Top10H, half the time | 372 | 3.49 | **+7.8 (+2.3 to +14.2)** | **+9.2 (+1.7 to +17.8)** |

Ranges are 95% intervals that resample whole games. Bold marks intervals that exclude zero. I tried about 70 versions in all, so a few will look good by luck. Compare each row with Top10H only: the rows cover different positions, and later game positions have less to gain.

### Removing the first cut beats doubling v1's time

Top10H gained about two points from a second extra second of thought. Letting `full` score every move gained five to seven in the same one second. More time cannot help when the better move is not on the list.

I tested the removal on three separate sets of positions. It was ahead with both judges on the first two. On the third, which has almost no openings, the judges split (−3.4 and +0.8).

Starting our own move with a longer list looks slightly better again: about four points over removing the cut alone, on 800 positions (−3.5, −9.3 to +1.9 with one judge; −4.1, −8.7 to −0.1 with the other). It is cheap to try, because it changes only the first iterations.

The gains are largest early in the game, like v1's own:

| Points lost per move against the parent, full-list / policy judge | Plies 0–44 | 45–199 | 200–399 | 400 on |
| --- | ---: | ---: | ---: | ---: |
| Top10H | **−30 / −32** | −9 / −4 | −1 / −3 | +5 / +2 |
| Order | **−40 / −32** | **−17 / −18** | −5 / **−8** | −2 / −2 |
| No first cut | **−41 / −46** | **−16** / −12 | −7 / −5 | −1 / −1 |
| No first cut, own move starts with 60 | **−48 / −55** | −11 / −8 | −15 / **−17** | 0 / −2 |
| The parent's own loss | 102 / 109 | 58 / 66 | 47 / 47 | 24 / 26 |

**None of these versions chose better moves than the parent after ply 400,** where 58% of all moves are played. In 480 opening positions, removing the first cut beat Top10H by 9 and 16 points a move (−21 to +1; −28 to −5). With the longer list added it was 15 and 21 (−27 to −3; −35 to −8). The second half of those positions, played as a repeat, showed smaller gains than the first: 4 and 10 points for the longer list, against 25 and 32.

### The retrained networks help the search less than they help the lists

I also ran the new networks with exact captures inside the engine, on top of the version that starts with 60 moves. They reorder either the best 30 moves of each list (60 on our own move), or every move once, for our own move only.

| Against the 60-move version | Positions | Full-list judge | Policy judge |
| --- | ---: | ---: | ---: |
| Trained on v1's positions, best 30 and 60 moves | 400 mixed | −4.0 (−9.8 to +1.5) | −2.4 (−6.1 to +1.2) |
| Same | 240 openings | +9.5 (−2 to +22) | +7.3 (−4 to +20) |
| Trained on 13,670 positions, best 30 and 60 moves | 240 openings | −6.9 (−23 to +10) | +0.6 (−13 to +16) |
| Trained on 13,670 positions, every move, our own move only | 240 openings | −12.0 (−28 to +4) | −4.2 (−17 to +10) |
| Trained on 13,670 positions, best 30 and 60 moves | 240 after ply 400 | **−10.6** (−22 to −2) | −10.1 (−23 to +1) |
| Trained on 13,670 positions, every move, our own move only | 240 after ply 400 | −4.7 (−11 to +1) | **−6.9** (−13 to −2) |

**The retrained networks look better, but the size is uncertain.** They were ahead in seven of the eight comparisons, and two of the eight intervals exclude zero. Over both sets of positions the two versions gain 8.8 and 8.3 points with the full-list judge, and 4.8 and 5.5 with the policy judge. The network trained only on v1's positions gave no consistent gain, so most of this probably comes from the extra positions.

**After ply 400 it may close v1's gap to the parent.** Top10H is 5 and 3 points *worse* than the parent there. The retrained network on the best 30 and 60 moves is 5 points better with both judges, though neither interval excludes zero.

The "own move only" version is the simplest to build, because it needs the slow 45 ms calculation once a search. It had the lowest loss of all eight versions in the new openings, with both judges.

The offline gain is much larger than the gain in play, and there is a plain reason. The search keeps the best 60 network moves at first, so a good move ranked 25th is not lost, only looked at later. A better network then helps by ordering, and by filling the short lists for later replies. **Expect a retrained network to help less than its loss figures suggest.**

### More depth did not mean better moves

The deepest versions were not the best ones. "Average depth" can only compare versions that keep the same moves.

**Passing the shortlist down.** v1 consults the network only where three or more plies are left. Below that, the search tries nearly every legal move, and most of the time goes there. I let those last two plies inherit the list from the position above: 20 quiet moves, then ten, plus the captures, major promotions and killer moves the search already tries. Depth went from 4.4 to 5.1 plies in the same time. The moves did not get better.

The mistakes changed kind. In versions with a full list at the last two plies, 22–36% of the lost points came from moves their own search had overrated by more than 100. With lists passed down, or a cap on quiet moves, it was 37–44%. The list was made before our last move was played, so it can miss the quiet reply that answers it. The search then believes a threat that does not work. I added up to eight quiet escapes for pieces the last move attacks, and that did not fix it.

The tournament agrees about the cap. The 15 capped agents average 1,866 and their parents 2,013.

### The last two plies need a different kind of list

A list for the position tells us which moves are good plans. The last two plies need to know which move answers what was just played. v1's network was trained only on the first question.

The second question comes with plenty of free training data. The search already tries every move there, so each finished node records which move refuted the last one. The model would have to be extremely cheap, because it runs at every node: a small table or linear model over the last move, the piece that would reply, and what it attacks or rescues. I have not built or tested this. One warning: in [the December search study](../search_directions_20261225/README.md), a rule that kept 94% of the value of quiet replies won no more scratch games than a simple cap.

### What I would change in v2's search

1. **Score every legal move with `full`.** No retraining, about 2% of the time.
2. **Start our own move with 60 moves and narrow to 20, then 10,** as iterations get dearer.
3. **Keep the full list for the last two plies,** and drop the 30-quiet-move cap from policy agents.
4. **Leave the clock rule alone in this round.** Look at it again once longer lists are in, because they may be able to use the time.

### Spare time does not buy better moves yet

Every game starts with 60 seconds on the clock and adds one second a move. v1's shortlist agents leave most of it unused.

| Median seconds left | After ply 25 | Ply 100 | Ply 400 | Lowest point | End |
| --- | ---: | ---: | ---: | ---: | ---: |
| Top10H | 59 | 53 | 35 | 21 | 31 |
| Tiny10H | 59 | 53 | 39 | 22 | 32 |
| Quiet30 | 57 | 48 | 25 | 12 | 21 |
| Order | 52 | 30 | 7 | 2 | 11 |
| The three parents | 53 | 29 | 6 | 2 | 9 |

The rule in [`clock.rs`](../../src/training/clock.rs) starts another iteration only if three times the last one fits into the increment plus 1% of the bank. Full-list iterations grow about 6.5 times, so they overrun that estimate and use up the bank by accident. Shortlist iterations grow about 3.2 times and finish on time.

I expected a more generous rule to help the policy agents, above all in the opening. It did not. With three seconds a move instead of one, Top10H's opening choices were no better (59 points lost either way, 160 positions). For the version without the first cut the gain was 1 point with one judge and 12 with the other, neither established (240 positions). In the mixed positions, twice the time gained Top10H about two points.

Longer lists may be able to use the time. In the third round I gave the 60-move version twice the time, once as it was and once with 40 network moves instead of ten below our own move:

| Twice the time, against the 60-move version at normal time, 400 positions | Full-list judge | Policy judge |
| --- | ---: | ---: |
| Ten moves in the tree | −5.8 (−14.1 to +2.4) | −1.4 (−7.3 to +4.7) |
| 40 moves in the tree | −5.3 (−12.5 to +2.2) | −5.8 (−11.2 to −0.3) |

That is a hint, not a result. I would test a more generous clock after the first-cut and list-length changes have been played, not together with them.

## The feedback loop

A loop works like this: the current policy makes search deeper, the deeper search scores moves better, and those scores train the next policy. v1 is the first half-turn. Its labels came from a search *without* a policy.

**I would not close that loop yet, because the policy does not make a better teacher at a price we can pay.** I scored the same candidate moves (about 24 each in 120 positions) with four teachers, and timed them on 16 of the positions. The dearest one, a full search three replies deep, was the reference.

| Teacher | Cost against v1's | Points its favourite move gives up |
| --- | ---: | ---: |
| v1's: full search, two replies deep | 1× | 23.7 |
| Top10H's search, three replies deep | 3.8× | 25.5 |
| Same, with lists passed down to the last plies | 0.9× | 37.2 |
| Reference: full search, three replies deep | 8× | |

The policy search goes one reply deeper than v1's teacher and does not agree better with the reference (+1.8 points, −11.6 to +14.7). Making it as cheap as v1's teacher makes it worse (+13.5, +0.7 to +27.8). I also ran Top10H's search four replies deep on 60 of the positions. Measured against that, the first two teachers again could not be told apart.

**The network is the weak link, not the teacher.** Even the best new network's first choice gives up about 125 points against its own teacher over all legal moves. So the next gains come from inputs and from more positions, both labelled the way v1's were.

**The main risk is a policy that grades its own homework.** If the teacher only searches moves on the current list, a good move that is not on the list gets no label, so the next policy learns to leave it out again. [Miłosz et al.](https://arxiv.org/abs/2608.27757) saw this in chess: training from a policy promoted near misses and "never resurrects a move the base had effectively discarded". We already have the seed of the problem: about 40% of what v1 still loses comes from better moves that are not on its first list.

So whatever teacher we use, **the policy must never decide which moves get a label.** For each training position:

1. Score every legal move with a cheap search, one reply deep, over the full list.
2. Rescore about 80 moves more deeply: the best 40 from step 1, the best 30 by the hand rule, the move played, and about 8 at random. The random ones measure how often the rest of the pipeline misses something. This is how v1's labels were made.
3. Keep every earlier generation's labels and add to them.
4. Once a generation, repeat the teacher comparison above on a few hundred positions. Switch to a policy-guided teacher when it agrees better with a much longer full search at the same cost.

**Where the positions should come from.** Tournament games are enough for now. I expected positions from inside the search to matter, because that is where the network is used most. They did not. I added about 500 in-search positions to v1's training set, and in a second version about 500 game positions. On in-search positions from other games, the first kind of network lost 39.4 and the second 40.5. On game positions both lost 50.2. Each figure averages four networks.

What new games do add is the kind of position a stronger agent reaches. I would take most new positions from the newest agents' games and keep about a tenth from the first 45 plies.

**What to watch each generation**, all on positions no network was trained on:

- How often the best move, or one within 50 points of it, is missing from the network's first ten.
- The same for moves that only the random draw or only the hand rule found.
- How far the policy search's score for its chosen move falls when a full-list search checks it. A rising number means the search has started to trust its own blind spots. Versions with lists passed down already show this: their scores were 41–50 points too high on average, against 15–34 for versions that keep the full list at the last two plies.

**When to accept a generation.** Only games decide. In [Braun 2026](https://arxiv.org/abs/2609.37447), a change that agreed better with deep search still trained a player 60–100 Elo weaker.

## Other approaches

**Tree search guided by the policy (AlphaZero style): not yet.** Two results count against it at our time control. In #338 a prototype got relatively weaker against our capped search as time grew from 100 to 1,600 ms. Those were short matches, so I put little weight on the exact scores. In this study I built a best-first version of our own search: the network chose which line to extend, and short searches scored the ends. It picked clearly worse moves in the same second. It lost about 90 points a move against 59 for Top10H by the full-list judge, and 102 to 107 against 65 by the policy judge (372 positions, two settings). The board and move generator allow only a few hundred full expansions a second on one core, against thousands of playouts a second in Go engines on GPUs. It becomes worth another look if a network can judge a position as well as a short search does.

**Replacing the last searched ply with the network: not with this kind of network.** The idea is attractive, because one network call costs about 2 ms and searching every reply costs more. I trained a version that predicts the value of each move instead of a ranking. Its estimate of a position's best reply was off by 223 points on average on game positions. Assuming "nothing changes" was off by 178. On which move is good it is useful. On how good, it is not.

**Choosing moves by the score the search needs: little to gain where v1 calls the network.** In a normal search most positions only need to answer "does any move reach this score?", so a network could skip moves that never will. But 58% of the positions where v1 consults the network need an exact score, and only 3% were cases where every move falls short. The idea fits the last two plies, where a call is too expensive today.

**A better evaluator is the main alternative to a better policy.** The policy can only find moves that our evaluator likes. #338 found that threat summaries explained 28% of the material change four plies ahead and material alone 1%. A selective search visits fewer positions, so it can also afford a slower evaluator. I would start this as soon as the first v2 agents are in the tournament, as a separate track.

## What to run, in order

### Step 1: changes that need no new labels

Build these as on/off switches on Top10H with the 6CmW10 evaluator, where v1's gain is best supported:

| Switch | Off (v1) | On |
| --- | --- | --- |
| A. First cut | `fast` keeps 30 moves for `full` | `full` scores every move |
| B. Our own move | Ten moves throughout | 60 moves at first, then 20, then 10 |
| C. Replies | Ten moves, the rest dropped | All moves kept, sorted by the network as in Order |

All eight on/off combinations make eight agents. One is v1's Top10H. Have them play each other and the parent in the usual colour-swapped pairs. **400 games is about 18 hours at 22 games an hour**, and would measure each switch to about ±25 Elo (one standard error). Then play the best combination against Top10H directly. 100 games give an 80% chance of confirming a 100 Elo gain, and 384 games a 50 Elo gain.

Switch C is there to settle a question, not because I expect it to win. In my tests dropping moves did not improve choices, but Top10H is rated 101 above Order (standard error 80). We should know which is right before designing v2 around short lists.

Then give the winner to the AoW10 and 6CmP03 evaluators too, with direct games against their parents. v1 is rated below its parents there, but none of those ratings comes from a direct game.

### Step 2: retrain once, on more positions

The labelling can start while Step 1 is being played, because it does not depend on the result. Put the retrained network into the best agent from Step 1.

1. **Label about 50,000 positions** with v1's method and the 6CmW10 evaluator. Take most from the newest agents' games and about a tenth from the first 45 plies. My labels took 1.6 to 2.3 core-seconds each, so this is about 30 core-hours, or roughly $2.
2. **Train the same small network twice:** once with v1's inputs, for use inside the search, and once with exact captures, for our own move. Training on 13,670 positions took one to two minutes on this CPU. No GPU is needed.
3. **Check it before playing.** My best network's loss at 10 is 35 on the 1,000 game positions, 14 on the 400 openings and 39 after ply 400. With four times the data, the new one should beat all three.
4. **Play three agents** against each other and against the Step 1 winner:

| Agent | Network inside the search | Our own move |
| --- | --- | --- |
| Data only | Retrained, v1's inputs | Same network |
| Data and own-move captures | Retrained, v1's inputs | Exact captures on every move, about 45 ms once a search |
| Captures everywhere | Same, plus exact captures on the best 30 moves, about 2 ms a call | Same as the row above |

I tested close relatives of the second and third, which still used v1's network inside the search. They were about equally good, and both chose better moves than v1's network alone. I did not run the first one in the engine.

About 400 games in all (18 hours) would separate a 100 Elo gain from none. Confirming 50 Elo takes 384 games between two agents.

### Step 3: repeat, if step 2 won games

Each round: label positions from the newest agents' games, add them to all the earlier ones, retrain, and play the result against the previous generation for 384 games (17 hours). Keep it only if it wins.

- **Stop** after two rounds in a row without a gain. More rounds of the same recipe will then not help, and the evaluator is the next thing to improve.
- **Check the teacher each round,** as described [above](#the-feedback-loop).
- **Money is not the limit.** A round of 100,000 labels costs about $4 and training costs cents, so a month of weekly rounds stays under $30. Tournament time is the limit: two 384-game matches take a day and a half.

### Alongside

- **Save what the search saw.** For every tournament move, log the network's first list with its scores, the best move after each iteration, and whether the last iteration finished. That answers most of this study's questions from real games, for free.
- **Collect data for the last two plies.** Record which reply refuted the last move at a small random sample of finished nodes. That is the training set for idea 7.
- **Start the threat-based evaluator as its own track.** It changes which moves are worth finding, so it should be tested with the policy switched off as well as on.

## How to test this in the tournament

At 20–25 games an hour, a day gives about 540 games. For one agent against one opponent:

| True difference | Expected score | Games for a coin-flip chance of a clear result | Games for an 80% chance | Hours for 80% |
| ---: | ---: | ---: | ---: | ---: |
| 25 Elo | 53.6% | 745 | 1,519 | 68 |
| 50 Elo | 57.1% | 188 | 384 | 17 |
| 75 Elo | 60.6% | 85 | 173 | 8 |
| 100 Elo | 64.0% | 49 | 100 | 4 |
| 150 Elo | 70.3% | 23 | 47 | 2 |

"Clear" means a 95% interval that excludes no difference. The hours assume every slot goes to that one question.

**Mix the switches instead of testing them one at a time.** v1 gave each recipe its own agents, so each game mostly informed one recipe. If every new agent instead combines several switches, each game tells us about all of them. In a simulation with five switches and 400 games, the typical error per switch was 39 Elo one at a time and 25 Elo mixed. That is the same precision from about 40% of the games. It assumes the switches mostly add up, so finish by playing the best combination directly against v1's best agent.

**Play them against each other and their parent.** 28 of the 39 v1 games against older agents were against opponents rated 1,470 or below, where nearly any version wins. Those games say little about which recipe is better.

## What I am unsure of

- **Whether better moves by our own standards win games.** Both judges use our evaluator. This is the largest gap in the study, and only the tournament can close it.
- **Whether v1 is stronger outside the 6CmW10 evaluator.** There it won nine of twelve direct games against its parent. The other two families have no direct games yet.
- **Whether dropping moves helps at all.** Order matched Top10H in my tests and in the early score of real games. Its rating is 101 lower, with a standard error of 80. The clearest benefit of dropping moves is saved time, and so far that time buys nothing.
- **How the changes combine.** I tested most of them one at a time, at one second a move. At 15+5 there is more time, so longer lists should matter more than extra depth. I did not test that control.
- **Luck among many versions.** I compared about 70 versions, and the best-looking ones tend to shrink when repeated. Starting our own move with 60 moves beat Top10H by 25 to 32 points in the first 240 openings and by 4 to 10 in the next 240. I report the pooled figures.

## What other games found

I read these papers in full or in the parts cited, except where marked.

| Work | Game | What it did | Printed result | What it means here |
| --- | --- | --- | --- | --- |
| [Wu 2015](https://icosahedral.net/downloads/djwu2015arimaa.pdf) (SHARP) | Arimaa, 16,567 legal moves on average | Alpha–beta with a learned ranking at the root only, and cheap generators of critical moves inside the tree. Other moves get less depth instead of being dropped. | The expert's move was in the root's top 10 only 44.4% of the time, in the top 1% 81.0%. The generators made about 3% of legal moves and kept about 97% of the evaluation at stake. Adding them gained 80 Elo in self-play. | The closest precedent for a huge move list. The learned ranking was "far too slow to be applied except at the root node", so the gain inside the tree came from something cheaper. |
| [Winands and Björnsson 2008](https://staff.ru.is/yngvi/pdf/WinandsB08a.pdf) | Lines of Action | Depth spent on a move depends on how likely the move is to be played, so unlikely moves cost more than one ply. The enhanced version searches again more carefully when an unlikely move looks good. | 62.5% against the original over 600 games. Enhanced version 72.2% against the original, 62.1% against the first version. | Our score gap between moves can set the depth directly. The careful second search is where most of the design work is. |
| [Tsuruoka et al. 2002](https://www.nactem.ac.uk/tsuruoka/papers/icga02.pdf) (search summary only) | Shogi | The original of that idea, used in Gekisashi. | 71% against the same program with ordinary depth. | It worked in shogi with an alpha–beta engine. |
| [Anthony et al. 2017](https://arxiv.org/abs/1705.08439) (Expert Iteration) | Hex | Trains a policy on search results, then uses it in the next search. | Targets that say how much worse each move is beat "copy the chosen move" by 50 ± 13 Elo at nearly equal prediction accuracy. Three more batches of positions reached by the current policy added 120 Elo. | Supports v1's use of scores for every move, and labelling positions that the current policy reaches. |
| [KataGo 2019](https://arxiv.org/abs/1902.10565) | Go | Many savings in self-play training. | Removing one technique at a time cost 1.25 to 1.65 times the training time. | Useful once we have a loop. None replaces having one. |
| [Braun 2026](https://arxiv.org/abs/2609.37447) | Chess | Self-play on one eight-GPU machine for 2.5 days. | An allocator that made search agree better with deep search still left the trained player 60–100 Elo behind. | Better agreement with the teacher on a fixed set did not mean better learning. Judge by games. |
| [Miłosz et al. 2026](https://arxiv.org/abs/2608.27757) | Chess without search | Reinforcement learning from a strong policy. | Fine-tuning "promotes near misses" and "never resurrects a move the base had effectively discarded". | A policy trained only on its own shortlist will not recover a move it has dropped. The full-list check has to come from outside the policy. |
| [Lan et al. 2022](https://arxiv.org/abs/2211.03769) | Go | Searched for small changes to a position that make strong agents blunder. | After 50 simulations KataGo still had not found a good move because the policy gave it too little probability. | The same failure in a much stronger system. |
| [Cohen-Solal and Cazenave 2023](https://arxiv.org/abs/2012.10700) (Athénan) | Several games | Minimax with no policy. | Matched an AlphaZero reimplementation that used 100 times more GPU, on some games. | A learned policy is not the only route. A better value function with minimax is a serious alternative. |
| [Hubert et al. 2021](https://arxiv.org/abs/2104.06303) (Sampled MuZero) | Go | Searches and learns from a sample of the moves instead of all 362. | One run per setting: with 50 sampled moves, strength came close to searching all of them. 15 and 25 were weaker. | A loop can learn from a partial move list, if the sample always leaves some room for moves the policy dislikes. |
| [Danihelka et al. 2022](https://iclr.cc/virtual/2022/spotlight/6419) (Gumbel AlphaZero; abstract only) | Go, chess, Atari | Samples a few root moves, then keeps halving the list as the search goes on. | Matches the state of the art and clearly improves results when there are few simulations. | The case closest to ours for tree search: many moves, little search. |
| [Ruoss et al. 2024](https://arxiv.org/abs/2402.04494) | Chess without search | Compared predicting each move's value, the position's value, and the best move. | Agreement with the engine's move ranking (Kendall's τ) was 0.259, 0.215 and 0.116. The paper puts much of the gap down to having far more labelled moves. | Scoring many moves per position is worth it, as v1 already does. |

## Files and how to check the numbers

| File | Contents |
| --- | --- |
| [`decisions.csv.gz`](decisions.csv.gz) | Every single-decision test: version, position (game slot and ply), chosen move, own score, depth, time, and the loss under each judge |
| [`versions.csv`](versions.csv) | What each version changed |
| [`networks.csv`](networks.csv) | Every network I trained, its settings, and its loss at 10 on each test set. A blank means it was trained on some of that set |
| [`compare.py`](compare.py) | Recomputes the losses, differences and intervals from the first file |

```sh
python3 compare.py                                             # everything against Top10H, mixed positions
python3 compare.py --reference parent --sets opening_1,opening_2,opening_3
python3 compare.py --reference parent --sets late_1
```

In `networks.csv`, `v1` is the released training set, `gn0` to `gn3` are the 7,743 new positions from older games, `op` the 1,897 openings, `gta` the 1,000 game positions and `ita` the 1,000 in-search positions. `gta0`, `gta1`, `ita0` and `ita1` are halves of those two, split by game. The two `other_half` columns score each network on the half it did not see.

The games come from the [policy v2 package](../policy_v2_20261228/README.md). Before starting I checked that my build of revision `2d8c59b` reproduces Top10H's moves and that the feature export matches the released training data.

The experiments used a scratch build of the engine with extra switches. It is not in this PR, because none of it is meant for production. I can push it as a separate branch.

Everything ran on four CPU cores in about 11 hours, at no cost. No tournament games were played, and no agent was added.
