# Give slow pieces credit for walking to promotion

Scratch study · 26 December 2026

Update, 27 December — [v10 and v8x5](../deploy/v10_agents.py) now include
variants of this idea. See [early tournament observations](strategic-discovery.md#what-the-fire-generals-showed).
The results and proposed tests below describe the original scratch study.

Some of the cheapest pieces promote into the most valuable ones. They move one to
three squares at a time and need 7 to 24 moves to reach the promotion zone. A
three- or four-ply search cannot see that far, and `BROAD1` scores a piece almost the same wherever it
stands. So they stay at home for the whole game.

| Piece | Price | Becomes | Price | Rank steps to the zone | Moves needed at full stride |
|---|---:|---|---:|---:|---:|
| Poisonous Serpent (2) | 6 | Hook Mover | 1,624 | 20 | 10 |
| Fire General (2) | 4 | Great General | 855 | 20 | 7 |
| Water General (2) | 4 | Vice General | 577 | 20 | 7 |
| Old Kite (2) | 6 | Tengu | 461 | 23 | 12 |
| Drunken Elephant (1) | 10 | Crown Prince, a second royal | 235 | 24 | 24 |
| Western Barbarian (1) | 5 | Lion Dog | 132 | 19 | 10 |
| Fierce Eagle (2) | 7 | Flying Eagle | 123 | 20 | 10 |

In [240 recent tournament games](../benchmarks/search_review_20261224/corpus/README.md), sampled every
100 plies, none of the 476 sides ever had a promoted Serpent, Fire General or Old
Kite, and three had a promoted Water General. No sampled Serpent had
walked more than 6 ranks, and no Fire General more than 9. At ply 600 a side still
had about 4,500 points of promotion gain waiting ([counts](../benchmarks/after_the_cap_20261226/evidence/walkers-in-tournament-games.csv)).

## What happened when one side walked

Both sides ran the same scratch search with the 30-move quiet cap. Only the term
below differed. Starts were mirrored. Games ran to the end, or until one side led by
5,000 points of material or 1,500 plies had passed.

| Credit, side A | Side B | Start positions | Time a move | Games | A's score (95% range) |
|---|---|---|---:|---:|---:|
| 40% of the gain | None | Plies 100 to 500, near-even score | 50 ms | 96 | 69.8% (61.8–77.8) |
| 40% | None | Plies 21 to 60 | 50 ms | 96 | 70.8% (62.1–79.5) |
| 40% | None | Plies 21 to 60 | 200 ms | 48 | 60.4% (50.2–70.6) |
| 40% | None | Plies 21 to 60 | 400 ms | 96 | 58.3% (50.5–66.1) |
| 100% | 40% | Plies 100 to 500, near-even score | 50 ms | 96 | 50.0% (42.7–57.3) |

The gain shrinks with more time. The two 50 ms matches average 70.3% ± 5.9, and the 200 and
400 ms matches 59.0% (53.0 to 65.4) over 144 games. Expect a 1+1 gain nearer 59%. Every game is
in [matches.csv](../benchmarks/after_the_cap_20261226/evidence/matches.csv).

In the first match the walking side promoted 42% of the Serpents, 40% of the Fire
Generals and 42% of the Water Generals it had at the start. The other side
promoted none.

## The term

For every unpromoted piece in the table, add

```
credit × promotion gain × clamp((rank − home rank) / (25 − home rank), 0, 1)
```

- `rank` counts from the piece's own back rank, starting at 0. The zone starts at 25.
- `home rank` is where the piece starts the game.
- `promotion gain` is the price after promotion minus the price before. Use 80 for
  a promoted Free King, as `PROMOTED_FREE_KING_VALUE` does. That is why the Flying Horse is not
  in the table.
- `credit` was 0.4. A credit of 1.0 did no better.
- A piece is in the table if it can move at most three squares forward and gains
  at least 100 points. The scratch version derived this from the movement
  configuration rather than from a list of names.

[`EvalInc`](../src/eval.rs) already updates material by piece as moves are made and unmade, so
a third running sum next to `mat` avoids scanning the board. The scratch version
scanned it at every evaluation and still won.

Keep it out of `material_piece_value`. Exchange estimates and capture ordering use that price, and
nobody has tested them with the credit included.

## How to test it

Make it an opt-in weight, off by default, on the three quiet-cap parents and
their QC30 versions. Compare each with its parent at equal time. A strength test
needs full games: the median first promotion came 127 to 188 plies after the start.
If it becomes a default, it changes evaluation and needs a `logic` entry in the
[history manifest](../models/history/manifest.json).

## Watch for

- **Bounds that assume a quiet move changes little.** One step can now add up to
  65 points. A static margin of 16 at the last ply will skip such moves. The matches
  above ran with that margin and still gained.
- **Capture bounds.** Capturing an advanced walker gains more than its price.
  The capture bound in the [follow-up study](../benchmarks/after_the_cap_20261226/README.md) was switched off for
  these matches because of this.
- **Opponents that walk too.** The gain comes partly from opponents that ignore the
  plan. Between two walkers it cancels, but the side that does not walk falls
  behind.

## Prior art

HaChu, a Chu Shogi program ([package source](http://archive.ubuntu.com/ubuntu/pool/universe/h/hachu/)), gives light slow pieces a bonus that grows with
each rank until the promotion zone. A comment on chessvariants.org
([57687](https://chessvariants.org/index/listcomments.php?id=57687) or [57706](https://chessvariants.org/index/listcomments.php?id=57706)) describes adding the promotion gain times the estimated
chance of promoting, 20% to 90% for short-range pieces depending on their distance and 90% for
sliders. The site was blocked, so I only saw a search extract.

## Next questions

- Should longer-range pieces with a large promotion gain get the same credit? The
  Chariot Soldier (94, becomes a Shitennou at 600) is the obvious one. Agents already promote it often.
- Should the credit depend on whether the path ahead is guarded?
- Can a network learn this? Not from the current games, which contain almost no
  walks. Games between walking agents would supply the examples.
