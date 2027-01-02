# Cheaper leaf tests

The policy v7 leaders search about **12% more positions a second** at the same depth and **17 to 23% more in a 3-second move**, with identical moves, scores
and node counts. At the earlier rough figure of [38 Elo for each doubling of speed](../search_speed_20270101/README.md), that is about 6 to 9 Elo.
This is a conversion, not a match result. No agent setting changes.

## What was expensive

Most positions in the search are quiet moves one or two plies from the end. Each needs a full evaluation. On the v7 leaders,
three tests of that evaluation took much of the time of the whole search (depth 4, 59 positions, sampled profile):

| Share of search time | `S12Q`, with safe promotions | `S12`, without |
|---|---|---|
| Ready promotion: can a piece promote safely? | 15% | 26% |
| Ready captures: find the lines and the other major captures | 12% | 25% |
| Ready captures: would the capturer be retaken? | 7% | 9% |
| Hanging-piece test before quiescence | 7% | 4% |
| Make and unmake moves | 13% | 7% |
| Policy network and its inputs | 10% | 6% |

`S12Q` is `pol7_FERTM_Ready_S12Q` and `S12` is `pol7_FERTM_Ready_S12`.

## What changed

1. **Ready promotion tests squares directly.** It used to list every move of a piece and then ask which ones promote safely. Now it visits only squares in the promotion zone and
   stops at the first safe one. A Flying General had 28 landings listed to test 4.
2. **The retake test looks along eight lines** from the landing square, ignoring what the capture removes. It simulates the capture only if a jumper or other
   special mover might reach the square. Before, it always simulated the capture and searched for attackers from scratch.
3. **Ready captures start from the few large pieces** the board already tracks, rather than a copy of the whole army.

After the change, on `S12`, ready promotion takes 13% of the time and the retake test 1%.

## Results

Base is `597ab9d`. Both engines ran at the same time on separate cores and swapped cores for a second pass. Brackets are 95% intervals that resample positions.
The machine was a shared 4-core VM, and single passes differed by up to 20%.

| Agent | Positions a second, depth 4 | Total time, depth 4 | Positions in 3 s | Mean depth in 3 s | Deeper / shallower, of 120 |
|---|---|---|---|---|---|
| `pol7_FERTM_Ready_S12Q` | ×1.15 [1.11, 1.19] | 99 → 85 s | ×1.18 [1.09, 1.27] | 5.02 → 5.22 | 28 / 3 |
| `pol7_FERTM_Ready_S12` | ×1.09 [1.03, 1.15] | 147 → 123 s | ×1.17 [1.09, 1.26] | 4.79 → 4.90 | 18 / 5 |
| `pol7_BED_Ready_Lab390` + safe promotions | ×1.12 [1.06, 1.18] | 119 → 103 s | ×1.23 [1.12, 1.35] | 4.78 → 4.97 | 25 / 2 |

The gain at equal time appears in every part of the game, from before ply 90 to after ply 300. Positions in 3 s exclude quiescence, and that
count jumps when a new depth starts, so trust the depth 4 column more.

**Play is identical.** Move, score, nodes and quiescence nodes matched at all 59 positions at depth 4 for each of ten agents: the three above, `pol6_BEDT_Light`,
`pol7_BEDT_Light_Form`, `pol7_BED_Ready_Lab390`, `pol6_BED_Ready`, `pol6_FERTM_ReadyS12`, and `S12Q` and `Ready_Lab390` with `early_stops`.
Equal time changes play only by searching further. No matches were played, and nothing was timed at 60 s + 1 s or with the profile-guided tournament build.

## Negative result: storing answers between sibling moves

Siblings differ by one move, so most answers should carry over. I recorded which squares each ready-promotion answer read, and recomputed it only when one of them changed. Play was identical,
but **it saved nothing**. On `S12` at depth 4 (1.47 million calls), the stored version cost 5.5 billion cycles and simply recomputing with the new test cost 5.3 billion. Checking an answer took about 1,200 cycles, updating one
4,500 and building one 32,000, against 3,600 to compute it directly.

Trying the eight-line attack test before the search's root cache was also slower or no better (×1.03 on `S12`, ×1.3 on `S12Q` at depth 3, noisy).

**The lesson:** make a leaf test cheap before caching it. At a few thousand cycles, the bookkeeping costs as much as the work.

## Could a neural evaluator see attacks and blocked pieces?

A prototype keeps three flags for every piece up to date between moves: it can move, a cheap enemy (under 64 points) can take it, a dearer enemy can take it.
At every tenth of 17,052 timed moves from 59 positions, the flags matched a full recount and the engine's own attack test.

| Plies | Quiet move | Capture | Flags changed, quiet / capture |
|---|---|---|---|
| under 90 | 12 µs | 28 µs | 6 / 33 |
| 90–179 | 8 µs | 19 µs | 5 / 23 |
| 180–299 | 8 µs | 16 µs | 5 / 23 |
| 300 and later | 7 µs | 12 µs | 6 / 17 |

Undoing a move costs about the same again, unless the old flags are saved. For comparison, a whole search node takes about 20 µs.

- **Ordinary sliders are cheap.** Each changed square needs a look along eight lines.
- **The cost is the 3 to 11 special movers** retested on each quiet move, at about 1 µs each: Lion, Tengu, Lion Hawk and Hook Mover lead.
- **It fits only if it replaces something.** Updated at every node, the flags would roughly double the cost of a node. Used only at leaves, in place of the ready tests, they might pay.
  I guess 4 to 6 µs is reachable with more work on the special movers.

## Later: a cheaper count for open lines

The [open lines term](../missed_weaknesses_20270101/README.md) keeps a running count of the squares that each piece can slide to. Its update is now about 3 to 4% of search time cheaper, with identical play.

| Agent | Time at depth 4, 59 positions | Move, score and node counts |
|---|---|---|
| `pol7_FERTM_Ready_S12Q` + open lines | ×0.959 ± 0.002 | identical at all 59 |
| `pol7_BEDT_Light_Form` + open lines | ×0.970 ± 0.002 | identical at all 59 |
| `pol7_FERTM_Ready_S12Q`, without the term | ×0.984 ± 0.002 | identical at all 59 |

Base is `edec47a`, with release builds for the local processor. Each time is the faster of two passes, with the two builds swapping cores. The ± is one standard error over positions.

- **What helped:** a small list of which table entry is on each square, points kept as one Black-minus-White sum, and a blocker search without branches. The blocker search also serves attack tests, so agents without the term gain too.
- **Where the time goes:** a move updates the count about 8 times on average, because a general's sweep updates it for each piece removed.
- **What did not pay:** remembering the effect of lifting a piece for its sibling moves. It answered 80% of first lifts, but those are only a tenth of all updates.

### Later still: count only when a position is scored

Only about a third of searched moves ever lead to a scored position, and a general's sweep changes many squares at once. The count now waits for a score and then handles each changed square once. Play is identical. Base is `865bcba`.

| Agent | Instructions executed | Move, score and node counts |
|---|---|---|
| `pol7_FERTM_Ready_S12Q` + open lines | ×0.960 | identical at all 59 positions, depth 3 |
| `pol7_FERTM_Ready_S12Q`, without the term | ×1.001 | identical at all 59 positions, depth 3 |

- **The term's own cost** falls from 6.5% to 2.1% more instructions than the same agent without it.
- **How it was measured:** callgrind, release builds, depth 3 from 6 of the 59 positions, model loading included. Instruction counts are not time. In two profiles of each version at depth 4 (builds without link-time optimization), board upkeep fell from 9.9% to 5.9% of the time.
- **Time is not confirmed.** That day the machine's speed swung by 10% or more between runs, even for the agent without the term. Two timings of release builds gave ×1.019 and ×0.992 for the agent with the term.
- **Correctness:** in real searches at depth 3, the count matched a fresh one at every one of more than 350,000 scored positions.

## Later: each piece's mobility and attackers, as a setting

`piece_facts` adds learned points for whether each piece can move and whether an enemy that just steps or slides attacks it. It is off by default and needs phase tables with net 0. The learned points come from the neural evaluator study, which also played the matches.

| Version | Cost | Against the same learned table without the facts |
|---|---|---|
| Updated at every board edit | about 20% more time | 51.1% ± 3.3, 40 pairs at 300 ms |
| Updated only when a position is scored | 5.0% more instructions | 61.2% ± 2.1, 80 pairs at 300 ms |

- **Why waiting works:** only about a third of searched moves lead to a score, and a sweep then counts as one change. Over 59 positions at depth 3, about 1.5 million squares are updated instead of 9.7 million.
- **Correctness:** before this became a setting, every one of more than 400,000 scored positions in real searches matched a fresh count. The setting itself gives the same moves, scores and node counts as the build that won the match, at 59 of 59 positions at depth 3.
- **A mistake on the way:** the 51.1% match used a version in which a fix cost some extra time. The first version of all counted a general as able to move when its only step was onto a neighbor that it may not take. No match used that one.
- **Cost method:** callgrind, 6 positions at depth 3, with a file of zeros so that the search is the same.

### Negative result: counting attackers that jump or sweep

`piece_facts` counts only attackers that step or slide. A prototype counts every attacker. It costs much more, and a table trained with such attackers predicts no better, so I dropped it.

| | Merged setting | Every attacker |
|---|---|---|
| Instructions, against no facts | ×1.05 | ×1.39 |
| Error removed 90 plies ahead, three sources of games | 6.3%, 6.8%, 5.9% | 6.0%, 7.0%, 6.1% |
| Error removed 30 plies ahead | 9.1%, 12.7%, 10.5% | 9.0%, 12.9%, 10.6% |

- **Limits:** this is a result on prediction, with errors of about ±1 point, and not on play. No match was played. The neural evaluator study did the training and counted legal moves, while the prototype counts moves before royal safety.
- **How the prototype works:** it runs the move generator for each of these pieces, records the squares that it reads, and runs it again only when one of them changes. That is fewer than 3 pieces per scored position, and it matched a recount through random games and undos.
- **Where the cost is:** Hook Movers, Tengus and Lions take over half of the extra time. Special code for them might halve it.
- **To try it again:** apply `all_attackers.patch.xz` to `a212c50` and add `"wide": true` to `piece_facts`. It would need a reason to expect more from these attackers, such as a model that sees which piece attacks.

## What to do next

1. Merge this. It changes no moves at a given depth.
2. Next exact targets on `S12`: finding capture lines and major captures (23% of time), the policy network (16%) and ready promotion (13%). The profile is now flat, so I expect another 10 to 15%, not a doubling.
3. Don't play another `early_stops` match. See below: it no longer saves time.
4. A bigger saving needs fewer full evaluations at quiet leaves, but the known ways gained nothing. Dropping the capture search at quiet leaves scored
   [49.5% ± 1.4](../combinations_20270101/README.md) at 1 s a move. A new idea is needed, not a new test of these.

## `early_stops` saves nothing now

This option stops ready captures once the search window is settled, and can change the move. With the faster tests, turning it on gives (depth 4, 59 positions, two passes with cores swapped):

| Agent | Time | Positions searched | Same move | Same score |
|---|---|---|---|---|
| `pol7_FERTM_Ready_S12Q` | ×0.99 [0.91, 1.06] | ×0.98 [0.92, 1.05] | 46 of 59 | 43 of 59 |
| `pol7_BED_Ready_Lab390` | ×1.12 [1.06, 1.19] | ×0.95 [0.89, 1.00] | 51 of 59 | 49 of 59 |

It has no speed to turn into strength, and an [earlier match](../combinations_20270101/README.md) at 300 ms scored 48.8% ± 2.8 over 120 games. I played no new games.

## Reproduce

`positions.txt` lists slots and plies of the 60 study positions, 10 from each of six ply ranges. Extract the games with `policy_seven_20270101/kit.py`; no holdout game was used. The depth 4 runs leave out slot 22536 ply 54,
which takes 20 seconds alone. `timings.tsv.xz` has every search, and `early_stops.tsv.xz` the comparison of that option.

Both patches apply to `597ab9d` and are experiments, not proposals:

- `flags_prototype.patch.xz` contains this change, the flags, and two scratch programs. `lab_speed TASKS MODEL DEPTH PART PARTS` made the timings (`t3000` as depth means 3 seconds), and
  `lab_flags TASKS MODEL PART PARTS` the flag costs. Each line of `TASKS` is a game file and a ply.
- `stored_answers.patch.xz` is the version that stores answers.
