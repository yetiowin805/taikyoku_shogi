# Can a royal keep a way out?

30 December 2026 · Research handoff, engine baseline `2927bba`. No tournament access needed.

**Decision.** Would paying for royal mobility improve play at 1+1? Our starting idea is a small incentive to keep escape routes on perpendicular axes when facing a Shitennou. Challenge that idea. We want to know whether the signal arrives early enough to change a move, how much material it costs to act on, and whether a simpler or more general idea works better.

## Why investigate

A Shitennou jumps over intervening pieces on a rank, file or diagonal. When the last royal can only run along one such line, checking on that line can take away every escape. Friendly defenders can form the walls of the trap.

Start with **slot 20642**. Before turn 423, White's Crown Prince at (17,34) had five physically available destinations but only two safe ones, both on its file. Black moved the Shitennou from (33,11) to (17,11). White replied elsewhere and lost the prince on 425. Look back to White's earlier decisions. When could it have preserved a different escape without giving up something worse? Compare 20883 and 21049, where the target was a King. Coordinates are zero-based.

In 410 corrected-rules games there were 39 draws and 371 decisive finishes. The Shitennou took the last royal in 85. In 71 it had just moved to the checking line before the defender's final reply. We call these **direct finishes**. The other 14 are separate because the final capturer need not be the piece that gave check.

- Immediately before that checking move, 44 of 71 royals had no safe destination, 26 had destinations on one axis, one had multiple nonperpendicular axes and none had perpendicular axes. Only **six** had at least two safe squares. The count of zero by itself is weak evidence for a perpendicular bonus.
- After the check, deleting one adjacent friendly piece and moving the royal onto its square created a safe escape in 59 of 71. In 52 an opening perpendicular to the checking ray worked. Any opening worked in 72 of the other 286 finishes. The deletion is a thought experiment. It ignores the tempo, whether the blocker could move, and what the attacker would do in response.
- In 21 direct finishes the winner's recent score was at most +500, including positions where it was behind. A perpendicular opening worked in 19. This subgroup uses the median winner-relative score in the 20 turns centered about 25 plies before the terminal run of mate scores. These are recorded search opinions.
- Safe perpendicular axes were available 20 plies before the final capture in 23/64 cases, 10 before in 20/70 and 6 before in 16/71. Denominators include only positions with one defending royal. A last-minute feature might fire too late.

## Questions for the researcher

1. **Is the geometry predictive?** Sample ordinary positions before knowing the finish. Compare identical safe-square counts with different axis arrangements. Include single-axis, any two axes, perpendicular axes, and a simple mobility count. Condition on the royal type, board edge, material, available attackers and whether the opponent even has a Shitennou. The King can go two spaces and the Crown Prince one. Check if a one-step corridor matters differently for each.
2. **Is there an affordable intervention?** Go back several defender turns. Try legal alternatives such as moving a blocker, relocating the royal or attacking the jumper. Re-search the opponent's replies. Count cases where the new route actually changes the verdict, including those where a hole allows another attack or the defence costs material. Show at least one failure of the preferred explanation.
3. **What is the cheapest useful response?** A slight evaluation term, a move-ordering hint, extra verification of a threat, or no change are all reasonable answers. Compare single-royal and broader triggers. Explore other threats if the evidence points elsewhere, for example multiple jumping lines, an incoming Chariot Soldier promotion, or a Hook Mover restricting flight. Consider the attacking side too.
4. **Does it pay on ordinary boards?** Use independent starts from the [policy kit](../policy_next_20261230/README.md) or other games, excluding overlapping slots and reversed pairs. Keep both colors and repeat matchups together. Charge computation to the clock. Compare against a current policy parent with the same search budget. A stopped mate that merely delays a loss has little value. Separate cases rescued, new losses, and uncertain outcomes.

This is an ending-enriched, adaptively scheduled sample. Sampling a fixed distance from the end uses future information. Draws and earlier turns are useful controls but cannot establish a population hazard. Avoid using the final capturer, ray, result, ratings or time remaining until the end as predictive inputs. Report what survives controls, the plausible improvement in ordinary games and the smallest experiment worth running. An offline report with reproducible evidence is enough. No deployment, paid training or tournament changes.

## Reproduce or explore

From the repo root, Python 3.10+ with the standard library. The precomputed CSV needs no build.

```sh
lab=benchmarks/royal_escape_20261230
python3 "$lab/royal_escape_kit.py"
work=$(mktemp -d)
python3 "$lab/royal_escape_kit.py" --slot 20642 > "$work/game.json"
```

The [previous kit](../policy_next_20261230/README.md#start-here) gives the public evaluator download and checkpoint instructions. With that evaluator in the same scratch directory, a fresh search before original turn 423 is:

```sh
python3 benchmarks/policy_next_20261230/kit.py model Reply20H "$work/6Cm.nnue" --control NQF > "$work/reply.json"
cargo build --locked --release --lib --bin analyze_position
target/release/analyze_position "$work/game.json" 199 "$work/reply.json" 3 3000
```

In a fresh depth-three check, Reply20H_NQF found the recorded Shitennou move `33,11-17,11` and returned a winning mate score.

To recreate the CSV after the library build, use the same Rust toolchain and default target directory:

```sh
rustc --edition=2021 -O -L dependency=target/release/deps \
  --extern taikyoku_shogi=target/release/libtaikyoku_shogi.rlib "$lab/geometry.rs" -o "$work/geometry"
python3 "$lab/royal_escape_kit.py" --extract "$work/endings" > "$work/decisive.txt"
"$work/geometry" < "$work/decisive.txt" > "$work/geometry.csv"
diff -u "$lab/geometry.csv" "$work/geometry.csv"
```

## Data conventions

- [endings.jsonl.xz](endings.jsonl.xz) contains one object per completed 1+1 game with both players at least 2200 in the 21,053-game dashboard snapshot, slots 20420–21152, rules `piece_rules351`. The snapshot postdates play. `meta` gives slot, pair ID, original length and ratings. `game` starts from the recorded board with at most 201 turns left. Player IDs replace paths. Board, side, draw counter, moves, scores, depths and iteration timings survive. Earlier repetition history, clocks and search caches do not. Use one-based array indices, not move_number. Local turn = original turn − meta.plies + len(game.moves). Recorded scores are Black-positive.
- [geometry.csv](geometry.csv) has one row per surviving royal of the eventual loser at selected offsets in all 371 decisive games. Offset zero is just before the final capture. Offset one is before the last defensive reply. Offset two precedes the attack. Offset 20 is 20 plies before the capture. On attacker turns mobility asks where the defending royal could go on this board if given the move.
- Masks use file 1, rank 2, equal-sign diagonal 4 and opposite-sign diagonal 8. Perpendicular means both 1 and 2 or both 4 and 8. `physical` uses generated royal moves. `safe` tests attacks after vacating the origin and making any capture. `without_sh` additionally removes a Shitennou at the terminal source square after this hypothetical move, which can expose other attacks. Counts are destinations, masks are axes. `opened` tests only adjacent friendly blockers at offset one.
- `enemy_sh` counts opposing Shitennou. `ray` is the axis from the royal to the eventual capturer's source, zero if unaligned. `sh_at_source` tests for an enemy Shitennou there. `arrives` marks a recorded move landing there. These retrospective fields identify examples. The geometry is a one-move diagnostic, not a proof of forced mate.
