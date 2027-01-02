# Brutémon product design

Updated 2026-12-29. The experimental Rust, Slint and mGBA application recognizes six [English game builds](docs/capabilities.md). Crystal has guided campaign checkpoints through the Hall of Fame, named catches and read-only team advice in the [0.7.0 preview](docs/releases/0.7.0.md). Desktop Watch covers Episode 1. See the [development evidence](docs/development.md) for tested routes and limits.

The goal is virtual couch co-op. You both play the same adventure, one controller at a time. Open a save, see the team and current situation, choose a reachable goal and watch your co-player make progress. Take over for a tricky battle or a detour. The next handoff should reassess the world and explain any missing prerequisite before resuming. Starter selection and shiny hunting use the same session, viewing, control, and save system.

## A first badge from a new game

For English Red, Blue and Yellow, [the Brock route](docs/players-kanto.md#take-a-new-kanto-team-to-brock) starts a fresh session. Explain the cost before launch. Red and Blue can lose battles and money, Yellow buys balls and changes the lead. Show progress between cold starts, let the player interrupt, and give them a playable save at the last completed stage. This route never adopts a player's existing team. The separate finish planner can discuss a player's actual save.

## From the couch

Start with an invitation to play, watch, check milestones, use a utility or configure the app. The library owns game-specific actions and activity. Setup may suggest a goal. The player still chooses a game and hands over explicitly. Show hunt progress where the action happens, with attempts, readable results and time beside the preview. Keep the source folder for imports separate from the managed library.

### The screen and the controller

Use the same visual language from the opening landscape through the library and battle panels. The gold pointer identifies a menu choice. Focus, selection, availability and press feedback must remain visible. Use pixel lettering for game controls and larger headings, with readable descriptions below. Keep the play area free of decorative overlays during clean capture. The input tester shows logical buttons so players can verify a controller before making a choice that affects a save.

### A companion with a personality

The title screen introduces the selected co-player. In the
[character picker](docs/gallery.md#meet-the-crew), a portrait, a line of
dialogue and one animated reaction give a first impression. The D-pad
previews a character without changing the saved choice. A deliberate
selection updates the preview. A player may rename, hide or reset the
companion. Roles are flavor only. Control authority, task selection and
model use remain independent.

## Shared agent priorities

Give the host three choices at launch. Offline advice sees only supplied
arguments. Observation adds confined snapshots. Play exposes the full
bounded tools and still needs permission for the requested task.
Discovery and dispatch must use the same policy. A cached menu cannot
grant access. Keep the CLI usable without a long-running client.

Build the [native Brute harness](docs/architecture.md#native-brute-harness) before expanding game campaigns. The player should be able to start, interrupt and resume one goal across clients. A local ranker can defer and an optional local LLM can propose plans. The controller stays with the player until a valid handoff. Evaluate every provider against offline CPU play. Keep rejected experiments available only for study.

## Language and build identity

A player can request a Japanese support summary for an English game. Selecting a language cannot change a session or grant another edition's capabilities. Keep edition families, exact builds and runtime identities distinct. Follow the [edition plan](docs/editions.md) for full interface parity.

Keep a family separate from its individual revision references. A family
lists related IDs for discovery. An exact match for a reference is
diagnostic only. A known, unsupported revision should help the player
understand what they have without falling through to a sibling adapter.

## Local decisions

Keep the player's language, the adapter and the optional decision provider independent. A local language model can suggest a checked option. A typed ranking provider can return a distribution or defer. Both are evaluated offline before any controller integration. A script remains available without either service.

### Whose turn is it?

Let a spectator remember the party between steps, follow a battle as
HP falls and notice the next badge. Separate updates by what changed.
Keep an unknown pocket distinct from an empty one. Hide player names
and hidden opponent stats. After losing contact show that the view
is stale until a new snapshot arrives. Expire the display after six
seconds without game data. Keep independently verified facts only within
a fresh pair. A process heartbeat does not renew them.

Use the [game clock](docs/game-time.md) for an encounter window and a
monotonic host timer for observation freshness. Let the player decide
whether to wait or take a detour. A time window cannot authorize an
action or establish that an encounter remains available.

When a player asks for advice, use the [fresh turn](docs/world-stream.md#ask-for-coaching)
at the stop. Offer the same options to a quick ranker and a slower
language model. Both can pass. A delayed answer cannot steer playback.
The player may finish the trip without ever opening a model connection.

## Interruptions and budgets

Pause must survive late results and stray controls. Wait for the worker to
acknowledge a controller change. Keep revision and ownership facts needed
for handback, then discard stale task actions. Already dispatched commands
may finish. A request to search again expires on takeover.

For starter searches, let the player bound future batches from a named
checkpoint. Separate the slots reserved for a batch from verified outcomes.
Charge before starting work so an interruption cannot silently restore a
spent allowance. Bind the worker count and admission policy to the preview.
Charge every dispatch, including retries, against one shared ceiling. A
read-only balance never grants permission to act. Keep the ordinary search available independently.

In the desktop starter search, make the walk to a new checkpoint explicit.
Show how many attempts will be left before asking for a reservation.
Start on Cancel. Return there when focus changes and wait for released
controls on handback. Every batch deserves its own decision.
Display completed attempts without starting extra replays. Receiving the
chosen starter in the original game is a separate, deliberate choice.

While a friend holds the controller, let observers find charged checkpoints
and the last party goal receipt without closing the game. Show the save
revision that the receipt describes. Reading it never refreshes a goal,
reveals a change token or claims to know the live party.

## Saved party progress

Let players and agents compare games without importing a file. Return the
same capability rows in both languages. Preserve the distinction between
a command existing, a save being eligible and a player authorizing play.
Use positions for change reports. Do not infer identity from a species.

The first shared job follows a target across openings of the same session.
The player can pause, play by hand and check again from any client.
Changing the target preserves the job and its paused or active state.
Keep earlier targets and team snapshots visible in receipt history. A
history page explains what changed and carries no authority to act.
Discard the previous action token when browsing history. Read status again
on return. Let an agent compare proposed changes against the same saved
party before asking the player to choose one.
Show current saved levels beside the last recorded goal state. A completed
goal describes its recorded save even if the current team later changes.
No worker stays alive between checks. A level target never grants permission
to play, train, replace a team member or spend an item.

## Read-only planning

The guide separates a known target revision from a playable adapter. It can explain why the player cannot start a session without offering game actions. At Indigo, show how the whole team could spend limited super-effective PP alongside individual move estimates. A forecast leaves the controller idle. During authorized training, a missed wild greeting can be retried once while fresh observations confirm the same opponent and text.

## Native library and audience

The desktop uses Brutémon and command examples use `brutemon`. Players can keep existing launchers and their current libraries. The [upgrade guide](docs/upgrade.md) lists the stable identifiers.

Appearance has independent choices for interface, color and the co-player. Pair any palette with any interface. Keep the game framebuffer unstyled. The editor starts with the active colors and replaces only the chosen slot on Apply. Save appearance makes the preview durable.

The library connects play, file checks, read-only cartridge backup and Achievements. The B mark pairs a directional pad with the acute accent in Brutémon. Brute is the default co-player. You can change the local name and portrait or hide both. The controller indicator always describes who has authority independently of that name. Its level reflects the current library and has no effect on decisions, odds or authority. The gear opens Library, Play, Appearance and Reactions. The first empty library shows its folder before import. Switching libraries leaves the old folder intact. System follows the platform until a manual override. Selecting System again restores the last observed preference for this window. Appearance can be saved per user. Library and play choices last for this launch.

A local companion file adds a name and pixel accessory to an existing character. The accessory follows the pose. It has no control hooks. Use small, single-play reactions as visual feedback. Low health, a starter search and a controller change should be distinguishable at a glance. Keep the full cast and its preview controls in Settings. A preview is independent of the game. The audience view and clean capture leave the guide out.

Replay keeps operator controls separate from the audience window. Both receive the same filtered game picture. The audience can see whether the source is replay or manual play. It cannot receive file paths, error descriptions or controller input. Text drawn by the game is visible. This is a local capture source, with no broadcasting service.

## Checking a goal

Keep installation health, exact edition support, live prerequisites
and completed play separate. The CLI and local server use one catalog.
A player can check the catalog without opening a game. Only a matching
ROM supplies live adapter tables. A reference can explain a possible
route but cannot authorize input, imply an unclaimed gift or stand in
for a replay. Recheck the party before an XP award can change its moves
or evolution options.

## The hunting principle

Every hunt, in every game, is the player's own loop run faster: save before the moment that decides the result, play it, read what the game produced, and go back and repeat until the target appears. Brutémon never edits save data to create a result, never injects values into memory to change an outcome, and never steers the random number generator. Reading memory to check a result is allowed; writing it to make one is not. A kept result is replayed through ordinary input and saved through the in-game menu, so the save holds what the game itself made. When a game cannot produce a target through play, the hunt says so. For a new game, the work is finding the save-and-retry point and the check, not a shortcut around them.

## Getting back into an old game

The [finish planner](docs/finish-practice.md) gives a player returning to
a save a short, ordered list of checks. It holds an existing shared lock
or reads a pristine import, validates the cartridge identity and latest
published revision, and reports saved evidence. Require an in-game save
before planning from any checkpoint branch. No lock or revision is
created. Missing or inconsistent progress remains unknown. A plan does
not carry an input token or a completion time. The initial goal is the
first Hall of Fame. Rule-specific timed attempts need their own history.

## Playing under a challenge

The [planned co-player](ROADMAP.md#challenge-runs) keeps the player's restrictions fixed while reconsidering tactics after each observed outcome. For a solo run, only the chosen individual may battle. Its HP, PP and opponent determine whether to train, flee or seek recovery. A model may suggest a plan locally. The same checks apply to every proposal, and CPU play remains available.

Optimize for a valid finish first. Speed is a useful objective within the chosen rules. A practice branch can explore alternatives when allowed. A strict attempt must account for its history, including any restores or outside intervention. See [play priorities](ROADMAP.md#play-priorities).

## Shared design decisions

| Area | Direction |
| --- | --- |
| Application | Installed, natively rendered desktop application for Windows, macOS, and Linux |
| Implementation | Rust core, supervisor, and game workers; narrow bindings to existing native engines |
| Dependencies | Small, deliberate set of libraries and runtime requirements; optional services enabled only for capabilities that need them |
| Interface | The experimental desktop uses Slint with Rust. Platform qualification remains open |
| First game | Yellow, using the identified ROM and isolated progress/early-save fixtures |
| Runtime | mGBA through isolated native workers for original ROMs (decided 2026-09-24); Gen1Recomp integration remains on hold |
| State | Memory-assisted game readers by default, with explicit unknown values; screen-only and visual extraction evaluated separately |
| Decisions | Local routines own control and exact rules; a scripted policy or an optional user-run local model chooses bounded actions; no paid services |
| Hardware | CPU baseline for the core and original-game workflow; optional inference acceleration and separately declared game graphics requirements |
| Cartridge | Direct GB Operator dump, and a save write from the command line after a backup, with read-back; Playback remains an alternative for the checked export; physical compatibility verified separately |

The [specification](docs/specification.md) defines acceptance requirements. The [stack decision](docs/stack-decision.md) records implementation rationale and dependency policy. The development guide distinguishes the implemented experimental stack from other candidates and verified release support.

## Main experience

The replay window owns two distinct timelines after takeover. The
first manual branch starts at the frame presented to the player.
Returning to replay parks that branch for the window lifetime.
Resuming manual play restores the branch, including its input history.
Continuing with autopilot requires a separate fresh decision on the
manual branch and is unavailable in this window.

Before trusting cartridge lineage, identify the receipt type and bind
its game, ROM and digest to the proposed save. An override can authorize
replacing progress but cannot repair mismatched evidence. Hunt summaries
distinguish verified draw counts from absolute search positions.

The live game is the primary view. Keep the current objective, control owner, pause/takeover controls, progress, and stopping limits visible beside it. An event timeline records observed actions and results. Detailed diagnostics belong in an inspection view, while the main view explains what the game is doing and why it paused.

## What is on screen

At any moment a player wants answers to a few questions. Every screen is judged by how directly it answers them, in the game's own terms rather than the engine's:

| Question | Answered by |
| --- | --- |
| What is happening right now? | One plain sentence: "Walking to tall grass on Route 1", "Battling a wild Pidgey", "Searching: attempt 4,210" |
| Who has the controller, and how do I take it? | An always-visible owner badge (You, Co-player, Paused) and one Take control action; any key or button also takes over |
| Is my progress safe? | In-game save status: "Saved in game 3 min ago on Route 1", or a warning that recent progress is unsaved |
| How far along is it, and when will it stop? | Progress against the objective and its limits, with measured rates; no invented time estimates for random events |
| Is the result any good? | Values in context: stat bars against the maximum, rank among attempts, shininess with its rule |
| What happened while I looked away? | An event timeline of battles, level ups, heals, candidates, and stops |
| What went wrong, and what now? | A plain explanation with the next step, never a raw error code |

### Layout

- **Header strip** (one line): game and player name, location, the owner badge, save status, and speed. The product logo and tagline do not take space from the game.
- **Game view**: the largest element, at the game's own aspect ratio, pixel-exact where the window allows integer scaling. It always shows the session that owns the controller.
- **Companion panel** beside the game: its content follows the current activity (below) and it has one primary action at a time instead of a stack of equal buttons.
- **Details drawer**, closed by default: frame counter, save revision numbers, audio device and underruns, gamepads, worker health, and admission measurements. These are for diagnosis, not play.
- **Help overlay** on first run and on request: keyboard and gamepad mappings. Controls help is not permanent screen text.
- **Menus** for rarer actions: export, saves, sessions, and details.

At narrow widths the companion panel moves below the game or into a drawer; the game view never shrinks below 2x scale while the window allows it.

### Companion panel by activity

| Activity | What the player cares about | Shown |
| --- | --- | --- |
| Playing yourself | Your team and where you are; what the co-player could do from here | Team cards (species, level, HP bar, status); location; Hand over, which opens the task sheet |
| Choosing a task | What each task will do to this game, what it needs, what it costs | Task sheet listing only tasks this game and moment support, with the reason others are unavailable; a short setup (goal, limits) with defaults; the plan in one sentence and the resources it uses |
| Co-play | Progress toward the goal; what it is doing and why; when it will stop | Objective with a progress bar (for example Lv 9 to 12, experience to next level); the current sentence; battles won and lost, heals, elapsed time; limits; recent timeline; Take control |
| Starter search | How good the best is; how much has been searched; whether to keep going | Goal and budget; attempts, rate, and admitted workers; the best candidate with stat bars and its rank among attempts; for shiny goals, the odds per attempt and the chance a shiny would have appeared by now (not a countdown); Stop |
| Result | What was found, and what happens if I keep it | Result card: species, DVs as bars with the maximum, shininess, attempt and rank; actions Keep it in my game (replay and save in game), Keep searching, and Discard. Nothing changes the player's save until they keep a result, and the candidate stays preserved either way |
| Shiny hunt (encounters) | Encounter count, rate, the odds of this method, sessions running; the moment of discovery | Counter per session, distinct spreads, encounters per hour, this method's chance, session tiles; on discovery a banner and sound, the view switches to that session, protection is shown active (no running, knockout, or release), then catching and saving. A perfect DV spread is a different stop from shiny. The record is the two SRAM revisions and the four DVs |
| Paused or failed | Why it stopped, whether anything was lost, what to do | The reason in a sentence, the last in-game save, and the next step (resume, take over, recover) |

### Other screens

- **Library** (start screen): recent sessions as cards with game, player, location, team, and last played; Add a game identifies the build and lists what it supports (play, co-play, starter search, shiny hunt, export), with reasons for anything unavailable. A living dex and a shiny dex count species only from published revisions of identified builds. An unknown field is not counted as uncaught or as not shiny. The library does not edit a party, a DV, an item, or a box. Built: `brutemon play` without a session opens on these cards, with Add a game beside them. A game can come from files or, read only, from a cartridge in a GB Operator, and is identified before anything is created. A game with an interrupted save explains what was passed over and waits for the player to accept it. Copies that a search left are folded away. The dex counts are still on the Library screen inside a session window.
- **Saves**: in-game save history with time, location, and team; which save is current; export to a labeled file that names its length and clock handling; recovery notices. The steps for a cartridge name the destination and say that the upload replaces it. The window does not write a cartridge; `brutemon cart-write` on the command line does, for Game Boy saves only, after a backup and a confirm code, and it reads the result back.
- **Sessions** (hunting 1 to 16+): a grid of session tiles with state (running, paused, found, failed), counts, and rate. Background search workers without video show status only; selecting a tile makes it the main view without moving the controller.

### Principles

- One primary action per activity, placed consistently; Take control is always reachable.
- Plain language and the game's own terms; show what a number means (a DV of 15 is the maximum).
- Honest numbers: measured rates, attempt counts, and probabilities rather than promises. Unknown values say they are unknown.
- The player's save changes only through an in-game save the player chose, or a task the player started that says it will save.
- Diagnostics are available but out of the way; nothing developer-facing is permanent screen text.
- Keyboard and screen-reader access for every action; text scales without clipping.

You can start by playing manually. An agent task asks for an objective and applicable limits, then shows whether the selected game and observation policy support it. Taking control must release agent-held buttons and accept manual input without waiting for a model response. Giving control back refreshes the observation and reconciles the objective with whatever changed during manual play.

The initial watch experience is a local live game view with audio. Public broadcasting, chat integration, and a generated narrator are not prerequisites. Later highlights or narration must follow recorded game events. Never present generated commentary as the model's private reasoning.

### Repeating a timing choice

On a practice run the player can pause for a few frames before a hard
stretch. [Record that choice](docs/development.md#three-starters-at-the-hall-of-fame)
with the milestone. The same wait on a checkpoint and on a continuous
route should cost the same after accounting for the observation at restart.
Preserve a loss alongside a success. Never pick a lucky wait silently.

## Session and save flow

1. Select a game and, optionally, a save. Identify the exact build and show the available capabilities.
2. Create a session with an unchanged source backup and a separate working save. Importing does not replace another session's progress.
3. Play manually or choose an available task. Show its objective, observation policy, and stopping conditions.
4. Pause, take over, resume, or finish. Preserve recoverable progress and useful candidates across interruptions.
5. Select a result and destination. Export the matching save format, verify it, and show the documented transfer steps if using a cartridge.

A runtime checkpoint resumes a compatible engine state; a cartridge save contains in-game progress. Gen1Recomp's native save requires validated conversion before cartridge use. The interface must keep these artifacts distinguishable and identify which result will replace a destination save.

## Three task modes

| Mode | Initial useful workflow | What the result means |
| --- | --- | --- |
| Co-play | Grind in a specified area to a target level, with healing and intervention handling | Progress verified from the actual session; broader story coverage is added per tested segment |
| Starter search | Generate starter candidates (Red, Blue, Yellow, Crystal) in a separate fresh-game branch and compare DVs | Best observed candidate or a verified target match, with exact values distinguished from inferred ranges |
| Shiny hunt | Complete one tested method on an admitted game | A confirmed result acquired, preserved, and verified after saving and reloading. The same session also carries co-play and the read-only collection. Another game needs its own adapter |

The existing Yellow saves are post-starter. Searching for a new starter must use a fresh branch or a verified checkpoint before generation. Red, Blue, and Yellow have hidden DVs but no native shiny presentation. Native recreation indicators and mod-defined rules must be labeled separately. The [research](docs/research.md#shiny-and-starter-correctness) records the rule evidence.

All searches obtain candidates through gameplay. A target can be impossible, unproven reachable, or simply not found within the budget. Explain that outcome and retain the best valid candidate; do not promise a perfect starter or a fixed time to shiny.

## Optional capabilities and failures

Estimate how much a chooser could improve on the script before asking
a local model to evaluate a table. The best possible gain is the
script's mean regret on the sealed decisions. Report that limit and
the sample's shortcomings offline. Strict evaluation checks the same
table before any server request. A score on an exploratory sample
cannot authorize a change to live play.

The optional battle search ranks choices locally from one stable observation. It compares the player's choices against the strongest modeled opposing reply, averaging random outcomes after both choose. It can decline a permitted item or switch. The battle controller owns permission, menu navigation and confirmation from subsequent observations. Search never sends inputs or changes the running game to test a choice.

Manual play, game decoding, and deterministic search must work without Ollama or a downloaded model. Co-play works with a scripted policy; a local model is an optional enhancement on the user's own hardware. No feature requires a paid service or account. Visual inference is an optional reader for cases where it improves observation. Models, service processes, extra game engines, and presentation mods are selected capabilities, not unconditional startup requirements.

When an active task loses reliable state or its decision provider, pause it with a concrete explanation and preserve the session. Manual controls remain available. Unknown builds may offer manual play if the runtime can handle them, but exact stat claims and compatible export require evidence.

Later parallel hunts offer a session count from 1 through 16, with higher counts permitted when tested CPU, memory, responsiveness, and request budgets allow. Start at one and let the user increase the count; sixteen is a target to validate, not a hard architectural ceiling or a promise for every computer. Each hunt has independent saves and results. The command line's wild hunts already take 1 to 64 workers for one hunt on copies of one save, and admission starts only as many as pay; the numbers above are for separate hunts side by side. A find of a hunt is undecided until the player catches it, which a published save then holds, or sets it aside. No other hunt starts in the session before that. Catching one sets the others of its hunt aside, says so, and deletes none, and the player can go back for one of them. Selecting a session for the main view does not give other workers its controller. Combining Pokémon across branches requires a future supported trading workflow.

## Document ownership

| Document | Maintains |
| --- | --- |
| [README](README.md) | Product summary, current status, and navigation |
| This design | User experience, scope, and shared product decisions |
| [Specification](docs/specification.md) | Normative requirements and verification criteria |
| [Roadmap](ROADMAP.md) | Dependency order, milestone gates, and completed evidence |
| [Development guide](docs/development.md) | Reproducible commands, implemented interfaces, measured dependencies, and current limitations |
| [Architecture](docs/architecture.md) | Proposed component contracts and data flow |
| [Stack decision](docs/stack-decision.md) | Language, UI evaluation, packaging, and dependency policy |
| [Compatibility](docs/compatibility.md) | Per-build and per-platform capability claims |
| [Research](docs/research.md) and [Gen1Recomp assessment](docs/gen1recomp.md) | Dated source evidence and untested integration hypotheses |

Requirements describe what must be delivered; roadmap status records what has actually passed. Research establishes candidates without promoting them to verified support. When a decision changes, update its requirement, implementation rationale, milestone gate, and README summary together. Keep historical notes as pointers rather than competing specifications.

## Companion identity

The six built-in creatures share reaction timing, with separate silhouettes,
expressions and secondary motion. A saved index selects the same slot on
upgrade. Version 1 accessory files accept both the original base keys and
the current creature names in lowercase. Art and nicknames have no effect
on controller authority or game strategy.

## Crystal preparation advice

For a level 50 target, reason from observed party XP and each species'
growth curve. Bound possible allocations of credited XP separately
from planning fights. Flag the next move or level evolution decision
for review. Neither a possible allocation nor a favorable opening hit
estimate authorizes a battle.

A player can inspect supplies or look for an HM user from an overworld
checkpoint. Show the reason for each recommendation, including any stock
shortfall, missing machine or need to replace a move. Prefer the current
party before suggesting a catch. Keep the original session intact and
leave live travel, spending and moveset changes to a separate decision.

## Approaching Indigo

A new Crystal campaign may choose its League move policy before play.
It has no effect until the League. After publishing a Hall save, stop
the worker and verify the exact new revision on a fresh copy. Preserve
the result if verification fails. Record boot cost separately from play.

The C23 and C25 CLI routes may boot a completed shrine save on a revision branch.
A saved C25 run keeps one input log across both legs. Its checkpoints
are recovery points. Never splice restored inputs into that recording.
Publish only after a separate cold boot of the Hall revision and a
power-on replay from the imported save agree with the expected evidence.
Viewing a recording grants no verification status. Offline route
references and passive battle observations grant no control authority.
A separate opt-in changes the wild escape threshold only when the
current battle and map identify Victory Road. The campaign uses the
same milestone proofs on both routes. Keep timing, PP and losses for
comparisons, including attempts that never reach the rival.
Separate inferred movement blocks from live obstacles. When a descent
has no path, a single fresh stationary observation can retire the
inferred blocks without opening a warp or ignoring an occupied tile.

A player can allow one extra visit to the Route 26 rest house before
entering the gate. Check the party at the gate and walk back only for
damage or status. Check again on return because the walk can trigger
battles. Keep the first visit visible alongside the cost of the detour.
At the rival, explain the actual move budget, possible backups and
recognized medicine. A move count cannot establish a safe battle plan.

Show where the lead lost HP or ran out of a move. Separate the walk
from the Route 26 rest house, the cave, the rival and the trip to
the Indigo nurse. Healing at Indigo should never hide an earlier
shortage. Treat these measurements as a record of the run. They grant
no permission to spend items or continue a stopped route.

Keep the approach separate from the League result. A failed League
attempt can still show what it cost to reach Indigo. At the nurse,
check that both training partners can be identified in battle before
changing the lead. Wait for a fresh view of the same party at the
counter before walking out.

## Planning at Indigo Plateau

Separate planning from live move selection. A forecast asks how far the
current moves could stretch across Karen and Lance, including repeated
opponents. A comparison run samples actual slot-one resources after
each fight and records changes at readable command menus. Mixed can
open a two-hit sequence with a different move. Coverage budgets two
preferred uses per late matchup before comparing short attack lines.
Reconsider at the next command menu. Keep the standard route by default.

Compare route policies in pairs from the same save and delay. Preserve
exceptions even when aggregate results favor a change. For the League,
show how many attempts reach the Hall, publish a valid new revision,
reopen in New Bark and preserve the ordered team. Check the save on
a disposable copy. Record the cost of verification separately from play.

The CLI and agent inspect the same observation on a temporary copy.
The CLI also accepts an imported save. The matchups are estimates
from the current team and machine compatibility. The campaign and
preview share one shopping calculation. Only an explicit play request
can spend on the campaign copy. A failed fight reports the observed
opponent and depleted moves before handing control back.

Reserve training owns one sibling for a bounded series of trips. Default
to one. Retain the last verified checkpoint when a later trip stops.
Each outing starts from a freshly opened team. Use the
observed command menu, the verified ROM and paired trainer and trap
readings before committing to a switch. A prediction authorizes
only the opening turn. Verify XP on both participants, heal, restore
order and reopen before reporting success. A stopped branch can
contain partial progress and must stay separate from the source.

## Portable milestones and optional activities

A checkpoint preserves engine state. A portable milestone requires an
in-game save on an isolated branch and another worker booting from SRAM.
Only the verified revision may be exported by this workflow. Keep the
source checkpoint for replay and the export receipt for import checks.

Optional activities can start with a read-only party check. For Yellow,
a party slot with Surf on Pikachu is a candidate. Distinguish a separate
surfer, an unread slot and the map on the saved revision. Only the running game
can establish entry. Neither CLI command adds authority to the agent server.

## Resuming a campaign

A player can request a story goal on a separate copy. On resume, show
which objectives the game already proves and which the co-player actually
completed. Preserve intermediate checkpoints so a later failure does not
cost a gym victory. A repeated request for a completed goal should leave
the controller idle. The guided Crystal path covers the
Goldenrod Flower Shop, Ecruteak and the Olivine lighthouse request. A
separate Surf goal can skip the Burned Tower. The route through Morty
includes both stops so the player has Surf for the sea crossing.

The player can continue from the lighthouse to the pharmacy, Chuck and
Jasmine. Fly is an optional request at Chuck's gym. Before sailing, the
co-player uses the existing party where possible, verifies teaching and
stops if a required catch would need more party space. This route can
spend money and replace moves on the campaign copy. The source session
and its saves remain available.

The guided route continues east from Jasmine to Pryce. It defeats the
fixed red Gyarados on the copy. The player can keep the C12 checkpoint
for a different encounter choice. Lance's agreement, the hideout exit
with Whirlpool and the Glacier Badge are separate resume points. The
player can skip Fly throughout this route.

After Pryce the guided route returns to Goldenrod for the Basement Key.
The next checkpoint is the opened door. The campaign report separates
initial observation cost from the frame cost of each new milestone.

The guided return to Goldenrod continues through the warehouse and the
Radio Tower. A switch label can precede its confirmation menu. The
controller may remember the label for this interaction only, while the
location, facing and story facts still identify the same switch.
After a defeat the controller can walk back from the Goldenrod healing
center only when the party, return tile and quest stage agree.

On Ice Path the controller plans from the observed tile after each slide.
Keep the item and exits out of the route to Waterfall. Treat collecting
the machine, teaching the move and crossing the cave as separate goals.

Crossing Ice Path requires live evidence of both the boulder drop and
arrival in Blackthorn. Replan from actual positions after each push.
The cave event alone changes well before the player reaches the exit.

Blackthorn Gym has two separate outcomes. Confirm both bridges and
Clair’s defeat in the gym. The Rising Badge belongs to the later
Dragon’s Den quest. A return trip after a loss requires a verified
healing center exit with both bridges intact.

The Dragon’s Den route keeps field moves available when teaching
Whirlpool. Confirm passage on the far side of the obstacle. At the
shrine, use the question number, visible cursor and menu position
together. A clean quiz and all eight badges end this leg.

On the road to Indigo Plateau, reserve a free move slot for Waterfall.
Check the recipient again before teaching. The field prompt must match
the obstacle and the crossing must finish on the expected tile. Confirm
the Indigo visit flag together with a healed party at the center before
handing off to League preparation. A blackout ends the current route.
A new request may reuse a healed, prepared party at the Blackthorn
Center door after checking the checkpoint facts again. It must not
repeat the shrine, fishing or teaching.

A reserve comparison holds species and moves fixed. Each candidate
competes for the same bag and may use one open move slot. Keep the
advice separate from the player's decision to change the party order.
A lead swap belongs to a new checkpoint on a copy. Reopen it and compare
the complete observed team against exactly one permutation. In battle,
bind a voluntary switch to the observed roster and opponent. A changed
target invalidates the pending decision.

The League has no healing center between opponents. Shop before entry,
treat the lead between battles and verify each new victory against the
previous ones. Only the Champion dialogue and the Hall of Fame allow
scripted campaign checkpoints. Keep general preparation and other
campaign goals restricted to the overworld. A Hall event can arrive
before the save, so require a new revision when the CLI plays this leg.

A Crystal team request describes a desired party separately from the
current observation. Compare the whole roster at once so two requests
cannot claim the same member. Treat DV requirements as fixed and level
and supported evolutions as goals. A proposed acquisition or name change
requires separate live checks before any future controller can act.

## Character names and collection plans

The [editable catalogs](agent/skills/pokebrute/references/nicknames.md)
pair a species with its game and a reason for the joke. A story reference
is flavor, never an assertion about the player's progress. Private presets
can replace the catalog, skip a species, or use a repeatable pool. Planning
has no controller authority. The same separation applies to a campaign
request through MCP. Only a bounded checkpoint branch may play. The
result identifies the new branch for continuation.

## Opt-in teammate capture

A named wild hunt starts a sibling session from the selected source's
current revision. This keeps a playable fallback, even if a save or
replay fails. The player continues from the returned branch. A nickname
is a request for a newly caught teammate only. The controller types it
on the game's keyboard after a verified catch. Comparison with a fresh
boot is independent of the keep record and replay. See [named catches](docs/development.md#named-crystal-catches).

Preparation reads either a restored overworld checkpoint or a fresh boot
of a copied save revision. A slot identifies one member in that observation
only. Solo advice has no authority to act or attest to battle history.

## Showing the app safely

A player should see which task works in the window before starting it.
Explain a disabled task at the level of that task. Crystal can offer
Episode 1 even when Route 1 training is unavailable. Public previews use
the native windows with fictional data and generated frames. Keep real
gameplay evidence separate and private.
