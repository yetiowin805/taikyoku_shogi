# When is a piece worth more?

Two questions. Does a piece's worth depend on what else is on the board, and can an agent use that? And should a piece
be scored by how it came about? Everything here ran offline at revision `597ab9d`, on the recorded games of the
[policy v7 kit](../policy_seven_20270101/README.md).

## Short answer

1. **Equal pieces can now be scored equally.** An original Great General and a promoted one move alike and cannot promote,
   but the tables and the move-choosing networks told them apart. Both are refitted with shared entries.
   The clean version played level: 50.4% ± 1.6 over 224 holdout games.
   `deploy/shared_history_agents.py` builds new agents with them. Existing agents are untouched.
2. **A Great General is worth about twice as much on a full board as on an empty one:** 1,331 ± 58 points with 600 to 700
   pieces left, 666 ± 76 below 300. The agents' score knows none of it. It is by far the clearest of 166 context effects tested.
3. **Writing that into the score did not help, and probably hurt:** 46.0% ± 2.0 over 240 games. A piece's average worth is not the price that
   picks the better move. **Do not add handwritten context prices.**
4. **For a learned evaluator:** train it on differences between moves from the same board, not only on who stood better.
   Give it the number of pieces left, and never the promotion history of pieces that move alike.

All match scores here are at 200 ms a move and stop after 300 plies. Most games end on the lead, not on a captured royal.
Nothing here was played at the tournament clock.

## Equal pieces, equal scores

Nine kinds are on the board at the start, cannot promote, and are also made by another piece's promotion: King, Great
General, Hook Mover, Tengu, Great Standard, Ceramic Dove, Kirin Master, Phoenix Master and Wooden Dove. A Free King is
different, because an original one can still promote.

| Part of the agent | Did it tell them apart? | Now |
| --- | --- | --- |
| policy_v5.1 tables | yes, by up to 97 points on average | refitted with one entry for both |
| Move-choosing networks, both | yes, separate embeddings | retrained with one embedding for both |
| Formation credit | yes, it pays original pieces only | left alone. Only 4 of 84 promoted copies on 1,999 boards stood where it matters |
| Neural evaluator, material prices | no | |

40 of the kit's 47 agents carry the tables. Average table entry in points, weighted by where the pieces stood:

| Piece | Early: original, promoted | Shared | Late: original, promoted | Shared |
| --- | --- | --- | --- | --- |
| Great General | 120, 168 | 160 | 104, 135 | 126 |
| Hook Mover | −200, −191 | −194 | −104, −201 | −161 |
| Tengu | −68, −10 | −68 | 2, −16 | −5 |

The other six changed by under 30 points. Pieces outside the nine moved by 0.6 points early and 0.1 late (root mean square).

**The tables** come from the saved evidence of [eval_direction](../eval_direction_20261230/README.md). The script first
reproduces the live late table to 0.00001 points. On newer games the shared version explains as much of the later change in lead
(4.42% against 4.25%, 2,763 positions). On the holdout part alone it is 1.05% against 1.51%, with 543 positions and slopes of
0.71 ± 0.55 and 0.87 ± 0.56, so that difference means nothing.

**The networks** learn from their own predecessors, because their first training positions are not in the repository. Each of
3,500 study boards is shown with its history as it was and swapped, and the target is the average answer. That takes 90 seconds a
network on two cores. On 748 holdout boards, against the average answer of the old network:

| Network | Version | Top ten shared | Old first choice in the first three | KL |
| --- | --- | --- | --- | --- |
| second | old, history swapped | 0.960 | 0.984 | 0.0082 |
| | retrained | 0.966 | 0.991 | 0.0041 |
| exact | old, history swapped | 0.966 | 0.991 | 0.0062 |
| | retrained | 0.972 | 0.992 | 0.0028 |

So the new network differs less from the old one than the old one differed from itself when a label changed.

**It did affect play.** Give every such piece on 60 boards the other history and search to depth 3:

| Agent | Same move | Same score |
| --- | --- | --- |
| `pol7_FERTM_Ready_S12Q` | 63% | 0% |
| clean version | 97% | 57% |
| clean version without formation credit | 100% | 100% |

**The clean version plays as well.** `clean_S12Q` scored **50.4% ± 1.6** against `pol7_FERTM_Ready_S12Q` from 112 holdout starts, each with both
colors. It captured the last royal 19 times and lost it 16 times, at the same depth (3.57 and 3.58). That rules out a loss of more than about 3
points in 100 at this speed. It is no evidence of a gain, and none was expected.

In the replays below a promoted Great General did 147 ± 62 points *worse* than an original, against the table's 30 to 50 points
better. With 166 effects tested, a few that large are expected by chance, so it is no evidence for a split.

**From now on,** any fit or network that reads `is_promoted` should first map these nine kinds to one label.

## What pieces are worth, and when

Counting pieces in won games does not answer this, since the side that is ahead has more of everything. Here pieces are taken
off at random. From 1,999 recorded study boards, each major came off with chance 1 in 5 and each spare royal with 3 in 20. On half
the boards a random 10 to 50% of everything else came off too. Boards within 1,800 points were played on for 60 plies at 100 ms, each side by
`pol7_FERTM_Ready_S12Q` or Lab390 with safe promotions, at random. The result is the lead after 32 and 60 plies, averaged, with
500 points for a spare royal and 1,500 for a win. 3,371 replays from 693 games; 5,291 were planned, and I stopped once the main effect was settled.

| Piece | Price | Measured | Missed by the agents' whole score |
| --- | --- | --- | --- |
| Hook Mover | 1,624 | 1,474 ± 71 | −98 ± 71 |
| Capricorn | 1,326 | 998 ± 124 | −337 ± 130 |
| Great General | 855 | 1,023 ± 32 | +98 ± 31 |
| Free King | 691 | 623 ± 35 | −37 ± 35 |
| Shitennou | 600 | 1,107 ± 123 | +381 ± 125 |
| Vice General | 577 | 596 ± 53 | +1 ± 54 |
| Flying Crocodile | 498 | 426 ± 102 | −29 ± 101 |
| Tengu | 461 | 409 ± 25 | +10 ± 26 |
| Peacock | 402 | 273 ± 51 | −63 ± 51 |
| Flying General | 383 | 397 ± 31 | +16 ± 30 |
| Fierce Dragon | 302 | 290 ± 39 | −33 ± 39 |
| Bishop General | 274 | 252 ± 26 | −13 ± 26 |
| Chariot Soldier | 94 | 194 ± 19 | +11 ± 19 |

Most prices hold. The last column compares with the agents' full score, which adds tables and bonuses to the price.

### The Great General needs a crowd

| Pieces left | under 300 | 300 to 400 | 400 to 500 | 500 to 600 | 600 to 700 | over 700 |
| --- | --- | --- | --- | --- | --- | --- |
| Worth | 666 ± 76 | 1,057 ± 63 | 1,013 ± 57 | 1,185 ± 69 | 1,331 ± 58 | 1,717 ± 228 |

That is 230 ± 27 points for every 150 pieces. It is not just the stage of the game: boards that we thinned at random show 223 ± 35, and boards
that the games had thinned show 215 ± 43. It holds in both halves of the games (211 and 226). A piece that captures everything on a line
has more to capture on a full board. Hook Movers, Vice Generals, Free Kings and Tengu show no clear crowding effect.

### Weaker effects

17 contexts by 14 kinds gave 166 testable effects. Among that many, chance alone often reaches a t of 3, so these are leads and not findings.

| Piece | Context | Missed by the score | t | Halves |
| --- | --- | --- | --- | --- |
| Great General | each enemy range capturer | +79 ± 18 | 4.4 | 128, 20 |
| Chariot Soldier | enemy on its last royal | −130 ± 32 | −4.1 | −73, −184 |
| Great General | each further Great General of its own | −138 ± 41 | −3.4 | −113, −179 |
| Free King | each enemy Great General | −142 ± 45 | −3.1 | −210, −60 |
| Flying General | each own Great General | +116 ± 37 | 3.1 | 162, 58 |
| Peacock | each enemy range capturer | −64 ± 21 | −3.0 | −66, −54 |
| Capricorn | crowding | −290 ± 96 | −3.0 | −493, −100 |
| Fierce Dragon | each enemy Great General | −142 ± 47 | −3.0 | −139, −127 |

The Chariot Soldier row says that its bonus against a last royal (201 points) is larger than what shows in the lead within 60 plies (70 ± 32).
A mating attack can take longer than that, so it is no reason to cut the bonus.

Mobility, being attacked and standing further up the board added nothing that the score does not already know.

## Can an agent use it?

| Agent, against `pol7_FERTM_Ready_S12Q` | Starts | Games | Score | Royals captured |
| --- | --- | --- | --- | --- |
| Great General +230 for each 150 pieces | study | 240 | **46.0% ± 2.0** | 15 to 20 |
| Six weaker effects together, at about 60% of their measured size | study | 200 | 48.6% ± 2.0 | 15 to 16 |

Each start is played with both colors, and the error is over pairs. Depth was equal (3.75 each, and 3.78 to 3.74
for the second agent), so cost is not the reason. The second agent leaves out the Chariot Soldier, the enemy range capturers and the crowding
of the General; `CONTEXT` in `lab.py` has its exact points.

To see why, I searched 1,200 crowded study boards to depth 3 with both agents. They chose differently on 214. Both
choices were then played on twice by the unchanged agent. The dearer General's choices were no better:

| New choice minus old, mover's lead after | 8 plies | 16 | 32 | 60 |
| --- | --- | --- | --- | --- |
| All 214 boards | −68 ± 29 | +6 ± 45 | −21 ± 53 | +52 ± 73 |
| 41 boards where only the old agent moves its General | −106 ± 55 | +163 ± 106 | +201 ± 117 | +477 ± 173 |

The first line is the answer. The second was picked after looking, so it is only a lead: keeping the General at home may pay late.

Owning a General on a full board is worth more because of what it will capture later. The score is used to compare moves, and
most of those keep the General either way. There the higher price mainly changes trades, and [earlier replays of General
trades](../generals_20261231/README.md) already broke even near the present price. Average worth and a good price are different things.

## What to do next

**Cheap**

- Use the shared tables and networks in every new agent: `python3 deploy/shared_history_agents.py RUN OUTPUT PARENT...`.
- Map the nine kinds to one label in every later fit or training set.
- Leave prices alone, including for the weaker effects above.

**Ambitious**

- Learn from choices. Take boards where two agents, or a shallow and a deep search, disagree. Play both moves on and train on the
  difference. This removes what the two moves have in common, which is most of the noise and all of "already ahead".
  It also keeps working as agents improve, because better agents disagree elsewhere.
- Use the removals here as a test for a new neural evaluator. A good one should value a General 230 points higher for each 150
  pieces without being told. That is a check of understanding, not a training target.

**Depending on how policy_v7 does**

- *A breakthrough:* build clean versions of its best agents and take the choices for training from them.
- *A modest gain:* the same, and learning from choices comes before any further price work.
- *A disappointment:* the reasons are not in context prices. Start with depth and the evaluator instead.

## Limits

- Replays ran at 100 ms and about depth 3. Stronger play may use pieces differently.
- The later lead is material with royals and wins added. It is not a game result.
- Removals make boards that no game reached, mostly with fewer majors than usual.
- The networks copy their predecessors. Retraining from the first labels would be cleaner, if those are still on the tournament machine.

## Reproduce

`lab.patch` adds the `ctx` and `kinds` binaries and the context prices to revision `597ab9d`. It is for the lab and never for a tournament build.

```sh
git worktree add /tmp/lab 597ab9d && cd /tmp/lab && git apply $REPO/benchmarks/piece_context_20270101/lab.patch
cargo build --profile lab --bin ctx --bin kinds
mkdir -p /tmp/w && cd /tmp/w          # put 6Cm.nnue here, see the kit's README
K=$REPO/benchmarks/piece_context_20270101; CTX=/tmp/lab/target/lab/ctx
python3 $K/lab.py setup
$CTX dump boards.jobs games.tsv 4 > boards.jsonl
python3 $K/lab.py removals && $CTX replay screen.jobs games.tsv 4 > replays.jsonl
python3 $K/lab.py shared
python3 $K/lab.py jobs clean1 holdout 112 200 300 5 clean_S12Q:pol7_FERTM_Ready_S12Q
$CTX match clean1.jobs games.tsv 4 > clean1.csv
```

`lab.py again` writes the jobs for the networks (`$CTX rows`), the swapped histories (`$CTX probe`) and the compared choices (`$CTX replay`).
The other matches are `jobs gd1 study 120 200 300 31 gd230:pol7_FERTM_Ready_S12Q` and `jobs inter1 study 100 200 300 41 inter:pol7_FERTM_Ready_S12Q`.
Games are timed, so results repeat only on average.

| File | What it is |
| --- | --- |
| `values.py` | every number in "What pieces are worth", from `results/` in about a minute |
| `checks.py` | match scores, swapped histories and compared choices |
| `shared_tables.py`, `shared_networks.py` | make the files in `shared/`. The tables come out identical, the networks within 0.001 |
| `results/replays.jsonl.xz` | one replay a line: slot, ply, squares emptied, and the lead and majors after 0, 8, 16, 32 and 60 plies |
| `results/boards.jsonl.xz` | the boards before removal |
| `results/match_*.csv` | slot, ply, color, score, how the game ended, lead, depth and royals |
| `results/choices.csv`, `history.csv` | slot, ply and move for both tests |
| `results/network_boards.csv` | the boards that the networks learned from and were checked on |
