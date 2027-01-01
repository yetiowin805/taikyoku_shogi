# Can we trust a mate score?

**Open question.** Can we find quiet defenses cheaply under 1+1 and reserve definitive mate scores for claims we can prove? These are separate goals. Finding one defense can save a game. Certifying a forced loss requires accounting for every legal defense.

## Regression candidate · slot 22127

Black was pol6_BED_Light against pol5.1_R20_F_ER_TempM. Use one-based replay plies and zero-based board coordinates. The King fell on ply 208. All five squares beside the last Crown Prince at (18,0) were occupied by friendly pieces.

- White promoted a Chariot Soldier on 232. On 238 the Shitennou jumped from (14,11) to (14,34), threatening mate without giving check.
- Black reported −1,000,000 at depth four on 239 and promoted a Dragon Horse at (15,26). White jumped to (18,30) on 240. The engine found zero evasions. The Prince fell on 242.
- The replay probe found 21 of 1,358 generated choices at 239 that avoided immediate royal capture or a mating Shitennou jump. Moving the Silver General from (17,0) to (16,1) lets the Prince answer the actual check by stepping to (17,0). White could also have mated at (18,34) after the played move.

**What remains unknown:** the Silver General move refutes the immediate threat. It might still lose to a longer forced line. The saved score alone does not show which alternatives were searched or establish that the root score was false.

## What to investigate

1. Replay the position before 239. Trace where each candidate defense disappears or receives a loss score. Compare the original search with [the optional loss recheck](../src/search.rs) and full root enumeration. Include quiet moves that open a flight square or guard a distant landing. Check the [earlier royal attack study](../benchmarks/royal_attack_20261231/README.md) before expanding the search.
2. Separate an internal mate-like search score from a proven result. For a forced win, one legal attacking continuation suffices at each attacker node, but every legal defender reply must be covered. At a losing root this includes every root move. Verify against full legal moves, royal count, promotions, repetition and no-progress history. A single principal variation cannot certify this.
3. Try a bounded verifier triggered by a mate claim. Require replayable evidence terminating in a rules-defined win. Treat timeout, selective omissions and unverified cache bounds as unknown. Report the chosen line separately from the position's proven result. Only claim a mate distance if justified.
4. Measure missed saves, unsupported mate reports, verification cost and time lost on ordinary moves across additional games. Keep the position after 240 as a positive control and the Silver General line as a check against declaring immediate mate too early.
