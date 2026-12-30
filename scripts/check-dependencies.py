#!/usr/bin/env python3
"""Compare committed Cargo manifests and lockfiles without running project code."""

import argparse
from collections import Counter
import json
from pathlib import PurePosixPath
import subprocess
import tomllib


def direct(manifest):
    """Record the declared scopes even when an optional crate is disabled."""
    for scope, table in [("*", manifest), *manifest.get("target", {}).items()]:
        for kind in ("dependencies", "build-dependencies", "dev-dependencies"):
            for alias, spec in table.get(kind, {}).items():
                if isinstance(spec, str):
                    spec = {"version": spec}
                # Only version changes are ordinary maintenance. New sources,
                # enabled defaults or a promotion to required need review.
                source = tuple(
                    sorted(
                        (k, str(v))
                        for k, v in spec.items()
                        if k not in ("version", "features", "optional", "default-features")
                    )
                )
                edge = ("direct", scope, kind, alias, source)
                yield edge
                if spec.get("default-features", True):
                    yield (*edge, "default")
                if not spec.get("optional", False):
                    yield (*edge, "required")
                for feature in spec.get("features", []):
                    yield (*edge, "feature", feature)
    for feature, enabled in manifest.get("features", {}).items():
        for value in enabled:
            yield ("feature", feature, value)
    for table in ("workspace", "patch", "replace"):
        if table in manifest:
            yield ("resolution table", table, json.dumps(manifest[table], sort_keys=True))


def inventory(manifest, lock):
    result = Counter(direct(manifest))
    # Distinguish simultaneous major versions, including 0.x minor
    # lines. A single version can still be upgraded independently.
    counts = Counter(p["name"] for p in lock["package"])

    def identity(name, version):
        if counts[name] <= 1:
            return (name, "")
        parts = version.split(".")
        return (name, ".".join(parts[:2] if parts[0] == "0" else parts[:1]))

    for package in lock["package"]:
        key = (*identity(package["name"], package["version"]), package.get("source", "local"))
        result[("package", *key)] += 1
        for dep in package.get("dependencies", []):
            name, _, rest = dep.partition(" ")
            version, _, source = rest.partition(" ")
            result[("locked edge", *key, *identity(name, version), source)] += 1
    return result


def git(*args):
    return subprocess.check_output(["git", *args]).decode("utf-8")


def snapshot(ref):
    commit = git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").strip()
    paths = git("ls-tree", "-r", "--name-only", "-z", commit).split("\0")
    result = Counter()
    for path in paths:
        if PurePosixPath(path).name not in ("Cargo.toml", "Cargo.lock"):
            continue
        if path not in ("Cargo.toml", "Cargo.lock"):
            result[("extra manifest or lockfile", path)] += 1
    manifest = tomllib.loads(git("show", commit + ":Cargo.toml"))
    lock = tomllib.loads(git("show", commit + ":Cargo.lock"))
    result.update(inventory(manifest, lock))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", help="base commit")
    args = parser.parse_args()
    additions = snapshot("HEAD") - snapshot(args.base)
    for edge, count in sorted(additions.items()):
        print(f"New Cargo entry ({count}): {json.dumps(edge)}")
    if additions:
        raise SystemExit("Cargo dependency additions are prohibited. See CONTRIBUTING.md.")
    print("No additional Cargo entries detected.")


if __name__ == "__main__":
    main()
