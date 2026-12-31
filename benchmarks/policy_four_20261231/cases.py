"""Find examples and comparison cases. All future information is for analysis only."""

import argparse
import json
from collections import defaultdict
from statistics import median

import kit

PROMOTIONS = {
    "ViceGeneral",
    "FreeKing",
    "FireGeneral",
    "ChariotSoldier",
    "PoisonousSerpent",
    "Capricorn",
    "Peacock",
    "OldKite",
    "WaterGeneral",
}


def cases(meta, game, history):
    """Ply p always means the board before move p. UID is a start square, even after promotion."""
    moves = game["moves"]
    actions = defaultdict(list)
    removed = {}
    for move, event in zip(moves, history, strict=True):
        side = move["color"]
        victims = event["removed"]
        enemy = sum(x["color"] != side for x in victims)
        p = event["ply"]
        actions[event["uid"]].append((p, enemy, len(victims) - enemy))
        for victim in victims:
            removed[victim["uid"]] = p
        if not event["survives"]:
            removed[event["uid"]] = p

    for move, event in zip(moves, history, strict=True):
        p, uid, piece = event["ply"], event["uid"], event["piece"]
        base = dict(
            slot=meta["slot"],
            ply=p,
            color=move["color"],
            uid=uid,
            piece=piece,
            route=event["route"],
            static_black=move.get("static_eval"),
        )
        if move["promoted"] and piece in PROMOTIONS:
            after = [(e, f) for j, e, f in actions[uid] if p < j <= p + 60]
            yield dict(
                **base,
                kind="promotion",
                removed_at=removed.get(uid),
                observed=min(60, len(moves) - p),
                later_moves=len(after),
                enemy=sum(e for e, _ in after),
                friendly=sum(f for _, f in after),
            )
        if not event["removed"] and not move["promoted"] and event["survives"]:
            following = [(j, e, f) for j, e, f in actions[uid] if p < j <= p + 12]
            if following and max(e for _, e, _ in following) >= 5:
                yield dict(**base, kind="setup", following=following)

    if game["result"] == "Draw":
        return
    sign = 1 if game["result"] == "BlackWins" else -1
    end = len(moves)
    while end and sign * (moves[end - 1].get("eval") or 0) >= 500_000:
        end -= 1
    leads = [sign * q["static_eval"] for q in moves[max(0, end - 20) : end] if q.get("static_eval") is not None]
    yield dict(
        kind="finish",
        slot=meta["slot"],
        ply=len(moves),
        piece=history[-1]["piece"],
        winner_lead=median(leads) if leads else None,
        mate_plies=len(moves) - end,
    )
    if end >= 300:
        gg = [0, 0]
        other = [0, 0]
        for q, e in zip(moves[100:300], history[100:300], strict=True):
            tally = gg if e["piece"] == "GreatGeneral" else other
            winner = (q["color"] == "Black") == (sign == 1)
            tally[int(not winner)] += sum(v["color"] != q["color"] for v in e["removed"])
        yield dict(kind="generals", slot=meta["slot"], ply=101, gg=gg, other=other)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("setup", "promotion", "finish", "generals", "all"))
    parser.add_argument("split", choices=(*kit.SPLITS, "all"))
    parser.add_argument("--slot", type=int)
    args = parser.parse_args()
    split = None if args.split == "all" else args.split
    for (meta, game), (other, history) in zip(kit.games(split, args.slot), kit.events(split, args.slot), strict=True):
        if meta != other:
            raise ValueError("Index mismatch")
        for row in cases(meta, game, history):
            if args.kind in ("all", row["kind"]):
                print(json.dumps(row))


if __name__ == "__main__":
    main()
