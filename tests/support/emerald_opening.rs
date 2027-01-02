//! Private, fixed controller test for English Emerald 1.0. The bridge uses
//! the usual clock policy. No imported progress, checkpoints or retries.
//! The two restarts use only published in-game saves from this test.
//!
//! The callback checks below come from this exact opening. The clock,
//! story and battle constants follow pret/pokeemerald include/constants
//! and the Route 101, Route 103 and Littleroot lab scripts.
use super::{Client, Path, Scratch, WorkerDriver, backend, rom, session};
use pokebrute::{
    Result,
    campaign::{MilestoneStatus, evaluate_proof},
    game::{
        Game,
        emerald_campaign::{EMERALD_CAMPAIGN, EMERALD_FLAG_IDS},
        emerald_live::{EmeraldSnapshot, read_emerald_live, read_save_block_flag},
        gen3::{self, Gen3PartyDetail, Starter},
        leafgreen_live::BattleControl,
    },
    protocol::Segment,
    routine::{A, B, DOWN, LEFT, RIGHT, START, UP},
};

const TORCHIC: u16 = 280;
const ZIGZAGOON: u16 = 288;
const SCRATCH: u16 = 10;
const WURMPLE: u16 = 290;
const POOCHYENA: u16 = 286;
const MUDKIP: u16 = 283;
const POKE_BALL: u16 = 4;
// Local single battles set bit 2. Bit 4 distinguishes the rescue and
// bit 3 distinguishes trainers from ordinary wild encounters.
const SINGLE_WILD: u32 = 1 << 2;
const FIRST_BATTLE: u32 = SINGLE_WILD | (1 << 4);
const RIVAL_BATTLE: u32 = SINGLE_WILD | (1 << 3);
const WON: u8 = 1;
const CLOCK_SCREEN: u32 = 0x0813_4c9d;
const STARTER_SCREEN: u32 = 0x0813_41e1;
const CLOCK_SET: u16 = 0x895;
const HAS_POKEMON: u16 = 0x860;
const RESCUED: u16 = 0x52;
const BEAT_RIVAL: u16 = 0x82;
const HAS_DEX: u16 = 0x861;
const LAB: (u8, u8) = (1, 4);

#[derive(Clone, Copy)]
enum Input {
    Press(u8, usize),
    // Direction, frames held, neutral frames before the next input.
    Walk(u8, usize, usize),
    Wait(usize),
}
use Input::*;

// Hold for four frames, release for sixteen. Keep requests short and
// leave four neutral frames between the two samples used at every gate.
#[track_caller]
fn play(d: &mut WorkerDriver<'_>, inputs: &[Input]) -> Result<Reading> {
    let mut schedule = Vec::new();
    for &input in inputs {
        match input {
            Press(key, count) => {
                for _ in 0..count {
                    schedule.extend([key; 4]);
                    schedule.extend([0; 16]);
                }
            }
            Walk(direction, held, released) => {
                schedule.extend(std::iter::repeat_n(direction, held));
                schedule.extend(std::iter::repeat_n(0, released));
            }
            Wait(frames) => schedule.extend(std::iter::repeat_n(0, frames)),
        }
    }
    // Bound the work per request, including long stretches of dialogue.
    // The normal worker watchdog stays in effect.
    let (route, tail) = schedule.split_at(schedule.len() - 4);
    assert!(tail == [0; 4]);
    for batch in route.chunks(240) {
        let steps = batch
            .chunk_by(|a, b| a == b)
            .map(|held| Segment {
                keys: held[0].into(),
                frames: held.len() as u16,
            })
            .collect::<Vec<_>>();
        d.play(&steps)?;
    }
    let before = d.memory().to_vec();
    d.play(&[Segment { keys: 0, frames: 4 }])?;
    let after = d.memory();
    let live = read_emerald_live(&before, after).ok_or("Missing Emerald samples")?;
    let flag = |id| {
        let block = live.save_block_1?;
        let value = read_save_block_flag(&before, block, id)?;
        (read_save_block_flag(after, block, id) == Some(value)).then_some(value)
    };
    // Evaluate EM1 from paired event flags. Unknowns stay unknown.
    let mut facts = live.to_story_facts();
    for &(name, id) in EMERALD_FLAG_IDS {
        if matches!(id, RESCUED | BEAT_RIVAL)
            && let Some(value) = flag(id)
        {
            facts.flags.insert(name.into(), value);
        }
    }
    let proof = &EMERALD_CAMPAIGN
        .iter()
        .find(|m| m.id == "EM1")
        .unwrap()
        .proof;
    Ok(Reading {
        em1: evaluate_proof(proof, &facts),
        rescued: flag(RESCUED),
        clock: flag(CLOCK_SET),
        has_party: flag(HAS_POKEMON),
        rival: flag(BEAT_RIVAL),
        dex: flag(HAS_DEX),
        live,
    })
}

struct Reading {
    live: EmeraldSnapshot,
    clock: Option<bool>,
    has_party: Option<bool>,
    rival: Option<bool>,
    em1: MilestoneStatus,
    rescued: Option<bool>,
    dex: Option<bool>,
}

impl Reading {
    #[track_caller]
    fn field(&self, map: (u8, u8), x: i16, y: i16) {
        assert!(
            self.live.in_overworld && self.live.control,
            "expected free field control"
        );
        let place = self.live.place.expect("unstable Emerald location");
        assert_eq!((place.map, place.x, place.y), (map, x, y));
        assert!(self.live.battle.is_none());
        assert_eq!(self.live.badges, Some(0));
        assert_eq!(self.live.game_cleared, Some(false));
    }

    #[track_caller]
    fn member(&self) -> &Gen3PartyDetail {
        let [first] = self.live.party.as_deref().expect("unverified live party") else {
            panic!("expected exactly one starter")
        };
        assert!(first.member.species_index == TORCHIC && !first.member.egg);
        assert!(first.member.hp > 0 && first.moves[0] == SCRATCH);
        first
    }

    #[track_caller]
    fn same(&self, chosen: Starter) {
        let member = &self.member().member;
        assert!(
            self.live.trainer_id == Some(chosen.trainer()),
            "trainer changed"
        );
        assert!(
            member.personality == chosen.personality && member.ivs == chosen.ivs,
            "different starter"
        );
    }
}

fn reach_bag(d: &mut WorkerDriver<'_>) -> Result<()> {
    let truck = play(d, &[Wait(300), Press(A, 260), Press(B, 10)])?;
    truck.field((25, 40), 2, 2);
    assert_eq!(truck.clock, Some(false));
    assert_eq!(truck.has_party, Some(false));
    assert!(truck.live.party.is_some_and(|team| team.is_empty()));
    let home = play(d, &[Walk(RIGHT, 80, 0), Press(B, 160)])?;
    home.field((1, 0), 8, 7);
    let room = play(d, &[Walk(UP, 140, 100), Walk(LEFT, 25, 20)])?;
    room.field((1, 1), 5, 2);
    assert_eq!(room.clock, Some(false));

    // Use the upstairs clock once, through its own confirmation screen.
    let clock = play(d, &[Press(UP, 1), Press(A, 13)])?;
    assert_eq!(clock.live.callback2, CLOCK_SCREEN);
    assert!(!clock.live.control);
    let set = play(
        d,
        &[
            Press(A, 30),
            Wait(90),
            Press(UP, 1),
            Press(A, 1),
            Press(B, 60),
        ],
    )?;
    set.field((1, 1), 5, 2);
    assert_eq!(set.clock, Some(true));
    let outside = play(
        d,
        &[
            Walk(RIGHT, 25, 20),
            Walk(UP, 80, 80),
            Press(B, 70),
            Walk(RIGHT, 65, 20),
            Walk(DOWN, 120, 100),
        ],
    )?;
    outside.field((0, 9), 5, 9);

    // The rival's room in Emerald has a ball on the floor.
    let upstairs = play(
        d,
        &[
            Walk(RIGHT, 145, 20),
            Walk(UP, 100, 100),
            Press(B, 40),
            Walk(UP, 145, 100),
            Press(B, 40),
            Walk(RIGHT, 110, 20),
        ],
    )?;
    upstairs.field((1, 3), 8, 2);
    let ball = play(d, &[Walk(LEFT, 40, 24), Walk(DOWN, 34, 24), Press(LEFT, 1)])?;
    ball.field((1, 3), 6, 4);
    let visit = play(d, &[Press(A, 1), Press(B, 90)])?;
    visit.field((1, 3), 6, 4);
    let town = play(
        d,
        &[
            Walk(UP, 40, 20),
            Walk(LEFT, 72, 20),
            Walk(UP, 45, 80),
            Walk(DOWN, 165, 100),
        ],
    )?;
    town.field((0, 9), 14, 9);
    let gate = play(
        d,
        &[
            Walk(LEFT, 70, 20),
            Walk(UP, 215, 100),
            Press(B, 40),
            Walk(RIGHT, 12, 20),
            Walk(UP, 160, 80),
            Press(B, 60),
        ],
    )?;
    gate.field((0, 9), 11, 1);
    let bag = play(
        d,
        &[
            Walk(UP, 180, 100),
            Press(B, 50),
            Walk(LEFT, 60, 20),
            Press(UP, 1),
        ],
    )?;
    bag.field((0, 16), 7, 15);
    assert!(bag.live.party.is_some_and(|team| team.is_empty()));
    assert_eq!(bag.has_party, Some(false));
    assert_eq!(bag.rescued, Some(false));
    assert_eq!(bag.em1, MilestoneStatus::Pending);
    Ok(())
}

fn rescue(d: &mut WorkerDriver<'_>) -> Result<Starter> {
    let choice = play(d, &[Press(A, 1), Wait(90)])?;
    assert_eq!(choice.live.callback2, STARTER_SCREEN);
    assert!(!choice.live.control);
    let first = play(d, &[Press(A, 3), Wait(1000), Press(B, 5), Wait(100)])?;
    let player = &first.member().member;
    let chosen = first.live.battle.as_ref().ok_or("no first battle")?;
    let trainer = first.live.trainer_id.ok_or("unknown new trainer")?;
    assert!(chosen.player.ot_id == trainer && chosen.player.personality == player.personality);
    let starter = Starter {
        species_index: TORCHIC,
        trainer_id: trainer as u16,
        secret_id: (trainer >> 16) as u16,
        personality: player.personality,
        ivs: player.ivs,
    };
    assert_eq!(player.level, 5);
    scratch_win(d, starter, first, (ZIGZAGOON, 2), FIRST_BATTLE)?;
    Ok(starter)
}

fn scratch_win(
    d: &mut WorkerDriver<'_>,
    starter: Starter,
    mut turn: Reading,
    foe: (u16, u8),
    flags: u32,
) -> Result<()> {
    let mut last_hp = u16::MAX;
    for turn_idx in 0..8 {
        turn.same(starter);
        let battle = turn.live.battle.as_ref().ok_or("missing turn")?;
        assert_eq!(battle.control, BattleControl::ChooseAction);
        assert_eq!(battle.action_cursor, 0);
        assert!(
            battle.player.ot_id == starter.trainer()
                && battle.player.personality == starter.personality
        );
        assert_eq!(battle.battle_type_flags, flags);
        assert_eq!(battle.outcome, 0);
        assert_eq!((battle.opponent.species, battle.opponent.level), foe);
        assert!(battle.opponent.hp > 0 && battle.opponent.hp < last_hp);
        last_hp = battle.opponent.hp;
        assert_eq!(battle.player.species, TORCHIC);
        assert_eq!(battle.player.hp, turn.member().member.hp);
        assert_eq!(battle.player.pp[0], 35 - turn_idx);
        assert_eq!(turn.member().pp[0], battle.player.pp[0]);
        let selection = play(d, &[Press(A, 1), Wait(8)])?;
        let moves = selection.live.battle.as_ref().ok_or("missing moves")?;
        assert!(moves.player == battle.player && moves.opponent == battle.opponent);
        assert_eq!(moves.control, BattleControl::ChooseMove);
        assert_eq!((moves.move_cursor, moves.player.moves[0]), (0, SCRATCH));
        let hit = play(d, &[Press(A, 1), Wait(240)])?;
        hit.same(starter);
        let active = hit.live.battle.as_ref().ok_or("did not observe attack")?;
        assert_eq!(active.player.pp[0], 34 - turn_idx);
        assert_eq!(hit.member().pp[0], active.player.pp[0]);
        assert!(active.opponent.personality == battle.opponent.personality);
        if active.opponent.hp == 0 {
            for _ in 0..20 {
                let end = play(d, &[Press(B, 5)])?;
                if end
                    .live
                    .battle
                    .is_some_and(|b| b.outcome == WON && b.opponent.hp == 0 && b.player.hp > 0)
                {
                    return Ok(());
                }
            }
            return Err("did not see a battle win".into());
        }
        turn = play(d, &[Press(B, 30)])?;
    }
    Err("battle exceeded eight turns".into())
}

fn first_lab(r: &Reading, chosen: Starter) {
    r.field(LAB, 6, 8);
    r.same(chosen);
    assert_eq!(r.clock, Some(true));
    assert_eq!(r.has_party, Some(true));
    assert_eq!(r.rival, Some(false));
    assert_eq!(r.rescued, Some(true));
    assert_eq!(r.em1, MilestoneStatus::Pending);
    assert_eq!(r.dex, Some(false));
    let lead = r.member();
    assert_eq!(lead.member.level, 5);
    assert!(r.live.bag.as_ref().is_some_and(|bag| bag.balls.is_empty()));
    assert!(lead.member.hp == lead.member.max_hp && lead.pp[0] == 35);
}

// The only incidental battles on this fixed walk. Check ownership, active
// opponent and both menu coordinates before choosing Run. Stop for a shiny.
fn flee(
    d: &mut WorkerDriver<'_>,
    chosen: Starter,
    r: Reading,
    expected: (u16, u8),
    on: ((u8, u8), i16, i16),
) -> Result<()> {
    r.same(chosen);
    let place = r.live.place.ok_or("unknown wild encounter map")?;
    assert_eq!((place.map, place.x, place.y), on);
    let active = r.live.battle.as_ref().ok_or("missing wild encounter")?;
    assert!(
        active.player.ot_id == chosen.trainer() && active.player.personality == chosen.personality
    );
    let enemy = &active.opponent;
    assert_eq!((enemy.species, enemy.level), expected);
    assert_eq!(active.battle_type_flags, SINGLE_WILD);
    assert_eq!(active.control, BattleControl::ChooseAction);
    assert_eq!((active.outcome, active.action_cursor), (0, 0));
    assert!(!gen3::shiny(enemy.personality, enemy.ot_id));
    let run = play(d, &[Press(RIGHT, 1), Press(DOWN, 1)])?;
    run.same(chosen);
    let menu = run.live.battle.as_ref().ok_or("missing Run cursor")?;
    assert_eq!(menu.battle_type_flags, SINGLE_WILD);
    assert_eq!(menu.control, BattleControl::ChooseAction);
    assert_eq!((menu.outcome, menu.action_cursor), (0, 3));
    assert!(menu.opponent == *enemy);
    let field = play(d, &[Press(A, 1), Press(B, 20)])?;
    field.field(on.0, on.1, on.2);
    field.same(chosen);
    assert!(field.member() == r.member(), "did not escape cleanly");
    Ok(())
}

fn rival_and_dex(d: &mut WorkerDriver<'_>, chosen: Starter) -> Result<Reading> {
    // From the first cold Continue, walk through Route 101 and Oldale.
    let north = play(
        d,
        &[
            Walk(RIGHT, 57, 20),
            Walk(UP, 300, 80),
            Walk(UP, 140, 80),
            Walk(UP, 160, 70),
        ],
    )?;
    north.field((0, 16), 11, 14);
    let wild = play(
        d,
        &[
            Walk(LEFT, 80, 30),
            Walk(UP, 48, 24),
            Walk(RIGHT, 140, 25),
            Walk(UP, 16, 204),
            Press(B, 60),
        ],
    )?;
    flee(d, chosen, wild, (WURMPLE, 3), ((0, 16), 15, 10))?;
    let wild = play(d, &[Walk(UP, 145, 36), Walk(LEFT, 14, 276), Press(B, 50)])?;
    flee(d, chosen, wild, (WURMPLE, 3), ((0, 16), 14, 2))?;
    let oldale = play(d, &[Walk(LEFT, 42, 20), Walk(UP, 140, 70)])?;
    oldale.field((0, 10), 11, 13);
    let route = play(
        d,
        &[
            Walk(UP, 155, 30),
            Walk(LEFT, 40, 20),
            Walk(UP, 200, 60),
            Walk(UP, 140, 70),
        ],
    )?;
    route.field((0, 18), 9, 13);
    let wild = play(
        d,
        &[
            Walk(RIGHT, 76, 30),
            Walk(UP, 145, 35),
            Walk(LEFT, 140, 254),
            Press(B, 50),
        ],
    )?;
    flee(d, chosen, wild, (POOCHYENA, 2), ((0, 18), 5, 7))?;
    let facing = play(d, &[Walk(UP, 66, 24), Walk(RIGHT, 60, 45)])?;
    facing.field((0, 18), 9, 3);
    let rival = play(d, &[Press(A, 1), Press(B, 100)])?;
    assert_eq!(rival.rival, Some(false));
    scratch_win(d, chosen, rival, (MUDKIP, 5), RIVAL_BATTLE)?;
    // The victory resolves EM1 before the return trip unlocks the Dex.
    let won = play(d, &[Press(B, 150)])?;
    won.field((0, 18), 9, 3);
    won.same(chosen);
    assert_eq!(won.em1, MilestoneStatus::Done);
    assert_eq!(won.rival, Some(true));
    assert_eq!(won.dex, Some(false));
    let oldale = play(
        d,
        &[
            Walk(RIGHT, 14, 20),
            Walk(DOWN, 185, 65),
            Walk(DOWN, 170, 50),
        ],
    )?;
    oldale.field((0, 10), 10, 4);
    let south = play(
        d,
        &[
            Walk(LEFT, 14, 20),
            Walk(DOWN, 215, 40),
            Walk(DOWN, 110, 40),
            Press(B, 50),
        ],
    )?;
    south.field((0, 10), 9, 19);
    let edge = play(
        d,
        &[
            Walk(DOWN, 160, 40),
            Walk(DOWN, 205, 35),
            Walk(DOWN, 185, 35),
        ],
    )?;
    edge.field((0, 16), 9, 17);
    let home = play(
        d,
        &[
            Walk(RIGHT, 31, 20),
            Walk(DOWN, 245, 35),
            Walk(DOWN, 120, 50),
        ],
    )?;
    home.field((0, 9), 11, 19);
    let gift = play(d, &[Walk(LEFT, 62, 24), Walk(UP, 124, 75), Press(B, 200)])?;
    gift.field(LAB, 6, 5);
    let returned = play(d, &[Walk(DOWN, 50, 40)])?;
    dex(&returned, chosen);
    Ok(returned)
}

fn dex(r: &Reading, chosen: Starter) {
    r.field(LAB, 6, 8);
    r.same(chosen);
    assert_eq!(r.em1, MilestoneStatus::Done);
    assert_eq!(r.rival, Some(true));
    assert_eq!(r.rescued, Some(true));
    assert_eq!(r.dex, Some(true));
    assert_eq!(r.clock, Some(true));
    assert_eq!(r.has_party, Some(true));
    assert_eq!(r.member().member.level, 6);
    let bag = r.live.bag.as_ref().expect("unknown bag after the lab gift");
    let [balls] = bag.balls.as_slice() else {
        panic!("expected a single ball stack")
    };
    assert_eq!((balls.item_id, balls.quantity), (POKE_BALL, 5));
}

// The Pokédex moves Save down one place. Before opening the menu
// verify that the player has control at the usual lab square.
fn save_in_lab(d: &mut WorkerDriver<'_>, at: &Reading) -> Result<Reading> {
    at.field(LAB, 6, 8);
    let (down, confirms) = match at.dex {
        Some(false) => (3, 24),
        Some(true) => (4, 35),
        None => return Err("unknown Pokédex state".into()),
    };
    play(
        d,
        &[
            Press(START, 1),
            Wait(40),
            Press(DOWN, down),
            Press(A, 1),
            Wait(100),
            Press(A, confirms),
            Wait(240),
        ],
    )
}

#[test]
#[ignore = "Requires exact English Emerald 1.0 and the trusted native bridge"]
fn truck_to_rival_and_dex_with_two_cold_continues() -> Result<()> {
    let scratch = Scratch::new();
    let folder = session::prepare(&rom(), None, &scratch.0)?;
    let open = || {
        Client::spawn_headless(
            Path::new(env!("CARGO_BIN_EXE_pokebrute")),
            &folder,
            &backend(),
        )
    };
    let mut fresh = open()?;
    let mut d = WorkerDriver::start(&mut fresh)?;
    assert_eq!(d.game, Game::Emerald);
    assert_eq!(d.client.revision(), Some(0));
    reach_bag(&mut d)?;
    let chosen = rescue(&mut d)?;
    // Decline the nickname and agree to meet the rival.
    let gift = play(&mut d, &[Press(B, 130), Press(A, 35), Press(B, 20)])?;
    gift.field(LAB, 6, 5);
    gift.same(chosen);
    let before = play(&mut d, &[Walk(DOWN, 50, 40)])?;
    first_lab(&before, chosen);
    assert_eq!(d.client.revision(), Some(0));
    let saved = save_in_lab(&mut d, &before)?;
    first_lab(&saved, chosen);
    assert_eq!(d.flush()?, 1);
    let first_frames = d.frames;
    drop(d);
    fresh.stop()?;
    let lab_flash = {
        let session = session::Session::open(&folder)?;
        assert_eq!(session.revision(), 1);
        let flash = session.newest_save();
        assert!(!gen3::damaged_slot(Game::Emerald, flash));
        assert!(gen3::saved_starters(Game::Emerald, flash)? == [chosen]);
        flash.to_vec()
    };
    eprintln!("Clock confirmed, Birch rescued, starter verified in lab revision 1.");
    let mut resumed = open()?;
    let mut d = WorkerDriver::start(&mut resumed)?;
    assert_eq!(d.client.revision(), Some(1));
    let cold = play(&mut d, &[Wait(300), Press(A, 40), Press(B, 15)])?;
    first_lab(&cold, chosen);
    assert!(
        cold.member() == before.member(),
        "cold Continue changed the starter"
    );
    let moved = play(&mut d, &[Walk(DOWN, 135, 110)])?;
    moved.field((0, 9), 7, 17);
    moved.same(chosen);
    let returned = rival_and_dex(&mut d, chosen)?;
    let final_party = returned.member().clone();
    assert_eq!(d.client.revision(), Some(1));
    let saved = save_in_lab(&mut d, &returned)?;
    dex(&saved, chosen);
    assert_eq!(d.flush()?, 2);
    let cold_frames = d.frames;
    drop(d);
    resumed.stop()?;
    {
        let s = session::Session::open(&folder)?;
        assert_eq!(s.revision(), 2);
        assert_eq!(s.revision_parent(2)?, Some(1));
        assert!(!gen3::damaged_slot(Game::Emerald, s.newest_save()));
        assert!(gen3::saved_starters(Game::Emerald, s.newest_save())? == [chosen]);
        assert!(s.revision_save(1)? == lab_flash, "old revision changed");
    }
    eprintln!("Rival defeated, Pokédex and five balls received. Lab revisions 1 and 2 verified.");
    let mut verify = open()?;
    let mut d = WorkerDriver::start(&mut verify)?;
    assert_eq!(d.client.revision(), Some(2));
    let latest = play(&mut d, &[Wait(300), Press(A, 40), Press(B, 15)])?;
    dex(&latest, chosen);
    assert!(
        latest.member() == &final_party,
        "cold rival win changed party"
    );
    let moved = play(&mut d, &[Walk(DOWN, 16, 30)])?;
    moved.field(LAB, 6, 9);
    moved.same(chosen);
    let last = d.frames;
    drop(d);
    verify.stop()?;
    assert_eq!(session::newest_revision(&folder)?, 2);
    eprintln!(
        "Emerald truck through first lab save in {first_frames} frames. Continue through second lab save in {cold_frames} frames. Final Continue and movement in {last} frames."
    );
    Ok(())
}
