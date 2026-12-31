# Should tree search replace alpha–beta?

This answers the [search question](../policy_next_20261230/search.md) in the December research kit.
Everything ran offline at `2927bba`. Nothing here changes the engine or adds an agent.

## Short answer

**No. Stay with alpha–beta, and don't start an MCTS line now.** I found why the first tree search got
worse with more time and fixed the main causes. The best rebuilt tree is much stronger than the old one, but it still
scored only 40.4% [35, 46] against Reply20H_NQF at one second a move, over 136 games with equal time.
More time does not close the gap. At three seconds it scored 35.0% [27, 43].

Most of what helped made the tree more like alpha–beta. That is the best argument for improving
alpha–beta itself.

| | Direction | Verdict | Evidence |
| ---: | --- | --- | --- |
| 1 | **Alpha–beta with policy shortlists** | Keep investing | Ahead of every tree at one and three seconds. Asking whether a move is better costs it 5 to 9 times less than scoring the move exactly |
| 2 | [**Best-first tree over short alpha–beta searches**](#2-the-best-tree-i-could-build) | Park it. The patch is kept | 40% at one second, 35% at three |
| 3 | [**Progressive widening**](#1-why-the-first-tree-stalled) | Fixes a real flaw, but is not enough | Bad choices caused by an unlisted reply fell from 8 to 1 in 52 positions. The tree still chose worse moves than alpha–beta |
| 4 | **MCTS with averaged scores, or self-play for it** | Do not start | The best version here is weaker than the engine we have, so it would be a worse teacher |
| 5 | [**Policy scores that decide depth inside alpha–beta**](#4-using-the-policy-more-inside-alphabeta) | No gain found | 46% [40, 52] in 90 one-second games, with an average margin of +25 points |

Brackets are 95% intervals from resampling whole source games. For scale, a Hook Mover is worth about
1,600 points.

## How I measured things

- **Control.** Reply20H_NQF, one of our two highest-rated agents. Every tree uses its policy, evaluator,
  capture search, move generator and draw rules.
- **Choosing moves.** 52 study positions from 39 games for development. Each version searched each
  position for up to 4 seconds, and I read off its move at 250 ms, 1 s and 4 s. The network's cost is included.
- **Judging.** Two longer searches scored every move that any version chose, together and to the same
  depth: Top10H_NQF at about 6 plies, and the policy-free parent at about 5. Loss is the distance to
  the best of those moves, capped at 300 points.
- **Games.** 60 plies from balanced positions in the archive, both colours. The tree gets the average
  time alpha–beta has used so far. The parent then judges the final position, and a side needs a
  300-point lead to win. Almost no game finished naturally.
- **Holdout.** I [locked the design and the scoring](results/lock.txt) before opening it.

**The panel is blunt.** It can only show differences of about 20 points a move. Even each judge's favourite
move loses 25 to 50 points according to the other, and two nearly identical alpha–beta runs differed by 9.
A steady loss of 10 points a move is invisible there and adds up to 300 over a game. So I used the panel to
find causes and the games to decide.

## Findings

### 1. Why the first tree stalled

The [first prototype](../policy_value_architectures_20261228/README.md#54-tree-search-guided-by-the-move-network-not-yet)
fell from 60% to 34% as time went from 100 to 1,600 ms. I rebuilt it on today's engine, and
the gap to alpha–beta again grows with time. Loss in points a move, first judge / second judge:

| | 250 ms | 1 s | 4 s |
| --- | ---: | ---: | ---: |
| Alpha–beta | 80 / 53 | 62 / 34 | 55 / 43 |
| First tree: best 32 moves everywhere, static leaves | 88 / 71 | 80 / 63 | 73 / 71 |
| Same, lists that grow with visits | 73 / 65 | 63 / 60 | 61 / 52 |
| Same as the first, tempo correction | 90 / 82 | 75 / 65 | 73 / 79 |
| First tree with a 1-ply search at the leaves | 61 / 57 | 71 / 58 | 73 / 74 |
| First tree with a 2-ply search at the leaves | 67 / 35 | 59 / 43 | 69 / 57 |

At 4 s the first tree loses 19 [3, 36] and 28 [10, 48] points a move more than alpha–beta. It looks further
ahead, at 6.6 plies on average and 12.5 on its deepest line. It has four problems.

1. **It never sees some refutations.** I followed each tree's favourite line and asked a 1.5-second alpha–beta
   search where it disagreed. The first tree overrated its own move by 75 points or more in 13 of 52
   positions. In 8 of them the best reply was not on the list. Its policy rank was 35, 37, 43, 91, 148, 217,
   460 and 575. More time cannot help, because the tree keeps visiting the same 32 replies. Lists that
   grow cut these 8 cases to 1.
2. **Alpha–beta has a safety net that the tree lacks.** Its last two plies look at every move, and its lists
   add killer and history moves that refuted something nearby. So a reply the policy
   dislikes is still found. A tree with static leaves trusts the policy all the way down.
3. **It pays for exact scores.** Alpha–beta mostly asks "is this move better than what I have?" The tree needs
   a number for every move. On the policy's first 20 moves:

   | Search below the move | Exact score | Yes or no | Total cost ratio |
   | --- | ---: | ---: | ---: |
   | Captures only | 0.040 ms | 0.007 ms | 4.9 |
   | 1 ply | 2.5 ms | 0.24 ms | 7.3 |
   | 2 plies | 19 ms | 1.9 ms | 8.0 |
   | 3 plies | 68 ms | 11 ms | 9.4 |

   This is why adding a 2-ply search to the leaves did not fix the tree. It opened only 13 positions in four
   seconds, even though moves 100 points behind the best already got just a yes or no.
4. **It spends 76% of its time in the network.** Alpha–beta spends a median of 10%.

**What it was not.** Scores that swing with whose turn it is were a suspect. Correcting for that did not
help. Nor is it mainly the leaf value. With the *same number* of positions opened, trees with 1-ply
leaves chose no better moves than trees with static ones.

### 2. The best tree I could build

Each problem suggests a fix. The version I locked, `c40`:

- picks the most promising line first and backs up the best score, with a small exploration bonus;
- opens 60 moves at the root and 20 elsewhere, and more with each visit;
- values a move with a 2-ply alpha–beta search over all replies;
- asks only yes or no once a sibling has set the bar;
- passes those limits down the tree, so a position stops at its first refutation.

The last two let it open 88 positions in four seconds, up from 13. On the development panel it matches
alpha–beta. Difference in loss from alpha–beta, first judge / second judge, two separate runs:

| | 250 ms | 1 s | 4 s |
| --- | ---: | ---: | ---: |
| `c40`, first run | −8 / −8 | −6 / +10 | +1 / −3 |
| `c40`, second run | −12 / −15 | 0 / 0 | −6 / −13 |

Every interval includes zero, and most are about ±22 points wide. More exploration was worse at 4 s
(+25 [3, 50] and +16 [−10, 43]). So was a 3-ply search at the leaves (+34 [4, 66] and +34 [3, 66]).

`full` adds the rest of the safety net: the best move from the earlier search of a position goes first, ten killer
and history moves join each list, and the root gets a 2-ply look at every move. In 87% of the positions it
opened, the earlier search suggested a move. In 60% of those the policy had ranked it outside its first 20. On the panel
`full` was no better than `c40`.

By this point the tree does most of what alpha–beta does: bounds, cutoffs, full-width last plies, search-made
candidates. What is left of the original idea is choosing which line to deepen next.

### 3. Games and holdout

| Tree | Time a move, alpha–beta / tree | Games | Score | Won / level / lost | Average margin |
| --- | ---: | ---: | ---: | ---: | ---: |
| First tree | 243 / 243 ms | 90 | 31.1% [24, 38] | 13 / 30 / 47 | −496 [−696, −317] |
| `c40` | 243 / 328 ms | 90 | 46.1% [38, 54] | 25 / 33 / 32 | −77 [−261, +110] |
| `c40`, the locked comparison | 971 / 976 ms | 136 | **36.8% [31, 42]** | 31 / 38 / 67 | −342 [−460, −222] |
| `c40` | 2,914 / 2,914 ms | 60 | 39.2% [33, 45] | 13 / 21 / 26 | −291 [−434, −143] |
| `full`, first look | 994 / 1,005 ms | 60 | 43.3% [35, 52] | 14 / 24 / 22 | −87 [−240, +80] |
| `full`, confirmation | 963 / 960 ms | 136 | **40.4% [35, 46]** | 37 / 36 / 63 | −239 [−368, −116] |
| `full` | 2,875 / 2,878 ms | 60 | 35.0% [27, 43] | 11 / 20 / 29 | −227 [−411, −84] |

- **More time does not help.** `c40` fell from 46% at 250 ms, where it overran by 35%, to 37% at one second and 39% at
  three. `full` went from 40% to 35%. Neither tree gains on alpha–beta between one and three seconds.
- **The safety net may help a little.** From the same 68 starts `full` scored 4 percentage points more than `c40`
  [−4, +11]. I tried it after the locked match, so I repeated it on those starts before believing the first 60 games.
- **Unseen starts agree.** 52 games of each 136 start from holdout games. There `c40` scored 36.5% and `full` 41.3%.
- **A stricter bar changes little.** Asking for a bigger lead moves every score towards 50%, and only the tree at
  250 ms gets there.

**On single positions the holdout still calls it level.** Difference in loss from alpha–beta over 93 unseen
positions from 36 games, first judge / second judge:

| | 250 ms | 1 s | 4 s |
| --- | ---: | ---: | ---: |
| First tree | +46 / +23 | +33 / +21 | +43 / +10 |
| `c40` | −1 / −6 | −14 / −6 | +3 / −6 |

**Trust the games.** In the one-second games alpha–beta's own score rose by a median of 5 points and a mean of
14 at each of its turns. That is a steady drift, not a few blunders. I then took 240 positions from those
games. The two searches chose differently in 183 of them, and there the tree's move was worse by 8 [−5, +21]
and 4 [−8, +16]. The direction fits, but even 183 positions cannot confirm a gap that small. The judges also look
only five or six plies ahead, so slow losses can escape them.

### 4. Using the policy more inside alpha–beta

**There is less room than I expected.** In searches of up to seven seconds, alpha–beta visits a median
of 620,000 positions and calls the network at 148 of them. A call takes about 3 ms. In that time the
engine can answer yes or no for about 13 moves at one ply. So the network pays only where it replaces
large subtrees, three or more plies from the leaves, and it is already used there. If it cost nothing at all, the
median search would get about 10% more time.

I tried other ways to use it on the same 52 positions. Difference in loss at 1 s / 4 s,
averaged over the two judges:

| Change | 1 s | 4 s | Verdict |
| --- | ---: | ---: | --- |
| Replace today's reductions: one ply less for each 80 points the policy says a move loses, two at most | +2 [−13, +13] | −6 [−30, +15] | See below |
| The same, for each 40 points, three plies at most | +10 [−4, +23] | −1 [−13, +9] | No |
| The 40-point rule, with the policy choosing the root list from the start | +27 [+10, +47] | +11 [−9, +34] | No |
| Policy chooses the root list from the start, no other change | +6 [−9, +26] | −6 [−26, +13] | No |
| Search deeper when the policy sees only one good move | +5 [−8, +20] | +2 [−13, +19] | No |
| Keep the position table between turns (not a policy change) | +9 [+1, +23] | +7 [0, +20] | No |

The first row was the best of these and the closest to what worked in shogi, so I also played it against the
control. Over 90 one-second games it scored 46.1% [40, 52], with an average margin of +25 [−99, +157]. That
is no gain, though a small one could hide in it.

## Two positions

**The explanation: slot 20608, turn 174, White to move.** The Crown Prince is White's last royal. The first tree moves
a Longbow Soldier sideways, `31,26-30,26`, and barely changes its score after 492 visits to that move. Black's
promoted Flying Eagle then goes `16,20-32,20`, and alpha–beta finds a forced win of the last royal. That
reply is number 91 in the policy's order, so a list of 32 never contains it. `c40` sees the
threat but still picks a losing move, because the best defence alpha–beta found, `17,34-18,33`, was not
on its root list. On the panel, about 9 of its 42 points of loss come from moves missing at the root.

**The strongest contrary example: slot 20581, turn 196, White to move.** `c40` finds the quiet
Free King move `21,34-34,21` within a second and keeps it. Alpha–beta reaches six plies and
switches between other moves. Both judges prefer the tree's move by 60 to 100 points, at both of their last two depths.
A selective search can find better moves than ours. It does not do so often enough. At four seconds one
or two positions in 52 were this clear in either direction.

## What other games suggest

I could read only abstracts and summaries for most of these, so treat them as pointers.

- [Korf and Chickering](https://www.microsoft.com/en-us/research/?p=342491) found that best-first minimax beats alpha–beta
  at shallow depths and loses at greater ones. A hybrid of the two did better than both. My
  trees also did best at the shortest time. I did not get the hybrid to win.
- Shogi's successful selective search was [realization probability](https://content.iospress.com/articles/icga-journal/icg25304),
  which is alpha–beta with depth set by how likely a move is. That is the idea tested in finding 4.
- [Baier and Winands](https://www.ijcai.org/proceedings/2018/782) got strong hybrids by giving MCTS small
  minimax searches. The rebuilt tree has the same shape.
- [Cohen-Solal and Cazenave](https://arxiv.org/abs/2012.10700) report best-first minimax beating AlphaZero-style
  search. Their value function is learned. Ours is mostly material, so quiet lines look alike.
- [Rapfi](https://arxiv.org/abs/2503.13178) put a small network inside alpha–beta for Gomoku and passed an
  MCTS engine when compute was limited. That is closest to where we are.

## What I would do next

1. **Build the conventional changes already found.** The [search control study](../search_control_study_20261230/README.md)
   has faster escapes from check and a clock with a minimum depth. The
   [evaluation study](../eval_next_steps_20261230/README.md) has the giveaway rules. I did not retest them.
2. **Judge search changes by games, not panels.** The panel called these trees level. 136 one-second games did not.
3. **Improve what the policy knows, not where it is called.** The replies the trees missed ranked 35 to 575. They
   show what the next training round should cover.

**What would change my mind.** A tree that scores 50% or more at one second and does not fall at three. The
most likely cause would be a much better score for quiet positions, because a tree bets its time on early scores
more than alpha–beta does. So rerun `full` when the evaluator improves. That is the smallest useful follow-up, about 35
minutes on four cores.

## Limits

- **One policy and one evaluator.** I tested no other family.
- **Our own yardstick.** Both judges and the final adjudication share piece values with the agents.
- **Short games.** They stop after 60 plies, so they say little about endgames or safety of the last royal much later.
- **Few settings.** I tried 21 trees on 52 positions, and played three in games. Better tuning could close part of
  the gap.
- **`full` was not chosen blind.** It came after the locked match, and shares its starts.
- **The tree overran at 250 ms.** Its first pass over the root takes longer than that, so it used 35% more
  time than alpha–beta. This favours the tree.
- **Machine speed drifted** by up to 45% between batches. I only compare versions run back to back.

## Reproduce

Tables come from the stored results. This needs Python 3.10+ and numpy.

```sh
python3 tables.py scaling     # finding 1, loss by time
python3 tables.py diagnosis   # finding 1, missing replies
python3 tables.py price       # finding 1, exact scores against bounds
python3 tables.py expansions  # finding 1, equal numbers of positions opened
python3 tables.py fixes       # findings 2 and 4, every variant
python3 tables.py missing     # moves missing at the root
python3 tables.py match       # finding 3, games
python3 tables.py holdout     # finding 3, unseen positions
python3 tables.py drift       # finding 3, how the games were lost
python3 tables.py policy      # finding 4, network calls
python3 tables.py inside      # finding 4, changes to alpha-beta
python3 tables.py floor       # how far the two judges disagree
```

New searches need [engine.patch](engine.patch) in a throwaway worktree. Never use a patched binary in the
tournament.

```sh
set -eu
here=$PWD
work=$(mktemp -d)
git worktree add --detach "$work/repo" 2927bba
git -C "$work/repo" apply "$here/engine.patch"
(cd "$work/repo" && cargo build --locked --profile lab --bin tree_lab)
bench="$work/repo/target/lab/tree_lab"
xz -dc ../policy_next_20261230/games.jsonl.xz > "$work/games.jsonl"
# Models: see "Start here" in ../policy_next_20261230/README.md. Point versions.json at them.
"$bench" run "$work/games.jsonl" TASKS.jsonl VERSIONS.json 0 1 > moves.jsonl
"$bench" judge "$work/games.jsonl" CANDIDATES.jsonl JUDGES.json 0 1 > judge.jsonl
"$bench" match "$work/games.jsonl" STARTS.jsonl VERSIONS.json 0 1 60 > match.jsonl
```

- [versions.json](versions.json) has every version by batch. Model names stand for files made by the
  [kit](../policy_next_20261230/README.md).
- `TASKS.jsonl` and `STARTS.jsonl` hold `{"game": id, "ply": n}`. `CANDIDATES.jsonl` adds `"cands": [moves]`.
- The two numbers after `VERSIONS.json` are the shard and the number of shards. I ran four at once.
- `src/search/tree_lab.rs` in the patch describes every tree setting.

With no switches set, the patched engine matched the unpatched one in 64 of 64 searches: same move, score and
node count at depth 4, on 32 positions with Reply20H_NQF and the parent.
