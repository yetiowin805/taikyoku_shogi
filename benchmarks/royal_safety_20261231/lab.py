"""Prepare agents, start positions and match jobs for the royal safety lab. Standard library only."""

import argparse
import json
import lzma
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
SWITCHES = {"jump": 3, "check": 1024, "hunt": 32, "armed": 512, "reopen": 448}


def starts():
    with lzma.open(HERE / "starts.jsonl.xz", "rt") as f:
        for line in f:
            yield json.loads(line)


def agent(args):
    """Add lab switches to a checkpoint, for example `jump+hunt`."""
    checkpoint = json.loads(args.base.read_text())
    lab = {"flags": sum(SWITCHES[name] for name in args.switches.split("+")), "mateable": args.mateable}
    checkpoint["weights"]["lab"] = lab
    checkpoint["name"] = args.out.stem
    args.out.write_text(json.dumps(checkpoint))


def pool(args):
    """One file per position, as `--starts DIR` expects."""
    args.out.mkdir(parents=True)
    for start in starts():
        (args.out / f"{start['id']}.json").write_text(json.dumps(start["position"]))


def jobs(args):
    """Write games.jsonl and jobs.jsonl for `royal_lab match`, both colors from every start."""
    args.out.mkdir(parents=True)
    blank = {"format_version": 2, "seed": 0, "black": {"name": "ab"}, "white": {"name": "ab"}}
    with open(args.out / "games.jsonl", "w") as games, open(args.out / "jobs.jsonl", "w") as work:
        for start in list(starts())[: args.starts]:
            board = {"kind": "position", "position": start["position"]}
            game = {**blank, "game_id": start["id"], "start": board, "moves": [], "result": None}
            print(json.dumps(game), file=games)
            for black in (True, False):
                job = {"slot": start["id"], "turn": 0, "black": black, "ms": args.ms, "cap": args.cap}
                job["candidate"], job["opponent"] = str(args.candidate), str(args.opponent)
                print(json.dumps(job), file=work)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(required=True)
    a = actions.add_parser("agent", help=agent.__doc__)
    a.add_argument("base", type=pathlib.Path)
    a.add_argument("out", type=pathlib.Path)
    a.add_argument("switches", help="any of jump, check, hunt, armed and reopen, joined by +")
    a.add_argument("--mateable", type=int, default=0, help="points for a last royal a jump could mate")
    a.set_defaults(run=agent)
    p = actions.add_parser("starts", help=pool.__doc__)
    p.add_argument("out", type=pathlib.Path)
    p.set_defaults(run=pool)
    j = actions.add_parser("jobs", help=jobs.__doc__)
    j.add_argument("candidate", type=pathlib.Path)
    j.add_argument("opponent", type=pathlib.Path)
    j.add_argument("out", type=pathlib.Path)
    j.add_argument("--starts", type=int, default=435)
    j.add_argument("--ms", type=int, default=200)
    j.add_argument("--cap", type=int, default=120)
    j.set_defaults(run=jobs)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
