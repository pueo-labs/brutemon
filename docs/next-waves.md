# Twenty delivery waves

Work through these in order within the [roadmap gates](../ROADMAP.md#delivery-waves).
A passed fixture qualifies only its named behavior. Keep the stable engine and
manual play available while testing a new provider or adapter. Repeat the
failure, privacy and documentation checks before publishing each group.

| Wave | Player or agent outcome | Acceptance test and current boundary |
| --- | --- | --- |
| 1 | Choose a look from the couch | Enter Appearance, drill into Colors and back out one level at a time. Exercise pointer and directional navigation. Hardware certification remains open. |
| 2 | Keep the same colors across styles | Change 16-bit, 8-bit and Modern independently of the palette. Check the title, library, game, replay and plots. Check readability at handheld scale. |
| 3 | Keep a personal palette | Reject malformed RGB and low contrast. Switch slots, restart, reset the look and verify the other slots. Check old preferences. |
| 4 | Use a controller from launch through handback | Qualify NES, SNES, Xbox, DualSense, Deck and Steam layouts separately. Test reconnect, held confirm, focus loss, two-button controls and keyboard fallback. Text entry still needs a keyboard equivalent. |
| 5 | Follow a hunt at a glance | Compare the counter and last observation with worker events. Test stalled workers, cancellation during a match and preserved results. Check achievements beside an empty and a long history. |
| 6 | Refresh the tour | Inspect the synthetic gallery and small-screen captures. Fail publication on unknown pixels, a path or a real save. Update instructions when labels change. |
| 7 | Ask which games can do a task | Compare CLI and MCP catalog rows in both languages. Adapter, identification only and unverified edition must remain distinct. Try an invalid goal and a file argument. |
| 8 | Understand a saved team | Compare deficits, eggs, changed slots and historical completion. Test blank and imported parties across the six adapters. A matching species never proves individual continuity. |
| 9 | Resume safely after a friend plays | Verify every receipt token. Reject replay against a changed save and retry without duplication. The private tests cover a Yellow battle and first-save handbacks through LeafGreen. Test the desktop history return after a CLI pause. Preview a change, play, then refuse the stale proposal. |
| 10 | Survive interruption | Private tests exercise abrupt worker loss between commands on Yellow and LeafGreen. The Unix power-cut model covers six goal changes, including lost replies and repeated retries. Check physical storage and non-Unix semantics separately. Verify the previous save, journal and keep, writer exclusion and a readable recovery choice. Review path confinement and logs. |
| 11 | Steer an active job | Single-worker starter allowances reserve batches before launch. Extend to desktop jobs and persist owner, purpose and stop conditions. Interrupt live play, drain delayed responses, veto stale proposals and restore manual control. A saved goal alone cannot drive play. |
| 12 | Compare local decision providers | The offline ranker checks option order and calibration. Compare the same held-out options with typed choice and a local language model. Shuffle options, remove evidence and disconnect the service. Record calibration, latency and fallback with zero cloud calls. |
| 13 | Reuse one skill contract | Require known scene, eligible roster, legal choices, checkpoints and verified effects. Try caps, lost partners, unread storage and interrupted trades on GB and GBA. |
| 14 | Keep a reproducible run | Charge failed branches and replay from a known ancestor. Test altered inputs and interruption. Review capture privacy, local plugin access and agent permissions before adding new transports. |
| 15 | Take the controller in Crystal | Replay 20 private moments, compare displayed frame, checkpoint and save, then prove independent manual input. Test a stale prompt and a failed recovery. |
| 16 | Finish Crystal reliably | Connect C1 through C25, badges, League, credits and cold boot using the roadmap thresholds. Check alternate teams, healing budgets, and the postgame separately. |
| 17 | Extend Red, Blue and Yellow | Qualify Route 1, rival, first badge, blackout and League independently. Check Yellow follower state and preserve both parties through handback. |
| 18 | Extend LeafGreen and Emerald | Verify live blocks and shoulder input on both games. Qualify healing, battle menus, badge routes and cold boot independently before expanding to the League. |
| 19 | Admit Gold, Silver, FireRed, Ruby, Sapphire and the next LeafGreen revision | Follow the [edition plan](editions.md). Require independent clock or flash recovery, save import, party, storage and battle evidence for every revision. Repeat for Japanese builds and modern engines. |
| 20 | Prove collection and challenge claims | Verify reachable shiny targets, trade-back and a solo challenge against legal replay. Run the final bug hunt, independent security review, bilingual instructions, platform matrix and gallery checks. |

For each run keep exact revision, platform, command, result, exclusion reason
and next failing step locally. Publish only aggregate results and reviewed
synthetic scenes. Track edition, language and engine separately.
