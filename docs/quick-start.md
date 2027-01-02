# Crystal on the command line

Use the [current source build](development.md#build-on-windows-macos-and-linux). Keep the original save and verify exports on a copy.

## Quick start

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

### Take a trip with a coach

A fresh episode plays through the first five balls and stops on Route 29.
Keep the terminal open for the live updates.

```sh
trip=$(./target/release/brutemon prepare --rom "crystal.gbc" --sessions "sessions")
./target/release/brutemon episode --session "$trip" --until poke-balls --world-stream --advisor script
```

Read [what changes and how to ask for advice](world-stream.md). The
command writes a run proof. The advice cannot play another step.

### Try a different League timing

A Crystal campaign creates a separate branch and can play for a long
time. The following example selects two small waits from a practice
run. It requests the Hall of Fame stop. A failed attempt can leave
earlier checkpoints on its branch.

```sh
parent=$(./target/release/brutemon prepare --rom "crystal.gbc" --sessions "sessions")
./target/release/brutemon campaign --session "$parent" --new --starter chikorita --until C25 --budget 10000000 --road-wait 1 --league-wait 7 --league-pp standard
```

For Totodile, set `--starter totodile --road-wait 4 --league-wait 30 --league-pp mixed`
in place of Chikorita's starter and timing choices. For Cyndaquil, use
`--starter cyndaquil --league-pp coverage` and leave both waits out.
These are three practiced lines. Other saves and different choices can lose.

Use the [practice timings and verification steps](development.md#three-starters-at-the-hall-of-fame)
to interpret the result. The branch has its own game and saves. Check
the reported milestones and saved revision before exporting.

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

Start a separate game and [get Poke Balls on Route 29](development.md#sealed-wild-keep).
Run the hunt only after the route succeeds.

```sh
wild=$(./target/release/brutemon prepare --rom "crystal.gbc" --sessions "sessions")
./target/release/brutemon reach --session "$wild" --until poke-balls
./target/release/brutemon hunt --session "$wild" --map ROUTE_29 --target shiny --frames 2000000 --workers 8 --catch
```

A catch is not guaranteed. After the report confirms a sealed catch,
run `./target/release/brutemon export --session "$wild"`.

For GB Operator backups, see the [cartridge reader guide](development.md#gb-operator-cartridge-reader).
Use `./target/release/brutemon --help` for every command.
