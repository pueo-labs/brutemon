"""Regression cases for the offline dependency comparison."""

from pathlib import Path
from runpy import run_path
import tomllib
import unittest


inventory = run_path(str(Path(__file__).with_name("check-dependencies.py")))["inventory"]

MANIFEST = """
[dependencies]
kit = "1"
[features]
desktop = []
"""
LOCK = """
[[package]]
name = "app"
version = "1.0.0"
dependencies = ["kit"]

[[package]]
name = "kit"
version = "1.0.0"
dependencies = ["helper 2.0.0"]

[[package]]
name = "helper"
version = "2.0.0"
"""


def additions(manifest=MANIFEST, lock=LOCK):
    return inventory(tomllib.loads(manifest), tomllib.loads(lock)) - inventory(
        tomllib.loads(MANIFEST), tomllib.loads(LOCK)
    )


class DependencyGate(unittest.TestCase):
    def test_unchanged_graph_and_version_only_upgrade(self):
        self.assertFalse(additions())
        updated = MANIFEST.replace('"1"', '"2"')
        self.assertFalse(additions(updated, LOCK.replace("1.0.0", "2.0.0")))

    def test_existing_transitive_crate_becoming_direct(self):
        for kind in ("dependencies", "build-dependencies", "dev-dependencies"):
            for scope in ("", "target.'cfg(windows)'."):
                with self.subTest(scope=scope, kind=kind):
                    heading = f"[{scope}{kind}]"
                    extra = 'helper = "2"'
                    if kind == "dependencies":
                        extra = 'helper = { version = "2", optional = true }'
                    if heading == "[dependencies]":
                        manifest = MANIFEST.replace(heading, f"{heading}\n{extra}")
                    else:
                        manifest = MANIFEST + f"{heading}\n{extra}\n"
                    self.assertTrue(additions(manifest))

    def test_enabling_features(self):
        self.assertTrue(additions(MANIFEST.replace("[]", '["kit/extra"]')))
        extra = '{ version = "1", features = ["extra"] }'
        self.assertTrue(additions(MANIFEST.replace('"1"', extra)))

    def test_redirect_between_existing_major_versions(self):
        two = LOCK + '[[package]]\nname = "helper"\nversion = "3.0.0"\n'
        def graph(lock):
            return inventory(tomllib.loads(MANIFEST), tomllib.loads(lock))

        self.assertTrue(graph(two.replace("helper 2.", "helper 3.")) - graph(two))
        self.assertFalse(graph(two.replace("2.0.0", "2.0.1")) - graph(two))

    def test_new_transitive_package_and_existing_package_edge(self):
        extra = LOCK + '[[package]]\nname = "extra"\nversion = "0.1.0"\n'
        self.assertTrue(additions(lock=extra))
        self.assertTrue(additions(lock=extra.replace("extra", "helper")))
        self.assertTrue(additions(lock=LOCK.replace('["kit"]', '["kit", "helper"]')))


if __name__ == "__main__":
    unittest.main()
