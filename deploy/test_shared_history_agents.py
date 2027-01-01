import csv
import json
import tempfile
import unittest
from array import array
from pathlib import Path

import shared_history_agents as agents

KINDS = agents.SHARED.parent / "results" / "kinds.csv"
# On the board at the start, unable to promote, and also made by another piece's promotion.
ALIKE = "King GreatGeneral HookMover Tengu GreatStandard CeramicDove KirinMaster PhoenixMaster WoodenDove".split()


class SharedHistoryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with open(KINDS) as f:
            rows = {row["kind"]: row for row in csv.DictReader(f)}
        made = {row["promotes_to"] for row in rows.values()}
        cls.numbers = [int(rows[kind]["number"]) for kind in ALIKE]
        assert all(kind in made and not rows[kind]["promotes_to"] for kind in ALIKE)

    def assert_rows_alike(self, values, width, pairs):
        for a, b in pairs:
            self.assertEqual(values[a * width : (a + 1) * width], values[b * width : (b + 1) * width])

    def test_tables_score_both_copies_alike(self):
        pairs = [(2 * number, 2 * number + 1) for number in self.numbers]
        for phase in agents.TABLES:
            self.assert_rows_alike(array("f", agents.unpack(f"{phase}.f32")), 1296, pairs)

    def test_networks_see_both_copies_alike(self):
        # Row 0 stands for no piece. Promoted copies are 512 rows further on, and the enemy's pieces 1,024.
        pairs = [(1 + number + side, 513 + number + side) for number in self.numbers for side in (0, 1024)]
        for name in agents.NETWORKS:
            pieces = json.loads(agents.unpack(f"{name}.json"))["pe"]
            self.assert_rows_alike(pieces, len(pieces) // 2048, pairs)

    def test_other_networks_are_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "model.json"
            path.write_text(json.dumps({"name": "pol7_Other", "weights": {"policy_v1": {"second": {}}}}))
            with self.assertRaisesRegex(ValueError, "other move-choosing networks"):
                agents.shared_model(path, "pol7_Other", Path(folder))


if __name__ == "__main__":
    unittest.main()
