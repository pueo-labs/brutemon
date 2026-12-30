# Moving from PokéBrute to Brutémon

Build the [current desktop](development.md#build-on-windows-macos-and-linux) and keep both executables together. Cargo builds `brutemon` and `pokebrute` from one entry point. On Windows each has a `.exe` extension. Either can run alone. Both print the current name, including in suggested commands. The older v0.7.0 source preview builds only `pokebrute`.

1. Finish running jobs and close the old app. Keep your previous build and a backup of your library.
2. Run `brutemon doctor` and check the reported sessions folder. If you normally pass `--sessions` to `play`, set `POKEBRUTE_SESSIONS` to that directory for this check. There is no file move or conversion.
3. Open `brutemon play` and check your library and appearance. A missing library is a reason to check paths before importing again.
4. For capture by window title, reselect **Brutémon Audience** in your recorder. The other windows are **Brutémon** and **Brutémon Replay**. Check the preview before going live.

Existing scripts can keep using `pokebrute`. To undo a launcher change, switch back to that executable in the same build. To return to an older version, close the app and use the matching older executable, bridge and a compatible library copy. Keep newer results separately. Older versions may lack newer features.

## Compatibility table

| Surface | What stays stable |
| --- | --- |
| Linux | Sessions under `$XDG_DATA_HOME/pokebrute/sessions` or `~/.local/share/pokebrute/sessions`. Preferences under `$XDG_CONFIG_HOME/pokebrute` or `~/.config/pokebrute`. The XDG application ID stays `pokebrute`. |
| Windows | Sessions and preferences under `%LOCALAPPDATA%\pokebrute`, with sessions in the `sessions` subfolder. |
| macOS | `~/Library/Application Support/PokéBrute` including the accent. Existing XDG session discovery still applies. |
| Automation | Keep `POKEBRUTE_SESSIONS`, the MCP server name, plugin and skill ID `pokebrute`. The bundled configuration uses the compatible executable. New clients can run `brutemon mcp`. |
| Native runtime | Keep `POKEBRUTE_BACKEND`, the platform library named for `pokebrute_runtime`, and the same search rules. The Rust package and crate remain `pokebrute`. |
| History | Save files, engine checkpoints, recordings, proofs, receipts and release IDs keep their original formats and identifiers. Verify with the matching lawfully obtained ROM and compatible runtime. |

For example, run `brutemon verify RECORDING --rom FILE --backend LIBRARY` on a prior recording. An incompatible runtime cannot establish a replay result. Never replace the original recording to resolve a mismatch.

## Existing Git checkouts

The same public repository now lives at [pueo-labs/brutemon](https://github.com/pueo-labs/brutemon).
Keep your checkout folder. For an upstream SSH clone, update the remote with
`git remote set-url origin git@github.com:pueo-labs/brutemon.git`.
For HTTPS use `git remote set-url origin https://github.com/pueo-labs/brutemon.git`.
If origin is a fork, update the upstream remote instead. Use the new
address for issue links and integrations. Keep the former repository
name unused to preserve [GitHub redirects](https://docs.github.com/en/repositories/creating-and-managing-repositories/renaming-a-repository).
Existing [releases](https://github.com/pueo-labs/brutemon/releases) retain their tags and original names.
