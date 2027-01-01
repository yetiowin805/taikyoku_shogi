# After the quiet cap: what else could help

26 December 2026 · Scratch experiments, no engine changes

The [search directions report](../search_directions_20261225/README.md) ended with one change
ready to build: search about 30 quiet moves per list below the root instead of all
of them. Tournament agents are [now testing it](../../research/selective-search.md). This
study assumes that the cap works, and asks what to try next.

## Results

| | Direction | Result | Suggested next step |
|---|---|---|---|
| 1 | [Credit slow pieces for walking to promotion](#1-walk-slow-pieces-to-promotion) | **59% (53 to 65) over 144 full games at 200 and 400 ms**, 70.3% ± 5.9 over 192 at 50 ms | Build it first ([build note](../../research/promotion-walks.md)) |
| 2 | [A cheaper last ply under the cap](#4-a-cheaper-last-ply) | 57.8% ± 6.0 over 64 games | Build it once the cap is confirmed |
| 3 | [Test prices with handicap games](#3-test-a-price-with-handicap-games-before-building-an-agent) | Confirmed one price error and rejected another | Use it to screen v10 prices |
| 4 | [Raise the price of the spare royal](#2-the-spare-royal-is-worth-much-more-than-its-price) | Worth about 900 points, priced 235. Raising it by 750 won nothing: 50.8% ± 9.5 | One agent with a smaller increase |
| 5 | [Run the network at 10%](#5-a-stronger-network-under-the-cap) | 57.0% ± 5.9 and 54.7% ± 5.1 in short games, 52.1% ± 10.2 in full ones | One agent |
| 6 | [Raise an alarm on repeated attacks](#6-repeated-attacks-on-the-last-royal) | Not too late at the third attack | Needs an idea for what to do on alarm |

Matches use `BROAD1` on both sides in an instrumented scratch copy of the engine
based on `d082f9e`, with mirrored starting positions from the
[240 recent games](../search_review_20261224/corpus/README.md). Ranges are 95% intervals over start pairs.
Most used 50 to 200 ms a move, some 400 ms, against about one second in 1+1 games.
Full games ran to the end, or until one side led by 5,000 points of material (3,000 for
the spare-royal price) or 1,500 plies had passed. The others stopped after 100 plies
and went to a side that was at least 700 points ahead.
Every match game is in [matches.csv](evidence/matches.csv).

## 1. Walk slow pieces to promotion

Poisonous Serpents, Fire Generals, Water Generals and Old Kites are priced at 4 to 6 points and become
pieces worth 461 to 1,624. The walk takes 7 to 12 moves. The search cannot see that far
and the evaluator gives no credit for getting closer, so tournament agents leave them at home.
I credited each with 40% of its promotion gain in proportion to the distance walked.

| Credit, side A | Side B | Start positions | Time a move | Games | A's score (95% range) |
|---|---|---|---:|---:|---:|
| 40% of the gain | None | Plies 100 to 500, near-even score | 50 ms | 96 | 69.8% (61.8–77.8) |
| 40% | None | Plies 21 to 60 | 50 ms | 96 | 70.8% (62.1–79.5) |
| 40% | None | Plies 21 to 60 | 200 ms | 48 | 60.4% (50.2–70.6) |
| 40% | None | Plies 21 to 60 | 400 ms | 96 | 58.3% (50.5–66.1) |
| 100% | 40% | Plies 100 to 500, near-even score | 50 ms | 96 | 50.0% (42.7–57.3) |

**The gain shrinks with more time but does not vanish.** The two 50 ms matches average
70.3% ± 5.9. The 200 and 400 ms matches average 59.0% (53.0 to 65.4). From the same 48 starts, 400 ms
scored 12.5 points less than 50 ms (± 10.5). Expect a 1+1 gain nearer 59% than 70%.

The pieces promoted about as often: 0.56 Serpents a game at 400 ms against 0.58 at 50 ms
from the same starts. In the first match, 42% of the Serpents and 40% of the Fire Generals got there. The promoted pieces
may simply be worth less against a deeper search, as the Hook Mover is
[between 15 and 100 ms](../piece_prices_20261226/README.md). I did not test that.

**Refitting prices could not have found this.** The recorded games contain almost no
such walks, so no fit or network trained on them can learn what an advanced
Serpent is worth. Other plans that no agent has ever tried would be invisible in
the same way.

The [build note](../../research/promotion-walks.md) has the exact term, where it goes in the
engine and what to watch for.

## 2. The spare royal is worth much more than its price

**What the games say.** In the 240 games I compared outcomes at equal evaluator score, at every
20th ply from ply 100. Being on the last royal while the opponent still has a spare
costs as much as another 764 points (380 to 1,160). Restricted to scores within 1,500, the estimate is 406 (99 to 765).
No side ever regained a spare: the Drunken Elephant would have to walk 24 ranks.

**What handicap games say.** A fit like that can mislead. The side that kept its
spare may simply have been playing better. So I removed pieces from balanced
positions and played them out. One side starts without its Prince. The other
starts without middling pieces (30 to 300 points each) adding up to a chosen
price. Both sides use the same agent.

| One side starts without | The other starts without | Time a move | Games | Score of the first side (95% range) |
|---|---|---:|---:|---:|
| Prince, priced 235 | 5 middling pieces worth 236 | 50 ms | 96 | 32.3% (25.5–39.1) |
| Prince, priced 235 | 18 middling pieces worth 898 | 50 ms | 96 | 49.0% (39.8–58.2) |
| Prince, priced 235 | The same, from the same starts | 200 ms | 96 | 49.0% (40.8–57.2) |
| 1 or 2 major pieces worth 837 | 78 small pieces worth 820 | 50 ms | 96 | 56.2% (48.3–64.1) |

The Prince balances about 900 points of middling pieces, so the spare royal is
worth nearly four times its price at the start of these games. That agrees
with the outcome fit: 235 plus 764 is 999, and 235 plus 406 is 641. It also holds
at 200 ms. On boards with half of the pieces removed at random the Prince is
[worth less](../piece_prices_20261226/README.md#3-the-spare-prince).

**Raising the price did not win games.** An agent that valued the spare 750 points
higher scored 50.8% ± 9.5 over 64 games at 100 ms. It did change its play: it still
had its spare at the end of 27 games, against 7 for its opponent. It seems to have
paid about as much as it gained. A smaller increase of 300 to 500 is worth one
tournament agent. This match could not have detected a gain under about 10 percentage points.

**The v9 fits could not have found this.** [`study.py`](../../training/v9/study.py) limits each royal
and major price to between 42% below and 60% above its Balanced value. The Prince
could reach 376 points at most.

## 3. Test a price with handicap games before building an agent

The same outcome fit made a second, larger claim. For equal price, small pieces
(under 30 points) predicted the result about three times as strongly as major
pieces (300 or more), and middling pieces about twice as strongly
([fits](evidence/outcome-slopes.csv)). That would make the majors badly overpriced. The fit predicts that a side
missing 850 points of majors should beat a side missing 850 points of small pieces about 77% of the time.

It scored 56.2% ± 7.9. The current prices are close to right for that exchange, and the fit
was mostly wrong.

So the outcome fit was right about the spare royal and wrong about the majors, and
nothing in the fit itself says which is which. This is the open question in
[material-outcomes.md](../../research/material-outcomes.md), and may explain why better-fitting v9 prices
did not clearly make better agents.

Handicap games answer the causal question directly. H. G. Muller has long
measured piece values for chess variants this way. In [comments on chessvariants.org](https://www.chessvariants.org/index/listcomments.php?id=20006) he
reports that the results depend little on the prices the engine itself uses. I only saw
search extracts, because the site was blocked. One comparison took 96 games and about 15 minutes on four cores.

**Run the test at two speeds.** At 15 ms a move, self-play put the
Hook Mover at 1.8 times its price. At 100 ms [that disappeared](../piece_prices_20261226/README.md#1-prices-at-two-speeds).

A practical routine for v10: fit prices as before, list the largest disagreements
with the current table, and run one handicap match for each. Keep a new price only
if both agree. Pieces that exist only after promotion, such as Capricorn and Shitennou, need a
different setup: swap the piece in instead of taking it off.

## 4. A cheaper last ply

With the cap on, the search plays far fewer quiet moves, so other costs now stand
out ([node costs](evidence/node-costs.csv), 60 positions, one second each):

- **Listing and sorting moves takes about 30% of the time**, up from about 14%. A node one ply
  from the leaves lists about 690 moves, sorts them and keeps about 50.
- **Those nodes produce 94 cutoffs for every 100 listings**, and 99% of the cutoffs come from a capture
  or promotion. The quiet moves were listed for nothing.
- Captures are now more than half of the moves played there.

Two changes address this:

1. List and try captures first. List quiet moves only if no capture caused a cutoff.
2. At one ply left, skip a capture if the score plus the exact material gain plus a
   margin of 16 still falls short. This works because `BROAD1` is almost pure material.
   It is off when the opponent is on its last royal.

At depth three on 30 positions, both changes together (plus the same margin for
quiet moves) took 74% of the time in total, 64% at the median, and chose the same move in 27
([fixed depth](evidence/fixed-depth.csv)). In a match at 400 ms they scored 57.8% ± 6.0 over 64
games against the cap alone, completing 0.3 plies more.

The first change alone is almost free of risk. It took 91% of the time in total and 80% at the
median. The second needs care if walking credit is added, because an advanced walker is worth more than its price.

## 5. A stronger network under the cap

The network's correction is scaled to 1%. My report suggested that larger scales fail
because the search picks the largest error among 650 moves, so a narrower search
might tolerate more of it. I compared 10% with 1% at 400 ms, calling unfinished games after 100 plies.

| Below the root | Score of 10% against 1% | Games |
|---|---:|---:|
| 30 quiet moves per list | 54.7% ± 5.1 | 64 |
| Every quiet move | 57.0% ± 5.9 | 64 |

In full games at 50 ms with the cap, 10% scored 52.1% ± 10.2 over 96 games.

**The cap made no visible difference** (2.3 points lower with it, ± 7.8), so this does not support my explanation.

**10% did better than 1% in both short matches.** In the tournament, 10% rated about 180 points
lower ([1,319 against 1,502](../search_review_20261224/corpus/README.md)), but those agents used the old material table.
Every v8 agent uses 1% or no network, so 10% has not been tried since the prices were refitted.
The full games show no clear gain, and no sign of the large loss seen with the old
prices. One 10% agent on a strong v8 parent would settle it. It needs no engine change.

## 6. Repeated attacks on the last royal

The earlier report found that a leader on its last royal is often attacked repeatedly, dozens of
plies before it loses. Is the game already lost by then?

I took every leader in the 240 games that was on its last royal, at least 400 points
ahead, and attacked for the third time within 40 plies. For each I chose
a leader with a similar score that had not been attacked for 120 plies
([both lists](evidence/repeated-attacks.csv)). I then replayed 40 positions from each group twice with equal agents at 50 ms.

| Leaders | Tournament score, all 65 | Replay score, 40 positions, 80 games | Drawn replays |
|---|---:|---:|---:|
| Third attack on the last royal | 63% | 65.0% ± 10.0 | 24 |
| Similar score, no recent attack | 81% | 70.0% ± 11.9 | 6 |

**It is not too late at the third attack.** Leaders who went on to lose in the tournament scored 54% in
the replays (12 positions). An alarm at that point could still save games.

**The main cost in the replays was draws.** They were four times as common after repeated attacks (21 and 5 were
real draws, the rest even games stopped at 1,500 plies), probably
because the attacker can keep repeating them. I did not check each draw. The two groups' scores do not differ
clearly (5 points, ± 15.6), and I did not test whether more thinking time for the leader helps
([replays](evidence/royal-attack-replays.csv)).

## What did not help

- **Using a partly finished iteration.** v8 and v9 agents spend 35% to 42% of their search time
  in iterations that never finish. Using the partial result with the cap on scored
  51.6% ± 7.3 over 64 games. In the tournament ratings, the three pairs that differ only
  in this feature (`PartialRoot`, without the cap) favour it by 70 ± 29 points, so it may still be worth a trial on top of a cap agent.
  Tested since on a policy agent: [no gain](../overlooked_ideas_20270101/README.md#3-forgotten-search-ideas).
- **Narrowing the root move list.** Late quiet root moves already cost little: 3% of root time
  at iteration three, though 43% at iteration four. I did not test it in a match.

## Limits

- Fast scratch matches. The walking and handicap games ran at 50 to 400 ms a move and completed about two to four plies.
- One agent, `BROAD1`, on both sides. Results against the wider field may differ.
- Handicap games start from artificial positions. Removing 78 small pieces at once
  opens lines that no real exchange would open.
- The capture bound and the walking credit were never tested together.

## Evidence

- [matches.csv](evidence/matches.csv): every game of the search and evaluation matches
- [handicap-games.csv](evidence/handicap-games.csv): every handicap game, with what each side was missing
- [walkers-in-tournament-games.csv](evidence/walkers-in-tournament-games.csv): slow pieces in the 240 games by ply
- [walking-promotions.csv](evidence/walking-promotions.csv): each promotion in the walking matches
- [outcome-slopes.csv](evidence/outcome-slopes.csv): outcome fits by price class
- [repeated-attacks.csv](evidence/repeated-attacks.csv): leaders attacked three times on the last royal, and matched controls
- [royal-attack-replays.csv](evidence/royal-attack-replays.csv): the replays of those positions
- [node-costs.csv](evidence/node-costs.csv), [one-second-searches.csv](evidence/one-second-searches.csv), [fixed-depth.csv](evidence/fixed-depth.csv): search costs
