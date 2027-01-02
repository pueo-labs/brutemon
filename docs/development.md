# Development and current integration

Updated 2027-01-01. Version 0.7.0 is a source-only development preview. <!-- current:version --> Review the [release notes](releases/0.7.0.md) and build it from this guide. There are no binary packages and no supported release. Source is hosted in the [public repository](https://github.com/pueo-labs/brutemon).

Check `brutemon --version` against `git rev-parse --short=12 HEAD` after a
local build. Cargo watches the active Git branch as well as HEAD so a
commit on the same branch refreshes the displayed revision. A source
archive without Git metadata reports an unknown revision.

Current source builds both executables from the same Rust entry point. Cargo defaults to `brutemon`. For v0.7.0 and older checkouts use `pokebrute` in these examples. See [upgrading](upgrade.md) for stable identifiers and rollback. Run `python3 scripts/test_check_docs.py` before `python3 scripts/check-docs.py` to check coverage of both names.

## Paired starter search baseline

On Linux, build the release executable and native bridge first. Use private
fixtures as described below. Run the synthetic checks before measuring.

```sh
python3 scripts/test_profile_starter_search.py
python3 scripts/profile-starter-search.py --game yellow --budgets 8 32 128 --workers 1 2
```

Choose yellow, red, blue, crystal or leafgreen. Each budget starts with one worker,
then one fresh session per additional worker count. The benchmark uses fixed
admission, the default starter and the best result within the budget. It
does not save the winner in game. It keeps the private session, ledger,
checkpoints and command output under the printed scratch directory. Never
publish that directory. Review any valuable finds before removing a run.

Each JSON line includes elapsed wall time for the search command including
the trip to the starter, the reported search duration, emulated worker
frames and the distinct outcome count. Preparation is separate. The sampled
Linux VmHWM in KiB is for the coordinator alone. A short-lived peak near exit
may be missed. Recording a null value means no sample was available.
Measure the workers separately before drawing conclusions about total memory.
Keep host load, binary, backend and power policy constant. Repeat runs to
check noise and order effects. The first measurement cannot establish a
speedup, independence of rolls, or qualification of a new scheduler.

For GB and GBC runs, `same_delays` requires an identical sequence of rolls
and the same selected delay across worker counts. LeafGreen allocates
blocks of 32768 delays by trainer game. A two-worker sample may play
different games. For `split_games_replayed`, the script checks each
contiguous prefix against a single-worker run from that game's first delay.
It also checks the winner by IV sum and earliest delay. Verification runs
are outside the timed sample. Never report a speedup across different
schedules. Separate trainer IDs can change the outcomes.

A mismatch in build, delay coverage, readability, recorded credit, ledger
integrity, distinct counts or the chosen delay stops the comparison.
Cancellation, crash recovery, rare candidate preservation, observed handback
latency and cross-engine equivalence require separate tests.

## Catalog comparison

Try `brutemon guide --game all --goal grind` or
`brutemon guide --game all --language ja --json`. The local guide tool takes
`{"game":"all","goal":"party-goal"}`. Inspect each row's `kind` and
`supported_goals`. An empty list offers nothing for that query. Omit the
goal to see all command capabilities. Choose one exact ID to get details.
The comparison reads no files and provides no authority. Use `party-goal`
for tracking, `grind` for the lead and `travel` for a short walk.

## English and Japanese summaries

Use `--language ja` with `guide` or `party-goal`, or `language: ja` in the corresponding local agent call. English is the default. Japanese output adds `summary_ja` in JSON. CLI guide text shows a Japanese summary with the existing technical evidence. Invalid language options are rejected before opening a session. Receipts, tokens and machine-readable status fields stay independent of presentation. See the [Japanese guide](guide-ja.md) and [edition IDs](editions.md). Game text, desktop, help and errors still need full localization.

For translation review, pass only original labels and context to a local tool. Verify safety terms and placeholders by hand. In particular, a change to the save by another client requires review. Do not turn that warning into a successful-save notification. No translation runtime is required by the app.

### Checking planned builds

For Gold, Silver, FireRed 1.1, LeafGreen 1.1, Ruby 1.2 and Sapphire 1.2,
read `planned_build.qualification` in guide JSON. A catalog query returns
`catalog_only`. An exact image can return `exact_rom_match`. Both keep
`save_access` and `authorizes_input` false. Follow `issue` and the pending
storage, observation, campaign and postgame checks. Use `next_check_ja`
for the Japanese instructions. To test identification and refusal, set
`POKEBRUTE_PLANNED_ROMS` to a private directory of copies named by
catalog ID with a `.rom` suffix, then run
`cargo test --locked --test guide planned_roms_match -- --ignored`.

Set `POKEBRUTE_BACKEND` to the trusted bridge and run
`cargo test --locked --test native_planned_boot -- --ignored` with that
same private directory. The test checks each exact image before passing
it to the bridge with blank in-memory storage. It requires three distinct
nonuniform video samples over 600 frames with no buttons held. It compares
each frame with a second cold boot, then restores the first core's frame
300 checkpoint and cartridge into the second core and compares the next
300 frames. It checks work RAM and cartridge bytes at the boundaries. No
playable adapter, input mapping, save validation or story progress is
established by that check.

A separate button sequence in that suite starts each game, replays
from a scratch checkpoint and compares the room, menus and save bytes.
A fresh core resumes using only the first save, moves twice and saves
again. In the Linux run, restarting from a sample during overwrite
(frame 1964 on GB or 2000 on GBA from restart) recovered the old room.
The completed second save recovered the moved position. Each one-byte
truncation was rejected. These checks cover one timing per build.

The [record checks](coverage-plan.md#reading-the-two-new-game-saves)
compare the moved trainer, play timer, empty party and empty boxes.
Gold and Silver restored the earlier position from the backup after the
primary checksum failed. Both clocks lost 71 seconds on the cold path.
Run with `--ignored --nocapture` to see the signed clock changes. The
four GBA builds kept all 14 sections of the earlier slot while writing
four or eight new sections. None of these tests enables a session.
Occupied storage, clock recovery and campaign play remain open.

The same private suite now continues through [starter battles](coverage-plan.md#playing-past-the-first-save)
and compares the occupied party after a fresh restart. For Red, Blue and
Yellow, install the trusted fixtures and use a separate temporary session
for each title. With the local bridge selected, run

```sh
cargo test --locked --test native_kanto_route
cargo test --locked --test native_kanto_route -- --ignored --test-threads=1
```

Public checks include malformed inventory, route selection and budget
refusals. The opt-in checks run the [new-game CLI](players-kanto.md#take-a-new-kanto-team-to-brock)
through Brock for each build and check an early frame stop across a boot.
Each route has one shared budget. The tests independently reopen copies
of all 16 published stages from SRAM alone. Red used 161,327 frames over
five saves, Blue 114,957 over five and Yellow 184,887 over six in the
Linux checks. These counts include cold verification. The routes are
specific to one starting point and one build. They can incur blackouts, spend money
and use healing stops on the disposable games. Never apply their loss
policy to a player's existing save.

Use the [revision inventory](editions.md#which-revision-do-i-have)
to check why a named edition is blocked. The optional
`reference_file_remains_unsupported` test accepts one private file via
`POKEBRUTE_REFERENCE_ROM` with its expected `POKEBRUTE_REFERENCE_ID`.
Only the verified comparisons are eligible for that test.

## Check a hunt budget on desktop

Open **Play**, pick a game and press Right for **Stats & activity**.
A ready session loads the same recorded allowances as
`library --session DIR --receipts allowances` in the background.
Left and Right move through checkpoint balances. Click **Previous**
or **Next** for the same actions. Refresh starts over at the first
checkpoint. Closing and reopening stats also rereads the list.

Read "charged" as reserved, including any slots lost to interruption.
An empty result means no shared budget has been recorded. A failed
read discards the previous display. Entries are snapshots. A running
worker may have reserved more since the last read. This screen cannot
start a batch or approve a charge.

## Reserve a batch on desktop

In Red, Blue, Yellow or Crystal, start at a supported pre-starter position.
Choose **Hand over**, **Find a starter** and **Shared limit**. Pick the
total number of attempts for this checkpoint. Select **Custom** under
**Attempts** to set a smaller batch. For example, ask for three attempts
with a shared limit of four and up to two background copies.

**Walk to preview** plays the approach in the current game, prepares
a new checkpoint and opens the ledger. The preview lists the target,
remaining slots, charge, worker ceiling and new balance. Cancel is the
initial choice. Use Right then A or Enter, or click **Reserve batch**.
B or Escape declines. The supervisor waits for an answer without
advancing the game. No attempt is charged until confirmation.
Switching windows resets the selection to Cancel. Return to the game,
release the pad, then make a fresh choice. A button held while dismissing
the preview stays out of manual play until you release it.

For a shared search, the desktop hashes the bytes it reads into the timing
list, including a newly written header. It compares that digest with the
worker preview before asking and confirming. Unix also checks the open
file against its directory entry. On Windows the writer prevents file
replacement. Leave session files alone while a worker owns the lock.

**Search more** needs a new confirmation. In the example only one attempt
and one worker fit the second batch. Stopping after confirmation never
refunds the charge. If the reply is lost, refresh **Stats & activity**
before choosing what to do next. After closing the game the same checkpoint
ID can be used by the [CLI or local server](#starter-search-allowances).
A new desktop walk creates a new checkpoint with a separate allowance.

Watch the dots for completed attempts. Shared batches disable extra sample
replays. Keeping a result and saving it in the parent requires a separate
**Keep it in my game** choice. To leave it recorded, set it aside instead.

For a private Linux run set `POKEBRUTE_PROGRAM` and `POKEBRUTE_BACKEND`
to the matching executable and bridge, then run both checks.

```sh
cargo test --locked --test native_worker_allowance -- --ignored
cargo test --locked --features desktop --bin brutemon shared_desktop_hunt_charges_each_confirmation_and_preserves_the_parent -- --ignored
```

## Watching a starter hunt

During an ordinary co-player hunt, directional presses change only the view.
Left shows the plot. Right shows samples. Up and Down change the wall
size. Release before pressing again. The estimated duration is time to
the attempt limit at the observed rate. A rare result may never appear.
Use the wheel or Page Up and Page Down for activity details. Stop stays
visible even with long diagnostics at 900 by 600.

If a running batch has no new result for 15 seconds, the hunt replaces
its estimate with the time since the last result and active worker count.
An update or another batch resets the timer. Silence alone never cancels
a search. Use Stop, **T**, or the top face button to take over from a
hunt or watch session. With one controller, release all buttons first
and hold Start and Select together for one second. A disconnect, another
pad or an input gap over 300 ms disarms the hold. A result prompt still
requires its own answer.

In **Achievements**, press the confirm button or Enter to switch between
English and Japanese descriptions. This changes the interface language
setting, independently of the edition being played. Test the filters,
the first and last entries and the return path at handheld width.

## Mid-task takeover

Pause stops further task requests even if a pad or keyboard event arrives
while an earlier request finishes. The supervisor checks the latest manual
input after blocking work. A worker may already have applied the last
command. The task retains the worker epoch and revision for handback and
discards late observations. Use Resume explicitly after a pause. A pending
Search more answer does not survive a takeover.

## Starter search allowances

For a long hunt in short sessions, take `report.base_checkpoint` from a
previous starter search. Budget **future batches** from that checkpoint.
The original run is outside the allowance. For example, request up to
20 attempts at a time with room for 100 overall.

```sh
brutemon starter-search --session DIR --checkpoint ID --target shiny --attempts 20 --allowance 100 --preview
brutemon starter-search --session DIR --checkpoint ID --target shiny --attempts 20 --allowance 100 --expect TOKEN
```

Review `target`, `batch`, `remaining_before` and `remaining_after` first.
A preview plays nothing. The preview checks that even ungrouped results and the final record fit the ledger cap. Split an oversized batch before approval. This cannot guarantee disk space. The first reservation fixes the allowance and
method in that session. Repeat the preview before each batch. The last
batch shrinks to fit. At zero the preview returns no usable token. A
new target or batch size requires a new preview. On Game Boy the checkpoint
fixes the starter. On LeafGreen repeat the same starter selection.
MCP uses `starter_search` with `checkpoint`, `allowance`, `attempts` and
either `preview: true` or `expect`. Keep the same server and engine.

The session writer reserves the full batch before worker launch. Quitting,
early success, errors and lost replies do not refund slots. Check a fresh
preview after interruption. Actual results remain in `report.ledger`.
Each batch skips previous timings, including previous hits. No save,
short wait, explicit delays or replay options are available.

To split one batch add `--workers 3 --share-allowance` on **both** calls.
MCP takes `workers: 3` and `share_allowance: true`. Use measured admission by
default or select fixed admission on both calls. Changing worker count or
admission invalidates a confirmation. Preview again after upgrading. Existing
balances carry over. The last batch may have fewer workers than requested.
Each dispatch consumes one slot even on a retry. In a returned charge,
`started` includes `unreported` dispatches without a corresponding attempt.
`unused` counts charged slots never started. Only recorded trials inform odds.

Read the last committed charges even while the writer is busy with
`brutemon starter-search --session DIR --checkpoint ID --allowance-status`
or call MCP `session` with `session` and `allowance_checkpoint`. Null remaining
means no reservation record, zero means spent. This snapshot issues no
token and does not check checkpoint playability. Always preview before play.

The same balance covers CLI, MCP and explicitly shared desktop batches at
this checkpoint. Other checkpoints, ordinary searches, copied sessions
and restored backups have no shared cap.
Never delete or restore an allowance file to retry a failed command.

Run `cargo test --locked --test mcp_pipe allowance -- --ignored --test-threads=1`
with private Red, Blue, Yellow, Crystal and LeafGreen fixtures and the
native bridge. Each splits twelve new trials among three fixed workers
then finishes with a single slot. Yellow also races two approvals and
kills the supervisor after charge publication to check the next preview.

Use `cargo test --locked --lib allowance_power_cuts` on Unix for
[interruption during a retry](save-safety.md#interrupted-goals-and-searches).
Run the [issue comparison](next-waves.md#detailed-checks) after triage.
The default documentation check stays offline.

## Follow the live world

Stream schema 2 adds the [Crystal clock](game-time.md) and separates a
verified map, team or badge mask from changing position, health or money
inside a pair. Game Boy reads use the current adapters. GBA reads retain
their wider identifiers. Both paths leave decision readers strict. The
display cache expires six seconds after a valid sample. Only a new
snapshot recovers from expiry or a failed update. With world streaming
enabled the MCP relay omits stderr diagnostics from progress.

Use `cargo test --locked --lib crystal_clock` for midnight, offset carry,
later weeks, invalid readings and unexpected changes. The private
`native_world_stream` tests include the paired local clock in Crystal and
check the other five builds leave it absent.

At normal desktop speed the first observed frame after a gap primes the
worker. Only the second can supply the two snapshots used for verification.
A missing expected pair clears the view. Deliberate gaps keep the last
published base. Cancelling a local MCP request also releases queued progress
writers without waiting for the terminal to start reading again.

For movement, HP and inventory use the [world stream](world-stream.md).
For saved goal history and charged attempts use the receipt commands
below. A session may have many live turns between two saved records.

```sh
cargo test --locked --lib world_state::
cargo test --locked --test native_world_stream -- --ignored --test-threads=1
```

The second command needs the six private fixtures and
`POKEBRUTE_BACKEND`. Compare matching inputs with and without an
observer. Verify the last frame, paired memory, state and save. Rewind
or transfer control and reject old updates. Exercise a reader that
stops consuming while the client shuts down. Check a real menu change
in each GB and GBC session. Treat unread GBA pockets as unknown.

The [episode advisor](world-stream.md#ask-for-coaching) is optional.
It uses a separate fresh turn at a verified stop. A scripted comparison
needs no service. A provider trial sends only the decision fields to
an explicitly approved local endpoint. The episode still follows the
selected starter and milestones. Use these private tests for isolation.

```sh
cargo test --locked --test native_episode_advice -- --ignored --test-threads=1
cargo test --locked --test native_shared_interrupt -- --ignored --test-threads=1
```

Verify the Route 29 proof with an active, closed and unread observer.
Cancel a Crystal batch after the debit, compare the surviving ledger with
the CLI, reject the old token and resume at the first available delay.
Restart a world stream before its closing packet and reject the old
suggestion even with the same menu and game frame.

MCP reserves a request ID and progress token until it finishes writing
the result. A token is a number or at most 128 UTF-8 bytes of text. No
queued notification or result can start after cancellation is observed.
The watchdog runs independently of heartbeat writes. A reader that
inherits an open pipe shares the remaining deadline for cleanup.

## Check progress during play

Keep the game open. Replace `DIR` with one session directory. Both commands
read published records without a writer lock, native bridge or model.

```sh
brutemon library --session DIR --receipts goal
brutemon library --session DIR --receipts allowances
```

MCP `session` in observe or play mode returns the same reports. Set
`receipts` to `goal` or `allowances`. For Japanese summaries add
`--language ja` or `"language":"ja"`.

* A goal report shows the last recorded party, its save revision, levels
  still needed and changes since the preceding entry for that job. A null
  `last` means no record. A friend may already have changed the party.
  Close play and read `party-goal --action status` for a fresh check.
* Allowances list up to 16 charged checkpoints in ID order. Use
  `--after ID` or `after` with the returned `next_after` for the next page.
  Charges include interrupted batches. Start a new scan at the beginning
  so earlier additions are visible.

These views issue no tokens. A directory with more than 4,096 entries
cannot be listed. A changing page, broken record or missing cursor fails
the read. Check the session and start a fresh read before acting.

## Large trial histories

Ledger hashing reads 64 KiB chunks. Loading keeps the outcome index and
one JSONL record. Very long individual records can still approach the
256 MiB cap. Appends check available space against that cap before writing.

Run the ignored `small_history`, `medium_history` and `large_history` tests
in `tests/ledger_stream.rs` in separate processes. In one Linux comparison
with test debug info disabled, 4,194,304 synthetic delays in 67,229,342
bytes used 84,796 KiB peak RSS versus 150,316 KiB previously. The digest,
best and next delays matched. Open time rose from 1.92 s to 2.18 s under
variable load. This measures ledger handling only.

## Practice from a saved game

Use [fastest-finish](finish-practice.md) on a closed session. It reads
the verified latest published revision or the clean import. If a writer
lock exists the read must acquire it in shared mode immediately. A
missing lock alongside a revision store, an unfinished publication or a
bad latest revision stops the read. No older revision is selected for
recovery. An unrevisioned checkpoint branch is ineligible even if its
starting bytes pass every checksum. The session storage contract assumes
a trusted local folder.

For the GBA checks, compare the two-bit bonus for each learned slot to
the [PP calculation](https://github.com/pret/pokeemerald/blob/master/src/pokemon.c#L4480-L4484).
The 354 numeric base values agree across [Emerald](https://github.com/pret/pokeemerald/blob/master/src/data/battle_moves.h),
[FireRed and LeafGreen](https://github.com/pret/pokefirered/blob/master/src/data/battle_moves.h)
and [historical move changes](https://github.com/PokeAPI/pokeapi/blob/master/data/v2/csv/move_changelog.csv)
applied to [move data](https://github.com/PokeAPI/pokeapi/blob/master/data/v2/csv/moves.csv).
An unknown name stays absent. Either egg indicator hides the member.
[Red and Blue](https://github.com/pret/pokered/blob/master/engine/items/item_effects.asm#L2350-L2378)
cap each bonus at seven.

Check the practice planner and its entry points separately.

```sh
cargo test --locked --lib fast_finish
cargo test --locked --test fastest_finish
cargo test --locked --test cli_discovery
cargo test --locked --test mcp_pipe
```

With trusted private games and saves installed, run
`cargo test --locked --test fastest_finish -- --ignored --test-threads=1`.
The separate `native_party_goal_survives_first_save_and_worker_exit`
test compares the CLI plan to MCP after a starter save. Inspect the
[practice checklist](finish-practice.md#what-to-look-for) before drawing
conclusions from a missing value or a finished save.

Private Linux checks compared the plan to fresh Continue observations
on the six playable builds. On two further published Crystal Hall saves,
the plan returned `finish_recorded`, all eight Johto badges and three
and four party members respectively. Neither result allowed input or
claimed an optimal route.

## Saved party goals

Close play. Choose **Level goal** beside **Play** in the library or run

```sh
brutemon party-goal --session DIR --action status
brutemon party-goal --session DIR --action start --level 15 --expect TOKEN
brutemon party-goal --session DIR --action pause --expect NEW_TOKEN
```

Use each response's new token. Save normally during manual play and close
the game. Read status again. Compare `last.observed` with `current` including
revision, hash, slots, species indices, eggs and levels. Use `resume` from
paused or `check` from active to score that save. Use `cancel` to retire
an unfinished goal. Start another after completion or cancellation.
Completion follows the party on that save, even after trades or deposits.
A blank game or eggs alone cannot complete it. No automatic play, model,
worker, checkpoint restore or controller change occurs. Unsaved progress
does not count. Close goal hides the controls without cancelling. Every goal response refreshes the game card. If a different revision arrives during that refresh, reopen Level goal.

To revise your target while keeping the same job, choose Change target
or use the token from the latest status. A paused goal stays paused.
Even if the party qualifies, check or resume to record completion.

```sh
brutemon party-goal --session DIR --action retarget --level 20 --expect TOKEN
brutemon party-goal --session DIR --action history --language ja
```

Choose **History** from the goal panel. From the first action, press Up twice
and confirm. Left goes to an earlier receipt and Right returns to a later
one. Back or confirm reloads the current goal with a fresh token. A change
from a second client while browsing will appear on return.

CLI and MCP history show up to ten receipts, newest first. Each records the party at
that handoff, the prior target and changes from the preceding receipt in
that job. It omits saves between handoffs. Use `--before N` with the
returned `next_before` until null. MCP accepts the same actions and
`before` field. History never supplies a mutation token. This version reads
older journals. After the first retarget, older clients that do not know
that action refuse the journal. The game save remains separate.

To compare options against the same status, add `--preview` to a change.

```sh
brutemon party-goal --session DIR --action start --level 15 --expect TOKEN --preview
brutemon party-goal --session DIR --action start --level 20 --expect TOKEN --preview
```

The MCP equivalent is `preview: true` on `party_goal`. Check `from_state`,
`proposed_state`, the saved revision and `progress` before choosing a target.
`remaining_receipts_after` counts journal capacity, not play time. A preview
can indicate completion without recording a win. It supplies no token and
reserves no space. Submit the chosen change without the flag using the same
status token. On stale refusal, review the new status before proceeding.
A lost reply to a real change calls for status or an identical retry.
A preview refuses a change that has already been recorded.

Before starting a goal, `progress` is null. Thereafter it counts eligible
members, eggs, members at target and the sum of levels still needed.
`pending_slots` lists the lowest levels first, breaking ties by slot.
`meets_now` scores the newest save independently of a historical win.
Read `slot_changes` before checking or resuming. Each entry compares the
previous receipt with the current save. Either side can be absent.
A new receipt resets this comparison. Matching slots do not prove identity.

Opening a journal checks each recorded request token against the canonical
history prefix and its observation. This detects inconsistent history even
with a refreshed outer digest. With the private Yellow fixture and
`POKEBRUTE_BACKEND` pointing to the built bridge, run
`cargo test --locked --test mcp_pipe native_goal_handback_after_play -- --ignored`
to exercise pause, one battle on a disposable copy, stale rejection and retry.
With private Yellow and LeafGreen fixtures, run
`cargo test --locked --test native_goal_interruption -- --ignored`.
It kills a disposable worker between commands, reopens the lock, compares
checkpoint replay and checks stale requests and unchanged save bytes.
This does not test a crash during publication.

On Unix, `cargo test --locked --lib party_goal_power_cuts` models cuts at
each recorded file operation for start, pause, retarget, resume, check and
cancel. It reopens each possible image, retries twice and checks that
exactly one new receipt survives. The test also omits file and directory
flushes individually to confirm the model can detect lost writes.
This is a filesystem simulation. Physical power loss and Windows directory
durability remain unverified.

With the five starter-search fixtures and bridge, run
`cargo test --locked --test mcp_pipe native_party_goal_survives_first_save_and_worker_exit -- --ignored`.
It starts with a blank cartridge on each disposable copy, pauses a level
goal, runs a separate four-attempt starter search and saves the best result
in game. It verifies a new member in slot one, stale rejection and a
deduplicated resume after the worker exits. Red and Blue then run one
bounded training task from the newly played save. Successful starter
acquisition does not establish uninterrupted campaign play.

The local `party_goal` tool takes the same fields without dashes. Status
takes the session writer lock too. Pending recovery and damaged GBA slots block scoring. Schema 1 binds the session, game, ROM,
receipts and current observation into a change token. It guards against
stale requests, not malicious rewriting by a local file owner. A retry
of the last request on unchanged data returns the same report. For a
lost reply, read status before deciding whether to send another request.
`party-goals.json` is replaced atomically using the session publisher.
The limit is 2 MiB and 1024 events per session. The last slot is reserved
for cancellation. Full journals remain readable. No automatic pruning.

Run `cargo test --locked --lib session::goals` for synthetic changes,
invalid transitions, duplicates and Unix write failure and link checks.
With the six private fixtures, run
`cargo test --locked --test mcp_pipe cross_client_party_goals -- --ignored`
for fresh and imported CLI and server handoffs. This checks saved data
and lock exclusion. It does not demonstrate manual play or worker recovery.

## Native library and agent access

Compare `brutemon mcp --access observe --catalog` with the live
`tools/list` reply. [Access modes](agent-accessibility.md#choose-access-before-launching-the-server)
are fixed at launch. Only the play server accepts a backend. Sessions
needing sibling copies must sit below the configured root. Run
`cargo test --locked --test mcp_pipe narrower_servers` to check hidden
calls and a Japanese guide request over real pipes.

In Appearance > Co-player, select a portrait for a short description. Brute flexes
a cracked mantle, Cragowl fans its wings, Ramjet vents pressure, Anvil
opens its shears, Dozer carries a hillside and Mob has two satellite
imps. The six original slots retain their order. Existing accessories
still load but may need moving. See the [profile format](../agent/skills/pokebrute/references/companion.md).

In Settings > Library use Left and Right to choose a folder action and confirm to activate it. In the game list, Start or C toggles search copies and tracks the selected directory while visible.

In Achievements use Left and Right to filter All, Open or Earned. The filtered cards fill one column at 760 by 480. Use Up, Down, Page Up, Page Down, Home or End to browse and Escape to return to the library. Opening Tools returns to the library so the listed actions refer to visible games.

Linux headless compositor check, 2026-12-29. The library rendered at 1280 by 840 and 800 by 560. Pointer selection of Iris dark changed the library and notebook. End, Page Up and Escape moved through the notebook and returned focus. On two private Crystal copies, the CLI and MCP returned identical 75 XP snapshots. All 132 file digests were unchanged after both reads and refused requests. C opened a separate replay audience window and Escape closed it while the operator stayed open. Audio was unavailable. Windows and macOS interactive checks remain outstanding.

Launch the desktop with `brutemon play`. With no explicit sessions folder or `POKEBRUTE_SESSIONS`, Windows uses `%LOCALAPPDATA%\pokebrute\sessions`, Linux uses `$XDG_DATA_HOME/pokebrute/sessions` (normally `~/.local/share/pokebrute/sessions`) and new macOS libraries use `~/Library/Application Support/PokéBrute/sessions`. Existing macOS XDG or default Linux-style libraries retain precedence. The empty launcher shows the active path. In Settings > Library, Use folder accepts an absolute path and can create one directory under an existing parent. The change applies to this launch. It never relocates a game or reconfigures an agent.

The [appearance pages](gallery.md#appearance) split geometry from color. The saved style is 0 for 16-bit, 1 for 8-bit or 2 for Modern. Old settings default to 16-bit with scenery. The three custom slots store four RGB values each. The gallery test exercises nested navigation, invalid drafts, applying a palette and switching away and back. A physical keyboard or equivalent text input is needed for hex values.

Settings > Play sets the goal and priority for this launch. Settings > Appearance previews a theme, co-player name, portrait and visibility. The launcher passes that profile into Hand over. Direct session launches read the saved profile. Reset co-player restores the Brute name, headset portrait and visibility while preserving the selected theme. Save appearance writes `preferences.json` under the user's config directory (`$XDG_CONFIG_HOME/pokebrute` or `~/.config/pokebrute`, `%LOCALAPPDATA%\pokebrute` or `~/Library/Application Support/PokéBrute`). Missing or invalid settings use System and show Brute. Earlier two-field preferences retain their theme and visibility.

A desktop build accepts `play --check-companion FILE` by itself for read-only JSON validation without a window or backend. `play --companion FILE` previews a [version 1 profile](../agent/skills/pokebrute/references/companion.md) in the launcher or a direct session. Save appearance embeds a copy in the settings file. The profile carries no actions or paths. Both switches are outside MCP.

Settings > Reactions previews 56 short performances on any of the six avatars. Each uses 24 frames on a 48 by 48 pixel grid at ten frames per second. With motion off, the preview holds a representative pose. The game also respects Reduced motion. The preview cannot send game input. Library checks, opening achievements, the task chooser, starter setup, controller changes and low HP on the first displayed party member, visible shiny team changes, level gains and a return to full party health can trigger reactions. The other poses are available to preview. A pose such as Trade or Hall of Fame does not establish game support or progress.

The Achievements view recomputes from the library snapshot on refresh. A qualifying published revision in a healthy, identified session can earn each milestone once across all copies. A prior import alone earns nothing. XP is cosmetic and follows available history. Brute can be hidden from the gear menu. System accepts late platform updates until the first manual override. Selecting System again restores the last observed preference for that window. Iris, Golden hour, Sea glass, Plum ink and Graphite coexist with the original palettes.

Use `brutemon library --notebook` or pass `{"notebook":true}` to the local MCP `library` tool. Both return schema 1, including stable entry IDs. Omitting the option retains the ordinary session listing. Existing path restrictions apply. No game worker, model or display is needed.

In replay, press C to toggle Brutémon Audience. Capture only that window. Game text remains visible. Check replay and manual labels, release held keys by changing focus, and close the audience with Escape. Inline clean capture has its own exit. Validate these behaviors with local recordings. Offscreen tests do not establish hardware capture support.

## What works now

Use the [game matrix](capabilities.md) for current coverage. The [challenge roadmap](../ROADMAP.md#challenge-runs) describes planned modes. For timing comparisons, distinguish emulator speed, search throughput and the frames spent on a chosen route. Report retries and discarded work alongside the winning run.

The Rust integration identifies the exact English Yellow ROM by SHA-256, checks the main save checksum and party structure, and creates a separate session directory from an imported save or, for a new game, from blank SRAM. A native mGBA worker boots that game from memory-backed copies, runs bounded per-frame input schedules with or without video conversion, returns real 160x144 RGBA frames, and exposes a known ROM byte for the integration check.

Runtime checkpoints capture the raw engine state and SRAM together as immutable, hash-verified artifacts bound to the session, ROM, and exact engine build. Restoring one advances the control epoch so actions planned before the restore are refused. A real-game test shows that a restored checkpoint replays byte-identical WRAM, HRAM, and frames in the same process and in a new worker process. Memory-assisted observation decodes location, player, party (species, level, HP, status, moves/PP, experience, exact DVs), battle participants, scene, and screen text from two consecutive side-effect-free WRAM/HRAM samples. Fields that disagree between samples or fail structural checks are reported as unknown. The experimental Slint window displays those frames and plays game audio through the default output device. It provides keyboard and gamepad input (the on-screen button controller was removed to give the game view the space), 1x/2x/4x speed, pause/resume, and explicit export. The worker resamples audio to the device rate with mGBA's blip_buf and drains it after every emulated frame. The window keeps about 100 ms buffered by adjusting its frame period by at most 0.5%. Underruns play silence, and faster speeds mute audio. Gamepads are polled with gilrs using a positional Nintendo layout: the east face button is A, the south face button is B, and the d-pad or left stick moves. If no audio device or gamepad backend is available, the game still plays.

Each session has an OS-level exclusive writer lock. The controller rejects stale epochs and input while paused. A five-second request watchdog terminates an unresponsive worker, and allows 60 seconds for a checkpoint and once the worker says it is publishing a save, so a slow disk does not end it partway; a failed worker leaves a stopped interface rather than enabling imaginary control. This is crash containment, not a filesystem sandbox or verified checkpoint recovery.

Save inspection covers the main checksum and party records, including exact DVs and derived HP. It does not validate all box records, flags, or game progress. The store publishes immutable revisions and separate export directories after flushing and reading back their contents. Reopen selects the latest valid revision. Recovery from damaged or unfinished newer publications starts paused and requires acknowledgment. Graceful close flushes current SRAM; failed preservation keeps the window open. Save inside the game first. See [save preservation](save-safety.md) for the storage contract and limits.

Starter search works headlessly for Red, Blue, Yellow, Crystal, and [LeafGreen](#leafgreen-starter-search), in parallel across isolated workers, and for the Game Boy games also from the desktop window, with a result the player keeps or sets aside. A Crystal shiny starter hunt has produced a verified shiny (see below). A local scripted co-player grinds and travels in Red, Blue, and Yellow, and plays a new Crystal game to the Day Care. A generated-ROM test, not a commercial session, checks that takeover does not wait on a delayed or late fake policy, that a shadow recommendation never becomes buttons, and that a higher progress score does not earn default control when handback is slower. Measured worker admission is shared by the command line and the desktop search. A Crystal wild grass hunt catches a match, saves, and seals a keep on the commercial ROM (see [sealed wild keep](#sealed-wild-keep)). Fishing, headbutt, and Odd Egg hunts run on the commercial ROM from saves the co-player played to itself (see [fishing, headbutt, and the Odd Egg](#fishing-headbutt-and-the-odd-egg)). Full progress equivalence, a local model that steers the game, other gifts, breeding, and the hunt scheduler are not implemented. Gamepad input has not been exercised with a physical controller, including input while the window is unfocused. The current UI owns one session. The planned hunt interface targets 1-16 simultaneous sessions, with higher counts subject to measured resource limits.

## First run and recovery

Source after v0.7.0. Start with a trusted local build. A successful
`doctor` command covers the core probe. A game's capabilities and the
player's current progress are separate questions.

```sh
brutemon doctor --json
brutemon help prepare
brutemon guide --game crystal-en-1.1 --goal campaign
brutemon guide --rom "$ROM" --goal hunt --json
```

Use `help COMMAND`, `COMMAND --help` or `COMMAND -h` alone. Extra words
on top-level help, version or a help request exit with code 2. The
command catalog checks all 32 entries in headless and desktop builds.
Headless play and replay help explains how to build the window.

### What doctor checked

`doctor` creates the session folder if needed and checks a temporary
file there. Its native test runs a generated ROM. It never imports a
commercial game, downloads a bridge or repairs a save. Use only a
trusted library for `--backend`. The original `ok` and `checks` remain.
Use `checks[].reason` and `next_step` for recovery. The `readiness`
entries cover core, desktop, cartridge and game. An untested window,
reader or title stays untested even when the process exits successfully.

| Symptom | Next check |
| --- | --- |
| Missing bridge | Follow the [build steps](#build-on-windows-macos-and-linux) or supply the local library. |
| Bridge exists but cannot load | Use `doctor --verbose` and check permissions, dependencies and architecture. |
| ABI mismatch | Rebuild the program and bridge from the same source. |
| Worker failed | Verify execution permissions and the matching trusted library. |
| Unwritable session storage | Set `POKEBRUTE_SESSIONS` to a writable private directory. |
| No gamepad or audio | Try the keyboard or continue without sound. |
| Unsupported game or goal | Check the [game matrix](capabilities.md) before preparing a session. |

### Check a game and goal

`guide` reads no save. Supply exactly one of `--game ID` for the adapter
catalog or `--rom FILE` to identify an actual ROM. Without a goal, read
the supported flag on **each** row. With a goal, a valid but unsupported
request prints a report and exits 1. Check `reason`, `known_ids`, the
matrix and the row's `next_step`. Malformed arguments are CLI errors.
An unknown build gets no game-specific suggestions. For an admitted game,
`campaign_next_check` describes missing campaign evidence independently of
the requested command.

The guide can also identify `gold-en`, `silver-en`, `firered-en-1.1`,
`leafgreen-en-1.1`, `ruby-en-1.2` and `sapphire-en-1.2`. Try
`brutemon guide --game silver-en --json` and expect exit 1. For compatibility,
`reason` stays `unknown_build` for builds without adapters. A recognized
target adds `planned_build.id` and `planned_build.next_check`. It has
`supported: false`, a null game ID and no goals. Only source `rom` means
the file was matched. Catalog lookups cannot verify a file. To repeat the
private negative controls set `POKEBRUTE_PLANNED_ROMS` to a private directory
with each raw image named by ID plus `.rom`, then run
`cargo test --locked --test guide planned_roms_match_only_exact_images_and_cannot_be_prepared -- --ignored`.

MCP `guide` accepts only an exact catalog `game` and optional `goal`.
Check the returned `supported` flag even on a successful tool call.
The tool accepts no paths, input commands or backend. It can describe
habitat support. Only the CLI can read a ROM for encounter evidence.

```sh
brutemon guide --game crystal-en-1.1 --goal odd-egg --json
brutemon guide --rom "$ROM" --goal habitat --dex 231 --map ROUTE_46
```

The [international Odd Egg weights](https://github.com/pret/pokecrystal/blob/96e5274b540c3b7f82be6622c18b6c419ea81f72/data/events/odd_eggs.asm#L5-L35)
give nominal rates of 14 in 100 for any shiny, 1 in 100 for a shiny
Pichu and 1 in 9 for shiny given Pichu. The [selector](https://github.com/pret/pokecrystal/blob/96e5274b540c3b7f82be6622c18b6c419ea81f72/engine/events/odd_egg.asm#L1-L41)
uses integer thresholds. `selector_words` counts possible input words,
without assuming uniformly distributed trials. The [gift script](https://github.com/pret/pokecrystal/blob/96e5274b540c3b7f82be6622c18b6c419ea81f72/maps/DayCare.asm#L8-L53)
shares the same source origin. These are three locators in one reference.
The evidence is inert and includes neither live eligibility nor a receipt.
Keep the unclaimed gift and a free party slot. Separate copies cannot
combine mutually exclusive gifts.

On the identified English Crystal 1.1 ROM, Route 46 has a level 2
Phanpy grass slot with weight 5 in 100 in the morning only. Compare the
[grass table](https://github.com/pret/pokecrystal/blob/cd787f948bdf0d9b3ecf63912e98511fe5c96d66/data/wild/johto_grass.asm#L1657-L1683).
Habitat rows describe base slots conditioned on an encounter or bite.
Check access, time, Repel and swarms before playing. Empty rows say
nothing about gifts, trades or other encounter methods.

### First-run evidence

On Linux, ten local debug-build trials per version measured time to
the correct campaign usage text, including process startup. At cb63678
`help campaign` returned the top page, requiring a second invocation
with `campaign --help` (median 18.2 ms total). The new desktop build
returned it on the first invocation (median 11.5 ms). These timings
exclude human reading time. Import alone correctly refused export.
The fresh route below produces an in-game save.

```sh
session=$(brutemon prepare --rom "$ROM" --sessions "$SESSIONS")
brutemon reach --session "$session" --until grass
brutemon export --session "$session" > export.json
copy=$(brutemon prepare --rom "$ROM" --save "$(jq -r .export export.json)" --sessions "$SESSIONS")
brutemon plan-prep --session "$copy" --saved --item POTION
```

With `POKEBRUTE_CRYSTAL_ROM` and `POKEBRUTE_BACKEND` set locally,
`cargo test --locked --test guide -- --ignored` checked the habitat,
a fresh Route 29 start, export, separate import and equivalent supply
reports after boot. The original ROM and exported save retained their
bytes. A separate `cargo test --locked --test native_odd_egg -- --ignored`
run reached Day Care at frame 363847 and observed a shiny Smoochum on
attempt five. One run cannot estimate a probability or prove other
games, revisions or routes. No model was involved.

## Build on Windows, macOS, and Linux

Use Rust/Cargo and CMake for shared implementation, builds, and tests. PowerShell helpers are optional Windows conveniences. Install a C/C++ toolchain, Git, CMake, Rust, and the [Slint desktop prerequisites](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_winit/) for the host. Debian and Ubuntu desktop builds need ALSA and udev development headers (`libasound2-dev` and `libudev-dev`) for audio and gamepads. On Arch Linux, `pacman -S cmake` is the package this tree needed; ALSA and udev headers are already present through `alsa-lib` and `systemd-libs`. Rust is pinned to 1.101.0 with rustfmt and Clippy. <!-- current:rust_toolchain --> The locally verified Windows native toolchain is Visual Studio 2022 Build Tools with Windows SDK and CMake 4.3.2.

On 2026-10-12 an Omarchy 4.0.4 laptop (Ryzen 7 7840U, Radeon 780M) configured the native bridge in 45 s, built it in 9 s, and finished `cargo build --locked --release --features desktop` in 9 min 31 s. `cargo fmt --all -- --check` was clean. Desktop tests passed with the private-fixture tests ignored, and the headless suite did the same. `brutemon doctor` is the install check that does not need a commercial ROM. Headless gameplay on Linux was verified on 2026-12-23: the private native fixture suite (23 tests across Crystal, Yellow, Blue, and Red) passed on Omarchy (Ryzen 7 7840U) with cartridge dumps read by `cart-dump`. The same day a release desktop build ran in a headless sway compositor (`WLR_BACKENDS=headless`), so the owner's screen was not used: it rendered Crystal's intro and title screen and, with keyboard input from `wtype` loaded a save and showed the shiny Cyndaquil in the team panel. The README's images leave the game out: they come from the ignored `render_panels_offscreen` test, which draws the window's screens from sample data with a plain game view into `.local/renders`. Audio was not checked. Pointer clicks sent through sway's seat commands did not reach the window's buttons, so Hand over and More were not exercised there. Pointer input through the virtual pointer protocol does work, and was used for the [start screen](#start-screen). See [GB Operator cartridge reader](#gb-operator-cartridge-reader) for the dump and the shiny round trip.

From the project root, on all three platforms:

```text
cmake -S native -B build/native -DCMAKE_BUILD_TYPE=Release
cmake --build build/native --config Release --parallel
cargo build --locked --release --features desktop
```

CMake fetches the pinned mGBA source unless supplied an existing clean checkout with `-DMGBA_SOURCE_DIR=PATH`. The fetch is a shallow checkout of that commit and is retried when the connection drops. The first build downloads source dependencies. Normal gameplay needs no network or model service. The bridge uses mGBA 0.11.0, commit `d93e4449b8b2ed334e70bd1eb629d3a4484851cb`, with only the GB core enabled. GBA, GUI frontends, scripting, and external optional engine dependencies are disabled.

| Host | Native bridge argument |
| --- | --- |
| Windows, Visual Studio generator | `build/native/Release/pokebrute_runtime.dll` |
| Linux | `build/native/libpokebrute_runtime.so` |
| macOS | `build/native/libpokebrute_runtime.dylib` |

The Rust binary is under `target/release/`, with `.exe` on Windows. For a headless build, omit `--features desktop`. The optional Windows `scripts/build.ps1` and `scripts/run-yellow.ps1` wrap these native/Cargo workflows. No application behavior or shared test depends on PowerShell.

Toolchain, crates, lockfile, actions, runner images, and pinned native sources are kept at their latest stable releases once verified. On 2026-09-24 that meant Rust 1.98.1, the latest pinned crates (Slint 1.18.1, cpal 0.18.2, gilrs 0.11.2, serde 1.0.229, serde_json 1.0.151, sha2 0.11.0, libloading 0.9.0), mGBA 0.10.5, and the ubuntu-26.04, macos-26, and windows-2025 runners. Rust 1.98 Clippy added `chunks_exact_to_as_chunks`; constant-size chunking now uses `as_chunks`. On 2026-12-16 the direct pins are Rust 1.100.1, Slint 1.19.1, cpal 0.18.2, gilrs 0.11.2, serde 1.0.230, serde_json 1.0.157, sha2 0.11.3, libloading 0.9.1, and libc 0.2.191. On 2026-12-23 libc is 0.2.192 and mGBA is 0.11.0. On 2026-12-25 Rust is 1.101.0, with 12 lockfile crates updated. The lockfile resolves owned_ttf_parser 0.25.3 through ab_glyph 0.2.33. serde 1.0.229 and owned_ttf_parser 0.25.1 were yanked, and cargo-deny rejects yanked crates. Configure checks out the pinned mGBA commit in-process, retries a dropped download, and rejects a checkout that is not that commit or is not clean. A restored native build tree from another work directory is deleted before configure.

## Commands and verification

```text
brutemon inspect --rom FILE --save FILE
brutemon library [--sessions DIRECTORY] [--notebook]
brutemon prepare --rom FILE [--save FILE] --sessions DIRECTORY
brutemon doctor [--json] [--verbose] [--backend LIBRARY]
brutemon guide (--game ID | --rom FILE) [--goal NAME] [--dex N] [--map NAME] [--json]
brutemon smoke --session DIRECTORY [--backend LIBRARY]
brutemon starter-search --session DIRECTORY [--backend LIBRARY] [--attempts N] [--target perfect|shiny|best|ATK,DEF,SPD,SPC|shiny:ATK,DEF,SPD,SPC|LeafGreen: shiny,NATURE,total:N] [--starter cyndaquil|totodile|chikorita|charmander|squirtle|bulbasaur] [--checkpoint ID [--delay N]] [--from-delay N | --another | --fresh] [--workers N [--admission measured|fixed]] [--save best]
brutemon grind --session DIRECTORY [--backend LIBRARY] --target-level N [--heal-below PERCENT] [--heal-at auto|home|center] [--wild fight|flee|catch] [--max-battles N] [--save]
brutemon travel --session DIRECTORY [--backend LIBRARY] --to viridian-city|center|route-1 [--wild fight|flee|catch] [--save] [--trace]
brutemon hunt --session DIRECTORY [--map NAME] [--backend LIBRARY] [--method grass|fish|headbutt|odd-egg] [--target perfect|shiny|perfect-dvs|species:N|item:N] [--frames N] [--catch [--ask-if-several]] [--checkpoint ID [--instead-of N]] [--wait N] [--from-revision N] [--workers N [--admission measured|fixed]] [--pass-shinies] [--fresh] [--trace]
brutemon hunt --session DIRECTORY --finds | --set-aside ID|hunt-ID [--backend LIBRARY]
brutemon reach --session DIRECTORY [--backend LIBRARY] [--starter cyndaquil|totodile|chikorita] [--until grass|poke-balls|old-rod|headbutt|day-care] [--gym-level N] [--heal-below PERCENT] [--checkpoint ID] [--trace]
brutemon play [--session DIRECTORY | --sessions DIRECTORY] [--backend LIBRARY] [--companion FILE]
brutemon play --check-companion FILE
brutemon export --session DIRECTORY [--revision N]
brutemon recover --session DIRECTORY [--acknowledge]
brutemon verify PROOF_DIR --rom FILE [--backend LIBRARY]
brutemon hunt-stats --report FILE
brutemon hunt-charts --reports LIST --out DIRECTORY
brutemon cart-info [--port DEVICE]
brutemon cart-dump --out DIRECTORY [--port DEVICE]
brutemon cart-verify --save FILE [--port DEVICE]
brutemon cart-write --save FILE --backup DIRECTORY [--confirm CODE] [--replace-progress] [--port DEVICE]
brutemon mcp [--access offline|observe|play] [--catalog] [--backend LIBRARY]
brutemon --version
```

Without `--backend`, the native bridge is found next to the executable, or in `build/native/Release` or `build/native` when running from `target/<profile>/`. Otherwise the command stops with the paths it searched. `inspect` reads files and emits JSON. Missing paths name the role and the file. `prepare` writes new session copies. `doctor` loads the bridge, boots a generated test ROM in a worker (no commercial game data), checks a frame hash and a WRAM byte, and reports the session directory. With the desktop feature it also names the default audio device and connected gamepads; a missing device or gamepad is a warning. `smoke` boots a child worker, exercises bounded title/menu input, verifies ROM/frame output, rejects stale/paused actions, and writes a checked export plus a PPM frame into that private session. It does not prove full gameplay or hardware compatibility. `play` requires the `desktop` Cargo feature and reopens the latest valid saved revision. `prepare` always creates a separate session; give it the private ROM/save paths you want to copy, or omit `--save` to start a new game from blank SRAM. `grind --save` is a flag. `hunt` continues one English Crystal 1.1 session already on the named map and prints each trial. Without `--catch` it does not save or seal; a match writes an engine checkpoint at the encounter and names it as `match_checkpoint`. A catch error or a failed worker stop is reported with the match, and the command still fails. With `--catch` a match is followed by balls from the bag, an in-game save, and a sealed keep. `reach` plays one English Crystal 1.1 session from a new game, or from the house, Elm's lab, New Bark Town, or Route 29, stops on land once grass is visible, and saves in the game. With `--until poke-balls` it first plays the Mystery Egg errand. It does not hunt and does not seal. `--trace` on either command writes each change of scene, place, battle, and text to standard error. `worker` is an internal child-process mode and is not an interactive entry point. `--version` prints the crate version, the git commit compiled into the binary, and the mGBA revision the bridge reports.

The default session directory is `$POKEBRUTE_SESSIONS`, or `$XDG_DATA_HOME/pokebrute/sessions` (`~/.local/share/pokebrute/sessions` when `XDG_DATA_HOME` is unset) on Linux, `~/Library/Application Support/PokéBrute/sessions` for new macOS libraries (existing XDG and Linux-style locations take precedence), or `%LOCALAPPDATA%\pokebrute\sessions` on Windows. `doctor` creates that directory when it checks that the location is writable.

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets --features desktop
cargo clippy --locked --all-targets --features desktop -- -D warnings
cargo test --locked --all-targets --no-default-features
cargo clippy --locked --all-targets --no-default-features -- -D warnings
```

The ordinary suite uses synthetic data, including one native worker test that boots a generated Game Boy image (`tests/native_probe.rs`). Build the native bridge before `cargo test`. Both feature sets are required when shared code changes. Real-game tests are deliberately separate:

```text
cargo test --locked --no-default-features --test private_fixtures -- --ignored
cargo test --locked --no-default-features --test native_recovery -- --ignored
cargo test --locked --no-default-features --test native_checkpoints -- --ignored
cargo test --locked --no-default-features --test native_gba -- --ignored
cargo test --release --locked --test native_leafgreen -- --ignored
cargo test --locked --release --no-default-features --test native_starter -- --ignored
cargo test --locked --release --no-default-features --test native_hunt -- --ignored
cargo test --locked --release --no-default-features --test native_finds -- --ignored
cargo test --locked --release --no-default-features --test native_journey -- --ignored
cargo test --locked --release --no-default-features --test native_roads -- --ignored --nocapture
cargo test --locked --release --no-default-features --test native_coplay -- --ignored
cargo test --locked --release --no-default-features --test native_cart_write -- --ignored
cargo test --locked --no-default-features --bin brutemon -- --ignored
cargo test --locked --release --no-default-features --test bench_throughput -- --ignored --nocapture
```

`native_gba` requires only `.local/fixtures/{leafgreen,emerald}/`, each with `NAME.gba` and `progress.sav`. `native_leafgreen` requires only `.local/fixtures/leafgreen/leafgreen.gba`: it starts from blank flash. The other portable Rust tests require user-owned `.local/fixtures/yellow/{yellow.gb,progress.sav,early.sav}`. `native_hunt`, `native_finds`, and `native_roads` require only `.local/fixtures/crystal/crystal.gbc`: they start from blank SRAM. `native_coplay` also needs `yellow/progress.sav`. The ignored test in the program itself needs it too, and a program built before (`POKEBRUTE_PROGRAM`, by default `target/release/brutemon`). `native_cart_write` (Linux and macOS) writes to a synthetic reader on a pseudo terminal, never to a device. `native_journey` and the `native_starter` grind test require only `.local/fixtures/yellow/yellow.gb` for the same reason. The native recovery test additionally requires the built bridge at the platform path above, or an explicit `POKEBRUTE_BACKEND` environment override. The storage test covers sixteen independent session directories, writer exclusion, latest-save reopen, exports, lock release, and unchanged fixtures. It does not run sixteen emulators or establish hunt throughput.

The native recovery test forces a publication failure, checks pause and stale-control rejection, verifies that failed shutdown keeps the worker usable, retries successfully, terminates/reopens a worker, corrupts a revision outside the main checksum, and verifies explicit recovery plus source protection. All modifications occur in a newly created temporary session. No physical cartridge or original library file is written.

The checkpoint test continues the progress save, compares observed party species, levels, and DVs with the save decoder, captures a checkpoint, replays an input schedule after restoring it in the same and a new worker, and requires identical memory and frames. It also checks stale-epoch and malformed-identifier refusal. A new-game test boots from blank SRAM and verifies that no revision or export is created from it.

A second native test starts sixteen owned emulator processes, advances them concurrently, terminates one, and verifies the remaining workers can continue, reject stale input, export, and reopen their own saves. This exercises process isolation on Windows. It does not establish sustained throughput, resource admission, distinct RNG attempts, or a parallel hunt scheduler.

Run `python3 scripts/check-docs.py` to check local Markdown links,
heading anchors, subcommands, quick start paths and filtered integration
test recipes. The Linux lint job runs it even for documentation changes.
It builds the relevant headless test harnesses and lists tests without
running the examples or requiring private games.

The [Verify workflow](../.github/workflows/verify.yml) first checks formatting and runs pinned cargo-deny 0.22.3 against [deny.toml](../deny.toml) for advisories, licenses, duplicate/banned crates, and sources. The binary runs with the job's installed toolchain on GitHub-hosted `ubuntu-latest`. It then builds the native bridge and runs synthetic tests (including the generated-ROM worker), Clippy with warnings denied, and desktop compilation/tests on GitHub-hosted `windows-2025`, `ubuntu-latest`, and `macos-latest` runners. Cargo outputs and the native bridge build are cached, and the Linux leg installs desktop prerequisites with `apt-get`. The native cache key includes the runner image, a hash of the work directory, and the bridge sources. A restored build tree whose recorded source or binary directory does not match the current directory is deleted before configure. A failed cache download is retried once, and an incomplete download is removed. CMake still verifies the pinned clean mGBA checkout. Runs are never cancelled, on pull requests or on main. The read-only [Freshness workflow](../.github/workflows/freshness.yml) runs `scripts/check-freshness.sh` weekly on GitHub-hosted `ubuntu-latest` and reports newer Rust, crate, lockfile, action, cargo-deny, gh, and mGBA releases as warnings. It never commits or opens pull requests; updates are made and verified as ordinary commits. Run the script locally (it needs curl, gh, and cargo) before dependency work. The workflow keeps a pinned gh 2.108.0 fallback for environments that do not already provide it. The workflow contains no private ROMs or paid model calls. Run `cargo deny check` locally before changing dependencies. Check its actual run result before claiming a target passed; compilation does not establish native GUI or game compatibility.

The [initial matrix run](https://github.com/pueo-labs/brutemon/actions/runs/35550168207) passed all three hosts at commit `9ab0141` on Windows 2022, Ubuntu 24.04, and macOS 15. Subsequent changes have their own workflow results; do not treat this receipt as validation of future commits. Current Verify runs on GitHub-hosted windows-2025, ubuntu-latest, and macos-latest runners.

Current Windows evidence includes nine passing unit/protocol tests, the separately passing private sixteen-session storage test, and a real native smoke run. An exported save was imported into a fresh session, booted again, and retained the checked party/DV values. Native UI automation verified that pause stopped frame advancement, resume restarted it, export produced a new save, and graceful close completed. The updated smoke verifies byte-identical saved revision/export reopen. The complete window was inspected at the laptop's 200% display scale. Original and fixture hashes remained unchanged.

Desktop audio, gamepad, and speed evidence from 2026-09-24 (Windows, release build, progress fixture):

- UI automation measured 59.3, 118.0, and 236.0 emulated frames per second at 1x, 2x, and 4x, then 59.0 after returning to 1x.
- The window opened a 48 kHz output stream and reported muting while fast. It closed gracefully with exit code 0.
- A native test measured 483,422 stereo frames for 600 emulated frames at 48 kHz, within 0.3% of nominal, with non-silent title music. Disabling audio stops capture.
- Two defects were found and fixed while building this. The first undrained implementation lost over 80% of samples. And the configuration isolation that stopped reading a user's mGBA configuration had left the master volume at 0, so the bridge now sets it explicitly.
- Screenshots must copy the presented window: `PrintWindow` captured partially updated software-rendered buffers, while the on-screen window was consistent.

Slint is pinned to 1.19.1. The `slint!` block sets edition 1.19, so `if` and `for` elements take the same size as other elements and a missing edition is not a warning. The pin still includes the 1.18.1 fix for a blank window at startup with winit and software rendering (slint-ui/slint#13500). Offscreen renders of the play, hand-over, search, and result panels on 2026-12-16 keep that structure. Glyph edges differ from 1.18.1 because 1.19 updates the text shaper. There are no `states` blocks, so the 1.19 default-size change for state-only geometry does not apply.

The full toolkit decision still needs keyboard/focus edge cases, screen-reader evaluation, complete save/progress round trips, declared performance budgets, packaging, and macOS/Linux gameplay runs. mGBA's build emits upstream MSVC warnings; they remain recorded integration work rather than application warnings being silently suppressed.

## Supported game builds

| Game | Identity | Implemented | Not yet |
| --- | --- | --- | --- |
| Pokemon Yellow (English) | SHA-256 `8cbaa499...` | Sessions, saves, checkpoints, observation, starter search, local co-play, desktop | Other versions |
| Pokemon Red and Blue (English, UE) | Red SHA-256 `5ca7ba01...` (pret `pokered.gbc`, SHA-1 `ea9bcae6...`); Blue SHA-256 `2a951313...` (pret `pokeblue.gbc`, SHA-1 `d7037c83...`) | Sessions, save validation, checkpoints, observation through the Yellow reader, starter search for Charmander, Squirtle, or Bulbasaur from a new game, the Route 1 co-player, export | Other versions, desktop rendered inspection |
| Pokemon Crystal 1.1 (USA, Europe Rev A) | SHA-256 `fdcc3c8c...` (pret `pokecrystal11.gbc`) | Sessions, save validation (check values, main checksum, party, Gen 2 shininess from DVs), checkpoints, deterministic clock, 32 KiB export, desktop manual play, memory-assisted observation (scene, map group and name, player, party with shininess, both battle sides, screen text, time of day, Repel steps, battle type, Bug-Catching Contest timer), ROM-backed map view and navigation, starter search and a shiny starter hunt in Elm's lab, and a played walk from a new game to a saved Route 29 tile with grass in view, a grass hunt on that save that flees wild battles or stops on a match and hands the battle back, the played Mystery Egg errand to the first five Poke Balls, an explicit catch on a match, and a sealed keep over two save revisions | Stationary gifts other than the starter and the Odd Egg, breeding, `grind` and `travel` co-play |
| Pokemon LeafGreen 1.0 and Emerald (English) | LeafGreen SHA-256 `78d310d5...` (pret `pokefirered`, SHA-1 `574fa542...`); Emerald SHA-256 `a9dec84d...` (pret `pokeemerald`, SHA-1 `f3ae0881...`) | Sessions, save validation (sectors, checksums, party with natures, IVs, and shininess), checkpoints, 128 KiB export, manual play without L and R; see [Game Boy Advance sessions](#game-boy-advance-sessions) | Observation, co-play, wild hunts, cartridge write, other versions; Emerald's starter. LeafGreen's [starter search](#leafgreen-starter-search) runs from the command line |

Games are identified only by exact ROM hash (`game::Game`); unknown builds are refused. Imported MBC3 saves may carry the 48-byte clock footer that emulators append. The session keeps the exact file as `source.sav` and works with the 32 KiB cartridge SRAM; exports never include the footer. An export receipt (schema 2) names the game, the cartridge byte length, and whether that footer was left on `source.sav`. Schema 1 receipts named the session and the save summary only. Only `cart-write` writes a file to a cartridge (see [GB Operator cartridge reader](#gb-operator-cartridge-reader)). The bridge pins every cartridge clock with mGBA's `RTC_FAKE_EPOCH`, starting at 2026-01-01T12:00:00Z and advancing with emulated frames. Host time is never read, so checkpoints replay identically. The in-game clock the player sets is stored in SRAM relative to this cartridge clock.

The private `native_checkpoints` Crystal test imports the Crystal save fixture (a pre-starter save with a clock footer) and keeps the exact file as the backup. It boots the game, captures a checkpoint, and replays the same schedule byte-identically in a new worker process. It exports a 32 KiB save that passes Crystal validation, and the original file is unchanged. `grind`, `travel`, and desktop co-play admit Red, Blue, and Yellow, whose Route 1 and Viridian maps are the same, and refuse Crystal; `starter-search` supports all four builds (see [Crystal starter search and shiny hunt](#crystal-starter-search-and-shiny-hunt)).

Crystal observation (`src/game/observe_crystal.rs`, observation schema 4) decodes the pinned `pokecrystal11.sym` addresses. The worker reply names the session's game (since protocol 4), and routines decode with that game's reader. The bridge reads WRAM bank 1 explicitly for `D000`-`DFFF`, so Game Boy Color bank switching cannot change the snapshot layout. Crystal scenes separate battle, outside-map (title, menus, and the save summary, from `wMapStatus`), running scripts, and the overworld. Text boxes, menus, and scripted movement are not yet separated. The same reader reports `wTimeOfDay` at `0xd269` and `wRepelEffect` at `0xdca1` when two frames agree. Morning, day, and night are 0, 1, and 2. Darkness (3) and any other value stay unknown, and they are not called night. The Repel byte is remaining steps, and zero is off. The same reader reports `wBattleType` at `0xd230`. Normal (0) is grass or surf. Fish is 4, roaming is 5, contest is 6, and tree (a headbutt) is 8. The other named Crystal types are grouped as other. Any other byte stays unknown. Surfing is not a separate value: `wPlayerState` at `0xd95d` is only a bare byte in the pinned WRAM comments, so grass and surf are not split. `wBugContestMinsRemaining` at `0xd46c` and `wBugContestSecsRemaining` at `0xd46d` say whether the contest timer still has time. Two frames agree when both say time remains or both say it does not. A ticking countdown that stays nonzero is still in the contest. Yellow leaves the time, Repel, battle type, and contest flag empty and does not record that as a failed read. Two optional fields are Crystal only and keep the schema at 4. `area` is the whole loaded map from `wOverworldMapBlocks`, in the map view's marks, with a six-step border where a connected map's edge shows. `bag` is the Balls pocket (`wNumBalls` at `0xd8d7`, item and quantity pairs) and the Key Items pocket (`wNumKeyItems` at `0xd8bc`). A pocket whose count, entries, and `0xff` terminator do not fit, or that changed between the two frames, leaves the bag unread. An unread bag is not an empty bag. Later optional fields in the same schema: `facing` is the way the player faces, from `wPlayerDirection`. In `area`, `~` marks water as the game's permission table classes it `T` marks a headbutt tree, and `c` marks a small tree that Cut removes, and none of them is walkable to the planner. `story` holds seven facts the roads decide from, read from `wEventFlags` at `0xda72` by pret's event numbers and from `wFarfetchdPosition`: the Mystery Egg given to Elm, the aide's egg taken, Kurt gone to the well, the well cleared, the Farfetch'd herded and where it stands, HM01 received, and TM02 received. A party member that the species list names as an Egg is read with `egg` true and the species that will hatch. Before that an Egg made the whole party unreadable.

The Crystal map view decodes collision the way the game does. Each visible step is a quadrant of a 4 by 4 tile block from `wOverworldMapBlocks`, which has a three-block border. The block's collision id comes from the tileset collision table in the ROM, at the bank and address held in WRAM. pret's `CollisionPermissionTable` then decides land, water, or wall, and long and tall grass are marked. Object structs mark NPCs, whose map coordinates carry an offset of 4. `WorkerDriver` reads the session's verified `game.gb` once for this; without it, the Crystal map view is reported unknown. The same `navigate_to` then walks Crystal maps. The native Crystal test walks from the save point in New Bark Town into Elm's lab, which triggers the professor's introduction.

Two navigation fixes came from Crystal and apply to both games. A tile is refused only after two consecutive attempts in the same direction fail from the same position, because the first press can merely turn the player. And a map change ends navigation whatever the scene, because entering a building can start a script at once. The native Crystal test continues the pre-starter save with the shared `continue_saved_game` routine. It observes New Bark Town (group 24), an empty party, and the player's name.

### Red and Blue

Red and Blue are two `Game` values with their own ROM hashes and one implementation: pret's work RAM symbols for the two are identical. The Blue adapter reuses Yellow's save checks, observer, tables, and route. Each reuse was checked against pret's published symbols (pokered and pokeyellow, `symbols` branches) and against the two ROMs:

- Save memory: all 29 SRAM symbols are at the same addresses in Yellow and Blue.
- Work RAM: of the labels both games share, every one from Yellow's `0xcf1a` up to the stack is exactly one byte higher in Blue (1,327 labels), and every one below it is at the same address. `observe::from_red_blue` moves Blue's bytes into Yellow's layout and the Yellow observer reads them unchanged. Red's symbols for work RAM are identical to Blue's.
- Tables: the move table and the type chart are byte-identical in the two ROMs. The base stat records differ in catch rate, sprite pointers, starting moves, and TM bits, never in the types or base stats that the observer and move policy use.
- Model: Blue is a Game Boy cartridge with Super Game Boy support, which mGBA would run as a Super Game Boy with a 256x224 border frame. The bridge sets `gb.model` and `sgb.model` to `CGB`, so Red and Blue run on a Game Boy Color, as Color-capable cartridges already do. Yellow and Crystal take mGBA's hybrid and Color branches and are unaffected.

`starter-search --starter charmander|squirtle|bulbasaur` plays a new game with Yellow's route to Oak's lab, stands below that ball (pret `OaksLab.asm`: x 6, 7, and 8 at y 3), presses A, and checkpoints the YES/NO prompt. An attempt's A is YES, as in Crystal; B declines the nickname. The default target is 15/15/15/15, and `shiny` targets find DVs that are shiny once traded to Gen 2.

Measured on 2026-12-23 with the owner's Blue cartridge dumped by `cart-dump` (its save, a finished game, was not used): from a new game, 24 Charmander attempts gave 24 distinct DV outcomes. For each starter a 16-attempt search with `--save best` saved in the game and exported a save that decodes as one level 5 Charmander (176), Squirtle (177), or Bulbasaur (153), and the Bulbasaur export reopened identically after a fresh boot (`smoke`). A Blue attempt costs about 430 frames, close to Crystal's 414 and far below Yellow's, whose Pikachu appears about 1,840 frames after the Poke Ball.

`grind` and `travel` admit Blue sessions, because Route 1, Viridian City, and its Pokemon Center are the same maps and the memory is read in Yellow's layout. On a Blue save made by a Squirtle search, `grind --target-level 7 --save` continued from Oak's lab, won two wild battles on Route 1, and saved at level 7, and `travel --to center` then walked to the Viridian Pokemon Center door.

Red was added from the owner's Red cartridge, dumped by `cart-dump` on 2026-12-23. On it, Charmander and Squirtle searches saved and exported level 5 Charmander (176) and Squirtle (177), and `grind --target-level 7 --save` won two wild battles on Route 1. The private tests `red_bulbasaur_search_saves_and_survives_a_fresh_boot` and `a_red_save_reads_as_red` cover Bulbasaur and the cartridge's save, which reads as the player on the S.S. Anne with every box read.

On Linux, run `scripts/check-private-desktop.sh` with the six private fixture pairs and an existing desktop build. Set `POKEBRUTE_BIN` and `POKEBRUTE_BACKEND` to override `target/native-preview/brutemon` and `build/native/libpokebrute_runtime.so`. The check needs Python 3, Sway, grim, wtype, Tesseract with English data and GNU coreutils. It prepares temporary sessions, runs inspect and native smoke, then uses a separate headless compositor to check Pause, Resume and Pause again by keyboard and OCR. It closes each window and compares the source file digests. On a fresh Crystal session it also starts Episode 1, checks that Down leaves the co-player in control and verifies explicit takeover with T. It tests controller labels at 1280 by 840. In an isolated library it navigates stats and level goals by keyboard and compares default refusal, start, pause, target change and resume against CLI history. Audio and episode completion are outside this check.

The private tests `blue_squirtle_search_saves_and_survives_a_fresh_boot` and `a_finished_blue_save_reads_as_blue` (in `tests/native_starter.rs`) need `.local/fixtures/blue/blue.gb` and `progress.sav`, a finished save; the Red tests need `.local/fixtures/red/red.gb` and `progress.sav`. On the owner's cartridge that save reads as the player at Indigo Plateau with six in the party, 39 held, and 46 owned; box 11 fails its stored checksum, as does that bank's whole-bank checksum, so it is reported unread.

## Yellow starter search

`starter-search` searches Pikachu DVs through ordinary gameplay under the memory-assisted policy. On a new-game session it drives the title, intro, and naming screens (choosing preset names), walks through Red's house and Pallet Town, lets Oak's scene play, and stops in Oak's lab facing the Poke Ball with an empty party. It publishes that point as the `before starter` checkpoint. Pass `--checkpoint ID` to reuse an existing one.

Attempt `n` restores the checkpoint, waits `n` frames, and advances the dialogue until Pikachu joins the party. It then reads the exact DVs from two agreeing memory samples. Each new best candidate is published as a checkpoint before the next attempt. The search stops at the attempt budget or when all four `--target` minimums are met. The JSON report lists every attempt, exact DVs or the failure reason, distinct and duplicate DV outcomes, the best candidate, frames, and elapsed time. Every attempt uses a distinct input schedule; equal DVs are reported as duplicate outcomes, not as proof of a repeated RNG sequence. `--save best` restores the best candidate, saves through the in-game start menu, exports the SRAM, and verifies that the export contains that Pikachu.

No game memory, RNG state, or stat is written. Routines are observation-driven with frame budgets (`src/routine.rs`); a stall returns an error instead of looping. The route and dialogue handling are specific to this English Yellow build.

Windows evidence from 2026-09-24:

- The `native_starter` test passes. From blank SRAM it reaches the lab. It completes 32 of 32 attempts, all with distinct outcomes. Replaying the best delay reproduces the same DVs. It saves and exports that candidate, then boots the saved revision in a new worker and continues the game with the identical Pikachu in Oak's lab.
- A release `starter-search --attempts 200 --save best` run completed 200 of 200 attempts with 200 distinct DV outcomes. The best was Attack 15, Defense 14, Speed 14, Special 13 (attempt 140). The run took 480,700 frames in 277 s, about 1,700 emulated frames per second or 1.4 s per attempt, and the verified export contained that Pikachu.
- Search workers now run headless (below). Parallel search across workers is not implemented.

### Headless search workers

`starter-search` spawns its worker with `--video off`. The bridge then creates the core without a video buffer, so mGBA selects its dummy renderer. The emulated LCD registers, VRAM, and OAM still run; only pixel drawing is skipped. A headless worker refuses `Step` and any `Run` that requests video. The checkpoint test restores a checkpoint captured by a video worker in a headless worker and requires byte-identical memory after the same input schedule.

An interleaved A/B benchmark (`bench_throughput`) measured raw emulation on 2026-09-24 on the Windows laptop, over three rounds of 72,000 frames each: 2,064 to 2,637 frames per second with video and 2,931 to 3,466 headless, about 25 to 50% faster. Results vary with host load and frequency scaling. Starter-search attempts add observation, restores, and new-best publication; see [attempt cost](#attempt-cost).

### Parallel starter search

`starter-search --workers N` runs attempts across up to `N` isolated headless workers (see [worker admission](#worker-admission)). The command first creates or reuses the pre-starter checkpoint in the given session, then creates a branch session from it for each worker it starts. Each branch holds a verified copy of the checkpoint, the parent session and checkpoint identity, and the starting SRAM hash. Each worker takes the next untried delay from a shared counter when it finishes an attempt, so a slow worker holds nothing up, and preserves its own best candidates in its branch. A target match stops the others after their current attempt. A worker whose attempts fail three times in a row, or that cannot preserve a candidate, stops alone and is listed in the report's `worker_failures`; it takes no further delays, so none is skipped. The report (schema 2) merges attempts by delay, gives the stop reason (target met, stopped by request, attempt budget exhausted, or every worker failed), and names the branch session that holds the best candidate. `--save best` saves and exports from that branch. When the target was not met, the search was not stopped by the user, and the ledger was written and found no repeated delay that came out differently, that branch is removed, `best.session` is empty, and `best.checkpoint` is the base checkpoint, from which `best.delay` replays the starter. While a parallel search runs, a progress line goes to stderr every five seconds, and until the first attempt ends it says how many frames a far first delay takes. The default is one worker.

The `native_starter` parallel test checks that four branch workers reproduce exactly the serial search's DVs for the same delays. It also checks recorded lineage, an unchanged parent manifest, refusal of a branch whose starting SRAM was altered, and early stop when a target is met.

Scaling on 2026-09-24 (Windows laptop, 16 logical CPUs, release build, one shared pre-starter checkpoint, 96 attempts per run, all outcomes distinct):

| Workers | Elapsed | Attempts per second | Emulated frames per second |
| --- | --- | --- | --- |
| 1 | 95.6 s | 1.00 | 2,360 |
| 2 | 64.7 s | 1.48 | 3,490 |
| 4 | 32.5 s | 2.95 | 6,942 |
| 8 | 26.6 s | 3.61 | 8,489 |
| 16 | 24.5 s | 3.92 | 9,213 |

These Yellow figures, with a user-selected count, predate worker admission and the attempt-cost changes below; throughput saturated near 8 workers. Graceful stop no longer fails when SRAM holds partial writes that are not a valid save: such SRAM has no progress to preserve, and export still refuses it. Previously this made a new game unclosable before its first save.

### Game Boy Advance sessions

English LeafGreen 1.0 and Emerald open in the same sessions, workers, and window as the Game Boy games, since 2026-12-23. Emerald is manual play only, and so is LeafGreen apart from its [starter search](#leafgreen-starter-search). No observation is decoded from their memory during play, so the co-player and hunts refuse them by name. The key mask is one byte, so L and R cannot be pressed.

- `src/game/platform.rs` holds each platform's sizes: a 240x160 frame, 131,072 bytes of flash, a 0x48000-byte memory snapshot (EWRAM, then IWRAM), and a 0x61000-byte engine state for the Game Boy Advance. A checkpoint is checked against the sizes of the platform its ROM identifies.
- `src/game/gen3.rs` reads the save. A save has two slots of 14 sectors. The slot read is the one the game would load, and every sector's id, signature, and checksum must hold; the counter is that of the slot's last good sector, as in the game. When the other slot was written and is damaged, the game may be going on from an older save, and `inspect`, the Library, and the start screen say so. Half a save is not progress: autosave, Stop, and Flush publish nothing until it is complete, and Export refuses. A party member's encrypted data is decrypted and its own checksum checked before the nature, IVs, or shininess are reported. The summary carries `gen3_party` in place of `party`.
- mGBA appends a 16-byte clock footer to an Emerald save. It is accepted on import, stays on `source.sav`, and is never exported. The emulated clock starts from 2026-01-01 each time a session opens, so berries and daily events in an Emerald save whose clock is later may stand still.
- The engine runs without a BIOS file, on its built-in calls. Its idle-loop detection changes emulated state, so it is off.
- A restored run has the same work memory and flash as the run it came from. Its raw engine state may differ in audio bookkeeping bytes, so tests compare memory and flash, not states.

Evidence on Linux: `tests/native_gba.rs` boots the owner's LeafGreen and Emerald saves from copies, continues them, replays a checkpoint in the same worker and in a new one with equal memory, saves through the in-game menu, and gets one published revision. The 131,072-byte export holds the same party, leaves the other slot byte-identical, and is continued and saved again after a fresh boot. A new game on erased flash publishes nothing. The desktop window rendered both games in a headless compositor at 1280x800, and key presses took LeafGreen from its title to the Continue menu; a longer session in the window, audio, and a gamepad are unchecked. No Game Boy Advance save has been written to a cartridge, and Windows and macOS are unchecked.

On 2026-12-24 an independent review found that sound ran at half speed, because these games raise their output rate after the window has asked for audio, and that an export in the middle of a save was published as a revision. Both are fixed and tested on both games: 600 frames give 482,188 samples where 482,190 are due, and of 180 exports made during each save, every one was a whole save or was refused, with one revision at the end. Sound was measured, not listened to.

ABI 6 did not change the Game Boy. From the same input, Yellow, Crystal, Red, and Blue give byte-identical engine states, SRAM, memory, pixels, and audio on ABI 5 and ABI 6. Checkpoints made through ABI 5 on mGBA 0.11.0 open in ABI 6, and the starter attempts replayed from them (Crystal, Blue, Yellow) gave the same DVs. A program and a bridge with different ABI versions refuse each other, and the error names both.

### Engine upgrade to mGBA 0.11.0

mGBA 0.11.0 was published on 2026-12-23 and adopted the same day. Evidence on Linux (Ryzen 7 7840U):

- The bridge now compiles with exactly the engine's own build definitions. mGBA 0.11 gives `struct mCore` optional members, and a bridge built without the same definitions read a function pointer at the wrong offset and crashed.
- The generated probe ROM gives the same frame hash as on 0.10.5.
- From the same save and 7,200 frames of the same input, WRAM and HRAM are byte-identical on both engines for Crystal, Yellow, and Blue. In interleaved runs on a busy machine, headless emulation was 1.28x (Crystal), 1.52x (Yellow), and 1.39x (Blue) as fast, by thread CPU time, mostly because the core no longer synthesizes audio through blip_buf.
- The whole private fixture suite passes, including every road from a blank cartridge.

A checkpoint still opens only in the exact engine build that made it, so a checkpoint or a recorded search result from 0.10.5 is refused by name. Saves, revisions, and exports are cartridge data and are not affected. To finish an older recorded result, build the commit before this change.

### Nothing found is lost

An audit on 2026-12-23 reproduced these losses on the commercial ROMs, or found them by reading the code. Each is fixed, and so are the gaps an independent review then found in the first fixes. All have a regression test except these: the two starter-search report errors, the interrupted cartridge write, and opening a session on a slow disk. The slow automatic save is tested at the protocol and was replayed by hand:

- A Red, Blue, or Yellow save made before the first Pokemon was not published, and nothing said so. An empty party is now a valid save, as in Crystal.
- `hunt --catch` that ran out of balls, or could not start, lost the match and exited with status 0. Every match is now kept as a checkpoint before a ball is thrown, a match that is not sealed exits with an error, and `--checkpoint ID` opens the encounter again. The report's `next` field holds the whole command. A match is now also a [find with a state](#wild-hunts-with-several-workers).
- The default target, `perfect`, ran from every shiny below Attack 15. Any shiny now stops the hunt with `other shiny` and is kept as a checkpoint. It is not caught, because the catch was asked for the target. `--pass-shinies` runs from it. A shiny is also kept when the hunt would have stopped for another reason: a roaming Pokemon, a contest, a battle type or swarm that was not read. The report's `open` field starts the window at the encounter with `play --checkpoint ID`. An opponent whose DVs were not read is not kept. This covers the hunt; the scripted roads and the grind do not check for a shiny yet.
- Each trial names the species, the DVs, and whether it was shiny.
- An automatic save on a disk that took 1.8 s to flush was cut off by the five-second watchdog. The worker now says that it is publishing first (protocol 6), and that same replay publishes its save. The first request to a worker also gets the longer limit, because the session is opened then.
- A revision whose directory flush failed after its rename stopped every later save in that session. The next save now flushes that revision, counts it, and follows it with its own. Anything else under that name is left untouched, and the save is refused with an error.
- A worker that died used up delays it had not played. Another worker now takes them. A delay that ends a second worker is recorded as failed, so one bad delay cannot end the search.
- A starter search whose final save or export failed printed no report. It is now printed with `export_error`, and with `stop_error` when its worker did not stop cleanly.
- After an interrupted cartridge write, the next one said the cartridge had progress since. It now names the interrupted write and the backup to restore.

### LeafGreen starter search

`starter-search --session DIR --starter charmander|squirtle|bulbasaur` plays a new LeafGreen game (a session prepared without a save) from the command line, since 2026-12-23. It only presses buttons and reads memory. The game rolls every starter.

- **Route.** `src/search/leafgreen.rs` plays the title, Oak's introduction, the naming screens, the house, and the walk to the lab, takes the chosen ball, answers YES, and stops at the last text box before the starter is made (the one ending in "energetic"). `src/game/leafgreen.rs` reads what each step waits for from work memory: the map and position, who has control, text and menus, the party, and the save's progress. The save blocks move, so their pointers are followed on every read. A step that does not happen in time is an error that says what was seen.
- **An attempt.** At that box, one frame more than the last attempt, B is pressed and the party is read: personality, IVs, nature, and shininess, from a record whose checksum must hold. An attempt runs about 6 frames.
- **Targets.** `shiny` (the default), a nature such as `timid`, `total:N` for the least the six IVs add up to, several of them with commas (`shiny,timid`, `total:150,modest`), or `best` for the highest IV total in the budget. A shiny is about 1 in 8,192 and a shiny of one nature about 1 in 204,800. `perfect` is refused: six IVs of 31 are about 1 in 716 million. `total:186` with a nature other than Modest, Timid, Calm, or Docile is refused because this game's generator never makes one; the ignored unit test `six_perfect_ivs_have_four_natures` counts that over every state. No state table ships, and no search uses the generator to choose a wait.
- **A new game for each worker.** The next wait is the next step of one random sequence, so workers that share a checkpoint have to share out its waits, and each then idles through the waits of all the others. Instead a delay's number is `game * 32768 + wait`. Game G stays G frames longer on the first naming screen, which gives the trainer other ids and the generator another place, and a worker takes a whole game at a time. The checkpoint the delays count from is that naming screen, and `--checkpoint ID --delay N` plays game and wait again.
- **Counting.** The trainer id and secret id are part of an outcome: the same personality and IVs for another trainer is another starter, since shininess depends on both. Each ledger line names the trainer. If a new game gives ids an earlier game had, the search passes over it, spends no attempt on it, and reports `repeated_games`. The 5,000,000-delay limit reaches 153 games, and played one by one they had 153 different trainers, so this is a safeguard. One ledger file holds one naming checkpoint and one starter. Its `first_shiny` is empty, because several games are played side by side and delay order is not the order of play.
- **Keeping one.** `--save best` finishes the scene, saves through the game's own menu, reads the starter out of the exported 131,072 bytes, then switches a new worker on with that save, continues it, and reads the same species, personality, IVs, and trainer from the party. Each new best is checkpointed before the next attempt, so a stop or a failed save leaves it to be saved later with the command the note prints. If the game was saved and only the export failed, that command is `export`. A cold boot that fails after a finished save and export is reported on its own, in `cold_boot_error`. A session that already holds a save is refused, also when its newest save is damaged and the game would go on from the older one.
- **Proofs.** They work as for the Game Boy games, with `found.starter` in place of `found.dvs` and schema version 2. Game Boy proofs stay at version 1, and older proofs, ledgers, and reports still read.

Not built: this search in the desktop window, `hunt-stats` and `hunt-charts` for its reports (they read DVs and refuse), Emerald, and FireRed. Not checked: Windows, macOS, a real console, and a cartridge.

Evidence on 2026-12-23 (Linux, release build, `tests/native_leafgreen.rs`, a machine with 16 logical processors shared with other work):

- Each of the three starters was searched for 40 attempts, saved, continued after a cold boot in the same session and in a new one made from the export, and its proof verified from power-on (10,331 to 10,399 frames). A proof with one IV changed failed.
- Four workers made 1,732 attempts with four trainers, all different. The Timid starter with an IV total of 155 that they found came out the same in a new worker from its delay alone.
- A search stopped by Ctrl-C printed its report, and its best was saved later by the printed command, with no conflict in the ledger.
- Throughput of 5,000 attempts a worker, with a game for each worker against one game whose waits are shared:

| Workers | Own game, attempts per second | Shared waits, attempts per second | Frames an attempt, own and shared |
| --- | --- | --- | --- |
| 1 | 224 | 225 | 6.2 and 6.2 |
| 4 | 800 | 528 | 6.2 and 9.2 |
| 8 | 989 | 544 | 6.2 and 13.2 |

- One real shiny hunt, `--starter squirtle --target shiny --workers 8 --save best`: a shiny Bold Squirtle (IVs 27/4/15/21/30/14 in the order HP, Attack, Defense, Special Attack, Special Defense, Speed) after 24,284 attempts, all different, in 31.9 s, and 35.7 s with the save and the cold boot. That is three times the average of 8,192 attempts. Eight workers were admitted. The one-minute load average was 3.1 before the hunt and 4.7 after it. The summary screen after a cold boot showed the shiny star, the nature, and the trainer id that the report named.
- The same command on 2026-12-24, with this build's bridge and a one-minute load average of 10 to 11 from other work, was given one worker: a second one raised the measured rate too little. That was the retired rule, which measured the single worker once and never again; see [worker admission](#worker-admission). It kept a shiny Quiet Squirtle after 17,944 attempts, all different, in 109.8 s, and 115 s with the save and the cold boot. Its proof verified from power-on. One worker alternating between the old and the new bridge made 146 and 156 attempts per second at that load, so the bridge was not the reason. The throughput table was measured on 2026-12-23 at a load of 3 to 10 before each run.

### The hunt ledger

The engine is deterministic, so a second run from the same save used to replay the first and report its attempts as new. `src/ledger.rs` keeps what was really played in the session, in `ledger/KEY.jsonl`, so that a run goes on where the last one stopped and a replay is counted as a replay.

- **One start, one file.** KEY is a hash of the ROM, the engine string, the bridge ABI and the bridge file, the SRAM at the start, the engine state at the start (for searches that count delays from a checkpoint), the method and its map, and a schedule version that is raised when the code would press different buttons. The key is also the first line of the file. Another start gets another file, and a file whose key differs is refused, never merged. A rebuilt bridge is another start.
- **What a line holds.** A run of consecutive starter delays with four hexadecimal digits of DVs each (in LeafGreen sixteen, for the personality and IVs, with the trainer's ids), one wild encounter with the frame it was judged at, one Odd Egg with its delay, or why a run ended with its new and repeated counts. The file is only appended to. Workers batch in memory, and about once a second one of them writes and syncs for all. A crash loses about the last second or two, which costs a replay. A line that cannot be read is counted in `damaged_lines` and skipped.
- **Resuming.** `starter-search` starts at the first delay nobody has played and passes over later ones that were. When an earlier run already met the target on the way to another, or holds a better starter than a `--target best` run finds, that delay is played again and is the result. `--another` leaves that one out and goes on after everything already played. Once a starter is saved in the session itself, the session has no new game left, and the note says to prepare another one. `--from-delay N` plays from N and `--fresh` from 0, and both count what was played before as repeated. `hunt --method odd-egg` resumes its delays the same way. A wild hunt is not resumed: it walks from the save every time, after a longer wait than any earlier hunt from that save, so it meets other Pokemon; `--wait N` plays an old wait again, and its report says which trials were repeats. A hunt opened with `--checkpoint` keeps no ledger, because its encounter is in one already.
- **Reports.** `ledger` in the report holds `new`, `repeated`, `conflicts`, `next_delay`, and `cumulative`: every distinct attempt from that start, with its shinies, the best so far, and how many attempts, in delay order, the first shiny took. `hunt-stats` and `hunt-charts` count luck over those distinct attempts. `conflicts` above 0 means a replay came out differently, and the report says that its counts cannot be trusted.
- **Ctrl-C.** On Linux and macOS the first Ctrl-C (or SIGTERM) of a starter search stops the workers after their current attempts, and the report is printed. A second one quits at once, unless it comes within a second of the first: `timeout` signals a program and then its whole group. A stop also ends a long wait for a far delay, within about a second, and the way to a new LeafGreen game's first delay. Workers ignore Ctrl-C themselves and end when the command that owns them does. On Windows Ctrl-C still ends the command at once, and the ledger keeps the attempts. A wild hunt with several workers stops the same way, once no encounter is half read. One with a single worker prints no report; its finished trials are in the ledger.

The ledger holds outcomes that were played. Nothing predicts one from it. The desktop window's search does not read or write it yet.

Evidence on 2026-12-23 (Linux, release build, English Crystal 1.1, `tests/native_ledger.rs`): a three-worker search was stopped by Ctrl-C to its process group, started again and killed with SIGKILL, then resumed; every delay it shares with one uninterrupted run had the same DVs, with no conflict. A 6,000-frame Route 29 hunt met 5 Pokemon, a second one reported the same 5 as repeated and 0 new, and a 12,000-frame one repeated those 5 and went on. A ledger of 4,900,000 synthetic delays was 21 MB and added 0.3 s to a run.

### Proofs of a find

`src/proof.rs` records every button from power-on until a hunted Pokemon was read, so that anyone with the same ROM and engine can play it again. `starter-search --save best` writes a proof when it saves its best, and `hunt` writes one when it matches or stops at another shiny; with `--catch` it runs on through the in-game save. The report names it in `proof`, or says why there is none in `proof_error`, which never fails the hunt.

- **Files.** `proofs/proof-ID/` in the searched session holds `proof.json` and `start.sav`, the save the console was switched on with. `proof.json` holds the hashes of the ROM and that save, the engine string, bridge ABI and bridge file hash, the console model, the clock epoch, every input as `KEYS:FRAMES` pairs, the frame the Pokemon was read at with its species, DVs, and a hash of memory there, and, when it was saved, the hashes of memory and SRAM at the last frame. A proof starts at power-on because an engine checkpoint could be edited to hold anything.
- **Recording.** `Recorder` wraps a worker's driver. Going back to a checkpoint or a mark goes back in the inputs too, so discarded attempts are not in the proof. After a failed run it records nothing until a known point is restored. `routes/CHECKPOINT/` keeps the way from power-on to a search's base and to a hunt's match, so `--checkpoint` runs can be proven later. Checkpoints made before this exist without a route, and finds from them have no proof.
- **`brutemon verify PROOF_DIR --rom FILE`** plays it in its own process, with no session, and compares everything above. It also decodes the final save's party. It fails when the starting save's party already held the Pokemon, and when the starting save is neither blank nor readable: a game can load a backup copy that is not read here. It exits 0 when all of it matches, 1 when anything differs, and 3 when the engine string, bridge ABI, or clock differs: that proof cannot be checked here, which is not a failure. Another build of the same engine is played, and the result says so. The hunt itself does not verify its proof.

What a verified proof shows: these inputs, on this ROM and engine, from this starting save, give this Pokemon. What it does not show: where the starting save came from, that a person or a real console played it, how many attempts were made, or that the Pokemon is legitimate or allowed anywhere. `method` is a label and is not checked. A changed proof can still verify when the change does not matter, such as a text box dismissed a frame earlier: its statement is then also true.

`start.sav` is a whole save and can hold the player's name and everything else in it, so look before sharing a proof. Proofs stay in the session; nothing sends them anywhere.

Evidence on 2026-12-23 (Linux, release build, `tests/native_proof.rs` and `tests/native_hunt.rs`): starters found and saved in Crystal (by three workers), Yellow, Red, and Blue verified from power-on, 9,195 to 14,589 frames and 6 to 8 KB each. So did a Route 29 Pidgey at the match alone, the same one caught by a later command from its checkpoint, one caught and saved in one run, and a kept Odd Egg. Pressing the button that rolls the Crystal starter one frame earlier failed both memory checks, and changed DVs, another starting save, and another ROM failed too. The Windows and macOS builds have not been tried, nor has a proof made on one machine and checked on another.

### Worker admission

A wild worker holding a find can be waiting for the scheduler to finish
before it can report a failed write. Once every seat has started and only
writers and resting workers remain, end the measurement and wake the
resting workers. The scheduler cannot measure throughput while nobody
can play. The original worker still reports where the find was preserved.

With more than one worker, admission is measured by default (`src/search/admission.rs`). The search starts one worker and, after that worker's first attempt, measures throughput for at least 1 s and 20 attempts per running worker (at most 30 s). It then starts as many more as are running and measures again: 1, 2, 4, 8, and so on, never past the requested count, the CPU limit, or the memory room. Admission continues while the second worker adds at least half of the first one's throughput, and while each worker of a larger group adds at least a fifth of the average before the group joined. The machine is shared, so a rate measured some seconds ago is not a fair baseline. When a window falls short, the newest group rests after its current attempts and the search is measured without it and then with it, one after the other, for at least 2 s each. If it still adds less, it rests again and is compared again later: after 10 s, then after twice as long each time, up to 2 minutes. It is compared sooner, though never before 2 s that double as well, when the workers that kept running become more than a quarter faster or slower, which means other work came or went. In the Game Boy games a worker that wakes has to wait through every delay the others took, and that takes CPU from them, the more the longer it rested. A group that would bring such a search to more than half the CPU limit is therefore compared again only once the others have become at least half as fast again, which means other work ended. A group that adds enough then stays, and admission goes on from there. So a burst of other work costs a search some seconds and not its workers. The count before a group that is resting at the end is reported as supported for that search on that host. A resting worker keeps its place and its memory. A wait is sent 120 frames at a time, because a worker that does not answer within 5 s is ended: at 3,600 frames that happened to a worker that shared one CPU with eight busy processes. Memory is read every second meanwhile, and when it falls below the budget the resting workers are retired. Admission also stops at the requested count and at one fewer worker than the host's logical CPUs, so the foreground session keeps a CPU. After each measurement it reads host memory. The newest worker's resident size is the cost of another worker. Admission holds when available memory is below twice that size, leaving one worker of that size for the foreground session. The command line and the desktop search pass the same reader. The report's `admission` section records the mode, requested and admitted counts, the reason, the CPU limit, each measured step, and, when the read succeeds, the available bytes and that resident size. `--admission fixed` starts exactly the requested count and does not apply the memory budget, for benchmarks and tests. If the host does not report memory, the CPU and throughput limits still apply and those two fields stay empty.

On 2026-12-23 on the Linux laptop, 60,000 Crystal attempts per run, runs interleaved with other work on the machine (load 10 to 19), in attempts per second over the whole run, ramp included:

| Admission | Runs | Workers kept |
| --- | --- | --- |
| Measured, one worker at a time (before) | 1,207, 1,161, 1,392 | 3, 3, 6 |
| Measured, doubling (now) | 1,773, 1,763, 1,305 | 4, 4, 13 |
| Fixed 12 | 2,022, 1,714, 2,317 | 12 |

In the slowest of these admission stopped with "a worker failed during startup"; the cause was not recorded, and eight later runs of 30,000 attempts had no such failure. A worker that started and found no delay left was also counted as failed then. It no longer is.

On 2026-12-24 the rule that retired a group for good was compared with the one that lets it rest, on the same laptop with other work on it. The runs alternated, 60,000 Crystal attempts with up to 12 workers and 16,000 LeafGreen attempts with up to 8. "Burst" is 16 busy processes for 9 s, started while the second worker joined. Seconds for the whole search:

| Search | Retired (before) | Rests (now) |
| --- | --- | --- |
| Crystal, no burst, 8 pairs | 37 to 86, median 46; kept 1 worker once and 2 once | 37 to 69, median 43; kept 4 or 8 |
| Crystal, burst, 5 pairs | 95, 92, 170, 285, 154; kept 1 each time | 36, 35, 60, 128, 173; kept 8, and 4 in the last |
| LeafGreen, burst, 3 pairs | 77, 138, 82; kept 1, 1, 4 | 39, 81, 72; kept 8 |
| LeafGreen, burst that missed the first measurement, 4 pairs | 33, 58, 148, 159; kept 8 | 37, 62, 152, 175; kept 8 |
| LeafGreen, no burst, 3 pairs | 32, 51, 60; kept 8 | 39, 50, 53; kept 8 |

In the four Crystal pairs without a burst where the machine was quiet and both kept 4 workers, the old rule took 38.9 s on average and the new one 41.6 s: the extra comparison costs a few seconds once. In the last Crystal burst pair the machine was 8% busy before the old run and 95% before the new one, which also lost a worker to the 5 s limit; waits were sent 3,600 frames at a time then. All Crystal burst pairs but the 285 s one, and most LeafGreen pairs, ran on earlier versions of the new rule, which also woke Game Boy workers on a timer. That cost a Crystal search on a full machine more than it gained, so it was dropped.

On 2026-09-24 a measured Crystal search, still adding one worker at a time (8,000 attempts, up to 16 requested, CPU limit 15 on the 16-thread laptop) admitted workers at 5.7, 11.0, 15.0, 20.4, 23.1, 26.2, 28.9, 31.1, and 33.2 attempts per second for 1 to 9 workers. A tenth added 0.3 and was retired (it would rest now), leaving 9. Afterwards, sustained throughput fell to about 27.6 attempts per second (25.6 overall including the ramp), probably from the laptop's sustained power limits. Admission does not measure again once the requested count or a budget is reached; only a group that rests is measured again. All 8,000 attempts completed with no worker failures.

A headless worker used about 13 MB on the Windows laptop on 2026-09-24. That figure is a past measurement, not a limit; admission uses the resident size it reads for the newest worker. Delays are handed out as workers finish, so retiring a worker skips none. In LeafGreen, where a worker takes a whole game, the rest of the game of a worker that ends goes to another one, once for each game, so that a game that cannot be played ends two workers at most. Unit tests cover admission on a stand-in machine with a clock of its own (a quiet machine, bursts, a machine that is full, memory that runs short during a rest, workers that fail), resting, retirement after repeated failures without consuming delays, cursor restarts, and best-candidate ranking with a scripted stand-in emulator. The native parallel test runs measured admission with up to three Yellow workers and checks that every delay is attempted once with the serial DVs.

### Attempt cost

A game rolls the starter's DVs a few frames after one particular button press, near the end of the dialogue. Everything before that press is the same in every attempt, so a search plays it once. `approach_roll` in `src/search.rs` finds the press on the running game: it plays the dialogue once to count the presses, then steps back from the end and tries eight waits at each point. The first point where at least four of the eight give different starters, with the party still empty, is where the `before starter` checkpoint is made. No address or timing is assumed, and a dialogue where waiting changes nothing is refused. From there an attempt waits its delay, presses B through the last text, and stops within 2 frames of the starter appearing. A checkpoint made at the prompt by an earlier version still works: the search tests whether B alone gives a starter, and presses A first if it does not.

A delay now counts frames from that later point, so delay 100 is a different starter than it was before this change. A result receipt names its own base checkpoint, so earlier finds still open.

Measured on 2026-12-23 on the Linux laptop (16 logical CPUs), Crystal, release build, `--admission fixed`, before and after interleaved, with other work on the machine (load 20 to 25). Counts are attempts per second:

| Workers | From the prompt | From the last press | Frames per attempt |
| --- | --- | --- | --- |
| 1 | 7.6 | 390 | 403, now 5 |
| 4 | 26.6 | 1,041 | 405, now 8 |
| 8 | 41.9 | 1,531 | 409, now 12 |
| 12 | 59.4 | 1,542 | 413, now 16 |

With one worker Blue went from 11.8 to 182 attempts per second and Yellow from 2.1 to 218. In both games an attempt is now about 21 frames, because the party shows the starter about 18 frames after the roll. Frames per attempt grow with the workers because each one still waits through the delays the others take; that is now most of the cost past 8 workers. Handing out runs of 16 neighbors was tried and does not change it: every worker crosses the whole range either way.

The same dice are rolled. In one hunt 71,373 Crystal attempts gave 43,575 distinct starters, where fair dice give about 43,480. Changing where an attempt stops looking left all 6,000 compared starters (2,000 per game) the same. Whole hunts on that machine, from a prepared session to a saved and exported starter with the default `perfect` target: Crystal 15/10/8/10/10 shiny (Attack, Defense, HP, Speed, Special) in 65 s after 71,373 attempts, Blue 15 in everything in 27 s after 17,575, and Yellow 15 in everything in 7.5 s after a lucky 125.

The rest of this section describes the earlier design, which searched from the prompt. The mark and the learned observation point still work this way.

Each worker keeps a transient mark: the pre-starter state advanced to its latest delay, held in worker memory through the `Mark` and `Rewind` commands (protocol 5). A mark is not a checkpoint. It is never written to disk, and it ends with the worker. The next attempt rewinds to the mark and idles only the gap to its own delay; a smaller delay starts again from the base checkpoint. With the shared delay counter, the gap is about the worker count.

After the decision press, the dialogue runs in bulk up to one press before the point where earlier attempts first saw the starter, then one observed press per request. The first attempt observes every press to learn that point. Observation points never change the inputs, so they cannot change an outcome; a unit test with a scripted driver checks that planned and learning runs send identical per-frame input.

Measured on 2026-09-24 (Windows laptop, Crystal at Elm's prompt, one base checkpoint):

| Run | Before | After |
| --- | --- | --- |
| 1 worker, 200 attempts | 4.23 attempts per second, 612 frames each | 5.68 attempts per second, 403 frames each |
| 8 workers, 3,000 attempts | 13.16 attempts per second, 1,017 frames each | 32.2 attempts per second, 410 frames each |

Crystal scaling with these changes (960 attempts per run, 953 distinct outcomes, no failures; every delay gave the same DVs in all six runs):

| Workers | Elapsed | Attempts per second | Emulated frames per second |
| --- | --- | --- | --- |
| 1 | 172.9 s | 5.55 | 2,238 |
| 2 | 82.5 s | 11.63 | 4,698 |
| 4 | 43.1 s | 22.3 | 9,051 |
| 8 | 27.4 s | 35.0 | 14,346 |
| 12 | 22.2 s | 43.3 | 17,932 |
| 16 | 20.8 s | 46.2 | 19,301 |

Scaling is nearly linear to 4 workers. Past 12, each added worker contributes about a fifth of an average worker's share. Short runs include each worker's startup.

All 3,200 delays gave the same DVs before and after. The replaced design restored delay-ladder checkpoints published every 1,000 frames, so attempts idled 500 frames on average and overshot the starter by up to 16 presses. Restoring a checkpoint costs about 0.7 ms, and a 16-frame press request about 6 ms, nearly all emulation. The starter appears about 400 frames after YES in Crystal and 1,840 frames after the Poke Ball in Yellow, which was the floor for an attempt until the search moved to the last press.

### Crystal starter search and shiny hunt

`starter-search` also accepts Crystal 1.1 sessions. A new game leaves the bedroom, lets Mom finish on the ground floor, and walks out to Elm's lab. A save already in New Bark Town or the lab continues from there. The introduction plays, then the route steps below the chosen Poke Ball (`--starter cyndaquil|totodile|chikorita`, default Cyndaquil) and stops at the "take this Pokemon?" YES/NO prompt with an empty party. The search then moves up to the last press before the roll (see [attempt cost](#attempt-cost)), still with an empty party, and makes the `before starter` checkpoint there. The route uses the shared routines and the ROM-backed Crystal map view.

On 2026-12-17 a release build ran `starter-search --attempts 1 --admission fixed` on a blank-SRAM English Crystal 1.1 session. The attempt recorded a level 5 Cyndaquil with Attack 9, Defense 3, Speed 4, and Special 11. The pre-starter engine checkpoint does not contain those DVs. The attempt checkpoint's saved state does, with species 155. `--save best` was not used, and the cartridge SRAM still has no save check values. A scripted driver checks the stairs, Mom, the front door, and the step into the lab. That driver is not the commercial-ROM run. This result is the gift starter, not a wild encounter.

`reach` continues past that prompt. With an empty party it takes the chosen starter (default Cyndaquil), lets Elm finish, accepts the aide's Potion, leaves the lab, and walks west out of New Bark Town. On Route 29 it steps along land and stops when grass is in the map view, then saves through the start menu. A scripted check covers that choice: grass in view stops the walk, and otherwise the next step is left onto land, or up or down onto land when the west tile is blocked. That check is not the commercial-ROM run. On 2026-12-17 a release build ran `reach --starter cyndaquil` on that same blank-SRAM session. It saved on Route 29 at (57, 8) with grass visible. The published revision passes Crystal's check values and main checksum and holds one level 5 Cyndaquil, Attack 9, Defense 3, Speed 4, Special 11, not shiny. The session's new-game `working.sav` stayed blank; the save is that revision. This is a saved position beside grass, not a wild encounter and not the two-revision seal.

The search presses A once for the decision (the Poke Ball in Yellow, YES in Crystal) and advances all later text with B. B declines the nickname prompt; mashing A had opened the naming screen and named the hunted starter "AAAAAAAAAA". A and B close text on the same frame, and a replay with B reproduced the hunted DVs exactly.

`brutemon hunt-stats --report FILE` analyzes a saved starter-search report: speed, every shiny, luck against the 1 in 8,192 and 1 in 65,536 odds, a chi-square per DV, repeated combinations against fair dice, and equal rolls at neighboring delays, up to 64 delays apart (`near_repeats`), and at multiples of 4,096 (`clock_repeats`), where the game's clock is back at the same point. The z score takes the attempts as independent, which one save's are not. `first_shiny_attempt`, `first_strongest_attempt`, and the `attempt` of each find count from 1, as the ledger does (until 2026-12-25 they counted from 0, with the same odds). The `index` and `delay` inside a report still count from 0, so older reports read the same. [How Brutémon hunts a shiny](shiny-hunting.md) explains the method and the odds, with measured hunts.

The default target is `perfect`, the best starter the game can give, and the search runs until it is found, through as many as 5,000,000 delays, unless `--attempts` sets a smaller budget. At 1 in 65,536 odds 5,000,000 independent rolls miss a combination with a chance of about e^-76. The waits of one save are not independent, so a target still unmet there may be one that this save does not give, and another save may. A hunt that misses its target saves nothing but still prints its report, with the best DVs and the command that replays and saves them. A later run goes on after the delays earlier ones played (see [the hunt ledger](#the-hunt-ledger)); `--from-delay N` names the first delay instead. In Crystal, perfect is the best shiny, 15/10/10/10; in Yellow, which has no shinies, it is 15 in all four DVs. `--target best` keeps the old behavior: the best candidate within the budget, 64 attempts by default. The desktop window's goals follow the same order: the perfect starter first and selected, then any shiny (Crystal), then the best within the budget, with the largest budget selected. `--target shiny` stops at the first candidate that meets the Gen 2 rule: Defense, Speed, and Special DVs of 10 and an Attack DV with bit 1 set, one in 8,192 combinations. Shininess ranks first, then the DV total. `--target shiny:ATK,DEF,SPD,SPC` also requires those minimums: the rule fixes Defense, Speed, and Special at 10, so the strongest shiny is `shiny:15,10,10,10` (Attack 15, HP 8), one in 65,536 combinations, and a shiny target above 10 in those three is refused because it can never be met. A perfect 15/15/15/15 spread is never shiny. In Yellow a shiny target means Pikachu DVs that are shiny once traded to Gold, Silver, or Crystal through the Time Capsule, which keeps DVs as they are; Yellow itself shows no shinies, and the output says so in a `note`. Crystal outcomes keep changing far past Yellow's attempt range; each worker advances from its previous delay instead of waiting the whole delay (see [attempt cost](#attempt-cost)). `--checkpoint ID --delay N` replays one attempt, for example a hunt report's best, and `--save best` then saves and exports it. Reports name the searched game; reports made before this fix said `yellow-en-canonical` for Crystal.

Evidence on 2026-09-24 (Windows laptop, release build):

- A hunt with 8 workers found a shiny Cyndaquil at delay 16,090, with DVs 10/10/10/10. It completed 16,023 attempts with 14,115 distinct DV outcomes, 1,908 duplicates, and no failures in 1,105 s. That is 16.3 million emulated frames, about 14.5 attempts per second across the workers. A single hit after 16,023 attempts is ordinary variance for one in 8,192, not a measured rate.
- Replaying delay 16,090 with `--delay` from the parent session's pre-starter checkpoint reproduced the same DVs in a new process, both with the delay ladder the hunt used and with the in-memory marks that replaced it. `--save best` saved in game; the verified export holds a shiny level 5 Cyndaquil named CYNDAQUIL.
- The `native_starter` Crystal test routes to Totodile, runs 12 attempts with more than six distinct outcomes, and repeats one ladder delay after another rung was built and used in between; both give the same DVs. It saves in game and verifies the export's DVs and shininess and the default nickname. The shiny test imports the hunted save into a fresh session, boots it, and observes the shiny Cyndaquil, with its name, in Elm's lab.
- A one-off frame-by-frame experiment (not a kept test) found that restoring a rung replays identical memory regardless of what the worker ran before.

This is one method with a commercial-ROM result: a gift starter with a checkpoint before generation. The pre-starter save is a private fixture. Wild grass has a step machine in `src/hunt.rs`. On 2026-12-17 a release `hunt --map ROUTE_29 --frames 20000` on the saved Route 29 session counted 17 flees, every one on Route 29, with no failed reads, and stopped because the frame budget ended. The first was morning at (53, 13). The screen on that battle was a level 2 Sentret, and the battle struct before the player was sent out had Attack 15, Defense 7, Speed 10, and Special 7, which is not shiny. The other 16 were during the day. Repel was off on every trial. The session still has the one save revision from `reach`. This is not a sealed keep. On 2026-12-17 a release `hunt --map ROUTE_29 --target species:161 --frames 8000` on that same session stopped on the first battle. The trial was a keep: morning at (53, 13), species 161 (Sentret), Attack 15, Defense 7, Speed 10, Special 7, held item 0. That spread is not shiny. The report named `save_revision` 1, the reach save, and `sealed` stayed false. No later revision was written, and `working.sav` stayed blank. The match leaves the wild battle open. A seal still needs a newer in-game save after that battle ends. `play` admits the call only for English Crystal 1.1, and it stops before any button when the observation's game id is anything else. It walks toward visible grass on the named map, waits through a short redraw when the map view is blank, and waits out a Crystal script that is still moving. A location that changed between the two sampled frames is waited out, up to eight times: a step can commit its tile on one of those frames, and that unread place is not another map. A place that still has no location stops as unreadable. A stable reading of a different map stops as wrong map. A battle scene whose monster record is not ready is waited out, up to forty times. Crystal reports the battle mode before the player is sent out, and the wild text still waits on a button, so that text is dismissed with B. Until the lead is copied into the battle struct, the party lead stands in for the player side, and the opponent is read as soon as its own record passes the checks. A record that never passes the species, level, and HP checks stops as unreadable. After a flee, the fade leaves the map engine. That is waited out, up to twenty times. If the named map does not return, the hunt stops as outside map. A scene that changed between the two sampled frames is waited out, up to eight times. A scene that stays unknown stops as unreadable. A text box that is waiting for a button is dismissed with B. A YES/NO prompt stops the hunt. In a wild battle it reads the opponent once. A match, an unreadable field, a trainer, a faint, or text that says the player cannot escape presses nothing in the battle menu. A flee is counted only after RUN is confirmed and the battle ends. A perfect 15/15/15/15 spread is fled when the target is shiny. The stop `match` is the decision to hand the encounter back. It is not the sealed keep, which still needs the newer save revision. Each counted trial names the map, the coordinates, the morning, day, or night, the Repel count, the battle type, and whether the contest timer was running. When the species is on pret's flee list, the trial also names how readily it leaves: some species sometimes flee, some often flee, and Raikou and Entei always flee. Suicune is not on that list. The name is not a catch and it is not a sealed keep. A species target stops as unreadable unless the map is named, the time was read, the battle type is normal, and the contest timer is off. A shiny target still uses the DV rule when the time was not read, and the trial says the time was unknown. Repel is the remaining step count. Zero is off. A missing read is not treated as off. When the count is above zero, the odds line says wild Pokemon below the level of the first conscious party Pokemon do not appear. The caller does not pass a Repel flag. The odds line is the counter on the last wild battle, and each trial keeps its own count. A fish, headbutt, roaming, contest, or other named battle type stops the grass hunt before a button when a battle is up or a script is running, and it does not become a grass trial. On the overworld, with no battle, a leftover battle type does not block the next step. A failed encounter check in the game writes that byte back to normal. A contest timer that still has time stops before the next step. If the battle type or the contest timer was not read, a DV match is handed back and any other reading stops as unreadable. Nothing is pressed in either case. A normal battle type is also how surf starts, so the adapter reads how the player is moving from `wPlayerState` (`travel`: on foot, bike, or surf). The game itself decides water from the tile under the player (`CheckOnWater`), and the player state stands in for that here, since only a surfing player can be on a water tile. A surfing player stops the grass hunt as `surfing` before any step, and so does a battle met on water, because the game then uses the water table. A player whose state was not read is waited out up to eight times and then stops as unreadable. Each trial names `travel`, `grass_swarm`, and `rate_music`. `grass_swarm` is true when the Dunsparce or Yanma swarm flag in `wSwarmFlags` is set and its stored map is the current map, which is when the game replaces that map's grass table (pret `_SwarmWildmonCheck`). A species target stops as unreadable when the swarm was not read. `rate_music` is `doubled` for Pokemon March and the Ruins of Alph signal, `halved` for Pokemon Lullaby, and `normal` otherwise (pret `ApplyMusicEffectOnEncounterRate`). In Crystal the radio changes only the chance of a battle per step. It does not replace a species slot, which corrects the wording of [issue 90](https://github.com/pueo-labs/brutemon/issues/90). Each trial also has an `outcome`: `matched`, `fled_by_us` once RUN was confirmed and the battle ended, `fled_by_pokemon` when the game's own text said the wild Pokemon fled or that Teleport, Roar, or Whirlwind ended the battle, `fainted` when the wild Pokemon's HP reached zero, and `unreadable`. A trial finishes only when the battle scene is read as gone: two frames that disagree in the middle of a battle are waited out, and that Pokemon is not judged twice. A Pokemon that leaves on its own is one counted reading and the hunt goes on. A battle that ends with neither our RUN nor that text stops the hunt as battle ended and is not counted. A wild Pokemon that faints is one counted reading and the hunt stops as battle ended, because the hunt never attacks. A scripted driver covers these reads. On 2026-12-18 the private `native_hunt` run on the commercial ROM read on foot, no swarm, and normal music on every Route 29 trial, with each outcome named. A surfing player, an active swarm, and the radio have synthetic tests only: reaching them needs a save further into the game. `brutemon hunt --session DIRECTORY --map NAME` continues a Crystal session that is already on that map, walks visible grass, and prints the trial log. A match stops before another button. The command names that published revision as `save_revision`. A shiny that is not the target stops the hunt too (see [nothing found is lost](#nothing-found-is-lost)). Without `--catch` it does not save, so it does not seal the two revisions. The catch and the seal are described under [sealed wild keep](#sealed-wild-keep). Box storage and eggs are not implemented. Fishing, headbutt, and the Odd Egg are described under [fishing, headbutt, and the Odd Egg](#fishing-headbutt-and-the-odd-egg). Stationary gifts are not built. English Red, Blue, Yellow, and Crystal 1.1 are the admitted games. Gold, Silver, and the five Game Boy Advance games are the later queue, each as its own adapter.

### Fishing, headbutt, and the Odd Egg

`hunt --method fish|headbutt|odd-egg` names three more methods (`hunt::Method`). Their tables are in `src/game/method_tables.rs`, generated from pret/pokecrystal at commit `96e5274b540c3b7f82be6622c18b6c419ea81f72` (`data/wild/fish.asm`, `data/wild/treemons.asm`, `data/wild/treemon_maps.asm`, `data/maps/maps.asm`, `data/events/odd_eggs.asm`), and `src/game/methods.rs` reads them. Each method has its own odds line and its own trial fields, and a battle from another table stops the hunt before a button instead of becoming its trial.

Fishing does not walk. The save must already be on the named map with the player facing water and a rod registered on SELECT, which is where `reach --until old-rod` stops. The tile in front is read from the map before every cast: the adapter reads the way the player faces from `wPlayerDirection` and marks water in `area` from the game's own permission table, the same class `FishFunction` checks. Land, a person, or an item in front stops as `not facing water`, and an unread place, facing, or map stops as `facing not read`, with no button pressed. The rod is read from `wRegisteredItem` before every cast. An unread value stops as `rod not read`, and anything that is not the Old, Good, or Super Rod stops as `no rod on select`, with no button pressed. A surfing player stops as `surfing`, because the game refuses a rod then. A cast is SELECT. "Not even a nibble!" is one miss and is dismissed. "Oh! A bite!" is dismissed only when the battle type already reads fishing, which the game writes before that line (`FishFunction.TryFish`): another type stops as `not a fishing bite` and an unread one as `unreadable`. The battle that follows must carry the fishing battle type too. The words that end the hunt's own battle, "Got away safely!" and the wild Pokemon's flee, are dismissed only between that battle and the next cast. Any other waiting text stops as `unexpected text` and stays on screen, any question stops as `prompt`, and three casts with neither text nor a battle stop as `nothing happened`. The report has `tries` and `misses`. A press counts as a try only once the game answers it with the method's own text or a battle. When the frame budget ends in the middle of a cast, that cast is in `tries` and is neither a miss nor a trial, so `tries` can be one more than the two together. Each trial names the rod, the fish swarm, and `can_roll`: the bite table for that map's fish group, that rod, and day or night. A bite is 128 in 256 for every group and rod. The Qwilfish swarm swaps Route 32's group only while the daily flag is set (`GetFishGroupIndex`), read from `wDailyFlags1` and `wFishingSwarmFlag`. A species target is unreadable unless the rod, the time, and the swarm were read.

Headbutt does not walk either. The party must be read and hold a Pokemon that knows Headbutt, or the hunt stops as `party not read` or `no headbutt` before any button. An Egg's moves do not count, as in the game's own check. The tile in front must be a headbutt tree (`COLL_HEADBUTT_TREE`, marked `T` in `area`), or the hunt stops as `not facing a tree`. A try is A at the tree. The hunt dismisses "A POKeMON could be in this tree.", answers YES only to "Want to HEADBUTT it?", and counts "Nope. Nothing..." as a miss. That last line waits for a button without the arrow, so it is dismissed by its words. Each trial names the map's tree set with its common and rare tables. Which of the two a tree uses, and whether it gives a battle 1, 5, or 8 times in 10, comes from the tree's position and the trainer ID. That score is worked out for the tree the player faces (`methods::tree_score`, after pret `GetTreeScore`): the faced tile's coordinates plus four give `(x * y + x + y) / 5 mod 10`, the trainer ID mod 10 is taken away, and a difference of 0 is the rare tree, 1 to 4 a good one, and 5 to 9 a bad one. A headbutt trial names `tree_score`, `battles_in_ten`, and the `table` the tree uses, and says the score was not read when the place, the facing, or the trainer ID was not. The score is arithmetic from pret's source, checked on the commercial ROM against one tree only: a tree that computes as good gave 34 battles in 72 shakes. Neither `FishFunction` nor the headbutt script checks Repel in the pinned build, so neither odds line carries the Repel warning.

The Odd Egg is one of fourteen fixed eggs. The shiny eggs add up to 14 in 100, all at Attack 2 and Defense, Speed, and Special 10. The others are 0 in every DV. A `perfect`, `perfect-dvs`, or `item` target is refused for it, and its default target is `shiny`, which is the best Odd Egg there is. For grass, fishing, and headbutt the default is `perfect`, the best shiny (Attack 15, one in 65,536); `shiny` keeps any shiny, and `perfect-dvs` keeps 15/15/15/15, which is never shiny. A wild hunt is still one worker with a frame budget (`--frames`, at most 2,000,000), so a perfect wild shiny needs many runs today; the parallel wild hunt is [issue 113](https://github.com/pueo-labs/brutemon/issues/113). `hunt --method odd-egg` plays it (`src/egg.rs`), and how is under [the Odd Egg, played](#the-odd-egg-played). The agent server's `hunt` tool takes `method` as `grass`, `fish`, `headbutt`, or `odd-egg`.

Evidence on 2026-12-18 (Windows, release builds, sessions written by the commercial Crystal ROM):

- Fishing was played. On the Route 32 save that `reach --until old-rod` wrote, `hunt --map ROUTE_32 --method fish --frames 30000` made 43 casts: 23 misses and 20 bites. All 20 were counted trials with the fishing battle type, the Old Rod, day, and no swarm, each fled with RUN, with no failed read. Every one was a level 10 Magikarp, which the table gives 85 in 100 of those bites. The on-screen words, the battle type under "Oh! A bite!", and the miss count behaved as the pret source says.
- A fishing keep was sealed. On another copy, `hunt --map ROUTE_32 --method fish --target species:129 --frames 60000 --catch` got a bite on the fourth cast, a level 10 Magikarp with Attack 10, Defense 10, Speed 10, Special 12, which is not shiny. One ball held. The keep record names method `fishing`, revision 1 before and revision 2 after, and `fresh_boot_holds_it` was true. On a session played from a blank cartridge the same command threw all five balls at a full-HP Magikarp, none held, and the report said `no balls` and `sealed` false. The catch never weakens a Pokemon.
- Before the rod existed, `hunt --map ROUTE_29 --method fish --frames 4000` stopped as `no rod on select` with 0 tries: the save has nothing registered. `--method headbutt` stopped as `no headbutt` with 0 tries. Both left the session at revision 1.
- `hunt --map ROUTE_29 --frames 4000` (grass) on a third copy still counted its trials, 2 in that budget.
- `--method odd-egg` printed 14 eggs whose percentages add to 100 and `shiny_percent` 14. `--method fish --map NOWHERE` was refused: no fishing table.
- An independent review of the first commit found that the headbutt question, which spans two screen rows, was never recognized, that leaving text and a bite were accepted too loosely, and that unanswered presses were counted as tries. Those are fixed, and the scripted screens now use the row layout the adapter reads.
- Scripted drivers in `src/hunt.rs` cover a miss, a bite, a flee, and a match for fishing, the question, a miss without the arrow, and a match for headbutt, each refusal above, a battle from the wrong table, and an unread battle type.

- Headbutt was played. On the Ilex Forest save that `reach --until headbutt` wrote, `hunt --map ILEX_FOREST --method headbutt --frames 30000` shook the tree in front of it 34 times: 14 misses, 19 battles, and one shake the budget ended on. All 19 were counted trials with the tree battle type and the forest tree set, each fled with RUN, with no failed read. The question, the miss line without its arrow, and the battle type behaved as the pret source says.
- A headbutt keep was sealed. On that session, `hunt --map ILEX_FOREST --method headbutt --target species:163 --frames 120000 --catch` matched on the fourth shake: a level 10 Hoothoot with Attack 6, Defense 4, Speed 1, Special 15, which is not shiny. The third ball held. The keep record names method `headbutt`, revision 1 before and revision 2 after, and `fresh_boot_holds_it` was true.

Not done: a Good Rod, a Super Rod, night fishing, and the Qwilfish swarm have table tests only. No shiny has been met by fishing or in a tree. Stationary gifts other than the starter and the Odd Egg, and breeding at the Day Care, are not implemented.

### Road to the Old Rod

English Crystal 1.1 gives its first rod in the Pokemon Center on Route 32, and Route 32 is closed until Falkner's badge and the egg from Elm's aide. `reach --until old-rod` plays that road (`src/rod.rs`). With no Pokemon yet, or on the errand's own first maps (the player's house, New Bark Town, Elm's lab, Route 29) while the game's flag for the Mystery Egg given to Elm is clear, it first takes the starter and runs the Mystery Egg errand. An empty Balls pocket is no sign of an undone errand and starts nothing. A save that already holds the rod skips the road: on Route 32 or in its Pokemon Center the command registers the rod and finds water, and anywhere else it stops with an error after registering. Each hop is then chosen from the map the player is on, the badge, the lead's level and HP, and the bag: west along Route 29, north through Cherrygrove City and Route 30, Route 31 and its gate, Violet City, the gym, the Violet Pokemon Center, south down Route 32, and the Route 32 Pokemon Center. Because the next hop is read from the game each time, a blackout, which returns the player to the last Pokemon Center, is walked out of.

The lead trains by pacing between two grass tiles on Route 31 until it is level 14, and goes back to the Violet nurse whenever it is below half its HP. Route 32 has no grass north of the man who closes it. The nurse is visited once before anything else in Violet, so a loss returns there instead of to New Bark Town. Trainers on the way are fought, not avoided: their experience is what makes the gym winnable. Falkner is spoken to from (5, 2). A loss to him or to one of his two trainers is a blackout, which costs half the player's money as any blackout does. After a loss the lead trains to two levels above the level it lost at before the next try, and the road stops with an error after six losses. With the badge, the Violet Center is entered once more and the aide at (4, 3) is asked for the egg. Outside battle the road answers YES to exactly three questions, and only when the question's own words are on the screen with the cursor on YES: the nurse's "Shall we heal your", the aide's "Would you take the" or "take the EGG?", and the Fishing Guru's "Would you like one of my RODS?". Talking to Falkner names no question. Every other question the walker meets outside battle gets B, which is NO, including the nickname, the phone numbers trainers offer, and the Slowpoke Tail. Inside a battle, and for the two samples after the battle ends, the shared policy (`routine::fight_with`) presses A on text, so a question there is confirmed, with two exceptions that get B: the offer to switch after a trainer's Pokemon faints, and the offer to forget a move. When the lead faints the first party row that shows HP is sent out. The switch rule is shared with Yellow, where it has not been played since the change. The lead is the first party member that is not an Egg. The rod is then registered through START, PACK, the Key Items pocket, and SEL, with each menu row read before the press and the next press held back after an A until the cursor row has changed or about 100 frames have passed, and USE is never chosen. An item already on SELECT is replaced by the rod without a question. Last, the walker goes to the nearest land tile beside water and turns to face it, and the command saves in the game. A shiny wild Pokemon on the road stops it with an error before any button, as on the errand. The command exits without saving, so that encounter is lost when the worker closes: the road does not catch.

Evidence on 2026-12-18 (Windows, release build, commercial Crystal ROM):

- From a blank cartridge, `reach --until old-rod` took 68 s. It saved on Route 32 at (11, 60) facing water with a level 16 Quilava, the aide's Egg, the Zephyr Badge, five Poke Balls, and the Old Rod on SELECT.
- From the Route 29 save with Poke Balls it took 53 s and 152,950 emulated frames. The lead reached level 14 on Route 31 and evolved, beat both gym trainers, lost to Falkner once, healed, and won.
- From a save whose party also held a caught Pidgey it took 60 s and three tries at Falkner. The switch offer was declined 18 times, and the party list after a faint was answered 7 times by sending out the Pokemon that still had HP.
- The private `native_hunt` test `a_blank_cartridge_is_played_to_a_rod_and_fished` repeats the blank-cartridge road, a flee-only fishing hunt, and a fishing catch, and passed in 74 s together with the grass test. In that run all five balls failed, and the test checks that ending as carefully as a seal.
- After the review fixes (questions answered YES only by their own words, the errand and aide rules, the training target that rises after a loss), the road from the Route 29 save took 55 s and ended at the same tile with a level 17 Quilava, and both private `native_hunt` tests passed again in 86 s.

Limits: this is one road. Chikorita and Totodile were first played on it as part of the road to Headbutt, below. The road does not buy balls or items and does not use a Potion. The lead evolved on the way, because the battle policy advances that text with A. A party of six that has not taken the aide's egg cannot take it, so the road refuses it before its first hop, after the saved game is continued and any open text is closed. If the aide still stands in the Center after he was asked, the road stops there. The road has no frame budget of its own beyond 400 hops and the per-scene budget. Scripted tests cover the menu reading, the shore search, the training rule, the Violet City decision, when the errand runs, the YES rule, and the refusals. They are not this run, and no scripted test drives a whole hop.

### Road to Headbutt

English Crystal 1.1 gives TM02 in Ilex Forest, from a man who stands behind a tree that only Cut removes, and HM01 comes from the charcoal maker after his Farfetch'd is driven back to him. `reach --until headbutt` plays that road (`src/tree.rs`). If the bag has no Old Rod it plays the road to the rod first. Each hop is then chosen from the map the player is on, the badges, the lead's moves, and `story`: south down Route 32, through Union Cave, Route 33, Azalea Town, the Pokemon Center, Kurt's house, the Slowpoke Well, the gym, the gate, and Ilex Forest. On Route 32 the Pokemon Center comes first, once, so a blackout in Union Cave returns to a map this road knows and not to Violet City. In Azalea Town the nurse comes first so a blackout returns there, then Kurt, who has to be spoken to before the well's guard leaves, then the well, whose last Rocket ends the scene, then Bugsy, whose badge lets Cut work outside battle, then the west exit, where the rival steps out.

In the forest the Farfetch'd stands at one of ten places (`wFarfetchdPosition`) and runs on or back depending on the way the player faces when talking to it (pret `IlexForestFarfetchdScript`). The road keeps a table of the facings that send it on from each place and talks only from one of those sides. It then talks to the charcoal maker, teaches Cut through the pack, cuts the tree, talks to the man at (15, 14), teaches Headbutt, and walks to the nearest land beside a headbutt tree and faces it. The command saves in the game.

Teaching reads every screen. A is pressed only on PACK in the start menu, on the machine's own row in the TM pocket (matched by the move name the row ends with, so FURY CUTTER is not CUT), on USE, on YES under "Teach" or "make room for" followed by this machine's move name, on the first row of the party list when the row under the lead's name says ABLE, and on the move to forget. A machine outside the five rows the pocket shows is scrolled to, up to the top and then down, and the pocket is left only from CANCEL. Plain text is advanced with B. The lead forgets its first move that has no power: for Cyndaquil's line that is Leer for Cut and SmokeScreen for Headbutt. When every move does damage it forgets the weakest, and the earliest of equals. Cut, Fly, Surf, Strength, Flash, Whirlpool, and Waterfall are never chosen, because the game refuses to forget an HM move. A lead with a move that is not in the table is not taught and the road stops, and so does a party whose first member is an Egg. A lead the party list shows as NOT ABLE is not confirmed, and another member that is NOT ABLE does not stop the lead. Cut is an HM move, which the game does not let a Pokemon forget until the Move Deleter in Blackthorn City. "Want to use CUT?" is the one question outside the pack that gets YES on this road.

A blackout is read after each hop. The road buys nothing, so money that fell over a hop is a blackout wherever the hop ended, which covers a loss on the map the hop started on. A party with no money to lose is read from the place: a hop from another map that ends on the tile outside the last Pokemon Center used, (11, 74) on Route 32 or (15, 10) in Azalea Town (pret `data/maps/spawn_points.asm`), with the lead at full HP. Walking out of that Center ends on the same tile and is not counted. Two blackouts in one hop count as one, a hop that won more prize money than the blackout took is not read as one, and scrolling up the TM pocket for a machine out of view is covered by scripted steps only, because the pocket on this road never holds more than five machines. After one, the lead trains to two levels above its level on the nearest grass of Route 32 or Route 33 before it goes on, and the road stops with an error after nine. Each costs half the player's money. When a person the walk remembers closes every way to a goal, the walk plans once more without that memory and goes to look.

Four defects were found by playing this road, and each is fixed:

- The battle policy scored Crystal moves with Yellow's tables. Yellow numbers species in its own internal order and has no Dark type, no Steel type, and no move past 165, so in Crystal the policy looked up the wrong species and often fell back to the first move. It beat Falkner that way and then used Tackle on the rival's Gastly until its PP was gone. `game::move_score`, `species_types`, `move_data`, and `effectiveness` now take the game, and Crystal has its own tables generated from pret at the pin (`src/game/battle_tables.rs`: 251 moves, 251 species, 110 type matchups).
- The game only tracks people near the screen. Two trainers who block a corridor dropped off the map a few steps away, the corridor looked open, and the walker turned back and forth in the Azalea gym. `walk` now remembers the people it has seen during one walk and keeps their tiles closed while they are off screen.
- After a fresh boot the battle record is empty until a trainer sends out a Pokemon, so the walker could not read "wants to battle!" as a trainer battle and waited there until its budget ran out. It now presses A on that line.
- The ground drawn above the Route 33 cave mouth looked like a way west, and the cave mouth is a warp. The hop keeps off that tile. A wild battle on the last step toward a cave's warp is now cleared and the step retried.

Evidence on 2026-12-18 (Windows, release build, commercial Crystal ROM):

- From the Route 32 save the road to the rod wrote, `reach --until headbutt` took 42 s and 141,236 emulated frames. It fought ten trainers, did not black out, drove the Farfetch'd through its nine places in order, forgot Leer for Cut and SmokeScreen for Headbutt, and saved in Ilex Forest at (16, 15) facing a tree with a level 23 Quilava, both badges, and the Old Rod still on SELECT.
- The private `native_hunt` test `a_blank_cartridge_is_played_to_headbutt_and_a_tree_is_shaken` plays a blank cartridge all the way, then a flee-only headbutt hunt and a headbutt catch, and passed in 128 s.
- All three starters were played from a blank cartridge to that stop, three runs at once on one machine. Chikorita took 153 s and 473,935 frames: Bayleef lost to Bugsy's Scyther five times, won at the sixth try, and finished at level 24 having forgotten Growl and Reflect. That run did not train between losses, though an earlier version of this line said it did: a review of its trace showed that no blackout was counted, because the game puts the party outside the Pokemon Center and the road looked for it inside. With blackouts read from the spawn tile and the money, the same start took 167 s and 627,153 frames: two losses to Bugsy, a trip to the grass of Route 33 after each, a win at the third try, and a level 27 Bayleef. Totodile took 97 s and finished with a level 22 Croconaw that forgot Leer and then Rage. The first Totodile run stopped in front of the Headbutt man because all four of Croconaw's moves did damage, which is why the weakest move is now given up. From the older Route 29 save with Cyndaquil the road took 104 s and finished with a level 24 Quilava.

Limits: the road does not buy items or use a Potion. Leaving the forest to heal when the lead is below half its HP is written and was not needed in any of those runs. A later run needed it and it failed (see [roads in pieces](#roads-in-pieces)). A save past Azalea Town without the Old Rod, or one that knows Headbutt outside Ilex Forest, stops with an error. Scripted tests cover the two plans, the facing table against the pret script, the teaching screens with rows the ROM showed, the refusals, the blackout rule, the people memory, the trainer's challenge, the Crystal move scores, and that Yellow's scores are unchanged. A Yellow session is refused on a sample that presses nothing. No scripted test drives a whole hop.

### Roads in pieces

Added on 2026-12-24 for [issue 139](https://github.com/pueo-labs/brutemon/issues/139) (`src/road.rs`). The roads above are the same buttons as before. What is new is around them.

- **A stop after each hop.** Each road has a second form (`reach_day_care_with` and the like) that takes a `Trip`. Its callback runs after each hop, once the player has the controls again, and gets the driver, so it can make a checkpoint there. When it says stop, the road returns `Went::Stopped`, not an error. Training on one route is one hop, and so is a walk across a map, whatever happens on it.
- **Losses.** `Run` wraps the worker, reads every observation, and counts faints, lost battles, and blackouts, each with its frame and place. A battle is lost when nobody who can fight has HP left while it is open. It is also a blackout when the player is then found poorer or in another place. The first rival battle heals the party where it stands, so it counts as lost and not as a blackout. A party that falls to poison on a walk is a blackout with no lost battle.
- **Settings.** `--gym-level` is the level the lead trains to for Falkner (default 14, at most 30, which is a choice about time: runs to 33, 35, and 40 also reached the Old Rod), and `--heal-below` is the share of HP below which it goes back to heal (default 50). The level a loss asks for is still two above the level of that loss. The lead runs from a wild battle below 40 percent of its HP, or below the healing limit when that is lower: between the two it would run from every battle and never go back. On the way to the grass and the Poke Balls it is always 40. Training that gains no experience for 120,000 frames stops with an error.
- **Memory.** The part of the road the run is on, the nurses visited, the losses the training level depends on, and the hops used are kept with a checkpoint (`Run::keep`), in `roads/` and `routes/` of the session. A restore brings all of it back, and the count and the recording with it. A checkpoint without them is refused. So are notes or a recording that changed on disk: the notes hold the SHA-256 of the starting save and of the inputs, the file holds one of the notes, and the counters must equal the log of losses. That catches damage, not forgery: someone who edits the files on purpose can write new hashes. Only a replay from power-on shows that a recording is true.
- **One recording.** `reach` records from power-on through its in-game save and names the recording in its report. `reach --checkpoint ID` goes on from there on the same recording. It says `from_blank_cartridge` only when the console was switched on with blank save memory, and `replayed` is always false: the command does not replay what it recorded. A run that goes on keeps its starter, so `--starter` with `--checkpoint` is refused. Without `--checkpoint`, a save that was played before counts losses only since this power-on. The local agent server does not offer the settings or the checkpoint yet; its `reach` tool gives the same report.

A road can be gone on with from any hop. Without a memory it reads the game, as before, and a game in the middle of the Mystery Egg errand now goes on with the errand, also from Cherrygrove City, Route 30, or Mr. Pokemon's house. `fetch_old_rod` alone refuses such a game, where it used to walk back into Route 30 and give up. A stop that lies behind the run is refused before any frame.

Evidence on 2026-12-24 and 2026-12-25 (Linux, release build, commercial Crystal ROM, six workers at once):

- Ten waits before the first press, written down before any run (0 to 117 frames in steps of 13), for each starter, from a blank cartridge to Headbutt: 30 of 30 arrived, and 15 of 15 for the first five waits. The main branch before the change arrived in the same 30, and all 30 input recordings are byte for byte the same on both. So the medians are equal too: 481,602 frames for Cyndaquil, 501,431 for Totodile, and 808,648 for Chikorita over the first five waits. The 30 of 30 holds for these 30 waits and not for every wait: Chikorita with a wait of 211 frames fails, on the main branch in the same way, with `No path to Tile(4, 42)` from (28, 30) in Ilex Forest, where a lead below the healing limit tries to walk back to Azalea Town.
- Losses against the screen: the 30 recordings were replayed, and a separate reader decoded the text on screen every four frames. It found 162 faints of the player's Pokemon and 152 blackouts, and the counter found the same ones in the same order. All 10 first rival battles that were lost, by the rival's own words, are counted as lost with no blackout, and the 20 that were won are not. The first version counted 164 faints: a Pokemon has 0 HP for a moment as it comes out of its Egg. The final counter was checked by replaying the recordings with a reading at least every 24 frames, not by playing the 30 roads again. No text says that a battle is lost, so the other 143 lost battles have no reading of their own to compare with.
- `a_run_joined_from_pieces_replays_from_power_on`: 20 runs of 3 pieces in 3 worker processes, with thrown-away play before each new piece. The engine state and the save are equal byte for byte at all 60 joints when the one recording is replayed from power-on. The runs were 72,665 to 185,432 frames long, so none of them reaches Headbutt.
- `every_hop_to_the_day_care_can_be_gone_on_from`: one Totodile run to the Day-Care made a checkpoint at each of its 89 hops. Another worker went on for up to three hops from each of them, and from the middle of the errand to the end.
- `reach` by command: to the Poke Balls, on to the Old Rod with `--gym-level 15 --heal-below 40`, and on to Headbutt with those settings kept, 434,533 frames on one recording. A stop behind the run, an unknown checkpoint, a checkpoint without its notes, and a level of 0 were refused.
- Settings away from the default, one run each from a blank cartridge on 2026-12-25: healing limits of 0 and 20 (Totodile) and 1 (Cyndaquil) reached Headbutt with 10, 3, and 12 blackouts, and gym level 1 with a limit of 0 (Chikorita) did with 8. Gym level 30 (Totodile) reached the Old Rod in 1,294,717 frames. A limit of 39 (Chikorita) stopped on Route 33 at a shiny wild Pokemon, which these roads hand back. Before the lead's running followed the healing limit, a limit of 0 trained without end.

Limits: the callback is asked between hops, not inside one. A walk that loses to the rival in Azalea Town is put back on that same map and walks on, so several blackouts can pass in one hop: the count has each of them, but the road's own limit of eight and its training after a loss see one, as before. A stop and a new start wait a few dozen frames to read the game again, so a run in pieces is not the same buttons as one in a single piece. A loss that begins and ends between two readings would be missed. `reach` saves in the game first and writes the checkpoint, the recording, and the notes after it. A process killed in between leaves the save safe and the run without a checkpoint to go on from: an earlier checkpoint is refused because the game was saved after it. `reach` without `--checkpoint` then plays on from the save, on a new recording that does not start from a blank cartridge and with a new count. A road that ends in an error keeps nothing by itself: a caller that wants to go on makes its checkpoints in the callback. `verify` does not read these recordings yet.

### The Odd Egg, played

The Day-Care Man on Route 34 hands the Odd Egg over once, to a party with room, and asks nothing first (pret `DayCareManScript_Inside`). Which of the fourteen eggs it is comes from one random word drawn at that moment (pret `_GiveOddEgg`). So the hunt has the starter search's shape and not the wild hunt's: it is a search from a checkpoint, not a played encounter that is fled.

`reach --until day-care` plays the road there (`egg::reach_day_care`). A save that is not yet in Ilex Forest, the gate, Route 34, or the Day Care plays the road to Headbutt first. Then it leaves the forest by the door at (1, 5), crosses the gate, walks up Route 34 to the Day Care's west door at (11, 14), stands below the Day-Care Man at (2, 3), faces him, and saves in the game. It does not talk to him. The other door, at (13, 15), opens onto the fenced yard and is not used.

`hunt --method odd-egg` (`egg::hunt_odd_egg`) starts from that save. Its first sample presses nothing: another game, another map, a player who does not face the man, text on screen, an unread party, or a party of six stops there. It then takes one engine checkpoint, and each attempt restores it, waits its own number of frames (0, 1, 2, and so on), presses A once to start the talk, and presses B until the party has grown by one. The new member has to be an egg whose species and DVs are one of the fourteen in the table. Anything else is an unreadable attempt and never a plain egg, and three unreadable attempts in a row stop the hunt with the checkpoint restored. That is also how a save that already took the Odd Egg ends: he gives nothing, and the error says so. `--frames` is the budget, and no attempt starts after it is used up.

An egg that does not match is discarded by the next restore. It is never released, and the in-game save never holds it. Each attempt is a trial with the outcome `reset`, and the report lists every egg read under `eggs` with its delay, species, DVs, and whether it is shiny. `tries` is the attempts made. A match stops with the egg in the party. Without `--catch` nothing more is pressed, the checkpoint is restored after the match is read, and nothing is saved or published: the report names the delay that gave the egg. With `--catch` the rest of the man's talk is advanced with B, the egg is checked to still be the last party member, the game is saved, and the keep is sealed with the method `odd_egg` exactly as a wild keep is, followed by the fresh boot check. No ball is thrown, so `balls_thrown` is 0.

The game writes a new party member's empty mail slot straight to save RAM when the egg is handed over, outside any in-game save (47 bytes at the slot's place in `sPartyMail`). A revision with only that change can therefore be published during a hunt that keeps a match. The saved party in such a revision is the party from before any egg, which the private test checks for every revision before the in-game save.

Evidence on Windows, release build, 2026-12-18, commercial English Crystal 1.1:

- `reach --until day-care` from the Ilex Forest save took 5 s and stopped at DAY_CARE (2, 4) facing the man.
- `hunt --method odd-egg` there read Magby, Igglybuff, Tyrogue, Igglybuff, and Cleffa eggs at 0 in every DV on delays 0 to 4 and a Smoochum egg at 2/10/10/10 on delay 5: 6 readable, 0 failures, 2 distinct spreads, stop `match`, nothing saved.
- The same hunt with `--catch` met the same six eggs, saved, sealed the Smoochum egg, and the fresh boot held it. The same delays gave the same eggs both times, which is what a checkpoint and a fixed input schedule should give.
- The private test `a_blank_cartridge_is_played_to_the_day_care_and_an_odd_egg_is_kept` plays a blank cartridge to the Day Care, looks at eggs with a species target no Odd Egg can meet, keeps a shiny one, reads the saved party from the published revisions, and checks that a second hunt is refused because he gives no egg. It took 184 s.

`continue_saved_game` used to press A until the map was live. With a save that faces a person, an A that landed as control returned would have started a talk before the hunt's own first sample. It now presses only while the game is outside the map, on the title, the menu, and the save summary, and waits once the map is loading. That changes every command that continues a save. The four private Crystal tests and the Yellow starter, grind, rival, and parallel search tests that have their fixtures on this machine passed with it.

Limits: one worker. The road north of Ilex Forest has no blackout handling: a party that whites out on Route 34 ends off the road's maps and the command stops with an error. The Route 34 trainers are fought with the local move policy. Six eggs are a small sample and do not measure the 14 in 100. The egg was not hatched.

### Sealed wild keep

English Crystal 1.1 gives and sells no Poke Ball until the Mystery Egg has gone from Mr. Pokemon's house on Route 30 back to Elm. `reach --until poke-balls` plays that errand (`src/errand.rs`). Each hop is chosen from the map the player is on and from whether the Key Items pocket holds the egg: west along Route 29, north through Cherrygrove City, up Route 30 to the door at (17, 5), the scene with Mr. Pokemon and Oak, back the same way, the rival at (33, 6) or (33, 7) in Cherrygrove, the officer and Elm in the lab, and the aide's five Poke Balls on the row y = 8. Because the next hop is read from the game each time, a blackout, which sends the player home healed, is walked out of. Wild battles are fought with the local move policy, and a lead below 40 percent HP tries RUN first. The errand holds no Poke Ball, so it cannot keep a shiny: it waits until the wild opponent is read, and a shiny one stops the errand with an error before any button, with the battle still open. A lost rival battle is allowed by the game, which heals the party and continues. The officer's naming keyboard is left with START and A, which keeps the game's default name. All other text is advanced with B, which also answers NO. Afterwards the walk declines the catching tutorial offered at (53, 8) on Route 29, so that question cannot stop a later hunt, and stops with grass in view.

The errand walks with a whole-map planner (`src/walk.rs`) instead of the ten by nine view. It finds the cheapest path over `area`, counts a grass step as eight land steps, ends an edge goal by stepping onto border land where the connected map begins, refuses a tile or an edge exit after three failed presses, waits up to twelve short pauses for a person to leave the only way through, and keeps out of listed tiles such as a trainer's line of sight. It presses only directions. A battle, a script, or text is returned to the caller.

`hunt --catch` adds the explicit action a match waits for (`hunt::catch`). On the battle menu it first reads the bag and the party. An empty Balls pocket, an unread bag, a full party, or a party that already holds that species and spread stops before any button. Otherwise it opens PACK, moves to the Balls pocket, and uses a ball. The bag and the party are read again before every A. A row is used only when its whole name is one of the eleven ball names, so Smoke Ball, Light Ball, and GS Ball are passed over, and USE is confirmed only with a ball on the chosen row. The pack is recognized by its cursor rows, not by CANCEL, which scrolls out of view in a pocket of five or more. It never chooses FIGHT or RUN, so it cannot knock the Pokemon out or flee. It declines the nickname. The catch counts only when the party then holds a Pokemon with the species and the four DVs read in the battle. The command then saves through the start menu and stops the worker, which publishes the new revision. `Session::seal_keep` reads the save from before the encounter and the new head, requires the head to be newer and to hold one more such Pokemon than the earlier save, and publishes `keeps/keep-N/keep.json` once (`src/session/keep.rs`, schema 1). Revision 0 names the save a session was imported with. A seal is refused while a recovery notice is unread. The command finally boots that save in a new worker and reports whether the loaded party holds the Pokemon: `fresh_boot_holds_it` is true, false, or null when the party was not read, with `fresh_boot_error` when the boot failed. The report is printed even when the in-game save or the seal fails. It then carries `catch.save_error` or `seal_error`, says `sealed` false, and the command exits with an error. A Pokemon that breaks out of every ball is not a keep, and the report says `sealed` false. The seal has synthetic tests in `src/session.rs` that run in CI.

Evidence on 2026-12-18 (Windows, release build of commit `493495b`, one session prepared from the Crystal ROM with blank SRAM):

- `reach --until poke-balls` took 28 s and 68,663 emulated frames. It ran from 8 wild battles, did not black out, and saved on Route 29 at (53, 8) with grass in view, a level 7 Cyndaquil (Attack 9, Defense 3, Speed 4, Special 11), and 5 Poke Balls. That save is published revision 1.
- `hunt --map ROUTE_29 --target species:16 --frames 120000 --catch` took 2.5 s. The first wild battle, in the morning at (51, 13), was a level 3 Pidgey with Attack 2, Defense 8, Speed 5, Special 4, and no held item, which is not shiny. Two balls were thrown. The report says `sealed` true and `fresh_boot_holds_it` true, with no failed reads.
- The keep record names revision 1 before (`8e6a05ee...`) and revision 2 after (`d5392bfc...`). The later 32768-byte save, decoded without the emulator, holds that Pidgey and those DVs. The earlier one does not. The session's blank `working.sav` and the ROM fixture are unchanged.
- An earlier run that day on a save imported at revision 0 fled three Pidgey, matched a level 3 Sentret (Attack 10, Defense 11, Speed 11, Special 9), lost the first ball, and caught it with the second.
- The private `native_hunt` test repeats the blank-cartridge run and checks the record, both saves, the fresh boot, and that the fresh boot published no revision. It passed in 20 s, and again in 27 s after the review fixes to the catch, the walker, and the seal.

This is one species target on one map with one worker. It is not a shiny: no shiny has been met in grass. Combined filters, a catch into a box, weakening a Pokemon before a ball, and buying more balls are not implemented. The scripted-driver tests of the catch and the planner are not this run.

### Wild hunts with several workers

`hunt --workers N` plays grass, fishing, and headbutt hunts in up to N copies of the newest save at once (`src/wild.rs`, `src/wild_hunt.rs`). The default is one worker. The Odd Egg is not included.

- **Different trials.** The engine is deterministic, so worker K waits K frames, from 0, before its first step and otherwise plays as a single worker does. The waits, the save, and the budget are published in `hunts/hunt-ID/plan.json` before a worker starts. They are never changed by what is met. The same command again plays new trials: it takes the lowest waits in a row that no plan for this save names, before anything is played, with one worker as with several, and refuses when none are left up to 1,048,576. `--wait N` starts at N instead, which plays an earlier hunt's encounters again; `--from-revision N` does so from an older save, on copies only; `play_again` and `again` in the reports use it. Trials that the ledger already has are not in `trials.distinct`, and a hunt that met only those says so.
- **Printed commands.** Every value is quoted for the shell. On Windows cmd and PowerShell read `%`, `!`, `^`, `$`, a backtick, and double quotes also between quotes, so a folder with one of them in its name is not printed: `?` and a note stand there instead, and the command fails until the name is typed in.
- **Repeats.** Each trial counts once. When a trial starts, work RAM and high RAM are hashed without the game clock, the hardware clock, and the frame counter; a worker that arrives at a hash seen before stops before it plays the trial. A worker whose last three encounters equal three in a row of another worker also stops, and those three are taken out of the count. It is not started again. The divider register is not in the memory the bridge reads (ABI 6), so an unseen hash alone does not show that two trials differ. The report says so.
- **Shared parts.** Workers are admitted by the starter search's own rule (throughput, CPU, and memory; `src/search/admission.rs`). The ledger has one file per wait. The first Ctrl-C or SIGTERM lets open encounters finish and prints the report, with one worker too; a worker that dies does not stop the others. On Windows Ctrl-C ends a hunt at once and without a report, also one with several workers. What it had kept is brought home by `hunt --finds` or the next hunt, which name it as cut short.
- **Finds.** What is kept, when, and how a killed hunt is picked up is in [save safety](save-safety.md#finds-of-a-hunt). `src/session/hunts.rs` holds the plans and the branches, `src/session/finds.rs` the finds and their states, and it applies to hunts with one worker and to the Odd Egg too. `finds` in the report is ranked and has the exact command to catch each one.
- **Choosing.** With `--catch` the best find is caught in the player's session: the target before another shiny, then a shiny, then the DV total, then the lower worker. The others are set aside and named. `--ask-if-several` catches none when there is more than one. A shiny that is not the target is never caught by itself. If the catch fails, no other is tried.
- **What changed for one worker.** A hunt used to start again after a match that was not caught. It now refuses until the match is caught or set aside. A find that was decided is passed when a later hunt from the same save meets it again. Match checkpoints from before this have no state; they are listed once and stop nothing.
- `Command::Restore` has an optional `instead_of` (protocol 7). The native ABI is still 6.

Measured on 2026-12-24 (Linux, 16-thread development laptop held at 1.4 GHz and busy with other work, release build, English Crystal 1.1, Route 29 grass, all shinies passed, one run each):

| Workers | Distinct trials | Repeated | Trials per second | Load average before and after |
| --- | --- | --- | --- | --- |
| 1 | 265 | 0 | 1.9 | 10.8, 11.2 |
| 4 | 709 | 0 | 5.6 | 11.2, 13.0 |
| 8 | 1409 | 0 | 8.5 | 13.0, 18.4 |
| 12 | 2114 | 0 | 9.8 | 18.4, 24.0 |

The load of other programs was not controlled, so these are not the limits of an idle machine.

One hunt with `--target shiny --workers 12 --catch` ran the same day on the same laptop with less other work (load average 7.5 at the start, 22.6 at the end). Admission measured 4.1, 7.1, 10.9, 13.2, and 15.5 trials per second at 1, 2, 4, 8, and 12 workers. It met a shiny Sentret (Attack 6, Defense, Speed, and Special 10) on trial 10,347 after 12 min 56 s, 13.3 trials per second, with no repeat found. Its worker had waited 7 frames. It was kept, then caught with one ball and saved as revision 2; the fresh boot held it, `brutemon verify` replayed its 945,232 frames from power-on with every check passing, and revision 1 was unchanged. One hunt says nothing about the odds.

Measured again on 2026-12-25 with the finished build, twice each, 150,000 frames per worker, `--admission fixed`, on the same laptop at a load average of 5 to 18, part of it from these runs:

| Workers | Distinct trials | Trials per second, first and second run |
| ---: | ---: | --- |
| 1 | 134 | 4.6 and 4.6 (whole command, start included) |
| 4 | 532 | 15.8 and 15.4 |
| 8 | 1,056 | 23.1 and 32.6 |
| 12 | 1,585 | 29.1 and 38.5 |

The workers do play different trials: among the 1,585 of the last run, 12 pairs had equal DVs, and even dice give about 19. Still, two of them can meet the very same Pokemon. Of six short hunts for a common Pokemon, with 8 workers and other waits each, three had such a pair among their finds. A pair is two finds, and catching one leaves the other on the list.

The shiny hunt above ran before workers could rest, with windows of 80 trials per worker. A hunt now uses the starter search's [admission](#worker-admission) as it is, with its windows of 20. A worker that is asked to rest finishes its trial first, writes its ledger, and stands still in the overworld. The game does not run meanwhile, so it goes on in the same stream, with nothing to catch up on, and its plan never changes. It never rests with an encounter open. A worker that holds a find no longer counts for admission, so nobody waits for one whose find cannot be written. On 2026-12-24, at a load average of 21 to 25, a hunt of 60,000 frames per worker with `--workers 8` and the default admission ran 1, 2, 4, and then 8 workers, at 1.2, 2.3, 3.2, and 4.2 trials per second, and each used its whole budget. A first worker that is done before its first 20 trials, at about 25,000 frames, is still alone: use `--admission fixed` for so short a hunt.

What is tested where:

- On the real ROM (`tests/native_finds.rs`, Linux): two finds at once, the choice of either and the exports of both; a hunt after a catch whose save holds both; a hunt killed at 24 points and a catch killed at 22; a killed worker; Ctrl-C, SIGTERM, and a kill while a worker rests; workers that outlive their hunt, stopped while they write a checkpoint; SIGTERM; a catch without balls; the same command again, and an old wait on purpose; a damaged checkpoint met again; one worker that cannot write its find; the same with standard error on a full device; a report that cannot be written; a hunt that is killed and named until it is played again; an encounter of an older save met again on a copy; a full disk, on a small file system in memory. The full disk needs user namespaces.
- On scripts and models: the two repeat rules with their known-bad inputs, a shiny against better DVs, a find whose copy fails, a find whose worker died, a find after a rest, a session that was copied or moved, equal finds and one catch, damaged records and stray files, and every state a power cut can leave. Also there: a worker's thread that panics with a find, plans that name other folders or links, a find of another engine build, and a state that cannot be written.
- By hand on the real ROM, four workers each: fishing on Route 32 (31 distinct trials, then four finds at once, one of them caught and saved) and headbutt in Ilex Forest (25 distinct trials, then one find caught and saved). No permanent test covers these two.
- Not tested: any of it on Windows or macOS, where it only passes the lints.

Not built: hunts with several workers in the desktop window, and going back to a find that has to be played in the window (a shiny in a kind of battle the hunt does not play) after a newer save.

### Battle observation

The `native_starter` rival test obtains Pikachu, walks toward the lab exit until the rival challenges, and checks the battle observation. The player side must be Pikachu with the party DVs and stats; the opponent must be Eevee at level 5 in a trainer battle. The fight routine then plays the battle to its end. With delay 1 the naive first-move strategy lost. The game restores the party after this battle, which is why outcomes are judged inside the battle. Menu and battle observation has been exercised on the screens these routes reach; wild battles, switching, items, and move-learning prompts are not yet covered.

### Desktop window and starter search

The window follows the [screen plan](../DESIGN.md#what-is-on-screen). A one-line header shows the game, player, and location read from memory, the in-game save status (the time and place of the last save seen in this window), a controller badge (You, Co-player, Paused, Stopped), Pause, speed, and More (export, the library, details, controls help). Night and Light paint the Co-player badge in blue, with the words still naming who has the controller. Progress meters use a neutral fill. Green Screen keeps its phosphor colors and tells the three badges apart by fill: You is the dark screen with a bright edge, Co-player is lit (dark text on a light fill), and Paused is a dim well; a test holds every badge label at 4.5 to 1 or better. The game is the largest element. A companion panel shows the team (species, level, HP bar, shininess) and one activity: playing, the Hand over task sheet, the starter search form, a running task, or a result. Frame counters, revision numbers, audio, and gamepads moved to the details card, and the controls text became a hint until the first key press plus a help overlay. Manual play observes memory on two consecutive frames every 30 frames to keep the team and location current. The view lives in `src/desktop/view.rs`, the tasks in `src/desktop/tasks.rs`, and the window and supervisor in `src/desktop.rs`.

Hand over lists the tasks this game and moment allow and says why others are unavailable (grinding needs Yellow and a Pokemon; starter search needs a game before the starter). Find a starter takes a goal (best stats, or a shiny in Crystal), the Crystal starter, an attempt budget (500, 5,000, 50,000, or until found, the default), and the most background copies (1 to 16, admitted by measurement). The co-player walks to the starter live. The starter routes now continue from the title, Red's house, Pallet Town, or Oak's lab in Yellow, and from the player's house, New Bark Town, or Elm's lab in Crystal, and refuse a game that already has a Pokemon. Branch workers then search while the panel shows attempts, rate, running copies, the best DVs as bars, and for shiny goals the per-attempt odds and the chance a shiny would have appeared by now. The result card offers Keep it in my game, Search more (continuing from the next timing), and Not now. Game keys and pad buttons do nothing while the question is open, so a stray press cannot set a find aside; pausing or closing leaves it recorded. A recorded result opens again from Hand over, also after a restart, and Keep it works from there: it replays the attempt from the checkpoint the search copy was branched from. A finished search shows a desktop notification through the system's own notifier (`notify-send` or `osascript`) when there is one. Only Keep changes the player's game: it replays the found timing in the player's own session from the same checkpoint, checks the DVs match, and saves in game. Discard leaves the game just before the starter, with the candidate preserved in its branch. Any key, gamepad input, Pause, or closing stops the search.

Evidence on 2026-09-25 (Windows, release build, Crystal pre-starter fixture; the laptop screen was locked, so the checks used UI Automation and offscreen renders):

- A UI Automation run opened the window, set 4x, opened Hand over (grinding correctly unavailable for Crystal), chose Find a starter with the defaults, and started. The route took 20.2 s, the search ramped to 4 or more background copies at about 23 attempts per second, and after 5,000 attempts the result card showed DVs 15/15/15/14 at timing 1,869. Keep replayed it and saved in game. The newest save revision holds that Cyndaquil with those DVs, the window closed with exit code 0, and no background workers remained.
- A second run pressed a game key 25 s into the search (706 attempts, 6 copies running). The panel reported "You took the controller" 697 ms later, including the automation's polling; the background copies exited, and the window closed with exit code 0.
- The same automation found a real bug on its first run: the window's driver decoded observations without the ROM, so the Crystal map view was unknown and navigation stalled. The supervisor now reads the verified session ROM once for window routines.
- An ignored test (`render_panels_offscreen`) renders the play, task sheet, search form, running search, and result panels with Slint's software renderer into `.local/renders` without a display. It was used to check layout, and forcing the dark color scheme fixed light standard widgets.

Co-play has its own panel. `grind` now reports each event as it happens (battles with the opponent when it is known, levels, and trips home to heal), and the panel shows the goal and limits, the current sentence (walking to Route 1, grinding, walking home to heal), battles won and lost, heals, a timeline, and a progress bar to the lead's next level. The bar uses the lead's experience and its species' growth curve (a table generated from the same pinned pret commit, with the curve formulas unit-tested against known values). Every panel action returns keyboard focus to the game, so a key takes over after Hand over as well. Title screens no longer update the header or team, and grinding stays available while the team is unknown because the task checks the party itself.

Evidence on 2026-09-25 (Windows, release build, a Yellow Route 1 save, screen locked):

- UI Automation handed over "Grind a level on Route 1" at 4x. The first battle came after about 9 s; the panel then showed "Pikachu is 11% of the way to Lv 10", "Battles won 1, lost 0", and the timeline. Runs left alone finished at Lv 10 after 10 to 12 wins with no heals. Take control stopped the co-player in 285 ms and the window closed with exit code 0.
- Battle events read "Won a battle" in these runs: the opponent is not yet decoded when the battle scene is first seen. Naming it needs the fight routine to report the opponent it observed.
- With the display locked, synthetic key presses did not reliably reach the window, so keyboard takeover was checked earlier with an unlocked display (39 to 210 ms) and with the button tonight.
- One run's window exited during co-play without any error output; three later runs of the same flow did not reproduce it. It remains an open issue.

Still open: naming opponents in battle events, the Library, Saves, and Sessions screens, screen-reader and text-scaling checks, and rendered screenshots at 200% scale with an unlocked display.

### Library and saved revisions

`brutemon library` and the Library screen (More, then Library and saves) are one read-only view of the sessions in a folder (`src/session/library.rs`, `src/game/collection.rs`). The reader takes no writer lock, creates no file, and edits nothing. That is safe beside a running session, because a revision directory appears by one rename and is never rewritten. There is no action in the view that changes a party, a DV, an item, a box, or a nickname, and nothing generates or converts a Pokemon.

A session is listed with its game, and its revisions are read only when the manifest names an identified build and `game.gb` hashes to that build. Any other session is listed with the reason and is not counted. Each revision is read only when its receipt and its save fingerprint agree, the same check the store makes on open. A revision shows the player's name, the map, the party, and the modification time of its receipt file. That time is the file's own, so a copied session shows the time of the copy. The identified build also lists what it supports here, with a reason for what it does not: Red, Blue, and Yellow hunt starter DVs that are shiny once traded to Gen 2 through the Time Capsule. What works only as a command says so: Crystal's co-play (`reach`, as far as the Day Care) and LeafGreen's starter search. `CRYSTAL_STOPS` in `src/game.rs` is the one list of stops behind `reach`, the agent tools, and that label.

The counts come from the newest readable revision of one session, and the output names that revision. Sessions are never added together. `held` is the species in the party and the PC boxes. `shiny` is the species held with shiny DVs, which only Crystal can show. Yellow reports `shiny_read` false, which means unknown and not zero. `owned` is the game's own Pokedex flags. Eggs, in the party or a box, are counted as eggs and not as a species. The Crystal save check used to refuse any save with an egg in the party, because the game lists an egg as `0xfd` over the species that will hatch; it now accepts that one difference and marks the member as an egg. A Yellow party member whose species index has no Pokedex entry is listed by its index and counted in `unnamed`, not as a species. When a revision newer than the counted one could not be read, `newer_unread` says how many, and the screen says the counts are older than the newest save and names the revision instead of saying "now". With a box unread, the shiny count carries the same "in the boxes that were read" as the held count. A sessions folder that does not exist is an error that names the path, not an empty library. Reopening the Library screen replaces the last reading with a reading line at once. A box is read only when its count, its terminator, every listed species, and every level pass. Crystal's open box is read from its place in bank 1, because its numbered slot is stale until the player changes boxes. Yellow's other boxes are empty until the game first formats them (bit 7 of the current box number), and after that each needs its own checksum. A box that fails is listed in `boxes_unread`, `complete` is false, and the screen says a species missing from the count may still be held. Addresses are from the pinned pret symbol files. The Yellow Pokedex numbers are from pret/pokeyellow commit `f8a7ac34b90acb71122d71c89aa8e95b4346cf20`.

The Library screen also carries the cartridge steps: back up the cartridge's save in the dumper's own software (Epilogue Playback for a GB Operator), export here, then upload the exported `save.sav`, which replaces the save on the cartridge. The window does not write a cartridge and never saves onto one; with a GB Operator, `brutemon cart-write` on the command line can do the backup and the upload instead (see [GB Operator cartridge reader](#gb-operator-cartridge-reader)). A runtime checkpoint is not offered as that file.

Evidence on 2026-12-18 (Windows, release build):

- `library --sessions .local/sessions` read sessions written by the commercial ROMs. A Crystal session's revision 1 read player `A` on `ROUTE_29` with a level 8 Cyndaquil and a level 3 Sentret, held species 155 and 161, no shiny, Pokedex owned 155 and 161, and all 14 boxes read. A Yellow session's revision 4 read player `YELLOW` on `ROUTE_1` with a level 7 Pikachu, held species 25, shiny not readable, and all 12 boxes read. Sessions with no saved revision were listed as such.
- Boxes with Pokemon in them, eggs in a box and in the party, a failed box, a shiny in a box, and a party member without a Pokedex entry are covered by synthetic saves only (`src/game/collection.rs`, `src/game.rs`). No save on this machine has a boxed Pokemon or an egg. The live Crystal observation of a party that holds an egg is not covered at all.
- The offscreen render test drew the Library screen in Night, Light, and Green Screen, and the images were looked at. The same test clicks More, then Library and saves, and then Close, and checks that the screen opens, asks for one reading, and closes. This is the software renderer without a display, not a session on a real window.
- That render showed the Light theme's buttons as white text on a light fill: the widget colour scheme was set once at start and did not follow a theme change. It now follows the theme, and the render waits for the widgets' fade before it captures.

Not built: a per-session list of every revision on screen (the command prints all of them), and cartridge writes from the window.

### Start screen

`brutemon play` without `--session` opens on the player's games (`src/desktop/start.rs`). They come from `POKEBRUTE_SESSIONS` or the application's data folder, or from `--sessions DIRECTORY`, which must exist. Cards are ordered by the last save, or by when the game was added if it has none here, and games that cannot be opened go last with the reason. Sessions that a search branched off are behind a button.

Add a game takes typed or pasted paths: quoted, starting with `~`, or a `file://` address from a file manager. Check the files identifies the ROM and checks the save, and creates nothing. Add then runs the same `prepare` as the command line. Read the cartridge runs the same code as `cart-dump` and puts the dump in `cartridges/` inside the sessions folder, then shows it in the same form. No file dialog is offered: it would add a dependency.

The window's thread owns the screen's state. File, hash, and reader work runs on other threads that each send one result back, so there is no lock to hold during it. One job runs at a time.

Checked on 2026-12-23 on Linux in a headless sway compositor (`WLR_BACKENDS=headless`), with keyboard input from `wtype` and pointer input from a small client of the compositor's virtual pointer protocol, and by looking at each screenshot:

- Sizes 760x480, 1120x700, and 1920x1200, and 1600x1000 at a 1.75 scale. Nothing is clipped; what does not fit scrolls, and Tab scrolls to the button it reaches. Night and Light were looked at.
- A real Yellow ROM was added with the keyboard alone, and Add and play opened the running game in the session window. A real Crystal ROM and save were identified, and nothing was created by the check.
- A session with an unfinished save and an unreadable revision was reviewed, set aside with the keyboard, and accepted with the pointer. The two entries were still there afterward and the card then offered Play.
- A session whose lock another process held was refused with the reason.
- With the owner's LeafGreen cartridge in the GB Operator, Read the cartridge took 34.4 s for two ROM reads that agreed and a save equal to the earlier dump. The form named the game and the party's six levels, and Add and play opened it running in the session window.

Not checked: a full read of a Game Boy cartridge from this screen (the command line's read has been, see below), a screen reader, a gamepad (this screen has no gamepad control), and a real desktop session on Linux, Windows, or macOS.

### Hunt charts

`brutemon hunt-charts --reports LABEL=FILE,... --out DIR` reads starter-search reports and writes SVG charts (time to target, luck, speed, repeats against fair dice, and per-hunt DV counts for hunts of 5,000 attempts or more), `summary.json`, and a Markdown table. A file name in LIST may hold a comma, and labels that give the same chart file name get a number (`dvs-red-2.svg`). Odds are counted exactly over all 65,536 DV combinations. The [hunt analysis](hunt-analysis.md) page is generated this way from nine real hunt reports; the reports stay out of the repository. Unit tests cover the odds, the fair repeat range, and the chart output.

### Never losing a save

An audit of every path that writes a save, 2026-12-23, found three ways to lose or roll back progress, and they are fixed:

- Keep in the desktop window removed the search copy of the found starter once the game showed its save message. It now exports the game's save first and removes the search copy only when that export holds the starter's DVs; otherwise the copy stays and the window says where.
- Dropping a worker killed it at once, so an in-game save from the last moments before an error was never published. A dropped worker now has its input and output closed and 60 seconds to publish a valid save and exit before it is ended. A worker that fails still publishes the game's save, but only SRAM the autosave check has seen unchanged, so a failure partway through the game writing its save or through loading a checkpoint publishes nothing half-written. Stop, flush, and export get 60 seconds before the watchdog ends the worker, a checkpoint 20, and other requests and the exit after a stop keep 5.
- Restoring a checkpoint taken before a later in-game save, then saving, made the session's newest save go backwards. The worker now refuses that restore, and a rewind to a mark taken before a later save, with nothing changed, and says that the newer save is kept, and to start again without a checkpoint or choose a later one. It also refuses while the game has just saved and the save is not yet published, which would otherwise be lost. Only a changed main save block counts as a save: Crystal writes party mail when the Day-Care Man hands over an egg, without saving, and an Odd Egg hunt must still go back after an egg that does not match (the private Odd Egg test caught the first version of this check refusing it).

`grind --save`, `travel --save`, and `reach` now report saved only after a new revision is published, not from the save message on screen. Since 2026-12-25 `grind --save` saves nothing after a handback, as `travel` does: it had played on through a blackout and kept it. `grind` prints its report once it has started to grind, also when it then ends on an error (`stop_reason` is the error), and `travel` prints one when its walk arrives or hands back. An error before that, or on the walk of `travel`, prints only the error. The report has `handback`, `saved`, and `not_saved` (why not). `saved` is checked against the session's newest revision in the worker's answer to the stop, while it still holds the writer lock, because a stopping worker can still publish a save that could not be confirmed. A handback exits 0; a save that was not confirmed exits 1. A frame budget, or no grass in view, is not a handback when the player stands on the map with a lead that has not fainted: the grind report's `on_map` is then true, and the run is saved. When a run is over, for its budget or because the target level or the battle budget is reached, `grind` first plays an open battle or text to its end, for at most about 60,000 frames before it hands back. A branch session that holds saved progress, an export, or a keep is never removed by cleanup. A desktop search that is taken over or closed records its best starter before it stops, and a failure to record it is shown instead of ignored. An independent review of the fix found the rewind, unpublished-save, and closed-output gaps above, now fixed. Unit tests cover the refused restore and rewind, the unpublished save, and the kept branch; the private fixture, recovery, checkpoint, starter, hunt, and journey tests passed on this change.

Still open from the audit: the Gen 1 box banks and the Crystal backup copy are not checksum-checked when a stopping worker publishes; and the agent server runs commands that save in the game (it never writes save bytes directly).

### Power cuts

Flushing a file keeps its contents, not its name. POSIX promises a new or renamed entry only once its directory is flushed. The store missed that in places. In a model of that rule, a power cut could lose a whole new session or branch, or the first revision, export, checkpoint, or keep of a session after it was reported as saved, because the folder holding it was new and never flushed into its parent. No such loss has been seen on a real disk, and filesystems such as ext4 usually write more than POSIX promises.

`src/session/durable.rs` now holds the file operations for sessions, revisions, branches, checkpoints, exports, keeps, and starter receipts, and one helper, `sync_parent`, that makes a new name durable. A session's manifest is renamed into place after the files it names are durable, so an interrupted import is not a session. Opening a session flushes three directories, which repairs what a program killed between a rename and its flush left behind. A save after the first in a session costs no more flushes than before. The cartridge dump and the backup made before a cartridge write use the same helpers.

`src/session/crash_tests.rs` keeps this true in the ordinary test run, with no root, virtual machine, or ROM, on Linux and macOS. It runs the real store through a prepare, two revisions, a keep, an export, a checkpoint, two starter receipts, a branch, and a revision in that branch, while test builds record each file operation. It rebuilds the disk after a power cut following any operation, with every subset of the unflushed names, and unflushed contents whole, empty, zeros, or cut in half. The real `Session::open` and loaders judge each state: everything acknowledged is there and correct, anything else in place is valid, every visible session opens, and it can save again. The recorded log must also account for every file on disk except the empty lock. As controls, leaving out any single flush must lose something. The exceptions are flushes that repeat another and the repairs made on open, which have their own test.

What it does not prove: it is a model, not a power cut. It cannot find a bug in a real filesystem or kernel, a drive that ignores or reorders flushes, damage to data already flushed, or a mistake in the model. The power is cut between operations, so a write torn in the middle appears only as those four contents. Windows is not covered, because directories are not flushed there. The block-level replay on a real filesystem in issue 118 would still add evidence.

`brutemon recover --session DIR` shows what an interrupted save or a damaged revision left, and the revision the session opened at, as JSON. It changes nothing unless `--acknowledge` is given. That writes the names of those entries to `recovery-acknowledged.json` in the session, so the command line can use the session again; the entries stay where they are, and anything found later raises the notice again. The window's Resume still accepts a recovery for that one opening. The agent server has no such tool: accepting an older save is the player's decision.

### Bug hunt, 2026-12-25

An independent hunt drove the commands and the window with private ROM copies. What it found and is now fixed, besides the save and cartridge changes described in their own sections:

- Start search and Grind a level did nothing while the game was paused. They now say so and what to do.
- Searching for more after a result mixed the totals with the current batch in the speed, the outcomes, and the receipt. All of them now cover the whole search, without the time a result waited for an answer, and the copy of the game that holds the lesser result is removed once the better one is on record.
- A worker that ended before its first answer was reported as `Broken pipe` or `failed to fill whole buffer`. The worker now sends its reason in place of an answer, and without one the exit status is named.
- A new game's window says it has not been saved yet, takes no place from memory before the game has set it, and keeps the player's name while Oak fights for Pikachu. A search that missed is titled after what it looked for.
- `library` reports a session whose `working.sav` is missing or wrong, as opening it does. File errors name the file.
- `hunt --map` refuses a name no Crystal map has before it starts a worker, `--delay` must be below 5,000,000, and an argument that is not UTF-8 is refused by name. Such a path cannot be used: options are kept as text.
- The Gen 1 battle policy treats Dream Eater as useless, as the Gen 2 one did, because it fails on an opponent that is awake.

Unit tests cover each of these; the handback, a prepare that cannot write, the unmet search, and the import hash through branches also have private ROM tests (`native_coplay`, `native_cart_write`).

### Security review

A security review on 2026-12-23 found no memory-safety defect and no network code, and six issues that each need an attacker to plant a file or steer the agent. They are fixed:

- The native bridge was also looked for under `build/native` relative to the working directory, so a library planted in the folder brutemon or an agent was started from would have been loaded and run. It is now looked for only beside the program, in the build tree next to it, in the source tree it was built from, through `POKEBRUTE_BACKEND`, or at `--backend`.
- The agent server accepted any folder as `session` or `sessions`. They must now resolve, after symlinks, inside the sessions directory (`POKEBRUTE_SESSIONS` or the platform default); a played tool's arguments are checked first, so a missing budget is still named.
- `smoke`, the `doctor` probe, and the desktop's starter-result record could follow a symlink planted at their file name. They now refuse links or create a new file under a fresh name.
- `cart-write` treated any receipt with a backup's fields as a restore, which skipped the save checks and the progress guard. A backup is now a restore only while the cartridge still holds the save that replaced it. A file with no receipt, or from a new game, replaces a valid cartridge save only with `--replace-progress`. Receipts are read with a size limit.

A second review of the whole app on 2026-12-25 found nothing critical or high. Fixed since, outside the session and hunt files: an agent's `session` or `sessions` with `..`, through a dead link, or on Windows on another computer is refused before anything is made there; the agent's `session` and `library` tools follow no link to a manifest, keep, or export receipt, and pass on only the fields, the short text, and the fixed notes the application writes; errors write control characters out instead of sending them to the terminal; and the printed `verify` command quotes its path. An error about a JSON file the application should have written gives the line and column where it is wrong, and never quotes it. What is left: JSON on standard output can still hold the control characters U+0080 to U+009F from a file, and the names of folders and the session identifier are shown as they are.

Hardening: file reads refuse anything but a regular file, so a named pipe at a session path cannot hang the agent server; removing a branch takes its writer lock and refuses a branch a worker still has open. Still open: checkpoint state from a session the app did not create goes to the emulator's own deserializer; the native bridge's failure path after a refused ROM may close the ROM file twice, which no current input reaches; a directory appearing between the existence check and the rename of a publish could be replaced.

### Desktop artwork

The title landscape and Summit Pixel lettering in `src/desktop/assets` are original project assets. The landscape is 384 by 240 pixels. The face covers Latin menu labels and digits. Preserve system fallback for other scripts and ordinary text at small sizes. The launcher, play window and replay use the same keyboard and pointer component in `src/desktop/console.slint`. Keep native text input widgets, clean capture and the engine framebuffer separate from this decoration. Exercise the launcher at 760 by 480, 1120 by 700 and 1280 by 800. A desktop render at a handheld resolution does not establish hardware support.

### Launcher and import folders

Run `brutemon play` without a session. The menu uses Up, Down and Enter. With the menu focused, press one D-pad direction or face button at a time. See [controller layouts](compatibility.md#controller-layouts) for the physical buttons and Steam Input. In Play, Right shows the selected game's publication and Dex summary. Left hides it. In Let's Play, Up and Down change the goal and Left and Right change priority. A opens the library. Starting an episode still requires Hand over. Under Achievements, Left and Right filter the entries and Up and Down scroll. The app polls pads while the launcher is open. Settings > Controls shows the live logical mask and stores the chosen preset with the other preferences. The game supervisor waits for a neutral poll after a connection count change. Hardware mapping and full pad-only operation remain unverified.

The built-in **Browse** view lists one directory at a time on a background thread. It offers Home, Downloads, Up and a typed address. Only extracted game files and saves appear in their respective pickers. Direct path entry remains available for other extensions, links, hidden locations or folders over 2,048 entries. **Settings > Library > Choose folder** sets the import starting point. **Save settings** persists it with appearance preferences. Older preferences default to Home. **Use folder** changes the session library for this launch only.

The [gallery](gallery.md) uses fictional data. Run `cargo test --locked --features desktop --bin brutemon render_lets_play_start_offscreen -- --ignored` and `cargo test --locked --features desktop --bin brutemon render_show_offscreen -- --ignored` separately. The first exercises menu movement, a level goal and a picker click. The second renders example search counts and a sampled wall. These checks do not establish physical pad support or successful hunts.

### Agent surface

Run `cargo test --locked --test guide`, `cargo test --locked --test mcp_pipe`, and `cargo test --locked --test cli_discovery` for offline checks. Pair them with the [agent walkthrough](agent-accessibility.md) for spoiler and handback scenarios.


An agent reaches the application three ways, all over the same code and none adding a game capability: the skill file `agent/skills/pokebrute/SKILL.md`, the local server `brutemon mcp` (`src/mcp.rs`), and the plugin in `agent/` that bundles the skill with the server entry `agent/.mcp.json`. The server entry runs `brutemon mcp`, so the program must be on the path or the entry edited to name it.

`brutemon mcp` is a Model Context Protocol server over standard input and output, one JSON-RPC message a line. It is built for protocol revision 2026-07-28, which has no handshake: every request names its revision in `_meta`, and `server/discover` describes the server. A client that opens with the `initialize` handshake of 2025-11-25 or 2025-06-18 is answered in that revision, and one that asks to initialize with any other revision, the current one included, is offered 2025-11-25. Any other revision on a request is refused with code -32022 and the supported list. A request with no revision and no handshake is refused with the revisions named. The server adds no crate, opens no socket, makes no network call, starts no model, and collects nothing. It writes only protocol messages to standard output, and it exits when its input closes, stopping whatever was running.

The tools are `doctor`, `library`, `session`, `party_goal`, `inspect`, `prepare`, `reach`, `guide`, `name_preview`, `league_readiness`, `campaign`, `train_reserve`, `hunt`, `finds`, `grind`, `travel`, `starter_search`, and `export`. `library` and `session` read files in the server process and take no lock; `session` adds the keep records and export receipts to the library's view of one session. The inline `name_preview` tool needs no session or worker. Every other tool runs the command of the same name (`party_goal` runs `party-goal`, `league_readiness` runs `plan-prep`, `train_reserve` runs `train-reserve`, `finds` runs `hunt --finds`, or `hunt --set-aside`) as a child process with an argument list, never a shell, and returns the JSON that command printed as `structuredContent` and as text. Campaign plays on a new branch. Reserve training locks the parent to make a sibling and plays only on that sibling. Other played tools take the writer lock and agent ownership in their session, and a session a window or another worker owns is refused by that lock. `export` is also a new command, `brutemon export --session DIRECTORY`: it opens the session under the writer lock and writes the newest saved revision with the same receipt the window's export writes. It refuses a session with no saved revision, and it refuses when the newest revision could not be read and the store recovered an older one, because that older save is not the newest. A refused export still leaves `writer.lock` behind, as every opening of a session does. `doctor` is not marked read only: it changes no session, but it creates the sessions directory when missing, writes and removes a probe file there, and starts a worker.

Arguments are checked before anything starts. An unknown argument, a value that starts with a dash, a value outside its list, and a played tool without its budget (`frames`, `max_battles`, `attempts`, or `max_seconds`) are refused as a tool result the agent can read. The catch is its own argument on `hunt` and is off without it. The server cannot see whether the user agreed: "never without the user's word" in the tool descriptions and the skill is an instruction to the agent and not a guard. No tool takes buttons, an address, bytes, DVs, or the bridge path; the bridge is named only by `brutemon mcp --backend`. Budgets are the commands' own: `frames` up to 2,000,000, and `attempts` up to 20,000 because a search lists every attempt in its result. At most four command tools run at once, and a call under the id of one still running is refused.

A request that gives a progress token gets the command's standard error as progress notifications, at most five a second, and a line every five seconds while the command is quiet. `notifications/cancelled` stops the command and sends nothing more for that request. `max_seconds` (3,600 when a tool does not require it, at most 86,400) stops it the same way and returns an error result that says so, with the command's last messages. The command's own result is lost in that case, and a step that was saving or sealing may be incomplete: a catch can be saved without its keep record. Output past 8 MiB is reported as too large, not as a failure of the command.

Stopping relies on the worker, and that has limits. The game worker reads its commands from the stopped process, so it sees its input close and exits. The server waits five seconds for that. A worker that does not exit is reported in the result as a process that may still hold the session, and the call's slot is released. There is no process group or job object: if the server itself is killed, and not closed at its input, a running command keeps going to its own end without a time budget.

Evidence on 2026-12-18 (Windows):

- Unit tests in `src/mcp.rs` cover discovery, the refusals of another revision and of a missing one, the handshake, malformed lines, the fixed tool list, the mapping from arguments to command lines, and results. One starts a real child process the way a tool call does and checks that its standard error arrives as progress with increasing counts, that a second call under the same id is refused, that a cancellation notification stops it and nothing more is sent for it, and that a two second budget stops it and answers with the last messages. Others cover the limit of four, the budgets, and results that are late, too large, or left a process behind.
- `tests/mcp_pipe.rs` starts `brutemon mcp` and talks to it over pipes: discover, list, `library` and `session` on a synthetic session, a mistyped folder, `hunt` without a budget, a value that is an option, a refused `export`, `doctor`, an unknown tool, another revision, a line that is not JSON, the handshake, and a clean exit at end of input. It boots no ROM, gives the server its own sessions directory, and fails on a stalled reply instead of hanging. `doctor` there runs the real command, with or without a bridge. No test sends a cancellation over the pipe, because no command runs long enough without a ROM; the unit test above sends it through the same handler.
- A release build was driven the same way against copies of sessions written by the commercial ROMs. `doctor` reported ready. `hunt` on Crystal's Route 29 with 6,000 frames returned four trials and no match, with no process left behind. `travel` walked Yellow from Route 1 to Viridian City and reported arrival. A `grind` to level 40 was cancelled after six seconds: while it ran, two child processes existed and `export` on that session was refused as already owned; after the cancel there was no reply for the request, no child process, and `export` wrote revision 4 with its receipt. A `grind` with `max_seconds` 5 came back after 5.1 seconds as an error naming the time budget, again with no process left. The server then exited with code 0 at end of input.
- The first such run let one progress line through after the cancel. Progress now checks the cancel first, a unit test holds that, and the run above is the repeat after the change, with no line after the cancel.
- The same pipe run was repeated on a release build after the review hardening and the `method` argument were added, with the same results: four hunt trials, the walk arrived, the cancelled and the timed out grind left no process, and the server exited with status 0.
- Later Linux pipe check (2026-12-28, d93e3a4). A local client called `name_preview` and resumed a private Crystal 1.1 Day Care recording through `campaign`. The first branch earned the Plain Badge and SquirtBottle in 155318 frames. A second call restored C2 in two frames. Hashes of the source files outside the new branch directory matched before and after the restore. The Day Care recording came from CLI reach. This exercised the server over stdio without installing a plugin.
- Not done: installed client integration, a macOS gameplay run, `reach` and `starter_search` through the server, and `hunt` with `catch` through the server. The plugin manifest has not been installed in a client.

### Desktop co-play and takeover

Co-play now starts from Hand over as "Grind a level on Route 1". Before the redesign it was a "Co-play: grind one level" button. From the title screen it continues the saved game, walks to Route 1 (fighting the rival when leaving Oak's lab), and grinds the lead one level with the same local routines. The game stays live in the window with audio, paced to real time or the selected speed. A `UiDriver` in `src/desktop.rs` splits every routine schedule into chunks of the speed setting and checks ownership before each one. Pressing any key, using the gamepad, pausing, or clicking "Take control" stops the task at the next chunk. The supervisor then issues the new owner, so the worker's epoch check rejects anything the co-player had planned. The status line shows the lead's level and HP while it plays, and the task's result or the takeover afterward.

Evidence on 2026-09-24 (Windows, release build, a Route 1 save produced by the CLI flow below):

- UI automation measured 58.5 to 61 frames per second while the co-player played and 58.5 to 59.5 after takeover. The rendered window showed a live battle with the policy's move chosen, and the window closed with exit code 0.
- Keyboard takeover took 39 to 210 ms from key press to the co-player's stop message, including the automation's own status polling.

### Handback on the generated ROM

`tests/handoff.rs` boots the generated probe ROM, which latches the worker's key mask into WRAM `0xC002` once per frame. Correctness uses a fixed test clock. On one paired checkpoint, a scripted press and the same press beside a shadow recommendation produce the same frames and the same latch; the shadow's keys are not sent. Takeover during an outstanding decision, and again while a late decision is being discarded, admits manual control on that clock tick. The old epoch is rejected when it arrives, and a fresh manual key is what the next frames latch. Decision quality, deadline fallbacks, and handback ticks are recorded separately. A candidate with a higher score and a slower handback does not earn default control.

The same test then times a foreground takeover while two other probe workers are in `Run`. That number is a host receipt printed by the test. It is not a pass/fail budget, and it is not a measurement of commercial-ROM search workers: those need a real session, which this test does not open. On 2026-12-16, host BLACKBOX recorded 215 microseconds to admit manual ownership and 2.1 milliseconds until the manual key's frames returned. The Route 1 timings above are unchanged by this check.
- Activating the button through UI Automation Invoke sometimes took about 2 s. That path is used by assistive technology and remains an open accessibility issue.

### Local scripted co-play

`grind` continues a session's saved game and walks to Route 1 from Red's house, Oak's lab, or Pallet Town, fighting any battle on the way. It then raises the party lead to `--target-level` (`src/grind.rs`). It paces through grass visible in the map view. Each encounter is fought with a local policy: the usable move with the best expected damage, computed from power, accuracy, a same-type bonus, and type effectiveness (`game::move_score`, with moves, types, and matchups generated from pinned pret data for each game: Yellow's in `src/game/tables.rs` and Crystal's in `src/game/battle_tables.rs`). It declines to replace moves on level-up. When the lead falls below `--heal-below` percent HP, it heals and returns to Route 1 grass. `--heal-at auto`, the default, uses the Viridian Pokemon Center once the save's own town flag says it has been to Viridian City, and Mom until then. An unread flag is not a visit.

### Route 1 into Viridian

The Yellow adapter now reads the whole current map (`area`, from `wOverworldMap` and the tileset's block data in the ROM, with the three-block border where a connected map shows), the bag's ball stacks, and the towns-visited flag. With the whole map, the planner in `src/walk.rs` gets north past Route 1's ledges, which the ten by nine view could not plan around. Sprites are marked only while they are on screen. `src/journey.rs` walks one segment: Route 1 north across the map edge into Viridian City, to the step below the Pokemon Center door at (23, 26), in, to (3, 3) in front of the nurse, A through the heal until the lead's HP is full, out by the mat at (3, 7), and back south to the nearest Route 1 grass. Each hop is chosen from the map the player is on. `travel --to viridian-city|center|route-1` runs one of those walks. It does not enter the gym, the mart, or the forest.

A task names one wild policy before it starts, and the report's first event states it. `fight` uses the local move policy. `flee` chooses RUN (DOWN, RIGHT, A on Yellow's menu), reads the lead's HP before every button, and sees the result of each RUN before choosing another. After six failed tries a `grind` stops (`could not run from a wild battle`), and a `travel` walk fights that battle so the walk can go on. `catch` opens ITEM and throws a Poke Ball (`src/catch.rs`), and no other ball: Great, Ultra, Master, and Safari Balls are passed over and do not count as a ball to throw. It reads the bag and the party before every menu button, never chooses FIGHT or RUN, and counts a catch only when the party gains a Pokemon with the wild one's species and DVs. `grind` defaults to `fight` and `travel` to `flee`.

The controller comes back, with the game left as it is, when the lead's HP reaches zero in a battle (`the lead fainted`, with the faint text still up), when the game says a Pokemon is trying to learn a move that does not fit (`a new move is offered`, before any answer), when a battle or text that is open at the end of the run does not end, and when the catch policy has no Poke Ball, a full party, or an unread bag (before any button, with the wild battle open). A battle whose record is never read on a walk is handed back as `the battle was not read` and is not fought on a guess. The co-player does not learn the move itself. A handback during a heal trip, to Mom or to the Center, stops the task with the same reason. Battles on a heal trip are not counted in the report's `battles`, `won`, `fled`, or `caught`, and do not count against the battle limit. `to_route_1`, the walk the starter flow uses out of Oak's lab, still plays its battles to the end, because the rival battle there is part of the route. The Pikachu that follows the player is not marked as an obstacle in the map view or the area. Keyboard and gamepad takeover are unchanged. The grind report is schema 2: it adds `wild_policy`, `fled`, `caught`, and those stop reasons.

Evidence on 2026-12-18 (Windows, release build, the commercial Yellow ROM with blank SRAM, no save fixture):

- The private `native_journey` test took the starter, fought the rival, reached Route 1, and walked north into Viridian City at (21, 35) under the flee policy. The town flag for Viridian was clear before the walk and set after it.
- A grind task set to heal after any damage then raised the lead three levels. It healed at the Viridian Pokemon Center, did not enter Red's house, needed no intervention, and ended on Route 1.
- Under the flee policy three wild battles were run from and none was won. Under the catch policy with no Poke Ball, the first wild battle handed the controller back with both Pokemon standing and nothing chosen. The test passed in 16 s.
- A CLI run on a saved Route 1 position healed a level 7 Pikachu from 14/22 to 22/22 at the Center (`travel --to center`), then `travel --to route-1` stopped on Route 1 grass at (10, 6). Both saved in the game.
- The `native_starter` grind test still heals with Mom on a save that has not been to the city. It passed in 20 s.

Not shown on the commercial ROM: a thrown ball and a catch, a fainted lead, and a move offer. Those have scripted-driver tests only (`src/catch.rs`, `src/grind.rs`, `src/journey.rs`). Yellow sells Poke Balls only after Oak's Parcel is delivered, and that errand is not automated. Viridian Forest, Brock, trainer battles on purpose, and Crystal co-play are not part of this.

The task stops at the target level, `--max-battles`, its frame budget, a blackout, or when no grass is visible for eight readings. Stops that need the user are counted as interventions. The JSON report lists battles won, lost, and ended, heals, levels, frames, elapsed time, and a timeline of battle, level, heal, and stop events. `--save true` saves in game and exports afterward. No model, account, or network is involved.

Revisions now ignore the game's scratch memory. Gen 1 decompresses Pokemon pictures into three sprite buffers at the start of SRAM bank 0 during battles, and the main save stays checksum-valid, so autosave had published a new revision whenever battle graphics changed: one Route 1 session reached 103 revisions alternating between two scratch states, and the new window would have reported each as "Saved in game". `Game::same_progress` compares SRAM outside the scratch range (Yellow 0x000 to 0x597, Crystal `sScratch` 0x000 to 0x5FF), the store publishes only real progress, and a unit test covers it. The native recovery tests now create progress with a real in-game save (the play time advances) instead of relying on title-screen scratch writes, and a live co-play run left the revision count unchanged.

A lost battle counts as a blackout only when the game moves the player to heal. Yellow's first rival battle continues in Oak's lab after a loss; treating that loss as a blackout had failed the grind test once a route timing change produced a weaker Pikachu. `start_new_game` now also stops at once if the title continued a save that already has a Pokemon.

Navigation remembers tiles the game refused, such as furniture the tileset table marks as floor, and plans around them. Moving between maps goes through `grind::travel` and `grind::leave_map`, which fight battles on the way and are bounded; an earlier unbounded step loop could hang when a battle started mid-trip.

Evidence on 2026-09-24 (Windows):

- The `native_starter` grind test goes from a new game, through the rival, onto Route 1. It grinded two levels (14 battles won) and then one more with forced healing (5 battles, 1 heal trip), with no interventions.
- A CLI run chained `starter-search --workers 4 --save best` and `grind --target-level 9 --save true` on the resulting branch session. It won 19 battles, made 1 heal trip, and took level 6 to 9 in about 17.5 s. The final export holds the searched Pikachu (DVs 13/8/12/15) at level 9.

### Navigation

The starter route now uses map-view navigation instead of hand-placed waypoints. It walks from the bedroom to the stairs, out of the house door, through Pallet Town to Oak's trigger, and to the Poke Ball in the lab. The rival test walks to the lab exit the same way. The native starter suite (end-to-end search, parallel search, rival battle) passes with it. Because the new path changes frame timing, the pre-starter state and its DV outcomes differ from the waypoint route. Tests assert properties, not specific DVs.

A concurrency flake in the native tests was traced to scratch directories and session identifiers named only by process id and a nanosecond timestamp. Tests in one process could start within the same clock tick and collide. Sessions now use the store's unique names, which include a per-process counter, and test scratch names include a counter.

### GB Operator cartridge reader

`brutemon cart-info` and `brutemon cart-dump --out DIRECTORY` read a Game Boy, Game Boy Color, or Game Boy Advance cartridge in an Epilogue GB Operator directly, without Playback. Both are read only. `src/cart.rs` builds the read commands (signature, ROM, save, and clock) and one write, the save write behind `cart-write` below. A cartridge's clock or flash and the reader's own settings cannot be written through it, and a unit test checks that no read command produces a write or firmware-update opcode.

The protocol was read statically from Epilogue Playback 1.10.0 for Linux; nothing from Playback is linked or shipped. The reader is a USB CDC-ACM serial device (16d0:123d). Each command is 64 bytes: opcode, flag, two little-endian u32 parameters, and a CRC-32/MPEG-2 of bytes 0 to 59 at bytes 60 to 63. Each reply is a 512-byte ready packet, the data in 512-byte packets, and a done packet. The unit tests pin the CRC trailers Playback sends for the signature, the clock, and the Crystal and Yellow save reads. Firmware older than 9.5.1 answers in an older form, a 64-byte zero header and then the data, with no ready or done packet; the reader is recognized from its first reply and both forms are read. The clock is read only on firmware 9.5 and later, as Playback does. A data packet carrying the reader's unstable-contact marker cancels the read and drains it to the done packet.

`cart-dump` reads the signature, the whole ROM, and the save twice; the two save reads must match byte for byte. For an MBC3 cartridge with a timer (header type 0x0F or 0x10, such as Crystal), it also reads the clock and appends the 48-byte footer emulators use: ten little-endian u32 registers and the host's Unix time. A halted clock is copied as the cartridge holds it and reported in the receipt; an out-of-range register is an error, not a guessed time, and a clock that does not read is recorded with its reason instead of losing the dump. A cartridge without save memory dumps its ROM alone. The output directory is checked before anything is read, and the files are written to a hidden staging directory that is renamed into place only once all of them are complete, so a failed dump leaves nothing half-written. The directory must not exist, and `game.gb`, `save.sav`, and `receipt.json` are created new. The receipt names the firmware, the header, the ROM and save hashes, the identified game when the ROM is a supported build, and the save summary.

### Cartridge receipts

On main after v0.7.0, keep each file beside its own receipt. An export
must match the cartridge game and ROM, normalized save length and
`save.sha256` before its source can establish lineage. A dump must
also match the complete file including any clock footer. A mismatched
receipt stops the operation even with `--replace-progress`. A missing
receipt cannot establish the origin of a save.

If a write stops partway, keep the proposed file, backup and receipts.
Dump the current contents to a new directory before recovery. A blank or
damaged backup can only be restored when the cartridge still holds the
exact replacement recorded in that backup's receipt.

`brutemon cart-write --save FILE --backup DIRECTORY` replaces a cartridge's save memory and nothing else. It reads the ROM and refuses unless it is a supported build and FILE is a valid save for that game; an export's receipt must name the same ROM. It reads the current save twice. A run without `--confirm` writes nothing: it prints what the cartridge holds now, what it will hold, and a confirm code derived from both saves. With `--confirm CODE` the code is recomputed, so a cartridge or file that changed in between stops the write. The current save, with the clock footer when the clock reads, is then written to the new backup directory before any byte goes to the cartridge. `write_save` reads the cartridge twice more and requires the backed-up bytes, sends the save write, and reads the result back twice; it must equal FILE. The clock, the ROM, and the reader's settings are never written, and legacy firmware is refused for writes. Restore with `cart-write --save DIRECTORY/cart-before.sav`.

`brutemon cart-verify --save FILE` closes the cartridge round trip after a save is written with Playback: it reads the cartridge save twice and compares it with the first 32,768 bytes of FILE, byte for byte, and fails when any byte differs. A clock footer in FILE is not compared, because it is not cartridge memory.

Evidence on 2026-12-23 (Linux, release build, the owner's GB Operator with a Crystal 1.1 cartridge):

- Firmware 9.3.0 answered in the legacy form: a 64-byte zero header, then the data, with the ROM and save sizes as little-endian u32 values in the signature. A save read matched a March 2025 Playback backup of the same cartridge byte for byte.
- After a firmware update to 10.1.2 the reader answered in the streaming form. `cart-info` reported a Game Boy cartridge with a 2 MiB ROM, 32 KiB of save memory, and the same 7-byte key. `cart-dump` took 2.5 s; the ROM and the save matched the earlier dumps byte for byte, and both save reads agreed.
- The clock read day 146 with the day-counter carry set and halt clear. The March 2025 backup read day 15; about 643 days later the counter passed 511 and wrapped, so the clock had run the whole time. Carry and halt are copied as the cartridge holds them, and the receipt names both.
- A session prepared from that dump passed `smoke`. A 12-worker `starter-search --target shiny --save best` met the target at attempt 9,740 after 184 s (52.8 attempts per second): Cyndaquil with Attack 2, Defense 10, Speed 10, Special 10. The export, used as the `crystal-shiny` fixture, passed `hunted_shiny_starter_survives_a_fresh_boot`: a new worker loaded Elm's lab with that shiny Cyndaquil in the party.
- `cart-write` with that export: the dry run identified Crystal 1.1 and printed the plan without writing; the confirmed run backed up the cartridge save with its clock footer, wrote the save, and read it back twice equal to the file. `cart-verify` then reported 0 differing bytes, a new `cart-dump` decoded the shiny Cyndaquil in the party, and the clock kept running unchanged. A boot on Game Boy hardware is the owner's check. The emulator runs Crystal's clock from a fixed start time, so a Crystal save made here and written to a cartridge may show a different time of day on hardware; the cartridge's own clock is never written.

For a Game Boy Advance cartridge, `cart-dump` writes `game.gba` instead and checks the GBA header (the fixed byte 0x96 and the complement check). The reader's signature does not name the save chip, and Playback takes it from its own database, so the chip comes from the save library name Nintendo's SDK puts in every ROM: `FLASH1M_V` (128 KiB flash), `FLASH512_V` or `FLASH_V` (64 KiB), `SRAM_V`, or `EEPROM_V`. The library's size must equal the size the reader reports, or nothing is read. A GBA cartridge whose signature shows no Nintendo logo is refused with a reseat message. GBA cartridge clocks (Emerald has one) are not read, and `cart-write` and `cart-verify` stay Game Boy only: `write_save` refuses any save that is not Game Boy SRAM.

Evidence for GBA on 2026-12-23 (Linux, firmware 10.1.2):

- An Emerald cartridge returned a signature with no logo, a zero key, a save size of 0, and a 32 MiB ROM where the game is 16 MiB; its first ROM packet began with the reader's unstable-contact marker. Reseating did not help, and brutemon now refuses such a read. After the owner cleaned its contacts the signature showed the logo, a 16 MiB ROM, and 128 KiB of save (`FLASH1M_V103`); two ROM reads agreed on every packet, the ROM matched the 2025 dump, and both save slots carry 14 sections with valid checksums (33 s).
- A Mystery Dungeon: Red Rescue Team (US) cartridge, 32 MiB with `FLASH1M_V102`: the save read twice equal and matched a 2025 Playback dump, but single ROM reads did not. Within the first 128 KiB, each read lost bits (a 1 read as 0, never the reverse), differently each time, with no unstable marker and a valid header; the rest of the ROM matched. `cart-dump` therefore no longer trusts one ROM read: `read_game_agreed` reads until every 512-byte packet has come back the same twice, at most four reads, and otherwise fails. On this cartridge it failed: 221 packets never agreed in four reads. After the owner cleaned the contacts, two reads agreed on every packet (65 s), and the ROM and the save matched the 2025 dump byte for byte. Dirty contacts can therefore drop bits without tripping the reader's marker. Agreement between two reads is a check against noise, not proof of a correct dump; a supported game build is also identified by its hash.
- A LeafGreen (US) cartridge in the same reader: signature with the logo, a 16 MiB ROM, and 128 KiB of save; header `POKEMON LEAF`, `BPGE`, checksum valid; save library `FLASH1M_V103`. `cart-dump` read the ROM and the save twice in 17.7 s. The ROM and the save matched a dump made with Playback in 2025 byte for byte, and both save slots carry 14 sections with valid checksums.

Hardening after a review of these commands, 2026-12-23. The port is opened for one process alone: on Linux, brutemon refuses a reader another program already has open (found through `/proc`, checked on the reader with a second process holding it), and `TIOCEXCL` refuses programs that try to open it afterwards, so a second brutemon or Playback cannot interleave bytes. Anything left on the line from an earlier run is dropped. The udev rule above also tells ModemManager not to probe the reader. A signature that reports more than 32 MiB of ROM or 128 KiB of save is refused. The unstable marker is also found when it spans two packets. ROM packets settle only on a value two reads agree on that no read has a bit beyond, since dirty contacts were seen to drop bits. For a save write, legacy firmware and a size mismatch are refused before a confirm code is printed. The confirm code also covers the ROM hash and the reader's key for the cartridge. The backup and its directory are synced before the write, and Ctrl-C, SIGTERM, and SIGHUP are held during it. If the clock does not read, the write stops before the backup. After the write command, a failure no longer sends a cancel into the data stream, which Playback also avoids: it stops sending, drains the line, and says to unplug the reader, then to verify or restore. A backup made by `cart-write` can be restored even when its save fails the save checks, because its receipt names its hash. A second review round fixed a confirmed write that failed when `--backup` was a bare name (nothing was written, but a backup directory was left behind); every failure before the write command now ends in "nothing was written to the cartridge", the backup file is read back from disk before the write, a failure to send the write command whole stops with the unplug instruction, a read-back failure after a confirmed write says the save was written and to run `cart-verify`, Ctrl-Z and Ctrl-\ are held too, and the result is printed before held signals are let through. Unit tests cover a refused write, a write cut off partway, an unconfirmed write, a split marker, two reads that lost the same bit, and an oversized signature.

Round trip after both review rounds, 2026-12-23, on the owner's Crystal cartridge holding the shiny Cyndaquil save: `cart-verify` matched it; a dry run with the strongest shiny Totodile export showed the plan and created nothing; the confirmed write, with the bare backup name `write-test-1`, backed up the cartridge save with its clock footer (hash equal to the Cyndaquil export), wrote, and read back twice equal, and `cart-verify` found 0 differing bytes. Restoring with `cart-write --save write-test-1/cart-before.sav` (dry run, then confirmed) put the Cyndaquil save back; `cart-verify` found 0 differing bytes, and a new `cart-dump` (two agreeing ROM reads) decoded the shiny Cyndaquil with the clock running.

Exports (receipt schema 3) name the SRAM their session started from: the imported save, which a branch records in its manifest's `source_save` when it is made and passes on to its own branches (session schema 4). A branch made before that finds it through the parents beside it. If they are gone, or the first one's `source.sav` is missing or no longer what its manifest says, the receipt names the parent checkpoint's SRAM, so a cartridge with anything else is refused. An older build refuses a schema 4 session as unsupported. `cart-write` compares it with the cartridge. When the cartridge no longer holds that save, it has progress the file does not, from play on the Game Boy since the dump or another write, and the write is refused with nothing written unless `--replace-progress` is given; the plan reports `replaces_newer_progress`. A backup made by `cart-write` is exempt, because restoring it is the point. Checked with dry runs on the Crystal cartridge: an export made from the pre-starter save was refused while the cartridge held the Cyndaquil save, and with `--replace-progress` the plan showed the replacement and wrote nothing.

The serial transport (`src/serial.rs`) is POSIX only. On Linux the reader is found by its USB ids under `/sys/class/tty`; elsewhere name it with `--port`. Windows is not supported yet. On Linux the logged-in user needs access to the device, for example with a udev rule that tags it for the seat:

```text
SUBSYSTEM=="tty", ATTRS{idVendor}=="16d0", ATTRS{idProduct}=="123d", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1"
```

## Dependency baseline

Measured on 2026-12-23 from Cargo.lock for `x86_64-pc-windows-msvc`, excluding the root package and deduplicating package/version pairs:

| Cargo feature set | Direct dependencies | Packages reachable through normal edges | Including build edges |
| --- | --- | --- | --- |
| Default/headless | 5 | 23 | 23 |
| `desktop` | 8 | 248 | 253 |

These are dependency-graph counts, not separate installed services or DLLs. Normal edges also reach procedural-macro dependencies; the columns are not a count of code necessarily linked into the final executable. Cargo.lock also contains optional/other-platform packages outside the active Windows build. Keep feature and platform scope with every future count.

| Direct library | Purpose | Selection |
| --- | --- | --- |
| `serde` | Typed session and protocol contracts | Derive support; standard library has no equivalent serialization contract |
| `serde_json` | Session manifests and bounded worker metadata | One JSON implementation shared by CLI and worker |
| `sha2` | Exact ROM/save fingerprints | Maintained SHA-256 implementation |
| `libloading` | Versioned native bridge with retained library lifetime | Small portable wrapper around OS library loading |
| `libc` | GB Operator serial setup (`termios`, `TIOCEXCL`), signals held during a cartridge write, `O_NOFOLLOW` and `O_NONBLOCK` file opens, and macOS memory statistics | The standard library exposes none of these |
| `slint` | Native desktop UI | Optional; defaults disabled; winit, software rendering, accessibility, std, and required compatibility features |
| `cpal` | Audio output | Optional with `desktop`; default features (WASAPI, CoreAudio, ALSA). Adds cpal and dasp_sample on Windows; the `windows` crates were already present |
| `gilrs` | Gamepad input | Optional with `desktop`; default features. Adds gilrs, gilrs-core, fnv, and vec_map on Windows; Slint and winit have no gamepad events |

The observed Windows GUI executable plus native bridge is approximately 12.2 MiB before notices or packaging (12,485,120 plus 295,936 bytes on 2026-09-24). This is a development artifact measurement, not an installer-size or startup guarantee. The GUI graph is substantial despite eight direct dependencies, so Slint remains subject to the toolkit evaluation. The headless/core workflow does not require it. There is no application HTTP client, async runtime, model runner, database, or server in the current stack.

Reproduce counts with `cargo tree --target x86_64-pc-windows-msvc --features desktop -e normal,build --prefix none --format '{p}'`, removing repeated `(*)` markers and deduplicating package/version pairs. Compare with `--no-default-features`. Review features with `cargo tree -e features`; a source download alone does not mean that crate is compiled for the active target.

## Implemented boundaries

- `src/game.rs`: exact ROM identity for Red, Blue, Yellow, and Crystal 1.1, bounded file reading, save checks, DV decoding, Gen 2 shininess, and per-game capabilities.
- `src/session.rs` and `src/session/store.rs`: session schema 4 (schema 1 to 3 sessions still open; schema 3 adds branch lineage; schema 4 is only for a branch that records its line's import), revision schema 1, isolated copies, new-game sessions from blank SRAM, writer locks, append-only revisions, recovery acknowledgment, and staged multi-file directory publication.
- `src/session/durable.rs`: file creation, rename, and the directory flushes that make a new name survive a power cut, recorded in test builds for `src/session/crash_tests.rs`.
- `src/session/checkpoint.rs`: checkpoint schema 1 with state/SRAM hashes, engine build, state format, hardware model, frame, and parent save revision. Identifiers are validated before any path is formed.
- `src/game/observe.rs` and `src/observation.rs`: pinned pret/pokeyellow symbol addresses, Gen 1 text decoding including menu cursors, observation schema 4 (stored stats, the visible menu cursor, and the walkable map view), <!-- current:observation_schema --> and two-sample stability checks. Title, intro, naming, and save-summary screens are `outside_map`. They are identified from loaded map dimensions and sprite updates, and their stale map coordinates are reported as unknown. This matters in practice: the save-summary screen already holds the loaded save in WRAM, and an earlier fixed input sequence stopped there while a weaker heuristic reported the overworld. Other scene classification is a heuristic validated on the screens the starter route exercises.
- `src/game.rs` stat rules: Gen 1 `CalcStat` and a consistency check. Stored stats must lie between the values for no stat experience and for the current stat experience, using base stats generated from the pinned pret sources. Observation refuses party records that fit it. All six party members in the private progress and early fixtures pass, and a unit test anchors the formula to Chansey's maximum of 703 HP.
- Map view (observation `map_view`): the visible 10 by 9 grid of 2 by 2 tile steps, with the player at column 4, row 4. Each step's bottom-left screen tile is tested against the current tileset's passable tiles, the same tile the game checks (pret `_GetTileAndCoordsInFrontOfPlayer`). Grass tiles and other visible sprites are marked. Passable and grass tables come from `data/tilesets` at the pinned pret commit. Ledges, water, and cave elevation are treated as blocked.
- `src/routine.rs`: budgeted routines for new-game setup, map-view navigation (`navigate_to`: breadth-first planning over walkable steps, re-planned after every step because sprites move, pressing toward doors, warps, and off-view targets when nothing visible is closer), battles (FIGHT with the move under the cursor, with the outcome judged from the last in-battle observation because some scripted battles restore the party afterward), dialogue, settling after warps, tile walking with sidesteps, and continuing a saved game, driven through the worker protocol as the agent owner.
- `src/search.rs`: the starter routes for all four builds, serial and parallel search, delay limits and `--from-delay`, candidate preservation, and in-game save.
- `src/ledger.rs`: the append-only record of what each hunt played, its key, and its counts; `src/interrupt.rs`: the first and second Ctrl-C of a search.
- `src/proof.rs`, `src/session/evidence.rs`, and `src/find.rs`: the input recorder, proof schema 1 with its replay and checks, the published proof and route folders, and the `verify` command.
- `src/stats.rs` and `src/charts.rs`: hunt speed, luck, and DV fairness from a report, and the SVG charts and table in the [hunt analysis](hunt-analysis.md).
- `src/grind.rs` and `src/journey.rs`: the Gen 1 Route 1 grind and the walks between Route 1, Viridian City, and its Pokemon Center.
- `src/catch.rs`: throwing balls from the bag at a matched wild Pokemon.
- `src/cart.rs` and `src/serial.rs`: GB Operator commands, two-read agreement, the save write with backup and read-back, and the POSIX serial transport.
- `src/mcp.rs`: the local MCP server, its bounded tools, and session-folder confinement.
- `src/walk.rs`: whole-map path planning and walking over `Observation::area`, with edge goals, refused tiles, and avoided tiles.
- `src/road.rs`: what the Crystal roads share: settings, memory, the stop after each hop, the count of losses, and what is kept with a checkpoint.
- `src/errand.rs`: the Crystal Mystery Egg errand, chosen hop by hop from the map and the bag.
- `src/rod.rs`: the Crystal road from Route 29 to the Old Rod on SELECT and a stop facing water.
- `src/tree.rs`: the Crystal road from Route 32 to a lead that knows Cut and Headbutt and a stop facing a headbutt tree.
- `src/game/battle_tables.rs`: Crystal moves, species types, and the type chart, generated from pret.
- `src/hunt.rs`: the hunt decision, the Crystal grass step machine, the fishing and headbutt tries, and the explicit catch.
- `src/wild.rs` and `src/wild_hunt.rs`: wild hunts with several workers, what counts as one trial, and how a find gets from a worker into the player's session; the command's rules for undecided finds.
- `src/session/finds.rs`: finds and their states, and which published save settles which find.
- `src/session/hunts.rs`: hunt plans, bringing home what a branch holds, removing the branch, and the recovery of what a killed hunt left.
- `src/egg.rs`: the road to the Day Care and the Odd Egg hunt.
- `src/game/methods.rs` and `src/game/method_tables.rs`: Crystal fish groups, headbutt tree sets, and the Odd Egg table, generated from pret.
- `src/session/keep.rs`: keep record schema 1 and the check that a later save holds the kept Pokemon.
- Session branching (`session::branch`): verified checkpoint copies into new sessions with recorded lineage (session schema 3, or 4 with an import, checkpoint receipt schema 2).
- `src/control.rs`: owner transitions and monotonic control epochs.
- `native/bridge.c`: ABI version 7 <!-- current:abi --> with owned C handles, a Game Boy or Game Boy Advance core chosen by the caller, 1 or 2 MiB Game Boy ROMs and 16 MiB Game Boy Advance ROMs, a cartridge clock pinned to a frame-driven epoch, SRAM returned without the clock footer, an optional headless mode that selects mGBA's dummy renderer, memory-backed ROM/SRAM, per-frame 10-bit `uint16_t` key schedules up to 7200 frames (A=0..Down=7, R=8, L=9; Game Boy cores mask to bits 0..=7), optional pixel conversion, side-effect-free WRAM/HRAM (or EWRAM/IWRAM) reads through `rawRead8`, SRAM cloning, raw engine state save/restore with the previous state and SRAM reinstated on failure, audio capture resampled by mGBA's sinc resampler, and the verified engine revision. It maps only explicit mGBA defaults because `mCoreLoadConfig` would read a user's installed mGBA configuration (BIOS, model, buffers) and change emulation. The Named state API is avoided because loading its embedded SRAM silently masks live save data. No C pointers cross into game-rule code.
- `src/runtime.rs`: reviewed unsafe calls with library/handle lifetime and thread ownership.
- `src/protocol.rs`: protocol version 9 <!-- current:protocol --> (replies name the session game), bounded typed commands/metadata, input schedules (at most 128 segments and 7200 frames, `u16` button masks accepting bits `0..=9` for A..Down, R, and L), checkpoint/restore under control authority, and fixed-size frame, memory, and audio payloads.
- `src/client.rs`: child-process ownership, a narrow OS/locale/temp environment allowlist, five-second watchdog, graceful stop, and forced termination fallback. Provider credentials are not inherited as environment variables; the process is still not a filesystem sandbox.
- `src/worker.rs`: controller checks, schedule execution, observation sampling, checkpoint capture/restore, stable-save sampling, persistence, and failed-save pause.
- `src/desktop.rs`: native rendering, manual input, latest-frame delivery, and a background supervisor. No UI mutex is held during a worker request.
- `src/wall.rs` and `src/replay.rs` (with `src/desktop/replay.rs`): multi-screen RGBA wall composition (`TileSlots` using `try_lock` only on UI) and video-on proof replay window (`brutemon replay PROOF_DIR --rom FILE`).
- `src/skill.rs`, `src/world.rs`, `src/story.rs`, `src/prompt.rs`, and `src/care.rs`: typed skills and deterministic chooser, Crystal 1.1 ROM world graph and cross-map planner, game-neutral story/pocket and fail-closed prompt contracts, and shopping/readiness/care/fixed-encounter contracts.
- `src/game/crystal_facts.rs`, `src/game/crystal_prompts.rs`, and `src/game/crystal_care.rs`: English Crystal 1.1 factual tables kept separate from the game-neutral contracts above.

The wave notes below are historical. Issue states and next steps refer to each recorded revision. For current work, see the [roadmap](../ROADMAP.md) and [acceptance gaps](lets-play.md#current-acceptance-gaps-2026-12-28).

### Wave 1 and 2 additions (2026-12-25)

All items below are merged on `main` (`2e98124`), built from source with no new crate dependencies, no Python scripts, and no binary releases. Evidence distinguishes unit/synthetic tests from ignored real-ROM checks run on Linux.

- **Public repository and GitHub-hosted CI (#198, `0e32c5a`).** The [repository](https://github.com/pueo-labs/brutemon) is public with GitHub-hosted CI only (`ubuntu-latest`, `windows-2025`, `macos-latest`), Private Vulnerability Reporting enabled, `SECURITY.md`, `CONTRIBUTING.md`, PR and issue templates, and `PokéBrute` prose spelling. The superseded legacy Python prototypes (`crystal_brute.py`, `keymap.py`, `crystal_brute_config.json`, `crystal_brute_readme.txt`) and `WIP/` were removed (preserved in git history); unreferenced `requirements.txt`, `crystal_steps.json`, and `validated_keys.json` remain. Fixed the macOS race in `client::tests::a_worker_that_stops_answering_is_not_alive_while_its_process_remains` by replacing `sleep 1` with `exec cat >/dev/null`.
- **Multi-screen wall composer (#196 / #153, `e274396`).** `src/wall.rs` lays out up to 64 screens in a balanced grid, blits RGBA tiles and opaque borders into one reusable framebuffer, converts to one Slint `Image`, and receives frames via lock-per-slot `TileSlots`. Linux release `tests/wall_render.rs` measured 1080p p95 `1.55 ms` (budget `< 8 ms`) and 4K p95 `6.72 ms` (budget `< 16 ms`), keeping `MAX_WALL_SURFACE` at `UHD_4K`. Wired into the desktop starter-hunt show in PR #206 (`7b6f048`).
- **Proof replay window (#197 / #152, `3f9e10b`).** `src/replay.rs` adds `PlaybackMode` (`REPLAY` vs `LIVE`), `ReplaySpeed` (default 1x; 2x/4x/8x mute audio and show real game time), `InputCursor`, `SavedMark`, and `ReplaySession<M>`. `src/find.rs` implements `ReplayMachine`, and `src/desktop/replay.rs` adds `pokebrute replay PROOF_DIR --rom FILE` with a `REPLAY` badge and no forwarded game keys. On a real Crystal 1.1 starter proof (14,599 frames, release Linux), video-on replay matched all 11 `verify` checks at `5,440.9 fps` (batch 1), `5,806.4 fps` (batch 8), and `5,704.8 fps` (batch 60), exceeding the 1,000 fps bar.
- **Deterministic session lock retry (#201, `b729169`).** `src/session.rs` raised `LOCK_RETRY_BUDGET` from 100 ms to 250 ms, extracted `acquire_writer_lock_with_budget`, and replaced the timer sleep in `session::tests::lock_retries_brief_holder_and_refuses_active_owner` with an `mpsc` channel wake on retry 1 (`on_would_block`), keeping all four active-owner refusal assertions intact.
- **Split-stat, KO, PP, and Smokescreen battle policy (#202 / #149, `abe472a`).** Added optional `Stats::special_defense` (`src/observation.rs`, Crystal party `46..48` and battle `28..30`), Gen 1/2 Physical (`0..=9`) vs Special (`20..=27`) split, sequential integer type multipliers, fixed/multi-hit/two-turn handling (`src/game.rs`), `MovePolicy`/`BattlePlan`/`BattleState` with max 2 accuracy drops per trainer opponent (`src/routine.rs`), and ignored `tests/native_arena.rs`. Real Crystal 1.1 paired Azalea rival arena (blank cartridge, Quilava Lv21 vs Croconaw Lv16, 36 fixed waits stride 19 per policy, exact PP counts): `legacy_type_only` `0/36` (0.0%, avg 5,806 frames), `expected_damage` `7/36` (19.4%, avg 6,981 frames), `expected_damage_smokescreen_2` `18/36` (50.0%, avg 8,998 frames, max 2 Smokescreens on Croconaw). Still open: Bugsy/Chikorita arena (earlier runs hit an intercepting gym trainer and a corridor block from `(4, 5)` back to `(4, 15)`).
- **Crystal 1.1 ROM world graph (#200 / #161, `8129afe`).** `src/world.rs` and read-only helpers in `src/game/methods.rs` parse map groups, headers, attributes, connections, warps, tilesets, and block collisions after exact SHA-256 verification, with capability- and gate-aware tile-level Dijkstra routing. Real Crystal 1.1 ROM `tests/native_world.rs` (0.70 s, Linux) parsed `388` maps, `1,312` warps, and `142` connections (`108` open walk, `124` open with all moves), verifying `NEW_BARK_TOWN -> ELMS_LAB` (warp `(6, 3)`), `ILEX_FOREST -> AZALEA_POKECENTER_1F` (warp `(3, 42)`), `VIOLET_GYM -> AZALEA_GYM` (6 steps), `AZALEA_GYM -> GOLDENROD_CITY` (12 steps without Cut, 6 with Cut), and `GOLDENROD_CITY -> INDIGO_PLATEAU_POKECENTER_1F` requiring `surf + waterfall` via `TOHJO_FALLS` (23 steps). Still open: wiring `WorldGraph` into live road navigation.
- **Typed skills and scripted chooser (#199 / #140, #141, `b9ca54d`).** `src/skill.rs` adds typed `Skill`, `Target`, `SkillOutcome` (`WorkerCrashed` kept separate from skill failures), `SkillReport`, `LossDelta`, `verify_fresh_observation_from` (`Catch` verifies party growth and matching species/DVs; `Save` requires a prior `save_revision` baseline with one post-save `flush()` under `Budgeted`), shared `evaluate_preconditions` (`inspect_skills`/`available_skills`, unknown fields never authorize actions or print as zero on `StatePage`), deterministic `choose_skill`/`choose_skill_with`/`choose_skill_or_default`, and Episode 1 Crystal road wiring over `road`/`rod`/`tree`/`egg` without changing default inputs. 14 unit tests pass. Ignored real Crystal 1.1 ROM `tests/native_skills.rs` (release Linux, 88.02 s) passed `poke_balls` (`Done` in 76,491 frames) and `old_rod_ready` (`Done` in 135,150 frames) with 0 faints/losses/blackouts. Still open: full 15-run road matrix and 200+ side-copy refusal sweep.
- **Game-neutral story facts and fail-closed prompts (#203 / #160, #162, `13737c8`).** `src/story.rs` and `src/prompt.rs` define reusable contracts; `src/game/crystal_facts.rs` adds 49 factual event flags, both badge bytes, all four pockets (including 57-byte `wTMsHMs`), `wPokegearFlags`, `wCurDay`, and `SPAWN_INDIGO`; `src/game/crystal_prompts.rs` covers C1, C2, C3, C5, C9, C12, C13, disjoint C14 B2F/B3F, C17, C22 Dragon Shrine, K1, K9 Radio Card, and K13 with fail-closed handover on unknown/ambiguous prompts. Optional `story_facts` and `pockets` keep unread/torn values `None` and report them in `Observation::unknown`. 23 targeted unit tests pass; ignored `tests/native_story_prompts.rs` (Linux, 0.87 s) checked 20/20 live readings inside Crystal's on-screen Pack (`CANCEL` visible) with 0 disagreements with legacy `Story`/`Bag`. Caveat: the local `progress.sav` fixture is an early empty-bag save, so non-empty pocket parsing and live prompt runs across story milestones remain open.
- **Ilex Forest worn-lead return (#204 / #183, `98afe41`).** Fixed `src/tree.rs` (`hop` on `ILEX_FOREST`) to exit `(3, 42)` stepping `RIGHT` into `ILEX_FOREST_AZALEA_GATE` instead of planning to blocked wall `(4, 42)` stepping `LEFT`. 14/14 `tree::tests` pass, including reachability from every walkable tile across Farfetch'd positions `1..=9`, post-herding, and post-Cut from `(15, 15)`. Ignored real Crystal 1.1 ROM `tests/native_roads.rs` `worn_chikorita_in_ilex_forest_reaches_headbutt` (release Linux, 539.41 s under shared host load) passed the exact 211-wait Chikorita reproducer from a blank cartridge. Still open: broader 30-new-waits-per-starter sweep (`Refs #183`).
- **Shopping, gym readiness, team care, and fixed encounters (#205 / #164, `2e98124`).** `src/care.rs` implements `plan_purchase` (hard money floor, `None` on unread money/pockets), closed-loop `buy_at_mart` (`UP`/`DOWN` against displayed `×NN`, normalized matching for accented `POKé BALL`), four-row `check_gym_readiness` checklist, `validate_party_swap`/`plan_party_lead`/`check_teach_tm_hm`, and checkpoint-backed `run_fixed_encounter`. `src/game/crystal_care.rs` provides factual Crystal 1.1 item IDs/prices, HM move IDs, Falkner/Bugsy targets, Whitney guidance, and Sudowoodo/Red Gyarados specs. Verified by 9 synthetic unit tests only. Still open: live menu drivers for party swap/TM-HM teaching, live Crystal mart and encounter runs, and the 50-copy Lake of Rage Red Gyarados benchmark (`Refs #164`).

### Wave 3 additions (2026-12-25)

All items below are merged on `main` (`6af5b42`, after the Wave 1 and 2 docs sync in PR #207 `f2beae0`), built from source with `#![forbid(unsafe_code)]`, zero new crate dependencies, zero Python scripts, and no binary releases. No native ABI, worker protocol, or observation schema version changed. Evidence below separates ignored real-ROM checks (Linux, `--release` where noted) from synthetic/unit foundations.

#### Real-ROM verified on Linux

- **Starter-hunt show (#206 / #154, `7b6f048`).** Adds optional `AttemptDot` telemetry on `search::Progress` (disabled in CLI/headless) and `src/desktop/show.rs` with incremental RGBA `DotMapCanvas`, sampled-games `HuntWall`/`WallSampler` over `pokebrute::wall`, cumulative baseline odds, near misses, non-flashing celebration, 1x `ReplaySession` replay, optional Crystal nickname typing, ledger/proof publishing, and `Stop search`/`T`-only hunt guard (wired across `src/desktop.rs`, `src/desktop/tasks.rs`, `src/desktop/view.rs`). Real Crystal 1.1 ROM (`--release`, Linux): `crystal_nickname_and_proof_round_trip` passed in `5.81 s` (typed `EMBER` via button presses and published 1 proof); `paired_show_throughput_crystal` (5 pairs x 60,000 attempts on a busy shared host, load average ~29.7 on 16 cores) measured 8 workers `492.8/s` off vs `500.6/s` on (`-1.59%` drop) and 12 workers `472.7/s` off vs `459.9/s` on (`2.71%` drop), both within the 10% limit. Still open: manual 5-viewer comprehension check and non-Crystal nickname keyboard layouts.
- **Field-move helpers and puzzle solvers (#208 / #165, `2b0f384`).** `src/puzzle.rs` adds badge-gated field-move helpers, ice-sliding solvers, closed-loop boulder push search, and switch-order BFS (with `> 32` switch guard and Crystal ledge start-tile check); `src/game/crystal_puzzles.rs` stores factual English Crystal 1.1 coordinates. Real Crystal 1.1 ROM `tests/native_puzzles.rs` (`0.21 s`, Linux) solved Ice Path 1F, Ice Path B1F (boulders 2 and 3 into hole 2, then hole 3), Cianwood Gym (3 pushes), and Blackthorn Gym 2F (4 pushes west, 14 pushes south) directly from ROM collisions. Still open: live in-game drivers for Surf, Whirlpool, Waterfall, and Fly, plus live 10/10 puzzle and 20/20 Ice Path runs.
- **Same-map blackout counting and early leg stop (#209 / #182, `c6fb375`).** Exposes `road::Losses::see` as `pub(crate)`, stops `errand::leg` early on same-map blackouts (money loss or in-battle spawn reset), and wraps `tree::learn_headbutt_with` in `CountBlackouts`. Real Crystal 1.1 ROM `tests/native_blackouts.rs` (`--release`, Linux, 15 fixed waits across 3 starters, 5 per starter): `14/15` reached Headbutt with `1/15` intentional wild shiny stop on Route 31 (`Cyndaquil` wait 85, `112,510` frames, 1 blackout). Compared to the `#149` battle policy alone, completed 14 fell from `44/14` (`3.14/run`, avg `526,159` frames) to `35/14` (`2.50/run`, avg `518,068` frames); all 15 fell from `45/15` (`3.00/run`, avg `498,582`) to `36/15` (`2.40/run`, avg `491,031`). The earlier 30-run baseline was `152/30` (`5.07/run`). Reproducer `Totodile` wait 51 fell from 10 same-map `AZALEA_TOWN` blackouts (`480,624` frames) to 1 blackout (`428,054` frames).
- **Branch checkpoint adoption and divergence measurements (#212 / #142, #143, #144, `1c06efa`).** Adds `Session::adopt_checkpoint` in `src/session.rs` (lineage, no symlinks, matching ROM/engine/save, `save_revision == 0`, no rollback), `tests/native_adoption.rs`, `tests/native_measurements.rs`, and [measurements](measurements.md). Real Crystal 1.1 ROM (`--release`, Linux):
  - `#142` adoption: `20/20` runs, `60/60` joints matched byte for byte (`state.bin` and `save.sav`) replayed from power-on (`72,665` to `185,432` frames, `600`-frame IPC chunk cap, `647.83 s` wall time).
  - `#143` Bugsy 96-copy divergence (`Cyndaquil`, Lv 19 Quilava, checkpoint frame `280,237`, 4 workers, `282.5 s`): `96/96` distinct by `(HP story, frame length)` and by HP story alone (`69/96` by frame length alone); `96` wins, `0` losses, winning HP left min/median/max `36 / 58 / 61`.
  - `#144` starter `256 x 256` arrival and wait split (`Cyndaquil`, 6 workers, `553.5 s`, 0 respawns): `64 x 64` subset `3,969` distinct DVs (fair-dice expected `3,970.7`, `127` equal pairs); full `256 x 256` (`65,536` tries) `41,157` distinct DVs (`99.35%` of expected `41,426.8`), `33,414` equal pairs, `9` shinies (expected `8.0`), `2` perfect shinies (`15/10/10/10`, expected `1.0`). Still open: multi-arrival scheduling inside `starter-search`.
- **LeafGreen 1.0 live reader and Gen 3 battle tables (#216 / #172, `0bb4ab9`).** Adds `Gen3PartyDetail` (`src/game/gen3.rs`), a 17-type Gen 3 chart and core move table (`src/game/gen3_battle.rs`), and tear-safe dynamic-pointer reading in `src/game/leafgreen_live.rs` (two agreeing checksum-verified decodes, never reads `gRngValue`, `CB2_BATTLE_MAIN`-gated battles, exact `u16` handling with unknown reporting). Real LeafGreen 1.0 ROM `tests/native_leafgreen_live.rs` (`1.06 s`, Linux) verified 20/20 settled live reads past Quest Log playback (`map (3, 3)`, `items=3`, `key_items=5`, `tm_hms=2`) and pointer-shift tearing rejection. Still open: GBA L/R buttons (separate ABI/protocol PR), 10,000-sample / 200-door / 50-battle stability benchmark, and 500-battle menu evaluation.
- **Emerald 1.0 live reader and Gen 3 campaign DAGs (#218 / #173, #174, `da03dc5`).** Adds tear-safe `src/game/emerald_live.rs` (reusing `leafgreen_live` helpers, dynamic pointers, split Hoenn badges, `CB2_BATTLE_MAIN`-gated battles), plus factual `src/game/leafgreen_campaign.rs` (`LG1..LG17`) and `src/game/emerald_campaign.rs` (`EM1..EM19`, `EM15` `fanout_copies=20`). Real Emerald 1.0 ROM `tests/native_emerald_live.rs` (`0.82 s`, Linux) verified 20/20 settled live reads (`in_overworld=true`, `control=true`, `map (13, 6) x=7 y=4`, `money=999999`, `badges=255`, `party_len=1`), fail-closed bag rejection on mismatched keys, and pointer-shift tearing rejection. Still open: GBA L/R buttons, live Emerald battle verification, Gen 3 ROM world map parsers, double battles/Dive/currents, 20-run Seafloor Cavern test, and power-on-to-credits runs.

#### Synthetic and unit-tested foundations (live real-ROM runs still open)

- **Campaign DAG and Crystal 1.1 milestone tables (#210 / #166, #167, `f9298a2`).** `src/campaign.rs` defines three-valued `ProofPredicate` (`EventFlag`, `JohtoBadge`, `KantoBadge`, `PokegearFlag`, `IndigoFlyUnlocked`, `All`, `Any`), cycle/prereq validation, and readiness delegation to `care::check_gym_readiness`. `src/game/crystal_campaign.rs` encodes 25 Johto (`C1..C25`) and 15 post-game Kanto (`K1..K15`) milestones cross-checked against `CRYSTAL_FLAGS`, `CRYSTAL_MAPS`, and `CRYSTAL_PROMPTS`. Unit tests only; live Episodes 2-11, 100-copy Indigo Plateau Lv 50 League benchmark, power-on-to-credits replay, and 100-copy Lv 75 Red benchmark remain open.
- **Opt-in battle cures, heals, switches, and move learning (#211 / #163, `7ea86c6`).** Adds Crystal 1.1 `CRYSTAL_CURE_ITEMS` and `CRYSTAL_HEAL_ITEMS` (`src/game/crystal_care.rs`, checked against `ItemNames`), `find_move_id` (`src/game.rs`), and opt-in rules behind `BattlePlan` (`src/routine.rs`). `BattlePlan::DEFAULT` remains `BattlePlan::SMOKESCREEN`. Synthetic/unit tests only (78/78 targeted tests); the 200-copy level-28 Morty paired benchmark awaits an Episode 2 road and Morty checkpoint.
- **Exact-frame replay takeover, flash limiter, and clean 1080p capture (#213 / #156, #159, `326e9b6`).** `src/flash.rs` implements a rolling 1,000 ms flash limiter (16x12 grid, 25% area threshold, default 3 reversals/s or 1/s with reduced motion). `src/takeover.rs` branches `TakeoverSession` from an untouched `ReplaySession`. Desktop/replay wiring adds reduced motion, a chrome-free 1080p local capture layout (zero sockets; no public-streaming claim), and `T`-only takeover in `pokebrute replay`. Verified on synthetic 4-10 Hz strobes, byte-identical walking frames, and 20 deterministic `HashMachine` takeover moments (`< 100 ms` badge switch). Still open: real-ROM 20-moment takeover and on-disk branch persistence (`#156`), plus 10-minute live OBS capture and ffmpeg export (`#159`).
- **Multi-milestone run proof, shiny hold, and stuck recovery (#214 / #147, #148, #150, `25b583d`).** Adds schema-3 `RunProof` (`src/run_proof.rs`, leaving `proof::Proof` v1/v2 intact; names exact first failing milestone on mid-run input flip), `ShinyHoldStore` (`src/shiny_hold.rs`), and `ProgressFingerprint` + 8-tier `RecoveryTier` ladder (`src/stuck.rs`, `STUCK_DECISION_THRESHOLD = 6`, failing closed at `HandOverToPlayer`). Synthetic unit tests only (10 staged failures with 8 recovered, 15 healthy runs with 0 false alarms, shiny in every segment held, single middle flip naming the milestone). Live road wiring remains open.
- **Offline decision table and sealed-split promotion gate (#215 / #168, #171, `1d0d3db`).** Adds game-neutral `src/eval.rs` (`DECISION_TABLE_SCHEMA = 1`, `Split::Open` vs `Split::Sealed`, exact integer basis-point scoring, inert-decision counting, `PromotionVerdict`) and ignored `tests/native_decision_table.rs`. Synthetic unit tests only (4/4); `tests/native_decision_table.rs` has not yet run on the real Crystal 1.1 ROM. The 300-decision / 30-run / 100-playout table (`#168`) and live 400-segment model evaluation (`#171`) remain open.
- **Story view and fan-out family tree presenters (#217 / #155, #157, `a6c8510`).** Adds `src/desktop/story_view.rs` (`StoryPacer`, `StoryPresenter`, `render_story_board`) and `src/desktop/fanout_view.rs` (`FanoutStage`, validated `FamilyTree`, `EffectQueue` enforcing `1,400 ms` delay and zero strobing, `render_fanout_board`), wired as mutually exclusive More-menu overlays labeled `(DEMO DATA)` and hidden during clean 1080p capture. Synthetic unit tests and geometric offscreen previews only; live Crystal Episode 1 / `fanout.rs` wiring, watched Episode 1 run (`#155`), and 5-viewer 10-second comprehension check (`#157`) remain open.
- **Loopback-only local model client and budget evaluator (#219 / #169, #170, `32e6732`; Windows mock fix #221, `615f9c1`).** Adds `src/local_model.rs` (strict `http://` loopback-only URLs `127.0.0.1`, `[::1]`, `localhost`; explicit opt-in; bounded `Content-Length`/chunked HTTP/1.1; Ollama/llama.cpp envelopes; `ModelPermission::{Say, Propose, Choose}`; `PlanProposal` validators; random sweep + promotion gate; paired worker-slowdown budget evaluator). PR #221 fixed a Winsock TCP RST race in `spawn_mock_http` by draining request headers/body and calling `shutdown(Shutdown::Write)` before drop. Synthetic loopback mocks and table unit tests only; no local model server was started, so the 30-minute 12-worker thermal check (`#169`) and 8-plan / 300-400-try held-out play comparison (`#170`) remain open.
- **Crash-safe fan-out layer engine and paired contest harness (#220 / #145, #146, `6af5b42`).** Adds `src/fanout.rs` (healed standing-still `SafeFact` comparison; strict order no losses > rare finds > strong stats > time; up to 8 mixed slots plus held rare-find/player-marked runs; `TrainMoreOrStepBack` when `< 4` pass; symlink-safe atomic `LayerPlan` persistence via `session::durable`; `7/8` equal-frame `judge_paired_contests` bar) and ignored `tests/native_fanout_contest.rs`. Synthetic unit tests only (crash injection, symlink refusal, 5-starter comparison, 7/8 contest gate); live 8-contest real-ROM execution remains deferred.

### Wave 4 additions (2026-12-25)

All four PRs below are merged on `main` (`d24908e`, after the Wave 3 docs sync in PR #222 `2aaa3ad`), built from source with `#![forbid(unsafe_code)]`, zero new crate dependencies, zero Python scripts, and no binary releases. No native ABI, worker protocol, or observation schema version changed. All real-ROM measurements ran on Linux (`--release`) against a user-supplied English Crystal 1.1 ROM.

- **20-moment Crystal takeover, live show wiring, and Let's Play start card (#223 / #155, #156, #157, #158, `97373d6`).** Adds `tests/native_takeover.rs` (`#[ignore]`), wires `StoryPresenter::update_from_observation` (in `src/desktop.rs` / `src/desktop/story_view.rs`) and `FanoutPresenter::from_layer_plan` (reading `fanout-plan.json` outside the UI mutex in `src/desktop/fanout_view.rs`, keeping `(DEMO DATA)` explicitly labeled when absent), and adds the **Let's Play** card plus keyboard-accessible inline **Tools** bar on `StartWindow` (`src/desktop/start.rs`, `src/desktop/view.rs`; no public-streaming claim). Real Crystal 1.1 ROM (`14,609`-frame starter proof, video worker): `20/20` pseudo-random moments matched `frame`, `WRAM/HRAM`, `save.sav`, and all `92,160` RGBA8 pixels with `0` parent/sibling mutations; `owner_badge` switched in `80 ns..942 ns` (author) / `70 ns..6.69 us` (independent review), both `< 100 ms`; disk `session::branch` took `11.3..96.7 ms`. Honest `state.bin` note: `17/20` were byte-identical; `3/20` differed in `106..134` bytes strictly inside mGBA renderer cache offsets `168..607` while `mem_eq`, `save_eq`, `px_eq`, and `frame` matched identically. Still open: interactive replay-window branch persistence, full unattended Episode 1 playback from the start card, and 5-viewer comprehension checks.
- **Live `WorldGraph` navigation and Crystal 1.1 Poke Mart shopping (#225 / #160, #161, #162, #164, `2e11d50`).** Adds `WorldGraph::follow_route` in `src/world.rs` (including the `0..=max_hops` exact-budget fix and unit test), adds `shop_at_mart` in `src/care.rs`, fixes 4 live Crystal 1.1 `buy_at_mart` bugs (stale item-menu transition wait with `qty_confirmed` money-floor re-check, `rsplit_once('▶')` for side-by-side `YES/NO` rows, mart-font `"POK  BALL"` matching scoped to `src/care.rs`, and `CANCEL -> B -> BUY` rewind), and adds `tests/native_live_care.rs` (`#[ignore]`). Real Crystal 1.1 ROM (`26.87 s` author / `27.05 s` independent review): planned `ROUTE_29 -> CHERRYGROVE_CITY -> CHERRYGROVE_MART (23, 3)` from the ROM, verified `decide_crystal_prompt` returns `HandOver { reason: UnmappedPrompt }`, bought `POTION x2 + POKE BALL x1 = 800` (`money_after=2500 >= floor 1000`), verified `20/20` non-empty `items`/`balls` pocket, legacy `Bag`, and `StoryFacts` readings, and flipped `check_gym_readiness` from `NeedsWork` to `Ready` while honestly reporting `falkner_ready=false` (Lv 8 vs Lv 14). Still open: Violet Mart, mid-game medicine targets, non-empty `tm_hms`, and live scripted quiz prompts.
- **Live Episode 1 multi-milestone run proof and side-copy refusal sweep (#224 / #147, #148, #150, #140, #141, `a1add94`).** Adds `src/episode.rs` (`EpisodeRecorder` wiring `RunProof` v3, `BadgeSideSave`, `shiny_hold`, and `stuck`, plus frame-preserving input-flip helpers), forwards `Driver::sampled` on `road::Run` (`src/road.rs`), and adds `tests/native_run_proof.rs` (`#[ignore]`). Real Crystal 1.1 ROM (`190.08 s` author / `190.80 s` independent review, Cyndaquil): recorded `poke_balls@76493`, `zephyr_badge@172975` (with real `session::branch` `BadgeSideSave`), and `old_rod_ready@204247` (`0` losses); passed `12/12` side-copy refusals (`frames_spent=2` zero-key sample only); unmodified chunked power-on replay (`WorkerMachine`, 600-frame requests) matched all 3 milestones (`204,247` frames) and final save byte for byte; flipping one middle input (`frame=124725`, `16 -> 32`) failed `verify_run` and named `first_failed=zephyr_badge@172975` (index `1`). Still open: extending through `hive_badge` / full Episode 1, live wild shiny road encounters (`#148`), and live stuck recovery (`#150`).
- **Real Crystal 1.1 Bugsy paired arenas and 252-playout decision-table pilot (#226 / #149, #168, `d24908e`).** Updates `tests/native_arena.rs`, `tests/native_decision_table.rs`, and [measurements](measurements.md) (sections 4 and 5; zero `src/` changes). Real Crystal 1.1 ROM:
  - `azalea_bugsy_paired_arena` (`Cyndaquil`, frame `291,795`, `99.87 s` author / `188.53 s` independent review, Lv 19 Quilava vs Lv 16 Scyther): `36/36 (100.0%)`, HP `41 / 51 / 58`, avg `5,674` frames, `142` Embers across all 3 policies (`both_win=36`).
  - `azalea_bugsy_chikorita_paired_arena` (`Chikorita`, frame `452,319`, `139.51 s`, Lv 24 Bayleef vs Lv 16 Scyther): `legacy_type_only` `7/36 (19.4%)`, `expected_damage` `4/36 (11.1%)`, `expected_damage_smokescreen_2` `4/36 (11.1%)` (`both_win=2, other_only=2, base_only=5, both_lose=27`; Bayleef lacks Smokescreen, and the gap is within `n=36` sampling noise).
  - `pilot_decision_table_scores_deterministically` (`3` starters x `7` options x `12` fixed waits = `252` playouts, `811.08 s`): `decisions=3`, `sealed=2`, `script_regret=29.16`, `random_regret=50.00`, `inert=0` (`beat_gym`: Cyndaquil `12/12`, Totodile `5/12`, Chikorita `0/12`). Honest caveat: raw `SkillOutcome::Done` rewards short `travel` options over `beat_gym`, so the full 300-decision table must score against a common downstream milestone/horizon.

#### Remaining open follow-ups

- Standalone GBA `L`/`R` buttons PR (requires bumping native ABI `6 -> 7` and worker protocol `7 -> 8`).
- Owner-gated Gen1Recomp integration (`#187`-`#192`, separate GPLv3 + Section 7 distribution decision).
- Long unattended real-ROM campaigns and evaluations: 30-new-waits-per-starter Ilex sweep (`#183`), `Totodile` Bugsy arena, full Episodes 2-11, 200-copy level-28 Morty paired benchmark (`#163`), 100-copy Indigo Plateau League and Red benchmarks (`#166`, `#167`), 300-decision horizon-scored table (`#168`), live 10-minute OBS capture and ffmpeg export (`#159`), live local-model server timing (`#169`, `#170`, `#171`), and 5-viewer comprehension checks (`#154`, `#157`).

### Wave 5 additions (2026-12-25)

All five PRs below are merged on `main` (`357680c`, after the Wave 4 docs sync in PR #227 `91aa055`), built from source with zero new crate dependencies, zero Python scripts, `#![forbid(unsafe_code)]` outside `src/runtime.rs`, and no binary releases. PR #230 bumped native bridge ABI `6 -> 7` and worker protocol `7 -> 8` (observation schema stays `4`). Real-ROM measurements ran on Linux (`--release` where noted) against user-supplied English Crystal 1.1, LeafGreen 1.0, and Emerald 1.0 ROMs.

- **Live desktop Episode 1 runner, persistent replay takeover, and Tools Escape polish (#228 / #155, #156, #157, #158, `762bffa`).** Adds `tasks::watch_episode_one` in `src/desktop/tasks.rs` and `src/desktop.rs` (`4x`/`1x` pacing, `T`-only takeover, `EpisodeFlagGuard` restoring `previous_speed`, `driver.still_agent()?` exit and `SkillOutcome::HandedBack` early return, final snapshot hash via `SearchDriver::memory`, zero UI mutex held during emulation/IPC/disk reads), sibling `takeover-branches` `session::branch` isolation in `src/desktop/replay.rs` (canonicalizing and refusing roots inside `origin.session_dir`), `Escape`-to-close Tools menu focus return (`src/desktop/view.rs`, `src/desktop/start.rs`), and unclipped live story option labels (`src/desktop/story_view.rs`). Verified with `47/47` targeted display-unset desktop tests (including real `session::branch` parent-isolation check) and synthetic offscreen renders; manual windowed playback of a full live Crystal Episode 1 session remains QA follow-up.
- **Full Episode 1 `RunProof` v3, `pokebrute episode` CLI, and short-wait starter search (#229 / #140, #141, #144, #147, `2833c02`).** Adds `#144`'s `256 x 256` short-wait grid (`SHORT_WAIT_MAX_FRAMES=510` / `8.54 s`) in `src/search.rs`, `--short-wait` on `pokebrute starter-search` with atomic CAS attempt-budget reservation across workers, and `pokebrute episode` in `src/main.rs` writing symlink-safe atomic schema-3 `run-proof.json` and `fanout-plan.json` with badge side branches and distinct `faints`/`lost_battles`/`blackouts` counts (`RunCandidate.losses = blackouts`). Real Crystal 1.1 ROM (`--release`, Cyndaquil):
  - Full 5-milestone `tests/native_run_proof.rs` (`359.57 s`): `poke_balls@76493`, `zephyr_badge@172975` (`BadgeSideSave`), `old_rod_ready@204247`, `hive_badge@301585` (`BadgeSideSave`), `tm_headbutt@540851` (`LossDelta { faints: 2, lost_battles: 2, blackouts: 2 }`); `20/20` side-copy refusals; byte-identical power-on replay (`540,851` frames); middle-input flip (`frame=124725`, `16 -> 32`) named `first_failed=zephyr_badge@172975` (index `1`, `total_failed=4`).
  - CLI smokes: `starter-search --short-wait --attempts 4 --workers 2 --target best` (`arrivals_played: 1, attempts: 4, distinct_outcomes: 4`); `episode --until poke-balls` (`frames: 76493`, `losses: { blackouts: 0, faints: 0, lost_battles: 0 }`).
  Still open: full `65,536`-attempt CLI run and multi-candidate Episode 1 fan-out execution.
- **GBA `L` and `R` shoulder buttons (#230 / #172, #173, #174, `b69bee4`).** Widens button bitmasks from `u8` to `u16` (mGBA order `A=0..Down=7, R=8, L=9`) across `native/bridge.c` (ABI `6 -> 7`), `src/runtime.rs`, `src/protocol.rs` (protocol `7 -> 8`, rejecting bits outside `0..=9`), `src/worker.rs` (masking `0x00FF` on GB cores), `src/handoff.rs`, `src/desktop/gamepad.rs` (`AtomicU16`, shoulder triggers), `src/desktop.rs`, and `src/desktop/view.rs` (`Q=L`, `E=R`). Keeps `src/proof.rs` Gen 1/2 `u8` proofs backward-compatible with `gb_segments` pre-validation (failing closed before running any frame or mutating recording logs). Real-ROM `tests/native_gba_buttons.rs` (`5.92 s` independent review / `8.31 s` author): LeafGreen 1.0 (`held_hits(L=2, R=2, L|R=2)`, `settled_diff_px(L=3165, R=3165)`, `L_vs_R_held_diff=true`) and Emerald 1.0 (`held_hits(L=2, R=2, L|R=2)`, `L_vs_R_held_diff=true`), plus `1 << 10` rejection on `Run` and `Step`. Still open: physical gamepad trigger and interactive window `Q`/`E` manual checks.
- **Live Crystal 1.1 Episode 2: Goldenrod Plain Badge and Squirtbottle (#231 / #161, #162, #164, #166, `3682980`).** Adds `src/goldenrod.rs` (wiring `WorldGraph::follow_route`, `care::shop_at_mart`, `check_gym_readiness`, `decide_crystal_prompt`, `StoryFacts`/`CRYSTAL_CAMPAIGN`, `BattlePlan`, and live `obs.area` wandering NPC tracking) and `0x76` left warp carpet handling in `src/world.rs`. Real Crystal 1.1 ROM `tests/native_episode2.rs` (`--release`, Cyndaquil, `96.11 s` author / `84.90 s` independent review): blank cartridge -> `DAY_CARE` Lv 23 -> Goldenrod Pokecenter -> Dept. Store 2F (`shop_spent=2400`) -> `GOLDENROD_GYM` (`gym_attempts=1`, `lead_lv=27`, `plain_badge=true`, `c1=Done`, `c1_whitney_second_talk`; honest `readiness_before_gym` `potions:NeedsWork(3/5)`) -> Route 36 (`c2_floria_route_36`) -> `GOLDENROD_FLOWER_SHOP` wandering Floria + owner (`c2_flower_shop_squirtbottle`, `got_squirtbottle=true`, `lead_lv=28`, `c2=Done`). Still open: `Chikorita`/`Totodile`, `C3` Sudowoodo, and Dept. Store shopping for 5 Super Potions (`whitney_readiness().ready == true`).
- **Common-horizon eval scoring, `Totodile` Bugsy arena, and `Chikorita + Potions` arena (#232 / #149, #163, #168, `357680c`).** Adds `HorizonScore`/`HorizonTrial`/`OptionOutcome::from_horizon` (`8_000 + 2_000 * remaining / horizon` exact integer bps for clean milestone wins, `0` otherwise) and `DecisionTable::require_common_horizon` in `src/eval.rs`, updates `tests/native_decision_table.rs`, `tests/native_arena.rs`, and [measurements](measurements.md). Real Crystal 1.1 ROM (`--release`):
  - `azalea_bugsy_totodile_paired_arena` (frame `365,001`, Croconaw Lv 23 HP `70/70`, `145.43 s` author / `109.17 s` independent review): `35/36 (97.2%)`, HP `5 / 40 / 59`, avg `7,727` frames, `268` Water Guns across all 3 policies (`both_win=35, both_lose=1`).
  - `azalea_bugsy_chikorita_potions_paired_arena` (`182.84 s`, Bayleef Lv 22 chipped to `21/66` HP): `WorldGraph` routed to `AZALEA_MART`, `shop_at_mart` bought `4` Potions (`1,200` yen, `1 -> 5`, `money_after=3,913`); `with_heals` consumed `56` Potions (`+2,657` frames survival, `+47` attacks vs `expected_damage_smokescreen_2`), `0/36` across all 3 policies from `21/66` HP.
  - Common-horizon `hive_badge` pilot (`3` starters x `7` options x `12` waits = `252` playouts, `HORIZON_FRAMES=60,000`, `1,385.30 s`): `open=1` (`chikorita`) `script_regret=7.68, random_regret=0.00`; `sealed=2` (`cyndaquil`, `totodile`) **`script_regret=0.19` vs `random_regret=30.20`** (`30.01`-pt separation, `inert=0`; `totodile beat_gym` `11/12`, `8,270 bps` vs `travel` `2/12..5/12`, `1,546..3,856 bps`). Honest caveats: full-HP `Chikorita + Potions` run remains unmeasured, and pilot remains `3` decisions x `12` waits (`252` playouts) vs `#168`'s `300`-decision / `30`-run / `100`-playout target.

#### Remaining open follow-ups (after Wave 5)

- Owner-gated Gen1Recomp integration (`#187`-`#192`, separate GPLv3 + Section 7 distribution decision).
- Manual QA checks: physical gamepad shoulder triggers and interactive window `Q`/`E`, live windowed Episode 1 playback, and 5-viewer comprehension checks (`#154`, `#157`).
- Long unattended real-ROM campaigns and evaluations: 30-new-waits-per-starter Ilex sweep (`#183`), full-HP `Chikorita + Potions` Bugsy run, Episode 2 `Chikorita`/`Totodile`/`C3` Sudowoodo/5 Super Potions, full Episodes 3-11, 200-copy level-28 Morty paired benchmark (`#163`), 100-copy Indigo Plateau League and Red benchmarks (`#166`, `#167`), 300-decision horizon-scored table (`#168`), full `65,536`-attempt `--short-wait` CLI run, live 10-minute OBS capture and ffmpeg export (`#159`), and live local-model server timing (`#169`, `#170`, `#171`).

### Wave 6 additions (2026-12-26)

All five PRs below are merged on `main` (`abfc794`, after the Wave 5 docs sync in PR #233 `d480d5c`), staying on ABI `7`, protocol `8`, observation schema `4`, and Rust toolchain `1.101.0`, built from source with zero new crate dependencies, zero Python scripts, `#![forbid(unsafe_code)]` outside `src/runtime.rs`, and no binary releases. Real-ROM measurements ran on Linux (`--release`, `--no-default-features`) against user-supplied English Crystal 1.1 and LeafGreen 1.0 ROMs.

- **Desktop live fan-out polling, Let's Play prefs, status badge, and 36k-frame flash stress test (#234 / #155, #157, #158, #159, `4deef54`).** Replaces trailing `0` with `OK` in `src/desktop/story_view.rs` (`format_status_badge`), adds Goal/Value selectors (`LetsPlayPrefs`, `EpisodeGoal::Episode1Headbutt`) on `StartWindow` wired into `watch_episode_one`, adds `poll_fanout_plan` reading `session/fanout-plan.json` strictly outside the UI mutex with a right-hand `LIVE LAYER SUMMARY` panel and cut-line label `CUT LINE (BELOW = NOT IN 8 SLOTS; SHINIES HELD)`, updates the LeafGreen/Emerald caption to note `L/R` keys landed (`(no full story co-play yet)`), and adds a deterministic 36,000-frame (10-minute @ 60 fps equivalent) flash stress test in `src/flash.rs` (`0` blank frames, `< 1%` drops, `<= 3` reversals/s WCAG 2.3.1, `0` dimmed walking pixels, active limiting on 10/15 Hz strobes). Caveat: the 36k test uses synthetic 160x144 frames with a simulated 1080p middle-scanline blit, not live OBS capture.
- **Safe-Rust live LeafGreen 1.0 overworld and wild-battle loop (#235 / #172, #173, `5f17a55`).** Adds `src/game/leafgreen_play.rs` (exported from `src/game.rs`) and ignored `tests/native_leafgreen_play.rs` (zero memory writes, never reads `gRngValue`, honors `POKEBRUTE_*` env vars). Reads `gBackupMapLayout`, ROM `metatileAttributes`, cardinal `gMapHeader.connections`, and active non-player `OBJECT_EVENTS`; stays inside map interior avoiding warps; waits for `Ram::moving()` to clear; learns directed blocked edges on stalls/loops; gates battles solely on `CB2_BATTLE_MAIN`; drives the 2x2 battle cursor via `leafgreen_live::choose_leafgreen_move`; and uses `B, B, A` during `BattleControl::Waiting` to break Gen 3's two-step move-learn prompt loop. Real LeafGreen 1.0 (`13.36 s` author / `8.77 s` independent review): `(3, 3) (23, 6)` -> west exit `(3, 22)` `(87, 15)` (84 tall grass tiles), `10,912` frames, `667` snapshots, `5` grass steps, `34` stuck edges learned, `unique_sb1_ptrs=3`, `unique_sb2_ptrs=3`, `unique_keys=3`, live wild species `19` Lv `10` battle (`battle_type_flags=4`, `battle_moves_chosen=1`, `936` battle frames, `returned_to_overworld=true`), and `stale_flags_seen_outside_battle=true` with final `battle=None in_overworld=true control=true`. Does not claim full LeafGreen story co-play.
- **Live multi-worker Episode 1 fan-out runner and Odd Egg proof (#236 / #83, #145, #146, `907baa5`).** Hoists `is_party_healed` (skipping `mon.egg`) and `heal_in_azalea` into `src/episode.rs`, adds `FanoutLayerConfig`/`run_fanout_layer` with durable `fanout-plan.json` crash resume, adds `--fanout N --workers W` (`1..=64`, forking at `AZALEA_GYM` for `--until hive|headbutt`) to `pokebrute episode` in `src/main.rs`, adds `hunt::play_odd_egg`, and adds ignored `tests/native_fanout_live.rs` and `tests/native_odd_egg.rs`. Real Crystal 1.1 (`--release`):
  - `live_azalea_fanout_layer_mixed_slots_and_crash_resume` (`104.52 s` author / `84.42 s` independent review): `FANOUT_DOOR frame=284811`, `12/12` passed, `healed=true`, `still=true`, `losses=0`, `resumed=true`, `kept=7`, `held=0`, `dropped=5`, `action=Advance`.
  - CLI smoke `pokebrute episode --until hive --fanout 4 --workers 2`: `passed=4 kept=4 held=0 action=advance resumed=false workers=2`, `301,585` frames, `0` losses.
  - `matched_budget_paired_comparison_whole_vs_door_tree` (`354.2 s`): `whole_runs=2 whole_clean=1 whole_frames=593,088` vs `tree_copies=17 tree_clean=17 tree_frames=575,499`, `winner=whole` (`stats=2179 frames=286,437` vs `stats=2176 frames=306,043`). Caveat: `n=1` pair, not #184's 8-contest study.
  - `tests/native_odd_egg.rs` (`124.70 s` author / `194.14 s` independent review): `arrived_frame=363,847`, refused unsupported targets with `0` frames spent, `attempts=5`, `distinct=2`, hatched shiny species `238` `2/10/10/10` at `delay=4` (`odds="14 in 100. ..."`).
- **Live Crystal 1.1 Episode 3: Sudowoodo through Fog Badge (#237 / #161, #162, #164, #166, `e0fa44b`).** Adds `src/ecruteak.rs` (exported from `src/lib.rs`), allows `WorldGraph` to walk across warps that are both in `blocked_warps` and on `TileKind::Floor` (with regression unit test in `src/world.rs`), adds reusable `ecruteak_gym_pit_tiles` (filtering `TileKind::Pit` `0x60` to skip Crystal 1.1's leftover `0x00` warp `8` at `(6, 7)`) and `reach_morty_checkpoint`, fixes `run_episode3` to check `lead_level(&after_c5)` instead of stale pre-`C3` `obs`, and adds ignored `tests/native_episode3.rs`. Real Crystal 1.1 blank cartridge (`Cyndaquil`, `155.12 s` author / `129.65 s` independent review): `ep2_done` (`GOLDENROD_FLOWER_SHOP`, Lv `28`), `C3` Sudowoodo defeated (`attempts=1`, `5,362` frames, `c3_sudowoodo_water`), `C4` Burned Tower rival + beasts + Eusine + ladder `(7, 15)`, `C5` `5` Kimono Girls + `HM03 Surf` (`surf_prompt_rules=[]` caveat: gentleman grants without a `Yes/No` prompt), `C6` Ecruteak Gym `29` pit tiles avoided, `train_battles=0`, `morty_attempts=2`, `lead_level=33`, `C3=Done C4=Done C5=Done C6=Done`. Still open: `Chikorita`/`Totodile` runs, Morty paired arena (`#163`), and Episode 4.
- **30-wait Chikorita, full-HP Bugsy, Whitney heal fix, and 2-point eval (#238 / #149, #163, #168, #183, `abfc794`).** Updates `choose_heal_item` in `src/routine.rs` to rank qualifying heals by HP-fit tier with low waste and `entry.amount.map_or_else(|| max_hp.max(500), u32::from)` sorted by `(tier, entry.amount.is_none(), entry.cures_status, nominal)` so `HYPER POTION > MAX POTION > FULL RESTORE` when `max_hp < 200` (`BattlePlan::DEFAULT` remains `SMOKESCREEN`), adds `worn_chikorita_ilex_30_waits`, full-HP Bugsy, and `goldenrod_whitney_paired_arena` to `tests/native_arena.rs`, expands `tests/native_decision_table.rs` to 2 points (`6` decisions x `8` waits = `288` playouts), and records full tables in [measurements](measurements.md) sections 7-10:
  - `#183` worn Chikorita Ilex 30-wait sweep (`1,691.71 s`): `arrived=30 shiny_stops=0 errors=0`, frames `460,716 / 643,005 / 978,870`, blackouts `2 / 4 / 6`.
  - `#163` full-HP Bugsy `Chikorita + Potions` (`frame 385,937`, `151.26 s`, Bayleef Lv 22 `66/66`, `5` Potions): `legacy_type_only` `0/36`, `expected_damage_smokescreen_2` `2/36 (5.6%)`, `with_heals` `2/36 (5.6%, potions_used=3)`.
  - `#163` Whitney paired arena (`frame 402,071`, Quilava Lv 24 `68/68` vs Miltank Lv 20 `68/68`, `spent=3,800`, `supers=5`, `potions=2`): `DEFAULT`/`WITH_CURES` `13/36 (36.1%)`; `with_heals`/`tactical` before fix `11/36` (`potions=15, supers=6`), after fix `12/36 (33.3%, HP 11/35/58, supers=26, potions=0)`; independent review reproduced bit-for-bit (`231.41 s`).
  - `#168` 2-point common-horizon `hive_badge` pilot (`1,728.66 s`, `288` playouts): `open=2` (`script_regret=5.75, random_regret=0.00`), `sealed=4` (`script_regret=0.37, random_regret=22.59, inert=0`).

#### Audited open-issue readiness on `main` (`abfc794`)

- `#142` (`Session::adopt_checkpoint`), `#144` (`256 x 256` short-wait grid), and `#156` (20-moment takeover; caveats: `3/20` differed in `106..134` `state.bin` bytes inside mGBA renderer cache offsets `168..607`, and interactive `ReplayApp` clones from `ReplayOrigin` on `T` and returns to read-only parent replay on hand-back) pass their Done-when checks (`#182` is already closed).
- `#183` passed Chikorita `30/30` (`0` errors); Cyndaquil and Totodile 30-wait sweeps remain if closing strictly per starter.
- `#143` passed Bugsy `96/96`, but Falkner's door 96-copy `>= 95` distinct battles (prior HP-only `92/96`, uncommitted) and LeafGreen/Emerald repeats remain unmeasured.
- `#147` records and replays schema-3 `run-proof.json` in `tests/native_run_proof.rs` and `pokebrute episode`, but `pokebrute verify` CLI still checks `proof::Proof` (v1/v2) only.

#### Remaining open follow-ups (after Wave 6)

- Owner-gated Gen1Recomp integration (`#187`-`#192`, separate GPLv3 + Section 7 distribution decision).
- Manual QA checks: physical gamepad shoulder triggers and interactive window `Q`/`E`, live windowed Episode 1 playback, and 5-viewer comprehension checks (`#154`, `#157`).
- Remaining engineering/benchmarks: `pokebrute verify` schema-3 `run-proof.json` CLI support (`#147`), Falkner 96-copy and Gen 3 RNG divergence (`#143`), Cyndaquil/Totodile 30-wait Ilex sweeps (`#183`), Episode 2/3 `Chikorita`/`Totodile` runs, 200-copy level-28 Morty paired benchmark (`#163`), Episodes 4-11, 100-copy Indigo Plateau League and Red benchmarks (`#166`, `#167`), 300-decision horizon-scored table (`#168`), full `65,536`-attempt `--short-wait` CLI run, live 10-minute OBS capture and ffmpeg export (`#159`), and live local-model server timing (`#169`, `#170`, `#171`).

### Wave 7 additions (2026-12-26)

All five PRs below are merged on `main` (`02c04a7`, after the Wave 6 docs sync in PR #239 `a39e123`), staying on ABI `7`, protocol `8`, observation schema `4`, and Rust toolchain `1.101.0`, built from source with zero new crate dependencies, zero Python scripts, `#![forbid(unsafe_code)]` outside `src/runtime.rs`, and no binary releases. Real-ROM measurements ran on Linux (`--release`, `--no-default-features`) against user-supplied English Crystal 1.1, LeafGreen 1.0, and Emerald 1.0 ROMs.

- **Desktop Library save history, multi-episode story log, 200% scaling, and takeover round-trip (#240 / #85, #155, #156, #158, #159, `f93c048`).** Upgrades `Shown::saves` in `src/desktop/library.rs`, `src/desktop/view.rs`, and `src/desktop.rs` to `SessionEntry` + `HistoryRow` displaying every published save revision newest first (plus `Imported save (rev 0)` when present) with age, player/place, party summary, 12-char SHA-256 prefix, status badges, accessible labels, and a labeled `Export saved progress` button for the active session's current published save. Adds `parse_story_log_markers`/`load_story_log_markers` for multi-episode `episode-story-log.json` (Ep 1-3 badges) and `upscale_rgba_integer` 1x/2x rendering in `src/desktop/story_view.rs` and `src/desktop/fanout_view.rs`, plus `takeover_origin_branch_and_hand_back_round_trip_keeps_parent_unmodified` and accessibility label tests (`34/34` display-unset desktop tests, including real sibling `takeover-branches` byte-identical parent verification). Caveat: older/other-session export stays CLI, and compositor 200% DPI scaling remains manual QA.
- **`pokebrute verify` schema-3 `RunProof` CLI and loopback `DecisionTable` model gate (#241 / #147, #169, #170, #171, `d396c29`).** Teaches `pokebrute verify` in `src/main.rs` to detect `schema_version` (refusing symlinks/non-files) and dispatch v1/v2 to `find::verify` and schema 3 to `run_proof::replay_run` + `run_proof::verify_run` with separated `verified_milestones`, `first_failed_milestone`, `failed_milestones`, `checks`, and `unverified_stats`, while `pokebrute episode` writes `start.sav` atomically alongside `run-proof.json` (`Serialize` derived on `MilestoneMismatch`/`RunVerification` in `src/run_proof.rs`). Real Crystal 1.1 CLI test `tests/native_verify_cli.rs` (`160.11 s` author / `192.77 s` independent review): `episode --until zephyr` (`172,975` frames) -> `verify` exit `0` (`2` milestones) -> middle-input flip (`124,725`, `16 -> 32`) -> `verify` exit `1` naming `zephyr_badge@172975` -> malformed JSON and `schema_version: 99` exit `1`. Also adds `evaluate_decision_table_loopback` and `pokebrute model-eval` in `src/local_model.rs` (loopback-only `127.0.0.1`/`[::1]`/`localhost`, explicit opt-in, `ModelPermission::Choose` before opening any socket, illegal-output veto, 95% latency floor; mock overhead `sealed=20 baseline_us=431 total_wall_ms=6`). Read-only localhost check observed Ollama on `127.0.0.1:11434` (`qwen3.6:27b`, `qwen3.6:35b`, `qwen3.6:35b-ctx65536`); no model was installed, downloaded, loaded, or benchmarked yet.
- **Safe-Rust live Emerald 1.0 overworld, wild battle, and Gen 3 16-wait checks (#243 / #174, #143, `43b3900`).** Adds `src/game/emerald_play.rs` (exported from `src/game.rs`) and ignored `tests/native_emerald_play.rs` (zero memory writes, never reads `gRngValue`, zero edits needed to `src/game/emerald_live.rs`). Uses Emerald's `512`-primary split, `u16` `metatileAttributes` at `Tileset + 0x10` (reversed vs LeafGreen's `+0x14`), `gBackupMapLayout` (`0x0300_5dc0`), `gMapHeader` (`0x0203_7318`), `OBJECT_EVENTS` (`0x0203_7350`), `PLAYER_AVATAR` (`0x0203_7590`), both `connections` and interior `events->warps`, and `CB2_BATTLE_MAIN`-only battle gating. Real Emerald 1.0 + LeafGreen 1.0 (`35.57 s` author / `38.98 s` independent review):
  - `emerald_walks_grass_and_completes_one_wild_battle_live`: `(13, 6) (7, 4)` -> warp `(0, 5)` -> east `(0, 36) (71, 10)`, `behavior=Some(0)`, `2,866` frames, `85` snapshots, `11` grass steps, `stuck_edges_learned=0`, `unique_sb1_ptrs=4`, `unique_sb2_ptrs=4`, `unique_keys=4`, `battle_callback2=Some(0x0803_8421)` and `controller_funcs_seen` containing `0x0805_7589`/`0x0805_7bfd` verified live, wild species `287` Lv `28` (`battle_type_flags=4`, `battle_moves_chosen=1`, `1,320` battle frames, `returned_to_overworld=true`), `stale_flags_seen_outside_battle=true`, end `battle=None in_overworld=true control=true`.
  - `gen3_16_wait_divergence_leafgreen_and_emerald`: LeafGreen `(3, 22) (87, 15)` `battles=16/16 distinct_pid=16/16 distinct_species_lv=5`; Emerald boot-seed=0 identical across two fresh boots (`(13, 6) (7, 4)`, `party_len=1`, `588` frames, key `3123078967`) and `(0, 36) (71, 10)` `battles=16/16 distinct_pid=14/16 distinct_species_lv=7`.
- **Live Crystal 1.1 Episode 4: Olivine, Cianwood, C7-C12 (#244 / #161, #162, #164, #165, #166, `2f32fde`).** Adds `src/olivine.rs` (exported from `src/lib.rs`), fixes `c12_jasmine_secretpotion` `match_token` from `"SECRETPOTION"` to `"AMPHY"` in `src/game/crystal_prompts.rs` (matching Crystal 1.1 ROM script `0x18:0x4d99`), and adds ignored `tests/native_episode4.rs`. Blank Crystal 1.1 cartridge through `C1..C12` (**6 badges**, `299.11 s` author / `225.34 s` independent review, `809,458` frames): `C7` `HM04 Strength` (Olivine Cafe), `C8` Lighthouse `1F..6F` Jasmine + east pit descent, `mart_spent=9,000` (`15` Great Balls at Olivine Mart), caught helper species `98` Lv `10` (`fish_casts=1`), taught `HM03 Surf` + `HM04 Strength` via real Pack -> TM/HM UI (`taught_surf_slot=Some(2)`, `taught_strength_slot=Some(2)`), surfed `ROUTE_40 -> ROUTE_41 -> CIANWOOD_CITY`, `C9` SecretPotion (`c9_cianwood_pharmacy_potion`), `C10` `3` Cianwood boulders + Chuck (`storm_badge=true`, `chuck_attempts=2`), `C11` `HM02 Fly`, `C12` Jasmine SecretPotion (`c12_jasmine_secretpotion`) + Olivine Gym (`mineral_badge=true`, `jasmine_attempts=1`, `lead_level=39`, `final_map=OLIVINE_GYM`). Still open: `Chikorita`/`Totodile` runs and Episodes 5-11.
- **Morty paired arena, full Ilex 30-wait sweeps, and Falkner 96-copy check (#245 / #143, #163, #183, `02c04a7`).** Recorded in full in [measurements](measurements.md) sections 12-14 (`BattlePlan::DEFAULT` remains `SMOKESCREEN`):
  - `#163` Morty paired arena (`frame 621,319`, `380.70 s`, `Quilava` Lv `32` vs `Gengar` Lv `25`, `ECRUTEAK_MART` `spent=2,950` for `5` Super Potions + `5` Awakenings + `3` Potions, `36` waits/policy): `smokescreen_default` `29/36 (80.6%)`, `with_heals` `33/36 (91.7%, 1 timeout wait=456)`, `with_cures`/`tactical` `36/36 (100.0%, +7/0, +19.4 pp, 14 cures)`. Pending `200`-copy Lv `28` checkpoint bar before changing default.
  - `#183` Ilex 30-wait sweeps across all three starters: `Chikorita` `30/30` (`1,691.71 s`), `Cyndaquil` `30/30` (`1,150.70 s`), `Totodile` `29` arrived + `1` wild shiny safety stop (`1,165.87 s`); combined `90/90` clean, `0` errors.
  - `#143` `falkner_96_copies_divergence` (`150.55 s` author / `126.80 s` independent review, `Cyndaquil` Lv `14`, `frame 174,079`): `96/96` HP story and `(HP story, frame length)`, `83/96` length-only, `wins=96 losses=0`.

#### Audited open-issue readiness on `main` (`02c04a7`)

- Ready to close on Done-when: `#142` (`Session::adopt_checkpoint`), `#144` (`256 x 256` short-wait grid), `#147` (`pokebrute verify` schema-3 `RunProof` CLI + real tamper test), `#156` (20-moment takeover + round-trip; `state.bin` renderer-cache and interactive hand-back caveats noted), `#183` (`90/90` clean across all three starters; `#182` is already closed).
- `#143`: Crystal Falkner (`96/96`) and Bugsy (`96/96`) both clear the `>= 95/96` bar; Gen 3 16-wait checks measured LeafGreen `16/16` PIDs and Emerald `14/16` PIDs with boot seed=0 verified (full 96-copy Gen 3 gym-door checks remain separate).

#### Remaining open follow-ups (after Wave 7)

- Owner-gated Gen1Recomp integration (`#187`-`#192`, separate GPLv3 + Section 7 distribution decision).
- Manual QA checks: physical gamepad shoulder triggers and interactive window `Q`/`E`, live windowed Episode 1 playback, compositor 200% DPI scaling, and 5-viewer comprehension checks (`#154`, `#157`).
- Remaining engineering/benchmarks: full 96-copy Gen 3 gym-door checks (`#143`), `200`-copy level-`28` Morty paired benchmark (`#163`), Episode 2/3/4 `Chikorita`/`Totodile` runs, Episodes 5-11, `100`-copy Indigo Plateau League and Red benchmarks (`#166`, `#167`), `300`-decision horizon-scored table (`#168`), full `65,536`-attempt `--short-wait` CLI run, live 10-minute OBS capture and ffmpeg export (`#159`), and live local-model server benchmarking against Ollama (`#169`, `#170`, `#171`).

### Wave 8 additions (2026-12-26)

All five PRs below are merged on `main` (`f259456`, after the Wave 7 docs sync in PR #246 `9617433`), staying on ABI `7`, protocol `8`, observation schema `4`, and Rust toolchain `1.101.0`, built from source with zero new crate dependencies, zero Python scripts, `#![forbid(unsafe_code)]` outside `src/runtime.rs`, and no binary releases. Real-ROM measurements ran on Linux (`--release`, `--no-default-features`) against user-supplied English Crystal 1.1, LeafGreen 1.0, and Emerald 1.0 ROMs.

- **Desktop `run-proof.json` v3 badge, Episode 1-4 markers, and keyboard walkthrough (#247 / #147, #155, #157, #158, #159, `bf63bd6`).** Adds read-only `RunProofBadge` parsing (`parse_run_proof_badge`, `load_run_proof_badge`, `poll_run_proof_badge` polled outside the UI mutex; `State::note` preserves `proof_badge` across `StoryPresenter::update_from_observation`), displays milestone count, start provenance (`from power-on` vs `from saved start`), separated `unverified_stats`, and explicit `pokebrute verify` guidance on Library and `render_story_board`, extends timeline markers to Episode 4 (`C7`-`C12`, 6 badges) in a 2x4 grid, and adds `keyboard_only_walkthrough_start_tools_library_replay_and_hand_back` (`32/32` display-unset desktop tests; metadata-only badge caveat, never re-runs replay in the UI).
- **Gen 3 five-battle consecutive wild loops (#248 / #172, #173, #174, `0422fda`).** Extends `src/game/leafgreen_play.rs` and `src/game/emerald_play.rs` with `BattleSummary`, `LeafGreenMultiBattleReport`, `EmeraldMultiBattleReport`, shared `choose_action_for_battle_safe(battle, low_hp_flee_pct)` (`RUN` slot `3` on low-HP or all-0-PP wild battles; never flees trainers; never picks 0-PP slot), and `play_overworld_and_wild_battles` (`play_overworld_and_one_wild_battle` kept as wrapper). Real ROM (`--release`, `10/10` unit tests): Emerald 1.0 (`10.72 s` author / `16.84 s` independent review, `8,748` frames, `5` battles, `9`/`9`/`12` relocations, `stale_flags_seen_outside_battle=true`); LeafGreen 1.0 (`19.90 s` author / `36.22 s` independent review, `16,188` frames, `5` battles, `8`/`8`/`11` relocations, XP `4074->4463 +389`, HP `18->15`, `stale_flags_seen_outside_battle=true`). Caveat: low-HP and all-0-PP flee paths are unit-tested only (neither live fixture dropped below 25% HP).
- **Ollama thinking-mode fix and real local `qwen3.6` benchmark (#249 / #169, #170, #171, `2f305e6`).** Sends `think: false` in `OllamaRequest`, adds fail-closed `strip_think_blocks` (leaving unclosed `<think>` tags untouched so malformed output fails closed), notes `MAX_RATIONALE_CHARS` in `build_choice_prompt`, and adds `tests/native_local_model.rs` (unit check reproducing section 10 `script_regret=0.37` / `random_regret=22.59` plus ignored real loopback-only `127.0.0.1:11434` Ollama benchmark). Measured `qwen3.6:27b` (`12` workers, `5` runs, `watchdog_errors=0`): default timeout without `think: false` `30,001 ms`; warm `3,047 ms`; paired `mean_slowdown_pct=48.43%` (max `54.98%`), `p50=13,681 ms`, `p95=15,373 ms`, `within_2s_pct=0.0%`, `placement=BetweenBatchesOnly`; `DecisionTable` `verdict=ShowOnly` at both `2 s` (`0/4` accepted, `4` late) and `15 s` (`2/4` accepted, `2` late, `0` illegal, `model_regret=0.37 == script_regret=0.37` vs `random_regret=22.59`). `qwen3.6:35b` (`22.47 GB`): warm `1,301 ms`, run-0 `42.84%` slowdown under VRAM pressure (shared-host ~2.6 min caveat).
- **Morty 200-copy paired arena and multi-starter Episode 2 (#250 / #149, #163, #166, `5565507`).** Recorded in full in [measurements](measurements.md) sections 16-17 (`BattlePlan::DEFAULT` and `src/goldenrod.rs` untouched): `ecruteak_morty_200_paired_arena` (`n=200`/policy, `frame 621,319`, Lv `32` `Quilava` vs Lv `25` `Gengar`, `0` errors across `600` battles) scored `smokescreen_default` `166/200 (83.0%)`, `with_cures`/`tactical` `200/200 (100.0%, +34/-0, +17.0 pp, 64 cures)` (`DEFAULT` stays `SMOKESCREEN` pending Lv `28` checkpoint check); `Totodile` (`177.93 s`, `C1` Lv `28`, `C2` Lv `28`) and `Chikorita` (`441.63 s`, `C1` Lv `31`, `C2` Lv `32`) cleared Episode 2 live alongside `Cyndaquil`.
- **Live Crystal 1.1 Episode 5: Lake of Rage, Rocket Base, Mahogany Gym (#251 / #161, #162, #164, #165, #166, `f259456`).** Adds `src/mahogany.rs` (exported from `src/lib.rs`, zero `unsafe`, zero memory writes) and ignored `tests/native_episode5.rs`. Blank Crystal 1.1 cartridge through `C1..C15` (**7 badges**, `171.21 s` author / `180.52 s` independent review, `1,093,062` frames): `C13` Red Gyarados (`before-red-gyarados`, `attempts=1`, `3,896` frames) and Lance (`c13_lance_lake_of_rage_help`); `C14` component-aware `B1F`/`B2F`/`B3F` Team Rocket Base (both passwords, `B3F` office door, Murkrow `HAIL GIOVANNI`, `B2F` HQ door, Ariana + Grunt with Lance, 3 Electrodes, `HM06 Whirlpool`, all 5 `c14_prompt_rules`); `C15` `MAHOGANY_GYM` closed-loop `puzzle::solve_ice_walk` (`11` ice slides; 10-input ROM solve `0.01 s`), `before-pryce`, Pryce `attempts=1`, `JOHTO_BADGE_GLACIER`, `lead_level=44`, `final_map=MAHOGANY_GYM`.

#### Audited open-issue readiness on `main` (`f259456`)

- Ready to close on Done-when: `#142` (`Session::adopt_checkpoint`), `#144` (`256 x 256` short-wait grid), `#147` (`pokebrute verify` schema-3 `RunProof` CLI + real tamper test), and `#183` (`90/90` clean across all three starters; `#182` is already closed).
- `#156`: 20-moment takeover and round-trip pass with the `3/20` renderer-cache `state.bin` caveat (offsets `168..607`) and interactive `ReplayApp` hand-back note.
- `#143`: Crystal Falkner (`96/96`) and Bugsy (`96/96`) both clear `>= 95/96`; Gen 3 16-wait checks measured LeafGreen `16/16` PIDs and Emerald `14/16` PIDs with boot seed `0` verified (full 96-copy Gen 3 gym-door checks remain separate).

#### Remaining open follow-ups (after Wave 8)

- Owner-gated Gen1Recomp integration (`#187`-`#192`, separate GPLv3 + Section 7 distribution decision).
- Optional Link-Cable trading track.
- Manual QA checks: physical gamepad shoulder triggers and interactive window `Q`/`E`, live windowed Episode 1 playback, compositor 200% DPI scaling, live 10-minute OBS capture and ffmpeg export (`#159`), and 5-viewer comprehension checks (`#154`, `#157`).
- Remaining engineering/benchmarks: 2-3 ply Expectiminimax battle solver, integrating preparation advice with live play, unified game-neutral `CampaignRunner` wired into Desktop Watch, automatic failure-to-checkpoint post-mortems, `BattlePlan::DEFAULT` promotion bar (including `200`-copy Lv `28` Morty checkpoint `#163`), full 96-copy Gen 3 gym-door checks (`#143`), Episode 3-5 `Chikorita`/`Totodile` runs, Episodes 6-11 (Hall of Fame and Red), `100`-copy Indigo Plateau League and Red benchmarks (`#166`, `#167`), `300`-decision horizon-scored table (`#168`), and full `65,536`-attempt `--short-wait` CLI run.

The current IPC implements session ownership through a dedicated process and its writer lock. Checkpoints and observations are implemented as described above; checkpoint lineage, discovery guards, and objective history remain separate work.

Keep `.local/`, `target/`, and `build/` out of Git. Preserve the [third-party notices](../THIRD_PARTY_NOTICES.md) and complete the dependency license/package audit before distribution. No upstream engine source is copied into the tracked application tree.

## Two-turn battle search

`BattlePlan::SEARCH` is an opt-in experiment for trainer battles. The default
remains `SMOKESCREEN`. Call `choose_battle_action` with the candidate plan to
compare moves with a cure, heal or switch allowed by the existing tactical
rules. At the move menu only moves are considered. The menu driver retains
the per-opponent limits and checks the outcome of each action.

In Crystal the ordinary damage estimate and search both use the
[Generation II Flail power bands](https://bulbapedia.bulbagarden.net/wiki/Flail_%28move%29#Effect)
for Flail and Reversal. They skip the random damage roll for these
moves. Search evaluates HP at execution time, including damage from a
faster opponent. The last-turn shortcut for independent attacks does
not apply here. The legacy type-only policy has no HP input.

When a plan permits medicine, a high minimum damage roll alone cannot
rule out recovery. Check the selected move, PP, Disable, status, accuracy
and observed evasion. During Disable the controller falls back to the
slot-aware heuristic. These checks do not predict a guaranteed win.

Synthetic tests cover the six power bands, an incoming hit that changes
power, a Ghost immunity and a Magikarp switching from Tackle to Flail
and back as HP and PP change. The earlier Morty comparison predates
these changes. Keep the default plan until new paired evidence qualifies
a replacement.

For Gen 1 and Crystal the optional schema 4 field `battle.modifiers` holds
the two active combatants' types and stages. Crystal also reads Curse,
Defense Curl, Rollout and Fury Cutter. Two memory samples must agree.
Older observations and torn fields still support the existing policy.
For LeafGreen and Emerald, `battle_search::gen3_move_slot` evaluates the
typed single-battle move menu using the core move table. Live Gen 3
controls are unchanged.

Each turn maximizes the player's worst expected result against the modeled
replies. The opponent commits before the random outcomes. The second turn
can use what happened on the first. The search accounts for speed ties,
priority, PP, accuracy, integer damage rolls, sleep, paralysis, residual
damage, selected setup moves and consecutive hits. Equal damage outcomes
share a branch. A forecast that runs out of its 32,768 outcome budget is
discarded in full. The search runs locally without advancing the emulator.

This model scores the active pair. It treats ordinary hits as noncritical,
omits unsupported effects and does not predict held items, screens,
weather, abilities, secondary effects, trainer AI or the next combatant.
Only the first turn can use a bag item or switch. The candidate falls back
to the existing policy when it cannot evaluate a position.
For Gen 1 and 2 this includes an active moveset on either side with
Reflect, Light Screen or usable Rage. The observation lacks the duration
or lock and damage counter needed to evaluate those turns.

Run the synthetic timing sample separately from the private arenas.

```sh
cargo test --locked --release --lib search_latency -- --ignored --nocapture
```

The Linux release timing sample on a shared machine used 1,000 calls per
synthetic position. The three medians were 184, 192 and 373 microseconds.
The corresponding 95th percentiles were 612, 289 and 636 microseconds.
These numbers exclude worker communication and menu execution. They do
not establish a worst-case time bound.

With the private Crystal 1.1 fixture and native bridge available, run the
following release tests. Each matchup uses one checkpoint for all policies
and a fixed sequence of waits spaced 19 frames apart.

```sh
cargo test --locked --release --no-default-features --test native_arena -- \
  azalea_rival_paired_arena azalea_bugsy_paired_arena \
  azalea_bugsy_chikorita_paired_arena azalea_bugsy_totodile_paired_arena \
  goldenrod_whitney_paired_arena --ignored --nocapture --test-threads=1
cargo test --locked --release --no-default-features --test native_arena -- \
  ecruteak_morty_level28_paired_arena --ignored --nocapture
```

The level-28 fixture starts from a blank cartridge. Preparation avoids two
optional trainers, buys medicine, postpones the Surf battles and returns to
the Center after the Ecruteak Gym trainers. The level and full HP are
checked before branching. All 200 waits per policy must report level 28 and
a completed outcome. This is separate from the older level-32 arena.

If the active battler faints immediately after an item, Crystal can go
straight to the forced replacement menu. The controller now reconciles the
item at zero HP as well as at the main battle menu. This prevents an old
item target from repeatedly selecting the fainted party member. The first
level-28 comparison exposed this failure. Its incomplete trials cannot be
used for promotion.

### Crystal paired comparisons

The first release-mode Linux sweep used the candidate before the forced
replacement fix. Both policies ran the same 36 waits per row. Counts are
wins, with the last two columns counting disagreements on the same wait.

| Opponent and starter | Default | Search | Only default | Only search |
| --- | ---: | ---: | ---: | ---: |
| Bugsy, Chikorita | 4 | 1 | 3 | 0 |
| Bugsy, Cyndaquil | 36 | 36 | 0 | 0 |
| Bugsy, Totodile | 35 | 35 | 0 | 0 |
| Azalea rival, Cyndaquil | 18 | 6 | 15 | 3 |
| Whitney, Cyndaquil | 13 | 15 | 1 | 3 |

The two regressions block promotion. Against the rival, search used
Tackle 121 times and Ember 97 times, compared with 3 and 255 for the
default. Smokescreen use was similar (65 and 66). These counts cover the
whole battle. Inspect individual decisions before attributing the losses
to one move. See [the paired arena change](https://github.com/pueo-labs/brutemon/pull/253)
for the separate 200-pair Morty rerun.

## Crystal preparation advice

Use an English Crystal 1.1 session
and choose one source. Use `--checkpoint ID` for an overworld checkpoint
or `--saved` to boot the latest in-game save on a temporary sibling.
The latter includes `source_revision` and `trainer_id` in the JSON.

```sh
brutemon plan-prep --session "$SESSION" --checkpoint "$ID" --move Surf
brutemon plan-prep --session "$SESSION" --checkpoint "$ID" \
  --item Potion --count 5 --money-floor 500
```

Checkpoint mode restores a disposable branch inside the session, advances two
frames with no keys held, removes the branch and prints JSON. If a stable
overworld reading lacks a map, allow one more four-frame neutral sample
and recheck the frame, game, scene and location. The original
checkpoint and save stay in place. The native bridge can be selected with
`--backend`. A battle, inconsistent location or unread required field fails
the request. Slots are numbered from one. Coordinates are zero-based.

- For medicine and Poke Balls the count is the desired total. The response
  reports stock already held or a seller, clerk coordinates, affordable
  purchases and any deficit. The route ends on the shop map. The clerk
  coordinates identify the counter separately. The planner reads prices
  and script variants from the ROM, skips unknown flag branches and omits
  timed and event-hidden sellers.
- For any HM, prefer a party member who knows the move, then a compatible
  non-egg with room. A full moveset requires review. Otherwise consider
  normal land, cave, Surf and owned-rod encounters for the observed time.
  The planner reports machine ownership separately. A missing reading is
  unknown. Candidate weights only break ties on the same tile.
- `unreachable` means no candidate under the known constraints. Static
  routes account for the party, badges and caller-supplied closures.
  Confirm live NPCs, story gates, boulders, swarms, Repel, bag space and
  the time of arrival before acting. No inputs are sent to travel, catch,
  buy, teach or replace moves.

With the private fixture environment configured, check both ROM readers:

```sh
cargo test --locked --lib -- crystal_habitats crystal_shops preparation:: --include-ignored
```

A Linux smoke run queried Surf, Cut and a target of 15 Potions with a
500 reserve at three private overworld checkpoints. The recommendations
were Slowpoke in Slowpoke Well, Krabby on Route 34 and Poliwag in Ecruteak.
The three shops were Azalea Mart, Goldenrod Department Store 2F and
Ecruteak Mart. The lead could learn Cut at the first checkpoint and knew
it at the other two. All original session file hashes matched after the
queries. This verifies advice only.

## Crystal team planning

Put a roster in a local JSON file such as
`team.json`. This example asks for a named starter evolution and a wild
teammate.

```json
[
  {"species":"Feraligatr","nickname":"CHOMPER","level":100,"target":"any"},
  {"species":"Pidgey","nickname":"SKY","level":50,"target":"perfect-shiny"}
]
```

```sh
brutemon plan-prep --session "$SESSION" --checkpoint "$ID" --team team.json
# Or boot a copy of the latest game save.
brutemon plan-prep --session "$SESSION" --saved --team team.json
```

Use one to six requests in a file of at most 16 KiB. Give the English
Crystal species name, minimum level (1 to 100) and target. Names match
species without regard to case. Optional nicknames match case exactly
after trimming the request. Use up to ten letters, spaces, hyphens,
exclamation marks or question marks from the starter naming keyboard.

- `any` has no DV requirement. `perfect-dvs` means 15/15/15/15.
  `shiny` accepts every Crystal shiny. `perfect-shiny` means 15/10/10/10.
  Use four comma-separated minima in Attack, Defense, Speed, Special
  order, optionally prefixed with `shiny:`, for a custom requirement.
  `matching_dv_spreads` counts qualifying combinations out of 65536.
  Encounter methods can restrict which combinations occur.
- `targets_met` requires a different non-egg party member for each request.
  Extra members are allowed. The planner maximizes matches, favors
  stricter DV targets, then finished requests, matching nicknames, less
  training and stronger DVs. The three Johto starter families support
  forward evolution. `evolution_levels` assumes each next evolution is
  allowed. `levels_needed` includes these steps. Check held items and
  rename eligibility in game. Level 100 alone does not prove max stat
  experience.
- For an unmatched request, check storage first. `direct_wild_periods`
  lists times with a normal encounter table entry anywhere. The
  `wild_search` route considers only the requested species at the current
  time. An empty list or missing route leaves other sources open,
  including gifts, eggs, trades, special encounters and other evolution
  paths. HM compatibility does not establish ownership or move knowledge.

The report reads one party on a checkpoint copy. It cannot combine saves,
inspect PC boxes, catch, rename, train or alter the campaign.


## Crystal milestone saves

An engine checkpoint can be many badges ahead of the last in-game save.
Use the campaign's returned branch and one of its overworld checkpoint
IDs. Close other workers on that session first. This command is CLI only.

```sh
brutemon milestone-save --session "$BRANCH" --checkpoint "$CHECKPOINT" > milestone.json
jq '{branch,source_checkpoint,revision,location,fresh_boot_verified,export}' milestone.json
```

English Crystal 1.1 only. The command branches the checkpoint into a new
sibling session, checks the overworld and uses the game's SAVE menu.
It requires a new revision. A fresh worker selects Continue from that
save. The trainer, money, badges, map, coordinates and ordered party
must match before export. A changed party member, unread state or
failed boot stops publication of the export. The branch can remain for
diagnosis. This check does not compare every inventory byte or event flag.

Keep the reported save and adjacent receipt together. The export is
cartridge SRAM without a clock footer. Use the original checkpoint for
exact replay. To test the portable save independently, follow the
[team guide](crystal-team.md) and import it into a new session.

A private Linux check covered C1 through C23. After five losses to
Morty the next campaign resumed from the stopped checkpoint. C11
used a separate copy of C10 because C12 skips Fly. Each of the 23
exports passed a separate import and team report for Nepo Baby and
Sushi. All 23 had distinct save hashes and the same trainer ID. The
C23 save reopened at Indigo Plateau with a level 58 Meganium and a
full party. The native `campaign_resume_c2` test also checks the export
receipt and source save before continuing from the original C1.

The original named team baseline used two Indigo checkpoints and 11
start timings each. None of the 22 attempts won. The lead fainted
16 times against Karen, twice against Bruno, twice against Lance and
once against Will. One attempt stopped for missing medicine. In one
Karen replay, Meganium had no Headbutt PP left against Houndoom.
These timings are related trials and the leads exceed the
[level 50 benchmark](#level-50-league-qualification). The separate
[Hall of Fame run](#elite-four-and-hall-of-fame) used a different party.

## Yellow beach check


```sh
brutemon inspect --rom "$YELLOW_ROM" --save "$SAVE" --beach
```

For the supported Game Boy Yellow build, `beach.candidate_slots`
lists one-based party slots containing a Pikachu that knows Surf.
A Pikachu and a different surfer do not qualify. The read-only check
rejects an incompatible build or malformed Pikachu moves. An empty
list says nothing about storage. Check `pikachu_slots`, `other_surf_slots`
and `unread_slots` separately. `saved_map` is null when unknown or unused.
`next_step` highlights unread records before giving directions. Both
private saves had Pikachu in slot one and no qualifying move.
Positive party checks are synthetic so far.

[Pikachu's Beach](https://bulbapedia.bulbagarden.net/wiki/Pikachu%27s_Beach)
is at the Route 19 Summer Beach House. The Virtual Console rules differ.
Finishing Yellow alone does not teach Pikachu Surf. One historical route
uses [Stadium](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_Stadium_%28English%29#Surfing_Pikachu).
The check cannot establish move provenance, reach the house or confirm
entry. [Issue 281](https://github.com/pueo-labs/brutemon/issues/281)
tracks live play, scoring and recording.

## Crystal campaign checkpoints

The headless `campaign` command can play from a blank
cartridge toward the Hall of Fame. Use an English Crystal 1.1 session and the
native bridge. The example starts a separate game from the session ROM.

```sh
brutemon campaign --session "$SESSION" --new --starter cyndaquil --until C2
```

For a full attempt with the coverage policy, start a new branch. The frame
budget is an upper limit. This can run for several minutes and can lose.

```sh
brutemon campaign --session "$SESSION" --new --starter cyndaquil --until C25 --league-pp coverage --budget 10000000
```

When you explicitly choose a League policy, a continuous run reads the
Indigo checkpoint with the same neutral input as a resume. These frames
count toward C24. Omitting the flag preserves the original input schedule.
When a new game or
checkpoint run publishes a Hall save, the CLI opens that exact revision
on a disposable copy in a fresh worker. Look for `hall_verification.booted`
and `hall_verification.roster_matches`. The verified revision and extra
boot frames are listed separately. An already completed checkpoint does
not produce a fresh publication receipt. The saved shrine route retains
its separate recording and verification flow.

With the private Crystal fixture and `POKEBRUTE_BACKEND` set, run
`cargo test --locked --test native_crystal_finish -- --ignored`.
The Cyndaquil test checks a new game, the optional C11 Fly detour from C10, and a
second League attempt from C23. Two staged tests cover [other starters](#three-starters-at-the-hall-of-fame).
Each pair of exports must match and reopen independently at home. None of
these checks covers continuous credits, Kanto or beating Red.

Use `--until C1` for Whitney's Plain Badge or `--until C2` for the
Squirtbottle. The new game takes the existing starter and Day Care route
before entering the campaign runner. The default starter is Cyndaquil.
Chikorita and Totodile are also accepted. The command keeps a session
under `campaign-branches`. Its JSON includes the path in `branch`, the final
engine checkpoint in `checkpoint` and intermediate IDs in `checkpoints`.
To resume from Whitney, use the returned path and its C1 checkpoint.

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C1_ID" --until C2
```

Resume makes another copy. The input must be a compatible overworld engine
checkpoint in a supported area for the next task. Save revisions and `reach`
recordings have different formats. A session copy contains private game data.
Keep it local. A failure retains the copy and reports available checkpoints.
When play stops on an error, the command also attempts a diagnostic
checkpoint named `stopped`. This may capture a battle or menu, so use
a verified milestone for campaign resume. See the error for checkpoint
IDs. Checkpoints do not publish a game save to the parent.

The runner considers only the goal and its prerequisites. A fresh story
observation must prove each dispatched milestone before another can start.
`report.completed` lists new completions only. An already completed goal
normally costs two neutral frames and dispatches nothing. If the initial
Crystal overworld observation lacks a location during a map transition,
the runner waits four more neutral frames once and checks the entire
observation again. A missing or unsupported map still stops the run.
The default `--budget` is
1,600,000 frames across the entire invocation, including the opening route.
`total_frames` includes the opening, while `report.frames` starts after the opening.
A schedule that would exceed the remaining allowance is rejected in full.


With the private Crystal fixture and bridge configured, exercise checkpoint
restore in a second worker and prove a repeat skips both tasks.

```sh
cargo test --locked --release --test native_episode2 campaign_resume_c2 -- --ignored
```

The first private resume test exposed a battle loop in Goldenrod Gym.
Disable replaced the type label on the selected move. The controller kept
confirming Headbutt. Crystal now checks that the cursor matches the move
slot and excludes the disabled move for that command menu. It reevaluates
at the next command or on a change of active party member. No battle
timeout was increased.

### Ecruteak and Olivine

Resume with the path and checkpoint ID from a previous successful run.

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C2_ID" --until C8
```

| Goal | New work when the earlier goals are complete |
| --- | --- |
| C3 | Use the Squirtbottle and defeat Sudowoodo on Route 36 |
| C4 | Release the beasts in the Burned Tower |
| C5 | Obtain HM03 Surf at the Dance Theater |
| C6 | Train as needed, cross the invisible floor and earn Morty's Fog Badge |
| C7 | Get HM04 Strength at the Olivine Cafe |
| C8 | Meet Jasmine on 6F and return to Olivine City |

C4 and C5 both require C3. A standalone C5 request skips C4. The guided
C6 through C8 routes include both branches, with the tower first when
both are pending. These are route choices, separate from the badge rules.
The campaign checks each milestone against story facts before recording
its checkpoint. The report includes only encounters, dialogue and gym
attempts from the current invocation. Restoring or rewinding a failed
encounter does not refund frames. A map outside the next task's supported
area stops dispatch. The command does not promise arbitrary save starts.

The campaign reads the Goldenrod medicine clerk's inventory and prices
from the verified ROM. After shopping, the planned purchase quantities,
money spent and remaining reserve must agree with the observed pockets
and balance. Legacy Episode 2 callers without a catalog keep their existing
pricing policy. Desktop Watch and milestones after C25
remain separate from this command. No model server is required.

Run the private worker restart check with the Crystal fixture and bridge.

```sh
cargo test --locked --release --test native_episode3 campaign_resume_ecruteak -- --ignored
```

### Cianwood and the Mineral Badge

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C8_ID" --until C12
```

| Goal | Action and resume boundary |
| --- | --- |
| C9 | Prepare in Olivine, cross the sea and receive the SecretPotion in Cianwood |
| C10 | Solve the boulder puzzle and beat Chuck for the Storm Badge |
| C11 | Speak to Chuck's wife for Fly, an optional stop after C10 |
| C12 | Return across the sea, verify medicine delivery and beat Jasmine |

The guided C10 and C12 routes visit the pharmacy before Chuck. For Fly,
request C11 from the C10 checkpoint, then use the resulting session and
checkpoint to continue to C12. The ordinary C12 route skips C11.
A repeat at a completed boundary dispatches no tasks. The campaign does
not accept arbitrary mid-ocean positions or mid-battle snapshots.

The C9 command looks up Surf and Strength compatibility in the session
ROM and checks the party for known moves. If it needs a Surf user, it
requires party space, buys Great Balls as needed with a 200 reserve,
verifies the count and money spent, and fishes with the registered Old
Rod on Route 40. The command can teach field moves on the copy, including
replacing an eligible move. Both moves must be observed before sailing.
The returned `report.sea` includes observed milestone status, new teaching
and fishing activity, boulder pushes and battle attempts. Party slot
indices in this episode report start at zero.

To check the legacy Episode 4 route and the new campaign including a
second worker restored at C9, run with the private fixture environment.

```sh
cargo test --locked --release --test native_episode4 -- --ignored
```

### Lake of Rage, the hideout and the Glacier Badge

To continue from Jasmine, use the session and checkpoint returned for C12.

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C12_ID" --until C15
```

**C13 defeats the fixed red Gyarados on the campaign copy.** Stop at C12
to keep that encounter available for a different plan. Reuse the C12
checkpoint for a separate attempt. Fly stays optional. The guided route
includes Chuck and Jasmine to prepare the team, even though the story
allows visiting the lake earlier.

| Goal | Start | Required evidence at the checkpoint |
| --- | --- | --- |
| C13 | Olivine Gym with a Surf user | Lance agrees to help at the Lake of Rage |
| C14 | Lake of Rage | Hideout cleared and HM06 Whirlpool received on B2F |
| C15 | Hideout B2F | Glacier Badge earned in Mahogany Gym |

Before attacking, C13 requires the visible lake target and a confirmed
level 30 wild shiny Gyarados. A different opponent stops the run. In the
hideout, the second password guard can move during the challenge. C14
looks for one visible guard in its row and checks the position again
before talking.

The runner accepts these boundaries only. It cannot resume in the
middle of the hideout puzzle. Use each returned branch with its own
checkpoint IDs. The optional `report.mahogany` records current story
facts and new activity separately. A C14 restore can report both
hideout proofs without reporting a new Gyarados fight or repeating
the hideout dialogue.

With the private fixture and native bridge configured, run the existing
episode and the campaign test that restarts the worker at each boundary.

```sh
cargo test --locked --release --test native_episode5 -- --ignored
```

### Goldenrod basement door

Use `campaign --session "$BRANCH" --checkpoint "$C15_ID" --until C16`
to return from Mahogany Gym via Route 42. The runner checks for a Surf
user, heals, climbs the Radio Tower, confirms the Basement Key and uses
it at the underground door. Only the door event proves C16.

The sum of `report.milestone_frames` values and `report.observation_frames`
equals `report.frames`. Each milestone includes discarded trials. Initial
scene sampling is counted separately. The trip to Day Care is included
only in `total_frames`.

### Underground switches and Radio Tower

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C16_ID" --until C18
```

C17 starts at the opened underground door. It takes the rival battle,
uses the switches in order 3, 2, 1 and collects the Card Key in the
warehouse. The switch label and Yes cursor appear on separate screens.
Recognition lasts for one interaction at a single tile. The runner checks
the map, facing, switch state and Card Key flag again before accepting a
marked Yes. Each switch must change state before the runner proceeds.

C18 starts in the warehouse with the Card Key. It uses the emergency
switch, leaves the basement, heals in Goldenrod and returns to the tower.
The controller checks the Card Key slot on 3F and the tower clearance
event on 5F. The C17 and C18 checkpoints can each seed a fresh worker.
Intermediate switch positions and mid-battle snapshots are unsupported.

The runner can walk back after a defeat on the way to the Basement Key,
before reaching the first switch or after unlocking the tower. Each stage
allows three return trips within the original frame budget. The runner
checks for a fully healed party at the Goldenrod healing center entrance
and matching quest flags. It uses the northern underground entrance to
reach the switches from the center.

The private `native_episode5` suite above also checks C16 through C18,
including a repeat at each completed boundary and per-milestone frame
totals. Keep the session and its checkpoints local.

### HM07 Waterfall

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C18_ID" --until C19
```

Start at the cleared Radio Tower on 5F with a party member that knows
Surf. The runner heals in Goldenrod, crosses Route 42, heals in Mahogany
and heads east on Route 44. On Ice Path 1F it plans again after each stop,
avoiding warps and the item itself. It checks for position (30,7) facing
right before taking the machine at (31,7). The receipt event and TM/HM
pocket slot 57 must agree before and after pickup. C19 ends on this floor.
It does not teach Waterfall, cross the cave or publish a game save.

Each invocation gets a separate frame budget. For a long run from a blank
game, consider `--budget 2400000`. In one Linux Crystal 1.1 run Chikorita
needed 1,731,390 frames just to reach C18, exceeding the 1,600,000 default.

On Linux with English Crystal 1.1, a Cyndaquil checkpoint from C18 on
`08f210b` took 40,638 frames to reach C19, including two observation
frames. A separate worker restored C19 and completed in two frames
without replaying a milestone. The private `native_episode5` suite
checks the receipt, pocket and map on both arrival and restore.

### Crossing Ice Path

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C19_ID" --until C20
```

Use the branch containing the Waterfall checkpoint and a party member
that knows Strength. On B1F the controller checks the position of the
central boulders before each push. It drops boulder 2, deliberately
falls through hole 3 and uses the dropped rock as a stop on B2F. Each
slide needs two fresh readings at the same location before the next move.

The old `crossed_ice_path` observation key tracked only event 1802.
It is now named `ice_path_boulder_2`. The campaign also checks
`visited_blackthorn` and requires the city map before accepting C20.
The command stops before the gym and leaves the parent save alone.

The private `native_episode5` test runs the crossing from C19 and
repeats it with 2 through 20 neutral frames before dispatch. Each
trial opens a fresh worker on the same checkpoint. These trials vary
timing while keeping the party and inventory fixed.

On Linux with English Crystal 1.1, all 20 staggered starts from one
Cyndaquil checkpoint reached Blackthorn City. Including the initial
delay, the crossings took 13,558 to 25,553 frames. Reopening the
undelayed result in another worker took two frames and no new milestone.

### Blackthorn Gym

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C20_ID" --until C21
```

The runner heals in Blackthorn and takes the west stairs to 2F.
It solves the southern pair of boulders first, then the upper pair.
The drops at (8,7) and (8,3) open the two crossings on 1F. The western
hole at (2,5) is optional. Before challenging Clair the runner checks
the two events, the tile beside her and the direction the player faces.

After a loss the runner allows five return trips within the same frame
budget. It requires the center exit at (21,30), full party HP, both
bridges, no victory event and no Rising Badge. It stops if a required
fact is unread. A C21 checkpoint means Clair was beaten in the gym.
The player still needs Dragon’s Den for the eighth badge.

A Linux Crystal 1.1 run from a Cyndaquil C20 checkpoint took 73,694
frames including travel after defeat. Restoring C21 in a fresh worker
took two frames with no new milestone.

### Dragons Den

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C21_ID" --until C22
```

Use the branch containing the Clair victory checkpoint. The runner
leaves the gym, heals and teaches Whirlpool if needed. It checks HM06
compatibility from the session ROM and prefers a helper over the lead.
**A full moveset can lose a non-HM move on the copy.** The runner
preserves protected field moves and checks for Surf and Whirlpool
before leaving for Dragon’s Den.

From (10,19) the player faces south and uses Whirlpool. The terrain
reader cannot distinguish the obstruction from clear water, so the
runner requires the player to reach (10,21). It then enters the shrine,
checks each menu against the current question and confirms the visible
cursor before answering. It stops in the shrine after the Rising Badge.
This route does not take the optional gift, enter the League or publish
a game save.

In a Linux Crystal 1.1 run, a Cyndaquil campaign took 27,640 frames
from C21 to C22. A fresh worker observed all eight badges, no wrong
quiz answer and a Krabby with Surf, Strength and Whirlpool. Restoring
C22 took two frames and replayed no milestone.

### Indigo Plateau

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C22_ID" --until C23
```

Start inside the shrine after the clean quiz. The runner crosses back
through the whirlpool and heals in Blackthorn. It checks the ROM for
Waterfall compatibility and prefers a non-lead with a free move slot.
If no member qualifies, it can fish for a level 10 Poliwag. This needs
a healthy lead, a registered Old Rod, space in the party and a ball
pocket containing only Poké Balls or Great Balls. It checks the catch
against the observed DVs and refuses move replacement.

The descent uses the ROM's ledges and observed obstacles. After healing
in New Bark Town the runner checks the western cascade in Tohjo Falls,
uses Waterfall, descends the eastern side and heals on Route 26. The
badge gate leads to two ladders and the rival in Victory Road. A loss
can return the player to Blackthorn and stop the run. Inspect the
stopped checkpoint. On a new campaign request the runner can resume
from the Center door at (21, 30) if the party is fully healed, already
knows Surf, Whirlpool and Waterfall, and the badge, HM and visit checks
agree. Use the stopped branch as the session. This skips the shrine and
does not catch another helper. Otherwise keep the earlier C22 checkpoint.

In a private Linux check a failed Victory Road attempt left a prepared
party outside the Blackthorn Center. Resuming its stopped checkpoint in
a new worker reached C23 in 113,328 frames. Another fresh game with
Cyndaquil reached Indigo and stopped against Bruno. One C4 checkpoint
in that run changed position during neutral settling. The export failed
before opening SAVE. A milestone refusal identifies the changed field
and step without publishing a different position as the requested save.

The Indigo checkpoint requires a new visit flag and a healthy party
at the nurse's counter. It stops before the Elite Four.

On Linux with English Crystal 1.1, one Cyndaquil campaign took 160,602
frames from C22 to C23. A fresh worker checked that the Indigo visit
flag changed from false to true. Typhlosion reached level 57, Krabby
kept Surf, Strength and Whirlpool, and a level 10 Poliwag knew
Waterfall. Reopening C23 took two observation frames and no tasks.
A separate probe from the badge gate lost once and reached the center
on a second timing. This is one route, with no League win rate yet.

### Qualify a Crystal decision table

On main after v0.7.0, inspect a private schema 1 table offline.
Only the table, seed and margin options apply to this mode.

```sh
brutemon model-eval --table "$TABLE" --qualify-only --seed 7 --margin 3
```

Exit zero means the report was produced. Check `qualified` and
`blockers` before proceeding. A malformed table fails validation.
`max_improvement_points` is the script's mean regret on the sealed
split. With no sealed decisions it is null. The four sealed decisions
in the earlier Hive Badge pilot allowed only 0.37 points of improvement,
below the required three points even at zero inference cost.

The check requires 100 open and 200 sealed decisions, at least 30
distinct run IDs, all three starters, 100 distinct fixed waits and
100 trials per option. A run must keep one starter, appear on one
side of the split and use each decision frame once. All options need
consistent scores for a common milestone and frame budget. More than
half the sealed decisions tied across all options blocks qualification.
The script must beat the seeded random baseline. The reported gap
is descriptive. Aggregate records cannot authenticate the source runs,
prove which waits were played or establish statistical independence.

For an explicitly approved local server, add `--strict` to the model
command. This checks the table before contacting the server. Keep
the margin at least three points and the timeout at most 2000 ms.

```sh
brutemon model-eval --table "$TABLE" --strict --allow-local-server \
  --url http://127.0.0.1:11434/api/generate --model "$MODEL" --seed 7
```

Strict mode refuses a blocked table and includes `qualification` on
success. Without `--strict`, even a favorable model verdict on a
small table is exploratory. Neither command enables a live chooser.

### Local decision providers

`model-eval` compares a saved decision table. It cannot control a game.
The CPU baseline and [offline ranker](#offline-skill-ranker) need no server.
For either optional backend first inspect the table, approve the local
service and check that its own network access and cloud inference are off.
Loopback address validation does not sandbox someone else's server.
The following examples require an already running local service.
The client uses literal IPv4 and IPv6 loopback for `localhost`. A single
elapsed deadline covers connection attempts, partial writes and reads.
The [Route 29 comparison](measurements.md#20-world-observation-and-local-coaching)
records what happened when a running provider missed the limit.

```sh
brutemon model-eval --table decisions.json --backend ollama --model qwen3.6:35b --url http://127.0.0.1:11434/api/generate --allow-local-server
brutemon model-eval --table decisions.json --backend nanojev --model local-checkpoint --url http://127.0.0.1:8765/api/evaluate --allow-local-server
```

Use `--strict` for qualification. A small exploratory table cannot establish
promotion. Never download a model automatically. A scorer needs evidence
on unseen lineages, calibration and abstention, then a worker budget test.

- Ollama Choice uses [structured outputs](https://docs.ollama.com/capabilities/structured-outputs), temperature zero and a 128-token output budget. Keep the exact ID and legal option indices. The local validator still checks every reply. Known `:cloud` and `-cloud` suffixes are refused. The general text request stays separate. Model names refer to installed models only.
- NanoJev sends one state and a Choice question to the [reference evaluator](https://github.com/TianyuCodings/NanoJev/blob/72fd07cbf2d96757416b0fb280a6c1de340490a7/scripts/predict_toy_decisions.py). The model name records the operator's label. The server selects its loaded checkpoint. The state ID binds the decision, run, frame, observation and ordered skills. Keys map to numeric option indices regardless of JSON order. Never send wins, losses, labels or the scripted pick. A unique maximum above 0.5 is required. The threshold is an abstention rule, not calibrated confidence. Missing, duplicate, extra, contradictory and unnormalized values fail validation. Ties and low support count as deferrals, with the script used for comparison. Weighted Choice is the only supported primitive. A compatible test server is not evidence of trained performance.

Run `cargo test --locked --lib local_model` for loopback fixtures including reordered menus, late answers, malformed distributions and stale IDs. Do not expose an external model service or allow direct input. [JevAgent](https://github.com/taoszhang/JevAgent) has separate code and checkpoint terms. [Local Jev](https://github.com/hanzhi227/local-jev) has a different protocol. Neither is bundled or assumed compatible with NanoJev. TypeSafe's [Choice, Score and Noul](https://docs.typesafe.ai/introduction) are design references only.

### Offline skill ranker

Run a CPU comparison on a private decision table without a server.

```sh
brutemon model-eval --table "$TABLE" --offline-ranker --seed 1
```

The only optional argument is the random seed. Require a common milestone
and frame horizon, consistent scoring, one trial per fixed wait, open and
sealed rows, and separate run IDs across splits. A run must keep the same
starter and cannot repeat a frame. The file cannot prove actual ancestry.

The baseline pools successful milestone trials by skill family on open
rows. It sees no state text, outcome, script choice or run ID at prediction
time. For example, all travel destinations share a rate. Each forecast
lists estimated clean win rates in basis points in the sealed row's option
order. These are separate estimates per action and need not sum to one.
An unseen family or tied leaders defer to the recorded script. Read the
zero-based `resolved_index` for the scored action. Coverage counts picks
before fallback. Regret includes fallback. Brier score averages squared
error across known option trials including deferrals and is null when
none were scored. Both regret and Brier score are better when smaller.

On the [recorded pilot](../tests/native_local_model.rs), two open rows
and four sealed rows produced two picks and two deferrals. Mean regret
was 11.605 points against 0.3725 scripted and 22.59 random at seed 1.
Brier score was 0.70017448 over 192 scored trial outcomes. The script
remains the default. These data are too small to qualify a provider.
This is a frequency baseline. No model weights, network, game session,
live authority or promotion are involved.

The offline ranker also returns `scorecard`. For each sealed menu with at
least two options it reverses the menu and, for three or more, rotates
it left once. It compares decisions and forecasts by original position
before fallback. Read unseen skills and tied leaders separately from
picked and deferred regret. The calibration bins cover known predictions
only. Each trial has equal weight and the last bin includes 100 percent.
Empty groups report null. These tests do not evaluate Ollama or NanoJev.

### Offline route checks

On main after v0.7.0, use `brutemon guide --game red-en --goal route-checks --json`
or select `blue-en` or `crystal-en-1.1`. The local guide exposes the
same goal. Inspect `evidence.source` and each check's state, prerequisites,
confidence and source locations. Supplying the corresponding Red or
Blue ROM with `--rom` checks the Route 1 table digest. This says nothing
about a particular step in grass. The second check covers the rumor
about Bill's garden. Crystal distinguishes Tuscany's Tuesday gift
from a Virtual Console event unavailable on this build. Live eligibility
and receipts remain unknown. No check sends input.

### Return to the original replay

On main after v0.7.0, open a recording with `brutemon replay`.
Space pauses playback and S changes speed. Wait for a picture, then
press T or choose **Take control here**. Check for the **YOU** badge.
The first takeover uses the frame presented by the window, even if
the worker has advanced. Reconstructing a frame can take time on a
long recording. Arrows move, Z and X send A and B, Enter sends Start,
and Space sends Select during manual play.

R or **Return to original replay** switches back to the recording.
The original retains its pause setting. Press T or choose
**Resume manual play** to continue the same manual branch, even
after watching another part of the recording. The window holds one
manual branch in memory. Closing it loses manual progress. A copy
of the source checkpoint, when available, contains only the source.
The original recording stays unchanged. This window cannot replan
from the manual branch or continue with autopilot.

### Record a shrine to Hall run

On main after v0.7.0, use an English Crystal 1.1 session with the
completed Dragon Shrine save described below. Allow time for a
second pass over the entire recording.

```sh
brutemon campaign --session "$SESSION" --saved --until C25 \
  --conserve-road --budget 600000 > run.json
recording=$(jq -er .recording run.json)
brutemon verify "$recording" --rom "$ROM"
brutemon replay "$recording" --rom "$ROM"
```

Keep the sibling private. Its `recording` directory includes the
starting save and a schema 3 run proof. The CLI records Continue,
the approach and the League in one timeline without restoring at Indigo.
`total_frames` counts gameplay only. The additional cold boot checks
New Bark, the Hall flag, trainer and team. Replay compares memory and
save hashes at C22, C23, C24 and C25 before publication. Check
`fresh_boot_verified` and `replayed`. A stop retains the campaign copy.
The desktop shows up to four intermediate jumps plus start and end.
Playback alone does not check hashes at milestones.

The verifier rejects a tail without a final sample or saved end.
It checks recorded hashes, not attached species, DVs, side saves or
claims about who played. The imported save contains earlier progress.
The timeline stops at the Hall autosave before the credits.

On Linux, the named Meganium start took 312,110 frames and the
Typhlosion start took 321,900. Both reopened and passed separate
four-milestone verification. These are reruns of known winning starts.
For the ignored native test set `POKEBRUTE_CRYSTAL_ROM`,
`POKEBRUTE_C22_SAVE` and `POKEBRUTE_BACKEND`, then run
`cargo test --locked --test native_training shrine_save_to_hall -- --ignored`.

Read `approach.victory_road` here or `report.victory_road` on C23.
If the saved campaign reaches Indigo and then stops during League play,
stderr includes one JSON line with the completed `victory_road` report.
The command still fails. Use the stop checkpoint information to inspect
the branch. Only a successful run can establish a Hall result.

An interrupted approach emits road evidence on stderr when available.
Compare lead HP, status and move PP after the Route 26 rest, at the
entrance, around the rival and after healing. Command menu sightings
can miss opponents. RUN taps cannot confirm escapes. Ordinary pocket
changes are net counts across the measured segment. Missing readings
are unknown. No counters change the battle policy.

### Where Victory Road costs accumulate

On current main, open `report.victory_road.legs` for a C23 success,
`approach.victory_road.legs` for a saved C25 success or
`victory_road.legs` on the diagnostic line of a stopped attempt.

| Key | From | To |
| --- | --- | --- |
| `route_26` | Route 26 rest house | Victory Road entrance |
| `cave` | Entrance | Last reading before the rival |
| `rival` | Pre-rival reading | First observed exit after the battle |
| `to_indigo` | Exit | Verified healed party at Indigo |

For a C23 output file, inspect `jq '.report.victory_road.legs.cave' indigo.json`.
Each leg lists elapsed frames and net item changes by item ID.
Positive numbers mean gains. An empty object means no net change.
The lead report separates current HP from maximum HP and includes
levels gained. For each move, `pp_delta` is final PP minus initial PP
and `depleted` means positive PP fell to zero. A refill can mask use
within a leg. Compare the legs separately.

Missing endpoints give a null leg. A rewind invalidates the comparison.
Lead comparisons require the same species and DVs, unique in both
parties, with no level regression. Unread pockets, ambiguous leads or
changed moves leave their respective comparisons null. The controller
does not select a policy from these measurements.

A Linux recheck on 2026-12-30 used two completed shrine saves, no extra
wait after Continue and a 350,000 frame C23 budget. These four runs
repeat existing starts. Do not add them to the 44 attempts below.

| Lead | Policy | Cave frames | HP at entrance and before rival | Cave PP change | Indigo |
| --- | --- | ---: | --- | --- | --- |
| Typhlosion | Default | 31,320 | 85 to 54 | Flame Wheel -10, Ember -1 | Returned to Blackthorn |
| Typhlosion | Conserve | 49,772 | 85 to 85 | 0 | Healed |
| Meganium | Default | 41,320 | 168 to 169 | Razor Leaf -16, Headbutt -1 | Healed |
| Meganium | Conserve | 46,712 | 168 to 168 | 0 | Healed |

Both default leads gained a level in the cave. Both conservation
leads stayed at their entrance level and took longer. Typhlosion
had already lost 92 HP between the rest house and the entrance in
both runs. That makes the approach worth measuring separately before
choosing a healing detour. These examples leave the default unchanged.

### Route 26 recovery and rival readiness

For a completed Crystal shrine save, try a bounded run on a copy.

```sh
brutemon campaign --session "$SESSION" --saved --until C23 \
  --rest-road --conserve-road --budget 350000 > indigo.json
jq '.report.victory_road | {gate_arrival, second_rest, gate_return, detour: .legs.rest_detour, rival_readiness}' indigo.json
```

Choose either option independently. Both default off. The CLI accepts
them for C23 or a saved run through C25. The MCP `campaign` tool takes
optional booleans `rest_road` and `conserve_road` for checkpoint C23 only.
Keep both off if challenge permissions are unclear.

At the Route 26 gate, `--rest-road` checks non-egg party members for
lost HP or status. Low PP alone does not trigger a trip. A valid hurt
party with a living lead can return once to the house. Verify the heal
there, then recheck on return. Extra walking can trigger battles, spend
items or run out of frames. `legs.rest_detour` measures the round trip
inside `legs.route_26`. A null value means no complete round trip was
observed. The first house reading remains the original baseline.

At (13,9) in Victory Road, `rival_readiness` screens the actual lead
against the [three Crystal rival teams](https://github.com/pret/pokecrystal/blob/master/data/trainers/parties.asm#L149-L175).
Each scenario counts how many of one or two scored attack attempts
per foe the lead cannot cover. PP shared between targets can only
be assigned once. This ignores damage rolls, misses and incoming
attacks. A zero shortfall cannot predict victory. Healthy reserves
at least level 34 with a scored opening attack are candidates for
review. Supplies list recognized medicine and potential lead benefit.
An unread pocket is null. The assessment sends no inputs.

Eight Linux C23 trials on 2026-12-30 repeated two existing starts with
no extra delay and a 350,000 frame limit. The four policies per
team below use the same original save. Keep them out of the earlier
44-attempt denominator.

| Lead | Policy | HP before rival | Frames to arrival or stop | Outcome |
| --- | --- | ---: | ---: | --- |
| Typhlosion | Default | 54 | 172,000 | Blackthorn |
| Typhlosion | Conserve | 85 | 196,152 | Indigo |
| Typhlosion | Rest | 26 | 209,406 | Blackthorn |
| Typhlosion | Both | 125 | 197,922 | Indigo |
| Meganium | Default | 169 | 179,670 | Indigo |
| Meganium | Conserve | 168 | 184,974 | Indigo |
| Meganium | Rest | 190 | 169,704 | Indigo |
| Meganium | Both | 190 | 169,704 | Indigo |

The detour took 5,188 frames for Typhlosion and 5,180 for Meganium.
Later encounters changed too. These two starts do not establish that
either route is best. To repeat the private Fire checkpoint comparison,
use the same environment as the [wait 14 test](#typhlosion-at-wait-14).

```sh
cargo test --locked --release --test native_road_regression \
  gate_detour_rejoins_the_route_and_preserves_the_first_rest -- --ignored --exact
```

### Victory Road escape comparison

On main after v0.7.0, start from a completed C22 Dragon Shrine save
with HM07 before visiting Indigo. The latest session revision boots
on a sibling. A recovery warning, unsupported save or missing proof
stops the run. The Continue sequence counts against the frame budget.
Use the returned branch and checkpoint together for the League.

```sh
brutemon campaign --session "$SESSION" --saved --until C23 \
  --conserve-road --budget 350000 > indigo.json
brutemon campaign --session "$(jq -r .branch indigo.json)" \
  --checkpoint "$(jq -r .checkpoint indigo.json)" \
  --until C25 --budget 600000 > hall.json
```

Saved starts are CLI-only. A saved C25 run also accepts both road options. Select exactly one start from
`--saved`, `--new` and `--checkpoint`. Omit `--starter` with a save.
The sibling from `--saved` is beside the source. Check `source_revision`,
`conserve_road` and `total_frames` in the report. `--conserve-road`
also works with the other starts for C23. It changes the wild escape threshold
from below 40 percent HP to below full HP only on an identified Crystal
Victory Road battle. Full HP still favors fighting. The ordinary shiny
stop, wait for unread encounters and fallback after up to three RUN
confirmations still apply. Do not use this option in a no-escape run.
There is no automatic restart after a blackout.

A Linux comparison used two C22 saves. After Continue, a private driver
waited 0, 2, 4 or 6 neutral frames before the C23 request, once per
threshold. Each C23 success required a reopened checkpoint. Each then
got one standard C25 attempt with no extra delay. Count losses before
Indigo in the original denominator.

| Lead | Threshold | Reopened Indigo | Reopened Hall |
| --- | --- | ---: | ---: |
| Meganium | 40 percent | 2/4 | 0/4 |
| Meganium | Full HP | 3/4 | 1/4 |
| Typhlosion | 40 percent | 1/4 | 0/4 |
| Typhlosion | Full HP | 2/4 | 1/4 |

Both Hall results came from delay zero. The CLI reproduced both from
fresh imports. Meganium arrived at the rival at level 57 with 168/190
HP and 22 Razor Leaf PP, versus level 58 with 169/193 HP and 6 PP on
the default route. Typhlosion arrived with 85/180 HP and 21 Flame
Wheel PP, versus 54/183 HP and 11 PP. The winning routes took 184,974
and 196,152 frames to Indigo respectively, then 127,136 and 125,748
to C25. Both saves booted in New Bark Town with the Hall flag and
matching team, including after export and reimport. The named party
kept Nepo Baby and Sushi. The related trials changed levels, timing
and PP together. They do not establish general odds or a level 50
qualification. The default remains unchanged.

A repeat of delay zero with battle reporting enabled gave these
Victory Road observations. Counts cover the cave alone, starting
after Route 26. The Typhlosion loss returned to Blackthorn and
emitted partial evidence. The last opponent seen at a command
prompt was Golbat. That does not establish which move ended the fight.

| Lead | Policy | Wild battles seen | RUN taps | HP after rival |
| --- | --- | ---: | ---: | ---: |
| Meganium | Default | 16 | 0 | 109 |
| Meganium | Conserve | 28 | 28 | 132 |
| Typhlosion | Default | 10 | 1 | Unknown |
| Typhlosion | Conserve | 30 | 30 | 52 |

No repeated RUN taps were observed in these four cave segments.
The tracker waits for a live command prompt before recording the
opponent. The previous wild species can still be visible when
the game first reports a trainer battle.

#### Additional delays and Route 45 recovery

A second comparison added delays 8, 11, 12, 14, 16, 18 and 39 to the
four above. This gives 44 trials in total, including the first 16.
Every successful C23 checkpoint was reopened. Each Hall save was
exported, reimported and checked from a cold boot.

| Lead | Threshold | Reopened Indigo | Reopened Hall | Winning delays |
| --- | --- | ---: | ---: | --- |
| Meganium | 40 percent | 5/11 | 0/11 | None |
| Meganium | Full HP | 8/11 | 1/11 | 0 |
| Typhlosion | 40 percent | 5/11 | 1/11 | 14 |
| Typhlosion | Full HP | 6/11 | 3/11 | 0, 11, 39 |

Both Typhlosion attempts at delay 16 stopped on Route 45 at (11, 49).
The planner had ruled out tiles after stalled steps. On restoring a
copy, the western step was available. The descent now allows one
32-frame neutral recheck per map when no path remains and there are
inferred obstacles. A fresh observation must confirm the same location,
trainer, party and supplies before discarding the earlier stall marks.
Warps and current occupied tiles still constrain the next search. A
second failure stops the route.

The two reruns reached reopened Indigo checkpoints in 177,954 frames
at the default threshold and 174,220 with the opt-in. The subsequent
League attempts stopped against Lance and Karen respectively. Keep
these reruns separate from the original 44.

For a private CLI regression, set `POKEBRUTE_CRYSTAL_ROM`,
`POKEBRUTE_C22_SAVE` (one known-winning save) and `POKEBRUTE_BACKEND`.

```sh
cargo test --locked --test native_training shrine_save_to_indigo -- --ignored
```

#### Typhlosion at wait 14

Pair the original 44 attempts by starter and delay. Of 22 pairs,
17 lost under both policies. Conservation alone won with Meganium
at delay 0 and Typhlosion at 0, 11 and 39. The default alone won
with Typhlosion at 14. For five independent, equally likely signs,
the two-sided probability of a split at least as uneven as four to
one is 0.375. This is illustrative because these timings share starts.

To replay the exception, set `POKEBRUTE_CRYSTAL_ROM`,
`POKEBRUTE_C22_SAVE` (the matching Typhlosion shrine save) and
`POKEBRUTE_BACKEND`. Keep the output private.

```sh
cargo test --locked --test native_road_regression \
  typhlosion_wait_14_compares_both_road_policies -- --ignored --exact --nocapture
```

Both copies wait 14 neutral frames after Continue. Compare the first
shared battle observation with different escape thresholds, the first
different input, lead HP, move PP, items and frames. Reopen each
Indigo checkpoint for the League. Require a verified default win.
The opt-in may reproduce the measured faint against Lance or earn
a verified win. Other failures stop the test. Keep reruns out of the
original 22 pairs.

### Crystal League readiness

Use an Indigo Center checkpoint or an independently booted C23 save.
The report runs on a temporary copy without entering the League.

```sh
brutemon plan-prep --session "$BRANCH" --checkpoint "$C23_ID" --league > readiness.json
brutemon plan-prep --session "$IMPORTED" --saved --league
jq '{backup_slots, cautions, shopping, owned_machine_options}' readiness.json
```

- `team_super_effective_pp` budgets the whole healthy level 40+ party
  against Karen and Lance at one, two and three attempts per opponent.
  Each scenario starts over with the observed PP. The allocation first
  covers as many super-effective uses as possible, then maximizes total
  move score. A teammate's slot can spend each point once. Three Ice Beam
  PP can cover one attempt on each Dragonite or go to other foes.
  `uncovered` counts missing super-effective attempts. Neutral moves
  can still help. No damage, safe entry, hit or win is inferred.
- `reserve_pp_comparison` adds each healthy reserve below level 40 to
  the same baseline separately. Read `additional_covered_attempts` in
  one, two and three attempt order. Even an overlapping move can help
  if the current team lacks PP. These estimates hold species, moves and
  PP fixed. Check the XP, move and evolution decisions before training.
- `backup_slots` requires full HP, no status, at least level 40 and a
  scored attack against a listed opponent. Level 40 is [Will's opening
  level](https://github.com/pret/pokecrystal/blob/master/data/trainers/parties.asm).
  It cannot establish a safe switch.
- Check the party's Karen and Lance matchups alongside current PP.
  `effectiveness_tenths` uses 10 for neutral. The move score uses power,
  accuracy and types. `pp_pressure` compares available uses with one
  preferred attack per opponent, including three Dragonite. Earlier
  rooms, misses and repeat attacks can exhaust the move sooner.
- Each non-egg member has independent `pp_scenarios` for one, two and
  three attempts per opponent. Check `moves[].shortfall` before substitutions.
  The planner reserves preferred uses first and then spends remaining PP
  on alternatives to cover as many remaining uses as possible. Among
  equally complete assignments it minimizes total score loss. Check
  both `uncovered_uses` and `unscored_foes`.
  A zero shortage cannot establish that a member covers every target.
  The scenarios exclude earlier fights, replenishment and hit outcomes.
- `owned_machine_options` lists compatible learners for favorable hits.
  Check `new_targets_for_member` for type coverage beyond a member's
  usable attacks. A free slot can only be filled once. Alternatives
  compete for single-use TMs. Null means unread. An empty list means no
  qualifying options. Never assume permission to overwrite a move.
- `shopping` uses the campaign's Indigo shop planner. Check `available`
  before reading purchases and money remaining. A refused quote gives
  a reason. The report cannot authorize a purchase.

On Linux the CLI checkpoint and imported save gave the same assessment
apart from source metadata. A local stdio client called `league_readiness`
on a second checkpoint, matched the CLI result and rejected an outside
session. The original files retained their hashes.

### Reserve training checks

For each ranked reserve inspect `training_xp.current`, `to_next_level`
and `to_screen`. Missing or inconsistent experience gives a null estimate.
The report uses the current species growth curve, learnset and evolution
data in the verified ROM. `training_checks` covers level-up moves and the
earliest possible level, stat or friendship evolution through level 40.
No friendship or stat condition is assumed satisfied. Check
`xp_to_first_review` before the next battle. One award may cross several
levels. `last_free_slot_fills_at` assumes the current species and all
offered moves accepted. Re-read after every change. A player cap takes
priority over the screening level. No training or teaching is performed.

### Crystal lead rotation

Available on main after v0.7.0. Compare the current moves and PP of
each healthy reserve at the level 40 screening threshold. Check
`reserve_training.machine_stock_known` before interpreting machine
choices. The ranking counts distinct new Karen and Lance matchups
with a type advantage, then prefers fewer levels to train and cheaper
options (no machine, reusable HM, single-use TM). It considers only
one free slot. Raising a level can change moves and species. Read the
report again after training.

```sh
jq '.reserve_training' readiness.json
# Only if this team has Poliwag in slot six and the player wants it leading.
brutemon rotate-lead --session "$BRANCH" --checkpoint "$C23_ID" \
  --slot 6 --species Poliwag > rotated.json
brutemon plan-prep --session "$(jq -r .session rotated.json)" \
  --checkpoint "$(jq -r .checkpoint rotated.json)" --league
```

Start on foot at the Crystal Indigo Center with all eight Johto badges,
the Indigo visit, full party HP, no status and readable pockets. Use
the one-based reserve slot and its species, even for a nicknamed member.
The command makes a sibling branch and prints its path on stderr.
The game remembers the last party cursor. The controller follows it
back to slot one, locates SWITCH among the current field moves, checks
each destination and reopens the new checkpoint in a fresh worker.
Use the returned session and checkpoint together. To reverse the swap
on another copy, repeat with that pair, the same slot and the original
lead's species. To return to the same frame, use the original checkpoint.

This CLI command makes no in-game save. Use [milestone-save](#crystal-milestone-saves)
separately for a bootable result. No training, teaching or League entry
is implied by a successful rotation. An unexpected screen stops the
command. Discard an incomplete branch after inspection.

For the private regression, set `POKEBRUTE_C23_SESSION`,
`POKEBRUTE_C23_CHECKPOINT` and `POKEBRUTE_BACKEND` to a healed start
without eggs and the matching bridge. Run
`cargo test --locked --test native_rotation -- --ignored`.

On Linux, two starts with the named team and one with the Fire starter
passed the wrong-species check and every occupied reserve swap in both
directions. A separate slot-six Poliwag rotation also passed the in-game
save and fresh Continue check. The Fire starter's existing five-frame
delay still reached a reopened Hall save in 124,425 frames from C23.
That replay starts with its original lead. Voluntary battle switch
checks have synthetic coverage. These runs do not establish a win rate
or a safe switch into an attack.

### One shared training win

On main after v0.7.0, use a healed English Crystal 1.1 checkpoint at
the Indigo nurse, facing the counter at (3, 9). Choose a reserve by
one-based slot and species, even if it has a nickname.

```sh
brutemon train-reserve --session "$BRANCH" --checkpoint "$C23_ID" \
  --slot 6 --species Poliwag --level-cap 12 --budget 30000 > trip.json
jq '.training, .session, .checkpoint' trip.json
```

Before changing the lead, the game needs to distinguish each training
partner by species, level, DVs and maximum HP. Different nicknames
cannot separate otherwise identical partners in battle. After the
delay, departure requires a newer observation at the same nurse
counter with the expected party, player and pockets.

Use an original-trainer lead at level 40 or higher and an original-trainer
reserve below your cap. Restore HP, status and PP across the entire
party, including moves boosted with PP Ups. Remove all held items
and leave eggs behind.
The command needs a full read of the party and pockets. It does not
enforce custom challenge rules. Skip this trip if your rules forbid
switching, shared XP or nurse healing.

For a series, add `--trips N` (1 to 5, default 1). A single budget of
1 to 60000 gameplay frames covers the whole series. Each trip includes
the requested delay. Initial and verification observations are outside
this budget. Stop at the level cap or the trip count, whichever comes
first. Each completed trip leaves a separate healed checkpoint on the
same sibling. A fresh worker verifies it before the next trip.

The agent tool `train_reserve` requires a session below the configured
sessions directory, checkpoint, slot, species, level_cap, frames and
max_seconds. The optional trips and delay match the CLI. For example,
supply this argument object with your own session and checkpoint.

```json
{"session":"SESSION","checkpoint":"checkpoint-1","slot":5,"species":"Krabby","level_cap":16,"frames":60000,"max_seconds":120,"trips":2}
```

Read `trips` for completed wins and their checkpoint IDs. On success,
`training` describes the last win and `frames` counts all gameplay.
On a controller stop, the CLI exits nonzero and the agent sets
`isError`. A complete stop report includes the reason, consumed frames,
completed trips and `last_verified_checkpoint` (null before the first win).
The separate `checkpoint` can be mid-trip. At exact budget exhaustion
between trips both IDs refer to the same healed team. Cancellation,
timeout or a worker failure may leave no structured report. Inspect the
branch before continuing.

Each trip rotates the reserve to the front,
walks through Route 23 and searches up to sixteen short passes on
Victory Road. The budget covers the trip after initial observation,
including any extra neutral frames from `--delay N` (0 to 600, default
0). Use the same source and delay for comparisons. Record every stop.
A changed delay can change both the encounter and the battle.

Before send-out the game has no active lead modifiers. Only the
verified greeting can advance in that state, with the party lead
matching the decoder. The switch still requires fresh modifier data.
The greeting and switch steps reject an unread opponent, a mismatched
species label or an uncertain battle field, including nested fields.
The first B press can arrive before the greeting accepts input. Allow one
retry only after at least 80 more frames of the same observed greeting,
ignoring the blinking triangle. Changed text cancels the retry. Keep the
32-observation limit and recheck the opponent before each press.

A Linux comparison on 2026-12-31 used one Indigo team, level 10 Krabby
and Poliwag separately, delays 0, 1, 5, 14, 30 and 60, five requested
trips, level cap 16 and 60,000 frames per request. Reopen the final
verified checkpoint after a stop. The original policy recorded 11
verified wins in 187,703 frames and three stalled Graveler greetings.
The retry recorded 13 wins in 210,540 frames and zero greeting stalls.
All twelve retry requests still stopped early. Five met Bind, five
reached a move review, one lacked safe participant conditions and one
found no encounter within sixteen passes. These related trials test
progress and refusal behavior on one start. They do not measure a League
win rate or qualify a complete training plan.

At the first wild command menu it checks both trainer IDs again,
rejects a trapped lead, and screens the veteran against the highest
supported opening hit including critical and multi-hit damage. For two
types it uses the higher bound across both rounding orders. The report
keeps `switch_damage_bound` and adds `training.switch_risk` with a bound
per move, all tied damaging threats and the HP floor for that hit. It
refuses shiny encounters, unsupported effects such as Bind and known
lethal entries. The estimate covers the switch turn only. The game
can still win a later turn. Both participants must have known XP.
The projected award must keep the veteran at its current level and
the reserve within the cap, without a possible evolution or new move.

Each win requires one verified switch, a win, the exact XP award on
both participants, healing, original party order and a fresh worker
reopening the result. Check `training` for XP per participant, levels,
frames, veteran PP spent and HP before healing. The command makes no
in-game save. Use [milestone-save](#crystal-milestone-saves) separately
to get a bootable result. A controller stop exits nonzero and prints
the sibling and stop checkpoint as JSON on stderr when checkpointing
succeeds. Inspect it before further play. It may be in battle or may
already have earned XP. The original checkpoint remains available.

For the private regression, use the same environment as the rotation
test with a known winning start and level 10 Poliwag in slot six.

```sh
cargo test --locked --test native_training train_reserve_preserves -- --ignored
```

For the two-win regression use a known two-win checkpoint with level
10 Krabby in slot five and the same environment variables.

```sh
cargo test --locked --test native_training_series -- --ignored
```

In one Linux run with a level 58 Meganium lead, Krabby gained 344 then
325 XP against two Graveler in 23360 gameplay frames. With a cap of
11 the same start stopped after the first win. Poliwag stopped before
a level 13 move decision and Magikarp before Bind on their second trips.
These examples exercise decisions and recovery, not League performance.

On Linux, two named-team checkpoints with level 58 Meganium produced
these results at delay zero, cap 12 and budget 30,000. Each cell shows
XP per participant and trip frames, or the stop reason.

| Reserve | First start | Second start |
| --- | --- | --- |
| Pidgey | Bind | No encounter in 16 passes |
| Togepi | Possible evolution | Possible evolution |
| Magikarp | 325 in 10,476 | 412 in 11,418 |
| Krabby | 344 in 11,349 | 363 in 11,503 |
| Poliwag | 412 in 11,422 | 325 in 11,524 |

Magikarp stayed at level 10. Krabby and Poliwag reached 11. All six
wins passed separate milestone saves, fresh boots and reimport checks
for party order, species, nicknames, DVs, levels, HP and move PP.
A one-frame budget on each original start produced a reopened stop
with the original party.

For the next Poliwag trip, try each delay from 0 through 5 on separate
copies of each level 11 result. The first start stopped five times on
the cap and once without an encounter. The second stopped twice on
Bind and once on the cap. Delays 1, 3 and 4 on that start reached
level 12 in 12,287, 12,683 and 11,984 frames respectively. All three
passed the same save and reimport checks. From each of those three
results, delay zero with the cap raised to 14 stopped before the
level 13 move. These checks do not measure League wins or validate
the route from other maps.

### Comparing League starts

The [named team baseline](#crystal-milestone-saves) and the updated
campaign both stopped in all 22 trials.

| Stop | Earlier | Updated |
| --- | ---: | ---: |
| Will | 1 | 0 |
| Koga | 0 | 5 |
| Bruno | 2 | 0 |
| Karen | 16 | 11 |
| Lance | 2 | 6 |
| Missing medicine | 1 | 0 |

Nine stops were against Houndoom. In 21 of 22 stops Headbutt had no PP
left. This cannot establish that an extra use would have won. The shop
quote on the second start was 21,000, leaving 17,867. For the next
experiment see the [team guide](crystal-team.md#one-free-move-slot).

### Compare League move use

On a private Crystal checkpoint, compare all three policies from the same
starting point and retain failed runs. Each invocation starts a separate
campaign copy. C25 can spend money on medicine and save on that copy.

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C23_ID" --until C25 --budget 600000 --league-pp standard > standard.json 2> standard.log
brutemon campaign --session "$BRANCH" --checkpoint "$C23_ID" --until C25 --budget 600000 --league-pp mixed > mixed.json 2> mixed.log
brutemon campaign --session "$BRANCH" --checkpoint "$C23_ID" --until C25 --budget 600000 --league-pp coverage > coverage.json 2> coverage.log
```

Use either C24 or C25. Omitting the flag preserves the standard policy
without the extra output. Explicit comparisons write a `League PP ` prefix
and JSON to standard error for each fight. Compare the reported battle
frames, outcome, HP and PP. These are party slot one observations.
Read move IDs alongside PP because a level-up can change the move.
A stopped fight can have an unread final party. The frame count here
excludes travel, shopping and care outside the battle routine.

Standard and mixed retain the earlier rule that can use the same cheaper move
twice. Mixed also considers a different opening hit against Will,
Koga and Bruno when the lead is above half HP with no status and no
known disabled slot. It requires a preferred move with at most 15 PP,
an estimated two-hit finish, and an alternative with more PP and at
least 95 base accuracy. The two estimated minimum hits must cover the
opponent's current HP. The next turn is a fresh decision. Misses,
flinches, stat changes and incoming damage can reverse the result.
An unread scene, menu, screen text, location, party or battle field
blocks early PP substitutions. Switch checks also reject unread nested
fields, including indexed party entries during selection and confirmation.
An unread item count or balance also
blocks the Indigo shopping quote and purchase. Unknown TM stock alone
does not block a medicine quote.

Coverage replaces the early move-saving rule against the same three
trainers. It sets aside two uses of the active member's preferred attack
for each Karen and Lance matchup. If repeating the strongest attack
would cut into that budget, it considers opening with a spare move
of at least 95 accuracy. The alternative alone or with follow-up hits
must fit the original two or three turns on minimum rolls and preserve
the average-roll turn estimate. This assumes hits land. The budget
cannot guarantee enough PP for later fights.

For each fight, `prompts.samples` records up to 96 changes at readable
command menus, including the active battler, opponent and current PP.
Compare consecutive samples only when the active member and move slots
match. The last hit may end a fight without another prompt. These are
observations, so a PP change cannot prove which foe took damage.
Check `interrupted` for lost continuity and `truncated` for a full buffer.

The local agent can pass `league_pp` to `campaign` with the same three
policies, checkpoint and budgets.
Successful comparisons include `report.league_fights` in order. A failed
command retains diagnostics on standard error.

### Check one League timing

Use the environment variables from [League qualification](#level-50-league-qualification)
with a private C23 start of any level. Set `POKEBRUTE_C23_WAIT` to one
neutral delay from 0 through 600 frames. Optionally set
`POKEBRUTE_C23_PP` to `standard`, `mixed` or `coverage` to collect the same comparison
with a fresh boot check on a win. The separate 100-start test keeps its
original policy. A stopped attempt fails the
test. Count every result. The comparison used 0, 2, 4, 6, 8, 11, 12,
14, 16, 18 and 39 for each of two checkpoints. These are related trials.

```sh
POKEBRUTE_C23_WAIT=0 cargo test --locked --test native_league_benchmark \
  league_timing_reaches_a_reopened_hall_save -- --ignored --exact --nocapture
```

On success the test requires a new Hall revision and checks New Bark
Town, the Hall flag and the ordered team after a reboot. The separate
100-start level 50 test still needs its own qualifying start.

### Early League move comparison

A Linux comparison used one C23 checkpoint per lead, delays 0, 2, 4,
8 and 14, and a 600000 frame budget including the delay. Each row
includes all five starts. The single-start test counts a stop as a
failure. Each Hall save below passed publication, fresh boot and
ordered team checks. Verification frames are separate.

| Lead | Choice | Will stops | Koga | Bruno | Karen | Lance | Hall | Gameplay frames |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Meganium | Standard | 0 | 1 | 0 | 3 | 1 | 0 | 406368 |
| Meganium | Mixed | 1 | 1 | 0 | 0 | 3 | 0 | 379230 |
| Typhlosion | Standard | 0 | 0 | 0 | 1 | 3 | 1 | 492204 |
| Typhlosion | Mixed | 0 | 0 | 0 | 1 | 2 | 2 | 537886 |

Typhlosion won at delay 0 with standard attacks and at 2 and 4 with
mixed attacks. Meganium reached Karen with no Headbutt PP in every
attempt that made it that far. Changing attacks also changes the
timing. The early loss to Will shortens one total. Keep the default
until a wider comparison shows a repeatable benefit. Neither start
qualifies for the level 50 benchmark.

### Three League policies on paired starts

On Linux, ten additional waits per checkpoint compared all three
policies from the same two C23 teams. Use 103, 109, 127, 151, 181,
211, 251, 293, 337 and 389 frames. Each row includes all ten attempts
with a 600,000 frame budget per attempt. The last column sums play
frames including waits and losses. Each Hall save passed publication,
fresh boot in New Bark and ordered team checks.

| Lead | Policy | Koga | Bruno | Karen | Medicine short | Lance | Hall | Frames |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Meganium | Standard | 1 | 0 | 7 | 0 | 1 | 1 | 828298 |
| Meganium | Mixed | 1 | 0 | 5 | 0 | 4 | 0 | 886096 |
| Meganium | Coverage | 1 | 0 | 4 | 1 | 4 | 0 | 907376 |
| Typhlosion | Standard | 0 | 0 | 0 | 0 | 8 | 2 | 1038508 |
| Typhlosion | Mixed | 0 | 1 | 3 | 0 | 5 | 1 | 842870 |
| Typhlosion | Coverage | 0 | 0 | 1 | 0 | 6 | 3 | 1009936 |

Standard and coverage both won with Typhlosion at 109 and 151.
Coverage and mixed won at 211. Only standard won with Meganium, at
151. Coverage reached Lance more often with Meganium but never beat
him. These waits share starting states. They do not estimate the
success rate for an arbitrary team. Keep standard as the default.

### League regression cases

For the level 58 Meganium C23 comparison team, keep this private
regression alongside the original Typhlosion delay zero case. Use
the [single timing setup](#check-one-league-timing) with the original
team order and no extra training.

```sh
POKEBRUTE_C23_WAIT=151 POKEBRUTE_C23_PP=standard cargo test --locked --release --test native_league_benchmark \
  league_timing_reaches_a_reopened_hall_save -- --ignored --exact --nocapture
```

At delay 151 the standard run took 119,965 frames including the delay,
then 602 verification frames. The Hall save reopened in New Bark with
the same ordered team. Headbutt was empty after Koga. Only four Razor
Leaf uses remained after Lance, with the other three slots empty.
Mixed and coverage both stopped at Karen at that delay. At delay 127
coverage reached Lance while both other choices stopped at Karen.
These are individual timing controls. Keep losses when comparing policies.

A separate Linux replay used the two C23 arrivals with both Route 26
recovery and Victory Road conservation enabled. Each comparison started
from the corresponding arrival with no extra wait and 600,000 frames.
All six stopped. The last observed opponent varied even within a room.

| Lead | Standard | Mixed | Coverage |
| --- | --- | --- | --- |
| Meganium | Karen, Houndoom | Karen, Gengar | Will, Xatu |
| Typhlosion | Lance, level 50 Dragonite | Lance, level 47 Dragonite | Lance, Gyarados |

### League after shared XP

The same timing test above ran 55 more times with Meganium back in
front. The original level 10 Poliwag results reproduced the updated
column above. One shared win produced each level 11 start. A second
win with delay 1 on the second start supplied the level 12 follow-up.
Use the same eleven League waits for each checkpoint. The last row
covers only one start.

| Poliwag | Trials | Koga | Bruno | Karen | Lance | Medicine short | Hall saves | Headbutt empty at stop |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Level 10 | 22 | 5 | 0 | 11 | 6 | 0 | 0 | 21 |
| Level 11 | 22 | 4 | 0 | 10 | 8 | 0 | 0 | 14 |
| Level 12 | 11 | 3 | 2 | 4 | 1 | 1 | 0 | 10 |

Campaign frames summed to 1,712,458, 1,833,324 and 759,850 respectively,
excluding prior training. Reaching the three trained starts cost
11,422, 11,524 and 23,811 trip frames respectively. Each trained start
was reused across waits. No teaching or new battle policy was applied.
Both the veteran's XP and the timing changed. The runs cannot isolate
the effect of a reserve level, and fewer reports of empty PP do not
prove better conservation. Keep the default policy until a comparison
earns more verified saves.

### Elite Four and Hall of Fame

When the player asks for C24, the campaign can spend money on medicine
and use it in the five League battles. On C25 the game also saves on
the campaign branch. The original session keeps its own save.

Use the branch and C23 ID from a completed Indigo Plateau run. The
first command attempts all five fights. The second continues from Lance
through the Hall of Fame. You can also request C25 directly from C23.

```sh
brutemon campaign --session "$BRANCH" --checkpoint "$C23_ID" --until C24 > league.json
brutemon campaign --session "$(jq -er .branch league.json)" \
  --checkpoint "$(jq -er .checkpoints.C24 league.json)" --until C25
```

The runner checks the Indigo clerk's prices and tops up to ten Hyper
Potions and five Full Heals with a 5,000 reserve. It refuses partial
orders. It checks the receipt, uses the tactical battle policy, and
treats the lead between fights. Each use needs the observed item, the
lead's name and HP, then the expected party and inventory changes.
With a Chikorita family lead and no non-egg backup at level 40 or above,
the campaign can also top up to two Full Restores if cash and space
permit. A combined treatment can save a turn when another observed hit
would knock out a status-afflicted lead. Between rooms the runner checks
the complete treatment before spending, including a possible second dose
or a matching status remedy. In the first three rooms a lead above half
HP can conserve a move with ten PP or fewer when no knockout is projected
this turn and an alternative with at least 95 base accuracy also needs
two hits at minimum damage.

A faint stops the attempt. The previous C23 checkpoint remains available.

The lobby resets the five wins, so the runner checks the exact sequence
inside the rooms. C24 ends during Lance's dialogue. Only C25 can advance
from there. The Hall event precedes the automatic save. The CLI waits
through the animation without input and requires a new save revision
on the copy when it completes C25. The story checkpoint, the published
save and a recording of the credits are separate evidence.

For the private restart test, point `POKEBRUTE_C23_SESSION` and
`POKEBRUTE_C23_CHECKPOINT` at a known Indigo branch and checkpoint.
Use the built bridge and a private copy of English Crystal 1.1.

```sh
cargo test --locked --test native_episode5 league_from_indigo_publishes_a_bootable_hall_of_fame_save -- --ignored
```

The test plays separate copies of the same start. It checks the trainer
and ordered party on a fresh boot in New Bark Town, without restoring
an engine checkpoint. These repeats are a regression check. They cannot
measure the win rate over different timings.

A private Linux Crystal 1.1 run started at Indigo with a level 57
Typhlosion. C24 took 110,688 frames and C25 took 10,032 more. Including
the initial observations, the total was 120,722. Reopening either
endpoint took two frames and no tasks. A fresh boot from the resulting
save found the same trainer and party in New Bark Town with Typhlosion
at level 61. These measurements start at Indigo. A verified recording
from power-on through the credits and the level 50 benchmark remain open.

In a separate interruption check the Hall event was already visible
5,234 frames after restoring C24, before the new save revision. The
CLI checks the save checksum, badges, Hall and Red flags, trainer ID
and party records on completion and on repeat. A diagnostic checkpoint
from that interruption could not pass C25 on a two-frame retry.

### Named starter export check

With the private Crystal 1.1 fixture directory, native bridge and built
worker configured, run the ignored desktop tests without opening a window.

```sh
cargo test --locked --features desktop --bin brutemon crystal_nickname_and_proof_round_trip -- --ignored
```

Each test hunts four attempts, types a nickname and keeps the selected
starter. It verifies the published export against the saved proof, then
boots a copy of that exact export. It checks the trainer, starter, nickname
and DVs, rejects a changed trainer ID and plays through Falkner to the
Old Rod. After an in-game save, a new worker checks the evolved or original
species, trainer, nickname, DVs, badge and rod. The original export must
remain byte-identical. The tests use no engine checkpoint for either boot.
All three passed on Linux with English Crystal 1.1. See the
[named export results](crystal-team.md#a-named-export-through-the-first-badge).

### Offline name and collection previews

The default catalogs use mixed-case pet names. For example, Emerald's Rayquaza is `RayRay`. The preview preserves exact spelling, including custom capitalization.

The [skill guide](../agent/skills/pokebrute/references/nicknames.md) describes
the two editable JSON formats. For example, try the same species in two builds.

```sh
brutemon name-preview --game red-en --dex 1,4,6
brutemon name-preview --game yellow-en-canonical --dex 1,4,6
brutemon name-preview --game crystal-en-1.1 --dex 155,175,98,60
brutemon name-preview --game emerald-en --dex 258,384
```

The default lookup uses exact build ID and national Dex number. It never
assigns a random fallback or infers whether a species is obtainable. Some
jokes mention future story events. The portable input subset is 1 to 10
ASCII letters, internal spaces, hyphen, question mark or exclamation mark.
Custom pool order is sequential unless a seed is supplied. Seeded order
sorts by SHA-256 of the unsigned 64-bit big-endian seed followed by the
name bytes. A no-repeat pool reserves manual names first and skips exact,
case-sensitive matches in the supplied history. It cannot verify that
history. Reset or edit the private input to change the selection.

For Crystal, save the following example as a private goals file and run
`brutemon collection-preview --preset goals.json`. Add `names` for either
nickname format and `used_names` for a private history list.

```json
{"game":"crystal-en-1.1","targets":[
  {"dex":155,"target":"perfect-shiny"},
  {"dex":60,"target":"any"},
  {"dex":208,"target":"perfect-dvs"}
]}
```

Choose 1 to 251 distinct species. Stat minima use the [team report](#crystal-team-planning)
rules. Trade evolution warnings use the [Crystal evolution table](https://github.com/pret/pokecrystal/blob/master/data/pokemon/evos_attacks.asm).
The report also flags competing Johto starter families, event species
and [missing species](https://bulbapedia.bulbagarden.net/wiki/Pokemon_Crystal#Missing_Pok%C3%A9mon)
that need another game. Other paths stay unknown. No file supplies evidence
of a catch or a complete Dex. These previews never start an emulator.

### Bounded campaign calls

The local server exposes 19 tools. `fastest_finish` ranks practice checks from a closed, verified session. `guide` checks catalog support offline. `name_preview` takes inline JSON and
returns the CLI name report without needing a sessions directory.
`campaign` requires session, checkpoint, until (C1 through C25), frames
(1 to 10000000) and max_seconds (1 to 86400). It passes frames to the
CLI as `--budget`. It only resumes on a branch. Supply the returned branch
with its own checkpoint IDs for subsequent calls. C3 defeats Sudowoodo and C13 defeats
the fixed red Gyarados on that copy. The skill uses [progressive disclosure](https://agentskills.io/specification)
and the server checks arguments before dispatch per the [MCP tools guidance](https://modelcontextprotocol.io/specification/2025-11-25/server/tools).

### Level 50 League qualification

Before Indigo, inspect a Crystal 1.1 overworld copy. For example, test
a hypothetical 12000 credited XP across the whole party.

```sh
brutemon plan-prep --session "$BRANCH" --saved --level-budget
brutemon plan-prep --session "$BRANCH" --checkpoint "$ID" --level-budget --projected-xp 12000
```

The agent equivalent is `league_readiness` with `assessment: "level-budget"`,
a checkpoint, a seconds budget and optional `projected_xp`. Omitting
the assessment preserves the Indigo check. Use total future XP after
splitting, bonuses and rounding. For a feasible projection, subtract the
chosen lead gain from the total to get the combined reserve gain. Both
ranges are inclusive. Eggs and fainted reserves contribute no capacity.
`first_review` points to a possible level evolution or new move. Recheck
after a party change. The estimate does not model survival, participation,
access to XP sharing or a path to Indigo.

Set `POKEBRUTE_C23_SESSION`, `POKEBRUTE_C23_CHECKPOINT` and
`POKEBRUTE_BACKEND` to a private Indigo session, its level 50 checkpoint
and the native bridge. This benchmark selects its own delays. For a
single delay see [Check one League timing](#check-one-league-timing).

```sh
cargo test --locked --release --test native_league_benchmark \
  twenty_hall_saves_in_one_hundred_level_fifty_starts -- --ignored --exact --nocapture
```

The test requires a level 50 lead and no higher party member. Each copy
waits 2 through 101 frames respectively within a 600000 frame budget.
It checks 100 copies, counts failed attempts, and requires at least 20
new, verified Hall saves. Different timings do not prove independent
outcomes. The previous level 57 result cannot qualify. The continuous
recording and replay remain separate requirements.

On main after v0.7.0, this benchmark and the single-timing test use
the same verification as a saved shrine recording. Read the counters
in order.

| Field | Evidence |
| --- | --- |
| `reached` | The attempt completed C24 and C25 in play. |
| `published` | The exact C25 revision is newer than C24, has no recovery notice and passes the SRAM checks. |
| `booted` | A fresh worker continued a copy into New Bark with the Hall flag and same trainer. |
| `roster` | The ordered species, DVs, levels, egg flags, nicknames and held items match the team at the Hall. |

The historical `wins` count tracks `published`. Qualification requires
at least 20 `roster` matches and a complete proof for every reached Hall.
The team comparison checks preservation of the observed party. It does
not evaluate a separate team preset. `verification_frames` counts cold
boot frames. `verification_ms` measures elapsed verification time,
including session and copy handling. Both are separate from play.

### Named Crystal catches

On English Crystal 1.1, a new `hunt --catch` for `species:N` can use
`--nickname NAME` or `--story-name`. The latter resolves one bundled
name before play. A missing catalog entry stops the request. Use
[name-preview](#offline-name-and-collection-previews) to see the exact
spelling or choose a private override. See the [team walkthrough](crystal-team.md#catch-a-named-teammate).

The command checks for recovery and undecided finds on the source. It
copies the current revision into a new sibling session and plays from
power-on. Each copy starts a separate ledger. Without an explicit
`--wait`, the first timing is zero even when another copy tried zero.
Retain the reported wait and branch when comparing attempts. Repeating
a timing on the same start does not demonstrate new randomness.

Only single-worker grass, fish and headbutt species hunts accept names.
The search frame budget and the 40000-frame catch limit are separate.
A durable encounter checkpoint precedes any throw. An unexpected shiny,
including a shiny of the requested species, stays for review. An unread
or full party, a changed opponent, a selected Master Ball or a last ball
stops the attempt. No PC deposit or fallback to an ordinary catch occurs.
The game debits the successful ball after the nickname question. The
driver checks ball confirmation, capture text, the question naming the
species and the selected YES before using the shared Crystal keyboard.
The driver samples again before confirming. A missing or changed
trainer, question, cursor, game build or scene stops the catch without
confirming or cancelling the new prompt.

Only an exact append to the ordered party authorizes the in-game save.
Identity checks cover player trainer ID, species, nickname, level, DVs,
egg state and held item. These checks do not prove the original trainer
of each member. A fresh worker loads the published save and repeats the
comparison. Check `nickname_verified`, `team_slot` (one-based) and
`branch`. A keep seal alone cannot verify the nickname. The proof
directory is a separate replay check. A nonzero exit can still leave a
find or a save in the branch. Inspect it before doing anything else.

Private Linux tests with the local bridge and Crystal fixture:

```sh
cargo test --locked --test native_hunt named_pidgey -- --ignored
```

The Route 29 test started with five balls and used wait 1. A level 3
Pidgey joined on the first throw. The exact mixed-case name, original
starter and trainer survived reboot, and replay verified the save.
Wait 0 spent four balls and kept the checkpoint without publishing a
new revision. Both runs compared the source session files and ROM
before and after. Synthetic cases cover unexpected shinies, full
parties, stale reads, unrelated YES prompts and Master Ball protection.

A separate local MCP run took the bundled Pidgey choice from
`name_preview` and sent it to `hunt` on a copy of an exported shiny
Chikorita. Wait 1 caught Pidgey in three throws. After Falkner and
the Old Rod, a Route 32 fishing hunt for Magikarp used `--story-name`.
Waits 2, 1, 3 and 4 each stopped with a ball in reserve. Wait 0 caught
the fish on its first throw. Both winning proofs replayed with matching
saves (6329 and 4626 frames). The second save held a level 17 Bayleef
with the starter's 15/10/10/10 DVs, Pidgey, Togepi and Magikarp. This
is one sequence of exported and resumed saves. Each proof starts from
its own save. No uninterrupted replay or fully trained team is claimed.

## Solo Magikarp

For an ordinary Crystal run, beat Falkner and get the Old Rod in the
Route 32 Pokemon Center. Start the challenge at the catch. Use only
Magikarp in battle, allow items, keep helpers for field moves and prevent
evolution. Track the League and Red separately.

```sh
brutemon hunt --session "$SESSION" --method fish --map ROUTE_32 \
  --target species:129 --catch --story-name --wait 0 --frames 30000
# Use the verified catch branch and the actual one-based party slot.
brutemon plan-prep --session "$BRANCH" --saved --solo-magikarp 4
```

A level 10 catch has Splash. Spend its PP in safe encounters and
budget HP for Struggle recoil. Learn Tackle at 15, prevent evolution
from 20 and learn Flail at 30. Ghosts are immune to both attacks.
Go into Morty's Gym with all PP spent so Struggle can hit. Restoring
PP or learning a new move changes the plan. Recheck after either.
The report counts remaining PP, not turns to win or survive. It
cannot verify earlier battles or play them for you.

The Crystal reader returns current PP without the two PP Up bits.
The report accepts boosted values up to the Generation II limits
(61 Splash, 56 Tackle and 24 Flail). It cannot infer how many
[PP Ups](https://bulbapedia.bulbagarden.net/wiki/PP_Up) were used
from a depleted move.

Read `next.action` for the immediate recommendation. The `steps` list
also includes future milestones. Recheck after changing the lead,
using a cure or spending PP. A fainted fish needs revival first. An
unread status or Items pocket calls for inspection when needed. An
empty pocket instead prompts a search for supplies. The planner prefers
a targeted cure and, for HP, the most recovery with one item and the
least waste on a tie. It reports the item and count without using it.
At half HP or less it suggests recovery unless Flail still has PP.
This margin cannot predict a knockout. With only Splash left, look
for a safe opponent. With PP exhausted, assess recoil before fighting.

On Linux, the Route 32 save above reported Sushi in slot four at
25/25 HP with 40 Splash PP. In a separate ordinary team run from
that save, the Day Care save matched the requested names and DV
targets. The C6 checkpoint after Morty still matched both named
teammates, with Meganium at 36 and Magikarp still at 10.
A private native test also checked the saved Pidgey's exact name
and rejected a case mismatch without changing the source files.

A private Linux probe on a separate copy used the party menu to swap
slots four and one. After a save and fresh boot, Sushi led at 25/25 HP.
A wild level 10 Magikarp made a safe opponent for spending all 40 Splash
PP. At that point Sushi could use Struggle. Fleeing and fishing again
gave Sushi an opponent that still had Splash. A fresh boot before the
second encounter confirmed zero PP and full HP. Eight Struggles knocked
out the new level 10 Magikarp. The game awarded 28 EXP. After saving
and rebooting, Sushi led at 17/25 HP and zero PP. Other party members
were unchanged. This used operator choices and selected input timings
on a copy. It demonstrates one tactic, with no continuous replay or
autonomous challenge runner. See the [challenge roadmap](../ROADMAP.md#challenge-runs).

## Companion picker and language checks

Open **Settings > Appearance > Co-player**. Preview all six portraits
and the optional local accessory. Compare the selected name with the
preview before confirming. Change a name, back out one level and verify
the summary. Return, change the portrait, hide it, reset and explicitly
save. Exercise a pointer and each mapped direction separately.

Press **I** or the mapped **Select** button on the title screen. Compare
the library, achievement filters, settings, task restrictions and starter
budget in both languages. Check an active count against the underlying
ledger. Some diagnostic strings, game-specific names, imported labels
and detailed task history remain in their original language. This
changes the interface only. It never enables another ROM or alters an
existing save.

## Public desktop images

Run `python3 scripts/render-gallery.py` from a trusted checkout with the
desktop build prerequisites. The script runs five isolated native
render tests and puts only the selected PNGs in a new directory under
`.local`. It prints each SHA-256 digest for the review. Keep the commit,
OS and rendering environment with the review. Fonts and timing can
change pixels between machines. No library, capture service, cartridge
or game files are needed.

The panel test creates a synthetic magenta smoke frame in a temporary
session tree. The renderer always constructs its own solid frame.
The check covers the full game rectangle for handoff, starter setup,
budget and result views before cropping. The script checks those rectangles and the
replay viewport again. Only after this check does it draw an original
40 by 36 pixel landscape in the reserved region at 12x scale. The scene
takes no game or image input. It encodes only RGB pixels without metadata.
Do not publish from old renders or real sessions.

Inspect every output and caption against the [gallery](gallery.md),
including at narrow widths and double scale. Check for private text,
personal paths, gameplay, blank widgets and stale feature claims.
Only copy approved images to `docs/images`. Verify the desktop handoff
with the separate private workflow. Crystal's co-play capability includes
Watch Episode 1 in the window. Route 1 training is specific to Red,
Blue and Yellow. No new campaign route is enabled by these labels.

## Three starters at the Hall of Fame

On Linux with the English Crystal 1.1 fixture and release executable
`fe2043480966`, three independent new games used the coverage policy.
Only Cyndaquil finished that first attempt, in 1,816,284 frames. Totodile
ran out of balls during the Waterfall catch. Chikorita returned to
Blackthorn on the way to Indigo. Keep those failures in the denominator.

On copies of the two C22 checkpoints we tried one and four additional
neutral controller frames before resuming. One timing per starter reached
Indigo. At each surviving C23 checkpoint we tried one, seven and thirty
additional frames with standard, mixed and coverage move policies. Two
of those eighteen branches finished. Every successful route repeated the
five League fights from its selected Indigo start, matched the exported
32,768 bytes and reopened the published save with the same roster. Each
fresh verification boot used 602 frames. Each pair belongs to one lineage.

| Starter | Extra frames before C23 | Extra frames before C24 | League policy | Successful path |
| --- | --- | --- | --- | --- |
| Cyndaquil | 0 | 0 | coverage | New game to C25 |
| Chikorita | 1 | 7 | standard | Resume at C22 and C23 |
| Totodile | 4 | 30 | mixed | Resume at C22 and C23 |

These waits came from practice attempts. They give reproducible cases to
test, with no claim of general win rates, optimality or automatic recovery.
Do not use them to judge a model on unseen decisions. The staged tests
start new games, stop at the shrine, then play the selected waits on
separate copies. They also require both exports to continue at home in
New Bark, with eight badges, the Hall flag set and Red still unbeaten.

### Replaying the practiced choices from new games

On 2027-01-01 two fresh Linux trials each reached the Hall in one
`campaign --new --until C25 --budget 10000000` call. The release-mode
build identified itself as `88be620498ad` with local changes for the two
wait options subsequently committed in `834391c`. The first table and
these trials are different experiments. The waits were chosen before
starting either fresh game.

| Starter | Road wait | League wait | League policy | Total frames | Route frames | Repeat from C23 |
| --- | --- | --- | --- | --- | --- | --- |
| Chikorita | 1 | 7 | standard | 2,167,422 | 1,313,171 | 118,461 |
| Totodile | 4 | 30 | mixed | 1,733,097 | 1,229,530 | 105,706 |

Each new game completed 24 milestones, skipping optional Fly at C11.
For each, a separate restart at the resulting Indigo checkpoint
repeated all five League fights and published the same 32,768 save bytes.
All four published revisions reopened with matching rosters. Each
cold boot took 602 frames. Compare the **published revision** bytes,
since a branch's working copy can still contain the import. This
measures two practiced inputs on one build. It establishes neither
elapsed speedrun time nor a replay through the credits or Red.

To try a [continuous timed approach](quick-start.md#try-a-different-league-timing)
use `campaign --new` or `--checkpoint`. Set `--road-wait` for the C23 leg
and `--league-wait` for C24. Each accepts 1 to 120 extra neutral frames.
Omit either to retain the usual timing. The MCP checkpoint tool spells
them `road_wait` and `league_wait`. A saved game start excludes both.

A wait runs only if its leg starts. Recheck the tile, party, story,
pockets and supported start before attempting the route. The command
charges any extra two-frame observation on a continuous approach against
the same leg. Read the requested extras in `report.wait_frames` and use
`milestone_frames` for costs. Never add the waits to the total twice.
Compare a continuous attempt and one resumed from C22 to independent
staged runs. Check the resulting save bytes and cold boot each one.
Keep the earlier table as evidence of the staged experiment.

Set `POKEBRUTE_BACKEND` to the trusted native bridge and supply your own
private fixture. Run all three cases with
`cargo test --locked --release --test native_crystal_finish -- --ignored`.
