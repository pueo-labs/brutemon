//! Ice Path B1F. Move the central pair, drop boulder 2 into its hole,
//! then jump through hole 3 to line up with the stop on B2F.
use crate::{
    Result,
    errand::press,
    game::{
        crystal_care::MOVE_STRENGTH,
        crystal_puzzles::{
            ICE_PATH_B1F as FLOOR, ICE_PATH_B1F_BOULDERS as ROCKS,
            ICE_PATH_B1F_CENTRAL_BOULDERS as PAIR, ICE_PATH_B1F_HOLE_3 as JUMP,
            ICE_PATH_B1F_HOLES as HOLES, ICE_PATH_B1F_LADDER_FROM_1F as START,
            ICE_PATH_B2F_MAHOGANY_SIDE as LOWER,
        },
    },
    ice_path::settle,
    observation::{AREA_BORDER, Facing, Observation, Scene},
    olivine::{answer_field_move_prompt, find_move_knower},
    puzzle::{BoulderGoal, BoulderPuzzle, BoulderState, BoulderStep, next_boulder_action},
    routine::{A, Driver},
    walk,
    world::{Capabilities, Direction, WorldGraph},
};

type Tile = (u8, u8);

pub(crate) fn position(obs: &Observation) -> Result<Tile> {
    let loc = obs.location.as_ref().ok_or("Missing Ice Path position")?;
    Ok((loc.x, loc.y))
}

fn dropped(obs: &Observation) -> Result<bool> {
    obs.story_facts
        .as_ref()
        .and_then(|f| f.flag("ice_path_boulder_2"))
        .ok_or_else(|| "Unread second boulder event".into())
}

pub(crate) fn rock(obs: &Observation, (x, y): Tile) -> Result<bool> {
    let border = AREA_BORDER as usize;
    let cell = obs
        .area
        .as_ref()
        .and_then(|rows| rows.get(border + usize::from(y)))
        .and_then(|row| row.as_bytes().get(border + usize::from(x)))
        .ok_or("Unread Ice Path boulder tile")?;
    Ok(*cell == b'o')
}

pub(crate) fn activate(
    driver: &mut impl Driver,
    obs: &Observation,
    dir: Direction,
    same_phase: impl Fn(&Observation) -> bool,
) -> Result<Observation> {
    let turned = walk::tap(driver, dir.key())?;
    let faced = settle(driver, turned)?;
    if faced.frame <= obs.frame
        || faced.location != obs.location
        || faced.facing.map(Facing::step) != Some(dir.delta())
        || faced.ahead() != Some(b'o')
        || !same_phase(&faced)
        || find_move_knower(&faced, MOVE_STRENGTH).is_none()
    {
        return Err("Cannot confirm Strength beside the boulder".into());
    }
    driver.run(&press(A))?;
    let used = answer_field_move_prompt(driver, "STRENGTH", 8_000)?;
    let after = settle(driver, used)?;
    if after.frame <= faced.frame || after.location != faced.location || !same_phase(&after) {
        return Err("Lost position during Strength".into());
    }
    Ok(after)
}

pub(crate) fn descend(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    let node = graph.map(FLOOR).ok_or("Missing Ice Path B1F")?;
    let caps = Capabilities {
        strength: find_move_knower(current, MOVE_STRENGTH).is_some(),
        require_badges: true,
        johto_badges: current
            .story_facts
            .as_ref()
            .and_then(|f| f.johto_badges)
            .unwrap_or(0),
        ..Capabilities::none()
    };
    if !caps.can_strength()
        || current.scene != Scene::Overworld
        || walk::map_key(current) != Some(FLOOR.to_walk_key())
        || position(current)? != START
        || dropped(current)?
    {
        return Err(
            "Expected Ice Path B1F ladder, Strength and an untouched second boulder".into(),
        );
    }

    // Other boulders and exits never participate. After the drop keep the
    // player out of hole 2, which remains a pit on this floor.
    let mut puzzle = BoulderPuzzle::new([HOLES[1]])
        .with_obstacles([ROCKS[0], ROCKS[3]])
        .with_obstacles(
            node.warps
                .iter()
                .map(|w| (w.x, w.y))
                .filter(|p| *p != HOLES[1] && *p != JUMP),
        );
    let mut state = BoulderState::new(START, PAIR.to_vec(), Vec::new());
    let mut goal = BoulderGoal::FillHoles {
        holes: vec![HOLES[1]],
    };
    let mut active = false;
    let mut obs = current.clone();
    for _ in 0..180 {
        let step = next_boulder_action(node, &puzzle, &state, &goal, &caps)
            .ok_or_else(|| format!("No B1F route from {state:?}"))?;
        let dir = step.direction();
        if let BoulderStep::Push {
            boulder_from,
            boulder_to,
            ..
        } = step
        {
            if !rock(&obs, boulder_from)? || rock(&obs, boulder_to)? {
                return Err(format!("Unexpected B1F boulder layout for {step:?}").into());
            }
            if !active {
                obs = activate(driver, &obs, dir, |o| matches!(dropped(o), Ok(false)))?;
                active = true;
                continue;
            }
        }
        let before = obs.frame;
        let moved = walk::tap(driver, dir.key())?;
        obs = settle(driver, moved)?;
        if obs.frame <= before {
            return Err("Stale Ice Path boulder observation".into());
        }
        let here = position(&obs)?;
        if walk::map_key(&obs) != Some(FLOOR.to_walk_key()) {
            if matches!(step, BoulderStep::Walk { to: JUMP, .. })
                && walk::map_key(&obs) == Some(LOWER.to_walk_key())
                && here == (4, 12)
                && dropped(&obs)?
            {
                return Ok(obs);
            }
            return Err(format!("Unexpected Ice Path landing at {:?}", obs.location).into());
        }
        // A tap can turn in place, or start a battle before a step. Use
        // only a confirmed displacement to update the boulder model.
        match step {
            BoulderStep::Walk { to, .. } => {
                if here != to && here != state.player {
                    return Err(format!("Unexpected B1F walk to {here:?}, expected {to:?}").into());
                }
            }
            BoulderStep::Push {
                boulder_from,
                boulder_to,
                dropped_into_hole,
                ..
            } => {
                if here != state.player && here != boulder_from {
                    return Err(format!("Lost position on B1F push: {here:?}").into());
                }
                if !rock(&obs, boulder_from)? {
                    if dropped_into_hole {
                        if !dropped(&obs)? || rock(&obs, boulder_to)? {
                            return Err("Missing Ice Path boulder drop proof".into());
                        }
                        puzzle.static_obstacles.insert(boulder_to);
                        state.filled_holes.push(boulder_to);
                        goal = BoulderGoal::ReachTile {
                            tiles: vec![JUMP],
                            allow_pits: true,
                        };
                    } else if rock(&obs, boulder_to)? {
                        state.boulders.push(boulder_to);
                    } else {
                        return Err(format!("Lost B1F boulder moving to {boulder_to:?}").into());
                    }
                    state.boulders.retain(|p| *p != boulder_from);
                    state.boulders.sort_unstable();
                }
            }
        }
        if dropped(&obs)? == state.filled_holes.is_empty() {
            return Err("Unexpected Ice Path boulder event".into());
        }
        state.player = here;
    }
    Err(format!("Ice Path boulder limit at {state:?}").into())
}
