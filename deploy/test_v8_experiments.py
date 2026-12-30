import unittest

from v8_experiments import HR, PARENTS, batch


class V8Experiments(unittest.TestCase):
    def test_distinct_arms_preserve_parents(self):
        parents = {}
        for index, name in enumerate(PARENTS):
            weights = {"piece": {"Pawn": 1, "HookMover": 1300 + index}}
            if name.endswith("_P01"):
                weights["nnue"] = {"file": f"{index}.nnue"}
            parents[name] = {
                "name": name,
                "weights": weights,
                "search_defaults": {
                    "experiment": HR,
                    "quiescence_depth": 2,
                    "q_own_large_only": True,
                    "q_recapture_only": False,
                },
            }
        jobs = batch(parents)
        self.assertEqual(len(jobs), 96)
        for name, child in jobs.items():
            parent = parents["v8_" + name.removeprefix("v8x_").rsplit("_", 1)[0]]
            weights = child["weights"].copy()
            weights.pop("v8_threat_floor", None)
            weights.pop("v8_hang", None)
            self.assertEqual(weights, parent["weights"])
            self.assertEqual(name, child["name"])
            self.assertEqual(parent["search_defaults"]["experiment"], HR)
            self.assertEqual(parent["search_defaults"]["quiescence_depth"], 2)
