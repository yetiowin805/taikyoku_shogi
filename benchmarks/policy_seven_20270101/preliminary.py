"""Describe completed v7 games across the two January 1 snapshots, counting each game once."""

import argparse
import collections

import kit


def results():
    frozen = kit.index()
    supplement = kit.update.index()
    settings = kit.settings(include_update=True)
    groups = {}
    for name, model in settings.items():
        if not name.startswith("pol7_"):
            continue
        weights = model["weights"]
        early = weights["ready_capture"].get("early_stops", False)
        safe = weights["policy_v1"].get("safe_promotions", False)
        groups[name] = ("E" if early else "") + ("Q" if safe else "") or "plain"

    def cohort(name):
        if name in groups:
            return "v7"
        if name.startswith("pol6_") and name.endswith("_Early"):
            return "v6 Early"
        return name

    counters = collections.defaultdict(collections.Counter)
    pairings = collections.defaultdict(list)
    seen = set()
    for game in frozen["games"] + supplement["games"]:
        black, white = game["black"], game["white"]
        if game["slot"] in seen:
            raise ValueError(f"Duplicate slot {game['slot']}")
        seen.add(game["slot"])
        if "v7" not in (cohort(black), cohort(white)):
            continue
        pairings[game["pair"]].append(game["slot"])
        score = {"BlackWins": 1, "WhiteWins": -1, "Draw": 0}[game["result"]]
        if black in groups and white in groups:
            counters["internal (Black perspective)"][score] += 1
            if ("Q" in groups[black]) == ("Q" in groups[white]):
                continue
            if "Q" in groups[white]:
                black, score = white, -score
            counters["any Q vs non-Q"][score] += 1
            counters[f"{groups[black]} only vs non-Q"][score] += 1
        else:
            if white in groups:
                black, white, score = white, black, -score
            opponent = cohort(white)
            counters[f"all vs {opponent}"][score] += 1
            if opponent == "v6 Early":
                counters[f"{groups[black]} vs v6 Early"][score] += 1

    print("Games per v7 pairing", collections.Counter(map(len, pairings.values())))
    for label, records in sorted(counters.items()):
        print(label, "W/D/L", records[1], records[0], records[-1])


# Array plies, not the move_number attribute. These games were selected after seeing results.
CASES = {
    22815: [128, 375, 797, 807, 815, 816, 817, 818, 819],
    22816: [75, 76, 77, 78, 79, 80, 82, 83, 84, 118, 148],
    22841: [35, 191, 195, 197, 199, 203, 218, 219, 220, 221],
    22842: [18, 73, 77, 78, 79, 80, 81, 82],
}


def traces():
    for number, plies in CASES.items():
        meta, game = next(kit.update.games(slot=number))
        _, events = next(kit.update.events(slot=number))
        print(number, meta["black"], meta["white"], meta["result"], meta["split"])
        for ply in plies:
            move, event = game["moves"][ply - 1], events[ply - 1]
            lost = [r["piece"] for r in event["removed"] if r["color"] != move["color"]]
            print(ply, event["piece"], event["route"], move["eval"], "victims", len(lost), *lost[:3])
        if number == 22816:
            uid = events[81]["uid"]
            raid = [event for event in events[81:148] if event["uid"] == uid]
            print(
                "Great General",
                uid,
                "moves",
                len(raid),
                "removals",
                collections.Counter(r["color"] for event in raid for r in event["removed"]),
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--traces", action="store_true", help="also print selected moves with Black-positive scores")
    args = parser.parse_args()
    results()
    if args.traces:
        traces()
