# Follow the game as it changes

You are watching a friend cross Route 32. One step changes their position.
A battle changes the active combatants and HP. A badge changes what the
team can do next. Keep those facts separately so each update carries
only what changed.

## Choose a view

| Question | What to read |
| --- | --- |
| What did we last save? | [Library and goal receipts](development.md#check-progress-during-play). These work while another client plays. |
| What just happened on screen? | Start the session with `--world-stream`. This is a sampled, memory-assisted view. |
| What could we try next? | On a Crystal episode add `--advisor script` to review bounded options at milestones. |
| Who is playing? | Read the owner and epoch in the current cursor. A stream never authorizes input. |

On a desktop build, launch one of your sessions as usual. Replace `DIR`
with that session folder. Use your usual controls.

```sh
brutemon play --session DIR --world-stream
```

The same flag works on `travel`, `grind`, `reach`, `episode` and `campaign`.
Those commands **play the game** with their normal costs and effects.
For a private disposable Crystal session, try the following.

```sh
brutemon episode --session DIR --until poke-balls --world-stream --advisor script
```

The normal command result stays on stdout. Read stderr continuously.
A world record starts with the exact prefix `@world ` followed by one
JSON object. Other lines include ordinary diagnostics, which can mention
local paths. Treat the entire stream as private. The observer does not
take extra steps or write observations to disk.

### With a local MCP client

Use play access. Include `world_stream: true` and a progress token when
calling `travel`, `grind`, `reach` or `campaign`. For example, a client can
supply these arguments and metadata on a bounded travel request. Replace
`DIR` with a supported session inside the configured root. Include the
[normal protocol metadata](development.md#agent-surface) for your client.

```json
{
  "name": "travel",
  "arguments": {
    "session": "DIR",
    "to": "center",
    "max_seconds": 60,
    "world_stream": true
  },
  "_meta": { "progressToken": "walk-1" }
}
```

Use a distinct request ID and progress token for each active operation.
A token can be a number or a string of up to 128 UTF-8 bytes. Keep both
unique through the final reply. Cancellation suppresses queued replies and
progress. A message already being written may still arrive. Discard it.
Filter `notifications/progress` by that token and read `params.message`.
The [MCP progress counter](https://modelcontextprotocol.io/specification/latest/basic/utilities/progress)
also counts heartbeats. With `world_stream: true`, ordinary diagnostics
stay out of the progress channel. A rejected record produces
`@world-invalid`. Clear the view and wait for a new snapshot. Use the
world cursor to apply records. Always check the final tool result. A dropped stream does not
mean a stopped game. Observe access can read published receipts. It
cannot start a new stream or subscribe to somebody else's window.

## Reconstruct the view

Use one [Cache](../src/world_state.rs) per stream. The consumer reads at
most 16 KiB of JSON per record. The stream starts with a snapshot. A
record includes `schema_version: 2`, `authorizes_input: false`, `kind`,
`cursor`, `base_sequence` and `sections`.

1. **Snapshot** replaces every section. The first sequence is 1. A new
   subscriber can start on a later snapshot. The producer refreshes the
   full view on the next available sample after five seconds.
2. **Delta** replaces only the named sections, including any explicit
   `null`. Replace arrays as a whole. Check that `base_sequence` matches
   the last sequence and that the new sequence advances by one.
3. **Reset** clears the view. A transfer or restore changes the epoch.
   Only a fresh snapshot can establish a new view.
4. **Closed** ends this worker's stream. Discard cached facts on EOF,
   timeout, a dropped message, an unexpected identity or a parse error.
   Never combine two workers or fill a gap with remembered inventory.

Version 2 adds an independent game calendar, distinguishes fainting from
ailments and marks menu evidence. A version 1 consumer should reject it
and upgrade before attaching. Keep a monotonic receive deadline of six
seconds. If it passes, discard the display and reject further deltas
until the next full snapshot. A process heartbeat cannot refresh the
view. Save the last sequence separately so an old snapshot cannot be
replayed after invalidation. The cache rejects unknown fields and duplicate
object keys, including inside arrays and replacement sections. Text is
restricted to known values such as species names and milestone IDs. The
relay forwards the parsed packet. A display packet can still be wrong
about the game. Never promote a display sample to a decision.

The cursor carries an opaque worker identifier, game build, policy,
sequence, emulated frame, save revision, owner and control epoch. Frames
can go back on restore. Save revisions can remain the same across many
turns. Neither value alone identifies a decision.

At normal desktop speed the worker pairs two consecutive frames. The
first frame after an observation gap prepares the pair. The display can
keep its previous data until the second arrives. If a pair that should
be ready is missing, discard the view and await a new snapshot.

The normal feed samples up to five times per second. One pending sample
can replace an earlier waiting sample so a slow reader cannot build an
unbounded queue. Final records can arrive together at shutdown. The
base always refers to a published world. This display can miss short
prompts and is unsuitable as a replay, input log or proof of a rare event.

## What changes together

| Section | Expected changes |
| --- | --- |
| `map` | Area ID, map group where available, canonical name when known |
| `player` | Trainer role and badge masks with counts |
| `progress` | Verified milestones and unknown proofs, visited towns or game completion where supported |
| `calendar` | [Local Crystal time](game-time.md), weekday and minute ticks until midnight or a period change when verified |
| `roster` | Team in slot order, species, levels, move IDs and known held items |
| `inventory` | Money and independently readable bag pockets |
| `position` | Coordinates and verified facing or travel mode |
| `navigation` | A validated local 10 by 9 grid where supported |
| `scene` | Current scene and cursor evidence. Crystal leaves the unverified upper bound null |
| `party_status` | HP, fainted state, ailment and PP outside combat |
| `battle` | Active team member, opposing species and coarse opponent HP band |

Two adjacent frames can agree on the map and disagree on a step, or
agree on the roster and disagree on HP. The display compares those facts
independently within the pair. It never carries a fact over a failed
read. A cursor alone cannot identify a menu choice. Strict local decision
readers keep their full checks even if a spectator can see part of the scene.

A missing fact means unknown. An empty list means the reader established
that nothing was there. In combat read the active battler. The party slot
can lag behind. Slot numbers do not establish permanent identity. Egg
contents, private names, trainer IDs, raw dialogue and hidden opponent
stats are excluded. Emerald and LeafGreen keep their wider identifiers.
Read the [coverage matrix](capabilities.md) before assuming a field is
available on any particular build. On GBA a known battle scene can have
no supported combatant details. Only ordinary local singles are projected.
The [Kanto](https://github.com/pret/pokefirered/blob/master/include/constants/battle.h)
and [Hoenn](https://github.com/pret/pokeemerald/blob/master/include/constants/battle.h)
flags distinguish doubles, links and special modes.

## Ask for coaching

`episode --advisor script` compares the next goal against the skills
available on the exact paired observation at each milestone. When
there is a verified choice, the report gives the option list, a
zero-based `script_option`, a suggested `choice`, and a status. A null
choice is an abstention. The last milestone can include advice about
a later goal. The command still stops at the requested milestone.
Read `eligible` to see whether an estimate exceeds the remaining budget.
An unknown cost can still overrun a budget. No suggestion grants input.
With streaming enabled the observer can receive `@advice ` lines. If the
reader stalls, these lines can be dropped. The final JSON collects the
reviews in `advice`.

To compare a local provider, replace `--advisor script` with the matching
options below. Supply the name of a locally installed model in place
of `MODEL` and your own server's port. No service starts automatically.
Use an offline server that you trust with the observed game state.

| Provider | Explicit options |
| --- | --- |
| Ollama | `--advisor ollama --url http://127.0.0.1:11434/api/generate --model MODEL --allow-local-server` |
| llama.cpp | `--advisor llama-cpp --url http://127.0.0.1:8080/completion --model MODEL --allow-local-server` |
| NanoJev | `--advisor nanojev --url http://127.0.0.1:8080/api/evaluate --model MODEL --allow-local-server` |

The shared decision input contains the verified world facts needed for the
choice, the goal, the next frame budget and a bounded menu. A language
model returns an index. The [NanoJev choice interface](https://github.com/TianyuCodings/NanoJev/blob/main/README.en.md)
ranks the same options. The adapter requires the supported local server
envelope. A tied or low-confidence ranking defers.

Advice uses the local supervisor's exact turn, independent of the slower
display sequence. It expires after at most two seconds. A changed
observation, options, save revision, owner, epoch or budget invalidates
the answer. A provider failure leaves the scripted route intact. No
suggestion can issue a command. For fair comparisons use
[separate held-out evaluations](development.md#local-decision-providers).
