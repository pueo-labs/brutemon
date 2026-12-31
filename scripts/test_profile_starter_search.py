"""The search benchmark must refuse bad evidence before printing timings."""

from copy import deepcopy
from pathlib import Path
from runpy import run_path
import unittest


outcomes = run_path(str(Path(__file__).with_name("profile-starter-search.py")))["outcomes"]


class Coverage(unittest.TestCase):
    def setUp(self):
        # An equal roll at two different legal delays is allowed.
        roll = {"speed": 4}
        self.report = {
            "game_id": "red-en", "workers": 1, "worker_failures": [], "completed": 2,
            "attempts": [{"delay": i, "dvs": roll, "failure": None} for i in range(2)],
            "best": {"delay": 0, "dvs": roll},
            "distinct_outcomes": 1, "duplicate_outcomes": 1,
            "ledger": {"new": 2, "repeated": 0, "damaged_lines": 0, "conflicts": 0,
                       "next_delay": 2, "cumulative": {"attempts": 2, "completed": 2, "distinct_outcomes": 1}},
        }

    def check(self, report):
        return outcomes({"report": report, "export": None}, "red", 2, 1)

    def test_ties_preserve_the_selected_delay(self):
        other = deepcopy(self.report)
        other["best"]["delay"] = 1
        self.assertNotEqual(self.check(self.report), self.check(other))

    def test_leafgreen_uses_complete_starter_records(self):
        self.report["game_id"] = "leafgreen-en-1.0"
        for row in [*self.report["attempts"], self.report["best"]]:
            del row["dvs"]
            row["starter"] = {"nature": "quiet", "personality": 1, "ivs": {"hp": 8}}
        result = {"report": self.report, "export": None}
        rolls, best = outcomes(result, "leafgreen", 2, 1)
        self.assertEqual(len(rolls), 2)
        self.assertEqual(best, 0)
        self.report["workers"] = 2
        self.report["attempts"][1]["delay"] = 32768
        self.report["ledger"]["next_delay"] = 1
        split, _ = outcomes(result, "leafgreen", 2, 2)
        self.assertEqual(list(split), [0, 32768])
        self.report["attempts"][1]["delay"] += 1
        with self.assertRaises(ValueError):
            outcomes(result, "leafgreen", 2, 2)
        self.report["attempts"][1]["delay"] = 1
        self.report["ledger"]["next_delay"] = 2
        self.report["workers"] = 1
        self.report["best"]["starter"]["personality"] = 2
        with self.assertRaises(ValueError):
            outcomes(result, "leafgreen", 2, 1)

    def test_invalid_reports(self):
        for field, value in [("worker_failures", ["lost"]), ("completed", 1), ("workers", 2),
                             ("game_id", "blue-en"), ("best", None), ("distinct_outcomes", 2)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check({**self.report, field: value})
        for field in ["repeated", "new", "damaged_lines", "conflicts", "next_delay"]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check({**self.report, "ledger": {**self.report["ledger"], field: 1}})

    def test_bad_attempts(self):
        for field, value in [("delay", 1), ("failure", "missing"), ("dvs", None)]:
            report = deepcopy(self.report)
            report["attempts"][0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check(report)


if __name__ == "__main__":
    unittest.main()
