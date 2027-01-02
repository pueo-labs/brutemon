# Brutémon roadmap

Updated 2027-01-01.

## Delivery waves

This is the execution order for the [73 open issues](https://github.com/pueo-labs/brutemon/issues?q=is%3Aissue%20is%3Aopen) reviewed on 2027-01-01. The later numbered foundations describe the original build order. Use the [matrix](docs/capabilities.md) for what works and the [qualification plan](docs/coverage-plan.md) for proof requirements. A wave can start collecting independent evidence while an earlier wave runs. Never promote one build on another's results.

See [twenty delivery waves and fifty acceptance checks](docs/next-waves.md) for the current work order, failure tests and release checks.

**Game time and fresh observations (#160, #169, #318, #329).** [Read the local clock](docs/game-time.md) in Crystal and plan weekday visits without assuming availability. [World records](docs/world-stream.md) now separate stable map and party facts from movement and HP and expire during silence. Verify timed flags, cold continuity and player approval before automating a visit. See the [eleven-game player guides](docs/research.md#what-players-know-that-a-route-needs).

**Desktop controls (#318, #329).** [Check recorded hunt budgets](docs/development.md#check-a-hunt-budget-on-desktop), read achievement conditions in Japanese or English, and take control from a hunt or watch session with a pad. Exercise real hardware and desktop approvals separately.

**Observations and advice (#169, #171, #318, #329).** [Watch a worker](docs/world-stream.md) through the CLI or MCP. Keep slow changes to the trainer and roster separate from the scene, movement and battle updates. On Crystal, compare a scripted next step to optional local advice at episode milestones. Require intervention and held-out evaluation before considering provider control.

**Crystal practice (#143, #166).** [Expose the chosen neutral waits](docs/quick-start.md#try-a-different-league-timing) before Victory Road and the League. Compare saved bytes and total frames across continuous and staged play. Keep fixed first attempts separate from practice-selected timings.

**Review fixes (#110, #318, #329).** Normal-speed observation keeps its base across deliberate gaps. Cancelled progress writers leave the queue even with stdout blocked. If a wild worker cannot publish a find and only writers and resting workers remain, the scheduler ends measurement and lets the remaining workers play. Continue failure checks on all three desktop hosts.

**Storage evidence (#320, #321, #322).** [Record checks](docs/coverage-plan.md#reading-the-two-new-game-saves) found a valid Gold and Silver backup under a damaged primary and a complete previous slot during all four GBA overwrites. Gold and Silver lost 71 clock seconds after a fresh start. Verify clock recovery, occupied parties and PC boxes before admitting any build.

**Waves 2 to 4 (#318, #329).** The CLI and local agent can [check progress
during play](docs/development.md#check-progress-during-play) without taking
the controller. A player can find earlier reservations even after losing a
checkpoint ID. The goal view reports the last recorded team. A new desktop batch can reserve from the same checkpoint balance.
Live steering and recovery under interruption still need separate validation.

**Build the shared core first.** Waves 1 through 10 apply to every game and take precedence over title-specific lists below. Use existing game fixtures to test shared behavior. Fix regressions immediately. Defer new routes, revision admissions and title-specific optimizations until the core passes. A provider that fails evaluation stays off. It cannot block CPU play.

**Wave 3 progress (#318, #329).** [Saved party goals](docs/development.md#saved-party-goals) share one journal across library, CLI and MCP. Users can start, retarget, check, pause, resume and cancel against published saves. The job has zero input authority. The library refreshes the game card on handback and drops controls for a mismatched revision. A synthetic roster change exercises stale refusal. Library, CLI and MCP browse earlier handoffs. Returning from desktop history reloads status. CLI and MCP can preview each change without a receipt. The Unix power-cut model tests all six goal updates and duplicate retries. Private tests cover a Yellow battle and abrupt worker exit between commands on Yellow and LeafGreen. Live steering, team identity, budgets, physical power-loss recovery and skill execution remain open.

**Steering and interruption (#318).** Desktop tasks discard revoked choices and late observations. The [starter allowance](docs/development.md#starter-search-allowances) bounds future CLI, MCP and explicitly shared desktop batches at one checkpoint. [Desktop review](docs/development.md#reserve-a-batch-on-desktop) uses one immediately following confirmation while the worker holds the session. Parallel jobs share one reservation. Desktop reviews reset on lost focus and bind the parsed history to the preview. Test physical handback at every reservation boundary and resumption of earlier checkpoints from the launcher.

**Wave 8 progress (#169, #171, #329).** [Local provider comparison](docs/development.md#local-decision-providers) supports schema-constrained Ollama choices and an opt-in NanoJev Choice adapter. Keep the offline ranker as a separate baseline. Protocol tests cover deferral and veto. A trained checkpoint, held-out calibration, reordered choices and performance under load still require independent qualification. No live promotion.

**Agent accessibility (#318, #329).** Use the [research and playtests](docs/agent-accessibility.md) in waves 1 through 10. Vary observation aids, time and permission independently. Test a simple rules bot before model comparisons. A2A remains a design option.

**Companion selection and language.** The [crew](docs/gallery.md#meet-the-crew)
has six illustrated portraits, bilingual dialogue, a preview cursor and
custom naming. Compare both languages across the library, settings,
achievements and starter review. Next verify physical pads, mixed input,
all remaining diagnostics and unrecognized game data separately.

**Appearance.** [Three interface styles and nested color families](docs/gallery.md#appearance) share settings across the launcher and game. Test each family on hardware, including text entry on handhelds and color changes during system theme switches.

**Controller and visual pass.** The title, library, controls, achievements, hunt and replay use the [pixel interface](docs/gallery.md). Seven controller choices cover automatic detection and six overrides. Import browsing works with directional actions. Next qualify the [device matrix](docs/compatibility.md#controller-layouts) on hardware, including reconnect, suspend, mixed input, remapped devices and the remaining pointer-only actions.

**Desktop progress.** The [launcher](docs/gallery.md) separates Play, Let's Play, Achievements, Utilities and Settings. A remembered import folder, per-game activity snapshot and hunt counters are available. Filtered achievements, spectator controls and estimates to the batch limit are in place. [Streaming history](docs/development.md#large-trial-histories) reduces memory in the long synthetic ledger test. Next test physical controllers, verify small windows across platforms and connect live job history to the selected save. Keep the saved publication count separate from hunt attempts.

**Handoff progress.** A private Yellow test pauses a goal, plays one bounded battle through MCP, rejects the old token and resumes from the CLI. A second test follows first saves in Red, Blue, Yellow, Crystal and LeafGreen, then checks bounded training from the new Red and Blue saves. Check actual worker interruption, Emerald gameplay and desktop handback next. The [catalog comparison](docs/development.md#catalog-comparison) separates command support from eligibility.

**Crystal campaign check.** The [full route test](docs/development.md#crystal-campaign-checkpoints) covers a new Cyndaquil game, a separate Fly detour and a repeat from Indigo with two cold boots. [Chikorita and Totodile](docs/development.md#three-starters-at-the-hall-of-fame) also finished in single calls from new games with practiced timings. Both matched their separate Indigo repeats. Next measure new starts with no timing selection, preserve a failed catch, recognize a return to Blackthorn and recover from spent moves. Keep credits, Kanto and Red open.

**Core evidence (waves 1, 4, 8 and 9).** The [power-cut model](docs/save-safety.md#interrupted-goals-and-searches) now exercises a second cut during a reservation retry. [Local measurements](docs/measurements.md#19-local-advice-and-search-checks-on-2027-01-01) cover small parallel batches and an exploratory chooser. Keep existing admission defaults and scripted play. Extend the fault model to desktop receipt handback and repeat the benchmarks under controlled load.

**Next deliverable.** Run the same bounded goal through CLI and MCP on a protected copy. Pause it, take over, change the party or location, then resume after a worker restart. The supervisor must reject the old choice, explain the changed facts, rebuild legal options and produce one receipt. Repeat through desktop. Exercise both a GB and a GBA adapter with an existing skill each. The core owns the job, authority and proof. Adapters supply the facts and legal skills.

**Eleven games in battle (#319, #320, #321, #322).** The [build-by-build tests](docs/coverage-plan.md#playing-past-the-first-save) cover a [new game through Brock](docs/players-kanto.md#take-a-new-kanto-team-to-brock) on three Kanto games with a fresh Continue after each save. Fresh English Gold and Silver reach a Route 29 wild win, both Hoenn 1.2 builds finish the rescue, and the two remakes at 1.1 cover all starters through Route 1. Test the next badge, occupied boxes, recovery and import independently. The [read-only revision list](docs/editions.md#which-revision-do-i-have) adds 24 file comparisons and six name-only records.

**Additional builds.** Gold, Silver, FireRed 1.1, LeafGreen 1.1, Ruby 1.2 and Sapphire 1.2 have [identity, checkpoint replay, two saves and cold recovery checks](docs/development.md#checking-planned-builds). Keep them outside session preparation until each build passes its own gates. The English and Japanese guide lists the storage, observation, campaign and postgame work separately.

**All editions and languages.** The eleven-title sequence is the first milestone. Use the [edition plan](docs/editions.md) throughout waves 1 to 10. Track every official region, revision and rerelease, including Japanese Green. Build English and Japanese UI, codecs and prompt tests independently of cartridge identity. Catalog lookups now include twelve Japanese edition families. The guide and saved party tracker have Japanese summaries. Japanese gameplay remains unverified. Qualify each build and each modern engine separately in later waves.

### Where the rest of the roadmap fits

| Roadmap work | Delivery waves |
| --- | --- |
| Project identity, first run, guardrails, inputs and distribution | 1, 2, 5, 10, 20 |
| Native desktop, replay, recording, companion and the Let's Play experience | 3, 5, 6, 9, 11 |
| Runtime, observation and provider decisions, hardware and performance research | 1, 7 to 10, 20 |
| Campaign priorities, League experiments 1 through 20, Crystal revisions and team preparation | 11 to 13 |
| Individual titles, battle diversity, collections, trades, rules and alternative views | 10, 13 to 19 |
| Historical milestones 0 to 4 | 1 to 9 |
| Historical milestones 5 to 9 | 6, 9 to 20. ROM hacks, standalone games and visual extraction stay behind the final scope decision. |

Retain each milestone's original acceptance tests. Historical dates and
release notes describe their recorded builds. Use the current waves for
ordering and the matrix for claims about playable builds.

### Performance work inside the core

Start with the [paired search baseline](docs/development.md#paired-starter-search-baseline).
Keep the current engine and worker admission defaults during evaluation.
Measure time to a verified result alongside controller return latency.
Run one experiment at a time and retain negative findings.

| Gate | Experiment | Reject the change if |
| --- | --- | --- |
| 0 and 4, #343 | Compare per-delay claims with bounded worker ranges. Vary worker count, then range size. Charge setup, restored checkpoints and discarded work. | Cancellation loses an unplayed tail, repeats a credit, changes the winner or delays handback. |
| 0 and 4, #345 | Sample memory as budgets grow. Compare streamed batches with the complete journal and final ordering. Interrupt publication and fill the disk. | An attempt, failed read, rare candidate, replay lineage or recovery point disappears. |
| 3, #344 | Separate emulation, paired memory reads, buffer allocation, IPC and verification. Compare compact observations against full observations by game phase. | A stale or unknown layout authorizes play. Always use full checks for candidates, handback and evidence. |
| 2, #346 | Compare exact complete-state reuse against exhaustive small battles and held-out native play with equal budgets. Include build, policy, rules, depth and epoch in the key. | A legal choice, score, tie order or replay differs. Record the smallest counterexample. |
| 5, #342 | Compare pinned mGBA, a measured bridge improvement and a separate clean-room GB research prototype on synthetic programs. Qualify GBA separately. | Timing, input, display, audio, replay or takeover diverges. Keep the eleven titles ahead of a new engine or DS work. |

### Shared core

| Wave | Build once | Evidence needed to advance |
| --- | --- | --- |
| 1 / Protect progress | Exercise the existing session, worker, controller, save and checkpoint boundaries. Profile before optimizing. Assess crash simulation costs (#118, #110). | Kill a worker during publication. Reopen the prior valid revision, preserve source bytes, reject a second writer and prove no duplicate publication. Record CPU, memory, elapsed time and total worker frames. |
| 2 to 4 / Native Brute harness | Implement the [Pi-style loop](docs/architecture.md#native-brute-harness) in Rust. Persist a versioned job, rules, branch, budgets, owner, event journal and receipt. Support steering, follow-ups, cancellation, handback and recovery (#267, #318, #329, #140, #141, #148, #150). | Pass the next deliverable above. Replay new, imported, cancelled and duplicate requests. No stale input, no refused offers in the 15-run check and no lost rare finds. Detect ten staged failures and recover at least eight. |
| 8 / Decisions and evidence | Keep CPU logic as the default. Compare search, a local Jev-style typed ranker and optional general local LLM plans through one validator. Keep knowledge hints inert. Record all failures, deferrals, latency and cost (#168, #169, #170, #171, #288, #326, #329, #333). | Prove model-off isolation and fallback on reordered, contradictory, stale, malformed or late replies. Split runs by ancestor before branching. Measure coverage, calibration, regret and throughput with 1 to 12 workers. A documented rejection is a valid outcome. See [promotion tests](#local-chooser-qualification). |
| 7 / Shared gameplay skills | Define adapter contracts for story facts, navigation, prompts, battle, supplies, training, encounters, storage, trades and challenges. Separate requested goals, eligibility, legal choices, effects and verified outcomes (#83, #149, #160, #161, #162, #164, #165, #266, #271, #282, #323, #324, #325). | Run the same contract suite across different generations. Missing evidence blocks action. Check cap overshoot, roster drift, unread boxes, lost partners, forbidden actions and partial writes. Keep every unsupported operation disabled. |
| 4 and 9 / Search and proof | Share branching, diversity checks, fixed budgets, protected results, replay and the benchmark ledger across tasks (#143, #145, #146, #326). | Interrupt each publication, replay one lineage, detect a changed input and charge discarded branches. Compare fixed runs with a retained tree. Repeated waits alone cannot establish independent trials. |
| 5, 6 and 10 / Player control and release checks | Use one job in desktop, CLI and MCP. Show story, starter search, decisions, branch choices and spectator layouts. Test keyboard, controller, scaling, focus, suspend, capture and flash limits (#151, #154, #155, #156, #157, #158, #159, #125, #242, #330). | Watch one existing episode. Take over 20/20 times at the displayed frame. Verify no further automated input, a safe return, matching receipts and a model-free cold start. Record hardware gaps separately. Review synthetic screenshots and docs before expansion. |

**Core exit review.** Record each shared check, platform, build and unresolved limitation. Block expansion on unsafe saves, stale authority, unrecoverable jobs or inconsistent receipts. Keep optional models, hardware and specific game skills disabled wherever evidence is missing. The gates do not require every platform or a winning model.

### Game qualification after the core

Existing footage-free fixtures and replay controls can run throughout core work. The following waves add new game behavior. Keep the original acceptance criteria on each linked issue.

| Wave | Player outcome and work | Evidence needed to advance |
| --- | --- | --- |
| 11 and 12 / Reach Indigo reliably | Complete Crystal facts, prompts, routes, puzzles, purchases and fixed encounters. Compare Bugsy policies, gym counters and Victory Road PP from matched starts. Train the selected reserve, then multiple members under individual caps. Compare existing Water coverage, training alone and approved Ice coverage (#160, #161, #162, #164, #165, #149, #282, #284, #286, #325). | Verify all badge transitions and reopen C23. Require 20/20 Ice Path crossings. Check named roster, XP, move slots, evolution limits and costs after each trip. Test trap, lethal entry, depleted PP, loss and denied teaching. No automatic switch from a forecast. |
| 12 and 13 / Finish Crystal | Connect C1 through C25, credits and cold boot. Test whether different waits produce different battles before comparing fixed runs with retained branches. Recover after interruption at every publication. Continue through Kanto and Red on the winning lineage (#143, #145, #146, #166, #167). | Freeze one level 50 Indigo start and 100 timings. Require 20 verified Hall wins, counting failures. Separately replay power-on through credits, reject an altered input and reopen the ordered team. Verify 16 badges and test Red at level 75 with 20 Hyper Potions, targeting 10/100. |
| 14, 16 and 17 / Extend existing games | Give Red, Blue and Yellow independent rival, healing, first badge, blackout and League routes. Retest Yellow's follower. Build trainer, menu, healing and badge loops separately on LeafGreen 1.0 and Emerald (#319, #172, #173, #174). | Per game, cold boot after badge one, resume midgame and replay to credits. Check LeafGreen across 10,000 samples, 200 doors and 50 battles with zero false reads, then 500 battles without a wrong menu choice or stall. Require 16/20 Emerald seventh-badge to Seafloor Cavern arrivals. |
| 15 to 17 / Admit six revisions | Guide identification and private button-driven two-save checks are available. One interrupted overwrite per build recovered the original room in a fresh core. Follow with Gold and Silver RTC and backup recovery, FireRed 1.1 and LeafGreen 1.1 flash and party parity, then Ruby and Sapphire 1.2 clock, save sections and distinct villain events (#320, #321, #322). | Per revision require blank boot, in-game save, independent import, damaged latest slot, party and PC agreement, verified menus, battle and takeover before enabling automation. Repeat wave 8 progression. No shared offsets by assumption. |
| 13 and 18 / Keep a collection | Complete played hunts, gifts and eggs. Map each Crystal species through access, capture, storage, breeding, evolution, nickname and source-specific stat constraints. Qualify local Red and Blue trades before other pairs (#83, #266, #324, #323, #333). | Distinguish seen, owned and held on one save. Replay legal inputs for claimed targets. Require two backups, explicit offers, disconnect recovery, both cold boots and a verified trade-back. Keep blocked sources visible. |
| 19 / Test special rules | Persist challenge history. Exercise solo Magikarp, permanent losses, no shops or nurses, fixed moves, indirect damage, pre-badge collection and Yellow surfing (#271, #272, #273, #274, #275, #276, #277, #281). | Inject a forbidden action and a missing prerequisite for each ruleset. Stop before violating a rule, log the reason and replay each claimed finish under its original rules. Verify surf access separately from score. |
| 19 and 20 | Qualify optional presentations and modern recompilations separately after the core (#187, #188, #189, #190, #191, #192). Keep glitch categories research-only (#327). Start DS qualification after all eleven classics (#332). | Require independent runtime, rights, input, clock, display and save decisions. No inherited compatibility or automatic new dependencies. |

### Review and repair cadence

- **Every change** starts with a reproducible player problem and a control. Save the failing case privately, add the smallest public synthetic regression, repair the cause and rerun both. Count unsuccessful branches, resets, interventions, game time and elapsed time. Separate battle quality from full-run progress as in the [PokéAgent challenge](https://arxiv.org/abs/2603.15563).
- **After every even wave**, pause feature expansion for a bug hunt. Interrupt workers and writes, replay stale commands, restore a damaged latest revision and check resource bounds. Retest every affected build and fix regressions before continuing. Repeat immediately for any save or control change.
- **Before each merge**, follow [independent review](CONTRIBUTING.md#independent-review-before-merge) on the final commit. Check dependency graph, native lifetimes, path handling, IPC, controller epochs, privacy and offline behavior. Report security findings privately. Fix and re-review. Require owner review for material risk.
- **At each wave exit**, reconcile issue acceptance checks with CI and private evidence. Update the README, matrix, development notes and changed contracts. Run the [public render process](docs/development.md#public-desktop-images) on visible changes. Inspect every changed image for paths, real names, game frames and metadata. Omit game pixels at source, including blurred or pixelated footage. Reuse identical images. Close only issues whose full criteria passed.

## Project identity (#311)

Current source builds ship Brutémon with both command names. Preserve the [compatibility contract](docs/upgrade.md) in packaging and future releases. The v0.7.0 preview retains its original name.

## Native desktop progress

Implemented in source: shared achievements derived from save history, a co-player with a customizable name, six animated creatures with distinct movements, local JSON accessories and 56 reactions, a first-run storage preview, library switching for one launch, saved launcher appearance, and a separate replay audience window. Remaining work includes a durable job queue, interactive terminal view, per-game achievement expansion, remembering additional libraries, live worker audience layouts, and guided cartridge return. Keep hardware confirmation with the owner. Hosted tests cover platform builds. Verify real input, scaling and capture on each operating system separately.

## Play priorities

The campaign order below starts after the [shared core](#shared-core). **Phase 1 covers the eleven GB, GBC and GBA classics.** The
[qualification plan](docs/coverage-plan.md) lists twelve target builds,
including two LeafGreen revisions. Six builds have adapters. Crystal has
reopened Hall saves from checkpoints. No title has a continuous verified run
from a fresh start through credits. Plan Gen1Recomp #187 through #192 as a separate optional integration.

| Campaign order | Work still required |
| --- | --- |
| Crystal 1.1 | [Qualify the League and record credits](https://github.com/pueo-labs/brutemon/issues/166), then reopen and prove postgame goals separately. |
| Red, Blue, Yellow | [Extend Route 1](https://github.com/pueo-labs/brutemon/issues/319) to a verified badge and test recovery per game before continuing. |
| LeafGreen 1.0 and Emerald | Move from wild battles to trainers and gyms on [LeafGreen](https://github.com/pueo-labs/brutemon/issues/173) and [Emerald](https://github.com/pueo-labs/brutemon/issues/174). |
| Further classic builds | Independently admit [Gold and Silver](https://github.com/pueo-labs/brutemon/issues/320), [FireRed and another LeafGreen revision](https://github.com/pueo-labs/brutemon/issues/321), then [Ruby and Sapphire](https://github.com/pueo-labs/brutemon/issues/322). |

**[Phase 2 covers Nintendo DS](https://github.com/pueo-labs/brutemon/issues/332)**
after the eleven classics. The [nine planned titles](docs/capabilities.md#recreation-and-later-runtime-targets)
need separate native runtime, touch, dual-screen, clock and save qualification.
No DS build is supported today.

Aim for virtual couch co-op. Start with a status check on the player's current save. Offer achievable goals, from finding a teammate or training for a gym to finishing a campaign. Let the player pass the controller, watch, take over and hand it back after a detour. Recheck the game before resuming, explain what changed and respect the player's rules. Test these skills in [challenge runs](#challenge-runs). For example, after a missed attack, should the team spend its last Potion, change leads or take a different route?

The [finish planner](docs/finish-practice.md) now checks a closed session
from the CLI and MCP. It offers ordered checks in English or Japanese on
the CLI. Checkpoint branches require a published in-game save. Next,
verify the start in the live game, compare routes on
disposable copies and record costs and losses against the same finish.
Keep [category experiments](https://github.com/pueo-labs/brutemon/issues/327)
separate from an ordinary practice request.

Speedrunning is welcome. Faster routing, fewer unnecessary battles, better resource use and smarter move choices all help ordinary play. Compare time and frames under the same rules. Report resets, scouting and work on discarded branches separately. A fast replay of a selected branch only measures that branch.

The larger goal is an optional autopilot that plays the whole game, not merely a hunt or a fast route. Choose ordinary completion, best-observed luck, legal stat or shiny collection, postgame or a challenge preset; watch the game, take over and hand back whenever safe. The [completion and capability matrix](docs/capabilities.md#completion-coverage-by-classic-title) names every target title and separates current evidence from planned proof. A lucky run is the best observed under a recorded search budget, not a guarantee of a global optimum. Preserve one continuous input lineage, the player's earned saves and all selected rare finds. [#267](https://github.com/pueo-labs/brutemon/issues/267) owns this product goal; [#266](https://github.com/pueo-labs/brutemon/issues/266) owns collection and nickname presets.

### Planned co-player work

- **Resume a goal.** [Durable jobs](https://github.com/pueo-labs/brutemon/issues/318)
  should share rules, budgets and progress across desktop, CLI, an optional
  terminal view and MCP. Test new, imported, interrupted and hand-played
  saves. After takeover, recheck the game, party, location, inventory,
  story and challenge history. Stop without input on missing evidence.
- **Choose the next action.** The planned [native Rust supervisor](https://github.com/pueo-labs/brutemon/issues/329)
  keeps a deterministic local CPU path with no account or model. Optional
  local scorers and general models may propose typed actions. Check each
  against fresh observations and verify its outcome. Never expose raw
  inputs or memory edits. Keep cloud spending disabled by default.
- **Train the right team.** Extend [short reserve trips](docs/development.md#one-shared-training-win)
  to [chosen members or an entire party](https://github.com/pueo-labs/brutemon/issues/325)
  with individual targets up to level 100. Preserve names, roster, moves,
  evolution limits and challenge rules. [Audit the save](docs/capabilities.md#planned-save-and-team-advice)
  for the chosen goal and explain role-based defaults without repeated prompts.
- **Keep one collection.** Map each [Crystal acquisition](https://github.com/pueo-labs/brutemon/issues/324)
  through catches, PC storage, breeding and evolution. [Link Cable trades](https://github.com/pueo-labs/brutemon/issues/323)
  require two identified saves, two backups and verified results on both sides.
- **Measure each goal.** [Research](https://github.com/pueo-labs/brutemon/issues/333)
  should publish source-specific constraints and independently checked
  examples. A theoretical RNG state needs a legal input replay to show
  reachability. The [benchmark ledger](https://github.com/pueo-labs/brutemon/issues/326)
  must count failures, interruptions, resets, game time, elapsed time
  and total worker effort for comparable starting conditions.
- **Play from the couch.** [Native platform checks](https://github.com/pueo-labs/brutemon/issues/330)
  should cover first launch, file selection, text entry, controller focus,
  suspend, resume and takeover on Linux, Windows, macOS, Steam Deck and
  SteamOS living-room hardware. Test handheld and TV layouts, heat and
  battery under load. CI builds do not establish hardware qualification
  or real macOS gameplay.
- **Review changes.** Apply the [contribution policy](CONTRIBUTING.md)
  and [review gate](https://github.com/pueo-labs/brutemon/issues/331)
  to every contribution. Check security, correctness and dependency
  changes. Add no new direct or transitive dependencies.

### Maybe later

[Glitch categories](https://github.com/pueo-labs/brutemon/issues/327), exploit-based sequence breaks and cheat-assisted speedrun formats are deferred. They are outside the current campaign and challenge milestones. Any future proposal needs its own rules and evidence. The [play-only contract](DESIGN.md#the-hunting-principle) still forbids manufacturing outcomes by editing saves, injecting game state or forcing RNG values.

## Guardrails on main after v0.7.0

[Cartridge preflight](docs/development.md#cartridge-receipts) checks
the proposed bytes before using a receipt. [Hunt reports](docs/hunt-analysis.md)
separate verified reads from delay coordinates. The quick start follows
the winning export. Verify checks links, CLI examples and test filters
even on documentation changes. Physical recovery after a partial write
still requires case-specific review.

## First-run and offline advice

Main after v0.7.0 adds [task help and scoped diagnostics](docs/development.md#first-run-and-recovery)
for [289](https://github.com/pueo-labs/brutemon/issues/289). The
[offline evidence experiment](https://github.com/pueo-labs/brutemon/issues/288)
now has an international Crystal Odd Egg reference and an independently
read Route 46 encounter control. [Route checks](docs/development.md#offline-route-checks)
add Red and Blue Route 1 tables, a weekday gift, a wrong-edition
event and a rumor control. Still open are independent held-out review and
comparison with optional specialist assistance. Keep all hints inert.

## Replay control

The [replay window](docs/development.md#return-to-the-original-replay)
keeps one manual branch in memory across a return to the recording.
For [#156](https://github.com/pueo-labs/brutemon/issues/156), still
qualify durable manual progress, physical controllers, worker failures
and a separate autopilot action with a fresh observation of the branch.

## League experiments

Three stalled Victory Road training greetings now advance on the matched starts. All twelve five-trip requests still stopped early. Keep move and threat refusals intact. Next compare a safer training area and explicit move review before extending the loop (#286, #325).

The [read-only team PP comparison](docs/development.md#crystal-league-readiness) now identifies shortfalls against repeated opponents and compares the additional attempts from training each healthy reserve individually. Next replay the same team before and after training. Measure actual PP spent before Karen and test safe entry separately.

The [0.7.0 comparison](docs/development.md#comparing-league-starts)
reached Lance on six starts but recorded zero wins in 22 attempts.
Current source preserves the completed Victory Road report on a later
League play failure (#284). Reserve training checks both participants
before rotation and requires a fresh observation before departure
(#286). Broader route and team comparisons remain open.

The [C23 resource report](docs/development.md#where-victory-road-costs-accumulate)
separates the cave and rival from healing at Indigo. Current source
adds [one optional rest and a rival assessment](docs/development.md#route-26-recovery-and-rival-readiness)
to CLI and checkpoint automation. Next compare more timings, including
restricted healing and depleted attacks, before selecting a route
automatically (#284).

From two earlier shrine saves, the [Victory Road comparison](docs/development.md#victory-road-escape-comparison)
produced four reopened Hall saves in 22 opt-in attempts, including
one with the named team. The default earned one in 22. A separate
[Route 45 recheck](docs/development.md#additional-delays-and-route-45-recovery)
recovered both blocked descents but neither rerun won the League.
[Continuous shrine recordings](docs/development.md#record-a-shrine-to-hall-run)
replay C22 through C25 on two of those same starts. These repeat wins
do not increase the success counts. Extend recording back to a blank
start and forward through the credits. Use the road readings to
compare resource costs and losses before authorizing new tactics.
Preserve the [Typhlosion wait-14 regression](docs/development.md#typhlosion-at-wait-14).
Only five of 22 pairs had different Hall outcomes. Four favored
conservation and one favored the default. Repeat on more starts and
measure failed escapes before changing the default.
Keep the [level 50 qualification](docs/development.md#level-50-league-qualification)
separate. Both League benchmarks now require the same fresh boot
and ordered team comparison. The 20/100 target remains open.
Use `plan-prep --level-budget` before committing to a route. Compare
projected splits with actual party gains starting before the lead
outgrows the cap. Recheck moves and evolution along the way. A reserve
switch report now identifies which opening moves threaten the veteran.
It cannot guarantee a win or an achievable XP split.
Next test the [existing Water teammate](docs/crystal-team.md#one-free-move-slot)
with training alone and training plus Ice coverage, then measure
whether a safe switch outperforms the existing lead. Include the cost
of training, PP consumption and earlier losses. Use the same discipline
for [Victory Road](https://github.com/pueo-labs/brutemon/issues/284)
and [gym preparation](https://github.com/pueo-labs/brutemon/issues/282).

Main after v0.7.0 ranks healthy reserves and supports a
[reversible Indigo lead swap](docs/development.md#crystal-lead-rotation).
The [training report](docs/development.md#reserve-training-checks) flags XP, move-slot and evolution decisions.
The opt-in battle switch checks the original team and opponent again
before confirming. [Reserve training](https://github.com/pueo-labs/brutemon/issues/286)
now supports [up to five trips](docs/development.md#one-shared-training-win)
on one branch from the CLI or a local agent. Each win requires a fresh
worker to verify the healed team before another trip. Krabby completed
two successive wins. Poliwag and Magikarp each stopped on their second
encounter. In the earlier single-trip tests, six of ten trips produced reimported
saves. Four stopped before switching. The
[55 League trials](docs/development.md#league-after-shared-xp) at
reserve levels 10 through 12 earned no Hall saves. Next decide how to
handle the first move prompt and compare sustained training, Ice
coverage and safe trainer switches at useful levels. The opening check does not predict
trainer switches or later turns.

[League PP comparisons](docs/development.md#compare-league-move-use)
can trace remaining moves through Lance. Across [60 paired attempts](docs/development.md#three-league-policies-on-paired-starts)
standard and coverage each produced three verified Hall saves and
mixed produced one. Coverage gained a Typhlosion win and lost the
Meganium win. Use the command samples to compare HP and PP costs.
Preserve both [standard wins](docs/development.md#league-regression-cases)
at Typhlosion delay zero and Meganium delay 151 before changing defaults.
Check missing coverage as well as spare PP in the Karen and Lance forecasts.

For Yellow, the saved party report
separates a Surf user from a qualifying Pikachu and reports the saved
map. Live entry and scoring remain open.

### Next twenty experiments

These are ordered follow-ups for the Crystal waves after core qualification. Keep paired starts, record failed attempts and
inspect changed game state before another action. Advance a default policy
only after the corresponding comparison.

| Order | Experiment | Evidence needed |
| ---: | --- | --- |
| 1 | Recover the pre-rival route ([284](https://github.com/pueo-labs/brutemon/issues/284)) | Compare HP, PP and blackouts at the intercept across starters. |
| 2 | Conserve PP on wild encounters | Compare fighting and escaping, including failed escapes. |
| 3 | Check healing detours before the gate | Count time, items, losses and arrival HP against the direct route. |
| 4 | Identify safe party rotations ([164](https://github.com/pueo-labs/brutemon/issues/164)) | Confirm the new lead and unchanged teammates after every switch. |
| 5 | Train an existing Water teammate | Measure useful levels per battle and restore the intended lead. |
| 6 | Protect the chosen roster during evolution | Require explicit evolution rules and verify names, species and DVs. |
| 7 | Compare Waterfall and Surf | Check actual damage, PP and move-slot cost on the same party. |
| 8 | Compare Icy Wind with no teaching | Verify the learner, spare slot, one TM spent and preserved HMs. |
| 9 | Screen switches into Fire moves | Reject lethal entries, trapped leads and unread opponents. |
| 10 | Revisit Koga | Measure losses to Forretress and whether conserving PP costs turns. |
| 11 | Revisit Karen | Compare healing, switching and staying in against Houndoom. |
| 12 | Budget for all three Dragonite | Track Ice PP, accuracy and HP through Lance, including failed attempts. |
| 13 | Repeat the named-team comparison | Same two starts and delays, cash floor and independently booted saves. |
| 14 | Qualify the level 50 route ([166](https://github.com/pueo-labs/brutemon/issues/166)) | Run the separate 100-start test and report the 20-win threshold. |
| 15 | Record a continuous credits run | Replay from power-on without joining checkpoint recordings. |
| 16 | Enter Kanto ([167](https://github.com/pueo-labs/brutemon/issues/167)) | Verify postgame flags and restart from a genuine Hall save. |
| 17 | Compare gym detours ([282](https://github.com/pueo-labs/brutemon/issues/282)) | Charge recruitment, shopping and training against each badge. |
| 18 | Extend solo Magikarp | Prove each permitted action through the next trainer and preserve a stop on a rule violation. |
| 19 | Validate Yellow beach access ([281](https://github.com/pueo-labs/brutemon/issues/281)) | Pair a qualifying party with an ineligible one and observe actual entry. |
| 20 | Compare local decisions ([168](https://github.com/pueo-labs/brutemon/issues/168)) | Replay held-out positions and measure wins, latency and refusals before enabling any model. |

## Crystal progress by revision

Version 0.7.0 is a source-only development preview. <!-- current:version -->
The earlier [0.6.0 pre-release](https://github.com/pueo-labs/brutemon/releases/tag/v0.6.0) published on 2026-12-26 points to `b185e79`. Desktop Watch covers Episode 1. Separate headless episode tests played through the seventh badge. Those tests predate the resumable `campaign` command.

### Changes in 0.7.0

The [release notes](docs/releases/0.7.0.md) summarize the campaign, team and battle changes. Desktop Watch still covers Episode 1.

Crystal now scores Flail and Reversal from the user's HP. The [battle planner](docs/development.md#two-turn-battle-search) recalculates their power after an incoming hit. Recovery checks account for Disable, status and accuracy. These are decision tests. A solo badge and a new paired boss benchmark remain open.

Crystal preparation can now read the latest in-game save. The [solo Magikarp check](docs/development.md#solo-magikarp) covers preparation after capture. A private menu and battle probe reached a first win. Automating those decisions, preventing evolution and recording a continuous run are still open.

The [solo report](docs/development.md#solo-magikarp) now chooses a next step from health, status, medicine, party order and usable moves. A named hunt checks the same trainer and species question twice before accepting the prompt.

The [game matrix](docs/capabilities.md) tracks [autopilot](https://github.com/pueo-labs/brutemon/issues/267) by build. [Collection planning](https://github.com/pueo-labs/brutemon/issues/266) uses mixed-case story names by default in [offline nickname and Crystal goal previews](docs/development.md#offline-name-and-collection-previews). New [Crystal species hunts](docs/development.md#named-crystal-catches) can catch and name one teammate per branch. PC history and hands-off collection remain open. MCP can resume a bounded Crystal checkpoint on a branch. The [League benchmark](docs/development.md#level-50-league-qualification) still needs a qualifying level 50 checkpoint.

The headless [campaign runner](docs/development.md#crystal-campaign-checkpoints) accepts goals C1 through C25. Each step needs a supported start and readable story facts. Restoring a checkpoint copies the session. It does not publish a game save to the parent or merge teams across branches.

| Goals | What the runner checks |
| --- | --- |
| C1 through C12 | The [earlier implementation](https://github.com/pueo-labs/brutemon/tree/fcc7eb4) reached Jasmine's Mineral Badge. The runner checks Goldenrod and Olivine purchases and uses the ROM's Surf and Strength compatibility. |
| C13 through C15 | The Lake of Rage, Team Rocket Base and Pryce's Glacier Badge each have a checkpoint. |
| C16 through C18 | The runner checks the basement door, Card Key and Goldenrod Radio Tower. It counts frames per milestone and limits return trips after defeats in Goldenrod. |
| C19 | From the cleared Radio Tower, the runner reaches [HM07 Waterfall](docs/development.md#hm07-waterfall) on Ice Path 1F. The receipt event and TM/HM pocket must agree. Teaching is a separate step at C23. |
| C20 | The [Ice Path crossing](docs/development.md#crossing-ice-path) uses Strength, drops the second boulder and jumps through the third hole. The runner checks the Blackthorn visit flag and city map. |
| C21 | [Blackthorn Gym](docs/development.md#blackthorn-gym) requires the two eastern bridges and Clair’s defeat. A verified return after a loss can lead to another challenge. The party still has seven badges. |
| C22 | The [Dragon’s Den route](docs/development.md#dragons-den) uses Surf and Whirlpool, answers the five shrine questions and checks all eight Johto badges. |
| C23 | The [Indigo Plateau route](docs/development.md#indigo-plateau) accepts a prepared restart at the Blackthorn Center door or finds a Waterfall user, crosses Tohjo Falls and Victory Road, then checks the visit flag and party health at the center. |
| C24 | The [League route](docs/development.md#elite-four-and-hall-of-fame) checks medicine purchases and all five trainer victories. |
| C25 | The CLI checks Hall of Fame entry and a new save revision. A saved shrine start also checks a cold boot and a continuous replay. |

[Preparation advice](docs/development.md#crystal-preparation-advice), [team planning](docs/development.md#crystal-team-planning) and opt-in [battle search](docs/development.md#two-turn-battle-search) are also available in source. The team report compares one to six requests with one party from a checkpoint or the latest in-game save. Each non-egg member can fill at most one request.

**What the team experiment proves.** In the [Linux Crystal 1.1 experiment](https://github.com/pueo-labs/brutemon/pull/260), a copy of a kept Totodile export reached C18. The team report matched the starter family and DVs at all 17 guided checkpoints, skipping optional C11. The final party included a level 50 Feraligatr. The export stayed unchanged. This used a default name and the best of 32 attempts. Matching DVs alone cannot prove identity, and this run did not establish a perfect starter or a completed custom roster.

The [named export check](docs/crystal-team.md#a-named-export-through-the-first-badge) followed each of the three Crystal starter families through the first badge and a second fresh boot. It also rejected a mismatched trainer ID.

[Milestone saves](docs/development.md#crystal-milestone-saves) now turn eligible Crystal checkpoints into independently booted saves on sibling branches. C1 through C23 passed a named team check after reimport. The [gym strategy guide](docs/crystal-strategy.md) outlines counters for [paired trials](https://github.com/pueo-labs/brutemon/issues/282). Yellow can [check for a party Pikachu with Surf](docs/development.md#yellow-beach-check). Live entry and scoring remain [open](https://github.com/pueo-labs/brutemon/issues/281).

### Challenge runs

The [challenge planner](https://github.com/pueo-labs/brutemon/issues/271) is planned. Keep the player's rules fixed, choose among legal actions from the current observation and check the result before continuing. A late save can start practice. A verified run needs evidence back to the declared start. These are reusable rule presets over the same co-player, not separate engines. The first six retain their existing implementation issues; the additional catalog is future coverage under #271, #266 and the relevant title's admission gate, not a claim of playable challenge modes.

| Challenge | Decision to demonstrate |
| --- | --- |
| [Sushi vs Red](https://github.com/pueo-labs/brutemon/issues/272) | Spend Splash PP on a safe opponent, leave and pick a fresh fight. [Preparation advice and one private win](docs/development.md#solo-magikarp) only. |
| [Hardcore Nuzlocke](https://github.com/pueo-labs/brutemon/issues/273) | After a faint, rebuild under the cap with the encounters left. |
| [No Centers or Marts](https://github.com/pueo-labs/brutemon/issues/274) | Reroute for pickups when damage changes the supply budget. |
| [No new moves](https://github.com/pueo-labs/brutemon/issues/275) | Decide whether to wait for a higher-level catch with better moves. |
| [No direct damage](https://github.com/pueo-labs/brutemon/issues/276) | Compare residual damage with survival time and replan after a cure. |
| [Professor Oak](https://github.com/pueo-labs/brutemon/issues/277) | Recompute the obtainable Dex before each badge on one save. |
| Classic Nuzlocke and variants | Declare first eligible encounter per area, permanent faint, naming, duplicates, gifts, shiny exception, blackout and retry rules; no unreported reroll. Hardcore adds level caps, Set mode and battle-item restrictions. |
| Magikarp across every applicable title | One unevolved Magikarp from its first eligible acquisition, or a separately named all-Magikarp party. Track earliest legal catch, pre-catch story start, moves, PP, forced partner battles and field helpers as declared rules; do not assume every title is winnable. |
| Caterpie army / first-route roster | Six Caterpie if legitimately obtainable, or freeze the first-route species/individuals. No substitutions, evolution or late recruitment unless the preset permits it. Check version availability and mandatory battles before declaring feasibility. |
| Solo, unevolved and single-stage/family | One identified permitted combatant (or declared family), explicit evolution and field-helper exceptions, moves/PP and battle-entry history. A mandatory double battle may make a strict preset impossible. |
| Monotype, themed roster and starter-only | Verify party eligibility at every battle entry and evolution; declare when the theme begins and whether dual types or forced helpers count. |
| Low level, level caps and no optional grinding | Preserve per-badge/boss caps and compare experience gained, forced fights, training detours and encounter eligibility; do not fake level or experience. |
| Metronome only / Splash only / one move | Restrict battle choices to the named move or explicitly permitted category; distinguish selected move from generated move and declare indirect damage, Struggle, forced choices, PP recovery and helper rules. Verify the move is legitimately available before the declared start. |
| Limited move slots, no TMs/tutors | Freeze allowed teaching rules, legal PP recovery and fallback; reject automatic replacement or illegal damage rather than silently bending the rule. |
| No healing items / no battle items / limited inventory | Distinguish bag use in battle from overworld healing, nurse visits and unavoidable story healing; prove resource history and safe refusal. |
| Limited catches, gift-only, encounter-limited or item-only | Declare the eligible source and allowed exceptions before play. Stop if a required route is infeasible under the chosen rules; practice is separate. |
| Perfect-stat, shiny-only and living Dex | Use the [legal collection contract](docs/capabilities.md#legal-collection-and-stat-targets), version and one-time choices. Never treat an impossible perfect-shiny combination as a missing ordinary catch. |
| Badge order, trainer completion and no optional skips | Declare allowed route, named mandatory/optional trainers and postgame target; report unresolved counters, not a fabricated all-trainers flag. |
| Worst-stats team / win with terrible luck | Deliberately search for the lowest attainable legal stats, unfavorable encounters or battle rolls while meeting the win condition. Rank candidates by a declared adverse metric and preserve every attempt; do not damage the save, edit RNG or count a loss as a successful challenge. |
| No-reset and luck-optimized variants | Keep strict single-history runs apart from explicitly permitted search/branch variants; charge all rolls, discarded work, resets and manual assistance. |
| Version-specific side and postgame challenges | Prove actual activity entry, scoring, streak/award or story state; see the [title matrix](docs/capabilities.md#completion-coverage-by-classic-title). No requirement to perform arbitrary minigame or linked-player activity to count credits. |

Every preset records a version, exact game/engine, starting state, permitted inputs, eligibility and fail/finish conditions, any necessary exceptions, whether scouting/branches/reset are allowed, and reviewable violations. Validate the rule before input and the observed result afterward. Replan from the actual save after manual play; if history is missing, mark the strict run unverified rather than inventing it. A successful practice branch is not a completed strict challenge. Compose rules only when their constraints and priority are explicit; distinguish proven logical/build impossibility, externally blocked, unknown legality, and no success found within the stated budget. A failed search is not proof of impossibility. Compare ordinary CPU, favorable-luck and adverse-luck search, and optional local proposals on paired held-out starts under matched branch/attempt/frame budgets. Record full outcome distributions, legal completions, losses, refusals, interventions, replay divergence, branch/reset count, all work and wall time; no accepted illegal actions. The point is both fun and data, not a cherry-picked winner or a score gamed by irrelevant bad rolls.

## Foundations

This is an implementation plan. Priority describes intended order; dependencies identify what must actually be available. There are no calendar estimates.

Implemented so far (Windows gameplay evidence from 2026, and Linux headless gameplay evidence from 2026-12-23):
- The Rust core, process-isolated mGBA workers, and an experimental Slint viewer boot and control Yellow.
- Saves are published as immutable revisions with recovery.
- Deterministic runtime checkpoints and memory-assisted observation are in place.
- New-game sessions are supported.
- A headless Yellow starter search runs end to end through an in-game save and a verified export.
- Crystal 1.1 is observed from memory and navigated, and a parallel shiny starter hunt found, saved, and verified a shiny Cyndaquil.
- A Crystal wild grass hunt plays from a blank cartridge to a caught, saved, and sealed keep over two save revisions. It was a species match, not a shiny.
- English Red and Blue are admitted through the Yellow reader, with starter searches for all three Kanto starters and the Route 1 co-player.
- Starter searches default to the game's best result (Crystal 15/10/10/10 shiny; Red, Blue, and Yellow 15/15/15/15), search up to 5,000,000 delays, and resume where the last run from the same start stopped, after Ctrl-C or a crash too. Each session keeps a ledger of what was played, so a replay is counted as a replay. Nine real hunts are analysed by `hunt-stats` and `hunt-charts` in the [hunt analysis](docs/hunt-analysis.md). The [mathematics](docs/mathematics.md) says how even the dice are, from 2,097,152 new Crystal rolls fixed in advance, and what would win the early fights.
- A saved starter and a matched wild encounter or Odd Egg get a proof that `brutemon verify` replays from power-on. Tested on the commercial ROMs on Linux only. The desktop window's search writes none yet.
- The GB Operator commands `cart-info`, `cart-dump`, `cart-verify`, and `cart-write` read cartridges and write a Game Boy save back after a backup, with read-back, on Linux.
- `brutemon mcp` serves the bounded commands to a local agent, confined to the sessions directory.
- Measured worker admission is shared by the command line and the desktop search. It keeps one CPU for the foreground and, when the host reports memory, one worker-sized reserve measured from the newest worker.

CI checks formatting, supply-chain policy, tests and lints on GitHub-hosted runners. On 2026-10-12 the Linux build and synthetic tests, including `brutemon doctor`, passed on Omarchy 4.0.4 (Ryzen 7 7840U). Headless gameplay on Linux was verified on 2026-12-23: the private native fixture suite (Crystal, Yellow, Blue, and Red) passed on Omarchy (Ryzen 7 7840U) with cartridge dumps read by `cart-dump`. The same day the Linux desktop window was rendered in a headless Wayland compositor and played Crystal from a save with keyboard input; pointer clicks and audio output were not checked there. No supported release exists. [Development](docs/development.md) records the evidence and limits.

The product must deliver three modes: watching an agent play your game with controller handoff, selecting strong starters, and shiny hunting. The Rust desktop interface builds on Windows, macOS and Linux. Keep the dependency graph closed to new packages and model services optional. The original-ROM runtime is decided (see [runtime decision](#runtime-decision)); Slint is the first UI candidate and the toolkit decision remains pending. Fan-game support is planned per build and capability. The [product design](DESIGN.md) defines the experience and the [specification](docs/specification.md) defines acceptance requirements.

## Decisions recorded 2026-09-24

### Runtime decision

mGBA 0.11.0, embedded through the pinned native bridge in isolated worker processes, is the production runtime for original ROMs. It already boots, plays, checkpoints, observes, and saves Yellow with deterministic replay.

[Gen1Recomp](docs/gen1recomp.md) is an optional presentation and separate game project. Its random number generator differs from the cartridge's, and its GPLv3 Section 7 terms and launcher require a separate distribution decision. Keep mGBA for original games, hunts and replay proof. Resume compatibility planning for #187 through #192. The [v0.4.34 importer](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.34/README.md) lists specific English releases. Before adding dependencies or shipping any integration, the [separate-engine qualification](docs/capabilities.md#recreation-and-later-runtime-targets) remains required.

### Observation policy

Memory-assisted observation is the default for starter search and the first agent task. It reads exact values without writing memory, RNG, or stats. Screen-only observation remains a separately evaluated policy; hidden values stay unknown or ranged under it.

### Local decisions and no paid services

Brutémon incurs no paid cloud spend: no paid APIs or model providers, no code-signing services, and no paid CI. Decisions come from local scripted policies first and optionally from a model the user runs on their own hardware through Ollama or llama.cpp. The earlier plan to call Jev through OpenRouter is withdrawn; its dated findings stay in [research](docs/research.md) as history.

### Open-source distribution

Brutémon is developed in a public open-source repository, not a published store application. Distribution means building from source on each platform, with optional unsigned release archives later. Code signing, notarization, and installer-store work are out of scope. Dependencies stay current through ordinary commits informed by the read-only Freshness workflow; no bot authors commits or pull requests.

### Played hunts and proof, recorded 2026-12-16

Each game needs its own identity, save checks, observation reader and tested play methods. The native bridge now supports Game Boy, Game Boy Color and Game Boy Advance. LeafGreen and Emerald have manual play and wild-battle tests. Only LeafGreen has a GBA starter search. Phase 2 Nintendo DS games still require a runtime decision. See [compatibility](docs/compatibility.md) for the admitted builds and [issue 87](https://github.com/pueo-labs/brutemon/issues/87) for the original queue. Fan games wait until the underlying retail game has a played hunt method.

Hunts play the encounter. A kept result is the SRAM revision from before that encounter, the revision after the in-game save, and the values the rule needs (four DVs, or the Gen 3 personality and trainer IDs). That record says what was preserved. It does not say the Pokemon is legitimate, legal, or allowed in a tournament. Unknown reads are failures, never non-shinies. Each worker reports its own attempts, distinct spreads, and repeats. A combined odds multiplier across workers is not a result. Emerald's boot seed is always 0, so repeating one soft reset is not a new trial.

The [hunt guide](docs/shiny-hunting.md) and [development evidence](docs/development.md) cover the implemented methods. Crystal grass, fishing, Headbutt and Odd Egg each have a played keep. [Issue 83](https://github.com/pueo-labs/brutemon/issues/83) remains open for other stationary gifts. Breeding is outside the current hunt scope.

Odds stay separate. Gen 2 wild, gift, and event shinies are one in 8,192 only when every DV spread is equally likely: Defense, Speed, and Special are 10, and Attack is 2, 3, 6, 7, 10, 11, 14, or 15. A spread of 15 in every stat fails that rule and is a different stop. The international Crystal Odd Egg is 14 percent shiny, and only 2/10/10/10 is shiny. Japanese Crystal is not a supported build. Shiny-parent breeding is one in 64 and is not a wild hunt. The Shiny Charm does not exist in these games. Repel changes which grass encounters appear. Neither fishing nor the headbutt script checks Repel in the pinned build, which corrects an earlier line here. On a Crystal grass trial the log uses the step counter from the game. Zero is off, and a missing read is not recorded as off. A grass hunt stops before a button on a fish, headbutt, roaming, contest, or other named battle type, and when the contest timer still has time. A fishing or headbutt hunt stops the same way on a battle from any other table.

The product does not write stats, personality, or RNG, and it does not include a save editor, including one behind a toggle. Hunts are the player's own loop run faster: save before the deciding moment, play it, check what the game produced, and go back and repeat. Going back to a checkpoint and waiting a different number of frames before the deciding press is that loop, the same as soft-resetting and pressing a moment later; it is how every starter search works, in every game. It does not add retail seed calendars or seed tables. Emerald's boot seed is constant, so on Emerald, as on Crystal, the same delay is the same Pokemon, and the delay is what a hunt varies. Fan-game adapters waited on the played wild method in issue 82, which was sealed on 2026-12-18. None has been chosen. Polished Crystal does not use the retail DV shiny rule, so that test must not be reused on it. The application writes a cartridge only through the explicit `cart-write` command, with a backup, a confirm code, a progress guard, and a read-back, and it never autosaves onto one. Link-cable co-op and a shared story between two players are out of scope. The scripted policy remains the default co-player. A local model that watches the game and plays it through, gyms included, is a goal: it stays optional and local, runs through the same bounded decisions with the code's vetoes, and stays shadowed until it beats the scripted policy on paired replays.

## The goal: Let's Play

The goal is to choose a game, watch a starter search, follow parallel attempts at difficult sections and replay the winning route from power-on through the credits. The starter show, playback window, screen wall and Episode 1 watch are implemented. In the show, press `T` to take over. [Issue 156](https://github.com/pueo-labs/brutemon/issues/156) tracks taking over at the displayed frame while preserving the original run.

See [development](docs/development.md) and [measurements](docs/measurements.md) for the runs behind the preview. The replay, short-wait, proof and Ilex recovery checks in #142, #144, #147 and #183 are closed.

The [Let's Play plan](docs/lets-play.md) holds the design, the tests that could prove it wrong, the order of work, and the questions the owner still has to answer. The [roads](docs/roads.md) list every milestone from the second badge to the end of Crystal, LeafGreen, and Emerald. The work is filed under five GitHub milestones:

| Milestone | Issues | Reached when |
| --- | --- | --- |
| Episode 1: Crystal to badge 2 | [138 to 150](https://github.com/pueo-labs/brutemon/issues/138) | One run found by brute force replays from power-on and verifies |
| The Let's Play screen | [151 to 159](https://github.com/pueo-labs/brutemon/issues/151) | The app opens on the show, and Episode 1 can be watched in it |
| Crystal to the credits | [160 to 167](https://github.com/pueo-labs/brutemon/issues/160) | Benchmark the League and verify a power-on recording through the credits, then continue to Red |
| A local model that plans | [168 to 171](https://github.com/pueo-labs/brutemon/issues/168) | A model's plans beat random ones in play, or the model is dropped |
| LeafGreen and Emerald | [172 to 174](https://github.com/pueo-labs/brutemon/issues/172) | One verified recording to the credits in each |

It draws on milestones 3, 5, 7, and 8 below, whose rules and acceptance checks still hold. Use the [delivery waves](#delivery-waves) for scheduling and the original plan for acceptance details.

### Battle diversity by game

For the [Crystal League](https://github.com/pueo-labs/brutemon/issues/166)
dependency through #146 and #145, use the Crystal portion of
[#143](https://github.com/pueo-labs/brutemon/issues/143).
[Falkner](docs/measurements.md#14-falkners-door-96-copy-divergence-check-143)
and Bugsy each produced 96 different battle traces in 96 attempts.
These traces establish diversity at the tested checkpoints. Statistical
independence remains unproven. Track separate 96-copy gym-door checks
with [LeafGreen](https://github.com/pueo-labs/brutemon/issues/172)
and [Emerald](https://github.com/pueo-labs/brutemon/issues/174).
Those checks depend on their own game adapters and leave Crystal free
to proceed. The earlier 16-wait personality samples cannot satisfy them.

### Local chooser qualification

Use the [offline table check](docs/development.md#qualify-a-crystal-decision-table)
before testing a local chooser. Even perfect choices could recover
only 0.37 points on the four sealed decisions in the Hive Badge pilot.
Collect the full sample with independent source runs, a common goal
and a fixed frame budget. Keep scripted play available throughout.

Before any model takes control, compare eight plans per arm, measure five runs beside twelve workers, improve average regret by at least three points and earn more badges without blackout in 400 paired segments. Require zero illegal choices and 95% of replies within two seconds. The [offline ranker](docs/development.md#offline-skill-ranker) fell behind the script on the small pilot. Keep it offline.

## What's next and why

Start with the [shared core](#shared-core). The following campaign backlog applies after the shared checks pass. Use wave order for scheduling.

1. **Preserve a [chosen team on one save](docs/crystal-team.md).** The [two named catches](docs/crystal-team.md#catch-a-named-teammate) matched the Day Care save and reimported saves through C23. Both names also survived one Hall export and reimport. Extend the comparison through credits and Kanto. [Conserve resources before the Victory Road rival](https://github.com/pueo-labs/brutemon/issues/284) and handle a full party or unread storage safely. [Team care](https://github.com/pueo-labs/brutemon/issues/164) still needs party rotation, PC storage checks and separate evidence for level, DVs and stat experience. Level 100 alone cannot prove maximum stats. The roster report cannot perform these actions.
2. **Continue the [Crystal story](https://github.com/pueo-labs/brutemon/issues/166).** Measure League reliability from one level 50 checkpoint. Issue 166 requires 20 wins in 100 copies and one verified power-on to credits replay. [Issue 165](https://github.com/pueo-labs/brutemon/issues/165) requires 20 live crossings and ten successes for each puzzle. Continue through Kanto to [Red](https://github.com/pueo-labs/brutemon/issues/167) separately. Reopen a published game save in a fresh worker and compare the party to the request. Keep failed attempts in frame and intervention totals. Turn stalls and losses into repeatable checkpoint tests.
3. **Connect later milestones to [Desktop Watch](https://github.com/pueo-labs/brutemon/issues/155).** Show the current decision, preserve takeovers and make failed branches recoverable. The Library already shows published revisions. Remaining checks include windowed playback, physical gamepad input, screen-reader names, 200% scale, [recording and flash limits](https://github.com/pueo-labs/brutemon/issues/159) and [system appearance](https://github.com/pueo-labs/brutemon/issues/242).
4. **Measure battle and planning changes.** [Issue 163](https://github.com/pueo-labs/brutemon/issues/163) is closed. The [level 28 Morty comparison](https://github.com/pueo-labs/brutemon/pull/254) is complete (14/200 wins for the default and 51/200 for search). Keep `SMOKESCREEN` as the default pending broader paired evidence. Expand the [decision table](https://github.com/pueo-labs/brutemon/issues/168) to 300 real decisions with common horizons before promoting a local chooser. The scripted path must work without a model.
5. **Expand other games independently.** Verify [divergence](https://github.com/pueo-labs/brutemon/issues/143) across 96 copies at Gen 3 gym doors. Extend [LeafGreen](https://github.com/pueo-labs/brutemon/issues/173) and [Emerald](https://github.com/pueo-labs/brutemon/issues/174) beyond five consecutive wild battles with their own save, battle and story checks. In parallel with eligible independent checks, close the Red, Blue and Yellow campaign gap, then admit Gold, Silver, FireRed, Ruby and Sapphire with their own readers and replay evidence. Complete credits and explicitly selected postgame goals for each; see the title matrix rather than inheriting a sibling's proof.
6. **Prove the [collection objective](https://github.com/pueo-labs/brutemon/issues/266) and challenge catalog.** Move from previews to one named acquisition, then multiple verified caught/evolved/stored Pokémon on one save; track every requested species and its legal route, including external constraints. Measure strict and search-assisted challenges separately. Plan [local Link Cable trades](docs/coverage-plan.md#local-link-cable-trades) for targets that require a second game. Report missing partners, events, unknown state and conflicting rules as blockers.
7. **Qualify independent recreation and later runtimes.** Revisit the licence and local mod bridge decision with #187 to #192 before any Gen1Recomp adapter ships. Test an exact upstream title/revision as a separate game, not a replacement for cartridge proof. Qualify DS separately in phase 2. Keep 3DS and Switch as later research. No blanket support claim.

Advance in independently testable waves against the latest passing main, with one integration owner for shared changes. Publish versioned releases only when exact main and release checks pass and the supported gameplay receipts are linked. Build/CI, private gameplay, physical controller, audio/video and per-game completion evidence remain distinct.

Independent checks include a full 65,536-attempt `--short-wait` CLI run, 100-copy League and Red comparisons, and the [SameBoy backend assessment](docs/backend-continuity.md). Any binary archive would first need the applicable third-party notices.

## Priority and dependencies

Historical milestones below explain dependencies. The [delivery waves](#delivery-waves) define current priorities.

| Order | Milestone | Requires | Observable result |
| --- | --- | --- | --- |
| 0 | Game contract and portable integration | Identified Yellow ROM and baseline fixtures | A tested integration, native UI decision, dependency audit, and state contract (runtime decided: mGBA) |
| 1 | Playable session and save preservation | 0 | Play, pause, resume, and reopen an exported working save |
| 2 | Trustworthy local observation | 1 | Game state becomes validated JSON; uncertain fields remain unknown |
| 3 | Local co-player for a bounded task | 2 | Watch it grind, interrupt it, and hand the controller back |
| 4 | Starter search | 2 and save guarantees from 1 | Distinct attempts, preserved candidates, and a verified selected starter |
| 5 | Second game and first fan-game adapter | 2; reuse control/search contracts from 3 or 4 as available | Reuse the shared engine without inheriting incorrect rules |
| 6 | One complete shiny hunt | 4's search/preservation routines and a shiny-capable adapter from 5 | Verify detection, acquisition, and a saved result |
| 7 | Broader gameplay and watch experience | 3; adapters for each advertised game | Complete specific routes and story segments with persistent objectives |
| 8 | Multiple independent hunts | 6 and per-session isolation from 1 | Scale measured encounter throughput while keeping control responsive |
| 9 | Standalone fan games and expanded perception | 2, 3, and a supported game-state or visual reader | One selected PC fan game with clearly stated platform and mode coverage |

Milestones 3 and 4 can proceed independently after 2. Crystal already supplies the second official rules family and a played shiny hunt. The fan adapter remains open. Broader story coverage depends on bounded co-play, not hunting. Model training is conditional on measured perception failures. Packaging, dependency review, and platform checks accompany every milestone rather than being postponed until the end.

## 0. Establish the first game and integration contract

Requirements: [PLAT-01](docs/specification.md#plat-01-native-desktop-application), [DEP-01](docs/specification.md#dep-01-deliberate-dependencies), [GAME-01](docs/specification.md#game-01-exact-game-identity-and-capabilities), [REL-01](docs/specification.md#rel-01-reproducible-native-releases).

**Current evidence:**
- The Windows Rust build identifies the exact Yellow ROM, creates isolated sessions and boots mGBA in a child process.
- Native bridge ABI 7 provides input schedules (including GBA L and R buttons), side-effect-free memory reads, raw state checkpoints, and audio capture. It maps only explicit mGBA defaults, so a user's installed mGBA configuration cannot change emulation. <!-- current:abi -->
- Worker protocol 9 carries one-use starter approvals, schedules (10-bit button masks matching mGBA bit order), checkpoints, and memory and audio payloads. <!-- current:protocol -->
- Real frames reach Slint, stale and paused actions are rejected, and exported SRAM passes checksum and party checks.
- The dependency graph is recorded, and CI enforces cargo-deny.
- The runtime is decided (see [runtime decision](#runtime-decision)).

Remaining work includes the final UI toolkit decision, keyboard and gamepad focus, accessibility checks, performance budgets, packaging and macOS gameplay evidence. See [development](docs/development.md).

- Use the identified Yellow ROM and isolated save fixtures described in the local input status below. Keep their original files unchanged.
- The production original-ROM runtime is the pinned native `libmgba` bridge in a Rust worker. Gen1Recomp is a planned optional picture and a game of its own, not a milestone 0 gate. PyBoy remains research material; the application must not require Python.
- Use the [Rust core and dependency policy](docs/stack-decision.md) for the implementation design.
- Evaluate Slint with Rust as the native UI candidate using an actual game-view and takeover test; Qt/CXX-Qt and Iced are alternatives if required capabilities fail. Check Windows, macOS, and Linux installation, frame/audio behavior, keyboard/gamepad focus, accessibility, save export, and cancellation before selecting the toolkit.
- Audit the actual per-target dependency/feature graph, native build/runtime requirements, licenses, package size, and startup behavior. Select one UI toolkit and justified renderer configuration. Start with standard threads/channels; add service or async infrastructure only for demonstrated requirements. Preserve accessibility and targeted Linux display support when trimming features.
- Define interfaces for the emulator, game adapter, observation provider, decision provider, and controller ownership.
- Keep the shared Rust library independent of the UI, with a small command-line integration runner. Separate native game workers from UI/model execution and define bounded, versioned worker messages.
- Define the adapter manifest: ROM hash, patch/build identity, rules revision, state layout, save format, and separately enabled capabilities.
- Establish repository structure, reproducible dependencies, private runtime-data locations, and the license obligations of anything actually reused.
- Keep backend continuity explicit: retain pinned sources, verify offline rebuilds before release, and evaluate an independent GB/GBC engine after the primary workflow works. See [backend continuity](docs/backend-continuity.md); no alternate engine is currently integrated.

**Done when:** the chosen integration can boot the selected game, send a bounded input, capture its frame in a native viewer, and read a known value (met on Windows). Record the UI choice, dependency audit, measurement budgets/results, and any fallback. Publish the tested platform matrix, including untested entries; release support requires the checks for that target. Use the existing prototype only as a reference until its behavior is reimplemented and verified.

## 1. Deliver a playable session with recoverable saves

Requirements: [VIEW-01](docs/specification.md#view-01-live-game-and-understandable-controls), [CTRL-01](docs/specification.md#ctrl-01-single-controller-owner), [SAVE-01](docs/specification.md#save-01-source-protection-and-recovery), [SAVE-02](docs/specification.md#save-02-verified-export-and-cartridge-route).

**Current evidence:**
- Implemented: immutable SRAM revisions, checked directory publication, latest-valid reopen, explicit recovery acknowledgment in the window or with `brutemon recover`, and graceful worker shutdown.
- A test replays every disk state POSIX allows after a power cut during the store's writes. It is a model; no real filesystem or drive has been cut off, and Windows is not covered (see [power loss](docs/save-safety.md#power-loss)).
- New-game sessions start from blank SRAM, which is never published.
- Runtime checkpoints pair the engine state with SRAM, are bound to the session, ROM, and engine build, and replay byte-identically after a restore in a new worker. A restore advances the control epoch.
- Rust tests exercise write failure, abrupt worker termination, and corrupt-latest recovery with private Yellow inputs on Windows. Native UI checks cover pause/resume, export, and graceful close.
- A starter search result survives an in-game save, export, and a fresh boot.

See [save preservation](docs/save-safety.md). The desktop plays game audio at the device rate, accepts gamepads, and offers 1x/2x/4x speed. UI automation measured the expected frame rates, and a native test confirmed audio sample timing. Still open: checkpoint lineage and UI, protected discoveries, full progress equivalence, a physical gamepad check, and a physical restore.

- Provide a live game window, audio, keyboard/controller input, pause, and speed control.
- Establish explicit manual, agent, paused, and stopped states; use a scripted controller to test ownership before any model-driven decisions. Manual control must work without any model service, API account, or network connection.
- Copy the imported save into a session workspace. Keep the original unchanged and prevent two processes from writing the same working save.
- Separate emulator checkpoints from cartridge-format saves. Record game/build identity and parent branch on both.
- Preserve append-only validated save revisions and explicit recovery evidence. Never automatically prune protected discoveries or their checkpoints; halt destructive hunt actions until preservation succeeds, including after worker restart.
- Save through supported game/emulator behavior, flush storage, and reopen the exported result to verify progress.
- Document the GB Operator import/export workflow and destination compatibility checks.
- Read a cartridge directly from a GB Operator (`cart-info`, `cart-dump`, read only). `cart-write` writes a Game Boy save back with a backup, a confirm code, a progress guard, and a read-back, and `cart-verify` compares a cartridge with a file.

**Done when:** gameplay survives stop/restart; a newly exported save reopens with the expected party and progress; an interrupted export preserves the last good copy; invalid save/game combinations are rejected. A real cartridge restore and boot is a separate gate before labeling that transfer combination verified. Emulator development can continue while hardware verification is pending.

## 2. Produce reliable local state

Requirements: [OBS-01](docs/specification.md#obs-01-trustworthy-local-state), [DEP-01](docs/specification.md#dep-01-deliberate-dependencies).

**Current evidence:**
- Observation schema 4 decodes Yellow location, player, party (including exact DVs), battle participants, scene, and screen text from two agreeing side-effect-free WRAM/HRAM samples. It reports disagreeing, malformed, and stale fields as unknown. <!-- current:observation_schema -->
- Title, intro, naming, and save-summary screens are classified as outside the map. A weaker heuristic had misreported the save summary as the overworld.
- The starter route exercises these readers on real screens.

Still open: a labeled evaluation set, battle and menu state fields, a stat recomputation validator, and the screen-only policy. The default policy is memory-assisted (see [observation policy](#observation-policy)).

- Read location, menu state, party, battle, and text using the selected game's decoder.
- Introduce the normalized observation schema, field evidence, unknown values, state revision, and observation policy.
- Implement a screen-reading baseline with font/tile decoding or templates for selected screens. Evaluate OCR or a small local vision model through Ollama when simpler extraction leaves a meaningful gap. These are optional readers, not base-install requirements.
- Build a labeled evaluation set containing normal play, text transitions, menus, battles, low health, and known positive/negative shiny cases. Use recorded fixtures for rare events.
- Compare correctness and latency on CPU first, then supported GPU backends if evaluating inference. Treat current AMD Windows hardware as the first measured environment; no inference GPU is required for the original-game decoder path.

**Done when:** release-critical fields pass the curated fixtures without silent misclassification, invalid observations cannot issue actions, and reported performance includes uncertainty and unsupported cases. Memory-assisted and screen-only results are evaluated separately. A visual model is optional if simpler extraction already meets the requirements.

## 3. Hand a bounded task to a local co-player

Requirements: [AI-01](docs/specification.md#ai-01-bounded-provider-decisions), [TASK-01](docs/specification.md#task-01-persistent-objectives-and-measured-coverage), [CTRL-01](docs/specification.md#ctrl-01-single-controller-owner), [VIEW-01](docs/specification.md#view-01-live-game-and-understandable-controls).

**Current evidence (Windows, no model, no network):** a local scripted co-player grinds the party lead to a target level on Route 1. It walks in visible grass using map-view navigation and fights each encounter with a type-aware move policy that keeps current moves on level-up. It heals below an HP threshold, with Mom or at the Viridian Pokemon Center once the save has been to the city, and stops at the target, a battle budget, a fainted lead, or a move offer (the last two count as needing the user). On 2026-12-18 it walked the commercial ROM from Route 1 into Viridian City, healed at the Center inside a grind task, ran from wild battles under the flee policy, and handed back a wild battle under the catch policy with no Poke Ball. A CLI run continued a starter-search save out of Oak's lab: it fought the rival, grinded from level 6 to 9 over 19 won battles with one heal trip, and saved in game. The exported save holds the same Pikachu at level 9. The desktop window runs the same task live, with audio. Keyboard takeover stops it within 39 to 210 ms (as measured, including test polling), and the worker rejects anything it planned. A generated-ROM evaluation now separates decision quality, deadline fallbacks, and handback: takeover does not wait on a delayed policy, shadow advice does not press buttons, and a higher score does not earn default control when handback is worse. That evaluation does not steer Route 1 and does not time a commercial-ROM search. Still open: a commercial-ROM catch, faint, and move offer, which have scripted tests only ([issue 84](https://github.com/pueo-labs/brutemon/issues/84)); Oak's Parcel and buying Poke Balls; trainer battles, other items, and switching; a slow UI Automation Invoke path (about 2 s at times); and an optional local model behind the same decision interface. The model is not the next route.

- Start with one task such as training in a specified area to a target level, including healing and a clear stopping condition.
- Implement a scripted policy first. Plan movement with local A* over a RAM-decoded collision map and live warps. Choose battle moves from locally computed consequences (type effectiveness, PP, expected damage). Enforce safety rules in code regardless of the choice. Detect loops locally (no progress, repeated position, repeated failure) and pause.
- Define the decision contract so an optional local model can replace the scripted choice: one typed choice per decision point over currently legal macro actions (for example a battle move, going to heal, or continuing to grind), each described with locally computed consequences. Menu cursors and buttons stay in deterministic routines; do not offer raw buttons.
- Evaluate a local model only through a user-run Ollama or llama.cpp endpoint on the same machine or network. Apply finite deadlines, cancellation, and confidence routing to the scripted fallback. No paid provider, account, or credential is required.
- Supply only the current objective, relevant observations, recent outcomes, and allowed actions.
- Execute choices through local navigation and battle routines. Validate outcomes and never replay a completed action.
- Admit takeover without waiting for a decision, cancel queued actions, release held buttons, and reject delayed decisions from before the handoff. Measure takeover latency against a declared responsiveness budget.
- Show the live game, objective, control owner, progress, and observed events. Labels must distinguish actual actions from suggested actions.
- Report completion, wall-clock time, and actions (aligned with the PokeAgent benchmark), plus interventions, fallbacks, low-confidence and stale discards, and decision latency percentiles, against the scripted baseline.

**Done when:** the task finishes across multiple starting fixtures, a takeover works during movement and during a pending local-model decision, and handing back resumes from the new state. An unavailable local model and an uncertain observation lead to a recoverable pause or the scripted fallback. Measure task completion and interventions against the scripted baseline.

## 4. Search and preserve better starters

Requirements: [START-01](docs/specification.md#start-01-correct-starter-search), [SAVE-01](docs/specification.md#save-01-source-protection-and-recovery), [SAVE-02](docs/specification.md#save-02-verified-export-and-cartridge-route).

**Current evidence (Windows, memory-assisted):** `starter-search` drives a new game to a pre-starter checkpoint in Oak's lab. Each attempt varies the frame delay and records exact Pikachu DVs, and each new best is preserved as a checkpoint. The chosen candidate is saved in the game and exported. A 200-attempt run produced 200 distinct DV outcomes with a best of 15/14/14/13. An automated test reproduces the best by replay and verifies that the exported save boots and continues with the same Pikachu. See [development](docs/development.md#yellow-starter-search). Search workers run headless. `--workers N` splits attempts across isolated sessions branched from the pre-starter checkpoint; each branch reproduces the serial outcome for the same delay. Crystal starters use the same search from a new game in the player's house, or from a save already in New Bark Town or Elm's lab, with delay-ladder checkpoints for long searches. Red and Blue use the same search from a new game (see [Red and Blue](docs/development.md#red-and-blue)). Still open: a screen-only range evaluator. A cartridge restore from a `cart-write` backup was done on 2026-12-23. Measured admission and the desktop search panel are implemented.

- Begin with Yellow's Pikachu acquisition path in a separate fresh-game branch or a verified checkpoint before generation. Preserve the imported progress fixtures. This deterministic mode does not require a decision model, a vision model, or native shinies.
- Define target constraints using the game's DVs/IVs, applicable natures/abilities, and a stat preference. Validate any requested shiny/stat combination against the game rules before search.
- Validate the four 0-15 Gen 1 DVs, derived HP DV, and stat experience. Screen-only evaluation must retain ambiguous DV ranges caused by level/stat rounding.
- Reject known impossible combinations. Label reachability that has not been established instead of promising a perfect result.
- Generate candidates through gameplay. Vary input timing or gameplay paths and track repeated outcomes/RNG states where supported.
- Preserve the best candidate and its compatible checkpoint before another attempt. Stop on a target match or the user's attempt limit.
- Complete the starter acquisition, preservation, and compatible save export. An all-max-DV Gen 1 target cannot also meet the Gen 2 shiny DV constraint.

**Done when:** positive/negative fixtures verify the selected game's stat rules, retries cannot overwrite a preserved candidate, and the selected starter survives a fresh game boot. Report exact DVs separately from inferred ranges. Record attempt count, observable repeated RNG sequences, and duplicate stat outcomes separately; matching stats alone do not prove a repeated attempt sequence.

## 5. Prove the adapter design on another game and a ROM hack

Requirements: [GAME-01](docs/specification.md#game-01-exact-game-identity-and-capabilities), [OBS-01](docs/specification.md#obs-01-trustworthy-local-state), [SAVE-02](docs/specification.md#save-02-verified-export-and-cartridge-route).

**Current evidence:** sessions, save validation, checkpoints with a pinned clock, exports, memory-assisted observation, ROM-backed navigation, and starter search work for Crystal 1.1 on Windows with a private pre-starter save; see [supported game builds](docs/development.md#supported-game-builds). Yellow's checks still pass. No fan game has been selected. The played wild method in [issue 82](https://github.com/pueo-labs/brutemon/issues/82) was sealed on 2026-12-18, so a fan adapter may now be chosen; none has been. Polished Crystal does not use the retail DV shiny rule, so a Crystal shiny test must not be reused on it.

- Keep Crystal symbols tied to the exact revision. Pin the MBC3 clock in workers and strip the 48-byte clock footer for a 32,768-byte cartridge export.
- English LeafGreen 1.0 and Emerald have [sessions and export](docs/development.md#game-boy-advance-sessions), observation readers and five-battle wild loops. The [LeafGreen starter search](docs/development.md#leafgreen-starter-search) runs from the command line. GBA wild hunts and an Emerald starter search remain open.
- Polished Crystal publishes symbol files with releases. Crystal Legacy and Emerald Legacy publish patches only; rebuild from the tagged source and confirm the output matches the released patch before trusting symbols.
- Select one fan game with accessible source and a reproducible build, such as Crystal Legacy or Emerald Legacy.
- Pin the exact build, rules, symbols/addresses, patch inputs where applicable, and save schema.
- Reuse shared session and controller code while replacing game-specific maps, rules, text, and structures.
- Publish a capability matrix for playing manually, state reading, bounded tasks, starter search, shiny hunting, and save export.

**Done when:** the original game's checks still pass; the new adapters pass their advertised capabilities; unknown revisions do not silently use a nearby adapter; and fan-game saves cannot be exported as compatible with the retail base game without evidence. This milestone establishes the path to more fan builds without promising universal support.

## 6. Complete one shiny-hunting method

Requirements: [SHINY-01](docs/specification.md#shiny-01-detection-through-acquisition), [SAVE-02](docs/specification.md#save-02-verified-export-and-cartridge-route).

**Current evidence (Windows, memory-assisted):** the Crystal 1.1 starter method works end to end. `starter-search --target shiny` checks the Gen 2 DV rule (unit-tested on positive and negative cases), preserves each new best as a checkpoint before the next attempt, and stops every worker on a match. An 8-worker hunt found a shiny Cyndaquil after 16,023 attempts (14,115 distinct outcomes, no failures). The result was replayed exactly from its delay, saved in game, exported, and observed shiny with its default name after a fresh boot. Attempts without a stable reading are failures, never non-shinies. A scripted grass walker covers flee and hold, records the time of day, the Repel counter, and the battle type, and stops before a button when the battle is not a normal type or the contest timer is running. A 20000-frame commercial-ROM hunt on the saved Route 29 tile counted 17 wild flees and stopped on the frame budget. A species target on that save stopped on the first battle, named published revision 1, and handed the battle back. On 2026-12-18 the wild method was completed once ([issue 82](https://github.com/pueo-labs/brutemon/issues/82)): a blank Crystal session was played to Route 29 with five Poke Balls, a matched level 3 Pidgey was caught with the second ball, the game was saved, and the keep was sealed against revisions 1 and 2 and observed after a fresh boot. The catch never chooses FIGHT or RUN, a break-out throws again, and a full party or an empty Balls pocket stops before a button. That keep is a species match, not a shiny. Additional checks include live hunt modifiers, catching into a box and other stationary gifts ([issue 83](https://github.com/pueo-labs/brutemon/issues/83)). The odds and the proof a kept result must store are in [Played hunts and proof](#played-hunts-and-proof-recorded-2026-12-16). See [development](docs/development.md#crystal-starter-search-and-shiny-hunt).

- Choose a shiny-capable game/build and one encounter, starter, or egg method supported by its adapter.
- Reuse bounded deterministic search, candidate preservation, and duplicate-attempt tracking from milestone 4. A verified local hunt must not require an API account or model service.
- Implement the full method through acquisition or capture, preservation, and compatible cartridge-save export.
- Prevent flee, reset, release, and knockout actions that would discard a confirmed discovery. Enforce protection locally.
- Treat native shininess, Gen1Recomp's Gen 2 DV-based indicator, and any mod-defined shininess as separate capabilities. Do not count a visual mod effect as cartridge shininess.

**Done when:** the adapter passes detection and protection fixtures; failed captures and full-party/storage cases have defined handling; and an acquired result survives a fresh game boot. Unknown detection is never counted as a failed encounter. Report attempt count, observed repeated sequences, duplicate outcomes, and any limits on deduplication.

## 7. Expand gameplay and the viewing experience

Requirements: [TASK-01](docs/specification.md#task-01-persistent-objectives-and-measured-coverage), [VIEW-01](docs/specification.md#view-01-live-game-and-understandable-controls).

- Add routes, trainers, inventory management, healing, move-learning policies, and named story milestones incrementally.
- Persist objectives and completed steps outside the model context. Reconcile them after manual play or checkpoint loading.
- Test recovery from losing battles, blocked paths, depleted items, and interrupted dialogue.
- Add a readable event timeline, checkpoints, highlights, and optional narration driven by actual game events.
- Consider a larger local planning model only if tests show that longer reasoning improves completion enough to justify its latency and hardware requirements.

**Done when:** each advertised story segment has repeatable success evidence and intervention statistics. A full-game claim requires a full-game run on the advertised build. The watch interface remains responsive while the agent works and while the user plays.

## 8. Scale verified hunts

**Foundation evidence:** a private Rust integration test starts sixteen native Yellow workers, advances them concurrently, terminates one, and verifies continued control/save isolation in the other fifteen. Parallel starter search runs isolated headless workers, each owning a session branched from one checkpoint with recorded lineage. With 96 attempts per run, measured throughput was 1.00, 1.48, 2.95, 3.61, and 3.92 attempts per second at 1, 2, 4, 8, and 16 workers on the development laptop, all outcomes distinct. Throughput saturated near 8 workers there. Since then, attempts advance from in-memory marks (Crystal: 5.55 to 46.2 attempts per second from 1 to 16 workers), workers are admitted by measured throughput with a CPU kept for the foreground, and an 8-worker Crystal hunt found and saved a shiny starter. A measured search holds one worker-sized memory reserve for the foreground. Since 2026-12-24 `hunt --workers N` plays Crystal grass, fishing, and headbutt hunts in parallel, counts each trial once, and keeps every find in the player's session before another worker stops; two finds at the same moment, killed hunts, and killed catches were tested on the commercial ROM. A hunt that was cut short or could not write an encounter stays named with the command that meets it again until that was played or the player lets it go (see [the development guide](docs/development.md#wild-hunts-with-several-workers)). Different hunts at once under one scheduler, and any of this in the desktop window, remain unimplemented.

Requirements: [SCALE-01](docs/specification.md#scale-01-independent-sessions-and-honest-throughput), [CTRL-01](docs/specification.md#ctrl-01-single-controller-owner), [SAVE-01](docs/specification.md#save-01-source-protection-and-recovery).

- Give each worker its own save, checkpoints, event stream, RNG history, and input ownership.
- Provide a configurable session count targeting 1-16 concurrent hunts. Allow counts above 16 when resource limits and measured responsiveness permit them; do not hard-code sixteen as the engine ceiling. Default to one until the user increases it.
- Add scheduling, memory limits, and local model concurrency limits.
- Render the selected session smoothly; throttle or disable rendering for background sessions where supported.
- Track observed RNG states/sequences and duplicate outcomes separately across workers. Equal stats alone do not prove a repeated RNG sequence. Do not treat duplicated deterministic sequences as independent trials; report when state visibility prevents reliable deduplication.
- Preserve a discovery immediately and route it into the acquisition workflow. Other workers cannot overwrite it.
- Keep separate save branches visible. Combining their Pokémon is a future explicit trading workflow.

**Done when:** benchmark 1, 2, 4, 8, and 16 sessions on a declared configuration, plus higher counts where resources permit. Increasing workers must improve measured encounter throughput without breaking takeover, persistence, or budgets. Report throughput after removing confirmed repeated sequences where observable, with remaining independence uncertainty. Publish the measured saturation point and supported count per configuration. Validate restart recovery and multiple simultaneous discoveries; file-isolation tests alone do not verify parallel hunting.

## 9. Add standalone fan games and richer perception selectively

Requirements: [GAME-01](docs/specification.md#game-01-exact-game-identity-and-capabilities), [OBS-01](docs/specification.md#obs-01-trustworthy-local-state), [TASK-01](docs/specification.md#task-01-persistent-objectives-and-measured-coverage), [DEP-01](docs/specification.md#dep-01-deliberate-dependencies).

- Choose a specific standalone game and release, such as Infinite Fusion, with a tested host platform.
- Evaluate a supported game-state hook where available, otherwise a window capture/input adapter with local visual extraction.
- Use the existing JSON and controller contracts. Treat the game's own save format separately from GB/GBC/GBA cartridge saves.
- If OCR/templates and existing vision models fail important cases, collect labeled examples and evaluate a small trained classifier or detector.

**Done when:** one identified build has repeatable task evidence, uncertainty handling, and a supported save workflow. A model improvement must win on held-out sessions and resource use before adoption. Brutémon's platform support does not imply that every fan game runs natively on every platform.

## Inputs for implementation

### Local input status

Read-only intake on 2026-09-20 identified the Yellow ROM with SHA-1 `cc7d03262ebfaf2f06772c1a480c7d9d5f4a38e1`, matching the [Gen1Recomp input list](https://github.com/bryanthaboi/gen1recomp/blob/v0.2.67/README.md). Fifteen Yellow save files were inspected: thirteen passed the main checksum and basic party-structure checks; two failed those checks. One pair of passing files is byte-identical. These checks do not establish that every saved field or box is valid.

Use isolated fixture copies for each run. Keep original files, local paths, save hashes and private evidence out of version control.

Additional inputs for later milestones include the following.

- A working local Ollama endpoint and a model to benchmark, if using visual inference. This does not block direct state-reader work.
- A working local Ollama or llama.cpp endpoint and a model, if evaluating model-driven co-play decisions. The scripted policy does not need one.
- A specific fan game and release for the first fan adapter, plus the physical destination if cartridge play is wanted.
- Access to macOS for gameplay checks and additional GPU configurations for desktop tests. Core portability work does not wait for all test hardware.
