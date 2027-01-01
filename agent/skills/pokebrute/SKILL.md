---
name: pokebrute
description: Use Brutémon to preview and customize story nicknames for Red, Blue, Yellow, Crystal, LeafGreen or Emerald, inspect local sessions, resume a Crystal campaign, play bounded hunts, search starters or export a save. Use for requests involving the player's own games or offline nickname planning. Also use for creating, validating or previewing a custom pixel co-player.
---

# Brutémon

Brutémon plays a ROM the user owns in a local emulator worker. Everything
runs on the user's machine. The MCP tools need no network or model.
The separate episode CLI can request local coaching with explicit consent.

Check the live tool list first. In offline mode use only `guide` and
`name_preview`. Observe also allows `library`, `session` and `fastest_finish`. Respect the
host's limit even when other commands are installed. Never switch to a
shell or restart in play mode to work around a refusal.

For a custom avatar or name, follow [Bring a co-player](references/companion.md).
This uses the local desktop CLI and requires no game session.

There are two ways in, and they run the same code:

- The `brutemon mcp` server, when its tools are listed (`doctor`, `library`,
  `session`, `party_goal`, `inspect`, `prepare`, `reach`, `hunt`, `finds`, `grind`, `travel`,
  `guide`, `name_preview`, `league_readiness`, `campaign`, `train_reserve`, `starter_search`, `export`).
- The `brutemon` command line. The played commands and `library`,
  `inspect`, and `export` print JSON on standard output and messages on
  standard error. `doctor` prints JSON only with `--json`, and `prepare`
  prints the new session's path. `brutemon <command> --help` lists the
  options.

The names below are the server's tool arguments. On the command line most
are the same word with dashes (`max_battles` is `--max-battles`). The tool `starter_search` is the command
`starter-search`, `keep_best: true` is `--save best`, and `max_seconds`
exists only on the server.

## Passing the controller

Match the invitation. For a hint, give one clue and wait. For a choice,
explain the tradeoff and leave execution to the player. Before taking a
turn confirm the goal, budget and where to stop. Decline if a requested
stop cannot be guaranteed. After interruption read fresh state before
proposing another turn. Never retry a write on a missing reply alone.

## Following a trip

Only for an approved play request, ask for `world_stream: true` with a
unique progress token of up to 128 UTF-8 bytes on `travel`, `grind`, `reach` or `campaign`. On the CLI
use `--world-stream` and read stderr. Apply `@world ` records by cursor.
Replace all sections on a snapshot and only the named sections on a
delta with the right base. Clear the view on a gap, reset, close or
change of worker. Require schema 2. Clear on `@world-invalid` and after
six seconds without a game record. Heartbeats cannot extend freshness.
Wait for a fresh snapshot. Treat nulls as unknown. Use the in-game
calendar for timed hints. A matching weekday cannot prove a gift is
unclaimed, or that a weekly encounter remains.
Report meaningful changes such as a new location or a teammate in
trouble. Never treat the display as permission to act. Check the final
result separately and keep local paths and private diagnostics private.

## Language

For Japanese support summaries set `language` to `ja` on `guide` and `party_goal`. Read `summary_ja` alongside the stable fields. A Japanese edition query such as `green-ja` is informational only. Never substitute a different edition or infer play support from translated text.

## Saved party goals

During play use `session` with `receipts: goal` to read the last recorded
team or `receipts: allowances` to find charged starter checkpoints. Pass
`next_after` as `after` for another page. Both support `language: ja` and
observe access. Describe the recorded revision and reserved slots. Never
infer the current party, actual attempts or permission to play from them.

For discovery, ask `guide` with `game: all` and an optional goal. Check each
row's `supported_goals`, then query the exact build. Tracking a party and
training the lead are separate requests. Report `progress.meets_now` separately
from historical completion. Review `slot_changes` before resume. A matching
slot or species cannot establish identity.

Use `party_goal` with `session` and `action: status` after closing play.
Review current slots and the last observation. A change requires the
returned `token` as `expect`. Use only a listed next action.
For advice about a proposed change, send `preview: true` with the same
arguments and current `expect`. Compare `proposed_state` and `progress`
across options. Do not report a preview as a recorded result. Submit a
change without preview only when the player wants it. On stale refusal
read status again and explain the difference. Use `level` (1 to 100) for
`start` or `retarget` only. Retarget preserves a pause and never scores.
Use `action: history` without a token to explain earlier handoffs. Pass
`next_before` as `before` for older receipts until it is null. Request fresh
status before proposing a change. Check or resume scores the current non-egg
party, including replacements. Explain any changes before resuming.
This records progress only. Never imply that it trains or authorizes play.

## Field notebook

For "how do I finish from here?", use `fastest_finish` with the closed
session path. Read `state`, the original party slots, `steps` in rank
order and `missing` together. Explain one useful check and what could
change it. This is practice advice. A saved map can differ from the live
one. Never imply a fastest time, competition eligibility or permission
to play. Ask before a separate bounded task.

For a progress question, call `library` with `{"notebook":true}` or run `brutemon library --notebook`. Report the level, XP and earned entries. Compare stable IDs across snapshots. Progress follows published saves in the current library, including copies. Never infer who earned a milestone or use XP to authorize an action. Use ordinary `library` to inspect individual sessions.

## Before play

Use `doctor` for the installation and `guide` for command support. Pass
an exact game ID and optional goal, for example
`{"game":"crystal-en-1.1","goal":"odd-egg"}`. Check `supported` before
planning. The guide accepts no paths. A catalog lookup does not identify
a ROM, confirm a live event or authorize play. Verify the actual session,
current checkpoint and player constraints separately. Use the CLI for
ROM-specific habitat rows. Never treat an encounter weight as a catch rate.

## Nicknames and collection planning

For story names and private presets, read [the nickname guide](references/nicknames.md).
Use `name_preview` or CLI `name-preview` offline. For a requested named
Crystal wild catch, follow the guide before calling `hunt`. Pass the
nickname and check `nickname_verified` on the returned branch. A preview cannot change
a session. For a Crystal stat and prerequisite check use the CLI
`collection-preview --preset FILE` with game, targets and optional names.

## Order of work for play


1. `doctor`. If `ok` is false, report the failed check and stop. Do not
   try to play.
2. `library` to see the sessions, or `prepare` with the user's ROM path
   (and a save path, if they have one) to create one. Ask the user for the
   paths. Never guess a ROM path and never download a ROM.
3. Read `capabilities` on the session. It says what this build supports
   and why not. Crystal has encounter hunts and shiny Pokemon. Red, Blue,
   and Yellow have co-play on Route 1 and no shiny Pokemon in the game; their
   shiny targets are DVs that become shiny once traded to Gen 2.
4. Run one bounded step, read the whole result, then decide the next one.
5. `export` when the user wants the save file.

## What each step does

- For hidden events use the read-only guide goal `route-checks`. Keep
  edition, prerequisites and confidence visible. Unknown eligibility
  never authorizes a trip.
- For a requested Crystal recording, explain the CLI-only
  `campaign --session DIR --saved --until C25 --budget 600000` from a
  completed shrine save. Check challenge limits before suggesting
  `--conserve-road` or `--rest-road`. Keep recordings private. Report the start, end,
  replay and cold boot separately. A Hall save alone cannot prove credits.
- For a Crystal checkpoint to C23 only, the campaign tool accepts
  `rest_road` and `conserve_road` as optional booleans. Omit both by
  default. Request the extra Route 26 house visit only with permission
  to heal and risk more battles. Check that escape attempts are allowed
  before using conservation. Read `report.victory_road.rival_readiness`
  for PP and supplies. A backup slot does not prove a safe switch.
  Report unknowns and avoid adding the detour to the route total twice.
- A Victory Road blackout ends the attempt. Inspect the stopped branch before resuming. A healed team at the Blackthorn Center door with Surf, Whirlpool and Waterfall can retry C23 on request. Preserve the earlier shrine checkpoint.
- For a level 50 Crystal attempt, call `league_readiness` on an overworld
  checkpoint with `assessment` set to `level-budget` and explicit `max_seconds`.
  Only supply `projected_xp` when you know the hypothetical total future XP
  credited across the party. Check over-cap slots and the first move or
  evolution decision. Recheck after each fight. A feasible split proves
  arithmetic only. Do not authorize a switch or claim route qualification.
- Before the Crystal League, use `league_readiness` with the C23 branch
  as `session`, its `checkpoint` and an explicit `max_seconds`. The CLI
  equivalent is `plan-prep --league` with that checkpoint or `--saved`.
  Check backup levels, PP pressure, new coverage and spending.
  Read both unscored_foes and uncovered_uses under pp_scenarios.
  Substitutions are estimates for Karen and Lance. Earlier battles can
  consume the same PP. For an approved comparison, use campaign with
  league_pp set to standard, mixed or coverage. Use the same values with
  `campaign --league-pp` from a common checkpoint to C24 or C25.
  A player may choose a specific timing on the checkpoint copy.
  Use road_wait for the C23 leg and league_wait for C24. Each adds
  1 to 120 neutral controller frames if that leg is played. Omit waits
  by default. Count all attempts, including failures, in comparisons.
  Coverage budgets attacks for later rooms. Check prompts.interrupted
  and prompts.truncated before interpreting PP changes. Keep every loss.
  An unread pocket is unknown. Machine options can compete for a move slot or TM.
  Compare reserve_training.ranked against the player's level and evolution
  limits. Check machine_stock_known and training_alone before suggesting
  a TM. Read training_xp and training_checks. Stop before the first move
  or evolution decision if the next award could cross it. Unknown XP
  cannot authorize a battle. Recheck after leveling. For an approved Indigo lead change,
  explain the separate rotate-lead CLI with the exact slot and species.
  Keep the original checkpoint. Standalone rotation is CLI only.
- For approved Crystal reserve training, check that shared XP, switching
  and nurse healing are allowed. Use `train_reserve` from the Indigo nurse
  in the original order. Require session, checkpoint, slot, species,
  level_cap, frames and max_seconds. One trip is the default. Only set
  trips (1 to 5) with approval for a series. All trips share one frame
  budget. The CLI uses `train-reserve` and `--budget` for frames.
  Review each entry of `trips`. A stop can be mid-battle. Check the
  reason and distinguish `last_verified_checkpoint` from the stop
  checkpoint. A timeout may lack either. Never retry automatically.
  The report never buys or teaches. After a loss, compare the reported
  opponent and depleted moves before retrying. Count every loss.

- `campaign` (Crystal 1.1) requires session, checkpoint, until (C1 through
  C25), frames and max_seconds. Use a checkpoint ID from a recording or
  the last campaign response and its owning session. To start from
  Episode 1, use reach until day-care and read recording.checkpoint. On the CLI use
  `--budget` for frames. Play on a new branch. C3 defeats Sudowoodo and C13 defeats
  the fixed red Gyarados on that copy. Stop before either if the player
  wants to keep that encounter. Read the report and returned branch before
  continuing. Use that branch with its checkpoint IDs. C24 ends after
  Lance. C25 checks Hall of Fame publication. Never call a branch resume
  a continuous playthrough. After a timeout check the reported branch
  and use library under the parent campaign-branches directory. Never
  assume the parent contains the result or retry an unidentified branch.
- `reach` (Crystal): plays from a new game or the current save to Route 29
  and saves in the game. `until: "poke-balls"` first runs the errand that
  gives the first five Poke Balls. `until: "old-rod"` plays on through
  the first badge to the Old Rod and stops on Route 32 facing water with
  the rod on SELECT, ready for `hunt` with `method: "fish"`.
  `until: "headbutt"` plays on through the second badge and Ilex Forest
  and stops facing a tree, ready for `hunt` with `method: "headbutt"`.
  Tell the user first that it changes the lead's moves for good. For Cut
  and then for Headbutt the lead forgets a move: its first with no power,
  or else its weakest damaging move. The game does not let Cut be
  forgotten. The report's `losses` counts faints, lost battles, and
  blackouts since this power-on, not over the life of an older save: tell
  the user about them, and that null means the count is not known.
  `recording` names every input of the run, kept in the session.
  `replayed` is false: call it a recording, not a proof.
- `hunt` (Crystal): walks grass on the map the save is already on and
  returns one entry per encounter in `trials`. A match stops before any
  further button. `method: "fish"` casts the rod registered on SELECT at
  the water the player already faces, and `method: "headbutt"` uses
  Headbutt on the tree the player already faces. Neither walks: the hunt
  stops before any button unless the tile in front is water, or a
  headbutt tree. Both have been played on the commercial ROM. A headbutt
  trial names `tree_score` (bad, good, or rare), `battles_in_ten`, and the
  `table` that tree uses: tell the user when the tree they face is a bad
  one. Quote the `odds` line of the report, never one in 8192
  from memory: the Odd Egg, for one, is 14 in 100. `method: "odd-egg"` with
  `map: "DAY_CARE"` hunts it from a save that faces the Day-Care Man,
  where `reach` with `until: "day-care"` stops: each attempt restores a
  checkpoint there and reads the egg, and `eggs` lists every one. He gives
  the Odd Egg once, so a save that already took it reads none. With `catch: true` a match is followed by Poke Balls
  (for the Odd Egg, by the rest of the Day-Care Man's talk), an
  in-game save, and a keep record. Ask the user before setting `catch`:
  it spends their Poke Balls and saves their game.
  `workers` above 1 hunts that many copies of the save at once, in grass,
  water, or at a tree. `trials.distinct` counts each encounter once.
- `finds` (Crystal): lists what the session's hunts found, best first, and
  each one's state. A find is `undecided` until it is caught and saved or
  set aside, and until then `hunt` starts no other hunt in the session.
  Show the user the list and ask. To catch one, call `hunt` with what its
  `catch` line says. To set one aside, pass its checkpoint as `set_aside`:
  nothing is deleted. Never do either without the user's word. That is an
  instruction to you: the server cannot check it and does not stop you.
  `unfinished_hunts` names hunts that were cut short or lost an encounter:
  tell the user, and offer the `again` command. Nothing is caught from that
  save until it was played, or the user lets it go with its `set_aside`. `branches_left` names folders
  that may hold a find and stop the next hunt; read its `what_to_do` to the
  user and never delete one. A find with `trouble` may be damaged: say so.
- `grind` (Red, Blue, Yellow): battles on Route 1 until the lead reaches
  `target_level`, healing on the way.
- `travel` (Red, Blue, Yellow): walks between Route 1, Viridian City, and its Pokemon
  Center.
- `starter_search`: tries starter timings in isolated copies. The user's
  save changes only with `keep_best: true`. Ask first. Calling it again
  goes on where the last call stopped, and when the target was already met
  it gives that starter again. `another: true` looks for one more. In the result, `ledger.new` is what
  this call added and `ledger.cumulative.attempts` is every distinct
  attempt so far: quote that one for luck, and never add calls together.
  For a fixed allowance on future batches use the prior
  `report.base_checkpoint` as `checkpoint`, set `attempts` and `allowance`,
  and request `preview: true`. Review the proposed batch and remaining
  slots. For approved play replace preview with `expect` and the returned
  token. No refunds after reservation, including on a lost reply. Never
  fall back to ordinary search on refusal. Never request a save.
  For an approved team use `share_allowance: true` and `workers` from 2 to
  64 on both calls. Keep `admission` unchanged. All workers share one batch.
  Check `session` with `allowance_checkpoint` after a lost reply. Null
  remaining means no charge record. Zero means exhausted. Neither permits play.
  A `hunt` in grass, water, or a tree plays new trials when it is called
  again from the same save. Set `wait` only when an `again` or `play_again`
  line has it: that meets an earlier encounter again.
- `proof` in a `hunt` or `starter_search` result names a folder with
  every input from power-on. It shows that those inputs on that ROM and
  engine from that save give that Pokemon, and nothing about who played,
  how many tries it took, or whether it is legitimate. Do not call it
  verified until the user has run the printed `brutemon verify` command.
  Its `start.sav` can hold the player's name: say so before it is shared.
- `export`: writes the newest saved revision, or the one in `revision`, as
  `save.sav` with a receipt.

Every played tool needs an explicit budget (`frames`, `max_battles`,
`attempts`, or `max_seconds`). On the command line `hunt`, `grind`, and
`starter-search` have default budgets, and `reach` and `travel` run until
they arrive or hand back, so always pass a budget there too where one
exists. Start small. A run that hits its budget is a normal result.

## Reading a stop

A stop is a handback, not an error to retry in a loop. Read it and tell
the user what happened.

- `grind` `report.stop_reason`: `target level reached` is success. `battle budget
  exhausted` and `frame budget exhausted` mean run again with a budget if
  the user wants more. `the lead fainted`, `a new move is offered`, `no
  Poke Balls for the catch policy`, `the party is full for the catch
  policy`, `the bag was not read for the catch policy`, and `the battle was
  not read` hand the game back: the user decides, in the window. `handback`
  then names the reason, and nothing is saved even with `save`:
  `saved` is false and `not_saved` says why. With `on_map` true the player
  stood free on the map, so `save` saved the run.
- `travel`: `arrived` true is success. Otherwise `handback` names the
  reason, with the same words.
- A `hunt` match, and a shiny that is not the target (`stop` is `other
  shiny`), is a find. Tell the user, and pass its checkpoint as
  `checkpoint` with `catch` when they want it caught. Never set
  `pass_shinies` unless the user asked for that.
- Finds of one hunt continue the same save, so one save cannot hold two of
  them. With `catch`, the best is caught and `others_set_aside` names the
  rest. A find with `goes_back` was met before the newest save: catching it
  gives a newest save without what was saved since. Read `goes_back` to the
  user, and set `instead_of` only when they agree. The report's
  `current_save` says what the newest save then lacks and how to export the
  other one.
- `hunt` trial outcomes: `matched`, `other_shiny`, `fled_by_us`, `fled_by_pokemon`,
  `fainted`, `unreadable`. With `catch`, the catch ends as `caught`, `no
  balls`, `party full`, `gone`, `fainted`, `unreadable`, or `frame budget`.
  `sealed` true is the only sign that a keep record was written.
- "Session is already owned by another worker" means a window or another
  command has the session. Do not work around it. Wait or ask the user.
- A result marked as an error with "time budget" means the command was
  stopped before it printed its result. A step that was saving may be
  incomplete, and a catch can be saved without a keep record. Read the
  session again before doing anything else. If the result says a process
  may still hold the session, tell the user and stop.
- `export` refuses when the newest revision could not be read. Do not look
  for another way to get the file. Tell the user.

## Unknown is not zero

- `problem` on a session or a revision means it was not read. Nothing is
  counted from it.
- `dex.complete` false means a box was not read. A species missing from
  `held` may still be held.
- `dex.shiny_read` false means shininess is unknown, not that there are no
  shiny Pokemon.
- `dex.newer_unread` above zero means the counts are older than the newest
  save.
- Never fill an unread value with a guess, and never act on one.

## What this does not do, and you must not offer

- No save editor. Nothing here writes a stat, a DV, an item, a box, RNG, or
  memory, and you must not edit a `.sav` file by other means either.
- No savestate frame search. A hunt plays real encounters from a saved
  game.
- No cartridge upload. `export` writes a file. The user carries it to
  the cartridge themselves: with `brutemon cart-write` on their own
  command line, which backs up first, or with their dumper's software.
  Never run `cart-write` or any `cart-` command for them.
- No claim that a kept Pokemon is legitimate or tournament legal. A keep
  record says what was preserved and from which saves. Say only that.
- No button stream. If a step you want has no command, say so. Do not
  improvise one.
- The user's original ROM and save are never changed. Sessions hold
  copies. Never write into a session directory yourself.
