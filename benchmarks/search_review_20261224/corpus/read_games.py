"""Stream full tournament records or write one replayable game to stdout."""

import argparse
import json
import lzma
import sys
from pathlib import Path

ARCHIVE = Path(__file__).with_name("games.columns.jsonl.xz")


def rows(columns):
    return [
        {key: value for key, value in zip(columns, row, strict=True) if value is not None}
        for row in zip(*columns.values(), strict=True)
    ]


def iter_games(*, recent_only=False):
    with lzma.open(ARCHIVE, "rt", encoding="utf-8") as source:
        for line in source:
            game = json.loads(line)
            if recent_only and not game["recent"]:
                continue
            for section in (game, game["stats"]["clock"]):
                section["moves"] = rows(section["moves"])
            yield game


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("slot", type=int, help="Tournament slot, e.g. 17341")
    args = parser.parse_args()
    for game in iter_games():
        if game["slot"] == args.slot:
            json.dump(game, sys.stdout)
            print()
            return
    parser.error(f"Slot {args.slot} is absent from this snapshot")


if __name__ == "__main__":
    main()
