# Compatibility and fan-game plan

Updated 2026-12-30. The current [capability matrix](capabilities.md)
covers six English builds on mGBA. Windows and Linux have recorded
gameplay. macOS has build and test evidence only. No complete game and
platform combination is certified for release. See [development evidence](development.md).

The [design](../DESIGN.md) defines product scope, the [specification](specification.md) defines acceptance requirements, and the [roadmap](../ROADMAP.md) orders the checks below.

## Host operating systems and compute

The application requires a native desktop UI on each target, without a WebView or web frontend. The current Rust desktop uses Slint. Packaging, rendering, accessibility, controller behavior, and dependency footprint remain release gates. See the [stack decision](stack-decision.md).

| Host target | Baseline | Optional acceleration to evaluate | Required evidence |
| --- | --- | --- | --- |
| Windows x64 | CPU execution for the core/original-game workflow; native display and portable controls | Supported NVIDIA CUDA, AMD ROCm/HIP or Vulkan configurations | Install, game boot, input, saves, takeover; backend checks if inference is enabled |
| Linux x64 | Same core interfaces and CPU baseline; targeted Wayland and X11 support | Supported NVIDIA CUDA, AMD ROCm or Vulkan configurations | Distribution/dependency record plus equivalent runtime checks |
| macOS Apple Silicon | Native compatible emulator integration and CPU execution | Metal through a compatible runtime | ARM64 package, controls, saves; model execution if enabled |
| macOS Intel | CPU baseline where dependencies remain available | Backend-dependent; no acceleration promise | Separate build and runtime verification before release support |
| Steam Deck and SteamOS living-room hardware | Planned offline native play with controller-only setup | No accelerator required for decisions | First launch, text entry, focus, sleep and resume, scaling, battery and thermal limits |

[Hardware qualification](https://github.com/pueo-labs/brutemon/issues/330)
requires actual device checks. Record handheld 1280x800 and 1280x720
layouts separately from TV tests. Label any proxy measurements. No Steam
certification is claimed. [Optional inference hardware](https://docs.ollama.com/gpu)
depends on the exact runtime, OS, driver and device.

No local model service or inference GPU is required for manual play, game decoding, or deterministic search. Native games and 3D mods retain their own graphics requirements; the CPU baseline is not a promise that every renderer or mod works without a suitable graphics backend. When optional inference is enabled, query its runner and measure the actual backend. Record application, model, and game support separately.

Publish required native libraries and optional prerequisites per package and capability. A Gen1Recomp workflow needs its selected engine; an original-ROM workflow does not inherit that requirement. Slint is present in the experimental desktop feature; Qt/Iced, OCR packages, and model runners remain alternatives, not an installation list. Initial Windows dependency counts and artifact sizes are in the [development guide](development.md#dependency-baseline).

Parallel hunt support targets a configurable 1-16 sessions, with higher counts evaluated where resources permit. Record supported counts per machine/runtime/game, using 1, 2, 4, 8, and 16 as the initial measurement points. Neither sixteen isolated save directories nor a fast single game establishes sixteen simultaneous hunts.

### Current development observation

The [initial portable CI run](https://github.com/pueo-labs/brutemon/actions/runs/35550168207) passed Rust tests, formatting, Clippy with warnings denied, native bridge compilation, and desktop compilation/tests on Windows 2022, Ubuntu 24.04, and macOS 15 runners. This is build and synthetic-contract evidence. Current Verify runs on GitHub-hosted windows-2025, ubuntu-latest, and macos-latest runners. [Private Linux smoke checks](../scripts/check-private-desktop.sh) exercise six games on copies and Crystal keyboard takeover. These checks do not cover pointer input, physical controllers, audio quality or accessibility. See [development](development.md) for separate Windows and Linux evidence.

Read-only system inspection on 2026-09-20 reported Windows, a Ryzen 7 7840U with 8 cores/16 logical processors, Radeon 780M graphics, and approximately 62 GiB usable system RAM. The Ollama CLI reported version 0.34.2; attempts to query it timed out waiting for the local server, and the default endpoint was unavailable. Installed models and local inference performance were not established. These are environment observations, not performance claims or minimum requirements.

## Official games

See the [eleven-title matrix](capabilities.md#completion-coverage-by-classic-title)
for playable revisions. The cartridge column describes the intended
destination and any recorded hardware results. A successful emulator
test alone never qualifies a hardware write.

The [private save checks](coverage-plan.md#private-save-checks) exercised
English Gold, Silver, FireRed 1.1, LeafGreen 1.1, Ruby 1.2 and Sapphire 1.2
on Linux. All six remain identification-only in the app. Only English
LeafGreen **1.0** opens a LeafGreen session. The [Japanese edition
catalog](editions.md#try-it-now) provides support information only.

| Family | Initial scope | Runtime candidate | Cartridge route |
| --- | --- | --- | --- |
| Red / Blue / Yellow | English Yellow is identified and exercised on Windows: sessions, saves, checkpoints, observation, starter search, Route 1 co-play, and the desktop window. English Red and Blue (2026-12-23) are read through the Yellow reader, with starter searches for all three Kanto starters, Route 1 co-play, and export. Original games have no native shiny presentation; hunts target DVs that are shiny once traded to Gen 2 | mGBA through the Rust worker bridge (selected); Gen1Recomp deferred | Matching cartridge/save workflow; dumps of the owner's Red, Blue, and Yellow cartridges were read by `cart-dump`; a write to a Gen 1 cartridge is untested |
| Gold / Silver / Crystal | Crystal 1.1 is the second official rules family. On Windows, sessions, saves, checkpoints, observation, navigation, starter search, and a shiny starter hunt in Elm's lab are verified. Grass, fishing, headbutt, and Odd Egg hunts were each played and sealed on the commercial ROM. Gold and Silver have no adapter | mGBA through the Rust worker bridge, with the MBC3 clock pinned in workers | Matching GB/GBC cartridge and checked 32,768-byte save (clock footer stripped) |
| Ruby / Sapphire / Emerald | English Emerald (2026-12-23) has sessions, save validation, checkpoints, and export, checked headless on Linux. [Live observation and five wild battles](../tests/native_emerald_play.rs) in a private test. No hunt or qualified campaign. Ruby and Sapphire have no adapter | mGBA-backed integration | Matching GBA cartridge and checked save |
| FireRed / LeafGreen | English LeafGreen 1.0 (2026-12-23) has sessions, save validation, checkpoints, export, and a command line starter search with a cold-booted save, checked headless on Linux. Current source also offers [MCP starter search](development.md#starter-search-allowances). [Live observation and five wild battles](../tests/native_leafgreen_play.rs) in a private test. No wild hunt or qualified campaign. FireRed and LeafGreen 1.1 have no adapter | mGBA-backed integration | Matching GBA cartridge and checked save |
| Nintendo DS | [Phase 2](coverage-plan.md#phase-2-nintendo-ds) after the eleven classics. No admitted builds | Undecided | No qualified trade, transfer or hardware path |
| Later console families | Deferred to separate integrations | Emulator/runtime to be researched per family | Separate hardware/save tooling required |

mGBA supports GB, GBC, and GBA. Existing PokéBot Gen3 code covers the five official GBA titles, providing implementation evidence to study. It does not establish support in this project. [mGBA](https://github.com/mgba-emu/mgba), [PokéBot Gen3](https://github.com/40Cakes/pokebot-gen3)

Gen 1 starter DVs vary and can be optimized independently of shiny hunting. A Gen 2 DV-based indicator added by a native engine/mod is a separate capability from the original game's presentation. See [stat and shiny rules](research.md#shiny-and-starter-correctness).

## Fan games researched

These examples cover different engineering requirements. The priority is integration feasibility and useful coverage, not a ranking of game quality. Pin a release/commit and the user's resulting ROM hash before implementation; do not use an unqualified latest release as an adapter identity.

| Candidate and primary source | Kind | Implication for Brutémon |
| --- | --- | --- |
| [Gen1Recomp](https://github.com/bryanthaboi/gen1recomp) | Native Lua/LÖVE recreation with its own mod system | Planned optional 3D picture and separate game, nothing built: non-cartridge Gen 1/2 RNG, control through a mod, GPLv3 plus additional terms. See the [assessment](gen1recomp.md). |
| [Crystal Legacy](https://github.com/cRz-Shadows/Pokemon_Crystal_Legacy) | Crystal ROM hack with public source | Candidate for the first GBC fan adapter. Build-specific symbols and rules can be investigated. |
| [Emerald Legacy](https://github.com/cRz-Shadows/Pokemon_Emerald_Legacy) | Emerald ROM hack with public source | Candidate for the first GBA fan adapter. Verify changed data, encounters, and save structures. |
| [Polished Crystal](https://github.com/rangi42/polishedcrystal) | Expanded Crystal ROM project | Test substantially changed mechanics and structures with a separate adapter. |
| [Emerald Seaglass](https://ko-fi.com/U6U1114YCJ/shop) | ROM hack distributed by its creator as patches | Candidate for altered visual presentation. Confirm the exact patch, documentation, and supported runtime before claiming automation. |
| [Radical Red](https://www.pokecommunity.com/threads/pok%C3%A9mon-radical-red-version-4-1-released-gen-9-dlc-pokemon-character-customization-now-available.437688/) | FireRed-based hack with expanded mechanics | Difficulty/settings may affect objectives and rules. Base FireRed automation must not be assumed compatible. |
| [Unbound](https://www.pokecommunity.com/threads/pok%C3%A9mon-unbound-completed.382178/) | FireRed-based game with a new campaign and expanded systems | Separate navigation, tasks, mechanics, and persistence validation. |
| [Infinite Fusion](https://github.com/infinitefusion/infinitefusion-hoenn-public/blob/main/README.md) | Standalone PC game | Needs a game-process or screen/input integration and its own save format. Its documented native target is Windows; other hosts require independent testing. |

[pokeemerald-expansion](https://github.com/rh-hideout/pokeemerald-expansion) is a useful source-backed engine family to investigate. Sharing that base does not mean two derived games share an identical memory layout, configuration, or shiny formula. An exported adapter manifest from an exact source build would be more reliable than guessing compatibility from its title.

Source availability helps implementation but does not prove runtime behavior. A patch-only release may need documented structures, observed fixtures, or a visual-only capability with reduced functionality.

## Capabilities, not a single support badge

Each game/build records independent status for:

1. Manual launch, controls, video, and audio.
2. State extraction under each observation policy.
3. Specific grinding and story tasks.
4. Starter evaluation and individual hunting methods.
5. Checkpoint persistence and in-game save export.
6. A particular physical destination and transfer route.

Use statuses such as planned, experimental, verified, unsupported, or unknown. Record the test date and evidence behind verified. A ROM that boots has passed only a launch check.

## Adapter identity and admission

Identify a supported build by a manifest containing:

- Game ID, console/engine family, region/language, and exact revision.
- ROM SHA-256 or standalone build fingerprint, including relevant modules/data.
- Base-ROM and patch hashes when applicable, plus a source commit if available.
- Emulator/core version and checkpoint format compatibility.
- For native recreations: engine release/commit, ruleset, mod versions/options, input ROM identity, and cartridge converter version.
- Memory decoder/symbol-map version, text encoding, and game rules version.
- Save type/size/schema, RTC policy, and migration compatibility.
- Enabled modes, known limits, task fixtures, and destination compatibility.

Do not select a stock-game adapter based solely on the ROM header or filename. Hacks can keep the base game's identifiers. Current source refuses unknown builds, including manual play. Each additional revision needs separate identification, observation, stat and export checks.

New patches invalidate the prior compatibility claim until regression checks pass. Difficulty modes, randomizer configuration/seeds, and optional rule changes belong in the session identity when they change behavior. Read moves/types/items from the chosen build's rules rather than assuming current main-series mechanics.

## Cartridge destinations

| Destination | Expected workflow | Boundary |
| --- | --- | --- |
| Matching retail GB or GBC game | Export a validated `.sav` and review the Linux `brutemon cart-write` dry run before any confirmation. | Identify the destination, preserve its backup and verify progress after boot. |
| Matching retail GBA game | Export a validated `.sav` for a separate supported dumper workflow. | Direct GBA cartridge access is read-only. Back up the destination before any external write. |
| Compatible rewritable cartridge containing the same hack build | Separately validate game flashing, save type, hardware features, and save upload | A retail game cartridge's writable save does not make its game ROM rewritable. |
| SD-based game loader | Copy the matching ROM/save using that device's own supported storage workflow | GB Operator does not support playing or rewriting loaders such as Everdrive or EZ Flash Omega. |
| Gen1Recomp result intended for matching retail game (on hold) | Convert native state to cartridge `.sav`, validate in the original-ROM emulator, then use Playback | Conversion exists upstream; mod content and the physical round trip require separate evidence. See [native save assessment](gen1recomp.md#cartridge-save-route). |
| Standalone PC fan game | Export/back up its native save | No direct GB/GBA cartridge destination. |

Epilogue documents both ordinary save transfer and rewriting compatible flashcarts, with explicit limitations for SD game loaders. A cartridge save and an emulator save state serve different purposes, and only the save goes to a cartridge. A fan game's save needs the matching game build, and a save from a ROM hack does not turn a retail cartridge into that hack. Separate hunts produce separate save branches: exporting one does not merge their collections.

Epilogue publishes no headless GB Operator control API. Brutémon's `cart-info`, `cart-dump`, `cart-verify`, and `cart-write` speak the reader's serial protocol directly, read statically from Playback 1.10.0 for Linux; see the [cartridge reader guide](development.md#gb-operator-cartridge-reader). [Save transfers](https://www.epilogue.co/support/playing-games/transfer-saves), [flashcart support](https://www.epilogue.co/support/hardware/flashcart-support)

A hack save cannot be assumed compatible with its retail base or another hack. A concrete example is Emerald Legacy Enhanced: its project documents one-way compatibility for newer saves, with only an older release supporting reverse transfer. The export validator must allow directional compatibility rules. [Project release notes](https://github.com/Exclsior/Pokemon_Emerald_Legacy_Enhanced/releases)

RTC metadata, flash/save hardware, ROM capacity, and real-hardware behavior require checks for the selected destination. Do not infer physical compatibility from successful emulation. Physical write support is recorded only after the exact game/build and hardware combination is tested.

## Suggested expansion order

Use the [qualification order](coverage-plan.md#eleven-core-games-twelve-build-targets).
First extend Crystal, Red, Blue, Yellow, LeafGreen 1.0 and Emerald.
Then qualify Gold and Silver, FireRed 1.1, LeafGreen 1.1, Ruby 1.2 and
Sapphire 1.2. Each identified build still needs save validation, live
observations and played methods. An identical Emerald boot seed alone
does not provide another independent search trial.

Nintendo DS follows in phase 2. [Gen1Recomp compatibility planning](editions.md#modern-recompilations-and-recreations) is active. Implementation remains on hold. Fan games
require a played hunt on the underlying retail title and separate
build-specific rules. See the [original queue](https://github.com/pueo-labs/brutemon/issues/87)
for historical context.

For each new target, confirm the desired capability first. A watchable bounded task can be useful before a full-story agent or exact starter optimizer is available.

## Controller layouts

Automatic selection reads the device vendor and name exposed by the existing
gamepad backend. A manual preset applies to all connected pads. Save it in
**Settings > Controls** to use it on the next launch. The same face mapping
applies in the launcher and in live play. Unrecognized pads start with the
Nintendo layout. Use the tester to check the logical buttons before playing.

| Preset | Confirm / in-game A | Back / in-game B |
| --- | --- | --- |
| NES / SNES | East | South |
| Xbox | South (A) | East (B) |
| PS5 | South (Cross) | East (Circle) |
| Steam Deck | South (A) | East (B) |
| Steam Controller | South (A) | East (B) |
| USB two-button | South | West |

The D-pad and left stick move. Shoulders or triggers provide L and R.
In a hunt or Crystal watch session, press the top face button on its
own to take control. In manual play it pauses and can resume its own
uninterrupted pause. A pad without that button can stop a running hunt or
watch session by holding Start and Select together for one second after
a neutral sample. Use a single connected controller. Reconnects require
a fresh release. Manual Start and Select stay available to the game.
Synthetic button checks cannot establish adapter or hardware support.

The controller's Start and Select equivalents depend on its OS mapping.
For a Steam Deck or Steam Controller choose a gamepad template in
[Steam Input](https://partner.steamgames.com/doc/features/steam_controller/legacy_mode).
On a Steam Controller assign the left pad to D-pad directions. A virtual
Xbox device uses the same face positions. Avoid binding the same press
to both a keyboard command and a gamepad button.

Use Up / Down for settings tabs. In Controls, Left / Right switches presets,
confirm enters the tester, Back exits it and Start saves settings outside
the tester. In the library, Select opens the import controls. Up / Down
picks the game file, save file or confirmation step. In the file list
Left opens the parent, Right opens Downloads and confirm opens the selected
item. Back cancels browsing. A checked file still needs a separate add action.

These presets target gamepads recognized by the OS. Some USB adapters expose
different buttons or only a keyboard. The two-button preset covers one
alternate layout. Text entry, detailed settings, replay and some task controls
can still require a keyboard or pointer. Steam-specific trackpad gestures,
gyro and rear buttons have no dedicated bindings here. Physical pad and
SteamOS qualification remain open.
