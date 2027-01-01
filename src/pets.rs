//! Animals with faces, poses and a look of their own. The head is drawn in the place of a
//! human head, so an animal can also wear clothes and use every human pose.
//!
//! The drawings (shape and colour data) are not under the Apache License: all rights
//! reserved, see LICENSE-ARTWORK.md. The code around them is under the Apache License 2.0.
use crate::assets::{CharSpec, Face, darker, face, hex, names};
use crate::model::Rgb;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// The drawing area of an animal on its own legs, centred at zero.
pub const FRAME: (f32, f32) = (280.0, 290.0);
const GROUND: f32 = 132.0;
/// Middle of a human head.
const HEAD: [f32; 2] = [0.0, -125.0];

names!(Stance { Sit = "Sits", Walk = "Walks", Run = "Runs", Jump = "Jumps", Lie = "Lies", Paw = "Raises a paw", Beg = "On hind legs", Arch = "Arches its back" });
names!(Ears { Pointy = "Pointy", Round = "Round", Big = "Big and round", Long = "Long", Floppy = "Floppy", Horns = "Ears and horns", None = "None" });
names!(Snout { Small = "Small", Long = "Longer", Pig = "Pig snout", Cow = "Wide", Beak = "Beak" });
names!(Tail { None = "None", Thin = "Thin", Bushy = "Bushy", Short = "Stubby", Curly = "Curly", Tuft = "With a tuft" });
names!(Patch { None = "None", Stripes = "Stripes", Spots = "Patches", Eye = "Patch over an eye", Mask = "Light cheeks", Panda = "Dark around the eyes", Mane = "Mane" });
names!(Extra { None = "None", Collar = "Collar", Bell = "Collar with a bell", Scarf = "Neckerchief", Bow = "Bow", Crown = "Crown" });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pet {
    /// The head sits on a human body, with clothes and human poses.
    pub human: bool,
    pub stance: Stance,
    pub ears: Ears,
    pub snout: Snout,
    pub tail: Tail,
    pub patch: Patch,
    pub extra: Extra,
    pub fur: Rgb,
    /// Muzzle, chest and tip of the tail.
    pub light: Rgb,
    pub patch_color: Rgb,
    pub extra_color: Rgb,
}

type Q = [f32; 2];

/// `pen` is the width of the black line around it.
fn limb(o: &mut String, d: &str, w: f32, c: Rgb, pen: f32) {
    let _ = write!(
        o,
        r##"<path d="{d}" fill="none" stroke-width="{}"/><path d="{d}" fill="none" stroke="{}" stroke-width="{w}"/>"##,
        w + 2.0 * pen,
        hex(c)
    );
}

fn line(p: &[Q]) -> String {
    p.iter()
        .enumerate()
        .map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, p[0], p[1]))
        .collect()
}

/// How the animal stands: body axis and its width, head with its size, start of the tail and legs from far to near.
struct Figure {
    body: Vec<Q>,
    width: f32,
    head: Q,
    size: f32,
    tail: Q,
    far: Vec<[Q; 3]>,
    near: Vec<[Q; 3]>,
}

fn figure(s: Stance) -> Figure {
    let f = |body: &[Q], width, head, size, tail, far: &[[Q; 3]], near: &[[Q; 3]]| Figure {
        body: body.to_vec(),
        width,
        head,
        size,
        tail,
        far: far.to_vec(),
        near: near.to_vec(),
    };
    let g = GROUND - 10.0;
    match s {
        Stance::Sit => f(
            &[[0.0, 44.0], [0.0, 88.0]],
            84.0,
            [0.0, -28.0],
            1.0,
            [34.0, 100.0],
            &[],
            &[
                [[-14.0, 66.0], [-16.0, 94.0], [-16.0, g]],
                [[14.0, 66.0], [16.0, 94.0], [16.0, g]],
            ],
        ),
        Stance::Paw => f(
            &[[0.0, 44.0], [0.0, 88.0]],
            84.0,
            [0.0, -28.0],
            1.0,
            [-34.0, 100.0],
            &[],
            &[
                [[-14.0, 66.0], [-16.0, 94.0], [-16.0, g]],
                [[30.0, 52.0], [72.0, 40.0], [82.0, -6.0]],
            ],
        ),
        Stance::Walk => f(
            &[[-58.0, 58.0], [28.0, 58.0]],
            58.0,
            [58.0, -14.0],
            0.95,
            [-78.0, 46.0],
            &[
                [[-48.0, 74.0], [-36.0, 98.0], [-40.0, g]],
                [[22.0, 74.0], [40.0, 96.0], [48.0, g]],
            ],
            &[
                [[-66.0, 70.0], [-76.0, 98.0], [-80.0, g]],
                [[34.0, 74.0], [22.0, 98.0], [10.0, g]],
            ],
        ),
        Stance::Run => f(
            &[[-56.0, 44.0], [30.0, 32.0]],
            56.0,
            [66.0, -26.0],
            0.95,
            [-76.0, 32.0],
            &[
                [[-46.0, 60.0], [-62.0, 96.0], [-92.0, 116.0]],
                [[30.0, 50.0], [64.0, 88.0], [96.0, 102.0]],
            ],
            &[
                [[-64.0, 54.0], [-92.0, 82.0], [-124.0, 86.0]],
                [[36.0, 50.0], [80.0, 70.0], [118.0, 70.0]],
            ],
        ),
        Stance::Jump => f(
            &[[-52.0, 66.0], [26.0, 24.0]],
            56.0,
            [58.0, -40.0],
            0.95,
            [-74.0, 62.0],
            &[
                [[-48.0, 80.0], [-56.0, 108.0], [-84.0, 122.0]],
                [[36.0, 40.0], [74.0, 48.0], [104.0, 34.0]],
            ],
            &[
                [[-60.0, 76.0], [-88.0, 94.0], [-118.0, 100.0]],
                [[40.0, 36.0], [82.0, 28.0], [116.0, 6.0]],
            ],
        ),
        Stance::Lie => f(
            &[[-66.0, 98.0], [20.0, 100.0]],
            56.0,
            [56.0, 58.0],
            0.95,
            [-88.0, 98.0],
            &[],
            &[
                [[-66.0, 112.0], [-44.0, g], [-24.0, g]],
                [[40.0, 114.0], [70.0, g], [108.0, g]],
            ],
        ),
        Stance::Beg => f(
            &[[0.0, 32.0], [0.0, 76.0]],
            68.0,
            [0.0, -40.0],
            1.0,
            [26.0, 92.0],
            &[],
            &[
                [[-18.0, 92.0], [-26.0, 108.0], [-26.0, g]],
                [[18.0, 92.0], [26.0, 108.0], [26.0, g]],
                [[-26.0, 24.0], [-54.0, 40.0], [-34.0, 58.0]],
                [[26.0, 24.0], [54.0, 40.0], [34.0, 58.0]],
            ],
        ),
        Stance::Arch => f(
            &[[-60.0, 66.0], [-34.0, 26.0], [2.0, 24.0], [34.0, 56.0]],
            50.0,
            [66.0, 20.0],
            0.95,
            [-74.0, 50.0],
            &[
                [[-48.0, 74.0], [-46.0, 98.0], [-46.0, g]],
                [[26.0, 70.0], [26.0, 98.0], [26.0, g]],
            ],
            &[
                [[-66.0, 72.0], [-72.0, 98.0], [-74.0, g]],
                [[42.0, 72.0], [48.0, 98.0], [50.0, g]],
            ],
        ),
    }
}

impl Pet {
    /// Places that may stick out of a frame: centre and radius.
    pub fn parts(&self) -> Vec<(&'static str, [f32; 3])> {
        let f = figure(self.stance);
        let last = f.near.iter().rev().take(2).collect::<Vec<_>>();
        let mut v = vec![("Head", [f.head[0], f.head[1] - 8.0, 82.0 * f.size])];
        for (name, l) in ["Right paw", "Left paw"].into_iter().zip(last) {
            v.push((name, [l[2][0], l[2][1], 32.0]));
        }
        if self.tail != Tail::None {
            v.push((
                "Tail",
                [
                    f.tail[0] + 34.0 * f.tail[0].signum(),
                    f.tail[1] - 30.0,
                    56.0,
                ],
            ));
        }
        v
    }

    /// Where the mouth is, in fractions of the drawing area from its middle.
    pub fn mouth(&self) -> [f32; 2] {
        let f = figure(self.stance);
        [f.head[0] / FRAME.0, (f.head[1] + 30.0 * f.size) / FRAME.1]
    }

    /// `side` is 1 for a tail to the right and -1 to the left.
    pub(crate) fn tail(&self, o: &mut String, at: Q, side: f32, pen: f32) {
        let _ = write!(
            o,
            r##"<g transform="translate({:.1} {:.1}) scale({side} 1)">"##,
            at[0], at[1]
        );
        match self.tail {
            Tail::None => {}
            Tail::Thin => limb(o, "M0 0Q48 10 46 -34Q44 -58 62 -66", 10.0, self.fur, pen),
            Tail::Bushy => {
                let _ = write!(
                    o,
                    r##"<path d="M-6 10Q40 34 62 -4Q82 -40 62 -82Q36 -72 26 -40Q18 -14 -6 -10z" fill="{}"/><path d="M62 -82Q42 -76 33 -56Q46 -46 56 -56Q62 -44 74 -44Q78 -62 62 -82z" fill="{}"/>"##,
                    hex(self.fur),
                    hex(self.light)
                );
            }
            Tail::Short => {
                let _ = write!(
                    o,
                    r##"<circle cx="14" cy="-2" r="17" fill="{}"/>"##,
                    hex(self.light)
                );
            }
            Tail::Curly => limb(
                o,
                "M0 0Q26 -4 26 -20Q24 -34 12 -28Q4 -16 22 -10Q40 -8 44 -26",
                7.0,
                self.fur,
                pen,
            ),
            Tail::Tuft => {
                limb(o, "M0 0Q44 8 48 -40", 8.0, self.fur, pen);
                let _ = write!(
                    o,
                    r##"<path d="M44 -34Q28 -56 52 -80Q72 -56 56 -34Q50 -28 44 -34z" fill="{}"/>"##,
                    hex(self.patch_color)
                );
            }
        }
        o.push_str("</g>");
    }

    /// What is worn on the neck; it lies under the head.
    pub(crate) fn neck(&self, o: &mut String) {
        let c = hex(self.extra_color);
        match self.extra {
            Extra::Collar | Extra::Bell => {
                let _ = write!(
                    o,
                    r##"<path d="M-32 -82Q0 -56 32 -82L34 -68Q0 -40 -34 -68z" fill="{c}"/>"##
                );
                if self.extra == Extra::Bell {
                    o.push_str(r##"<circle cx="0" cy="-46" r="10" fill="#ffd33d" stroke-width="4"/><path d="M-5 -45H5M0 -45V-39" fill="none" stroke-width="3"/>"##);
                }
            }
            Extra::Scarf => {
                let _ = write!(
                    o,
                    r##"<path d="M-22 -62L0 -14L22 -62z" fill="{c}"/><path d="M-36 -82Q0 -56 36 -82L36 -66Q0 -40 -36 -66z" fill="{c}"/>"##
                );
            }
            _ => {}
        }
    }

    /// What is worn on the head, over the hair.
    pub(crate) fn hat(&self, o: &mut String) {
        let c = hex(self.extra_color);
        if self.extra == Extra::Bow {
            let _ = write!(
                o,
                r##"<g transform="translate(30 -168) rotate(20)" fill="{c}"><path d="M0 0L-24 -14Q-30 0 -24 14zM0 0L24 -14Q30 0 24 14z"/><circle r="7"/></g>"##
            );
        }
        if self.extra == Extra::Crown {
            let _ = write!(
                o,
                r##"<path d="M-26 -166L-32 -194L-14 -182L0 -200L14 -182L32 -194L26 -166Q0 -158 -26 -166z" fill="{c}"/>"##
            );
        }
    }

    pub(crate) fn head(&self, o: &mut String, mood: Face, look: crate::assets::Traits) {
        let (fur, light, spot) = (hex(self.fur), hex(self.light), hex(self.patch_color));
        if self.patch == Patch::Mane {
            let d: String = (0..28)
                .map(|i| {
                    (
                        i as f32 / 28.0 * std::f32::consts::TAU,
                        if i % 2 == 0 { 74.0 } else { 62.0 },
                    )
                })
                .map(|(a, r)| {
                    format!(
                        "{}{:.1} {:.1}",
                        if a == 0.0 { "M" } else { "L" },
                        a.cos() * r,
                        HEAD[1] + a.sin() * r * 0.96
                    )
                })
                .collect();
            let _ = write!(o, r##"<path d="{d}z" fill="{spot}"/>"##);
        }
        // An angry or scared animal lays its ears back.
        let back = matches!(mood, Face::Angry | Face::Scared | Face::Sad | Face::Cry);
        let ear = match self.ears {
            Ears::Pointy => format!(
                r##"<path d="M12 -164L45 -198L50 -132z" fill="{fur}"/><path d="M26 -164L42 -182L45 -148z" fill="{light}" stroke="none"/>"##
            ),
            Ears::Round => format!(
                r##"<circle cx="35" cy="-164" r="17" fill="{fur}"/><circle cx="35" cy="-164" r="8" fill="{light}" stroke="none"/>"##
            ),
            Ears::Big => format!(
                r##"<circle cx="44" cy="-162" r="29" fill="{fur}"/><circle cx="45" cy="-162" r="17" fill="{light}" stroke="none"/>"##
            ),
            // Shorter than a real rabbit's, because they have to fit above the head.
            Ears::Long => format!(
                r##"<path d="M4 -160Q8 -236 30 -238Q48 -230 36 -158z" fill="{fur}"/><path d="M14 -168Q18 -222 28 -224Q36 -216 28 -166z" fill="{light}" stroke="none"/>"##
            ),
            Ears::Horns => format!(
                r##"<path d="M20 -166Q44 -176 38 -200Q62 -184 42 -150z" fill="#f3e6c8"/><path d="M40 -146Q76 -166 82 -140Q70 -122 42 -128z" fill="{fur}"/>"##
            ),
            Ears::Floppy | Ears::None => String::new(),
        };
        let tilt = if back && self.ears != Ears::Horns {
            22
        } else {
            0
        };
        for side in [-1, 1] {
            let _ = write!(
                o,
                r##"<g transform="scale({side} 1) rotate({tilt} 34 -150)">{ear}</g>"##
            );
        }
        let _ = write!(
            o,
            r##"<path d="M-49 -130Q-50 -178 0 -178Q50 -178 49 -130Q52 -72 0 -71Q-52 -72 -49 -130z" fill="{fur}"/>"##
        );
        self.front(o, mood, look);
        self.hanging(o, mood);
    }

    /// What is drawn on the head: patches, the snout and the face.
    pub(crate) fn front(&self, o: &mut String, mood: Face, look: crate::assets::Traits) {
        let (light, spot) = (hex(self.light), hex(self.patch_color));
        let flat = |o: &mut String, d: &str, c: &str| {
            let _ = write!(o, r##"<path d="{d}" fill="{c}" stroke="none"/>"##);
        };
        match self.patch {
            Patch::Stripes => {
                let _ = write!(
                    o,
                    r##"<path d="M0 -175V-157M-15 -173L-12 -159M15 -173L12 -159M-46 -122L-34 -119M-45 -108L-33 -107M46 -122L34 -119M45 -108L33 -107" fill="none" stroke="{spot}" stroke-width="7"/>"##
                );
            }
            Patch::Spots | Patch::Eye => flat(
                o,
                "M4 -174Q46 -172 46 -128Q34 -108 14 -114Q-4 -136 4 -174z",
                &spot,
            ),
            Patch::Mask => flat(
                o,
                "M-46 -118Q-24 -128 0 -102Q24 -128 46 -118Q44 -74 0 -74Q-44 -74 -46 -118z",
                &light,
            ),
            Patch::Panda => flat(
                o,
                "M-40 -116Q-38 -150 -18 -150Q-2 -146 -4 -126Q-10 -104 -28 -104Q-38 -104 -40 -116zM40 -116Q38 -150 18 -150Q2 -146 4 -126Q10 -104 28 -104Q38 -104 40 -116z",
                &spot,
            ),
            _ => {}
        }
        use crate::assets::View;
        if look.view == View::Back {
            return;
        }
        if matches!(look.view, View::Turned | View::Side) {
            o.push_str(crate::assets::TURNED);
        }
        // Dark eyes and brows need a light ground.
        let dark = |c: Rgb| c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32 <= 900;
        let grounds = [
            self.fur,
            if matches!(self.patch, Patch::Spots | Patch::Eye | Patch::Panda) {
                self.patch_color
            } else {
                self.fur
            },
        ];
        for (x, c) in [
            (
                -18,
                if self.patch == Patch::Panda {
                    grounds[1]
                } else {
                    grounds[0]
                },
            ),
            (18, grounds[1]),
        ] {
            if dark(c) {
                let r = if self.patch == Patch::Panda { 10 } else { 13 };
                let _ = write!(
                    o,
                    r##"<ellipse cx="{x}" cy="-128" rx="{r}" ry="{r}" fill="#ffffff" stroke="none"/>"##
                );
            }
        }
        let nose = match self.snout {
            Snout::Small => {
                let _ = write!(
                    o,
                    r##"<path d="M0 -106Q-12 -116 -24 -102Q-28 -76 0 -76Q28 -76 24 -102Q12 -116 0 -106z" fill="{light}" stroke="none"/>"##
                );
                r##"<path d="M-7 -115H7L0 -106z" fill="#d9627a" stroke-width="3"/>"##
            }
            Snout::Long => {
                let _ = write!(
                    o,
                    r##"<ellipse cx="0" cy="-96" rx="30" ry="23" fill="{light}" stroke-width="3.5"/>"##
                );
                r##"<ellipse cx="0" cy="-114" rx="11" ry="7" fill="#111111" stroke="none"/>"##
            }
            Snout::Pig => {
                r##"<ellipse cx="0" cy="-113" rx="17" ry="10" fill="#f28aa5" stroke-width="4"/><ellipse cx="-6" cy="-113" rx="2.6" ry="4" fill="#8a3a52" stroke="none"/><ellipse cx="6" cy="-113" rx="2.6" ry="4" fill="#8a3a52" stroke="none"/>"##
            }
            Snout::Cow => {
                let _ = write!(
                    o,
                    r##"<ellipse cx="0" cy="-96" rx="37" ry="23" fill="{light}" stroke-width="4"/>"##
                );
                r##"<ellipse cx="-13" cy="-110" rx="4" ry="3" fill="#8a3a52" stroke="none"/><ellipse cx="13" cy="-110" rx="4" ry="3" fill="#8a3a52" stroke="none"/>"##
            }
            Snout::Beak => {
                r##"<path d="M-13 -115Q0 -122 13 -115L0 -99z" fill="#ffab2e" stroke-width="4"/>"##
            }
        };
        face(
            o,
            mood,
            crate::assets::Traits {
                view: View::Front,
                ..look
            },
        );
        o.push_str(nose);
        if self.snout == Snout::Small {
            o.push_str(r##"<path d="M-30 -104L-62 -110M-30 -96L-60 -92M30 -104L62 -110M30 -96L60 -92" fill="none" stroke-width="3"/>"##);
        }
        if matches!(look.view, View::Turned | View::Side) {
            o.push_str("</g>");
        }
    }

    /// Floppy ears lie over the head.
    fn hanging(&self, o: &mut String, mood: Face) {
        let spot = hex(self.patch_color);
        if self.ears == Ears::Floppy {
            // They hang over the head; when the animal is happy they fly up a little.
            let lift = if matches!(mood, Face::Happy | Face::Laugh | Face::Surprised) {
                -18
            } else {
                0
            };
            let c = if self.patch == Patch::None {
                hex(darker(self.fur, 0.72))
            } else {
                spot
            };
            for side in [-1, 1] {
                let _ = write!(
                    o,
                    r##"<path transform="scale({side} 1) rotate({lift} 34 -166)" d="M26 -174Q66 -186 72 -132Q74 -96 58 -92Q44 -96 42 -132Q38 -156 26 -174z" fill="{c}"/>"##
                );
            }
        }
    }

    fn legs(&self, o: &mut String, l: &[[Q; 3]], c: Rgb, pen: f32) {
        for l in l {
            limb(o, &line(l), 18.0, c, pen);
            let _ = write!(
                o,
                r##"<ellipse cx="{:.1}" cy="{:.1}" rx="15" ry="10" fill="{}"/>"##,
                l[2][0] + 3.0,
                l[2][1] + 2.0,
                hex(if self.patch == Patch::Panda {
                    self.patch_color
                } else {
                    self.light
                })
            );
        }
    }
}

/// The whole animal on its own legs.
pub fn animal(s: &CharSpec, p: &Pet) -> String {
    let f = figure(p.stance);
    let mut o = format!(
        r##"<g stroke="#111111" stroke-linecap="round" stroke-linejoin="round" stroke-width="{}">"##,
        s.pen()
    );
    let leg = if p.patch == Patch::Panda {
        p.patch_color
    } else {
        p.fur
    };
    let front = matches!(p.stance, Stance::Sit | Stance::Paw | Stance::Beg);
    p.tail(
        &mut o,
        f.tail,
        if f.tail[0] < 0.0 { -1.0 } else { 1.0 },
        s.pen(),
    );
    p.legs(&mut o, &f.far, darker(leg, 0.8), s.pen());
    let d = if f.body.len() == 4 {
        format!(
            "M{} {}C{} {} {} {} {} {}",
            f.body[0][0],
            f.body[0][1],
            f.body[1][0],
            f.body[1][1],
            f.body[2][0],
            f.body[2][1],
            f.body[3][0],
            f.body[3][1]
        )
    } else {
        line(&f.body)
    };
    limb(&mut o, &d, f.width, p.fur, s.pen());
    let (a, b) = (f.body[0], f.body[f.body.len() - 1]);
    let at = |t: f32, up: f32| {
        // Points of the arched back lie higher than the straight line between its ends.
        let lift = if f.body.len() == 4 {
            90.0 * t * (1.0 - t)
        } else {
            0.0
        };
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t - lift - up,
        ]
    };
    if front && s.view != crate::assets::View::Back {
        let _ = write!(
            o,
            r##"<ellipse cx="0" cy="{:.1}" rx="{:.1}" ry="34" fill="{}" stroke="none"/>"##,
            (a[1] + b[1]) / 2.0 + 6.0,
            f.width * 0.28,
            hex(p.light)
        );
    }
    let spot = hex(p.patch_color);
    match p.patch {
        Patch::Stripes if front => {
            let x = f.width / 2.0 - 1.0;
            for t in [0.15, 0.55, 0.95] {
                let y = at(t, 0.0)[1];
                let _ = write!(
                    o,
                    r##"<path d="M{:.1} {y:.1}h13M{:.1} {y:.1}h-13" fill="none" stroke="{spot}" stroke-width="8"/>"##,
                    -x, x
                );
            }
        }
        Patch::Stripes => {
            for t in [0.05, 0.35, 0.65] {
                let q = at(t, f.width / 2.0 - 3.0);
                let _ = write!(
                    o,
                    r##"<path d="M{:.1} {:.1}l-5 24" fill="none" stroke="{spot}" stroke-width="8"/>"##,
                    q[0], q[1]
                );
            }
        }
        Patch::Spots if front => {
            let (x, y) = (f.width / 2.0 - 14.0, at(0.35, 0.0)[1]);
            let _ = write!(
                o,
                r##"<ellipse cx="{x:.1}" cy="{y:.1}" rx="12" ry="17" fill="{spot}" stroke="none"/><ellipse cx="{:.1}" cy="{:.1}" rx="11" ry="14" fill="{spot}" stroke="none"/>"##,
                -x,
                y + 24.0
            );
        }
        Patch::Spots => {
            for (t, up, r) in [(0.05, 6.0, 15.0), (0.5, -6.0, 13.0)] {
                let q = at(t, up);
                let _ = write!(
                    o,
                    r##"<ellipse cx="{:.1}" cy="{:.1}" rx="{r}" ry="{:.1}" fill="{spot}" stroke="none"/>"##,
                    q[0],
                    q[1],
                    r * 0.8
                );
            }
        }
        _ => {}
    }
    p.legs(&mut o, &f.near, leg, s.pen());
    let _ = write!(
        o,
        r##"<g transform="translate({:.1} {:.1}) scale({}) translate({} {})">"##,
        f.head[0], f.head[1], f.size, -HEAD[0], -HEAD[1]
    );
    p.neck(&mut o);
    p.head(&mut o, s.face, s.traits(false));
    if s.glasses {
        o.push_str(crate::assets::GLASSES);
    }
    p.hat(&mut o);
    o.push_str("</g></g>");
    o
}

/// Ready animals: name and look.
pub fn cast() -> Vec<(&'static str, Pet)> {
    let cat = Pet {
        human: false,
        stance: Stance::Sit,
        ears: Ears::Pointy,
        snout: Snout::Small,
        tail: Tail::Thin,
        patch: Patch::Stripes,
        extra: Extra::None,
        fur: [240, 160, 64],
        light: [255, 236, 208],
        patch_color: [196, 104, 32],
        extra_color: [214, 48, 52],
    };
    let d = || cat.clone();
    vec![
        ("Cat", d()),
        (
            "Black cat",
            Pet {
                stance: Stance::Arch,
                patch: Patch::None,
                fur: [52, 50, 62],
                light: [120, 116, 134],
                ..d()
            },
        ),
        (
            "Dog",
            Pet {
                ears: Ears::Floppy,
                snout: Snout::Long,
                patch: Patch::None,
                extra: Extra::Collar,
                fur: [205, 150, 96],
                light: [248, 230, 206],
                ..d()
            },
        ),
        (
            "Spotted dog",
            Pet {
                stance: Stance::Walk,
                ears: Ears::Floppy,
                snout: Snout::Long,
                patch: Patch::Spots,
                extra: Extra::Collar,
                fur: [252, 250, 246],
                light: [238, 230, 222],
                patch_color: [92, 62, 44],
                extra_color: [44, 120, 220],
                ..d()
            },
        ),
        (
            "Rabbit",
            Pet {
                ears: Ears::Long,
                tail: Tail::Short,
                patch: Patch::None,
                fur: [226, 218, 230],
                light: [250, 214, 222],
                ..d()
            },
        ),
        (
            "Fox",
            Pet {
                snout: Snout::Long,
                tail: Tail::Bushy,
                patch: Patch::Mask,
                fur: [238, 122, 44],
                light: [255, 250, 244],
                ..d()
            },
        ),
        (
            "Wolf",
            Pet {
                stance: Stance::Walk,
                snout: Snout::Long,
                tail: Tail::Bushy,
                patch: Patch::Mask,
                fur: [126, 134, 150],
                light: [232, 236, 242],
                ..d()
            },
        ),
        (
            "Bear",
            Pet {
                stance: Stance::Beg,
                ears: Ears::Round,
                snout: Snout::Long,
                tail: Tail::None,
                patch: Patch::None,
                fur: [168, 112, 62],
                light: [232, 196, 146],
                ..d()
            },
        ),
        (
            "Panda",
            Pet {
                ears: Ears::Round,
                snout: Snout::Long,
                tail: Tail::None,
                patch: Patch::Panda,
                fur: [252, 252, 252],
                light: [236, 236, 242],
                patch_color: [44, 44, 52],
                ..d()
            },
        ),
        (
            "Lion",
            Pet {
                ears: Ears::Round,
                tail: Tail::Tuft,
                patch: Patch::Mane,
                fur: [243, 189, 88],
                light: [252, 228, 170],
                patch_color: [181, 100, 42],
                ..d()
            },
        ),
        (
            "Tiger",
            Pet {
                stance: Stance::Walk,
                ears: Ears::Round,
                fur: [246, 150, 50],
                light: [255, 246, 232],
                patch_color: [40, 34, 34],
                ..d()
            },
        ),
        (
            "Mouse",
            Pet {
                stance: Stance::Beg,
                ears: Ears::Big,
                patch: Patch::None,
                fur: [180, 186, 198],
                light: [246, 200, 212],
                ..d()
            },
        ),
        (
            "Pig",
            Pet {
                snout: Snout::Pig,
                tail: Tail::Curly,
                patch: Patch::None,
                fur: [249, 180, 196],
                light: [252, 214, 222],
                ..d()
            },
        ),
        (
            "Cow",
            Pet {
                stance: Stance::Walk,
                ears: Ears::Horns,
                snout: Snout::Cow,
                tail: Tail::Tuft,
                patch: Patch::Spots,
                extra: Extra::Bell,
                fur: [255, 255, 255],
                light: [246, 190, 200],
                patch_color: [56, 56, 66],
                ..d()
            },
        ),
        (
            "Bird",
            Pet {
                stance: Stance::Beg,
                ears: Ears::None,
                snout: Snout::Beak,
                tail: Tail::Short,
                patch: Patch::None,
                fur: [84, 168, 240],
                light: [255, 240, 204],
                ..d()
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{self, Pose};

    #[test]
    fn every_animal_draws_in_every_pose_and_face() {
        let mut seen = std::collections::HashSet::new();
        for (name, pet) in cast() {
            for (stance, _) in Stance::ALL {
                for (face, _) in Face::ALL {
                    let c = CharSpec {
                        face: *face,
                        pet: Some(Pet {
                            stance: *stance,
                            ..pet.clone()
                        }),
                        ..CharSpec::default()
                    };
                    let svg = assets::character(&c);
                    let whole = format!(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-140 -145 280 290">{svg}</svg>"##
                    );
                    assert!(
                        resvg::usvg::Tree::from_str(&whole, &Default::default()).is_ok(),
                        "{name}"
                    );
                    assert!(
                        seen.insert((name, svg)),
                        "{name} {stance:?} {face:?} repeats"
                    );
                }
            }
            for (pose, _) in Pose::ALL {
                let c = CharSpec {
                    pose: *pose,
                    pet: Some(Pet {
                        human: true,
                        ..pet.clone()
                    }),
                    ..CharSpec::default()
                };
                assert!(
                    assets::character(&c).starts_with("<g")
                        && assets::frame(&c) == (assets::CHAR_W, assets::CHAR_H)
                );
            }
        }
    }
}
