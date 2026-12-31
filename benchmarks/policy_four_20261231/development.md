# 2 · Accelerating development and denying promotions

[Shared kit](README.md). Give the defender equal attention. Study positions **before** a promotion is forced or obviously available. Ask what either player could have done with the preceding turns.

## The current incentive is narrower than it sounds

The five leaders use [Walk40P10](../../src/eval/v10.rs). Selected unpromoted pieces earn up to 40% of their promotion value gain by advancing from a designated home rank. Check the match arms. The Free King, Vice General and, for this particular variant, Chariot Soldier have no direct walking credit. Existing search and the residual network can still favor development or denial. Merely scoring both armies' current progress symmetrically may miss a chance to shut a route.

```sh
python3 "$kit/cases.py" promotion study > "$work/promotions.jsonl"
```

The full kit contains 2,913 selected promotions, including 648 Vice Generals, 360 Free Kings and 828 Chariot Soldiers. Follow promotion UIDs to see the next 60 plies of captures and removal times. The promotion move itself is excluded from later counts. A game ending early shortens the observation window. A surviving piece with no moves might be doing important defensive work.

- 21558, White 90 and Black 167. The first promotion takes eight enemies but the new general dies at 91. The second takes none immediately, then takes 70 enemies and one friendly piece over 60 plies. Compare the positions several turns earlier and the color reversal 21557.
- 21545, White 106, and 21649, Black 119. Can the other side deny the route, contest the landing square or profit by ignoring it?
- 21679, White 292. A Chariot Soldier becomes the Shitennou that takes the last royal eight plies later. Could Black have prevented this cheaply? Contrast 21585, where one such promotion dies immediately at 379 and another survives for hundreds of plies.

## Decision

Compare simple advancement against actual route availability, expected survival and the resulting piece's value in context. Consider developing moves by other pieces that clear a path or prepare support. Check [promotion rules and intermediate squares](../../src/game_state.rs) and [piece identities](../../src/piece.rs). No double promotions. Use the engine's legal moves.

Sample positions where an advance fails, the opponent denies it, or neither side tries. Looking only at completed promotions would systematically omit good defense. For a promising predictor, compare developing, preventing and unrelated moves from the same position. Try to separate the value of rushing a promotion from the value of obtaining one eventually. If learning helps, propose a target that accounts for safety, opportunity cost and games that end early. Return the earliest useful signal for each side and whether to put it in evaluation, ordering or search.
