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

const VIOLET: [u32; 5] = [0x342351, 0x564099, 0x8752e9, 0xb382ff, 0xe9c1ff];
const JADE: [u32; 5] = [0x153d58, 0x146478, 0x1ba197, 0x53dcb5, 0xb3f5c1];
const CORAL: [u32; 5] = [0x712d48, 0xb2413c, 0xf56a40, 0xff9948, 0xffd278];
const STEEL: [u32; 5] = [0x354172, 0x566fac, 0x92afe4, 0xc4e1ff, 0xf4ffff];
const FOREST: [u32; 5] = [0x133c47, 0x15624e, 0x259456, 0x7fcf59, 0xd4f678];
const SKY: [u32; 5] = [0x22294e, 0x2f407c, 0x386abd, 0x5ba1ec, 0x9adfff];

const BRUTE: &[&str] = &[
    "............#####",
    ".........###nnnnn",
    ".......##mmllllll",
    "......#mlkk######",
    ".....#mlk##444555",
    "....#mlk#45554444",
    "...#mlk#454433333",
    "...#lk#4543333333",
    "..#lk#44333333333",
    "..#lk#43333333333",
    "..###333332222333",
    ".#mn#333322222222",
    "#mk##33222111tttt",
    "#k#c#32211tttuuuu",
    "#k#b#221ttuuuuuuu",
    "#k#b#21tuuuuuuuuu",
    "#k#b#21tuuuuuuuuu",
    "#k#b#11tuuuuuuuuu",
    "#k#b#1stuuuuuuuuu",
    "#k#a#1stpppuuuuuu",
    "#lk##1stpppuuuuuu",
    ".#kk##1stuuuuuuuu",
    "..##..#1stuuuuuuu",
    ".......##sttuuuuu",
    ".........##sstttt",
    "...........######",
];

const FRINGE: &[&str] = &[
    "...........3334444443....",
    ".........3333445544333...",
    ".....444333345544433332..",
    "....555443344443333.22223",
    "..44443333333333333222133",
    ".433333333333333322221133",
    "3333333333333332211211233",
    "33333333223332211tt112233",
    "333333221332211ttuutt1233",
    "3333221132211ttuuuuut1222",
    "332211t1211ttuuuuuuuut111",
    "3211tuu11ttuuuuuuuuuut11s",
    "21ttuuuuuuuuuuuuuuuuut1ss",
];

const OWL: &[&str] = &[
    "..##.............",
    "..#4##...........",
    "..#454##....#####",
    "..#34544####44444",
    "..#34554334445555",
    "..#23555433444444",
    "..#23443333333334",
    "...#2343322332333",
    "...#22322ggggg233",
    "..#2232ggwwwwwgg2",
    "..#233ghwwwwwwwgh",
    ".#233ghwwwwwwwwwg",
    ".#233ghwwwwwwwwwg",
    ".#233ghwwwwwwwwwg",
    ".#233ghwwwwwwwwwg",
    ".#233ghwwwwwwwwwg",
    ".#1232ghwwwwwwwgh",
    "#43222ighwwwwwghi",
    "#2344wwiihggghiiw",
    ".#234wwwwiiiiiuww",
    "..#2345wwwwwwwwww",
    "...#22345wwwwwwww",
    "....##233455wwwww",
    "......##223344555",
    "........#########",
];

const ROBOT: &[&str] = &[
    "......###########",
    "....##wwwwwwwwwww",
    "...#w555544444444",
    "...#5444443333333",
    "..#54331111111111",
    "..#5431##########",
    ".##541#aaaaaaaaaa",
    "#ml#31#addddddddd",
    "#lk#31#addddddddd",
    "#kg#31#addddddddd",
    "#kg#31#addddddddd",
    "#kh#31#addddddddd",
    "#kh#31#addddddddd",
    "#kk#31#addddddddd",
    ".##321#addddddddd",
    "..#321#addddddddd",
    "..#321#addddddddd",
    "...#321aaaaaaaaaa",
    "...#2331111111111",
    "....##22222222222",
    "......###########",
];

const HELM: &[&str] = &[
    "...........######",
    ".........##54444g",
    ".......##554433hg",
    "......#55443333hg",
    ".....#544333322hg",
    "....#4433222111hg",
    "....#32115554444g",
    "...##15554443333h",
    "..#45443332221111",
    "..#32############",
    "..#2#1k##########",
    ".##1#k###########",
    "#45##k###########",
    "#43h#k###########",
    "#3hg#k###########",
    "#32h#k###########",
    ".#21#k###########",
    "..#2#1k##########",
    "..#43#1kk########",
    "..#432#11kk######",
    "...#321##1111kkkk",
    "....#3254########",
    ".....##3344444444",
    ".......##22223333",
    ".........########",
];

const CREST: &[&str] = &[
    "...........#########...",
    "........###qppppprrr##.",
    "......##qpprrrrrriirrr#",
    ".....#qppprrrriii##irr#",
    "....#pprrrriii##..####.",
    "...#pprrrii###...#gwwg#",
    "...#prrii##......#hggg#",
    "..#prrrri#........####.",
    "..#rrri##..............",
    ".#rrii#................",
    "#rrri#.................",
    ".####..................",
];

const COWL: &[&str] = &[
    ".............####",
    "..........###4555",
    "........##4544444",
    "......##454443333",
    ".....#45443333333",
    "....#454333333222",
    "...#4433333222111",
    "...#4333322114445",
    "..#43332214444444",
    "..#43321444332111",
    ".#43321443211ehhh",
    ".#43314321ehhghhi",
    ".#4321421ehhhhiit",
    "#432142ehhiittttt",
    "#43214ehhituuuuuu",
    "#33213ehituuuuuuu",
    "#33213eituuuuuuuu",
    "#33212eituuuuuuuu",
    "#23212eituuuuuuuu",
    "#23212eitpppuuuuu",
    ".#2321eittppuuuuu",
    ".#2221ehituuuuuuu",
    "..#221ehhittttuuu",
    "...#2211eiisssttt",
    "....##2111eeeeess",
    "......###11111111",
    ".........########",
];

const FEATHER: &[&str] = &[
    ".........####",
    ".......##www#",
    ".....##wwgg#.",
    "....#wwwggg#.",
    "....#wwggh#..",
    "...#wwggh#...",
    "...#wgg##....",
    "..#wgggh#....",
    "..#wgh#......",
    ".#wg##.......",
    ".#g#.........",
    "#h#..........",
];

const CAP: &[&str] = &[
    "..........#######",
    "........##oojjjjj",
    "......##oojjjjfff",
    ".....#oojjjfffeee",
    "....#ojjfffeee###",
    "...#jjfffee###ghg",
    "...#jffee##gggggh",
    "..#ffee##gghhhhee",
    "..#fe##gghheee###",
    "..#e#gghhee###k#e",
    ".###ghhe###kk#eee",
    "#54#he##eek###eff",
    "#43#e#ek#ee#efjjo",
    "#3a###e##efjooooo",
    "#2b#e#e#fjooooooo",
    "#2b#e##fjoooooooo",
    "#2b#e##fjoooooooo",
    "#2a#e##fjoooooooo",
    "#1a#e#efjoooooooo",
    "#11#e#efjjjjooooo",
    ".##he#efjppjooooo",
    "..#he##efjjoooooo",
    "..#fe#.#efjjooooo",
    "...##...##effjjjj",
    "..........##eefff",
    "............#####",
];

const GOGGLES: &[&str] = &[
    "...######..",
    "..#wwgggg#.",
    ".#wg####gg#",
    "#wg#bccca#g",
    "#g#bwwbaa#g",
    "#g#cwbbaa#h",
    "#h#bbbaad#h",
    ".#h#aaad#hh",
    "..#h####hh#",
    "...#hhhh##.",
    "....####...",
];

const HOODIE: &[&str] = &[
    "......####.......",
    ".....#5444#######",
    ".....#43333444422",
    "......#223333221g",
    ".......#12w22221g",
    ".......#23m33gggg",
    ".......#23w33gggg",
    ".......#23332221g",
    ".......#12222211g",
    ".......#111111111",
    "........#kkkllkk#",
    ".......##2222111#",
    "......#wwgggg21#.",
    "......#gghhhhi1#.",
    "......#nnnnnmmm#.",
    ".......########..",
];

const PLUMAGE: &[&str] = &[
    ".......##########",
    "......#4444333333",
    "......#3222211111",
    ".......#wwwwwwwww",
    "......#35wwuwwwww",
    "......#34wwwuuwww",
    "......#234wwwwwwu",
    "......#2345wwwwww",
    "......#1234wwuwww",
    ".......#1235wwuww",
    "........#12345www",
    ".........##222344",
    "........#gg######",
    ".......#gghggh#..",
    ".......#hihhih#..",
    "........######...",
];

const CHASSIS: &[&str] = &[
    "...........#lmmll",
    "...........#kkkkk",
    ".......##########",
    "......#5554444444",
    "......#4321111111",
    "......#43#kccckgg",
    "......#32#kbbbkgg",
    "......#3221111111",
    ".......#233333333",
    "........#########",
    ".........#llmmk#.",
    ".........#kkkkk#.",
    ".......#########.",
    "......#mnmmmmml#.",
    "......#llkkkkkk#.",
    ".......########..",
];

const ARMOR: &[&str] = &[
    "......###########",
    ".....#qrrrrrrriii",
    "....#prrrriiiihgg",
    "....#rrrii133hgww",
    "....#rii15333ihgg",
    "....#ri#3454331hi",
    "..#rrri#233453311",
    "..#prri#112234433",
    "..#pri#1222112233",
    ".#prri#1kkkkkhggg",
    ".#rrri##11221hhgg",
    "#rrrii##21111111#",
    "#ii###.#3444321#.",
    "###...#554433321#",
    "......#322222211#",
    ".......#########.",
];

const TUNIC: &[&str] = &[
    ".....############",
    "....#444433333222",
    "....#233444444333",
    ".....#2233333344g",
    "......#1122233hgw",
    "......#34211111hg",
    "......#3323333331",
    "......#2322333333",
    ".....#32222233333",
    ".....#22221222222",
    ".....#11111111111",
    "......##effffffe#",
    ".......#ejjjffe#.",
    "......#joojjjfe#.",
    "......#ffffffee#.",
    ".......########..",
];

const JACKET: &[&str] = &[
    "......###########",
    ".....#wwwwwwwwnnn",
    ".....#wnnnnnnnbbb",
    "......#3mnnwwaacc",
    "......#343mmnnaab",
    "......#34wwww3na1",
    "......#33ggg3321g",
    "......#233g33221h",
    ".......#22222211g",
    ".......#11111111h",
    "........#mnmnmnm#",
    "........#1112111#",
    ".......#eefffffe#",
    "......#oojjjjje#.",
    "......#fffffffe#.",
    ".......########..",
];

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
    let (head, top, body, hand, ramp) = match avatar {
        1 => (
            OWL,
            5,
            PLUMAGE,
            &[
                "..###..", ".#454#.", "#45443#", "#34333#", "#33232#", "#22221#", ".#1#1#.",
                "..#.#..",
            ],
            JADE,
        ),
        2 => (
            ROBOT,
            9,
            CHASSIS,
            &[
                "..###..", ".#nnn#.", "#nwwwm#", "#nnnnm#", "#mmmlm#", ".#lll#.", "..###..",
                ".......",
            ],
            CORAL,
        ),
        3 => (
            HELM,
            6,
            ARMOR,
            &[
                "..###..", ".#554#.", "#54433#", "#32323#", "#13131#", ".#ghh#.", "..###..",
                ".......",
            ],
            STEEL,
        ),
        4 => (
            COWL,
            4,
            TUNIC,
            &[
                "..###..", ".#uuu#.", "#uwuut#", "#jjjjf#", "#jfffe#", ".#gge#.", "..###..",
                ".......",
            ],
            FOREST,
        ),
        5 => (
            CAP,
            4,
            JACKET,
            &[
                "..###..", ".#ooo#.", "#otooj#", "#ooooj#", "#jjjjf#", ".#ccc#.", "..###..",
                ".......",
            ],
            SKY,
        ),
        _ => (
            BRUTE,
            4,
            HOODIE,
            &[
                "..###..", ".#uuu#.", "#uwuut#", "#uuuut#", "#tttts#", ".#sss#.", "..###..",
                ".......",
            ],
            VIOLET,
        ),
    };
    c.stamp(7, 29, body, ramp, true);
    let hands = [(15, pose.left), (32, pose.right)];
    c.stamp(7, top, head, ramp, true);
    match avatar {
        1 => c.stamp(
            20,
            10,
            &["55....55", ".54..45.", "..5445..", "...55..."],
            ramp,
            false,
        ),
        2 => {
            c.stamp(
                26,
                3,
                &[
                    "...###..", "..#wqr#.", "..#qrr#.", "..#rr1#.", "..k###..", ".kmk....",
                    "#mk.....",
                ],
                ramp,
                false,
            );
            c.stamp(24, 15, &["...bb..b", "..a..ab.", ".....a.."], ramp, false);
        }
        3 => c.stamp(5, 3, CREST, ramp, false),
        4 => {
            c.stamp(31, 3, FEATHER, ramp, false);
            c.stamp(
                15,
                32,
                &[
                    ".........#ojf#",
                    "........#ojf#.",
                    ".......#ojf#..",
                    "......#ojf#...",
                    ".....#ojf#....",
                    "....#ojf#.....",
                    "...#ojf#......",
                    "..#ojf#.......",
                ],
                ramp,
                false,
            );
        }
        5 => c.stamp(12, 5, GOGGLES, ramp, true),
        _ => {
            c.stamp(12, 7, FRINGE, ramp, false);
            c.stamp(
                10,
                23,
                &[
                    "#k#.......",
                    ".#k#......",
                    "..#k####..",
                    "...#kkmm#.",
                    "....##kk#.",
                    "......##..",
                ],
                ramp,
                false,
            );
        }
    }
    if let Some(art) = costume {
        art.draw(&mut c);
    }
    expression(&mut c, pose.face, avatar);
    for (shoulder, (x, y)) in hands {
        // Bend the elbow away from the face when reaching above the glasses.
        let reach = (27 - y).clamp(0, 9);
        let bend = if shoulder == 15 {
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
        c.stamp(x - 3, y - 3, hand, ramp, false);
    }
    c.offset = (0, 0);
    c.flip = false;
    effects::draw(&mut c, pose, frame);
    c
}
