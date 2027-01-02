import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import tourney_digest as digest


class TestDigest(unittest.TestCase):
    def test_forecast_uses_matching_policy_and_discards_stale_predictions(self):
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            build = "a" * 64
            analysis = run / "analysis"
            analysis.mkdir()
            active = analysis / "active-policy"
            active.write_text(build)
            (run / "state.json").write_text("{}")
            with patch.object(subprocess, "run") as invoke:
                invoke.return_value.stdout = b"[]"
                self.assertEqual(digest.forecast(run, build, b"{}"), [])
                self.assertEqual(invoke.call_args.args[0], [analysis / f"policy-{build}", "preview-v1"])
                invoke.side_effect = lambda *args, **kwargs: active.write_text("b" * 64)
                with patch("builtins.print"):
                    self.assertIsNone(digest.forecast(run, build, b"{}"))

    def test_triggers(self):
        names = list("abcdefghijkl")
        old = {"scc": names, "ratings": dict.fromkeys(names, 1000), "sent_at": 0}
        self.assertFalse(digest.changes(old, old, 86399))
        self.assertTrue(digest.changes(old, old, 86400))

        def moves(**ratings):
            return digest.changes({**old, "ratings": old["ratings"] | ratings}, old, 100)

        self.assertFalse(moves(b=1099.99, k=800))
        self.assertTrue(moves(b=1100))
        self.assertTrue(moves(c=900))
        self.assertTrue(digest.changes({**old, "scc": names + ["x"]}, old, 1))
        self.assertTrue(digest.changes({**old, "scc": names[::-1]}, old, 1))
        reordered = {**old, "scc": names[:9] + ["k", "j", "l"]}
        for name in ("j", "k"):
            self.assertTrue(digest.changes({**reordered, "ratings": old["ratings"] | {name: 1100}}, old, 1))

    def test_components_and_generations(self):
        report = {
            "games": 20,
            "ratings": dict(a=10, b=20, c=30, d=40, e=50, f=60, g=70),
            "components": [["a", "b"], ["c"], ["d"], ["e"], ["f", "g"]],
            "component_edges": [(1, 0), (2, 1), (0, 3)],
            "weak_components": [list("abcde"), list("fg")],
            "retirement": {
                "generations": {
                    "one": {"representative": "b", "members": list("abcde")},
                    "two": {"representative": "f", "members": ["f", "g"]},
                }
            },
        }
        data = digest.standings(report)
        self.assertEqual(data["scc"], ["b", "a"])
        self.assertEqual(data["above"], ["c", "d"])
        self.assertEqual(data["isolated"], [2])
        self.assertEqual(data["reps"][0], ("two", "f"))
        self.assertEqual(data["bands"], {"one": (5, [18, 26, 34, 42])})

    def test_pairs_and_queued_legs(self):
        def slot(i, score):
            return dict(
                id=i,
                score_a=score,
                status="done" if score is not None else "pending",
                model_a="a",
                model_b="b",
                game_path=None,
            )

        slots = [slot(1, 1), slot(2, 0.5), slot(3, 0), slot(4, None)]
        pairs = [
            dict(slot_ids=[1, 2], agents=["a", "b"], reason="fast"),
            dict(slot_ids=[3, 4], agents=["b", "a"], reason="slow"),
        ]
        summary = digest.game_summary(slots, pairs, {"done": [1]}, {"a": 100, "b": 200}, 0)
        self.assertIn("W D*", summary["rows"][1])
        self.assertIn("b W* – a · slow", summary["rows"][0])
        preview = [
            dict(slots=[5, 6], agents=["a", "b"], stage="fast"),
            dict(slots=[7, 8], agents=["b", "a"], stage="slow"),
        ]
        lines = digest.outlook(summary, preview)
        self.assertEqual([line.split()[0] for line in lines if line.startswith("#")], ["#4", "#5", "#6"])

    def test_only_top_hundred_pairs(self):
        slots = [dict(id=i, status="done", score_a=1, model_a=str(i), model_b="b", game_path=None) for i in range(103)]
        pairs = [dict(slot_ids=[i], agents=[str(i), "b"], reason="fast") for i in range(103)]
        summary = digest.game_summary(slots, pairs, {"done": []}, {str(i): i for i in range(103)}, 0)
        self.assertEqual(len(summary["rows"]), 100)
        self.assertTrue(summary["rows"][0].startswith("102 ·"))
        self.assertTrue(summary["rows"][-1].startswith("3 ·"))

    def test_successful_delivery_is_the_baseline(self):
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            checkpoint = run / "last.json"
            report = {
                "games": 0,
                "components": [["a"]],
                "ratings": {"a": 1000},
                "retirement": {"generations": {}},
                "component_edges": [],
                "weak_components": [["a"]],
            }
            path = run / "order-neutral-ratings.json"
            path.write_text(json.dumps(report))
            state = {"slots": [], "adaptive": {"pairs": [], "completed_games": 0, "policy_build": "a" * 64}}
            (run / "state.json").write_text(json.dumps(state))
            with (
                patch.object(digest, "forecast", return_value=[]) as forecast,
                patch.object(digest, "send") as send,
                patch("builtins.print"),
            ):
                digest.digest(run, checkpoint, False)
                send.assert_not_called()
                self.assertFalse(checkpoint.exists())
                digest.digest(run, checkpoint, True)
                original = checkpoint.read_bytes()
                report["ratings"]["a"] = 1060
                path.write_text(json.dumps(report))
                digest.digest(run, checkpoint, True)
                send.assert_called_once()
                self.assertEqual(forecast.call_count, 2)
                report["ratings"]["a"] = 1100
                path.write_text(json.dumps(report))
                send.side_effect = subprocess.CalledProcessError(1, "msmtp")
                with self.assertRaises(subprocess.CalledProcessError):
                    digest.digest(run, checkpoint, True)
                self.assertEqual(checkpoint.read_bytes(), original)
                send.side_effect = None
                digest.digest(run, checkpoint, True)
                self.assertIn("(+100)", send.call_args.args[1])
                self.assertEqual(json.loads(checkpoint.read_text())["ratings"]["a"], 1100)

    def test_interval_upgrade_and_four_hour_counts(self):
        with tempfile.TemporaryDirectory() as folder:
            slots = []
            for i, age in enumerate([15000, 3600, 30]):
                path = Path(folder) / str(i)
                path.touch()
                os.utime(path, (20000 - age, 20000 - age))
                slots.append(dict(id=i, status="done", model_a="a", model_b="b", game_path=str(path), score_a=1))
            pairs = [
                dict(slot_ids=[0, 1], agents=["a", "b"], reason="fast"),
                dict(slot_ids=[2, 3], agents=["a", "b"], reason="slow"),
            ]
            data = digest.game_summary(slots, pairs, {"games": 2}, {"a": 1000, "b": 1200}, 20000)
            self.assertEqual(data["mix"], {"fast": 1, "slow": 1})
            self.assertEqual(len(data["rows"]), 1)
            self.assertIn("slow", data["rows"][0])

    def test_new_to_component_despite_prior_rating(self):
        old = dict(scc=["a"], ratings={"a": 500, "b": 900}, games=1, time="yesterday")
        now = dict(
            scc=["b", "a"],
            ratings={"b": 910, "a": 480},
            games=2,
            time="today",
            reasons=[],
            isolated=[],
            components=1,
            reps=[],
            bands={},
            last=None,
            counts={},
            pending=[],
            mix={},
            rows=[],
            total=0,
            legacy=False,
        )
        _, body = digest.render(now, old, [])
        self.assertIn("#1 b · 910 (new)", body)
        self.assertIn("#2 a · 480 (-20)", body)
