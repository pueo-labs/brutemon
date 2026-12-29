//! Out-of-battle lead medicine between Crystal League battles.
use crate::{
    Result,
    game::{
        Game,
        crystal_care::{
            CRYSTAL_CURE_ITEMS, CRYSTAL_HEAL_ITEMS, ITEM_FULL_HEAL, ITEM_FULL_RESTORE,
            ITEM_HYPER_POTION, ITEM_MAX_POTION, ITEM_POTION, ITEM_SUPER_POTION,
        },
    },
    league_shop::{checked_items, needs_restores},
    observation::{Observation, Pokemon, SCHEMA_VERSION, Scene, Travel},
    routine::{A, B, DOWN, Driver, RIGHT, START, UP},
    story::{StatusCondition, decode_gen2_status},
    walk,
};

fn safe(o: &Observation) -> bool {
    o.schema_version == SCHEMA_VERSION
        && o.game_id == Game::Crystal.id()
        && matches!(walk::map_key(o), Some((Some(16), 3..=7)))
        && o.story_facts
            .as_ref()
            .is_some_and(|f| f.johto_badges == Some(255) && f.indigo_fly_unlocked == Some(true))
        && o.battle.is_none()
        && !o.unknown.contains_key("battle")
        && !matches!(o.scene, Scene::OutsideMap | Scene::Battle)
}

fn free(o: &Observation) -> bool {
    safe(o) && o.scene == Scene::Overworld && o.menu.is_none() && o.travel == Some(Travel::OnFoot)
}

fn marked(o: &Observation) -> Option<&str> {
    let line = &o.menu.as_ref()?.cursor_line;
    let (_, text) = line.split_once('\u{25b6}')?;
    Some(text.trim())
}

fn rows(o: &Observation) -> &[String] {
    o.screen_text.as_deref().unwrap_or_default()
}

// Keep rarer items for battle when ordinary stock can cover the deficit.
// Preflight the entire treatment before consuming the first item.
fn treatment(o: &Observation, lead: &Pokemon) -> Result<Vec<u8>> {
    let items = checked_items(o)?;
    let count = |id| items.iter().find(|i| i.item == id).map_or(0, |i| i.count);
    let missing = lead.max_hp - lead.hp;
    let mut planned = Vec::new();
    // Preserve the established timing on other teams when their usual
    // treatment still suffices. An injured lead can need more than 200 HP.
    if !needs_restores(o)
        && (missing == 0 || (missing <= 200 && count(ITEM_HYPER_POTION) > 0))
        && (lead.status == 0 || count(ITEM_FULL_HEAL) > 0)
    {
        if missing > 0 {
            planned.push(ITEM_HYPER_POTION);
        }
        if lead.status != 0 {
            planned.push(ITEM_FULL_HEAL);
        }
        return Ok(planned);
    }
    let full_restore = || {
        if count(ITEM_FULL_RESTORE) > 0 {
            Ok(vec![ITEM_FULL_RESTORE])
        } else {
            Err("Insufficient League medicine to fully treat the lead".into())
        }
    };
    if missing > 0 {
        let options = CRYSTAL_HEAL_ITEMS.iter().filter(|entry| {
            matches!(
                entry.item,
                ITEM_POTION | ITEM_SUPER_POTION | ITEM_HYPER_POTION | ITEM_MAX_POTION
            ) && count(entry.item) > 0
        });
        if let Some(entry) = options
            .clone()
            .find(|e| e.amount.is_none_or(|hp| hp >= missing))
        {
            planned.push(entry.item);
        } else {
            let pair = options
                .clone()
                .flat_map(|a| options.clone().map(move |b| (a, b)))
                .filter(|(a, b)| a.item != b.item || count(a.item) >= 2)
                .filter_map(|(a, b)| Some((a.amount? + b.amount?, a.item, b.item)))
                .filter(|&(hp, _, _)| hp >= missing)
                .min();
            let Some((_, a, b)) = pair else {
                return full_restore();
            };
            planned.extend([a, b]);
        }
    }
    if lead.status != 0 {
        let status = decode_gen2_status(lead.status);
        let Some(cure) = CRYSTAL_CURE_ITEMS
            .iter()
            .find(|e| e.item != ITEM_FULL_RESTORE && e.effect.cures(status) && count(e.item) > 0)
        else {
            return full_restore();
        };
        planned.push(cure.item);
    }
    Ok(planned)
}

fn item_row(label: &str, name: &str, n: u8) -> bool {
    let Some(tail) = label.strip_prefix(name) else {
        return false;
    };
    let tail = tail.trim();
    tail.is_empty()
        || tail
            .strip_prefix('×')
            .is_some_and(|q| q.trim().parse::<u8>() == Ok(n))
}

fn target(o: &Observation, lead: &Pokemon) -> bool {
    selected(o, lead, 1)
}

pub(crate) fn selected(o: &Observation, lead: &Pokemon, slot: u8) -> bool {
    let rows = rows(o);
    let Some(nick) = lead.nickname.as_deref().filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let Some(i) = rows.iter().position(|r| r.contains('\u{25b6}')) else {
        return false;
    };
    if !(1..=6).contains(&slot)
        || i.abs_diff(usize::from(slot) * 2 - 1) > 1
        || !o.menu.as_ref().is_some_and(|m| m.current_item == slot)
    {
        return false;
    }
    let pair = &rows[i..(i + 2).min(rows.len())];
    // A ten-character nickname can touch a three-digit HP value.
    // Split the fields by their known widths before matching the name.
    let Some((_, selected)) = rows[i].split_once('\u{25b6}') else {
        return false;
    };
    if let Some((prefix, maximum)) = selected.rsplit_once('/') {
        let hp = format!("{:>3}", lead.hp);
        return maximum.trim().parse::<u16>() == Ok(lead.max_hp)
            && prefix.trim_start().strip_prefix(nick).is_some_and(|rest| {
                (rest.starts_with(' ') && rest.trim() == hp.trim())
                    || (nick.chars().count() == 10 && rest == hp)
            });
    }
    selected.trim() == nick
        && pair.iter().skip(1).any(|r| {
            let Some((a, b)) = r.rsplit_once('/') else {
                return false;
            };
            let hp = a.trim_end().rsplit(|c: char| !c.is_ascii_digit()).next();
            hp.and_then(|s| s.parse::<u16>().ok()) == Some(lead.hp)
                && b.trim().parse::<u16>() == Ok(lead.max_hp)
        })
}

fn advance(
    d: &mut impl Driver,
    base: &Observation,
    o: &Observation,
    key: u8,
) -> Result<Observation> {
    let next = walk::tap(d, key)?;
    if next.frame <= o.frame || !safe(&next) || next.location != base.location {
        return Err("Stale or interrupted League medicine action".into());
    }
    Ok(next)
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Start,
    Pack,
    Use,
    Target,
}

fn use_one(d: &mut impl Driver, base: &Observation, id: u8) -> Result<Observation> {
    let n = checked_items(base)?
        .iter()
        .find(|i| i.item == id)
        .ok_or("Missing medicine stack")?
        .count;
    let mut team = base.party.clone().ok_or("Missing medicine party")?;
    let lead = team.first_mut().ok_or("Empty party")?;
    let before = lead.clone();
    let name = if let Some(medicine) = CRYSTAL_HEAL_ITEMS.iter().find(|e| e.item == id) {
        lead.hp = lead
            .hp
            .saturating_add(medicine.amount.unwrap_or(lead.max_hp))
            .min(lead.max_hp);
        if medicine.cures_status {
            lead.status = 0;
        }
        medicine.name
    } else {
        let cure = CRYSTAL_CURE_ITEMS
            .iter()
            .find(|e| e.item == id && e.effect.cures(decode_gen2_status(lead.status)))
            .ok_or("Unexpected League cure")?;
        lead.status = 0;
        cure.name
    };
    let mut pockets = base.pockets.clone().ok_or("Unread pockets")?;
    let items = pockets.items.as_mut().ok_or("Unread medicine")?;
    let idx = items
        .iter()
        .position(|i| i.item == id)
        .ok_or("Missing medicine stack")?;
    items[idx].count -= 1;
    if items[idx].count == 0 {
        items.remove(idx);
    }
    let mut o = advance(d, base, base, START)?;
    let mut phase = Phase::Start;
    let mut switches = 0;
    let mut ascending = true;
    for _ in 0..150 {
        if o.party != base.party || o.pockets != base.pockets || o.player != base.player {
            return Err(format!("Party or stock changed before {name} confirmation").into());
        }
        let Some(label) = marked(&o).filter(|_| o.scene != Scene::Unknown) else {
            o = advance(d, base, &o, 0)?;
            continue;
        };
        let start = ["OPTION", "EXIT"]
            .iter()
            .all(|s| rows(&o).iter().any(|r| r.trim_end().ends_with(s)));
        let key = match phase {
            Phase::Start if start && label == "PACK" => {
                phase = Phase::Pack;
                A
            }
            Phase::Start if start => DOWN,
            Phase::Pack if !start && item_row(label, name, n) => {
                phase = Phase::Use;
                A
            }
            Phase::Pack if !start && ascending => UP,
            Phase::Pack if !start && label == "CANCEL" && switches < 4 => {
                switches += 1;
                ascending = true;
                RIGHT
            }
            Phase::Pack if !start && label != "CANCEL" => DOWN,
            Phase::Use if label == "USE" => {
                phase = Phase::Target;
                A
            }
            Phase::Target
                if rows(&o)
                    .iter()
                    .any(|r| r.trim().eq_ignore_ascii_case("Use on which PKMN?")) =>
            {
                let slot = o.menu.as_ref().ok_or("Unread party cursor")?.current_item;
                if target(&o, &before) {
                    o = advance(d, base, &o, A)?;
                    for _ in 0..64 {
                        if free(&o) {
                            if o.party.as_ref() == Some(&team)
                                && o.pockets.as_ref() == Some(&pockets)
                                && o.player == base.player
                            {
                                return Ok(o);
                            }
                            return Err(
                                format!("Unexpected party or inventory after {name}").into()
                            );
                        }
                        o = advance(d, base, &o, B)?;
                    }
                    return Err(format!("Failed to exit Pack after {name}").into());
                }
                if !(2..=team.len()).contains(&usize::from(slot)) {
                    return Err("Unverified League medicine recipient".into());
                }
                UP
            }
            _ => 0,
        };
        let next = advance(d, base, &o, key)?;
        if matches!(phase, Phase::Pack) && key == UP && marked(&next) == Some(label) {
            ascending = false;
        }
        o = next;
    }
    Err(format!("Timed out on {name} during {phase:?}").into())
}

/// Use up to two potions and one cure. Never retry a failed confirmation.
pub(crate) fn heal(d: &mut impl Driver, current: &Observation) -> Result<Observation> {
    if !free(current)
        || ["player", "party", "location", "pockets", "pockets.items"]
            .iter()
            .any(|k| current.unknown.contains_key(*k))
    {
        return Err("Expected a free Crystal League room".into());
    }
    let lead = current
        .party
        .as_ref()
        .and_then(|p| p.first())
        .ok_or("Unread lead")?;
    if lead.egg
        || lead.hp == 0
        || lead.hp > lead.max_hp
        || matches!(decode_gen2_status(lead.status), StatusCondition::Other(_))
    {
        return Err("Invalid or fainted League lead".into());
    }
    let injured = lead.hp < lead.max_hp;
    let afflicted = lead.status != 0;
    if (injured || afflicted)
        && lead
            .nickname
            .as_ref()
            .is_none_or(|name| name.trim().is_empty())
    {
        return Err("Missing League medicine recipient name".into());
    }
    if !injured && !afflicted {
        return Ok(current.clone());
    }
    treatment(current, lead)?
        .into_iter()
        .try_fold(current.clone(), |o, id| use_one(d, &o, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::crystal_care::ITEM_ANTIDOTE,
        observation::{ItemCount, Menu},
        story::{Pockets, StoryFacts},
        testkit::{Script, mon, overworld},
    };

    fn base() -> Observation {
        let mut lead = mon(16, [1, 2], 8);
        lead.nickname = Some("TEST".into());
        let mut o = overworld(vec![lead, mon(25, [2, 1], 14)], 0);
        o.game_id = Game::Crystal.id().into();
        let loc = o.location.as_mut().unwrap();
        loc.map_group = Some(16);
        loc.map_id = 3;
        o.travel = Some(Travel::OnFoot);
        o.story_facts = Some(StoryFacts {
            johto_badges: Some(255),
            indigo_fly_unlocked: Some(true),
            ..Default::default()
        });
        o.pockets = Some(Pockets {
            items: Some(vec![
                ItemCount {
                    item: ITEM_HYPER_POTION,
                    count: 1,
                },
                ItemCount {
                    item: ITEM_FULL_HEAL,
                    count: 2,
                },
            ]),
            ..Default::default()
        });
        o
    }

    fn menu(o: &Observation, step: u64, line: &str, extra: &[&str]) -> Observation {
        let mut m = o.clone();
        m.frame += 24 * step;
        m.scene = Scene::Scripted;
        m.screen_text = Some(
            std::iter::once(line)
                .chain(extra.iter().copied())
                .map(str::to_owned)
                .collect(),
        );
        m.menu = Some(Menu {
            cursor_line: line.into(),
            current_item: 1,
            max_item: 0,
        });
        m
    }

    fn potion(o: &Observation) -> Vec<Observation> {
        vec![
            menu(o, 1, "\u{25b6}PACK", &["OPTION", "EXIT"]),
            menu(o, 2, "\u{25b6}HYPER POTION × 1", &[]),
            menu(o, 3, "\u{25b6}USE", &["GIVE", "TOSS", "CANCEL"]),
            menu(o, 4, "\u{25b6}TEST", &["8/ 20", "Use on which PKMN?"]),
        ]
    }

    #[test]
    fn preflight_conserves_wide_cures_and_requires_enough_total_hp() {
        let mut o = base();
        let mut lead = o.party.as_ref().unwrap()[0].clone();
        lead.status = 8;
        o.pockets.as_mut().unwrap().items.as_mut().unwrap().extend([
            ItemCount {
                item: ITEM_POTION,
                count: 1,
            },
            ItemCount {
                item: ITEM_ANTIDOTE,
                count: 1,
            },
        ]);
        lead.species_index = 157;
        o.party.as_mut().unwrap()[0] = lead.clone();
        assert_eq!(
            treatment(&o, &lead).unwrap(),
            [ITEM_HYPER_POTION, ITEM_FULL_HEAL]
        );
        lead.species_index = 154;
        o.party.as_mut().unwrap()[0] = lead.clone();
        assert_eq!(treatment(&o, &lead).unwrap(), [ITEM_POTION, ITEM_ANTIDOTE]);
        lead.max_hp = 220;
        assert_eq!(
            treatment(&o, &lead).unwrap(),
            [ITEM_HYPER_POTION, ITEM_POTION, ITEM_ANTIDOTE]
        );
        lead.max_hp = 230;
        o.party.as_mut().unwrap()[0] = lead.clone();
        let mut script = Script::new([], o.clone());
        assert!(heal(&mut script, &o).is_err());
        assert!(script.presses.is_empty());
        o.pockets.as_mut().unwrap().items.as_mut().unwrap()[0].count = 2;
        assert_eq!(
            treatment(&o, &lead).unwrap(),
            [ITEM_HYPER_POTION, ITEM_HYPER_POTION, ITEM_ANTIDOTE]
        );
    }

    #[test]
    fn single_restore_covers_both_needs_when_cure_is_missing() {
        let mut o = base();
        o.party.as_mut().unwrap()[0].status = 8;
        o.pockets.as_mut().unwrap().items.as_mut().unwrap()[1] = ItemCount {
            item: ITEM_FULL_RESTORE,
            count: 1,
        };
        let mut sequence = potion(&o);
        sequence[1] = menu(&o, 2, "\u{25b6}FULL RESTORE × 1", &[]);
        let mut restored = o.clone();
        restored.frame = 120;
        let member = &mut restored.party.as_mut().unwrap()[0];
        member.hp = member.max_hp;
        member.status = 0;
        restored
            .pockets
            .as_mut()
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .pop();
        let mut script = Script::new(sequence.clone(), restored.clone());
        assert_eq!(heal(&mut script, &o).unwrap(), restored);
        assert_eq!(script.presses, [START, A, A, A, A]);
        restored.party.as_mut().unwrap()[0].status = 8;
        let mut script = Script::new(sequence, restored);
        assert!(heal(&mut script, &o).is_err());
        assert_eq!(script.presses, [START, A, A, A, A]);
    }

    #[test]
    fn ambiguous_medicine_is_refused_before_opening_the_pack() {
        let mut o = base();
        let mut script = Script::new([], o.clone());
        o.unknown.insert("pockets.items".into(), "changing".into());
        assert!(heal(&mut script, &o).is_err());
        o.unknown.clear();
        o.pockets
            .as_mut()
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .push(ItemCount {
                item: ITEM_HYPER_POTION,
                count: 1,
            });
        assert!(heal(&mut script, &o).is_err());
        assert!(script.presses.is_empty());
    }

    #[test]
    fn menu_matches_exact_item_quantity_and_lead() {
        assert!(item_row("FULL HEAL × 2", "FULL HEAL", 2));
        assert!(!item_row("FULL HEAL × 1", "FULL HEAL", 2));
        assert!(!item_row("FULL HEALER", "FULL HEAL", 2));
        let o = base();
        let lead = &o.party.as_ref().unwrap()[0];
        let mut m = menu(&o, 1, "\u{25b6}TEST 8/ 20", &[]);
        assert!(target(&m, lead));
        let mut full = lead.clone();
        full.nickname = Some("ABCDEFGHIJ".into());
        full.hp = 193;
        full.max_hp = 193;
        assert!(target(
            &menu(&o, 1, "\u{25b6}  ABCDEFGHIJ193/193", &[]),
            &full
        ));
        assert!(!target(
            &menu(&o, 1, "\u{25b6}  ABCDEFGHIJ093/193", &[]),
            &full
        ));
        m.menu.as_mut().unwrap().current_item = 2;

        assert!(!target(&m, lead));
        for row in [
            "\u{25b6}TESTY 8/ 20",
            "\u{25b6}TEST 9/ 20",
            "\u{25b6}TEST 8/ 21",
        ] {
            assert!(!target(&menu(&o, 1, row, &[]), lead));
        }
    }

    #[test]
    fn potion_then_cure_requires_both_exact_deltas() {
        let mut o = base();
        o.party.as_mut().unwrap()[0].status = 8;
        let mut restored = o.clone();
        restored.frame = 120;
        restored.party.as_mut().unwrap()[0].hp = 20;
        restored
            .pockets
            .as_mut()
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .remove(0);
        let mut cured = restored.clone();
        cured.frame = 240;
        cured.party.as_mut().unwrap()[0].status = 0;
        cured.pockets.as_mut().unwrap().items.as_mut().unwrap()[0].count = 1;
        let mut sequence = potion(&o);
        sequence.extend([
            restored.clone(),
            menu(&restored, 1, "\u{25b6}PACK", &["OPTION", "EXIT"]),
            menu(&restored, 2, "\u{25b6}FULL HEAL × 2", &[]),
            menu(&restored, 3, "\u{25b6}USE", &[]),
            menu(&restored, 4, "\u{25b6}TEST 20/ 20", &["Use on which PKMN?"]),
        ]);
        let mut script = Script::new(sequence, cured.clone());
        let result = heal(&mut script, &o).unwrap();
        assert_eq!(result.party, cured.party);
        assert_eq!(result.pockets, cured.pockets);
        assert_eq!(script.presses, [START, A, A, A, A, START, A, A, A, A]);
        heal(&mut script, &result).unwrap();
        assert_eq!(script.presses.len(), 10);
    }

    #[test]
    fn refuse_unknown_state_and_missing_cure_before_potion() {
        let mut o = base();
        let mut script = Script::new([], o.clone());
        o.unknown.insert("battle".into(), "unread".into());
        assert!(heal(&mut script, &o).is_err());
        o.unknown.clear();
        o.party.as_mut().unwrap()[0].hp = 0;
        assert!(heal(&mut script, &o).is_err());
        o.party.as_mut().unwrap()[0].hp = 8;
        o.party.as_mut().unwrap()[0].status = 8;
        o.pockets.as_mut().unwrap().items.as_mut().unwrap().pop();
        assert!(heal(&mut script, &o).is_err());
        assert!(script.presses.is_empty());
    }

    #[test]
    fn refuse_wrong_recipient_stale_frame_and_partial_use_without_retry() {
        let o = base();
        let mut sequence = potion(&o);
        sequence[3] = menu(&o, 4, "\u{25b6}OTHER 8/ 20", &["Use on which PKMN?"]);
        let mut script = Script::new(sequence, o.clone());
        assert!(heal(&mut script, &o).is_err());
        assert_eq!(script.presses, [START, A, A, A]);
        let mut script = Script::new([], o.clone());
        assert!(heal(&mut script, &o).is_err());
        assert_eq!(script.presses, [START]);
        let mut missing = o.clone();
        missing.frame = 120;
        missing.party.as_mut().unwrap()[0].hp = 20;
        let mut script = Script::new(potion(&o), missing);
        assert!(heal(&mut script, &o).is_err());
        assert_eq!(script.presses, [START, A, A, A, A]);
    }
}
