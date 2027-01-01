# Change adaptive tournament policy between games

An adaptive tournament can run its ratings, retirement and pairing decisions in a separate executable. This is opt-in. Unconfigured tournaments keep the built-in policy. Game engines still have their [own update procedure](ROLLING_ENGINES.md).

## Enable once on Linux

Use a scheduled coordinator restart to adopt this capability. Before that restart, build a matching coordinator and policy helper from the same revision. Keep a copy of that helper with the coordinator as the installer. Set `RUN` to the absolute path to the existing adaptive run and use a trusted, operator-controlled directory for its analysis files. The helper executes with the coordinator's privileges.

```sh
cargo build --locked --release --bin taikyoku_shogi --bin tournament_policy
HOST=/absolute/path/to/installed/tournament_policy
CANDIDATE="$PWD/target/release/tournament_policy"
"$HOST" check "$RUN" "$CANDIDATE"
"$HOST" install "$RUN" "$CANDIDATE"
```

Set `TAIKYOKU_POLICY_FILE` in the coordinator service environment to the **absolute path** `$RUN/analysis/active-policy`. Expand the value before putting it in an environment file. Start the upgraded coordinator with the usual adaptive run configuration. Confirm `adaptive.policy_build` in the checkpoint matches the selected digest. Removing the variable at a future restart restores the built-in policy.

## Change rules later

Build just `tournament_policy` from the policy revision. Run the same check and install commands with the **original installer**. Check runs the candidate against a private copy of the saved state, shows retirement and reactivation counts and tests the claim protocol. When a pair is already pending, preflight preserves that commitment. Install repeats preflight, stores an immutable executable by SHA-256 and atomically selects its digest. The live state can advance between preflight and selection. The coordinator always requests a decision on its own current state.

The next refresh or new pairing uses the selected version. An already running game keeps its engine and clock. Committed second legs retain their settings and queue order. The coordinator validates the reply and issues both slots itself. A switch during a decision takes effect on the next decision. The coordinator records the last successful digest and uses its rating report for published standings. Separately deployed dashboard analysis tools still need rebuilding when their calculations change.

## Recover

A failed preflight leaves the previous choice in place. For rollback, select the prior binary through the same check.

```sh
PREV="$(cat "$RUN/analysis/active-policy.previous")"
"$HOST" install "$RUN" "$RUN/analysis/policy-$PREV"
```

If a selected helper fails, exceeds 90 seconds or returns an incompatible reply, new assignments pause. Existing games can finish and report results. Inspect the pause reason before resuming. Once the selected version works, resume an **automatic policy pause** with `python3 deploy/tournament_tasks.py "$RUN" resume`. Leave an operator's maintenance pause in place.

## Scope and cost

The v1 protocol covers the published rating fit, uncertainty and retirement rules, generation tracking, opponent selection, supported time controls and opening modes. The helper receives a snapshot and can return at most one new pairing. The coordinator retains the ledger, historical pair list, model bindings, seeds, colors, task receipts and process management. Changes to those responsibilities or incompatible wire formats still require a coordinator upgrade.

The helper starts a fresh process and recomputes derived caches on a new fit or pairing. It uses private temporary files for the snapshot and reply, with a 64 MiB reply limit. This costs extra work under the scheduling lock. Running games use their own processes. Unchanged publications and empty pairing results are cached in memory until the policy or evidence changes. Test real field latency before first activation.

## Preview the next three new pairs

Run the **selected executable in place** so it sees the same opt-in files as
live claims. This reads a private checkpoint and commits nothing.

```sh
digest="$(cat "$RUN/analysis/active-policy")"
"$RUN/analysis/policy-$digest" preview-v1 < "$RUN/state.json"
```

The preview consumes pending legs on its copy and assumes no new results
between selections. Recheck the digest if a rollout is in progress. If an
older policy lacks this command, mark the preview unavailable. An unrelated
standalone scheduler can give a plausible but stale prediction.
