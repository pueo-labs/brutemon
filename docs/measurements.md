# Real-ROM measurements (#142, #143, #144)

Recorded on 2026-12-25 on Linux against a user-supplied English Crystal 1.1 ROM (SHA-256 verified) with the built native mGBA bridge (`--release`, `--no-default-features`). No ROMs, saves, or game frames are stored in this repository.

## 1. Branch checkpoint adoption (#142)

Implemented `Session::adopt_checkpoint(&self, branch, checkpoint_id, engine)` in `src/session.rs` so a parent run session adopts a verified checkpoint created in a direct child branch without changing the protocol version.

Checks enforced before writing the adopted checkpoint into the parent session:
- No pending recovery notice on the parent session.
- Branch directory and `game.gb` / `checkpoints/` contain no symlinks and are not the parent session itself.
- Branch manifest has a supported schema, matches the parent game and `rom_sha256`, and records `parent.session_id == self.manifest.session_id`.
- Branch `game.gb` bytes match the parent `game.gb` SHA-256.
- Parent checkpoint exists in the parent session for `engine` and its `save_sha256` matches the branch manifest. Revision-based branches are refused.
- Branch checkpoint passes `checkpoint::load` (id, session, ROM, engine build, file hashes, sizes, state header).
- Branch checkpoint has `save_revision == 0` (no in-game save occurred inside the branch).
- Parent session has not moved past `parent_checkpoint.receipt.save_revision` with a newer in-game save (`moved_past`).

The adopted copy records `save_revision: parent_checkpoint.receipt.save_revision` and `origin: Some(Origin { session_id: branch_session_id, checkpoint: branch_checkpoint_id })`.

Real-ROM evidence (`tests/native_adoption.rs::adopted_branch_checkpoints_replay_from_power_on_20_of_20`):
- Command: `cargo test --release --locked --no-default-features --test native_adoption -- --ignored --nocapture`
- Result: **20 of 20 runs passed, 60 of 60 joints matched byte for byte** (`state.bin` and `save.sav`) when replayed from power-on in fresh blank-cartridge workers.
- Frame range: `72,665` to `185,432` frames (all three starters: Cyndaquil, Totodile, Chikorita).
- Replay IPC chunk cap: `600` frames per request to stay below the 5-second worker watchdog under heavy shared CPU load.
- Wall time: `647.83 s` (3 concurrent run threads, 1 worker process per piece, 3 distinct worker PIDs per run).

Caveats: single Linux machine, single engine build, no in-game saves inside the pieces (by design for #142).

## 2. Bugsy 96-copy divergence (#143)

Measured 96 copies starting from one healed checkpoint inside `AZALEA_GYM` (before Bugsy, reached from a blank cartridge with default road settings), with fixed waits `0..96` frames written down before play.

Command: `cargo test --release --locked --no-default-features --test native_measurements bugsy_96_copies_divergence -- --ignored --nocapture`

Results (`Cyndaquil`, lead Lv 19, 55 HP at checkpoint frame `280,237`, `4` workers, `282.5 s` wall time):
- Copies played: `96`
- Distinct by `(HP story, frame length)`: **`96 / 96`**
- Distinct by HP story alone: **`96 / 96`**
- Distinct by frame length alone: `69 / 96`
- Outcome: `96` wins, `0` losses
- Winning HP left (min / median / max): `36 / 58 / 61`
- Game time in gym (min / median / max, at `59.7275` Hz): `256.3 s / 272.9 s / 375.4 s`

Note: Bugsy on a Lv 19 Quilava is longer than Falkner and produced `96 / 96` distinct battles even by HP story alone (whereas Falkner on a Lv 14 Quilava previously gave `92 / 96` by HP story and `96 / 96` by `(HP story, frame length)`). This run tested one starter and one checkpoint on one Linux machine. Chikorita/Totodile gym divergence and LeafGreen/Emerald RNG behavior remain separate measurements.

## 3. Crystal starter 256 x 256 arrival and wait split (#144)

Measured `256` bedroom arrivals (`0..256` idle frames in `PLAYERS_HOUSE_2F`) crossed with `256` pre-roll waits (`0..256` idle frames after `search::approach_roll`) for `65,536` total `Cyndaquil` starters from a blank cartridge.

Command: `cargo test --release --locked --no-default-features --test native_measurements crystal_starter_256x256_arrival_wait_split -- --ignored --nocapture`

Results (`6` workers, `553.5 s` wall time, `0` worker respawns):

| Split | Total tries | Distinct DVs | Fair-dice expected | Equal pairs | Expected pairs | Max total wait |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `64 x 64` subset | `4,096` | **`3,969`** | `3,970.7` | `127` | `128.0` | `126` frames (`2.11 s`) |
| `256 x 256` full | `65,536` | **`41,157`** | `41,426.8` | `33,414` | `32,767.5` | `510` frames (`8.54 s`) |

Additional `256 x 256` observations:
- Ratio of distinct spreads to fair-dice expectation: `41,157 / 41,426.8 = 99.35%`.
- Shinies observed: `9` (fair-dice expectation for `65,536` draws at `1/8,192` is `8.0`).
- Perfect shinies (`15/10/10/10`) observed: `2` (fair-dice expectation at `1/65,536` is `1.0`).
- The `64 x 64` subset reproduced `3,969` distinct spreads and `127` equal pairs (passing the `>= 3,770` bar in #144).

Caveats: one starter (`Cyndaquil`), one starting save (blank cartridge), one Linux machine. Wiring multi-arrival scheduling directly into `pokebrute starter-search` remains separate work.

## 4. Azalea Bugsy paired arenas (#149)

Added `azalea_bugsy_paired_arena` (`Cyndaquil`) and `azalea_bugsy_chikorita_paired_arena` (`Chikorita`) to `tests/native_arena.rs`, staging one full-HP checkpoint right beside Bugsy at `(5, 7)` inside `AZALEA_GYM` (past any intercepting gym trainers, healed if hurt) from a blank cartridge, then playing `36` fixed waits (stride `19`) per policy (`LEGACY` vs `DAMAGE_ONLY` vs `SMOKESCREEN`) with exact PP-drop move counting.

Commands (`--release`, `--no-default-features`, `4` workers):
- `cargo test --release --locked --no-default-features --test native_arena azalea_bugsy_paired_arena -- --ignored --nocapture`
- `cargo test --release --locked --no-default-features --test native_arena azalea_bugsy_chikorita_paired_arena -- --ignored --nocapture`

Results (`Cyndaquil`, checkpoint frame `291,795`, `99.87 s` wall time; lead Quilava Lv 19 HP `55/55` Atk `32` Def `33` Spd `40` SpA `37` SpD `31`, moves `[33, 43, 108, 52]`; foe Scyther Lv 16 HP `50/50` Atk `43` Def `33` Spd `41` SpA `25` SpD `33`):

| Policy | Wins | HP left (min / med / max) | Avg frames | Max Scyther Smokescreen | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | --- |
| `legacy_type_only` | `36/36 (100.0%)` | `41 / 51 / 58` | `5,674` | `0` | Ember (`52`): `142` |
| `expected_damage` | `36/36 (100.0%)` | `41 / 51 / 58` | `5,674` | `0` | Ember (`52`): `142` |
| `expected_damage_smokescreen_2` | `36/36 (100.0%)` | `41 / 51 / 58` | `5,674` | `0` | Ember (`52`): `142` |

Paired comparison: `both_win=36, other_only=0, base_only=0, both_lose=0` across all three pairs. Against Bugsy with Lv 19 Quilava, 2x-effective Ember already dominates under `legacy_type_only`, so all three policies play identically.

Results (`Chikorita`, checkpoint frame `452,319`, `139.51 s` wall time; lead Bayleef Lv 24 HP `71/71` Atk `42` Def `53` Spd `41` SpA `42` SpD `51`, moves `[33, 45, 75, 115]`; foe Scyther Lv 16 HP `50/50` Atk `43` Def `33` Spd `41` SpA `25` SpD `33`):

| Policy | Wins | HP left (min / med / max) | Avg frames | Max Scyther Smokescreen | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | --- |
| `legacy_type_only` | `7/36 (19.4%)` | `6 / 14 / 47` | `7,400` | `0` | Tackle (`33`): `231`, Razor Leaf (`75`): `65` |
| `expected_damage` | `4/36 (11.1%)` | `7 / 10 / 21` | `7,485` | `0` | Tackle (`33`): `204`, Razor Leaf (`75`): `85` |
| `expected_damage_smokescreen_2` | `4/36 (11.1%)` | `7 / 10 / 21` | `7,485` | `0` | Tackle (`33`): `204`, Razor Leaf (`75`): `85` |

Paired comparison (`expected_damage` and `expected_damage_smokescreen_2` vs `legacy_type_only`): `both_win=2, other_only=2, base_only=5, both_lose=27`. Bayleef has no Smokescreen, so `expected_damage` and `expected_damage_smokescreen_2` are identical (`both_win=4, both_lose=32`). `expected_damage` chose Razor Leaf more often (`85` vs `65`) against Bug/Poison Metapod and Kakuna where Special vs lower SpDef favors Razor Leaf over Tackle; at `n=36`, the `7/36` vs `4/36` gap is small and within sampling noise, and neither policy uses Reflect (`115`).

Caveats: one Linux machine, `n=36` fixed waits per policy.

Results (`Totodile`, checkpoint frame `365,001`, `145.43 s` wall time; lead Croconaw Lv 23 HP `70/70` Atk `49` Def `52` Spd `39` SpA `38` SpD `40`, moves `[10, 43, 99, 55]` with Scratch at `0` PP; foe Scyther Lv 16 HP `50/50` Atk `43` Def `33` Spd `41` SpA `25` SpD `33`):

| Policy | Wins | HP left (min / med / max) | Avg frames | Max Scyther Smokescreen | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | --- |
| `legacy_type_only` | `35/36 (97.2%)` | `5 / 40 / 59` | `7,727` | `0` | Water Gun (`55`): `268` |
| `expected_damage` | `35/36 (97.2%)` | `5 / 40 / 59` | `7,727` | `0` | Water Gun (`55`): `268` |
| `expected_damage_smokescreen_2` | `35/36 (97.2%)` | `5 / 40 / 59` | `7,727` | `0` | Water Gun (`55`): `268` |

Paired comparison: `both_win=35, other_only=0, base_only=0, both_lose=1` across all three pairs. With Scratch out of PP and STAB Water Gun available, all three policies play identically.

Results (`Chikorita` + Azalea Mart Potions, `azalea_bugsy_chikorita_potions_paired_arena`, checkpoint frame `378,425`, `182.84 s` wall time; `WorldGraph` routed `AZALEA_TOWN (21, 5) -> AZALEA_MART (3, 7)` and `care::shop_at_mart` bought `4` Potions for `1,200` yen, raising stock `1 -> 5` with `money_after=3,913` and zero shortfall; an intercepting gym trainer chipped Bayleef to Lv 22 HP `21/66` before Bugsy; foe Scyther Lv 16 HP `50/50`):

| Policy | Wins | HP left (min / med / max) | Avg frames | Potions used | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | --- |
| `legacy_type_only` | `0/36 (0.0%)` | `none` | `4,134` | `0` | Tackle (`33`): `63`, Razor Leaf (`75`): `70` |
| `expected_damage_smokescreen_2` | `0/36 (0.0%)` | `none` | `4,314` | `0` | Tackle (`33`): `37`, Razor Leaf (`75`): `96` |
| `with_heals` | `0/36 (0.0%)` | `none` | `6,971` | `56` | Tackle (`33`): `72`, Razor Leaf (`75`): `108` |

Paired comparison: `both_lose=36` across all three pairs. Live Potion shopping and in-battle Potion usage both worked (`56` Potions consumed across `36` fights, `+2,657` frames survival and `+47` attacks vs `expected_damage_smokescreen_2`), but starting at `21/66` HP meant `+20` HP Potions could not overcome Scyther's damage ramp.

## 5. Real Crystal 1.1 decision-table pilot (#168)

Ran `tests/native_decision_table.rs::pilot_decision_table_scores_deterministically` (`4` parallel workers) from blank cartridges across all three starters, capturing one Azalea Town decision after `cleared_slowpoke_well` (`3` decisions total: `1` Open [`chikorita`], `2` Sealed [`cyndaquil`, `totodile`]), playing all `7` legal offered `skill::Skill` options across `12` fixed waits (`0, 17, 34, ..., 187`, `252` total playouts, `120,000`-frame cap per playout, kept outside playable recordings).

Command: `cargo test --release --locked --no-default-features --test native_decision_table -- --ignored --nocapture`

Result (`811.08 s` wall time, deterministic repeated scoring verified, JSON round-trip verified):
- Summary: `decisions=3`, `sealed=2`, `script_regret=29.16`, `random_regret=50.00`, `inert=0`

| Starter (split) | `opt=0` `story_to` | `opt=1` `beat_gym` (script) | `opt=2` `travel` | `opt=3` `travel` | `opt=4` `travel` | `opt=5` `save` | `opt=6` `hand_back` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `chikorita` (Open) | `0/12`, `2` losses, `119,999f` | `0/12`, `1` loss, `22,438f` | `12/12`, `0` losses, `1,028f` | `12/12`, `0` losses, `354f` | `12/12`, `0` losses, `550f` | `0/12`, `0` losses, `698f` | `0/12`, `0` losses, `0f` |
| `cyndaquil` (Sealed) | `4/12`, `1` loss, `104,419f` | `12/12`, `0` losses, `20,562f` | `12/12`, `0` losses, `1,017f` | `12/12`, `0` losses, `354f` | `12/12`, `0` losses, `522f` | `0/12`, `0` losses, `698f` | `0/12`, `0` losses, `0f` |
| `totodile` (Sealed) | `0/12`, `1` loss, `119,999f` | `5/12`, `1` loss, `21,913f` | `12/12`, `0` losses, `1,029f` | `12/12`, `0` losses, `354f` | `12/12`, `0` losses, `530f` | `0/12`, `0` losses, `698f` | `0/12`, `0` losses, `0f` |

Honest scope and methodological note:
- Sample size is **`3` decisions x `12` waits (`252` playouts)**, far below #168's `300`-decision / `30`-run / `100`-playout target (`200` sealed).
- `script_regret = 29.16` vs `random_regret = 50.00` confirms deterministic scoring and strict separation from random on this pilot, **but** scoring heterogeneous options by raw `SkillOutcome::Done` rewards short `travel` options (`12/12` in `354..1,029` frames) over `beat_gym` (`0/12` Chikorita, `5/12` Totodile, `12/12` Cyndaquil in `20,562..22,438` frames) and penalizes `save`/`hand_back` (`0/12`). The full 300-decision table must score every option against a common downstream milestone/horizon (for example, reaching `TmHeadbutt` cleanly without a blackout) rather than per-skill completion.

## 6. Common-horizon Crystal 1.1 decision-table pilot (#168)

Upgraded `src/eval.rs` (`HorizonScore`, `HorizonTrial`, `OptionOutcome::from_horizon`, `DecisionTable::require_common_horizon`) and `tests/native_decision_table.rs` so every legal option continues via the scripted road toward one shared downstream milestone (`hive_badge`) within one shared frame budget (`HORIZON_FRAMES = 60,000`). Efficiency score in basis points awards `8,000 + 2,000 * remaining / horizon` for clean milestone wins and `0` for failures.

Command (`--release`, `--no-default-features`, `4` workers):
`cargo test --release --locked --no-default-features --test native_decision_table -- --ignored --nocapture`

Result (`1,385.30 s` wall time, `require_common_horizon` verified, JSON round-trip verified, repeated scoring deterministic):
- `open=1`: `open_script_regret=7.68`, `open_random_regret=0.00` (seed `1` happened to pick `travel opt=2`, the only Chikorita option with `1/12` clean)
- `sealed=2`: **`script_regret=0.19`**, **`random_regret=30.20`** (`30.01`-point separation), `inert=0`

| Starter (split) | `opt=0` `story_to` | `opt=1` `beat_gym` (script) | `opt=2` `travel` | `opt=3` `travel` | `opt=4` `travel` | `opt=5` `save` | `opt=6` `hand_back` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `chikorita` (Open) | `0/12`, `80,228f`, `0` | `0/12`, `81,172f`, `0` | `1/12`, `78,836f`, `768` | `0/12`, `81,189f`, `0` | `0/12`, `87,903f`, `0` | `0/12`, `80,946f`, `0` | `0/12`, `78,368f`, `0` |
| `cyndaquil` (Sealed) | `12/12`, `19,413f`, `9,352` | `12/12`, `20,563f`, `9,314` | `12/12`, `21,860f`, `9,271` | `12/12`, `20,107f`, `9,329` | `12/12`, `19,742f`, `9,342` | `12/12`, `20,438f`, `9,318` | `12/12`, `20,888f`, `9,303` |
| `totodile` (Sealed) | `3/12`, `67,893f`, `2,311` | `11/12`, `28,887f`, `8,270` | `2/12`, `74,242f`, `1,546` | `4/12`, `62,647f`, `3,065` | `5/12`, `49,939f`, `3,856` | `4/12`, `67,139f`, `3,079` | `3/12`, `63,671f`, `2,309` |

Notes:
- Common-horizon scoring eliminated section 5's `travel` distortion (`totodile beat_gym` `11/12`, `8,270 bps` vs `travel` `2/12..5/12`, `1,546..3,856 bps`; `sealed script_regret` dropped from `29.16` to `0.19` while `random_regret` stayed `30.20`).
- Failing `chikorita` / `totodile` continuations checked `elapsed >= 60,000` at hop boundaries, so mean frames on failing options reflect overshoot up to `87,903` frames; `reached_milestone_clean` strictly required `elapsed <= 60,000` and `0` blackouts.
- Sample size remains `3` decisions x `12` waits (`252` playouts), far below #168's `300`-decision / `30`-run / `100`-playout target (`200` sealed).

## 7. Worn Chikorita Ilex Forest 30-wait sweep (#183)

Ran `tests/native_arena.rs::worn_chikorita_ilex_30_waits` (`4` workers, ABI 7) from blank Crystal 1.1 cartridges with `Chikorita` across `30` distinct pre-run waits (`211` plus `0, 19, 38, ..., 532`).

Command: `cargo test --release --locked --no-default-features --test native_arena worn_chikorita_ilex_30_waits -- --ignored --nocapture`

Result (`1,691.71 s` wall time):
- `arrived=30`, `shiny_stops=0`, `errors=0` (zero stuck loops across all 30 waits)
- Frames (min / median / max): `460,716 / 643,005 / 978,870`
- Blackouts (min / median / max): `2 / 4 / 6`

## 8. Full-HP Chikorita + Azalea Mart Potions Bugsy arena (#163)

Updated `azalea_bugsy_chikorita_potions_paired_arena` to exit `AZALEA_GYM` after defeating any intercepting trainer, heal at `AZALEA_POKECENTER_1F`, and walk back beside Bugsy at full HP (`66/66`) with `5` Potions (`4` bought live at `AZALEA_MART` for `1,200` yen, `money_after=3,913`, zero shortfall), resolving section 4's `21/66` starting HP caveat.

Result (`frame 385,937`, `151.26 s` wall time, ABI 7; Lv 22 Bayleef HP `66/66` Atk `38` Def `48` Spd `38` SpA `39` SpD `46` vs Scyther Lv 16 HP `50/50`):

| Policy | Wins | HP left (min / med / max) | Avg frames | Potions used | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | --- |
| `legacy_type_only` | `0/36 (0.0%)` | `none` | `7,565` | `0` | Tackle (`33`): `233`, Razor Leaf (`75`): `65` |
| `expected_damage_smokescreen_2` | `2/36 (5.6%)` | `8 / 21 / 21` | `7,800` | `0` | Tackle (`33`): `189`, Razor Leaf (`75`): `106` |
| `with_heals` | `2/36 (5.6%)` | `8 / 21 / 21` | `7,850` | `3` | Tackle (`33`): `189`, Razor Leaf (`75`): `106` |

Paired comparison: `expected_damage_smokescreen_2` vs `legacy_type_only`: `both_win=0, other_only=2, base_only=0, both_lose=34`; `with_heals` vs `expected_damage_smokescreen_2`: `both_win=2, both_lose=34`. Because Bayleef (`Spd 38`) is slower than Scyther (`Spd 41`), `choose_heal_item` requires `healed_hp > threat * 2`, so `+20` HP Potions rarely qualify once Fury Cutter ramps to `>= 20` damage (explaining `potions_used=3` at full HP vs `56` when starting at `21/66`).

## 9. Goldenrod Whitney paired arena and tiered `choose_heal_item` fix (#163)

Added `goldenrod_whitney_paired_arena` to `tests/native_arena.rs`, running from a blank Crystal 1.1 cartridge via `egg::reach_day_care_with`, healing at `GOLDENROD_POKECENTER_1F`, buying `5` Super Potions + `2` Potions live at `GOLDENROD_DEPT_STORE_2F` (`spent=3,800`, `money_after=7,062`), clearing intercepting gym trainers, healing to full HP, and fighting Whitney from `(8, 4)` facing `UP` (`frame 402,071`; Lv 24 Quilava HP `68/68` Atk `41` Def `43` Spd `52` SpA `49` SpD `42`, moves `[33, 15, 29, 52]`; foe Miltank Lv 20 HP `68/68` Atk `40` Def `50` Spd `48` SpA `24` SpD `36`).

Initial run (`221.19 s`, first-match `choose_heal_item`) revealed that `with_heals` and `tactical` picked tiny `POTION (+20)` (`15` uses) before `SUPER POTION (+50)` (`6` uses) even when missing `50+` HP against Miltank. Updated `choose_heal_item` in `src/routine.rs` to rank qualifying heals by HP-fit tier with low waste (breaking ties by smallest nominal heal so Hyper/Max Potions and Full Restores stay conserved), and re-ran (`262.13 s`):

| Run / Policy | Wins | HP left (min / med / max) | Avg frames | Supers used | Potions used | Cures used | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | ---: | ---: | --- |
| `smokescreen_default` | `13/36 (36.1%)` | `6 / 24 / 51` | `5,503` | `0` | `0` | `0` | Headbutt (`29`): `69`, Ember (`52`): `117` |
| `with_cures` | `13/36 (36.1%)` | `6 / 24 / 51` | `5,503` | `0` | `0` | `0` | Headbutt (`29`): `69`, Ember (`52`): `117` |
| Before: `with_heals` / `tactical` | `11/36 (30.6%)` | `7 / 26 / 51` | `5,587` | `6` | `15` | `0` | Headbutt (`29`): `69`, Ember (`52`): `103` |
| After: `with_heals` / `tactical` | `12/36 (33.3%)` | `11 / 35 / 58` | `5,854` | `26` | `0` | `0` | Headbutt (`29`): `69`, Ember (`52`): `107` |

Paired comparisons (after fix): `with_cures` vs `smokescreen_default`: `both_win=13, both_lose=23`; `with_heals` and `tactical` vs `smokescreen_default`: `both_win=10, other_only=2, base_only=3, both_lose=21`. Tiered selection eliminated wasted Potions (`15 -> 0`), raised winning HP left (`7/26/51 -> 11/35/58`), and recovered `+1` win (`11/36 -> 12/36`). No status-cure items were stocked (`cures_used=0`), and `with_heals` still trails `DEFAULT` by `1` win at `n=36`, so `BattlePlan::DEFAULT` remains `BattlePlan::SMOKESCREEN`.

## 10. Two-point common-horizon Crystal 1.1 decision-table pilot (#168)

Expanded `tests/native_decision_table.rs` to capture two distinct real Episode 1 decision points per starter (`azalea-post-well` in `AZALEA_TOWN` with `7` options, and `azalea-gym-door` in `AZALEA_GYM` with `5` options; `6` decisions total: `2` Open [`chikorita`], `4` Sealed [`cyndaquil`, `totodile`]), scoring every option across `8` fixed waits (`0, 17, 34, ..., 119`; `288` total playouts) on shared downstream milestone `hive_badge` (`HORIZON_FRAMES = 60,000`).

Result (`1,728.66 s` wall time, ABI 7, `require_common_horizon` verified, JSON round-trip verified, repeated scoring deterministic):
- `open=2`: `open_script_regret=5.75`, `open_random_regret=0.00` (seed `1` picked `travel opt=2` on `azalea-post-well`, the only Chikorita option with `1/8` clean)
- `sealed=4`: **`script_regret=0.37`**, **`random_regret=22.59`** (`22.22`-point separation), `inert=0`

| Decision (split) | `opt=0` `story_to` | `opt=1` `beat_gym` (script) | `travel` options | `save` | `hand_back` |
| --- | --- | --- | --- | --- | --- |
| `azalea-post-well-chikorita` (Open) | `0/8`, `76,126f`, `0` | `0/8`, `77,373f`, `0` | `1/8` (`1,151`), `0/8` (`0`), `0/8` (`0`) | `0/8`, `76,905f`, `0` | `0/8`, `78,219f`, `0` |
| `azalea-post-well-cyndaquil` (Sealed) | `8/8`, `17,870f`, `9,404` | `8/8`, `20,548f`, `9,315` | `8/8` (`9,250`, `9,321`, `9,276`) | `8/8`, `20,766f`, `9,307` | `8/8`, `20,838f`, `9,305` |
| `azalea-post-well-totodile` (Sealed) | `2/8`, `64,954f`, `2,305` | `7/8`, `28,767f`, `7,890` | `2/8` (`2,319`), `2/8` (`2,309`), `3/8` (`3,479`) | `4/8`, `58,645f`, `4,618` | `2/8`, `60,536f`, `2,297` |
| `azalea-gym-door-chikorita` (Open) | `0/8`, `80,186f`, `0` | `0/8`, `78,723f`, `0` | `0/8` (`0`) | `0/8`, `76,713f`, `0` | `0/8`, `72,831f`, `0` |
| `azalea-gym-door-cyndaquil` (Sealed) | `8/8`, `17,649f`, `9,411` | `8/8`, `19,470f`, `9,351` | `8/8` (`9,350`) | `8/8`, `20,924f`, `9,302` | `8/8`, `19,395f`, `9,353` |
| `azalea-gym-door-totodile` (Sealed) | `4/8`, `58,112f`, `4,629` | `7/8`, `36,837f`, `7,926` | `3/8` (`3,434`) | `3/8`, `51,675f`, `3,469` | `2/8`, `63,562f`, `2,269` |

Honest caveat: sample size is `6` decisions (`2` distinct points x `3` starters) x `8` waits (`288` playouts), still far below #168's `300`-decision / `30`-run / `100`-playout target (`200` sealed).

## 11. Wave 6 real-ROM and stress-test summaries (2026-12-26)

Recorded on Linux (`--release`, `--no-default-features`, ABI `7`, protocol `8`) across PRs #234 (`4deef54`), #235 (`5f17a55`), #236 (`907baa5`), and #237 (`e0fa44b`). Sections 7-10 above record PR #238 (`abfc794`).

- **Wave 6E flash stress test (#234 / #159, `4deef54`):** deterministic 36,000-frame (10-minute @ 60 fps equivalent) synthetic 160x144 stress test with 6 s walking plus 10/15 Hz B/W and red strobe bursts and a simulated 1920x1080 middle-scanline blit: `blank_frames=0`, `dropped_frames * 100 < 36,000` (`< 1%`), `worst_reversals <= 3` (WCAG 2.3.1), `walking_modified_pixels=0`, and `limited_total > 0`. Caveat: synthetic frames and simulated blit, not live OBS capture.
- **Wave 6D live LeafGreen 1.0 overworld and wild battle (#235 / #172, #173, `5f17a55`):** `tests/native_leafgreen_play.rs` (`13.36 s` author / `8.77 s` independent review): booted past Quest Log recap to `(3, 3) (23, 6)`, learned `34` directed blocked edges, exited west to `(3, 22)` (`84` tall grass tiles), ended at `(87, 15)` after `10,912` frames, `667` snapshots, and `5` grass steps; `unique_sb1_ptrs=3`, `unique_sb2_ptrs=3`, `unique_keys=3`; entered wild species `19` Lv `10` battle (`battle_type_flags=4`, `battle_moves_chosen=1`, `936` battle frames, `returned_to_overworld=true`) gated solely on `CB2_BATTLE_MAIN`; observed `stale_flags_seen_outside_battle=true` with final `battle=None`, `in_overworld=true`, `control=true`. Zero memory writes, never reads `gRngValue`.
- **Wave 6C live Crystal 1.1 fan-out layer, matched-budget pair, and Odd Egg (#236 / #83, #145, #146, `907baa5`):**
  - `tests/native_fanout_live.rs::live_azalea_fanout_layer_mixed_slots_and_crash_resume` (`104.52 s` author / `84.42 s` independent review): `FANOUT_DOOR frame=284,811`, `12/12` passed, `healed=true`, `still=true`, `losses=0` (`4` Lv 20 `stats=2176`, `8` Lv 19 `stats=2074`, Togepi Egg skipped honestly), `resumed=true`, `kept=7`, `held=0`, `dropped=5`, `action=Advance`.
  - CLI smoke `pokebrute episode --until hive --fanout 4 --workers 2`: `passed_count=4`, `kept_count=4`, `held_count=0`, `action=advance`, `resumed=false`, `workers=2`, `301,585` frames, `0` losses.
  - `matched_budget_paired_comparison_whole_vs_door_tree` (`354.2 s`): `whole_runs=2 whole_clean=1 whole_frames=593,088` vs `tree_door_frames=284,811 tree_copies=17 tree_clean=17 tree_frames=575,499`, `winner=whole` (`losses=0 stats=2179 frames=286,437` vs `losses=0 stats=2176 frames=306,043`). Caveat: `n=1` equal-frame pair, not #184's 8-contest study.
  - `tests/native_odd_egg.rs` (`124.70 s` author / `194.14 s` independent review): `arrived_frame=363,847`, refused unsupported targets with `0` frames spent, `attempts=5`, `distinct=2`, hatched shiny species `238` `2/10/10/10` at `delay=4` (`odds="14 in 100. ..."`).
- **Wave 6A live Crystal 1.1 Episode 3 (#237 / #161, #162, #164, #166, `e0fa44b`):** `tests/native_episode3.rs` from blank cartridge with `Cyndaquil` (`155.12 s` author / `129.65 s` independent review): `ep2_done` (`GOLDENROD_FLOWER_SHOP`, Lv `28`), `C3` Sudowoodo defeated (`attempts=1`, `5,362` frames, `c3_sudowoodo_water`), `C4` Burned Tower rival + beasts + Eusine + ladder `(7, 15)`, `C5` `5` Kimono Girls + `HM03 Surf` (`surf_prompt_rules=[]` caveat: gentleman grants without a `Yes/No` prompt), `C6` Ecruteak Gym `29` pit tiles avoided (skipping Crystal 1.1 leftover `0x00` warp `8` at `(6, 7)`), `train_battles=0`, `morty_attempts=2`, `lead_level=33`, `C3=Done C4=Done C5=Done C6=Done`. Caveat: `Chikorita`/`Totodile` runs, Morty paired arena (`#163`), and Episode 4 remain follow-up work.

## 12. Ecruteak Morty paired arena (#163)

Added `ecruteak_morty_paired_arena` to `tests/native_arena.rs`, running from a blank Crystal 1.1 cartridge (`Cyndaquil`) through Episode 1, Episode 2 (`reach_plain_badge` + `fetch_squirtbottle`), and Episode 3 (`clear_sudowoodo`, `release_beasts`, `fetch_hm03_surf`), buying `5` Super Potions + `5` Awakenings + `3` Potions live at `ECRUTEAK_MART` `(4, 6)` (`spent=2,950`, `money_after=12,391`), and reaching Morty via `ecruteak::reach_morty_checkpoint` (`frame 621,319`, `pit_tiles_avoided=29`, `ECRUTEAK_GYM (5, 2)`).

Lead at checkpoint: `Quilava` Lv `32` HP `90/90` Atk `54` Def `57` Spd `69` SpA `66` SpD `Some(57)`, moves `[172, 15, 29, 52]` (Flame Wheel, Cut, Headbutt, Ember), PP `[14, 30, 15, 21]`. Foe ace: `Gengar` Lv `25` HP `69/69` Atk `42` Def `39` Spd `64` SpA `74` SpD `Some(46)`. Because Quilava had already replaced Smokescreen, `max_gengar_smoke=0` across all policies.

An initial run with a `30,000`-frame battle budget hit two timeouts and was not scored; the completed run below uses an `80,000`-frame budget with non-panicking error logging (`380.70 s` wall time, Linux `--release --no-default-features`, ABI `7`, protocol `8`, `36` fixed waits per policy, `stride 19`):

| Policy | Wins | HP left (min / med / max) | Avg frames | Supers used | Potions used | Cures used | Errors | Moves (PP drops) |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | --- |
| `smokescreen_default` | `29/36 (80.6%)` | `0 / 69 / 92` | `10,420` | `0` | `0` | `0` | `0` | Growl (`45`): `85`, Ember (`52`): `22`, Flame Wheel (`172`): `181`, Charm (`204`): `40` |
| `with_cures` | `36/36 (100.0%)` | `69 / 92 / 92` | `8,612` | `0` | `0` | `14` | `0` | Ember (`52`): `24`, Flame Wheel (`172`): `195` |
| `with_heals` | `33/36 (91.7%)` | `12 / 69 / 92` | `12,255` | `27` | `0` | `0` | `1` | Growl (`45`): `3`, Ember (`52`): `30`, Flame Wheel (`172`): `191` |
| `tactical` | `36/36 (100.0%)` | `69 / 92 / 92` | `8,612` | `0` | `0` | `14` | `0` | Ember (`52`): `24`, Flame Wheel (`172`): `195` |

Notes and paired comparisons:
- `with_cures` vs `smokescreen_default`: `both_win=29, other_only=7, base_only=0, both_lose=0` (`+19.4` percentage points).
- `with_heals` vs `smokescreen_default`: `both_win=29, other_only=4, base_only=0, both_lose=3` (`+11.1` percentage points); `wait=456` timed out (`Battle did not end within 80000 frames` at `80,014` frames), consistent with a sleep/Super Potion stall loop without cures.
- `tactical` vs `smokescreen_default`: `both_win=29, other_only=7, base_only=0, both_lose=0` (`+19.4` percentage points), identical to `with_cures` because curing sleep kept Quilava healthy enough that no heals or switches were needed.
- On `smokescreen_default`, Growl (`45`) and Charm (`204`) reflect backup party members entering after Quilava fainted (`hp_min=0`).

Honest caveat and promotion decision: `#163` requires `200` copies of Morty from one checkpoint at level `28` (`+15` percentage points). Because this measurement covers `36` copies at level `32` from live Episode 3 routing, `BattlePlan::DEFAULT` remains `BattlePlan::SMOKESCREEN` until a level-`28`, `200`-copy checkpoint test clears the bar.

## 13. Cyndaquil and Totodile 30-wait Ilex Forest sweeps (#183)

Refactored `worn_chikorita_ilex_30_waits` in `tests/native_arena.rs` into a shared `run_ilex_30_waits` helper and added `cyndaquil_ilex_30_waits` and `totodile_ilex_30_waits` (`30` fixed waits each, Linux `--release --no-default-features`, ABI `7`, protocol `8`), completing all three Crystal starters alongside `Chikorita` (section 7):

| Starter | Wall time | Arrived | Shiny stops | Errors | Frames (min / med / max) | Blackouts (min / med / max) |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| `Chikorita` (section 7) | `1,691.71 s` | `30` | `0` | `0` | `460,716 / 643,005 / 978,870` | `2 / 4 / 6` |
| `Cyndaquil` | `1,150.70 s` | `30` | `0` | `0` | `334,672 / 434,885 / 635,296` | `0 / 2 / 6` |
| `Totodile` | `1,165.87 s` | `29` | `1` | `0` | `382,931 / 466,482 / 612,216` | `1 / 2 / 3` |

Combined result: `90/90` clean terminations (`89` arrived at Ilex Forest, `1` legitimate wild-shiny safety stop on `Totodile`, `0` errors or stuck loops).

## 14. Falkner's door 96-copy divergence check (#143)

Added `falkner_96_copies_divergence` to `tests/native_measurements.rs` (`Cyndaquil` from a blank Crystal 1.1 cartridge stopped at `VIOLET_GYM` with `!has_zephyr`, `lead_level=14`, `lead_hp=42`, `frame=174,079`, `elapsed=31.2 s`), then branched `96` fixed waits (`0..96`) across `4` workers via `rod::fetch_old_rod_with` (Linux `--release --no-default-features`, ABI `7`, protocol `8`, `150.55 s` wall time):

- `distinct_story_and_length=96` (`96/96`)
- `distinct_story_only=96` (`96/96`)
- `distinct_length_only=83` (`83/96`)
- `wins=96 losses=0`
- `win_hp_left_min_med_max=9/28/38`
- `game_s_min_med_max=239.4/261.1/312.5`

Clears `#143`'s `>= 95 of 96` divergence bar on both HP story alone and `(HP story, frame length)`. Honest caveat: covers one starter (`Cyndaquil`) and one gym door (`VIOLET_GYM`); other starters and doors are not measured here.

## 15. Wave 7 real-ROM, CLI, and Gen 3 summaries (2026-12-26)

Recorded on Linux (`--release`, `--no-default-features`, ABI `7`, protocol `8`) across PRs #240 (`f93c048`), #241 (`d396c29`), #243 (`43b3900`), and #244 (`2f32fde`). Sections 12-14 above record PR #245 (`02c04a7`).

- **Wave 7E Library history, scaling, and takeover round-trip (#240 / #85, #155, #156, #158, #159, `f93c048`):** `34/34` display-unset desktop tests passed (`0.38 s`), covering full published save revision history (`SessionEntry`/`HistoryRow`, `Export saved progress` for active session), multi-episode `episode-story-log.json` markers, 1x/2x `upscale_rgba_integer`, accessible labels, and `ReplayOrigin` takeover -> sibling `takeover-branches` -> hand-back with zero parent mutations. Caveat: compositor 200% DPI scaling remains manual QA.
- **Wave 7C `pokebrute verify` schema-3 CLI and loopback model gate (#241 / #147, #169, #170, #171, `d396c29`):**
  - `tests/native_verify_cli.rs` (`160.11 s` author / `192.77 s` independent review): Crystal 1.1 `episode --until zephyr` (`172,975` frames) -> `verify` exit `0` (`2` milestones) -> flip `124,725` (`16 -> 32`) -> `verify` exit `1` naming `zephyr_badge@172975` -> malformed JSON and `schema_version: 99` exit `1`.
  - Loopback mock `DecisionTable` evaluation overhead (`evaluate_decision_table_loopback`): `sealed=20 baseline_us=431 total_wall_ms=6 p50_ms=0 p95_ms=0 max_ms=0`. Read-only localhost check observed Ollama on `127.0.0.1:11434` (`qwen3.6:27b`, `qwen3.6:35b`, `qwen3.6:35b-ctx65536`); no model was installed, loaded, or benchmarked.
- **Wave 7D live Emerald 1.0 overworld, wild battle, and Gen 3 16-wait checks (#243 / #174, #143, `43b3900`):** `tests/native_emerald_play.rs` (`35.57 s` author / `38.98 s` independent review; zero edits to `emerald_live.rs`):
  - `emerald_walks_grass_and_completes_one_wild_battle_live`: `(13, 6) (7, 4)` -> warp `(0, 5)` -> east `(0, 36) (71, 10)`, `behavior=Some(0)`, `2,866` frames, `85` snapshots, `11` grass steps, `stuck_edges_learned=0`, `unique_sb1_ptrs=4`, `unique_sb2_ptrs=4`, `unique_keys=4`, `battle_callback2=Some(0x0803_8421)`, `controller_funcs_seen` includes `0x0805_7589`/`0x0805_7bfd`, wild species `287` Lv `28` (`battle_type_flags=4`, `battle_moves_chosen=1`, `1,320` battle frames, `returned_to_overworld=true`), `stale_flags_seen_outside_battle=true`, end `battle=None in_overworld=true control=true`.
  - `gen3_16_wait_divergence_leafgreen_and_emerald`: LeafGreen `(3, 22) (87, 15)` `battles=16/16 distinct_pid=16/16 distinct_species_lv=5`; Emerald two fresh boots identical (`(13, 6) (7, 4)`, `party_len=1`, `588` frames, key `3123078967`) and `(0, 36) (71, 10)` `battles=16/16 distinct_pid=14/16 distinct_species_lv=7`.
- **Wave 7A live Crystal 1.1 Episode 4 (#244 / #161, #162, #164, #165, #166, `2f32fde`):** `tests/native_episode4.rs` from blank cartridge (`Cyndaquil`, `299.11 s` author / `225.34 s` independent review, `809,458` frames): `C1..C12=Done` (`6` badges), `got_hm04_strength=true`, `jasmine_asked_for_medicine=true`, `mart_spent=9,000` (`15` Great Balls), caught helper species `98` Lv `10` (`fish_casts=1`), `taught_surf_slot=Some(2)`, `taught_strength_slot=Some(2)`, `got_secretpotion=true` (`c9_cianwood_pharmacy_potion`), `boulder_pushes=3`, `storm_badge=true` (`chuck_attempts=2`), `got_hm02_fly=true`, `gave_secretpotion_to_jasmine=true` (`c12_jasmine_secretpotion`, `"AMPHY"` token fix), `mineral_badge=true` (`jasmine_attempts=1`), `lead_level=39`, `final_map=OLIVINE_GYM`. Caveat: `Chikorita`/`Totodile` runs and Episodes 5-11 remain follow-up work.

## 16. Ecruteak Morty 200-copy paired arena (#163)

Extended `tests/native_arena.rs` by factoring `run_morty_paired_arena` and adding `ecruteak_morty_200_paired_arena`, running `200` fixed waits per policy (`stride 19`, `0..=3781`, `4` workers, `80,000`-frame battle budget) from the same live `ecruteak::reach_morty_checkpoint` state as section 12 (`frame 621,319`, `pit_tiles_avoided=29`, `ECRUTEAK_GYM (5, 2)`, `ECRUTEAK_MART` shop `spent=2,950`, `supers=5`, `awakenings=5`, `potions=3`, `money_after=12,391`).

Lead at checkpoint: `Quilava` Lv `32` HP `90/90` Atk `54` Def `57` Spd `69` SpA `66` SpD `Some(57)`, moves `[172, 15, 29, 52]` (Flame Wheel, Cut, Headbutt, Ember), PP `[14, 30, 15, 21]`. Foe ace: `Gengar` Lv `25` HP `69/69` Atk `42` Def `39` Spd `64` SpA `74` SpD `Some(46)`. `max_gengar_smoke=0` across all policies.

Result (`1,052.57 s` wall time, Linux `--release --no-default-features`, ABI `7`, protocol `8`, `0` errors across `600` battles):

| Policy | Lead Lv | Wins | Errors | Survivor HP (min / med / max) | Avg frames | Supers used | Potions used | Cures used | Moves (PP drops) |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- |
| `smokescreen_default` | `32` | `166/200 (83.0%)` | `0` | `0 / 92 / 92` | `10,348` | `0` | `0` | `0` | Growl (`45`): `511`, Ember (`52`): `122`, Flame Wheel (`172`): `994`, Charm (`204`): `240` |
| `with_cures` | `32` | `200/200 (100.0%)` | `0` | `69 / 92 / 92` | `8,495` | `0` | `0` | `64` | Ember (`52`): `151`, Flame Wheel (`172`): `1,067` |
| `tactical` | `32` | `200/200 (100.0%)` | `0` | `69 / 92 / 92` | `8,495` | `0` | `0` | `64` | Ember (`52`): `151`, Flame Wheel (`172`): `1,067` |

Paired comparisons against `smokescreen_default`:
- `with_cures`: `both_win=166, other_only=34, base_only=0, both_lose=0` (`delta_pp=+17.0`).
- `tactical`: `both_win=166, other_only=34, base_only=0, both_lose=0` (`delta_pp=+17.0`), identical to `with_cures` because curing Hypnosis kept Quilava healthy enough that no heals or switches were needed.

Honest caveat and promotion decision: at `n=200`, `with_cures` and `tactical` clear `#163`'s `+15.0` percentage-point gain (`+17.0 pp`, `+34/-0`, `0` errors), but from the live Episode 3 earned lead level (`Lv 32`) rather than `#163`'s stated `Lv 28` checkpoint. `BattlePlan::DEFAULT` remains `BattlePlan::SMOKESCREEN` here (keeping the default conservative pending a `Lv 28` checkpoint check and noting `tactical` trailed `DEFAULT` by `1` win on Whitney in section 9, whereas `with_cures` showed zero regressions across measured arenas).

## 17. Multi-starter live Crystal 1.1 Episode 2 (#166)

Refactored `tests/native_episode2.rs` into `run_episode2_for` and added `totodile_wins_whitney_and_collects_squirtbottle` and `chikorita_wins_whitney_and_collects_squirtbottle` alongside `Cyndaquil` (`wins_whitney_plain_badge_and_collects_squirtbottle`), with zero edits to `src/goldenrod.rs` (Linux `--release --no-default-features`, ABI `7`, protocol `8`):

| Starter | Wall time | `DAY_CARE` frame / Lv | `C1` frame / Lv | `C2` frame / Lv | Shop spent | Train battles | Gym attempts | Readiness before gym |
| --- | ---: | --- | --- | --- | ---: | ---: | ---: | --- |
| `Totodile` | `177.93 s` | `503,567` / Lv `26` (`158.6 s`) | `542,097` / Lv `28` (`169.3 s`) | `569,375` / Lv `28` (`177.9 s`) | `2,400` | `0` | `1` | `ready=false` (`potions=3/5`; level `26/26`, HP `80/80`, balls `5/5`) |
| `Chikorita` | `441.63 s` | `854,251` / Lv `30` (`412.6 s`) | `891,941` / Lv `31` (`429.4 s`) | `925,821` / Lv `32` (`441.5 s`) | `2,400` | `0` | `1` | `ready=false` (`potions=3/5`; level `30/26`, HP `90/90`, balls `5/5`) |

Both runs fired all three prompt rules (`c1_whitney_second_talk`, `c2_floria_route_36`, `c2_flower_shop_squirtbottle`) and ended at `GOLDENROD_FLOWER_SHOP` with `eval_c1=Done` and `eval_c2=Done`. Note: both starters entered Whitney with `potions=3/5` (`ready=false` on the advisory readiness report) and still cleared Whitney on attempt `1`. Combined with `Cyndaquil`, all three Crystal starters have live Episode 2 coverage.

## 18. Wave 8 real-ROM, desktop, Ollama, and Gen 3 summaries (2026-12-26)

Recorded on Linux (`--release`, `--no-default-features` for ROM runs, ABI `7`, protocol `8`, observation schema `4`) across PRs #247 (`bf63bd6`), #248 (`0422fda`), #249 (`2f305e6`), and #251 (`f259456`). Sections 16-17 above record PR #250 (`5565507`).

- **Wave 8E `run-proof.json` v3 badge, Episode 1-4 markers, and keyboard walkthrough (#247 / #147, #155, #157, #158, #159, `bf63bd6`):** `32/32` display-unset desktop tests passed. Polls schema-3 `run-proof.json` outside the UI mutex (`State::note` preserves `proof_badge` across live observation updates), extends `story_marker_from_milestone` to Episode 4 (`C7`-`C12`, 2x4 grid), and adds `keyboard_only_walkthrough_start_tools_library_replay_and_hand_back`. Caveat: metadata-only summary badge pointing users to `pokebrute verify` (never replays inside the UI).
- **Wave 8D Gen 3 five-battle consecutive wild loops (#248 / #172, #173, #174, `0422fda`):** `10/10` unit tests; safe-Rust `choose_action_for_battle_safe` (`RUN` slot `3` on low-HP or all-0-PP wild battles; never flees trainers; never picks 0-PP slot):
  - Emerald 1.0 (`10.72 s` author / `16.84 s` independent review): `battles_completed=5` (`287`/`287`/`377`/`377`/`286`, Lv `28`/`28`/`28`/`28`/`26`, slot `[3]`), `frames_run=8,748`, `overworld_snapshots=162`, `grass_steps=40`, `unique_sb1_ptrs=9`, `unique_sb2_ptrs=9`, `unique_keys=12`, `battle_callbacks_seen=[0x0803_8421]`, `stale_flags_seen_outside_battle=true`, `returned_to_overworld=true`, `pp_zero_rejected=false`, `flee_attempts=0`.
  - LeafGreen 1.0 (`19.90 s` author / `36.22 s` independent review): `battles_completed=5` (`19`/`21`/`21`/`27`/`19`, Lv `10`/`8`/`10`/`6`/`10`, slot `[1]`, 2-turn battle #3 `[1, 1]`), `frames_run=16,188`, `overworld_snapshots=729`, `grass_steps=27`, `stuck_edges_learned=34`, `unique_sb1_ptrs=8`, `unique_sb2_ptrs=8`, `unique_keys=11`, XP `4074 -> 4463` (`+389`), HP `18 -> 15` (`min_lead_hp=15`), `stale_flags_seen_outside_battle=true`, `returned_to_overworld=true`, `pp_zero_rejected=false`, `flee_attempts=0`.
  - Honest caveat: low-HP and all-0-PP flee paths are unit-tested only (neither live fixture dropped below 25% HP; LeafGreen ended at `15/50` = 30%).
- **Wave 8C real local Ollama `qwen3.6` benchmark (#249 / #169, #170, #171, `2f305e6`):** Loopback `127.0.0.1:11434` with `think: false` and fail-closed `strip_think_blocks` (`tests/native_local_model.rs`, shared-host ~2.6 min caveat):
  - `qwen3.6:27b` (`17.04 GB` VRAM, `157.38 s`, `watchdog_errors=0`): default timeout without `think: false` `30,001 ms`; warm `3,047 ms`; 12-worker paired (`5` runs, `72,000` frames/phase) `mean_slowdown_pct=48.43%` (max `54.98%`), `p50_ms=13,681`, `p95_ms=15,373`, `within_2s_pct=0.0%`, `placement=BetweenBatchesOnly` (exceeds `#169`'s 10% cap by 4.8x). Sealed `DecisionTable` (section 10): at `2 s` cap `model_regret=0.37 == script_regret=0.37` vs `random_regret=22.59`, `accepted=0 illegal=0 late=4 within_2s_pct=0.0 p50_ms=2,046 p95_ms=2,048 verdict=ShowOnly`; at `15 s` cap `accepted=2 illegal=0 late=2 p50_ms=12,992 p95_ms=15,449 verdict=ShowOnly`.
  - `qwen3.6:35b` (`22.47 GB` VRAM): warm `1,301 ms`, run-0 `slowdown=42.84%` under unified-memory/VRAM pressure.
- **Wave 8A live Crystal 1.1 Episode 5 (#251 / #161, #162, #164, #165, #166, `f259456`):** `src/mahogany.rs` and `tests/native_episode5.rs` from blank Crystal 1.1 cartridge through `C1..C15` (**7 badges**):
  - `mahogany_gym_ice_solver_finds_route_from_rom`: `0.01 s`, `10` inputs (`[North, North, North, West, North, East, South, West, North, East]`).
  - `plays_episode5_from_lake_of_rage_through_glacier_badge`: `171.21 s` author / `180.52 s` independent review, `1,093,062` frames, `C1..C15=Done`; `C13` Red Gyarados (`Defeated attempts=1 frames=3,896`) + `lance_agreed_to_help=true` (`c13_lance_lake_of_rage_help`); `C14` `rocket_password_1=true`, `rocket_password_2=true`, `rocket_b3f_office_open=true`, `rocket_murkrow_password=true`, `rocket_b2f_door_open=true`, `cleared_rocket_hideout=true`, `got_hm06_whirlpool=true`, all 5 `c14_prompt_rules` fired; `C15` `ice_slides=11`, `pryce_attempts=1`, `glacier_badge=true`, `lead_level=Some(44)`, `final_map=Some("MAHOGANY_GYM")`.

## 19. Local advice and search checks on 2027-01-01

Linux, revision `fe2043480966`. These checks ran under variable build load.
Keep the operating policy unchanged pending paired repeats. See the
[search procedure](development.md#paired-starter-search-baseline) and
[local evaluators](development.md#local-decision-providers).

### Can a small panel of decisions change the default?

No. The private Crystal pilot has two open and four sealed decisions,
six lineages and eight waits. Its maximum possible improvement over the
script is 0.3725 points. The qualification margin is three points.

With the installed Ollama `qwen3.6:27b` model, all four cold requests
missed 15 seconds. Once loaded, all four still missed the two-second
limit. A separate warm pass with a 15-second limit received four legal
replies. Median latency was 10,432 ms. Mean score was 86.185 against
86.205 for the script. That difference on four decisions does not establish
a ranking. No model controlled play. No model downloads were needed.

### Does a small batch need twelve workers?

One run per configuration, fixed admission, best result without a game
save. The table uses elapsed search time in milliseconds. Each GB or GBC
run used 64 attempts and returned 64 distinct rolls. Every parallel
schedule reproduced the serial delays, outcomes and winner.

| Game | 1 worker | 2 | 4 | 8 | 12 |
| --- | --- | --- | --- | --- | --- |
| Yellow | 339 | 304 | 246 | 297 | 299 |
| Red | 328 | 279 | 245 | 307 | 276 |
| Blue | 333 | 335 | 313 | 265 | 273 |
| Crystal | 142 | 228 | 210 | 215 | 312 |

At this scale, startup and coordination can outweigh extra workers.
For Crystal, total command time including the route was 3,305 ms at one
worker and 3,662 ms at twelve. These numbers cannot establish a preferred
worker count for long jobs. Compare repeated starts, load, memory across
all processes and manual input latency before changing admission.

LeafGreen used twelve attempts per search. The parallel runs split trainer
ranges. The profiler replayed each range serially and matched its outcomes.
Do not compare these as the same twelve delays across worker counts.
One profiling process stopped during the final replay. The twelve-worker
case and serial control were rerun together. At twelve workers the search
took 16,342 ms and the coordinator alone reached a sampled 268,492 KiB.
That excludes the separate worker processes and the replay cost.

## 20. World observation and local coaching

On 2027-01-01, a Linux headless debug build played a blank English
Crystal 1.1 copy through the first five balls. The comparison used the
same starter and endpoint with no advisor, the CPU script and the local
Ollama `qwen3.6:35b` service. Every control reached Route 29 in 76,493
frames with the same recorded inputs, milestone memory and SRAM checks.
The script took 37 ms on this run. Its advice was to train. The episode
stopped where requested.

Four attempts with the installed model missed the two-second decision
deadline. Observed time until fallback was 2,053, 2,066, 2,148 and
2,128 ms, including host scheduling. The server was shared and load
varied. A separate warm-up request took 159.7 s, including 158.3 s
loading the model. Residency throughout the trials was unconfirmed.
These are observations of the fallback path under contention. They
cannot establish uncontended model latency or decision quality. Keep
the script as the default. No NanoJev weights were evaluated here.

The first model run delivered 37 snapshots, 384 deltas and a closing
record. The script run delivered 14 snapshots, 201 deltas and a closing
record. The game frames agree because sampling follows elapsed time
and workers can advance at different speeds. Never use the message
count as a gameplay budget. Repeat using the [live observation test
recipes](development.md#follow-the-live-world) and report active runtime,
cold load, host pressure, deferrals, advice quality and manual input
latency separately.

## 21. Crystal practice and fresh starts

On 2027-01-01 new Chikorita and Totodile games finished in one campaign
command apiece with settings selected in prior practice. Both repeated
their League battles and matched their published save bytes on a second
attempt from Indigo. See the [inputs, frame counts and build limits](development.md#replaying-the-practiced-choices-from-new-games).
Keep these two cases separate from both the earlier failures and the
60-attempt policy comparison. They use prior knowledge of the outcome.
