//! Reconcile a campaign goal against observed proofs after every milestone.
//! Only a game adapter owns movement, dialogue and battle choices.
use crate::{
    Result,
    campaign::{MilestoneSpec, MilestoneStatus, evaluate_campaign, validate_campaign},
    game::crystal_campaign::CRYSTAL_CAMPAIGN,
    goldenrod::{self, BottleReport, Episode2Report, GoldenrodSettings},
    observation::{Observation, SCHEMA_VERSION, Scene},
    protocol::Segment,
    routine::Driver,
    story::StoryFacts,
    world::WorldGraph,
};
use serde::Serialize;
use std::collections::BTreeSet;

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
    inner: &'a mut D,
    remaining: u64,
}
impl<D: Driver> Driver for Limited<'_, D> {
    fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
        let cost = segments.iter().map(|s| u64::from(s.frames)).sum::<u64>();
        if cost > self.remaining || self.remaining == 0 {
            self.remaining = 0;
            return Err("Campaign frame budget exhausted".into());
        }
        self.remaining -= cost;
        self.inner.run(segments)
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
}

#[derive(Debug, Serialize)]
pub struct RunReport {
    pub goal: String,
    /// Only milestones completed by this invocation, in execution order.
    pub completed: Vec<String>,
    pub frames: u64,
    pub badge: Option<Episode2Report>,
    pub bottle: Option<BottleReport>,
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

/// The callback may record a checkpoint after proof. It must not advance
/// the game or change ownership.
pub fn run_with_checkpoints<D: Driver>(
    driver: &mut D,
    graph: &WorldGraph,
    settings: &GoldenrodSettings,
    goal: &str,
    budget: u64,
    mut checkpoint: impl FnMut(&mut D, &str) -> Result<()>,
) -> Result<(Observation, RunReport)> {
    if !matches!(goal, "C1" | "C2") {
        return Err("Expected C1 or C2".into());
    }
    let mut runner = CampaignRunner::new(CRYSTAL_CAMPAIGN, goal)?;
    let mut report = RunReport {
        goal: goal.into(),
        completed: vec![],
        frames: 0,
        badge: None,
        bottle: None,
    };
    let mut driver = Limited {
        inner: driver,
        remaining: budget,
    };
    let mut obs = driver.run(&[Segment { keys: 0, frames: 2 }])?;
    loop {
        if obs.schema_version != SCHEMA_VERSION
            || obs.scene != Scene::Overworld
            || obs.battle.is_some()
            || obs.unknown.contains_key("battle")
            || !goldenrod::supported_start(&obs)
        {
            return Err("Expected a Crystal overworld checkpoint in the Goldenrod area".into());
        }
        let facts = obs.story_facts.as_ref().ok_or("Missing campaign facts")?;
        let next = runner.advance(facts)?;
        if let Some(previous) = report.completed.last() {
            checkpoint(driver.inner, previous)?;
        }
        let Some(id) = next else {
            report.frames = budget - driver.remaining;
            return Ok((obs, report));
        };
        let before = obs.frame;
        match id {
            "C1" => {
                let (after, badge) = goldenrod::reach_plain_badge(&mut driver, graph, settings)?;
                obs = after;
                report.badge = Some(badge);
            }
            "C2" => {
                let (after, bottle) =
                    goldenrod::collect_squirtbottle(&mut driver, graph, settings)?;
                obs = after;
                report.bottle = Some(bottle);
            }
            _ => return Err("Unsupported Goldenrod milestone".into()),
        }
        if obs.frame <= before {
            return Err("Stale campaign observation".into());
        }
        report.completed.push(id.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_facts::JOHTO_BADGE_PLAIN,
        testkit::{Script, overworld},
    };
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
    fn refused_schedule_never_sends_a_prefix_or_allows_a_retry() {
        let mut script = Script::new([], overworld(vec![], 0));
        let mut limited = Limited {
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
