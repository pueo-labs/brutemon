# A chosen team on one Crystal save

The goal is a single playable save with a chosen party and a verified
story result. A successful hunt and a separate trip to the credits do
not establish that result. Start with the [team report](development.md#crystal-team-planning).
Compare the party on a copy of an overworld checkpoint or the latest
in-game save. To check a named catch after reboot, use the returned
branch and your roster file.

```sh
pokebrute plan-prep --session "$BRANCH" --saved --team team.json
```

Check the trainer ID, source revision and individual matches. This
report covers the current party only.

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

## Catch a named teammate

Start with a Crystal 1.1 session on Route 29 after `reach --until poke-balls`.
The player needs an open party slot and more than one ball. A new named
hunt uses a copy of the session's current revision. Set `SESSION` to
the source session and `WORK` to a private directory. In a shell with jq:

```sh
set -e
pokebrute name-preview --game crystal-en-1.1 --dex 16
pokebrute hunt --session "$SESSION" --map ROUTE_29 --target species:16 \
  --frames 12000 --wait 1 --catch --story-name > "$WORK/caught.json"
BRANCH=$(jq -er 'select(.nickname_verified == true) | .branch' "$WORK/caught.json")
pokebrute export --session "$BRANCH"
```

For a personal choice replace `--story-name` with `--nickname "Birdie"`.
Continue with the returned branch or reimport its exported save. The
parent stays at the earlier revision. A different start can produce a
different encounter. If the hunt stops, read the report and run
`pokebrute hunt --session "$BRANCH" --finds` using the reported branch
path. A regular catch from a checkpoint would skip naming and could
spend the last ball. Never treat a held encounter as a saved teammate.

The [private checks](development.md#named-crystal-catches) include a
shiny starter that evolved through the first badge, a Pidgey named
Nepo Baby and a Magikarp named Sushi, together on one save. Both named catches
matched the Day Care save and the C6 checkpoint after Morty. Meganium
was level 36 and Sushi was still level 10. This was ordinary team play.
The [solo win](development.md#solo-magikarp) used a separate copy.
Neither result establishes PC inventory or a maxed team.

For later badges, use [milestone-save](development.md#crystal-milestone-saves)
on the campaign branch. The C12 save reopened with level 42 Meganium
and both named catches. A separate import at C23 matched both names
with level 58 Meganium in a full party at Indigo Plateau. Use the [gym guide](crystal-strategy.md) to
weigh the cost of adding another teammate before filling the last slot.

A separate [Victory Road run](development.md#victory-road-escape-comparison)
from the C22 save reached the Hall with level 61 Meganium. The reopened
team kept Nepo Baby, Togepi, Sushi, Krabby and Poliwag in order. The
level 10 Poliwag still had its free slot. This result used no reserve
training or Ice TM.

## One free move slot

The [Indigo report](development.md#crystal-league-readiness) found a
level 10 Poliwag with Bubble, Hypnosis, Waterfall and one free slot.
Surf improves Water power, but Waterfall already covers the same three
weaknesses among Karen and Lance's teams. Icy Wind adds Vileplume,
Murkrow and Dragonite. Krabby could also use that one TM16, but already
has four moves. The report does not spend it.

On main after v0.7.0, the reserve report ranks Poliwag first with six
potential matchups and Krabby second with three. Without spending a TM,
both cover Houndoom, Aerodactyl and Charizard by type. Neither level 10
reserve is ready to face them. [Try the slot-six swap](development.md#crystal-lead-rotation)
on a copy to check the party. For [one shared win](development.md#one-shared-training-win),
start in the original order with Meganium first, Poliwag sixth and
a cap of 12. Both measured trips reached level 11 and left the free
slot open. Check the next award before trying again. For an approved
series, `--trips 2` reopens the healed team and checks the next encounter
under the same budget. A second Poliwag award that would reach a new
move stopped the series. The first healed checkpoint remained available.

Compare training the existing Water teammate with the same training
plus Icy Wind. Preserve Waterfall, respect evolution rules and keep a
copy before teaching. Check actual Speed and Special Attack before
considering a switch into [Houndoom or Dragonite](https://www.serebii.net/crystal/elitefour.shtml).
The report flags a 30-level gap. On this save Poliwag has 560 XP,
needs 182 for level 11 and 56,100 for level 40. Water Gun at level 13
can occupy the last slot after only 701 XP. Decide whether to use the
TM before that award. Evolution can first occur at level 25. Check the
[training estimates](development.md#reserve-training-checks) after
any change. Raising that backup, teaching the TM
and timing a safe switch remain experiments.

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
3. **Extend verified catches.** Test more species and later routes,
   then handle full parties and unread boxes without losing a find.
   Track [team care and fixed encounters](https://github.com/pueo-labs/pokebrute/issues/164).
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
