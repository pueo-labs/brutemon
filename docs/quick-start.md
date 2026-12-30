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
