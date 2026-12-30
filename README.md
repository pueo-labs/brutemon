# Brutémon

**Virtual couch co-op for your Pokémon games.** Play your own save, hand the controller to Brute for a task, then take it back. Search for a starter, hunt a shiny or watch a guided stretch of Crystal. You choose what to keep.

**Upgrading from PokéBrute?** Current source builds provide both `brutemon` and `pokebrute`. Your saves and settings stay in place. For the v0.7.0 tag and earlier, use `pokebrute`. See the [upgrade guide](docs/upgrade.md).

The goal is to open any supported save, see where you stand and ask your co-player to train a teammate, catch a specific Pokémon, beat the next gym or finish the game under your rules. Today the available tasks depend on the [game build and current progress](docs/capabilities.md). Full campaigns from arbitrary saves and linked trades are still [planned](docs/coverage-plan.md).

![The desktop window's hunt panel: a starter search in progress with the best stats so far, and the shiny Cyndaquil it found, ready to keep](docs/images/hunt-panels.png)

*The desktop window's side panel during a starter search, and the result it offers. The game view is left out of these images. They are drawn by the app's own rendering test from sample data.*

> **Version 0.7.0 is a source-only development preview.** <!-- current:version --> See the [release notes](docs/releases/0.7.0.md) and [build instructions](docs/development.md). There are no binary packages. Windows and Linux have gameplay evidence. macOS has build and test coverage in CI only. See [what works today](#what-works-today) and the [roadmap](ROADMAP.md).

> **Notice:** Brutémon is an unofficial, non-commercial, open-source passion project (no monetization) and is not affiliated with, endorsed by, or sponsored by Nintendo, The Pokémon Company, Game Freak, or Creatures.
> It ships no ROMs, BIOSes, keys, sprites, audio, or copyrighted game assets, includes no DRM circumvention or links to ROM sites, and requires your own lawfully obtained files.
> ROMs, ROM requests, links to pirated files, saves, and copyrighted game frames are not tolerated in issues or pull requests; committed screenshots omit copyrighted game frames and use synthetic or sample data only.

## Start a library

In the current source build, run `brutemon play`. An empty library shows where Brutémon will store your copies. Paste the path to a game file and optionally its save, then choose **Check the files**. For a different library, choose **Change folder**. This applies to the current launch. Use `brutemon play --sessions DIRECTORY` to reopen an existing folder directly.

Open the gear for **Library**, **Play**, **Appearance** or **Reactions**. Play sets the goal and priority for this launch. In **Appearance**, rename Brute and choose Brute, Cragowl, Ramjet, Anvil, Dozer or Mob. In **Reactions**, preview 56 poses for your co-player or switch motion off. **Save appearance** keeps your choices on this device.

In a game with supported tasks, select **Hand over** to see what your co-player can do here. Press **T** to take control back during a task.

### Bring your own co-player

Customize [His Hootness](agent/skills/pokebrute/assets/companion.json), the crowned owl, or let the [co-player skill](agent/skills/pokebrute/references/companion.md) design a pixel accessory. Check your file before launching. Both commands use a desktop build.

```sh
brutemon play --check-companion buddy.json
brutemon play --companion buddy.json
```

## Achievements

Open **Achievements** from the native game library to see Brute's level across games. Each milestone earns 25 XP once, including when multiple copies qualify. Progress is calculated locally from published save history. It cannot change your game.

For recording, open a replay and press **C** to toggle the separate **Brutémon Audience** window. Capture that window alone. Game pixels can still show names and dialogue. No video is uploaded.

## Earned by play, never edited

Brutémon does what a patient player does, thousands of times faster: save, try, check, and repeat until the game gives you what you want. It never writes a Pokémon, its stats, or any other value into a save, and it does not manipulate the random number generator. Every Pokémon it keeps is one the game produced in ordinary play and saved through the game's own menu. A target the game cannot produce is reported as not found, never filled in. This applies to every game it supports. See [how a shiny hunt works](docs/shiny-hunting.md).

Your saves get the same care. Every write is backed up first, checked before and after, and refused when anything looks wrong. See [save protection](docs/save-safety.md).

## What works today

| | What it does | Games |
| --- | --- | --- |
| **Starter hunt** | Replays the moment you receive your starter until it has perfect stats or is shiny, then saves it in the game. It defaults to the best the game can give and runs as many parallel workers as your computer can handle. You can also ask for any shiny or for minimum stats. In LeafGreen it looks for a shiny, a nature, or an IV total. | Red, Blue, Yellow, Crystal, LeafGreen (command line) |
| **Wild hunt** | Walks grass, fishes, headbutts trees, or collects the Odd Egg until it finds the target, then catches the Pokémon and saves. It can hunt with several workers at once. Every find is kept, and it waits for your decision before it hunts on. | Crystal |
| **Co-player** | Plays for you: levels your lead Pokémon on Route 1, walks to Viridian and heals, or plays a new Crystal game through two badges to the Day Care. It gives the controller back whenever you want it. | Red, Blue, Yellow, Crystal |
| **Cartridge reader** | Dumps a cartridge's game, save, and clock through an Epilogue GB Operator. It writes a hunted save back only after a backup, and confirms it byte for byte. | Game Boy and Color (read and write), Game Boy Advance (read) |
| **Desktop window** | Shows the live game with sound, keyboard and gamepad controls, 1x to 4x speed, and a team panel. It can run a starter search in background copies and tells you when it finds one. | Yellow and Crystal (Red and Blue not yet inspected) |
| **Agent tools** | `brutemon mcp` gives a local AI agent the same bounded commands. None of them edits a save. | Red, Blue, Yellow, Crystal, and LeafGreen's starter hunt |

![The start screen: your games with their teams, one with an interrupted save to review, and a new game being added](docs/images/start.png)

![The Library screen: what each saved game holds, read only, and the steps for taking a save to a cartridge](docs/images/library.png)

Supported builds are English Red, Blue, and Yellow, and Crystal 1.1, identified by exact ROM hash. English LeafGreen 1.0 and Emerald open for manual play, including L and R buttons (Q/E on keyboard, shoulder triggers on gamepads), with checked saves and export. LeafGreen also has a starter hunt from a new game; neither has wild hunts or a co-player. Other builds are refused. Details and evidence for each feature are in the [development guide](docs/development.md#what-works-now).

## Hunts so far

These hunts ran on one laptop using the owner's cartridges. Each perfect target matches one of 65,536 possible DV combinations. **First match** counts verified rolls in delay order. **Completed** includes extra rolls that other workers finished before stopping.

![Historical hunt results against the uniform independent model](docs/charts/time-to-target.svg)

| Hunt | Result | First match | Completed | Time | By hand (estimate) |
| --- | --- | ---: | ---: | ---: | ---: |
| Crystal Cyndaquil | shiny | 9,741 | 9,750 | 3 min | 5 days |
| Crystal Totodile | perfect shiny, 15/10/10/10 | 16,648 | 16,659 | 4 min | 9 days |
| Crystal Cyndaquil | perfect shiny, 15/10/10/10 | 50,768 | 50,781 | 12 min | 26 days |
| Blue Charmander | perfect, 15/15/15/15 | 12,813 | 12,823 | 3 min | 7 days |
| Blue Squirtle | perfect, 15/15/15/15 | 82,927 | 82,941 | 20 min | 43 days |

By hand assumes 45 seconds per completed roll, from reset to the stats screen. The [hunt analysis](docs/hunt-analysis.md) compares results with uniform, independent rolls. In a [Crystal measurement](docs/mathematics.md#the-test), the two stat bytes matched about 1.73 times as often as that model predicts.

## Quick start

If you do not already own these classics, please buy legitimate copies. A cartridge reader/writer such as an Epilogue GB Operator (or alternatives like a GBxCart RW or Joey Jr.) lets you back up your own physical cartridges, run Brutémon on your real saves, and write earned-by-play progress back. Brutémon is not affiliated with or sponsored by Epilogue or any hardware or game maker. Direct hardware support today is for the GB Operator; other dumpers work through exported `.sav` files. Always follow local copyright law.

You need Rust, CMake, and a C/C++ toolchain. The [development guide](docs/development.md#build-on-windows-macos-and-linux) lists everything for Windows, macOS, and Linux.

```sh
cmake -S native -B build/native -DCMAKE_BUILD_TYPE=Release
cmake --build build/native --config Release --parallel
cargo build --locked --release --features desktop
./target/release/brutemon doctor
```

Run these commands from the repository root. `doctor` uses a generated
test ROM. No game files or global install are needed for that check.
Open the window with `./target/release/brutemon play` to add a game
from a file or a GB Operator. On Windows, use
`.\target\release\brutemon.exe doctor` and
`.\target\release\brutemon.exe play` in PowerShell.

On main after v0.7.0, [check a goal and diagnose failures](docs/development.md#first-run-and-recovery)
before importing anything. Try `./target/release/brutemon help campaign`
or `./target/release/brutemon guide --rom crystal.gbc --goal odd-egg`.

For command-line play, choose **one** of these examples for English
Crystal 1.1. Replace the filenames with your own. Each session uses
copies of your files. In PowerShell, use `.\target\release\brutemon.exe`
as the command and write assignments like this one.

```powershell
$fresh = .\target\release\brutemon.exe prepare --rom "crystal.gbc" --sessions "sessions"
```

### Play a manual save

```sh
session=$(./target/release/brutemon prepare --rom "crystal.gbc" --save "crystal.sav" --sessions "sessions")
./target/release/brutemon play --session "$session"
```

Save in the game and close the window before exporting. Importing alone
does not create an exportable revision.

```sh
./target/release/brutemon export --session "$session"
```

### Hunt a perfect shiny starter

```sh
fresh=$(./target/release/brutemon prepare --rom "crystal.gbc" --sessions "sessions")
./target/release/brutemon starter-search --session "$fresh" --starter cyndaquil --workers 12 --save best
```

**Use the file named by the result's `export` field.** A worker can win
on its own copy while the parent session in `$fresh` still has a blank
save. Crystal checks the exported starter by reading the save. Before
transferring it, import the exported file as a separate session and
continue the game to check the starter yourself. LeafGreen also reports
`cold_boot` when an automatic restart succeeds.

- **No export.** If the target was missed, nothing was saved. Read
  `note` for how to continue. A best candidate alone is not a save.
- **Saved but export failed.** Check `export_error` and follow the
  export command in `note` with the exact session it names. Substitute
  the local executable path above for the program name.
- **Exported but LeafGreen restart failed.** Keep the file at `export` and review
  `cold_boot_error`. Do not transfer it until you verify it opens
  with the expected starter.

### Catch a wild shiny

Start a separate game and [get Poke Balls on Route 29](docs/development.md#sealed-wild-keep).
Run the hunt only after the route succeeds.

```sh
wild=$(./target/release/brutemon prepare --rom "crystal.gbc" --sessions "sessions")
./target/release/brutemon reach --session "$wild" --until poke-balls
./target/release/brutemon hunt --session "$wild" --map ROUTE_29 --target shiny --frames 2000000 --workers 8 --catch
```

A catch is not guaranteed. After the report confirms a sealed catch,
run `./target/release/brutemon export --session "$wild"`.

For GB Operator backups, see the [cartridge reader guide](docs/development.md#gb-operator-cartridge-reader).
Use `./target/release/brutemon --help` for every command.

## Which Crystal features can I use?

Desktop Watch covers Episode 1. The [0.7.0 preview](docs/releases/0.7.0.md) adds a longer headless campaign, named catches and read-only planning for English Crystal 1.1.

- The headless [campaign](docs/development.md#crystal-campaign-checkpoints) can start a new game or resume a supported checkpoint. The route goes through the Goldenrod Radio Tower (C18) to [HM07 Waterfall](docs/development.md#hm07-waterfall) on Ice Path 1F (C19). From there it can [cross Ice Path](docs/development.md#crossing-ice-path) to Blackthorn City (C20) and [challenge Clair](docs/development.md#blackthorn-gym) (C21). A separate [Dragon’s Den visit](docs/development.md#dragons-den) earns the eighth badge (C22). The next leg crosses Tohjo Falls and Victory Road to [Indigo Plateau](docs/development.md#indigo-plateau) (C23). The [League route](docs/development.md#elite-four-and-hall-of-fame) can buy and use medicine, challenge the Elite Four and Lance (C24) and reach the Hall of Fame (C25). The game saves on the campaign copy. A full credits replay is still open. Engine checkpoints stay on a session copy and do not publish a new in-game save to your original session.
- Use `plan-prep` to [check supplies or HM candidates](docs/development.md#crystal-preparation-advice). With `--team team.json`, the [team report](docs/development.md#crystal-team-planning) compares one to six requests against a checkpoint party or the latest save (`--saved`). It checks nicknames, levels and DV targets, lists direct wild candidates and accounts for Johto starter evolutions.
- [Challenge runs](ROADMAP.md#challenge-runs) are planned. The goal is to adapt to the party, supplies and rules you choose. Efficient speedrun routes fit that goal. [Cheat-assisted and glitch categories](ROADMAP.md#maybe-later) are deferred.
- Trying a [Magikarp solo run](docs/development.md#solo-magikarp)? After catching one in Crystal, use `plan-prep --session DIR --saved --solo-magikarp 4` with its party slot to check HP, PP and the next step based on available medicine and moves.

**Want names with a backstory?** Try `brutemon name-preview --game crystal-en-1.1 --dex 152,19,185`. Read the [editable catalogs and agent skill](agent/skills/pokebrute/references/nicknames.md) or [preview collection goals](docs/development.md#offline-name-and-collection-previews). All six game builds support offline suggestions. Crystal desktop starter Keep and [named wild catches](docs/crystal-team.md#catch-a-named-teammate) can enter nicknames through play. For a new Crystal species hunt, add `--catch --story-name` or `--catch --nickname "Birdie"`. Continue from the returned branch after checking `nickname_verified`. The [support matrix](docs/capabilities.md) separates play, replay, hunts and collection by game. The [local agent](agent/skills/pokebrute/SKILL.md) can resume Crystal from a checkpoint under explicit time and frame limits.

**Keeping a hunted starter?** Start with the search's exported save and follow the [handoff guide](docs/crystal-team.md). `campaign --new` starts a blank game. The roster report is read-only. It cannot inspect PC boxes, catch or rename teammates, train the party or verify maximum stat experience.

**Keeping Crystal at level 50?** Run `brutemon plan-prep --session "$BRANCH" --saved --level-budget` for each member's XP headroom. Add `--projected-xp N` to [test a possible split](docs/development.md#level-50-league-qualification) before committing to a training route.

**At Indigo Plateau?** Run `brutemon plan-prep --session "$BRANCH" --checkpoint "$C23_ID" --league` or ask the local agent for `league_readiness`. [Check backup options, move PP and the medicine bill](docs/development.md#crystal-league-readiness) before entering. Compare one, two or three uses per opponent. For paired checkpoint runs, [trace PP through each room](docs/development.md#compare-league-move-use).

**Want a save before a tough fight?** [Save a Crystal checkpoint](docs/development.md#crystal-milestone-saves) on a copy and verify it after reboot. Use the [gym guide](docs/crystal-strategy.md) to compare counters and costs. For Yellow, [check which party member knows Surf](docs/development.md#yellow-beach-check) before heading to Route 19.

## What's next and why

When watching a recording, [press T to play](docs/development.md#return-to-the-original-replay), R to return to the replay and T to resume your manual branch. Manual progress lasts only until the replay window closes.

The named Crystal team [reopened from 23 milestone saves](docs/development.md#crystal-milestone-saves). The [opt-in Victory Road route](docs/development.md#victory-road-escape-comparison) reached a reopened Hall save with Nepo Baby and Sushi from a completed Dragon Shrine save. On main after v0.7.0, [record the whole shrine to Hall run](docs/development.md#record-a-shrine-to-hall-run) and replay it with four milestone checks. You can also [compare reserves and change the lead](docs/development.md#crystal-lead-rotation) on a copy. You can also [train a reserve for up to five shared wins](docs/development.md#one-shared-training-win) from the Indigo nurse. Raising a second attacker to League strength and winning reliably with this team remain open. The [roadmap](ROADMAP.md#whats-next-and-why) also tracks the credits replay, Kanto and Desktop Watch.

## Documentation

| Document | What it covers |
| --- | --- |
| [Development guide](docs/development.md) | Building, every command, what works now, and the evidence for it |
| [Shiny hunting](docs/shiny-hunting.md) | How a hunt works, the odds, and why it is the same as hunting by hand |
| [Hunt analysis](docs/hunt-analysis.md) | Every hunt so far, with charts |
| [The mathematics](docs/mathematics.md) | How even the dice are, what a hunt proves, and what wins the early fights |
| [Save protection](docs/save-safety.md) | How saves and cartridges are kept safe, and the limits |
| [Product design](DESIGN.md) | The experience, the hunting principle, and who owns which decision |
| [Let's Play plan](docs/lets-play.md) and [roads](docs/roads.md) | The next big goal, not built yet: the app plays a whole game by brute force, and you watch |
| [Specification](docs/specification.md) | Acceptance requirements |
| [Roadmap](ROADMAP.md) | Priorities, dependencies, and acceptance gates |
| [Architecture](docs/architecture.md) | Game state, local decisions and models, controls, and saves |
| [Compatibility](docs/compatibility.md) | Operating systems, hardware, official games, and fan games |
| [Language and stack](docs/stack-decision.md) | Rust, the native interface, and dependency policy |
| [Research](docs/research.md) | Dated findings and primary sources |
| [Backend continuity](docs/backend-continuity.md) | The pinned mGBA engine and alternatives |
| [Gen1Recomp](docs/gen1recomp.md) and [prototype review](docs/legacy-review.md) | Optional 3D work on hold and the historical prototype review |

Engineering instructions for people and agents are in [AGENTS.md](AGENTS.md). Contribution rules are in [CONTRIBUTING.md](CONTRIBUTING.md), and vulnerability reporting is in [SECURITY.md](SECURITY.md). Development is hosted in the [public repository](https://github.com/pueo-labs/pokebrute).

## License and scope

Brutémon's original code and documentation are licensed under [Apache 2.0](LICENSE). Dependencies keep their own licenses; see [third-party notices](THIRD_PARTY_NOTICES.md). Brutémon is an unofficial, non-commercial hobby project with no monetization and is not affiliated with, endorsed by, or sponsored by Nintendo, The Pokémon Company, Game Freak, or Creatures. Pokémon and related names belong to their respective rights holders.

No ROMs, BIOSes, firmware, game assets, keys, or personal saves are included, and there is no DRM circumvention or linking to ROM sites. None of those materials, nor ROM requests, links to pirated files, or copyrighted game frames, are accepted in issues, pull requests, or security reports; offending posts will be removed (see [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md)). All public and committed screenshots omit copyrighted game frames and use synthetic or sample data only. This README is not legal advice and promises no legal immunity. Users are solely responsible for using game files they have lawfully obtained and are authorized to use, and for complying with the law and license terms where they live; owning a cartridge does not by itself permit every kind of copying or distribution. The software is provided as is, without a warranty of save recovery, cartridge compatibility, or any gameplay result. Keep your own backups before importing, experimenting, or writing to a cartridge.
