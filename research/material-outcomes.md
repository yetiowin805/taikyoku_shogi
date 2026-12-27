# Which material values survive a change of playing style?

Open question for v10 · 25 December 2026 · Self-play results added 26 December

A model can learn that a missing Bishop General predicts victory because players
usually sacrifice it for a successful attack. Search can then give it away
without getting the attack. We want to know when a fitted price is useful for
**choosing a trade**.

## What self-play has shown so far

[Self-play with randomly removed pieces](../benchmarks/piece_prices_20261226/README.md)
answers part of this:

- **The current `BROAD1` prices held up at 100 ms a move.** Over 400 games no other table
  predicted results clearly better, including v9 Density and Phase.
- **Prices depend on how deep the players search.** At 15 ms the Hook Mover came out at
  1.77 ± 0.23 times its price, at 100 ms 1.01 ± 0.48. A fit on very fast games can
  therefore mislead.
- **Hidden compensation was not visible.** At 15 ms, differences already present in recorded games
  got the same prices as differences I made at random. That test starts after ply 12
  and says nothing about attacks planned from the opening.

- **The Great General is an exception.** In [handicap games](../benchmarks/piece_prices_20261226/README.md#the-great-general)
  it balanced about 1,700 points of middling pieces at 100 ms against a price of 855, and was still clearly
  underpriced at 400 ms. Doubling the price scored 57.9% ± 4.6 over 240 games at 100 and 200 ms.
  Middling pieces held their price against small ones.
- **Raising a price to the measured value does not always win games.** The spare Prince balances 900 points, but
  raising its price by 750 won nothing. Every new price needs its own match.
- **An interaction term can reward losing a piece.** A term that raised a lead's value as pieces left
  the board made the leader give away small pieces, and scored
  [24.0% ± 6.7](../benchmarks/piece_prices_20261226/README.md#trading-when-ahead). Removing each own piece in turn
  from a few hundred positions finds this in minutes.

What is left is whether the prices hold at one second a move, and how much the Great
General is worth.

## Why check now?

On the [165 held-out games between v8-era agents](../training/v9/results/holdout.tsv),
MixNew reduced squared outcome error from 0.16915 to 0.15601, the best result
of 18 fits. Yet at 17,824 tournament games its Mat, P01 and B1 ratings were
about 679, 622 and 1,212, the lowest three-variant mean of any fit. The samples
were small and evaluation cost varied. This reversal motivates a check for
artifacts but cannot identify their cause.

## Cheap checks before another fit

1. **Identify what the games actually price.** Inspect weak directions of the
   unpenalized loss around the fit. If two pieces nearly always trade together,
   report the exchange difference the data constrain. Flag individual values
   driven by bounds or regularization. Resample whole matchups, keeping reversed
   games together, to measure uncertainty.
2. **Separate openings from survival.** Exclude the first 25, 50, 100, 200 and
   400 plies in turn. At each cutoff compare against a full-history fit on the
   same surviving games. Separately study games where both sides still have
   the piece at that cutoff. Hold out whole opening families.
3. **Test transfer.** Refit across generations, search styles and clocks where
   samples permit. Check whether fitted prices follow the agents' own prices.
   Compare color-reversed pairs after they diverge and record compensation
   around exchanges, including promotions, opened lines and royal threats.

The [original v9 analysis](https://github.com/yetiowin805/taikyoku_shogi/pull/316)
found a negative marginal Bishop General value for MatchHi in 915 of 3,730
sampled side-positions. Recheck this and the Capricorn versus Hook Mover gap
with all [interaction terms](../src/eval/v9.rs) active. A positive base price
alone cannot rule out a negative value for the last copy.

## When the evidence disagrees

Branch from the same position before a disputed exchange. Compare keeping and
giving up the piece using the same independent continuation agents and clocks.
Reserve full rollouts for disagreements that persist. Artificial piece removal
can reveal a sign error but also changes lines and obstructions.

For each piece record support, uncertainty, dependence on context and whether
the change survives alternative continuations. Keep the [v8 starting values](../benchmarks/search_review_20261224/corpus/README.md)
where evidence is weak. Judge candidates in paired play.
