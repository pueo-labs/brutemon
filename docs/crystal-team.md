# A chosen team on one Crystal save

The goal is a single playable save with a chosen party and a verified
story result. A successful hunt and a separate trip to the credits do
not establish that result. Start with the [team report](development.md#crystal-team-planning).
It only compares a request against a checkpoint copy.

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

1. **Carry a kept starter into the story.** The current campaign opens a
   blank game or restores a supported checkpoint. On a copy of a kept
   starter result, verify trainer, species, nickname and DVs after boot,
   then after the first badge and an independent restart. Include a
   wrong-trainer control. The original result must remain recoverable.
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
