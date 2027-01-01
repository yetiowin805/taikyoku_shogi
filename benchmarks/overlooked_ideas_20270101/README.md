# What have we overlooked? Eleven forgotten or untried ideas

1 January 2027 · Offline study on `e6ca14a`. One idea became an opt-in engine setting, `opening_book`. Every test below is my own, on a four-core machine that is slower than the tournament's.

## Short answer

**One idea is worth a trial: an opening book.** Most tournament games start from the same position, and ten seconds of thought finds better opening moves than one. An agent that plays its first ten moves from a small
stored book scored 56.5% ± 3.7 over 160 games at one second a move. That is promising and not yet certain, because those games share only 26 openings. The setting `weights.opening_book` is built and off by default.

**Everything else gained nothing I could measure.** That includes several ideas older reports had marked as worth a try, so they can come off the list.

| | Idea | Result | Verdict |
|---:|---|---|---|
| 1 | [Opening book](#1-the-opening-is-where-more-thinking-pays) | 58.6% ± 3.9 while being built, 55.1% ± 3.9 once frozen | **Enter it with a parent** |
| 2 | [Lookup tables instead of the network](#2-which-evaluator) | 53.8% ± 2.5 | Slight preference for the tables |
| 3 | [Average of both evaluators](#2-which-evaluator) | 53.8% ± 3.6 | No better than the tables |
| 4 | [Refit the tables on fresh games between equals](#refitting-the-tables) | 50.1% ± 2.2, placement alone 50.8% ± 2.5 | Drop. Better predictions, no better play |
| 5 | [15 quiet moves one ply from the end](#3-forgotten-search-ideas) | 51.3% ± 2.2 | Drop |
| 6 | [Search memory kept between moves](#3-forgotten-search-ideas) | 49.2% ± 1.6 | Drop |
| 7 | [Corrections learned during the search](#3-forgotten-search-ideas) | 49.4% to 49.7%, each ± 1.6 | Drop |
| 8 | [Passing only when far ahead](#3-forgotten-search-ideas) | 49.0% ± 2.1 | Drop |
| 9 | [Keep a better move from an unfinished depth](#3-forgotten-search-ideas) | −6 ± 7 points a move, 46.8% ± 4.4 | Drop |
| 10 | [Wider or leaner move lists in the opening](#1-the-opening-is-where-more-thinking-pays) | −17 to +4 points a move | Drop |
| 11 | [Three times the time in the opening](#1-the-opening-is-where-more-thinking-pays) | +8 ± 9 points a move | The clock cannot pay for it |

Scores are for the changed agent at equal time unless the table says otherwise. `±` is one standard error over pairs of color-reversed games or over pairings.
"Points a move" is how much better a four-second search rates the move chosen, within 600 points. For scale, a Hook Mover is worth about 1,600.

Both sides are the strongest settings we had on `main`: the rank 1 agent with ready captures, ready promotions, the Chariot Soldier credit, quiet Shitennou mates and `safe_promotions`.

## 1. The opening is where more thinking pays

**Nothing in our agents knows that 65% of recorded games start from the same position.** They work it out again every time, and often play the same moves:

| After | Different lines in 365 games | Games that share their line with another |
|---:|---:|---:|
| 4 plies | 94 | 85% |
| 8 | 224 | 57% |
| 10 | 257 | 45% |
| 15 | 323 | 22% |
| 20 | 345 | 10% |

**The extra thinking has to be large.** I gave the same agent more time on 230 recorded positions from the first 60 plies, at one second against three and eight:

| Time | Depth | Points a move | Plies 10–19 | 20–39 | 40–59 |
|---|---:|---:|---:|---:|---:|
| 3 times | 4.5 | +8 ± 9 | +26 ± 28 | +11 ± 12 | +4 ± 10 |
| 8 times | 5.4 | **+30 ± 10** | +59 ± 27 | +36 ± 17 | +17 ± 12 |
| 8 times, another 130 positions from plies 0–19 | 5.7 | **+53 ± 14** | +68 ± 16 | | |

Three times the time is more than the clock can spare, and it buys little. The [clock study](https://github.com/yetiowin805/taikyoku_shogi/pull/392) found the same in whole games.
A book has no such limit, because the thinking is done before the game.

**In games it is worth a lead of about 500 points.** One side had eight times the time for its first ten moves, from shuffled starts at 300 ms. It scored 54.1% ± 1.6 over 54 pairs and led by 516 ± 73 points after
30 plies. Less than half of that was left after 100. Giving the same extra time in the middle of a game scored 53.3% ± 1.6 over 24 pairs, so the opening is not clearly better. It is only the one place where the work can be done in advance.

**So I built a book and froze it.** One side played its first ten moves from a store of ten-second searches, and everything after that at one second a move. The opponent's early thinking time varied so that games would differ.
Errors count games with the same first twelve plies as one result.

| One second a move, standard start | Games | Openings | Moves from the book | Score |
|---|---:|---:|---:|---:|
| While building: every new position gets ten seconds | 64 | 21 | all 10 | 58.6% ± 3.9 |
| **Frozen, in new games against the same two agents** | 96 | 23 | 8.9 of 10 | **55.1% ± 3.9** |
| Both | 160 | 26 | | 56.5% ± 3.7 |

The opponents were the same agent without a book, and the same agent on lookup tables. The whole book is 175 moves, about half an hour of thinking on one core.

**Against agents it has never met, the book runs out quickly.** I played the frozen book against rank 1 and rank 4 without the new credits. It knew only 1.8 of the first ten moves. The score was 80.2% with it and 68.7% without, a difference of
11.5 ± 3.1 over 24 opponents. **I do not count that as evidence.** In the 14 games where the book was never used the gap was already 9 ± 6, and it did not grow with the number of book moves. So most of it is luck.

**A book has to be made by playing, not copied from old games.** If the first half of our recorded games were the book, only 25% of the second half would still be in it after 8 plies, and 7% after 16. Building it against the agents it will meet works better,
because only the opponent's moves branch.

An earlier run with eight book moves scored 59.9% over 36 games, but those followed only seven lines. I stopped it and left it out of the total.

**What it could be worth.** About two thirds of our games use the standard start. If the gain there is 5 points in 100, that is about 20 to 25 Elo over the tournament, and nothing if the gain is luck. It also needs a fresh book for each agent and each new group of opponents.

**Wider or leaner opening searches do not help.** Nine settings of the move lists all landed between −17 and +4 points a move, all within two standard errors of zero.

## 2. Which evaluator?

Two evaluators compete in the tournament, and nobody had matched them with all the new credits on. I also tried the average of the two, which plays live as `Half`.

| Against the 10% network agent, 300 ms, study starts | Pairs | Score |
|---|---:|---:|
| Lookup tables and a side-to-move bonus instead of the network | 50 | 53.8% ± 2.5 |
| Half of each | 37 | 53.8% ± 3.6 |

The tables may be a little better, and averaging adds nothing on top. Their earlier 60.6% came against an agent without the new credits, so most of that lead is gone.
Build new agents on the tables if you have to choose, but do not expect much from it.

### Refitting the tables

**The tables can be made to predict much better, and it wins nothing.** They were fitted to recorded games between unequal and older agents. I played on from 922 boards, twice each, with two current agents at 50 ms a move for 100 plies. On about two thirds of the sides I
first moved a few pieces at random. Then I fitted corrections for the count, rank and file of each kind of piece.

| | Explains on unseen games | Against the current tables, 50 pairs at 300 ms |
|---|---:|---:|
| Everything | 5.6% of what the search misses, slope 0.96 ± 0.09 | 50.1% ± 2.2 |
| Placement only, prices left alone | 3.1%, slope 0.93 ± 0.11 | 50.8% ± 2.5 |

The two games from one board agree with a correlation of 0.40, so 5.6% is about a seventh of what there is to find. The [earlier pilot](https://github.com/yetiowin805/taikyoku_shogi/pull/393) reached about 2% of it with eleven simple counts and advised stopping.
This is the stronger version of that advice. The fit wants a Great General worth 110 more and a Flying General 63 more, and the agent then gives up 74 ± 32 points of ordinary material in the first ten plies. A piece that goes with winning
is not always a piece worth paying for. I would not spend more on tables that add up pieces one at a time.

## 3. Forgotten search ideas

| Idea | Where it came from | Result |
|---|---|---|
| Keep scores in the search memory between our own moves | A 2026 prototype that was never played | 49.2% ± 1.6 over 30 pairs. No extra depth |
| Keep a better move found in an unfinished depth (`PartialRoot`) | "May still be worth a trial" in the [cap study](../after_the_cap_20261226/README.md) | −6 ± 7 points a move over 240 positions at one second, and 46.8% ± 4.4 over 14 pairs |
| Pass only when far ahead (margins 120 and 160 instead of 20 and 40) | Older agents were more careful | 49.0% ± 2.1 over 29 pairs. Costs 0.4 plies |
| Only 15 quiet moves one ply from the end | An older cap, never tried with the policy | 51.3% ± 2.2 over 29 pairs |
| Learn corrections to the evaluation during a search | Standard in current chess engines, never tried here | 49.4%, 49.7% and 49.6%, each ± 1.5 over 30 pairs |

**`PartialRoot` changes 15% of moves and they are no better.** It switched on 37 of 240 positions. Eleven became at least 50 points better and thirteen worse. The worst is slot 21327 ply 275, where it plays 22,30-20,28
instead of 16,29-19,26 and loses 1,124 points.

**The corrections fail for a clear reason.** Most of what the evaluation gets wrong is wrong for every leaf of a search at once: 76% one ply out and 67% two plies out, over 834 leaves. An error shared by every leaf does not change which move looks best.
What is left barely follows the square the last piece landed on (correlation 0.14 to 0.16).

## 4. Checked and not worth testing

- **Playing out the top moves quickly and counting who comes out ahead.** Two games from one board end about 1,000 points apart, and eight times the thinking time improves a move by only 30 to 50. Telling two moves apart would take hundreds of games.
- **Thinking on the opponent's time.** It breaks the compute limit.
- **A speed hunt.** Compiler flags, profile-guided builds, memory and network arithmetic have all been done. See [engine speed](../../research/engine-speed.md).
- **Trading when ahead, avoiding draws when ahead, credit for double threats, and a learned leaf correction.** All were tried before and lost or did nothing.

## What I would do next

1. **Enter one agent with a book next to its parent.** `examples/build_opening_book.rs` makes the agent. Give it the parent, ten seconds a move, ten moves, and two or three leaders as opponents. Play the pair from the standard start, because the book does nothing
   in shuffled ones.
2. **Decide whether a book is fair.** It spends no time during the game, but hours can go into it beforehand. If the tournament should measure play from scratch, start more games from shuffled positions instead. That also stops games from repeating.
3. **Ambitious: grow the book from the tournament itself.** After each round, give a minute to every early position where an agent's score later fell. The book would then learn from losses. This needs a place to run between rounds and a rule for which agents share it.
4. **Use judged moves to screen search settings before playing games.** Judging 240 positions took four minutes and separates about 7 points a move. By the table above, eight times the time is worth 30 to 50. A 100-game match takes 40 minutes for a similar answer.
   It cannot judge a change to the evaluation, because the judge uses the same one.

## Limits

- At 300 ms our agents reach about depth 3.4 here. The tournament reaches about 5. Two earlier gains at this speed disappeared with more time.
- 30 pairs can only see a change of about 4 points in 100. "No gain" means no large gain.
- Unfinished games are scored by the leader's estimated winning chance, with a spare royal worth 500 points.
- The judge is the same agent with more time. It cannot see mistakes that it shares.
- I stopped several matches before their planned length after seeing the score. Those scores are marked by their number of pairs.

## Reproduce

`python3 tables.py` prints the tables from [`results/`](results), or name a section such as `python3 tables.py choices`. It needs numpy and pandas.
[`lab.patch`](lab.patch) holds the switches and the programs that played the games, against `e6ca14a`. It never belongs in a tournament build.
[`lab.py`](lab.py) writes the agents, games and job lists those programs read. To make an agent with a book, use the example in the main code:

```sh
cargo run --release --example build_opening_book -- PARENT/model.json OUT/model.json 10000 10 8 1000 LEADER1/model.json LEADER2/model.json
```

| File | One row is |
|---|---|
| `matches.csv` | a game. `slot` and `ply` give the recorded start, `slot` alone is the seed of a shuffled start |
| `choices.csv` | a position and setting, with the move chosen and the four-second score of that move |
| `leaves.csv` | a sampled leaf, searched again on its own for one and two plies |
| `book_lines.csv` | a book game, how many of side A's moves came from the store, and its first 30 plies |
| `continuations.bin.xz` | a board on the way through a continuation. Unpack it with `xz -dk` and read it with [`fit_table.py`](fit_table.py), which also writes the refitted tables |
| `jobs.jsonl.xz` | a game to play, with its run and switches |
| `book.tsv` | a line from the standard position and the move the book plays there |
