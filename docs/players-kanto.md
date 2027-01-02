# Pass the controller in Kanto

"Get me through Rock Tunnel. Leave the next catch to me."

Brutémon supports [manual play, starter searches and early trips](capabilities.md)
on `red-en`, `blue-en` and `yellow-en-canonical`. Use the new-game route below to play through Brock. The later travel tips are for
players. [Automated play through credits](https://github.com/pueo-labs/brutemon/issues/319)
is planned.

## Take a new Kanto team to Brock

Hand over the controller from the opening screen and follow the run to Pewter. With one of the exact supported English builds of Red, Blue or Yellow, choose a trusted local ROM copy and a separate sessions folder.

```sh
brutemon kanto-badge --new-game --rom /path/to/game.gb --sessions /path/to/sessions
```

This creates one playable session with no imported save. Leave it closed until the run ends. The route picks Bulbasaur in Red, Squirtle in Blue or Pikachu in Yellow. It accepts real in-game costs. Red and Blue play through a forest blackout, lose money and retrain. Yellow spends 1,600 in-game on eight balls, catches a male Nidoran and switches it into the lead to train for Double Kick.

Progress appears on stderr. Add `--world-stream` for sampled, read-only `@world` packets. Each cold boot opens a new stream. Add `--json` for a success report containing the session ID within the chosen directory. The single attempt uses at most 240,000 frames, including waiting, saving and restarting. Set a smaller cap with `--frames N`. A stop can leave a new session with no saved progress yet. Open the latest valid save manually if the run stops early. Running the command again starts a different new game.

Success means the Boulder Badge appeared after Brock and survived a fresh Continue from published SRAM. This is a fixed route for three builds. It makes no claim to solve arbitrary saves, win without losses or establish a speed record.

## Pick a game and a teammate

- **Red.** Try Bulbasaur for Brock and Misty. Look for Ekans east of Mt. Moon.
- **Blue.** Try Squirtle for Bubble in Pewter and Surf later. The same
  [Route 4 grass](https://raw.githubusercontent.com/pret/pokered/master/data/wild/maps/Route4.asm)
  offers Sandshrew instead of Ekans.
- **Yellow.** Catch [Mankey west of Viridian](https://raw.githubusercontent.com/pret/pokeyellow/master/data/wild/maps/Route22.asm)
  and train it to level 9 for Low Kick against Brock.

Red and Blue share the same starter choices. Love Charmander? Bring a
[Butterfree with Confusion](https://www.smogon.com/ingame/guides/rby_ingametiers).
Use Harden while Onix stores damage. [Bide](https://bulbapedia.bulbagarden.net/wiki/Bide_(move))
can return double after two or three turns.

**Yellow's rival remembers.** Win at the lab and on [Route 22 before
Brock](https://bulbapedia.bulbagarden.net/wiki/Kanto_Route_22) to face
Jolteon later. A lab win followed by a skip or loss gives Flareon.
A lab loss gives [Vaporeon](https://bulbapedia.bulbagarden.net/wiki/Pokemon_Yellow).

Want all three other starters? Visit Melanie in Cerulean with
[Pikachu friendship of at least 147](https://raw.githubusercontent.com/pret/pokeyellow/master/scripts/CeruleanMelaniesHouse.asm),
meet Charmander on Route 24 and return to Officer Jenny in Vermilion
after the Thunder Badge for Squirtle. [Gift locations](https://bulbapedia.bulbagarden.net/wiki/Gift_Pok%C3%A9mon).

## Five places to switch players

Try this [route to the League](https://bulbapedia.bulbagarden.net/wiki/Pokemon_Red_Version) with a friend.

1. **At the fossil choice.** Bring Oak his parcel from Viridian, cross
   Viridian Forest and beat Brock. In [Mt. Moon](https://bulbapedia.bulbagarden.net/wiki/Mt._Moon)
   pick Dome for Kabuto or Helix for Omanyte. You get one. In Yellow
   save HP and PP for Jessie and James.
2. **Before leaving the ship.** Beat Misty, help Bill north of Cerulean
   for the ticket and take the Underground Path to Vermilion.
   Get TM08 Body Slam on the first floor before asking the captain for Cut.
   The [S.S. Anne](https://bulbapedia.bulbagarden.net/wiki/S.S._Anne)
   sails when you leave after getting Cut. Beat Lt. Surge, then try
   Diglett's Cave to reach the [Route 2 aide](https://bulbapedia.bulbagarden.net/wiki/Kanto_Route_2).
   Ten species registered as owned unlock Flash for Rock Tunnel.
3. **Before waking Snorlax.** Cross Rock Tunnel to Lavender, then head west to Celadon. Challenge
   Erika, get the Silph Scope from the Rocket Hideout, then climb
   Pokémon Tower and help Mr. Fuji for the Poké Flute. Pick
   [Route 12](https://bulbapedia.bulbagarden.net/wiki/Kanto_Route_12)
   or [Route 16](https://bulbapedia.bulbagarden.net/wiki/Kanto_Route_16).
   Check your supplies. If your party and
   [current box](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_Storage_System)
   are both full, you cannot throw a ball.
4. **At the Safari gate.** Leave bag space and budget 500 Pokédollars for entry.
   Spend your first [500 steps](https://bulbapedia.bulbagarden.net/wiki/Kanto_Safari_Zone)
   reaching the Secret House for Surf and collecting the Gold Teeth.
   Return the teeth to the [Warden for Strength](https://bulbapedia.bulbagarden.net/wiki/Appendix:Red_and_Blue_walkthrough/Section_11).
   Beat Koga to use Surf outside battle.
5. **On the road to the League.** Bring a Celadon vending machine drink for
   the Saffron guards. Find the [Silph Card Key on 5F](https://bulbapedia.bulbagarden.net/wiki/Silph_Co.),
   clear the company and challenge Sabrina. Surf south from Pallet.
   The [Mansion basement key](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_Mansion_(Kanto))
   opens Blaine's Gym. Return to Viridian for Giovanni and take all
   eight badges through Victory Road. Restock before the Elite Four and
   Champion. Save Cerulean Cave for the postgame.

Check the [badge](https://bulbapedia.bulbagarden.net/wiki/Badge) as well
as the [HM and compatible teammate](https://pokemondb.net/red-blue/hms/).
Boulder enables Flash, Cascade enables Cut, Thunder enables Fly, Rainbow
enables Strength and Soul enables Surf. Ask before teaching one.
[Generation I has no Move Deleter](https://bulbapedia.bulbagarden.net/wiki/HM).

## Make the challenge yours

**Can a Magikarp carry the team?** Buy one for 500 Pokédollars at the
[Route 4 Pokémon Center](https://bulbapedia.bulbagarden.net/wiki/Kanto_Route_4)
before Mt. Moon. Start the clock there. Decide whether switching for
experience is allowed until [Tackle at level 15](https://pokemondb.net/pokedex/magikarp/moves/1).
Magikarp learns no HMs. Even [Struggle](https://bulbapedia.bulbagarden.net/wiki/Struggle_(move))
cannot hit Ghosts in these games. Try a run with two exceptions.
Allow helpers for field moves and Ghosts, log each assist and keep
Magikarp unevolved. Agree on resets and trades before starting.

**How shiny can this collection get?** Generation I has no shiny display.
Certain stat values (DVs) yield a shiny after a trade to Generation II. Start with gifts,
fishing or stationary encounters. Ordinary grass, cave walking and Surf
encounters cannot produce the [required combination](https://bulbapedia.bulbagarden.net/wiki/Shiny_Pok%C3%A9mon).
Record the encounter method and separate a prediction from a verified trade.

## Check the edition before linking

[Japan released 赤, 緑, 青 and ピカチュウ](https://www.pokemon.co.jp/ex/VCAMAP/game/).
International Red and Blue follow the [Red and Green exclusives](https://bulbapedia.bulbagarden.net/wiki/Pokemon_Red_Version#Localization_changes).
[Japanese Blue](https://www.pokemon.co.jp/game/other/gb-blue/) has its
own encounter rates. In Yellow, [Pikachu's Beach](https://bulbapedia.bulbagarden.net/wiki/Pikachu%27s_Beach)
requires a Pikachu that knows Surf on Game Boy. The 3DS Virtual Console
release checks for your partner Pikachu instead.

Keep Japanese and Western cartridges separate. [Cross-language linking
between those groups can corrupt both saves](https://bulbapedia.bulbagarden.net/wiki/Trade#Inter-language_trading).
For [Time Capsule trades](https://bulbapedia.bulbagarden.net/wiki/Trade),
the returning species and all its moves must exist in Generation I.
Keep independent backups. Brutémon's
[Japanese edition queries](editions.md) provide information only.

## Proposed co-player tests

Repeat on each build using normal inputs. Keep the original save intact.

- **Watch.** Follow [world updates](world-stream.md) for map, team,
  active HP and PP. Announce a faint or new badge once. Clear stale facts
  on a gap. A stream never grants control.
- **Pause.** Test full storage at Snorlax, a missing badge despite
  owning the HM, running out of Safari steps and a blackout. Give control back
  before a one-time choice. Recheck the scene after a restore or handoff.
- **Prove it.** Compare Red and Blue encounter tables, all three Yellow
  rival outcomes and friendship 146 versus 147. Time the run from first input to
  credits. Log resets, branches and a cold reopen separately.
  Check beach eligibility before attempting a scored ride.
