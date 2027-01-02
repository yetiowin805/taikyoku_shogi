# How good are safe promotions, and can the filter go further?

2 January 2027 · Offline follow-up to [#401](../policy_seven_20270101/update/README.md). Experiments ran on `a907388`, which includes the faster leaves
of #399. No engine change.

## Short answer

1. **Safe promotions (Q) are a small, real gain.** Two policy_v7 agents scored **51.9% ± 0.5** with it over 504 games of 80 plies.
2. **The 14–3–4 start in the tournament was mostly luck.** The next nine games went 1–2–6, so the record is 15–5–10. Counting each of the
   17 pairings once gives 54% ± 9, which fits the offline result.
3. **The gain does not grow with thinking time.** Q halves the work at every depth I measured, and scored about the same at a quarter second and at three seconds.
4. **The same filter on ordinary captures gains nothing.** It saves 30% of the time and changes half of the moves.

Keep Q in new agents. Don't pick a parent because it has Q.

## Recommendation for the next generation

- **Use `policy_v1.safe_promotions: true` in new agents.** It is an existing setting, off by default, and needs no new engine code.
- **Keep one control pair**, `pol7_FERTM_Ready_S12` and `pol7_FERTM_Ready_S12Q`, if a slot is free. Both exist already. They have met once, a draw.
- **Don't add agents to test Q alone or to widen the filter.**
- **Supports this:** 52% to 58% over at least 100 games between siblings. **Undermines it:** under 50% over 100. Forty games cannot tell these apart.

## Matches

Each row is the same agent with and without Q, on a running clock, from positions between plies 20 and 220 that were roughly even. Games stop after 80 plies, and a 1.5-second
search by the agent without Q scores those still unfinished. Errors are one standard error over color-reversed pairs.

| Agent | Increment | Starts | Games | Mean depth, without / with | Score with Q |
|---|---:|---|---:|---:|---:|
| `BED_Ready_Lab390` | 0.25 s | Study | 160 | 3.06 / 3.56 | 52.1% ± 0.9 |
| `BED_Ready_Lab390` | 1 s | Study | 160 | 4.41 / 4.82 | 50.8% ± 0.8 |
| `BED_Ready_Lab390` | 3 s | Study | 64 | 5.17 / 5.63 | 51.6% ± 1.2 |
| `FERTM_Ready_S12` | 1 s | **Holdout** | 120 | 4.83 / 5.28 | **54.4% ± 1.2** |
| All, weighted by precision | | | 504 | | 51.9% ± 0.5 |

- **These scores understate a full game.** An 80-ply game leaves most leads small. I can't say by how much.
- **S12 may gain more than Lab390**, 3.6 ± 1.4 points at one second. I noticed this afterwards, and the starts differ too, so treat it as a question. S12 uses phase tables in place of the network.
- The [combination study](../combinations_20270101/README.md) had 58.9% ± 4.5 over 80 games at one second. That is within its error of these results.
- A time limit stopped the holdout match after 42 of its 60 pairs. I played the other 18 afterwards with the same settings.

## Where the speed comes from

60 contested positions (score within 1,800) from the study games, with each search run to a fixed depth.

| Q against no Q | Depth 3 | Depth 4 | Depth 5 |
|---|---:|---:|---:|
| Lab390, nodes / time | 0.41× / 0.44× | 0.44× / 0.55× | 0.46× / 0.58× |
| S12, nodes / time | 0.51× / 0.59× | 0.43× / 0.51× | 0.38× / 0.46× |
| Same move, Lab390 / S12 | 53 / 53 of 60 | 56 / 53 | 53 / 50 |

Halving the work is worth the same number of doublings at any time limit, so there is no reason to expect a larger gain with a longer clock.

## Filtering more moves

Lab390 with Q, depth 4, the same 60 positions. Each filter skips a move whose piece is taken back at a net loss. Main search means its last two plies.

| Also filter | Nodes | Time | Same move |
|---|---:|---:|---:|
| Captures in quiescence | 1.01× | 0.97× | 59 |
| Promotions in the main search | 0.99× | 0.94× | 59 |
| Captures in the main search | 0.63× | 0.70× | 32 |
| The same, unless taking back loses as much | 0.64× | 0.78× | 35 |
| The same, unless the capturing piece was already attacked | 0.86× | 0.86× | 38 |

I played two of these at a quarter second, 120 games each, against Lab390 with Q. Captures in the main search scored **49.7% ± 1.2**. Sparing pieces that were already
attacked scored **50.7% ± 1.0**. The time saved pays for what the filter misses and no more.

Letting Q itself spare attacked pieces costs 10% more time and changes 2 of 60 moves. I did not play it. Filtering promotions in the main search is nearly free, and at 6% less time would be worth
about 3 Elo, which is too little to confirm.

## Reproduce

`python3 benchmarks/safe_promotions_20270102/tables.py` prints the tournament record and every match score. [lab.patch](lab.patch) applies to `a907388` and builds `tree_lab`, which
is described in [the earlier report](../search_limits_20270101/README.md#reproduce). The filters are the switches `cq`, `mp`, `mc`, `mx` and `dx`. The patch is not for the tournament.
[results](results) has the slot, ply, moves and scores of every game and search. Slots 22815, 22816, 22841 and 22842 were left out.
