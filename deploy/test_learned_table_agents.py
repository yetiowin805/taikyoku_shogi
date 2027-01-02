import csv
import hashlib
import json
import tempfile
import unittest
from array import array
from pathlib import Path

import learned_table_agents as agents
from shared_history_agents import SHARED
from test_shared_history_agents import ALIKE


class LearnedTableTest(unittest.TestCase):
    def test_scores_both_copies_alike(self):
        with open(SHARED.parent / "results" / "kinds.csv") as f:
            numbers = {row["kind"]: int(row["number"]) for row in csv.DictReader(f)}
        tables = [(agents.learned_points(), agents.REGIONS * agents.PHASES)]
        for table, facts in agents.WITH_FACTS.values():
            tables.append((agents.learned_points(table), agents.REGIONS * agents.PHASES))
            tables.append((array("h", facts.read_bytes()), 8))
        for points, width in tables:
            for kind in ALIKE:
                a = 2 * numbers[kind] * width
                self.assertEqual(points[a : a + width], points[a + width : a + 2 * width])

    def test_adds_the_points_of_each_region(self):
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            points = agents.learned_points()
            pieces = len(points) // (agents.REGIONS * agents.PHASES)
            blank = array("f", bytes(4 * pieces * agents.SQUARES)).tobytes()
            (folder / "blank.f32").write_bytes(blank)
            (folder / "net").touch()
            digest = hashlib.sha256(blank).hexdigest()
            phases = {"net": 0, "tempo": [0, 0], "files": ["blank.f32"] * 2, "sha256": [digest] * 2}
            model = {"name": "pol7_A", "weights": {"phase_table": phases, "nnue": {"file": "net"}}}
            (folder / "model.json").write_text(json.dumps(model))
            made = agents.learned_model(folder / "model.json", "pol7_A", folder / "store")["weights"]["phase_table"]
            both = agents.learned_model(folder / "model.json", "pol7_A", folder / "store", open_lines=True)
            self.assertEqual(both["weights"]["phase_table"], made)
            self.assertEqual(both["weights"]["open_lines"], agents.OPEN_LINES)
            for phase, path in enumerate(made["files"]):
                data = Path(path).read_bytes()
                self.assertEqual(hashlib.sha256(data).hexdigest(), made["sha256"][phase])
                table = array("f", data)
                for piece, file, rank in ((0, 0, 0), (5, 35, 0), (pieces - 1, 35, 35), (40, 7, 20)):
                    region = rank // 3 * 12 + file // 3
                    expected = points[(piece * agents.REGIONS + region) * agents.PHASES + phase]
                    self.assertEqual(table[piece * agents.SQUARES + rank * 36 + file], expected)


if __name__ == "__main__":
    unittest.main()
