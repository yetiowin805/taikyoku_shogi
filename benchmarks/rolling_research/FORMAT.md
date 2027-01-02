# Reading the rolling research branch

Follow the branch head, not a pinned commit. Check [latest.json](latest.json) at
`estimated_unix` (UTC seconds) plus a few minutes. Compare `batch` to your last
processed batch. If unchanged, retry hourly just after :12 UTC. To catch early
changes, start at `earliest_utc`. The forecast extrapolates the last batch's
game rates. It cannot predict unscheduled changes or outages.

Read [history.jsonl](history.jsonl) for missed batches after the #401 baseline.
The initial XZ contains all 19 new games. For later batches, read the
`results` JSONL for every completed game. Pair halves can span batches.
Only selected games have a full replay in the corresponding XZ (one JSON
object per line). The selection field labels up to three random controls,
three strong external games, three upsets and remaining strong matchups,
up to 12 total. Only the controls form a uniform sample within each batch.
Use the complete index for rates. Match its slot to
`meta.slot`, group by `meta.pair`, and use `meta.black` and `meta.white` for
player IDs. The nested `game` contains the recorded moves, result and search
statistics. Ratings are current at export and can move between snapshots.
For historical ratings read latest.json at the corresponding commit.

The VPS checks hourly and waits at least four hours between pushes. It publishes
on substantial volume, new evidence against strong opponents, or changes in
standings, connectivity, roster or engine. With any new games it also publishes
after a quiet day. See [the selection logic](../../deploy/research_feed/feed.py)
for precise thresholds. Closing or merging the PR stops further publication.
The publisher refuses to overwrite a changed branch. After a failed push,
inspect the service journal and reconcile the checkout before resuming.
