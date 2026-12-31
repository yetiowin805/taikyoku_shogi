# 3 · When does royal pressure outweigh material?

[Shared kit](README.md). Study the attack and the defense once the threatening piece exists. Start with [#366's results and #369's implementation](../royal_safety_20261231/README.md). The earlier study found little extra predictive value in perpendicular exits after counting safe squares. Quiet checks at the search frontier and immediate mating jumps were more promising. The 53.6% result at 800 ms was on selected encounters, with incomplete games adjudicated. The v5 leaders did not have those switches. Compare with `--mates` on and off.

## Fresh evidence

```sh
python3 "$kit/cases.py" finish all > "$work/finishes.jsonl"
```

For decisive games, `winner_lead` is the winner-relative median static evaluation over up to 20 plies immediately preceding the final uninterrupted run of winning search scores ≥500,000. If no such run, use the final window. It measures surprise to the agents, not a proven advantage. Among 128 losses by the frozen leaders, 34 winners had at most +1,000 and 20 of these finished with a Shitennou.

Across all 504 decisive games, 126 ended with a Shitennou move. In 70, **that same piece** had promoted within 30 plies of the finish. Join by slot and UID. The inverse probability requires all comparable promotions, including those in draws and on losing sides. Distinguish a royal actually taken from the last mover's identity.

- 21592, Black 845–875. Inspect the board before White 870. The original defender chooses the Tengu route ending (29,17), the mate-aware variant (15,25) at depth 4. On the original line at 871, the original attacker retained a mate score through depths 4–7. In a cold probe the mate-aware attacker reported mate at 4 and lost it at 5–6. Analyze defenses before trusting either score. This may reflect selective search or a false earlier mate.
- 21679, White 292–300. Black sweeps while White hunts the prince. Contrast 21585, where the finishing Shitennou promoted 226 plies earlier. Also sample failed hunts and non-Shitennou finishes such as 21746.

## Decision

Is there a useful warning before the current tactical test fires? Explore staging squares, supporting pieces, last-royal mobility, removal of a blocker, counter-checks and the transition from two royals to one. Consider a conditional Shitennou value, a policy signal or a forcing search. Compare a cheap alternative and measure false alarms, lost material and time. Try to determine when a defender still has a playable alternative and whether improving attack or defense accounts for a gain. Keep failure cases where earlier intervention only wastes time. The quiet-threat project owns general pruning and depth instability.
