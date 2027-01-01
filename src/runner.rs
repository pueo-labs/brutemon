//! Reconcile a campaign goal against observed proofs after every milestone.
//! Only a game adapter owns movement, dialogue and battle choices.
mod budget;
mod waits;
pub use crate::hall::{HallVerification, verify_hall_save};
use crate::{
    Result,
    campaign::{MilestoneSpec, MilestoneStatus, evaluate_campaign, validate_campaign},
    crystal_shops::Shop,
    ecruteak::{self, EcruteakSettings, FogReport},
    game::crystal_campaign::CRYSTAL_CAMPAIGN,
    goldenrod::{self, BottleReport, Episode2Report, GoldenrodSettings},
    observation::{Observation, SCHEMA_VERSION, Scene},
    protocol::Segment,
    road_evidence::{RoadEvidence, RoadStop, Tracker},
    routine::Driver,
    search::SearchDriver,
    story::StoryFacts,
    world::WorldGraph,
};
use serde::Serialize;
use std::collections::BTreeSet;
pub use waits::{CampaignWaits, MAX_WAIT_FRAMES};

/// Only the requested goal and its transitive prerequisites are eligible.
/// A new runner is constructed after restore or takeover.
pub struct CampaignRunner<'a> {
    table: &'a [MilestoneSpec],
    required: BTreeSet<&'static str>,
    proven: BTreeSet<&'static str>,
    dispatched: Option<&'static str>,
}

impl<'a> CampaignRunner<'a> {
    pub fn new(table: &'a [MilestoneSpec], goal: &str) -> Result<Self> {
        validate_campaign(table)?;
        let mut required = BTreeSet::new();
        let mut pending = vec![goal];
        while let Some(id) = pending.pop() {
            let step = table
                .iter()
                .find(|m| m.id == id)
                .ok_or("Unknown campaign goal")?;
            if required.insert(step.id) {
                pending.extend(step.requires.iter().copied());
            }
        }
        Ok(Self {
            table,
            required,
            proven: BTreeSet::new(),
            dispatched: None,
        })
    }

    /// Call once per fresh observation. Never retry a failed action from
    /// the same snapshot or infer progress from the action's own report.
    pub fn advance(&mut self, facts: &StoryFacts) -> Result<Option<&'static str>> {
        let state = evaluate_campaign(self.table, facts);
        if let Some(id) = self.dispatched
            && state.statuses[id] != MilestoneStatus::Done
        {
            return Err(format!("Campaign stopped without proof of {id}").into());
        }
        let mut next = None;
        for step in self.table.iter().filter(|m| self.required.contains(m.id)) {
            let id = step.id;
            match state.statuses[id] {
                MilestoneStatus::Unknown => {
                    return Err(format!("Unread campaign proof for {id}").into());
                }
                MilestoneStatus::Done => {
                    if step
                        .requires
                        .iter()
                        .any(|&req| state.statuses[req] != MilestoneStatus::Done)
                    {
                        return Err(format!("Inconsistent prerequisites for {id}").into());
                    }
                    self.proven.insert(id);
                }
                MilestoneStatus::Pending => {
                    if self.proven.contains(id) {
                        return Err(format!("Lost proof of {id}").into());
                    }
                    if next.is_none() && state.unlocked_next.iter().any(|s| s == id) {
                        next = Some(id);
                    }
                }
            }
        }
        if next.is_none() && self.proven != self.required {
            return Err("Campaign prerequisites blocked".into());
        }
        self.dispatched = next;
        Ok(next)
    }
}

/// Enforce one shared frame limit even inside nested routines. Latch the
/// refusal so an optional shopping or dialogue retry cannot spend more.
struct Limited<'a, D> {
    road: Option<Box<Tracker>>,
    inner: &'a mut D,
    remaining: u64,
}
pub(crate) fn bounded<D: Driver>(inner: &mut D, remaining: u64) -> impl Driver {
    Limited {
        inner,
        remaining,
        road: None,
    }
}
impl<D: Driver> Driver for Limited<'_, D> {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        let cost = segments.iter().map(|s| u64::from(s.frames)).sum::<u64>();
        self.charge(cost)?;
        let observed = self.inner.run(segments)?;
        if let Some(road) = self.road.as_mut() {
            road.observe(segments, &observed);
        }
        Ok(observed)
    }
    fn frames(&self) -> u64 {
        self.inner.frames()
    }
    fn sampled(&self) -> &[u8] {
        self.inner.sampled()
    }
    fn flee_below_percent(&self) -> u8 {
        self.inner.flee_below_percent()
    }

    fn wild_flee_threshold(&self, obs: &Observation) -> u8 {
        self.inner.wild_flee_threshold(obs)
    }
}

#[derive(Debug, Serialize)]
pub struct RunReport {
    pub goal: String,
    /// Only milestones completed by this invocation, in execution order.
    pub completed: Vec<String>,
    /// Neutral input used to read the initial scene, before dispatch.
    pub observation_frames: u64,
    /// Frames charged per new task, including trials discarded by restores.
    pub milestone_frames: std::collections::BTreeMap<String, u64>,
    /// Explicit extra neutral frames. Already charged to milestone_frames.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub wait_frames: std::collections::BTreeMap<String, u64>,
    pub frames: u64,
    pub badge: Option<Episode2Report>,
    pub bottle: Option<BottleReport>,
    pub sudowoodo: Option<crate::care::EncounterReport>,
    pub sudowoodo_prompt_rules: Vec<String>,
    pub surf_prompt_rules: Vec<String>,
    pub kimono_girls_talked: Option<u8>,
    pub fog: Option<FogReport>,
    pub sea: Option<crate::olivine::Episode4Report>,
    pub mahogany: Option<crate::mahogany::Episode5Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub victory_road: Option<RoadEvidence>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub league_fights: Vec<serde_json::Value>,
}

/// Crystal Episode 2 adapter. No button is pressed before checking the
/// location and proofs. Restoring a completed goal costs two neutral frames.
pub fn run_goldenrod(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    settings: &GoldenrodSettings,
    goal: &str,
    budget: u64,
) -> Result<(Observation, RunReport)> {
    run_with_checkpoints(driver, graph, settings, goal, budget, |_, _| Ok(()))
}

/// On a fresh cartridge use the existing Episode 1 route to enter the
/// supported region. Charge its frames against the same campaign budget.
pub fn enter_day_care(
    driver: &mut impl Driver,
    starter: crate::search::CrystalStarter,
    budget: u64,
) -> Result<u64> {
    let mut limited = Limited {
        road: None,
        inner: driver,
        remaining: budget,
    };
    let obs = crate::egg::reach_day_care(&mut limited, starter)?;
    if obs.scene != Scene::Overworld
        || !goldenrod::supported_start(&obs)
        || obs.location.as_ref().and_then(|l| l.map.as_deref()) != Some("DAY_CARE")
    {
        return Err("Could not verify Day Care arrival".into());
    }
    Ok(budget - limited.remaining)
}

pub const CRYSTAL_GOALS: &[&str] = &[
    "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10", "C11", "C12", "C13", "C14", "C15",
    "C16", "C17", "C18", "C19", "C20", "C21", "C22", "C23", "C24", "C25",
];

/// C5 is an independent branch after C3. The guided route through Morty
/// includes Surf for the next leg without changing the cartridge's badge gates.
fn route(goal: &str) -> Result<CampaignRunner<'static>> {
    if !CRYSTAL_GOALS.contains(&goal) {
        return Err("Expected C1 through C25".into());
    }
    let mut runner = CampaignRunner::new(CRYSTAL_CAMPAIGN, goal)?;
    if matches!(goal, "C6" | "C7" | "C8") {
        runner
            .required
            .extend(CampaignRunner::new(CRYSTAL_CAMPAIGN, "C6")?.required);
        runner
            .required
            .extend(CampaignRunner::new(CRYSTAL_CAMPAIGN, "C5")?.required);
    }
    // Visit the pharmacy before Chuck. Fly remains a separate optional goal.
    if matches!(goal, "C10" | "C11" | "C12") {
        for extra in ["C9", "C10"] {
            runner
                .required
                .extend(CampaignRunner::new(CRYSTAL_CAMPAIGN, extra)?.required);
        }
    }
    // The lake is accessible earlier, but this adapter sails from the
    // party prepared on the guided route through Jasmine.
    if matches!(goal, "C13" | "C14" | "C15") {
        runner.required.extend(route("C12")?.required);
    }
    if matches!(
        goal,
        "C16" | "C17" | "C18" | "C19" | "C20" | "C21" | "C22" | "C23" | "C24" | "C25"
    ) {
        runner.required.extend(route("C15")?.required);
    }
    Ok(runner)
}

fn goldenrod_step(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    settings: &GoldenrodSettings,
    shops: Option<&[Shop]>,
    id: &str,
    report: &mut RunReport,
) -> Result<Observation> {
    match id {
        "C1" => {
            let (obs, badge) = match shops {
                Some(shops) => {
                    goldenrod::reach_plain_badge_with_shops(driver, graph, settings, shops)?
                }
                None => goldenrod::reach_plain_badge(driver, graph, settings)?,
            };
            report.badge = Some(badge);
            Ok(obs)
        }
        "C2" => {
            let (obs, bottle) = goldenrod::collect_squirtbottle(driver, graph, settings)?;
            report.bottle = Some(bottle);
            Ok(obs)
        }
        _ => Err("Unsupported Goldenrod milestone".into()),
    }
}

/// The callback may record a checkpoint after proof. It must not advance
/// the game or change ownership.
pub fn run_with_checkpoints<D: Driver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &GoldenrodSettings,
    goal: &str,
    budget: u64,
    checkpoint: impl FnMut(&mut D, &str) -> Result<()>,
) -> Result<(Observation, RunReport)> {
    if !matches!(goal, "C1" | "C2") {
        return Err("Expected C1 or C2".into());
    }
    execute(driver, goal, budget, checkpoint, |d, id, _, report| {
        goldenrod_step(d, graph, settings, None, id, report)
    })
}

/// Continue only a verified pre-Indigo shrine save. Charge boot to the
/// campaign budget and leave campaign proof to the usual C23 planner.
pub fn continue_shrine(driver: &mut impl Driver, budget: u64) -> Result<u64> {
    let mut limited = Limited {
        road: None,
        inner: driver,
        remaining: budget.min(8000),
    };
    let start = crate::routine::continue_saved_game(&mut limited, 8000)?;
    if !crate::den::supported_start(&start, true) || !crate::league::supported_start(&start, false)
    {
        return Err("Expected a completed Dragon Shrine save before Indigo".into());
    }
    Ok(budget.min(8000) - limited.remaining)
}

/// Explicit comparisons emit the same per-room evidence for each strategy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LeaguePp {
    Standard,
    Mixed,
    Coverage,
}
impl std::str::FromStr for LeaguePp {
    type Err = &'static str;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "standard" => Ok(Self::Standard),
            "mixed" => Ok(Self::Mixed),
            "coverage" => Ok(Self::Coverage),
            _ => Err("Choose standard, mixed or coverage for --league-pp"),
        }
    }
}

/// Use one verified ROM for navigation and live Mart prices.
pub fn run_campaign<D: SearchDriver>(
    driver: &mut D,
    planner: &crate::preparation::Planner,
    goal: &str,
    budget: u64,
    checkpoint: impl FnMut(&mut D, &str) -> Result<()>,
) -> Result<(Observation, RunReport)> {
    run_campaign_with_pp(driver, planner, goal, budget, None, checkpoint)
}

/// Optional comparison for the League only. Other campaign stages use their original policy.
pub fn run_campaign_with_pp<D: SearchDriver>(
    driver: &mut D,
    planner: &crate::preparation::Planner,
    goal: &str,
    budget: u64,
    pp: Option<LeaguePp>,
    checkpoint: impl FnMut(&mut D, &str) -> Result<()>,
) -> Result<(Observation, RunReport)> {
    run_campaign_with_policy(
        driver,
        planner,
        goal,
        budget,
        CampaignPolicy {
            league_pp: pp,
            ..Default::default()
        },
        checkpoint,
    )
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CampaignPolicy {
    pub league_pp: Option<LeaguePp>,
    pub rest_road: bool,
    pub waits: CampaignWaits,
}

/// Explicit options survive the recording and budget wrappers around the driver.
pub fn run_campaign_with_policy<D: SearchDriver>(
    driver: &mut D,
    planner: &crate::preparation::Planner,
    goal: &str,
    budget: u64,
    policy: CampaignPolicy,
    checkpoint: impl FnMut(&mut D, &str) -> Result<()>,
) -> Result<(Observation, RunReport)> {
    policy.waits.validate(goal, budget)?;
    if policy.rest_road && (goal != "C23" || policy.league_pp.is_some()) {
        return Err("Route 26 recovery requires the C23 approach".into());
    }
    if policy.league_pp.is_some() && !matches!(goal, "C24" | "C25") {
        return Err("League PP comparison requires C24 or C25".into());
    }
    let pp = policy.league_pp;
    let graph = planner.graph();
    let shops = Some(planner.shops());
    let settings = EcruteakSettings::default();
    execute(
        driver,
        goal,
        budget,
        checkpoint,
        |d, id, current, report| match id {
            "C1" | "C2" => {
                goldenrod_step(d, graph, &GoldenrodSettings::default(), shops, id, report)
            }
            "C3" => {
                let (obs, encounter, rules) = ecruteak::clear_sudowoodo(d, graph, &settings)?;
                report.sudowoodo = encounter;
                report.sudowoodo_prompt_rules = rules;
                Ok(obs)
            }
            "C4" => ecruteak::release_beasts(d, graph, &settings),
            "C5" => {
                let (obs, rules, count) = ecruteak::fetch_hm03_surf(d, graph, &settings)?;
                report.surf_prompt_rules = rules;
                report.kimono_girls_talked = Some(count);
                Ok(obs)
            }
            "C6" => {
                let (obs, fog) =
                    ecruteak::prepare_and_earn_fog_badge(d, graph, &settings, current)?;
                report.fog = Some(fog);
                Ok(obs)
            }
            "C7" => crate::olivine::collect_strength(
                d,
                graph,
                &crate::olivine::OlivineSettings::default(),
            ),
            "C8" => crate::olivine::lighthouse_request(
                d,
                graph,
                &crate::olivine::OlivineSettings::default(),
            ),
            "C9" | "C10" | "C11" | "C12" => crate::olivine::sea_step(
                d,
                graph,
                &crate::olivine::OlivineSettings::default(),
                id,
                current.clone(),
                report.sea.get_or_insert_with(crate::olivine::new_report),
                Some(planner),
            ),
            "C13" | "C14" | "C15" => {
                if id == "C13"
                    && crate::olivine::find_move_knower(
                        current,
                        crate::game::crystal_care::MOVE_SURF,
                    )
                    .is_none()
                {
                    return Err("Expected a confirmed Surf user before Route 42".into());
                }
                crate::mahogany::step(
                    d,
                    graph,
                    &crate::mahogany::MahoganySettings::default(),
                    id,
                    report
                        .mahogany
                        .get_or_insert_with(crate::mahogany::new_report),
                )
            }
            "C16" => crate::radio::open_basement(d, graph, current),
            "C17" => crate::radio::card_key(d, graph, current),
            "C18" => crate::radio::clear_tower(d, graph, current),
            "C19" => crate::ice_path::waterfall(d, graph, current),
            "C20" => crate::ice_path::cross(d, graph, current),
            "C21" => crate::clair::defeat(d, graph, current),
            "C22" => crate::den::earn(d, graph, current, planner.habitats()),
            "C23" => {
                let fresh;
                let start = if let Some(wait) = policy.waits.road {
                    fresh = waits::observe(d, current, report, "C23", wait)?;
                    &fresh
                } else {
                    current
                };
                d.road = Some(Box::default());
                let result =
                    crate::league::approach(d, graph, start, planner.habitats(), policy.rest_road);
                if let Some(track) = d.road.take() {
                    let evidence = track.finish(result.as_ref().ok());
                    match result {
                        Ok(o) => {
                            report.victory_road = Some(evidence);
                            Ok(o)
                        }
                        Err(cause) => Err(Box::new(RoadStop { cause, evidence })),
                    }
                } else {
                    result
                }
            }
            "C24" => {
                // A comparison resumed at Indigo starts by reading the checkpoint.
                // Charge the same neutral observation to C24 after an uninterrupted
                // approach. Ordinary campaigns keep their original input schedule.
                let fresh;
                let start = if let Some(wait) = policy.waits.league {
                    fresh = waits::observe(d, current, report, "C24", wait)?;
                    &fresh
                } else if pp.is_some() && report.completed.last().is_some_and(|id| id == "C23") {
                    fresh = observe_for_goal(d, Some(goal))?;
                    if fresh.frame <= current.frame
                        || !crate::champion::supported_start(&fresh, false)
                    {
                        return Err("Could not reconfirm the Indigo checkpoint".into());
                    }
                    &fresh
                } else {
                    current
                };
                crate::champion::challenge(d, planner, start, pp, &mut report.league_fights)
            }
            "C25" => crate::hall::enter(d, current),
            _ => Err("Unsupported Crystal milestone".into()),
        },
    )
}

fn validate_checkpoint(obs: &Observation, goal: Option<&str>) -> Result<()> {
    // Lance's post-battle dialogue leads directly into the Hall of Fame.
    // Only the requested League endpoints may accept a running script.
    let scripted = obs.scene == Scene::Scripted
        && match goal {
            Some("C24") => crate::champion::supported_start(obs, true),
            Some("C25") => {
                crate::champion::supported_start(obs, true)
                    || crate::hall::supported_start(obs, true)
            }
            _ => false,
        };
    if obs.schema_version != SCHEMA_VERSION
        || obs.game_id != crate::game::Game::Crystal.id()
        || (obs.scene != Scene::Overworld && !scripted)
        || obs.battle.is_some()
        || obs.unknown.contains_key("battle")
    {
        return Err("Expected a stable Crystal overworld checkpoint".into());
    }
    Ok(())
}

/// Campaign and preparation share one neutral observation policy. A restored
/// lighthouse exit can briefly report Overworld without a map. Wait once,
/// charge the same driver and validate the new observation from scratch.
pub fn observe_checkpoint(driver: &mut impl Driver) -> Result<Observation> {
    observe_for_goal(driver, None)
}

fn observe_for_goal(driver: &mut impl Driver, goal: Option<&str>) -> Result<Observation> {
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    validate_checkpoint(&obs, goal)?;
    if obs.location.is_none() {
        let before = obs.frame;
        obs = driver.run(&[Segment { keys: 0, frames: 4 }])?;
        if obs.frame <= before {
            return Err("Stale campaign observation".into());
        }
        validate_checkpoint(&obs, goal)?;
        if obs.location.is_none() {
            return Err("Unread checkpoint location".into());
        }
    }
    Ok(obs)
}

fn execute<D: Driver>(
    driver: &mut D,
    goal: &str,
    budget: u64,
    mut checkpoint: impl FnMut(&mut D, &str) -> Result<()>,
    mut step: impl FnMut(&mut Limited<'_, D>, &str, &Observation, &mut RunReport) -> Result<Observation>,
) -> Result<(Observation, RunReport)> {
    let mut runner = route(goal)?;
    let mut report = RunReport {
        goal: goal.into(),
        completed: vec![],
        observation_frames: 0,
        milestone_frames: Default::default(),
        wait_frames: Default::default(),
        frames: 0,
        badge: None,
        bottle: None,
        sudowoodo: None,
        sudowoodo_prompt_rules: vec![],
        surf_prompt_rules: vec![],
        kimono_girls_talked: None,
        fog: None,
        sea: None,
        mahogany: None,
        victory_road: None,
        league_fights: Vec::new(),
    };
    let mut driver = Limited {
        road: None,
        inner: driver,
        remaining: budget,
    };
    let mut obs = observe_for_goal(&mut driver, Some(goal))?;
    loop {
        validate_checkpoint(&obs, Some(goal))?;
        let facts = obs.story_facts.as_ref().ok_or("Missing campaign facts")?;
        if report.completed.is_empty() {
            report.observation_frames = budget - driver.remaining;
        }
        let next = runner.advance(facts)?;
        if obs.scene == Scene::Scripted
            && next.is_some()
            && !(goal == "C25"
                && next == Some("C25")
                && crate::champion::supported_start(&obs, true))
        {
            return Err("Only the Hall of Fame may follow Lance's dialogue".into());
        }
        let supported = match next.unwrap_or(goal) {
            id @ ("C16" | "C17" | "C18") => crate::radio::supported_start(&obs, id, next.is_none()),
            "C19" => crate::ice_path::supported_start(&obs, next.is_none()),
            "C20" => crate::ice_path::supported_cross(&obs, next.is_none()),
            "C21" => crate::clair::supported_start(&obs, next.is_none()),
            "C22" => crate::den::supported_start(&obs, next.is_none()),
            "C23" => crate::league::supported_start(&obs, next.is_none()),
            "C24" => crate::champion::supported_start(&obs, next.is_none()),
            "C25" => {
                obs.scene == Scene::Scripted && crate::hall::supported_start(&obs, next.is_none())
            }
            "C1" | "C2" => goldenrod::supported_start(&obs),
            id @ ("C13" | "C14" | "C15") => {
                crate::mahogany::supported_start(&obs, id, next.is_none())
            }
            id @ ("C9" | "C10" | "C11" | "C12") => crate::olivine::supported_sea_start(&obs, id),
            "C7" | "C8" => crate::olivine::supported_start(&obs),
            _ => ecruteak::supported_start(&obs),
        };
        if !supported {
            return Err(format!("Unsupported starting map for {}", next.unwrap_or(goal)).into());
        }
        if let Some(previous) = report.completed.last() {
            checkpoint(driver.inner, previous)?;
        }
        let Some(id) = next else {
            report.frames = budget - driver.remaining;
            return Ok((obs, report));
        };
        let before = obs.frame;
        let allowance = driver.remaining;
        obs = step(&mut driver, id, &obs, &mut report)?;
        if obs.frame <= before {
            return Err("Stale campaign observation".into());
        }
        report.completed.push(id.into());
        report
            .milestone_frames
            .insert(id.into(), allowance - driver.remaining);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_facts::JOHTO_BADGE_PLAIN,
        testkit::{Script, overworld},
    };
    #[test]
    fn guided_route_and_independent_surf_goal_have_distinct_proofs() {
        let mut facts = facts(true, true);
        for flag in [
            "cleared_sudowoodo",
            "released_beasts",
            "got_hm03_surf",
            "got_hm04_strength",
            "jasmine_asked_for_medicine",
        ] {
            facts.flags.insert(flag.into(), false);
        }
        let mut full = route("C8").unwrap();
        assert_eq!(full.advance(&facts).unwrap(), Some("C3"));
        facts.flags.insert("cleared_sudowoodo".into(), true);
        assert_eq!(route("C5").unwrap().advance(&facts).unwrap(), Some("C5"));
        assert_eq!(full.advance(&facts).unwrap(), Some("C4"));
        facts.flags.insert("released_beasts".into(), true);
        assert_eq!(full.advance(&facts).unwrap(), Some("C5"));
        facts.flags.insert("got_hm03_surf".into(), true);
        assert_eq!(full.advance(&facts).unwrap(), Some("C6"));
        *facts.johto_badges.as_mut().unwrap() |= crate::game::crystal_facts::JOHTO_BADGE_FOG;
        assert_eq!(full.advance(&facts).unwrap(), Some("C7"));
        facts.flags.insert("got_hm04_strength".into(), true);
        assert_eq!(full.advance(&facts).unwrap(), Some("C8"));
        facts
            .flags
            .insert("jasmine_asked_for_medicine".into(), true);
        assert_eq!(full.advance(&facts).unwrap(), None);
        assert_eq!(route("C8").unwrap().advance(&facts).unwrap(), None);
        facts.flags.insert("got_secretpotion".into(), false);
        facts.flags.insert("got_hm02_fly".into(), false);
        let mut sea = route("C12").unwrap();
        assert_eq!(sea.advance(&facts).unwrap(), Some("C9"));
        facts.flags.insert("got_secretpotion".into(), true);
        assert_eq!(sea.advance(&facts).unwrap(), Some("C10"));
        *facts.johto_badges.as_mut().unwrap() |= crate::game::crystal_facts::JOHTO_BADGE_STORM;
        assert_eq!(sea.advance(&facts).unwrap(), Some("C12"));
        assert_eq!(route("C11").unwrap().advance(&facts).unwrap(), Some("C11"));
        for flag in [
            "lance_agreed_to_help",
            "cleared_rocket_hideout",
            "got_hm06_whirlpool",
        ] {
            facts.flags.insert(flag.into(), false);
        }
        let mut east = route("C15").unwrap();
        assert_eq!(east.advance(&facts).unwrap(), Some("C12"));
        *facts.johto_badges.as_mut().unwrap() |= crate::game::crystal_facts::JOHTO_BADGE_MINERAL;
        assert_eq!(east.advance(&facts).unwrap(), Some("C13"));
        facts.flags.insert("lance_agreed_to_help".into(), true);
        assert_eq!(east.advance(&facts).unwrap(), Some("C14"));
        facts.flags.insert("cleared_rocket_hideout".into(), true);
        assert_eq!(route("C15").unwrap().advance(&facts).unwrap(), Some("C14"));
        facts.flags.insert("got_hm06_whirlpool".into(), true);
        assert_eq!(east.advance(&facts).unwrap(), Some("C15"));
        *facts.johto_badges.as_mut().unwrap() |= crate::game::crystal_facts::JOHTO_BADGE_GLACIER;
        assert_eq!(east.advance(&facts).unwrap(), None);
        assert!(route("C16").unwrap().advance(&facts).is_err());
        facts.flags.insert("radio_tower_takeover".into(), false);
        facts.kanto_badges = Some(0);
        assert!(route("C16").unwrap().advance(&facts).is_err());
        facts.johto_badges = Some(0x7f);
        let mut tower = route("C16").unwrap();
        assert_eq!(tower.advance(&facts).unwrap(), Some("C16"));
        assert!(tower.advance(&facts).is_err());
        facts.flags.insert("radio_tower_takeover".into(), true);
        assert_eq!(route("C16").unwrap().advance(&facts).unwrap(), None);
        facts.flags.insert("got_card_key".into(), true);
        facts.flags.insert("cleared_radio_tower".into(), true);
        assert!(route("C19").unwrap().advance(&facts).is_err());
        facts.flags.insert("got_hm07_waterfall".into(), false);
        let mut ice = route("C19").unwrap();
        assert_eq!(ice.advance(&facts).unwrap(), Some("C19"));
        facts.flags.insert("got_hm07_waterfall".into(), true);
        assert_eq!(ice.advance(&facts).unwrap(), None);
        facts.flags.insert("ice_path_boulder_2".into(), true);
        facts.flags.insert("visited_blackthorn".into(), false);
        assert_eq!(route("C20").unwrap().advance(&facts).unwrap(), Some("C20"));
        facts.flags.insert("visited_blackthorn".into(), true);
        assert_eq!(route("C20").unwrap().advance(&facts).unwrap(), None);
        facts.flags.insert("beat_clair".into(), false);
        assert_eq!(route("C21").unwrap().advance(&facts).unwrap(), Some("C21"));
        facts.flags.insert("beat_clair".into(), true);
        assert_eq!(route("C21").unwrap().advance(&facts).unwrap(), None);
        assert_eq!(route("C22").unwrap().advance(&facts).unwrap(), Some("C22"));
        facts.johto_badges = Some(0xff);
        assert_eq!(route("C22").unwrap().advance(&facts).unwrap(), None);
        assert!(route("C23").unwrap().advance(&facts).is_err());
        facts.indigo_fly_unlocked = Some(false);
        let mut league = route("C23").unwrap();
        assert_eq!(league.advance(&facts).unwrap(), Some("C23"));
        facts.indigo_fly_unlocked = Some(true);
        assert_eq!(league.advance(&facts).unwrap(), None);
        assert_eq!(route("C23").unwrap().advance(&facts).unwrap(), None);
        facts.flags.remove("got_hm06_whirlpool");
        assert!(route("C15").unwrap().advance(&facts).is_err());
        assert!(route("K1").is_err());
    }

    fn lance_dialogue() -> Observation {
        use crate::game::crystal_facts::CRYSTAL_FLAGS;
        let mut obs = overworld(vec![crate::testkit::mon(157, [0; 2], 20)], 0);
        obs.game_id = crate::game::Game::Crystal.id().into();
        obs.scene = Scene::Scripted;
        obs.travel = Some(crate::observation::Travel::OnFoot);
        obs.location = Some(crate::observation::Location {
            map_group: Some(16),
            map_id: 7,
            map: Some("LANCES_ROOM".into()),
            x: 5,
            y: 5,
        });
        obs.story_facts = Some(StoryFacts {
            flags: CRYSTAL_FLAGS
                .iter()
                .map(|f| {
                    let set = !matches!(
                        f.name,
                        "entered_hall_of_fame" | "dragon_quiz_wrong" | "got_hm02_fly"
                    );
                    (f.name.to_owned(), set)
                })
                .collect(),
            johto_badges: Some(0xff),
            kanto_badges: Some(0),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        });
        obs
    }

    #[test]
    fn lance_dialogue_resumes_a_finished_c24_but_not_earlier_goals() {
        let resume = |goal: &str, obs: Observation| {
            let mut driver = Script::new([], obs);
            let result = execute(&mut driver, goal, 2, |_, _| panic!(), |_, _, _, _| panic!());
            assert_eq!(driver.frames, 2);
            assert!(driver.presses.is_empty());
            result
        };
        let (_, report) = resume("C24", lance_dialogue()).unwrap();
        assert!(report.completed.is_empty());
        assert_eq!(report.observation_frames, 2);
        assert!(resume("C23", lance_dialogue()).is_err());
        assert!(observe_checkpoint(&mut Script::new([], lance_dialogue())).is_err());

        for change in [
            |o: &mut Observation| o.location.as_mut().unwrap().map_group = Some(3),
            |o: &mut Observation| o.scene = Scene::Battle,
            |o: &mut Observation| {
                o.story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .remove("beat_champion_lance");
            },
            |o: &mut Observation| {
                o.story_facts
                    .as_mut()
                    .unwrap()
                    .flags
                    .insert("entered_hall_of_fame".into(), true);
            },
        ] {
            let mut obs = lance_dialogue();
            change(&mut obs);
            assert!(resume("C24", obs).is_err());
        }
    }

    #[test]
    fn champion_requires_the_guided_route_and_a_fresh_win() {
        let mut runner = route("C24").unwrap();
        assert!(route("C23").unwrap().required.is_subset(&runner.required));
        assert!(!runner.required.contains("C11"));
        let mut facts = lance_dialogue().story_facts.unwrap();
        facts.flags.insert("beat_champion_lance".into(), false);
        assert_eq!(runner.advance(&facts).unwrap(), Some("C24"));
        assert!(runner.advance(&facts).is_err());
    }

    fn hall_of_fame() -> Observation {
        let mut hall = lance_dialogue();
        hall.frame = 6;
        let loc = hall.location.as_mut().unwrap();
        loc.map_id = 8;
        loc.map = Some("HALL_OF_FAME".into());
        let facts = hall.story_facts.as_mut().unwrap();
        facts.flags.insert("entered_hall_of_fame".into(), true);
        facts.flags.insert("beat_red".into(), false);
        hall
    }

    #[test]
    fn hall_dispatches_only_missing_steps_from_indigo_or_lance() {
        use crate::{
            game::crystal_care::{MOVE_SURF, MOVE_WATERFALL},
            observation::ItemCount,
            story::Pockets,
        };
        let mut lance = lance_dialogue();
        lance.frame = 4;
        let mut center = lance.clone();
        center.frame = 2;
        center.scene = Scene::Overworld;
        let loc = center.location.as_mut().unwrap();
        loc.map_id = 2;
        loc.map = Some("INDIGO_PLATEAU_POKECENTER_1F".into());
        (loc.x, loc.y) = (3, 9);
        center.pockets = Some(Pockets {
            tm_hms: Some(vec![
                ItemCount { item: 56, count: 1 },
                ItemCount { item: 57, count: 1 },
            ]),
            ..Default::default()
        });
        let mut helper = crate::testkit::mon(60, [0; 2], 20);
        helper.moves.ids = [MOVE_SURF, MOVE_WATERFALL, 0, 0];
        center.party.as_mut().unwrap().push(helper);
        for (name, flag) in &mut center.story_facts.as_mut().unwrap().flags {
            if name.starts_with("beat_elite_4_") || name == "beat_champion_lance" {
                *flag = false;
            }
        }
        for (samples, expected) in [
            (vec![center, lance.clone()], vec!["C24", "C25"]),
            (vec![lance], vec!["C25"]),
            (vec![], vec![]),
        ] {
            let mut driver = Script::new(samples, hall_of_fame());
            let mut saved = Vec::new();
            let (_, report) = execute(
                &mut driver,
                "C25",
                6,
                |_, id| {
                    saved.push(id.to_owned());
                    Ok(())
                },
                |d, _, _, _| d.run(&[Segment { keys: 0, frames: 2 }]),
            )
            .unwrap();
            assert_eq!(report.completed, expected);
            assert_eq!(saved, expected);
            assert_eq!(driver.frames, 2 + 2 * expected.len() as u64);
            assert!(driver.presses.is_empty());
        }
    }

    #[test]
    fn hall_checkpoints_require_the_exact_script_and_goal() {
        let mut incomplete = lance_dialogue();
        incomplete
            .story_facts
            .as_mut()
            .unwrap()
            .flags
            .insert("beat_champion_lance".into(), false);
        let mut outside = lance_dialogue();
        outside.scene = Scene::Overworld;
        let mut wrong_room = hall_of_fame();
        wrong_room.location.as_mut().unwrap().map_id = 7;
        for (goal, obs) in [
            ("C24", hall_of_fame()),
            ("C25", incomplete),
            ("C25", outside),
            ("C25", wrong_room),
        ] {
            let mut driver = Script::new([], obs);
            assert!(execute(&mut driver, goal, 2, |_, _| panic!(), |_, _, _, _| panic!()).is_err());
            assert!(driver.presses.is_empty());
        }
        assert!(observe_checkpoint(&mut Script::new([], hall_of_fame())).is_err());
    }

    fn facts(plain: bool, bottle: bool) -> StoryFacts {
        let mut facts = StoryFacts {
            johto_badges: Some(if plain { JOHTO_BADGE_PLAIN } else { 0 }),
            ..Default::default()
        };
        facts.flags.insert("got_squirtbottle".into(), bottle);
        facts
    }
    #[test]
    fn requests_only_missing_dependencies() {
        let mut both = CampaignRunner::new(CRYSTAL_CAMPAIGN, "C2").unwrap();
        assert_eq!(both.advance(&facts(false, false)).unwrap(), Some("C1"));
        assert_eq!(both.advance(&facts(true, false)).unwrap(), Some("C2"));
        assert_eq!(both.advance(&facts(true, true)).unwrap(), None);
        let mut resume = CampaignRunner::new(CRYSTAL_CAMPAIGN, "C2").unwrap();
        assert_eq!(resume.advance(&facts(true, false)).unwrap(), Some("C2"));
        let mut badge = CampaignRunner::new(CRYSTAL_CAMPAIGN, "C1").unwrap();
        let mut only_badge = facts(true, false);
        only_badge.flags.clear();
        assert_eq!(badge.advance(&only_badge).unwrap(), None);
    }
    #[test]
    fn unknown_contradictory_or_stalled_proofs_stop_dispatch() {
        let start = || CampaignRunner::new(CRYSTAL_CAMPAIGN, "C2").unwrap();
        assert!(start().advance(&StoryFacts::default()).is_err());
        assert!(start().advance(&facts(false, true)).is_err());
        let mut stalled = start();
        assert_eq!(stalled.advance(&facts(false, false)).unwrap(), Some("C1"));
        assert!(stalled.advance(&facts(false, false)).is_err());
        assert!(CampaignRunner::new(CRYSTAL_CAMPAIGN, "invalid").is_err());
    }
    #[test]
    fn road_evidence_reuses_only_the_accepted_schedule() {
        let mut reading = overworld(vec![], 0);
        reading.game_id = crate::game::Game::Crystal.id().into();
        reading.frame = 42;
        let mut script = Script::new([reading], overworld(vec![], 0));
        let mut limited = Limited {
            road: Some(Box::default()),
            inner: &mut script,
            remaining: 2,
        };
        let action = Segment { keys: 1, frames: 2 };
        assert_eq!(limited.run(&[action]).unwrap().frame, 42);
        assert!(limited.run(&[action]).is_err());
        let report = limited.road.take().unwrap().finish(None);
        assert_eq!(report.last_observed_frame, Some(42));
        assert!(!report.interrupted);
        assert_eq!(script.frames, 2);
        assert_eq!(script.presses, [1]);
    }
    #[test]
    fn refused_schedule_never_sends_a_prefix_or_allows_a_retry() {
        let mut script = Script::new([], overworld(vec![], 0));
        let mut limited = Limited {
            road: None,
            inner: &mut script,
            remaining: 5,
        };
        let action = Segment { keys: 1, frames: 2 };
        limited.run(std::slice::from_ref(&action)).unwrap();
        assert!(limited.run(&[action, action]).is_err());
        assert!(limited.run(&[action]).is_err());
        assert_eq!(script.frames, 2);
        assert_eq!(script.presses, [1]);
    }
    #[test]
    fn restored_map_gets_one_budgeted_neutral_wait_and_full_revalidation() {
        let mut missing = overworld(vec![], 0);
        missing.game_id = crate::game::Game::Crystal.id().into();
        missing.location = None;
        missing.frame = 2;
        let mut ready = missing.clone();
        ready.frame = 6;
        ready.story_facts = Some(facts(true, false));
        ready.location = Some(crate::observation::Location {
            map_group: Some(11),
            map_id: 3,
            map: None,
            x: 0,
            y: 0,
        });
        let check = |end, budget, frames, success| {
            let mut driver = Script::new([missing.clone()], end);
            let result = execute(
                &mut driver,
                "C1",
                budget,
                |_, _| panic!(),
                |_, _, _, _| panic!(),
            );
            assert_eq!(result.is_ok(), success);
            assert_eq!(driver.frames, frames);
            assert!(driver.presses.is_empty());
        };
        check(ready.clone(), 6, 6, true);
        check(ready.clone(), 5, 2, false);
        check(
            Observation {
                frame: 6,
                ..missing.clone()
            },
            100,
            6,
            false,
        );
        check(
            Observation {
                frame: 2,
                ..ready.clone()
            },
            100,
            6,
            false,
        );
        check(
            Observation {
                scene: Scene::Battle,
                ..ready
            },
            100,
            6,
            false,
        );
    }
    #[test]
    fn wrong_game_and_wrong_map_never_press_a_button() {
        let graph = WorldGraph::from_nodes(vec![]).unwrap();
        for game in [crate::game::Game::Yellow, crate::game::Game::Crystal] {
            let mut obs = overworld(vec![], 0);
            obs.game_id = game.id().into();
            obs.story_facts = Some(facts(false, false));
            let mut driver = Script::new([], obs);
            assert!(
                run_goldenrod(
                    &mut driver,
                    &graph,
                    &GoldenrodSettings::default(),
                    "C1",
                    500
                )
                .is_err()
            );
            assert_eq!(driver.frames, 2);
            assert!(driver.presses.is_empty());
        }
    }
}
