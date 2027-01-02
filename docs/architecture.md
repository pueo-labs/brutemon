# Architecture and planned extensions

Updated 2027-01-01. The Rust core, process-isolated workers and experimental Slint desktop share a session store. The [capability matrix](capabilities.md) records which builds can run each task. The [development guide](development.md) describes the protocol, commands and tests.

The player can hand a bounded task to a scripted co-player. A local model can score recorded choices in a separate evaluation. A general agent that can take over a live game remains a [design goal](../DESIGN.md). See the [specification](specification.md) for acceptance requirements.

## Components

```mermaid
flowchart LR
    G[Game runtime] --> O[Local observation]
    O --> V[Validated game state]
    V --> D[Scripted routine]
    R[Saved choices] --> E[Offline evaluation]
    D --> C[Action checks and controller]
    U[User controls] --> C
    C --> G
    G --> W[Live view and events]
    G --> S[Session saves and checkpoints]
```

| Component | Responsibility |
| --- | --- |
| Game runtime | Run mGBA, deliver frames and audio, apply authorized inputs, and extract saves |
| Game adapter | Identify the build, decode state, supply game rules, and expose supported capabilities |
| Observation provider | Decode supported memory fields and report uncertainty. Visual inference is proposed. |
| Decision provider | Select scripted actions in play. Evaluate optional providers on saved choices. |
| Controller | Own inputs, validate action preconditions, cancel work, and execute bounded routines |
| Session store | Preserve source saves, working saves, checkpoints, candidates, and lineage |
| User interface | Show the game, objective, control owner, stopping controls, and results |

The core, supervisor and workers use Rust. The optional desktop feature adds Slint, cpal and gilrs. The CLI and local MCP server work without the desktop feature. No game or model service is required to read the catalog. The final UI toolkit decision depends on platform tests in the [stack decision](stack-decision.md).

Components can share one executable. Manual play and deterministic search need no model service. The [dependency policy](stack-decision.md#dependency-policy) applies to both headless and desktop builds.

## Game runtime boundary

A worker owns one mGBA core through a narrow C bridge (ABI 7). <!-- current:abi --> It applies bounded input schedules, including GBA L and R, captures audio, reads memory snapshots and pairs raw engine state with SRAM. A [Gen1Recomp adapter](gen1recomp.md) would require independent qualification. It cannot inherit the emulator's checkpoint or replay guarantees.

The wrapper should expose capabilities equivalent to:

- Start a specific game/build with a session-owned save.
- Read a coherent state/frame at a known game update.
- Apply/release a button set for a bounded number of frames.
- Pause, reset, and stop the owned runtime.
- Create/restore a supported checkpoint; native engine checkpoints have different capabilities from emulator states.
- Flush and export the cartridge save through the chosen core or validated converter.

These are interface requirements, not promises that each backend implements identical native methods. In particular, a screenshot or save-state API is not evidence of cartridge-save export. Verify that operation separately.

Bind a worker to the runtime it created. Avoid window-title matching and global desktop screenshots. A headless worker and a visible worker must share the same game logic.

The supervisor launches the same executable in worker mode. Commands and replies travel over pipes. A watchdog limits stalled requests and gives save publication a longer deadline. The UI mutex stays unlocked during worker requests. A dispatched native call can finish after a player interrupts it. The task must check ownership again before using the reply.

A native recreation has its own timing, RNG, rulesets, and save representation. Do not reuse cartridge RAM addresses, reset timing assumptions, or an emulator save-state decoder for it. Record engine version, ruleset, enabled mods, and converter identity in addition to ROM identity. Native presentation mods can change the view while the bridge still supplies game state, subject to per-mod compatibility checks.

## Local observation and JSON

The current adapter decodes memory and validates fields. The proposed visual layers would extend this pipeline.

1. **Game decoder:** translate tested memory structures, native engine snapshots, and game text/tile encodings into named fields.
2. **Visual baseline:** recognize known menus, cursors, and text using templates/font decoding or OCR.
3. **Optional vision model:** interpret selected frames when simpler readers cannot resolve the scene.
4. **Validator:** enforce types, ranges, build identity, freshness, and consistency before exposing state to a controller.

The adapter decides which data is available. Memory reads still need correct addresses, bank selection, decoding, and game-state preconditions. A model producing syntactically valid JSON can still describe the wrong scene.

Observation schema 4 is implemented for Yellow, for Red and Blue through the Yellow reader, and for Crystal (`src/observation.rs`, decoded in `src/game/observe.rs` and `src/game/observe_crystal.rs`). <!-- current:observation_schema --> An abbreviated example of its shape:

```json
{
  "schema_version": 4,
  "game_id": "yellow-en-canonical",
  "policy": "memory_assisted",
  "frame": 10420,
  "scene": "overworld",
  "location": {"map_id": 40, "map": "OAKS_LAB", "x": 5, "y": 3},
  "player": {"name": "YELLOW", "trainer_id": 21663, "money": 3000, "badges": 0},
  "party": [{"species_index": 84, "species": "Pikachu", "level": 5, "hp": 19, "max_hp": 19,
             "dvs": {"attack": 15, "defense": 14, "speed": 14, "special": 13, "hp": 9}}],
  "battle": null,
  "screen_text": null,
  "unknown": {}
}
```

Party entries can include nicknames, status, moves, PP, stats and experience. Crystal adds fields such as time of day, Repel steps and travel mode. Check the adapter and the observation's `unknown` entries before using a field. An absent value is different from a measured zero. See [the observation types](../src/observation.rs) for the full schema.

The [worker reply](../src/protocol.rs) carries the game ID, frame, owner, control epoch and published save revision. That revision can stay unchanged through many gameplay decisions. Frame numbers can move backward on restore. A successful restore or rewind advances the control epoch even when ownership stays the same. Epochs are local to one worker lifetime. On restart, recheck the session, branch, checkpoint and latest save before resuming.

### Watching a running worker

The [world feed](world-stream.md) and local decision sequence share
paired reads from the worker client. The feed keeps one replaceable
sample, decodes off the gameplay thread, limits updates to five per
second during play and refreshes the entire view after five seconds
when samples arrive. Retain the last **published** view to compute
deltas. Carry invalidation across a replaced sample. Reset on a failed
read, restore or handoff, or replace the entire view before continuing.
Do not block a save on the display sink.

A decision has a different clock. Every worker reply invalidates the
previous turn. Construct options locally on a fresh observation and
compare the current owner, epoch, save, frame, budget and options before
returning any advice. A display cache, model output or saved receipt
cannot supply a decision context.

### Observation policy

| Policy | What decisions may use | Consequence |
| --- | --- | --- |
| Memory-assisted | Tested memory or native engine fields, including hidden stats where the selected mode permits them | Exact starter evaluation and deterministic shiny detection can be supported. |
| Screen-only (planned) | Information obtained from displayed frames and remembered observations | Hidden IVs/DVs remain unknown or calculated ranges unless legitimately revealed by the game. |

Reading state does not itself modify the game. The initial gameplay policy should obtain Pokémon through ordinary game actions and use the selected game rules. RNG editing, stat editing, and item creation are outside the initial implementation. For fan games with in-game stat editors, their use would need an explicit task policy.

Game memory may label a private evaluation dataset even when testing screen-only inference, but it must not leak into that policy's runtime decision inputs.

### Generation-specific targets

The adapter supplies stat ranges, derived values, generation rules, and supported objectives. Red/Blue/Yellow starter selection uses four DVs from 0 to 15 with HP derived from their low bits; keep stat experience distinct from these fixed individual values. The original games have no native shiny presentation. Crystal's shiny DV requirements and Gen 3's IV/nature rules require separate target validators. An engine/mod that adds a Gen 1 shiny indicator declares that behavior explicitly. [Rule evidence](research.md#shiny-and-starter-correctness)

## Local model choice and evaluation

Trustworthy local state extraction is required for automation. A tested game decoder can provide it without OCR or a vision model. The following are evaluation candidates, not packages to ship together; adopt a visual reader only when it fills a measured capability gap.

| Candidate | Proposed experiment | Limit to verify |
| --- | --- | --- |
| Font/tile decoder and image templates | Stable game text and menus | Build-specific layouts and transition frames |
| PaddleOCR | Read cropped dialogue and numeric UI text | Pixel fonts, cursors, animations, and scaling |
| SmolVLM2-500M-Video-Instruct | Small-model baseline for scene labels and visible objects | Accuracy on the selected game's sprites and text |
| Qwen3-VL-4B-Instruct | Richer image interpretation through a supported local runtime | End-to-end latency, memory use, and extraction errors |

PaddleOCR supports local deployment. The two vision-model candidates have public weights under Apache 2.0. Ollama documents schema-constrained outputs for vision models and publishes a Qwen3-VL 4B package. These facts establish candidates, not Pokémon benchmark results. [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [SmolVLM2](https://huggingface.co/HuggingFaceTB/SmolVLM2-500M-Video-Instruct), [Qwen3-VL](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct), [Ollama structured outputs](https://docs.ollama.com/capabilities/structured-outputs), [Ollama package](https://ollama.com/library/qwen3-vl:4b)

Capture the game's framebuffer, crop relevant regions, and wait for a stable observation when text is appearing. Call visual inference on meaningful changes or unresolved scenes. Keep rendering independent of inference. Benchmark the visual encoder and prompt processing as well as text generation; tokens per second alone do not describe screen-reading latency.

Measure field accuracy, unknown/abstention rate, false shiny detections, menu-state mistakes, median/tail latency, RAM/VRAM, and downstream task completion. Split evaluation by play session, area, and build where relevant; adjacent frames from the same sequence must not appear in both training and held-out sets. Preserve errors for replay.

If existing readers fail repeatedly, a small supervised classifier/detector becomes a candidate. Training follows evidence and a labeled dataset. Do not assume a model trained on one palette or menu layout generalizes to a fan remake.

## Native Brute harness

Three mechanisms already protect different parts of a handoff.

| Mechanism | What it protects | Boundary |
| --- | --- | --- |
| [Saved party goals](development.md#saved-party-goals) | Desktop, CLI and MCP share receipts. A change must match the reviewed journal and newest verified save. | Tracking a level goal grants no game input. A preview records no receipt. |
| [Starter allowances](development.md#starter-search-allowances) | CLI and MCP can reserve one batch across workers before dispatch. The preview binds the checkpoint, ledger history, target, budget, worker count and admission policy. | An allowance applies only to searches that use it. A lost reply does not refund slots. |
| [Live controls](#controller-handoff-and-gameplay-routines) | The supervisor checks player intent. The worker checks ownership and the epoch on gameplay requests. | A token from either journal cannot transfer control. |

The [shared supervisor](https://github.com/pueo-labs/brutemon/issues/318) and [live providers](https://github.com/pueo-labs/brutemon/issues/329) are still planned. The [Pi agent loop](https://github.com/earendil-works/pi/blob/main/packages/agent/README.md) is a design reference. Keep the following loop in Rust. Offer no shell, general file access or raw emulator controls to a model.

1. **Accept a goal.** Bind one job ID to the exact build, protected session, parent revision, rules, controller epoch and budget. A duplicate request reads the existing receipt. Desktop, CLI and MCP share the same authority.
2. **Observe.** Read a fresh snapshot. Describe unknown facts, blocked goals and legal typed options. The adapter owns game rules. The supervisor owns time, cancellation and the job journal.
3. **Propose.** Start with CPU logic. A small local ranker can return scores or defer. A general local LLM can propose a bounded plan for review. Keep explanation separate from execution. Send only approved facts and options. Omit recordings, paths, names and future outcomes.
4. **Check and act.** Recompute the menu and recheck its identity, observation, branch, epoch, cancellation and remaining budget before one action. Reject stale authority and stop. Fall back to the current script only when fresh state still permits it. Release UI locks before waiting.
5. **Verify and journal.** Compare observed effects with the expected transition. Record cost and result. On interruption reconcile the last issued action against fresh observations before retrying. Steering invalidates pending proposals. Queue follow-ups behind the active job. A takeover blocks follow-up actions. Reconcile work already dispatched.

The [offline ranker](development.md#offline-skill-ranker) scores choices and deferrals without a server. [Ollama and NanoJev](development.md#local-decision-providers) can evaluate saved decisions through opt-in HTTP loopback endpoints. Checkpoint quality, calibration on unseen runs and performance under worker load still need independent evidence. No evaluation promotes a model to live control.

## Local decision provider

The current client accepts loopback endpoints only. It does not start a server or install weights. The operator must check that the chosen server keeps inference local. The application cannot control a separate server's network access. Hosted Jev and paid providers are outside the design. The following requirements apply to a future live decision provider.

Ask event-driven questions: when a battle menu opens, a battle ends, an HP threshold is crossed, or a routine finishes, never per frame. For mutually exclusive actions, offer one typed choice over the currently legal macro actions, including wait or pause-for-user. Each option carries a description of its locally computed consequence (for example type effectiveness, PP remaining, likely knockout). Menu cursors and button sequences stay in deterministic routines (`src/routine.rs`); never offer raw buttons, which public harnesses found unreliable. Constrain a local model's output to the allowed choices (for example with a JSON schema) and route low confidence, a timeout, or an invalid answer to the scripted policy or a pause. Supply recent outcomes and the current objective because the application owns persistent memory. Do not let a model write persistent notes; public long-running agents propagated errors through them.

Perform damage estimates, pathfinding, stat comparisons, and shiny formulas in code. A provider selects among meaningful options; neither a constrained answer nor a high self-reported confidence guarantees a correct action, so evaluate thresholds on representative tasks against the scripted baseline.

The decision call must have finite deadlines (measure a local model's latency on the target hardware and budget from it), cancellation, and at most one retry before any action executes. It must never retry a completed game action. Validate the current state before executing any returned choice. Decision logs record provider, model, action, result, and latency. Manual play and deterministic starter/hunt routines never depend on a model.

## Controller handoff and gameplay routines

A worker accepts gameplay input from one owner at a time. Paused workers accept none. During a grind a fresh gameplay press takes control. During the starter search display, result choice and Episode 1 watch, gameplay buttons cannot take control or answer a prompt. During the active search, directions can switch spectator views or resize the wall without driving the game. Use the explicit stop or takeover action, or press T. A late pad press cannot resume a paused task.

The [desktop task driver](../src/desktop/tasks.rs) checks control before dispatch and again after the reply. If a restore completed during takeover, the supervisor retains the new worker epoch. It can also retain a published save revision without letting the task act on a late observation. The supervisor reconciles actual worker ownership with the player's request. Test interruption at both startup and active command boundaries.

Initial routines are implemented for Yellow (new-game setup, dialogue, settling after warps, tile walking, continuing a saved game, and saving through the start menu); see [development](development.md#yellow-starter-search). Pathfinding over a decoded collision map (`src/walk.rs`), healing, and battle actions (`src/grind.rs`, `src/hunt.rs`) followed. Each routine has preconditions, a maximum frame/action budget, observable completion, and a recovery outcome. Replace fixed sleep sequences with state checks. Pause instead of endlessly repeating failed navigation.

Keep local controls responsive during model inference. Show actual observed outcomes in the event timeline. Any generated narration must be based on that timeline and must not claim to expose a model's internal reasoning.

## Starter and shiny workflows

Define targets as constraints plus a preference function: species, minimum stats, applicable nature/ability, shininess, and stopping conditions. Distinguish the best possible under proven rules from the best observed within a search budget.

Starter search supports the identified Red, Blue, Yellow, Crystal and LeafGreen builds. The Game Boy games use DVs. LeafGreen tracks trainer IDs, personality and IVs. Other builds require their own evidence. The [ledger](development.md#large-trial-histories) indexes played outcomes by start and method. It cannot replace the checkpoint or a verified save.

The game adapter supplies generation rules, stat decoding, shiny detection, encounter timing, and any restrictions. Check only after the candidate exists and is stable. Gen 2 and Gen 3 do not share a universal perfect-shiny formula. [Crystal check](https://github.com/pret/pokecrystal/blob/master/engine/gfx/color.asm), [Emerald generation and stats](https://github.com/pret/pokeemerald/blob/master/src/pokemon.c)

Preserve a promising candidate's complete checkpoint and identity before continuing. A checkpoint taken during a wild encounter protects an opportunity; it is not a cartridge save containing a caught Pokémon. The acquisition workflow must finish the capture or gift event, save in-game, flush storage, and verify the result after reload.

Use a local guard to protect confirmed discoveries from reset/flee/knockout actions. Unknown observations pause or trigger another observation instead of counting as a non-shiny. Budget expiration should retain the best valid result already found.

## Saves and parallel sessions

Keep three distinct artifacts:

- **Source backup:** the imported cartridge/game save, preserved unchanged.
- **Working save and export:** progress belonging to a specific session, game build, and branch.
- **Runtime checkpoint:** emulator state or a native engine's supported semantic checkpoint, tied to backend/version and resumable-state limits.

Write new exports to a temporary file, validate them, then publish atomically where the filesystem supports it. Maintain a manifest with hashes, game/build identity, parent, and intended destination. Handle RTC metadata explicitly. Playback can append RTC data, which its documentation says can affect compatibility with other emulators. [RTC behavior](https://www.epilogue.co/support/playing-games/real-time-clock)

The implemented store uses complete staged directories for both revisions and exports. See [save preservation](save-safety.md) for exact publication, recovery, and shutdown behavior. `src/session.rs` and its store module are the canonical persistence path. Starter and encounter hunts are enabled and save a match through the game's menu, with a sealed keep for a caught wild match; a durable discovery guard is still open (see [save preservation](save-safety.md)).

Workers must have independent paths and writer locks even if they start from the same backup. Diversify attempts through gameplay/input timing and audit repeated sequences. Global scheduling includes CPU load, available memory, rendering cost, and local model capacity. Protect the foreground session's responsiveness.

The video worker holds the only session writer lock during desktop
starter search. The supervisor prepares the ledger, then requests a
preview through the typed worker protocol. The worker binds its ticket
to the active epoch, frame and exact quote. Every subsequent request
consumes the pending ticket, even if it fails. Confirmation recomputes
the quote and publishes the debit before returning the allowed batch.
Use the existing reservation counter on every worker dispatch. The
public MCP server never receives this worker ticket.

The desktop shows one foreground game and can run a starter search on background copies. CLI and MCP starter search accept 1 to 64 requested workers. Admission and remaining budget can reduce the active count. An independent scheduler for many distinct player goals remains planned. Measure peak memory across the supervisor and worker processes separately from ledger loading.

Record attempts, observed distinct RNG states/sequences, repeated sequences, and duplicate outcomes separately where visible. Equal candidate stats do not prove an identical RNG sequence; different process IDs or checkpoints do not prove independence. State when visibility limits reliable deduplication. Separate branches remain separate collections until a supported trading workflow explicitly combines Pokémon.

## Portability and release evidence

The planned core must contain no unconditional Win32 imports, desktop key injection, CUDA requirement, or hard-coded user paths. Provide CPU execution for the core and original-game workflow; optional model runtimes report the backend actually used. Native game graphics and 3D mods retain their own requirements. The [compatibility matrix](compatibility.md) specifies platform targets and hardware evidence.

Use deterministic fixtures for rules, parser contracts, handoff races, budget limits, and save integrity. Use native-runtime and emulator integration runs for actual game transitions. Rare-event fixtures make shiny protection testable without waiting for a random shiny. Physical cartridge checks and GPU inference benchmarks are separate recorded tests; neither is implied by a passing unit suite.
