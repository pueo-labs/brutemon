# Editions, languages and modern engines

The long-term goal is every official version of the first three generations, with full English and Japanese support. Include releases in other languages in the inventory. Keep the first eleven titles and twelve English builds as a starting milestone. Japanese Green is a separate edition. A player should eventually be able to use a Japanese interface with an English cartridge or an English interface with a Japanese cartridge.

## Try it now

Run `brutemon guide --game crystal-en-1.1 --goal campaign --language ja` for a Japanese support summary. Try `brutemon guide --game green-ja --language ja` for an unverified edition. Unsupported requests exit 1. A known family never opens a session. `--rom` consults only exact build identities. The local agent's `guide` accepts `language` with `en` or `ja`. See the [Japanese walkthrough](guide-ja.md).

| Family | Japanese guide IDs | Qualification focus |
| --- | --- | --- |
| Kanto originals | `red-ja`, `green-ja`, `blue-ja`, `yellow-ja` | Distinct Red, Green, Blue and Pikachu releases. Check text boundaries, storage, names, trades and partner behavior. |
| Johto | `gold-ja`, `silver-ja`, `crystal-ja` | Check real-time clock, save banks, day care, gifts, event dependencies and unavailable services per release. |
| Hoenn | `ruby-ja`, `sapphire-ja`, `emerald-ja` | Check flash slot selection, names, clock, battle text, move learning and link eligibility. |
| Kanto remakes | `firered-ja`, `leafgreen-ja` | Verify languages and revisions separately for original and modern releases. Verify return to play after export. |

The IDs above are edition queries only. They carry no digest, playable adapter or entitlement to reuse English tables. See the [official Japanese release list](https://www.pokemon.co.jp/ex/VCAMAP/game/) and [Gold and Silver](https://www.pokemon.co.jp/ex/VCKG/0818_01/). Today's [game matrix](capabilities.md) remains the authority for actual play.

## Shared work before expansion

1. **Inventory.** Record title, distribution, market, game language, revision, platform, content digest, parent release, runtime and patch set separately. Track confirmed duplicates as aliases only if bytes and behavior agree. Include cartridges, [Virtual Console](https://www.pokemon.co.jp/ex/VCAMAP/game/), [Switch builds](https://github.com/pret/pokefirered#readme) and other official reissues. Mark unavailable inputs explicitly. Never infer legal access or compatibility from a filename. Do not implement package extraction or access bypasses.
2. **Read safely.** Validate the exact engine, save variant, clock, slot ordering, redundant copies and text codec on a private copy. Cover full-width and half-width kana, small kana, voicing marks, punctuation, termination, maximum encoded lengths and malformed data. Preserve original bytes. Unsupported glyphs and incomplete prompts stop dependent actions. Check an adjacent version and language as negative controls.
3. **Play and return.** Apply the [promotion checks](coverage-plan.md#promotion-checks-for-each-additional-build). For each build verify manual control, takeover, cold boot, a saved change, recovery, replay, story, training and hunts independently. Link support needs a tested pair of releases, languages, save layouts and transports. Never auto-convert a save across editions. Include both directions, negative pairs and disconnects before offering trades.
4. **Localize the app.** Keep stable command names, IDs, state codes and receipt formats. Translate the library, controls, accessibility descriptions, advice, failures, prompts, help, screenshots and onboarding. Review short strings in context with a fluent reader. Compare narrow windows, scaling, fonts, IME composition and keyboard focus. Check that language changes never modify goals, branch history or proof. Test a bilingual handoff while an external session changes.
5. **Track parity.** For every combination record the last tested commit, evidence type, supported operations, first failure and next test. Publish missing coverage. A campaign requires continuous evidence from first control to credits on that build. A completed English run cannot qualify Japanese text, timing or saves.

## Modern recompilations and recreations

Plan [Gen1Recomp](gen1recomp.md) alongside official rereleases with separate evidence. The [v0.4.34 importer](https://github.com/bryanthaboi/gen1recomp/blob/v0.4.34/README.md) lists English revisions and describes the five GBA games as beta. Do not infer Japanese support. Track versions of the external engine and local control interface separately from source game identity.

Start with an optional read-only view of a recorded path. On disagreement, disconnect or lag, preserve the original worker and drop the view. Treat independent play as a different runtime. Verify its launch, inputs, timing, RNG, save format, cold boot and proof separately. A converted save requires a separate copy and successful reopen in the exact destination runtime. Keep hunt statistics separate. Review distribution terms and dependencies before adding any integration. No external engine is bundled or launched today.
