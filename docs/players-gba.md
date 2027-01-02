# Pass the controller in Hoenn and Kanto

"I'll take the next twelve fishing spots. You get the first bite from
something special."

These are tips for playing the five original Game Boy Advance games.
Open just the sections you want. The co-player ideas at the end are
proposals. Check [current capabilities](capabilities.md) for each build.

## Pick a partner for the walk

- **Ruby and Sapphire.** The partner you borrow to [rescue
  Birch](https://bulbapedia.bulbagarden.net/wiki/Professor_Birch) stays
  with you. Want company early? Try the [Route 102
  grass](https://bulbapedia.bulbagarden.net/wiki/Hoenn_Route_102) for
  Seedot in Ruby or Lotad in Sapphire. Each has a 20% slot in its game.
- **Emerald.** The rescue opponent changes from Poochyena to Zigzagoon.
  Route 102 offers both friends, but ordinary encounters give Lotad 20%
  and Seedot just 1%. Pick a search limit and a second adventure.
- **FireRed and LeafGreen.** Love Charmander? At level 13 it learns
  [Metal Claw](https://raw.githubusercontent.com/pret/pokefirered/master/src/data/pokemon/level_up_learnsets.h)
  for Brock's Rock types. Later, try [Route 7](https://bulbapedia.bulbagarden.net/wiki/Kanto_Route_7)
  for Growlithe in FireRed or Vulpix in LeafGreen. Both get a 10% slot
  in their respective games.

Keep the language of the cartridge separate from the language of the
hints. [Nicknames](https://bulbapedia.bulbagarden.net/wiki/Nickname)
fit five characters in Japanese and ten in English. English Ruby and
Sapphire 1.0 can crash after a traded Japanese Pokémon evolves and gets
a species name longer than five characters. Version 1.1 fixed this.

## Take the scenic route

<details>
<summary>Hoenn field moves, a missable prize and the solo challenge</summary>

Check the [badge and field move](https://bulbapedia.bulbagarden.net/wiki/HM)
together. Plan for Rock Smash with Dynamo, Strength with Heat, Surf
with Balance, Dive with Mind and Waterfall with Rain. Cut is optional.
Get Waterfall in the Cave of Origin in Ruby and Sapphire or in Sootopolis
City in Emerald.

Before beating the Mossdeep Gym, find the Master Ball in Lilycove's
[Magma base in Ruby](https://bulbapedia.bulbagarden.net/wiki/Team_Magma_Hideout)
or [Aqua base in Sapphire](https://bulbapedia.bulbagarden.net/wiki/Team_Aqua_Hideout).
Both entrances close after the win. In [Emerald](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_Emerald_Version),
take the emblem from Mt. Pyre to Jagged Pass before following the
submarine theft from Slateport to Lilycove. After the Gym, help at
the Space Center before visiting Steven for Dive.

**Just Magikarp?** A strict one-member party hits a wall at Mossdeep.
The leaders require two battle-ready Pokémon in [Ruby and Sapphire](https://raw.githubusercontent.com/pret/pokeruby/master/data/maps/MossdeepCity_Gym/scripts.inc)
and [Emerald](https://raw.githubusercontent.com/pret/pokeemerald/master/data/maps/MossdeepCity_Gym/scripts.inc).
Agree on a doubles partner and field helpers before starting. In these
games [Surf](https://bulbapedia.bulbagarden.net/wiki/Surf_%28move%29)
hits both foes and spares your partner.

</details>

<details>
<summary>Kanto shortcuts and a Safari Zone shopping list</summary>

Collect Cut on the S.S. Anne. Get [Tea in Celadon Mansion](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_FireRed_and_LeafGreen)
for the Saffron guards. In [Fuchsia's Safari Zone](https://bulbapedia.bulbagarden.net/wiki/Kanto_Safari_Zone),
budget 600 steps and save your last ball until you pick up the Gold Teeth
outside in Area 3 and collect Surf inside the Secret House. [Return the teeth to the Warden](https://pokemondb.net/firered-leafgreen/hms)
for Strength. [Cascade enables Cut, Rainbow enables Strength and Soul
enables Surf](https://bulbapedia.bulbagarden.net/wiki/HM). Visiting
[Hoenn's Safari Zone](https://bulbapedia.bulbagarden.net/wiki/Hoenn_Safari_Zone)
instead? Bring a Pokéblock Case and budget 500 steps.

</details>

<details>
<summary>A rainy afternoon fishing for Feebas</summary>

On [Route 119](https://bulbapedia.bulbagarden.net/wiki/Hoenn_Route_119),
any rod works. Mark the water square you face. Try one hooked encounter
per square on a first pass and revisit misses. A dry cast tells you
nothing. Even on a good square, each encounter gives Feebas only a 50%
chance. [Emerald draws six spots](https://raw.githubusercontent.com/pret/pokeemerald/master/src/wild_encounter.c)
with possible repeats. Start a fresh survey if the Dewford trend changes.

Watch the weather before weakening a catch. Active [rain](https://bulbapedia.bulbagarden.net/wiki/Rain)
boosts Water damage by half and halves Fire damage.

</details>

## What changes while you wait?

<details>
<summary>Clocks, tides, party changes and rematches</summary>

- **Hoenn.** [Daily events and berry growth](https://raw.githubusercontent.com/pret/pokeemerald/master/src/clock.c)
  use elapsed days and minutes respectively. Check the bedroom clock.
  A stopped clock and the [Berry glitch](https://bulbapedia.bulbagarden.net/wiki/Berry_glitch)
  are separate problems. Ruby and Sapphire fixed the glitch in English
  1.2 and Japanese 1.1.
- **Shoal Cave.** Enter between 03:00 and 08:59 or 15:00 and 20:59
  by the game clock for low tide, salt and the ice floor with Strength.
  Come at high tide for shells. [Leave and reenter](https://bulbapedia.bulbagarden.net/wiki/Shoal_Cave)
  after a tide change.
- **Party matters.** Ask the watcher in Pacifidlog about
  [Mirage Island](https://bulbapedia.bulbagarden.net/wiki/Mirage_Island_%28Generation_III%29)
  again after a party swap. Today's answer can change, even with an Egg.
  Of these five games, only Emerald speeds hatching with [Flame Body
  or Magma Armor](https://bulbapedia.bulbagarden.net/wiki/Flame_Body_%28Ability%29).
  One helper is enough.
- **Kanto.** [Play time](https://raw.githubusercontent.com/pret/pokefirered/master/src/play_time.c)
  cannot unlock [time-based evolutions](https://bulbapedia.bulbagarden.net/wiki/Time).
  Walk 100 steps to recharge the [Vs. Seeker](https://bulbapedia.bulbagarden.net/wiki/VS_Seeker).
  Accept a rematch before leaving the area or walking another 100.

</details>

## How close to perfect can we get?

The usual [shiny chance](https://bulbapedia.bulbagarden.net/wiki/Shiny_Pok%C3%A9mon)
is 1 in 8,192. On an existing save, [Emerald repeats its starting
sequence](https://www.smogon.com/ingame/rng/emerald_rng_intro).
[Ruby and Sapphire](https://raw.githubusercontent.com/pret/pokeruby/master/src/main.c)
use clock minutes and [FireRed and LeafGreen](https://raw.githubusercontent.com/pret/pokefirered/master/src/main.c)
use a timer. Replaying identical inputs can repeat a result. Vary waits
through ordinary play and count attempts and distinct results separately.

<details>
<summary>Postgame choices, impossible stats and a permanent loss risk</summary>

[Roaming encounters](https://bulbapedia.bulbagarden.net/wiki/Roaming_Pok%C3%A9mon)
give Latios in Ruby and Latias in Sapphire. In Emerald the TV question
lets you choose red for Latias or blue for Latios. In Kanto your starter
determines who roams after you deliver the Sapphire to Celio. Bulbasaur
gets Entei, Squirtle gets Raikou and Charmander gets Suicune.

- Aiming for six perfect individual values? [Roaming catches](https://bulbapedia.bulbagarden.net/wiki/List_of_battle_glitches_in_Generation_III#Roaming_Pok%C3%A9mon_IV_bug)
  in all four games other than Emerald cap Attack at 7 and fix four
  other values at zero. HP is unrestricted. Check the encounter method.
- In Western GBA FireRed, LeafGreen and Emerald, ending a roaming battle
  with [Roar, Whirlwind or Teleport](https://bulbapedia.bulbagarden.net/wiki/List_of_battle_glitches_in_Generation_III#Roaming_Roar_bug)
  can permanently lose the encounter. Raikou and Entei know Roar.
  Plan before the first turn. The FireRed and LeafGreen Switch releases fixed this bug.
- Separate native catches, documented trades and historical events.
  The [Old Sea Map](https://bulbapedia.bulbagarden.net/wiki/Old_Sea_Map)
  for Mew was distributed only for Japanese Emerald. A fresh save alone
  cannot establish event access.

</details>

## Proposed co-player checks

Use [world updates](world-stream.md) and [local coaching](research.md#local-coaching-update-for-2027-01-01)
before attempting [waves 16 to 19](next-waves.md#execution-order).

1. **Offer a hint.** "One more level opens a useful move. Want its
   name?" Keep future encounters hidden unless invited. Let a model
   rank verified choices or defer. Advice never grants control.
2. **Take one bounded task.** "Eight of twelve squares, eleven casts,
   three dry. Your turn." Keep build and goal stable. Refresh team,
   bag, badges and timers as they change. Recheck ownership, position,
   facing, prompt, foe, HP, PP, weather and budget before acting.
3. **Hand back.** Pause for a shiny, unknown storage, unsupported battle,
   unsafe damage, move replacement, evolution, expired budget or lost
   observations. Report confirmed unsaved progress in the chosen language.
   "Your turn. I haven't saved yet." "ここで交代しよう。まだセーブしていないよ。"
   After takeover or restore, discard pending input and observe again.
4. **Replay per [edition](coverage-plan.md#promotion-checks-for-each-additional-build).**
   Test 99 versus 100 steps, 08:59 versus 09:00 inside and outside,
   a frozen clock, a missing badge, one versus two fit battlers and a
   dry cast. Preserve originals. Use ordinary inputs, no save, memory
   or clock edits. Reopen each retained save from a cold boot and
   compare party, story and catch evidence.
