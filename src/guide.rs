//! Read-only availability and evidence. No worker or input authority.
mod editions;
pub(crate) use editions::{LANGUAGES, history_ja, party_summary_ja, preview_ja};
mod receipts;
pub(crate) use receipts::{RECEIPTS, receipts};
mod revisions;
mod targets;
use pokebrute::{
    Result,
    game::{self, Game, methods},
    hunt,
    observation::TimeOfDay,
    preparation::Planner,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub(crate) fn catalog_ids() -> Vec<&'static str> {
    comparison_ids().chain(revisions::ids()).collect()
}

fn comparison_ids() -> impl Iterator<Item = &'static str> {
    Game::ALL
        .map(Game::id)
        .into_iter()
        .chain(targets::TARGETS.map(|t| t.id))
        .chain(editions::EDITIONS.map(|e| e.id))
}

/// Compact, offline capability comparison. A row lists command support only.
/// No need to open a file or construct per-event evidence to compare editions.
#[derive(Serialize)]
pub(crate) struct Comparison {
    schema_version: u8,
    source: &'static str,
    goal: Option<String>,
    authorizes_input: bool,
    rows: Vec<ComparisonRow>,
}

#[derive(Serialize)]
struct ComparisonRow {
    id: &'static str,
    kind: &'static str,
    reference_ids: Vec<&'static str>,
    supported_goals: Vec<&'static str>,
    summary: String,
}

pub(crate) fn compare(requested: Option<&str>, language: &str) -> Comparison {
    let rows = comparison_ids()
        .map(|id| {
            let game = Game::from_id(id);
            let supported_goals: Vec<_> = game
                .into_iter()
                .flat_map(|g| {
                    GOALS
                        .into_iter()
                        .filter(move |n| requested.is_none_or(|r| r == *n) && goal(g, n).supported)
                })
                .collect();
            let (kind, en, ja) = if game.is_some() {
                ("adapter", "adapter", "対応版")
            } else if targets::by_id(id).is_some() {
                ("identified_only", "identification only", "識別のみ")
            } else {
                ("unverified_edition", "unverified edition", "未検証の版")
            };
            let summary = if language == "ja" {
                let names = supported_goals
                    .iter()
                    .map(|n| editions::goal_label(n))
                    .collect::<Vec<_>>();
                format!(
                    "{ja} / {}",
                    if names.is_empty() {
                        "該当なし".into()
                    } else {
                        names.join("、")
                    }
                )
            } else {
                format!(
                    "{en} / {}",
                    if supported_goals.is_empty() {
                        "none".into()
                    } else {
                        supported_goals.join(", ")
                    }
                )
            };
            ComparisonRow {
                id,
                kind,
                reference_ids: revisions::grouped(id),
                supported_goals,
                summary,
            }
        })
        .collect();
    Comparison {
        schema_version: 1,
        source: "catalog_comparison",
        goal: requested.map(String::from),
        authorizes_input: false,
        rows,
    }
}

const MATRIX: &str = "https://github.com/pueo-labs/brutemon/blob/main/docs/capabilities.md";
pub(crate) const GOALS: [&str; 13] = [
    "play",
    "party-goal",
    "grind",
    "travel",
    "starter-search",
    "hunt",
    "odd-egg",
    "habitat",
    "route-checks",
    "campaign",
    "rotate-lead",
    "train-reserve",
    "export",
];

#[derive(Serialize)]
struct Goal {
    name: &'static str,
    supported: bool,
    detail: &'static str,
    next_step: String,
}

fn goal(game: Game, name: &'static str) -> Goal {
    let capability = |key| {
        game.capabilities()
            .into_iter()
            .find(|c| c.name == key)
            .expect("known capability")
    };
    let crystal = game == Game::Crystal;
    let (supported, detail, command) = match name {
        "play" if !cfg!(feature = "desktop") => {
            (false, "This executable has no desktop window.", "play")
        }
        "play" | "export" | "starter-search" => {
            let c = capability(if name == "starter-search" {
                "starter search"
            } else {
                name
            });
            (c.available, c.note, name)
        }
        "party-goal" => (
            true,
            "Track the whole saved party. Close play and read status first. This never starts training.",
            "party-goal",
        ),
        "grind" | "travel" => (
            matches!(game, Game::Red | Game::Blue | Game::Yellow),
            if name == "grind" {
                "Route 1 training for the lead only. Check the starting position and set a battle limit."
            } else {
                "One segment between Route 1, Viridian City and its Center. Check the starting position and set a time limit."
            },
            name,
        ),
        "hunt" => (
            hunt::admit(game, hunt::Method::WildGrass { map: "ROUTE_29" }).is_ok(),
            "Crystal grass, fishing, Headbutt or Odd Egg. Check each method's requirements.",
            "hunt",
        ),
        "odd-egg" => (
            hunt::admit(game, hunt::Method::OddEgg).is_ok(),
            "One unclaimed Odd Egg at the Crystal Day Care with room in the party.",
            "hunt",
        ),
        "habitat" => (
            crystal,
            "Crystal base encounters by time. Supply --rom FILE and --dex N.",
            "guide",
        ),
        "route-checks" => (
            matches!(game, Game::Crystal | Game::Red | Game::Blue),
            "Read edition-specific route evidence and rejected claims. No play or save checks.",
            "guide",
        ),
        "campaign" => (
            crystal,
            "Crystal checkpoints C1 through C25 on a copy. A win is not guaranteed.",
            "campaign",
        ),
        "train-reserve" => (
            crystal,
            "Train from the Indigo nurse on a copy. Set a level cap and shared frame budget.",
            "train-reserve",
        ),
        "rotate-lead" => (
            crystal,
            "Healed Crystal Indigo Center checkpoint, reserve slot and expected species.",
            "rotate-lead",
        ),
        _ => unreachable!("fixed goals"),
    };
    let next_step = if supported && name == "route-checks" {
        format!(
            "brutemon guide --game {} --goal route-checks --json",
            game.id()
        )
    } else if supported {
        format!("brutemon help {command}")
    } else if name == "play" && !cfg!(feature = "desktop") {
        "Rebuild with cargo build --locked --features desktop.".into()
    } else {
        format!(
            "Check available goals with brutemon guide --game {}",
            game.id()
        )
    };
    Goal {
        name,
        supported,
        detail,
        next_step,
    }
}

#[derive(Serialize)]
struct HabitatRow {
    time: TimeOfDay,
    map: &'static str,
    method: pokebrute::crystal_habitats::Method,
    base_level: u8,
    weight_percent: u8,
}

fn habitat(rom: &[u8], dex: u8, map: Option<&str>) -> Result<Vec<HabitatRow>> {
    let planner = Planner::from_rom(rom)?;
    let mut rows = Vec::new();
    for time in [TimeOfDay::Morning, TimeOfDay::Day, TimeOfDay::Night] {
        for e in planner
            .habitats()
            .encounters(time)
            .filter(|e| e.species == dex)
        {
            let location =
                methods::map_name(e.map.group, e.map.map_id).ok_or("Unknown habitat map")?;
            if map.is_none_or(|m| m == location) {
                rows.push(HabitatRow {
                    time,
                    map: location,
                    method: e.method,
                    base_level: e.level,
                    weight_percent: e.weight,
                });
            }
        }
    }
    Ok(rows)
}

// Pin the reviewed editions separately from the adapter registry. Adding a new
// build or changing an adapter hash requires a fresh review of these claims.
fn route_checks(game: Game, rom: Option<&[u8]>) -> Result<Value> {
    let reviewed = match game {
        Game::Red => "5ca7ba01642a3b27b0cc0b5349b52792795b62d3ed977e98a09390659af96b7b",
        Game::Blue => "2a951313c2640e8c2cb21f25d1db019ae6245d9c7121f754fa61afd7bee6452d",
        Game::Crystal => "fdcc3c8c43813cf8731fc037d2a6d191bac75439c34b24ba1c27526e6acdc8a2",
        _ => return Err("No route evidence reviewed for this build".into()),
    };
    if game.rom_sha256() != reviewed {
        return Err("Route evidence needs review for the new build".into());
    }
    let (edition, source, checks) = if game == Game::Crystal {
        let revision = "cd787f948bdf0d9b3ecf63912e98511fe5c96d66";
        let root = format!("https://github.com/pret/pokecrystal/blob/{revision}");
        (
            "Original English Crystal 1.1 (USA, Europe Rev A)".to_owned(),
            json!({"origin":"pret/pokecrystal","revision":revision}),
            json!([
                {
                    "id":"tuscany_pink_bow",
                    "map":"ROUTE_29",
                    "state":"documented",
                    "summary":"Tuscany appears on Route 29 on Tuesday if you have the Zephyr Badge. Her Pink Bow is a one-time gift and must fit in the bag.",
                    "requires":{"weekday":"Tuesday","badge":"Zephyr","gift_unclaimed":true,"can_receive_item":true},
                    "confidence":"Appearance and gift scripts agree. The current weekday, flags and bag are unread.",
                    "locators":[format!("{root}/maps/Route29.asm#L24-L36"),format!("{root}/maps/Route29.asm#L159-L177")]
                },
                {
                    "id":"virtual_console_celebi",
                    "state":"unavailable",
                    "summary":"The Nintendo 3DS Virtual Console postgame route to Celebi does not apply to this cartridge build. Finishing the League does not establish GS Ball availability.",
                    "requires":{"edition":"Nintendo 3DS Virtual Console"},
                    "confidence":"Wrong edition. The original Goldenrod script checks a separate GS Ball condition. No claim about other acquisition methods.",
                    "locators":[format!("{root}/maps/GoldenrodPokecenter1F.asm#L16-L66")],
                    "edition_source":{"origin":"Nintendo","locator":"Virtual Console edition, Celebi paragraph","url":"https://www.nintendo.com/en-gb/Games/Game-Boy-Color/Pokemon-Crystal-Version-266065.html"}
                }
            ]),
        )
    } else {
        let revision = "fb444ff0ae97dd6f020243b053e8ac42eb5878a5";
        let root = format!("https://github.com/pret/pokered/blob/{revision}");
        // Route1WildMons at bank 03:50df in both reviewed builds. Check
        // grass rate, ten level/species pairs and the water rate together.
        const DIGEST: &str = "29cf924389d7d9cf0eabd1638e6c04035c20e9cdc80b4e511b592fc33d8a2df0";
        if let Some(bytes) = rom {
            let table = bytes.get(0xd0df..0xd0f5).ok_or("Missing Route 1 table")?;
            if game::sha256(table) != DIGEST {
                return Err("Route 1 table disagrees with reviewed evidence".into());
            }
        }
        (
            format!("Original English {} (USA, Europe)", game.name()),
            json!({"origin":"pret/pokered","revision":revision}),
            json!([
                {
                    "id":"route_1_grass",
                    "map":"ROUTE_1",
                    "state":"documented",
                    "summary":"Route 1 grass has Pidgey at levels 2 through 5 and Rattata at levels 2 through 4. Slot presence gives no per-step or capture guarantee.",
                    "requires":{"terrain":"grass","ordinary_encounters":true},
                    "levels":{"Pidgey":[2,3,4,5],"Rattata":[2,3,4]},
                    "confidence":"Reviewed ordinary grass table. No catch or current access check.",
                    "table":{"symbol":"Route1WildMons","sha256":DIGEST,"checked_against_rom":rom.is_some()},
                    "locators":[format!("{root}/data/wild/maps/Route1.asm#L1-L16")]
                },
                {
                    "id":"bills_secret_garden",
                    "map":"ROUTE_25",
                    "state":"unverified",
                    "summary":"Bill's Secret Garden remains a rumor. Route 25 has a warp to Bill's house. No ordinary garden entrance was found in the reviewed map and script.",
                    "requires":null,
                    "confidence":"No supporting event found. This is limited to the reviewed ordinary route.",
                    "locators":[format!("{root}/data/maps/objects/Route25.asm#L16-L20"),format!("{root}/scripts/Route25.asm#L1-L40")]
                }
            ]),
        )
    };
    Ok(json!({
        "schema_version":1,
        "game_id":game.id(),
        "rom_sha256":reviewed,
        "edition":edition,
        "engine":"Original cartridge data only. No engine run or recompiled game coverage.",
        "source":source,
        "reviewed_on":if game == Game::Crystal { "2027-01-01" } else { "2026-12-29" },
        "week":(game == Game::Crystal).then(pokebrute::world_state::calendar::crystal_week),
        "checks":checks,
        "eligible_now":null,
        "authorizes_input":false,
        "receipt":null
    }))
}

const SCOPE: &str = "Command support only. Run brutemon doctor to check the installation.";
const UNKNOWN: &str = "Unknown build. Check the exact edition before preparing a session.";

#[derive(Serialize)]
pub(crate) struct Report<'a> {
    schema_version: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    reference_build: Option<revisions::Reference>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    reference_ids: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    planned_build: Option<targets::Target>,
    #[serde(skip_serializing_if = "Option::is_none")]
    edition: Option<editions::Edition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary_ja: Option<String>,
    campaign_next_check: Option<&'static str>,
    game_id: Option<&'static str>,
    source: &'static str,
    goal: Option<&'a str>,
    supported: bool,
    goals: Vec<Goal>,
    evidence: Value,
    scope: &'static str,
    matrix: &'static str,
    known_ids: [&'static str; Game::ALL.len()],
    reason: Option<&'static str>,
    next_step: Option<&'static str>,
}

pub(crate) fn catalog<'a>(
    id: &str,
    requested: Option<&'a str>,
    language: &str,
) -> Result<Report<'a>> {
    let game = Game::from_id(id);
    let target = targets::by_id(id);
    let edition = editions::lookup(id);
    let reference = revisions::by_id(id);
    if game.is_none() && target.is_none() && edition.is_none() && reference.is_none() {
        return Err("Unknown game ID".into());
    }
    let mut r = report(game, requested, None, target)?;
    r.describe(edition, reference, language);
    Ok(r)
}

fn report<'a>(
    game: Option<Game>,
    requested: Option<&'a str>,
    rom: Option<&[u8]>,
    planned_build: Option<targets::Target>,
) -> Result<Report<'a>> {
    let goals: Vec<_> = game
        .into_iter()
        .flat_map(|g| {
            GOALS
                .into_iter()
                .filter(|n| requested.is_none_or(|r| r == *n))
                .map(move |n| goal(g, n))
        })
        .collect();
    let supported = !goals.is_empty() && (requested.is_none() || goals.iter().all(|g| g.supported));
    let evidence = match (game.filter(|_| supported), requested) {
        (Some(g), Some("odd-egg")) => pokebrute::odd_egg_evidence::report(g)?,
        (Some(g), Some("route-checks")) => route_checks(g, rom)?,
        _ => Value::Null,
    };
    Ok(Report {
        schema_version: 1,
        planned_build,
        reference_build: None,
        reference_ids: vec![],
        edition: None,
        summary_ja: None,
        campaign_next_check: game.map(|g| match g {
            Game::Crystal => {
                "Qualify the level 50 League benchmark and replay a fresh start through credits."
            }
            Game::Red | Game::Blue => {
                "Verify the first badge and blackout recovery on this edition."
            }
            Game::Yellow => "Verify the first badge, follower and blackout recovery.",
            Game::LeafGreen | Game::Emerald => {
                "Verify trainer battles, healing and the first badge on this build."
            }
        }),
        game_id: game.map(Game::id),
        source: if rom.is_some() { "rom" } else { "catalog" },
        goal: requested,
        supported,
        goals,
        evidence,
        scope: SCOPE,
        matrix: MATRIX,
        known_ids: Game::ALL.map(Game::id),
        reason: if game.is_none() {
            Some("unknown_build")
        } else if !supported {
            Some("unsupported_goal")
        } else {
            None
        },
        next_step: planned_build
            .map(|t| t.next_check)
            .or_else(|| game.is_none().then_some(UNKNOWN)),
    })
}

pub(crate) fn run(options: &BTreeMap<String, String>) -> Result<()> {
    let get = |k: &str| options.get(k).map(String::as_str);
    let language = get("--language").unwrap_or("en");
    if !LANGUAGES.contains(&language) {
        return Err("Use --language en or ja".into());
    }
    let requested = get("--goal");
    if requested.is_some_and(|g| !GOALS.contains(&g)) {
        return Err("Unknown goal. Run brutemon help guide for the goal list.".into());
    }
    if get("--game") == Some("all") {
        if ["--rom", "--map", "--dex"]
            .iter()
            .any(|key| get(key).is_some())
        {
            return Err("A catalog comparison takes no ROM, map or species.".into());
        }
        let comparison = compare(requested, language);
        if options.contains_key("--json") {
            println!("{}", serde_json::to_string(&comparison)?);
        } else {
            println!(
                "{}",
                if language == "ja" {
                    "一覧の対応状況です。現在のセーブデータは確認していません。"
                } else {
                    "Catalog support only. Save eligibility unchecked."
                }
            );
            for row in comparison.rows {
                println!("{:<26} {}", row.id, row.summary);
                if !row.reference_ids.is_empty() {
                    let label = if language == "ja" {
                        "未対応の版"
                    } else {
                        "Unsupported revisions"
                    };
                    println!("  {label}: {}", row.reference_ids.join(", "));
                }
            }
        }
        return Ok(());
    }
    let map = get("--map");
    let dex = if requested == Some("habitat") {
        if map.is_some_and(|m| methods::map_key(m).is_none()) {
            return Err("Unknown Crystal map. Use an exact name such as ROUTE_46.".into());
        }
        Some(
            get("--dex")
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|n| (1..=251).contains(n))
                .ok_or("Habitat requires --dex 1 through 251.")?,
        )
    } else {
        if get("--dex").is_some() || map.is_some() {
            return Err("Use --dex and --map only with --goal habitat.".into());
        }
        None
    };
    let (game, rom) = match (get("--game"), get("--rom")) {
        (Some(id), None) => (Game::from_id(id), None),
        (None, Some(file)) => {
            let bytes = game::read_bounded(Path::new(file), game::MAX_ROM_SIZE, "ROM")?;
            (Game::identify(&bytes).ok(), Some(bytes))
        }
        _ => {
            return Err(
                "Supply exactly one of --game ID or --rom FILE. Run brutemon help guide.".into(),
            );
        }
    };
    let (planned, reference) = if game.is_some() {
        (None, None)
    } else if let Some(bytes) = &rom {
        let digest = game::sha256(bytes);
        (targets::by_digest(&digest), revisions::by_digest(&digest))
    } else {
        (
            get("--game").and_then(targets::by_id),
            get("--game").and_then(revisions::by_id),
        )
    };
    let mut report = report(game, requested, rom.as_deref(), planned)?;
    report.describe(
        get("--game").and_then(editions::lookup),
        reference,
        language,
    );
    let supported = report.supported;
    let mut encounters = None;
    if let (Some(g), Some(n)) = (game.filter(|_| supported), dex) {
        let rows = habitat(
            rom.as_deref().ok_or(
                "Use --rom FILE for habitat evidence. An ID cannot verify the encounter table.",
            )?,
            n,
            map,
        )?;
        report.evidence = json!({
           "schema_version":1,
           "game_id":g.id(),
           "rom_sha256":g.rom_sha256(),
           "source":"identified ROM base encounter tables",
           "dex":n,
           "species":methods::species_name(n),
           "map":map,
           "rows":rows,
           "eligible_now":null,
           "authorizes_input":false,
           "scope":"Slot weights given an ordinary encounter or bite. No per-step, route, catch or collection guarantee. Check access, Repel and swarms."
        });
        encounters = Some((n, rows));
    }
    if options.contains_key("--json") {
        println!("{}", serde_json::to_string(&report)?);
    } else if let Some(summary) = &report.summary_ja {
        println!("{summary}");
        println!("{MATRIX}");
        if !report.evidence.is_null() {
            println!("{}", serde_json::to_string_pretty(&report.evidence)?);
        }
    } else {
        if let Some(g) = game {
            println!(
                "{} ({}) - {}",
                g.name(),
                g.id(),
                if rom.is_some() {
                    "ROM verified"
                } else {
                    "catalog lookup"
                }
            );
            println!("{SCOPE}");
            if let Some(step) = report.campaign_next_check {
                println!("Campaign evidence still needed: {step}");
            }
            for item in &report.goals {
                println!(
                    "{} [{}] {}",
                    item.name,
                    if item.supported {
                        "supported"
                    } else {
                        "unavailable"
                    },
                    item.detail
                );
                println!("  {}", item.next_step);
            }
            if let Some((number, rows)) = encounters {
                println!(
                    "{} base encounters. Weights apply after an encounter or bite.",
                    methods::species_name(number)
                );
                if rows.is_empty() {
                    println!("No matching base slots. Other encounter methods may exist.")
                }
                for row in rows {
                    println!(
                        "{} {:?} {:?} level {} ({}%)",
                        row.map, row.time, row.method, row.base_level, row.weight_percent
                    );
                }
                println!("Check route access, Repel and swarms separately.");
            } else if let Some(checks) = report.evidence["checks"].as_array() {
                for check in checks {
                    println!(
                        "[{}] {}",
                        check["state"].as_str().unwrap_or("unknown"),
                        check["summary"].as_str().unwrap_or_default()
                    );
                }
                println!("Current eligibility unknown. See --json for sources.");
            } else if !report.evidence.is_null() {
                let nominal = &report.evidence["nominal"];
                for (key, label) in [
                    ("shiny", "Shiny among all eggs"),
                    ("shiny_pichu", "Shiny Pichu among all eggs"),
                    ("shiny_given_pichu", "Shiny among Pichu"),
                ] {
                    println!(
                        "{} {}/{} nominal",
                        label, nominal[key]["numerator"], nominal[key]["denominator"]
                    );
                }
                println!(
                    "Gift availability unknown. Retries may be correlated. See --json for sources."
                );
            }
        } else if let Some(reference) = report.reference_build {
            println!("{}", reference.summary(false));
        } else if let Some(edition) = report.edition {
            println!("{} - {}", edition.id, report.next_step.unwrap_or(UNKNOWN));
        } else if let Some(target) = planned {
            let source = if rom.is_some() {
                "exact ROM match"
            } else {
                "catalog lookup"
            };
            println!(
                "{} ({source}) - planned build only. No playable adapter.",
                target.id
            );
            println!("{}", target.next_check);
        } else {
            println!("{UNKNOWN}");
            println!("Known IDs: {}", report.known_ids.join(", "));
        }
        if !report.reference_ids.is_empty() {
            println!("Unsupported revisions: {}", report.reference_ids.join(", "));
        }
        if !supported {
            println!("{MATRIX}")
        }
    }
    if !supported {
        std::process::exit(1)
    }
    Ok(())
}
