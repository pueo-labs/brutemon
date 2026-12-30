//! Hand animated companion reactions at ten frames per second.
//! Each key sets the expression on its beat. Only the body and hands travel
//! between keys, so eyes and symbols stay crisp on the pixel grid.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Face {
    Smile,
    Blink,
    Happy,
    Shock,
    Cool,
    Sad,
    Angry,
    Look,
    Love,
    Sleep,
    Wink,
    Focus,
    Grin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    None,
    Heart,
    Spark,
    Question,
    Sweat,
    Notes,
    Fire,
    Zzz,
    Drop,
    Speed,
    Idea,
    Star,
    Tear,
    Confetti,
    Anger,
    Check,
    Loading,
    Controller,
    Mic,
    Violin,
    Seed,
    Gem,
    Grass,
    Toss,
    Impact,
    Miss,
    Hp,
    Poison,
    Spiral,
    Bolt,
    Ice,
    Potion,
    Up,
    Evolve,
    Badge,
    Hook,
    Trade,
    Egg,
    Heal,
    Trophy,
}

type Point = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pose {
    pub x: i32,
    pub y: i32,
    pub left: Point,
    pub right: Point,
    pub face: Face,
    pub effect: Effect,
    pub flip: bool,
}

#[derive(Clone, Copy)]
struct Key {
    frame: u8,
    pose: Pose,
}

impl Key {
    const fn mirrored(mut self) -> Self {
        self.pose.flip = true;
        self
    }
}

const fn k(frame: u8, drift: Point, left: Point, right: Point, face: Face, effect: Effect) -> Key {
    Key {
        frame,
        pose: Pose {
            x: drift.0,
            y: drift.1,
            left,
            right,
            face,
            effect,
            flip: false,
        },
    }
}

use Effect::*;
use Face::*;

const L: Point = (13, 35);
const R: Point = (34, 35);
const HOME: Point = (0, 0);
const IDLE: Pose = k(0, HOME, L, R, Smile, None).pose;

// Names and tracks share a single order. Every track starts and ends at
// rest. Allow a pause for the gallery portrait at frames 11 through 13.
macro_rules! reactions {
    ($($name:literal => [$($beat:expr),+ $(,)?]),+ $(,)?) => {
        pub(super) const NAMES: [&str; 56] = [$($name),+];
        const TRACKS: [&[Key]; NAMES.len()] = [$(&[$($beat),+]),+];
    };
}

reactions! {
    "Ready" => [
        k(3, (0, 1), L, R, Blink, None),
        k(6, (0, -1), (14, 30), (33, 30), Smile, None),
        k(10, HOME, (15, 31), (31, 28), Grin, Spark),
        k(16, (0, -1), (15, 31), (31, 28), Wink, None),
        k(19, HOME, L, R, Smile, None),
    ],
    "Wave" => [
        k(3, (-1, 1), L, (38, 28), Smile, None),
        k(5, (-1, -1), L, (34, 13), Happy, None),
        k(8, (0, -1), L, (41, 18), Smile, None),
        k(11, (-1, -1), L, (35, 12), Happy, Spark),
        k(14, (-1, -1), L, (35, 12), Happy, None),
        k(16, HOME, L, (41, 18), Smile, None),
        k(18, (-1, 0), L, (34, 14), Wink, None),
        k(21, HOME, L, (38, 28), Smile, None),
    ],
    "Celebrate" => [
        k(3, (0, 2), (18, 34), (29, 34), Blink, None),
        k(5, (0, -3), (8, 16), (39, 16), Grin, Star),
        k(8, (0, 1), (12, 23), (35, 23), Happy, Confetti),
        k(11, (0, -3), (10, 10), (37, 10), Happy, Confetti),
        k(14, (0, -3), (10, 10), (37, 10), Grin, Confetti),
        k(17, (0, 2), (9, 27), (38, 27), Blink, Confetti),
        k(20, HOME, L, R, Grin, None),
    ],
    "Think" => [
        k(3, (1, 0), (17, 34), (29, 31), Look, None),
        k(6, (1, 0), (19, 34), (24, 28), Blink, None),
        k(9, (1, 0), (19, 34), (24, 27), Look, Question),
        k(15, (1, 0), (19, 34), (24, 27), Focus, None),
        k(17, (0, -2), L, (36, 18), Smile, Idea),
        k(20, HOME, L, (37, 24), Wink, None),
    ],
    "Oops" => [
        k(3, (1, 0), L, (36, 28), Smile, None),
        k(5, (-2, -2), (8, 25), (38, 25), Shock, Drop),
        k(10, (-1, 1), (18, 26), (29, 26), Shock, Sweat),
        k(15, (-1, 1), (18, 26), (29, 26), Blink, Sweat),
        k(18, (0, 1), L, (35, 16), Sad, None),
        k(20, (0, 1), L, (35, 20), Smile, None),
    ],
    "Hand off" => [
        k(3, (-2, 1), (13, 32), (26, 32), Focus, Controller),
        k(6, (-2, 1), (13, 32), (26, 32), Look, Controller),
        k(8, HOME, (17, 32), (30, 32), Smile, Controller),
        k(11, (2, 0), (25, 32), (38, 32), Wink, Controller),
        k(14, (2, 0), (25, 32), (38, 32), Smile, Controller),
        k(16, (1, 0), (21, 34), (40, 28), Happy, Check),
        k(19, HOME, L, (37, 20), Happy, Check),
        k(21, HOME, L, (39, 27), Smile, None),
    ],
    "Focus" => [
        k(3, (0, 1), (16, 34), (31, 34), Blink, None),
        k(7, HOME, (12, 23), (35, 23), Focus, None),
        k(10, (0, -1), (11, 20), (36, 20), Focus, Spark),
        k(14, (0, -1), (11, 20), (36, 20), Focus, None),
        k(17, HOME, (13, 30), (34, 30), Cool, None),
        k(20, HOME, L, R, Blink, None),
    ],
    "Saved" => [
        k(4, (0, 1), (20, 33), (28, 33), Focus, None),
        k(7, (0, 2), (20, 36), (28, 36), Blink, None),
        k(10, (0, -1), (17, 31), (35, 21), Grin, Check),
        k(15, (0, -1), (17, 31), (35, 21), Cool, Check),
        k(18, (0, 1), (17, 31), (35, 24), Wink, None),
        k(20, HOME, L, R, Smile, None),
    ],
    "Side eye" => [
        k(3, HOME, L, R, Blink, None),
        k(4, HOME, L, R, Look, None),
        k(7, (1, 0), (16, 33), (31, 33), Look, None),
        k(9, (-1, 0), (23, 30), (24, 36), Blink, None),
        k(11, (-3, 0), (31, 30), (16, 34), Look, None),
        k(15, (-3, 0), (31, 30), (16, 34), Look, Question),
        k(18, (-3, 0), (31, 30), (16, 34), Blink, Question),
        k(20, (-1, 0), (23, 30), (24, 36), Look, None),
    ],
    "Slow clap" => [
        k(4, HOME, (12, 30), (35, 30), Look, None),
        k(6, (0, 1), (20, 30), (27, 30), Blink, Spark),
        k(9, HOME, (13, 30), (34, 30), Look, None),
        k(11, (0, 1), (20, 30), (27, 30), Cool, Spark),
        k(14, (0, 1), (20, 30), (27, 30), Cool, None),
        k(16, HOME, (13, 30), (34, 30), Cool, None),
        k(18, (0, 1), (20, 30), (27, 30), Blink, Spark),
        k(20, HOME, (14, 31), (33, 31), Smile, None),
    ],
    "Chef's kiss" => [
        k(3, HOME, L, (30, 32), Smile, None),
        k(6, (1, 1), (19, 32), (24, 25), Blink, None),
        k(9, (1, 2), (19, 32), (24, 25), Happy, None),
        k(10, HOME, (15, 32), (32, 25), Happy, Heart),
        k(11, (-2, -1), (9, 29), (40, 19), Wink, Heart),
        k(14, (-2, -1), (9, 29), (40, 19), Happy, Spark),
        k(16, (-1, -1), (10, 31), (41, 16), Happy, Spark),
        k(19, HOME, L, (39, 24), Smile, None),
    ],
    "Facepalm" => [
        k(3, (0, -1), L, R, Shock, None),
        k(5, HOME, L, (37, 28), Sad, None),
        k(7, (0, -1), L, (36, 14), Sad, None),
        k(8, (0, 1), L, (26, 16), Blink, Sweat),
        k(11, (-1, 3), (11, 37), (26, 19), Sad, Sweat),
        k(15, (-1, 3), (11, 37), (26, 19), Blink, None),
        k(18, (-1, 3), (11, 37), (27, 25), Sad, None),
        k(20, HOME, L, (30, 32), Sad, None),
    ],
    "Hype" => [
        k(3, (0, 2), (16, 32), (31, 32), Focus, None),
        k(5, (1, -2), (10, 11), (33, 28), Grin, Fire),
        k(8, (-1, -1), (14, 28), (37, 11), Grin, Fire),
        k(11, (0, -2), (8, 12), (39, 23), Grin, Fire),
        k(14, (0, -2), (8, 12), (39, 23), Happy, Fire),
        k(17, (0, 1), (12, 27), (35, 27), Focus, None),
        k(19, (0, -1), (9, 20), (38, 20), Grin, Spark),
    ],
    "Sleep" => [
        k(4, (0, 1), (16, 34), (31, 34), Blink, None),
        k(7, (-1, 1), (15, 28), (22, 28), Sleep, None),
        k(10, (-2, 2), (14, 26), (21, 27), Sleep, Zzz),
        k(15, (-2, 2), (14, 26), (21, 27), Sleep, Zzz),
        k(18, (-2, 1), (14, 26), (21, 27), Sleep, None),
        k(20, HOME, (15, 31), (27, 32), Blink, None),
    ],
    "Game over" => [
        k(3, (0, -1), (8, 23), (39, 23), Shock, Drop),
        k(6, HOME, (11, 26), (36, 26), Sad, None),
        k(10, (0, 3), (11, 38), (36, 38), Sad, Tear),
        k(16, (0, 3), (11, 38), (36, 38), Blink, Tear),
        k(19, (0, 2), L, R, Sad, None),
    ],
    "Love" => [
        k(3, HOME, (9, 31), (38, 31), Smile, None),
        k(6, (0, -1), (15, 28), (32, 28), Happy, None),
        k(10, (0, -2), (20, 29), (27, 29), Love, Heart),
        k(15, (0, -2), (20, 29), (27, 29), Love, Heart),
        k(18, HOME, (21, 31), (26, 31), Happy, Heart),
        k(20, HOME, (16, 32), (31, 32), Happy, None),
    ],
    "Buffering" => [
        k(3, HOME, L, R, Look, Loading),
        k(7, HOME, L, R, Look, Loading).mirrored(),
        k(10, HOME, L, R, Focus, Loading),
        k(16, HOME, L, R, Blink, Loading),
        k(19, (0, -1), (9, 30), (38, 30), Shock, Idea),
    ],
    "Rage quit" => [
        k(3, (0, 1), (18, 32), (29, 32), Focus, None),
        k(6, (0, -1), (19, 27), (28, 27), Angry, Anger),
        k(9, (0, 2), (20, 35), (27, 35), Angry, Anger),
        k(11, (0, -2), (7, 14), (40, 14), Angry, Speed),
        k(14, (0, -2), (7, 14), (40, 14), Angry, Anger),
        k(17, (0, 2), L, R, Blink, None),
        k(20, (0, 1), L, R, Look, None),
    ],
    "Mic drop" => [
        k(4, HOME, L, (27, 28), Smile, Mic),
        k(7, (0, -1), (10, 29), (27, 28), Grin, Mic),
        k(9, (0, 1), (14, 32), (27, 28), Blink, Mic),
        k(11, (1, 0), (15, 34), (39, 28), Cool, Mic),
        k(17, (1, 0), (15, 34), (39, 28), Cool, Mic),
        k(18, (1, 0), (15, 34), (39, 27), Cool, None),
        k(21, HOME, L, R, Cool, None),
    ],
    "Tiny violin" => [
        k(3, (0, 1), (14, 29), (31, 28), Sad, Violin),
        k(6, (-1, 0), (14, 29), (24, 36), Blink, Violin),
        k(8, HOME, (14, 29), (31, 28), Sad, Violin),
        k(11, (-1, 0), (14, 29), (24, 36), Sad, Violin),
        k(14, (-1, 0), (14, 29), (24, 36), Blink, Violin),
        k(17, HOME, (14, 29), (31, 28), Sad, Violin),
        k(19, (-1, 0), (14, 29), (24, 36), Wink, Violin),
        k(20, HOME, (14, 30), (27, 35), Wink, None),
    ],
    "Big brain" => [
        k(3, (0, 1), L, (36, 27), Focus, Question),
        k(6, (0, 1), L, (32, 17), Blink, None),
        k(8, HOME, L, (38, 17), Look, None),
        k(11, (1, -1), L, (35, 18), Grin, Idea),
        k(16, (1, -1), L, (35, 18), Cool, Idea),
        k(19, HOME, L, (37, 24), Smile, None),
    ],
    "Lock in" => [
        k(3, HOME, L, R, Look, None).mirrored(),
        k(6, (0, 2), (13, 27), (34, 27), Blink, None),
        k(9, HOME, (20, 33), (27, 33), Focus, Speed),
        k(11, (0, -1), (20, 31), (27, 31), Focus, Fire),
        k(16, (0, -1), (20, 31), (27, 31), Focus, None),
        k(19, HOME, (14, 32), (33, 32), Cool, None),
    ],
    "Happy dance" => [
        k(3, (-2, 0), (9, 19), (36, 34), Happy, Notes),
        k(6, (2, -2), (11, 34), (38, 19), Grin, Notes),
        k(8, HOME, (10, 28), (37, 28), Blink, None),
        k(11, (-2, -1), (8, 16), (38, 31), Happy, Notes),
        k(14, (-2, -1), (8, 16), (38, 31), Grin, Notes),
        k(17, (2, -2), (11, 34), (38, 19), Happy, Notes),
        k(20, (-1, 0), (9, 20), (36, 34), Happy, None),
    ],
    "Panic" => [
        k(3, (-2, 0), (9, 19), (37, 27), Shock, Sweat),
        k(5, (2, -1), (10, 27), (38, 19), Shock, Sweat),
        k(7, (-2, 0), (9, 19), (37, 27), Shock, Sweat),
        k(10, (0, -2), (13, 15), (34, 15), Shock, Sweat),
        k(14, (0, -2), (13, 15), (34, 15), Shock, None),
        k(16, (2, 0), (9, 27), (38, 19), Shock, Sweat),
        k(18, (-2, 0), (9, 19), (37, 27), Shock, Sweat),
        k(20, (0, 1), L, R, Blink, None),
    ],
    "Peekaboo" => [
        k(3, (0, 1), (19, 21), (28, 21), Blink, None),
        k(6, (0, 2), (19, 21), (28, 21), Blink, None),
        k(8, (-1, 1), (14, 23), (28, 21), Look, None),
        k(11, (0, -2), (8, 25), (39, 25), Grin, Star),
        k(14, (0, -2), (8, 25), (39, 25), Happy, Star),
        k(17, (0, 1), (19, 21), (28, 21), Blink, None),
        k(20, HOME, (12, 28), (35, 28), Wink, None),
    ],
    "Salute" => [
        k(4, (0, 1), L, R, Blink, None),
        k(6, (0, -1), L, (38, 19), Focus, None),
        k(9, (0, -1), L, (30, 12), Focus, Check),
        k(15, (0, -1), L, (30, 12), Wink, None),
        k(17, (0, -1), L, (39, 13), Grin, Spark),
        k(20, HOME, L, (38, 29), Smile, None),
    ],
    "High five" => [
        k(4, (2, 1), (19, 32), R, Focus, None),
        k(7, (1, -1), (12, 19), R, Grin, Speed),
        k(10, (-2, -2), (7, 11), (35, 34), Wink, Star),
        k(14, (-2, -2), (7, 11), (35, 34), Grin, None),
        k(16, HOME, (12, 20), R, Happy, None),
        k(19, HOME, (8, 25), R, Smile, None),
    ],
    "Shrug" => [
        k(4, HOME, L, R, Look, None),
        k(7, HOME, L, R, Look, None).mirrored(),
        k(10, (0, -1), (7, 26), (40, 26), Smile, Question),
        k(15, (0, -1), (7, 26), (40, 26), Blink, Question),
        k(19, HOME, (9, 31), (38, 31), Smile, None),
    ],
    "Victory lap" => [
        k(3, (-2, 1), (14, 36), (32, 28), Focus, None),
        k(5, (1, -1), (18, 29), (38, 33), Grin, Speed),
        k(7, (3, 0), (10, 34), (27, 29), Grin, Speed),
        k(10, (2, -2), (11, 14), (32, 31), Cool, Confetti),
        k(14, (2, -2), (11, 14), (32, 31), Grin, Confetti),
        k(16, HOME, (12, 30), (35, 30), Happy, None),
        k(17, HOME, (16, 29), (37, 33), Happy, Speed).mirrored(),
        k(20, (-2, -1), (10, 34), (27, 29), Grin, Speed).mirrored(),
    ],
    "Plot twist" => [
        k(3, (0, 1), (17, 34), (30, 34), Cool, None),
        k(6, (-1, 0), L, R, Look, None),
        k(9, (1, 0), L, R, Look, None).mirrored(),
        k(11, (2, -2), (13, 24), (34, 24), Shock, Question).mirrored(),
        k(15, (2, -2), (13, 24), (34, 24), Shock, None).mirrored(),
        k(19, HOME, (16, 32), (31, 32), Blink, None),
    ],
    "Not crying" => [
        k(4, HOME, L, R, Smile, Tear),
        k(7, (0, 1), (19, 23), R, Blink, Tear),
        k(10, (-1, 1), (14, 24), R, Grin, Tear),
        k(14, (-1, 1), (14, 24), R, Blink, Tear),
        k(17, HOME, L, (28, 23), Sad, Tear),
        k(19, HOME, L, (34, 25), Blink, None),
    ],
    "Take a bow" => [
        k(3, (0, -1), (8, 26), (39, 26), Happy, Confetti),
        k(6, HOME, (13, 33), (32, 29), Smile, Confetti),
        k(10, (0, 3), (13, 37), (23, 30), Blink, Spark),
        k(15, (0, 3), (13, 37), (23, 30), Blink, None),
        k(19, HOME, (11, 29), (35, 29), Grin, None),
    ],
    // Starters, encounters and battle results.
    "Starter pick" => [
        k(3, (-2, 1), L, (37, 31), Look, Question).mirrored(),
        k(5, HOME, L, R, Blink, None),
        k(6, (2, 1), L, (37, 31), Look, Question),
        k(8, (0, 2), (19, 36), (28, 36), Focus, None),
        k(11, HOME, (15, 30), (32, 30), Love, Seed),
        k(15, HOME, (15, 30), (32, 30), Happy, Seed),
        k(18, (0, -1), (18, 29), (29, 29), Happy, Heart),
        k(21, HOME, (17, 32), (30, 32), Smile, None),
    ],
    "Rare sparkle" => [
        k(3, HOME, L, R, Look, Spark),
        k(5, (-1, -2), (10, 32), (37, 32), Shock, None),
        k(8, HOME, (17, 22), (30, 22), Blink, Spark),
        k(11, (0, -2), (14, 24), (33, 24), Love, Gem),
        k(15, (0, -2), (14, 24), (33, 24), Grin, Gem),
        k(19, (0, 1), (19, 30), (28, 30), Happy, Spark),
    ],
    "Grass encounter" => [
        k(3, (1, 1), (9, 30), (32, 32), Look, Grass),
        k(6, (-1, 2), (10, 27), (33, 29), Look, Grass).mirrored(),
        k(9, (0, 3), (18, 30), (29, 30), Focus, None),
        k(11, (-1, -3), (8, 24), (36, 18), Shock, Grass),
        k(14, (-1, -3), (8, 24), (36, 18), Shock, None),
        k(17, HOME, (10, 33), (33, 27), Blink, None),
        k(20, (1, 0), (13, 31), (29, 30), Focus, None),
    ],
    "Last ball" => [
        k(3, HOME, (18, 32), (27, 32), Sad, Sweat),
        k(6, (-2, 1), (11, 25), (29, 32), Focus, Sweat),
        k(9, (-2, 2), (8, 29), (30, 13), Blink, None),
        k(10, HOME, (9, 31), (34, 14), Focus, Speed),
        k(11, (2, -1), (10, 34), (37, 23), Focus, Toss),
        k(14, (2, -1), (10, 34), (37, 23), Look, None),
        k(17, (2, 1), (13, 34), (38, 31), Look, None),
        k(20, (1, 1), (19, 31), (28, 31), Focus, Loading),
    ],
    "Critical hit" => [
        k(4, (-2, 1), (12, 29), (30, 31), Focus, None),
        k(7, (-3, 1), (9, 28), (27, 32), Angry, None),
        k(9, HOME, (16, 28), (34, 29), Focus, Speed),
        k(10, (3, -1), (17, 32), (39, 24), Angry, Impact),
        k(14, (3, -1), (17, 32), (39, 24), Grin, None),
        k(17, (1, 1), (14, 31), (32, 27), Blink, None),
        k(20, HOME, L, R, Cool, Spark),
    ],
    "Miss" => [
        k(4, (-1, 0), L, (30, 32), Focus, None),
        k(6, (2, -1), (11, 34), (39, 22), Focus, Speed),
        k(8, (3, 0), (10, 31), (39, 26), Shock, None),
        k(11, (3, 2), (9, 27), (38, 37), Look, Miss),
        k(15, (3, 2), (9, 27), (38, 37), Sad, Miss),
        k(18, (1, 0), L, (36, 34), Blink, Sweat),
    ],
    "Super effective" => [
        k(4, (0, 2), (15, 35), (32, 35), Focus, None),
        k(6, (1, -1), (9, 24), (30, 31), Angry, Impact),
        k(8, (-1, -1), (17, 31), (38, 24), Angry, Impact),
        k(11, (0, -3), (8, 26), (39, 22), Grin, Impact),
        k(14, (0, -3), (8, 26), (39, 22), Happy, Fire),
        k(17, (0, 1), (12, 29), (35, 29), Blink, None),
        k(19, HOME, (15, 33), (32, 33), Cool, None),
    ],
    "No effect" => [
        k(4, HOME, (18, 33), (29, 33), Focus, Speed),
        k(6, (0, 1), (20, 29), (27, 29), Blink, Impact),
        k(8, HOME, L, R, Look, None),
        k(11, HOME, (30, 29), (17, 29), Cool, Miss),
        k(16, HOME, (30, 29), (17, 29), Look, None),
        k(19, HOME, (23, 31), (24, 31), Blink, None),
    ],
    // Battle conditions.
    "Low HP" => [
        k(3, (-2, 0), (10, 31), (33, 27), Shock, Impact),
        k(5, (-1, 1), L, (24, 30), Blink, None),
        k(8, HOME, L, (24, 29), Sad, Hp),
        k(11, (-1, 2), (11, 38), (23, 31), Sad, Hp),
        k(15, (-1, 2), (11, 38), (23, 31), Blink, None),
        k(18, (0, 1), L, (25, 32), Focus, Hp),
    ],
    "Poisoned" => [
        k(4, (0, 1), (17, 34), (30, 34), Sad, Poison),
        k(6, (-1, 2), (21, 33), (28, 33), Blink, None),
        k(8, (1, 1), (20, 32), (29, 32), Sad, Poison),
        k(11, (0, 2), (21, 34), (26, 34), Blink, Poison),
        k(15, (0, 2), (21, 34), (26, 34), Sad, None),
        k(17, (-1, 1), (20, 33), (27, 33), Sad, Poison),
        k(20, (0, 1), (17, 34), (30, 34), Blink, None),
    ],
    "Asleep" => [
        k(3, (0, -1), (16, 31), (31, 31), Focus, None),
        k(6, (0, 1), (15, 32), (30, 32), Blink, Zzz),
        k(8, (0, -1), (13, 30), (34, 30), Shock, None),
        k(11, (1, 3), (12, 37), (35, 37), Sleep, Zzz),
        k(16, (1, 3), (12, 37), (35, 37), Sleep, None),
        k(19, (0, -1), (9, 31), (38, 31), Shock, Drop),
        k(21, HOME, L, R, Blink, None),
    ],
    "Confused" => [
        k(3, (-2, 1), (11, 26), (34, 31), Look, Question).mirrored(),
        k(6, (2, -1), (11, 29), (36, 23), Look, Spiral),
        k(8, (-1, 0), (10, 20), (36, 27), Blink, Spiral),
        k(11, (1, 1), (10, 21), (37, 21), Shock, Spiral),
        k(14, (1, 1), (10, 21), (37, 21), Blink, Spiral),
        k(17, (-1, 0), (10, 23), (35, 27), Look, None),
        k(20, HOME, L, R, Look, Question),
    ],
    "Paralyzed" => [
        k(4, (1, -1), (9, 25), (38, 25), Shock, Bolt),
        k(5, (-1, 0), (11, 27), (36, 27), Blink, Bolt),
        k(8, HOME, (11, 27), (36, 27), Blink, None),
        k(9, (1, -1), (10, 23), (37, 23), Shock, Bolt),
        k(10, (-1, 0), (9, 26), (38, 26), Shock, Bolt),
        k(15, (-1, 0), (9, 26), (38, 26), Blink, None),
        k(17, (1, -1), (11, 24), (36, 24), Shock, Bolt),
        k(19, HOME, L, R, Sad, None),
    ],
    "Frozen" => [
        k(3, (-1, 1), (19, 31), (28, 31), Sad, None),
        k(5, (1, 1), (27, 30), (20, 30), Blink, Ice),
        k(7, (-1, 1), (26, 31), (21, 31), Sad, None),
        k(9, HOME, (28, 31), (19, 31), Focus, Ice),
        k(17, HOME, (28, 31), (19, 31), Blink, Ice),
        k(19, (0, -1), (10, 28), (37, 28), Shock, Spark),
    ],
    "Burned" => [
        k(3, HOME, L, (34, 30), Look, None),
        k(5, (-2, -2), L, (38, 16), Shock, Fire),
        k(8, (-1, 0), (25, 28), (33, 26), Focus, None),
        k(11, (-2, -1), (23, 31), (41, 21), Sad, Fire),
        k(14, (-2, -1), (23, 31), (41, 21), Shock, Sweat),
        k(16, (-1, 0), (24, 29), (31, 31), Blink, None),
        k(19, HOME, (19, 31), (28, 31), Sad, None),
    ],
    // Items, milestones and the rest of the journey.
    "Potion" => [
        k(3, (0, 2), L, (35, 37), Sad, Hp),
        k(6, HOME, L, (32, 29), Look, Potion),
        k(9, (0, -1), L, (25, 25), Blink, Potion),
        k(11, (0, -1), L, (24, 23), Happy, Potion),
        k(15, (0, -1), L, (24, 23), Blink, None),
        k(17, HOME, L, (34, 29), Grin, Heal),
        k(20, HOME, L, R, Smile, Spark),
    ],
    "Level up" => [
        k(3, (0, 2), (17, 35), (30, 35), Blink, None),
        k(6, (0, 1), (13, 30), (34, 30), Focus, Up),
        k(8, HOME, (10, 24), (37, 24), Smile, None),
        k(11, (0, -3), (11, 12), (36, 12), Grin, Up),
        k(14, (0, -3), (11, 12), (36, 12), Happy, Star),
        k(17, (0, 1), (11, 27), (36, 27), Blink, None),
        k(19, (0, -1), (14, 26), (33, 26), Cool, Spark),
    ],
    "Evolution" => [
        k(4, (0, 2), (20, 33), (27, 33), Look, Question),
        k(7, (0, 1), (20, 29), (27, 29), Blink, Evolve),
        k(9, HOME, (17, 26), (30, 26), Focus, Evolve),
        k(11, (0, -2), (10, 19), (37, 19), Shock, Evolve),
        k(14, (0, -2), (10, 19), (37, 19), Blink, Spark),
        k(17, (0, -1), (8, 24), (39, 24), Happy, Star),
        k(20, HOME, (13, 29), (34, 29), Grin, None),
    ],
    "Gym badge" => [
        k(4, (0, 1), (19, 34), (28, 34), Focus, None),
        k(7, HOME, (19, 30), (28, 30), Smile, Spark),
        k(10, (-1, -1), (17, 32), (35, 13), Grin, Badge),
        k(15, (-1, -1), (17, 32), (35, 13), Wink, Badge),
        k(18, HOME, (19, 31), (28, 31), Happy, Spark),
        k(20, HOME, L, (25, 30), Cool, None),
    ],
    "Fishing bite" => [
        k(3, (1, 1), (24, 33), (32, 30), Look, None),
        k(6, (1, 1), (24, 33), (32, 30), Sleep, Zzz),
        k(8, (3, 2), (30, 36), (38, 33), Shock, Drop),
        k(11, (-2, -2), (26, 30), (36, 22), Focus, Hook),
        k(14, (-2, -2), (26, 30), (36, 22), Grin, Hook),
        k(16, (-1, 0), (25, 31), (35, 24), Grin, Hook),
        k(17, (0, 1), (23, 32), (30, 27), Blink, None),
        k(20, HOME, (15, 31), (33, 27), Look, None),
    ],
    "Trade" => [
        k(3, (-2, 1), (10, 33), (19, 33), Smile, None),
        k(6, (2, 0), (27, 30), (38, 30), Happy, Speed),
        k(9, (1, 0), (13, 29), (36, 29), Look, Trade),
        k(11, HOME, (8, 28), (39, 28), Smile, Trade),
        k(14, HOME, (8, 28), (39, 28), Look, Trade).mirrored(),
        k(15, HOME, (8, 28), (39, 28), Blink, Trade),
        k(17, (-2, 1), (10, 33), (19, 33), Happy, None),
        k(20, HOME, (19, 31), (28, 31), Grin, Check),
    ],
    "Egg hatch" => [
        k(3, (-1, 1), (18, 34), (28, 34), Look, Egg),
        k(5, (1, 1), (19, 33), (29, 33), Smile, Egg),
        k(8, (-1, 0), (15, 31), (31, 31), Blink, Egg),
        k(11, HOME, (15, 30), (32, 30), Shock, Egg),
        k(14, HOME, (15, 30), (32, 30), Blink, Spark),
        k(16, (0, -1), (13, 27), (34, 27), Love, Heart),
        k(20, HOME, (20, 31), (27, 31), Happy, None),
    ],
    "Team heal" => [
        k(3, (0, 1), L, R, Sad, None),
        k(6, (0, 1), (19, 32), (28, 32), Blink, Notes),
        k(8, HOME, (16, 30), (31, 30), Smile, Heal),
        k(11, (0, -1), (8, 23), (39, 23), Happy, Heal),
        k(15, (0, -1), (8, 23), (39, 23), Grin, Notes),
        k(18, (0, 1), (12, 31), (35, 31), Blink, None),
        k(20, HOME, L, R, Happy, Check),
    ],
    "Hall of Fame" => [
        k(3, (0, 2), (19, 35), (28, 35), Blink, None),
        k(6, HOME, (18, 30), (29, 30), Smile, Star),
        k(8, (0, -1), (11, 22), (36, 22), Grin, Confetti),
        k(11, (0, -3), (13, 10), (34, 10), Happy, Trophy),
        k(16, (0, -3), (13, 10), (34, 10), Grin, Trophy),
        k(18, HOME, (9, 22), (38, 22), Happy, Confetti),
        k(21, (0, 1), (15, 33), (32, 33), Wink, Spark),
    ],
}

pub(super) fn pose(index: usize, frame: u8) -> Pose {
    let Some(track) = TRACKS.get(index) else {
        return IDLE;
    };
    if frame == 0 || frame >= 23 {
        return IDLE;
    }
    let mut from = Key {
        frame: 0,
        pose: IDLE,
    };
    let mut to = Key {
        frame: 23,
        pose: IDLE,
    };
    for &key in *track {
        if key.frame > frame {
            to = key;
            break;
        }
        from = key;
    }
    let elapsed = i32::from(frame - from.frame);
    let span = i32::from(to.frame - from.frame);
    let mix = |a: i32, b: i32| (a * (span - elapsed) + b * elapsed + span / 2).div_euclid(span);
    let hand = |a: Point, b: Point| (mix(a.0, b.0), mix(a.1, b.1));
    Pose {
        x: mix(from.pose.x, to.pose.x),
        y: mix(from.pose.y, to.pose.y),
        left: hand(from.pose.left, to.pose.left),
        right: hand(from.pose.right, to.pose.right),
        ..from.pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_track_is_ordered_bounded_and_returns_home() {
        for (index, keys) in TRACKS.iter().enumerate() {
            assert!(keys.iter().all(|key| (1..23).contains(&key.frame)));
            assert!(keys.windows(2).all(|pair| pair[0].frame < pair[1].frame));
            assert_eq!(pose(index, 0), IDLE);
            assert_eq!(pose(index, 23), IDLE);
            for frame in 0..24 {
                let p = pose(index, frame);
                assert!(p.x.abs() <= 3 && p.y.abs() <= 3);
                for (x, y) in [p.left, p.right] {
                    assert!((5..=42).contains(&x) && (5..=42).contains(&y));
                }
            }
        }
        assert_eq!(pose(usize::MAX, 12), IDLE);
        assert_eq!(pose(2, u8::MAX), IDLE);
    }

    #[test]
    fn game_moments_keep_their_gallery_order_and_cues() {
        assert_eq!(NAMES[32], "Starter pick");
        assert_eq!(NAMES[55], "Hall of Fame");
        let cues = [
            Seed, Gem, Grass, Toss, Impact, Miss, Impact, Miss, Hp, Poison, Zzz, Spiral, Bolt, Ice,
            Fire, Potion, Up, Evolve, Badge, Hook, Trade, Egg, Heal, Trophy,
        ];
        assert_eq!(NAMES.len(), 32 + cues.len());
        for (index, cue) in cues.into_iter().enumerate() {
            assert_eq!(pose(32 + index, 12).effect, cue);
        }
    }

    #[test]
    fn portraits_are_distinct_and_held_for_three_ticks() {
        for (index, name) in NAMES.iter().enumerate() {
            let portrait = pose(index, 12);
            assert_ne!(portrait, IDLE);
            assert_eq!(portrait, pose(index, 11), "{name}");
            assert_eq!(portrait, pose(index, 13), "{name}");
            assert!(!NAMES[..index].contains(name));
            assert!(
                (0..index).all(|other| pose(other, 12) != portrait),
                "{name}"
            );
        }
    }
}
