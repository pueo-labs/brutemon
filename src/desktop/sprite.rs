//! Native 48-pixel co-player portraits. All geometry follows the integer grid.
use super::{
    acting::{self, Face},
    effects,
};

pub(super) const SIZE: usize = 48;
const INK: u32 = 0x221d38;
const WHITE: u32 = 0xfff6d8;
const GOLD: u32 = 0xffc652;

pub(super) struct Canvas {
    pub pixels: [u8; SIZE * SIZE * 4],
    offset: (i32, i32),
    flip: bool,
}
impl Canvas {
    pub fn dot(&mut self, x: i32, y: i32, color: u32) {
        let x = if self.flip { 47 - x } else { x };
        let x = (x + self.offset.0) as usize;
        let y = (y + self.offset.1) as usize;
        if x < SIZE && y < SIZE {
            let i = (x + y * SIZE) * 4;
            self.pixels[i..i + 4].copy_from_slice(&((color << 8) | 255).to_be_bytes());
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for row in y..y + h {
            for col in x..x + w {
                self.dot(col, row, color);
            }
        }
    }
    pub fn line(&mut self, x: i32, y: i32, x2: i32, y2: i32, color: u32) {
        let n = (x2 - x).abs().max((y2 - y).abs()).max(1);
        for step in 0..=n {
            self.dot(x + (x2 - x) * step / n, y + (y2 - y) * step / n, color);
        }
    }

    // In mirrored layers each row ends at the centre seam of the character.
    fn stamp(&mut self, x: i32, y: i32, rows: &[&str], ramp: [u32; 5], mirror: bool) {
        for (v, row) in rows.iter().enumerate() {
            for (u, p) in row.bytes().enumerate() {
                let color = match p {
                    b'.' => continue,
                    b'#' => INK,
                    b'1'..=b'5' => ramp[(p - b'1') as usize],
                    b'w' => WHITE,
                    b'g' => GOLD,
                    b'h' => 0xf3853f,
                    b'i' => 0xae4941,
                    b'a' => 0x18718c,
                    b'b' => 0x36d0ce,
                    b'c' => 0x9affde,
                    b'd' => 0x152942,
                    b'k' => 0x363455,
                    b'l' => 0x5b5983,
                    b'm' => 0x9c9fcc,
                    b'n' => 0xdfedff,
                    b's' => 0xcc664d,
                    b't' => 0xff9c69,
                    b'u' => 0xffcf94,
                    b'p' => 0xff7f71,
                    b'r' => 0xf44866,
                    b'q' => 0xff92a1,
                    b'e' => 0x582839,
                    b'f' => 0x914339,
                    b'j' => 0xbf6141,
                    b'o' => 0xcb7149,
                    _ => unreachable!("unknown sprite pixel"),
                };
                let dx = x + u as i32;
                let dy = y + v as i32;
                self.dot(dx, dy, color);
                if mirror {
                    self.dot(47 - dx, dy, color);
                }
            }
        }
    }
}

mod earth;
mod forge;
mod peaks;

fn expression(c: &mut Canvas, face: Face, avatar: i32) {
    let robot = avatar == 2;
    let owl = avatar == 1;
    let knight = avatar == 3;
    let eye = match avatar {
        2 => 0x76ffcf,
        3 => GOLD,
        _ => INK,
    };
    let color = [eye; 5];
    if owl {
        c.offset.1 -= 2;
    }
    for (x, dir) in [(18, 1), (29, -1)] {
        match face {
            Face::Happy | Face::Grin => {
                c.stamp(x - 2, 19, &[".111.", "11.11", "1...1"], color, false)
            }
            Face::Sleep | Face::Blink => c.stamp(x - 2, 21, &["1...1", ".111."], color, false),
            Face::Wink if x == 29 => c.stamp(
                x - 2,
                19,
                &["...11", ".11..", "11...", "..111"],
                color,
                false,
            ),
            Face::Love => c.stamp(
                x - 3,
                18,
                &[
                    ".rr.rr.", "rqrrrrr", "rrrrrrr", ".rrrrr.", "..rrr..", "...r...",
                ],
                color,
                false,
            ),
            Face::Cool => {
                if robot || knight {
                    c.rect(13, 17, 22, 2, eye);
                }
                c.rect(13, 18, 22, 2, INK);
                c.stamp(
                    x - 4,
                    19,
                    &[
                        "##nn##m##",
                        "##n##m###",
                        "#n##m####",
                        ".##m####.",
                        "..#####..",
                    ],
                    color,
                    false,
                );
            }
            Face::Focus | Face::Angry => {
                c.line(x - dir * 3, 18, x + dir * 2, 20, eye);
                c.line(x - dir * 3, 19, x + dir * 2, 21, eye);
                c.rect(x - 1, 20, 3, 3, eye);
                if !robot && !knight {
                    c.dot(x - dir, 20, WHITE);
                }
            }
            Face::Look => {
                let glance: &[&str] = if robot || knight {
                    &["111111", "....11", "...1w1", "...111", "....1."]
                } else {
                    &["######", "#ww###", "#ww#w#", "#ww###", ".####."]
                };
                c.stamp(x - 2, 18, glance, color, false);
                c.line(x - 2, 16, x + 2, 16 - i32::from(dir == -1), eye);
            }
            _ => {
                let glyph: &[&str] = if robot {
                    &[".cc.", "cwwc", "cbbc", "cbbc", ".bb."]
                } else if knight {
                    &[".gg.", "gwwg", "gwwg", "gggg", ".hh."]
                } else if owl {
                    &[".###.", "#ww##", "#w###", "####m", ".###."]
                } else {
                    &[".##.", "#w##", "####", "#kk#", ".##."]
                };
                c.stamp(
                    x - 2 + i32::from(!owl && dir == -1),
                    18,
                    glyph,
                    color,
                    false,
                );
                if face == Face::Shock {
                    c.rect(x - 2, 16, 4, 1, eye);
                }
                if face == Face::Sad {
                    c.line(x - dir * 2, 17, x + dir * 2, 16, eye);
                }
            }
        }
    }
    if owl {
        c.offset.1 += 2;
        c.stamp(
            21,
            22,
            &["..##..", ".#gg#.", "#gwgg#", ".#hh#.", "..##.."],
            color,
            false,
        );
        if matches!(face, Face::Happy | Face::Grin | Face::Shock) {
            c.stamp(22, 25, &["####", ".rr.", ".##."], color, false);
        }
        return;
    }
    if face == Face::Focus && avatar == 0 {
        c.stamp(
            17,
            23,
            &[
                "..........###.",
                "..###########.",
                "..#wwwwwwww#..",
                "...########...",
            ],
            color,
            false,
        );
        return;
    }
    if face == Face::Focus && robot {
        c.stamp(19, 23, &["aabbaabbaa", "bccbccbccb"], color, false);
        return;
    }
    match face {
        Face::Shock | Face::Sleep => {
            c.stamp(22, 23, &[".11.", "1##1", "1##1", ".11."], color, false)
        }
        Face::Angry | Face::Sad => c.stamp(21, 24, &[".1111.", "1....1"], color, false),
        Face::Grin => c.stamp(
            20,
            23,
            &["11111111", "1wwwwww1", ".1wwww1.", "..1111.."],
            color,
            false,
        ),
        Face::Happy => c.stamp(
            21,
            23,
            &["111111", "1####1", ".1rr1.", "..11.."],
            color,
            false,
        ),
        Face::Focus | Face::Look | Face::Cool => c.rect(22, 24, 4, 1, eye),
        _ => c.stamp(20, 23, &[".1....1.", "..1111.."], color, false),
    }
}

pub(super) fn render(
    avatar: i32,
    index: usize,
    frame: u8,
    custom: Option<&super::companion::Costume>,
) -> Canvas {
    let costume = custom.filter(|_| avatar == super::companion::CUSTOM);
    let avatar = costume.map_or(avatar, |art| art.base);
    let pose = acting::pose(index, frame);
    let mut c = Canvas {
        pixels: [0; SIZE * SIZE * 4],
        offset: (pose.x, pose.y),
        flip: pose.flip,
    };
    // A short secondary motion following the main anticipation and release.
    let beat = match frame {
        3..=5 | 17..=19 => 1,
        6..=8 | 14..=16 => 2,
        9..=13 => 3,
        _ => 0,
    };
    let (ramp, hand) = match avatar {
        2 | 3 => forge::draw(&mut c, avatar, beat),
        4 | 5 => earth::draw(&mut c, avatar, beat),
        _ => peaks::draw(&mut c, avatar, beat),
    };
    let hands = [(12, pose.left), (35, pose.right)];
    if let Some(art) = costume {
        art.draw(&mut c);
    }
    let face = match (avatar, pose.face) {
        (4, Face::Smile) => Face::Blink,
        (0..=3, Face::Smile) => Face::Focus,
        (5, Face::Smile) => Face::Grin,
        (_, face) => face,
    };
    expression(&mut c, face, avatar);
    for (shoulder, (x, y)) in hands {
        // Bend the elbow away from the face when reaching above the eyes.
        let reach = (27 - y).clamp(0, 9);
        let bend = if shoulder == 12 {
            -reach.min(x - 5)
        } else {
            reach.min(42 - x)
        };
        let steps = (32 - y).abs().max((shoulder - x).abs()).max(1);
        for (radius, color) in [(3, INK), (2, ramp[1]), (1, ramp[2])] {
            for step in 0..=steps {
                let px = shoulder
                    + (x - shoulder) * step / steps
                    + bend * 4 * step * (steps - step) / (steps * steps);
                let py = 32 + (y - 32) * step / steps;
                c.rect(
                    px - radius,
                    py - radius + 1,
                    2 * radius + 1,
                    2 * radius - 1,
                    color,
                );
                c.rect(
                    px - radius + 1,
                    py - radius,
                    2 * radius - 1,
                    2 * radius + 1,
                    color,
                );
            }
        }
    }
    for (_, (x, y)) in hands {
        let x = x.clamp(6, 41);
        c.stamp(
            x - hand[0].len() as i32 / 2,
            y - hand.len() as i32 / 2,
            hand,
            ramp,
            false,
        );
    }
    c.offset = (0, 0);
    c.flip = false;
    effects::draw(&mut c, pose, frame);
    c
}
