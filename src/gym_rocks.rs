//! Blackthorn Gym 2F. Drop the two rocks that open the eastern path on 1F.
use crate::{
    Result,
    game::{
        crystal_care::MOVE_STRENGTH,
        crystal_puzzles::{
            BLACKTHORN_GYM_2F as FLOOR, BLACKTHORN_GYM_2F_HOLES as HOLES,
            BLACKTHORN_GYM_2F_SOUTH_BOULDERS as SOUTH, BLACKTHORN_GYM_2F_STAIRS_EAST as EXIT,
            BLACKTHORN_GYM_2F_STAIRS_WEST as ENTRY, BLACKTHORN_GYM_2F_TOP_BOULDERS as TOP,
            BLACKTHORN_GYM_2F_WEST_BOULDERS as WEST, blackthorn_gym_2f_boulder_puzzle,
        },
    },
    ice_boulders::{activate, position, rock},
    ice_path::settle,
    observation::{Observation, Scene},
    olivine::find_move_knower,
    puzzle::{BoulderGoal, BoulderPuzzle, BoulderState, BoulderStep, next_boulder_action},
    routine::Driver,
    walk,
    world::{Capabilities, MapKey, WorldGraph},
};

const LOWER: MapKey = MapKey::new(5, 1);
type Tile = (u8, u8);

// The western hole does not open either of the two eastern crossings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bridges {
    south: bool,
    top: bool,
}

impl Bridges {
    fn read(obs: &Observation) -> Result<Self> {
        let facts = obs
            .story_facts
            .as_ref()
            .ok_or("Unread Blackthorn story facts")?;
        Ok(Self {
            south: facts
                .flag("blackthorn_boulder_3")
                .ok_or("Unread southern bridge")?,
            top: facts
                .flag("blackthorn_boulder_1")
                .ok_or("Unread upper bridge")?,
        })
    }

    // Freeze the other rooms so that each BFS can move at most two rocks.
    // The second rock in each pair never falls and can move during the solve.
    fn section(self, player: Tile, rocks: &[Tile]) -> (BoulderPuzzle, BoulderState, BoulderGoal) {
        let (pair, hole) = if !self.south {
            (SOUTH, HOLES[1])
        } else if !self.top {
            (TOP, HOLES[2])
        } else {
            let puzzle = BoulderPuzzle::new([])
                .with_obstacles(HOLES.iter().copied())
                .with_obstacles(rocks.iter().copied())
                .with_obstacles([(4, 1), (4, 11), ENTRY]);
            return (
                puzzle,
                BoulderState::new(player, vec![], vec![]),
                BoulderGoal::ReachTile {
                    tiles: vec![EXIT],
                    allow_pits: false,
                },
            );
        };
        let (puzzle, state, goal) = blackthorn_gym_2f_boulder_puzzle(player, pair, hole);
        let puzzle = puzzle
            .with_obstacles([ENTRY, EXIT])
            .with_obstacles(HOLES.iter().copied().filter(|p| *p != hole))
            .with_obstacles(rocks.iter().copied().filter(|p| !pair.contains(p)));
        (puzzle, state, goal)
    }
}

/// Enter from the western ladder. A fresh visit resets loose rocks while
/// completed bridges persist, including after losing a trainer battle.
pub(crate) fn clear_floor(
    driver: &mut impl Driver,
    graph: &WorldGraph,
    current: &Observation,
) -> Result<Observation> {
    let node = graph.map(FLOOR).ok_or("Missing Blackthorn Gym 2F")?;
    let mut bridges = Bridges::read(current)?;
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
    if current.scene != Scene::Overworld
        || walk::map_key(current) != Some(FLOOR.to_walk_key())
        || position(current)? != ENTRY
        || ((!bridges.south || !bridges.top) && !caps.can_strength())
    {
        return Err(
            "Expected the west Blackthorn ladder and usable Strength for remaining rocks".into(),
        );
    }
    let mut rocks = WEST.to_vec();
    for (pair, done) in [(SOUTH, bridges.south), (TOP, bridges.top)] {
        rocks.extend_from_slice(&pair[usize::from(done)..]);
    }
    let (mut puzzle, mut state, mut goal) = bridges.section(ENTRY, &rocks);
    let mut obs = current.clone();
    let mut active = false;
    for _ in 0..180 {
        let step = next_boulder_action(node, &puzzle, &state, &goal, &caps)
            .ok_or_else(|| format!("No Blackthorn Gym route from {state:?}"))?;
        let dir = step.direction();
        if let BoulderStep::Push {
            boulder_from,
            boulder_to,
            ..
        } = step
        {
            if !rock(&obs, boulder_from)? || rock(&obs, boulder_to)? {
                return Err(format!("Unexpected Blackthorn layout for {step:?}").into());
            }
            if !active {
                obs = activate(driver, &obs, dir, |o| {
                    Bridges::read(o).ok() == Some(bridges)
                        && o.story_facts
                            .as_ref()
                            .and_then(|f| f.flag("ice_path_boulder_2"))
                            == Some(true)
                })?;
                if Bridges::read(&obs)? != bridges {
                    return Err("Bridge changed during Strength".into());
                }
                active = true;
                continue;
            }
        }

        let before = obs.frame;
        let moved = walk::tap(driver, dir.key())?;
        obs = settle(driver, moved)?;
        if obs.frame <= before {
            return Err("Stale Blackthorn Gym observation".into());
        }
        let here = position(&obs)?;
        let after = Bridges::read(&obs)?;
        if walk::map_key(&obs) != Some(FLOOR.to_walk_key()) {
            if matches!(step, BoulderStep::Walk { to: EXIT, .. })
                && walk::map_key(&obs) == Some(LOWER.to_walk_key())
                && here == EXIT
                && bridges.south
                && bridges.top
                && after == bridges
            {
                return Ok(obs);
            }
            return Err(format!("Unexpected Blackthorn Gym landing at {:?}", obs.location).into());
        }

        match step {
            BoulderStep::Walk { to, .. } => {
                if here != to && here != state.player {
                    return Err(
                        format!("Unexpected Blackthorn walk to {here:?}, expected {to:?}").into(),
                    );
                }
            }
            BoulderStep::Push {
                boulder_from,
                boulder_to,
                dropped_into_hole,
                ..
            } => {
                if here != state.player && here != boulder_from {
                    return Err(format!("Lost position on Blackthorn push at {here:?}").into());
                }
                if !rock(&obs, boulder_from)? {
                    rocks.retain(|p| *p != boulder_from);
                    if dropped_into_hole {
                        if rock(&obs, boulder_to)? {
                            return Err("Boulder still visible in Blackthorn pit".into());
                        }
                        if boulder_to == HOLES[1] {
                            bridges.south = true;
                        } else if boulder_to == HOLES[2] {
                            bridges.top = true;
                        } else {
                            return Err("Wrong Blackthorn pit".into());
                        }
                        (puzzle, state, goal) = bridges.section(here, &rocks);
                    } else if rock(&obs, boulder_to)? {
                        rocks.push(boulder_to);
                        state.boulders.retain(|p| *p != boulder_from);
                        state.boulders.push(boulder_to);
                        state.boulders.sort_unstable();
                    } else {
                        return Err(
                            format!("Lost Blackthorn boulder moving to {boulder_to:?}").into()
                        );
                    }
                }
            }
        }
        if after != bridges {
            return Err(
                format!("Expected Blackthorn bridges {bridges:?}, observed {after:?}").into(),
            );
        }
        state.player = here;
    }
    Err(format!("Blackthorn Gym step limit at {state:?}").into())
}
