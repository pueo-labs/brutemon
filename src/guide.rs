//! Read-only availability and evidence. No session, worker or input authority.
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

const MATRIX: &str = "https://github.com/pueo-labs/pokebrute/blob/main/docs/capabilities.md";
pub(crate) const GOALS: [&str; 9] = [
    "play",
    "starter-search",
    "hunt",
    "odd-egg",
    "habitat",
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
        "campaign" => (
            crystal,
            "Crystal checkpoints C1 through C25 on a copy. A win is not guaranteed.",
            "campaign",
        ),
        "train-reserve" => (
            crystal,
            "One shared win from the Indigo nurse on a copy. Supply a level cap and budget.",
            "train-reserve",
        ),
        "rotate-lead" => (
            crystal,
            "Healed Crystal Indigo Center checkpoint, reserve slot and expected species.",
            "rotate-lead",
        ),
        _ => unreachable!("fixed goals"),
    };
    let next_step = if supported {
        format!("pokebrute help {command}")
    } else if name == "play" && !cfg!(feature = "desktop") {
        "Rebuild with cargo build --locked --features desktop.".into()
    } else {
        format!(
            "Check available goals with pokebrute guide --game {}",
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

const SCOPE: &str = "Command support only. Run pokebrute doctor to check the installation.";
const UNKNOWN: &str = "Unknown build. Check the exact edition before preparing a session.";

#[derive(Serialize)]
pub(crate) struct Report<'a> {
    schema_version: u8,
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

pub(crate) fn catalog(game: Game, requested: Option<&str>) -> Result<Report<'_>> {
    report(Some(game), requested, false)
}

fn report(game: Option<Game>, requested: Option<&str>, verified: bool) -> Result<Report<'_>> {
    let goals: Vec<_> = game
        .into_iter()
        .flat_map(|g| {
            GOALS
                .into_iter()
                .filter(|n| requested.is_none_or(|r| r == *n))
                .map(move |n| goal(g, n))
        })
        .collect();
    let supported = game.is_some() && (requested.is_none() || goals.iter().all(|g| g.supported));
    let evidence = if let Some(g) = game.filter(|_| supported && requested == Some("odd-egg")) {
        pokebrute::odd_egg_evidence::report(g)?
    } else {
        Value::Null
    };
    Ok(Report {
        schema_version: 1,
        game_id: game.map(Game::id),
        source: if verified { "rom" } else { "catalog" },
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
        next_step: game.is_none().then_some(UNKNOWN),
    })
}

pub(crate) fn run(options: &BTreeMap<String, String>) -> Result<()> {
    let get = |k: &str| options.get(k).map(String::as_str);
    let requested = get("--goal");
    if requested.is_some_and(|g| !GOALS.contains(&g)) {
        return Err("Unknown goal. Run pokebrute help guide for the goal list.".into());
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
                "Supply exactly one of --game ID or --rom FILE. Run pokebrute help guide.".into(),
            );
        }
    };
    let mut report = report(game, requested, rom.is_some())?;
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
        } else {
            println!("{UNKNOWN}");
            println!("Known IDs: {}", report.known_ids.join(", "));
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
