"""Check local links and the CLI and integration-test recipes used in this repo.

Run with python3 scripts/check-docs.py. Only list tests, never run a recipe.
Use the headless debug harness even for examples measuring release builds.
"""

import argparse
from functools import cache
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parents[1]


@cache
def anchors(path):
    """GitHub-style IDs for the ATX headings used by these documents."""
    result = set()
    for title in re.findall(r"^#{1,6}\s+(.+)$", path.read_text(), re.M):
        title = re.sub(r"\[([^]]+)\]\([^)]+\)", r"\1", title)
        slug = re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-")
        name = slug
        number = 0
        while name in result:
            number += 1
            name = f"{slug}-{number}"
        result.add(name)
    return result


def check_link(path, url):
    link = urlsplit(url)
    if link.scheme or link.netloc:
        return
    dest = (path.parent / unquote(link.path)).resolve() if link.path else path
    if not dest.is_relative_to(ROOT) or not dest.exists():
        return f"missing local link {url}"
    if dest.suffix == ".md" and link.fragment and unquote(link.fragment) not in anchors(dest):
        return f"missing heading {url}"


def examples(text):
    """Yield inline code and fenced examples."""
    fenced = False
    section = None
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
        elif fenced:
            yield number, section, line.strip()
        else:
            if line.startswith("## "):
                section = line[3:]
            for sample in re.findall(r"`([^`]+)`", line):
                yield number, section, sample


def list_tests(targets):
    # One headless build for all filtered targets. No shell expansion,
    # arbitrary flags, environment assignments or private fixtures from docs.
    args = ["cargo", "test", "--locked", "--no-run", "--message-format=json"]
    for target in sorted(targets):
        args.extend(["--test", target])
    binaries = {}
    for line in subprocess.check_output(args, cwd=ROOT, text=True).splitlines():
        item = json.loads(line)
        if item.get("reason") == "compiler-artifact" and item["target"]["kind"] == ["test"]:
            binaries[item["target"]["name"]] = item["executable"]
    return binaries


@cache
def harness_names(exe, ignored):
    args = [exe, "--list"]
    if ignored:
        args.append("--ignored")
    output = subprocess.check_output(args, cwd=ROOT, text=True)
    return re.findall(r"^(.+): test$", output, re.M)


def check_commands(name, text, commands):
    for number, section, sample in examples(text):
        at = f"{name}:{number}"
        for match in re.finditer(r"(?<![\w-])(?:brutemon|pokebrute)(?:\.exe)?['\"]?\s+([\w-]+)", sample):
            command = match[1]
            prefix = sample[:match.start()]
            if prefix.endswith("--bin "):
                continue
            if not command.startswith("-") and command not in commands:
                yield f"{at}: unknown subcommand {command}"
            if name in (Path("README.md"), Path("docs/quick-start.md")) and section == "Quick start":
                if not prefix.endswith(("./target/release/", ".\\target\\release\\")):
                    yield f"{at}: use the locally built executable in Quick start"
                if command == "export" and "$fresh" in sample:
                    yield f"{at}: use the winning starter export, not the parent"


def test_recipes(name, text, errors):
    # Accept filters before and after Cargo's -- separator. Some native_arena
    # recipes use several positional harness filters in one continued command.
    for match in re.finditer(r"\bcargo test (?:\\\n|[^\n`])+", text):
        recipe = match[0].replace("\\\n", " ")
        if "--test " not in recipe:
            continue
        at = f"{name}:{text.count(chr(10), 0, match.start()) + 1}"
        args = shlex.split(recipe)
        index = args.index("--test") + 1
        target = args[index]
        if not re.fullmatch(r"[\w-]+", target) or not (ROOT / "tests" / f"{target}.rs").is_file():
            errors.append(f"{at}: unknown test target {target}")
            continue
        filters = [arg for arg in args[index + 1:] if not arg.startswith("-")]
        exact = "--exact" in args
        if target == "native_league_benchmark" and not (exact and len(filters) == 1):
            errors.append(f"{at}: select a single League test with --exact")
        if exact and not filters:
            errors.append(f"{at}: missing exact test name")
        if filters:
            yield at, target, "--ignored" in args, exact, filters


def check_plan(plan, specification, expected_issues=None):
    """Cross-check the delivery order without network access in CI."""
    errors = []
    waves, _, checks = plan.partition("## Detailed checks")
    rows = re.findall(r"^\| (\d+) \| [^|]+ \| ([\d,]+) \| ([^|]+) \| [^|]+ \|$", waves, re.M)
    if [int(row[0]) for row in rows] != list(range(1, 21)):
        errors.append("Expected delivery waves 1 to 20 in order")
    assigned = [int(n) for _, ids, _ in rows for n in ids.split(",") if n]
    detail = re.findall(r"^\| (\d+) \| [^|]+ \| [^|]+ \| ([^|]+) \|$", checks, re.M)
    numbers = list(range(1, 51))
    if sorted(assigned) != numbers or [int(n) for n, _ in detail] != numbers:
        errors.append("Give every detailed check from 1 to 50 exactly one delivery wave")
    requirements = re.findall(r"^### ([A-Z]+-(?:[A-Z]+|\d+)) ", specification, re.M)
    listed = {key for _, _, keys in rows for key in keys.split()}
    if len(requirements) != len(set(requirements)) or set(requirements) != listed:
        errors.append(f"Check unique specification IDs and coverage {set(requirements) ^ listed}")
    issues = set()
    for n, links in detail:
        ids = re.findall(r"\[#(\d+)\]\(https://github\.com/pueo-labs/brutemon/issues/\1\)", links)
        if not ids or len(ids) != len(set(ids)) or len(ids) != links.count("]("):
            errors.append(f"Check {n} needs distinct issue links with matching numbers")
        issues.update(map(int, ids))
    total = re.search(r"includes (\d+) open issues", checks)
    if not total or int(total[1]) != len(issues):
        errors.append(f"Check issue snapshot size against {len(issues)} distinct linked issues")
    if expected_issues is not None and expected_issues != issues:
        errors.append(f"Unmapped {sorted(expected_issues - issues)}, no longer open {sorted(issues - expected_issues)}")
    return errors


def issue_ids(payload):
    """Accept only gh issue list --json number, never issue body text."""
    rows = json.loads(payload)
    if not isinstance(rows, list) or any(
        not isinstance(row, dict) or set(row) != {"number"}
        or type(row["number"]) is not int or row["number"] < 1
        for row in rows
    ):
        raise ValueError("Expected an array of positive issue numbers from gh issue list --json number")
    ids = {row["number"] for row in rows}
    if len(ids) != len(rows):
        raise ValueError("Duplicate issue number in snapshot")
    return ids


def check(expected_issues=None):
    errors = check_plan((ROOT / "docs/next-waves.md").read_text(),
                        (ROOT / "docs/specification.md").read_text(), expected_issues)
    recipes = []
    source = (ROOT / "src/main.rs").read_text()
    commands = set(re.findall(r'CommandSpec\s*\{\s*name: "([\w-]+)"', source))
    if not commands:
        return ["src/main.rs: no CLI command definitions found"]
    commands.add("help")
    for path in [ROOT / "README.md", ROOT / "ROADMAP.md", *sorted((ROOT / "docs").glob("*.md"))]:
        text = path.read_text()
        name = path.relative_to(ROOT)
        for number, line in enumerate(text.splitlines(), 1):
            for url in re.findall(r"\]\(([^)\s]+)\)", line):
                if problem := check_link(path, url):
                    errors.append(f"{name}:{number}: {problem}")
        errors.extend(check_commands(name, text, commands))
        recipes.extend(test_recipes(name, text, errors))

    if errors:
        return errors
    binaries = list_tests({target for _, target, *_ in recipes}) if recipes else {}
    for at, target, ignored, exact, filters in recipes:
        listed = harness_names(binaries[target], ignored)
        for pattern in filters:
            found = [test for test in listed if (pattern == test if exact else pattern in test)]
            if not found or (exact and len(found) != 1):
                errors.append(f"{at}: {target} filter {pattern!r} matched {len(found)} tests")
    return errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--open-issues", action="store_true",
                        help="Compare the plan to gh issue list --json number on stdin")
    args = parser.parse_args()
    try:
        live = issue_ids(sys.stdin.read()) if args.open_issues else None
    except ValueError as exc:
        parser.error(str(exc))
    problems = check(live)
    if problems:
        sys.exit("\n".join(problems))
    print("Documentation links, subcommands and test filters passed")
