"""Check the documentation scanner without invoking any documented command."""

from pathlib import Path
from runpy import run_path
import unittest


check_commands = run_path(str(Path(__file__).with_name("check-docs.py")))[
    "check_commands"
]


class CommandExamples(unittest.TestCase):
    def errors(self, sample):
        return list(
            check_commands(Path("README.md"), sample, {"doctor", "export", "play"})
        )

    def test_both_commands_are_checked_in_inline_and_fenced_examples(self):
        for name in ["brutemon", "pokebrute"]:
            for exe in [
                name,
                f"./target/release/{name}",
                rf".\target\release\{name}.exe",
                rf'& "C:\Program Files\Games\{name}.exe"',
                f"'/Games folder/{name}'",
            ]:
                with self.subTest(exe=exe):
                    self.assertEqual(self.errors(f"`{exe} doctor`"), [])
                    self.assertEqual(
                        self.errors(f"```sh\n{exe} unknown\n```"),
                        ["README.md:2: unknown subcommand unknown"],
                    )

    def test_quick_start_requires_local_binary_and_winning_export(self):
        for name in ["brutemon", "pokebrute"]:
            with self.subTest(name=name):

                def check(ex):
                    return self.errors(f"## Quick start\n`{ex}`")

                self.assertEqual(check(f"./target/release/{name} play"), [])
                self.assertEqual(check(rf".\target\release\{name}.exe play"), [])
                self.assertIn("locally built executable", check(f"{name} play")[0])
                self.assertIn(
                    "winning starter export",
                    check(f'./target/release/{name} export --session "$fresh"')[0],
                )

    def test_names_inside_other_tokens_and_cargo_targets_are_ignored(self):
        for name in ["brutemon", "pokebrute"]:
            with self.subTest(name=name):
                self.assertEqual(self.errors(f"`my-{name} foo` and `a{name} foo`"), [])
                self.assertEqual(self.errors(f"`cargo test --bin {name} filter`"), [])


class PlanCoverage(unittest.TestCase):
    def test_issue_snapshot_is_typed_and_unique(self):
        read = run_path(str(Path(__file__).with_name("check-docs.py")))["issue_ids"]
        self.assertEqual(read('[{"number":3},{"number":7}]'), {3, 7})
        for bad in ["", "null", "{}", "[1]", '[{"number":true}]', '[{"number":0}]',
                    '[{"number":"3"}]', '[{"number":3},{"number":3}]']:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                read(bad)

    def test_missing_scope_duplicate_assignments_and_mislabeled_issues(self):
        root = Path(__file__).resolve().parents[1]
        check = run_path(str(root / "scripts/check-docs.py"))["check_plan"]
        spec = (root / "docs/specification.md").read_text()
        plan = (root / "docs/next-waves.md").read_text()
        self.assertEqual(check(plan, spec), [])
        self.assertTrue(check(plan, spec, {999999}))
        self.assertTrue(check(plan, spec + "\n### NEW-01 Unassigned"))
        self.assertTrue(check(plan.replace("| 9,10 |", "| 9,9 |", 1), spec))
        self.assertTrue(check(plan.replace("[#", "[#0", 1), spec))


if __name__ == "__main__":
    unittest.main()
