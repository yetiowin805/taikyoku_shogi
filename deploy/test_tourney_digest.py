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
                self.assertEqual(digest.forecast(run, build), [])
                self.assertEqual(invoke.call_args.args[0], [analysis / f"policy-{build}", "preview-v1"])
                invoke.side_effect = lambda *args, **kwargs: active.write_text("b" * 64)
                with patch("builtins.print"):
                    self.assertIsNone(digest.forecast(run, build))

    def test_successful_delivery_is_the_baseline(self):
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            checkpoint = run / "last.json"
            data = {"run": str(run), "games": 10}
            with (
                patch.object(digest, "snapshot", return_value=(data, "build")),
                patch.object(digest, "forecast", return_value=[]),
                patch.object(digest, "render", return_value=("subject", "body")) as render,
                patch.object(digest, "send") as send,
                patch("builtins.print"),
            ):
                digest.digest(run, checkpoint, False)
                send.assert_not_called()
                self.assertFalse(checkpoint.exists())
                digest.digest(run, checkpoint, True)
                digest.digest(run, checkpoint, True)
                send.assert_called_once()
                data["games"] = 12
                send.side_effect = subprocess.CalledProcessError(1, "msmtp")
                with self.assertRaises(subprocess.CalledProcessError):
                    digest.digest(run, checkpoint, True)
                send.side_effect = None
                digest.digest(run, checkpoint, True)
                self.assertEqual(render.call_args.args[1]["games"], 10)

    def test_shifts_and_forecast_are_separate(self):
        old = {
            "games": 100,
            "time": "08:00 PST",
            "ranks": {"a": 1, "b": 2},
            "ratings": {"a": 1600, "b": 1580},
            "groups": {"v6": {"leader": "a", "top": 2, "ready": 0}},
            "last": "connectivity",
            "counts": {"connectivity": 5},
        }
        now = {
            **old,
            "games": 106,
            "ranks": {"a": 2, "b": 1},
            "ratings": {"a": 1580, "b": 1610},
            "groups": {"v6": {"leader": "b", "top": 2, "ready": 1, "size": 2}},
            "last": "fast_coverage",
            "counts": {"connectivity": 5, "fast_coverage": 3},
            "components": 2,
        }
        subject, body = digest.render(now, old, [{"agents": ["a", "b"], "stage": "slow_coverage"}])
        self.assertIn("b takes the lead", subject)
        self.assertIn("+30 Elo, +1 rank", body)
        self.assertIn("Takes over from a", body)
        self.assertIn("1/2 fast-ready (+1)", body)
        actual, predicted = body.split("Projected pairs")
        self.assertIn("3 new pairs", actual)
        self.assertNotIn("slow coverage", actual)
        self.assertIn("slow coverage", predicted)
