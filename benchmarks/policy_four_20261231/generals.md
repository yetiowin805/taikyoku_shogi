# 1 · What makes a range capturer productive?

[Shared games, models and commands](README.md). Start after a general exists. Study both using it and denying it useful work. The development project covers how it gets there.

## Why investigate

In the 117 decisive games where a top-five agent lost and at least 300 plies preceded the final run of mate scores, the winner got more Great General captures on plies 101–300 in 77 games, fewer in 25. For all other pieces together the counts were 47 and 66. These are counts of enemy pieces, not value or net gain. They omit 11 earlier losses. Survivorship, existing initiative, target density and the sacrifice of friendly pieces could explain much of the pattern.

```sh
python3 "$kit/cases.py" generals all > "$work/generals.jsonl"
```

Each row gives `gg` and `other` as [winner, loser]. Join by slot and restrict to a loser in `index()["leaders"]` to reproduce the figures. For testing, include the opposite outcomes, draws and ordinary positions. Use `kit.events()` to follow the same UID.

- 21545, White 106, 136, 152. A quiet Vice General promotion and two later relocations. That piece takes 84 enemies through ply 300 after promotion. Was there a defensible entry point?
- 21649, White 68 and Black 119. Both develop a general. Compare reachable targets, exits and opponent replies before the capture counts diverge.
- 21268, White 148–162. Inspect the value of the repositioning at 154 versus more immediate gains. Look for cases where declining a raid really helps.

## Decision

Can we tell **before** committing which general to keep, trade, support, restrain or reposition? Check whether a feature predicts anything beyond the current lead, phase, remaining majors, immediate best capture and whose turn it is. Separate friendly casualties, follow-up pressure, trading the raider and counterattacks elsewhere. A huge sweep can be a losing decision. Include unproductive generals that never move.

Consider a dynamic price or small policy feature, or learn a short-horizon forecast for an individual piece. A useful test is whether another player inherits the same opportunity after taking over. Compare different moves from the same position, including one defensive move by the opponent before the raid. Look for a cheap approximation if the best predictor requires full attack maps. Report where the signal appears early enough to change play. See [the fresh-player study](../eval_direction_20261230/README.md) for a way to challenge player-style confounding.
