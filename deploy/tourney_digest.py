"""Email changes in published adaptive standings. Preview only unless --send."""

import argparse
import fcntl
import json
import os
import re
import subprocess
import sys
import time
from collections import Counter
from datetime import datetime
from email.message import EmailMessage
from pathlib import Path
from statistics import quantiles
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


def standings(report):
    ratings = report["ratings"]
    components = report["components"]
    main = sorted(components[0], key=lambda name: (-ratings[name], name))
    # Directed paths run from winners to losers, including indirect wins.
    above = {0}
    while True:
        more = {a for a, b in report["component_edges"] if b in above} - above
        if not more:
            break
        above.update(more)
    connected = set(next(group for group in report["weak_components"] if main[0] in group))
    groups = report["retirement"]["generations"]
    reps = []
    bands = {}
    for key, group in groups.items():
        name = group["representative"]
        if name in ratings:
            reps.append((key, name))
        members = set(group["members"]) & ratings.keys()
        if members.intersection(main[:5]):
            values = sorted(ratings[name] for name in members)
            cuts = quantiles(values, n=5, method="inclusive") if len(values) > 1 else values * 4
            bands[key] = (len(values), cuts)
    reps.sort(key=lambda item: (-ratings[item[1]], item[0]))
    return {
        "games": report["games"],
        "ratings": ratings,
        "scc": main,
        "above": [name for i in sorted(above - {0}) for name in components[i]],
        "isolated": sorted((len(c) for c in components if c[0] not in connected), reverse=True),
        "components": len(components),
        "reps": reps[:3],
        "bands": bands,
    }


def changes(now, old, stamp):
    if old is None:
        return ["First snapshot"]
    reasons = []
    previous = set(old["scc"])
    added = [a for a in now["scc"] if a not in previous]
    if added:
        reasons.append(
            f"{len(added)} joined SCC1 · " + ", ".join(map(display, added[:5])) + (" …" if len(added) > 5 else "")
        )
    if now["scc"][0] != old["scc"][0]:
        reasons.append("New SCC1 leader · " + display(now["scc"][0]))
    shared = previous.intersection(now["ratings"])
    for name in sorted((set(now["scc"][:10]) | set(old["scc"][:10])) & shared):
        delta = now["ratings"][name] - old["ratings"][name]
        if abs(delta) >= 100:
            reasons.append(f"{display(name)} {delta:+.0f} Elo")
    if stamp - old["sent_at"] >= 86400:
        reasons.append("Daily update")
    return reasons


def game_summary(slots, pairs, old, ratings, stamp):
    done = {g["id"]: g for g in slots if g["status"] == "done"}
    source = {i: p["reason"] for p in pairs for i in p["slot_ids"]}
    pending = [
        (g["id"], g["model_a"], g["model_b"], source.get(g["id"], "unknown")) for g in slots if g["status"] == "pending"
    ]
    # File times approximate recent completions. Only the first upgrade from
    # a count-only checkpoint needs them to reconstruct interval membership.
    legacy = old is not None and "done" not in old
    count = max(0, len(done) - old["games"]) if legacy else 0
    recent = {}
    for i in list(done)[-max(1024, count + 128) :]:
        try:
            recent[i] = Path(done[i]["game_path"]).stat().st_mtime
        except (OSError, TypeError):
            continue
    mix = Counter(source.get(i, "unknown") for i, when in recent.items() if stamp - 14400 < when <= stamp)
    if legacy:
        fresh = set(sorted(recent, key=recent.get, reverse=True)[:count])
    elif old:
        fresh = done.keys() - set(old["done"])
    else:
        fresh = done.keys()
    rows = []

    def record(ids, agents, reason):
        if not fresh.intersection(ids):
            return
        a, b = agents
        results = []
        for i in ids:
            if i not in done:
                results.append("–")
                continue
            game = done[i]
            score = game["score_a"]
            if score is not None and game["model_a"] != a:
                score = 1 - score
            results.append({1: "W", 0: "L", 0.5: "D", None: "?"}[score] + ("*" if i in fresh else ""))
        total = ratings.get(a, 0) + ratings.get(b, 0)
        rows.append(
            (total, ids[0], f"{total:.0f} · #{ids[0]} {display(a)} {' '.join(results)} {display(b)} · {reason}")
        )

    for pair in pairs:
        record(pair["slot_ids"], pair["agents"], pair["reason"])
    for i in fresh - source.keys():
        record([i], (done[i]["model_a"], done[i]["model_b"]), "untracked")
    rows.sort(reverse=True)
    return {
        "done": list(done),
        "mix": mix,
        "pending": pending,
        "rows": [row[2] for row in rows[:100]],
        "total": len(rows),
        "legacy": legacy,
    }


def snapshot(run, old, stamp):
    report = json.loads((run / "order-neutral-ratings.json").read_bytes())
    now = standings(report)
    now["run"] = str(run.resolve())
    reasons = changes(now, old, stamp)
    if old and (old["run"] != now["run"] or old["games"] > now["games"]):
        old = None
    now["time"] = datetime.fromtimestamp(stamp, PACIFIC).strftime("%b %d %H:%M %Z")
    return now, old, reasons


def details(run, now, old, stamp):
    raw = (run / "state.json").read_bytes()
    state = json.loads(raw)
    scheduler = state["adaptive"]
    if scheduler.get("error") or scheduler["completed_games"] != now["games"]:
        raise ValueError("Scheduler and ratings not in sync")
    pairs = scheduler["pairs"]
    now.update(game_summary(state["slots"], pairs, old, now["ratings"], stamp))
    if len(now["done"]) != now["games"]:
        raise ValueError("Slot and rating totals disagree")
    now["counts"] = dict(Counter(p["reason"] for p in pairs))
    now["last"] = pairs[-1]["reason"] if pairs else None
    return scheduler["policy_build"], raw


def forecast(run, build, raw):
    try:
        if (
            not re.fullmatch("[0-9a-f]{64}", build or "")
            or (run / "analysis/active-policy").read_text().strip() != build
        ):
            raise ValueError("No matching active policy")
        legacy = run / "analysis" / f"preview-{build}"
        command = [legacy] if legacy.is_file() else [run / "analysis" / f"policy-{build}", "preview-v1"]
        result = subprocess.run(command, input=raw, stdout=subprocess.PIPE, check=True, timeout=90)
        if (run / "analysis/active-policy").read_text().strip() != build:
            raise ValueError("Active policy changed during preview")
        return json.loads(result.stdout)
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        print(f"Scheduler preview unavailable: {exc}", file=sys.stderr)
        return None


def outlook(now, predictions):
    lines = ["Next 3 games · queued first, then projected"]
    games = list(now["pending"])
    for pair in predictions or []:
        games.extend((i, *pair["agents"], pair["stage"]) for i in pair["slots"])
    for i, a, b, reason in games[:3]:
        kind = "queued" if i in {g[0] for g in now["pending"]} else "projected"
        lines.append(f"#{i} {display(a)} vs {display(b)} · {reason} ({kind})")
    if len(games) < 3:
        lines.append("Further forecast unavailable" if predictions is None else "No further claims projected")
    mix = now["mix"]
    lines.extend(["", "Next 4 hours · rough estimate at the last 4 hours’ pace"])
    if mix:
        lines.append(f"~{sum(mix.values())} games · " + ", ".join(f"{reason} ~{n}" for reason, n in mix.most_common()))
    else:
        lines.append("No recent completions to estimate from")
    return lines


def render(now, old, predictions):
    ratings = now["ratings"]
    top = now["scc"][:10]

    def entry(name):
        text = f"{display(name)} · {ratings[name]:,.0f}"
        if old:
            if name not in old["scc"]:
                return text + " (new)"
            text += f" ({ratings[name] - old['ratings'][name]:+.0f})"
        return text

    headline = f"{now['games']:,} games"
    if old:
        headline = f"{now['games'] - old['games']} games since {old['time']}"
    lines = [now["time"], headline, *now["reasons"], "", f"SCC1 · top 10 of {len(now['scc'])} · Elo"]
    lines.extend(f"#{i} {entry(name)}" for i, name in enumerate(top, 1))
    if now["isolated"]:
        lines.append(f"{len(now['isolated'])} disconnected SCCs · sizes " + ", ".join(map(str, now["isolated"])))
    if now["components"] > 1 + len(now["isolated"]):
        lines.append("Above SCC1 · " + (", ".join(map(display, now["above"])) or "none"))
        lines.append("Ratings across SCCs are provisional.")
    lines.extend(["", "Top 3 generation representatives"])
    for group, name in now["reps"]:
        lines.append(f"{group} · {display(name)} · {ratings[name]:,.0f}")
    lines.extend(["", "SCC1 top-five generations · full roster Elo", "Quintile boundaries · P20 / P40 / P60 / P80"])
    for group, (n, cuts) in now["bands"].items():
        lines.append(f"{group} (n={n}) · " + " / ".join(f"{v:,.0f}" for v in cuts))
    latest = stage(now["last"] or "none")
    if old and old.get("last") and old["last"] != now["last"]:
        latest = stage(old["last"]) + " → " + latest
    lines.extend(["", "Scheduler · " + latest])
    if old:
        counts = Counter(now["counts"]) - Counter(old.get("counts", {}))
        if counts:
            lines.append("New pairs · " + ", ".join(f"{k} {n}" for k, n in counts.most_common()))
    lines.extend(
        ["", *outlook(now, predictions), "", f"Pair results · {len(now['rows'])} of {now['total']} by combined Elo"]
    )
    if now["legacy"]:
        lines.append("First interval estimated from game file times.")
    if now["rows"]:
        lines.append("Sum · first slot · left agent W/D/L by leg · right agent · source")
        lines.append("* new result · – unfinished")
        lines.extend(now["rows"])
    leader = display(top[0])
    verb = "takes the lead" if old and old["scc"][0] != top[0] else "leads"
    return f"Taikyoku | {leader} {verb} | {headline}", "\n".join(lines)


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
    stamp = time.time()
    if old and "scc" not in old:
        # The old checkpoint only recorded a component count. A single SCC
        # means every rated agent belonged to it, as in the first live email.
        if old["components"] == 1:
            old["scc"] = sorted(old["ranks"], key=old["ranks"].get)
            old["sent_at"] = checkpoint.stat().st_mtime
        else:
            if deliver and stamp - checkpoint.stat().st_mtime < 86400:
                return
            old = None
    now, old, reasons = snapshot(run, old, stamp)
    if deliver and not reasons:
        print("No digest trigger. Retaining last sent snapshot.")
        return
    now["reasons"] = reasons
    build, raw = details(run, now, old, stamp)
    subject, body = render(now, old, forecast(run, build, raw))
    if not deliver:
        print(subject, body, sep="\n\n")
        return
    send(subject, body)
    baseline = {key: now[key] for key in ("run", "games", "ratings", "scc", "time", "done", "counts", "last")}
    baseline["sent_at"] = time.time()
    temp = checkpoint.with_suffix(".tmp")
    temp.write_text(json.dumps(baseline))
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
