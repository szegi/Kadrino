//! Built-in elements: characters, backgrounds, stickers and sound effects. All of it
//! is drawn by the code in this file, so it does not depend on anyone else's licences.
//!
//! The drawings (shape and colour data) are not under the Apache License: all rights
//! reserved, see LICENSE-ARTWORK.md. The code around them is under the Apache License 2.0.
use crate::geom::noise;
use crate::model::{Deco, Depth, Fill, Letters, P, Rgb, TextObj, TextStyle, Warp};
use crate::pose::{Body, Hand, Order};
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::sync::OnceLock;

/// A character (or a style of letters) `c` with the same change that leads from `old` to `new`.
pub fn with_change<T: Clone + Serialize + serde::de::DeserializeOwned>(
    c: &T,
    old: &T,
    new: &T,
) -> T {
    let json = |c: &T| serde_json::to_value(c).unwrap_or_default();
    let (mut out, a, b) = (json(c), json(old), json(new));
    if let (Some(out), Some(a), Some(b)) = (out.as_object_mut(), a.as_object(), b.as_object()) {
        for (k, v) in b.iter().filter(|(k, v)| a.get(*k) != Some(*v)) {
            out.insert(k.clone(), v.clone());
        }
        // A field left out of the record has its default value.
        for k in a.keys().filter(|k| !b.contains_key(*k)) {
            out.remove(k);
        }
    }
    serde_json::from_value(out).unwrap_or_else(|_| c.clone())
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub(crate) fn darker(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k) as u8)
}

// ------------------------------------------------------------- characters

macro_rules! names {
    ($t:ident { $($v:ident = $n:literal),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $t { $($v),* }
        impl $t { pub const ALL: &'static [($t, &'static str)] = &[$(($t::$v, $n)),*]; }
    };
}

pub(crate) use names;

names!(Pose { Stand = "Stands", Wave = "Waves", Point = "Points at", Run = "Runs", Hero = "Hero", Shock = "Arms up", Think = "Thinks", Punch = "Punches", Sit = "Sits", Crossed = "Arms crossed", Phone = "On the phone", Jump = "Jumps", Shrug = "Shrugs", Fly = "Flies", Kick = "Kicks", Hit = "Takes a hit", Fall = "Falls", Hold = "Holds something", Open = "Open arms", Stop = "Says stop", Good = "Thumb up" });
names!(Face { Calm = "Calm", Happy = "Joy", Angry = "Anger", Sad = "Sadness", Scared = "Fear", Surprised = "Surprise", Smug = "Sly", Wink = "Wink", Cry = "Crying", Laugh = "Laughter", Sleepy = "Sleepy", Love = "In love", Dizzy = "Dizzy", Aside = "Side-eye", Blank = "Blank stare", Cringe = "Cringe", Disgust = "Disgust", Pain = "Smiling through tears" });
names!(View { Front = "From the front", Turned = "Turned aside", Side = "In profile", Back = "From behind" });
names!(Eyes { Dots = "Dots", Big = "Big, as in manga" });
names!(Hair { Short = "Short", Long = "Long", Spiky = "Spikes", Bob = "Tuft", Bun = "Bun", Curly = "Curls", Bald = "Bald", Cap = "Cap", Ponytail = "Ponytail", Mohawk = "Mohawk", Side = "Fringe" });
names!(Outfit { Shirt = "T-shirt", Dress = "Dress", Coat = "Coat", Cape = "Cape", Suit = "Suit", Hoodie = "Hoodie", Stripes = "Striped shirt" });

/// Parameters of a character. Face and pose can be changed after inserting too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharSpec {
    pub pose: Pose,
    pub face: Face,
    pub hair: Hair,
    pub outfit: Outfit,
    pub skin: Rgb,
    pub hair_color: Rgb,
    pub top: Rgb,
    pub bottom: Rgb,
    pub beard: bool,
    pub glasses: bool,
    /// Only black outlines on white, as in a colouring book.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outline: bool,
    /// Outlines, but black hair and clothes stay filled with ink.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ink: bool,
    #[serde(default, skip_serializing_if = "ahead")]
    pub view: View,
    #[serde(default, skip_serializing_if = "dots")]
    pub eyes: Eyes,
    #[serde(default = "iris", skip_serializing_if = "plain_iris")]
    pub iris: Rgb,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blush: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sweat: bool,
    /// Thickness of the lines compared with the usual one.
    #[serde(default = "usual", skip_serializing_if = "is_usual")]
    pub line: f32,
    /// A white rim that parts a dark figure from a dark background.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rim: bool,
    /// An animal: its head on a human body, or the whole of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pet: Option<crate::pets::Pet>,
    /// Arms, legs and head set by hand; without it the figure stands in the ready pose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free: Option<crate::pose::Free>,
}

#[allow(clippy::derivable_impls)]
impl Default for View {
    fn default() -> Self {
        View::Front
    }
}

fn ahead(v: &View) -> bool {
    *v == View::Front
}

#[allow(clippy::derivable_impls)]
impl Default for Eyes {
    fn default() -> Self {
        Eyes::Dots
    }
}

fn dots(e: &Eyes) -> bool {
    *e == Eyes::Dots
}
fn iris() -> Rgb {
    [62, 112, 176]
}
fn plain_iris(c: &Rgb) -> bool {
    *c == iris()
}
fn usual() -> f32 {
    1.0
}
fn is_usual(k: &f32) -> bool {
    *k == 1.0
}

/// How the face is drawn, apart from the mood.
#[derive(Clone, Copy)]
pub(crate) struct Traits {
    pub nose: bool,
    /// The colour of big eyes.
    pub big: Option<Rgb>,
    pub blush: bool,
    pub sweat: bool,
    pub view: View,
}

/// Moves what is drawn on the face to the side the head is turned to.
pub(crate) const TURNED: &str = r##"<g transform="matrix(0.84 0 0 1 10 0)">"##;

impl CharSpec {
    pub(crate) fn traits(&self, nose: bool) -> Traits {
        Traits {
            nose,
            big: (self.eyes == Eyes::Big).then_some(self.iris),
            blush: self.blush,
            sweat: self.sweat,
            view: self.view,
        }
    }

    /// Width of the main lines.
    pub(crate) fn pen(&self) -> f32 {
        5.0 * if self.line.is_finite() {
            self.line.clamp(0.3, 2.0)
        } else {
            1.0
        }
    }

    /// The look of `new` in this one's pose and with its face.
    pub fn posed_as(&self, new: &CharSpec) -> CharSpec {
        let mut c = CharSpec {
            pose: self.pose,
            face: self.face,
            view: self.view,
            blush: self.blush,
            sweat: self.sweat,
            free: self.free.clone(),
            ..new.clone()
        };
        if let (Some(a), Some(b)) = (&mut c.pet, &self.pet) {
            a.stance = b.stance;
        }
        c
    }
}

pub const SKINS: [Rgb; 6] = [
    [255, 224, 196],
    [244, 200, 160],
    [221, 165, 118],
    [176, 118, 76],
    [122, 78, 50],
    [168, 214, 150],
];

impl Default for CharSpec {
    fn default() -> Self {
        CharSpec {
            pose: Pose::Stand,
            face: Face::Calm,
            hair: Hair::Short,
            outfit: Outfit::Shirt,
            skin: SKINS[0],
            hair_color: [74, 46, 31],
            top: [214, 60, 52],
            bottom: [48, 74, 122],
            beard: false,
            glasses: false,
            outline: false,
            ink: false,
            view: View::Front,
            eyes: Eyes::Dots,
            iris: iris(),
            blush: false,
            sweat: false,
            line: 1.0,
            rim: false,
            pet: None,
            free: None,
        }
    }
}

/// Over the eyes of a human or an animal.
pub(crate) const GLASSES: &str = r##"<g fill="#ffffff" fill-opacity="0.35" stroke-width="4"><circle cx="-18" cy="-128" r="14"/><circle cx="18" cy="-128" r="14"/><path d="M-4 -128 H4 M-32 -130 L-45 -134 M32 -130 L45 -134"/></g>"##;

/// The drawing area of a character: x -100..100, y -200..200.
pub const CHAR_W: f32 = 200.0;
pub const CHAR_H: f32 = 400.0;

pub(crate) type Limbs = [[(i32, i32); 3]; 2];

/// Hip, knee and foot, left and right.
pub(crate) fn legs(p: Pose) -> Limbs {
    use Pose::*;
    match p {
        Run => [
            [(-12, 60), (-34, 104), (-78, 118)],
            [(12, 60), (50, 92), (38, 152)],
        ],
        Hero | Shock => [
            [(-14, 60), (-28, 115), (-36, 172)],
            [(14, 60), (28, 115), (36, 172)],
        ],
        Fly => [
            [(-10, 60), (-16, 114), (-28, 164)],
            [(10, 60), (10, 112), (0, 158)],
        ],
        Kick => [
            [(-12, 60), (-18, 115), (-20, 174)],
            [(12, 60), (56, 66), (98, 44)],
        ],
        Sit => [
            [(-16, 58), (-46, 84), (-42, 150)],
            [(16, 58), (46, 84), (42, 150)],
        ],
        Jump => [
            [(-14, 60), (-50, 86), (-34, 134)],
            [(14, 60), (50, 82), (70, 128)],
        ],
        Punch => [
            [(-14, 60), (-40, 110), (-62, 168)],
            [(14, 60), (48, 104), (44, 172)],
        ],
        Hit => [
            [(-14, 60), (-24, 114), (-8, 170)],
            [(14, 60), (48, 98), (70, 150)],
        ],
        Fall => [
            [(-14, 60), (22, 100), (6, 150)],
            [(14, 60), (60, 76), (88, 116)],
        ],
        _ => [
            [(-14, 60), (-17, 115), (-18, 174)],
            [(14, 60), (17, 115), (18, 174)],
        ],
    }
}

/// How far the body above the hips leans, in degrees.
pub(crate) fn lean(p: Pose) -> f32 {
    match p {
        Pose::Run => 10.0,
        Pose::Punch => 9.0,
        Pose::Kick => -9.0,
        Pose::Hit => -17.0,
        Pose::Fall => -25.0,
        _ => 0.0,
    }
}

/// The mouth of a human figure as a part of its drawing area.
pub fn mouth(s: &CharSpec) -> [f32; 2] {
    let (b, (w, h)) = (Body::of(s), frame(s));
    let x = match b.look {
        (View::Side, false) => 22.0,
        (View::Side, true) => -22.0,
        _ => 0.0,
    };
    let q = b.tilted([x, -94.0]);
    [q[0] / w, q[1] / h]
}

/// Shoulder, elbow and hand, left and right.
pub(crate) fn arms(p: Pose) -> Limbs {
    use Pose::*;
    match p {
        Stand => [
            [(-34, -46), (-48, 4), (-44, 50)],
            [(34, -46), (48, 4), (44, 50)],
        ],
        Wave => [
            [(-34, -46), (-48, 4), (-44, 50)],
            [(34, -46), (66, -72), (74, -128)],
        ],
        Point => [
            [(-34, -46), (-50, 0), (-30, 36)],
            [(34, -46), (62, -44), (86, -48)],
        ],
        Run => [
            [(-34, -46), (-66, -14), (-46, 22)],
            [(34, -46), (58, -8), (84, -34)],
        ],
        Hero => [
            [(-34, -46), (-72, -8), (-38, 30)],
            [(34, -46), (72, -8), (38, 30)],
        ],
        Shock => [
            [(-34, -46), (-72, -72), (-76, -130)],
            [(34, -46), (72, -72), (76, -130)],
        ],
        Think => [
            [(-34, -46), (-50, 6), (0, 18)],
            [(34, -46), (56, 0), (24, -58)],
        ],
        Sit => [
            [(-34, -46), (-54, 6), (-40, 62)],
            [(34, -46), (54, 6), (40, 62)],
        ],
        Fly => [
            [(-34, -46), (-68, -6), (-36, 30)],
            [(34, -46), (64, -98), (70, -156)],
        ],
        Kick => [
            [(-34, -46), (-72, -26), (-60, -74)],
            [(34, -46), (66, -14), (56, -58)],
        ],
        Crossed => [
            [(-34, -46), (-56, 4), (20, -12)],
            [(34, -46), (56, 6), (-20, 6)],
        ],
        Phone => [
            [(-34, -46), (-48, 4), (-44, 50)],
            [(34, -46), (68, -34), (54, -104)],
        ],
        Jump => [
            [(-34, -46), (-66, -78), (-82, -122)],
            [(34, -46), (66, -78), (82, -122)],
        ],
        Shrug => [
            [(-34, -46), (-56, 4), (-88, -18)],
            [(34, -46), (56, 4), (88, -18)],
        ],
        Hit => [
            [(-34, -46), (-70, -30), (-92, -66)],
            [(34, -46), (66, -66), (92, -40)],
        ],
        Fall => [
            [(-34, -46), (-70, -72), (-62, -122)],
            [(34, -46), (70, -76), (90, -120)],
        ],
        Stop => [
            [(-34, -46), (-48, 4), (-44, 50)],
            [(34, -46), (62, -14), (72, -70)],
        ],
        Good => [
            [(-34, -46), (-50, 0), (-30, 36)],
            [(34, -46), (54, 2), (78, -30)],
        ],
        Hold => [
            [(-34, -46), (-58, 0), (-18, -4)],
            [(34, -46), (58, 0), (18, -4)],
        ],
        Open => [
            [(-34, -46), (-68, -34), (-92, -58)],
            [(34, -46), (68, -34), (92, -58)],
        ],
        Punch => [
            [(-34, -46), (-64, -20), (-44, 6)],
            [(34, -46), (62, -54), (84, -62)],
        ],
    }
}

/// Parts of the figure that may stick out of a frame, in the measure of `Object::spots`.
pub fn parts(s: &CharSpec) -> Vec<(&'static str, [f32; 3])> {
    let (w, h) = frame(s);
    if let Some(p) = s.pet.as_ref().filter(|p| !p.human) {
        return p
            .parts()
            .into_iter()
            .map(|(n, [x, y, r])| (n, [x / w, y / h, r / h]))
            .collect();
    }
    // Circles around the parts of a ready pose are the same in every view.
    let view = if s.free.is_some() {
        s.view
    } else {
        View::Front
    };
    let b = Body::of(&CharSpec { view, ..s.clone() });
    let (a, l) = (b.arms, b.legs);
    let at = |q: [f32; 2], r: f32| [q[0] / w, q[1] / h, r / h];
    let up = |q: [f32; 2], r: f32| at(b.leaned(q), r);
    vec![
        ("Head", at(b.tilted([0.0, -128.0]), 80.0)),
        ("Left hand", up(a[0][2], 34.0)),
        ("Right hand", up(a[1][2], 34.0)),
        ("Left foot", at(l[0][2], 38.0)),
        ("Right foot", at(l[1][2], 38.0)),
    ]
}

/// Size of the drawing area, centred at zero.
pub fn frame(s: &CharSpec) -> (f32, f32) {
    if s.pet.as_ref().is_some_and(|p| !p.human) {
        crate::pets::FRAME
    } else {
        crate::pose::area(s)
    }
}

pub fn character(s: &CharSpec) -> String {
    let mut svg = coloured(s);
    // The small lines of the face and clothes keep pace with the main ones.
    let k = s.pen() / 5.0;
    if k != 1.0 {
        for w in ["2.5", "3", "3.5", "4"] {
            svg = svg.replace(
                &format!("stroke-width=\"{w}\""),
                &format!(
                    "stroke-width=\"{:.2} \"",
                    w.parse::<f32>().unwrap_or(3.0) * k
                ),
            );
        }
        svg = svg.replace(" \"", "\"");
    }
    if s.outline {
        contours(&svg, s.ink)
    } else {
        svg
    }
}

/// The figure as it stands on a page where one unit of the drawing is `mm` millimetres:
/// lines of small and big figures come closer to each other, as if drawn with one pen.
pub fn character_at(s: &CharSpec, mm: f32) -> String {
    const PEN: f32 = 0.95;
    let own = (5.0 * mm).max(1e-3);
    let k = ((own / PEN).powf(0.4) * PEN / own).clamp(0.4, 1.8);
    let svg = character(&CharSpec {
        line: s.line * k,
        ..s.clone()
    });
    if s.rim {
        silhouette(&svg, 2.4 / mm.max(1e-3)) + &svg
    } else {
        svg
    }
}

/// The same shapes in white with every line thicker by `by`.
fn silhouette(svg: &str, by: f32) -> String {
    let mut out = String::with_capacity(svg.len() + 40);
    out.push_str(r##"<g fill="#ffffff">"##);
    for tag in svg.split_inclusive('>') {
        let mut t = tag.to_string();
        for name in ["fill", "stroke"] {
            if let Some(v) = attr(tag, name).filter(|v| v.starts_with('#')) {
                t = t.replacen(
                    &format!(" {name}=\"{v}\""),
                    &format!(" {name}=\"#ffffff\""),
                    1,
                );
            }
        }
        if let Some(v) = attr(tag, "stroke-width") {
            t = t.replacen(
                &format!(" stroke-width=\"{v}\""),
                &format!(
                    " stroke-width=\"{:.2}\"",
                    v.parse::<f32>().unwrap_or(5.0) + by
                ),
                1,
            );
        }
        out.push_str(&t);
    }
    out + "</g>"
}

/// The value of an attribute and its place in the tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    Some(&tag[from..from + tag[from..].find('"')?])
}

/// Turns a coloured drawing from this file into black outlines with white inside.
/// Black details, such as pupils, stay black.
pub(crate) fn contours(svg: &str, ink: bool) -> String {
    const INK: &str = "#111111";
    // With ink, dark colours turn black instead of white.
    let dark = |c: &str| {
        ink && u32::from_str_radix(c.trim_start_matches('#'), 16)
            .is_ok_and(|v| (v >> 16 & 255) * 3 + (v >> 8 & 255) * 6 + (v & 255) < 550)
    };
    let mut out = String::with_capacity(svg.len());
    let mut last = "";
    for tag in svg.split_inclusive('>') {
        let mut t = tag.to_string();
        let set = |t: &mut String, name: &str, to: &str| {
            if let Some(old) = attr(t, name).map(str::to_string) {
                *t = t.replacen(
                    &format!(" {name}=\"{old}\""),
                    &format!(" {name}=\"{to}\""),
                    1,
                );
            }
        };
        let (fill, stroke, d) = (
            attr(tag, "fill").unwrap_or(""),
            attr(tag, "stroke").unwrap_or(""),
            attr(tag, "d").unwrap_or(""),
        );
        let paint = fill.starts_with('#') && fill != INK;
        if paint && dark(fill) {
            set(&mut t, "fill", INK);
        } else if paint && stroke == "none" && fill != "#ffffff" {
            if fill == NOSTRIL {
                set(&mut t, "fill", INK);
            } else {
                // A patch without its own line gets a thin one.
                set(&mut t, "fill", "#ffffff");
                set(&mut t, "stroke", &format!("{INK}\" stroke-width=\"3"));
            }
        } else if paint {
            set(&mut t, "fill", "#ffffff");
        }
        if stroke.starts_with('#') && stroke != INK {
            // A limb is a coloured line over a thicker black one; other coloured lines are drawn thin.
            if d == last {
                set(&mut t, "stroke", if dark(stroke) { INK } else { "#ffffff" });
            } else {
                set(&mut t, "stroke", INK);
                set(&mut t, "stroke-width", "3");
            }
        }
        last = d;
        out.push_str(&t);
    }
    out
}

/// The colour of the holes in a snout.
pub(crate) const NOSTRIL: &str = "#8a3a52";

fn coloured(s: &CharSpec) -> String {
    if let Some(p) = s.pet.as_ref().filter(|p| !p.human) {
        return crate::pets::animal(s, p);
    }
    let pen = s.pen();
    let mut o = format!(
        r##"<g stroke="#111111" stroke-linecap="round" stroke-linejoin="round" stroke-width="{pen}">"##
    );
    // An animal has fur on its hands too.
    let (skin, hair, top, bottom) = (
        hex(s.pet.as_ref().map_or(s.skin, |p| p.fur)),
        hex(s.hair_color),
        hex(s.top),
        hex(s.bottom),
    );
    let shade = hex(darker(s.top, 0.78));
    // A limb: a thick black line and a narrower coloured one on it.
    let limb = |o: &mut String, pts: &[P], w: i32, col: &str| {
        let d: String = pts
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}{} {}", if i == 0 { "M" } else { "L" }, p[0], p[1]))
            .collect();
        let _ = write!(
            o,
            r##"<path d="{d}" fill="none" stroke-width="{}"/><path d="{d}" fill="none" stroke="{col}" stroke-width="{w}"/>"##,
            w as f32 + 2.0 * pen
        );
    };
    let hand = |o: &mut String, [x, y]: P| {
        let _ = write!(o, r##"<circle cx="{x}" cy="{y}" r="12" fill="{skin}"/>"##);
    };
    // Fingers point along the forearm.
    let fingers = |o: &mut String, a: &[P; 3], spread: &[f32], from: f32, to: f32| {
        let [x, y] = a[2];
        let way = (y - a[1][1]).atan2(x - a[1][0]);
        let d: String = spread
            .iter()
            .map(|t| {
                let (s, c) = (way + t).sin_cos();
                format!(
                    "M{:.1} {:.1}L{:.1} {:.1}",
                    x + c * from,
                    y + s * from,
                    x + c * to,
                    y + s * to
                )
            })
            .collect();
        let _ = write!(
            o,
            r##"<path d="{d}" fill="none" stroke-width="{}"/><path d="{d}" fill="none" stroke="{skin}" stroke-width="8"/>"##,
            8.0 + 1.6 * pen
        );
    };
    let shoe = |o: &mut String, [x, y]: P, (dir, turn): (f32, f32)| {
        if turn != 0.0 {
            let _ = write!(o, r##"<g transform="rotate({turn:.1} {x:.1} {y:.1})">"##);
        }
        let _ = write!(
            o,
            r##"<path d="M{} {} q{} -20 {} -18 q{} 2 {} 18 z" fill="#2b2b33"/>"##,
            x - 12.0 * dir,
            y + 18.0,
            2.0 * dir,
            16.0 * dir,
            24.0 * dir,
            26.0 * dir
        );
        if turn != 0.0 {
            o.push_str("</g>");
        }
    };
    let body = Body::of(s);
    // The head may look another way than the body and tilt on the neck.
    let who = &CharSpec {
        view: body.look.0,
        ..s.clone()
    };
    let (aside, away) = (who.view == View::Side, who.view == View::Back);
    let apart = body.head != 0.0 || body.look.1;
    let nod = |o: &mut String, open: bool| match open {
        _ if !apart => {}
        true => {
            let _ = write!(
                o,
                r##"<g transform="rotate({:.2} 0 -66){}">"##,
                body.head,
                if body.look.1 { " scale(-1 1)" } else { "" }
            );
        }
        false => o.push_str("</g>"),
    };
    if let Some(p) = &s.pet {
        p.tail(&mut o, [14.0, 52.0], 1.0, pen);
    }
    let back = s.view == View::Back;
    let cape = |o: &mut String| {
        if s.view == View::Side {
            // From the side it hangs only behind the back.
            let _ = write!(
                o,
                r##"<path d="M-14 -60 L10 -60 Q0 40 2 124 Q-20 112 -36 130 Q-54 112 -84 120 Q-56 30 -14 -60z" fill="{}"/>"##,
                hex(darker(s.bottom, 0.8))
            );
            return;
        }
        let _ = write!(
            o,
            r##"<path d="M-30 -62 L30 -62 Q62 40 74 128 Q40 112 20 132 Q0 112 -22 132 Q-44 112 -74 128 Q-62 40 -30 -62z" fill="{}"/>"##,
            hex(darker(s.bottom, 0.8))
        );
    };
    let tilt = if body.lean == 0.0 {
        "<g>".to_string()
    } else {
        format!(r##"<g transform="rotate({} 0 60)">"##, body.lean)
    };
    o.push_str(&tilt);
    // The cape and long hair lie behind the body, unless we look from behind.
    if s.outfit == Outfit::Cape && !back {
        cape(&mut o);
    }
    nod(&mut o, true);
    if aside && s.pet.is_none() {
        match s.hair {
            Hair::Ponytail => {
                let _ = write!(
                    o,
                    r##"<path d="M-34 -168 Q-92 -182 -92 -116 Q-92 -76 -72 -52 Q-70 -96 -38 -128z" fill="{hair}"/>"##
                );
            }
            Hair::Bun => {
                let _ = write!(o, r##"<circle cx="-46" cy="-178" r="17" fill="{hair}"/>"##);
            }
            _ => {}
        }
    } else if s.hair == Hair::Long && !away {
        let _ = write!(
            o,
            r##"<path d="M-52 -130 Q-62 -40 -46 -20 L46 -20 Q62 -40 52 -130z" fill="{hair}"/>"##
        );
    }
    if s.hair == Hair::Ponytail && !away && !aside {
        let _ = write!(
            o,
            r##"<path d="M20 -176 Q84 -196 82 -120 Q80 -70 58 -48 Q58 -100 36 -140z" fill="{hair}"/>"##
        );
    }
    nod(&mut o, false);
    if s.outfit == Outfit::Hoodie && !back {
        let _ = write!(
            o,
            r##"<path d="M-42 -50 Q-56 -88 0 -92 Q56 -88 42 -50z" fill="{shade}"/>"##
        );
    }
    o.push_str("</g>");
    // Legs.
    let leg = if s.outfit == Outfit::Dress {
        &skin
    } else {
        &bottom
    };
    let side = s.view == View::Side;
    for (l, foot) in body.legs.iter().zip(body.feet) {
        limb(&mut o, l, 20, leg);
        shoe(&mut o, l[2], foot);
    }
    // Arms: elbow and hand, left and right.
    let arm = |o: &mut String, i: usize| {
        let a = &body.arms[i];
        limb(o, a, 16, &top);
        if body.phone == Some(i) && body.order[i] != Order::Under {
            let [x, y] = a[2];
            let _ = write!(
                o,
                r##"<rect x="{}" y="{}" width="16" height="42" rx="4" fill="#2b2b33"/>"##,
                x - 12.0,
                y - 42.0
            );
            return hand(o, [x, y - 8.0]);
        }
        match body.hands[i] {
            Hand::Spread => return fingers(o, a, &[-0.95, -0.32, 0.32, 0.95], 0.0, 17.0),
            Hand::Point => fingers(o, a, &[0.0], 8.0, 25.0),
            // The thumb stands on the upper side of the hand.
            Hand::Thumb => {
                let turn = if a[2][0] < a[1][0] { 0.64 } else { -0.64 };
                fingers(o, a, &[turn], 8.0, 25.0)
            }
            Hand::Fist => {}
        }
        hand(o, a[2]);
    };
    // Some arms lie in front of the body or face and are made only after them.
    let arms = |o: &mut String, now: Order| {
        for i in (0..2).filter(|i| body.order[*i] == now) {
            arm(o, i);
        }
    };
    o.push_str(&tilt);
    arms(&mut o, Order::Under);
    // Body.
    if side {
        o.push_str(r##"<g transform="matrix(0.68 0 0 1 2 0)">"##);
    }
    match s.outfit {
        Outfit::Suit | Outfit::Coat if back => {
            let _ = write!(
                o,
                r##"<path d="M-38 -58 Q0 -72 38 -58 L{0} {1} Q0 {2} -{0} {1}z" fill="{top}"/><path d="M0 {3} V{1}" fill="none"/>"##,
                if s.outfit == Outfit::Coat { 42 } else { 36 },
                if s.outfit == Outfit::Coat { 108 } else { 74 },
                if s.outfit == Outfit::Coat { 114 } else { 82 },
                if s.outfit == Outfit::Coat { 40 } else { 46 }
            );
        }
        Outfit::Dress => {
            let _ = write!(
                o,
                r##"<path d="M-36 -58 Q0 -72 36 -58 L30 14 L58 104 Q0 122 -58 104 L-30 14z" fill="{top}"/><path d="M-30 14 Q0 24 30 14" fill="none"/>"##
            );
        }
        Outfit::Coat => {
            let _ = write!(
                o,
                r##"<path d="M-38 -58 Q0 -72 38 -58 L42 110 L6 110 L0 70 L-6 110 L-42 110z" fill="{top}"/><path d="M0 -56 L0 70 M-20 -62 L0 -30 L20 -62" fill="none"/><path d="M-39 18 H39" stroke-width="9"/>"##
            );
        }
        Outfit::Suit => {
            let _ = write!(
                o,
                r##"<path d="M-38 -58 Q0 -72 38 -58 L36 74 Q0 82 -36 74z" fill="{top}"/><path d="M-15 -62 L0 -8 L15 -62z" fill="#ffffff"/><path d="M-5 -58 H5 L7 -22 L0 -10 L-7 -22z" fill="#c0303a"/><path d="M-17 -62 L-24 -34 L0 -6 L24 -34 L17 -62 M0 -6 V76" fill="none"/>"##
            );
        }
        _ => {
            let _ = write!(
                o,
                r##"<path d="M-38 -58 Q0 -72 38 -58 L32 66 Q0 74 -32 66z" fill="{top}"/><path d="M-32 66 L-31 48 Q0 56 31 48 L32 66 Q0 74 -32 66z" fill="{bottom}"/>"##
            );
        }
    }
    if s.outfit == Outfit::Cape && !back {
        let _ = write!(
            o,
            r##"<path d="M0 -40 L18 -26 L0 8 L-18 -26z" fill="{shade}"/>"##
        );
    }
    if s.outfit == Outfit::Stripes {
        // The body gets narrower downwards; the ends hide under its outline.
        for (y, x) in [(-34, 36.0), (-8, 34.5), (18, 33.0)] {
            let _ = write!(
                o,
                r##"<path d="M-{x} {y} Q0 {} {x} {y}" fill="none" stroke="{shade}" stroke-width="9" stroke-linecap="butt"/>"##,
                y + 8
            );
        }
        o.push_str(r##"<path d="M-38 -58 Q0 -72 38 -58 L32 48 M-38 -58 L-32 48" fill="none"/>"##);
    }
    if s.outfit == Outfit::Hoodie && !back {
        let _ = write!(
            o,
            r##"<path d="M-22 44 L-16 16 H16 L22 44z" fill="{shade}"/><path d="M-9 -54 V-26 M9 -54 V-26" fill="none" stroke="#ffffff" stroke-width="4"/>"##
        );
    }
    if side {
        o.push_str("</g>");
    }
    if !back {
        arms(&mut o, Order::Over);
    }
    // Neck and head.
    let _ = write!(
        o,
        r##"<path d="M-11 -80 L-11 -58 Q0 -50 11 -58 L11 -80z" fill="{skin}"/>"##
    );
    if back && s.outfit == Outfit::Cape {
        cape(&mut o);
    }
    if back && s.outfit == Outfit::Hoodie {
        let _ = write!(
            o,
            r##"<path d="M-34 -64 Q-40 -20 0 -14 Q40 -20 34 -64 Q0 -78 -34 -64z" fill="{shade}"/>"##
        );
    }
    if back {
        // An arm behind the back is in front for whoever stands there.
        arms(&mut o, Order::Over);
    }
    if let Some(p) = &s.pet {
        p.neck(&mut o);
    }
    nod(&mut o, true);
    if let Some(p) = &s.pet {
        p.head(&mut o, s.face, who.traits(false));
    } else if aside {
        profile(&mut o, who, &skin, &hair);
    } else {
        let _ = write!(
            o,
            r##"<circle cx="-46" cy="-122" r="9" fill="{skin}"/>{}<path d="M-46 -132 Q-48 -178 0 -178 Q48 -178 46 -132 Q46 -74 0 -72 Q-46 -74 -46 -132z" fill="{skin}"/>"##,
            if who.view == View::Turned {
                String::new()
            } else {
                format!(r##"<circle cx="46" cy="-122" r="9" fill="{skin}"/>"##)
            }
        );
        if s.beard && !away {
            let _ = write!(
                o,
                r##"<path d="M-46 -122 Q-46 -66 0 -62 Q46 -66 46 -122 Q34 -100 16 -104 Q0 -110 -16 -104 Q-34 -100 -46 -122z" fill="{hair}"/>"##
            );
        }
        face(&mut o, s.face, who.traits(true));
    }
    if s.glasses && !away && !(aside && s.pet.is_none()) {
        match who.view {
            View::Turned | View::Side => {
                o.push_str(TURNED);
                o.push_str(GLASSES);
                o.push_str("</g>");
            }
            _ => o.push_str(GLASSES),
        }
    }
    // The hair at the back of the head.
    if away && s.pet.is_none() {
        let d = match s.hair {
            Hair::Bald | Hair::Mohawk => "",
            Hair::Long => {
                "M-52 -130 Q-62 -40 -48 -6 Q0 6 48 -6 Q62 -40 52 -130 Q46 -190 0 -192 Q-46 -190 -52 -130z"
            }
            Hair::Bob => "M-52 -130 Q-62 -104 -52 -80 Q0 -70 52 -80 Q62 -104 52 -130z",
            Hair::Curly => {
                "M-48 -130 Q-66 -104 -44 -92 Q-32 -74 -14 -84 Q0 -70 16 -84 Q34 -74 44 -92 Q66 -104 48 -130z"
            }
            _ => "M-50 -132 Q-53 -86 -31 -73 Q0 -66 31 -73 Q53 -86 50 -132z",
        };
        if !d.is_empty() {
            let _ = write!(o, r##"<path d="{d}" fill="{hair}"/>"##);
        }
    }
    let h = match s.hair {
        Hair::Short => {
            "M-49 -128 Q-58 -190 0 -192 Q58 -190 49 -128 Q42 -154 20 -158 Q-8 -146 -30 -160 Q-44 -150 -49 -128z"
        }
        Hair::Long => {
            "M-52 -112 Q-62 -192 0 -194 Q62 -192 52 -112 Q46 -150 12 -166 Q-24 -156 -42 -138 Q-48 -128 -52 -112z"
        }
        Hair::Spiky => {
            "M-50 -126 L-70 -158 L-48 -160 L-54 -190 L-26 -178 L-10 -200 L6 -180 L34 -198 L36 -174 L64 -176 L52 -152 L62 -132 L48 -128 Q42 -152 26 -156 L12 -142 L0 -158 L-14 -142 L-28 -156 Q-44 -148 -50 -126z"
        }
        Hair::Bob => {
            "M-54 -84 Q-68 -192 0 -192 Q68 -192 54 -84 Q42 -84 40 -96 Q46 -134 34 -150 L-34 -150 Q-46 -134 -40 -96 Q-42 -84 -54 -84z"
        }
        Hair::Bun => {
            "M-49 -128 Q-56 -178 -14 -186 Q-22 -199 0 -199 Q22 -199 14 -186 Q56 -178 49 -128 Q40 -158 0 -162 Q-40 -158 -49 -128z"
        }
        Hair::Curly => {
            "M-46 -112 Q-70 -116 -62 -136 Q-78 -152 -58 -164 Q-62 -188 -36 -184 Q-24 -202 -2 -192 Q20 -204 34 -186 Q60 -190 58 -166 Q78 -154 62 -136 Q70 -116 46 -112 Q50 -138 36 -152 Q20 -146 10 -156 Q-6 -144 -20 -156 Q-32 -148 -38 -150 Q-50 -138 -46 -112z"
        }
        Hair::Cap => {
            "M-50 -150 Q-54 -198 0 -198 Q54 -198 50 -152 L87 -147 Q90 -136 73 -138 L-50 -150z"
        }
        Hair::Bald => "",
        Hair::Ponytail => {
            "M-49 -128 Q-58 -192 0 -192 Q58 -192 49 -128 Q36 -160 0 -166 Q-36 -160 -49 -128z"
        }
        Hair::Mohawk => {
            "M-14 -160 L-24 -192 L-8 -184 L-4 -200 L8 -186 L22 -198 L20 -180 L30 -176 L14 -158 Q0 -166 -14 -160z"
        }
        Hair::Side => {
            "M-50 -118 Q-62 -192 4 -192 Q60 -190 50 -122 Q44 -140 38 -150 Q-6 -118 -40 -146 Q-48 -134 -50 -118z"
        }
    };
    if !h.is_empty() && !(aside && s.pet.is_none()) {
        let _ = write!(o, r##"<path d="{h}" fill="{hair}"/>"##);
        if away && s.hair != Hair::Mohawk {
            // The parting over the forehead closes into one crown.
            let _ = write!(
                o,
                r##"<path d="M-44 -122 Q-44 -178 0 -180 Q44 -178 44 -122 Q44 -100 0 -94 Q-44 -100 -44 -122z" fill="{hair}" stroke="none"/>"##
            );
        }
        if away && s.hair == Hair::Ponytail {
            let _ = write!(
                o,
                r##"<path d="M-14 -166 Q0 -176 14 -166 Q30 -100 4 -40 Q-28 -100 -14 -166z" fill="{hair}"/>"##
            );
        }
    }
    if let Some(p) = &s.pet {
        p.hat(&mut o);
    }
    nod(&mut o, false);
    // A hand at the chin must lie over the face.
    arms(&mut o, Order::Top);
    o.push_str("</g></g>");
    o
}

/// A human head seen from the side, looking to the right.
fn profile(o: &mut String, s: &CharSpec, skin: &str, hair: &str) {
    let _ = write!(
        o,
        r##"<path d="M-44 -128 Q-46 -178 2 -178 Q40 -178 42 -142 Q41 -134 44 -130 L57 -113 Q58 -106 46 -105 Q47 -101 46 -97 Q49 -93 45 -88 Q42 -72 14 -72 Q-40 -74 -44 -128z" fill="{skin}"/>"##
    );
    if s.beard {
        let _ = write!(
            o,
            r##"<path d="M-10 -120 Q-16 -62 20 -60 Q50 -62 47 -92 L46 -101 Q30 -110 22 -102 Q6 -104 -2 -120z" fill="{hair}"/>"##
        );
    }
    let mut front = String::new();
    features(
        &mut front,
        s.face,
        Traits {
            nose: false,
            blush: false,
            sweat: false,
            ..s.traits(false)
        },
    );
    sideways(o, &front);
    if s.blush {
        o.push_str(r##"<g fill="none" stroke-width="2.5"><path d="M12 -100l5 -8" stroke="#e86a6a"/><path d="M19 -99l5 -8" stroke="#e86a6a"/><path d="M26 -98l5 -8" stroke="#e86a6a"/></g>"##);
    }
    if s.sweat {
        o.push_str(
            r##"<path d="M4 -132 q-9 13 0 17 q9 -4 0 -17z" fill="#9ed8f5" stroke-width="3"/>"##,
        );
    }
    let _ = write!(
        o,
        r##"<path d="M-14 -128 Q-2 -134 0 -122 Q0 -110 -10 -110 Q-18 -112 -14 -128z" fill="{skin}" stroke-width="4"/>"##
    );
    let h = match s.hair {
        Hair::Short => {
            "M-16 -124 Q-20 -98 -40 -98 Q-60 -192 2 -194 Q50 -192 47 -146 Q28 -162 10 -152 Q-2 -146 -4 -132 L-16 -124z"
        }
        Hair::Long => {
            "M-4 -128 Q-20 -70 -12 -14 L-60 -10 Q-72 -80 -54 -140 Q-46 -196 4 -196 Q50 -194 48 -142 Q26 -164 10 -150 Q0 -142 -4 -128z"
        }
        Hair::Spiky => {
            "M-16 -122 L-26 -96 L-42 -108 L-66 -114 L-52 -134 L-76 -152 L-52 -160 L-60 -190 L-32 -180 L-14 -204 L4 -184 L30 -204 L34 -182 L62 -176 L47 -146 L32 -158 L20 -144 L8 -156 L-2 -136z"
        }
        Hair::Bob => {
            "M8 -86 Q-20 -74 -52 -84 Q-70 -194 0 -194 Q52 -194 48 -146 Q26 -162 14 -148 Q6 -124 8 -86z"
        }
        Hair::Bun | Hair::Ponytail => {
            "M-16 -124 Q-24 -96 -42 -108 Q-58 -192 2 -194 Q50 -192 47 -146 Q16 -168 -4 -134z"
        }
        Hair::Curly => {
            "M-14 -122 Q-20 -92 -38 -98 Q-62 -96 -58 -118 Q-80 -130 -62 -148 Q-72 -178 -44 -178 Q-34 -204 -10 -194 Q8 -210 26 -192 Q56 -192 52 -164 Q58 -146 42 -146 Q30 -156 20 -146 Q6 -156 0 -138z"
        }
        Hair::Cap => {
            "M-47 -142 Q-52 -198 2 -198 Q48 -198 47 -156 L90 -150 Q94 -139 76 -141 L-47 -142z"
        }
        Hair::Bald => "",
        Hair::Mohawk => {
            "M-44 -160 L-66 -176 L-46 -184 L-48 -206 L-22 -196 L-4 -214 L10 -196 L34 -204 L34 -168 Q-4 -188 -44 -160z"
        }
        Hair::Side => {
            "M-16 -124 Q-24 -96 -42 -104 Q-62 -194 4 -194 Q56 -192 52 -126 Q42 -150 22 -152 Q4 -148 -4 -132z"
        }
    };
    if !h.is_empty() {
        let _ = write!(o, r##"<path d="{h}" fill="{hair}"/>"##);
    }
    if s.glasses {
        o.push_str(r##"<g fill="#ffffff" fill-opacity="0.35" stroke-width="4"><circle cx="28" cy="-128" r="13"/><path d="M15 -130 L-6 -124" fill="none"/></g>"##);
    }
}

/// Takes one eye and the near part of the mouth out of a face drawn from the front.
fn sideways(o: &mut String, front: &str) {
    for tag in front.split_inclusive('>') {
        let num = |s: &str| s.trim().parse::<f32>().ok();
        let place = |q: [f32; 2]| {
            if q[1] > -108.0 {
                Some("matrix(0.6 0 0 1 33 0)")
            } else {
                (q[0] > 0.0).then_some("translate(9 0)")
            }
        };
        let put = |o: &mut String, how: Option<&str>, tag: &str| {
            if let Some(how) = how {
                let _ = write!(o, r##"<g transform="{how}">{tag}</g>"##);
            }
        };
        let first = |d: &str| {
            let mut n = d.trim_start_matches(['M', ' ']).split([' ', ',']);
            Some([num(n.next()?)?, num(n.next()?)?])
        };
        if let Some(at) = attr(tag, "transform")
            .and_then(|t| first(t.trim_start_matches("translate(").trim_end_matches(')')))
        {
            put(o, place(at), tag);
        } else if let Some(d) = attr(tag, "d") {
            for part in d.split('M').filter(|p| !p.trim().is_empty()) {
                put(
                    o,
                    first(part).and_then(place),
                    &tag.replacen(d, &format!("M{part}"), 1),
                );
            }
        } else if let (Some(x), Some(y)) =
            (attr(tag, "cx").and_then(num), attr(tag, "cy").and_then(num))
        {
            put(o, place([x, y]), tag);
        }
    }
}

pub(crate) fn face(o: &mut String, f: Face, t: Traits) {
    match t.view {
        View::Back => {}
        View::Front => features(o, f, t),
        View::Turned | View::Side => {
            o.push_str(TURNED);
            features(o, f, t);
            o.push_str("</g>");
        }
    }
}

pub(crate) fn features(o: &mut String, f: Face, t: Traits) {
    if t.blush {
        o.push_str(r##"<g fill="none" stroke-width="2.5"><path d="M-37 -100l5 -8" stroke="#e86a6a"/><path d="M-30 -99l5 -8" stroke="#e86a6a"/><path d="M-23 -98l5 -8" stroke="#e86a6a"/><path d="M18 -98l5 -8" stroke="#e86a6a"/><path d="M25 -99l5 -8" stroke="#e86a6a"/><path d="M32 -100l5 -8" stroke="#e86a6a"/></g>"##);
    }
    // A big eye: white, a heavy upper lid, a coloured iris and two lights.
    let big = |o: &mut String, x: i32, h: f32, c: Rgb, small: bool| {
        let out = if x < 0 { -1.0 } else { 1.0 };
        let (x, top, low) = (x as f32, -127.0 - h, -127.0 + h * 0.85);
        let (a, b) = (x - 12.0, x + 12.0);
        let (rx, ry) = if small { (3.5, 4.5) } else { (7.5, h * 0.78) };
        let cy = if small { -127.0 } else { -127.0 + h * 0.02 };
        let _ = write!(
            o,
            r##"<path d="M{a} {} Q{x} {} {b} {} Q{} {low} {x} {low} Q{} {low} {a} {}z" fill="#ffffff" stroke="none"/>"##,
            top + h * 0.45,
            top - h * 0.35,
            top + h * 0.45,
            x + 11.0,
            x - 11.0,
            top + h * 0.45
        );
        let _ = write!(
            o,
            r##"<ellipse cx="{x}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{}" stroke-width="2.5"/>"##,
            hex(c)
        );
        if !small {
            let _ = write!(
                o,
                r##"<ellipse cx="{x}" cy="{}" rx="4" ry="{}" fill="#111111" stroke="none"/><circle cx="{}" cy="{}" r="3" fill="#ffffff" stroke="none"/><circle cx="{}" cy="{}" r="1.7" fill="#ffffff" stroke="none"/>"##,
                cy - 1.0,
                ry * 0.55,
                x + 3.0,
                cy - ry * 0.5,
                x - 3.0,
                cy + ry * 0.5
            );
        }
        let _ = write!(
            o,
            r##"<path d="M{a} {} Q{x} {} {b} {} M{} {}l{} -4 M{} {low}h12" fill="none" stroke-width="4"/>"##,
            top + h * 0.45,
            top - h * 0.35,
            top + h * 0.45,
            x + 12.0 * out,
            top + h * 0.45,
            5.0 * out,
            x - 6.0
        );
    };
    let eye = |o: &mut String, x: i32, rx: i32, ry: i32| {
        if let Some(c) = t.big {
            return big(o, x, 7.5 + ry as f32 * 1.1, c, false);
        }
        let _ = write!(
            o,
            r##"<ellipse cx="{x}" cy="-127" rx="{rx}" ry="{ry}" fill="#111111" stroke="none"/><circle cx="{}" cy="{}" r="1.8" fill="#ffffff" stroke="none"/>"##,
            x + 2,
            -127 - ry / 2
        );
    };
    let wide = |o: &mut String, r: i32| {
        if let Some(c) = t.big {
            return [-18, 18]
                .into_iter()
                .for_each(|x| big(o, x, r as f32 + 3.0, c, true));
        }
        for x in [-18, 18] {
            let _ = write!(
                o,
                r##"<circle cx="{x}" cy="-128" r="{r}" fill="#ffffff" stroke-width="3.5"/><circle cx="{x}" cy="-128" r="4" fill="#111111" stroke="none"/>"##
            );
        }
    };
    let line = |o: &mut String, d: &str| {
        let _ = write!(o, r##"<path d="{d}" fill="none"/>"##);
    };
    let mouth = |o: &mut String, d: &str| {
        let _ = write!(o, r##"<path d="{d}" fill="#7a1f24" stroke-width="4"/>"##);
    };
    match f {
        Face::Calm => {
            eye(o, -18, 5, 7);
            eye(o, 18, 5, 7);
            line(
                o,
                "M-27 -145 Q-18 -149 -10 -145 M27 -145 Q18 -149 10 -145 M-10 -94 Q0 -90 10 -94",
            );
        }
        Face::Happy => {
            line(
                o,
                "M-27 -124 Q-18 -138 -9 -124 M27 -124 Q18 -138 9 -124 M-28 -146 Q-18 -152 -9 -147 M28 -146 Q18 -152 9 -147",
            );
            mouth(
                o,
                "M-20 -104 Q0 -100 20 -104 Q16 -80 0 -80 Q-16 -80 -20 -104z",
            );
        }
        Face::Angry => {
            eye(o, -17, 5, 5);
            eye(o, 17, 5, 5);
            line(o, "M-31 -146 L-8 -135 M31 -146 L8 -135");
            let _ = write!(
                o,
                r##"<path d="M-16 -88 Q0 -104 16 -88 L14 -84 Q0 -92 -14 -84z" fill="#ffffff" stroke-width="4"/>"##
            );
        }
        Face::Sad => {
            eye(o, -18, 5, 6);
            eye(o, 18, 5, 6);
            line(
                o,
                "M-30 -140 L-11 -148 M30 -140 L11 -148 M-12 -86 Q0 -98 12 -86",
            );
            o.push_str(r##"<path d="M26 -118 q-7 11 0 14 q7 -3 0 -14z" fill="#7cc8f2" stroke-width="2.5"/>"##);
        }
        Face::Scared => {
            wide(o, 11);
            line(o, "M-30 -146 L-12 -152 M30 -146 L12 -152");
            mouth(
                o,
                "M-15 -88 Q-8 -98 0 -91 Q8 -98 15 -88 Q8 -82 0 -86 Q-8 -82 -15 -88z",
            );
        }
        Face::Surprised => {
            wide(o, 12);
            line(o, "M-28 -150 Q-18 -157 -9 -152 M28 -150 Q18 -157 9 -152");
            mouth(
                o,
                "M0 -102 Q10 -102 10 -91 Q10 -80 0 -80 Q-10 -80 -10 -91 Q-10 -102 0 -102z",
            );
        }
        Face::Smug => {
            eye(o, -18, 5, 4);
            eye(o, 18, 5, 4);
            line(
                o,
                "M-28 -134 H-9 M28 -134 H9 M-28 -144 L-10 -141 M28 -152 Q18 -156 9 -149 M-8 -92 Q8 -88 18 -100",
            );
        }
        Face::Wink => {
            eye(o, -18, 5, 7);
            line(
                o,
                "M27 -126 Q18 -132 9 -126 M-27 -146 Q-18 -151 -10 -146 M27 -142 Q18 -146 10 -142",
            );
            mouth(
                o,
                "M-14 -102 Q2 -98 18 -104 Q14 -84 2 -84 Q-10 -86 -14 -102z",
            );
        }
        Face::Cry => {
            line(
                o,
                "M-28 -124 Q-18 -132 -9 -124 M28 -124 Q18 -132 9 -124 M-30 -140 L-11 -148 M30 -140 L11 -148",
            );
            o.push_str(r##"<path d="M-24 -120 Q-32 -96 -26 -82 H-14 Q-10 -100 -14 -120z M24 -120 Q32 -96 26 -82 H14 Q10 -100 14 -120z" fill="#7cc8f2" stroke-width="2.5"/>"##);
            mouth(o, "M-9 -84 Q0 -102 9 -84 Q0 -78 -9 -84z");
        }
        Face::Laugh => {
            line(
                o,
                "M-28 -134 L-12 -127 L-28 -120 M28 -134 L12 -127 L28 -120 M-28 -148 Q-18 -154 -9 -149 M28 -148 Q18 -154 9 -149",
            );
            mouth(
                o,
                "M-23 -106 Q0 -100 23 -106 Q20 -76 0 -76 Q-20 -76 -23 -106z",
            );
            o.push_str(r##"<path d="M-20 -104 Q0 -99 20 -104 L18 -98 Q0 -93 -18 -98z" fill="#ffffff" stroke="none"/>"##);
        }
        Face::Sleepy => {
            line(
                o,
                "M-27 -126 Q-18 -120 -9 -126 M27 -126 Q18 -120 9 -126 M-27 -142 Q-18 -145 -10 -142 M27 -142 Q18 -145 10 -142",
            );
            mouth(
                o,
                "M0 -98 Q7 -98 7 -91 Q7 -84 0 -84 Q-7 -84 -7 -91 Q-7 -98 0 -98z",
            );
        }
        Face::Love => {
            for x in [-18, 18] {
                let _ = write!(
                    o,
                    r##"<path transform="translate({x} -128)" d="M0 11 Q-14 1 -12 -6 Q-8 -13 0 -5 Q8 -13 12 -6 Q14 1 0 11z" fill="#e5322d" stroke-width="3"/>"##
                );
            }
            line(o, "M-28 -150 Q-18 -155 -9 -150 M28 -150 Q18 -155 9 -150");
            mouth(
                o,
                "M-15 -102 Q0 -98 15 -102 Q11 -84 0 -84 Q-11 -84 -15 -102z",
            );
        }
        Face::Aside => {
            let _ = write!(
                o,
                r##"<ellipse cx="-18" cy="-127" rx="10" ry="8" fill="#ffffff" stroke-width="3"/><circle cx="-12.5" cy="-126" r="4.4" fill="#111111" stroke="none"/><ellipse cx="18" cy="-127" rx="10" ry="8" fill="#ffffff" stroke-width="3"/><circle cx="23.5" cy="-126" r="4.4" fill="#111111" stroke="none"/>"##
            );
            line(
                o,
                "M-29 -133 H-7 M29 -133 H7 M-28 -145 L-9 -143 M28 -148 L9 -144 M-9 -91 L11 -92",
            );
        }
        Face::Blank => {
            let _ = write!(
                o,
                r##"<circle cx="-18" cy="-127" r="10" fill="#ffffff" stroke-width="3"/><circle cx="-18" cy="-127" r="2.2" fill="#111111" stroke="none"/><circle cx="18" cy="-127" r="10" fill="#ffffff" stroke-width="3"/><circle cx="18" cy="-127" r="2.2" fill="#111111" stroke="none"/>"##
            );
            line(o, "M-9 -90 L9 -90");
        }
        Face::Cringe => {
            line(
                o,
                "M-28 -122 L-10 -128 M28 -122 L10 -128 M-29 -138 L-11 -145 M29 -138 L11 -145",
            );
            let _ = write!(
                o,
                r##"<path d="M-21 -103 Q0 -96 21 -103 L18 -84 Q0 -80 -18 -84z" fill="#ffffff" stroke-width="4"/>"##
            );
            line(o, "M-19 -93 Q0 -88 19 -93 M-9 -99 L-8 -82 M9 -99 L8 -82");
        }
        Face::Disgust => {
            eye(o, -18, 5, 4);
            eye(o, 18, 5, 4);
            line(
                o,
                "M-28 -134 L-9 -131 M28 -134 L9 -131 M-29 -142 L-9 -138 M28 -152 Q18 -154 9 -144 M-16 -88 Q-6 -100 4 -91 Q10 -87 16 -94",
            );
            let _ = write!(
                o,
                r##"<path d="M-4 -91 Q-2 -76 6 -78 Q12 -81 8 -90z" fill="#e57f8e" stroke-width="3"/>"##
            );
        }
        Face::Pain => {
            eye(o, -18, 5, 7);
            eye(o, 18, 5, 7);
            line(o, "M-30 -140 L-11 -149 M30 -140 L11 -149");
            o.push_str(r##"<path d="M-25 -116 q-7 12 0 16 q7 -4 0 -16z" fill="#7cc8f2" stroke-width="2.5"/><path d="M25 -116 q-7 12 0 16 q7 -4 0 -16z" fill="#7cc8f2" stroke-width="2.5"/>"##);
            mouth(o, "M-17 -98 Q0 -92 17 -98 Q13 -80 0 -80 Q-13 -80 -17 -98z");
            o.push_str(r##"<path d="M-14 -96 Q0 -91 14 -96 L12 -91 Q0 -87 -12 -91z" fill="#ffffff" stroke="none"/>"##);
        }
        Face::Dizzy => {
            line(
                o,
                "M-26 -135 L-11 -121 M-11 -135 L-26 -121 M26 -135 L11 -121 M11 -135 L26 -121 M-16 -90 Q-11 -98 -5 -91 Q0 -85 5 -91 Q11 -98 16 -90",
            );
        }
    }
    if t.nose {
        line(
            o,
            if t.big.is_some() {
                "M0 -111 L-2 -108"
            } else {
                "M-1 -118 Q5 -110 -2 -109"
            },
        );
    }
    if t.sweat {
        o.push_str(
            r##"<path d="M-37 -122 q-9 13 0 17 q9 -4 0 -17z" fill="#9ed8f5" stroke-width="3"/>"##,
        );
    }
}

pub fn cast() -> Vec<(&'static str, CharSpec)> {
    let d = CharSpec::default;
    vec![
        (
            "Heroine",
            CharSpec {
                pose: Pose::Hero,
                face: Face::Smug,
                hair: Hair::Long,
                outfit: Outfit::Cape,
                hair_color: [32, 28, 40],
                top: [40, 104, 190],
                bottom: [200, 40, 48],
                ..d()
            },
        ),
        (
            "Boy",
            CharSpec {
                pose: Pose::Wave,
                face: Face::Happy,
                hair: Hair::Spiky,
                hair_color: [232, 170, 48],
                top: [44, 160, 110],
                ..d()
            },
        ),
        (
            "Detective",
            CharSpec {
                pose: Pose::Think,
                face: Face::Calm,
                outfit: Outfit::Coat,
                top: [196, 158, 106],
                bottom: [70, 62, 58],
                glasses: true,
                skin: SKINS[1],
                ..d()
            },
        ),
        (
            "Scientist",
            CharSpec {
                pose: Pose::Point,
                face: Face::Happy,
                hair: Hair::Bun,
                outfit: Outfit::Coat,
                top: [240, 244, 248],
                bottom: [60, 60, 80],
                glasses: true,
                skin: SKINS[3],
                hair_color: [30, 22, 22],
                ..d()
            },
        ),
        (
            "Villain",
            CharSpec {
                pose: Pose::Shock,
                face: Face::Angry,
                hair: Hair::Bald,
                outfit: Outfit::Cape,
                top: [96, 44, 130],
                bottom: [40, 30, 52],
                beard: true,
                hair_color: [28, 24, 30],
                ..d()
            },
        ),
        (
            "Runner",
            CharSpec {
                pose: Pose::Run,
                face: Face::Scared,
                hair: Hair::Bob,
                top: [240, 128, 40],
                hair_color: [140, 48, 36],
                skin: SKINS[2],
                ..d()
            },
        ),
        (
            "Girl in a dress",
            CharSpec {
                face: Face::Surprised,
                hair: Hair::Curly,
                outfit: Outfit::Dress,
                top: [228, 88, 140],
                skin: SKINS[4],
                hair_color: [36, 24, 22],
                ..d()
            },
        ),
        (
            "Alien",
            CharSpec {
                pose: Pose::Wave,
                face: Face::Surprised,
                hair: Hair::Bald,
                top: [120, 130, 150],
                bottom: [84, 92, 112],
                skin: SKINS[5],
                ..d()
            },
        ),
        (
            "Boxer",
            CharSpec {
                pose: Pose::Punch,
                face: Face::Angry,
                hair: Hair::Cap,
                hair_color: [190, 44, 44],
                top: [250, 206, 66],
                skin: SKINS[1],
                ..d()
            },
        ),
        (
            "Boss",
            CharSpec {
                pose: Pose::Crossed,
                face: Face::Angry,
                hair: Hair::Side,
                outfit: Outfit::Suit,
                top: [62, 70, 92],
                bottom: [44, 50, 68],
                hair_color: [120, 120, 126],
                ..d()
            },
        ),
        (
            "Teenager",
            CharSpec {
                pose: Pose::Phone,
                face: Face::Laugh,
                hair: Hair::Ponytail,
                outfit: Outfit::Hoodie,
                top: [132, 96, 206],
                bottom: [44, 52, 86],
                hair_color: [196, 92, 40],
                ..d()
            },
        ),
        (
            "Punk",
            CharSpec {
                pose: Pose::Shrug,
                face: Face::Smug,
                hair: Hair::Mohawk,
                outfit: Outfit::Stripes,
                top: [226, 226, 232],
                bottom: [36, 36, 44],
                hair_color: [230, 60, 130],
                skin: SKINS[1],
                ..d()
            },
        ),
        (
            "Fan",
            CharSpec {
                pose: Pose::Jump,
                face: Face::Laugh,
                hair: Hair::Curly,
                outfit: Outfit::Stripes,
                top: [230, 70, 60],
                bottom: [40, 80, 150],
                hair_color: [44, 30, 26],
                skin: SKINS[3],
                ..d()
            },
        ),
    ]
}

// -------------------------------------------- backgrounds and stickers

pub struct Elem {
    pub id: String,
    pub name: &'static str,
    pub cat: &'static str,
    pub tags: &'static str,
    pub svg: String,
    pub w: f32,
    pub h: f32,
}

/// Whether the picture shows an animal that can speak.
pub fn talks(name: &str) -> bool {
    static NAMES: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            catalogue()
                .iter()
                .filter(|e| {
                    e.cat == "Animals"
                        || e.cat == STAMPS && crate::drawings::ALIVE.contains(&e.tags)
                })
                .map(|e| e.name)
                .collect()
        })
        .contains(name)
}

/// Searches the English text and its Polish version.
pub fn found(query: &str, text: &str) -> bool {
    similar(query, text) || crate::i18n::polish(text).is_some_and(|p| similar(query, p))
}

/// A search that copes with word endings: "doggy" finds "dog".
fn similar(query: &str, text: &str) -> bool {
    let (q, text) = (crate::i18n::plain(query.trim()), crate::i18n::plain(text));
    // A short word inside another one is a coincidence.
    text.match_indices(&q)
        .any(|(i, _)| q.chars().count() > 3 || !text[..i].ends_with(char::is_alphanumeric))
        || q.split_whitespace().all(|q| {
            text.split_whitespace().any(|w| {
                let same = w.chars().zip(q.chars()).take_while(|(a, b)| a == b).count();
                let short = w.chars().count().min(q.chars().count());
                let long = w.chars().count().max(q.chars().count());
                same >= 3 && (same == short || same + 1 >= long || (same >= 4 && same + 1 >= short))
            })
        })
}

pub const CATS: [&str; 8] = [
    "Backgrounds",
    "Animals",
    STAMPS,
    "Effects",
    "Emotions",
    "Props",
    "Diagrams",
    "Paper",
];
/// The line drawings of the stamps. Their group stands in the tags.
pub const STAMPS: &str = "Stamps";

/// The category of upright backgrounds. They are not listed; tall panels get them by themselves.
pub const TALL: &str = "Tall";

/// The upright drawing of a background, when the room is tall and there is one.
pub fn upright(e: &'static Elem, room: [f32; 2]) -> &'static Elem {
    let id = format!("{}-tall", e.id);
    catalogue()
        .iter()
        .find(|t| t.id == id)
        .filter(|_| room[0] < room[1] * 0.85)
        .unwrap_or(e)
}

pub fn catalogue() -> &'static [Elem] {
    static C: OnceLock<Vec<Elem>> = OnceLock::new();
    C.get_or_init(build)
}

fn build() -> Vec<Elem> {
    let mut v = vec![];
    let mut add = |id: &str, name, cat, tags, w: f32, h: f32, body: String| {
        let body = if cat == "Backgrounds" || cat == TALL {
            backdrop(&body)
        } else {
            body
        };
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>"##
        );
        v.push(Elem {
            id: id.into(),
            name,
            cat,
            tags,
            svg,
            w,
            h,
        });
    };
    let ink = |body: String, w: f32| {
        format!(
            r##"<g stroke="#111111" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round">{body}</g>"##
        )
    };

    // --- backgrounds 600 x 400
    let bg = |s: String| s;
    add(
        "bg-day",
        "City by day",
        "Backgrounds",
        "city street buildings day town",
        600.0,
        400.0,
        bg(city([150, 212, 240], [250, 236, 190], false)),
    );
    add(
        "bg-night",
        "City at night",
        "Backgrounds",
        "city night moon buildings town",
        600.0,
        400.0,
        bg(city([24, 28, 66], [70, 52, 110], true)),
    );
    let woods = forest();
    add(
        "bg-forest",
        "Forest",
        "Backgrounds",
        "forest trees woods nature green",
        600.0,
        400.0,
        woods.clone(),
    );
    let room = ink(r##"<path d="M-5 -5H605V300H-5z" fill="#f3d9a4"/><path d="M-5 300H605V405H-5z" fill="#b57b4a"/><path d="M-5 300H605" /><rect x="60" y="50" width="170" height="140" fill="#a9dcf2"/><path d="M145 50V190M60 120H230"/><path d="M40 40H250M52 44Q60 130 44 204H80Q92 120 84 44zM238 44Q230 130 246 204H210Q198 120 206 44z" fill="#d8584c"/><rect x="330" y="60" width="110" height="80" fill="#ffffff"/><path d="M340 130L375 90L395 112L410 98L432 130z" fill="#7bb661"/><path d="M290 220Q290 190 320 190H520Q550 190 550 220V274H290z" fill="#4f86a8"/><path d="M270 235Q290 225 296 245V270H544V245Q550 225 570 235V320H270z" fill="#5f9bc0"/><path d="M296 270H544M420 270V310"/><path d="M285 320V340M555 320V340"/><path d="M90 340H230L250 380H70z" fill="#d9a066"/>"##.into(), 4.0);
    add(
        "bg-room",
        "Room",
        "Backgrounds",
        "room home interior window sofa",
        600.0,
        400.0,
        room.clone(),
    );
    let stars = space();
    add(
        "bg-space",
        "Space",
        "Backgrounds",
        "space stars planet",
        600.0,
        400.0,
        stars.clone(),
    );
    let sea = ink(r##"<path d="M-5 -5H605V230H-5z" fill="#9fdcf0" stroke="none"/><circle cx="470" cy="80" r="42" fill="#ffd84d"/><path d="M80 90q10-30 40-20q14-26 44-8q34-4 30 28z" fill="#ffffff"/><path d="M270 60q8-20 30-12q14-18 34-4q22 0 20 16z" fill="#ffffff"/><path d="M-5 230H605V345H-5z" fill="#2f8fc0"/><path d="M40 260q20-12 40 0t40 0M220 280q20-12 40 0t40 0M430 258q20-12 40 0t40 0" fill="none" stroke="#ffffff"/><path d="M-5 335Q150 290 320 325T605 310V405H-5z" fill="#f2d58c"/><path d="M500 325Q490 250 520 190" fill="none" stroke-width="16"/><path d="M500 325Q490 250 520 190" fill="none" stroke="#a56a3a" stroke-width="9"/><path d="M520 190Q470 160 440 200Q480 184 520 190Q560 150 596 186Q560 180 520 190Q530 140 580 132Q540 154 520 190Q490 146 456 146Q500 160 520 190z" fill="#3f9e53"/>"##.into(), 4.0);
    add(
        "bg-sea",
        "Sea",
        "Backgrounds",
        "sea beach water island sun",
        600.0,
        400.0,
        sea.clone(),
    );
    add("bg-school", "Classroom", "Backgrounds", "school classroom blackboard", 600.0, 400.0, ink(r##"<path d="M-5 -5H605V290H-5z" fill="#dbe8d2"/><path d="M-5 290H605V405H-5z" fill="#c79a66"/><rect x="110" y="50" width="380" height="170" fill="#2f6b4f"/><path d="M110 220H490V232H110z" fill="#a8703e"/><path d="M150 100Q190 80 230 104M150 140H300M150 170H260M360 90L430 90L395 150z" fill="none" stroke="#f4f7ee"/><path d="M60 330H220V346H60zM75 346V395M205 346V395M380 330H540V346H380zM395 346V395M525 346V395" fill="#e2b878"/>"##.into(), 4.0));
    add("bg-board", "Blackboard", "Backgrounds", "school classroom blackboard board empty lesson", 600.0, 400.0, ink(r##"<path d="M-5 -5H605V312H-5z" fill="#dbe8d2"/><path d="M-5 312H605V405H-5z" fill="#c79a66"/><rect x="96" y="30" width="480" height="210" fill="#2f6b4f"/><path d="M96 240H576V252H96z" fill="#a8703e"/><path d="M470 234h26v6h-26zM506 234h14v6h-14z" fill="#f4f7ee"/>"##.into(), 4.0));
    add("bg-lab", "Laboratory", "Backgrounds", "laboratory science lab computer", 600.0, 400.0, ink(r##"<path d="M-5 -5H605V300H-5z" fill="#c9d6e2"/><path d="M-5 300H605V405H-5z" fill="#7d8da0"/><rect x="40" y="50" width="220" height="140" fill="#20303f"/><path d="M60 140L90 100L115 150L145 80L175 130L205 110L240 120" fill="none" stroke="#5ff0b0"/><rect x="330" y="40" width="230" height="16" fill="#8b9bb0"/><path d="M350 40V10H370V40M400 40V0H424V40" fill="#7cd6a4"/><path d="M20 270H580V290H20z" fill="#eef3f8"/><path d="M40 290V395M560 290V395"/><path d="M360 270L385 205V165H405V205L430 270z" fill="#a6f08c"/><path d="M380 165H410"/><path d="M460 270V200H490V270z" fill="#f08cc0"/><path d="M120 270V230H190V270z" fill="#f0c860"/>"##.into(), 4.0));

    let peaks = ink(r##"<path d="M-5 -5H605V405H-5z" fill="#bfe3f5"/><circle cx="110" cy="84" r="36" fill="#fff0b0"/><path d="M-5 290L90 170L160 230L280 70L400 220L470 150L605 290V405H-5z" fill="#8fa3bd"/><path d="M280 70L236 129L262 122L282 142L304 120L334 137z" fill="#ffffff"/><path d="M470 150L440 180L466 176L480 190L500 180z" fill="#ffffff"/><path d="M-5 300Q120 250 260 300T605 280V405H-5z" fill="#6faa62"/><path d="M-5 350Q160 310 330 352T605 336V405H-5z" fill="#4f8a4c"/><path d="M196 70q8-22 32-16q16-20 40-4q26-4 24 20z" fill="#ffffff"/><path d="M330 104q10-28 40-20q18-26 50-6q34-4 30 26z" fill="#ffffff"/><path d="M70 330L92 270L114 330zM500 326L526 254L552 326zM452 338L472 286L492 338z" fill="#2f6b45"/>"##.into(), 4.0);
    add(
        "bg-mountain",
        "Mountains",
        "Backgrounds",
        "mountains peak snow nature",
        600.0,
        400.0,
        peaks.clone(),
    );
    let dusk = ink(r##"<circle cx="300" cy="260" r="74" fill="#ffe27a"/><path d="M-5 290H605V405H-5z" fill="#5a3a6e"/><path d="M230 312H370M250 336H350M270 360H330" stroke="#ffcf6a" stroke-width="8"/><path d="M-5 292Q60 238 140 268Q200 288 262 292H-5zM400 292Q470 240 605 286V292z" fill="#33224a"/>"##.into(), 4.0);
    add(
        "bg-sunset",
        "Sunset",
        "Backgrounds",
        "sunset sun evening romantic",
        600.0,
        400.0,
        sky([92, 54, 120], [255, 176, 88], 300.0) + &dusk,
    );
    let storm = ink(
        format!(
            r##"<path d="M-5 300Q160 260 330 292T605 280V405H-5z" fill="#6c9a62"/><path d="M-5 350Q180 318 360 350T605 340V405H-5z" fill="#4f7d4c"/><path d="M40 120Q0 116 8 82Q18 54 52 60Q66 20 112 28Q150 8 176 46Q220 40 220 82Q222 118 180 120z" fill="#dfe5ec"/><path d="M250 104Q214 102 220 72Q230 48 260 54Q276 14 326 24Q372 4 394 44Q440 40 440 74Q440 104 400 104z" fill="#c3ccd6"/><path d="M430 140Q396 138 402 108Q412 84 442 90Q456 52 504 60Q548 40 570 78Q606 76 606 110Q606 140 572 140z" fill="#dfe5ec"/><path d="{}" fill="none" stroke="#e6f3fb"/><path d="M150 372q30-12 60 0q-30 10-60 0M400 380q34-12 68 0q-34 10-68 0" fill="#9cc9e6"/>"##,
            (0..46u32)
                .map(|i| format!(
                    "M{:.0} {:.0}l-7 22",
                    20.0 + noise(i, 1) * 580.0,
                    140.0 + noise(i, 2) * 200.0
                ))
                .collect::<String>()
        ),
        4.0,
    );
    add(
        "bg-rain",
        "Rain",
        "Backgrounds",
        "rain clouds storm weather meadow water",
        600.0,
        400.0,
        sky([112, 128, 150], [186, 200, 210], 330.0) + &storm,
    );
    let castle = ink(r##"<path d="M-5 -5H605V405H-5z" fill="#cfe6f2"/><path d="M-5 320Q200 270 605 320V405H-5z" fill="#77ad5c"/><path d="M150 330V170H170V186H190V170H210V186H230V170H370V186H390V170H410V186H430V170H450V330z" fill="#b9b4ac"/><path d="M110 340V110H190V340zM410 340V110H490V340z" fill="#cdc8bf"/><path d="M98 112L150 30L202 112zM398 112L450 30L502 112z" fill="#c4473e"/><path d="M250 170V90H350V170z" fill="#cdc8bf"/><path d="M238 92L300 14L362 92z" fill="#c4473e"/><path d="M262 340V270Q300 220 338 270V340z" fill="#6b4630"/><path d="M300 246V340M262 300H338" fill="none"/><path d="M140 160V190H160V160Q150 146 140 160zM440 160V190H460V160Q450 146 440 160zM290 116V146H310V116Q300 102 290 116z" fill="#3a3640"/><path d="M262 340L230 405H370L338 340z" fill="#d9bf8c"/>"##.into(), 4.0);
    add(
        "bg-castle",
        "Castle",
        "Backgrounds",
        "castle medieval fairy tale knight",
        600.0,
        400.0,
        castle.clone(),
    );
    add("bg-corridor", "Corridor", "Backgrounds", "corridor hospital mystery perspective", 600.0, 400.0, ink(r##"<path d="M-5 -5H605V405H-5z" fill="#9fb3b8"/><path d="M-5 -5L220 130H380L605 -5z" fill="#d6dfe0"/><path d="M-5 405L220 280H380L605 405z" fill="#75868c"/><path d="M-5 -5L220 130V280L-5 405z" fill="#b8c9cc"/><path d="M605 -5L380 130V280L605 405z" fill="#a8babe"/><path d="M220 130H380V280H220z" fill="#5c6c74"/><path d="M270 170H330V280H270z" fill="#33414a"/><path d="M60 110L130 142V330L60 368zM168 160L198 172V292L168 308z" fill="#6f4d3a"/><path d="M540 110L470 142V330L540 368zM432 160L402 172V292L432 308z" fill="#6f4d3a"/><path d="M230 20H370L352 48H248zM262 80H338L330 96H270z" fill="#fffbe0"/>"##.into(), 4.0));
    add("bg-office", "Office", "Backgrounds", "office work company computer", 600.0, 400.0, ink(r##"<path d="M-5 -5H605V300H-5z" fill="#e6e2d8"/><path d="M-5 300H605V405H-5z" fill="#8f98a6"/><path d="M40 40H330V210H40z" fill="#a9dcf2"/><path d="M70 210V130H110V210M130 210V90H176V210M200 210V150H240V210M262 210V110H304V210" fill="#7f9bb5"/><path d="M185 40V210M40 125H330" fill="none"/><path d="M400 60H560V250H400z" fill="#a8703e"/><path d="M400 124H560M400 186H560" /><path d="M412 70H426V124H412zM430 76H446V124H430zM450 66H462V124H450zM420 140H440V186H420zM444 134H456V186H444zM500 200H516V250H500zM520 206H540V250H520z" fill="#d8584c"/><path d="M60 280H380V300H60zM80 300V395M360 300V395" fill="#c98d58"/><path d="M160 196H270V260H160zM205 260H225V280H205z" fill="#2b2b33"/><path d="M170 206H260V250H170z" fill="#7cc8f2"/>"##.into(), 4.0));
    add(
        "bg-action",
        "Action rays",
        "Backgrounds",
        "action rays energy power background",
        600.0,
        400.0,
        format!(
            r##"<rect x="-2" y="-2" width="604" height="404" fill="#ffcf2e"/>{}"##,
            (0..18)
                .map(|i| {
                    let a = i as f32 / 18.0 * std::f32::consts::TAU;
                    let p = |a: f32| {
                        format!(
                            "{:.0} {:.0}",
                            300.0 + a.cos() * 480.0,
                            200.0 + a.sin() * 480.0
                        )
                    };
                    format!(
                        r##"<path d="M300 200L{}L{}z" fill="#ff8a1f"/>"##,
                        p(a),
                        p(a + 0.175)
                    )
                })
                .collect::<String>()
        ),
    );
    let down = |dx: i32, body: &str| {
        format!(
            r##"<g transform="translate({dx} 240)">{}</g>"##,
            body.replace("M-5 -5H605", "M-5 -260H605")
        )
    };
    let flat = |c: &str| format!(r##"<rect x="-2" y="-2" width="404" height="644" fill="{c}"/>"##);
    add("bg-day-tall", "City by day", TALL, "city street buildings day town", 400.0, 640.0, sky([150, 212, 240], [250, 236, 190], 570.0) + &ink(r##"<path d="M40 150q8-24 34-17q17-22 43-4q28-4 26 21z" fill="#ffffff"/><path d="M230 84q10-28 40-20q18-26 50-6q34-4 30 26z" fill="#ffffff"/>"##.into(), 4.0) + &down(-100, &houses(false)));
    add(
        "bg-night-tall",
        "City at night",
        TALL,
        "city night moon buildings town",
        400.0,
        640.0,
        sky([24, 28, 66], [70, 52, 110], 570.0)
            + &(0..50)
                .map(|i| {
                    format!(
                        r##"<circle cx="{:.0}" cy="{:.0}" r="{:.1}" fill="#ffffff"/>"##,
                        noise(i, 1) * 400.0,
                        noise(i, 2) * 400.0,
                        0.8 + noise(i, 3) * 1.6
                    )
                })
                .collect::<String>()
            + &ink(
                r##"<circle cx="300" cy="110" r="44" fill="#fff3c0"/>"##.into(),
                4.0,
            )
            + &down(-100, &houses(true)),
    );
    add(
        "bg-forest-tall",
        "Forest",
        TALL,
        "forest trees woods nature green",
        400.0,
        640.0,
        flat("#bfe8d8")
            + &ink(
                r##"<path d="M40 150q8-24 34-17q17-22 43-4q28-4 26 21z" fill="#ffffff"/>"##.into(),
                4.0,
            )
            + &down(-100, &woods),
    );
    add("bg-room-tall", "Room", TALL, "room home interior window sofa", 400.0, 640.0, flat("#f3d9a4") + &down(-190, &room) + &ink(r##"<path d="M200 -5V90" fill="none"/><path d="M160 130Q164 90 200 88Q236 90 240 130z" fill="#d8584c"/><path d="M186 130Q200 150 214 130z" fill="#fff3c0"/><path d="M36 196H150V206H36z" fill="#a8703e"/><path d="M48 160H60V196H48zM62 152H76V196H62zM78 166H88V196H78z" fill="#5f9bc0"/><path d="M112 196Q106 176 122 174Q140 176 134 196z" fill="#7bb661"/>"##.into(), 4.0));
    add(
        "bg-space-tall",
        "Space",
        TALL,
        "space stars planet",
        400.0,
        640.0,
        flat("#141433")
            + &down(-150, &stars).replace("translate(-150 240)", "translate(-150 150)")
            + &(0..60)
                .map(|i| {
                    format!(
                        r##"<circle cx="{:.0}" cy="{:.0}" r="{:.1}" fill="#ffffff"/>"##,
                        noise(i, 5) * 400.0,
                        if i % 2 == 0 {
                            noise(i, 6) * 150.0
                        } else {
                            550.0 + noise(i, 6) * 90.0
                        },
                        0.6 + noise(i, 7) * 1.6
                    )
                })
                .collect::<String>(),
    );
    add("bg-sea-tall", "Sea", TALL, "sea beach water island sun", 400.0, 640.0, flat("#9fdcf0") + &ink(r##"<path d="M40 150q8-24 34-17q17-22 43-4q28-4 26 21z" fill="#ffffff"/><path d="M230 84q10-28 40-20q18-26 50-6q34-4 30 26z" fill="#ffffff"/>"##.into(), 4.0) + &down(-200, &sea));
    add(
        "bg-mountain-tall",
        "Mountains",
        TALL,
        "mountains peak snow nature",
        400.0,
        640.0,
        flat("#bfe3f5")
            + &ink(
                r##"<path d="M60 170q8-24 34-17q17-22 43-4q28-4 26 21z" fill="#ffffff"/>"##.into(),
                4.0,
            )
            + &down(-90, &peaks),
    );
    add("bg-castle-tall", "Castle", TALL, "castle medieval fairy tale knight", 400.0, 640.0, flat("#cfe6f2") + &ink(r##"<path d="M40 150q8-24 34-17q17-22 43-4q28-4 26 21z" fill="#ffffff"/><path d="M230 84q10-28 40-20q18-26 50-6q34-4 30 26z" fill="#ffffff"/>"##.into(), 4.0) + &down(-100, &castle));
    add(
        "bg-sunset-tall",
        "Sunset",
        TALL,
        "sunset sun evening romantic",
        400.0,
        640.0,
        sky([92, 54, 120], [255, 176, 88], 540.0) + &down(-100, &dusk),
    );
    add(
        "bg-rain-tall",
        "Rain",
        TALL,
        "rain clouds storm weather meadow water",
        400.0,
        640.0,
        sky([112, 128, 150], [186, 200, 210], 570.0)
            + &down(-100, &storm)
            + &ink(
                format!(
                    r##"<path d="M20 130Q-14 126 -6 92Q6 64 40 70Q54 30 100 38Q138 18 164 56Q208 50 208 92Q210 128 168 130z" fill="#dfe5ec"/><path d="M230 170Q194 168 200 138Q210 114 240 120Q256 80 306 90Q352 70 374 110Q420 106 420 140Q420 170 380 170z" fill="#c3ccd6"/><path d="{}" fill="none" stroke="#e6f3fb"/>"##,
                    (0..30u32)
                        .map(|i| format!(
                            "M{:.0} {:.0}l-7 22",
                            20.0 + noise(i, 1) * 370.0,
                            190.0 + noise(i, 2) * 170.0
                        ))
                        .collect::<String>()
                ),
                4.0,
            ),
    );

    // --- effects
    add(
        "fx-burst",
        "Explosion",
        "Effects",
        "explosion boom burst blast",
        300.0,
        300.0,
        ink(
            format!(
                r##"<path d="{}" fill="#ff7a1a"/><path d="{}" fill="#ffd400"/><path d="{}" fill="#fff6c8"/>"##,
                star(150.0, 150.0, 144.0, 92.0, 16, 4),
                star(150.0, 150.0, 104.0, 66.0, 14, 8),
                star(150.0, 150.0, 60.0, 34.0, 12, 2)
            ),
            5.0,
        ),
    );
    add(
        "fx-pow",
        "Impact star",
        "Effects",
        "hit pow bam star impact",
        300.0,
        220.0,
        ink(
            format!(
                r##"<g transform="scale(1 0.733)"><path d="{}" fill="#e5322d"/><path d="{}" fill="#ffffff"/></g>"##,
                star(150.0, 150.0, 146.0, 88.0, 13, 21),
                star(150.0, 150.0, 118.0, 70.0, 13, 21)
            ),
            5.0,
        ),
    );
    add("fx-smoke", "Smoke", "Effects", "smoke cloud dust puff", 260.0, 180.0, ink(r##"<path d="M50 150Q8 150 16 112Q0 78 40 72Q46 30 90 40Q120 6 156 34Q206 22 210 70Q254 80 240 120Q240 154 196 150Q160 176 126 154Q84 174 50 150z" fill="#f2f2f2"/><path d="M60 104q14-22 34-6M120 80q18-20 36 0M160 122q16-18 32-2" fill="none"/>"##.into(), 5.0));
    add(
        "fx-speed",
        "Speed lines",
        "Effects",
        "speed motion fast lines",
        300.0,
        160.0,
        (0..18)
            .map(|i| {
                let y = 6.0 + i as f32 * 8.6;
                let x = noise(i, 3) * 110.0;
                let t = 1.5 + noise(i, 5) * 4.0;
                format!(
                    r##"<path d="M{x:.1} {y:.1}L300 {:.1}V{:.1}z" fill="#111111"/>"##,
                    y - t / 2.0,
                    y + t / 2.0
                )
            })
            .collect(),
    );
    add(
        "fx-focus",
        "Focus lines",
        "Effects",
        "focus manga attention",
        400.0,
        400.0,
        (0..84)
            .map(|i| {
                let a = i as f32 / 84.0 * std::f32::consts::TAU + noise(i, 1) * 0.05;
                let r = 110.0 + noise(i, 2) * 50.0;
                let w = 0.008 + noise(i, 7) * 0.02;
                let p = |a: f32, r: f32| {
                    format!("{:.1} {:.1}", 200.0 + a.cos() * r, 200.0 + a.sin() * r)
                };
                format!(
                    r##"<path d="M{}L{}L{}z" fill="#111111"/>"##,
                    p(a, r),
                    p(a - w, 290.0),
                    p(a + w, 290.0)
                )
            })
            .collect(),
    );
    add(
        "fx-bolt",
        "Lightning",
        "Effects",
        "lightning bolt thunder electricity energy",
        140.0,
        240.0,
        ink(
            r##"<path d="M84 6L16 130H62L40 234L126 92H78L118 6z" fill="#ffd400"/>"##.into(),
            6.0,
        ),
    );
    add("fx-fire", "Flame", "Effects", "fire flame", 160.0, 220.0, ink(r##"<path d="M80 212Q10 206 14 136Q18 96 48 72Q46 100 62 108Q56 50 98 8Q94 50 122 78Q152 108 146 146Q138 208 80 212z" fill="#ff6a1a"/><path d="M80 210Q42 204 46 160Q50 136 74 118Q76 144 90 140Q96 128 92 116Q118 142 114 168Q108 206 80 210z" fill="#ffd400"/>"##.into(), 5.0));
    add("fx-splash", "Splash", "Effects", "water splash drop", 240.0, 180.0, ink(r##"<path d="M20 160Q40 130 30 90Q60 110 66 130Q70 80 60 40Q100 70 110 118Q116 60 150 20Q150 76 158 120Q180 90 214 80Q196 120 220 160Q120 186 20 160z" fill="#6cc6f0"/><circle cx="36" cy="60" r="9" fill="#6cc6f0"/><circle cx="196" cy="42" r="11" fill="#6cc6f0"/><circle cx="104" cy="28" r="7" fill="#6cc6f0"/>"##.into(), 5.0));
    add("fx-crack", "Crack", "Effects", "crack hole glass broken", 240.0, 240.0, ink(r##"<path d="M120 120L104 60L118 6M120 120L176 78L190 24M120 120L190 124L236 108M120 120L172 176L176 232M120 120L98 180L64 226M120 120L56 142L6 134M120 120L62 82L24 40M110 82L146 101L158 121L146 148L111 144L88 131L91 101z" fill="none"/>"##.into(), 5.0));

    // --- emotions
    add("em-heart", "Heart", "Emotions", "heart love", 160.0, 150.0, ink(r##"<path d="M80 142Q8 92 10 48Q14 10 48 10Q70 10 80 34Q90 10 112 10Q146 10 150 48Q152 92 80 142z" fill="#ec3b52"/><path d="M34 50Q34 32 50 30" fill="none" stroke="#ffffff" stroke-width="8"/>"##.into(), 6.0));
    add("em-vein", "Anger vein", "Emotions", "anger angry anime vein", 120.0, 120.0, ink(r##"<path d="M46 10Q50 46 10 46M74 10Q70 46 110 46M46 110Q50 74 10 74M74 110Q70 74 110 74" fill="none" stroke="#d9202c" stroke-width="13"/>"##.into(), 6.0));
    add("em-sweat", "Sweat drop", "Emotions", "sweat drop stress nerves", 90.0, 140.0, ink(r##"<path d="M52 8Q10 74 14 98Q18 132 46 132Q76 130 78 98Q78 70 52 8z" fill="#8fd3f5"/><path d="M30 96Q32 114 46 116" fill="none" stroke="#ffffff"/>"##.into(), 5.0));
    add("em-excl", "Exclamation mark", "Emotions", "exclamation mark alert !", 90.0, 200.0, ink(r##"<path d="M20 10H76L62 130H34z" fill="#e5322d"/><circle cx="48" cy="166" r="22" fill="#e5322d"/>"##.into(), 6.0));
    add("em-quest", "Question mark", "Emotions", "question mark puzzled ?", 130.0, 200.0, ink(r##"<path d="M12 62Q10 10 66 10Q122 12 120 60Q118 90 86 104Q80 110 80 130H46Q44 96 62 84Q84 74 82 58Q78 42 64 42Q48 44 46 64z" fill="#3c8ee0"/><circle cx="63" cy="166" r="21" fill="#3c8ee0"/>"##.into(), 6.0));
    add("em-bulb", "Idea", "Emotions", "idea light bulb", 170.0, 200.0, ink(r##"<path d="M58 134Q30 112 30 80Q34 32 85 30Q136 32 140 80Q140 112 112 134V150H58z" fill="#ffe45c"/><path d="M60 150H110V176H60zM70 176H100V188H70z" fill="#aab4bf"/><path d="M68 90L78 104L86 88L94 104L102 90M85 4V14M18 26L28 34M152 26L142 34M4 82H14M156 82H166" fill="none"/>"##.into(), 5.0));
    add("em-zzz", "Sleep", "Emotions", "sleep sleeping zzz", 180.0, 160.0, ink(r##"<path d="M10 100H70V114L36 146H72V156H8V144L42 110H10zM76 56H126V68L98 94H128V104H74V92L102 66H76zM126 8H172V18L146 42H174V52H124V42L150 18H126z" fill="#7a8cf0"/>"##.into(), 4.0));
    add("em-notes", "Notes", "Emotions", "music notes singing", 180.0, 150.0, ink(r##"<path d="M44 112V24L120 8V96" fill="none" stroke-width="9"/><path d="M44 44L120 28V8L44 24z" fill="#111111"/><ellipse cx="30" cy="114" rx="18" ry="13" fill="#111111"/><ellipse cx="106" cy="98" rx="18" ry="13" fill="#111111"/><path d="M156 128V70Q160 84 174 88" fill="none" stroke-width="7"/><ellipse cx="146" cy="130" rx="13" ry="10" fill="#111111"/>"##.into(), 4.0));
    add(
        "em-stars",
        "Stars",
        "Emotions",
        "stars pain dizzy",
        200.0,
        90.0,
        ink(
            format!(
                r##"<path d="{}" fill="#ffd400"/><path d="{}" fill="#ffd400"/><path d="{}" fill="#ffd400"/>"##,
                star5(36.0, 52.0, 30.0),
                star5(102.0, 36.0, 32.0),
                star5(166.0, 54.0, 28.0)
            ),
            4.0,
        ),
    );
    add("em-skull", "Skull", "Emotions", "skull death horror", 160.0, 180.0, ink(r##"<path d="M80 10Q10 10 12 80Q12 112 40 122V160Q80 176 120 160V122Q148 112 148 80Q150 10 80 10z" fill="#ffffff"/><circle cx="52" cy="84" r="19" fill="#111111"/><circle cx="108" cy="84" r="19" fill="#111111"/><path d="M80 104L70 122H90z" fill="#111111"/><path d="M64 140V166M80 142V170M96 140V166"/>"##.into(), 5.0));
    add("em-shock", "Shock", "Emotions", "shock surprise", 180.0, 180.0, ink(r##"<path d="M90 60V8M126 74L164 36M54 74L16 36M142 110H176M38 110H4" fill="none" stroke="#e5322d" stroke-width="13"/>"##.into(), 5.0));
    add("em-swirl", "Dizzy", "Emotions", "spiral hypnosis dizzy", 160.0, 160.0, ink(r##"<path d="M80 82Q88 72 96 84Q100 104 78 106Q52 104 54 78Q60 50 92 52Q126 58 124 92Q116 132 74 132Q28 126 26 78Q34 24 90 24Q140 28 148 74" fill="none" stroke="#8246b4" stroke-width="11"/>"##.into(), 5.0));
    add("em-broken", "Broken heart", "Emotions", "broken heart sad breakup", 160.0, 150.0, ink(r##"<path d="M80 142Q8 92 10 48Q14 10 48 10Q70 10 80 34L66 58L90 78L70 104z" fill="#ec3b52"/><path d="M92 146Q150 96 152 50Q148 12 114 12Q98 14 90 34L78 58L102 78L82 106z" fill="#ec3b52"/>"##.into(), 5.0));
    add("em-dots", "Ellipsis", "Emotions", "silence thinking awkward dots", 170.0, 60.0, ink(r##"<circle cx="30" cy="30" r="16" fill="#111111"/><circle cx="85" cy="30" r="16" fill="#111111"/><circle cx="140" cy="30" r="16" fill="#111111"/>"##.into(), 4.0));
    add("em-storm", "Storm cloud", "Emotions", "bad mood storm rain cloud", 200.0, 190.0, ink(r##"<path d="M46 110Q8 108 12 76Q18 50 48 52Q58 14 100 16Q140 18 146 52Q188 48 190 82Q188 110 154 110z" fill="#6b7280"/><path d="M104 112L78 150H100L88 184L128 138H106L118 112z" fill="#ffd400"/><path d="M50 126L42 148M156 126L148 148" fill="none" stroke="#3c8ee0" stroke-width="8"/>"##.into(), 5.0));
    add("fx-shine", "Shine", "Effects", "shine sparkle new clean", 180.0, 180.0, ink(r##"<path d="M80 14Q88 70 146 82Q88 94 80 150Q72 94 14 82Q72 70 80 14z" fill="#fff3a0"/><path d="M146 112Q150 136 174 142Q150 148 146 172Q142 148 118 142Q142 136 146 112z" fill="#fff3a0"/>"##.into(), 5.0));
    add("fx-bang", "Bullet holes", "Effects", "bullet shot hole", 190.0, 130.0, ink(r##"<path d="M50 14L60 34L84 30L72 52L90 68L66 72L60 96L46 76L22 84L30 60L10 46L36 38z" fill="#d7dbe0"/><circle cx="50" cy="56" r="13" fill="#111111"/><path d="M140 50L148 68L170 66L160 84L174 100L152 102L146 122L132 106L112 112L118 92L104 78L126 72z" fill="#d7dbe0"/><circle cx="140" cy="86" r="11" fill="#111111"/>"##.into(), 4.0));
    add("fx-tornado", "Tornado", "Effects", "tornado wind whirl", 180.0, 210.0, ink(r##"<path d="M10 30Q90 4 170 30Q160 56 146 66Q152 84 128 100Q134 120 110 134Q112 158 92 200Q86 170 70 138Q48 124 56 102Q28 88 36 68Q14 54 10 30z" fill="#c3ccd6"/><path d="M12 32Q90 58 168 32M38 70Q90 88 144 68M58 104Q92 118 126 102M72 138Q92 146 108 136" fill="none"/>"##.into(), 5.0));
    add("pr-bomb", "Bomb", "Props", "bomb explosion fuse", 160.0, 180.0, ink(r##"<circle cx="74" cy="110" r="62" fill="#2b2b33"/><path d="M92 36L122 52L112 74L78 56z" fill="#4a4a55"/><path d="M108 44Q120 18 142 26" fill="none" stroke="#8a5a32" stroke-width="8"/><path d="M142 4L147 18L158 24L147 31L142 46L136 31L124 26L136 18z" fill="#ffd400" stroke-width="3"/><path d="M34 104Q38 76 60 70" fill="none" stroke="#ffffff" stroke-width="8"/>"##.into(), 5.0));
    add("pr-magnifier", "Magnifying glass", "Props", "magnifying glass detective search", 170.0, 170.0, ink(r##"<path d="M104 118L118 104L162 148L148 162z" fill="#8a5a32"/><circle cx="68" cy="68" r="56" fill="#c9ecf8"/><circle cx="68" cy="68" r="56" fill="none" stroke-width="13"/><path d="M38 62Q42 40 62 36" fill="none" stroke="#ffffff" stroke-width="8"/>"##.into(), 5.0));
    add("pr-key", "Key", "Props", "key lock secret", 200.0, 90.0, ink(r##"<path d="M80 36H190V54H176V78H160V54H146V70H130V54H80z" fill="#ffd400"/><circle cx="46" cy="45" r="38" fill="#ffd400"/><circle cx="40" cy="45" r="14" fill="#ffffff"/>"##.into(), 5.0));
    add("pr-camera", "Camera", "Props", "camera photo photographer", 190.0, 150.0, ink(r##"<path d="M60 34L72 12H118L130 34H172Q184 34 184 46V128Q184 140 172 140H18Q6 140 6 128V46Q6 34 18 34z" fill="#3b4252"/><path d="M6 58H184V74H6z" fill="#e5322d"/><circle cx="95" cy="88" r="40" fill="#d7dbe0"/><circle cx="95" cy="88" r="25" fill="#5fb3e0"/><circle cx="160" cy="48" r="6" fill="#ffd400"/>"##.into(), 5.0));
    add("pr-potion", "Potion", "Props", "potion elixir magic poison", 140.0, 190.0, ink(r##"<path d="M50 24H90V72Q132 92 130 132Q126 182 70 184Q14 182 10 132Q8 92 50 72z" fill="#e4f3f7"/><path d="M14 116Q42 104 70 118Q100 130 127 114Q132 180 70 182Q12 180 14 116z" fill="#9b4fd0"/><path d="M44 6H96V28H44z" fill="#a86a3a"/><circle cx="52" cy="146" r="9" fill="#d3a5f0"/><circle cx="86" cy="156" r="6" fill="#d3a5f0"/>"##.into(), 5.0));
    add("pr-shield", "Shield", "Props", "shield knight defence", 150.0, 180.0, ink(r##"<path d="M75 8Q108 28 142 26Q146 128 75 172Q4 128 8 26Q42 28 75 8z" fill="#2c78dc"/><path d="M64 22Q75 16 86 22V70H140Q138 82 134 92H86V160L75 168L64 160V92H16Q12 82 10 70H64z" fill="#ffd400"/>"##.into(), 5.0));
    add("pr-pizza", "Pizza", "Props", "pizza food slice", 160.0, 170.0, ink(r##"<path d="M10 34Q80 -4 150 34L142 54Q80 22 18 54z" fill="#c98a45"/><path d="M18 54Q80 22 142 54L80 162z" fill="#ffd75e"/><circle cx="66" cy="66" r="13" fill="#d8392f"/><circle cx="102" cy="70" r="12" fill="#d8392f"/><circle cx="80" cy="108" r="12" fill="#d8392f"/>"##.into(), 5.0));
    add("pr-bag", "Bag of money", "Props", "money treasure gold bank bag", 160.0, 180.0, ink(r##"<path d="M56 50Q8 90 10 134Q14 172 80 172Q146 172 150 134Q152 90 104 50z" fill="#c79a5b"/><path d="M50 12Q66 24 80 12Q96 24 112 12L102 50H58z" fill="#c79a5b"/><path d="M52 50H108" fill="none" stroke="#7a4a2c" stroke-width="9"/><circle cx="80" cy="116" r="28" fill="#ffd400"/><path d="M80 100V132M70 108H90M70 124H90" fill="none"/>"##.into(), 5.0));

    // --- props
    add(
        "pr-tree",
        "Tree",
        "Props",
        "tree nature",
        200.0,
        280.0,
        ink(tree(100.0, 270.0, 1.0, "#4faa52"), 5.0),
    );
    add("pr-car", "Car", "Props", "car vehicle", 320.0, 160.0, ink(r##"<path d="M14 118V84Q16 72 40 68L78 62L108 22Q114 14 126 14H206Q218 14 226 24L252 62L292 70Q308 74 308 92V118z" fill="#e2453c"/><path d="M96 62L118 32Q122 28 130 28H156V62zM168 28H200Q208 28 212 34L230 62H168z" fill="#bfe6f5"/><circle cx="80" cy="120" r="28" fill="#2b2b33"/><circle cx="80" cy="120" r="12" fill="#d5dbe2"/><circle cx="240" cy="120" r="28" fill="#2b2b33"/><circle cx="240" cy="120" r="12" fill="#d5dbe2"/><circle cx="294" cy="88" r="7" fill="#ffe45c"/><path d="M176 76H192"/>"##.into(), 5.0));
    add("pr-sword", "Sword", "Props", "sword weapon knight", 80.0, 300.0, ink(r##"<path d="M40 6L56 34V210H24V34z" fill="#dfe7ee"/><path d="M40 30V206" fill="none"/><path d="M4 210H76V228H4z" fill="#d6a02c"/><path d="M30 228H50V274H30z" fill="#7a4a2c"/><circle cx="40" cy="282" r="12" fill="#d6a02c"/>"##.into(), 5.0));
    add("pr-phone", "Phone", "Props", "phone smartphone", 110.0, 200.0, ink(r##"<rect x="8" y="8" width="94" height="184" rx="14" fill="#2b2b33"/><rect x="18" y="26" width="74" height="142" fill="#a9dcf2"/><circle cx="55" cy="180" r="5" fill="#ffffff" stroke="none"/><path d="M28 50H74M28 68H82M28 86H60" fill="none" stroke="#ffffff"/>"##.into(), 5.0));
    add("pr-mug", "Mug", "Props", "mug coffee tea", 170.0, 190.0, ink(r##"<path d="M118 90Q160 84 156 122Q152 154 114 150" fill="none" stroke-width="16"/><path d="M118 90Q160 84 156 122Q152 154 114 150" fill="none" stroke="#f4f1ea" stroke-width="7"/><path d="M18 74H122V160Q118 180 70 180Q22 180 18 160z" fill="#f4f1ea"/><ellipse cx="70" cy="74" rx="52" ry="13" fill="#6b3f24"/><path d="M48 50Q36 34 50 20M76 46Q64 28 78 10M102 50Q92 34 104 22" fill="none"/>"##.into(), 5.0));
    add("pr-door", "Door", "Props", "door entrance home", 150.0, 270.0, ink(r##"<path d="M8 8H142V264H8z" fill="#7a4a2c"/><path d="M20 20H130V264H20z" fill="#b57b4a"/><path d="M36 38H114V120H36zM36 142H114V244H36z" fill="#c98d58"/><circle cx="118" cy="150" r="7" fill="#ffd84d"/>"##.into(), 5.0));
    add("pr-rocket", "Rocket", "Props", "rocket space ship", 160.0, 280.0, ink(r##"<path d="M52 210Q60 274 80 276Q100 274 108 210z" fill="#ff8a1a"/><path d="M42 130L10 200L48 196zM118 130L150 200L112 196z" fill="#d8403a"/><path d="M80 6Q128 60 116 210H44Q32 60 80 6z" fill="#eef2f6"/><path d="M80 6Q106 34 114 74H46Q54 34 80 6z" fill="#d8403a"/><circle cx="80" cy="112" r="20" fill="#8fd3f5"/>"##.into(), 5.0));
    add("pr-robot", "Robot", "Props", "robot machine android", 200.0, 280.0, ink(r##"<path d="M100 34V10" fill="none"/><circle cx="100" cy="12" r="8" fill="#e5322d"/><rect x="50" y="34" width="100" height="74" rx="12" fill="#a9bccb"/><circle cx="78" cy="66" r="11" fill="#ffe45c"/><circle cx="122" cy="66" r="11" fill="#ffe45c"/><path d="M74 92H126M86 88V96M100 88V96M114 88V96"/><rect x="40" y="118" width="120" height="96" rx="8" fill="#8aa2b5"/><rect x="66" y="136" width="68" height="40" fill="#20303f"/><path d="M74 158H88L94 146L104 168L110 158H126" fill="none" stroke="#5ff0b0"/><path d="M40 130H18V190M160 130H182V190M70 214V262M130 214V262" fill="none" stroke-width="16"/><path d="M52 262H88V274H52zM112 262H148V274H112z" fill="#5b7082"/>"##.into(), 5.0));
    add("pr-cat", "Cat", "Animals", "cat animal", 200.0, 200.0, ink(r##"<path d="M150 170Q196 160 184 110" fill="none" stroke-width="20"/><path d="M150 170Q196 160 184 110" fill="none" stroke="#f0a040" stroke-width="10"/><path d="M50 186Q40 110 100 104Q160 110 150 186z" fill="#f0a040"/><path d="M42 26L64 42Q100 30 136 42L158 26V84Q150 122 100 122Q50 122 42 84z" fill="#f0a040"/><ellipse cx="78" cy="78" rx="7" ry="10" fill="#111111"/><ellipse cx="122" cy="78" rx="7" ry="10" fill="#111111"/><path d="M94 92H106L100 99zM100 99Q92 110 84 102M100 99Q108 110 116 102M20 84L56 90M20 104L56 98M180 84L144 90M180 104L144 98" fill="none"/>"##.into(), 5.0));
    add("pr-dog", "Dog", "Animals", "dog animal", 200.0, 200.0, ink(r##"<path d="M54 188Q44 118 100 112Q156 118 146 188z" fill="#c98d58"/><path d="M50 40Q100 14 150 40Q160 122 100 126Q40 122 50 40z" fill="#c98d58"/><path d="M54 36Q18 34 22 92Q34 104 48 88zM146 36Q182 34 178 92Q166 104 152 88z" fill="#7a4a2c"/><ellipse cx="100" cy="98" rx="28" ry="20" fill="#f3e2cc"/><ellipse cx="100" cy="86" rx="11" ry="8" fill="#111111"/><circle cx="80" cy="66" r="7" fill="#111111"/><circle cx="120" cy="66" r="7" fill="#111111"/><path d="M92 112Q100 130 108 112z" fill="#ec6a7a"/>"##.into(), 5.0));

    // Animals: a shared body and head, different ears, muzzles and tails.
    let critter = |back: &str, c: &str, belly: &str, front: &str| {
        ink(
            format!(
                r##"{back}<path d="M50 188Q40 112 100 106Q160 112 150 188z" fill="{c}"/><path d="M74 186Q70 136 100 134Q130 136 126 186z" fill="{belly}" stroke="none"/><path d="M50 188Q40 112 100 106Q160 112 150 188z" fill="none"/><ellipse cx="100" cy="80" rx="58" ry="45" fill="{c}"/>{front}"##
            ),
            5.0,
        )
    };
    let eyes = r##"<circle cx="78" cy="72" r="7" fill="#111111"/><circle cx="122" cy="72" r="7" fill="#111111"/>"##;
    let nose = r##"<path d="M92 88H108L100 97z" fill="#111111"/><path d="M100 97Q92 110 82 102M100 97Q108 110 118 102" fill="none"/>"##;
    let ears = |x: i32, y: i32, r: i32, c: &str, inside: &str| {
        format!(
            r##"<circle cx="{}" cy="{y}" r="{r}" fill="{c}"/><circle cx="{}" cy="{y}" r="{r}" fill="{c}"/><circle cx="{}" cy="{y}" r="{}" fill="{inside}" stroke="none"/><circle cx="{}" cy="{y}" r="{}" fill="{inside}" stroke="none"/>"##,
            100 - x,
            100 + x,
            100 - x,
            r / 2,
            100 + x,
            r / 2
        )
    };
    let wings = |c: &str| {
        format!(
            r##"<path d="M54 134Q4 60 6 158Q30 142 40 166Q48 150 58 160zM146 134Q196 60 194 158Q170 142 160 166Q152 150 142 160z" fill="{c}"/>"##
        )
    };
    let mut pet =
        |id: &str, name, tags, body: String| add(id, name, "Animals", tags, 200.0, 200.0, body);
    pet(
        "an-bunny",
        "Rabbit",
        "rabbit bunny hare animal",
        critter(
            r##"<path d="M66 52Q38 4 60 6Q84 8 90 46zM134 52Q162 4 140 6Q116 8 110 46z" fill="#e9e4ee"/><path d="M72 42Q56 14 64 14Q76 16 80 40zM128 42Q144 14 136 14Q124 16 120 40z" fill="#f6a8bc" stroke="none"/>"##,
            "#e9e4ee",
            "#ffffff",
            &format!(
                r##"{eyes}<path d="M93 86H107L100 94z" fill="#f28aa5"/><path d="M100 94V100M84 98Q92 106 100 100Q108 106 116 98" fill="none"/><path d="M92 104H108V116H92zM100 104V116" fill="#ffffff" stroke-width="3.5"/>"##
            ),
        ),
    );
    pet(
        "an-bear",
        "Bear",
        "bear teddy animal",
        critter(
            &ears(46, 42, 20, "#a8703e", "#e0b080"),
            "#a8703e",
            "#e0b080",
            &format!(r##"{eyes}<ellipse cx="100" cy="96" rx="26" ry="19" fill="#e0b080"/>{nose}"##),
        ),
    );
    pet(
        "an-panda",
        "Panda",
        "panda bear animal",
        critter(
            &ears(46, 42, 20, "#26262c", "#26262c"),
            "#ffffff",
            "#f2f2f6",
            r##"<ellipse cx="76" cy="74" rx="16" ry="18" fill="#26262c"/><ellipse cx="124" cy="74" rx="16" ry="18" fill="#26262c"/><circle cx="79" cy="72" r="6" fill="#ffffff" stroke="none"/><circle cx="121" cy="72" r="6" fill="#ffffff" stroke="none"/><path d="M92 92H108L100 100z" fill="#111111"/><path d="M100 100Q93 110 86 104M100 100Q107 110 114 104" fill="none"/><path d="M50 188Q42 140 62 122Q78 140 70 188zM150 188Q158 140 138 122Q122 140 130 188z" fill="#26262c"/>"##,
        ),
    );
    pet(
        "an-fox",
        "Fox",
        "fox animal red",
        critter(
            r##"<path d="M146 180Q198 170 188 110Q166 118 150 146z" fill="#ee7a2c"/><path d="M188 110Q176 114 168 124Q176 134 190 132z" fill="#ffffff"/><path d="M50 62L44 8L86 42zM150 62L156 8L114 42z" fill="#ee7a2c"/>"##,
            "#ee7a2c",
            "#ffffff",
            &format!(
                r##"<path d="M44 88Q70 82 100 102Q130 82 156 88Q140 126 100 125Q60 126 44 88z" fill="#ffffff"/>{eyes}<circle cx="100" cy="102" r="8" fill="#111111"/><path d="M90 114Q100 120 110 114" fill="none"/>"##
            ),
        ),
    );
    pet(
        "an-pig",
        "Pig",
        "pig piglet animal",
        critter(
            r##"<path d="M54 62L50 22L88 42zM146 62L150 22L112 42z" fill="#f28aa5"/>"##,
            "#f9b4c4",
            "#fcd3dc",
            &format!(
                r##"{eyes}<ellipse cx="100" cy="94" rx="22" ry="15" fill="#f28aa5"/><ellipse cx="92" cy="94" rx="4" ry="6" fill="#8a3a52" stroke="none"/><ellipse cx="108" cy="94" rx="4" ry="6" fill="#8a3a52" stroke="none"/><path d="M88 115Q100 122 112 115" fill="none"/>"##
            ),
        ),
    );
    pet(
        "an-frog",
        "Frog",
        "frog animal",
        critter(
            r##"<circle cx="70" cy="38" r="22" fill="#6cc04a"/><circle cx="130" cy="38" r="22" fill="#6cc04a"/>"##,
            "#6cc04a",
            "#d9f0b4",
            r##"<circle cx="70" cy="38" r="13" fill="#ffffff"/><circle cx="130" cy="38" r="13" fill="#ffffff"/><circle cx="72" cy="39" r="6" fill="#111111"/><circle cx="128" cy="39" r="6" fill="#111111"/><path d="M58 86Q100 122 142 86" fill="none"/><circle cx="58" cy="94" r="7" fill="#f6a8a0" stroke="none"/><circle cx="142" cy="94" r="7" fill="#f6a8a0" stroke="none"/>"##,
        ),
    );
    pet(
        "an-penguin",
        "Penguin",
        "penguin winter ice animal bird",
        critter(
            r##"<path d="M54 126Q14 140 24 172Q42 168 54 150zM146 126Q186 140 176 172Q158 168 146 150z" fill="#2c3550"/>"##,
            "#2c3550",
            "#ffffff",
            &format!(
                r##"<path d="M100 60Q82 38 62 58Q50 92 76 112Q100 122 124 112Q150 92 138 58Q118 38 100 60z" fill="#ffffff"/>{eyes}<path d="M84 90Q100 80 116 90L100 106z" fill="#ff9a2a"/><path d="M64 180H94V194H60zM106 180H136L140 194H106z" fill="#ff9a2a"/>"##
            ),
        ),
    );
    pet(
        "an-owl",
        "Owl",
        "owl bird night animal",
        critter(
            &format!(
                r##"{}<path d="M52 56L46 16L86 40zM148 56L154 16L114 40z" fill="#8a5a34"/>"##,
                wings("#6e4526")
            ),
            "#8a5a34",
            "#e8c898",
            r##"<circle cx="76" cy="76" r="24" fill="#fff3d0"/><circle cx="124" cy="76" r="24" fill="#fff3d0"/><circle cx="78" cy="76" r="11" fill="#111111"/><circle cx="122" cy="76" r="11" fill="#111111"/><path d="M91 88H109L100 108z" fill="#ffb52a"/>"##,
        ),
    );
    pet(
        "an-lion",
        "Lion",
        "lion king animal",
        critter(
            r##"<path d="M100 4L122 16L146 14L156 36L178 48L174 72L188 92L170 108L164 130L140 130L122 146L100 136L78 146L60 130L36 130L30 108L12 92L26 72L22 48L44 36L54 14L78 16z" fill="#b5642a"/>"##,
            "#f3bd58",
            "#fbe0a4",
            &format!(
                r##"{eyes}{nose}<path d="M50 90L30 86M50 100L30 104M150 90L170 86M150 100L170 104" fill="none" stroke-width="3.5"/>"##
            ),
        ),
    );
    pet(
        "an-mouse",
        "Mouse",
        "mouse animal",
        critter(
            &format!(
                r##"<path d="M146 178Q190 184 184 146Q180 126 194 116" fill="none" stroke-width="6"/>{}"##,
                ears(52, 38, 30, "#b4bac6", "#f6b8c8")
            ),
            "#b4bac6",
            "#eef0f5",
            &format!(
                r##"{eyes}<circle cx="100" cy="94" r="8" fill="#f28aa5"/><path d="M88 108Q100 118 112 108M48 88L76 92M48 102L76 98M152 88L124 92M152 102L124 98" fill="none" stroke-width="3.5"/>"##
            ),
        ),
    );
    pet(
        "an-cow",
        "Cow",
        "cow farm milk animal",
        critter(
            r##"<path d="M64 46Q44 30 54 10Q66 26 82 36zM136 46Q156 30 146 10Q134 26 118 36z" fill="#f3e6c8"/><path d="M52 64Q12 44 10 72Q22 90 50 80zM148 64Q188 44 190 72Q178 90 150 80z" fill="#ffffff"/>"##,
            "#ffffff",
            "#fbe6ea",
            &format!(
                r##"<path d="M112 38Q152 44 157 78Q136 92 116 78Q104 58 112 38z" fill="#33333b" stroke="none"/><circle cx="122" cy="72" r="11" fill="#ffffff" stroke="none"/>{eyes}<ellipse cx="100" cy="106" rx="34" ry="18" fill="#f6b0bc"/><circle cx="88" cy="103" r="4" fill="#8a3a52" stroke="none"/><circle cx="112" cy="103" r="4" fill="#8a3a52" stroke="none"/><path d="M90 114Q100 119 110 114" fill="none"/>"##
            ),
        ),
    );
    pet(
        "an-unicorn",
        "Unicorn",
        "unicorn horse pony fairy tale rainbow animal",
        critter(
            r##"<path d="M52 60L58 16L88 40zM148 60L142 16L112 40z" fill="#ffffff"/><path d="M44 70Q10 76 20 116Q28 146 50 150L58 100z" fill="#f58cc0"/><path d="M36 100Q22 130 40 160L56 150z" fill="#8fc8ff"/><path d="M146 176Q196 180 186 130Q170 126 150 150z" fill="#c79bff"/>"##,
            "#ffffff",
            "#f3ecff",
            &format!(
                r##"<path d="M88 40L100 6L112 40z" fill="#ffd454"/><path d="M92 29L108 24M96 18L104 15" fill="none" stroke-width="3"/><path d="M70 42Q88 66 100 40Q112 66 130 42Q118 32 100 34Q82 32 70 42z" fill="#f58cc0"/>{eyes}<ellipse cx="100" cy="104" rx="28" ry="16" fill="#ffd9e6"/><circle cx="90" cy="102" r="3.5" fill="#8a3a52" stroke="none"/><circle cx="110" cy="102" r="3.5" fill="#8a3a52" stroke="none"/><path d="M90 111Q100 117 110 111" fill="none"/>"##
            ),
        ),
    );
    pet(
        "an-dragon",
        "Dragon",
        "dragon fairy tale fire monster animal",
        critter(
            &format!(
                r##"{}<path d="M62 48L52 8L82 38zM138 48L148 8L118 38z" fill="#f3d27a"/><path d="M88 38L100 10L112 38z" fill="#ff8a3a"/><path d="M146 180Q196 186 192 146L198 146L184 122L170 146L178 146Q176 164 150 160z" fill="#4fae5c"/>"##,
                wings("#2f8a55")
            ),
            "#4fae5c",
            "#f7e39a",
            &format!(
                r##"{eyes}<ellipse cx="100" cy="100" rx="36" ry="20" fill="#86cf7c"/><circle cx="86" cy="94" r="4" fill="#111111" stroke="none"/><circle cx="114" cy="94" r="4" fill="#111111" stroke="none"/><path d="M72 106Q100 120 128 106" fill="none"/><path d="M80 109L86 119L91 111zM109 111L114 119L120 109z" fill="#ffffff" stroke-width="3"/>"##
            ),
        ),
    );
    pet(
        "an-dino",
        "Dinosaur",
        "dinosaur tyrannosaurus monster animal dino",
        critter(
            r##"<path d="M44 78L22 66L38 58L24 40L48 46L46 22L70 36L80 14L100 34L120 14L130 36L154 22L152 46L176 40L162 58L178 66L156 78z" fill="#ff9a3a"/><path d="M148 178Q196 184 194 140Q176 142 152 150z" fill="#8a74d8"/>"##,
            "#8a74d8",
            "#e2d8ff",
            &format!(
                r##"{eyes}<path d="M60 96Q100 110 140 96Q132 124 100 124Q68 124 60 96z" fill="#7a1f34"/><path d="M68 99L76 110L84 102L92 113L100 103L108 113L116 102L124 110L132 99" fill="#ffffff" stroke-width="3.5"/>"##
            ),
        ),
    );
    pet("an-bird", "Bird", "bird sparrow animal", ink(r##"<path d="M40 126L6 108L8 146L38 146z" fill="#2f7fd0"/><path d="M84 176V192M112 176V192" stroke-width="7"/><path d="M28 124Q34 54 104 46Q172 48 170 112Q164 180 98 182Q38 180 28 124z" fill="#4aa3f0"/><path d="M96 180Q74 134 120 112Q160 104 168 126Q156 180 98 182z" fill="#fff0c8"/><path d="M44 116Q74 96 100 120Q84 158 52 148z" fill="#2f7fd0"/><circle cx="132" cy="84" r="12" fill="#ffffff"/><circle cx="135" cy="85" r="6" fill="#111111"/><path d="M164 88L196 100L164 112z" fill="#ffb52a"/><path d="M98 46Q88 20 108 22Q106 32 116 46" fill="#4aa3f0"/>"##.into(), 5.0));
    pet("an-fish", "Fish", "fish sea water animal", ink(r##"<path d="M60 100L10 58Q26 100 10 144z" fill="#ffb52a"/><path d="M96 58Q112 22 146 40L140 66zM98 142Q112 172 138 158L132 134z" fill="#ffb52a"/><path d="M46 100Q88 40 146 56Q190 72 194 104Q184 142 138 148Q86 156 46 100z" fill="#ff7a3a"/><path d="M104 54Q84 100 106 149L126 149Q104 100 124 53z" fill="#ffffff"/><circle cx="154" cy="90" r="13" fill="#ffffff"/><circle cx="157" cy="91" r="6.5" fill="#111111"/><path d="M190 114Q176 126 166 118" fill="none"/>"##.into(), 5.0));

    add("pr-chair", "Chair", "Props", "chair furniture seat", 140.0, 240.0, ink(r##"<path d="M22 8H46V130H22zM94 8H118V130H94z" fill="#a8703e"/><path d="M34 28H106V50H34zM34 70H106V92H34z" fill="#c98d58"/><path d="M12 126H128V150H12z" fill="#c98d58"/><path d="M20 150H40V232H20zM100 150H120V232H100z" fill="#a8703e"/>"##.into(), 5.0));
    add("pr-table", "Table", "Props", "table furniture desk", 300.0, 170.0, ink(r##"<path d="M30 40H52V162H30zM248 40H270V162H248z" fill="#a8703e"/><path d="M8 14H292V42H8z" fill="#c98d58"/>"##.into(), 5.0));
    add("pr-lamp", "Street lamp", "Props", "lamp street light", 110.0, 300.0, ink(r##"<path d="M48 90H62V286H48z" fill="#3c4450"/><path d="M30 280H80V294H30z" fill="#3c4450"/><path d="M28 36H82L74 90H36z" fill="#ffe88a"/><path d="M20 36L55 8L90 36z" fill="#3c4450"/><path d="M55 36V90" fill="none"/>"##.into(), 5.0));
    add("pr-crown", "Crown", "Props", "crown king queen", 200.0, 140.0, ink(r##"<path d="M20 124L8 36L58 76L100 14L142 76L192 36L180 124z" fill="#ffd400"/><circle cx="100" cy="96" r="11" fill="#e5322d"/><circle cx="54" cy="102" r="8" fill="#3c8ee0"/><circle cx="146" cy="102" r="8" fill="#3c8ee0"/>"##.into(), 6.0));
    add("pr-gift", "Gift", "Props", "gift present birthday christmas", 180.0, 180.0, ink(r##"<path d="M16 76H164V170H16z" fill="#e5322d"/><path d="M8 50H172V80H8z" fill="#f0564e"/><path d="M78 50H102V170H78z" fill="#ffd400"/><path d="M90 50Q40 48 44 22Q58 2 90 50Q122 2 136 22Q140 48 90 50z" fill="#ffd400"/>"##.into(), 5.0));
    add("pr-book", "Book", "Props", "book reading magic", 220.0, 150.0, ink(r##"<path d="M10 24H210V138H10z" fill="#7a3e9c"/><path d="M110 30Q64 6 20 22V126Q64 112 110 132Q156 112 200 126V22Q156 6 110 30z" fill="#fffaf0"/><path d="M110 30V132M36 46Q64 38 94 50M36 68Q64 60 94 72M36 90Q64 82 94 94M126 50Q156 38 184 46M126 72Q156 60 184 68" fill="none" stroke-width="3.5"/>"##.into(), 5.0));
    add("pr-ufo", "Flying saucer", "Props", "ufo aliens saucer", 280.0, 170.0, ink(r##"<path d="M84 74Q88 12 140 12Q192 12 196 74z" fill="#a9ecf5"/><path d="M10 92Q30 62 84 66H196Q250 62 270 92Q250 128 140 130Q30 128 10 92z" fill="#a9b4c4"/><circle cx="66" cy="96" r="10" fill="#ffd400"/><circle cx="116" cy="106" r="10" fill="#ff7a5a"/><circle cx="166" cy="106" r="10" fill="#ffd400"/><circle cx="214" cy="96" r="10" fill="#ff7a5a"/><path d="M104 130L92 160H188L176 130" fill="#7f8ba0"/>"##.into(), 5.0));
    add("pr-ghost", "Ghost", "Props", "ghost spirit horror halloween", 170.0, 210.0, ink(r##"<path d="M16 196Q8 14 85 12Q162 14 154 196L128 172L106 200L85 174L62 200L42 172z" fill="#ffffff"/><ellipse cx="60" cy="80" rx="11" ry="16" fill="#111111"/><ellipse cx="110" cy="80" rx="11" ry="16" fill="#111111"/><ellipse cx="85" cy="122" rx="13" ry="18" fill="#7a1f24"/>"##.into(), 5.0));
    add("pr-house", "House", "Props", "house home building", 260.0, 240.0, ink(r##"<path d="M40 110H220V228H40z" fill="#f3d9a4"/><path d="M178 60V24H204V84z" fill="#b57b4a"/><path d="M14 118L130 18L246 118z" fill="#c4473e"/><path d="M108 228V152H152V228z" fill="#7a4a2c"/><path d="M58 142H92V176H58zM168 142H202V176H168z" fill="#a9dcf2"/><path d="M75 142V176M58 159H92M185 142V176M168 159H202" fill="none" stroke-width="3.5"/>"##.into(), 5.0));
    add("pr-cloud", "Cloud", "Props", "cloud sky weather", 240.0, 140.0, ink(r##"<path d="M50 126Q8 126 12 90Q16 62 50 62Q56 22 98 20Q136 18 148 50Q188 38 200 70Q232 74 228 100Q224 126 190 126z" fill="#ffffff"/>"##.into(), 5.0));
    add("pr-moon", "Moon", "Props", "moon night", 150.0, 170.0, ink(r##"<path d="M108 14Q30 30 40 92Q50 148 128 146Q92 172 50 152Q6 128 12 76Q24 12 108 14z" fill="#ffe88a"/>"##.into(), 5.0));
    add("pr-umbrella", "Umbrella", "Props", "umbrella rain", 220.0, 230.0, ink(r##"<path d="M110 70V196Q110 220 90 218Q74 216 76 198" fill="none" stroke-width="9"/><path d="M8 110Q14 14 110 12Q206 14 212 110Q196 90 178 110Q160 90 144 110Q126 90 110 110Q94 90 76 110Q60 90 42 110Q24 90 8 110z" fill="#3c8ee0"/><path d="M110 12Q70 40 76 110M110 12Q150 40 144 110" fill="none"/>"##.into(), 5.0));
    // Prints point to the right, the way a line on the page usually runs.
    add("pr-shoe", "Shoe print", "Props", "footprint step track foot walk", 200.0, 90.0, r##"<g fill="#3a3438"><path d="M80 24C110 6 162 4 182 22C200 40 192 70 166 76C136 82 104 74 80 66Q74 45 80 24z"/><path d="M62 24C36 16 10 24 8 45C10 66 36 72 62 64Q56 44 62 24z"/></g><path d="M104 20L98 66M126 14L120 72M148 12L143 74M168 16L164 72M38 24L36 64" fill="none" stroke="#fff" stroke-width="5"/>"##.into());
    add("pr-paw", "Paw print", "Props", "footprint step track animal walk", 120.0, 120.0, r##"<g fill="#3a3438"><path d="M14 60C14 34 40 30 54 40C70 50 70 70 54 80C40 90 14 86 14 60z"/><ellipse cx="48" cy="18" rx="15" ry="11"/><ellipse cx="86" cy="38" rx="17" ry="11" transform="rotate(-14 86 38)"/><ellipse cx="86" cy="82" rx="17" ry="11" transform="rotate(14 86 82)"/><ellipse cx="48" cy="102" rx="15" ry="11"/></g>"##.into());

    // --- paper: seamless tiles
    let paper = |base: &str, spot: &str, n: u32, seed: u32| {
        let mut s = format!(r##"<rect width="200" height="200" fill="{base}"/>"##);
        for i in 0..n {
            let (x, y) = (noise(i, seed) * 200.0, noise(i, seed + 1) * 200.0);
            let r = 0.3 + noise(i, seed + 2).powi(4) * 3.0;
            let op = 0.08 + noise(i, seed + 3) * 0.22;
            // Specks near the edge are repeated on the other side of the tile.
            for (dx, dy) in [
                (0.0, 0.0),
                (200.0, 0.0),
                (-200.0, 0.0),
                (0.0, 200.0),
                (0.0, -200.0),
            ] {
                let (x, y) = (x + dx, y + dy);
                if x > -4.0 && x < 204.0 && y > -4.0 && y < 204.0 {
                    let _ = write!(
                        s,
                        r##"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.2}" fill="{spot}" opacity="{op:.2}"/>"##
                    );
                }
            }
        }
        s
    };
    let line = |d: &str, w: f32| {
        format!(
            r##"<path d="{d}" fill="none" stroke="#111111" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>"##
        )
    };
    let head = |d: &str| format!(r##"<path d="{d}" fill="#111111"/>"##);
    add(
        "di-arrow",
        "Arrow",
        "Diagrams",
        "arrow direction pointer",
        240.0,
        70.0,
        line("M10 35H186", 12.0) + &head("M176 6L234 35L176 64z"),
    );
    add(
        "di-arrow2",
        "Two-way arrow",
        "Diagrams",
        "arrow exchange two-way",
        260.0,
        70.0,
        line("M70 35H190", 12.0) + &head("M180 6L254 35L180 64zM80 6L6 35L80 64z"),
    );
    add(
        "di-arc",
        "Curved arrow",
        "Diagrams",
        "arrow curve cycle curved",
        240.0,
        140.0,
        line("M16 124Q30 24 150 36", 12.0) + &head("M144 6L214 48L136 68z"),
    );
    add(
        "di-cycle",
        "Cycle",
        "Diagrams",
        "arrow circle cycle loop",
        220.0,
        220.0,
        line("M36 128A76 76 0 0 1 140 40", 12.0)
            + &head("M136 10L190 60L122 68z")
            + &line("M184 92A76 76 0 0 1 80 180", 12.0)
            + &head("M84 210L30 160L98 152z"),
    );
    add(
        "di-block",
        "Block arrow",
        "Diagrams",
        "arrow block big",
        240.0,
        130.0,
        ink(
            r##"<path d="M10 40H140V10L230 65L140 120V90H10z" fill="#ffd400"/>"##.into(),
            6.0,
        ),
    );
    add(
        "di-line",
        "Line",
        "Diagrams",
        "line connection",
        240.0,
        30.0,
        line("M10 15H230", 8.0),
    );
    add(
        "di-dash",
        "Broken line",
        "Diagrams",
        "line dashed broken",
        240.0,
        30.0,
        line("M10 15H42M72 15H104M134 15H166M196 15H228", 8.0),
    );
    add(
        "di-frame",
        "Label box",
        "Diagrams",
        "frame caption label sign",
        260.0,
        120.0,
        ink(
            r##"<rect x="6" y="6" width="248" height="108" rx="14" fill="#ffffff"/>"##.into(),
            6.0,
        ),
    );
    add(
        "di-ring",
        "Ring",
        "Diagrams",
        "circle ring mark",
        160.0,
        160.0,
        line("M80 10A70 70 0 1 1 79.9 10", 9.0),
    );
    add("di-bars", "Bar chart", "Diagrams", "chart bars statistics", 240.0, 200.0, ink(r##"<path d="M44 110H84V180H44z" fill="#2c78dc"/><path d="M104 70H144V180H104z" fill="#ffd400"/><path d="M164 30H204V180H164z" fill="#e5322d"/><path d="M20 14V180H226" fill="none"/>"##.into(), 6.0));
    add(
        "di-sun",
        "Sun",
        "Diagrams",
        "sun weather",
        200.0,
        200.0,
        ink(
            (0..12)
                .map(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                    format!(
                        r##"<path d="M{:.1} {:.1}L{:.1} {:.1}"/>"##,
                        100.0 + c * 66.0,
                        100.0 + s * 66.0,
                        100.0 + c * 90.0,
                        100.0 + s * 90.0
                    )
                })
                .collect::<String>()
                + r##"<circle cx="100" cy="100" r="50" fill="#ffd400"/>"##,
            7.0,
        ),
    );
    add("di-drop", "Drop", "Diagrams", "drop water rain", 130.0, 190.0, ink(r##"<path d="M65 8Q122 90 120 126Q116 182 65 182Q14 182 10 126Q8 90 65 8z" fill="#4cb6ea"/><path d="M34 126Q36 154 58 160" fill="none" stroke="#ffffff"/>"##.into(), 6.0));
    add("di-river", "Water waves", "Diagrams", "river water sea lake waves", 300.0, 130.0, ink(r##"<path d="M6 40Q30 12 54 36T102 36T150 36T198 36T246 36T294 40V124H6z" fill="#4cb6ea"/><path d="M40 72Q58 58 76 72T112 72M160 92Q178 78 196 92T232 92" fill="none" stroke="#ffffff"/>"##.into(), 6.0));
    add(
        "pa-old",
        "Old paper",
        "Paper",
        "paper retro old texture",
        200.0,
        200.0,
        paper("#f0dfb8", "#8a6a34", 420, 11),
    );
    add(
        "pa-news",
        "Newsprint",
        "Paper",
        "newspaper paper grey newsprint",
        200.0,
        200.0,
        paper("#e4e0d6", "#5a5650", 520, 31),
    );
    add(
        "pa-kraft",
        "Kraft paper",
        "Paper",
        "cardboard wrapping brown kraft",
        200.0,
        200.0,
        paper("#c79d6c", "#6b4522", 460, 51),
    );
    for d in crate::drawings::DRAWINGS.iter() {
        v.push(Elem {
            id: format!("st-{}", d.name),
            name: d.name,
            cat: STAMPS,
            tags: d.group,
            svg: d.full.clone(),
            w: d.w as f32 + 6.0,
            h: d.h as f32 + 6.0,
        });
    }
    v
}

/// Backgrounds stay behind the characters: their lines are thinner and take a darker
/// shade of what they surround. The shades are written as `rgb()`, so that the list of
/// colours to change shows only the fills.
fn backdrop(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len() * 5 / 4);
    let mut drawn = false;
    for tag in svg.split_inclusive('>') {
        let mut t = tag.to_string();
        let tone = |c: &str, k: f32| {
            let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
            let c = darker([(v >> 16) as u8, (v >> 8) as u8, v as u8], k);
            format!("rgb({},{},{})", c[0], c[1], c[2])
        };
        if let Some(w) = attr(tag, "stroke-width")
            .and_then(|w| Some((w, w.parse::<f32>().ok()?)))
            .filter(|w| w.1 <= 4.0)
        {
            t = t.replacen(
                &format!(" stroke-width=\"{}\"", w.0),
                &format!(" stroke-width=\"{:.1}\"", w.1 * 0.62),
                1,
            );
        }
        if tag.starts_with("<g ") && attr(tag, "stroke").is_some() {
            drawn = true;
        } else if tag == "</g>" {
            drawn = false;
        }
        if attr(tag, "stroke") == Some("#111111") {
            let c = attr(tag, "fill")
                .filter(|f| f.starts_with('#'))
                .map_or("rgb(58,54,70)".to_string(), |f| tone(f, 0.5));
            t = t.replacen("stroke=\"#111111\"", &format!("stroke=\"{c}\""), 1);
        } else if drawn
            && attr(tag, "stroke").is_none()
            && !tag.starts_with("<g")
            && let Some(f) = attr(tag, "fill").filter(|f| f.starts_with('#'))
        {
            t = t.replacen(" fill=", &format!(" stroke=\"{}\" fill=", tone(f, 0.5)), 1);
        }
        out.push_str(&t);
    }
    out
}

/// A smooth sky from the top colour to the bottom one.
fn sky(top: Rgb, low: Rgb, h: f32) -> String {
    format!(
        r##"<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><rect x="-2" y="-2" width="604" height="{}" fill="url(#sky)"/>"##,
        hex(top),
        hex(low),
        h + 2.0
    )
}

fn star(cx: f32, cy: f32, ro: f32, ri: f32, n: u32, seed: u32) -> String {
    let mut d = String::new();
    for i in 0..n * 2 {
        let a = i as f32 / (n * 2) as f32 * std::f32::consts::TAU - 1.5;
        let r = if i % 2 == 0 {
            ro * (0.78 + 0.22 * noise(i, seed))
        } else {
            ri * (0.85 + 0.2 * noise(i, seed))
        };
        let _ = write!(
            d,
            "{}{:.1} {:.1}",
            if i == 0 { "M" } else { "L" },
            cx + a.cos() * r,
            cy + a.sin() * r
        );
    }
    d + "z"
}

fn star5(cx: f32, cy: f32, r: f32) -> String {
    let mut d = String::new();
    for i in 0..10 {
        let a = i as f32 / 10.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let r = if i % 2 == 0 { r } else { r * 0.46 };
        let _ = write!(
            d,
            "{}{:.1} {:.1}",
            if i == 0 { "M" } else { "L" },
            cx + a.cos() * r,
            cy + a.sin() * r
        );
    }
    d + "z"
}

fn tree(x: f32, y: f32, k: f32, leaf: &str) -> String {
    format!(
        r##"<g transform="translate({x} {y}) scale({k})"><path d="M-14 0Q-6 -50 -12 -100H12Q6 -50 16 0z" fill="#8a5a34"/><path d="M-40 -90Q-92 -92 -82 -140Q-104 -186 -58 -200Q-44 -252 4 -244Q56 -254 66 -204Q102 -186 84 -140Q92 -92 40 -90Q0 -72 -40 -90z" fill="{leaf}"/><path d="M-46 -150q14-16 30-4M10 -190q16-14 30 2M16 -124q14-14 28-2" fill="none"/></g>"##
    )
}

fn city(sky: Rgb, low: Rgb, night: bool) -> String {
    let mut s = self::sky(sky, low, 330.0);
    if night {
        for i in 0..40 {
            let _ = write!(
                s,
                r##"<circle cx="{:.0}" cy="{:.0}" r="{:.1}" fill="#ffffff"/>"##,
                noise(i, 1) * 600.0,
                noise(i, 2) * 180.0,
                0.8 + noise(i, 3) * 1.6
            );
        }
        s.push_str(r##"<circle cx="480" cy="70" r="36" fill="#fff3c0" stroke="#111111" stroke-width="4"/>"##);
    }
    s + &houses(night)
}

fn houses(night: bool) -> String {
    let mut s = String::from(r##"<g stroke="#111111" stroke-width="4" stroke-linejoin="round">"##);
    for (row, (y, tone)) in [
        (330.0, if night { [44, 46, 92] } else { [148, 176, 206] }),
        (350.0, if night { [30, 30, 58] } else { [206, 150, 110] }),
    ]
    .into_iter()
    .enumerate()
    {
        let mut x = -20.0;
        let mut i = 0u32;
        while x < 600.0 {
            let k = i + row as u32 * 50;
            let w = 60.0 + noise(k, 4) * 50.0;
            let h = (if row == 0 { 170.0 } else { 90.0 }) + noise(k, 5) * 90.0;
            let col = darker(tone, 0.8 + noise(k, 6) * 0.35);
            let _ = write!(
                s,
                r##"<rect x="{x:.0}" y="{:.0}" width="{w:.0}" height="{h:.0}" fill="{}"/>"##,
                y - h,
                hex(col)
            );
            let cols = (w / 20.0) as u32;
            for a in 0..cols {
                for b in 0..((h - 14.0) / 24.0) as u32 {
                    let lit = noise(a * 7 + b * 13 + k * 101, 9) > if night { 0.55 } else { 0.15 };
                    let c = if lit {
                        if night { "#ffe27a" } else { "#e8f6fb" }
                    } else if night {
                        "#1c1c38"
                    } else {
                        "#7f97ad"
                    };
                    let _ = write!(
                        s,
                        r##"<rect x="{:.0}" y="{:.0}" width="9" height="12" fill="{c}" stroke-width="1.5"/>"##,
                        x + 8.0 + a as f32 * 19.0,
                        y - h + 12.0 + b as f32 * 24.0
                    );
                }
            }
            x += w;
            i += 1;
        }
    }
    let road = if night { "#2b2b38" } else { "#6c7078" };
    let walk = if night { "#4a4a5c" } else { "#c9c6bd" };
    let _ = write!(
        s,
        r##"<path d="M-5 330H605V356H-5z" fill="{walk}"/><path d="M-5 356H605V405H-5z" fill="{road}"/></g><path d="M20 382H90M140 382H210M260 382H330M380 382H450M500 382H570" stroke="#f4e9b0" stroke-width="5"/>"##
    );
    s
}

fn forest() -> String {
    let mut s = String::from(
        r##"<rect width="600" height="400" fill="#bfe8d8"/><circle cx="440" cy="80" r="50" fill="#fdf3b0"/>"##,
    );
    s.push_str(r##"<path d="M-5 250Q150 190 300 240T605 220V405H-5z" fill="#8fcf9a"/><g stroke="#111111" stroke-width="4" stroke-linejoin="round" stroke-linecap="round">"##);
    for i in 0..7u32 {
        s += &tree(
            30.0 + i as f32 * 92.0,
            290.0 + noise(i, 3) * 16.0,
            0.75 + noise(i, 4) * 0.25,
            "#5fb068",
        );
    }
    s.push_str(r##"<path d="M-5 320Q200 280 380 316T605 300V405H-5z" fill="#6cb55c"/>"##);
    s += &tree(70.0, 390.0, 1.25, "#3f9150");
    s += &tree(545.0, 396.0, 1.35, "#3f9150");
    s.push_str(
        r##"<path d="M230 350l6-22l8 22M340 366l6-20l8 20M420 340l5-18l7 18" fill="none"/></g>"##,
    );
    s
}

fn space() -> String {
    let mut s = String::from(
        r##"<rect width="600" height="400" fill="#141433"/><path d="M0 260Q200 160 380 240T600 170V280Q420 340 240 300T0 360z" fill="#2c2466"/>"##,
    );
    for i in 0..130 {
        let _ = write!(
            s,
            r##"<circle cx="{:.0}" cy="{:.0}" r="{:.1}" fill="#ffffff"/>"##,
            noise(i, 1) * 600.0,
            noise(i, 2) * 400.0,
            0.6 + noise(i, 3).powi(3) * 2.6
        );
    }
    s.push_str(r##"<g stroke="#111111" stroke-width="4"><circle cx="440" cy="130" r="70" fill="#e08a4a"/><path d="M376 104Q440 124 506 106M371 138Q440 160 509 140M384 172Q440 188 498 170" fill="none" stroke="#b5622c" stroke-width="7"/><ellipse cx="440" cy="132" rx="118" ry="24" fill="none" stroke="#f0d79a" stroke-width="9" transform="rotate(-14 440 132)"/><circle cx="110" cy="80" r="28" fill="#cfd6de"/><circle cx="102" cy="74" r="6" fill="#aab4bf"/><circle cx="120" cy="90" r="4" fill="#aab4bf"/></g>"##);
    s
}

// --------------------------------------------------------- sound effects

pub struct Sfx {
    pub text: &'static str,
    pub tags: &'static str,
    pub obj: TextObj,
    pub size: [f32; 2],
    pub rot: f32,
    /// Which of `SOUNDS` it is.
    pub group: usize,
}

impl Sfx {
    pub fn letters(&self) -> Letters {
        Letters {
            obj: self.obj.clone(),
            size: self.size,
        }
    }
}

/// What happens in the picture and the sounds that go with it.
pub const SOUNDS: [(&str, &[&str]); 8] = [
    (
        "Hits and explosions",
        &[
            "BOOM!",
            "THUMP!",
            "CRACK!",
            "BANG!",
            "BADABOOM!",
            "POW!",
            "BAM!",
            "CRASH!",
            "PEW PEW!",
            "RATATATA",
            "SLASH!",
            "CLANG",
            "THUD",
            "RUMBLE",
        ],
    ),
    (
        "Movement",
        &[
            "SWOOSH",
            "WHOOSH",
            "SWISH",
            "STOMP STOMP",
            "SHUFFLE",
            "POOF!",
            "SKID!",
            "BOING!",
        ],
    ),
    (
        "Machines",
        &[
            "RING!",
            "CLICK",
            "ZZZT!",
            "VROOM",
            "VRRROOM!",
            "SCREECH!",
            "ZAP!",
            "TICK TOCK",
            "BEEP BEEP",
            "HONK!",
        ],
    ),
    (
        "Water and nature",
        &["SPLASH!", "PLOP", "DRIP DRIP", "SIZZLE", "RUSTLE"],
    ),
    (
        "Animals",
        &["GRRR", "WOOF WOOF", "MEOW", "BUZZ", "HISS", "TWEET"],
    ),
    (
        "People",
        &[
            "AAAA!",
            "HAHAHA!",
            "BOO-HOO",
            "SNORE",
            "ACHOO!",
            "SMOOCH",
            "SNAP",
            "GASP!",
            "SIGH",
            "CLAP CLAP",
        ],
    ),
    ("Food", &["CRUNCH", "YUM", "CHOMP", "GULP", "SLURP"]),
    (
        "Quiet and moods",
        &["SILENCE…", "KNOCK KNOCK", "CREAK", "THUMP THUMP", "TA-DA!"],
    ),
];

/// Ready looks of letters.
pub fn looks() -> &'static [(&'static str, Letters)] {
    static S: [OnceLock<Vec<(&'static str, Letters)>>; 2] = [const { OnceLock::new() }; 2];
    S[crate::i18n::now() as usize].get_or_init(|| {
        let (w, k): (Rgb, Rgb) = ([255; 3], [17; 3]);
        let mk = |name,
                  font: &str,
                  fill: Rgb,
                  (outline, outline_w): (Rgb, f32),
                  (outline2, outline2_w): (Rgb, f32),
                  deco: Deco| {
            let text = TextStyle {
                color: fill,
                ..TextStyle::new(crate::i18n::tr("WOW!"), font, 36.0)
            };
            (
                name,
                Letters {
                    obj: TextObj {
                        text,
                        outline,
                        outline_w,
                        outline2,
                        outline2_w,
                        stretch: true,
                        deco,
                        ..TextObj::plain("")
                    },
                    size: [52.0, 22.0],
                },
            )
        };
        let d = Deco::default();
        vec![
            mk(
                "Comic title",
                "Bangers",
                [255, 230, 60],
                (k, 0.9),
                (k, 0.0),
                Deco {
                    depth: Depth::Block,
                    depth_color: [170, 30, 30],
                    depth_size: 3.4,
                    fill: Fill::Fade,
                    fill2: [255, 122, 26],
                    ..d
                },
            ),
            mk(
                "Hero",
                "Titan One",
                [229, 50, 45],
                (w, 0.8),
                (k, 0.7),
                Deco {
                    depth: Depth::Block,
                    depth_color: [44, 120, 220],
                    depth_size: 3.0,
                    depth_dir: 60.0,
                    warp: Warp::Arch,
                    warp_k: 0.5,
                    ..d
                },
            ),
            mk(
                "Old print",
                "Titan One",
                [255, 226, 90],
                (k, 0.8),
                (w, 0.6),
                Deco {
                    fill: Fill::Dots,
                    fill2: [236, 70, 60],
                    ..d
                },
            ),
            mk(
                "Poster",
                "Anton",
                [250, 240, 214],
                (k, 0.5),
                (k, 0.0),
                Deco {
                    depth: Depth::Shadow,
                    depth_color: [214, 60, 40],
                    depth_size: 1.8,
                    fill: Fill::Stripes,
                    fill2: [240, 214, 160],
                    ..d
                },
            ),
            mk(
                "Neon",
                "Titan One",
                w,
                ([236, 60, 160], 0.6),
                (k, 0.0),
                Deco {
                    depth: Depth::Glow,
                    depth_color: [255, 60, 190],
                    depth_size: 2.6,
                    ..d
                },
            ),
            mk(
                "Horror",
                "Bangers",
                [150, 200, 60],
                (k, 1.0),
                (k, 0.0),
                Deco {
                    rough: 0.8,
                    wild: 0.45,
                    ..d
                },
            ),
            mk(
                "See-through",
                "Anton",
                w,
                (w, 0.45),
                (k, 0.6),
                Deco { hollow: true, ..d },
            ),
            mk(
                "Song",
                "Bangers",
                [130, 70, 180],
                (w, 0.7),
                (k, 0.3),
                Deco {
                    warp: Warp::Ripple,
                    warp_k: 0.6,
                    ..d
                },
            ),
            mk(
                "Clumsy",
                "Titan One",
                [64, 170, 84],
                (w, 0.7),
                (k, 0.6),
                Deco {
                    wild: 1.0,
                    seed: 3,
                    ..d
                },
            ),
            mk(
                "From afar",
                "Anton",
                [255, 214, 0],
                (k, 0.7),
                (k, 0.0),
                Deco {
                    warp: Warp::Distance,
                    warp_k: 0.9,
                    ..d
                },
            ),
        ]
    })
}

pub fn sfx() -> &'static [Sfx] {
    static S: [OnceLock<Vec<Sfx>>; 2] = [const { OnceLock::new() }; 2];
    S[crate::i18n::now() as usize].get_or_init(|| {
        let mk = |text: &'static str,
                  tags,
                  font: &str,
                  fill: Rgb,
                  o1: Rgb,
                  o2: Rgb,
                  arc,
                  grow,
                  slant,
                  burst: Option<Rgb>,
                  rot| {
            let group = SOUNDS.iter().position(|g| g.1.contains(&text)).unwrap_or(0);
            let text = crate::i18n::tr(text);
            let n = text.chars().count() as f32;
            Sfx {
                text,
                tags,
                size: [
                    (n * 9.0).clamp(26.0, 74.0),
                    if n > 6.0 { 16.0 } else { 20.0 },
                ],
                rot,
                group,
                obj: TextObj {
                    text: TextStyle {
                        color: fill,
                        ..TextStyle::new(text, font, 36.0)
                    },
                    outline: o1,
                    outline_w: 1.0,
                    outline2: o2,
                    outline2_w: 0.8,
                    arc,
                    grow,
                    slant,
                    burst: burst.is_some(),
                    burst_color: burst.unwrap_or([255, 214, 0]),
                    stretch: true,
                    fit: None,
                    deco: Deco::default(),
                },
            }
        };
        let (r, y, w, k, b, o, g, v): (Rgb, Rgb, Rgb, Rgb, Rgb, Rgb, Rgb, Rgb) = (
            [229, 50, 45],
            [255, 214, 0],
            [255, 255, 255],
            [17, 17, 17],
            [44, 120, 220],
            [255, 122, 26],
            [64, 170, 84],
            [130, 70, 180],
        );
        let (bg, li) = ("Bangers", "Titan One");
        vec![
            mk(
                "BOOM!",
                "explosion blast big",
                bg,
                r,
                w,
                k,
                0.0,
                0.0,
                0.0,
                Some(y),
                -6.0,
            ),
            mk(
                "THUMP!",
                "hit blow",
                bg,
                y,
                k,
                w,
                0.0,
                0.3,
                8.0,
                Some(r),
                -8.0,
            ),
            mk(
                "CRACK!",
                "break snap crack",
                li,
                o,
                w,
                k,
                0.4,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "BANG!",
                "shot fall",
                bg,
                w,
                r,
                k,
                0.0,
                -0.3,
                0.0,
                Some(o),
                5.0,
            ),
            mk(
                "SWOOSH",
                "wind flight speed",
                bg,
                b,
                w,
                k,
                0.0,
                -0.6,
                18.0,
                None,
                0.0,
            ),
            mk(
                "KNOCK KNOCK",
                "knocking door",
                li,
                [122, 74, 44],
                w,
                k,
                0.0,
                0.0,
                0.0,
                None,
                -4.0,
            ),
            mk(
                "RING!",
                "bell phone alarm clock",
                li,
                g,
                w,
                k,
                -0.5,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk("SPLASH!", "water", li, b, w, k, 0.5, 0.0, 0.0, None, 0.0),
            mk(
                "PLOP",
                "water puddle",
                li,
                [60, 180, 220],
                w,
                k,
                0.0,
                0.4,
                0.0,
                None,
                4.0,
            ),
            mk(
                "CLICK",
                "button switch",
                li,
                k,
                w,
                k,
                0.0,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "STOMP STOMP",
                "steps march",
                li,
                [90, 90, 100],
                w,
                k,
                0.0,
                0.5,
                0.0,
                None,
                0.0,
            ),
            mk(
                "AAAA!",
                "scream fear",
                bg,
                r,
                y,
                k,
                0.0,
                0.8,
                0.0,
                None,
                -5.0,
            ),
            mk(
                "GRRR",
                "growl anger dog",
                bg,
                v,
                w,
                k,
                0.0,
                0.5,
                0.0,
                None,
                0.0,
            ),
            mk(
                "CRUNCH",
                "eating biting",
                li,
                o,
                w,
                k,
                0.0,
                0.0,
                -10.0,
                None,
                0.0,
            ),
            mk(
                "SILENCE…",
                "silence calm",
                li,
                [150, 155, 165],
                w,
                k,
                0.0,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "ZZZT!",
                "current electricity",
                bg,
                y,
                k,
                y,
                0.0,
                0.0,
                14.0,
                None,
                0.0,
            ),
            mk(
                "SLASH!",
                "cut sword slash",
                bg,
                w,
                k,
                r,
                0.0,
                -0.7,
                22.0,
                None,
                -14.0,
            ),
            mk("VROOM", "engine car", li, r, w, k, 0.0, 0.6, 0.0, None, 0.0),
            mk(
                "BADABOOM!",
                "explosion blast",
                bg,
                o,
                y,
                k,
                0.0,
                0.0,
                0.0,
                Some(r),
                0.0,
            ),
            mk(
                "POW!",
                "hit blow",
                bg,
                y,
                r,
                k,
                0.0,
                0.2,
                0.0,
                Some(b),
                -8.0,
            ),
            mk("BAM!", "hit blow", bg, w, b, k, 0.0, 0.0, 0.0, Some(y), 6.0),
            mk(
                "ZAP!",
                "laser current",
                bg,
                y,
                v,
                k,
                0.0,
                -0.4,
                10.0,
                Some(v),
                0.0,
            ),
            mk(
                "WHOOSH",
                "wind motion flight",
                bg,
                [90, 200, 230],
                w,
                k,
                0.3,
                -0.5,
                16.0,
                None,
                0.0,
            ),
            mk(
                "CRASH!",
                "collision glass",
                li,
                r,
                y,
                k,
                -0.3,
                0.0,
                0.0,
                Some(w),
                3.0,
            ),
            mk(
                "PEW PEW!", "shot gun", bg, y, k, r, 0.0, 0.0, 6.0, None, -4.0,
            ),
            mk(
                "RATATATA",
                "rifle shots burst",
                bg,
                o,
                k,
                w,
                0.0,
                0.5,
                10.0,
                None,
                -5.0,
            ),
            mk(
                "SWISH",
                "arrow throw blade",
                bg,
                [90, 200, 230],
                k,
                w,
                0.0,
                -0.6,
                20.0,
                None,
                -6.0,
            ),
            mk(
                "CLANG",
                "glass metal fall",
                li,
                [150, 170, 190],
                k,
                w,
                0.4,
                0.0,
                0.0,
                None,
                5.0,
            ),
            mk(
                "CREAK",
                "door floor old",
                li,
                [122, 74, 44],
                w,
                k,
                -0.3,
                0.0,
                -8.0,
                None,
                0.0,
            ),
            mk(
                "DRIP DRIP",
                "water drops tap",
                li,
                b,
                w,
                k,
                0.0,
                -0.4,
                0.0,
                None,
                0.0,
            ),
            mk(
                "TICK TOCK",
                "clock time bomb",
                li,
                k,
                w,
                r,
                0.0,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "BEEP BEEP",
                "computer robot signal",
                li,
                g,
                k,
                w,
                0.0,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "THUMP THUMP",
                "heart beating fear",
                li,
                r,
                w,
                k,
                0.0,
                0.4,
                0.0,
                None,
                0.0,
            ),
            mk(
                "HAHAHA!",
                "laugh joy",
                bg,
                y,
                k,
                w,
                -0.5,
                0.0,
                0.0,
                None,
                -4.0,
            ),
            mk(
                "BOO-HOO",
                "cry sadness ghost",
                li,
                [110, 140, 210],
                w,
                k,
                0.5,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "SNORE",
                "snoring sleep",
                li,
                v,
                w,
                k,
                0.0,
                0.6,
                0.0,
                None,
                -8.0,
            ),
            mk(
                "ACHOO!",
                "sneeze cold",
                bg,
                g,
                w,
                k,
                0.0,
                0.8,
                0.0,
                None,
                0.0,
            ),
            mk("YUM", "food tasty", li, o, w, k, 0.3, 0.0, 0.0, None, 0.0),
            mk(
                "SMOOCH",
                "kiss love",
                li,
                [236, 90, 150],
                w,
                k,
                0.0,
                0.0,
                0.0,
                None,
                -6.0,
            ),
            mk(
                "WOOF WOOF",
                "dog bark",
                bg,
                [122, 74, 44],
                y,
                k,
                0.0,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk("MEOW", "cat", li, o, k, w, 0.4, 0.0, 0.0, None, 0.0),
            mk(
                "VRRROOM!",
                "engine motorbike race",
                bg,
                r,
                y,
                k,
                0.0,
                0.7,
                16.0,
                None,
                0.0,
            ),
            mk(
                "SCREECH!",
                "squeal brakes tyres",
                bg,
                w,
                r,
                k,
                0.0,
                -0.7,
                20.0,
                None,
                0.0,
            ),
            mk("CHOMP", "teeth jaws", bg, w, k, r, 0.0, 0.0, 0.0, None, 4.0),
            mk(
                "SNAP",
                "fingers light photo",
                li,
                y,
                k,
                w,
                0.0,
                0.0,
                0.0,
                None,
                -5.0,
            ),
            mk(
                "SHUFFLE",
                "steps sweeping leaves",
                li,
                [120, 130, 100],
                w,
                k,
                0.0,
                0.0,
                -6.0,
                None,
                0.0,
            ),
            mk(
                "TA-DA!",
                "surprise success",
                bg,
                y,
                v,
                w,
                -0.4,
                0.0,
                0.0,
                Some(v),
                0.0,
            ),
            mk(
                "POOF!",
                "smoke vanish magic",
                li,
                w,
                v,
                k,
                0.0,
                0.0,
                0.0,
                Some([200, 180, 235]),
                0.0,
            ),
            mk(
                "THUD",
                "fall heavy hit",
                li,
                [90, 90, 100],
                w,
                k,
                0.0,
                0.0,
                0.0,
                None,
                3.0,
            ),
            mk(
                "RUMBLE",
                "earthquake storm thunder",
                li,
                [120, 90, 70],
                w,
                k,
                0.0,
                0.5,
                0.0,
                None,
                0.0,
            ),
            mk(
                "SKID!",
                "slip brakes slide",
                bg,
                o,
                w,
                k,
                0.0,
                -0.5,
                18.0,
                None,
                0.0,
            ),
            mk(
                "BOING!",
                "spring jump bounce",
                li,
                g,
                w,
                k,
                -0.5,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "HONK!",
                "horn car traffic",
                bg,
                y,
                k,
                w,
                0.0,
                0.5,
                0.0,
                None,
                -4.0,
            ),
            mk(
                "SIZZLE",
                "frying pan fire",
                bg,
                r,
                y,
                k,
                0.0,
                0.0,
                8.0,
                None,
                0.0,
            ),
            mk(
                "RUSTLE",
                "leaves bushes paper",
                li,
                [90, 140, 70],
                w,
                k,
                0.0,
                0.0,
                -6.0,
                None,
                0.0,
            ),
            mk(
                "BUZZ",
                "bee fly mosquito",
                bg,
                y,
                k,
                w,
                0.0,
                -0.4,
                0.0,
                None,
                -6.0,
            ),
            mk(
                "HISS",
                "snake cat steam",
                bg,
                g,
                w,
                k,
                0.0,
                -0.6,
                10.0,
                None,
                0.0,
            ),
            mk(
                "TWEET",
                "bird singing",
                li,
                [90, 200, 230],
                w,
                k,
                0.4,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "GASP!",
                "fright surprise breath",
                bg,
                w,
                b,
                k,
                0.0,
                0.4,
                0.0,
                None,
                0.0,
            ),
            mk(
                "SIGH",
                "breath relief sadness",
                li,
                [110, 140, 210],
                w,
                k,
                0.0,
                -0.6,
                0.0,
                None,
                0.0,
            ),
            mk(
                "CLAP CLAP",
                "applause hands bravo",
                li,
                o,
                w,
                k,
                0.0,
                0.0,
                0.0,
                None,
                -4.0,
            ),
            mk(
                "GULP",
                "swallow drink fear",
                li,
                b,
                w,
                k,
                0.3,
                0.0,
                0.0,
                None,
                0.0,
            ),
            mk(
                "SLURP",
                "soup drink noodles",
                li,
                g,
                w,
                k,
                0.0,
                -0.5,
                0.0,
                None,
                0.0,
            ),
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_a_group() {
        let words: usize = SOUNDS.iter().map(|g| g.1.len()).sum();
        assert_eq!(words, sfx().len());
        for (i, g) in SOUNDS.iter().enumerate() {
            assert_eq!(
                sfx().iter().filter(|s| s.group == i).count(),
                g.1.len(),
                "{}",
                g.0
            );
        }
    }

    #[test]
    fn outlines_have_no_colours_and_lose_nothing() {
        let animals = crate::pets::cast().into_iter().flat_map(|(_, p)| {
            [false, true].map(|human| CharSpec {
                pet: Some(crate::pets::Pet {
                    human,
                    extra: crate::pets::Extra::Bell,
                    ..p.clone()
                }),
                ..CharSpec::default()
            })
        });
        for c in cast().into_iter().map(|c| c.1).chain(animals) {
            let (full, bare) = (
                character(&c),
                character(&CharSpec {
                    outline: true,
                    ..c.clone()
                }),
            );
            assert_eq!(
                crate::render::svg_colors(bare.as_bytes())
                    .into_iter()
                    .filter(|c| c != "#111111" && c != "#ffffff")
                    .count(),
                0,
                "{bare}"
            );
            assert_eq!(full.matches('<').count(), bare.matches('<').count());
            // The same with everything that can be added to a face, and with ink left in.
            for (face, _) in Face::ALL {
                let c = CharSpec {
                    outline: true,
                    ink: true,
                    eyes: Eyes::Big,
                    blush: true,
                    sweat: true,
                    line: 0.6,
                    face: *face,
                    ..c.clone()
                };
                assert_eq!(
                    crate::render::svg_colors(character(&c).as_bytes())
                        .into_iter()
                        .filter(|c| c != "#111111" && c != "#ffffff")
                        .count(),
                    0
                );
            }
            let whole = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-140 -200 280 400">{bare}</svg>"##
            );
            assert!(
                resvg::usvg::Tree::from_str(&whole, &Default::default()).is_ok(),
                "{bare}"
            );
        }
    }
}
