# Autopilot capabilities by game

Source audit, 2026-12-29. See the [0.7.0 preview](releases/0.7.0.md) and [Crystal progress by revision](../ROADMAP.md#crystal-progress-by-revision). Six identified English builds are admitted in source through the [pinned mGBA 0.11.0 engine](../native/CMakeLists.txt). The exact ROM hash selects the [game ID](../src/game.rs). Eleven classic titles are the completion target, not eleven admitted builds. Another revision, region or engine needs separate evidence. The [build and test guide](development.md#supported-game-builds) distinguishes platform checks from gameplay.

Current source also offers [Crystal milestone exports](development.md#crystal-milestone-saves)
and a [Yellow beach party check](development.md#yellow-beach-check).
These CLI commands do not establish a continuous campaign or a surf run.

At Crystal's Indigo Center, [League readiness](development.md#crystal-league-readiness)
checks backups, matchups, PP and the shopping plan. The CLI accepts a
save or checkpoint. The local agent checks a checkpoint. Both leave
teaching and switching decisions to a separate play step.

Use [guide](development.md#check-a-game-and-goal) on main after v0.7.0
to distinguish catalog support from an identified ROM. The Crystal
habitat and Odd Egg reports are read-only. The [reserve estimates](development.md#reserve-training-checks)
show XP and upcoming decisions without training anyone. A separate
[CLI training trip](development.md#one-shared-training-win) can earn
shared XP once from the Indigo nurse on a sibling checkpoint.
The [C23 CLI](development.md#victory-road-escape-comparison) also
accepts a completed Dragon Shrine save and an optional escape policy.
Two C22 imports reached independently reopened Hall saves with
[four replayed milestones](development.md#record-a-shrine-to-hall-run).
The recording ends at the Hall save. Continuous credits replay remains unverified.

## Play and search

Each row gives the furthest demonstrated scope of a feature. A checkpoint replay repeats inputs from a captured engine state. A starter proof checks one hunt. Neither establishes continuous play through the credits.

| Game ID | Run | Replay | Story or battle evidence | Stat hunt through play | Shiny hunt |
| --- | --- | --- | --- | --- | --- |
| `red-en` | Manual | [Starter proof](../tests/native_proof.rs) | [Route 1 grind](development.md#red-and-blue) | Starter DVs | No in-game shiny trait |
| `blue-en` | Manual | [Starter proof](../tests/native_proof.rs) | [Route 1 to Viridian](development.md#red-and-blue) | Starter DVs | No in-game shiny trait |
| `yellow-en-canonical` | Manual | [Starter proof](../tests/native_proof.rs) | [Viridian healing and return](development.md#route-1-into-viridian) | Starter DVs | No in-game shiny trait |
| `crystal-en-1.1` | Manual and guided | [Episode 1 milestones](../tests/native_run_proof.rs) | [Eight badges and Hall of Fame](development.md#elite-four-and-hall-of-fame) in linked checkpoints | Starter and [encounter DVs](development.md#fishing-headbutt-and-the-odd-egg) | Starter, grass, fishing, Headbutt, Odd Egg |
| `leafgreen-en-1.0` | Manual | [Starter proof](../tests/native_leafgreen.rs) | [Five wild battles](../tests/native_leafgreen_play.rs) in a private test | CLI starter IV total or nature | CLI starter |
| `emerald-en` | Manual | [Checkpoint](../tests/native_gba.rs) | [Five wild battles](../tests/native_emerald_play.rs) in a private test | None | None |

The [starter tests](../tests/native_starter.rs) and [Gen 3 results](development.md#wave-8-additions-2026-12-26) cover specific runs. A best result is relative to its search budget. Crystal's shiny pattern excludes all four DVs at 15. The Odd Egg has fixed spreads and rejects perfect targets. A DV target alone says nothing about stat experience. No game has a verified all-species legal acquisition plan.

## Completion coverage by classic title

This is the delivery matrix for [#267](https://github.com/pueo-labs/pokebrute/issues/267).
"Admitted" means an exact source adapter exists; the Play and search table
above records its actual demonstrated scope. "Planned" means no admitted
adapter here. The linked evidence does not establish a verified continuous
fresh-start-to-credits run for any row. Optional postgame entries are targets
to verify in that exact game, not demonstrations or requirements for credits.

| Original title | Current build / credits evidence | Postgame and optional finish targets |
| --- | --- | --- |
| Red | Admitted `red-en`; starter/Route 1, credits unverified | Champion/Hall save, Cerulean Cave and Mewtwo; Safari Zone, Game Corner and attainable optional trainers/encounters |
| Blue | Admitted `blue-en`; starter/Route 1, credits unverified | Same goal classes as Red, independently verify Blue encounters, version exclusives and routes |
| Yellow | Admitted `yellow-en-canonical`; starter/Route 1, credits unverified | Hall save, Cerulean Cave/Mewtwo; actual Pikachu's Beach access and score (#281), not just a Surf candidate |
| Gold | Planned; no game ID or credits proof | Johto credits, Kanto badges, Power Plant/radio, Mt. Silver/Red; Bug-Catching Contest and other version-specific activities |
| Silver | Planned; no game ID or credits proof | Gold goal classes, independently verify Silver encounters, story and storage |
| Crystal | Admitted `crystal-en-1.1`; linked C25 Hall save, not continuous credits proof | Kanto and Red (#167), Battle Tower, Bug-Catching Contest, Unown and optional encounters; GBC clock and version requirements |
| Ruby | Planned; no game ID or credits proof | Hall save, Battle Tower and eligible legendary encounters; contests, Safari Zone, berries/secret bases |
| Sapphire | Planned; no game ID or credits proof | Ruby goal classes, independently verify Sapphire's story, encounters and exclusives |
| Emerald | Admitted `emerald-en`; checkpoint/five wild battles, credits unverified | Hall save, Battle Frontier facilities and symbols as individually demonstrated; contests, Safari Zone and eligible legendary encounters |
| FireRed | Planned; no game ID or credits proof | Hall save, eligible Sevii Islands postgame quests, network/trade prerequisites and Trainer Tower |
| LeafGreen | Admitted `leafgreen-en-1.0`; starter/five wild battles, credits unverified | FireRed goal classes, independently verify LeafGreen events, exclusives and eligible linked requirements |

Use the same admission contract for each original title and revision:
exact build/hash and reader, ordinary controls, validated save/checkpoint
and fresh boot, held-out legal decisions, actual route/battle/puzzle
milestones, verified continuous recording from power-on to the declared
credits/Hall endpoint, then separately verified postgame objectives.
A loaded Hall save, a synthetic CI pass, or joined checkpoint clips cannot
substitute for an unbroken credits recording. Label each feature as
source-present, build/CI-tested, private gameplay-demonstrated (linked
receipt and scope), or not verified. A completed replay does not certify
every platform/controller or all challenge/collection modes.

### Legal collection and stat targets

For [#266](https://github.com/pueo-labs/pokebrute/issues/266), maintain one
campaign/save identity and per-species/form acquisition path, eligibility,
encounter/evolution/keep evidence, location/story gate, version, trade,
event/clock and one-time-choice requirements. Record separate denominators
for all requested species, obtainable on this save without external help,
obtainable with explicitly allowed prerequisites, and verified acquisitions.
A path is verified available, unavailable/impossible under the selected
rules, requires a declared external prerequisite, or unknown. Unknown and
blocked entries never disappear from the requested-goal denominator.
No composite Dex across unrelated saves is called a complete single-save Dex.

| Target | Rule and proof |
| --- | --- |
| Seen, caught, owned and living | Distinct current or historical facts; verify party/boxes, caught flags and the existing save reader's coverage. Reboot to confirm kept acquisitions. Unread boxes remain unknown. |
| Best or worst legal stats | Name requested DVs/IVs, derived HP, nature and trained stats/stat experience or EVs as applicable to the generation. Level 100 alone is not proof. Search actual legal encounter/gift/breeding outcomes; report best/worst observed under a budget. Targets may be maximum, minimum, range, exact spread or ordered criteria. Distinguish requested target from proven feasible extrema and unsuccessful searches. |
| Gen 1 shiny-related DVs | Native Red/Blue/Yellow have no shiny trait. A Gen 2-compatible DV pattern is a prediction, not native shininess or a verified cross-generation trade. |
| Gen 2 shiny and perfect | All four DVs at 15 are not shiny; the best shiny DV combination is a different objective. Fixed Odd Egg spreads and source-specific restrictions apply. Report perfect and shiny-compatible coverage separately. |
| Gen 3 shiny and perfect | Verify the personality/trainer identity and IV/nature constraints against the actual acquisition source. Do not infer that every species can yield a requested shiny, nature and six maximum IVs simultaneously. Exact legality and impossible combinations need proof per source/build; shiny-locked, event and inaccessible paths stay explicit. |
| Names and custom teams | Reusable player-editable lists, per-species overrides, sequential or seeded choice, collision/exhaustion policy and valid in-game length/characters. Verify the selected nickname and identity after save/reboot. Do not silently rename, fabricate storage or edit SRAM. |

Maintain separate counters for requested/available/caught/living/shiny,
perfect, combined legal targets, unknown and blocked; track failed attempts,
distinct RNG outcomes, repeats, branch work and save/keep results. Report
verification rather than asserting tournament legality. Trade, version,
event and import dependencies must be proven or reported as unresolved.
The user can take over, then the co-player must reobserve party, boxes,
story, inventory and goal history before resuming. No stale plan or manual
gap may turn an unknown outcome into a proved collection.

### Favorable and adverse luck experiments

Let the player select a direction and declared metric: maximize or
minimize legal stats, target a spread/range, or seek a winning run with
unusually adverse encountered outcomes (for example accuracy misses,
status, low damage or unfavorable encounters, when actually observed
and meaningful to that run). Use hard win/legality constraints before
any luck score; define lexicographic or range priorities, tie-breaks and
event eligibility before search. Do not reward manufactured irrelevant
rolls, intentional prohibited damage, repeated identical attempts or
losing branches as if they won. A lowest-stat Pokémon is not necessarily
a worst-luck campaign. A repeatable best/worst observed result is not a
global extremum; classify mathematical or source-proven impossibility
separately from no qualifying outcome found under a budget.

Compare ordinary, best-luck and adverse-luck policies on paired starts with
identical rule constraints and equal declared local branch/attempt/frame
budgets. Pin engine, game, revision, initial save/checkpoint digest, input
and timing schedule, branch ancestry and observed RNG outcomes. A timing
variation does not guarantee independent RNG; count duplicate sequences
and estimate coverage before reporting odds. Preserve all branches,
failures, losses, rejected candidates, resets, manual intervention and
work spent, then report win rate, full target/luck distribution and
uncertainty, selected-run and aggregate frames, elapsed time, compute
budget and any unknown result. Report outcome distributions over all
attempts and over winners separately to avoid survivor bias. Verify
the chosen winning route by actual controls and re-observation, not RNG
injection, arbitrary save or memory writes, glitches or fabricated results.

### Recreation and later runtime targets

[Gen1Recomp v0.4.21](https://github.com/bryanthaboi/gen1recomp/releases/tag/v0.4.21)
was the upstream latest release when checked on 2026-12-29. Its
[pinned README import list](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.21/README.md)
enumerates eleven canonical US English titles and 18 title/revision rows.
The five GBA titles are explicitly beta upstream. These are upstream import
claims, not PokéBrute support or proved completion.

| Native recreation targets | Upstream input revisions | PokéBrute status |
| --- | --- | --- |
| Red, Blue, Yellow | Canonical listed build for each | Separate engine/presentation research only |
| Gold, Silver, Crystal | Gold and Silver listed builds; Crystal 1.0 and 1.1 | Separate engine/presentation research only |
| FireRed, LeafGreen, Emerald | FireRed and LeafGreen 1.0/1.1; Emerald 1.0 | Upstream beta; no qualified adapter |
| Ruby, Sapphire | Each 1.0/1.1/1.2 | Upstream beta; no qualified adapter |

Use [#187 to #192](https://github.com/pueo-labs/pokebrute/issues/187) and the
[assessment](gen1recomp.md). Keep two lanes separate: a faithful optional
picture of the mGBA run (fall back to the actual picture on any mismatch),
and playing the recreation as its own game. For each title/revision pin
upstream build, import identity, mod/API and graphics dependencies, review
licence/distribution, observe state, ordinary input, independent native
save and verified replay/continuity where supported, then repeat campaign,
legal stat/collection, control and postgame gates. If deterministic replay
is unavailable, report that missing guarantee rather than using mGBA's
receipt. Its Gen 1/2 RNG and optional shiny indicator do not prove retail
cartridge randomness or native shininess. No bundled copyrighted ROMs,
assets, unofficial downloads or automatic distribution linkage.

Later Nintendo DS, 3DS and Switch mainline games, additional recompilations,
fan games and revisions are separately gated future research. Their
runtime, ownership/import, save formats, input/observation, random source,
legality, platform and distribution must be independently admitted before
advertising support. Do not infer them from any GB/GBC/GBA adapter.

## Save and controller boundaries

| Game ID | Collection | Trade or external prerequisites | Controller handoff | Streaming |
| --- | --- | --- | --- | --- |
| `red-en` | Saved party, boxes, owned flags | Other version and trade paths unresolved | Route 1 supported, window unverified | Local layout only |
| `blue-en` | Saved party, boxes, owned flags | Other version and trade paths unresolved | Route 1 supported, window unverified | Local layout only |
| `yellow-en-canonical` | Saved party, boxes, owned flags | Other version and trade paths unresolved | [Route 1 keyboard takeover](development.md#desktop-co-play-and-takeover) | Local layout only |
| `crystal-en-1.1` | Saved party, boxes, owned flags, shiny status and [named wild catches](development.md#named-crystal-catches) | Starter choice, trades, version and event paths unresolved | [Starter replay forks](../tests/native_takeover.rs) and Episode 1 Watch | Local layout and sampled hunt views |
| `leafgreen-en-1.0` | Saved party only | External paths unverified | Manual play only | Local layout only |
| `emerald-en` | Saved party only | External paths unverified | Manual play only | Local layout only |

- The [save reader](../src/game/collection.rs) distinguishes owned flags from Pokémon still held. Unread boxes stay unknown. The [Crystal team report](development.md#crystal-team-planning) compares one party from a checkpoint or the latest saved revision. It does not search boxes. Separate saves never count as one collection. No automated trades.
- [Replay controls](development.md#return-to-the-original-replay) keep one manual branch until window close. T takes control or resumes it. R returns to the recording.
- In the [Crystal takeover checks](development.md#wave-8-additions-2026-12-26), three of 20 comparisons differed in renderer cache bytes. Full manual handback with fresh observations and reliable physical controller timing remains open.
- The shared [desktop capture layout](../src/desktop.rs) is local. Per-game streaming, sustained recording with synchronized audio and live flash limits remain unqualified. [#156](https://github.com/pueo-labs/pokebrute/issues/156) and [#290](https://github.com/pueo-labs/pokebrute/issues/290) distinguish taking over a displayed frame on an independent branch from disturbing the parent; no full handback proof yet. Require exactly one input owner, observable accepted-versus-rejected handoff, fresh game state and no replay or save corruption at handback. Measure actual handoff latency, input loss/duplication and resume reliability in each qualified mode.
- [Recording #159](https://github.com/pueo-labs/pokebrute/issues/159): separately qualify the clean local OBS-ready window, A/V sync, dropped frames, frame pacing, sustained CPU/GPU load and flash/reduced-motion behavior. Label actual controlled game, selected replay and sampled parallel forks distinctly. Never describe a selected best-of run as a first-try live run; report frame/time and branch work separately. Publishing stays with the player; no automatic connection or upload.

## Challenges and timing

Crystal has [solo Magikarp preparation](development.md#solo-magikarp) and one operator-guided wild victory. None of the [challenge presets](../ROADMAP.md#challenge-runs) has a verified automated clear. The catalog explicitly includes Nuzlocke, Professor Oak, solo/unevolved, move/resource restrictions, completion and version-specific side goals; each needs a pinned ruleset and independently verified finish. Campaign frames, search throughput, strict-run completions, postgame achievements, collection coverage and interactive stream responsiveness measure different tasks. None establishes a speedrun record. See [play priorities](../ROADMAP.md#play-priorities).

## What to prove next

1. **Crystal campaign.** Use the existing branch tree (#146), divergence checks (#143), comparator (#145), legal actions (#140, #141) and recovery (#150). Preserve unexpected shinies (#148). [League qualification](https://github.com/pueo-labs/pokebrute/issues/166) needs 20 wins in 100 copies from one level 50 start and a verified power-on recording through credits. Track Kanto and Red (#167) separately.
2. **One collection.** Follow [the team plan](crystal-team.md) and [collection objective](https://github.com/pueo-labs/pokebrute/issues/266). Extend the verified named catches (#83) and team care (#164) to PC storage, evolution and external prerequisites.
3. **Other classic builds.** Independently finish the admitted Red, Blue, Yellow, LeafGreen (#172, #173) and Emerald (#174) campaigns, then admit Gold, Silver, FireRed, Ruby and Sapphire with their own game contracts. Record credits and postgame separately for all eleven. Gen1Recomp (#187 to #192) remains subject to the separate licence/adapter decision; qualify its exact builds independently. Later families are research, not current support.
4. **Watching and taking over.** Connect the campaign to Desktop Watch (#155), branch selection (#157), [takeover](https://github.com/pueo-labs/pokebrute/issues/156) and [recording checks](https://github.com/pueo-labs/pokebrute/issues/159). Measure latency and playback on the selected run.

See [the umbrella issue](https://github.com/pueo-labs/pokebrute/issues/267) for acceptance and the [roadmap](../ROADMAP.md#whats-next-and-why) for implementation order. Local scripted play remains available without a model or paid service.
