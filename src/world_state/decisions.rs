//! Read-only local advice for a verified Crystal overworld decision. Only the
//! host constructs a context. Nothing here opens a provider or executes a skill.
use super::{Cursor, World};
use crate::{
    Result,
    eval::MAX_REPLY_LATENCY_MS,
    game::{self, Game, methods},
    observation::{Observation, Scene},
    skill::{self, HuntMethod, Milestone, OfferedSkill, Skill, SkillContext},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

const MAX_REPLY: usize = 512;
const MAX_STATE: usize = 8192;
const QUESTION: &str = "Choose only an eligible option for safe progress within the remaining frame budget. A null estimate means unknown cost. This is advice only.";

/// The host supplies the current worker cursor and observation together. Use
/// a different stream on each worker launch and advance sequence on each turn.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub cursor: &'a Cursor,
    pub observation: &'a Observation,
    pub skills: &'a SkillContext,
    pub goal: Milestone,
    pub remaining_frames: u64,
}

#[derive(PartialEq, Eq)]
struct Snapshot {
    // Private comparison only. Never include this fingerprint in either prompt.
    binding: String,
    state: String,
    menu: Vec<OfferedSkill>,
    remaining_frames: u64,
}

impl Snapshot {
    // Keep the menu's original indices even when the remaining budget rules
    // out an estimate. As in the script, a missing estimate stays unknown.
    fn eligible(&self, index: usize) -> bool {
        self.menu.get(index).is_some_and(|option| {
            option
                .cost
                .frames_estimate
                .is_none_or(|n| n <= self.remaining_frames)
        })
    }

    fn options(&self) -> Vec<Value> {
        self.menu
            .iter()
            .enumerate()
            .map(|(i, skill)| option(i, skill, self.eligible(i)))
            .collect()
    }

    fn capture(context: Context<'_>) -> Result<Self> {
        let Context {
            cursor,
            observation: obs,
            skills,
            goal,
            remaining_frames,
        } = context;
        if remaining_frames == 0
            || skills.takeover_requested
            || skills.save_revision != Some(cursor.revision)
            || obs.game_id != Game::Crystal.id()
            || obs.scene != Scene::Overworld
            || obs.menu.is_some()
            || obs.battle.is_some()
        {
            return Err("Skill advice needs an active Crystal overworld turn and budget".into());
        }
        skills.settings.check()?;
        let world = World::capture(cursor.clone(), obs)?;
        let sections = &world.sections;
        let location = obs.location.as_ref().ok_or("Missing skill position")?;
        let map = location.map.as_deref().ok_or("Missing skill map")?;
        let party = obs.party.as_ref().ok_or("Missing party")?;
        if location
            .map_group
            .and_then(|g| methods::map_name(g, location.map_id))
            != Some(map)
            || sections["map"]["name"] != map
            || sections["position"].is_null()
            || sections["battle"]["active"] != false
            || sections["player"]["badges"]["johto"].is_null()
            || sections["progress"]["story"].is_null()
            || sections["inventory"]["balls"].is_null()
            || sections["inventory"]["key_items"].is_null()
            || obs.bag.is_none()
            || obs.player.is_none()
            || [
                "scene", "bag", "player", "party", "story", "location", "battle",
            ]
            .iter()
            .any(|key| obs.unknown.contains_key(*key))
            || party.is_empty()
            || party.len() > 6
            || party.iter().all(|m| m.egg)
            || party.iter().enumerate().any(|(i, m)| {
                !m.egg
                    && (!(1..=251).contains(&m.species_index)
                        || !(1..=100).contains(&m.level)
                        || sections["party_status"][i]["status"].is_null())
            })
        {
            return Err("Missing or inconsistent information for skill advice".into());
        }
        let menu = skill::available_skills_with(obs, skills, Some(goal));
        if !(2..=8).contains(&menu.len()) {
            return Err("No verified skill choice available".into());
        }
        // Project only reviewed sections from this freshly captured world.
        // Never accept a caller's serialized sections or a caller's option list.
        let state = serde_json::to_string(&json!({
            "schema_version":1, "goal":goal, "remaining_frames":remaining_frames,
            "scene":sections["scene"], "map":sections["map"], "position":sections["position"],
            "calendar":sections["calendar"],
            "badges":sections["player"]["badges"], "story":sections["progress"]["story"],
            "roster":sections["roster"], "party_status":sections["party_status"],
            "balls":sections["inventory"]["balls"], "key_items":sections["inventory"]["key_items"],
            "authorizes_input":false,
        }))?;
        if state.len() > MAX_STATE {
            return Err("Skill decision exceeds the state limit".into());
        }
        // A field can affect eligibility even if omitted from the prompt.
        let binding = game::sha256(&serde_json::to_vec(&(
            cursor,
            obs,
            skills.settings,
            &skills.memory,
            skills.starter,
            &skills.base_checkpoint,
            skills.search_attempts,
            skills.search_driver_available,
        ))?);
        let snapshot = Self {
            binding,
            state,
            menu,
            remaining_frames,
        };
        if !(0..snapshot.menu.len()).any(|i| snapshot.eligible(i)) {
            return Err("No offered skills fit the remaining budget".into());
        }
        Ok(snapshot)
    }
}

// Only closed enums, vetted map numbers and estimates. Never serialize an
// OfferedSkill directly: targets, reasons and labels can contain private data.
fn option(index: usize, offered: &OfferedSkill, eligible: bool) -> Value {
    let detail = match &offered.skill {
        Skill::Train { target_level } => json!(target_level),
        Skill::BeatGym { gym } => json!(gym),
        Skill::Travel { destination } => json!(methods::map_key(destination)),
        Skill::FindStarter { starter } | Skill::StoryTo { starter, .. } => json!(starter),
        Skill::AnswerMove { move_id } => json!(move_id),
        Skill::Hunt { method } => json!(match method {
            HuntMethod::WildGrass { .. } => "grass",
            HuntMethod::Fishing { .. } => "fishing",
            HuntMethod::Headbutt { .. } => "headbutt",
            HuntMethod::OddEgg => "odd_egg",
        }),
        Skill::Catch | Skill::Save | Skill::Heal | Skill::HandBack { .. } => Value::Null,
    };
    json!({"option_index":index,"skill":offered.skill.name(),"detail":detail,
        "risk":offered.risk,"estimated_frames":offered.cost.frames_estimate,
        "eligible":eligible,"authorizes_input":false})
}

/// Single-use, locally held decision. Neither a token nor a serialized world
/// can be used to reconstruct one.
pub struct Decision {
    snapshot: Snapshot,
    id: String,
    started: Instant,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    decision_id: String,
    option_index: usize,
}

#[derive(Debug, Serialize)]
pub struct Suggestion {
    pub option_index: usize,
    pub skill_name: &'static str,
    pub authorizes_input: bool,
}

impl Decision {
    pub fn capture(context: Context<'_>) -> Result<Self> {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let snapshot = Snapshot::capture(context)?;
        let serial = SERIAL
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| "Decision sequence exhausted")?;
        let id = game::sha256(&serde_json::to_vec(&(
            "skill-advice-v1",
            context.cursor,
            serial,
            &snapshot.state,
            snapshot.options(),
        ))?);
        Ok(Self {
            snapshot,
            id,
            started: Instant::now(),
        })
    }

    pub fn decision_id(&self) -> &str {
        &self.id
    }

    pub fn options(&self) -> Vec<Value> {
        self.snapshot.options()
    }

    pub(crate) fn eligible(&self, index: usize) -> bool {
        self.snapshot.eligible(index)
    }

    pub fn option_count(&self) -> usize {
        self.snapshot.menu.len()
    }

    pub(crate) fn remaining_time(&self) -> Result<Duration> {
        Duration::from_millis(MAX_REPLY_LATENCY_MS)
            .checked_sub(self.started.elapsed())
            .filter(|remaining| !remaining.is_zero())
            .ok_or_else(|| "Skill suggestion timed out".into())
    }

    pub fn ollama_prompt(&self) -> String {
        format!(
            "{QUESTION}\nState: {}\nOptions: {}\nReply only as JSON {{\"decision_id\":\"{}\",\"option_index\":N}}.",
            self.snapshot.state,
            Value::Array(self.options()),
            self.id
        )
    }

    pub fn nanojev_request(&self) -> Result<Vec<u8>> {
        let criteria: serde_json::Map<_, _> = self
            .options()
            .into_iter()
            .enumerate()
            .map(|(i, value)| (format!("action_{i}"), Value::String(value.to_string())))
            .collect();
        serde_json::to_vec(&json!({"states":[{"id":self.id,"state":self.snapshot.state,
            "questions":{"action":{"type":"choice","instructions":QUESTION,"criteria":criteria}}}]}))
            .map_err(Into::into)
    }

    pub(crate) fn parse_index(&self, reply_json: &[u8]) -> Result<usize> {
        if reply_json.len() > MAX_REPLY {
            return Err("Oversized skill suggestion".into());
        }
        if reply_json.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
            return Err("Expected a skill suggestion object".into());
        }
        let reply: Reply =
            serde_json::from_slice(reply_json).map_err(|_| "Malformed skill suggestion")?;
        if reply.decision_id != self.id || !self.eligible(reply.option_index) {
            return Err("Unmatched skill suggestion".into());
        }
        Ok(reply.option_index)
    }

    /// Accept only normalized decision_id and option_index JSON after provider
    /// envelope validation. Consume even a failed attempt. Time comes from
    /// the host, never from the provider's reply.
    pub fn validate(self, fresh: Context<'_>, reply_json: &[u8]) -> Result<Suggestion> {
        let option_index = self.parse_index(reply_json)?;
        self.remaining_time()?;
        if Snapshot::capture(fresh)? != self.snapshot {
            return Err("Stale skill suggestion".into());
        }
        self.remaining_time()?;
        let option = &self.snapshot.menu[option_index];
        Ok(Suggestion {
            option_index,
            skill_name: option.skill.name(),
            authorizes_input: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{control::Owner, observation::Story, road::tests::standing};

    struct Turn {
        cursor: Cursor,
        obs: Observation,
        skills: SkillContext,
    }

    impl Turn {
        fn new() -> Self {
            let mut obs = standing("VIOLET_CITY", 20, 20, 20, 3000);
            obs.frame = 120;
            obs.story = Some(Story {
                gave_mystery_egg: true,
                ..Story::default()
            });
            let cursor = Cursor {
                stream_id: "private-worker".into(),
                sequence: 2,
                game_id: obs.game_id.clone(),
                owner: Owner::Agent,
                revision: 3,
                epoch: 4,
                frame: obs.frame,
                policy: obs.policy,
            };
            let skills = SkillContext {
                save_revision: Some(cursor.revision),
                ..SkillContext::default()
            };
            Self {
                cursor,
                obs,
                skills,
            }
        }

        fn context(&self) -> Context<'_> {
            Context {
                cursor: &self.cursor,
                observation: &self.obs,
                skills: &self.skills,
                goal: Milestone::ZephyrBadge,
                remaining_frames: 100_000,
            }
        }
    }

    fn reply(d: &Decision, index: usize) -> Vec<u8> {
        serde_json::to_vec(&json!({"decision_id":d.decision_id(),"option_index":index})).unwrap()
    }

    #[test]
    fn both_renderers_use_the_same_sanitized_state_and_reoffered_skills() {
        let mut t = Turn::new();
        let player = t.obs.player.as_mut().unwrap();
        player.name = "hidden-player".into();
        player.trainer_id = 54321;
        t.obs.screen_text = Some(vec!["hidden-dialogue".into()]);
        let member = &mut t.obs.party.as_mut().unwrap()[0];
        member.nickname = Some("hidden-nickname".into());
        member.species = Some("hidden-species".into());
        t.skills.base_checkpoint = Some("hidden-save".into());
        let context = t.context();
        let d = Decision::capture(context).unwrap();
        let prompt = d.ollama_prompt();
        let body = String::from_utf8(d.nanojev_request().unwrap()).unwrap();
        for wire in [&prompt, &body] {
            assert!(wire.len() < 16 * 1024);
            assert!(wire.contains(d.decision_id()));
            for forbidden in [
                "private-worker",
                "hidden-",
                "trainer_id",
                "dvs",
                "nickname",
                "save_revision",
                "screen_text",
            ] {
                assert!(!wire.contains(forbidden));
            }
        }
        let request: Value = serde_json::from_str(&body).unwrap();
        let state = &request["states"][0];
        let text = state["state"].as_str().unwrap();
        assert!(prompt.contains(text));
        let facts: Value = serde_json::from_str(text).unwrap();
        assert_eq!(facts["remaining_frames"], context.remaining_frames);
        assert_eq!(facts["authorizes_input"], false);
        let choices = state["questions"]["action"]["criteria"]
            .as_object()
            .unwrap();
        let menu = skill::available_skills_with(&t.obs, &t.skills, Some(context.goal));
        assert_eq!(choices.len(), menu.len());
        for (i, item) in menu.iter().enumerate() {
            let label = choices[&format!("action_{i}")].as_str().unwrap();
            assert!(prompt.contains(label));
            let entry: Value = serde_json::from_str(label).unwrap();
            assert_eq!(entry["skill"], item.skill.name());
            assert_eq!(entry["option_index"], i);
            let decision = Decision::capture(context).unwrap();
            let raw = reply(&decision, i);
            let seen = decision.validate(context, &raw).unwrap();
            assert_eq!(seen.option_index, i);
            assert_eq!(seen.skill_name, item.skill.name());
            assert!(!seen.authorizes_input);
        }
    }

    #[test]
    fn delayed_suggestions_expire_on_every_boundary_even_with_identical_menu() {
        let t = Turn::new();
        let reject = |fresh: Context<'_>| {
            let d = Decision::capture(t.context()).unwrap();
            let raw = reply(&d, 0);
            assert!(d.validate(fresh, &raw).is_err());
        };
        for change in [
            |t: &mut Turn| t.cursor.stream_id.push('x'),
            |t: &mut Turn| t.cursor.sequence += 1,
            |t: &mut Turn| t.cursor.epoch += 1,
            |t: &mut Turn| t.cursor.owner = Owner::Manual,
            |t: &mut Turn| {
                t.cursor.revision += 1;
                t.skills.save_revision = Some(t.cursor.revision);
            },
            |t: &mut Turn| {
                t.cursor.frame += 1;
                t.obs.frame += 1;
            },
            |t: &mut Turn| t.obs.party.as_mut().unwrap()[0].hp -= 1,
            |t: &mut Turn| t.obs.player.as_mut().unwrap().trainer_id += 1,
            |t: &mut Turn| t.skills.takeover_requested = true,
            |t: &mut Turn| t.skills.settings.heal_below_percent += 1,
        ] {
            let mut next = Turn::new();
            change(&mut next);
            reject(next.context());
        }
        reject(Context {
            remaining_frames: 99_999,
            ..t.context()
        });
        reject(Context {
            goal: Milestone::PokeBalls,
            ..t.context()
        });
        let mut d = Decision::capture(t.context()).unwrap();
        let raw = reply(&d, 0);
        d.started -= Duration::from_millis(MAX_REPLY_LATENCY_MS + 1);
        assert!(d.validate(t.context(), &raw).is_err());
        let mut d = Decision::capture(t.context()).unwrap();
        let raw = reply(&d, 0);
        d.snapshot.menu.swap(0, 1);
        assert!(d.validate(t.context(), &raw).is_err());
    }

    #[test]
    fn missing_and_contradictory_state_never_reaches_a_provider() {
        for change in [
            |t: &mut Turn| t.obs.scene = Scene::Unknown,
            |t: &mut Turn| t.obs.party = None,
            |t: &mut Turn| t.obs.location = None,
            |t: &mut Turn| t.obs.location.as_mut().unwrap().map = Some("OTHER".into()),
            |t: &mut Turn| t.obs.story = None,
            |t: &mut Turn| t.obs.bag = None,
            |t: &mut Turn| t.obs.player = None,
            |t: &mut Turn| {
                t.obs.unknown.insert("party".into(), "unread".into());
            },
            |t: &mut Turn| t.cursor.owner = Owner::Paused,
            |t: &mut Turn| t.cursor.frame += 1,
            |t: &mut Turn| t.skills.save_revision = None,
        ] {
            let mut t = Turn::new();
            change(&mut t);
            assert!(Decision::capture(t.context()).is_err());
        }
        let t = Turn::new();
        assert!(
            Decision::capture(Context {
                remaining_frames: 0,
                ..t.context()
            })
            .is_err()
        );
    }

    #[test]
    fn untrusted_or_over_budget_replies_never_become_suggestions() {
        let t = Turn::new();
        let context = t.context();
        for raw in [
            "{}",
            r#"["ID",0]"#,
            r#"{"decision_id":"ID","option_index":0,"option_index":1}"#,
            r#"{"decision_id":"ID","option_index":0,"skill":"save"}"#,
            r#"{"decision_id":"ID","option_index":8}"#,
            r#"{"decision_id":"ID","option_index":-1}"#,
            &" ".repeat(MAX_REPLY + 1),
        ] {
            let d = Decision::capture(context).unwrap();
            let bytes = raw.replace("ID", d.decision_id());
            assert!(d.validate(context, bytes.as_bytes()).is_err());
        }
        let stale = reply(&Decision::capture(context).unwrap(), 0);
        assert!(
            Decision::capture(context)
                .unwrap()
                .validate(context, &stale)
                .is_err()
        );
        let tight = Context {
            remaining_frames: 1,
            ..context
        };
        let d = Decision::capture(tight).unwrap();
        let save = d
            .snapshot
            .menu
            .iter()
            .position(|o| o.skill == Skill::Save)
            .unwrap();
        let options = d.options();
        assert_eq!(options[save]["option_index"], save);
        assert_eq!(options[save]["eligible"], false);
        assert_eq!(options[save]["authorizes_input"], false);
        let stand_down = d
            .snapshot
            .menu
            .iter()
            .position(|o| matches!(o.skill, Skill::HandBack { .. }))
            .unwrap();
        assert!(stand_down > save);
        assert_eq!(options[stand_down]["option_index"], stand_down);
        assert_eq!(options[stand_down]["eligible"], true);
        let raw = reply(&d, save);
        assert!(d.validate(tight, &raw).is_err());
    }
}
