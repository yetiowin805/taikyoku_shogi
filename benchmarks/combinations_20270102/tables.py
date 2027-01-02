"""Print the tables of this study with the first study's code. Needs numpy and pandas."""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "combinations_20270101"))
from tables import matches, screen  # noqa: E402 - needs the path above

PARTS = ("open lines", "captures", "formation", "promotions", "soldier", "generals forward")

if __name__ == "__main__":
    screen(HERE, 11, PARTS)
    matches(HERE, (11,))
