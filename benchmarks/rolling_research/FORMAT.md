# Reading the rolling research branch

Follow the branch head, not a pinned commit. Check [latest.json](latest.json) at
`estimated_unix` (UTC seconds) plus a few minutes. Compare `batch` to your last
processed batch. If unchanged, retry hourly just after :12 UTC. To catch early
changes, start at `earliest_utc`. The forecast extrapolates the last batch's
game rates. It cannot predict unscheduled changes or outages.

Read [history.jsonl](history.jsonl) for missed batches after the #401 baseline.
Each XZ file contains one JSON object per newly completed game, including both
sides of a pair as they finish, potentially in different batches. Join on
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
