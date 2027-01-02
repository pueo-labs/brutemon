# Can we finish from here?

You find an old save. You have a few badges, a half-trained team and
no idea what you were doing on this route. Before spending the evening
training, check which battles are still ahead and whether you can reach
them with the moves you already know.

## Ask for a practice plan

Use a game and battery save you own. Keep the originals. If you already
have a Brutémon session, close its game window and use that session
directory directly. A fresh import looks like this.

```sh
copy=$(./target/release/brutemon prepare --rom "crystal.gbc" --save "adventure.sav" --sessions "sessions")
./target/release/brutemon fastest-finish --session "$copy"
./target/release/brutemon fastest-finish --session "$copy" --language ja
./target/release/brutemon fastest-finish --session "$copy" --json
```

**The plan is advice.** Preparing creates a copy. Asking for a plan
reads the latest verified in-game save. It cannot boot the game, load an
engine checkpoint, send a button, recover a damaged save or spend an
attempt. Save inside the game and close it again before asking what
changed. A checkpoint branch needs a published in-game save of its
own. A valid checksum alone cannot tell you whether the write was
finished. A save records where you were, which can differ from where
Continue puts you.

## What to look for

- Check the party first. Fainted teammates need help. If every conscious
  teammate has exhausted every known move, check for a refill. Missing
  move data prevents a claim that the whole party is out of PP.
- In Red, Blue or Yellow, look for missing badges. Clearing the eighth
  gym leaves a question about the League. The order on the trainer card
  cannot settle which journey is fastest. A conflicting starter marker
  between Yellow and Red or Blue stops planning.
- In Crystal 1.1, check the early errands and the next required Johto
  objective. When several objectives belong to the same episode, the
  planner prefers one whose requirements are recorded and whose map
  matches the save. Before the League road it checks for Surf and
  Waterfall when the whole party's moves are readable. Check the PC
  before catching another teammate. The [practiced League routes](development.md#three-starters-at-the-hall-of-fame)
  were selected for particular starts.
- In LeafGreen 1.0 and Emerald, check your current region and team.
  The saved position, regional badges and move numbers can help you
  decide where to pick up play. Check the numbered moves in the game.
  All eight badges and the game clear flag are both required before
  reporting a finish. The games keep two rotating save slots. A suspected
  interrupted write, a mixed counter in either slot or a counter on the
  wrong slot stops planning even if the older slot can still load. See [save safety](save-safety.md).

A missing badge, an unknown current location and a finished League are
different answers. An empty step list can mean that more information is
needed. Look at the state before deciding what to do next.

## Ask a local agent

Start the [local server](agent-accessibility.md) in observe mode. Within
the configured session root, use `library` to select a session, then
request `fastest_finish` with its `session` field only. Offline mode has
no session access. The CLI and MCP return the same JSON.

| Field | How to use it |
| --- | --- |
| `state` | `needs_evidence`, `badge_checklist`, `campaign_checklist`, `league_checklist` or `finish_recorded`. |
| `context` | Check the saved map, region masks, progress and ordinary Potion count when available. Unknown facts are null. |
| `team` | Keep the original one-based party slots. Eggs are omitted. Species numbers belong to the game. |
| `steps` | Read in rank order. Each entry explains the next check and why it matters. |
| `missing` | Ask for a fresh observation or a player decision if an unknown matters. |
| `authorizes_input`, `optimality_proven` | Both are always false. |

Never pass a plan to a controller as an instruction. Use a new observation
to confirm access, party, resources, challenge rules and the player's
chosen stop before separately starting a supported task.

## Measure the right finish

For a personal challenge, agree on the start, the goal and which aids
are allowed. A first Hall of Fame, watching the credits and defeating Red
are three different goals. For an old save, start the comparison from
identical copies. Report work on discarded branches, resets and scouting
alongside frames on the retained route. Separate wall time, emulated
frames and the game's own timer. A faster emulator can change one
without improving the others.

Community categories can have different start and end rules. For example,
the [historical Crystal rules](https://wiki.pokemonspeedruns.com/index.php?title=Pok%C3%A9mon_Crystal)
describe runs that go through Red, and a [published run](https://www.speedrun.com/pkmncrystal/runs/zq6p6n1y)
records a timing adjustment. Check the current board for
[Crystal](https://www.speedrun.com/pkmncrystal),
[Red and Blue](https://www.speedrun.com/pkmnredblue) or
[Emerald](https://www.speedrun.com/pkmnemerald) before planning a category.
This practice tool makes no claim of eligibility.

## What a timed route still needs

1. Capture a dated ruleset with edition, language, start, finish, input
   policy and timing method. List reads, emulator features, prior
   knowledge and restores explicitly. Keep the categories separate.
2. From a verified copy, compare playable routes that differ in travel,
   recovery, required catches, resources and battle choices. Keep losses
   and handbacks in the result. Reject plans with missing prerequisites.
3. Recheck the next decision after every battle, item use or unexpected
   transition. Never set flags, edit memory, advance the clock by hand
   or insert a completed save to manufacture a finish.
4. Replay the selected input lineage independently. Confirm the exact
   finish, reopen the save and report which costs were measured. Compare
   held-out starts before recommending a default. These checks are
   [planned work](../ROADMAP.md#play-priorities).
