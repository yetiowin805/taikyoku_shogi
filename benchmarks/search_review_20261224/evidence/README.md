# Studying the search offline

The [search review](../README.md) asks which decisions deserve more search when most early moves finish at depth three or four. The data here let you check the size of that problem, compare search families and find cases worth reading. Each file records a different sample. The slot cutoff is a snapshot taken on 24 December 2026. Slot 17415 was absent then. The current samples use 1+1, meaning 60 seconds plus one second per move.

## How much search finishes?

[games.json](games.json) covers 96 completed games in slots 17320–17416. Each row contains a slot, an anonymous group number for the unordered matchup and seed, Black, White and counters for both players combined. A shared group number alone cannot establish identical starting boards. The engine fingerprint applies to this sample. The [review's evidence notes](../README.md#evidence-notes-and-reproducibility) distinguish the deployed build from the source revision reviewed.

Use the recorded move number to assign a decision to a phase. An absent phase contributes zero. Count decisions with `n` since the move counter can advance by more than one. Depth columns refer to completed depth. The remainder finished below three. An interruption means the last iteration was incomplete. `selected_deeper` counts decisions where selected depth exceeded completed depth. `iteration_us` includes `unfinished_us`. The move clock is in milliseconds.

This example uses only the Python standard library. Run it from this directory to recover the early totals and the share of iteration time spent on unfinished searches.

```python
import json
from pathlib import Path

games = json.loads(Path("games.json").read_text())
early = [values for *_, phases in games["rows"] for phase, values in phases.items() if phase in {"1-100", "101-300"}]
columns = games["phase_columns"] + games["extra_columns_through_300"]
totals = dict(zip(columns, map(sum, zip(*early))))
print(totals["n"], totals["interruptions"])  # 27254 4107
print(f"{totals['unfinished_us'] / totals['iteration_us']:.1%}")  # 27.9%
```

The last four early counters split depth-four attempts by whether the same player's previous turn ended in a depth-four interruption. First turns go into `other`. Divide each stopped count by its corresponding attempt count. Games, neighboring decisions and repeated opponents are correlated.

## Does the preceding turn tell us anything?

[interruptions.json](interruptions.json) includes the early sample's node quartiles, per-game unfinished time share quartiles and totals for decisions with absolute reported score at most 1,000 (`near_*`). These are saved summaries. Recomputing the node distribution or changing that score band requires decision records.

For the adjusted comparison, group depth-four attempts by unordered matchup, move number divided by 100, pre-move clock bank divided by five seconds and current depth-three duration divided by 50 milliseconds. Round each quotient down. Keep cells with both groups. Each row in `matched_cells` gives ordinary attempts and stops, attempts and stops after an interruption, then the number of cells with exactly those four counts. Weight both rates by the number of attempts after an interruption in each cell.

```python
import json
from pathlib import Path

cells = json.loads(Path("interruptions.json").read_text())["matched_cells"]
n = sum(k * m for _, _, k, _, m in cells)
other = sum(m * k * b / a for a, b, k, _, m in cells) / n
after = sum(m * s for _, _, _, s, m in cells) / n
print(n, f"{other:.1%}", f"{after:.1%}")  # 1823 37.8% 59.1%
```

The separate `partial_root` rows cover the six v8x ATKHIPR entrants across their eligible fast games through the cutoff. None played in the 96-game sample. These counts measure how often an unfinished iteration supplied the chosen move. They cannot say whether a different choice would have won.

## Which results have direct comparisons?

[matchups.json](matchups.json) pools 1,417 scored games into 706 unordered matchups through the cutoff. At least one player belongs to v8x, v8x2, v8x3 or v9. Rows give wins, draws and losses for A. Reverse wins and losses for B. To reproduce family results, include each qualifying side once, even when both qualify. For a direct comparison, require identical names up to the last underscore and compare the final suffixes. For example, v8x BROAD1 scored 57–10–29 overall, but just 7–2–3 directly against BROAD on identical parents. Opponent selection varied, and the totals do not control for opponent strength, color or opening.

## What can an offline reviewer inspect?

- The [November study](v7-depth-study.txt) contains decisions, alternative moves and deeper search results on earlier v7 positions. It provides a historical comparison, with different agents and sampling.
- The [six saved boards](../../non_search_speed_20261102/positions/) are usable without the tournament database. Their [provenance](../../non_search_speed_20261102/README.md) explains the reset history and piece ordering. They cannot reproduce the original live searches exactly.
- [Search settings](../../../deploy/v8_experiments.py), [v8x3 recipes](../../../deploy/v8_experiments_3.py), [v9 entrants](../../../training/v9/entrants.py) and the [search implementation](../../../src/search.rs) explain which switches actually differ. The [clock measurements](../../search_nps_20261219/clock.csv) are from a separate benchmark.

The [offline search lab](../lab/README.md) adds 79 decisions with their move histories, agent profiles and recorded scores. You can supply a particular reply and examine the resulting position. The original internal search tree and clock state are unavailable. A score and final move alone cannot distinguish a reply that was never generated, one that was pruned, one that lost on a reduced search and one the engine examined but misjudged.
