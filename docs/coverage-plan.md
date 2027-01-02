# How to qualify a game for autonomous play

Qualification update, 2027-01-01. Use the [capability matrix](capabilities.md) for current evidence and the [roadmap](../ROADMAP.md) for implementation order. This is a test plan. A passing boot, a playable save and a continuous credits run answer different questions.

First pass the [shared core checks](../ROADMAP.md#shared-core) with existing fixtures. The first new campaign milestone after that is to complete and replay Crystal on one traceable lineage. Build the recovery tests alongside that run. Use the same observations to explain why a specific save can continue, needs player help or has an unverified history. Record a new checkpoint only after verifying the expected transition. When blocked, retain the last good revision, the attempted decision and the observed discrepancy.

## Eleven core games, twelve build targets

The six admitted English builds cover six titles. Five more titles plus a second LeafGreen revision bring the proposed matrix to twelve builds. Track each row by game, region, revision and engine. A build reference identifies a target. It grants no play, import or write privileges.

Follow [#267](https://github.com/pueo-labs/brutemon/issues/267) in dependency order. Use the guide to check pending work for identified builds. Finish admitted campaigns before expanding active automation. Keep every new build disabled until it passes its own checks.

| Order | Scope | Next evidence needed |
| --- | --- | --- |
| 1 | Crystal 1.1 | After the [three starter checks](development.md#three-starters-at-the-hall-of-fame), reproduce one fresh start through credits, continue the resulting Hall save after a cold boot, then qualify Kanto and Red separately. Exercise takeover during travel and recovery after a battle loss. A linked Hall save alone cannot prove that run. |
| 2 | Red, Blue, Yellow | Extend the first badge routes through Mt. Moon and then the League per title. Include different starters, Yellow's follower, version exclusives and recovery after a blackout. Record postgame goals separately. |
| 3 | LeafGreen 1.0 and Emerald | Extend the wild battle loops to trainer decisions, healing, gym entry and verified badge events. Follow [#172](https://github.com/pueo-labs/brutemon/issues/172), [#173](https://github.com/pueo-labs/brutemon/issues/173) and [#174](https://github.com/pueo-labs/brutemon/issues/174) through separate credits replays. |
| 4 | Gold and Silver | The [build list](https://github.com/pret/pokegold#readme) identifies both English releases. Test each [save and clock path](https://github.com/pret/pokegold/blob/master/engine/menus/save.asm), including day rollover, backup recovery and game-specific prompts. Derive locations and events separately from Crystal. |
| 5 | LeafGreen 1.1 and FireRed 1.1 | The [revision list](https://github.com/pret/pokefirered#readme) separates original, Rev 1 and Switch builds. Compare LeafGreen 1.1 with 1.0 using equivalent play decisions. Recheck [flash slot selection](https://github.com/pret/pokefirered/blob/master/src/save.c), party, map, battle and starter observations independently for both new builds. |
| 6 | Ruby 1.2 and Sapphire 1.2 | Use the [Ruby Rev 2](https://github.com/pret/pokeruby/blob/master/ruby_rev2.sha1) and [Sapphire Rev 2](https://github.com/pret/pokeruby/blob/master/sapphire_rev2.sha1) manifests. Verify [save sections](https://github.com/pret/pokeruby/blob/master/src/save.c), clock continuity, encounter tables and distinct team events for each game. Do not assume Emerald observations apply. |

### Identification references

The [guide catalog](../src/guide/targets.rs) uses full-image SHA-256.
Revision cross-checks on 2026-12-31 used the published SHA-1 listings for
[Gold and Silver](https://github.com/pret/pokegold/blob/d82abcc4064b6b6718eb6f6cd9b837217815adc3/README.md),
[FireRed and LeafGreen Rev 1](https://github.com/pret/pokefirered/blob/ce6406d8c2eaf46d543c8a2606de0c3cb1951982/README.md),
[Ruby Rev 2](https://github.com/pret/pokeruby/blob/5784633ce4ef7ade1a7f2d2d0c288e3d5e6cdd7f/ruby_rev2.sha1)
and [Sapphire Rev 2](https://github.com/pret/pokeruby/blob/5784633ce4ef7ade1a7f2d2d0c288e3d5e6cdd7f/sapphire_rev2.sha1).
Names, headers and SHA-1 never grant access. Keep these entries outside
the playable adapter list until the remaining checks pass.

### Private save checks

On 2027-01-01, all six identification-only builds passed the
[private native tests](../tests/native_planned_boot.rs) on Linux.
The tests use the trusted mGBA bridge directly on disposable copies with
blank cartridge storage. They create no app sessions. See the
[fixture setup and commands](development.md#checking-planned-builds).
The separate [identification test](../tests/guide.rs) rejects modified and
short images and confirms that even an exact match cannot start a session.

| English builds tested separately | First location | Overwrite sampled after restart | Next storage check |
| --- | --- | --- | --- |
| `gold-en`, `silver-en` | Bedroom | Frame 1964 | Preserve clock state on restart, check day rollover and test occupied boxes. |
| `firered-en-1.1`, `leafgreen-en-1.1` | Bedroom | Frame 2000 | Test further slot rotations and recovery with an occupied party and PC. |
| `ruby-en-1.2`, `sapphire-en-1.2` | Moving truck | Frame 2000 | Check clock continuity after setting the clock and test further slot rotations. |

1. Cold boot twice and compare all 600 idle frames. Restore the first
   core's frame 300 checkpoint and cartridge bytes into the second and
   replay the final 300 frames.
2. Compare a button run with an idle run at frame 1900. Replay from the
   introduction checkpoint. Both runs of the button sequence must produce
   matching room, menu and confirmation screens and identical save bytes.
3. Start a fresh core using only the in-game save. Continue must reproduce
   the three screens. Cartridge bytes captured before confirming the save
   must fail that comparison.
4. Move left, save again and reopen two exports independently. The sample
   taken during overwrite must restore the prior room and menu. The
   completed save must restore the moved position and menu. The bridge
   must reject a cartridge image shortened by one byte.

One interruption per build leaves other cut points untested. These checks
compare screens and bytes inside a test process. The app still needs a
validated reader, worker and session round trip, takeover and campaign
evidence. Physical cartridge recovery requires separate testing.

### Playing past the first save

Every one of the initial eleven titles has a private battle check. These
checks have different starting points, success conditions and limits.
The [capability matrix](capabilities.md) lists the available commands.

| Exact English build | What happened in the private run | What survived reopening |
| --- | --- | --- |
| Red | A trainer defeat led to a blackout. After 31 training battles and four healing stops, the lead reached level 12 and learned Vine Whip in the gym. | Boulder Badge, party, trainer and location |
| Blue | Poison after the first trainer led to a blackout. Ten training battles, two healing stops and Bubble got the team through Brock. | Boulder Badge, party, trainer and location |
| Yellow | Buy eight balls, recruit a level 6 Nidoran on Route 2, lead with it, train for Double Kick, then heal between the gym trainer and Brock. | Boulder Badge and both party members after six separate restarts during the route |
| Gold and Silver | Cyndaquil won a Route 29 wild battle in each game. | Party record and a movement check in each game. The original clock issue remains open. |
| Crystal 1.1 | Each starter reached the [first Hall](development.md#three-starters-at-the-hall-of-fame). | Published team and successful Continue |
| FireRed and LeafGreen 1.1 | Each starter in each build won the rival and wild battles. | Earlier lab record during a four-section overwrite, then the completed Route 1 record and one step south |
| Ruby and Sapphire 1.2 | Torchic rescued Birch, lost four HP and healed in the lab in each game. | Party and position, followed by four steps |
| LeafGreen 1.0 and Emerald | Separate tests from existing saves cover five wild battles per title. | Separate in-game save and checkpoint tests, without a first badge claim |

The [new-game command](players-kanto.md#take-a-new-kanto-team-to-brock) plays to Brock.
The [Kanto checks](../tests/native_kanto_route.rs) begin with a new
temporary session each. Require the parcel to be absent, acquired, carried
back to the lab and delivered before going north. Confirm both the loss
and its cost in Red and Blue. Every cold check starts a separate worker
and session from published in-game bytes alone. Compare trainer, position
and team. The final transition must go from no badge to the Boulder Badge.
A fixed route that spends money or accepts a loss is unsuitable for an
unknown save or a challenge with different rules.

The other six English builds remain outside normal session creation.
Test code in [Johto](../tests/support/johto_progress.rs),
[Kanto](../tests/support/kanto_progress.rs) and
[Hoenn](../tests/support/hoenn_progress.rs) talks to the same local
bridge on disposable images. One successful restart leaves occupied
PC boxes, ambiguous storage, takeover, clocks and later routes open.
Repeat each title independently.

### Reading the two new-game saves

The [private record checks](../tests/support/planned_records.rs) inspect
cartridge bytes produced by controller input. They make no repairs. Both
saves must keep the trainer, map and row, advance the play timer and show a
move one tile left. These six initial traces stop before the starter. An
empty party and empty PC give no evidence about an occupied record.

**Gold and Silver.** Both completed saves must have matching primary and
backup records, intact markers and two valid checksums. The test rebuilds
the backup in memory from five discontiguous ranges. It checks the party,
active box and all 14 stored box lists for zero counts and end markers.
At the sampled interruption the primary checksum failed, but the backup
still described the previous position. Continuing on a fresh core restored
a valid primary checksum and the earlier trainer, position and party.
See the [SRAM layout](https://github.com/pret/pokegold/blob/master/ram/sram.asm)
and [save and restore routines](https://github.com/pret/pokegold/blob/master/engine/menus/save.asm).

**Clock continuity is blocked.** On each build the saved clock advanced
29 seconds between saves within one core. With a fresh core loaded from
the first 32 KiB SRAM export, it went back 71 seconds, even as play time
advanced. The [bridge](../native/bridge.c) starts a new fixed time origin
and this export lacks a separate MBC3 clock record. The test reports the
signed change across restart without requiring the regression to persist.
Check [clock fields](https://github.com/pret/pokegold/blob/master/ram/wram.asm)
and [RTC handling](https://github.com/pret/pokegold/blob/master/engine/rtc/rtc.asm)
again across restart and day rollover before enabling timed activities.

**FireRed, LeafGreen, Ruby and Sapphire.** The first slot written has
counter 1 and remains byte-identical during and after the overwrite.
The second has counter 2. For each complete save the test verifies all
14 section IDs, signatures, rotated positions and checksums with the
build family's block lengths. It checks the party count and all 420 PC
slots. At frame 2000, FireRed and LeafGreen each had 4 of 14 new sections
committed. Ruby and Sapphire each had 8 of 14.
Those sections matched their completed counterparts. The test covers
these two counter values only. General selection across damaged slots,
counter wrap and other cut points remains open. See the
[Ruby save routines](https://github.com/pret/pokeruby/blob/master/src/save.c)
and [block layouts](https://github.com/pret/pokeruby/blob/master/include/global.h),
and the [FireRed save routines](https://github.com/pret/pokefirered/blob/master/src/save.c)
and [block layouts](https://github.com/pret/pokefirered/blob/master/include/global.h).

### Promotion checks for each additional build

1. **Identify only.** Cross-check the upstream revision and register a reviewed SHA-256 identity. Exercise an altered byte, a truncated image, a sibling release and an unsupported revision. A failed match must leave no session. Version the source references used for each adapter.
2. **Read and resume.** Start blank on a disposable copy, save in game, export and reopen in a new worker. Compare trainer, party, location, badge and storage facts. Test interrupted writes and a damaged latest save while preserving the previous valid result. Never infer the originating title from a shared save format alone.
3. **Observe and control.** Confirm independently observed menu, overworld and battle transitions. Reject stale control epochs and conflicting observations. Test handoff during each transition. Require separate evidence before enabling starter search, wild hunts or cartridge operations.
4. **Prove progress.** Capture reusable private saves at starter selection, first badge, midgame obstacle, League entry and first postgame control as ordinary play reaches them. Record the build, parent revision and input history. Resume each in a fresh process. Track segment success separately from a continuous credits replay. Keep external trades, hardware and event prerequisites explicit.
5. **Publish narrowly.** Compare the launcher, CLI and bounded agent capability reports against the same matrix. Show the first unproved step and a safe next action. Keep ROMs, saves and traces private. Public CI can exercise synthetic failure cases. Hardware return needs independent destination, backup and readback checks.

## Adaptive play and proof

Proposed work, in dependency order. The [PokéAgent benchmark](https://arxiv.org/abs/2603.15563) evaluates battles separately from long RPG runs. The [Continual Harness experiments](https://github.com/sethkarten/continual-harness) compare several decision loops across Red and Emerald. Test each improvement against a fixed CPU policy under the same observation and search budget.

1. **Resume safely (#140, #141, #150, #156).** Exercise the existing skill menu and stuck detector from a known checkpoint, an imported save, a manual detour and a worker restart. Rebuild the plan from observed map, story, prompt, party, PP, pockets and money. Bind each offered choice to the current session, branch, controller epoch and observation. Reject stale choices, stop on ambiguous state and record the missing fact. Require zero automated input after takeover. Resume only on fresh authority.
2. **Repair the next decision (#149, #271, #282, #284, #286).** Compare healing, shopping, training, switching and continuing across matched starts. Record expected effects, actual outcomes and the rejected alternative. Inject misses, poison, depleted PP, blocked travel and lost team members. Require bounded replanning or a specific safe stop. Track completion, losses, items spent, frames across all branches and interventions. Preserve rare finds. Missing history makes strict challenge eligibility unverified.
3. **Run the same job from every interface (#318).** Share a versioned goal, rules, budget, status, cancellation and replay receipt across desktop, CLI, future TUI and bounded local tools. Test duplicate requests, a lost client and cancellation at each milestone. Require one owner, no duplicate publication and an identical terminal result. Keep raw input, memory and save writes outside agent tools.
4. **Qualify advice separately (#168 to #171, #288).** Split decision examples by originating run before branching. Compare scripted, search and optional offline advice on unseen starts. Validate every proposal against current legal choices. Test unavailable, malformed, late and contradictory advice. Require CPU fallback and measure throughput beside twelve workers before promotion.
5. **Prove the campaign (#166, #167).** Freeze the level 50 Indigo checkpoint, policy and 100 starts before evaluation. Count every loss, timeout and recovery. Require at least 20 verified wins and separately replay one continuous power-on to credits recording. Corrupt one action and confirm the verifier identifies divergence. Keep practice branches, imported starts and postgame Red results separate. Repeat the method per build with its own finish criteria.

## Local Link Cable trades

[Two-sided exchange](https://github.com/pueo-labs/brutemon/issues/323) is planned for [collection goals](https://github.com/pueo-labs/brutemon/issues/266) that require a partner. Ordinary solo play stays independent. Until a pair qualifies, explain the missing trade and pause that goal.

1. **Plan the exchange.** Start with one Red and Blue pair. Identify both builds, trainers, save revisions and exact offers. Check story access, challenge rules and whether the player wants a permanent exchange or a trade-back. Require approval for the agreed exchange on both saves.
2. **Play both sides.** Keep backups and use isolated working copies. Synchronize two local workers through an emulated cable and ordinary in-game controls. Recheck both offers before confirming. On takeover, disconnect or uncertainty, stop automated input on both sides and preserve both copies for recovery.
3. **Verify both results.** Cold boot both saves independently. Check the received Pokémon, trainer identities, expected evolutions and ownership on each save. Test a crash between the two saves. Withhold the pair from use until both outcomes reconcile. Never retry a possibly completed exchange blindly.
4. **Prove a trade-back.** Return the evolved teammate to the requesting save and verify both saves again. Track Pokédex credit separately from current possession. Qualify each additional build pair, held-item evolution and Time Capsule route separately. Keep hardware writes outside this workflow.

## Optional recreations and later platforms

Research checked 2026-12-29. Keep the eleven original GB, GBC and GBA games first. Neither path below is implemented or required for classic play.

**Recreations.** Resume [compatibility planning](editions.md) for #187 through #192. Distribution and local control still require separate review. [Gen1Recomp v0.4.21](https://github.com/bryanthaboi/gen1recomp/releases/tag/v0.4.21) remains the reference for [supported inputs](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.21/README.md). Before implementation, review [the terms](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.21/LICENSE.MD) and launcher first. Try a read-only view of recorded movement on one exact build. Drop the view on divergence or disconnect and keep the original game in control. Independent play needs its own engine, mod and version identities. Verify randomness and timing independently for each engine. Require an original-ROM cold boot of a converted save before claiming interoperability. Keep hunt and replay proof tied to the engine that produced it.

### Phase 2 Nintendo DS

[Phase 2](https://github.com/pueo-labs/brutemon/issues/332) is planned.
Wait for release-quality evidence across the eleven classics and an
explicit dependency decision before selecting a runtime or implementing
an adapter. No DS worker is available. Keep runtime research separate
from shipping dependencies. Compare native Rust options with an isolated
offline worker. The [melonDS 1.1 reference](https://github.com/melonDS-emu/melonDS/releases/tag/1.1)
illustrates the checks below. Review [licensing and firmware requirements](https://github.com/melonDS-emu/melonDS/blob/1.1/README.md)
before choosing an engine. Do not bundle games, firmware or keys.

Start with direct boot of one exact title, language and revision. Qualify
that game end to end before expanding. Preserve the existing GB, GBC and
GBA tests. DSi enhancements, online services and hardware writes stay
outside this phase.

1. Exercise [keys, touch and release](https://github.com/melonDS-emu/melonDS/blob/1.1/src/NDS.h#L380-L382) on a synthetic two-screen test. Verify bottom-screen coordinates after resizing, scaling and swapping screens. Release all input on focus loss, disconnect or takeover. Reject stale events.
2. Keep firmware, clock, engine checkpoints and cartridge data separate per worker. Treat [save notifications](https://github.com/melonDS-emu/melonDS/blob/1.1/src/Platform.h#L261) as partial writes. Stage a full image, validate the title's active save and preserve the previous revision through interrupted writes.
3. Require a private new game, in-game save, export and cold reload with matching trainer, party and progress on each claimed platform. Measure repeatability from fixed clock and input traces before enabling automation. Manual play, deterministic replay and cartridge return each need separate evidence.
4. Demonstrate offline control through the credits with an uninterrupted replay, then test takeover from an imported save, training, storage, collection and challenge rules independently. Verify actual handheld input and resume separately from desktop builds.
5. Qualify Diamond and Pearl, Platinum, then HeartGold and SoulSilver individually. Include Kanto and Red where applicable. For Black, White, Black 2 and White 2, check generation-specific saves, seasonal map changes, timing, encounter methods and stat constraints. No DS trade or transfer inherits proof from a Link Cable pair.
