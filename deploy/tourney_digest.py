"""Email changes in published adaptive standings. Preview only unless --send."""

import argparse
import fcntl
import json
import os
import re
import subprocess
import sys
from collections import Counter
from datetime import datetime
from email.message import EmailMessage
from pathlib import Path
from zoneinfo import ZoneInfo

PACIFIC = ZoneInfo("America/Los_Angeles")
STAGES = {
    "connectivity": "1/8 fast connectivity",
    "fast_coverage": "2/8 fast coverage",
    "fast_zero_score": "2/8 fast first score",
    "fast_generation": "4/8 generation links",
    "fast_leaders": "5/8 generation leaders",
    "slow_connectivity": "6/8 slow connectivity",
    "slow_coverage": "7/8 slow coverage",
    "rank_target": "8/8 slow rank targets",
}


def display(name):
    return re.sub(r"^pol([0-9.]+)_", r"v\1 ", name).replace("_", " ")


def stage(reason):
    if reason.startswith("fast_") and reason not in STAGES:
        return "3/8 comparisons · " + reason[5:]
    return STAGES.get(reason, reason)


def snapshot(run):
    report = json.loads((run / "order-neutral-ratings.json").read_text())
    scheduler = json.loads((run / "adaptive-scheduler.json").read_text())
    if scheduler.get("error") or scheduler["completed_games"] != report["games"]:
        raise ValueError("Scheduler and ratings not in sync. Retry after the next save.")
    groups = report["retirement"]["generations"]
    exposure = report["retirement"]["adaptive_exposure"]
    ratings = report["ratings"]
    ranked = sorted(ratings, key=lambda name: (-ratings[name], name))
    ranks = {name: i for i, name in enumerate(ranked, 1)}
    generations = {}
    for key in scheduler["generation_order"][-3:]:
        members = sorted(set(groups[key]["members"]) & ranks.keys(), key=ranks.get)
        if members:
            generations[key] = {
                "leader": members[0],
                "top": sum(ranks[name] <= 10 for name in members),
                "ready": sum(fast_ready(exposure[name]) for name in members),
                "size": len(members),
            }
    pairs = scheduler["pairs"]
    return {
        "run": str(run.resolve()),
        "games": report["games"],
        "ratings": ratings,
        "ranks": ranks,
        "groups": generations,
        "components": len(report["components"]),
        "last": pairs[-1]["reason"] if pairs else None,
        "counts": dict(Counter(pair["reason"] for pair in pairs)),
    }, scheduler["policy_build"]


def fast_ready(row):
    target = row.get("fast_opponent_target")
    return (
        row["games"] >= 20
        and row["opponents"] >= (6 if target is None else target)
        and row["fast_score_positive"]
        and not row["needs_generation_opponents"]
    )


def forecast(run, build):
    try:
        if (
            not re.fullmatch("[0-9a-f]{64}", build or "")
            or (run / "analysis/active-policy").read_text().strip() != build
        ):
            raise ValueError("No matching active policy")
        legacy = run / "analysis" / f"preview-{build}"
        command = [legacy] if legacy.is_file() else [run / "analysis" / f"policy-{build}", "preview-v1"]
        with (run / "state.json").open("rb") as state:
            result = subprocess.run(command, stdin=state, stdout=subprocess.PIPE, check=True, timeout=90)
        if (run / "analysis/active-policy").read_text().strip() != build:
            raise ValueError("Active policy changed during preview")
        return json.loads(result.stdout)
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        print(f"Scheduler preview unavailable: {exc}", file=sys.stderr)
        return None


def render(now, old, predictions):
    ranks = now["ranks"]
    ratings = now["ratings"]
    top = sorted(ranks, key=ranks.get)[:10]

    def entry(name):
        line = f"#{ranks[name]} {display(name)} · {ratings[name]:,.0f}"
        if old and name in old["ranks"]:
            move = old["ranks"][name] - ranks[name]
            change = round(ratings[name]) - round(old["ratings"][name])
            line += f" ({change:+} Elo" + (f", {move:+} rank" if move else "") + ")"
        elif old:
            line += " (new)"
        return line

    def delta(group, field):
        if old and group in old["groups"]:
            diff = now["groups"][group][field] - old["groups"][group][field]
            if diff:
                return f" ({diff:+})"
        return ""

    headline = f"{now['games']:,} games"
    if old:
        headline = f"{now['games'] - old['games']} games since {old['time']}"
    lines = [now["time"], headline, "", "Top 10 · combined Elo", *map(entry, top)]
    if now["components"] > 1:
        lines.append(f"{now['components']} rating components (SCCs). Gaps between them are provisional.")
    lines.extend(["", "Newest generations"])
    for key, group in reversed(now["groups"].items()):
        prior = old["groups"].get(key) if old else None
        leader = group["leader"]
        lines.append(f"{key} · {entry(leader)}")
        if prior and prior["leader"] != leader:
            lines.append(f"  Takes over from {display(prior['leader'])}")
        lines.append(
            f"  {group['top']} in top 10{delta(key, 'top')} · "
            f"{group['ready']}/{group['size']} fast-ready{delta(key, 'ready')}"
        )
    lines.extend(["", "Scheduler · latest pair"])
    last = stage(now["last"] or "none")
    if old and old["last"] and old["last"] != now["last"]:
        last = stage(old["last"]) + " → " + last
    lines.append(last)
    if old:
        counts = Counter(now["counts"]) - Counter(old["counts"])
        lines.extend(f"{n} new pairs · {stage(reason)}" for reason, n in counts.most_common())
    lines.extend(["", "Projected pairs · may change after each result"])
    if predictions is None:
        lines.append("Forecast unavailable")
    elif not predictions:
        lines.append("No new pairs projected")
    for pair in predictions or []:
        a, b = pair["agents"]
        label = ""
        if a in top and b in top:
            label = "Top 10 clash! "
        elif top[0] in (a, b):
            label = "Leader watch! "
        elif re.match(r"^pol[0-9.]+_", a) and b.startswith("pol") and a.split("_")[0] != b.split("_")[0]:
            label = "Generation showdown! "
        matchup = f"#{ranks.get(a, '?')} {display(a)} vs #{ranks.get(b, '?')} {display(b)}"
        lines.append(f"{label}{matchup} · {stage(pair['stage'])}")
    verb = "takes the lead" if old and old["ranks"].get(top[0]) != 1 else "leads"
    return f"Taikyoku | {display(top[0])} {verb} | {headline}", "\n".join(lines)


def send(subject, body):
    message = EmailMessage()
    message["To"] = os.environ["NOTIFY_TO"]
    if os.getenv("DIGEST_FROM"):
        message["From"] = os.environ["DIGEST_FROM"]
    message["Subject"] = subject
    message.set_content(body)
    account = os.environ.get("MSMTP_ACCOUNT") or "default"
    subprocess.run(["msmtp", f"--account={account}", "-t"], input=message.as_bytes(), check=True, timeout=60)


def digest(run, checkpoint, deliver):
    old = json.loads(checkpoint.read_text()) if checkpoint.exists() else None
    now, build = snapshot(run)
    now["time"] = datetime.now(PACIFIC).strftime("%b %d %H:%M %Z")
    if old and (old["run"] != now["run"] or old["games"] > now["games"]):
        old = None
    if deliver and old and old["games"] == now["games"]:
        return
    subject, body = render(now, old, forecast(run, build))
    if not deliver:
        print(subject, body, sep="\n\n")
        return
    send(subject, body)
    temp = checkpoint.with_suffix(".tmp")
    temp.write_text(json.dumps(now))
    temp.replace(checkpoint)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("--send", action="store_true")
    parser.add_argument("--checkpoint", type=Path, default=Path("/var/lib/taikyoku-digest/latest.json"))
    args = parser.parse_args()
    if args.send:
        with args.checkpoint.with_suffix(".lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            digest(args.run, args.checkpoint, True)
    else:
        digest(args.run, args.checkpoint, False)


if __name__ == "__main__":
    main()
