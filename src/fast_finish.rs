//! Read-only triage for a first Hall of Fame finish. Order recovery checks
//! before story objectives, then prefer a local objective within an episode.
//! No live reachability, elapsed time or route optimality follows from SRAM.

use crate::{
    Result,
    campaign::{MilestoneArc, MilestoneStatus, evaluate_campaign},
    game::{
        self, Game, crystal_campaign::CRYSTAL_CAMPAIGN, crystal_care as care,
        crystal_facts as facts, gen3, methods,
    },
    story::{StoryFacts, read_flag_table},
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Plan {
    pub game_id: &'static str,
    pub goal: &'static str,
    pub state: &'static str,
    pub authorizes_input: bool,
    pub optimality_proven: bool,
    pub context: Context,
    /// Non-egg members only. Slot numbers are one-based in the original party.
    pub team: Vec<Member>,
    pub steps: Vec<Step>,
    pub missing: Vec<&'static str>,
}

#[derive(Debug, Default, Serialize)]
pub struct Context {
    pub map: Option<&'static str>,
    pub saved_position: Option<Position>,
    pub hoenn_badge_mask: Option<u8>,
    pub johto_badge_mask: Option<u8>,
    pub kanto_badge_mask: Option<u8>,
    /// Crystal's Hall of Fame event or the Gen 3 main save game-clear flag.
    /// Does not establish an intact team archive, clock or leaderboard result.
    pub hall_of_fame: Option<bool>,
    /// Ordinary Potions only. Other healing supplies may also be available.
    pub potions: Option<u8>,
    pub milestone: Option<&'static str>,
}

/// Numeric GBA map identity. No claim of passability or current position.
#[derive(Debug, Serialize)]
pub struct Position {
    pub group: u8,
    pub map_id: u8,
    pub x: i16,
    pub y: i16,
}

#[derive(Debug, Serialize)]
pub struct Member {
    pub slot: usize,
    pub species_index: u16,
    pub species: Option<&'static str>,
    pub level: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub moves: Option<Vec<Move>>,
}

#[derive(Debug, Serialize)]
pub struct Move {
    pub id: u16,
    pub name: Option<&'static str>,
    pub pp: u8,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub rank: usize,
    pub id: &'static str,
    pub summary: String,
    pub reason: String,
}

impl Plan {
    fn push(&mut self, id: &'static str, summary: impl Into<String>, reason: impl Into<String>) {
        self.steps.push(Step {
            rank: self.steps.len() + 1,
            id,
            summary: summary.into(),
            reason: reason.into(),
        });
    }
}

/// The caller must bind the exact build to the session. In particular,
/// compatible Gen 1 saves cannot identify which cartridge wrote them.
pub fn plan(game: Game, save: &[u8]) -> Result<Plan> {
    if let Some(warning) = game::other_version(game, save) {
        return Err(warning.into());
    }
    let gba = game
        .gen3()
        .then(|| gen3::saved_progress(game, save))
        .transpose()?;
    let team = if let Some(saved) = &gba {
        saved
            .party
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.member.egg)
            .map(|(i, p)| Member {
                slot: i + 1,
                species_index: p.member.species_index,
                species: None,
                level: p.member.level,
                hp: p.member.hp,
                max_hp: p.member.max_hp,
                moves: gba_moves(p.moves, p.pp, p.pp_bonuses),
            })
            .collect()
    } else {
        game.inspect_save(save)?
            .party
            .into_iter()
            .enumerate()
            .filter(|(_, m)| !m.egg)
            .map(|(i, m)| Member {
                slot: i + 1,
                species_index: m.species_index.into(),
                species: if game.gen1() {
                    game::gen1_species_name(m.species_index)
                } else {
                    Some(methods::species_name(m.species_index))
                },
                level: m.level,
                hp: m.hp,
                max_hp: m.max_hp,
                moves: moves(game, save, i),
            })
            .collect()
    };
    let mut result = Plan {
        game_id: game.id(),
        goal: "first_hall_of_fame",
        state: "needs_evidence",
        authorizes_input: false,
        optimality_proven: false,
        context: Context::default(),
        team,
        steps: vec![],
        missing: vec!["live_position", "current_clock", "route_timings"],
    };

    // Only use offsets within the checksum-covered main blocks. Gen 1's
    // wCurMap ($d35d in observe.rs) maps to $260a in collection.rs.
    let mut conflict = false;
    let story = match game {
        Game::Crystal => {
            let story = crystal_story(save);
            result.context = Context {
                map: methods::map_name(save[0x2843], save[0x2844]),
                johto_badge_mask: story.johto_badges,
                kanto_badge_mask: story.kanto_badges,
                hall_of_fame: story.flag("entered_hall_of_fame"),
                potions: potions(
                    &save[crystal_offset(facts::NUM_ITEMS_ADDR)..],
                    care::ITEM_POTION,
                ),
                ..Context::default()
            };
            Some(story)
        }
        Game::Red | Game::Blue | Game::Yellow => {
            result.context.map = game::gen1_map_name(save[0x260a]);
            result.context.kanto_badge_mask = Some(save[0x2602]);
            result.context.potions = potions(&save[0x25c9..], 0x14);
            None
        }
        Game::Emerald | Game::LeafGreen => {
            let saved = gba.ok_or("Missing Gen 3 save data")?;
            // A checksummed slot can still have uninitialized party data.
            // Do not turn an empty or malformed moveset into progress.
            if let Some(place) = saved
                .place
                .filter(|_| result.team.iter().any(|m| m.moves.is_some()))
            {
                result.context.saved_position = Some(Position {
                    group: place.map.0,
                    map_id: place.map.1,
                    x: place.x,
                    y: place.y,
                });
                if saved.cleared && saved.badges != 0xff {
                    conflict = true;
                    result.missing.push("badges");
                } else {
                    if game == Game::Emerald {
                        result.context.hoenn_badge_mask = Some(saved.badges);
                    } else {
                        result.context.kanto_badge_mask = Some(saved.badges);
                    }
                    result.context.hall_of_fame = Some(saved.cleared);
                }
            } else {
                result.missing.push("badges");
            }
            None
        }
    };
    if story.is_none() {
        result.missing.push("story_flags");
        if result.context.hall_of_fame.is_none() {
            result.missing.push("hall_of_fame");
        }
    }
    if result.context.map.is_none() && result.context.saved_position.is_none() {
        result.missing.push("saved_map");
    }
    if result.context.potions.is_none() {
        result.missing.push("potion_count");
    }
    if result.team.iter().any(|m| m.moves.is_none()) {
        result.missing.push("moves_and_pp");
    }
    if let Some(story) = &story
        && ((result.context.hall_of_fame == Some(true) && story.johto_badges != Some(0xff))
            || (result.context.hall_of_fame == Some(false) && story.kanto_badges != Some(0)))
    {
        result.context.hall_of_fame = None;
        conflict = true;
    }
    if conflict {
        result.missing.push("consistent_progress");
        return Ok(result);
    }
    if result.context.hall_of_fame == Some(true) {
        result.state = "finish_recorded";
        return Ok(result);
    }
    if result.team.is_empty() || (game.gen1() && result.team.iter().any(|m| m.species.is_none())) {
        result.missing.push("identified_non_egg_party");
        return Ok(result);
    }
    if result.team.iter().all(|m| m.hp == 0) {
        result.push(
            "recover_hp",
            "Check where to restore the party before another battle.",
            "Every non-egg member has zero saved HP.",
        );
        return Ok(result);
    }
    if result.team.iter().filter(|m| m.hp > 0).all(|m| {
        m.moves
            .as_ref()
            .is_some_and(|moves| moves.iter().all(|mv| mv.pp == 0))
    }) {
        result.push(
            "recover_pp",
            "Look for a PP refill before the next fight.",
            "Every recorded move on a conscious party member has zero PP.",
        );
    }

    if let Some(story) = story {
        crystal_goal(&mut result, &story);
    } else if let Some(mask) = result
        .context
        .kanto_badge_mask
        .or(result.context.hoenn_badge_mask)
    {
        badge_goal(&mut result, mask);
    } else {
        let check = match game {
            Game::Emerald => {
                "Check Hoenn badges, current town and League record before choosing the next stop."
            }
            _ => {
                "Check Kanto badges, current town and League record before choosing the next stop."
            }
        };
        result.push(
            "verify_progress",
            check,
            "The verified GBA party alone cannot distinguish a first trip from a return visit.",
        );
    }
    Ok(result)
}

fn badge_goal(plan: &mut Plan, mask: u8) {
    const KANTO: [&str; 8] = [
        "Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth",
    ];
    const HOENN: [&str; 8] = [
        "Stone", "Knuckle", "Dynamo", "Heat", "Balance", "Feather", "Mind", "Rain",
    ];
    let (region, badges) = if plan.context.hoenn_badge_mask.is_some() {
        ("Hoenn", HOENN)
    } else {
        ("Kanto", KANTO)
    };
    if mask == 0xff && plan.context.hall_of_fame == Some(false) {
        plan.state = "league_checklist";
        plan.push(
            "check_league_access",
            "Check League access and party recovery before the next challenge.",
            "All eight badges are recorded. The game-clear flag is unset, and the approach is unverified.",
        );
    } else if mask == 0xff {
        plan.push(
            "verify_league",
            "Check whether the League is already complete.",
            "All eight badges are recorded. They cannot establish a first finish.",
        );
    } else {
        let missing: Vec<_> = badges
            .iter()
            .enumerate()
            .filter_map(|(i, name)| (mask & (1 << i) == 0).then_some(*name))
            .collect();
        plan.state = "badge_checklist";
        plan.push(
            "check_badges",
            format!(
                "Check which remaining gyms you can reach. Your card still needs {}.",
                missing.join(", ")
            ),
            format!(
                "{} of eight {region} badges recorded. Story gates and travel costs are unknown.",
                mask.count_ones()
            ),
        );
    }
}

fn crystal_goal(plan: &mut Plan, story: &StoryFacts) {
    let Some(mask) = story.johto_badges else {
        return;
    };
    // Episode 1 uses individual story flags and badges (skill.rs).
    for (done, id, objective) in [
        (
            story.flag("gave_mystery_egg"),
            "mystery_egg",
            "the Mystery Egg errand for Elm",
        ),
        (
            Some(mask & facts::JOHTO_BADGE_ZEPHYR != 0),
            "zephyr",
            "the Zephyr Badge in Violet City",
        ),
        (
            story.flag("cleared_slowpoke_well"),
            "slowpoke_well",
            "the Slowpoke Well rescue",
        ),
        (
            Some(mask & facts::JOHTO_BADGE_HIVE != 0),
            "hive",
            "the Hive Badge in Azalea Town",
        ),
        (
            story.flag("got_hm01_cut"),
            "hm01",
            "HM01 Cut in Ilex Forest",
        ),
    ] {
        match done {
            Some(true) => continue,
            None => plan.missing.push("episode_one_progress"),
            Some(false) => {
                plan.state = "campaign_checklist";
                plan.context.milestone = Some(id);
                plan.push(
                    id,
                    format!("Check progress on {objective}."),
                    "This is the earliest unrecorded Episode 1 checkpoint in the checklist.",
                );
            }
        }
        return;
    }
    let campaign = evaluate_campaign(CRYSTAL_CAMPAIGN, story);
    let map = plan.context.map;
    let unlocked = |id: &str| campaign.unlocked_next.iter().any(|name| name == id);
    let Some(next) = CRYSTAL_CAMPAIGN
        .iter()
        .filter(|m| {
            m.arc == MilestoneArc::Johto
                && !m.optional
                && campaign.statuses.get(m.id) != Some(&MilestoneStatus::Done)
        })
        .min_by_key(|m| {
            (
                m.episode,
                !unlocked(m.id),
                map.is_none_or(|at| !m.key_maps.contains(&at)),
            )
        })
    else {
        plan.missing.push("next_milestone");
        return;
    };
    if !unlocked(next.id) {
        plan.missing.push("milestone_prerequisites");
        return;
    }
    plan.state = "campaign_checklist";
    plan.context.milestone = Some(next.id);
    if next.id == "C23" && plan.team.iter().all(|m| m.moves.is_some()) {
        for (id, name) in [
            (care::MOVE_SURF, "Surf"),
            (care::MOVE_WATERFALL, "Waterfall"),
        ] {
            if !plan
                .team
                .iter()
                .filter_map(|m| m.moves.as_ref())
                .flatten()
                .any(|mv| mv.id == u16::from(id))
            {
                plan.push(
                    if id == care::MOVE_SURF {
                        "check_surf"
                    } else {
                        "check_waterfall"
                    },
                    format!("Check party access to {name} before the League road."),
                    "No saved non-egg party member knows this move. Boxed options are unknown.",
                );
            }
        }
    }
    let reason = match map.filter(|at| next.key_maps.contains(at)) {
        Some(at) => format!(
            "The saved map {at} belongs to this pending episode {} objective.",
            next.episode
        ),
        None => format!(
            "The campaign lists this episode {} objective as pending with recorded prerequisites met. Check access from your current map.",
            next.episode
        ),
    };
    plan.push(
        next.id,
        format!("Check progress toward {}.", next.name),
        reason,
    );
}

// Crystal's main data block starts at player ID ($d47b -> $2009).
// Both the saved map ($dcb5 -> $2843) and party ($dcd7 -> $2865)
// have the same displacement. See observe_crystal.rs and collection.rs.
fn crystal_offset(address: u16) -> usize {
    0x2009 + usize::from(address - 0xd47b)
}
fn crystal_story(save: &[u8]) -> StoryFacts {
    let byte = |addr| save[crystal_offset(addr)];
    let spawn = facts::SPAWN_INDIGO_INDEX;
    StoryFacts {
        flags: read_flag_table(facts::CRYSTAL_FLAGS, |addr| Some(byte(addr))),
        johto_badges: Some(byte(facts::JOHTO_BADGES_ADDR)),
        kanto_badges: Some(byte(facts::KANTO_BADGES_ADDR)),
        pokegear_flags: Some(byte(facts::POKEGEAR_FLAGS_ADDR)),
        indigo_fly_unlocked: Some(
            byte(facts::VISITED_SPAWNS_ADDR + spawn / 8) & (1 << (spawn % 8)) != 0,
        ),
        weekday: None,
    }
}

fn potions(pocket: &[u8], potion: u8) -> Option<u8> {
    let n = usize::from(pocket[0]);
    if n > 20 || pocket[1 + 2 * n] != 0xff {
        return None;
    }
    let mut seen = [false; 256];
    let mut quantity = 0;
    for &[id, count] in pocket[1..1 + n * 2].as_chunks::<2>().0 {
        if matches!(id, 0 | 255) || !(1..=99).contains(&count) || seen[usize::from(id)] {
            return None;
        }
        seen[usize::from(id)] = true;
        if id == potion {
            quantity = count;
        }
    }
    Some(quantity)
}

// Gen 3 stores full-width move IDs and unpacked PP. Accept IDs beyond the
// core name table without guessing their names. Empty slots must be a suffix.
fn gba_moves(ids: [u16; 4], pp: [u8; 4], bonuses: u8) -> Option<Vec<Move>> {
    let mut result = Vec::new();
    for (i, (id, points)) in ids.into_iter().zip(pp).enumerate() {
        let ups = bonuses >> (2 * i) & 3;
        if id == 0 && points == 0 && ups == 0 {
            continue;
        }
        // Struggle is selected by battle logic, never a learned move.
        if !(1..=354).contains(&id) || id == 165 || result.len() != i || ids[..i].contains(&id) {
            return None;
        }
        let data = game::gen3_battle::gen3_move(id);
        let base = game::gen3_battle::base_pp(id)?;
        if (base == 1 && ups != 0) || points > base + base * ups / 5 {
            return None;
        }
        result.push(Move {
            id,
            name: data.map(|mv| mv.name),
            pp: points,
        });
    }
    (!result.is_empty()).then_some(result)
}

// Main party record layouts match observe.rs and observe_crystal.rs.
// An invalid move list is unknown, never interpreted as depleted.
fn moves(game: Game, save: &[u8], slot: usize) -> Option<Vec<Move>> {
    let (start, ids, pp) = if game.gen1() {
        (0x2f34 + 44 * slot, 8, 29)
    } else {
        (0x286d + 48 * slot, 2, 23)
    };
    let record = &save[start..];
    let mut result = Vec::new();
    for i in 0..4 {
        let id = record[ids + i];
        let packed = record[pp + i];
        if id == 0 {
            if packed != 0 {
                return None;
            }
            continue;
        }
        if id == 165 {
            // Struggle is a fallback, never a learned move.
            return None;
        }
        let data = game::move_data(game, id)?;
        let points = packed & 0x3f;
        let bonus = (data.pp / 5).min(7);
        if (data.pp == 1 && packed >> 6 != 0)
            || result.len() != i
            || result.iter().any(|m: &Move| m.id == u16::from(id))
            || points > data.pp + bonus * (packed >> 6)
        {
            return None;
        }
        result.push(Move {
            id: id.into(),
            name: Some(data.name),
            pp: points,
        });
    }
    (!result.is_empty()).then_some(result)
}

#[cfg(test)]
mod tests;
