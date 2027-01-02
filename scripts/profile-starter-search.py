"""Linux private benchmark. Check starter outcomes across worker counts."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
GAMES = {"yellow": "yellow-en-canonical", "red": "red-en",
         "blue": "blue-en", "crystal": "crystal-en-1.1", "leafgreen": "leafgreen-en-1.0"}


def outcomes(result, game, budget, workers, first=0):
    """Fail on partial, reordered, conflicted or unreadable coverage."""
    report = result["report"]
    attempts = report["attempts"]
    key = "starter" if game == "leafgreen" else "dvs"
    ledger = report["ledger"]
    delays = [a["delay"] for a in attempts]
    if game == "leafgreen" and workers > 1:
        # Whole trainer games are assigned to workers. Each owns a contiguous
        # prefix starting at a multiple of Starter::GAME_DELAYS.
        starts = [d for d in delays if d % 32768 == 0]
        if (not starts or starts[0] != 0 or len(starts) > workers
                or delays[0] != 0 or delays != sorted(set(delays)) or delays[-1] >= 5_000_000
                or any(b != a + 1 and b % 32768 for a, b in zip(delays, delays[1:]))):
            raise ValueError("Invalid trainer ranges")
    elif delays != list(range(first, first + budget)):
        raise ValueError("Unexpected delay schedule")
    next_delay = next((i for i, d in enumerate(delays) if d != i), len(delays))
    if (report["game_id"] != GAMES[game] or ledger["new"] != budget
            or ledger["cumulative"]["completed"] != budget
            or ledger["cumulative"]["attempts"] != budget or ledger["next_delay"] != next_delay
            or ledger["conflicts"] or ledger["repeated"] or ledger["damaged_lines"]):
        raise ValueError("Build or ledger mismatch")
    if (result.get("warning") or result.get("stop_error") or result["export"] is not None
            or report["worker_failures"] or report["completed"] != budget
            or report["workers"] != workers or len(attempts) != budget):
        raise ValueError("Incomplete or conflicting search")
    for attempt in attempts:
        if attempt["failure"] or not attempt[key]:
            raise ValueError("Missing, repeated, out of order or unreadable delay")
    best = report["best"]
    if (best is None or best["delay"] not in delays
            or best[key] != attempts[delays.index(best["delay"])][key]):
        raise ValueError("Winner missing from attempts")
    rolls = [a[key] for a in attempts]
    distinct = len({json.dumps(roll, sort_keys=True) for roll in rolls})
    if (report["distinct_outcomes"] != distinct or ledger["cumulative"]["distinct_outcomes"] != distinct
            or report["duplicate_outcomes"] != budget - distinct):
        raise ValueError("Outcome counts disagree")
    if game == "leafgreen":
        winner = max(attempts, key=lambda a: sum(a[key]["ivs"].values()))
        if winner["delay"] != best["delay"]:
            raise ValueError("Inconsistent IV winner")
    return dict(zip(delays, rolls)), best["delay"]


def measure(command, folder):
    # A file avoids pipe backpressure. VmHWM is the coordinator only.
    peak = 0
    started = time.monotonic_ns()
    with (folder / "result.json").open("xb") as out, (folder / "errors.log").open("xb") as err:
        with subprocess.Popen(command, stdout=out, stderr=err) as child:
            status = Path(f"/proc/{child.pid}/status")
            while child.poll() is None:
                try:
                    for line in status.read_text(errors="replace").splitlines():
                        if line.startswith("VmHWM:"):
                            peak = max(peak, int(line.split()[1]))
                except (FileNotFoundError, ProcessLookupError):
                    pass  # Exited between poll and read.
                time.sleep(0.01)
            if child.returncode:
                raise ValueError("Search failed. Inspect the private run directory")
    return (time.monotonic_ns() - started) // 1_000_000, peak or None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", choices=GAMES, default="yellow")
    parser.add_argument("--budgets", type=int, nargs="+", default=[8, 32, 128])
    parser.add_argument("--workers", type=int, nargs="+", default=[1, 2])
    args = parser.parse_args()
    if not Path("/proc/self/status").is_file():
        parser.error("Linux procfs required")
    for values, upper in [(args.workers, 12), (args.budgets, 4096)]:
        if not 1 <= len(values) <= 12 or not all(1 <= n <= upper for n in values):
            parser.error(f"Choose 1 to 12 values from 1 through {upper}")
    os.umask(0o077)
    scratch = ROOT / ".local"
    if scratch.is_symlink():
        parser.error("Expected a local scratch directory")
    bin_path = ROOT / "target/release/brutemon"
    backend = ROOT / "build/native/libpokebrute_runtime.so"
    ext = {"crystal": ".gbc", "leafgreen": ".gba"}.get(args.game, ".gb")
    rom = scratch / "fixtures" / args.game / (args.game + ext)
    if not all(p.is_file() for p in (bin_path, backend, rom)):
        parser.error("Build the release binary and bridge and supply the private fixture")
    root = Path(tempfile.mkdtemp(dir=scratch, prefix="search-profile-"))
    print(f"Retained under .local/{root.name}", file=sys.stderr)
    version = subprocess.check_output([bin_path, "--version"], text=True)
    (root / "version.txt").write_text(version)

    def run(budget, workers, first=0):
        folder = Path(tempfile.mkdtemp(dir=root, prefix=f"{budget}-{workers}-"))
        sessions = folder / "sessions"
        sessions.mkdir()
        with (folder / "prepare.log").open("xb") as log:
            prepared = subprocess.run([bin_path, "prepare", "--rom", rom, "--sessions", sessions],
                                      stdout=log, stderr=log)
        if prepared.returncode:
            raise ValueError("Preparation failed")
        session, = sessions.iterdir()
        wall, peak = measure([
            bin_path, "starter-search", "--session", session, "--backend", backend,
            "--attempts", str(budget), "--workers", str(workers),
            "--from-delay", str(first), "--admission", "fixed", "--target", "best",
        ], folder)
        result = json.loads((folder / "result.json").read_bytes())
        return folder, result["report"], outcomes(result, args.game, budget, workers, first), wall, peak

    for budget in args.budgets:
        reference = None
        for workers in dict.fromkeys([1, *args.workers]):
            folder, report, current, wall, peak = run(budget, workers)
            if reference is None:
                reference = current
            schedule = "same_delays"
            if current[0].keys() != reference[0].keys() and args.game == "leafgreen":
                schedule = "split_games_replayed"
                # Replay every assigned trainer range on one worker. Replay
                # cost is excluded and the original timing is marked unpaired.
                for start in current[0]:
                    if start % 32768:
                        continue
                    actual = {d: v for d, v in current[0].items() if start <= d < start + 32768}
                    if start == 0:
                        expected = {d: reference[0][d] for d in range(len(actual))}
                    else:
                        _, _, (expected, _), _, _ = run(len(actual), 1, start)
                    if actual != expected:
                        raise ValueError("Trainer range did not replay")
            elif reference != current:
                raise ValueError("Outcome or winner differs from the single-worker run")
            row = dict(game=args.game, schedule=schedule, budget=budget, workers=workers, wall_ms=wall,
                       search_ms=report["elapsed_ms"], worker_frames=report["frames"],
                       coordinator_peak_kib=peak, distinct=report["distinct_outcomes"])
            line = json.dumps(row)
            (folder / "metrics.json").write_text(line + "\n")
            print(line, flush=True)


if __name__ == "__main__":
    main()
