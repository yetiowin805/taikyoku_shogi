# Keep fewer quiet moves below the root

Open work · 25 December 2026 · Not started in the production engine

Below the root, the search tries every quiet move, about 600 of them, wherever
no earlier move causes a cutoff. Leaving most of them out was the clearest gain found in the
[search directions report](../benchmarks/search_directions_20261225/README.md#41-search-only-the-moves-that-matter).
This note is for whoever builds it. It covers the first version, how to test it
and what to watch for.

## What is known

These are short matches on a scratch copy of the engine, with `BROAD1` on both
sides, starting from recent tournament positions. Unfinished games were called
after 100 plies.

| Below the root, side A keeps | Side B | Time a move | Games | A's score (95% range) |
|---|---|---:|---:|---:|
| First 30 of each list (the rule below) | Every move | 400 ms | 64 | 65.6% (57.5–73.8) |
| Value of a pass, plus rescues | Every move | 400 ms | 64 | 66.4% (60.0–72.9) |
| Value of a pass, plus rescues | Every move | 1 s | 48 | 61.5% (54.9–68.0) |
| 30 moves that make threats or rescue a piece | First 30 of each list | 400 ms | 64 | 50.0% (43.4–56.6) |
| 30 random quiet moves | First 30 of each list | 400 ms | 64 | 46.1% (40.2–52.0) |

- Dropping quiet moves won. Better rules for choosing them have not won more.
- No tournament game has been played with any of these rules, and nothing was
  tested at the 1+1 clock.
- Full games, long quiet middlegames and endings are untested.

## Build this first

Cap the quiet moves in `search_move_list` ([`src/search.rs`](../src/search.rs)).
Captures, valuable promotions, every root move and every answer to an attack on
the last royal stay. This is the whole rule:

```rust
// before the loop
let mut quiets_kept = 0usize;

// in the loop, after `is_loud_promo`
if ctx.experiments.trial == SearchTrial::QuietCap
    && !is_capture
    && !is_loud_promo
    && !skip_hang
{
    if quiets_kept == 30 {
        continue;
    }
    quiets_kept += 1;
}
```

It also needs the `QuietCap` variant in `SearchTrial` and in `SearchTrial::ALL`
([`src/eval.rs`](../src/eval.rs)).

I applied this to `e1142c9`. Clippy passes. In the scratch engine it gave the
same nodes, score and move as the measured version in 30 of 30 positions at
depth 3. The patch is not in the engine.

Two details matter for reproducing the result:

- **The cap applies to each generated list.** `alphabeta_impl` searches ordinary
  quiet moves first and two-step quiet moves second, through separate calls. A
  position without a cutoff therefore keeps about 50 quiet moves, not 30.
- **Add the variant to the exclusions in `SearchTrial::restores_incoming`**
  ([`src/search/experiments.rs`](../src/search/experiments.rs)). Any trial not
  listed there also switches on context retry, which would mix two changes.

## Test it

1. **Unchanged agents stay unchanged.** With `trial: none`, fixed-depth searches
   must give the same nodes, score and move as before.
2. **Tournament at 1+1.** Pair each parent with a copy that differs only in
   `trial`. [`deploy/v8_experiments_3.py`](../deploy/v8_experiments_3.py) shows
   how the last cohort was derived. Agree the parents and the timing with the
   owner before admitting anything to the live run.
3. **Read some games.** Look for long quiet stretches without progress, missed
   repetitions, and a last royal lost to a quiet move.

Follow the experiment and history-freeze rules in [`AGENTS.md`](../AGENTS.md).

I suggest 30 and one larger cap, such as 100. Only 30 has been tried. If the
larger cap scores as well, prefer it, since it drops less.

## Watch for

- **Missed repetitions.** One quiet step back can repeat a position, and the
  search scores that as a draw. A selective search may never look at it. Of 64
  games between two selective versions, 8 ended in a real draw. I did not check
  whether this was the cause. Always keeping repeating replies would close the gap.
- **Passes and repetition.** Some pieces can step out and back in one move. After
  a pass this looks like a repeated position and scores 0. It matters for any
  rule that searches a pass. The production null move could meet it from depth 5
  on. I found no case at depths 3 and 4.
- **Fixed-depth comparisons mislead.** The capped search reaches a given depth in
  about a third of the time, with different moves. Compare at equal time.

## Then, depending on the result

- **It wins at 1+1.** Bake it into new agents, and retest changes that were
  rejected for costing too much time, such as larger networks.
- **It is level or loses.** Check the games for the blind spots above before
  changing the rule. The scratch matches stop at 100 plies, so a weakness in long
  games would not have shown.
- **Either way, before building a smarter rule,** read
  [how to choose the moves to keep](../benchmarks/search_directions_20261225/README.md#how-to-choose-the-moves-to-keep).
  Rules that find more of the useful moves did not win more games. The next idea
  I would try is to share good quiet replies between sibling positions.

The report ranks eight other directions. The scratch engine and match runner are
not in the repository. Section 8 of the report describes the match rules, and
[`evidence/mini-matches.csv`](../benchmarks/search_directions_20261225/evidence/mini-matches.csv)
lists every game with its starting position.
