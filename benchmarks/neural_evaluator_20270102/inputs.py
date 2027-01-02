"""What could teach the table more? Percent of the error removed on unseen games, for each change of model or input.

python3 inputs.py models SELF... TOURNAMENT      hidden units, exact squares and twelve states
python3 inputs.py royals SELF... TOURNAMENT      royals left on each side, and the distance to the nearest royal
python3 inputs.py defended SELF... TOURNAMENT    whether an attacked piece is defended. Needs files of `mini_lab defend`
python3 inputs.py searches NAME SHALLOW DEEP     a search of the board itself next to the table NAME, on the same boards

Works in the directory of lab.py's training runs. The last file holds tournament games. As in lab.py, write FILE@NAME if the
games were played by the learned agent NAME. Every model trains on all boards outside the test games.
"""

import sys

import numpy as np

import lab

KING, CROWN_PRINCE = 0, 7
AHEAD = (6, 18, 30, 60, 90)


def defended_states(facts, _flags, step=10**7):
    """Free or stuck, and: safe, undefended, or defended and taken by a piece under 8 points, under 64, or dearer."""
    out = np.empty(len(facts), np.uint8)
    for a in range(0, len(facts), step):
        moves, takers, cheapest, defended = facts[a : a + step].view(np.uint8).reshape(-1, 4).T
        danger = np.where(takers == 0, 0, np.where(defended == 0, 1, 2 + np.digitize(cheapest, [48, 96])))
        out[a : a + step] = (moves > 0) + 2 * danger
    return out


class Trial:
    def __init__(self, files, flags="yesno"):
        self.boards = b = lab.Boards(files, flags)
        self.labels = b.target("relabeled")
        self.labels[~b.usable | b.test] = np.nan
        self.tournament = b.file == len(files) - 1

    def show(self, name, states, tabs="krs", hidden=0):
        states.astype(np.uint8).tofile("boards/state.u8")
        guess = lab.fit(self.labels, "trial", tabs=tabs, w=hidden, ep=3, lr=0.002, wd=0.02, th=4)
        ours = lab.report(self.boards, guess, ~self.tournament, AHEAD)
        theirs = lab.report(self.boards, guess, self.tournament, AHEAD)
        print(name.ljust(28), "self-play", ours, "| tournament", theirs, flush=True)


def models(*files):
    trial = Trial(files, "all")
    twelve = trial.boards.state
    four = np.array(lab.FLAGS["yesno"], np.uint8)[twelve]
    trial.show("table", four)
    trial.show("30 hidden units", four, hidden=30)
    trial.show("60 hidden units", four, hidden=60)
    trial.show("exact squares", four, tabs="krqs")
    trial.show("twelve states", twelve)
    trial.show("twelve states, 30 hidden", twelve, hidden=30)


def royals(*files):
    trial = Trial(files)
    b = trial.boards
    four = (b.state >= 3).astype(np.uint8) + 2 * (b.state % 3 > 0).astype(np.uint8)
    square = (b.pieces & 2047).astype(np.int16)
    white = (b.pieces >> 11 & 1).astype(np.uint8)
    at = np.flatnonzero(np.isin(b.pieces >> 13, [KING, CROWN_PRINCE]))
    b.pieces = b.state = None  # the trainer reads them from disk
    size = np.diff(b.offsets)
    count = np.zeros((len(size), 2), np.uint8)
    places = np.full((len(size), 2, 3), -1, np.int16)
    for i, board in zip(at, np.searchsorted(b.offsets, at, "right") - 1, strict=True):
        side = white[i]
        if count[board, side] < 3:
            places[board, side, count[board, side]] = square[i]
        count[board, side] += 1

    def each(rule, step=20000):
        """Apply a rule to the pieces of some boards at a time, because all at once do not fit in memory."""
        out = np.empty(len(square), np.uint8)
        for a in range(0, len(size), step):
            end = min(len(size), a + step)
            part = slice(b.offsets[a], b.offsets[end])
            out[part] = rule(np.repeat(np.arange(a, end), size[a:end]), square[part, None], white[part])
        return out

    def near(own):
        def rule(board, here, side):
            there = places[board, side if own else 1 - side]
            away = np.maximum(abs(there // 36 - here // 36), abs(there % 36 - here % 36))
            away[there < 0] = 99
            return np.digitize(away.min(1), [5, 10, 18])

        return each(rule)

    trial.show("table", four)
    left = each(lambda board, _, side: (count[board, side] >= 2) + 2 * (count[board, 1 - side] >= 2))
    trial.show("royals left", four + 4 * left)
    trial.show("distance to enemy royal", four + 4 * near(False))
    trial.show("distance to own royal", four + 4 * near(True))


def defended(*files):
    lab.states = defended_states
    # The correction of a learned agent needs the plain states.
    plain = [f for f in files if "@" in f]
    if plain:
        raise SystemExit(f"Relabel {plain} first, so that its leaf scores are the parent's")
    trial = Trial(files)
    states = trial.boards.state
    trial.show("table", (states & 1) + 2 * (states >= 2))
    trial.show("defended or not", (states & 1) + 2 * np.minimum(states >> 1, 2))
    trial.show("and by what it is taken", states)


def searches(name, shallow, deep):
    b, d = lab.Boards([shallow], "yesno"), lab.Boards([deep], "yesno")
    table = b.correction(name)
    two, three = b.gap(b.later0[None]), b.gap(d.later0[None])
    known = ~np.isnan(two) & ~np.isnan(three)
    for title, guess in {"table": table, "shallow search": two, "deep search": three}.items():
        print(title.ljust(16), lab.report(b, np.where(known, guess, 0), known, AHEAD), flush=True)


if __name__ == "__main__":
    commands = {f.__name__: f for f in (models, royals, defended, searches)}
    if len(sys.argv) < 3 or sys.argv[1] not in commands:
        raise SystemExit(__doc__)
    commands[sys.argv[1]](*sys.argv[2:])
