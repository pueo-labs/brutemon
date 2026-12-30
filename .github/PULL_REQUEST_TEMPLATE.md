## Summary

Link the issue or explain the player need. Describe behavior before and after,
risks, recovery and any source or rights provenance. Read the
[contribution guide](https://github.com/pueo-labs/brutemon/blob/main/CONTRIBUTING.md).

## Verification

Give the tested commit, exact commands, results and gaps. Include applicable
regression, malformed input, stale state, interruption, native UX and performance
checks. Share synthetic or redacted evidence only.

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo test --locked --all-targets --features desktop`
- [ ] `cargo clippy --locked --all-targets --features desktop -- -D warnings`
- [ ] `cargo test --locked --all-targets --no-default-features` (if shared code changed)
- [ ] `cargo clippy --locked --all-targets --no-default-features -- -D warnings` (if shared code changed)
- [ ] `bash scripts/check-versions.sh`

## Public repository checklist

Submissions containing prohibited materials or links will be removed.

- [ ] This PR and its comments contain NO ROMs, BIOSes, firmware, keys, personal save files, cartridge dumps, game screenshots, sprites, audio, disassembly dumps, or links to pirated files or ROM sites.
- [ ] Any attached or committed screenshots omit copyrighted game frames and use synthetic or sample data only.
- [ ] Original contributions are submitted under Apache-2.0 with no copied GPL or unlicensed source code (game tables/addresses are factual references only).
- [ ] No new direct or transitive dependencies, including optional, build, test and target-specific ones.
- [ ] Deliberate submission under an authorized identity. No unsolicited automation, AI or tool attribution, em dashes, en dashes or emoji.
- [ ] No checks, tests, or lint rules were weakened, skipped, or deleted.

## Independent review

Reviewer records final commit and scope here or in a review. Recheck after changes.

- [ ] Correctness, security, quality, dependency graphs, workflows and licenses reviewed.
- [ ] Findings resolved and rechecked, applicable native evidence verified and existing CI green.
- [ ] Explicit owner review for material risk, if applicable.

Report suspected vulnerabilities privately via [SECURITY.md](https://github.com/pueo-labs/brutemon/blob/main/SECURITY.md).
