# Crystal gym strategy and optional discoveries

These are routes to test in English Crystal 1.1. The game can give
two players different best choices because one already has a trained
counter, a safe lead or the right move. Check the [current team](crystal-team.md)
before spending time or money. These suggestions do not start the
campaign or certify an optimal route.

## One decision that changes the next four gyms

[Route 34](https://bulbapedia.bulbagarden.net/wiki/Johto_Route_34)
offers Abra. A party struggling against Whitney can trade one at
Goldenrod Department Store for a female Machop holding a Gold Berry.
The [Crystal trade](https://github.com/pret/pokecrystal/blob/master/data/events/npc_trades.asm)
takes Abra. A Gold or Silver walkthrough can send you looking for
Drowzee instead. Keep a requested teammate and respect no-trade rules.

Keeping Abra opens a different route. Evolve it at 16 and check for
[Confusion and Psybeam](https://pokemondb.net/pokedex/kadabra/moves/2).
[Goldenrod 5F](https://bulbapedia.bulbagarden.net/wiki/Goldenrod_Department_Store)
sells Ice Punch, ThunderPunch and Fire Punch at 3,000 each. All three
use Special Attack in this generation. Kadabra can learn them without
a link trade. Check cash after medicine, current moves and upcoming
opponents before paying 9,000 for all three. A Water starter with Surf
may already cover part of the job.

## Matchups by badge

Use the [original Crystal trainer teams](https://github.com/pret/pokecrystal/blob/master/data/trainers/parties.asm)
to check opponents and moves. The level shown is the leader's highest
level, useful when a challenge caps training.

| Leader | Candidate and reason | What changes the plan |
| --- | --- | --- |
| Falkner 9 | A [Dark Cave](https://bulbapedia.bulbagarden.net/wiki/Dark_Cave) Geodude resists Normal attacks. | Mud-Slap hurts Geodude and lowers accuracy. [Rock Throw at 11](https://pokemondb.net/pokedex/geodude/moves/2) exceeds a level 9 cap. |
| Bugsy 16 | A trained Fire user saves a detour. Rock Throw hits Scyther for 4x damage. | Rock Throw can miss. Check the cost of another Fury Cutter hit before relying on it. |
| Whitney 20 | Female Machop avoids Miltank's Attract. [Karate Chop](https://pokemondb.net/pokedex/machop/moves/2) offers reliable Fighting damage. | Count the trade, training and lost Abra. Keep enough HP to survive Rollout building up. |
| Morty 25 | Kadabra can exploit Poison typing. Geodude's Magnitude can hit this Ghost line in Generation II. | Check sleep recovery, Curse and Mean Look. Gengar has Shadow Ball and another Haunter follows it. |
| Chuck 30 | Psybeam hits both Fighting types. | Poliwrath can use Hypnosis. Check for an Awakening and whether the rules allow it. |
| Jasmine 35 | Fire Punch hits both Magnemite and Steelix. Surf also hits Steelix. | Sunny Day cuts Water damage. Reconsider the move when weather changes. |
| Pryce 31 | Electric moves hit Seel and Dewgong. Use Surf or Fire against Piloswine. | Piloswine's Ground type blocks Electric moves. Under caps, consider Pryce before Jasmine if reachable. |
| Clair 40 | Ice Punch hits each Dragonair. | Water cancels Dragon's Ice weakness on Kingdra. Compare neutral attacks and watch for Smokescreen. |

## League resource plan

- **Will and Koga.** Electric coverage helps against Xatu and Slowbro.
  Save Fire PP for Forretress. Protect can cost a turn and Explosion
  can cost a teammate.
- **Bruno and Karen.** Psychic coverage helps against Fighting types.
  Keep Surf for Onix and Houndoom. Umbreon is immune to Psychic.
- **Lance.** Reserve Electric PP for Gyarados and Ice PP for three
  Dragonite. Each has a 4x weakness to the respective type. Check Surf
  PP for Aerodactyl and Charizard. Count misses and heals across the
  whole League before choosing a move against Will.

## Details worth testing

- [Friday Lapras](https://bulbapedia.bulbagarden.net/wiki/Union_Cave)
  appears on B2F after Surf access. Check the observed weekday and the
  encounter state. A level 20 catch still needs 16 levels for
  [Ice Beam](https://pokemondb.net/pokedex/lapras/moves/2).
- [Badge type boosts](https://bulbapedia.bulbagarden.net/wiki/Badge#Type_boost)
  can add one eighth to matching attacks in ordinary Crystal battles.
  Check actual badges. The optional search models this separately
  from the stats already read from battle.
- [Solo Magikarp](development.md#solo-magikarp) can make restoring PP
  a liability before Ghosts. A safe fight spent on Splash can prepare
  the next fight.

## How to compare routes

Follow [the gym benchmark proposal](https://github.com/pueo-labs/pokebrute/issues/282).
Start before the detour. Compare the current team, a trained counter
and a recruited counter with equal budgets. Keep the same rules and
reserve. Record badge wins, failures, blackouts, elapsed time, frames,
remaining items and interventions. Test other starters and timings
before promoting a route. The [existing paired results](development.md#two-turn-battle-search)
cover specific starts and policies.
