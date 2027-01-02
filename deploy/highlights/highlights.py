"""Read-only tournament digest. Never modify games or write to GitHub."""

import datetime
import json
import os
import smtplib
import ssl
import sys
import urllib.request
from email.message import EmailMessage
from pathlib import Path
from zoneinfo import ZoneInfo


def read(path):
    return json.loads(path.read_bytes())


def save(path, data):
    temp = path.with_suffix(".tmp")
    temp.write_text(data)
    temp.replace(path)


def deliver(cfg, title, body):
    mode = cfg["delivery"]
    if mode == "local":
        return
    if mode == "ntfy":
        url = cfg["ntfy_url"]
        if not url.startswith("https://"):
            raise ValueError("ntfy requires HTTPS")
        req = urllib.request.Request(url, body.encode(), {"Title": title})
        with urllib.request.urlopen(req, timeout=20) as response:
            if response.status != 200:
                raise RuntimeError("ntfy rejected notification")
    elif mode == "email":
        msg = EmailMessage()
        msg["From"], msg["To"], msg["Subject"] = cfg["sender"], cfg["recipient"], title
        msg.set_content(body)
        with smtplib.SMTP_SSL(
            cfg["smtp_host"],
            cfg["smtp_ssl_port"],
            timeout=20,
            context=ssl.create_default_context(),
        ) as server:
            server.login(cfg["smtp_user"], cfg["smtp_password"])
            server.send_message(msg)
    else:
        raise ValueError("Unknown delivery mode")


def main():
    cfg = read(Path(sys.argv[1]))
    now = datetime.datetime.now(ZoneInfo(cfg["timezone"]))
    weekly = now.strftime("%a %H") == cfg["weekly"]
    tick = now.strftime("%Y%m%d-%H")
    if (
        "--init" not in sys.argv
        and "--preview" not in sys.argv
        and not weekly
        and now.hour not in cfg["hours"]
    ):
        return
    run = Path(os.environ["RUN_DIR"])
    fit = read(run / "order-neutral-ratings.json")
    games = {
        str(t["id"]): t
        for t in read(run / "state.json")["slots"]
        if t["status"] == "done"
    }
    if len(games) != fit["games"]:
        raise ValueError("Snapshot still updating")
    ratings = fit["ratings"]
    top = sorted(max(fit["components"], key=len), key=lambda a: -ratings[a])[:10]
    snap = json.dumps(
        {"slots": list(games), "top": top, "ratings": ratings, "tick": tick}
    )
    short, week = Path("recent.json"), Path("weekly.json")
    if "--init" in sys.argv:
        for p in [short, week]:
            if not p.exists():
                save(p, snap)
        return
    base = week if weekly else short
    old = read(base)
    if old["tick"] == tick and "--preview" not in sys.argv:
        return
    new = games.keys() - set(old["slots"])
    lines = [f"{len(new)} new games. Leader: {top[0]} ({ratings[top[0]]:.0f})."]
    if top[0] != old["top"][0]:
        lines.append("Previous leader: " + old["top"][0])
    added = ratings.keys() - old["ratings"].keys()
    if added:
        lines.append(f"{len(added)} new agents.")
    shifts = [(a, ratings[a] - old["ratings"][a]) for a in top if a in old["ratings"]]
    for a, d in sorted(shifts, key=lambda x: -abs(x[1]))[:2]:
        if abs(d) >= cfg["elo_change"]:
            lines.append(f"{a} {d:+.0f} to {ratings[a]:.0f}.")
    notable = []
    for slot in new:
        t = games[slot]
        a, b = t["model_a"], t["model_b"]
        if t["score_a"] == 0:
            a, b = b, a
        if t["score_a"] == 0.5 or b not in old["top"]:
            continue
        gap = old["ratings"][b] - old["ratings"].get(a, old["ratings"][b])
        if gap >= cfg["upset_gap"] or b == old["top"][0]:
            notable.append((gap, slot, a, b))
    for _, slot, a, b in sorted(notable, reverse=True)[:2]:
        lines.append(f"Slot {slot}: {a} beat {b}.")
    if weekly:
        lines.extend(f"#{i} {a} {ratings[a]:.0f}" for i, a in enumerate(top[:5], 1))
    if len(lines) == 1 and "--preview" not in sys.argv:
        return
    title = "Ultimate Shogi " + ("weekly digest" if weekly else "highlights")
    body = "\n".join(lines) + "\nhttps://github.com/yetiowin805/taikyoku_shogi/pull/403"
    if "--preview" in sys.argv:
        print(body)
        return
    save(Path(tick + ".txt"), body)
    deliver(cfg, title, body)
    save(base, snap)
    if weekly:
        save(short, snap)
    for path in Path(".").glob("????????-??.txt"):
        if now.timestamp() - path.stat().st_mtime > 45 * 86400:
            path.unlink()


if __name__ == "__main__":
    main()
