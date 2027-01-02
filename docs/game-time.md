# Plan by the game's clock

"Can we still catch Lapras today?" Start with the weekday in the game.
A Friday on the computer might still be Thursday in Johto. The right day
does not tell you whether you have already used this week's encounter.

## Read the clock before planning a visit

For English Crystal 1.1, ask for the timetable without loading a save.

```sh
brutemon guide --game crystal-en-1.1 --goal route-checks --json
```

The response includes `evidence.week.calendar`. Find the row for the
observed weekday and read `days_until`. Zero means the weekday matches.
On Thursday the contest is on the schedule, Lapras is one day away
and Tuscany is five days away. Check prerequisites before a detour.

| Visit | When to check | What could change the plan |
| --- | --- | --- |
| [Tuscany on Route 29](https://github.com/pret/pokecrystal/blob/master/maps/Route29.asm) | Tuesday | Check the Zephyr Badge, the one-time gift and room in the bag. |
| [National Park contest](https://github.com/pret/pokecrystal/blob/master/maps/Route35NationalParkGate.asm) | Tuesday, Thursday or Saturday | Confirm today's entry remains, choose a lead and ask before committing. [Contest play](https://bulbapedia.bulbagarden.net/wiki/Bug-Catching_Contest) has its own timer and catch limit. |
| [Union Cave B2F](https://github.com/pret/pokecrystal/blob/master/maps/UnionCaveB2F.asm) | Friday | Check the Surf route and the weekly encounter flag. Hand back control before the battle if the player wants to make the catch. |

The guide has no access to live flags. It returns `eligible_now: null`.
Reading this table cannot start a trip, enter a contest or consent to a
battle. The [Johto guide](players-johto.md) explains the surrounding route.

## What the observer can tell

The opt-in [world stream](world-stream.md) can send a separate `calendar`
section for Crystal. It includes the local weekday, hour, minute and
encounter period. The two countdowns count changes of the minute display.
At 23:59 there is one tick to midnight and 241 to morning. Either change
could be closer than that many full minutes. Neither countdown predicts
wall time on a paused, accelerated or reloaded emulator.

The reader checks two current observations. It compares the clock offset
with the latched time, checks that the displayed hour, minute, second and
running day agree, and requires the same local day and minute in both
samples. The Pokégear and phone must be present. A changing minute, a
halt or carry indication, a disagreement or an unknown sample clears the
clock. It cannot fall back to the machine's date. A local reading alone
does not certify clock movement, battery health or continuity after a load.

- Crystal [forms the local time](https://github.com/pret/pokecrystal/blob/master/home/time.asm)
  from the clock and the player's settings. Its [weekday calculation](https://github.com/pret/pokecrystal/blob/master/home/pokedex_flags.asm#L24-L30)
  reduces a day counter modulo seven. A coherent day 9 is Tuesday.
  The [Crystal 1.1 symbols](https://github.com/pret/pokecrystal/blob/symbols/pokecrystal11.sym)
  identify the data locations. Other editions require separate readers.
- [Johto encounter periods](https://github.com/pret/pokecrystal/blob/master/engine/rtc/rtc.asm)
  start at 04:00, 10:00 and 18:00. Night continues through midnight.
  Never infer a weekday change just because the encounter period changed.
- The clock is absent from ordinary pure SRAM exports. Keep the source
  backup, its clock information and any engine checkpoints distinct. The
  current worker does not certify continued real time during a shutdown.
  Recheck after loading, restoring, switching copies, crossing a boundary
  or taking over. Never reconstruct missing time from a filename or the
  save file's modification date.

## Which clock applies?

| Games | What matters to a player and a planner |
| --- | --- |
| Red, Blue, Yellow | No Johto-style local clock. Use game progress, turns, inputs or steps as appropriate. Play time and real time are separate measurements. [Generation history](https://bulbapedia.bulbagarden.net/wiki/Time) |
| Gold, Silver, Crystal | The [clock](https://github.com/pret/pokegold/blob/master/engine/rtc/rtc.asm) can change encounters and scheduled events. Recheck the local weekday and the actual event flag. An explicit in-game daylight-saving choice belongs to the player. |
| FireRed, LeafGreen | The [Kanto remakes](https://bulbapedia.bulbagarden.net/wiki/Time#Generation_III) lack the Hoenn cartridge clock. Never transfer a daily Hoenn rule just because both games use the same console. |
| Ruby, Sapphire, Emerald | Separate [daily updates](https://github.com/pret/pokeruby/blob/master/src/clock.c) from [berry growth by elapsed minutes](https://github.com/pret/pokeemerald/blob/master/src/clock.c). A clock behind the recorded day can leave events stalled. A dry battery and the [early Ruby and Sapphire calendar bug](https://bulbapedia.bulbagarden.net/wiki/Berry_glitch) can look alike. Check the exact revision. English 1.2 fixed the latter. |
| Later DS games | Some detect a system clock or console change. [Platinum's timer](https://github.com/pret/pokeplatinum/blob/main/src/system_data.c) can run for 1,440 minutes. [Affected events differ](https://bulbapedia.bulbagarden.net/wiki/Time#Generation_IV). Do not impose a blanket one-day lock on the first eleven games. |
| Recompilations and alternate engines | Require a verified clock source, time zone behavior, saved data format and version-specific event tests before promising equivalent schedules. |

## Before a timed feature plays automatically

These are release checks. The timetable and live clock do not implement
a timed errand.

1. Identify the build, engine, save revision and time source. Verify
   prerequisites and ask how the player wants to handle a missed window.
2. Prioritize a limited encounter before open-ended training only if the
   team is ready and the player approved that order. Offer a different
   useful errand when waiting would consume the budget.
3. Check again on arrival and before any irreversible input. If the
   clock moves back, jumps unexpectedly or stops, pause the timed goal.
   Resume unrelated, approved play only from a fresh observation.
4. Verify normal play, acceleration, pause, day rollover, a later week,
   battery failure, reload, branch isolation and interrupted save recovery
   per build. Measure in-game progress separately from elapsed host time.
   Never silently change the host clock, modify a save or clear a penalty.
