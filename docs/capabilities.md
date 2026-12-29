# Autopilot capabilities by game

Source audit, 2026-12-29. See the [0.7.0 preview](releases/0.7.0.md) and [Crystal progress by revision](../ROADMAP.md#crystal-progress-by-revision). All six builds use the [pinned mGBA 0.11.0 engine](../native/CMakeLists.txt). The exact English ROM hash selects the [game ID](../src/game.rs). Another revision, region or engine needs separate evidence. The [build and test guide](development.md#supported-game-builds) distinguishes platform checks from gameplay.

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
- In the [Crystal takeover checks](development.md#wave-8-additions-2026-12-26), three of 20 comparisons differed in renderer cache bytes. Full manual handback with fresh observations and reliable physical controller timing remains open.
- The shared [desktop capture layout](../src/desktop.rs) is local. Per-game streaming, sustained recording with synchronized audio and live flash limits remain unqualified. Label sampled forks and replays separately from the game under control. Publishing stays with the player.

## Challenges and timing

Crystal has [solo Magikarp preparation](development.md#solo-magikarp) and one operator-guided wild victory. None of the six [challenge modes](../ROADMAP.md#challenge-runs) has a verified automated clear. Campaign frame counts and hunt throughput measure different tasks. Neither establishes a speedrun record. See [play priorities](../ROADMAP.md#play-priorities).

## What to prove next

1. **Crystal campaign.** Use the existing branch tree (#146), divergence checks (#143), comparator (#145), legal actions (#140, #141) and recovery (#150). Preserve unexpected shinies (#148). [League qualification](https://github.com/pueo-labs/pokebrute/issues/166) needs 20 wins in 100 copies from one level 50 start and a verified power-on recording through credits. Track Kanto and Red (#167) separately.
2. **One collection.** Follow [the team plan](crystal-team.md) and [collection objective](https://github.com/pueo-labs/pokebrute/issues/266). Extend the verified named catches (#83) and team care (#164) to PC storage, evolution and external prerequisites.
3. **Other builds.** Qualify LeafGreen (#172, #173) and Emerald (#174) independently. Gen1Recomp (#187 through #192) remains on hold with no qualified adapter. A separate engine would need its own build identity, randomness, saves, input replay and display tests.
4. **Watching and taking over.** Connect the campaign to Desktop Watch (#155), branch selection (#157), [takeover](https://github.com/pueo-labs/pokebrute/issues/156) and [recording checks](https://github.com/pueo-labs/pokebrute/issues/159). Measure latency and playback on the selected run.

See [the umbrella issue](https://github.com/pueo-labs/pokebrute/issues/267) for acceptance and the [roadmap](../ROADMAP.md#whats-next-and-why) for implementation order. Local scripted play remains available without a model or paid service.
