# Brutémon specification

Updated 2026-12-29. These are acceptance requirements. See [current capabilities](capabilities.md), [development evidence](development.md) and [roadmap priorities](../ROADMAP.md#play-priorities) for implementation status.

This is the canonical acceptance contract. The [product design](../DESIGN.md) explains the experience, the [architecture](architecture.md) proposes implementation, and the [roadmap](../ROADMAP.md) orders delivery. “Must” defines a requirement; a candidate or experiment remains undecided until its gate passes. Requirement IDs remain stable when wording is refined.

## Launcher and hunt feedback

The launcher must accept menu selection without a pointer. A held pad button must not activate a second choice. Returning to the menu or changing watch preferences must not start automation. Browsing a folder must not import a game, change a session or move files. Retain the selected import directory across launches only through saved settings. The active session library stays independent. Filter achievements without changing XP. A running starter preview must distinguish completed attempts from readable results and show elapsed time. Progress measures the attempt budget, never the probability of success.

### Co-player and language

The player can preview every built-in character before committing to a
choice. An explicitly edited name survives portrait changes. Reset must
restore the default portrait, name and visibility together. Labels,
descriptions and availability reasons must refer to the same action
when translated. A language or appearance change must never alter game
compatibility, controller mapping, task availability or the cost of a
batch. Verify both languages at desktop and compact window sizes.

### Controller acceptance

Offer automatic and manual mappings. Persist the chosen layout on explicit settings save and apply it in both launcher and play. Require neutral input at startup and on a change in connected pad count. A profile change in the launcher must not count as a second selection. The tester must not send gameplay input. Verify each physical device separately, including the Steam Input virtual gamepad path. Keyboard and pointer entry must remain available without any pad.

## Offline decision scoring

The offline ranker must accept only a bounded common-horizon table and an optional seed. Fit on open rows alone and score sealed rows without opening a server connection or a game. Reject overlapping run IDs, repeated moments, inconsistent outcomes and mixed server options. Reordering options must preserve the selected skill on unique scores. Ties and unknown skill families must defer to the recorded script. Report coverage, per-trial Brier score and regret against both baselines. No ranking report grants input authority or promotes a provider.

## Identity and upgrades

Both `brutemon` and `pokebrute` must accept the same arguments and produce equivalent output and exit status for the same inputs. Both must open the existing library and preferences without a migration, preserve MCP identity and native discovery, and verify prior supported proofs. See the [compatibility table](upgrade.md).

## Achievements and capture

The desktop library, CLI library with `--notebook` and local `library` tool with `notebook: true` must derive the same achievements for one library snapshot. Schema 1 exposes level, title, XP and 16 entries with stable IDs and earned flags. Each entry awards 25 XP once. Every four entries raise the level, up to five. Ignore revision zero, unknown builds, unresolved recovery and unreadable or damaged revisions. Copies can contribute but never combine parties. Removing history can lower the level. A milestone describes observed data, not how a player obtained it.

Replay audience output must label manual play and replay, suppress operator details including errors, and release held game keys on loss of focus. Closing the audience window leaves the operator in control.

## First-run and evidence contracts

The empty launcher must show the active library path before import. Switching to an absolute folder must leave the previous files intact and clear stale import results on success. Failed switches must keep the previous library selected. A switch must not interrupt a pending operation or recovery review. The gear must separate storage, play and appearance. Back must unwind one appearance page at a time. Custom text and accent colors must each meet 4.5:1 contrast on both background and panel. Invalid edits must preserve every slot. Only an explicit appearance save persists the interface, scenery, palettes, theme, visibility, co-player name, portrait and motion preference. Existing theme and visibility settings must survive the addition of the profile fields. Allow 1 to 20 Unicode scalar values including a letter or number. Reject surrounding whitespace, controls and bidirectional overrides. Allow six built-in portraits and a versioned local pixel overlay. Validate the shape, coordinates, palette, name and 3200-byte input bound before displaying or saving. Reject unknown fields. Validation alone must require no game and write nothing. Preview reactions must be local, finite and independent of game input. Turning portrait motion off must stop animation, including previews. A change must leave game files, controller authority, replay audience output and achievement calculations untouched. Missing or invalid preferences must fall back to System with Brute visible.

Every command must have consistent task help and build availability.
Keep diagnostic reason codes and next steps additive. Test missing,
broken and incompatible bridges separately from worker, storage and
optional device failures. Require an exact edition for game-specific
reports. Reject file paths on the inline agent guide. Compare CLI and
agent catalog results. Record the evidence origin and scope separately
from live eligibility. Distinguish conditional probabilities, selector
counts and observed outcomes. Reopen an exported revision independently
and preserve the supplied source files.

A planned revision may appear in CLI and agent guide results only as an
unsupported catalog target. Match files by complete digest. Keep the
adapter ID null and the action list empty. Refuse session creation even
for a matching target. A changed byte or truncated file must lose the match.

For Crystal team PP estimates, allocate only healthy level 40 or higher
members with scored super-effective attacks. Count repeated opponents.
Maximize covered attempts then summed move score without sharing PP
between scenarios or exceeding any move slot’s current PP. Compare each
healthy lower-level reserve alone against that same baseline.
Keep forecasts separate from switch or teaching permission.

A training greeting retry must require the same verified wild opponent
and exact greeting on fresh observations for at least 80 frames after
the first press. Allow at most one retry within the original wait bound.
Any observed text change beyond the blinking prompt cancels the retry.

For planned training, reject inconsistent XP estimates. Report the next
move or evolution decision and whether an open slot could disappear.
Never convert an estimate into permission to train, teach or evolve.

## Platform and dependencies

### PLAT-01 Native desktop application

The application must use a Rust core with a natively rendered desktop interface on Windows, macOS, and Linux. It must not require an embedded browser, a web frontend, or a Python/Node runtime. The original-game workflow must have a CPU execution path without requiring an inference GPU. Game graphics requirements and optional inference acceleration must be reported separately.

Verify native build, launch, game display/audio, input, and saves on each advertised OS/architecture. Include targeted Linux Wayland and X11 configurations. Untested configurations remain labeled untested. The experimental desktop uses Slint and mGBA. Verify each platform separately.

### DEP-01 Deliberate dependencies

The base application must support manual play and implemented deterministic workflows without a model service, network account, database server, or container runtime. Use one selected UI toolkit and the game backend needed by the selected workflow. Optional models, engines, and services must declare their requirements without becoming universal startup dependencies.

Before stack selection, record direct and transitive libraries, selected features, native build/runtime requirements, licenses, installed size, and startup measurements per target. Separate normal, build, and development dependencies. Every direct dependency needs a concrete purpose; standard-library facilities are preferred where adequate. Do not sacrifice tested save handling, TLS, accessibility, or platform coverage to reduce counts. See the [dependency policy](stack-decision.md#dependency-policy).

### GAME-01 Exact game identity and capabilities

Each automated session must bind to a verified adapter identity including the exact game/build, rules, save schema, and runtime version. Native engines additionally require ruleset, mod, and converter identities. Filename/header similarity must not silently select an adapter.

Manual launch, observation, each task, starter search, each hunt method, save export, and physical transfer must have separate evidence/status. Test rejection of unknown revisions and incompatible saves. Yellow is the first target; the initial Windows boot/control experiment does not establish other game, task, platform, or cartridge capabilities.

The same session is the shiny-hunting platform and the co-player. A new supported game is its own adapter, not a flag on an existing one. mGBA covers Game Boy, Game Boy Color, and Game Boy Advance only. A hunt method on that game uses the played-encounter, per-method odds, per-worker log, and two-revision proof in [SHINY-01](#shiny-01-detection-through-acquisition). An unknown build may be opened for manual play. Exact stats, shininess, and automated export stay disabled. Fan-game rules are not inherited from the retail base.

## Results come from play

A hunt or search must produce its result through the game's own play: retry from a saved or checkpointed point, observe the outcome, and repeat. No path may write a Pokémon, its stats, or other game values into SRAM or emulator memory to create or improve a result, or seed or steer the game's random number generator. Memory may be read to observe. A kept result must be reproduced through ordinary input from the recorded starting point and saved through the in-game save menu, and the exported save must be checked to contain it. A target the game does not produce within the search must be reported as not met, with the best found. This applies to every supported game and to every new adapter.

Validate an export receipt against the exact cartridge game and ROM,
normalized SRAM byte count and save digest before considering its source.
Reject conflicting evidence even with a progress override. Allow an invalid
backup only when the exact replacement and backup digests still match.
With no receipt, keep the unknown-origin warning for replacing valid progress.

For delay hunts count first hits only among verified draws, in delay order.
Preserve the absolute delay separately. Missing earlier reads or conflicting
history cannot support a cumulative probability.

## Kanto to the first badge

`kanto-badge --new-game` requires an exact English Red, Blue or Yellow image and a new managed session outside existing sessions. Refuse a source save, checkpoint, unrelated build or a budget above 240,000 frames. Run a single attempt. Count every frame across boots, including saves and cold verification. Recheck the team, trainer, position, stage and badge before continuing. Preserve the latest valid publication on a limit, interruption or disagreement. Only report success after a new process has continued from the publication with the Boulder Badge. The route accepts the [documented in-game costs](players-kanto.md#take-a-new-kanto-team-to-brock). Read-only world updates restart at each cold boot.

## Planning a finish from a save

An advisory plan must bind the exact admitted game, the original
session baseline and its newest published save, or a verified initial
import. A checkpoint-only branch needs a publication of its own. Omit
members marked as eggs in either GBA field. Check per-slot PP bonuses.
Reject busy, ambiguous, damaged and interrupted cases. Reading
the plan must create no files or checkpoints. Rank recovery and progress
checks using only validated saved data. Keep unknowns explicit. Suppress
personal names, persistent trainer identifiers, paths and raw bytes from
the plan. Neither a recorded win nor a route suggestion grants input or
claims optimality. Live revalidation and separate consent are required
for a played action. CLI JSON and read-only MCP must agree.

## Sessions, viewing, and saves

### VIEW-01 Live game and understandable controls

Provide a dedicated takeover shortcut for watching and hunting. On pads
with few buttons support a deliberate one-second Start and Select hold,
armed only after release with one connected pad. A reconnect or a missed
sample interval over 300 ms must disarm it. Never convert a result prompt
or a recovery prompt into an approval. Show time since the last completed
attempt after 15 seconds of quiet and remove a stale estimate.

A replay takeover requires a presented frame. Ignore game keys before
takeover, clear held keys at ownership changes and preserve the
parent's pause setting on explicit return. A later manual resume
continues the parked branch. Label its lifetime and make no promise
of disk persistence or autopilot continuation. Jumping backward to
a marker crossed during a seek must restore that marker's picture.

The native interface must show the actual game, audio, objective, control owner, progress, limits, and pause/takeover controls. It must state the current activity in plain language and the in-game save status (time and place of the last in-game save, or unsaved progress). Search and hunt results must show values in context (range maxima, rank among attempts, the rule behind shininess), and the player's save must not change until the player keeps a result or starts a task that says it will save. Diagnostics (frame counters, revision numbers, device rates, worker health) belong in a separate inspection view. Manual play must work without a decision provider. Observed events and suggested actions must remain distinguishable. Later narration/highlights must derive from recorded events.

Verify keyboard/gamepad focus, text scaling, screen-reader access, frame age, audio underruns, and responsiveness while background work runs. Establish numerical budgets before measuring; report results under stated hardware conditions rather than promising zero latency.

### CTRL-01 Single controller owner

Exactly one owner may issue inputs per session. A takeover must revoke agent authority, release held buttons, invalidate queued actions/decisions, and admit manual control without waiting for network or inference completion. Handing back must re-observe and reconcile the task.

Actions must have preconditions, bounded execution, and an outcome. Validate session, branch, control epoch, and relevant state before execution. Exercise takeover during movement, an API wait, a reset/checkpoint restore, and a delayed response. An unresponsive worker must enter a recoverable failure state without affecting other sessions.

### SAVE-01 Source protection and recovery

Imported sources and baseline fixtures must stay unchanged. Each writable session must have independent files, one writer, and recorded branch lineage. Checkpoints, working saves, and preserved candidates must carry compatible game/runtime identities.

Publishing a new export must not destroy the last good copy if interrupted. Verify writer exclusion, malformed-file rejection, stop/restart recovery, and interruption during export. Store private game data outside public repository content; preserve hashes and provenance in the private session manifest.

Recovery from rejected newer data must be visible and require acknowledgment before play. Failed preservation must pause dependent actions. Never automatically prune protected discoveries; persist their guard and compatible runtime checkpoint before allowing actions that could discard them. Multiple revisions on one disk do not constitute an independent backup. State the tested interruption and power-loss limits.

### SAVE-02 Verified export and cartridge route

An exported game save must reopen in its intended runtime with the expected party, individual stats, storage, and progress. Runtime checkpoints and native-engine saves must not be offered as cartridge saves. Native conversion must validate representable content and reject unsupported conversions.

For Gen1Recomp, test new-game and imported-save round trips in the matching original-ROM emulator. GB Operator transfer uses either Epilogue Playback's documented workflow or `brutemon cart-write`, with a destination backup either way. Mark physical compatibility verified only after restoration and boot on the exact game/build and hardware combination. Emulator progress may continue while that physical check remains pending.

The export receipt names the game, the byte length, and the clock handling. Crystal cartridge SRAM is 32,768 bytes; LeafGreen and Emerald cartridge flash is 131,072 bytes. An imported clock footer stays on the source backup and is not written into the cartridge file. The application never autosaves onto a cartridge. A cartridge write happens only through the explicit `cart-write` command: it requires an identified ROM and a valid save for it, refuses a cartridge that has moved past the save the file was made from unless told otherwise, prints a plan and a confirm code before writing anything, backs up the current cartridge save, and reads the result back twice. Otherwise the owner applies the labeled file with their own tool, after their own backup. The on-screen steps say that an upload replaces the cartridge.

### SAVE-03 Read-only library

The library view and `brutemon library` must take no session lock, write no file, and offer no action that changes a save or a Pokemon. A session is counted only when its ROM hashes to an identified build, and a revision only when its receipt and save fingerprint agree. Counts come from one session's newest readable revision and name that revision. Sessions are not added together. A box that fails its structure or checksum check is reported as unread and makes the count incomplete; it is never counted as empty. A game without a shiny rule reports shininess as not read, never as zero. The JSON carries `schema_version` 1 with `sessions`, each with `revisions`, `capabilities`, `created_unix`, `imported` (what the save it was created from holds, never counted), `recovery` (what opening it would pass over and nobody has accepted), and `dex` (`revision`, `held`, `shiny`, `shiny_read`, `owned`, `eggs`, `boxes_unread`, `complete`, `unnamed`, `newer_unread`). A count taken from a revision older than an unreadable newer one must say so (`newer_unread`), and with a box unread the shiny count is as partial as the held count. A sessions folder that does not exist is an error, not an empty library.

The start screen lists games under the same rules, except that the default sessions folder may not exist yet and then holds no games. Its other actions must each be one the player pressed:

- Open checks the session by taking its writer lock and releasing it, and shows a refusal there instead of opening a window that stops.
- Add a game must identify the files and show what the build supports, with the reason for what it does not, before anything is created. It copies files and never changes them.
- Read the cartridge must only read, must refuse before the long read a cartridge whose platform and sizes no supported game has, must refuse any other unsupported game after it, and must show what was found before a session is made from it.
- Accepting a recovery must first name what was passed over and where the game would continue. It must accept exactly the entries shown, or nothing when the session has changed since. It writes only the record of that acceptance, never a save.

### AGENT-01 Local agent surface

Fix the tool set at launch. Offline permits only inline guide and name
queries. Observe adds confined library and session reads. Neither accepts
a backend or may run commands. Reject hidden tools before planning even
after a client caches a larger list. Catalog mode must exit after returning
the same schemas as live discovery. Parallel searches and revision branches
must keep sibling copies inside the session root.

Folders an agent names as `session` or `sessions` must resolve, after symlinks, inside the sessions directory. The native bridge must never be loaded from a path relative to the working directory. `brutemon mcp` must speak the Model Context Protocol revision named in `docs/development.md` over standard input and output only, refuse any other revision with the supported list, open no socket, make no network call, start no model, and collect nothing. Its tools must be the bounded commands the command line has. No tool may write a stat, a DV, an item, RNG, memory, a save file, or a cartridge, take a button stream, or choose the native bridge. A played tool must require an explicit budget, take the session writer lock as its command does, and be refused on a session another controller owns. A cancelled or timed out tool must stop its command, nothing may be sent for a cancelled request afterwards, and a process that outlives the stop must be reported, never hidden. `export` must refuse when the newest revision could not be read. Results carry the command's JSON, hashes, and paths, never ROM or save bytes. An unknown or unread value must stay unknown in a result. The skill file and the tool descriptions must state the refusals: no save editor, no savestate frame search, no cartridge upload, and no claim that a kept Pokemon is legitimate.

### LANG-01 Independent language selection

Accept only English or Japanese summaries for guide and party goals. Compare both locales for identical evidence, token, supported status and legal actions. Reject unsupported locale requests before mutation. An unverified edition has no adapter ID, digest, or offered actions. Japanese family IDs cannot match ROM bytes or open a session.

The 24 primary comparison rows may list related `reference_ids`. Each
of the 30 additional revision lookups must stay unsupported in both
languages, with no inherited commands, zero save access and no input
authority. Only CLI file comparison may claim `exact_rom_match`. Check
all bytes against a verified digest. Test wrong bytes, a requested name
without a file, and a reference with no verified digest. Omit paths and
digests in replies. MCP must refuse file input.

### AGENT-02 Saved party goals

A catalog comparison must reject file inputs and keep unverified rows empty.
Report current level deficits without counting eggs or subtracting excess
levels. A completed goal may coexist with a current party below target.
Reject inconsistent historical tokens even when the outer digest matches.

For one session, desktop, CLI and MCP must share one versioned journal.
Require the writer lock and a verified newest save or a known blank start.
Only start, check and resume may record completion. Require at least one
non-egg and every current non-egg at or above the requested level (1 to 100).
Pause, retarget and cancel never claim a win. Allow a different target
only on an active or paused job with room to score and cancel. Preserve
job and state. Require the same fresh token as for other changes.
Evaluate a proposed change under the same lock, observation, token,
transition and serialization limits as recording it. A preview must
not publish a receipt, reveal a future token, or reserve a change.
Refuse stale or already recorded previews. Revalidate at submission.
When leaving desktop history, reload current status before offering changes.
Page history newest first in groups of ten with an exclusive receipt number.
Appends must not shift older pages. Compare adjacent observations only
within one job. Return neither mutation tokens nor input permission. Keep the previous observation separate
from current status. Reject stale changes and invalid transitions. Repeating
the last mutation on the same observation returns its receipt exactly once
in the journal. Preserve the prior file on staging failure. Unknown journals,
links, damaged GBA slots and pending recovery block goal operations. No action grants input.

Hide egg contents on public goal reports, change lists and history.
Keep the full observations in the local journal for verification.
Allow observers to read the last published goal receipt during play. Return
the recorded party and revision only. Keep current save checks under the
writer lock. Bind the receipt to the session and validate the journal
before exposing progress. Exclude tokens and save hashes.

### AGENT-03 Bounded starter batches

Require a current starter checkpoint and exact engine, save revision, game,
method and search history for each approval. Tie preview tokens to the
session, checkpoint, balance, requested attempts and target. Reject stale
tokens, damaged balances, links, empty budgets and failed reservations
before searching. Never credit an unused slot automatically. Count actual
timings separately. Require explicit sharing for multiple workers. Clamp
workers to remaining slots, count retries and report unused and unreported
slots separately. Refuse a changed team or admission policy on confirmation.
Read balances while a worker owns the lock without issuing authority.
Distinguish missing balances from exhausted ones. Offer discovery by
checkpoint ID in bounded pages of 16. Reject an invalid or missing cursor,
an unstable page and an oversized directory. Read-only CLI, MCP and desktop views
must agree. Desktop must identify the selected game again after each
read, clear failed results and offer a refresh without authorizing work. Forbid game saves and extra replays during a shared batch. Ordinary
searches remain outside this contract.

On desktop, preview without charging after the approach. Default to
cancellation. Require a new visible choice for each batch, neutral pad
input before selection, and confirmation as the next worker command.
Ignore gamepad choices while the review lacks focus. Losing focus must
restore Cancel, and returning must require neutral input. No confirmation
or cancellation press may enter the next manual game frame. Bind the
parsed attempt history and open writer to the reviewed file before charging.
Check the live checkpoint, session, ROM, engine, ledger, revision, owner
and epoch before reserving. An interrupted reply has uncertain cost until
the balance is read. Require a separate decision before replaying and
saving the chosen result.

Pause and takeover must invalidate pending choices. Ignore delayed task
results after revocation and recheck manual controls after blocking work.
Do not turn a stale Pause click into a resume after a save failure.

## Observation and tasks

### OBS-01 Trustworthy local state

Automation must consume typed observations with game/session/branch identity, capture freshness, state revision, observation policy, and field evidence. Decode exact game rules locally. Unsupported, stale, conflicting, or uncertain values must remain unknown and prevent dependent actions.

Evaluate memory-assisted and screen-only policies separately. Hidden stats inferred from visible values must retain valid ranges; a visual model's confidence is not proof. Test normal play, transitions, menus, battles, and rare-event fixtures. Optional OCR/vision must improve measured task-relevant results before adoption, without introducing a required Python runtime.

A [world stream](world-stream.md) requires explicit opt-in. The first
published view must be complete. Later deltas name the last published
sequence. Scope each view to a worker, build, policy, frame, revision,
owner and epoch. Clear invalid sections, reject missing bases and
discard old state across worker restarts. Limit each record to 16 KiB.
Never forward raw dialogue, private names, files or trainer IDs.
For stream schema 2 retain stable facts independently within the same
fresh samples. Never backfill an unstable value from older views. Expire
the view after six seconds without a game record. A heartbeat must not
refresh game evidence. Keep diagnostics out of MCP world progress.
Report local time only with consistent game, clock and period evidence.
Treat schedule, event availability and actual controller permission as
three separate checks. Require a fresh reading after a restore.
Exercise slow readers and compare final inputs, frames and saves to
unobserved runs. In MCP require play access and a progress token. Reserve active request
IDs and tokens through the final response flush. Bound string tokens to
128 UTF-8 bytes. Refuse duplicate active IDs or tokens, discard queued
output after cancellation and keep child deadlines independent of
progress or heartbeat writes. A closed or stalled observer cannot
prevent a proof, save or checkpoint from being published.

### AI-02 Typed choice comparison

Validate record order and any supplied menu before contacting an approved local endpoint. Constrain the generative Choice reply to one offered index. For a typed distribution require every offered option exactly once, finite weights in range summing to one within 0.00001, a matching state and agreement with the reported winner. Defer without a unique majority. Invalid output vetoes promotion. Neither protocol authorizes input.

For Crystal episode advice build the offered menu from the exact current
turn. Limit local service calls to explicitly approved providers with a
deadline of at most two seconds. Recheck the cursor, budget and skill
options after the reply. Treat a stale or unverifiable turn as unavailable.
Never feed a display delta back into the controller. Verify that a
suggestion, deferral or failure leaves the player's scripted route intact.

### AI-01 Bounded provider decisions

Decision providers run locally: a scripted policy, or an optional model the user runs on their own hardware (for example through Ollama or llama.cpp). No paid service, account, or credential may be required. A provider must use a versioned decision contract, finite deadlines, cancellation, and only the currently allowed actions. Send only relevant structured state. Deterministic rule calculations and control checks remain local.

Test valid/invalid responses, stale replies, timeouts, cancellation, and an unavailable provider against the scripted baseline. Route low-confidence or unavailable decisions to the scripted policy or a recoverable pause. A retried or delayed decision must never replay an already completed game action.

Strict Crystal decision-table evaluation requires 100 open and 200
sealed decisions from at least 30 run IDs across all three starters.
Keep each run in one split with one starter and distinct frame
positions. Require 100 distinct fixed waits and 100 trials per
option with consistent scores under one milestone and frame budget.
Report the sealed script's mean regret as the maximum possible gain.
Before querying a model, reject a majority of inert sealed decisions,
a script that fails to beat seeded random or insufficient possible
gain for the requested margin. Require at least three points and
a reply limit of at most two seconds. Offline qualification opens
no socket and must report blockers even for exploratory tables.

### AI-03 Optional trainer battle search

For a fixed observation, plan and battle history, search must return the same choice or decline within a fixed work budget. It may rank only usable moves and actions allowed by the controller. Missing or unstable battle modifiers and exhausted budgets must discard the forecast. The existing policy may still act on its own verified inputs. An older schema 4 observation without modifiers must remain readable.

For Crystal, compute Flail and Reversal power from HP at the moment of
attack. Test a slower user after damage. When considering recovery, a
disabled move or a knockout estimate conditional on an inaccurate hit
must not by itself rule out a permitted item.

Check move order, ties, misses, damage rolls, PP, status, consecutive hits and item or switch permissions. Compare against the default at identical frame waits from the same checkpoint. Promotion requires at least 15 percentage points more wins in 200 pairs at level 28 against Morty and no regressions across the other bosses. Report errors separately and keep synthetic timing results separate from gameplay.

### TASK-PREP Crystal preparation advice

Preparation must verify the build and selected checkpoint or saved revision, inspect a disposable
copy and preserve the original save. It must use ROM inventories, prices,
encounter tables and machine compatibility. Unknown flags must never pick a
conditional inventory. A purchase must respect the specified reserve. A
route cannot assume that the requested move has already been learned or
that a required badge or rod is owned. Report static candidates separately
from live execution. Advice grants no authority to act.

### TASK-01 Persistent objectives and measured coverage

Each task must specify an objective, stopping conditions, resource limits, and recovery behavior. Persist progress outside model context and reconcile it after manual play or checkpoint loading. Initial co-play targets one bounded grinding task; story support is added per tested segment.

Verify completion across multiple starting fixtures and record interventions/failures. A full-game claim requires a full-game run on the advertised build. Neither a reference project nor a successful introductory sequence establishes broader coverage.

### TASK-CHALLENGE Planned challenge verification

Declare the build, start, allowed assistance, retries and finish condition
before judging an attempt. Recheck every proposed action against those
rules and the current observation. When a tactic fails, reconsider legal
alternatives. Stop if a fact needed for permission is missing.

Test a changed party, depleted supplies and an unexpected battle result.
Reject a prohibited action even if it wins faster. A save with missing
history can support practice but cannot prove an earlier restriction.
Report elapsed time, played frames, retries and scouting separately.
Compare speed only across equivalent rules and start conditions.

### Portable checkpoint exports and party checks

For English Crystal 1.1, test saving on a sibling copy of an overworld
checkpoint. Require a new revision, an independent Continue and matching
player, badges, position and ordered party before export. Refuse unread
battle state or open dialogue without confirming a prompt. Verify the
original save and revision survive and the original checkpoint resumes.

Yellow beach inspection must validate the supported ROM and save and
list only one-based party slots with both Pikachu and Surf as candidates.
Separate other Surf users, Pikachu slots and unread records. An unused
or unknown saved map must not give location-specific guidance. Reject
invalid Pikachu move lists. Test separate party members, a qualifying
member and an incompatible game. Do not infer unlocks or provenance.

### TASK-02 Campaign resume

A campaign must preserve the input session's save and checkpoint. Resolve
only the requested goal and its prerequisites. Require an eligible start,
verified facts and a new observation proving each executed milestone.
Unknown or contradictory evidence, a stalled milestone or an exhausted
frame budget must stop dispatch. A completed goal must require no button
presses. Verify a fresh worker can resume after Whitney, collect the
Squirtbottle and recognize both objectives on a subsequent request.

For Crystal, a standalone Surf request must allow completion without a
Burned Tower visit. The guided route to Olivine includes both Surf and
the Fog Badge. Restoring a verified Surf checkpoint after the tower must
allow continuing to Morty without replaying either stop. Count discarded
trials and idle frames against the same limit. Validate Goldenrod medicine
prices against the verified ROM and check stock and cash after shopping.

The guided C12 route must verify the pharmacy visit, Storm Badge,
medicine delivery and Mineral Badge without requiring optional Fly.
A C9 checkpoint must resume without repeating preparation, purchases,
teaching or the outbound crossing. Require verified party moves before
sailing and check the balance and ball count after shopping.

The guided route to the Glacier Badge must start its eastern leg with a
confirmed Surf user after Jasmine. Warn that this path defeats the fixed
red Gyarados. Verify Lance at the lake, both hideout clearance and HM06
on B2F, then the badge in Mahogany Gym. A restored worker must skip
completed legs and report only its own encounter and puzzle activity.

After Pryce, C16 requires seven badges and a verified Basement Key before
using the door. Check the used-key event in the underground before
checkpointing. Account for each new milestone and initial observation
within the same frame limit.

C17 must confirm each underground switch in order, the Card Key in the
key item pocket and the receipt event at the warehouse. C18 requires
the Card Key, confirmation of its use and the tower clearance event.
Do not accept switch confirmations after a context change. A repeat
at either completed boundary must not replay the interaction.
Allow up to three return trips per stage while seeking the Basement Key,
approaching the first switch or climbing the unlocked tower. Require a
fully healed party, the Goldenrod center return tile and matching quest
flags before each trip.

C19 starts on Radio Tower 5F after clearance with a Surf user and no
Waterfall machine. On Ice Path 1F, confirm the approach tile and facing
before interacting. Require a fresh observation with the receipt event
and one HM07 in the machine pocket before checkpointing. A repeat at
the completed boundary must send no buttons. During prompt handling,
wait for a readable wild opponent and stop on a shiny before combat.

C20 requires a Strength user, the applicable badge and a verified C19
start. Check the boulder before and after each push. Require a confirmed
drop and a landing on the intended lower floor. Record the checkpoint
only on the Blackthorn City map with both the boulder event and the
Blackthorn visit flag set and HM07 still in the pocket. Reject partial
cave starts and unread or contradictory facts. A repeat must send no
buttons.

C21 starts in Blackthorn City after C20 with neither eastern bridge
open. Require the south and top boulder events, the gym map and the
Clair victory event while the Rising Badge is still absent. Allow up
to five return trips after a defeat within the original frame budget.
Each requires a fully healed party at the Blackthorn center exit with
both bridges present and Clair unbeaten. A completed checkpoint must
reopen without repeating the battle.

C22 starts at the verified Clair victory with Surf and HM06. Require
a Whirlpool user or a compatible learner and preserve protected field
moves. Confirm the landing on the far side of the whirlpool. Only answer
a shrine menu when its index, cursor label and question agree. Require
all eight Johto badges, a clear wrong-answer flag, Surf and Whirlpool
on the party and a Dragon Shrine overworld observation before accepting
C22. Reopening a completed checkpoint must send no buttons.

For a saved shrine run through C25, charge Continue and both legs
to one gameplay budget. Require C22, C23, C24 and C25 in order, a
new Hall revision after C24, matching final checkpoint bytes, and
a cold boot into New Bark with the same trainer and team and Hall flag.
Replay from the starting save before publishing the recording.
Require a matching input schedule, game, ROM, clock, model, ordered
samples and final-frame evidence for schema 3. A playback window
must not imply that labels or side saves have been independently proven.

C23 starts at the completed shrine with HM07 and no Indigo visit.
For a saved start, boot a sibling from the latest unrecovered revision
and count Continue frames against the limit. Reject other starts for
this option. The CLI may opt into the higher escape threshold
for C23 or the C23 leg of a saved shrine run to C25.
It applies to identified wild Victory Road battles below full HP.
Keep the shiny stop, bounded escape attempts and fallback fight.
On descent, retire inferred blocks at most once per map and only after
a fresh stationary party and map check. Keep the step and frame limits.
Reject a changed trainer, position, party or unread obstacles.
Verify an existing Waterfall user or teach a compatible member with
a free move slot. If fishing is necessary, require space, a registered
Old Rod, ordinary supplies and a confirmed catch before teaching.
Require live passage through Tohjo Falls, the badge gate and Victory
Road. Stop on an unexpected return to Blackthorn. A separate C23 request
may resume at the Blackthorn Center door on foot with the clean shrine
facts, eight badges, HM06 and HM07, no Indigo visit and a fully healed
party already carrying Surf, Whirlpool and Waterfall. Refuse a partial
team read or wrong position before acting. At the Indigo center
require the visit flag, the nurse counter position, a fully healed
party, Surf and Waterfall. A repeat must send no buttons.

For C23, require explicit permission for the optional Route 26 revisit
and independently for early wild escape attempts. Accept either option
on the CLI for saved C25 runs and on checkpoint C23 through MCP.
Verify the gate position, usable lead, party and progress before the
detour. Never repeat it on the same approach. Check trainer, roster,
pockets and recovery inside the house and read the party again on return.
Keep the original frame budget. Preserve the first rest and measure
the gate round trip separately within Route 26.

At the pre-rival tile, separate observed resources from assumptions
about the rival starter. Account for immunities and shared PP across
opponents. Keep unknown inventory distinct from an empty pocket.
Do not infer a safe switch, permission to heal or a win from the report.

Report signed resource changes between consecutive observed C23
landmarks. Reject stale timelines and leave missing stretches unknown.
Require an unambiguous matching lead for HP and level comparisons and
matching valid move slots for PP comparisons. Keep elapsed frames and
readable item changes independent of lead identity. A net change alone
cannot establish which action caused it.

If a saved C25 attempt completes C23 and then stops during League
play, emit the completed approach evidence once on stderr. Preserve the
failure, stop checkpoint outcome and empty stdout.

C24 starts with a healed party at the Indigo counter. Verify supplies
against the ROM, stock and available money. Preserve a 5,000 reserve.
Require exact medicine recipient and stock changes between battles.
Stop on a faint or a missing victory. Require the five consecutive
victories and no Hall event in Lance's room before accepting C24.

A new or checkpoint campaign may request 1 to 120 extra neutral frames
before C23 or C24. Require the requested leg to be within the goal. Never
send a wait after an already completed leg. Reject saved starts, zero,
out-of-range counts and an inadequate budget. Require a fresh observation
on the same tile with unchanged party, pockets, trainer and story and a
supported starting scene. Count every frame once, including the initial
observation equivalent on a continuous route. Compare against separately
staged waits on copied checkpoints.

Only C25 may continue that script. Confirm the Hall map, all five
victories, first Hall entry and the cleared Red flag. When the CLI
plays C25, require a newer save revision on the campaign copy. Reopen
that save without an engine checkpoint and compare the trainer and
party in the private test. Reject a restored Hall scene with a missing,
invalid or mismatched save. Completed C24 and C25 requests send no
buttons. A Hall event alone cannot certify a credits recording.

Both Crystal League benchmarks must check the C25 revision against
the C24 publication and the reopened session head. Refuse pending
recovery. Validate SRAM, then boot a disposable copy of that exact
revision into New Bark with the Hall event and matching trainer.
Compare species, DVs, levels, egg flags, nicknames and held items
in order against the observed Hall team. Report partial evidence
separately. Qualification requires 20 fully verified wins in 100
starts at level 50 and fails if any reached Hall lacks complete proof.
Keep verification frames and wall time outside the gameplay budget.

### Crystal level budget and training safety

Check a disposable overworld copy with a conscious non-egg lead.
Reject incomplete or inconsistent HP and XP for non-eggs. Flag every
member already over 50. Count only conscious non-egg reserves toward
future XP capacity. For a supplied total, report inclusive complementary
ranges that put slot one at 50 without anyone reaching 51. An impossible
allocation returns null ranges. Never infer an achievable fight sequence.

For reserve training, bound both type multiplier orders when rounding
can differ. Reject an opening hit that could consume all remaining HP.
Report move bounds, ties and remaining HP on an accepted switch.
This screen covers immediate direct damage only.

### TEAM-01 Crystal roster advice

On a disposable copy of an overworld checkpoint or the latest saved
revision, match one to six requests to
distinct non-egg party members. Refuse invalid levels, names, shiny DV
constraints and unread required evidence. Report pending training and
starter evolutions separately from completed requests. An unknown name
cannot satisfy a requested nickname. A missing party match does not prove
absence from storage. No gameplay actions or source save changes.

### START-01 Correct starter search

Targets must follow the selected game's rules and distinguish a proven ceiling, a known impossible combination, an unproven reachable target, and the best observed candidate. Gen 1 uses four 0-15 DVs and derived HP; screen-only evaluation must preserve ambiguity. Gen 2 shiny constraints and Gen 3 IV/nature rules require separate validators.

Generate candidates through gameplay without stat/RNG editing. Yellow starter rerolls require a fresh branch or a verified checkpoint before generation. Preserve the best candidate before another attempt, vary attempts through supported gameplay, and record repeated sequences where observable. A Gen 3 outcome includes the trainer's ids, because shininess depends on them; a search over several new games must not count a game whose ids repeat an earlier one's. A target is refused only with the reason the game cannot give it or the search cannot reach it, and no random number table or prediction chooses a wait. Verify rule fixtures, candidate protection, stopping limits, and fresh-boot persistence of the selected starter.

### SHINY-01 Detection through acquisition

Each hunt must name an exact shiny-capable build and method. Original Gen 1 games, native-engine indicators, and mod-defined shininess must have distinct capability labels. Confirmed discoveries must be protected locally from automated flee/reset/release/knockout actions. A shiny met while hunting something else is a discovery: it stops the hunt unless the player asked to pass shinies.

Unknown detection must trigger observation or a pause and must never count as a non-shiny. Test positive/negative/unknown cases, failed captures, and full storage. Complete capture or acquisition and verify the saved result after a fresh boot; preserving an encounter checkpoint alone does not complete a hunt.

A hunt samples encounters by playing the named method. Reloading a savestate to try another frame is not that method. The hunt does not write DVs, stats, personality, or RNG.

A match hands the encounter back, after the encounter is kept as a checkpoint. Catching is a separate, explicit action. An automated catch uses only the bag: it never attacks and never runs. A keep is sealed only when a published save newer than the one from before the encounter holds one more Pokemon with the species and the four DVs that were read in the battle. The record stores both saves by revision and hash, the DVs, the place, and that worker's own counts. A Pokemon that breaks out of every ball, flees, or was already in the earlier save is not a keep. A full party stops the catch before a ball is thrown, because boxes are not read yet. The record says what was preserved. It does not say the Pokemon is legitimate, legal, or allowed in a tournament.

A match, and a shiny that stops a hunt, is a find. It is on disk in the player's session and read back, with its checkpoint and its inputs from power-on, before any other worker is told to stop and before a ball is thrown. A find is undecided, caught in a named published revision, or set aside; an unreadable state is undecided, and so is a catch whose revision no longer reads back. One revision settles at most one find, the one the catch was started for; when that is not known, equal finds stay undecided. While a find is undecided, no other hunt starts in that session, before any worker, and the refusal lists the finds best first with the commands that decide them. A hunt that was cut short or lost an encounter stays named with the command that meets it again until that was played or the player lets it go, and until then nothing is caught from the save it played from. A state that means the player was told something is written only after the report that says it was. Setting aside is the player's explicit command and deletes nothing. A catch is recorded only after its published save was read back; it sets the other finds of the same hunt aside and names them, and a failed one changes no state and moves on to no other find. Catching a find from before the newest save must say what the new save will lack and needs an explicit confirmation that names the save it leaves behind. That save stays as it was and can be exported, and two finds of one save are never merged. The finds are ranked by the target, then shininess, then the DV total, then the worker's number.

Each method publishes its own denominator. Gen 2 wild, gift, and event shinies are one in 8,192 only when every DV spread is equally likely: Defense, Speed, and Special are 10, and Attack is 2, 3, 6, 7, 10, 11, 14, or 15. A spread of 15 in every stat fails that rule and is a separate target. The international Crystal Odd Egg is 14 percent shiny and shiny only at 2/10/10/10. Shiny-parent breeding is one in 64. The Shiny Charm does not apply. Repel changes the grass species table. Fishing and the headbutt script do not check Repel in the pinned build. A fishing trial is one bite, and a cast gets a bite half the time whatever the rod. The rod, the time of day, and that day's fish swarm pick the species table, so a fishing species target is unreadable when any of them was not read. A headbutt trial is one tree battle. A tree gives a battle 1, 5, or 8 times in 10 and uses the common or the rare table of its map's tree set, by its position and the trainer ID. The trial names both tables and, when the place, the facing, and the trainer ID were read, the tree's score, its battles in ten, and the table it uses. Without them it says the score was not read. The rod is the one registered on SELECT and Headbutt must be in a party that was read: an unread rod or party presses nothing. The tile in front of the player is read before the button: a cast needs water there and a headbutt needs a headbutt tree, and an unread place, facing, or map presses nothing. An Egg's moves do not count toward Headbutt. The only question a hunt answers is the game's own headbutt question, and any other waiting text or prompt stops it with that text still up. A battle from another table stops a fishing or headbutt hunt and is not its trial. The Odd Egg is hunted from a save that faces the Day-Care Man with one to five in the party: each attempt restores one checkpoint, waits its own number of frames, talks, and reads the egg, which has to be one of the fourteen in the table or the attempt is unreadable. An egg that does not match is discarded with the checkpoint and is never in a saved party. A match is saved and sealed only when the keep was asked for. A Crystal grass trial records the step counter from the game. Zero is off, and a missing read is not recorded as off. When the counter is above zero, wild Pokemon below the level of the first conscious party Pokemon do not appear. A species target is unreadable when the time of day was not read, the map is unnamed, the battle type is not the normal grass or surf value, or the contest timer is not off. A shiny target still uses the DV rule when the time was not read, and the trial records that the time was unknown. Fish, headbutt, roaming, contest, and the other named battle types stop a grass hunt before a button when a battle is up or a script is running, and they are not grass trials. A leftover battle type on the overworld does not block the next step. A contest timer that still has time stops before that step. When the battle type or the contest timer was not read, a DV match is handed back and any other reading is unreadable, and neither one presses a button. Surfing is read from how the player is moving, which stands in for the game's own water-tile check, not from the battle type: a surfing player stops a grass hunt before a step, and a battle met on water is not a grass trial. A trial names whether a swarm replaced the map's grass table and whether the music doubled or halved the encounter rate. The music does not change a species slot. A species target is unreadable when the swarm was not read. A trial records how it ended: matched, fled by us, fled by the Pokemon, fainted, or unreadable. A trial finishes only on an ending that was read, and the Pokemon's own flee needs the game's text for it. A match that then flees or faints is not a keep.

A run from a start that was played before must not report a replay as a new attempt. Attempts are kept per session in an append-only ledger named by the ROM, engine, bridge, starting state, method, and input schedule; ledgers of different starts are never merged. A search resumes after the delays already played, a report names new, repeated, and cumulative attempts, and any statement about luck uses distinct cumulative attempts only. The ledger holds played outcomes and is never used to predict one. Stopping a run by a signal or a crash may lose only the outcomes of about the last two seconds.

A saved starter and a matched wild encounter get a proof when their inputs from power-on are known: the starting save, every input, and hashes of memory at the find and of the final save. `brutemon verify` replays it from power-on, never from an engine checkpoint, and succeeds only when the ROM, starting save, memory, species, DVs, and final save all match. An engine that differs must be reported as unable to check, not as a failed proof. A proof states only that these inputs on this ROM and engine from this save give this Pokemon. It must not be described as evidence of where the save came from, who or what played it, how many attempts were made, or legitimacy, and its text must warn that the starting save can hold the player's name.

Each worker reports its own attempts, distinct spreads, and repeats. A combined odds multiplier across workers is not a result. Any ROM other than the named build stops the hunt before input. A kept result records the SRAM revision before the encounter, the revision after the in-game save, and the four DVs. That record is what was preserved. It is not a claim that the Pokemon is legitimate, legal, or allowed in a tournament. A screenshot may sit beside the revisions. It does not replace them.

### SCALE-01 Independent sessions and honest throughput

Parallel workers must have isolated saves, checkpoints, input ownership, events, and attempt histories. Apply global CPU, memory, and local model limits while protecting the foreground session. Separate branches must remain separate collections unless an explicit supported trading workflow combines them.

Expose a configurable count targeting 1-16 simultaneous hunt sessions, defaulting to one. Permit larger counts where measured budgets allow; sixteen must not be a hard architectural maximum. Benchmark 1, 2, 4, 8, and 16 sessions and report a supported count per tested configuration, with additional measurements for higher counts. Resource saturation must limit admission rather than silently degrade foreground control.

Measure attempted encounters, observed distinct RNG states/sequences, repeated sequences, and duplicate outcomes separately where available. Equal stats alone do not establish an identical RNG sequence; distinct process IDs do not establish independent trials. Verify recovery, simultaneous discoveries, and takeover under load before advertising throughput gains.

Parallel wild hunts vary only how long each worker waits before its first step. The waits are published with the starting revision and the budget before any worker plays, and are never chosen or changed because of an outcome. A trial counts once across all workers: a worker stops when the memory a trial starts from was seen before, or when three encounters in a row equal another worker's, and it is not started again with another wait. The report says that the divider register, which also feeds the game's random numbers, was not read. A worker's branch is removed only after everything it found was read back from the player's session, with the branch's writer lock held from the first look to the removal. A session settles only branches that its own plans name and that started from the named save. A planned worker whose branch is gone without being settled is reported, and no hunt starts while a branch that may hold a find is unsettled. A later hunt from the same save takes the lowest free waits in a row, and refuses when none are left, and trials an earlier hunt played are not counted as distinct. An encounter that cannot be written is told of at the first failure, with the command that meets it again.

## Release evidence

### League planning and recovery

Verify a stable Crystal Indigo Center, all eight badges and the Indigo
visit before reporting matchups. An unread pocket must stay distinct
from an empty one. Use the identified ROM's machine compatibility, shop
and prices. Show competing learners, current coverage, spare move slots
and costs without issuing a purchase or teaching action. Require the
same quote logic for play and confirm changes against the actual party,
stock and cash. Refuse duplicate stacks and incomplete treatment.
The local agent requires a confined checkpoint and time limit. Verify
that the CLI and agent reports agree. Count every failed timing in
campaign comparisons, including failures before a fight.

For each non-egg party member, estimate separate one, two and three
attempt scenarios for Karen and Lance. Count repeated opponents.
Allocate preferred uses first and never spend the same spare PP twice.
Distinguish unscored foes from uncovered uses. Show the assumptions.

Compare standard, mixed and coverage policies on Crystal new-game and
checkpoint runs to C24 or C25. Reject overrides on saved shrine runs.
For explicit comparisons after C23, repeat the neutral observation used
when starting from Indigo. Charge C24 and reject stale or unsupported
observations before the first League action.
For each new Hall publication require a cold boot of its exact revision,
New Bark Town, the Hall flag, the original trainer and the matching team.
Report verification frames separately. Never claim a new publication
from an already completed checkpoint. Keep the standard policy as default. Report the
trainer, outcome, fight frames and observed slot-one resources for each
fight, including a faint. Return null for unread party data. Limit new
choices to the first three trainers and re-evaluate at every command.
Never override a selected knockout, heal, cure, switch or setup action.
Coverage must check both minimum and average damage against the current
turn estimate before spending a spare attack. Retain up to 96 changed
command states per fight. Flag interruptions and truncation. Sampling
must never require additional input or frames.

Rank healthy reserves by distinct new coverage with training alone or
one compatible machine in a spare slot. Keep unknown stock explicit.
For a requested Indigo lead swap, check the slot and species, resolve
the current menus and verify the target name and HP before confirmation.
Require a reopened checkpoint with only the two party positions exchanged
and unchanged observed trainer, location, pockets and story facts. Preserve
the source. Verify reversal from a remembered cursor. In trainer battles,
reject ambiguous live identities and changed switch menus. Confirm once
and block repeat attempts on an unexpected result.

Before a training rotation, require a unique battle identity for each
participant. A nickname alone cannot disambiguate them. Refuse an unread
scene or a stale or displaced observation after the departure wait.

For each shared Crystal win from the Indigo nurse, require explicit slot,
species, level cap and frame budget. Require full PP for all members
before leaving. Refuse traded participants, eggs,
held items, trapped leads, shiny opponents, unsupported opening damage,
lethal entries and awards crossing a move, evolution or cap boundary.
Check opponent identity and nested unknown battle fields at the greeting
and again before confirming a voluntary switch.
Verify both XP gains, unchanged bystanders, healing and restored order
after a fresh checkpoint load. Preserve a stopped copy when possible
and report failure separately from success. Check budget exhaustion
and verify source preservation for both outcomes.

Accept one to five trips, default one. Share one frame budget across
gameplay on all trips, including the delay each time. Exclude the initial
and reopening observations. After each win reopen the healed checkpoint,
verify it and recheck the level before another trip. Stop successfully
at the cap or trip limit. Preserve earlier checkpoints on a later stop.
If the frame budget ends exactly at a verified checkpoint before the
goal, report that checkpoint and stop without attempting another trip.
The agent requires an explicit time bound and a session below the
configured root. A controller stop must stay an error even if earlier
trips succeeded. Never turn a timeout into proof of a completed trip.

### REL-01 Reproducible native releases

Use a pinned, current stable toolchain, dependency lockfile, versioned data/protocols, and reviewed native boundaries. Brutémon is distributed as open source: every advertised target must build from source with documented steps. Optional release archives are unsigned, include the required native libraries, and preserve applicable legal notices. Document migrations and rollback behavior. Optional capabilities must report their actual backend and prerequisite versions.

Release evidence must combine rules/parser fixtures, real runtime transitions, save reloads, interruption/handoff tests, per-platform source build checks, and measured resource use. Hardware transfers and model acceleration need their own evidence. Documentation must state tested versions and limits; passing static or unit checks alone cannot establish runtime support.

### NAME-01 Offline planning and campaign control

- Match story suggestions by exact game ID and national Dex number.
  Unsupported builds and invalid numbers fail. Uncovered pairs return
  null. Do not truncate invalid names or invent history for no-repeat mode.
- Keep the Crystal objective preview distinct from observed membership,
  stats, saved progress and actual keyboard input. Reject impossible shiny
  minima and duplicate targets. Treat unreviewed acquisition paths as unknown.
- MCP name suggestions accept inline data only. Campaign play requires a
  confined session, engine checkpoint, supported goal, frame and time limits.
  Keep the original session's save intact and return branch identity.

### TEAM-02 Named Crystal catch

- Require explicit catch, one species and either a valid nickname or a
  resolved story choice. Use a separate copy of the current revision.
  Refuse incompatible modes and preserve the source and encounter.
- Protect unexpected shinies, the last ball and selected Master Balls.
  Recheck the trainer, species question and YES cursor before confirmation.
  Stop on a changed or unread prompt. Never send a new member to storage.
- Require exactly one matching addition to the trainer's ordered party,
  including exact nickname and DVs. Save through ordinary game input.
  Report the branch, verify the published team on fresh boot and retain
  the inputs for separate replay. A failed verification stays visible.

### TEAM-03 Crystal preparation from a save

- Choose exactly one checkpoint or the latest saved revision. Boot the
  latter on a copy, report revision and trainer, and refuse pending recovery.
- For solo advice require a hatched Magikarp in the specified party slot.
  Reject inconsistent PP and unsupported moves. Distinguish remaining
  PP from PP Up bits. Report current HP, lead preparation and the cost
  in PP to reach Struggle without certifying solo play.
- Give one immediate solo recommendation alongside later milestones.
  Distinguish unread items from empty stock, account for current status
  and avoid recommending HP medicine for a fainted member. Never use an
  item or enter battle on the authority of a planning report.

## Public desktop previews

Public renders must use generated pixels and fictional data even if a
session frame exists. Reject unexpected pixels in reserved blank game
areas before drawing an original pixel landscape for publication. Mark previews separately from gameplay results.
The capability list must distinguish Crystal Episode 1 in the window
from command-line routes and from Route 1 training in Kanto.
