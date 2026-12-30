//! Pixel cues for the companion. Keep the eyes and controller unobstructed.
use super::{
    acting::{Effect, Pose},
    sprite::Canvas,
};

const INK: u32 = 0x221d38;
const WHITE: u32 = 0xfff6d8;
const GOLD: u32 = 0xffc652;
const RED: u32 = 0xff5266;
const MINT: u32 = 0x59e3b6;
const BLUE: u32 = 0x58cafa;
const LILAC: u32 = 0xb194ff;

// A one-pixel ink edge keeps the same drawing readable on light and dark themes.
fn tile(c: &mut Canvas, x: i32, y: i32, rows: &[&str], tint: u32) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, pixel) in row.bytes().enumerate() {
            let color = match pixel {
                b'#' => INK,
                b'+' => tint,
                b'*' => WHITE,
                b'o' => GOLD,
                b'=' => 0xd97b33,
                b'~' => 0x4864b8,
                b'%' => 0x17866f,
                b'@' => 0x8547b9,
                b'r' => RED,
                b'm' => MINT,
                b'-' => 0x595783,
                _ => continue,
            };
            c.dot(x + dx as i32, y + dy as i32, color);
        }
    }
}

fn glint(c: &mut Canvas, x: i32, y: i32, size: i32, tint: u32) {
    c.rect(x - size, y - 1, size * 2 + 1, 3, INK);
    c.rect(x - 1, y - size, 3, size * 2 + 1, INK);
    c.line(x - size + 1, y, x + size - 1, y, tint);
    c.line(x, y - size + 1, x, y + size - 1, tint);
    c.dot(x, y, WHITE);
}

const DROP: &[&str] = &[
    "...#...", "..#+#..", "..#+#..", ".#+++#.", "#+*+++#", "#+*+++#", "#+++++#", ".#+++#.",
    "..###..",
];

const NOTE: &[&str] = &[
    "...####", "...#++#", "...#++#", "...#+##", "...#+#.", ".###+#.", "#++++#.", "#+++#..",
    ".###...",
];

const PAD: &[&str] = &[
    "..####..####..",
    ".#****##****#.",
    ".#*+#****rr+#.",
    "#*+###+++rr++#",
    "#*++#++mm++++#",
    "#*+++++mm+++-#",
    "#+++------++-#",
    "#++-######+--#",
    "#--#......#--#",
    ".##........##.",
];

const MICROPHONE: &[&str] = &[
    "..####.....",
    ".#**++#....",
    "#**+++~#...",
    "#*++~~+#...",
    "#++~~+~#...",
    "#+~~+~##...",
    ".#~~-#o#...",
    "..###oo-#..",
    "....##-+-#.",
    "......#---#",
    ".......#--#",
    "........##.",
];

const VIOLIN: &[&str] = &[
    "..............####...",
    ".........###.#*o++#..",
    ".##.....#*o+#oo+++=#.",
    "#oo######o++=+++#o=#.",
    "#=---------------==#.",
    ".##*****o*o*o*o*o==#.",
    "...######o++=+++#o=#.",
    "........#=++#=++++=#.",
    ".........###.#====#..",
    "..............####...",
];

const ZED: &[&str] = &[
    "#######", "#+++++#", "###++##", "..#+#..", ".#++###", "#+++++#", "#######",
];

const SPROUT: &[&str] = &[
    "........####.",
    ".......#+++#.",
    ".####.#++*+#.",
    ".#+++#++*%#..",
    ".#+*++#%%#...",
    "..#%%+#%#....",
    "...###+#.....",
    ".....#+#.....",
    "....#####....",
    "...#*ooo=#...",
    "...#oo===#...",
    "....#####....",
];

const JEWEL: &[&str] = &[
    "...#######...",
    "..#**#++#+#..",
    ".#**#++++#+#.",
    "#**#*****#++#",
    "#++#+++++#~~#",
    ".#+~#+++#~~#.",
    "..#+#+++#~#..",
    "...#~#+#~#...",
    "....##+##....",
    ".....#+#.....",
    "......#......",
];

const TUFT: &[&str] = &[
    "......#......",
    ".#...#+#.....",
    ".##..#+#..##.",
    ".#+##+*###%#.",
    "..#+%+*#++#..",
    "..#+%++++%#..",
    "...#%+%+%#...",
    "....#####....",
];

const ORB: &[&str] = &[
    "...####...",
    ".##++++##.",
    ".#**++++#.",
    "#+**++~~+#",
    "#++++~oo~#",
    "#+++~o**o#",
    "#++~~ooo~#",
    ".#~~~~~~#.",
    ".##++++##.",
    "...####...",
];

const CRASH: &[&str] = &[
    "......#.......",
    "..#...##....#.",
    "..##.#o#..##..",
    "...#+#o###o#..",
    "...#oo**oo#...",
    "####o****o###.",
    ".#+o*****oo++#",
    "..#oo*****###.",
    ".##+oo***o#...",
    "##++#oo+ooo#..",
    "..##.#o##++#..",
    ".....##..##+#.",
    ".....#.....##.",
];

const BUBBLE: &[&str] = &[
    "..###..", ".#+++#.", "#+**++#", "#+*++@#", "#+++@@#", ".#@@@#.", "..###..",
];

const VORTEX: &[&str] = &[
    "...######...",
    "..#++++++#..",
    ".#+######+#.",
    "#+#......#+#",
    "#+#.####.#+#",
    "#+##++++##+#",
    "#+##+##+##+#",
    "#+##++##.#+#",
    ".#+####.#+#.",
    "..#++++++#..",
    "...######...",
];

const ZAP: &[&str] = &[
    "....#######",
    "....#*ooo#.",
    "...#*ooo#..",
    "..#*ooo#...",
    "..#ooo#....",
    ".#oooo####.",
    "#oooooooo#.",
    "####ooo+#..",
    "...#oo+#...",
    "..#oo+#....",
    "..#o+#.....",
    ".#o+#......",
    ".#+#.......",
    ".##........",
];

const ICICLE: &[&str] = &[
    "....#....",
    "...#+#...",
    "..#*++#..",
    ".#**++~#.",
    ".#*+++~#.",
    ".#*++~~#.",
    ".#*++~~#.",
    "..#+~~#..",
    "...###...",
];

const FLASK: &[&str] = &[
    "....#####....",
    "....#oo=#....",
    "...#######...",
    "...#**+++#...",
    "....#*+~#....",
    "...#**++~#...",
    "..#**++++~#..",
    ".#**++++++~#.",
    ".#*+@@@++@@#.",
    ".#*@@@@@@@@#.",
    "..#@@@@@@@#..",
    "...#######...",
];

const ARROW: &[&str] = &[
    ".....#.....",
    "....#+#....",
    "...#+*+#...",
    "..#++*++#..",
    ".#++***++#.",
    "#+++***+++#",
    "####+*+####",
    "...#+++#...",
    "...#+++#...",
    "...#####...",
];

const MEDAL: &[&str] = &[
    "....#####....",
    "..##**ooo##..",
    ".#*ooooooo=#.",
    ".#oo##+##o=#.",
    "#oo#++*++#o=#",
    "#oo#*****#o=#",
    "#oo#++*++#o=#",
    ".#oo##+##o=#.",
    ".#=ooooooo=#.",
    "..##=====##..",
    "..#+#####+#..",
    ".#+++#.#+++#.",
    ".#+##...##+#.",
    ".##.......##.",
];

const EGG: &[&str] = &[
    "....#####....",
    "...#*****#...",
    "..#*****++#..",
    "..#****+++#..",
    ".#******++~#.",
    ".#*++*****~#.",
    "#*++++*****~#",
    "#*++++*****~#",
    "#**++***++~~#",
    ".#*****++~~#.",
    ".#~~***~~~~#.",
    "..##~~~~~##..",
    "....#####....",
];

const CROSS: &[&str] = &[
    "...#####...",
    "...#***#...",
    "...#*++#...",
    "####*++####",
    "#****+++++#",
    "#+++++++++#",
    "#+++++++++#",
    "####+++####",
    "...#+++#...",
    "...#+++#...",
    "...#####...",
];

const CUP: &[&str] = &[
    "...#########...",
    "...#**ooooo#...",
    ".#############.",
    "#oo#o*oooo=#oo#",
    "#o##o*oooo=##o#",
    "#o##o*oooo=##o#",
    ".#oo#ooooo#oo#.",
    "..###=ooo=###..",
    ".....#===#.....",
    "......#o#......",
    ".....#ooo#.....",
    "...#########...",
    "...#++ooo++#...",
    "...#########...",
];

pub(super) fn draw(c: &mut Canvas, pose: Pose, frame: u8) {
    let t = i32::from(frame) % 24;
    // Ease in and out at the extremes. Offset paired cues by half a cycle.
    let bob = [0, 0, 1, 2, 3, 3, 3, 3, 2, 1, 0, 0][(t % 12) as usize];
    let pulse = 2 + bob / 2;
    match pose.effect {
        Effect::None => (),
        Effect::Controller => {
            let x = (pose.left.0 + pose.right.0) / 2 + pose.x;
            tile(c, x - 6, pose.left.1 + pose.y - 4, PAD, 0xc9d7ff);
        }
        Effect::Mic => {
            let x = pose.right.0 + pose.x;
            let y = pose.right.1 + pose.y;
            let fall = (t - 13).max(0);
            tile(c, x - 7, y - 6 + fall * fall, MICROPHONE, 0xc9d7ff);
            if fall > 1 {
                c.rect(x + 4, y, 1, fall + 1, GOLD);
                c.rect(x + 6, y + 3, 1, fall, WHITE);
            } else {
                tile(c, 4 + bob, 8 - bob, NOTE, MINT);
            }
        }
        Effect::Violin => {
            let x = pose.left.0 + pose.x;
            let y = pose.left.1 + pose.y;
            tile(c, x - 2, y - 4, VIOLIN, 0xff8744);
            let grip_x = pose.right.0 + pose.x;
            let grip_y = pose.right.1 + pose.y;
            for dx in [-1, 1, 0] {
                c.line(
                    x + 6 + dx,
                    y - 5,
                    grip_x + dx,
                    grip_y,
                    if dx == 0 { WHITE } else { INK },
                );
            }
            tile(c, 36 + bob, 9 - bob, NOTE, LILAC);
            tile(c, 4, 4 + bob, NOTE, MINT);
        }
        Effect::Heart => {
            tile(
                c,
                34,
                5 - bob,
                &[
                    ".###..###.",
                    "#+++##+++#",
                    "#+*++++++#",
                    "#++++++++#",
                    ".#++++++#.",
                    "..#++++#..",
                    "...#++#...",
                    "....##....",
                ],
                RED,
            );
            glint(c, 10, 5 + bob, 5 - pulse, GOLD);
        }
        Effect::Spark => {
            glint(c, 40, 9 - bob, pulse + 1, GOLD);
            glint(c, 7, 19 + bob, 5 - pulse, MINT);
            glint(c, 11, 6, pulse, WHITE);
        }
        Effect::Question => tile(
            c,
            36,
            5 - bob,
            &[
                "..#####..",
                ".#+++++#.",
                "#++###++#",
                "#++#.#++#",
                ".##.#++#.",
                "...#++#..",
                "...#++#..",
                "....##...",
                "...#++#..",
                "...#++#..",
                "....##...",
            ],
            GOLD,
        ),
        Effect::Sweat => {
            tile(c, 35 + bob, 7 + bob, DROP, BLUE);
            if t % 12 < 6 {
                c.line(39, 4, 41, 2, BLUE);
                c.rect(43, 6, 3, 2, BLUE);
            }
        }
        Effect::Notes => {
            tile(c, 36 + bob, 11 - 2 * bob, NOTE, LILAC);
            tile(c, 3 + bob, 2 + 2 * bob, NOTE, MINT);
        }
        Effect::Fire => {
            // Change the flame silhouette while keeping the hot core anchored.
            let tip = if t % 6 < 3 {
                [".#........", ".##....#..", ".#+#..##..", ".#++##+#.."]
            } else {
                ["......#...", "..#..##...", "..####+#..", ".#++#++#.."]
            };
            tile(c, 36, 5 - bob / 2, &tip, RED);
            tile(
                c,
                36,
                9 - bob / 2,
                &[
                    ".#++++++#.",
                    "#+++o+++#.",
                    "#++oo+++##",
                    "#++ooo+++#",
                    "#+oo*oo++#",
                    ".#oo*ooo#.",
                    "..#oooo#..",
                    "...####...",
                ],
                RED,
            );
        }
        Effect::Zzz => {
            tile(c, 30, 5 + bob / 2, ZED, LILAC);
            tile(c, 39, 4 - bob, ZED, BLUE);
        }
        Effect::Drop => {
            let phase = t % 12;
            if phase < 10 {
                tile(c, 38, 3 + phase * phase / 3, DROP, BLUE);
            } else {
                c.rect(36, 37, 10, 2, BLUE);
                c.rect(35, 35, 2, 2, WHITE);
                c.rect(44, 34, 2, 2, WHITE);
            }
        }
        Effect::Speed => {
            for (i, y) in [17, 24, 31].into_iter().enumerate() {
                let dx = (t + 4 * i as i32) % 6;
                let x = if pose.flip { 35 + dx } else { 1 };
                c.rect(x, y, 12 - dx, 3, INK);
                c.rect(x + 1, y + 1, 10 - dx, 1, if i == 1 { GOLD } else { WHITE });
            }
        }
        Effect::Idea => {
            tile(
                c,
                35,
                5,
                &[
                    "...####...",
                    ".##++++##.",
                    ".#+*++++#.",
                    "#+*++++++#",
                    "#+++++++#.",
                    ".#++++++#.",
                    "..#++++#..",
                    "..######..",
                    "..#****#..",
                    "...####...",
                ],
                GOLD,
            );
            if bob > 0 {
                c.rect(39, 1, 2, 3, GOLD);
                c.line(33, 5, 31, 3, GOLD);
                c.line(45, 5, 47, 3, GOLD);
            }
        }
        Effect::Star => {
            tile(
                c,
                34,
                5 - bob,
                &[
                    ".....#.....",
                    "....#+#....",
                    "....#+#....",
                    "####+++####",
                    "#++*++++++#",
                    ".#+++++++#.",
                    "..#+++++#..",
                    "..#+++++#..",
                    ".#+++#+++#.",
                    ".#+##.##+#.",
                    ".##.....##.",
                ],
                GOLD,
            );
            glint(c, 9, 7 + bob, pulse, WHITE);
        }
        Effect::Tear => {
            let phase = t % 12;
            let x = 18 + pose.x;
            c.rect(x, 23 + pose.y, 2, 2, BLUE);
            if phase < 10 {
                let y = 24 + pose.y + phase * phase / 5;
                c.rect(x - 1, y, 3, 4, BLUE);
                c.dot(x, y + 1, WHITE);
            }
        }
        Effect::Confetti => {
            for (i, x) in [3, 9, 13, 36, 40, 44].into_iter().enumerate() {
                let phase = (t + i as i32 * 7) % 24;
                let dx = [0, 1, 1, 0, -1, -1][(phase % 6) as usize];
                let (w, h): (i32, i32) = if phase % 6 < 3 { (3, 2) } else { (2, 3) };
                c.rect(
                    x + dx,
                    phase * 2,
                    w,
                    h.min(48 - phase * 2),
                    [RED, MINT, GOLD, BLUE][i % 4],
                );
            }
        }
        Effect::Anger => tile(
            c,
            34 + bob / 2,
            5 - bob / 2,
            &[
                "..##..##..",
                "..#+##+#..",
                "###+##+###",
                "#++#..#++#",
                ".##....##.",
                ".##....##.",
                "#++#..#++#",
                "###+##+###",
                "..#+##+#..",
                "..##..##..",
            ],
            RED,
        ),
        Effect::Check => tile(
            c,
            34,
            6 - bob,
            &[
                "........##.",
                ".......#++#",
                "......#++#.",
                ".##..#++#..",
                "#++##++#...",
                ".#++++#....",
                "..#++#.....",
                "...##......",
            ],
            MINT,
        ),
        Effect::Loading => {
            for i in 0..3 {
                let lift = (t / 2) % 3 == i;
                c.rect(17 + i * 5, if lift { 1 } else { 4 }, 4, 4, INK);
                c.rect(
                    18 + i * 5,
                    if lift { 2 } else { 5 },
                    2,
                    2,
                    if lift { GOLD } else { WHITE },
                );
            }
        }
        Effect::Seed | Effect::Egg => {
            let x = (pose.left.0 + pose.right.0) / 2 + pose.x - 6;
            let y = pose.left.1 + pose.y - 2;
            if pose.effect == Effect::Seed {
                tile(c, x, y, SPROUT, MINT);
                glint(c, 37, 9 - bob, pulse + 1, GOLD);
            } else {
                tile(c, x, y, EGG, MINT);
                if t >= 11 {
                    c.line(x + 6, y, x + 4, y + 3, INK);
                    c.line(x + 4, y + 3, x + 7, y + 3, INK);
                    c.line(x + 7, y + 3, x + 5, y + t - 6, INK);
                    glint(c, 10, 14 - bob, pulse, GOLD);
                    glint(c, 38, 9 + bob, 5 - pulse, GOLD);
                }
            }
        }
        Effect::Gem => {
            tile(c, 33, 4 - bob, JEWEL, BLUE);
            glint(c, 34, 6 - bob, pulse, WHITE);
            glint(c, 7, 10 + bob, 6 - pulse, GOLD);
            glint(c, 42, 25 - bob, pulse, MINT);
        }
        Effect::Grass => {
            for (x, y) in [(1, 36), (34, 36), (9, 38), (25, 38), (17, 39)] {
                tile(c, x, y + (t + x) / 2 % 2, TUFT, MINT);
            }
            if t >= 11 {
                tile(
                    c,
                    38,
                    2,
                    &[
                        ".####.", "#++++#", "#+*++#", "#++++#", ".#++#.", ".#++#.", "..##..",
                        ".#++#.", ".#++#.", "..##..",
                    ],
                    RED,
                );
            }
        }
        Effect::Toss => {
            let (x, y) = match t {
                11 => (35, 11),
                12 => (36, 6),
                _ => (38, 3),
            };
            c.line(x, y + 10, x + 2, y + 7, WHITE);
            c.line(x + 2, y + 13, x + 4, y + 10, GOLD);
            tile(c, x, y, ORB, MINT);
        }
        Effect::Impact => {
            tile(c, 33, 3 + bob, CRASH, RED);
            tile(c, 1, 10 - bob, CRASH, RED);
        }
        Effect::Miss => {
            tile(
                c,
                34 + bob / 2,
                2 + bob,
                &[
                    ".##......##.",
                    "#++#....#++#",
                    "#+++#..#+++#",
                    ".#+++##+++#.",
                    "..#++++++#..",
                    "...#++++#...",
                    "..#++++++#..",
                    ".#+++##+++#.",
                    "#+++#..#+++#",
                    "#++#....#++#",
                    ".##......##.",
                ],
                RED,
            );
        }
        Effect::Hp => {
            tile(
                c,
                5,
                1,
                &[
                    "#########",
                    "#*#*#**##",
                    "#*#*#*#*#",
                    "#***#**##",
                    "#*#*#*###",
                    "#*#*#*###",
                    "#########",
                ],
                WHITE,
            );
            c.rect(14, 1, 29, 7, INK);
            c.rect(14, 2, 28, 5, WHITE);
            c.rect(15, 3, 26, 3, 0x493f67);
            c.rect(15, 3, 4, 3, if bob < 2 { RED } else { GOLD });
        }
        Effect::Poison => {
            for (x, shift) in [(3, 0), (8, 7), (36, 4), (40, 10)] {
                let phase = (t + shift) % 14;
                tile(c, x, 21 - phase * 3 / 2, BUBBLE, LILAC);
            }
        }
        Effect::Spiral => {
            tile(c, 2 + bob, 2 + bob, VORTEX, LILAC);
            tile(c, 33 - bob, 5 - bob, VORTEX, GOLD);
        }
        Effect::Bolt => {
            tile(c, 2, 2 + bob, ZAP, RED);
            tile(c, 34, 6 - bob, ZAP, RED);
        }
        Effect::Ice => {
            for (x, y) in [(6, 32), (33, 32), (11, 36), (28, 36), (16, 35), (23, 36)] {
                tile(c, x, y, ICICLE, BLUE);
            }
            glint(c, 7, 13 + bob, pulse + 1, BLUE);
            glint(c, 40, 21 - bob, 6 - pulse, WHITE);
        }
        Effect::Potion => {
            tile(
                c,
                pose.right.0 + pose.x - 6,
                pose.right.1 + pose.y,
                FLASK,
                BLUE,
            );
            glint(c, 39, 12 - bob, pulse + 1, LILAC);
        }
        Effect::Up => {
            for x in [2, 35] {
                let y = 17 + (13 - t) * 2;
                tile(c, x, y, ARROW, MINT);
                c.rect(x + 3, y + 11, 5, 3, INK);
                c.rect(x + 4, y + 12, 3, 1, GOLD);
            }
        }
        Effect::Evolve => {
            for x in [4, 43] {
                for i in 0..3 {
                    let y = 39 - (t * 3 + i * 12) % 36;
                    let tint = [BLUE, MINT, LILAC][i as usize];
                    glint(c, x, y, pulse + 1, tint);
                    c.line(x, y + 4, x, y + 8, tint);
                }
            }
            glint(c, 24, 4, 4, GOLD);
        }
        Effect::Badge => {
            tile(
                c,
                pose.right.0 + pose.x - 3,
                pose.right.1 + pose.y - 10,
                MEDAL,
                RED,
            );
            glint(c, 8, 6 + bob, pulse + 1, GOLD);
        }
        Effect::Hook => {
            let x = pose.right.0 + pose.x;
            let y = pose.right.1 + pose.y;
            c.line(42, 7, 42, 28 - bob, INK);
            c.line(43, 7, 43, 28 - bob, WHITE);
            for dx in [-1, 1] {
                c.line(x + dx, y, 43 + dx, 6, INK);
            }
            c.line(x, y, 43, 6, GOLD);
            tile(
                c,
                40,
                23 - bob,
                &[
                    "..###..", ".#+++#.", "#+++++#", "#*****#", ".#***#.", "..###..", "...#*#.",
                    "##.#*#.", "#*##*#.", ".#**#..", "..##...",
                ],
                RED,
            );
            c.rect(37, 36, 10, 2, BLUE);
            c.rect(38 + bob, 39, 7, 1, WHITE);
        }
        Effect::Trade => {
            let dx = (t - 9) * 2;
            tile(
                c,
                12 + dx,
                1,
                &[
                    ".........#...",
                    ".........##..",
                    "#########++#.",
                    "#+++++++++++#",
                    "#########++#.",
                    ".........##..",
                    ".........#...",
                ],
                MINT,
            );
            tile(
                c,
                23 - dx,
                8,
                &[
                    "...#.........",
                    "..##.........",
                    ".#++#########",
                    "#+++++++++++#",
                    ".#++#########",
                    "..##.........",
                    "...#.........",
                ],
                GOLD,
            );
            tile(c, 3, 15 - bob, ORB, MINT);
            tile(c, 35, 12 + bob, ORB, LILAC);
        }
        Effect::Heal => {
            tile(c, 2, 8 - bob, CROSS, MINT);
            tile(c, 35, 5 + bob, CROSS, MINT);
        }
        Effect::Trophy => {
            tile(c, 16, 0, CUP, RED);
            glint(c, 6, 8 + bob, pulse + 1, GOLD);
            glint(c, 41, 11 - bob, 6 - pulse, GOLD);
        }
    }
}
