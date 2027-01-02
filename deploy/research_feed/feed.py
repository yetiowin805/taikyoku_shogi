"""Hourly, read-only snapshot of the live tournament into a single dedicated PR."""

import argparse
import collections
import json
import lzma
import math
import random
import re
import subprocess
import time
import urllib.request
from pathlib import Path

REPO = "yetiowin805/taikyoku_shogi"
BRANCH = "codex/rolling-research"
OUT = Path("benchmarks/rolling_research")
HOUR = 3600


def read(path):
    return json.loads(path.read_bytes())


def utc(t):
    return time.strftime("%Y-%m-%d %H:%M UTC", time.gmtime(t))


def dump(obj):
    text = json.dumps(obj, allow_nan=False, separators=(",", ":"))
    if any(token in text for token in ("/mnt/", "/opt/", "/home/", "/root/", "://", "../")):
        raise ValueError("Unexpected path in export")
    return text


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def check_branch(number):
    with urllib.request.urlopen(f"https://api.github.com/repos/{REPO}/pulls/{number}", timeout=30) as response:
        pr = json.load(response)
    if pr["state"] != "open":
        print("PR closed. No publication.")
        raise SystemExit
    if pr["head"]["repo"]["full_name"] != REPO or pr["head"]["ref"] != BRANCH or pr["base"]["ref"] != "main":
        raise ValueError("Unexpected PR identity")
    remote = git("ls-remote", "--exit-code", "origin", f"refs/heads/{BRANCH}").split()[0]
    if git("branch", "--show-current") != BRANCH or remote != git("rev-parse", "HEAD"):
        raise ValueError("Research branch moved. Review before resuming.")


def record(game, meta):
    original = read(Path(game["game_path"]))
    if original["format_version"] != 2 or original["rules_version"] != "piece_rules351":
        raise ValueError("Review the new record schema before publication")
    data = {k: original[k] for k in ("format_version", "rules_version", "seed", "start", "moves", "result", "stats")}
    data["game_id"] = f"slot{meta['slot']}"
    for side in ("black", "white"):
        player = original[side]
        data[side] = {"name": meta[side], "depth": player["depth"]}
        meta[side + "_engine"] = player["engine_sha256"]
    meta["plies"] = len(data["moves"])
    meta["result"] = data["result"]
    return {"meta": meta, "game": data}


def select(state, fit, run, old, prior, now):
    done = {t["id"]: t for t in state["slots"] if t["status"] == "done"}
    if len(done) != fit["games"]:
        raise ValueError("Results and fit out of sync")
    if not prior.issubset(done):
        raise ValueError("A published result disappeared. Review the ledger.")
    groups = fit["retirement"]["generations"]
    gen = {a: k for k, v in groups.items() for a in v["members"]}
    ratings = fit["ratings"]
    if not all(re.fullmatch(r"[a-zA-Z0-9_.+-]+", a) for a in [*gen, *groups]):
        raise ValueError("Unexpected identifier")
    largest = max(fit["components"], key=len)
    top = sorted(largest, key=lambda a: (-ratings[a], a))[:10]
    recent = state["adaptive"]["generation_order"][-1]
    engine = read(run / "analysis/active-engine.json")["engine_sha256"]
    latest = [done[i] for i in sorted(done.keys() - prior)]
    outsiders = sorted((a for a in largest if gen[a] != recent), key=lambda a: -ratings[a])[:20]
    focus = strong = 0
    for t in latest:
        a, b = t["model_a"], t["model_b"]
        if recent in (gen[a], gen[b]):
            focus += 1
            strong += int(a in outsiders or b in outsiders)
    reasons = []
    if not old:
        reasons.append("initial snapshot")
    else:
        if recent != old["generation"] or set(gen) != set(old["ratings"]):
            reasons.append("roster change")
        if engine != old["engine"]:
            reasons.append("engine rollout")
        if len(fit["components"]) != old["components"]:
            reasons.append("rating component count changed")
        if top[0] != old["top"][0]:
            reasons.append("new leader")
        elif any(abs(ratings[a] - old["ratings"].get(a, ratings[a])) >= 100 for a in top):
            reasons.append("100+ Elo movement in the top ten")
        q_results = []
        for t in latest:
            a, b = t["model_a"], t["model_b"]
            if gen[a] == gen[b] == "policy_v7" and a.endswith("Q") != b.endswith("Q"):
                q_results.append((2 * t["score_a"] - 1) * (1 if a.endswith("Q") else -1))
        if len(q_results) >= 12 and abs(sum(q_results)) >= 8:
            reasons.append("large Q/non-Q score difference")
        if focus >= 100:
            reasons.append("100+ latest-generation games")
        if strong >= 10:
            reasons.append("10+ games against the top 20 outside the latest generation")
        if len(latest) >= 200 or (latest and now - old["timestamp"] >= 24 * HOUR):
            reasons.append("200 new results or daily catch-up")
    return (
        latest,
        reasons,
        dict(
            timestamp=now,
            completed=len(done),
            generation=recent,
            engine=engine,
            components=len(fit["components"]),
            ratings=ratings,
            groups=gen,
            top=top,
            focus_games=focus,
            strong_games=strong,
            reasons=reasons,
        ),
    )


def sample(games, info):
    """Use a uniform control sample first, then distinct matchups for highlights."""
    ratings, gen = info["ratings"], info["groups"]
    picks = {}
    seen = set()

    def take(pool, n, reason, diverse=True):
        for t in pool:
            key = tuple(sorted((t["model_a"], t["model_b"])))
            if t["id"] in picks or (diverse and key in seen):
                continue
            picks[t["id"]] = reason
            seen.add(key)
            n -= 1
            if not n:
                break

    def strength(t):
        return min(ratings[t["model_a"]], ratings[t["model_b"]])

    def upset(t):
        gap = ratings[t["model_a"]] - ratings[t["model_b"]]
        return gap * (1 - 2 * t["score_a"])

    take(random.Random(info["timestamp"]).sample(games, min(3, len(games))), 3, "random", False)
    strong = sorted(games, key=strength, reverse=True)
    outside = [
        t for t in strong if (gen[t["model_a"]] == info["generation"]) != (gen[t["model_b"]] == info["generation"])
    ]
    take(outside, 3, "external")
    take(sorted([t for t in games if upset(t) > 0], key=upset, reverse=True), 3, "upset")
    take(strong, 12 - len(picks), "strong")
    return picks


def render(state, games, old, info, now, elapsed):
    gen, ratings = info["groups"], info["ratings"]
    focus = info["generation"]
    pairs = {i: p for p in state["adaptive"]["pairs"] for i in p["slot_ids"]}
    scores = collections.defaultdict(collections.Counter)
    tag = str(now)
    path = OUT / f"{tag}.jsonl.xz"
    brief = []
    picks = sample(games, info)
    results = []
    with lzma.open(path, "wt", preset=2) as stream:
        for t in games:
            a, b = t["model_a"], t["model_b"]
            black, white = (a, b) if t["a_is_black"] else (b, a)
            pair = pairs[t["id"]]
            meta = dict(slot=t["id"], pair=min(pair["slot_ids"]), black=black, white=white, reason=pair["reason"])
            packet = record(t, meta)
            results.append(dict(meta, selection=picks.get(t["id"])))
            if t["id"] in picks:
                print(dump(packet), file=stream)
            if gen[a] != focus and gen[b] != focus:
                continue
            if gen[a] != focus:
                a, b = b, a
            result = meta["result"]
            if gen[b] == focus:
                if focus == "policy_v7" and a.endswith("Q") != b.endswith("Q"):
                    if b.endswith("Q"):
                        a, b = b, a
                    group = "Q vs non-Q within policy_v7"
                else:
                    continue
            else:
                group = gen[b] + (" Early" if b.endswith("_Early") else "")
                brief.append((ratings[b], t["id"], a, b, result, black))
            outcome = "D" if result == "Draw" else ("W" if (result == "BlackWins") == (a == black) else "L")
            scores[group][outcome] += 1
    if path.stat().st_size > 45_000_000:
        raise ValueError("Oversized research batch. Split manually.")
    index = OUT / f"{tag}.results.jsonl"
    index.write_text("".join(dump(row) + "\n" for row in results))
    info.update(results=index.name, replays=len(picks))
    # Estimate a publication window, conditional on recent pace and unchanged scheduling.
    tick = now // HOUR * HOUR + 12 * 60
    if now > tick + 180:
        tick += HOUR
    floor = tick + 4 * HOUR
    guesses = [24]
    for n, target in [(len(games), 200), (info["focus_games"], 100), (info["strong_games"], 10)]:
        if n:
            guesses.append(math.ceil(target * elapsed / (HOUR * n)))
    forecast = max(4, min(guesses))
    info.update(
        batch=path.name,
        new_games=len(games),
        earliest_utc=utc(floor),
        estimated_utc=utc(tick + forecast * HOUR),
        estimated_unix=tick + forecast * HOUR,
    )
    lines = [
        "# Rolling tournament research · keep this feed open",
        f"**Updated {utc(now)}** · {info['completed']:,} completed games · {len(games)} new",
        f"**Next update likely around {info['estimated_utc']}** at this pace. Earliest window {utc(floor)}.",
        "Checks run hourly at :12 UTC. Publication requires four hours since the previous push. "
        "A change in leader, roster, connectivity or build may bring the next update forward to that window. "
        "Quiet periods may run longer. [Latest metadata](latest.json) · [How to read the feed](FORMAT.md)",
        "Published for " + ", ".join(info["reasons"]) + ".",
        f"[All results]({index.name}) · [{len(picks)} selected replays]({path.name}). "
        "Use all results for rates. Only the random subset is sampled without regard to matchup or outcome. "
        "Request additional positions or replays by slot in a research PR.",
        f"## {focus} in this batch",
        f"{info['focus_games']} games involving this generation. {info['strong_games']} against the current "
        "top 20 outside it in the largest rating component. Records are wins, draws and losses.",
    ]
    for label, x in sorted(scores.items()):
        lines.append(f"- {label} · {x['W']}–{x['D']}–{x['L']}")
    lines += ["", "## Leaders in the largest component", ""]
    for a in info["top"]:
        delta = f"{ratings[a] - old['ratings'][a]:+.0f}" if old and a in old["ratings"] else "new"
        lines.append(f"- `{a}` · {ratings[a]:.0f} ({delta})")
    if brief:
        lines += ["", "## Games against the highest-rated outside opponents", ""]
        for rating, slot, a, b, result, black in sorted(brief, reverse=True)[:6]:
            lines.append(f"- {slot} · `{a}` as {'Black' if a == black else 'White'} vs `{b}` ({rating:.0f}) · {result}")
    lines += [
        "",
        "Adaptive scheduling and thin links between groups can exaggerate rating differences. "
        "These results describe the sample. They do not isolate the effect of an individual setting.",
    ]
    (OUT / "README.md").write_text("\n\n".join(lines[:7]) + "\n\n" + "\n".join(lines[7:]) + "\n")
    (OUT / "latest.json").write_text(dump(info) + "\n")
    with (OUT / "history.jsonl").open("a") as f:
        print(dump(dict(batch=path.name, results=index.name, slots=[t["id"] for t in games], timestamp=now)), file=f)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("run", type=Path)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("--pr", type=int)
    parser.add_argument("--initialize", action="store_true")
    args = parser.parse_args()
    if bool(args.pr) == args.initialize:
        parser.error("Specify --pr or --initialize")
    latest = OUT / "latest.json"
    old = read(latest) if latest.exists() else None
    if args.initialize == bool(old):
        raise ValueError("Unexpected initialization state")
    stamp = Path(".git/feed-published")
    if old:
        check_branch(args.pr)
        if git("status", "--porcelain"):
            raise ValueError("Inspect uncommitted research files before resuming")
        remaining = int(stamp.read_text()) + 4 * HOUR - time.time()
        if remaining > 180:
            print("No change. Four-hour cooldown.")
            return
        if remaining > 0:
            time.sleep(remaining + 1)
    prior = set(read(args.baseline))
    if old:
        for line in (OUT / "history.jsonl").read_text().splitlines():
            prior.update(json.loads(line)["slots"])
    now = int(time.time())
    state = read(args.run / "state.json")
    fit = read(args.run / "order-neutral-ratings.json")
    games, reasons, info = select(state, fit, args.run, old, prior, now)
    if not reasons:
        print("Below threshold", len(games), "games since publication")
        return
    elapsed = now - (old["timestamp"] if old else int(args.baseline.stat().st_mtime))
    render(state, games, old, info, now, elapsed)
    if args.initialize:
        print("Initial export", info["completed"], len(games))
        return
    source = Path("deploy/research_feed/feed.py")
    installed = Path(__file__).resolve()
    if installed.parent == Path("/opt/ts-research-feed"):
        source.write_bytes(installed.read_bytes())
        (OUT / "FORMAT.md").write_bytes(installed.with_name("FORMAT.md").read_bytes())
    git("add", "--", str(OUT), str(source))
    paths = git("diff", "--cached", "--name-only").splitlines()
    if not paths or any(Path(path).parent != OUT and Path(path) != source for path in paths):
        raise ValueError("Unexpected staged changes")
    check_branch(args.pr)
    git("commit", "-m", f"Research through {info['completed']} games · {', '.join(reasons)}")
    git("push", "origin", f"HEAD:refs/heads/{BRANCH}")
    stamp.write_text(str(math.ceil(time.time())))
    print("Updated", info["completed"], info["reasons"])


if __name__ == "__main__":
    main()
