# Contributing to Brutémon

A small fix that protects a save or makes a handoff clearer is welcome.
Human-authored, AI-assisted and AI-authored work face the same review.
Take responsibility for the whole change and submit it deliberately under
an authorized identity. No impersonation, spam, mass submissions or unattended
services opening pull requests or publishing commits.

Start with the [player experience](README.md), [roadmap](ROADMAP.md),
[game matrix](docs/capabilities.md) and [open issues](https://github.com/pueo-labs/brutemon/issues).
Name the player outcome and check whether someone is already working on it.
Agree on scope in an issue before changing the architecture.

## No new dependencies

Use the existing tools and safe Rust. We accept **no new direct or transitive
dependencies**, even optional, test, build, target-specific or feature-gated
ones. This includes new frameworks, model runtimes, harness packages, build
downloaders, background or network services and CI actions. Adding a direct
dependency on a crate already in the lockfile still changes the graph.

Compare the committed change to its base with Python 3.11 or later.
For a branch targeting main, after fetching the remote, run

```sh
python3 scripts/test_check_dependencies.py
python3 scripts/check-dependencies.py "$(git merge-base origin/main HEAD)"
```

The Verify job compares against the PR base or previous push commit when
available. This static check compares the root Cargo manifest, feature
declarations and lockfile. It flags additional manifests, package counts
and dependency edges. For multiple versions it also distinguishes major
lines (minor lines for 0.x). It permits ordinary patch replacements.
It cannot attribute every edge to a specific version or tell which features
actually run on each target. Review source changes, build scripts, workflow
actions and non-Cargo dependencies separately.

Keep upgrades and security fixes to existing dependencies in separate,
reviewed changes. They cannot introduce extra packages. If the work appears
impossible within these limits, discuss alternatives in an issue first.
Only an explicit owner exception can change the rule.

## Protect the player

- Keep deterministic offline play available without a model. Do not add
  telemetry, surprise network traffic, subscriptions or paid calls.
- Use real game inputs. Never edit memory, RNG state or saves to produce a
  result. Preserve original files, controller ownership and authority epochs.
  Stop on stale or ambiguous observations. Respect the player's legal play
  rules and label experimental options clearly. Require explicit opt-in.
- Keep game rules and UI code in safe Rust. Isolate unsafe operations in
  `src/runtime.rs` and `native/bridge.c` with documented safety contracts.
  Release UI locks before IPC, native execution, inference or network waits.
- Design for keyboard and controller use, accessibility and portable native
  builds. Explain decisions, make failures recoverable and measure costly
  operations.

## License

Contributions to Brutémon's original code and documentation are submitted
under the [Apache License 2.0](LICENSE). Third-party components retain their
own licenses as recorded in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
Do not copy GPL or unlicensed source code into the repository.

## No ROMs, saves, or copyrighted assets

Brutémon is an unofficial, non-commercial hobby project with no monetization.
Never commit, attach, or paste any of the following in commits, issues, pull
requests, or comments (no ROM requests or links to ROM sites are tolerated, and
offending posts will be removed):

- ROMs, BIOSes, firmware, or decryption keys.
- Personal save files, cartridge dumps, or session directories.
- Copyrighted game assets, sprites, audio, game screenshots, or disassembly dumps.
- Links to ROM sites, pirated files, or DRM circumvention instructions.
- Credentials, tokens, or local evidence under `.local/`.

Tests that require real games must be marked `#[ignore]` and read from local
paths that are never committed. All public or committed screenshots must omit
copyrighted game frames and use synthetic or sample data only. Follow the
[public rendering and review steps](docs/development.md#public-desktop-images).

## Clean-room factual references only

Game memory addresses, event flag numbers, ROM hashes, and gameplay tables
may be verified against public documentation such as the pret disassembly
repositories. Use factual values only. Do not copy upstream disassembly source
code, comments, macros, or prose text into this repository.

## Pull request and writing rules

Explain the issue or rationale, the user-visible difference before and after,
the risks and how to recover. Cite sources and rights for contributed material.
Include the tested commit, exact commands, outcomes and gaps. Exercise the
actual entry points, regression cases, malformed data, stale state and
interrupted work. Include measured performance or rendered interaction
evidence where relevant. Distinguish a checkpoint win from a continuous
playthrough.

- **No AI or tool attribution.** Do not include `Co-authored-by` trailers
  naming tools, models, or bots, "Generated with" lines, or tool names as
  credit in commits, pull requests, issues, release notes, comments, or docs.
- **Plain punctuation and no emoji.** Do not use em dashes, en dashes, or
  emoji in anything written to the repository or forge.
- **Honest status and tests.** Never weaken, skip, or delete a check, test, or
  lint rule to make CI pass. Never cancel CI runs. Distinguish planned,
  implemented, tested, and released behavior in docs.
- **Documentation markers.** Update `docs/development.md` and `ROADMAP.md`
  when behavior changes, and `DESIGN.md` and `docs/specification.md` when
  contracts change. Keep `<!-- current:... -->` markers matching the source
  constants.

## Local verification

For trusted changes, build the native bridge first (see [docs/development.md](docs/development.md)),
then run the checks that apply to your change:

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets --features desktop
cargo clippy --locked --all-targets --features desktop -- -D warnings
cargo test --locked --all-targets --no-default-features
cargo clippy --locked --all-targets --no-default-features -- -D warnings
bash scripts/check-versions.sh
```

Before updating existing dependencies, pins or workflow actions, also run:

```sh
bash scripts/check-freshness.sh
cargo deny check
```

Real-game tests are marked `#[ignore]`. Run only reviewed code on trusted
local systems against user-owned fixtures under `.local/fixtures/` as listed
in [docs/development.md](docs/development.md).

## Independent review before merge

Treat incoming code as untrusted. Inspect workflow, build script and tool
changes before running them. Use least privilege and GitHub-hosted runners
only for public CI. Never expose secrets, private fixtures or privileged
execution to a fork or untrusted pull request.

A reviewer independent of the author must record the exact final commit,
scope and evidence reviewed. Resolve actionable findings and have the
reviewer recheck them. A new commit requires renewed review. Tests from the
author and green CI alone cannot establish acceptance.

1. Check correctness against the linked goal, negative cases, maintainability,
   UX and resource use. Require applicable native evidence and all existing
   checks green.
2. Review security boundaries including native ABI and lifetimes, file paths,
   saves and backups, concurrency and controller authority, IPC and MCP input
   validation, network access, privacy and secrets.
3. Compare manifests, lockfiles, build scripts and workflows against the
   base. Inspect direct and transitive edges across targets, features and
   normal, build and test dependencies. Check advisories, sources and licenses.
   For trusted checkouts compare these views on both revisions and repeat
   for each supported target and feature combination where resolution varies.

   ```sh
   cargo tree --locked --target all --no-default-features -e normal,build,dev,features
   cargo tree --locked --target all --all-features -e normal,build,dev,features
   ```

Maintainers may request changes or decline work that misses the project's
scope or quality bar. Ordinary changes follow the maintainer-approved merge
process. Material risk requires explicit owner review. No automatic acceptance.

## Security

Do not open public issues for security vulnerabilities. Follow
[SECURITY.md](SECURITY.md) to report them privately.
