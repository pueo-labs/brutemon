# Brutémon

Remember handing a friend the Game Boy and saying, *“Can you get me past this bit?”* Sometimes you wanted a hint. Sometimes you wanted to watch them try. And sometimes, the second they got to the good part, you wanted the controller back.

**Brutémon is a local co-player for your own classic Pokémon games.** Start fresh or pick up a copy of a save you’ve carried for years. Play together with Brute, hand over a task, or settle in for a little Let’s Play. Press **T** during a desktop task when you want another turn.

There’s a particular joy in seeing that shiny after hundreds of tries. Brute can try different timings on copies, show the best finds and leave you the choice of which one to keep. There’s also the part where your thumbs hurt and the team still needs three more levels. We want you to choose which parts to play yourself, when to ask for advice, and when to let a friend take a shift.

That’s where the brute force comes in. Give Brute a limited number of tries on copies of your game. Watch the attempts tick by, check the stats and decide whether to keep the result. Pick a companion and a palette. When you replay a run for friends, open the [Audience window](docs/gallery.md) to share just the game and leave your controls off the stream.

And then there are the questions you could spend a whole summer on.

- Could you beat a game with just **one Magikarp**? What would you do about that first battle?
- How close could you get to a **perfect shiny Pokédex** through play and trades, without hacks or editing memory? Which trade-offs would you have to make?

Those are challenges we want to explore. For now, try watching Brute play the opening of Crystal or hunting for a starter you’ll want to keep.

![Brutémon’s Hand over menu alongside an original pixel sunset in the game area](docs/images/handoff.png)

*Desktop preview. The pixel landscape stands in for your game. All examples use fictional data.*

Brutémon is a free, unofficial, noncommercial homebrew passion project. It runs locally on the CPU. Playing requires no account, network, model, GPU or paid API. Bring your own lawfully obtained game files and keep your backups.

[日本語ガイド](docs/guide-ja.md) · [Edition and language plans](docs/editions.md)

Try `brutemon guide --game crystal-en-1.1 --language ja` for a Japanese summary. The long-term goal includes every official revision, Japanese Green, modern rereleases and separately tested community engines. The guide can describe Japanese editions before they are playable.

## Where should we go next?

Try a [one-fish challenge in Kanto](docs/players-kanto.md), plan a
[Friday cave trip in Johto](docs/players-johto.md) or bring a friend
along for [a fishing expedition in Hoenn](docs/players-gba.md).
These are player guides for the eleven games. Check the [in-game clock](docs/game-time.md)
before promising anyone a catch.

**Found an old save?** Ask for a [practice plan to finish from here](docs/finish-practice.md). Brute can check your saved party and point out things worth checking before the next gym. You choose whether to head out, heal up or take a detour.

## What works today

**Current source can open six exact English builds.** The [read-only guide](docs/development.md#check-a-game-and-goal) can also identify six planned English builds. [Check your cartridge revision](docs/editions.md#which-revision-do-i-have) against 24 additional English and Japanese records or look up six more by name. Unknown games and revisions are refused. Check the [game and feature matrix](docs/capabilities.md) before planning a run. Opening a save does not mean every task can start there.

| Game | Available today |
| --- | --- |
| Red, Blue and Yellow | Manual play, starter stat searches and a [new game through Brock](docs/players-kanto.md#take-a-new-kanto-team-to-brock). These games have no in-game shiny trait. |
| Crystal 1.1 | Manual and guided play, shiny hunts, [campaigns to the Hall of Fame](docs/development.md#crystal-campaign-checkpoints) with a fresh boot check, and selected team training tasks. |
| LeafGreen 1.0 | Manual play and command-line starter searches for shininess, nature or IV total. |
| Emerald | Manual play and checkpoint replay. No starter search yet. |
| Gold, Silver, Ruby, Sapphire and FireRed | Planned. No admitted builds yet. |

In private runs, [all three Crystal starters](docs/development.md#three-starters-at-the-hall-of-fame) each made it from a new game to the Hall of Fame in a single campaign call. Chikorita and Totodile used timings found by practicing on earlier checkpoint copies. Each save reopened with the expected team. In a separate [60-attempt comparison](docs/development.md#three-league-policies-on-paired-starts), seven saves reopened in New Bark with the expected team. Those attempts shared two starting teams. **No game has a verified continuous run from a new game through the credits.**

In [private controller tests](docs/coverage-plan.md#playing-past-the-first-save), all eleven games now have battle evidence. The new `kanto-badge` command earned the Boulder Badge in Red, Blue and Yellow and confirmed it after a restart. Gold and Silver fought on Route 29, Ruby and Sapphire rescued Birch, and both Kanto remakes reached Route 1. These are specific test routes. The table above lists what you can play.

Choose **Play** for your library or **Let's Play** to set up a Crystal watch session. **Achievements** follows the whole collection. **Utilities** points to searches and backups. **Settings** keeps the folders and your co-player's appearance together.

![Brutémon main menu with a companion portrait and five choices](docs/images/menu.png)

![The native library lists Crystal, Yellow, Red, Blue, LeafGreen and Emerald alongside the controls to add a game](docs/images/start.png)

*Native desktop preview with fictional sessions. All images here use generated data and omit game footage.*

## Quick start

[Version 0.7.0](docs/releases/0.7.0.md) is a source-only development preview. <!-- current:version -->
This page describes the current source checkout. There are no binary packages. Follow the [build guide](docs/development.md#build-on-windows-macos-and-linux) for prerequisites, then run these commands from the repository root.

```sh
cmake -S native -B build/native -DCMAKE_BUILD_TYPE=Release
cmake --build build/native --config Release --parallel
cargo build --locked --release --features desktop
./target/release/brutemon doctor
./target/release/brutemon play
```

On Windows use `.\target\release\brutemon.exe` in PowerShell. [Doctor](docs/development.md#first-run-and-recovery) uses a generated test ROM. Windows and Linux have gameplay evidence. macOS has build and test coverage only. Steam Deck and Steam Machine qualification is [planned](docs/compatibility.md).

1. **Choose your game.** Open **Play** and **Browse** for an extracted game and optional save. Select **Check the files**. To remember where to look, use **Settings > Library > Choose folder > Save settings**. Brutémon works on copies.
2. **Pick a task.** Open a game and choose **Hand over**. Check the prerequisites. In Crystal, try watching Episode 1. Press **T** to take control during a task.
3. **Review the result.** In a hunt, the winning worker can have a different save from the parent. Use the result's export and verify it by reopening a separate copy. Engine checkpoints cannot be written to a cartridge. See [save protection](docs/save-safety.md).

| Hand over a task | Review a starter |
| --- | --- |
| ![Crystal tasks show which actions are available and how to take back control](docs/images/tasks.png) | ![A fictional shiny starter result shows stats, nickname, keep and decline controls](docs/images/result.png) |

Pick a look for the evening. Open **Settings > Appearance > Interface** for the 8-bit skyline, 16-bit mountain pass or Modern layout. In **Colors**, pair any style with a console palette, System, a Wada-inspired combination or your own colors. [Compare the styles](docs/gallery.md#appearance).

Spend the evening with **Brute** and the crew. Pick **Ramjet** for a timed challenge or give **Mob** the popcorn. In **Settings > Appearance > Co-player**, move through the six portraits, confirm a favorite and give them a name. **Settings > Reactions** has 56 expressions and a switch for motion. See [settings, achievements, story and audience controls](docs/gallery.md).

![Six original companions with Brute selected and ready to take the next hundred tries](docs/images/crew.png)

### Grab a controller

Use the D-pad or left stick to pick a game. On Xbox and Steam layouts, A selects and B goes back. On PS5, use Cross and Circle. On a Nintendo layout, use the right and lower face buttons. Open **Settings > Controls** to change the preset and test buttons. Save settings to keep your choice.

**Select** in the library moves to Add a game. On a keyboard use **I**. Choose a file, check it, then confirm **Just add**. With a mouse you can still click any card or browse directly. See the [controller guide](docs/compatibility.md#controller-layouts) for USB adapters, Steam Input and testing limits.

In a watch session or a hunt, tap the top face button to take over.
On a two-button pad, release the controls and hold Start and Select
together for a second with just that pad connected. The same combination
in manual play belongs to the game.

### While the search runs

Watch the dots fill in or switch to **Wall of games** for sampled replays. The bar tracks the attempt budget. A full bar never guarantees a shiny. Compare the best roll, see how many attempts were readable and press **T** to stop. After 15 seconds with no result, the panel shows how long you've been waiting and how many copies are active.

![Fictional starter search showing the attempt budget, elapsed time, near misses and best stats](docs/images/search.png)

## Play your way

- **Playing with a bot** Try the [two-minute agent walkthrough](docs/agent-accessibility.md) with the CLI or local plugin. No game files needed.

- **Pull up a chair** Follow the [team, route, bag and battles as they change](docs/world-stream.md). A friend watching from a terminal can see when your last healthy teammate needs a break. In a Crystal episode, ask the scripted coach or a local model what it would try next. You decide whether to follow the suggestion.
- **One more batch** Already searched for a starter? [Set an allowance](docs/development.md#starter-search-allowances) from that checkpoint. Preview a few more attempts now and leave the rest for tomorrow. Let several workers split the batch, then check your balance even while a hunt runs. Choose [Shared limit](docs/development.md#reserve-a-batch-on-desktop) on desktop or set an allowance from the terminal or local agent. Open **Stats & activity** in the library to see recorded charges.
- **Level goals** Open **Level goal** beside Play to [track the current saved party](docs/development.md#saved-party-goals) across sessions. Set a target for the whole team, pass the controller and save normally. Close play to see who's still short. Change your target mid-goal or open **History** to see the team at earlier handoffs. Training stays in your hands.
- **Desktop** [Take over a task](docs/development.md#desktop-co-play-and-takeover) or [return to a replay](docs/development.md#return-to-the-original-replay).
- **Terminal** Run `brutemon help campaign` or try `brutemon name-preview --game crystal-en-1.1 --dex 152,19,185`. Follow the [Crystal CLI walkthrough](docs/quick-start.md) for a manual save, starter hunt or wild catch.
- **Agent** Choose [how much to share](docs/agent-accessibility.md#choose-access-before-launching-the-server). Try `brutemon mcp --access offline` for advice or `--access observe` to include saved progress. Plain `brutemon mcp` exposes the full tool set. Call `guide` with a game ID and goal, then check its `supported` field before spending a frame budget. The [co-player skill](agent/skills/pokebrute/SKILL.md) uses [bounded commands](docs/development.md#agent-surface). It has no raw memory, save editing or button stream tool.

The [roadmap in waves](ROADMAP.md#delivery-waves) prioritizes one shared [native agent harness](docs/architecture.md#native-brute-harness), safe resume and player control before expanding campaigns across all eleven GB, GBC and GBA classics. The goal is to assess an unfamiliar save, respect your roster and rules, and play toward a badge, legal collection, named team or challenge. Linked trades, arbitrary-save campaigns and a general local decision harness remain planned. DS is phase two. A 6 GB VRAM profile is an optional model test target.

Read the [architecture](docs/architecture.md), [hunt results](docs/hunt-analysis.md), [target mathematics](docs/mathematics.md#what-a-save-can-offer) and [research notes](docs/research.md).

## Contribute

Human and AI contributions are welcome. Start with a player need on the roadmap. The [contribution guide](CONTRIBUTING.md) requires zero new dependencies and independent security, correctness and quality review. Report vulnerabilities [privately](SECURITY.md).

## License and scope

Brutémon is independent of Nintendo, The Pokémon Company, Game Freak and Creatures. None sponsors, endorses or approves this project. Pokémon names identify compatible games and belong to their respective owners. Brutémon is free and has no monetization.

Original code and documentation use [Apache 2.0](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md). This license grants no rights to game material. We distribute no ROMs, BIOSes, keys, official logos, game art, music or other proprietary game assets. We provide no DRM bypass or ROM sources. Never submit those files, game frames, personal saves, ROM requests or piracy links.

Use only material you are authorized to use. Cartridge ownership alone does not establish permission for every use. No legal assurance, save recovery, cartridge compatibility or game outcome is guaranteed.
