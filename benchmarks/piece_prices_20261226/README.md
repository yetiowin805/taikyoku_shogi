# What the pieces are worth, measured by self-play

26–27 December 2026 · Scratch experiments, no engine changes

Recorded games cannot settle what a piece is worth, because a side that gives one
up usually got something for it. So I took positions from tournament games, removed
pieces at random from both sides, and played them out with `BROAD1` on both
sides: 3,746 games at 15 ms a move, then 400 of the same starts at 100 ms.

**At 100 ms the current price table holds, with two exceptions: the spare Prince and the Great
General.** At 15 ms it had looked badly wrong, with the Hook Mover far too cheap. That came from the
shallow search, not from the table. The exceptions come from direct tests:

- The Prince balances about 900 points of middling pieces against a price of 235, both at 50 ms and at 200 ms.
- The Great General (855) balances about 1,700 points of middling pieces at 100 ms. At 400 ms it is still
  clearly worth more than its price. **An agent that doubles its price scored 57.9% ± 4.6** over 240 games
  at 100 and 200 ms.

## Results

| | 15 ms a move | 100 ms a move |
|---|---:|---:|
| Average depth completed | 1.5 plies | 2.7 plies |
| [Hook Mover, as a multiple of its price](#1-prices-at-two-speeds) | 1.77 ± 0.23 | **1.01 ± 0.48** |
| [Spare King, as a multiple of its price](#1-prices-at-two-speeds) | 3.51 ± 0.49 | **1.79 ± 1.29** |
| [Prediction error of a table fitted at 15 ms, minus the current table's](#1-prices-at-two-speeds) | −0.038 ± 0.022 | **+0.003 ± 0.014** |
| [Score without a Hook Mover, against a side without range-capturers of equal price](#2-one-exchange-tested-directly) | 29.5% ± 5.4 | **46.4% ± 6.5** |
| [Score without the Great General, against a side without middling pieces of equal price](#the-great-general) | – | **27.8% ± 7.0** (36.2% ± 9.8 at 400 ms) |
| [`BROAD1` with the Great General's price doubled, against `BROAD1`](#the-great-general) | – | **56.2% ± 6.7** (59.6% ± 6.5 at 200 ms) |
| [Share of the result decided by a level position itself](#4-level-positions-have-no-lasting-favourite-at-100-ms) | 26% (15 to 36) | **2% (−9 to 13)** |

All ranges are 95% intervals. "The current table" is `BROAD1`'s. Both sides used the
30-move quiet cap from the [search directions report](../search_directions_20261225/README.md),
in an instrumented scratch copy of the engine based on `d082f9e`. In half of the
randomised games, chosen at random, both sides also credited slow pieces for walking to promotion.

## What to do with this

1. **Start v10 from the current prices, and treat the spare royal separately.** Apart from the Great
   General, nothing here justifies moving a major by a large factor. The Hook Mover
   [may be somewhat too dear](#the-hook-mover-against-middling-pieces) early in the game, which needs a second test. The spare Prince is underpriced, but
   [raising its price by 750 won nothing](../after_the_cap_20261226/README.md#2-the-spare-royal-is-worth-much-more-than-its-price),
   so try a smaller increase.
2. **Ready to build: price the Great General at about 1,700 instead of 855.** This is the only price change here that
   won games: [57.9% ± 4.6](#the-great-general) over 240 games at two speeds. It changes one number,
   `weights.piece.GreatGeneral` in the agent file. v9 Density and Phase went the other way, to 737 and 808.
3. **Measure prices at 100 ms or more, and repeat any finding at a second speed.** At
   15 ms the search finishes one or two plies, and its three main findings did not hold at 100 ms.
4. **Do not label training positions with very fast replays.** They mostly measure
   what a one-ply search does with the position.
5. **Before an agent enters, check that losing a piece never raises its own score.** An evaluation
   term that looked reasonable [failed this check and lost badly](#trading-when-ahead). The check takes a couple of minutes.

## 1. Prices at two speeds

Each start is a position from ply 12 to 310 of a recorded game. I removed a random share of
each side's royals, majors and smaller pieces, promoted some at random, and kept
the start if the two sides were within 900 points at current prices and neither could win much at once. Because I chose
the differences at random, they cannot be a side effect of better play earlier in the game.

The table shows the price that best explains the results, as a multiple of today's price.

| Pieces (current price) | 15 ms, 3,746 games | 100 ms, 400 games | Change |
|---|---:|---:|---:|
| Hook Mover (1,624) | 1.77 ± 0.23 | 1.01 ± 0.48 | **−0.76 ± 0.53** |
| Great General (855) | 1.29 ± 0.24 | 1.71 ± 0.57 | +0.42 ± 0.62 |
| Free King (691) | 1.01 ± 0.27 | 1.05 ± 0.64 | +0.04 ± 0.69 |
| Shitennou (600) | 0.45 ± 0.45 | 1.28 ± 0.96 | +0.83 ± 1.06 |
| Spare King (420) | 3.51 ± 0.49 | 1.79 ± 1.29 | **−1.73 ± 1.38** |
| Spare Prince (235) | 4.46 ± 1.00 | 1.82 ± 2.59 | −2.65 ± 2.77 |
| Capricorn, Tengu, Peacock | 1.24 ± 0.25 | 0.78 ± 0.58 | −0.46 ± 0.64 |
| Five range-capturers | 0.50 ± 0.26 | 0.77 ± 0.60 | +0.27 ± 0.66 |
| Priced 100 to 300 | 0.51 ± 0.48 | 0.46 ± 1.00 | −0.05 ± 1.11 |
| Priced 60 to 100 | 0.66 ± 0.44 | 1.06 ± 0.96 | +0.40 ± 1.06 |
| Priced 30 to 60 | 0.96 ± 0.33 | 1.15 ± 0.75 | +0.19 ± 0.82 |
| Priced 15 to 30 | 1.06 ± 0.62 | 1.21 ± 1.06 | +0.16 ± 1.23 |
| Priced under 15 | 2.35 ± 0.93 | 0.93 ± 1.25 | −1.42 ± 1.56 |

The range-capturers are the Vice, Flying and Bishop Generals, the Fierce Dragon and the Flying Crocodile.
The fit starts from today's prices and moves away only as far as the games
require (assumed spread 0.7, or 2.5 for the royals). With almost no such
assumption, the Hook Mover comes out at 1.82 ± 0.26 and 1.11 ± 0.71.

**Whole tables tell the same story.** I scored each table by how well it predicts the 400
results at 100 ms. The figures are log loss minus the current table's, so negative is better.

| Table | 15 ms, 3,746 games | 100 ms, 400 games |
|---|---:|---:|
| Fitted to the 15 ms games | −0.047 ± 0.009 | +0.003 ± 0.014 |
| v9 Density | +0.009 ± 0.003 | −0.005 ± 0.011 |
| v9 Phase | −0.001 ± 0.001 | −0.003 ± 0.003 |
| Seed (`models/ab-seed.json`) | +0.004 ± 0.004 | +0.012 ± 0.014 |

At 100 ms none of them differs clearly from the current table.

**The ply limit did not cause this.** Games stopped at 1,500 plies, or when a side led by 5,000 points for
eight plies. In games that ended with the capture of the last royal, the Hook Mover still came out at
1.88 ± 0.27 at 15 ms (2,827 games) and 0.96 ± 0.51 at 100 ms (335 games).

**What a tighter answer would cost.** A 100 ms game took 51 seconds on one core. About 3,200
games, or 11 hours on four cores, would bring the Hook Mover's range down to about ± 0.25.
The spare Prince and the cheapest pieces would need several times more.

## 2. One exchange, tested directly

One side starts without its Hook Mover. The other starts without about five range-capturers that cost the
same in total. Each start is played twice with the sides swapped.

| Board | 15 ms | 100 ms |
|---|---:|---:|
| Full, about 758 pieces | 49.3% ± 8.4 (70 games) | 55.7% ± 8.8 (70) |
| Half the pieces removed, about 381 left | 29.5% ± 5.4 (210) | 46.4% ± 6.5 (210) |

The figures are the scores of the side without the Hook Mover. An even score means the current
prices are right for this exchange. On the thinner boards, more search
improved that side's score by 16.9 points (± 8.4). Two separate sets of random boards agreed: 29.3% and
30.0% at 15 ms, then 45.7% and 47.9% at 100 ms.

On full boards at 15 ms, 55 of the 70 games reached the ply limit, so that figure says little.

**Why depth matters here.** I logged captures in 70 games at each speed.

| | 15 ms | 100 ms |
|---|---:|---:|
| Points captured by the Hook Mover | 2,256 ± 340 | 1,817 ± 347 |
| Games where it survives to the end | 70% | 40% |
| Points captured by the other side's range-capturers | 850 ± 145 | 1,113 ± 150 |

The Hook Mover is lost more often when the opponent looks further ahead. My reading is that
a one-ply search leaves pieces where the Hook Mover can take them and
rarely sees a way to trap it. I did not test that reading separately.

### The Hook Mover against middling pieces

I also played the Hook Mover (1,624 points) against about 31 pieces priced 30 to 300 (1,601 points), from 35 positions at plies
30 to 60 with about 719 pieces left, at 100 ms. **The side without the Hook Mover scored 65.7% ± 11.4** over 70 games.
Early in the game it may therefore be too dear, not too cheap. From later positions, 14 starts scored
50.0% ± 18.5, which says little. I did not repeat this at a second speed or play a match with a lower price.

### The Great General

The fit in section 1 puts the Great General at 1.71 ± 0.57 times its price at 100 ms, but it is one of 13
groups, so that could be chance. I tested it directly on ordinary boards: up to 80 positions from plies 50 to 275 of recorded
games, each played twice, about 650 pieces left. Middling pieces are those priced 30 to 300, small ones under 30.

| One side starts without | The other starts without | Time a move | Depth completed | Games | Score of the first side |
|---|---|---:|---:|---:|---:|
| Great General (855) | 17 middling pieces (853) | 100 ms | 2.7 | 160 | **27.8% ± 7.0** |
| Great General (855) | the same, from 40 of the same positions | 400 ms | 4.1 | 80 | **36.2% ± 9.8** |
| Great General (855) | 33 middling pieces (1,685) | 100 ms | 3.0 | 120 | 47.9% ± 9.3 |
| Free King (691) | 14 middling pieces (694) | 100 ms | 2.6 | 96 | 39.6% ± 9.3 |
| 12 middling pieces (602) | 56 small pieces (592) | 100 ms | 2.8 | 96 | 47.4% ± 8.9 |

**The Great General is worth clearly more than its price at both speeds.** At 100 ms it balances
about 1,700 points of middling pieces. If points count for as much at 400 ms, the figure there is about 1,400
(1,000 to 1,850). From the 40 shared positions, the score at 400 ms was 13.1 points higher
(± 14.3), so the gap may shrink further with more search.

**Middling pieces are not the reason.** They hold their price against small pieces. The Free King may be
too cheap as well, but less so. The result for the Great General was the same early and late:

| Position taken from | Start positions | Score without the Great General, 100 ms |
|---|---:|---:|
| Ply 50 or 75 | 49 | 29.1% ± 9.6 |
| Ply 100 to 150 | 23 | 29.3% ± 11.8 |
| Ply 175 to 275 | 8 | 15.6% ± 15.9 |

I then played `BROAD1` with changed prices against `BROAD1` from the same positions, with no pieces removed.

| Change | Time a move | Games | Score with the change |
|---|---:|---:|---:|
| Great General priced 1,710 | 100 ms | 120 | 56.2% ± 6.7 |
| Great General priced 1,710 | 200 ms | 120 | **59.6% ± 6.5** |
| Every price from 30 to 300 halved | 100 ms | 120 | 46.7% ± 7.9 |

**The dearer Great General won at both speeds**, 57.9% ± 4.6 together (240 games from the same 60 positions). The side with
the new price still had a Great General at the end of 61% of the games at 100 ms and 70% at 200 ms, against
22% and 21% for its opponent. I tried only one new price, so a better one may exist.

These games start at plies 50 to 275 with a Great General on both sides. In a full game one may
already be gone by then, so the gain from the opening could differ.

**Raising a price to the measured value does not always win games.** The Prince balances 900 points, but raising its
price by 750 [won nothing](../after_the_cap_20261226/README.md#2-the-spare-royal-is-worth-much-more-than-its-price). Use
handicap games to find candidates, then play a match for each new price.

## 3. The spare Prince

The [earlier study](../after_the_cap_20261226/README.md#2-the-spare-royal-is-worth-much-more-than-its-price)
put the spare Prince at about 900 points, against a price of 235, from games at 50 ms. I played the
same starts again at 200 ms, to see whether this was another effect of shallow search. It was not.

| Board | Time a move | Depth completed | The other side starts without | Games | Score of the side without its Prince |
|---|---:|---:|---|---:|---:|
| Ordinary, about 620 pieces | 50 ms | 2.5 | 18 middling pieces worth 898 | 96 | 49.0% ± 9.2 |
| The same starts | 200 ms | 3.3 | the same pieces | 96 | 49.0% ± 8.2 |
| Half the pieces removed, about 376 left | 15 ms | 1.0 | middling pieces worth 798 | 140 | 54.3% ± 8.5 |
| The same starts | 100 ms | 2.8 | the same pieces | 140 | 60.0% ± 7.1 |
| The ordinary starts with half the pieces removed, about 328 left | 100 ms | 3.0 | middling pieces worth 894 | 96 | 65.6% ± 8.8 |

An even score means that the Prince is worth what the other side gave up. **On ordinary
boards that is about 900 points at both speeds.**

**With half of the pieces gone, the Prince is worth less.** The last row uses the 48 starting positions of
the first two rows. Thinning them raised the score of the side without its Prince by 16.7 points (± 10.4). At the lead
values in [section 5](#5-a-lead-is-worth-more-on-an-emptier-board), the thinned tests put
the Prince at very roughly 400 to 550 points there. The randomised games in section 1 also had thinned boards,
and their estimate, 1.82 times 235, is 428 points with a wide range.

A likely reason is that middling pieces have more open lines on a thinner board, so each is worth more
beside a royal. I did not test that. Boards thinned at random never occur in play, and real
endgames may differ.

## 4. Level positions have no lasting favourite at 100 ms

If the evaluator misses a lasting advantage, repeated games from the same position
should keep favouring the same side. I took 62 positions from recorded games, within
900 points, and replayed each eight times at 15 ms and four times at 100 ms.

| | 15 ms | 100 ms |
|---|---:|---:|
| Games | 481 | 248 |
| Share of the result decided by the position | 26% (15 to 36) | 2% (−9 to 13) |
| The same, only games that ended with the last royal's capture | 35% (14 to 54) | −3% (−17 to 11) |

At 15 ms material explained only a sixth of what repeated. I took the rest for a large advantage that the evaluator
could not see. At 100 ms there is nothing left to explain. The 26 positions that strongly favoured
one side at 15 ms scored 60.6% ± 10.8 for that side at 100 ms, so a small tendency may remain.

The fast replays did not predict the recorded 1+1 results of the same games either
(correlation −0.05, range −0.32 to 0.23).

**What this means for training.** Between equal agents, the result of one game says very
little about an early level position. At the top of the range (13%), a perfect evaluator would
correlate 0.36 with single results. At the central estimate it would correlate 0.14. A fit on such
positions needs thousands of games to learn anything beyond material. Later or
less level positions carry more information per game.

## 5. A lead is worth more on an emptier board

This one does hold at tournament speed. In 247 recorded 1+1 games, sampled every 50
plies and with the rating difference taken into account:

| Pieces on the board | Games | Value of a 1,000-point lead (log-odds) | Win chance from a 1,000-point lead |
|---|---:|---:|---:|
| 650 or more | 161 | 0.33 (−0.10 to 0.81) | 58% |
| 550 to 650 | 230 | 0.58 (0.31 to 0.95) | 64% |
| 450 to 550 | 229 | 1.05 (0.78 to 1.41) | 74% |
| 350 to 450 | 209 | 1.11 (0.73 to 1.69) | 75% |
| Under 350 | 172 | 1.61 (1.19 to 2.17) | 83% |

The value of a lead grows roughly in proportion to one over the number of pieces. The 15 ms games gave the same
pattern. Fewer pieces also means a later stage of the game, and these data cannot separate the two.

### Trading when ahead

If the cause is the number of pieces, the side ahead should prefer even trades and the side behind should
avoid them. The effect on one trade is small: with a 1,000-point lead and 480 pieces, removing one
piece from each side is worth about 4 points.

**Crediting it did not help.** I gave one side an evaluation term for this, at five times the measured strength so that a
match could show an effect. Both versions played 96 games at 100 ms against `BROAD1` without it, from the same 48 positions at plies
100 to 500.

| The lead grows with | Score with the term |
|---|---:|
| Every piece that leaves the board | **24.0% ± 6.7** |
| Pieces the leader captures | 46.4% ± 9.5 |

The first version had a flaw: it also rewards the leader for losing its own small pieces. That side captured 97
pieces a game and lost 119. I checked 726 recorded positions by removing each own piece in turn, 220,274 removals in all:

| Term | Own piece kinds priced under 15 whose loss raises the score, at a lead of 500 to 1,500 | At a lead of 1,500 to 3,000 |
|---|---:|---:|
| First version, five times the strength | 71% | 100% |
| First version, measured strength | 5% | 27% |

The current evaluators pass the same check: none of the removals raised the score of `BROAD1` or v9 Phase, and three raised v9
Density's. In an earlier check, `MatchHi` gave the Bishop General a negative value in
[915 of 3,730 positions](https://github.com/yetiowin805/taikyoku_shogi/pull/316).

The second version removes the flaw and gains nothing measurable. At the true strength the effect would be a fifth
as large, so I would not build this.

## 6. Smaller findings

- **Removing pieces at random gave the same prices as the differences already in the recorded games**
  (Hook Mover 1.83 against 1.80, no group clearly different), when both were played out at 15 ms.
  That argues against hidden compensation as the main reason why fitted prices fail to
  transfer. Depth of play is the better suspect.
- **Mobility on its own is a poor price.** The Hook Mover reaches about 20 squares with 600 or more pieces on the board and
  168 with 200 to 400. The range-capturers go from about 30 to 34–61. Prices derived from mobility
  alone predicted results barely better than counting royals.
- **Placement, 15 ms only.** In 1,903 games with rearranged pieces, only the depth of the royals mattered: about
  145 points lost for every rank forward. Centre, edge and forward placement showed nothing larger than about
  250 points. I would not act on this before repeating it at 100 ms.
- **Having the move** was worth 92 ± 230 points at 15 ms, so I cannot say whether a flat bonus would help.

## What other people do

I read search extracts for these, not the full pages.

- H. G. Muller prices chess-variant pieces with matches between armies that differ by a few pieces
  ([one comment](https://www.chessvariants.org/index/listcomments.php?id=20006),
  [another](https://chessvariants.org/index/listcomments.php?id=19686)). The mirrored handicap games here follow that method.
- [Tomašev and others](https://arxiv.org/pdf/2009.04374) fit piece values for chess variants from
  self-play by a strong engine.
- [Pav](https://arxiv.org/html/2509.04691v2) uses randomised positions to stop earlier play from biasing chess piece values.
- Chess engines blend [middlegame and endgame values](https://en.wikipedia.org/wiki/Chess_piece_relative_value), which allows a
  piece's price to change as the board empties.

I found no earlier work that prices many pieces at once from randomised handicaps, and none
that compares prices across search depths for a game this large.

## Limits

- One agent, `BROAD1`, played both sides. Agents that use pieces differently could
  give different prices.
- 1+1 games allow about a second a move. I stopped at 100 ms, so a further shift
  between 100 ms and a second is possible.
- The doubled Great General price and the walking credit have not been tested together.
- The ranges at 100 ms are wide. They rule out a Hook Mover worth 1.5 times its price, and not much
  more. For pieces under 300 points they rule out almost nothing.
- Randomly thinned armies are not positions that play would reach.

## Evidence

- [randomised-games.csv](evidence/randomised-games.csv): every randomised game at both speeds, with the piece differences
- [family-prices.csv](evidence/family-prices.csv): the fitted prices in section 1
- [handicap-games.csv](evidence/handicap-games.csv): every handicap game in sections 2 and 3
- [matches.csv](evidence/matches.csv): the matches on changed prices and on trading when ahead
- [repeated-positions.csv](evidence/repeated-positions.csv): the replays of recorded positions
- [recorded-games-by-ply.csv](evidence/recorded-games-by-ply.csv): pieces, material lead and result of the recorded games
- [mobility.csv](evidence/mobility.csv): average destinations and captures by number of pieces
