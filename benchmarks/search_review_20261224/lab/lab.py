"""Run small, matched position comparisons with the tournament's tactical tree worker."""

import argparse
import gzip
import hashlib
import json
import os
import platform
import subprocess
import sys
import tempfile
import urllib.request
from contextlib import contextmanager
from pathlib import Path

HERE = Path(__file__).resolve().parent
AGENTS = json.loads((HERE / "agents.json").read_text())
CASES = {row["id"]: row for row in json.loads((HERE / "cases.json").read_text())}
WORKER = HERE / "tactical_tree_worker"
NETWORK = HERE / "agents" / "s3ao-p01.nnue"
RELEASE = "https://github.com/yetiowin805/taikyoku_shogi/releases/download/search-lab-20261224"
NET_SHA = "efdcf1a94bb924507d29fc44bcb0359225843c192185f9266ac824a2f895cf2d"
WORKER_SHA = HERE / "worker.sha256"


def fetch(name, dest, digest):
    if dest.exists():
        with dest.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != digest:
                raise ValueError(
                    f"Unexpected checksum at {dest}. Move it aside before fetching."
                )
        print(f"Already present: {dest.name}")
        return
    print(f"Downloading {name}", flush=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        staged = Path(tmp) / name
        h = hashlib.sha256()
        with (
            urllib.request.urlopen(f"{RELEASE}/{name}", timeout=90) as src,
            staged.open("wb") as out,
        ):
            while chunk := src.read(256 * 1024):
                h.update(chunk)
                out.write(chunk)
        if h.hexdigest() != digest:
            raise ValueError(f"Checksum mismatch for {name}")
        if dest == WORKER:
            staged.chmod(0o755)
        os.replace(staged, dest)


def agent_path(alias):
    path = HERE / "agents" / f"{alias}.json"
    if json.loads(path.read_text())["weights"].get("nnue") and not NETWORK.is_file():
        raise ValueError(
            f"{alias} needs s3ao-p01.nnue. Run 'python3 lab.py fetch --network' first."
        )
    return str(path)


@contextmanager
def worker(case):
    slot, ply = case.split("-")
    if not WORKER.is_file():
        raise ValueError(
            "Missing tactical_tree_worker. Run 'python3 lab.py fetch' or supply a local build."
        )
    with tempfile.TemporaryDirectory() as tmp:
        game = Path(tmp) / "prefix.json"
        game.write_bytes(
            gzip.decompress((HERE / "records" / f"{slot}.json.gz").read_bytes())
        )
        command = [WORKER, game, ply, agent_path("balanced-mat")]
        env = {k: v for k, v in os.environ.items() if not k.startswith("TAIKYOKU_AB_")}
        with subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env
        ) as proc:

            def receive():
                line = proc.stdout.readline()
                if not line:
                    raise ValueError(
                        "Worker exited without a response. Check its diagnostics above."
                    )
                reply = json.loads(line)
                if reply["event"] == "error":
                    raise ValueError(reply["error"])
                return reply

            def query(op, alias="balanced-mat", **params):
                request = dict(
                    version=1, id=case, op=op, model=agent_path(alias), **params
                )
                print(json.dumps(request), file=proc.stdin, flush=True)
                events = []
                while True:
                    reply = receive()
                    if reply["event"] == "complete":
                        return reply, events
                    events.append(reply)

            try:
                ready = receive()
                if ready["event"] != "ready":
                    raise ValueError("Worker failed to initialize")
                yield ready["actual"], query
            finally:
                proc.stdin.close()


def inspect_line(query, recorded, steps):
    path = []
    labels = []
    for step in [*steps, None]:
        state, _ = query("inspect", path=path)
        legal = state["legal"]
        actual = (
            recorded[len(path)]
            if recorded[: len(path)] == path and len(path) < len(recorded)
            else None
        )
        played = next((i for i, x in enumerate(legal, 1) if x["move"] == actual), None)
        if step is None:
            return state, played, path, labels
        index = played if step == "played" else int(step)
        if not index or not 1 <= index <= len(legal):
            raise ValueError(
                f"No {step!r} continuation here. Use --legal at this position."
            )
        path.append(legal[index - 1]["move"])
        labels.append(legal[index - 1]["label"])


def describe(row):
    swing = (
        f"  four actions later {row['later_score']:+}" if "later_score" in row else ""
    )
    return (
        f"{row['id']:12} {row['tag']:7} {row['player']:8} {row['side']:5}  "
        f"static {row['static']:+6}  searched {row['score']:+6}  d{row['depth']}{swing}"
    )


def run(args):
    row = CASES[args.case]
    with worker(args.case) as (recorded, query):
        state, played, path, labels = inspect_line(query, recorded, args.after)
        legal = state["legal"]

        def name(move):
            if move is None:
                return "none"
            for i, item in enumerate(legal, 1):
                if move == item["move"]:
                    return f"{i} ({item['label']})"
            raise ValueError("Worker returned a move outside the legal list")

        result = {
            "source": row,
            "after": labels,
            "played": played,
            "legal_count": len(legal),
            "results": {},
        }
        if not args.json:
            print("Recorded root · scores favor Black when positive")
            print(describe(row))
            if path:
                print("After", " ".join(labels))
            print(
                "Black" if state["turn"] == 1 else "White",
                "to move ·",
                len(legal),
                "legal moves",
            )
            if state["terminal"] is not None:
                print("Terminal result for Black", state["terminal"])
            if played:
                print("Played", name(legal[played - 1]["move"]))
        if args.legal:
            if args.json:
                print(json.dumps({**result, "legal": legal}))
            else:
                for i, item in enumerate(legal, 1):
                    print(
                        f"{i:4} {item['label']}", "capture" if item["capture"] else ""
                    )
            return

        for alias in args.agents or [row["player"]]:
            ev, _ = query("evaluate", alias, path=path)
            entry = {"evaluation": ev}
            result["results"][alias] = entry
            if state["terminal"] is not None:
                entry["terminal"] = state["terminal"]
            if not args.json:
                print(
                    f"{alias:14} material {ev['material_black']:+}  static {ev['static_black']:+}"
                )
            if args.static or state["terminal"] is not None:
                continue
            opts = {"depth": args.depth, "time_ms": args.ms, "path": path}
            if args.q_only:
                final, _ = query("quiescence_probe", alias, **opts)
                entry["standalone_q"] = final
                if not args.json:
                    print(
                        f"  standalone q {final['score_black']:+}  {final['q_nodes']} nodes  aborted={final['aborted']}"
                    )
                continue
            if args.q_depth is not None:
                opts["quiescence_depth"] = args.q_depth
            final, iterations = query("search", alias, **opts)
            for item in [*iterations, final]:
                item["choice"] = name(item.get("best"))
            entry.update(iterations=iterations, search=final)
            if not args.json:
                for it in iterations:
                    print(
                        f"  d{it['depth']}  {it['score_black']:+6}  {it['choice']}  {it['nodes']} nodes"
                    )
                print(
                    f"  selected d{final['selected_depth']}  {final['choice']}  "
                    f"{final['nodes']} nodes ({final['q_nodes']} q)  {final['elapsed_ms']} ms"
                    + ("  interrupted" if final["aborted"] else "")
                )
        if args.json:
            print(json.dumps(result))


def check(network):
    for case, row in CASES.items():
        with worker(case) as (recorded, query):
            state, played, _, _ = inspect_line(query, recorded, [])
            side = "Black" if state["turn"] == 1 else "White"
            if side != row["side"] or not played or state["terminal"] is not None:
                raise ValueError(f"{case} does not replay to the recorded decision")
    print(f"Replayed {len(CASES)} positions and verified the recorded moves.")
    with worker(next(iter(CASES))) as (_, query):
        for alias in AGENTS:
            if not network and not alias.endswith("-mat"):
                continue
            reply, _ = query("search", alias, depth=1, time_ms=5000)
            if not reply.get("best") or reply["completed_depth"] < 1:
                raise ValueError(f"{alias} did not finish a single iteration")
            print(alias, "ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for cmd in ("fetch", "check"):
        sub = commands.add_parser(cmd)
        sub.add_argument(
            "--network",
            action="store_true",
            help="Include the 495 MiB network or agents using it",
        )
    catalog = commands.add_parser("list")
    catalog.add_argument("--tag", choices=sorted({c["tag"] for c in CASES.values()}))
    catalog.add_argument(
        "--player", choices=sorted({c["player"] for c in CASES.values()})
    )
    probe = commands.add_parser("run")
    probe.add_argument("case", help="Slot and one-based action index from list")
    probe.add_argument(
        "--agents", nargs="+", choices=AGENTS, help="Defaults to the recorded player"
    )
    probe.add_argument(
        "--after",
        nargs="+",
        default=[],
        help="Follow move numbers from --legal or the word played",
    )
    probe.add_argument(
        "--depth",
        type=int,
        default=3,
        help="Maximum search depth, or standalone q depth",
    )
    probe.add_argument(
        "--ms", type=int, default=1000, help="Search budget per agent in milliseconds"
    )
    probe.add_argument(
        "--json", action="store_true", help="Include detailed worker events"
    )
    mode = probe.add_mutually_exclusive_group()
    mode.add_argument(
        "--legal",
        action="store_true",
        help="List legal moves and their one-based numbers",
    )
    mode.add_argument(
        "--static",
        action="store_true",
        help="Compare material and static evaluation only",
    )
    mode.add_argument(
        "--q-only",
        action="store_true",
        help="Probe quiescence outside the regular search",
    )
    mode.add_argument(
        "--q-depth",
        type=int,
        help="Override the regular search's configured quiescence depth",
    )
    args = parser.parse_args()
    if args.command == "list":
        for row in CASES.values():
            if (not args.tag or row["tag"] == args.tag) and (
                not args.player or row["player"] == args.player
            ):
                print(describe(row))
    elif args.command == "fetch":
        if not WORKER.exists() and (
            sys.platform != "linux" or platform.machine() != "x86_64"
        ):
            raise ValueError(
                "Build the worker for your platform and place it beside lab.py first."
            )
        if not WORKER.exists():
            fetch(
                "tactical_tree_worker-linux-x86_64",
                WORKER,
                WORKER_SHA.read_text().strip(),
            )
        if args.network:
            fetch(NETWORK.name, NETWORK, NET_SHA)
    elif args.command == "check":
        check(args.network)
    else:
        if args.case not in CASES:
            parser.error("Unknown case. Run 'python3 lab.py list' for available IDs.")
        if not 1 <= args.depth <= 8 or not 1 <= args.ms <= 60000:
            parser.error("Use depth 1–8 and a budget of 1–60000 ms.")
        if args.q_depth is not None and not 0 <= args.q_depth <= 8:
            parser.error("Use a quiescence depth of 0–8.")
        run(args)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as exc:
        sys.exit(f"Search lab: {exc}")
