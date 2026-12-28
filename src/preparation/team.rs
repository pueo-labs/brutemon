//! Compare a requested roster with one observed Crystal party.
use super::*;
use crate::{observation::Pokemon, search::Target};
use serde::Deserialize;
/// Maximum nickname length supported by Gen 1 and Gen 2 games.
pub const MAX_NICKNAME_LEN: usize = 10;
/// Format a nickname input for Gen 1/2 starter naming. Empty returns empty
/// (meaning keep the game's default species name).
pub fn sanitize_nickname(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.chars().count() > MAX_NICKNAME_LEN {
        return Err(format!("Nickname must be at most {MAX_NICKNAME_LEN} characters").into());
    }
    for ch in trimmed.chars() {
        let supported =
            ch.is_ascii_alphabetic() || ch == ' ' || ch == '-' || ch == '!' || ch == '?';
        if !supported {
            return Err(format!(
                "Nickname character '{ch}' is not supported (use letters, spaces, -, !, or ?)"
            )
            .into());
        }
    }
    Ok(trimmed.to_owned())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    species: String,
    nickname: Option<String>,
    level: u8,
    target: String,
}

#[derive(Debug, Serialize)]
struct Goal {
    species: &'static str,
    dex: u8,
    nickname: Option<String>,
    level: u8,
    minimum: Target,
    matching_dv_spreads: u32,
}

pub struct Roster(Vec<Goal>);

pub(crate) fn crystal_target(text: &str) -> Result<Target> {
    Ok(match text {
        "any" => Target::parse("0,0,0,0")?,
        "perfect-shiny" => Target::perfect(Game::Crystal),
        "perfect-dvs" => Target::parse("15,15,15,15")?,
        other => Target::parse(other)?,
    })
}

impl Roster {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let requests: Vec<Request> = serde_json::from_slice(bytes)?;
        if !(1..=6).contains(&requests.len()) {
            return Err("Request one to six team members".into());
        }
        let mut goals = Vec::new();
        for request in requests {
            let dex = (1..=251)
                .find(|&n| species_name(n).eq_ignore_ascii_case(request.species.trim()))
                .ok_or_else(|| format!("Unknown Crystal species: {}", request.species))?;
            if !(1..=100).contains(&request.level) {
                return Err("Level must be from 1 to 100".into());
            }
            let nickname = request
                .nickname
                .as_deref()
                .map(sanitize_nickname)
                .transpose()?;
            if nickname.as_deref() == Some("") {
                return Err("Omit the nickname or provide a name".into());
            }
            let minimum = crystal_target(&request.target)?;
            goals.push(Goal {
                species: species_name(dex),
                dex,
                nickname,
                level: request.level,
                minimum,
                matching_dv_spreads: (0..=u16::MAX)
                    .filter(|v| minimum.met(&crate::game::Dvs::from_packed(v.to_be_bytes())))
                    .count() as u32,
            });
        }
        Ok(Self(goals))
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Need {
    CheckStorageOrAcquire,
    CheckNickname,
    CheckRenameEligibility,
    Evolve,
    Train,
}

#[derive(Debug, Serialize)]
pub struct MemberAdvice {
    goal: Goal,
    party_slot: Option<usize>,
    current_species: Option<&'static str>,
    current_level: Option<u8>,
    evolution_levels: Vec<u8>,
    direct_wild_periods: Vec<crate::observation::TimeOfDay>,
    levels_needed: Option<u8>,
    current_nickname: Option<String>,
    current_dvs: Option<crate::game::Dvs>,
    compatible_hms: Vec<&'static str>,
    needs: Vec<Need>,
    wild_search: Option<Advice>,
}

impl Goal {
    // Earliest possible level for each remaining Crystal starter evolution.
    // A missed evolution needs another level, even past its normal threshold.
    fn evolution_levels(&self, mon: &Pokemon) -> Option<Vec<u8>> {
        let mut species = mon.species_index;
        let mut level = mon.level;
        let mut steps = Vec::new();
        while species != self.dex {
            let threshold = match species {
                152 => 16,
                153 => 32,
                155 => 14,
                156 => 36,
                158 => 18,
                159 => 30,
                _ => return None,
            };
            level = threshold.max(level + 1);
            if level > 100 {
                return None;
            }
            steps.push(level);
            species += 1;
        }
        Some(steps)
    }

    fn name_matches(&self, mon: &Pokemon) -> bool {
        self.nickname.is_none() || self.nickname == mon.nickname
    }
}

// Search all valid assignments, including leaving a request vacant.
// Six slots bound the search. Prefer more eligible members, then more
// restrictive DV targets, finished goals, names, less training and stronger DVs.
fn assign(goals: &[Goal], party: &[Pokemon]) -> Vec<Option<usize>> {
    #[derive(Default, Ord, PartialOrd, Eq, PartialEq, Clone, Copy)]
    struct Score {
        matched: u8,
        specificity: i32,
        finished: u8,
        named: u8,
        training: i16,
        strength: u32,
    }
    fn visit(
        goals: &[Goal],
        party: &[Pokemon],
        slots: &mut Vec<Option<usize>>,
        score: Score,
        best: &mut Option<(Score, Vec<Option<usize>>)>,
    ) {
        let Some((goal, rest)) = goals.split_first() else {
            if best.as_ref().is_none_or(|(old, _)| score > *old) {
                *best = Some((score, slots.clone()));
            }
            return;
        };
        for (i, m) in party.iter().enumerate() {
            if m.egg || slots.contains(&Some(i)) || !goal.minimum.met(&m.dvs) {
                continue;
            }
            let Some(steps) = goal.evolution_levels(m) else {
                continue;
            };
            let named = goal.name_matches(m);
            let short = goal
                .level
                .max(steps.last().copied().unwrap_or(0))
                .saturating_sub(m.level);
            let next = Score {
                matched: score.matched + 1,
                specificity: score.specificity - goal.matching_dv_spreads as i32,
                finished: score.finished + u8::from(named && short == 0),
                named: score.named + u8::from(named && goal.nickname.is_some()),
                training: score.training - i16::from(short),
                strength: score.strength + crate::search::score(&m.dvs).0,
            };
            slots.push(Some(i));
            visit(rest, party, slots, next, best);
            slots.pop();
        }
        slots.push(None);
        visit(rest, party, slots, score, best);
        slots.pop();
    }
    let mut best = None;
    visit(goals, party, &mut vec![], Score::default(), &mut best);
    best.expect("leaving every request vacant is always possible")
        .1
}

impl Planner {
    pub fn team(&self, obs: &Observation, limits: &Capabilities, roster: Roster) -> Result<Advice> {
        let start = self.start(obs, limits)?;
        let party = obs.party.as_deref().ok_or("Unread party")?;
        for m in party.iter().filter(|m| !m.egg) {
            let d = m.dvs;
            if !(1..=100).contains(&m.level)
                || [d.attack, d.defense, d.speed, d.special]
                    .iter()
                    .any(|&v| v > 15)
                || d != crate::game::Dvs::from_packed([
                    d.attack << 4 | d.defense,
                    d.speed << 4 | d.special,
                ])
                || m.shiny.is_some_and(|s| s != crate::game::gen2_shiny(&d))
            {
                return Err("Inconsistent Crystal party member".into());
            }
        }
        let slots = assign(&roster.0, party);
        let mut requested = Vec::new();
        for (goal, slot) in roster.0.into_iter().zip(slots) {
            let member = slot.map(|i| &party[i]);
            let mut needs = vec![];
            let evolution_levels = member
                .and_then(|m| goal.evolution_levels(m))
                .unwrap_or_default();
            let required_level = goal
                .level
                .max(evolution_levels.last().copied().unwrap_or(0));
            use crate::observation::TimeOfDay::*;
            let direct_wild_periods = [Morning, Day, Night]
                .into_iter()
                .filter(|&t| self.habitats.encounters(t).any(|e| e.species == goal.dex))
                .collect();
            let wild_search = if let Some(m) = member {
                if !goal.name_matches(m) {
                    needs.push(if m.nickname.is_some() {
                        Need::CheckRenameEligibility
                    } else {
                        Need::CheckNickname
                    });
                }
                if !evolution_levels.is_empty() {
                    needs.push(Need::Evolve);
                }
                if m.level < required_level {
                    needs.push(Need::Train);
                }
                None
            } else {
                needs.push(Need::CheckStorageOrAcquire);
                Some(self.habitat(obs, &start, None, |species| species == goal.dex)?)
            };
            let compatible_hms = PROTECTED_HM_MOVES
                .iter()
                .filter(|&&id| self.habitats.can_learn(goal.dex, id) == Some(true))
                .filter_map(|&id| crate::game::move_data(Game::Crystal, id).map(|m| m.name))
                .collect();
            requested.push(MemberAdvice {
                party_slot: slot.map(|i| i + 1),
                current_species: member.map(|m| species_name(m.species_index)),
                evolution_levels,
                direct_wild_periods,
                current_level: member.map(|m| m.level),
                levels_needed: member.map(|m| required_level.saturating_sub(m.level)),
                current_nickname: member.and_then(|m| m.nickname.clone()),
                current_dvs: member.map(|m| m.dvs),
                goal,
                compatible_hms,
                needs,
                wild_search,
            });
        }
        Ok(Advice::Team {
            targets_met: requested.iter().all(|m| m.needs.is_empty()),
            requested,
            party_full: party.len() == 6,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mon;

    fn roster(json: &str) -> Roster {
        Roster::parse(json.as_bytes()).unwrap()
    }

    #[test]
    fn rejects_unusable_requests_before_play() {
        for invalid in [
            "[]",
            r#"[{"species":"Unknown","level":10,"target":"any"}]"#,
            r#"[{"species":"Krabby","level":0,"target":"any"}]"#,
            r#"[{"species":"Krabby","level":101,"target":"any"}]"#,
            r#"[{"species":"Krabby","level":5,"target":"shiny:15,11,10,10"}]"#,
            r#"[{"species":"Krabby","level":5,"target":"any","shiny":true}]"#,
            r#"[{"species":"Krabby","level":5,"target":"any","nickname":"012"}]"#,
            r#"[{"species":"Krabby","level":5,"target":"any","nickname":"abcdefghijk"}]"#,
        ] {
            assert!(Roster::parse(invalid.as_bytes()).is_err(), "{invalid}");
        }
        let member = r#"{"species":"Pidgey","level":1,"target":"any"}"#;
        for n in [6, 7] {
            let json = format!("[{}]", vec![member; n].join(","));
            assert_eq!(Roster::parse(json.as_bytes()).is_ok(), n == 6);
        }
    }

    #[test]
    fn a_flexible_slot_must_not_take_the_only_perfect_shiny() {
        let goals = roster(
            r#"[{"species":"pidgey","level":3,"target":"any"},
        {"species":"PIDGEY","level":3,"target":"perfect-shiny"}]"#,
        );
        let shiny = mon(16, [0xfa, 0xaa], 10);
        let mut egg = mon(16, [0xff, 0xff], 10);
        egg.egg = true;
        assert_eq!(
            assign(
                &goals.0,
                &[shiny.clone(), egg.clone(), mon(16, [0xff, 0xff], 10)]
            ),
            [Some(2), Some(0)]
        );
        assert_eq!(assign(&goals.0, &[egg]), [None, None]);
        assert_eq!(
            assign(&goals.0, std::slice::from_ref(&shiny)),
            [None, Some(0)]
        );
        let mut reversed = goals.0;
        reversed.reverse();
        assert_eq!(assign(&reversed, &[shiny]), [Some(0), None]);
    }

    #[test]
    fn starter_evolution_needs_room_for_each_step() {
        for (species, goal, levels) in [
            (152, "Meganium", [16, 32]),
            (155, "Typhlosion", [14, 36]),
            (158, "Feraligatr", [18, 30]),
        ] {
            let goals = roster(&format!(
                r#"[{{"species":"{goal}","level":100,"target":"any"}}]"#
            ));
            let g = &goals.0[0];
            let mut m = mon(species, [0, 0], 20);
            assert_eq!(g.evolution_levels(&m), Some(levels.to_vec()));
            m.level = 98;
            assert_eq!(g.evolution_levels(&m), Some(vec![99, 100]));
            m.level = 99;
            assert_eq!(assign(&goals.0, &[m]), [None]);
        }
    }

    #[test]
    fn names_and_training_use_the_same_member_and_slot() {
        let goals = roster(
            r#"[{"species":"Pidgey","level":5,"target":"perfect-dvs","nickname":"SKY"},
        {"species":"Pidgey","level":100,"target":"any"}]"#,
        );
        let mut first = mon(16, [0xff, 0xff], 10);
        first.level = 100;
        let mut second = first.clone();
        second.nickname = Some("SKY".into());
        second.level = 6;
        assert_eq!(assign(&goals.0, &[first, second]), [Some(1), Some(0)]);
    }
}
