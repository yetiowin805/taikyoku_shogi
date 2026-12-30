# How can agents discover plans we haven't thought of?

Deferred research question · 27 December 2026

**Revisit this if progress stalls.** A few targeted changes may already have
bought us substantial strength. The size of the gain against established
agents is still uncertain. For now, keep pursuing inexpensive ideas, refit
[material values](material-outcomes.md) as play changes, and consider fresh
NNUE training on the resulting games. There is no need to start a separate
exploration program while those avenues are producing good candidates.

The signal to revisit this would be successive agents making the same plans
and missing the same opportunities, even as we improve the fit to their games.
At that point, ask what examples our players never generate.

## What the Fire Generals showed

A Fire General worth about 4 can promote to a Great General worth 855.
Even at full stride it takes seven moves to reach the zone. With a typical
search of three or four plies, an agent can reject every step long before
it sees the payoff. Randomizing one quiet move does little to make the same
piece take the next six.

In tournament slot **18825**, Black (v10 AoShiL W40C) spent 21 of its first
35 turns moving its Fire Generals. One advanced on nine consecutive turns
at plies 15–31. While the other advanced, White (v8x AoB1, BROAD1) moved a
Silver General and Gold General out and back at plies 60–66. Black promoted
a Fire General at ply 253. A plausible explanation is that White had little
reason to intervene until the danger was close. Whether a prepared opponent
could have exploited the advance is still open.

At 19,013 completed tournament games, 391 involved v10 or v8x5. Tracking the
starting Serpents, Fire and Water Generals, and Old Kites through their moves
gave the following counts. Each observation is one newcomer playing one side
of a game. Games between newcomers supply two observations.

| Evaluation used by that side | At least one of those pieces promoted | Share |
| --- | ---: | ---: |
| Explicit credit for progress toward promotion | 220 / 299 | 73.6% |
| No such evaluation credit, including ordering-only trials | 1 / 449 | 0.2% |

These are observations from the live move records, not a controlled strength
test. The agents differed in other ways and faced different opponents. See
the [earlier scratch matches](promotion-walks.md), [agent definitions](../deploy/v10_agents.py),
and [credit formula](../src/eval/v10.rs). The important finding is how
different the training examples became after one small change.

## Separate discovery, evaluation and execution

An agent needs a reason to try a plan, evidence about when it works, and a
way to find the moves that carry it out. Improving one can leave the others
untouched. A network trained to predict promotion under BROAD1 might correctly
predict almost zero everywhere. That tells us little about what could happen
if a player deliberately pursued promotion.

### Give exploration enough time to produce a plan

Keep a competent material and tactical baseline. Give experimental players
small, persistent preferences over general measurements such as relative
piece locations, safe destinations, local concentrations, defended pieces
and lines that would open if one blocker moved. Hold a preference fixed over
many turns. This gives a sequence of individually unremarkable moves a chance
to add up to something. [Parameter-space exploration](https://arxiv.org/abs/1706.01905)
gives a precedent for this kind of consistency.

For example, the unsuccessful opening discount for Hook Movers used a global
piece count. Two equally crowded boards can give a particular Hook Mover very
different prospects. One may have several safe landing squares beyond a single
friendly blocker. Another may have no exit that survives a reply. General
features describing access and safety could expose that distinction across
many pieces without a separate hand-written theory for each one.

Vary several preferences together and estimate their effects across the
population, accounting for parent, opponent and color. Vary them independently
enough to distinguish their effects. Reserve individual, matched tests for
promising discoveries and suspected interactions. This can screen many
ideas without requiring a precise rating for every combination.

### Preserve useful differences and revisit unusual positions

Measure what agents actually do. Coarse piece locations at comparable game
phases, exchanges, promotions and mobility can reveal different styles even
among agents with similar ratings. Keep examples from competent outliers.
Two nominally different recipes may generate nearly identical play, while
a slightly weaker one may expose a defense nobody else has tried.
[Diverse AlphaZero chess players](https://arxiv.org/abs/2308.09175) are a
useful precedent for rewarding differences in the positions players reach.

Save positions partway through unusual sequences. Branch from the same
board with several attackers and defenders, including ordinary agents
without the preference. This makes it cheaper to discover the second half
of a plan and the most effective reply. [Go-Explore](https://arxiv.org/abs/1901.10995)
uses a related return-and-explore idea. In a competitive game, also start
earlier and give the opponent a chance to prevent the setup.

### Learn what happens along the way

One game gives one final result but hundreds of piece histories. A training
network could predict survival, promotion, future mobility, captures and
changes in regional control at several horizons. [KataGo's ownership and
score targets](https://arxiv.org/abs/1902.10565) illustrate how more detailed
predictions can help a value model learn from each game.

Use these predictions to learn a representation of the board. As a more
speculative extension, explore different small, persistent preferences over
that representation. This could elicit behavior we never named in the
original feature list. Watch for agents exploiting prediction errors.
Remove the exploration bonus when judging what the new behavior is worth.

A learned move policy could help a shallow search consider the quiet moves
that initiate successful plans. This is worth trying within alpha-beta.
MCTS is another way to allocate search effort, but a policy that almost
never proposes the first move can leave either search stuck.

## A test of the discovery method itself

**Can it rediscover the Fire General walk blind?** Start with pre-v10 games
and a parent without walking credit. Keep the game rules and ordinary piece
prices. Withhold the list of favored pieces, distance-to-promotion bonuses,
promotion-specific exploration rewards and successful v10 trajectories.
Compare with ordinary self-play at equal compute. If explicit promotion
prediction is needed, record that separately as a useful hint.

Look for repeated, purposeful advances from ordinary openings across several
pieces and positions. Then test whether a player trained on those examples
can choose when to advance and when to stop, without the artificial bonus.
Play against opponents that can challenge the advance early. Include positions
where advancing loses time or hangs the piece, and keep continuations of the
same starting position together when separating training and evaluation.

More promotions would demonstrate discovery. Better results on fresh
positions against prepared defenses would be evidence of strategic value.
Even a successful rediscovery is only a calibration exercise. The real prize
would be a second useful plan we didn't know to ask for.
