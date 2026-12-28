# A chosen team on one Crystal save

The goal is a single playable save with a chosen party and a verified
story result. A successful hunt and a separate trip to the credits do
not establish that result. Start with the [team report](development.md#crystal-team-planning).
It only compares a request against a checkpoint copy.

## From an exported starter to a team report

Use the saved result named by the starter search's `export` field. The
parent search session can still contain a blank save. Keep the export
unchanged and prepare a separate session from it. A fresh campaign with
`--new` would also start a blank game.

This example uses a Totodile export. Set `ROM` to the same English
Crystal 1.1 build, `STARTER_SAVE` to the kept save file and `WORK` to
a private working directory. Use the matching starter for another export.
The shell example uses jq to read checkpoint IDs.

```sh
set -e
SESSION=$(pokebrute prepare --rom "$ROM" --save "$STARTER_SAVE" --sessions "$WORK")
pokebrute reach --session "$SESSION" --starter totodile --until day-care > "$WORK/reach.json"
ID=$(jq -er '.recording.checkpoint' "$WORK/reach.json")
pokebrute campaign --session "$SESSION" --checkpoint "$ID" --until C2 > "$WORK/run.json"
BRANCH=$(jq -er '.branch' "$WORK/run.json")
C2=$(jq -er '.checkpoints.C2' "$WORK/run.json")
pokebrute plan-prep --session "$BRANCH" --checkpoint "$C2" --team team.json
```

Check that the starting save matches the hunt result. Compare the
reported starter family and DVs after each handoff. A matching spread
alone cannot prove identity. Keep the recording and its session together.
Use the returned campaign branch for later checkpoints. The roster file
describes the comparison and does not direct the campaign.

## A named export through the first badge

The [private export checks](development.md#named-starter-export-check)
follow the save published by Keep through two fresh boots. All three
English Crystal 1.1 checks passed on Linux. The tests kept Cyndaquil
(EMBER), Chikorita (CLOVER) and Totodile (CHOMPER) on separate saves.
Each copy defeated Falkner and retained the Zephyr Badge and Old Rod
on the second boot. Each wrong trainer ID failed the identity check.
All original exports stayed byte-identical. The tests used four attempts
per family, with no requirement for perfect DVs. The League run used
a different campaign.

## Design lessons

- [Pokémon Showdown's team format](https://github.com/smogon/pokemon-showdown/blob/master/sim/teams.ts)
  separates a species from a player's name for it. Keep the requested
  roster stable as the actual party changes. A simulator accepting a set
  does not establish that the player can obtain it in this cartridge.
- [PokéBot Gen 3's battle settings](https://github.com/40Cakes/pokebot-gen3/blob/main/wiki/pages/Configuration%20-%20Battling%20and%20Pickup.md)
  separate catch criteria, party switching and evolution. Choose who
  should train independently of who can win the next fight.
- [PokéGym](https://github.com/PufferAI/pokegym) tracks intermediate
  achievements. Record the last verified badge and the team at each
  checkpoint so a long run can expose the exact point of failure.
- [The PKHeX discussion of legality](https://github.com/kwsch/PKHeX/discussions/4124)
  distinguishes possible traits from evidence of how they were obtained.
  Preserve a local chain of gameplay checkpoints. Never infer provenance
  from a matching spread alone.

## Next experiments, in dependency order

1. **Carry a named starter further.** Extend the first-badge checks
   to later badges and the League. Track the trainer, nickname and DVs
   through evolution, then confirm them after a fresh boot from a
   published in-game save.
2. **Plan the sources for the entire roster.** Extend the current
   direct encounters and starter evolutions with gifts, fixed encounters,
   breeding, trades and other evolution paths. Separate an unverified
   source from a known impossibility. Flag competing one-time choices
   before spending frames. Keep a path for required field moves.
3. **Acquire and keep one requested wild teammate.** Prove a match before
   catching, verify the resulting party member and name, then save and
   check again on boot. Repeat with an unexpected shiny, the last ball,
   a full party and an unread box. Stop before any unverified release,
   deposit or replacement. Track [team care and fixed encounters](https://github.com/pueo-labs/pokebrute/issues/164).
4. **Train the whole party.** Rotate healthy eligible members, preserve
   required moves and stop at individual targets. Separate inherited DVs,
   level, stat experience and actual stats. Verify each independently.
   Treat level 100 with unmeasured stat experience as incomplete for a
   max-stat request.
5. **Finish one continuous run.** Verify the eighth badge, [Hall of Fame](https://github.com/pueo-labs/pokebrute/issues/166)
   and [Red](https://github.com/pueo-labs/pokebrute/issues/167) separately.
   After each, reopen the game save in a fresh worker without an engine
   checkpoint. Compare the party to the original request. Report missing
   members, remaining training, retries, interventions and total frames.

Use the same starting checkpoints and frame budgets for controller
comparisons. Count all attempts, including failed branches. Keep names,
saves, checkpoints and recordings private.
