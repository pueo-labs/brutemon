# Editions, languages and modern engines

The long-term goal is every official version of the first three generations, with full English and Japanese support. Include releases in other languages in the inventory. Keep the first eleven titles and twelve English builds as a starting milestone. Japanese Green is a separate edition. A player should eventually be able to use a Japanese interface with an English cartridge or an English interface with a Japanese cartridge.

## Try it now

Use the same command with either summary language. A catalog lookup
reads no game files. To check your own image, replace `FILE` with the local
ROM path in the last example.

```sh
brutemon guide --game all --goal play --language ja --json
brutemon guide --game crystal-en-1.1 --goal campaign --language ja
brutemon guide --game gold-en --goal play --language ja --json
brutemon guide --game green-ja --language ja
brutemon guide --rom FILE --goal play --json
```

The comparison returns 24 rows. Read each row's `kind` and
`supported_goals`. The `play` goal requires a desktop build. A headless
build lists the same adapters with no matching goal for this query.
The comparison succeeds even when some rows have no
playable goals. A single unsupported request exits 1. The examples show
three different results.

| Query | Kind in the comparison | How to read the individual result |
| --- | --- | --- |
| `crystal-en-1.1` | `adapter` | The campaign command exists for this English build. A particular save may still need preparation. |
| `gold-en` | `identified_only` | Read `planned_build.qualification` for pending checks. A name lookup reports `catalog_only`. An exact ROM reports `exact_rom_match`. Neither grants control or save access. |
| `green-ja` | `unverified_edition` | The Japanese family ID lists related revisions. No Japanese revision is playable. |

For one entry, Japanese text is in `summary_ja`. In comparison results it
is in each row's `summary`. MCP `guide` accepts a catalog ID or `all`
and a `language` of `en` or `ja`. Exact ROM checks use the CLI.
See the [Japanese walkthrough](guide-ja.md) and
[private English save checks](coverage-plan.md#private-save-checks).

| Family | Japanese guide IDs | Qualification focus |
| --- | --- | --- |
| Kanto originals | `red-ja`, `green-ja`, `blue-ja`, `yellow-ja` | Distinct Red, Green, Blue and Pikachu releases. Check text boundaries, storage, names, trades and partner behavior. |
| Johto | `gold-ja`, `silver-ja`, `crystal-ja` | Check real-time clock, save banks, day care, gifts, event dependencies and unavailable services per release. |
| Hoenn | `ruby-ja`, `sapphire-ja`, `emerald-ja` | Check flash slot selection, names, clock, battle text, move learning and link eligibility. |
| Kanto remakes | `firered-ja`, `leafgreen-ja` | Verify languages and revisions separately for original and modern releases. Verify return to play after export. |

The IDs above are edition queries only. They carry no digest, playable adapter or entitlement to reuse English tables. See the [official Japanese release list](https://www.pokemon.co.jp/ex/VCAMAP/game/) and [Gold and Silver](https://www.pokemon.co.jp/ex/VCKG/0818_01/). Today's [game matrix](capabilities.md) remains the authority for actual play.

## Which revision do I have?

Use `guide --game all --json` to find each row's `reference_ids`. They
list related, unsupported cartridge revisions. The grouping grants none
of the row's commands. Look up an ID with the CLI or MCP `guide`. Only the
CLI can compare your own cartridge image.

```sh
brutemon guide --game crystal-ja-1.0 --language ja --json
brutemon guide --game crystal-en-au-1.0 --json
brutemon guide --rom FILE --json
```

For these 30 additional entries the result is always `supported: false`,
`reason: unsupported_revision`, no goals, no save access and no input
authority. The CLI exits 1. Read `reference_build` for the result.

| Field | Meaning |
| --- | --- |
| `identity: catalog_only` | A user or agent requested the ID. No file was checked. |
| `identity: exact_rom_match` | The whole file matched a published SHA-256. The app cannot infer cartridge ownership, authenticity, engine or save compatibility. |
| `trust: upstream_verified_sha256` | The upstream record marks the ROM verified and supplies a digest. This applies to 17 Japanese and seven English revisions. No local gameplay qualification follows. |
| `trust: unverified_reference` | Name lookup only. The app omits the digest. Files cannot select these entries. |
| `game_language`, `market`, `platform` | Cartridge catalog facts. Changing the display language leaves these unchanged. |
| `source`, `source_key` | Pinned database file and record key. The key identifies a source record, not a physical label read from your file. |

The six lookup-only IDs are `green-ja-1.0`, `yellow-ja-1.1`,
`silver-ja-1.0`, `ruby-ja-1.1`, `firered-ja-1.1` and
`leafgreen-ja-1.1`. A file with no approved digest match stays unknown,
even if its name or header resembles a listed revision.

### Provenance and limits

The [hardware database configuration](https://github.com/Gekkio/gb-hardware-db/blob/4932422e2348a0eb4799f0b05c1631844da649de/config/games.json)
at the 2026-08-29 commit supplies the cartridge identifiers, markets,
verification flags and hashes. Its [license manifest](https://github.com/Gekkio/gb-hardware-db/blob/4932422e2348a0eb4799f0b05c1631844da649de/REUSE.toml)
marks the configuration CC0. The selection uses basic facts from that
file only. All twelve existing English digests also occur in this snapshot.
For a maintenance check, look up each source key, check the release and
revision, and compare the full hash only where `rom_verified` is true.
[Japanese Crystal cartridge notes](https://gbhwdb.gekkio.fi/cartridges/CGB-BXTJ-0/gekkio-1.html)
also report the CGB-BXTJ-0 digest.

IDs use `1.0` for revision 0 and `1.1` for revision 1, and so on.
These numbers distinguish cartridge revisions within a release. They say
nothing about the order in which different games reached different markets.
For example, Japan saw [Red and Green in February 1996](https://www.pokemon.co.jp/ex/VCAMAP/game/).
[Japanese Blue](https://www.pokemon.co.jp/game/other/gb-blue/) first appeared
in October 1996 and reached general retail in 1999, after Pikachu in 1998.
Green is a separate edition. [Ruby and Sapphire](https://www.pokemon.co.jp/game/gba/rs/)
came out in Japan in 2002, followed by [FireRed and LeafGreen](https://www.pokemon.co.jp/game/gba/fl/)
in January 2004 and [Emerald](https://www.pokemon.co.jp/game/gba/emerald/) that September.

The market string follows the source, even when another project uses a
different label. The database calls CGB-BYTE-0 USA. The
[Crystal disassembly](https://github.com/pret/pokecrystal/blob/cd787f948bdf0d9b3ecf63912e98511fe5c96d66/README.md)
calls that same release UE. Australian Crystal has its own digest.
Some USA and Europe releases have identical bytes. No digest alone can
identify the physical distribution of such a copy.
[FireRed](https://github.com/pret/pokefirered/blob/ce6406d8c2eaf46d543c8a2606de0c3cb1951982/README.md)
and [Ruby and Sapphire](https://github.com/pret/pokeruby/blob/5784633ce4ef7ade1a7f2d2d0c288e3d5e6cdd7f/README.md)
supply additional release labels. Their SHA-1 references never select a
build here. Virtual Console, Switch and community engines require separate
identification and qualification.

## Shared work before expansion

1. **Inventory.** Record title, distribution, market, game language, revision, platform, content digest, parent release, runtime and patch set separately. Track confirmed duplicates as aliases only if bytes and behavior agree. Include cartridges, [Virtual Console](https://www.pokemon.co.jp/ex/VCAMAP/game/), [Switch builds](https://github.com/pret/pokefirered#readme) and other official reissues. Mark unavailable inputs explicitly. Never infer legal access or compatibility from a filename. Do not implement package extraction or access bypasses.
2. **Read safely.** Validate the exact engine, save variant, clock, slot ordering, redundant copies and text codec on a private copy. Cover full-width and half-width kana, small kana, voicing marks, punctuation, termination, maximum encoded lengths and malformed data. Preserve original bytes. Unsupported glyphs and incomplete prompts stop dependent actions. Check an adjacent version and language as negative controls.
3. **Play and return.** Apply the [promotion checks](coverage-plan.md#promotion-checks-for-each-additional-build). For each build verify manual control, takeover, cold boot, a saved change, recovery, replay, story, training and hunts independently. Link support needs a tested pair of releases, languages, save layouts and transports. Never auto-convert a save across editions. Include both directions, negative pairs and disconnects before offering trades.
4. **Localize the app.** Keep stable command names, IDs, state codes and receipt formats. Translate the library, controls, accessibility descriptions, advice, failures, prompts, help, screenshots and onboarding. Review short strings in context with a fluent reader. Compare narrow windows, scaling, fonts, IME composition and keyboard focus. Check that language changes never modify goals, branch history or proof. Test a bilingual handoff while an external session changes.
5. **Track parity.** For every combination record the last tested commit, evidence type, supported operations, first failure and next test. Publish missing coverage. A campaign requires continuous evidence from first control to credits on that build. A completed English run cannot qualify Japanese text, timing or saves.

## Modern recompilations and recreations

Plan [Gen1Recomp](gen1recomp.md) alongside official rereleases with separate evidence. The [v0.4.34 importer](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.34/README.md) lists English revisions and describes the five GBA games as beta. Do not infer Japanese support. Track versions of the external engine and local control interface separately from source game identity.

Start with an optional read-only view of a recorded path. On disagreement, disconnect or lag, preserve the original worker and drop the view. Treat independent play as a different runtime. Verify its launch, inputs, timing, RNG, save format, cold boot and proof separately. A converted save requires a separate copy and successful reopen in the exact destination runtime. Keep hunt statistics separate. Review distribution terms and dependencies before adding any integration. No external engine is bundled or launched today.
