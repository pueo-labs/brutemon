# Autopilot capabilities by game

**Six English builds can open sessions in current source.** The eleven
classic titles span twelve English builds because LeafGreen has two
revisions in scope. To check your edition before starting a game, run
either command below. Replace `FILE` with the path to your own ROM.

```sh
brutemon guide --game all --goal play
brutemon guide --rom FILE --goal play --json
```

The first command compares the catalog offline. The second checks the
exact image without importing it. Manual play requires a desktop build.
A headless executable can identify the same six adapters and report
`play` unavailable. Check save eligibility separately.
The [guide](development.md#check-a-game-and-goal) reports
three kinds of catalog entry.

| Catalog kind | Count | What you can do |
| --- | --- | --- |
| `adapter` | 6 | Open a [supported build](../src/game.rs) and check its available goals below. |
| `identified_only` | 6 | Match an English image and see [pending checks](coverage-plan.md#private-save-checks). No session, save import or automation. |
| `unverified_edition` | 12 | Look up a [Japanese edition](editions.md#try-it-now) by name. No verified ROM or save support. |

The 24 rows can also point to [30 related cartridge revisions](editions.md#which-revision-do-i-have) via `reference_ids`. Enter a revision ID for a read-only description. The CLI can match a file against 17 Japanese and seven English references. None grant save access, play or goals. See the [private battle tests](coverage-plan.md#playing-past-the-first-save) for narrower evidence.

The [0.7.0 preview](releases/0.7.0.md) describes the older release.
No title has a verified uninterrupted new game through credits. See the
[platform checks](development.md#supported-game-builds) for which builds
have actually been played.

Current source also offers [Crystal milestone exports](development.md#crystal-milestone-saves)
and a [Yellow beach party check](development.md#yellow-beach-check).
These CLI commands do not establish a continuous campaign or a surf run.

At Crystal's Indigo Center, [League readiness](development.md#crystal-league-readiness)
checks backups, matchups, PP and the shopping plan. The CLI accepts a
save or checkpoint. The local agent checks a checkpoint. Both leave
teaching and switching decisions to a separate play step.

The Crystal habitat and Odd Egg reports are read-only. The [reserve estimates](development.md#reserve-training-checks)
show XP and upcoming decisions without training anyone. A separate
[CLI or agent training request](development.md#one-shared-training-win)
can run one to five trips for one reserve from the Indigo nurse on a
sibling branch. Each win needs a healed checkpoint verified by a fresh
worker. Full-party training to a target level remains planned.
The [C23 CLI](development.md#victory-road-escape-comparison) also
accepts a completed Dragon Shrine save and an optional escape policy.
Two C22 imports reached independently reopened Hall saves with
[four replayed milestones](development.md#record-a-shrine-to-hall-run).
The recording ends at the Hall save. Continuous credits replay remains unverified.

The [three starter routes](development.md#three-starters-at-the-hall-of-fame)
each produced a Hall save that reopened with the expected roster.
Cyndaquil did it on the first campaign attempt. Chikorita and Totodile
finished in one call apiece in later Linux trials, using waits and move
policies selected in earlier checkpoint practice.

In a separate [League comparison](development.md#three-league-policies-on-paired-starts),
seven of 60 attempts produced Hall saves that passed a fresh boot and
ordered team check. The same two teams tried ten waits each under three
policies. These related attempts measure those starts only.

## Play and search

Each row gives the furthest demonstrated scope of a feature. A checkpoint replay repeats inputs from a captured engine state. A starter proof checks one hunt. Neither establishes continuous play through the credits.

| Game ID | Run | Replay | Story or battle evidence | Stat hunt through play | Shiny hunt |
| --- | --- | --- | --- | --- | --- |
| `red-en` | Manual | [Starter proof](../tests/native_proof.rs) | [Route 1 grind](development.md#red-and-blue) | Starter DVs | No in-game shiny trait |
| `blue-en` | Manual | [Starter proof](../tests/native_proof.rs) | [Route 1 to Viridian](development.md#red-and-blue) | Starter DVs | No in-game shiny trait |
| `yellow-en-canonical` | Manual | [Starter proof](../tests/native_proof.rs) | [Viridian healing and return](development.md#route-1-into-viridian) | Starter DVs | No in-game shiny trait |
| `crystal-en-1.1` | Manual and guided | [Episode 1 milestones](../tests/native_run_proof.rs) | [Eight badges and Hall of Fame](development.md#elite-four-and-hall-of-fame) in new-game and checkpoint trials | Starter and [encounter DVs](development.md#fishing-headbutt-and-the-odd-egg) | Starter, grass, fishing, Headbutt, Odd Egg |
| `leafgreen-en-1.0` | Manual | [Starter proof](../tests/native_leafgreen.rs) | [Five wild battles](../tests/native_leafgreen_play.rs) in a private test | Starter IV total or nature via CLI or MCP | Starter via CLI or MCP |
| `emerald-en` | Manual | [Checkpoint](../tests/native_gba.rs) | [Five wild battles](../tests/native_emerald_play.rs) in a private test | None | None |

The desktop supports manual play on all six builds. All six also support
export and [saved party level goals](development.md#saved-party-goals).
Red, Blue and Yellow have bounded grind and travel commands.
[Route checks](development.md#offline-route-checks) cover Red, Blue and
Crystal. Yellow has no route checker. A [starter allowance](development.md#starter-search-allowances)
can cover future batches from a verified checkpoint on the five builds
with starter search. Emerald has no starter search.

The [starter tests](../tests/native_starter.rs) and [Gen 3 results](development.md#wave-8-additions-2026-12-26) cover specific runs. A best result is relative to its search budget. Crystal's shiny pattern excludes all four DVs at 15. The Odd Egg has fixed spreads and rejects perfect targets. A DV target alone says nothing about stat experience. No game has a verified all-species legal acquisition plan.

## Completion coverage by classic title

[Phase 1](https://github.com/pueo-labs/brutemon/issues/267) covers eleven
GB, GBC and GBA titles. The [twelve build targets](coverage-plan.md#eleven-core-games-twelve-build-targets)
include two LeafGreen revisions. **Private test only** means a Linux
[bridge test](../tests/native_planned_boot.rs) reached the introduction,
saved through the menu, resumed, moved and saved again. It also recovered
the previous position from one sample taken during overwrite. The
[record checks](coverage-plan.md#reading-the-two-new-game-saves) cover
empty PC and party data. Gold and Silver lost clock time on restart.
[These checks](coverage-plan.md#private-save-checks) grant no play access.
The last two columns describe work still to prove.

| Title | Source and gameplay evidence | Next campaign proof | Later goals |
| --- | --- | --- | --- |
| Red | `red-en`, Boulder Badge after trainer loss with [`kanto-badge`](players-kanto.md#take-a-new-kanto-team-to-brock) | [Mt. Moon through credits](https://github.com/pueo-labs/brutemon/issues/319) | Cerulean Cave, Mewtwo, Safari Zone, Game Corner |
| Blue | `blue-en`, Boulder Badge after poison recovery with [`kanto-badge`](players-kanto.md#take-a-new-kanto-team-to-brock) | [Verify Blue routes independently](https://github.com/pueo-labs/brutemon/issues/319) | Blue exclusives and optional encounters |
| Yellow | `yellow-en-canonical`, Nidoran and Boulder Badge with [`kanto-badge`](players-kanto.md#take-a-new-kanto-team-to-brock) | [Pikachu route through credits](https://github.com/pueo-labs/brutemon/issues/319) | Cerulean Cave and [Pikachu's Beach](https://github.com/pueo-labs/brutemon/issues/281) entry and score |
| Gold | `gold-en`, Route 29 wild win, private test only | [Admit Gold and verify Johto](https://github.com/pueo-labs/brutemon/issues/320) | Kanto badges, Power Plant, Mt. Silver, Red, Bug-Catching Contest |
| Silver | `silver-en`, Route 29 wild win, private test only | [Admit Silver and verify Johto](https://github.com/pueo-labs/brutemon/issues/320) | Kanto, Red, Silver encounters and storage |
| Crystal | `crystal-en-1.1`, eight badges across checkpoints and reopened Hall saves | [Power-on through credits](https://github.com/pueo-labs/brutemon/issues/166) | [Kanto and Red](https://github.com/pueo-labs/brutemon/issues/167), Battle Tower, contest, Unown |
| Ruby | `ruby-en-1.2`, Birch rescue and lab, private test only | [Verify save sections, clock and Hoenn route](https://github.com/pueo-labs/brutemon/issues/322) | Battle Tower, contests, berries, secret bases |
| Sapphire | `sapphire-en-1.2`, Birch rescue and lab, private test only | [Verify its own story and encounters](https://github.com/pueo-labs/brutemon/issues/322) | Battle Tower, contests and exclusives |
| Emerald | `emerald-en`, checkpoint and five wild battles | [Trainers, healing, gyms and credits](https://github.com/pueo-labs/brutemon/issues/174) | Battle Frontier symbols, Safari Zone and contests |
| FireRed | `firered-en-1.1`, all starters through rival and Route 1, private test only | [Qualify 1.1 flash and party data](https://github.com/pueo-labs/brutemon/issues/321) and prove its campaign | Sevii Islands, network quests and Trainer Tower |
| LeafGreen | `leafgreen-en-1.0`, starter and five wild battles. `leafgreen-en-1.1`, all starters through rival and Route 1, private test only | [Finish 1.0](https://github.com/pueo-labs/brutemon/issues/173) and [qualify 1.1 separately](https://github.com/pueo-labs/brutemon/issues/321) | Sevii Islands, linked requirements and exclusives |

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

For [#266](https://github.com/pueo-labs/brutemon/issues/266), maintain one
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

### Planned save and team advice

A [save potential check](https://github.com/pueo-labs/brutemon/issues/325)
should start with the player's actual trainer identity, eligible encounters
and goals. A useful answer names a method, what it can yield, and what is
still unknown. Never score an entire save as perfect or defective, change
trainer IDs or restart automatically. Offer breeding, a legal trade or a
separate new adventure only when relevant.

[Target selection](https://github.com/pueo-labs/brutemon/issues/333)
should infer a role from species, moves, teammates and the goal. Explain
the choice briefly. A physical attacker and a collector can reasonably
prefer different spreads. Respect party or species overrides for level,
nature, ability, stats, shiny status and moves. Offer alternatives for
meaningful tradeoffs. Proceed with ordinary reversible choices within
the agreed rules and pause for conflicts or irreversible decisions.

The [Gen 2 reader](../src/game.rs) requires Defense, Speed and Special
DVs of 10 for a shiny, ruling out four 15s. In Gen 3, a result calculated
for a particular trainer and Method 1 encounter cannot establish the
same result for an egg or another method. Keep [mathematical predictions](mathematics.md),
reachable outcomes demonstrated by inputs and retained results confirmed
by fresh boot separate. A search timeout proves no impossibility.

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

The [edition plan](editions.md) tracks official revisions and modern engines separately. The twelve Japanese edition IDs are read-only queries. Japanese output does not enable Japanese gameplay. The [v0.4.34 importer](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.34/README.md) still specifies English releases. The following table describes the older snapshot.

[Gen1Recomp v0.4.21](https://github.com/bryanthaboi/gen1recomp/releases/tag/v0.4.21)
was the upstream latest release when checked on 2026-12-29. Its
[pinned README import list](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.21/README.md)
enumerates eleven canonical US English titles and 18 title/revision rows.
The five GBA titles are explicitly beta upstream. These are upstream import
claims, not Brutémon support or proved completion.

| Native recreation targets | Upstream input revisions | Brutémon status |
| --- | --- | --- |
| Red, Blue, Yellow | Canonical listed build for each | Separate engine/presentation research only |
| Gold, Silver, Crystal | Gold and Silver listed builds; Crystal 1.0 and 1.1 | Separate engine/presentation research only |
| FireRed, LeafGreen, Emerald | FireRed and LeafGreen 1.0/1.1; Emerald 1.0 | Upstream beta; no qualified adapter |
| Ruby, Sapphire | Each 1.0/1.1/1.2 | Upstream beta; no qualified adapter |

Use [#187 to #192](https://github.com/pueo-labs/brutemon/issues/187) and the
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

[Phase 2](https://github.com/pueo-labs/brutemon/issues/332) begins after
the eleven classics. Diamond, Pearl, Platinum, HeartGold, SoulSilver,
Black, White, Black 2 and White 2 are planned. No DS game is admitted.
Each needs a qualified runtime, exact revision and language, two-screen
and touch controls, save and clock checks, and its own replay and campaign
proof. Later platforms, fan games and additional recreations remain
separate research topics.

## Save and controller boundaries

| Game ID | Collection | Trade or external prerequisites | Controller handoff | Streaming |
| --- | --- | --- | --- | --- |
| `red-en` | Saved party, boxes, owned flags | Other version and trade paths unresolved | Route 1 supported, window takeover unverified | Local layout only |
| `blue-en` | Saved party, boxes, owned flags | Other version and trade paths unresolved | Route 1 supported, window takeover unverified | Local layout only |
| `yellow-en-canonical` | Saved party, boxes, owned flags | Other version and trade paths unresolved | [Route 1 keyboard takeover](development.md#desktop-co-play-and-takeover) | Local layout only |
| `crystal-en-1.1` | Saved party, boxes, owned flags, shiny status and [named wild catches](development.md#named-crystal-catches) | Starter choice, trades, version and event paths unresolved | [Starter replay forks](../tests/native_takeover.rs) and Episode 1 Watch | Local layout and sampled hunt views |
| `leafgreen-en-1.0` | Saved party only | External paths unverified | Manual play only | Local layout only |
| `emerald-en` | Saved party only | External paths unverified | Manual play only | Local layout only |

- The [save reader](../src/game/collection.rs) distinguishes owned flags from Pokémon still held. Unread boxes stay unknown. The [Crystal team report](development.md#crystal-team-planning) compares one party from a checkpoint or the latest saved revision. It does not search boxes. Separate saves never count as one collection. [Link Cable trading](https://github.com/pueo-labs/brutemon/issues/323) is planned. Require two identified saves, backups, verified exchanges and fresh boots on both sides. [Crystal collection planning](https://github.com/pueo-labs/brutemon/issues/324) still needs paths through storage, evolution, breeding and version-specific sources.
- [Replay controls](development.md#return-to-the-original-replay) keep one manual branch until window close. T takes control or resumes it. R returns to the recording.
- In the [Crystal takeover checks](development.md#wave-8-additions-2026-12-26), three of 20 comparisons differed in renderer cache bytes. Full manual handback with fresh observations and reliable physical controller timing remains open.
- The shared [desktop capture layout](../src/desktop.rs) is local. Per-game streaming, sustained recording with synchronized audio and live flash limits remain unqualified. [#156](https://github.com/pueo-labs/brutemon/issues/156) and [#290](https://github.com/pueo-labs/brutemon/issues/290) distinguish taking over a displayed frame on an independent branch from disturbing the parent; no full handback proof yet. Require exactly one input owner, observable accepted-versus-rejected handoff, fresh game state and no replay or save corruption at handback. Measure actual handoff latency, input loss/duplication and resume reliability in each qualified mode.
- [Recording #159](https://github.com/pueo-labs/brutemon/issues/159): separately qualify the clean local OBS-ready window, A/V sync, dropped frames, frame pacing, sustained CPU/GPU load and flash/reduced-motion behavior. Label actual controlled game, selected replay and sampled parallel forks distinctly. Never describe a selected best-of run as a first-try live run; report frame/time and branch work separately. Publishing stays with the player; no automatic connection or upload.

## Challenges and timing

Crystal has [solo Magikarp preparation](development.md#solo-magikarp) and one operator-guided wild victory. None of the [challenge presets](../ROADMAP.md#challenge-runs) has a verified automated clear. The catalog explicitly includes Nuzlocke, Professor Oak, solo/unevolved, move/resource restrictions, completion and version-specific side goals; each needs a pinned ruleset and independently verified finish. Campaign frames, search throughput, strict-run completions, postgame achievements, collection coverage and interactive stream responsiveness measure different tasks. None establishes a speedrun record. See [play priorities](../ROADMAP.md#play-priorities).

The planned [goal benchmark ledger](https://github.com/pueo-labs/brutemon/issues/326)
will separate game time, elapsed time, aggregate worker effort and resets.
Keep failed, interrupted and unfinished attempts visible. Report completion
distributions only for matching builds, goals, rules and budgets. There
is no measured time to complete every game or collection.

## What to prove next

1. **Crystal campaign.** Use the existing branch tree (#146), divergence checks (#143), comparator (#145), legal actions (#140, #141) and recovery (#150). Preserve unexpected shinies (#148). [League qualification](https://github.com/pueo-labs/brutemon/issues/166) needs 20 wins in 100 copies from one level 50 start and a verified power-on recording through credits. Track Kanto and Red (#167) separately.
2. **One collection.** Follow [the team plan](crystal-team.md) and [collection objective](https://github.com/pueo-labs/brutemon/issues/266). Extend the verified named catches (#83) and team care (#164) to PC storage, evolution and external prerequisites.
3. **Other classic builds.** Prove the Red, Blue, Yellow, LeafGreen 1.0 (#172, #173) and Emerald (#174) campaigns independently. Qualify Gold, Silver, FireRed 1.1, LeafGreen 1.1, Ruby 1.2 and Sapphire 1.2 with their own game contracts. Record credits and postgame separately per revision. Gen1Recomp (#187 to #192) still needs a separate licensing decision and its own adapter tests. DS follows the classics in phase 2.
4. **Watching and taking over.** Connect the campaign to Desktop Watch (#155), branch selection (#157), [takeover](https://github.com/pueo-labs/brutemon/issues/156) and [recording checks](https://github.com/pueo-labs/brutemon/issues/159). Measure latency and playback on the selected run.

See [the umbrella issue](https://github.com/pueo-labs/brutemon/issues/267) for acceptance and the [roadmap](../ROADMAP.md#whats-next-and-why) for implementation order. Local scripted play remains available without a model or paid service.
