# What are pieces worth once a side is on its last royal?

1 January 2027 · Offline study at `5232c90` · Follows [Where is the larger gain in royal play?](../royal_gains_20270101/README.md)

**Only the Chariot Soldier is clearly mispriced, and the 200-point price we already have gets all the gain I could find.**
Replays with the piece removed put a Chariot Soldier at 538 ± 127 points once a side is on its last royal. The table says 94.5.

**Better late prices did not win more games.** Two sets of measured values scored 51.3% ± 3.7 and 50.4% ± 4.0 against the agent with
the 200-point price. All errors are standard errors.

## Recommendations

1. **Keep the Chariot Soldier price at 200 points, without the Shitennou part** when the agent has ready promotions. The
   study of combined agents found that the Shitennou part cancels the gain there.
2. **Stop tuning piece prices for royal play.** Three attempts on top of the Chariot Soldier price have now come out even.
3. **Do not try to make agents cling to the first spare royal.** They could hold it more often, but
   [doing so showed no gain](#holding-the-first-spare-royal).

## What a piece is worth when you take it away

Recorded games can mislead, because the side that still has a piece may be winning for other reasons. So I took positions from 270 recorded games,
removed one piece, and let the same agent play both sides of the original and the changed position. The drop in the owner's score is what the piece was worth.

One side or both were on the last royal, no Shitennou faced it, and the lead was under 2,500 points. On average, 1,000 points of price were worth 18.9 games in 100.

| Removed | Positions | Our price | Games lost in 100 | Measured value |
|---|---:|---:|---:|---:|
| **Chariot Soldier** | 228 | 94.5 | 10.2 ± 2.4 | **538 ± 127** |
| Great General | 161 | 855 | 17.1 ± 3.0 | 906 ± 160 |
| Tengu | 194 | 461 | 5.5 ± 2.6 | 292 ± 137 |
| Free King | 87 | 691 | 5.1 ± 3.5 | 270 ± 185 |
| Hook Mover | 73 | 1,624 | 18.4 ± 4.8 | 977 ± 256 |
| Peacock | 51 | 402 | 11.4 ± 5.5 | 602 ± 290 |
| Flying Crocodile | 40 | 498 | 9.3 ± 5.7 | 493 ± 304 |
| Vice General | 22 | 577 | 11.3 ± 5.6 | 597 ± 296 |

The Hook Mover and the Free King look about two standard errors too dear. With eight pieces in the table, that is weak evidence.

**The Chariot Soldier's value depends on the enemy's royals:**

| Owner's royals | Enemy's royals | Positions | Games lost in 100 |
|---:|---:|---:|---:|
| 2 | 1 | 82 | 14.3 ± 4.2 |
| 1 | 1 | 46 | 12.5 ± 5.7 |
| 1 | 2 | 100 | 5.7 ± 3.3 |
| 2 | 2 | 140 | 1.9 ± 3.4 |

The last row comes from a separate set of 150 positions where both sides still had two royals. In those, removing a Crown Prince cost **19.8 ± 3.1** games in 100.

## The matches

Both sides have ready captures, ready promotions and Shitennou mates. The opponent also has the 200-point Chariot Soldier price. Each match is 50 starts from both sides at 100 ms.

| Late values, added to the piece table | Score | Last royals taken / lost |
|---|---:|---:|
| Chariot Soldier +500 against a last royal, and +200 when its owner is on its last | 51.3% ± 3.7 | 28 / 23 |
| The same, with Hook Mover −350, Tengu −180 or −120, and Free King −100, each for either side's last royal | 50.4% ± 4.0 | 30 / 26 |

The second set blends the replays with a fit to recorded games. Separate late values lowered the log loss on 79 holdout games from 0.304 to 0.284,
so they do predict results better. That did not turn into wins.

## Holding the first spare royal

Losing the spare costs about 20 games in 100, so I checked whether agents lose it by surprise. I took 118 recorded games where one side
lost its spare first, and searched the loser's last turns for 700 ms with the 200-point agent and with a copy that values the spare 3,000 points higher.
I call the royal holdable when that copy saw no loss within its search.

| Plies before the capture | Holdable | The usual agent plays another move | Median cost of holding there |
|---:|---:|---:|---:|
| 1 | 50 of 118 | 21 | 395 |
| 3 | 61 of 118 | 18 | 98 |
| 9 | 78 of 118 | 13 | 48 |

So on the last turn 68 of the 118 could not be saved, and in 29 more the usual agent's own move already saves it. I played out both choices wherever they differed
one or three plies before. **Holding the royal scored 43.3% and letting it go 42.6%, a difference of 0.6 ± 4.9 games in 100** over 220 games from 29 recorded games.

That fits with pricing the spare higher not helping. The royal is worth a lot, but where it can still be saved, saving it seems to cost about as much.
The error is wide: a gain or loss of up to 10 games in 100 in these positions would fit too.

## Limits

- **Speed.** The replays ran at 40 ms a move, so they measure pieces in quick play.
- **Small gains stay hidden.** These matches could miss a gain of about 50 Elo.
- **Unfinished games** go to the side ahead on material, with 500 points for a spare royal. That pulls the measured values towards our prices, and raises the cost of losing a Crown Prince.
- **Removing a piece** can also open a line or leave something undefended.

## Reproduce

`python3 benchmarks/royal_values_20270101/tables.py` rebuilds the numbers. It needs numpy and pandas.

- `removals.jsonl.xz`: one row per replay. `slot` and `turn` give the position, `removed` the piece and its owner, and `royals` each side's royals, Black first.
- `spare_choices.jsonl.xz`: both agents' move, score and depth before each loss. `spare_replays.jsonl.xz`: both choices played out at 40 to 60 ms.
- `matches.jsonl.xz`: one row per game, in the same format as [the earlier matches](../royal_gains_20270101/README.md#reproduce).

To play them, apply `lab.patch` to `5232c90` and build with `cargo build --profile lab --bin royal_lab`. An agent's `weights.late` lists pieces with their
added points against a last royal, on its owner's last royal, and while the enemy has a spare. `weights.lab.spare` prices the spare royal.
