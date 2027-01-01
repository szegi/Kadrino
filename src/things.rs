//! The brush of things: one stroke is a wall, a forest, a crowd or a chain.
//!
//! Everything is laid out in `u`, the length of the line measured in the local size of the things.
//! What stands at a place depends only on that place and the seed, so nothing that is already
//! drawn changes while the stroke gets longer, and the rest stays when the rubber cuts a part.
use crate::assets::{CharSpec, names};
use crate::geom::{add, bbox, len, lerp, mul, noise, norm, sub};
use crate::model::*;
use crate::own::Model;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

names!(What {
    Brick = "Brick wall", Stone = "Stone wall", Castle = "Castle wall", Fence = "Fence",
    Leafy = "Forest", Spruce = "Spruces", Bare = "Bare trees", Grass = "Grass",
    Crowd = "Crowd", Fans = "Cheering crowd", Mob = "Angry crowd", Panic = "Panic", Backs = "Audience",
    Chain = "Chain", Rope = "Rope",
    Town = "Houses", Cars = "Cars", Road = "Road", Rails = "Railway",
    Palms = "Palms", Cacti = "Cacti", Mushrooms = "Mushrooms", Rocks = "Rocks", Flames = "Fire",
    Clouds = "Clouds", Birds = "Birds", River = "River",
    Queue = "Queue", Zombies = "Zombies",
    Barbed = "Barbed wire", Ivy = "Ivy", Flags = "Bunting", Lights = "Fairy lights",
    Prints = "Footprints",
    Gray = "Grey crowd", Stares = "Staring shadows", Heads = "Heads from behind", Army = "Army",
    Hands = "Reaching hands", Eyes = "Eyes in the dark", Aura = "Dark aura", Petals = "Cherry petals",
    Sparkles = "Sparkles", Dust = "Dust", Bolt = "Lightning", Crack = "Cracked ground",
    Wires = "Power lines", Graves = "Graves"
});
names!(Group { Built = "Town", Nature = "Nature", People = "People", Lines = "Trails", Manga = "Manga" });
names!(Look { Colour = "Colour", Ink = "Outlines", Shadow = "Silhouettes", Grey = "Greys", Dots = "Screentone" });
names!(React { None = "Nothing", Look = "Look at a point", Flee = "Run from it" });

/// How the things of one kind behave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// One body that follows the line without gaps.
    Wall,
    /// Separate things that stand on the ground.
    Plants,
    People,
    /// Lies on the line and turns with it.
    Links,
}

impl What {
    pub fn family(self) -> Family {
        use What::*;
        match self {
            Brick | Stone | Castle | Fence | Wires => Family::Wall,
            Leafy | Spruce | Bare | Grass | Town | Cars | Palms | Cacti | Mushrooms | Rocks
            | Flames | Clouds | Birds | Hands | Eyes | Aura | Petals | Sparkles | Dust | Graves => {
                Family::Plants
            }
            Crowd | Fans | Mob | Panic | Backs | Queue | Zombies | Gray | Stares | Heads | Army => {
                Family::People
            }
            Chain | Rope | Road | Rails | River | Barbed | Ivy | Flags | Lights | Prints | Bolt
            | Crack => Family::Links,
        }
    }

    /// Drawn by `manga`.
    pub(crate) fn manga(self) -> bool {
        use What::*;
        matches!(
            self,
            Gray | Stares | Heads | Army | Hands | Eyes | Aura | Petals | Sparkles | Dust | Graves
        )
    }

    /// People who are characters: each can be taken out, posed and dressed.
    pub fn cast(self) -> bool {
        self.family() == Family::People && !self.manga()
    }

    /// The rows behind sink into darkness instead of getting paler.
    fn sinks(self) -> bool {
        use What::*;
        matches!(self, Gray | Stares | Army | Hands | Eyes | Aura)
    }

    /// Where it stands in the window.
    pub fn group(self) -> Group {
        use What::*;
        match self {
            Brick | Stone | Castle | Fence | Town | Cars | Road | Rails => Group::Built,
            River => Group::Nature,
            Graves => Group::Built,
            Bolt | Crack | Wires => Group::Manga,
            _ if self.manga() => Group::Manga,
            _ => match self.family() {
                Family::People => Group::People,
                Family::Links => Group::Lines,
                _ => Group::Nature,
            },
        }
    }

    /// Half of the width of one thing, in sizes.
    fn half(self) -> f32 {
        match self {
            What::Cars => 1.45,
            What::Clouds => 1.0,
            What::Rocks => 0.75,
            What::Eyes | What::Petals => 0.95,
            What::Dust | What::Sparkles => 0.7,
            What::Army | What::Heads => 0.6,
            What::Gray | What::Stares => 0.32,
            _ if self.family() == Family::People => 0.32,
            _ => 0.45,
        }
    }

    /// How much one may lean and how much its size may differ, compared with a tree.
    fn free(self) -> (f32, f32) {
        match self {
            What::Town => (0.0, 0.35),
            What::Cars => (0.1, 0.2),
            What::Clouds => (0.3, 1.2),
            What::Birds => (2.0, 0.7),
            What::Petals => (4.0, 1.0),
            What::Graves => (1.3, 0.6),
            What::Eyes | What::Dust => (0.8, 0.9),
            _ => (1.0, 1.0),
        }
    }

    /// Whether it goes where the stroke goes.
    fn heads(self) -> bool {
        use What::*;
        matches!(self, Panic | Queue | Zombies | Cars | Birds)
    }

    /// How deep a row of them is at first, 0 to 1.
    fn deep(self) -> f32 {
        use What::*;
        match self {
            Queue | Cars | Grass | Mushrooms => 0.0,
            Town | Rocks | Flames | Cacti | Palms => 0.2,
            Birds => 0.4,
            Clouds | Aura | Hands | Dust | Graves => 0.2,
            Petals | Sparkles => 0.4,
            Gray | Stares | Army => 0.8,
            Heads => 0.4,
            _ => match self.family() {
                Family::People => 0.5,
                Family::Plants => 0.35,
                _ => 0.0,
            },
        }
    }

    /// The usual size in mm: height of what stands, width of what lies.
    pub fn size(self) -> f32 {
        use What::*;
        match self {
            Brick | Stone => 16.0,
            Castle => 24.0,
            Fence => 14.0,
            Leafy | Spruce | Bare => 30.0,
            Grass => 7.0,
            Crowd | Fans | Mob | Panic | Backs | Queue | Zombies => 30.0,
            Chain => 6.0,
            Rope => 3.5,
            Town => 36.0,
            Cars => 13.0,
            Road => 22.0,
            Rails => 15.0,
            River => 24.0,
            Palms => 34.0,
            Cacti => 20.0,
            Mushrooms => 12.0,
            Rocks => 13.0,
            Flames => 18.0,
            Clouds => 15.0,
            Birds => 10.0,
            Barbed => 5.0,
            Ivy => 9.0,
            Flags => 9.0,
            Lights => 7.0,
            Prints => 11.0,
            Gray | Stares => 34.0,
            Army => 30.0,
            Heads => 26.0,
            Hands => 20.0,
            Eyes => 10.0,
            Aura => 28.0,
            Petals => 6.0,
            Sparkles => 9.0,
            Dust => 13.0,
            Bolt => 12.0,
            Crack => 14.0,
            Wires => 46.0,
            Graves => 17.0,
        }
    }

    /// Distance between the middles of neighbours, in sizes.
    fn step(self) -> f32 {
        use What::*;
        match self {
            Leafy => 0.52,
            Spruce => 0.36,
            Bare => 0.55,
            Grass => 0.3,
            Panic => 0.46,
            Fans | Mob | Zombies => 0.4,
            Queue => 0.46,
            Town => 0.56,
            Cars => 2.85,
            Palms => 0.72,
            Cacti => 0.72,
            Mushrooms => 0.95,
            Rocks => 1.05,
            Flames => 0.48,
            Clouds => 1.9,
            Birds => 1.35,
            Gray | Stares => 0.25,
            Army => 0.36,
            Heads => 0.74,
            Hands => 0.36,
            Eyes => 1.42,
            Aura => 0.32,
            Petals => 1.5,
            Sparkles => 1.0,
            Dust => 0.78,
            Graves => 0.82,
            _ => 0.34,
        }
    }

    /// How far the next row stands behind, in sizes.
    fn behind(self) -> f32 {
        match self.family() {
            _ if matches!(self, What::Gray | What::Stares) => 0.13,
            _ if self == What::Heads => 0.27,
            Family::People => 0.17,
            _ if matches!(self, What::Petals | What::Sparkles) => 0.9,
            _ if self == What::Eyes => 0.82,
            _ if self == What::Graves => 0.3,
            _ if self == What::Grass => 0.3,
            _ if self == What::Birds => 0.85,
            _ if self == What::Clouds => 0.6,
            _ if self == What::Cars => 0.75,
            _ if self == What::Town => 0.22,
            _ => 0.13,
        }
    }

    /// The colour that can be changed, when nobody has.
    pub fn tone(self) -> Rgb {
        use What::*;
        match self {
            Brick => [196, 92, 66],
            Stone => [168, 164, 156],
            Castle => [186, 178, 164],
            Fence => [190, 138, 86],
            Leafy => [92, 168, 78],
            Spruce => [54, 128, 92],
            Bare => [112, 88, 74],
            Grass => [112, 180, 74],
            Crowd | Fans | Mob | Panic | Backs | Queue | Zombies => [214, 60, 52],
            Chain => [166, 178, 192],
            Rope => [214, 176, 112],
            Town => [236, 196, 140],
            Cars => [214, 62, 54],
            Road => [98, 100, 112],
            Rails => [146, 100, 68],
            River => [86, 170, 222],
            Palms => [84, 172, 86],
            Cacti => [92, 164, 104],
            Mushrooms => [214, 58, 50],
            Rocks => [156, 152, 160],
            Flames => [236, 84, 44],
            Clouds => [246, 249, 253],
            Birds => [92, 128, 178],
            Barbed => [158, 162, 176],
            Ivy => [82, 154, 80],
            Flags => [232, 72, 64],
            Lights => [255, 206, 84],
            Prints => [122, 96, 82],
            Gray => [112, 112, 120],
            Stares => [30, 30, 36],
            Heads => [92, 92, 102],
            Army => [118, 120, 130],
            Hands => [44, 42, 52],
            Eyes => [18, 18, 24],
            Aura => [40, 34, 52],
            Petals => [252, 196, 212],
            Sparkles => [255, 212, 84],
            Dust => [228, 220, 206],
            Bolt => [126, 196, 255],
            Crack => [56, 48, 52],
            Wires => [150, 148, 152],
            Graves => [156, 160, 168],
        }
    }
}

/// Things along a drawn line; the size of one is the `width` of the line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub what: What,
    pub seed: u32,
    /// How close together they stand, or how small the bricks are; 1 is usual.
    pub dense: f32,
    /// From one row to a deep crowd, 0 to 1.
    pub deep: f32,
    /// How much they differ, 0 to 1.
    pub vary: f32,
    pub look: Look,
    /// The main colour; without it every kind has its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<Rgb>,
    /// They turn with the line instead of standing upright.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub turn: bool,
    /// Where on the first line this piece of it starts, after rubbing out.
    #[serde(skip_serializing_if = "nothing")]
    pub from: f32,
    /// Length of the closed line from which this piece was cut.
    #[serde(skip_serializing_if = "nothing")]
    pub round: f32,
    /// How pale it is, like things far away; for a single thing taken out of a row.
    #[serde(skip_serializing_if = "nothing")]
    pub pale: f32,
    /// One's own things, which stand here instead of `what`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<Model>,
    /// The line is an outline, and the things stand everywhere inside it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub area: bool,
    /// Things rubbed out of an area, by their keys.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<u32>,
    /// Characters standing in it get free room around them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shy: bool,
    /// That room: the foot, half of the width and the height of everybody, in mm from the first
    /// point of the line. The window keeps it up to date.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<[f32; 4]>,
    #[serde(skip_serializing_if = "calm_one")]
    pub react: React,
    /// What they look at or run from, in mm from the first point of the line.
    #[serde(skip_serializing_if = "at_start")]
    pub focus: P,
    /// Distance between the dots of a screentone, in mm.
    #[serde(skip_serializing_if = "usual_dots")]
    pub dots: f32,
}

const DOTS: f32 = 0.6;

fn usual_dots(v: &f32) -> bool {
    *v == DOTS
}

fn at_start(v: &P) -> bool {
    *v == [0.0; 2]
}

fn calm_one(r: &React) -> bool {
    *r == React::None
}

/// What a thing looks at or runs from: the way there from its head, in its sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaze {
    pub flee: bool,
    pub to: P,
}

impl Gaze {
    /// The side of a person we see.
    pub fn view(&self) -> crate::assets::View {
        use crate::assets::View;
        let [x, y] = self.to.map(f32::abs);
        if self.flee {
            // Nobody runs at us without turning a little.
            return if x > 2.5 { View::Side } else { View::Turned };
        }
        if x < y * 0.4 {
            // Something above or behind: we look over their shoulders.
            if self.to[1] < 0.0 {
                View::Back
            } else {
                View::Front
            }
        } else if x < y * 1.3 && self.to[1] > 0.0 {
            View::Turned
        } else if x < y * 0.8 {
            View::Back
        } else {
            View::Side
        }
    }

    /// Drawings look to the right; this one has to be mirrored.
    pub fn flip(&self) -> bool {
        (self.to[0] < 0.0) != self.flee
    }

    /// Drawings that are the same turn the same way.
    fn key(&self) -> u8 {
        self.view() as u8 + if self.flee { 8 } else { 0 }
    }
}

fn nothing(v: &f32) -> bool {
    *v == 0.0
}

impl Default for Row {
    fn default() -> Self {
        Row::new(What::Brick)
    }
}

impl Row {
    pub fn new(what: What) -> Row {
        Row {
            what,
            seed: 1,
            dense: 1.0,
            deep: what.deep(),
            vary: 0.5,
            look: Look::Colour,
            tone: None,
            turn: false,
            from: 0.0,
            round: 0.0,
            pale: 0.0,
            own: vec![],
            area: false,
            gone: vec![],
            shy: false,
            gaps: vec![],
            react: React::None,
            focus: [0.0; 2],
            dots: DOTS,
        }
    }

    /// A brush of one's own things. They stand and lean like people.
    pub fn of_own(own: Vec<Model>) -> Row {
        Row {
            own,
            deep: 0.0,
            ..Row::new(What::Crowd)
        }
    }

    pub fn name(&self) -> &'static str {
        if self.own.is_empty() {
            self.what.name()
        } else {
            "My things"
        }
    }

    /// The height of the tallest of one's own things.
    pub fn tallest(&self) -> f32 {
        self.own.iter().fold(0.1, |a, m| a.max(m.tall))
    }

    /// Whether everybody here is a character that can be taken out, posed and dressed.
    fn cast(&self) -> bool {
        self.own.is_empty() && self.what.cast()
    }

    /// Whether they can look at something or run away from it.
    pub fn aware(&self) -> bool {
        use What::*;
        !self.own.is_empty()
            || self.what.cast()
            || matches!(self.what, Gray | Stares | Eyes | Cars | Birds)
    }

    /// Whether they fill an area instead of standing along the line.
    pub fn fills(&self) -> bool {
        self.area && self.loose()
    }

    fn step(&self) -> f32 {
        if self.own.is_empty() {
            return self.what.step();
        }
        let wide = self.own.iter().map(|m| m.wide).sum::<f32>() / self.own.len() as f32;
        (wide / self.tallest() * 0.86).clamp(0.08, 8.0)
    }

    fn half(&self) -> f32 {
        if self.own.is_empty() {
            return self.what.half();
        }
        let wide = self.own.iter().fold(0.0f32, |a, m| a.max(m.wide));
        (wide / self.tallest() / 2.0).clamp(0.1, 20.0)
    }

    pub fn mend(&mut self) {
        for (v, a, b, to) in [
            (&mut self.dense, 0.3, 3.0, 1.0),
            (&mut self.deep, 0.0, 1.0, 0.3),
            (&mut self.vary, 0.0, 1.0, 0.5),
            (&mut self.from, -1e5, 1e5, 0.0),
            (&mut self.round, 0.0, 1e5, 0.0),
            (&mut self.pale, 0.0, 1.0, 0.0),
            (&mut self.dots, 0.3, 10.0, DOTS),
        ] {
            *v = if v.is_finite() { v.clamp(a, b) } else { to };
        }
        let good = |v: &f32| v.is_finite() && v.abs() < 1e5;
        self.gaps.retain(|g| g.iter().all(good));
        if !self.focus.iter().all(good) {
            self.focus = [0.0; 2];
        }
        self.own.truncate(crate::own::MOST);
        for m in &mut self.own {
            m.parts.retain(|o| {
                crate::own::fits(o)
                    && (o.pos.iter().chain(&o.size).chain([&o.rot, &o.opacity])).all(good)
                    && o.size.iter().all(|v| *v > 0.0)
            });
            m.parts.iter_mut().for_each(Object::mend);
        }
        self.own.retain(|m| {
            !m.parts.is_empty() && good(&m.wide) && good(&m.tall) && m.wide.min(m.tall) > 0.01
        });
    }

    pub fn family(&self) -> Family {
        self.what.family()
    }

    /// Whether it stands on the line and reaches up from it.
    pub fn upright(&self) -> bool {
        self.family() != Family::Links && !self.turn
    }

    /// Whether every thing can live on its own.
    pub fn loose(&self) -> bool {
        matches!(self.family(), Family::Plants | Family::People)
    }

    pub(crate) fn rows(&self) -> usize {
        if self.loose() && !self.area {
            1 + (self.deep * 5.0).round() as usize
        } else {
            1
        }
    }

    /// How far the drawing reaches above and to the sides of the line, in sizes.
    fn reach(&self) -> (f32, f32, f32) {
        let back = (self.rows() - 1) as f32;
        match self.family() {
            // The frayed ends stick out of a rope.
            Family::Links if self.what == What::Rope => (0.95, 0.95, 0.95),
            Family::Links => match self.what {
                What::Flags => (0.3, 1.2, 1.2),
                What::Lights => (0.75, 0.95, 1.4),
                What::Ivy => (0.85, 0.85, 0.85),
                What::River => (0.75, 0.75, 0.75),
                What::Bolt | What::Crack => (1.15, 1.15, 1.15),
                _ => (0.62, 0.62, 0.62),
            },
            Family::Wall if self.what == What::Wires => (1.1, 0.4, 0.4),
            Family::Wall if self.what == What::Castle => (1.42, 0.2, 0.18),
            Family::Wall => (1.16, 0.18, 0.16),
            Family::People => (
                if self.what == What::Army {
                    1.56
                } else if self.own.is_empty() {
                    1.14
                } else {
                    1.3
                } + back * self.what.behind(),
                self.half() * if self.own.is_empty() { 1.0 } else { 1.2 }
                    + back * 0.12
                    + back * self.what.behind() * 0.3,
                0.08 + back * 0.09 + back * self.what.behind() * 0.3,
            ),
            Family::Plants => (
                1.4 + back * self.what.behind() * 1.3,
                self.what.half() * 1.25 + back * self.what.behind(),
                0.08 + back * self.what.behind() * 0.6,
            ),
        }
    }

    /// The rectangle taken by the drawing around a line; `k` is the size in every point.
    pub fn room(&self, v: &[P], k: impl Fn(usize) -> f32) -> Rect {
        let (up, side, low) = self.reach();
        let mut c = vec![];
        for (i, p) in v.iter().enumerate() {
            let k = k(i);
            if self.turn {
                let r = (up.max(low) + side * 0.5) * k;
                c.extend([sub(*p, [r, r]), add(*p, [r, r])]);
            } else {
                c.extend([sub(*p, [side * k, up * k]), add(*p, [side * k, low * k])]);
            }
        }
        bbox(&c)
    }
}

// ------------------------------------------------------------------ the line

/// The line in even small steps with the size in every point.
pub(crate) struct Way {
    pub p: Vec<P>,
    /// Size of the things there, in mm.
    pub k: Vec<f32>,
    pub u: Vec<f32>,
    pub closed: bool,
}

impl Way {
    /// `k` holds the size in every point of `v`.
    pub fn new(v: &[P], k: &[f32], from: f32) -> Way {
        let size = |i: usize| k.get(i).copied().unwrap_or(1.0).max(0.02);
        let closed = v.len() > 3 && len(sub(v[0], v[v.len() - 1])) < 1e-3;
        let mut w = Way {
            p: vec![],
            k: vec![],
            u: vec![],
            closed,
        };
        let Some(&first) = v.first() else { return w };
        (w.p, w.k, w.u) = (vec![first], vec![size(0)], vec![from]);
        let mut last = 0;
        for i in 1..v.len() {
            let (a, b) = (w.p[w.p.len() - 1], v[i]);
            let (ka, kb) = (size(last), size(i));
            let d = len(sub(b, a));
            // Points closer than anything that can be seen only make the work longer.
            if d < 0.025 * kb && i + 1 < v.len() || d < 1e-5 {
                continue;
            }
            let n = (d / (0.08 * (ka + kb) / 2.0)).ceil().clamp(1.0, 400.0) as usize;
            for j in 1..=n {
                let t = j as f32 / n as f32;
                let (p, k) = (lerp(a, b, t), ka + (kb - ka) * t);
                let e = w.p.len() - 1;
                let u = w.u[e] + len(sub(p, w.p[e])) * 2.0 / (k + w.k[e]);
                w.p.push(p);
                w.k.push(k);
                w.u.push(u);
            }
            last = i;
            if w.p.len() > 20_000 {
                break;
            }
        }
        w
    }

    pub fn ends(&self) -> [f32; 2] {
        [self.u[0], self.u[self.u.len() - 1]]
    }

    pub fn total(&self) -> f32 {
        let [a, b] = self.ends();
        b - a
    }

    /// The place and the size at `u`. Outside its ends the line goes straight on.
    pub fn at(&self, u: f32) -> (P, f32) {
        let n = self.p.len();
        if n < 2 {
            return (self.p[0], self.k[0]);
        }
        let u = if self.closed {
            self.u[0] + (u - self.u[0]).rem_euclid(self.total().max(1e-3))
        } else {
            u
        };
        let i = self.u.partition_point(|x| *x <= u).clamp(1, n - 1);
        let t = (u - self.u[i - 1]) / (self.u[i] - self.u[i - 1]).max(1e-5);
        (
            lerp(self.p[i - 1], self.p[i], t),
            self.k[i - 1] + (self.k[i] - self.k[i - 1]) * t.clamp(0.0, 1.0),
        )
    }

    /// The direction of the line at `u`, taken over a length of `wide`.
    pub fn dir(&self, u: f32, wide: f32) -> P {
        let h = (wide / 2.0).max(0.02);
        let d = sub(self.at(u + h).0, self.at(u - h).0);
        if len(d) < 1e-5 { [1.0, 0.0] } else { norm(d) }
    }
}

/// Things keep apart evenly on a closed line: the step that fits a whole number of times,
/// and that number.
pub(crate) fn fitted(row: &Row, way: &Way, step: f32) -> (f32, i32) {
    let round = if way.closed && row.round == 0.0 {
        way.total()
    } else {
        row.round
    };
    if round <= 0.0 {
        return (step, i32::MAX);
    }
    let n = (round / step).round().max(1.0);
    (round / n, n as i32)
}

/// The place of a cell on a closed line does not depend on how many times we went around.
pub(crate) fn turned(i: i32, n: i32) -> i32 {
    if n == i32::MAX { i } else { i.rem_euclid(n) }
}

// ------------------------------------------------------------------ chance

pub(crate) fn hash(a: u32, b: u32, c: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ b.rotate_left(11).wrapping_mul(0x85EB_CA77) ^ c;
    for m in [0x2C1B_3C6D_u32, 0x297A_2D39, 0x1B87_3593] {
        x = (x ^ (x >> 15)).wrapping_mul(m);
    }
    x ^ (x >> 16)
}

/// Repeatable chance.
pub(crate) struct Dice(u32, u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed, 0)
    }
    /// From 0 to 1.
    pub fn one(&mut self) -> f32 {
        self.1 += 1;
        noise(self.1, self.0)
    }
    pub fn from(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.one()
    }
    pub fn chance(&mut self, k: f32) -> bool {
        self.one() < k
    }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[((self.one() * v.len() as f32) as usize).min(v.len() - 1)]
    }
}

/// Deals `n` kinds like cards: each comes once before any comes again, and never twice in a row.
fn dealt(i: i32, n: u32, seed: u32) -> u32 {
    let deck = |block: i32| -> Vec<u32> {
        let mut v: Vec<u32> = (0..n).collect();
        v.sort_by_key(|c| hash(seed, block as u32, *c));
        v
    };
    let (block, at) = (i.div_euclid(n as i32), i.rem_euclid(n as i32) as usize);
    let mut v = deck(block);
    if n > 2 && v[0] == deck(block - 1)[n as usize - 1] {
        v.swap(0, 1);
    }
    v[at]
}

// ------------------------------------------------------------------ separate things

/// One tree or one person of a row.
#[derive(Clone, Debug)]
pub struct Item {
    /// What it looks like. The lowest eight bits are the kind and the colours dealt to it.
    pub key: u32,
    /// Where it stands and how big it is, in mm.
    pub at: P,
    pub size: f32,
    /// Lean in degrees.
    pub angle: f32,
    pub flip: bool,
    pub pale: f32,
    /// A bush between the trees.
    pub low: bool,
    /// Which of one's own things it is.
    pub who: usize,
    pub gaze: Option<Gaze>,
    order: f32,
}

/// The separate things in the order of drawing, from the farthest.
pub(crate) fn items(row: &Row, way: &Way) -> Vec<Item> {
    let mut out = if way.p.is_empty() {
        return vec![];
    } else if row.fills() && way.p.len() > 2 {
        across(row, way)
    } else {
        beside(row, way)
    };
    let start = way.p[0];
    if !row.gone.is_empty() {
        out.retain(|it| !row.gone.contains(&it.key));
    }
    for g in &row.gaps {
        give_room(row, &mut out, add(start, [g[0], g[1]]), g[2], g[3], way);
    }
    if row.react != React::None && row.aware() {
        let focus = add(start, row.focus);
        let flee = row.react == React::Flee;
        for it in &mut out {
            let k = it.size.max(0.01);
            let head = add(it.at, [0.0, -0.8 * k]);
            let g = Gaze {
                flee,
                to: mul(sub(focus, head), 1.0 / k),
            };
            it.gaze = Some(g);
            if !row.own.is_empty() || row.what.cast() || row.what.heads() {
                it.flip = g.flip();
            }
        }
        if flee {
            // Nobody stays close to it.
            out.retain(|it| {
                let d = sub(it.at, focus);
                let k = it.size * (1.1 + 0.3 * (it.key >> 9 & 7) as f32 / 7.0);
                (d[0] / k).hypot(d[1] / k * 1.6) > 1.0
            });
        }
    }
    out.sort_by(|x, y| x.order.total_cmp(&y.order));
    out
}

/// Things standing around the place of a character step aside, and some of them leave.
fn give_room(row: &Row, v: &mut Vec<Item>, foot: P, half: f32, tall: f32, way: &Way) {
    let b = bbox(&way.p);
    v.retain_mut(|it| {
        // Who stands far behind is seen above the head, and who stands far in front, below the feet.
        let (top, low) = (foot[1] - tall * 0.8, foot[1] + it.size * 1.06);
        let (mid, far) = ((top + low) / 2.0, (low - top) / 2.0);
        let t = ((it.at[1] - mid) / far.max(0.01)).abs();
        if t >= 1.0 {
            return true;
        }
        let r = (half + it.size * (row.half().min(0.6) + 0.1)) * (1.0 - t.powi(4)).sqrt();
        let d = it.at[0] - foot[0];
        if d.abs() >= 2.0 * r {
            return true;
        }
        let mut dice = Dice::new(it.key ^ 0x7171);
        if dice.chance(0.5) {
            return false;
        }
        let side = if d.abs() < 1e-3 {
            dice.from(-1.0, 1.0)
        } else {
            d
        };
        it.at[0] = foot[0] + side.signum() * (r + d.abs() / 2.0);
        // Only inside the place they had.
        let (x, e) = (it.at[0], it.size * 0.2);
        x > b.x0 - e && x < b.x1 + e && (!row.fills() || crate::geom::contains(&way.p, it.at))
    });
}

/// What is the same for every thing, wherever it stands.
fn key_of(seed: u32, r: u32, cell: i32, low: bool) -> (u32, u32) {
    let salt = hash(seed, r, low as u32 + 77);
    let key = hash(salt, cell as u32, 5);
    (
        key & !0xFF | dealt(cell, 13, salt) | dealt(cell, 16, salt ^ 0x55) << 4,
        salt,
    )
}

/// Which of one's own things stands in a cell.
fn who_of(row: &Row, cell: i32, salt: u32) -> usize {
    match row.own.len() {
        0 | 1 => 0,
        n => dealt(cell, n as u32, salt ^ 0x99) as usize,
    }
}

/// Things everywhere inside an outline, in rows from its first point up and down.
fn across(row: &Row, way: &Way) -> Vec<Item> {
    let b = bbox(&way.p);
    let (what, start) = (row.what, way.p[0]);
    // The size changes evenly from the top to the bottom.
    let end = |f: fn(f32, f32) -> bool| {
        (0..way.p.len())
            .reduce(|i, j| if f(way.p[j][1], way.p[i][1]) { j } else { i })
            .unwrap_or(0)
    };
    let (up, down) = (end(|a, b| a < b), end(|a, b| a > b));
    let size = |y: f32| {
        let t = ((y - b.y0) / b.h().max(0.01)).clamp(0.0, 1.0);
        (way.k[up] + (way.k[down] - way.k[up]) * t).max(0.05)
    };
    let dense = row.dense.max(0.1);
    let (step, gap) = (
        row.step() / dense,
        what.behind() * if what == What::Grass { 1.0 } else { 1.9 } / dense.sqrt(),
    );
    // A huge area of tiny things gets fewer of them.
    let mid = size(b.center()[1]);
    let n = b.w() * b.h() / (step * gap * mid * mid).max(1e-6);
    let thin = 1.25f32.powf((n / 1400.0).max(1.0).log(1.25 * 1.25).ceil());
    let (step, gap) = (step * thin, gap * thin);
    let people = row.family() == Family::People;
    let mut out = vec![];
    let mut line = |j: i32, y: f32| {
        let k = size(y);
        let shift = (j as f32 * 0.5).rem_euclid(1.0) + noise(j as u32, row.seed) * 0.4;
        let wide = step * k;
        let from = ((b.x0 - start[0]) / wide - shift - 1.0).floor() as i32;
        for i in from..=from + (b.w() / wide) as i32 + 3 {
            let (key, salt) = key_of(row.seed ^ 0x5A5A, j as u32, i, false);
            let mut d = Dice::new(key ^ 0xA5A5);
            let (x, back, scale, lean) = (
                d.from(-0.5, 0.5),
                d.from(-0.5, 0.5),
                d.from(-1.0, 1.0),
                d.from(-1.0, 1.0),
            );
            let wild = if people { 0.55 } else { 0.9 };
            // What flies has no rows at all.
            let high = match what {
                What::Birds
                | What::Petals
                | What::Sparkles
                | What::Eyes
                | What::Clouds
                | What::Grass => 2.2,
                _ => wild,
            };
            let at = [
                start[0] + (i as f32 + 0.5 + shift + x * row.vary * wild) * wide,
                y + back * row.vary * high * gap * k,
            ];
            if !crate::geom::contains(&way.p, at) {
                continue;
            }
            let (grown, angle) = one_of_many(row, scale, lean);
            let far = ((b.y1 - at[1]) / (k * 3.0).max(b.h())).clamp(0.0, 1.0);
            out.push(Item {
                key,
                at,
                size: k * grown,
                angle,
                flip: if what.heads() && row.own.is_empty() {
                    false
                } else {
                    key & 0x100 != 0
                },
                pale: far * 0.5 * row.deep,
                low: false,
                who: who_of(row, i, salt),
                gaze: None,
                order: at[1],
            });
        }
    };
    for way in [1, -1] {
        let (mut j, mut y) = (if way > 0 { 0i32 } else { -1 }, start[1]);
        if way < 0 {
            y -= gap * size(y);
        }
        while (b.y0 - 50.0..=b.y1 + 50.0).contains(&y) && j.abs() < 2000 {
            if y >= b.y0 - 2.0 * gap * mid && y <= b.y1 + 2.0 * gap * mid {
                line(j, y);
            }
            y += way as f32 * (gap * size(y)).max(0.05);
            j += way;
        }
    }
    if out.is_empty() {
        // An outline too narrow for anything still gets one.
        let at = [b.center()[0], b.y1];
        out.push(Item {
            key: row.seed,
            at,
            size: size(at[1]),
            angle: 0.0,
            flip: false,
            pale: 0.0,
            low: false,
            who: row.seed as usize % row.own.len().max(1),
            gaze: None,
            order: at[1],
        });
    }
    out
}

/// How much bigger than usual one is and how it leans, for a chance from -1 to 1.
fn one_of_many(row: &Row, scale: f32, lean: f32) -> (f32, f32) {
    if row.family() == Family::People {
        (1.0 + 0.11 * scale * row.vary, lean * row.vary * 3.0)
    } else {
        let free = row.what.free();
        (
            1.0 + 0.4 * scale * row.vary * free.1,
            lean * row.vary * 7.0 * free.0,
        )
    }
}

/// Things along the line.
fn beside(row: &Row, way: &Way) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    if way.p.len() < 2 {
        let (at, size) = way.at(0.0);
        return vec![Item {
            key: row.seed,
            at,
            size,
            angle: 0.0,
            flip: false,
            pale: row.pale,
            low: false,
            who: row.seed as usize % row.own.len().max(1),
            gaze: None,
            order: 0.0,
        }];
    }
    let (what, rows) = (row.what, row.rows());
    let people = row.family() == Family::People;
    let (step, n) = fitted(row, way, row.step() / row.dense.max(0.1));
    let [a, b] = way.ends();
    // Two passes over the same line: what the row is made of, and bushes under the trees.
    let bushes = matches!(what, What::Leafy | What::Spruce | What::Bare);
    for r in 0..rows + usize::from(bushes) {
        let low = r == rows;
        let r = if low { 0 } else { r };
        let shift = if low { 0.5 } else { (r as f32 * 0.5).fract() };
        let from = ((a / step - shift - 0.5).floor() as i32).max(-1_000_000);
        for i in from..from + ((b - a) / step) as i32 + 3 {
            let cell = turned(i, n);
            let (key, salt) = key_of(row.seed, r as u32, cell, low);
            let mut d = Dice::new(key ^ 0xA5A5);
            let jitter = d.from(-0.5, 0.5)
                * row.vary
                * match what {
                    What::Cars | What::Town => 0.2,
                    What::Birds => 1.1,
                    _ if people => 0.5,
                    _ => 0.75,
                };
            let u = (i as f32 + 0.5 + shift + jitter) * step;
            let (scale, lean, side, keep) = (
                d.from(-1.0, 1.0),
                d.from(-1.0, 1.0),
                d.from(-0.5, 0.5),
                d.one(),
            );
            if u < a || u >= b || low && keep > row.vary * 0.8 {
                continue;
            }
            let (p, k) = way.at(u);
            let dir = way.dir(u, 0.5);
            // The normal on the side away from the viewer; on a line that climbs the page the
            // rows spread to both sides of it.
            let away = if row.turn || dir[0] >= 0.0 {
                [dir[1], -dir[0]]
            } else {
                [-dir[1], dir[0]]
            };
            let back = if low {
                -0.35 + side * 0.4
            } else {
                r as f32 + side * row.vary * 0.6
            };
            let steep = if row.turn { 0.0 } else { dir[1].abs() };
            let mid = back - steep * steep * (rows - 1) as f32 / 2.0;
            let gap = what.behind() * k * mid;
            // Seen from above at an angle, depth is shorter than width.
            let at = add(p, [away[0] * gap * 2.0, away[1] * gap]);
            let far = r as f32 / (rows.max(4) - 1) as f32;
            let (grown, angle) = one_of_many(row, scale, lean);
            let size = k * (1.0 - 0.12 * far) * grown * if low { 0.3 } else { 1.0 };
            out.push(Item {
                key,
                at,
                size,
                angle: angle
                    + if row.turn {
                        dir[1].atan2(dir[0]).to_degrees()
                    } else {
                        0.0
                    },
                // Whoever runs, runs along the stroke.
                flip: if what.heads() {
                    dir[0] < 0.0 && !row.turn
                } else {
                    key & 0x100 != 0
                },
                pale: far * 0.45,
                low,
                who: who_of(row, cell, salt),
                gaze: None,
                order: if row.turn { -back } else { at[1] },
            });
            if out.len() >= 1500 {
                break;
            }
        }
    }
    out
}

// ------------------------------------------------------------------ drawing

/// What the drawings of single things need to know.
pub(crate) struct Art {
    pub look: Look,
    /// Colour of the lines.
    pub ink: Rgb,
    pub tone: Option<Rgb>,
    pub vary: f32,
}

impl Art {
    pub fn drawn(&self) -> bool {
        self.look == Look::Ink
    }
    /// A filled part: white in a drawing with ink only.
    pub fn fill(&self, c: Rgb) -> String {
        crate::assets::hex(if self.look == Look::Ink { WHITE } else { c })
    }
}

pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// Width of the main lines on a thing `size` mm tall, as if big and small ones were drawn with one pen.
pub(crate) fn pen(size: f32) -> f32 {
    let own = (0.0125 * size).max(1e-3);
    own * ((own / 0.95).powf(0.4) * 0.95 / own).clamp(0.4, 1.8)
}

/// Changes every colour of a drawing.
pub(crate) fn repaint(svg: &str, f: impl Fn(Rgb) -> Rgb) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(i) = rest.find('#') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        match rest.get(1..7).and_then(|h| u32::from_str_radix(h, 16).ok()) {
            Some(v) => {
                out += &crate::assets::hex(f([(v >> 16) as u8, (v >> 8) as u8, v as u8]));
                rest = &rest[7..];
            }
            None => {
                out.push('#');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Far rows of a dark crowd end in this colour.
const SHADE: Rgb = [34, 34, 40];

/// The dark greys of a crowd nobody should look at; the lines stay black.
fn grey(c: Rgb, ink: Rgb) -> Rgb {
    if c == ink {
        return c;
    }
    let light = (c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11) / 255.0;
    [(44.0 + light * 124.0).round() as u8; 3]
}

/// The colour of the air between us and far things.
const AIR: Rgb = [226, 236, 244];

/// What a look does to the colours of one thing that is a little pale, being far away.
pub(crate) fn mood(
    look: Look,
    ink: Rgb,
    pale: f32,
    eyes: bool,
    sinks: bool,
) -> impl Fn(Rgb) -> Rgb {
    move |c| match look {
        // Eyes still shine in a silhouette and in the dark.
        Look::Shadow | Look::Grey if eyes && c == WHITE => c,
        Look::Shadow => mix(ink, WHITE, pale * 0.95),
        Look::Grey => mix(grey(c, ink), SHADE, pale * 1.5),
        Look::Ink => c,
        Look::Colour | Look::Dots if sinks => {
            if c == WHITE {
                c
            } else {
                mix(c, SHADE, pale * 1.5)
            }
        }
        Look::Dots if c == ink => c,
        // Lines get paler than the colours, so the front stands out.
        Look::Colour | Look::Dots => mix(c, AIR, pale * if c == ink { 0.75 } else { 0.55 }),
    }
}

/// Draws one of one's own things this many times bigger, standing at [0, 0], in mm.
pub(crate) type Own<'a> = &'a mut dyn FnMut(&Model, f32, Option<Gaze>) -> String;

/// Pictures inside a drawing change their colours too, but only when they are opened:
/// `render::Store` reads the note added to their address.
fn note_pictures(svg: &str, row: &Row, ink: Rgb, pale: f32) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut parts = svg.split(r#"xlink:href="asset:"#);
    out.push_str(parts.next().unwrap_or_default());
    for p in parts {
        out.push_str(r#"xlink:href="asset:"#);
        let (name, rest) = p.split_once('"').unwrap_or((p, ""));
        let wide = rest
            .split_once("width=\"")
            .and_then(|w| w.1.split_once('"'))
            .and_then(|w| w.0.parse::<f32>().ok())
            .unwrap_or(10.0);
        let _ = write!(
            out,
            "{name}^{}.{}.{:.0}.{:.0}\"{rest}",
            row.look as u8,
            &crate::assets::hex(ink)[1..],
            pale * 100.0,
            row.dots / wide.max(0.1) * 1e5
        );
    }
    out
}

/// The things along a line, in mm. `k` is the size in every point of `v`, `see` the part that shows.
pub(crate) fn svg(
    row: &Row,
    ink: Rgb,
    v: &[P],
    k: &[f32],
    see: Option<Rect>,
    keep: bool,
    own: Own,
) -> String {
    if keep && let Some(s) = in_pieces(row, ink, v, k, see, own) {
        return s;
    }
    if row.look != Look::Dots {
        return plain_svg(row, ink, v, k, see, None, own, &mut |s| s);
    }
    plain_svg(row, ink, v, k, see, None, own, &mut |s| {
        crate::raster::toned_part(&s, row.dots, ink).unwrap_or(s)
    })
}

/// The last drawing of a wall or a chain: a pattern asks for the same one many times in a row.
fn same_again(
    row: &Row,
    ink: Rgb,
    v: &[P],
    k: &[f32],
    draw: impl FnOnce() -> String,
) -> std::rc::Rc<str> {
    type Last = (Row, Rgb, Vec<P>, Vec<f32>, std::rc::Rc<str>);
    thread_local! {
        static LAST: std::cell::RefCell<Option<Last>> = const { std::cell::RefCell::new(None) };
    }
    LAST.with_borrow_mut(|last| match last {
        Some(l) if l.0 == *row && l.1 == ink && l.2 == v && l.3 == k => l.4.clone(),
        _ => {
            let s: std::rc::Rc<str> = draw().into();
            *last = Some((row.clone(), ink, v.to_vec(), k.to_vec(), s.clone()));
            s
        }
    })
}

/// The drawing without the lines and circles that lie outside of `r`. Groups stay as they are.
/// A pattern repeats a long wall dozens of times, and every time only a bit of it shows.
fn in_sight(svg: &str, r: Rect) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut depth = 0;
    for tag in svg.split_inclusive('>') {
        if tag.starts_with("<g") {
            depth += 1;
        } else if tag.starts_with("</g") {
            depth -= 1;
        } else if depth == 0 && extent(tag).is_some_and(|b| !b.intersects(&r)) {
            continue;
        }
        out += tag;
    }
    out
}

/// Where a path of absolute points or a circle lies; `None` when that is not simple to say.
fn extent(tag: &str) -> Option<Rect> {
    let value = |name: &str| tag.split_once(name)?.1.split('"').next();
    if !tag.ends_with("/>") || tag.contains("transform=") {
        return None;
    }
    if tag.starts_with("<circle") {
        let n = |name: &str| value(name)?.parse::<f32>().ok();
        let (x, y, r) = (n(" cx=\"")?, n(" cy=\"")?, n(" r=\"")?);
        return Some(Rect::new(x - r, y - r, x + r, y + r));
    }
    if !tag.starts_with("<path") {
        return None;
    }
    let d = value(" d=\"")?;
    if d.contains(|c: char| c.is_ascii_alphabetic() && !"MLQCZz".contains(c)) {
        return None;
    }
    let mut n = (d.split(|c: char| c.is_ascii_alphabetic() || c == ' ' || c == ','))
        .filter(|w| !w.is_empty())
        .map(|w| w.parse::<f32>().ok());
    let mut v: Vec<P> = vec![];
    while let Some(x) = n.next() {
        v.push([x?, n.next()??]);
    }
    (!v.is_empty()).then(|| bbox(&v))
}

/// Where everything stands. A page is drawn in many tiles at a time, and they all ask for the same.
/// The number is different for every other arrangement.
fn known_items(row: &Row, v: &[P], k: &[f32], way: &Way) -> (u64, std::sync::Arc<Vec<Item>>) {
    use std::sync::{Arc, Mutex, OnceLock};
    struct Known {
        row: Row,
        v: Vec<P>,
        k: Vec<f32>,
        number: u64,
        items: Arc<OnceLock<Arc<Vec<Item>>>>,
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static KNOWN: Mutex<Vec<Known>> = Mutex::new(vec![]);
    let (number, cell) = {
        let mut all = KNOWN.lock().unwrap();
        match (all.iter()).position(|x| x.row == *row && x.v == v && x.k == k) {
            Some(i) => (all[i].number, all[i].items.clone()),
            None => {
                if all.len() >= 24 {
                    all.remove(0);
                }
                let items = Arc::<OnceLock<_>>::default();
                let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                all.push(Known {
                    row: row.clone(),
                    v: v.to_vec(),
                    k: k.to_vec(),
                    number,
                    items: items.clone(),
                });
                (number, items)
            }
        }
    };
    (
        number,
        cell.get_or_init(|| Arc::new(items(row, way))).clone(),
    )
}

/// The place one thing of the row takes, with some room.
fn reach(row: &Row, it: &Item) -> Rect {
    let s = it.size;
    // How far one of them reaches: upright ones are higher than they are wide.
    let (side, up, low) = match row.family() {
        _ if row.turn => (row.half().max(0.7) * 1.8, 1.2, 1.2),
        _ if !row.own.is_empty() => (row.half() * 1.6 + 0.3, 1.6, 0.4),
        Family::People => (0.7, 1.6, 0.2),
        _ => (row.what.half().max(0.7) * 1.35, 1.5, 0.2),
    };
    Rect::new(
        it.at[0] - s * side,
        it.at[1] - s * up,
        it.at[0] + s * side,
        it.at[1] + s * low,
    )
}

/// Separate things in groups of neighbours, each read once and kept (`crate::parts`).
fn in_pieces(
    row: &Row,
    ink: Rgb,
    v: &[P],
    k: &[f32],
    see: Option<Rect>,
    own: &mut dyn FnMut(&Model, f32, Option<Gaze>) -> String,
) -> Option<String> {
    const PIECE: usize = 8;
    if !row.loose() {
        return None;
    }
    let way = Way::new(v, k, row.from);
    if way.p.is_empty() {
        return None;
    }
    let (number, all) = known_items(row, v, k, &way);
    let mut out = String::new();
    for (i, some) in all.chunks(PIECE).enumerate() {
        if see.is_some_and(|r| !some.iter().any(|it| reach(row, it).intersects(&r))) {
            continue;
        }
        let from = i * PIECE;
        out += &crate::parts::picture(&("row", number, i, ink), || {
            let only = Some(from..from + some.len());
            plain_svg(row, ink, v, k, None, only, own, &mut |s| {
                if row.look == Look::Dots {
                    crate::raster::toned_part(&s, row.dots, ink).unwrap_or(s)
                } else {
                    s
                }
            })
        })?;
    }
    Some(out)
}

/// `print` gets pieces of the drawing without pictures.
#[allow(clippy::too_many_arguments)]
fn plain_svg(
    row: &Row,
    ink: Rgb,
    v: &[P],
    k: &[f32],
    see: Option<Rect>,
    only: Option<std::ops::Range<usize>>,
    own: Own,
    print: &mut dyn FnMut(String) -> String,
) -> String {
    let way = Way::new(v, k, row.from);
    if way.p.is_empty() {
        return String::new();
    }
    let art = Art {
        look: row.look,
        ink,
        tone: row.tone,
        vary: row.vary,
    };
    let shadow = row.look == Look::Shadow;
    let open = r##"<g stroke-linecap="round" stroke-linejoin="round">"##;
    let mut out = String::from(open);
    // What is ready, when a picture divides the drawing.
    let mut ready = String::new();
    // One's own things are drawn once for every size of the row and then repeated.
    let tallest = row.tallest();
    let big = k.iter().fold(0.05f32, |a, k| a.max(*k));
    let mut known: std::collections::HashMap<(usize, u8, u8), String> = Default::default();
    if row.loose() {
        let all = known_items(row, v, k, &way).1;
        for it in &all[only.unwrap_or(0..all.len())] {
            let s = it.size;
            if see.is_some_and(|r| !reach(row, it).intersects(&r)) {
                continue;
            }
            if let Some(m) = row.own.get(it.who) {
                // Ten steps of paleness are enough, and fewer drawings are made.
                let step = (it.pale * 10.0).round() as u8;
                let pale = step as f32 / 10.0;
                let key = (it.who, step, it.gaze.map_or(99, |g| g.key()));
                let one = known.entry(key).or_insert_with(|| {
                    let s = own(m, big / tallest, it.gaze);
                    let s = if row.look == Look::Ink {
                        repaint(&s, |c| {
                            if crate::raster::light(c) > 0.42 {
                                WHITE
                            } else {
                                ink
                            }
                        })
                    } else if row.look == Look::Colour && step == 0 {
                        return s;
                    } else {
                        repaint(&s, mood(row.look, ink, pale, false, false))
                    };
                    note_pictures(&s, row, ink, pale)
                });
                let picture = one.contains("<image");
                if picture && row.look == Look::Dots {
                    ready += &print(std::mem::replace(&mut out, open.into()) + "</g>");
                }
                let _ = write!(
                    out,
                    r##"<g transform="translate({:.3} {:.3}) rotate({:.2}) scale({}{:.5} {:.5})">{one}</g>"##,
                    it.at[0],
                    it.at[1],
                    it.angle,
                    if m.flips(it.flip) { "-" } else { "" },
                    s / big,
                    s / big
                );
                if picture && row.look == Look::Dots {
                    ready += &(std::mem::replace(&mut out, open.into()) + "</g>");
                }
                continue;
            }
            let one = crate::scenery::draw(row.what, it, &art);
            let eyes = matches!(row.what, What::Stares | What::Eyes);
            let same = row.look == Look::Ink
                || it.pale == 0.0 && matches!(row.look, Look::Colour | Look::Dots);
            let one = if same {
                one
            } else {
                repaint(&one, mood(row.look, ink, it.pale, eyes, row.what.sinks()))
            };
            let _ = write!(
                out,
                r##"<g transform="translate({:.3} {:.3}) rotate({:.2}) scale({}{:.5} {:.5})">{one}</g>"##,
                it.at[0],
                it.at[1],
                it.angle,
                if it.flip { "-" } else { "" },
                s / 100.0,
                s / 100.0
            );
        }
    } else {
        let way = if way.p.len() < 2 {
            // One click gives a short piece.
            let (p, k) = way.at(0.0);
            Way::new(&[sub(p, [k, 0.0]), add(p, [k, 0.0])], &[k, k], row.from)
        } else {
            way
        };
        // A wall hundreds of times longer than high is a scribble of tiny bricks nobody can see.
        let mut row = row.clone();
        row.dense = row.dense.min((600.0 / way.total().max(1.0)).max(0.3));
        let whole = same_again(&row, ink, v, k, || crate::masonry::draw(&row, &way, &art));
        let one = match see {
            Some(r) => in_sight(&whole, r.grow(big * 0.5)),
            None => whole.to_string(),
        };
        if shadow {
            // The bricks can still be made out, only just.
            out += &repaint(&one, |c| {
                let light = c.iter().map(|v| *v as f32).sum::<f32>() / 765.0;
                mix(ink, WHITE, if c == ink { 0.0 } else { 0.08 + light * 0.2 })
            });
        } else if row.look == Look::Grey {
            out += &repaint(&one, |c| grey(c, ink));
        } else {
            out += &one;
        }
    }
    ready + &print(out + "</g>")
}

/// Drawing by hand trembles, and a wall or a crowd should not repeat it: a calmer line.
pub fn calm(v: &[P], size: f32) -> Vec<P> {
    if v.len() < 4 {
        return v.to_vec();
    }
    let long: f32 = v.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    let step = (size * 0.07).max(0.15).max(long / 1500.0);
    let e = crate::draw::even(v, step);
    let closed = len(sub(e[0], e[e.len() - 1])) < size * 0.35 && long > size * 3.0;
    let n = e.len() as i32;
    let r = ((size * 0.42 / step).round() as i32).clamp(1, 12);
    let mut out: Vec<P> = (0..n)
        .map(|i| {
            // Near the ends of an open line there is less to look at, and the ends stay.
            let r = if closed { r } else { r.min(i).min(n - 1 - i) };
            let (mut sum, mut all) = ([0.0; 2], 0.0);
            for j in -r..=r {
                let w = 1.0 - (j as f32 / (r + 1) as f32).powi(2);
                let at = if closed {
                    (i + j).rem_euclid(n - 1)
                } else {
                    i + j
                };
                sum = add(sum, mul(e[at as usize], w));
                all += w;
            }
            mul(sum, 1.0 / all)
        })
        .collect();
    if closed {
        // The ends of a ring meet.
        let m = out.len() - 1;
        out[m] = out[0];
    }
    out
}

// ------------------------------------------------------------------ on the page

impl StrokeObj {
    /// The size of the things in `n` places spread evenly over the line.
    fn sizes(&self, n: usize) -> Vec<f32> {
        let w = self.widths(n);
        (0..n)
            .map(|i| self.width * w.get(i).copied().unwrap_or(1.0))
            .collect()
    }
}

impl Object {
    pub fn row(&self) -> Option<&Row> {
        match &self.kind {
            Kind::Stroke(s) => s.row.as_deref(),
            _ => None,
        }
    }

    /// Makes the frame as big as the things, after a change of the line or of their size.
    pub fn fit_row(&mut self) {
        let size = self.size;
        let Kind::Stroke(s) = &mut self.kind else {
            return;
        };
        let Some(row) = &s.row else { return };
        let v: Vec<P> = s
            .pts
            .iter()
            .map(|p| [p[0] * size[0], p[1] * size[1]])
            .collect();
        if v.is_empty() {
            return;
        }
        let k = s.sizes(v.len());
        let single = v.len() < 2 && !row.loose();
        let b = if single {
            row.room(&[sub(v[0], [k[0], 0.0]), add(v[0], [k[0], 0.0])], |_| k[0])
        } else {
            row.room(&v, |i| k[i])
        };
        let (c, new) = (b.center(), [b.w().max(0.2), b.h().max(0.2)]);
        s.pts = v
            .iter()
            .map(|p| [(p[0] - c[0]) / new[0], (p[1] - c[1]) / new[1]])
            .collect();
        let x = if self.mirrored() { -c[0] } else { c[0] };
        self.pos = self.to_page([x, c[1]]);
        self.size = new;
    }

    /// The point of the ground under what stands at `at`, when this is a row of standing things.
    /// The rubber touches a tree by its crown too.
    pub fn foot_under(&self, at: P) -> P {
        let Kind::Stroke(s) = &self.kind else {
            return at;
        };
        if s.row.as_ref().is_none_or(|r| !r.upright()) || self.rot != 0.0 {
            return at;
        }
        let v = self.line_points();
        if let [only] = v[..] {
            return if self.hit(at) { only } else { at };
        }
        let k = s.sizes(v.len());
        let mut best: Option<P> = None;
        for (i, w) in v.windows(2).enumerate() {
            let (lo, hi) = (w[0][0].min(w[1][0]), w[0][0].max(w[1][0]));
            if at[0] < lo - 1e-3 || at[0] > hi + 1e-3 {
                continue;
            }
            let t = if hi - lo < 1e-4 {
                0.0
            } else {
                (at[0] - w[0][0]) / (w[1][0] - w[0][0])
            };
            let p = lerp(w[0], w[1], t);
            let up = p[1] - at[1];
            // The nearest to the viewer covers the others.
            if (0.0..=k[i]).contains(&up) && best.is_none_or(|b| p[1] > b[1]) {
                best = Some(p);
            }
        }
        best.unwrap_or(at)
    }

    /// Remembers in a piece of a cut line where on the old one it starts, so that its things stay.
    pub fn row_piece(&mut self, old: &Object) {
        let (Kind::Stroke(a), Some(first)) = (&old.kind, self.raw_points().first().copied()) else {
            return;
        };
        let Some(row) = &a.row else { return };
        let v = old.line_points();
        let way = Way::new(&v, &a.sizes(v.len()), row.from);
        let near = (0..way.p.len().max(1) - 1)
            .map(|i| {
                let d = sub(way.p[i + 1], way.p[i]);
                let l = crate::geom::dot(d, d).max(1e-9);
                let t = (crate::geom::dot(sub(first, way.p[i]), d) / l).clamp(0.0, 1.0);
                let p = lerp(way.p[i], way.p[i + 1], t);
                (len(sub(first, p)), way.u[i] + (way.u[i + 1] - way.u[i]) * t)
            })
            .min_by(|x, y| x.0.total_cmp(&y.0));
        let round = if way.closed && row.round == 0.0 {
            way.total()
        } else {
            row.round
        };
        let mut by = sub(old.to_local(old.raw_points()[0]), old.to_local(first));
        if old.mirrored() {
            by[0] = -by[0];
        }
        if let (Kind::Stroke(s), Some((_, u))) = (&mut self.kind, near)
            && let Some(r) = &mut s.row
        {
            (r.from, r.round) = (u, round);
            // What is measured from the first point stays where it was.
            for g in &mut r.gaps {
                (g[0], g[1]) = (g[0] + by[0], g[1] + by[1]);
            }
            r.focus = add(r.focus, by);
        }
        self.fit_row();
    }

    /// A place on the page measured from the first point of the line, in mm.
    fn past_start(&self, at: P) -> P {
        let Some(first) = self.raw_points().first().copied() else {
            return [0.0; 2];
        };
        let d = sub(self.to_local(at), self.to_local(first));
        [if self.mirrored() { -d[0] } else { d[0] }, d[1]]
    }

    /// What the things of this row look at or run from, on the page.
    pub fn row_focus(&self) -> Option<P> {
        let r = self.row().filter(|r| r.react != React::None && r.aware())?;
        let first = self.to_local(*self.raw_points().first()?);
        let x = if self.mirrored() { -1.0 } else { 1.0 };
        Some(self.to_page([first[0] + r.focus[0] * x, first[1] + r.focus[1]]))
    }

    pub fn set_row_focus(&mut self, at: P) {
        let p = self.past_start(at);
        if let Kind::Stroke(s) = &mut self.kind
            && let Some(r) = &mut s.row
        {
            // Zero means that nobody has chosen the place yet.
            r.focus = if p == [0.0; 2] { [0.01, 0.0] } else { p };
        }
    }

    /// Lets the row know who stands near it. True when something has changed.
    pub fn heed(&mut self, near: &[&Object], middle: P) -> bool {
        let Some(row) = self.row() else { return false };
        let asks = row.shy && row.loose();
        let lost = row.react != React::None && row.aware() && row.focus == [0.0; 2];
        if !asks && !lost && row.gaps.is_empty() {
            return false;
        }
        let mine = near.iter().position(|o| o.id == self.id);
        let heroes: Vec<(Rect, bool)> = (near.iter().enumerate())
            .filter(|(_, o)| {
                o.visible
                    && (crate::aim::speaks(o)
                        || matches!(&o.kind, Kind::Solid(s) if s.who.is_some()))
            })
            .map(|(i, o)| (crate::own::body(o), mine.is_some_and(|m| i < m)))
            .collect();
        let gaps: Vec<[f32; 4]> = if asks {
            heroes
                .iter()
                .filter(|(b, _)| b.intersects(&self.bounds()))
                .map(|(b, under)| {
                    // Whoever is drawn over a character would hide its head.
                    let tall = b.h() * if *under { 1.35 } else { 1.0 };
                    let p = self.past_start([b.center()[0], b.y1]);
                    // A hundredth of a millimetre does not count as a change.
                    [p[0], p[1], b.w() / 2.0, tall].map(|v| (v * 100.0).round() / 100.0)
                })
                .collect()
        } else {
            vec![]
        };
        if lost {
            let at = heroes
                .first()
                .map_or(middle, |(b, _)| [b.center()[0], b.y0 + b.h() * 0.2]);
            self.set_row_focus(at);
        }
        let Kind::Stroke(s) = &mut self.kind else {
            return false;
        };
        let Some(r) = &mut s.row else { return false };
        let new = r.gaps != gaps;
        r.gaps = gaps;
        new || lost
    }

    /// Takes the things near `at` out of an area; `all` of them when one is touched.
    /// None when nothing is there.
    pub fn rub_area(&self, at: P, r: f32, all: bool) -> Option<Option<Object>> {
        let Kind::Stroke(s) = &self.kind else {
            return None;
        };
        let row = s.row.as_deref().filter(|r| r.fills())?;
        let v = self.line_points();
        let way = Way::new(&v, &s.sizes(v.len()), row.from);
        let list = items(row, &way);
        let half = row.half();
        let under = |it: &Item| {
            (it.at[0] - at[0]).abs() < it.size * half
                && (it.at[1] - it.size..=it.at[1]).contains(&at[1])
        };
        // The one in front, and everybody whose middle is under the rubber.
        let front = list.iter().rev().find(|i| under(i)).map(|i| i.key);
        let mut keys: Vec<u32> = (list.iter())
            .filter(|i| len(sub(add(i.at, [0.0, -i.size * 0.5]), at)) < r)
            .map(|i| i.key)
            .collect();
        keys.extend(front);
        if keys.is_empty() {
            return None;
        }
        if all || list.iter().all(|i| keys.contains(&i.key)) {
            return Some(None);
        }
        let mut new = self.clone();
        if let Kind::Stroke(s) = &mut new.kind
            && let Some(r) = &mut s.row
        {
            r.gone.extend(keys);
            r.gone.sort_unstable();
            r.gone.dedup();
        }
        Some(Some(new))
    }

    /// Every tree or person of a row as an object of its own, from the farthest.
    pub fn row_apart(&self) -> Vec<Object> {
        let Kind::Stroke(s) = &self.kind else {
            return vec![];
        };
        let Some(row) = s.row.as_deref().filter(|r| r.loose()) else {
            return vec![];
        };
        let v = self.line_points();
        let way = Way::new(&v, &s.sizes(v.len()), row.from);
        if way.p.len() < 2 && !row.cast() && row.own.is_empty() {
            return vec![];
        }
        let art = Art {
            look: row.look,
            ink: s.color,
            tone: row.tone,
            vary: row.vary,
        };
        // On a mirrored row left and right are swapped.
        let mut row = row.clone();
        if self.mirrored() {
            row.gaps.iter_mut().for_each(|g| g[0] = -g[0]);
            row.focus[0] = -row.focus[0];
        }
        let row = &row;
        if !row.own.is_empty() {
            let tallest = row.tallest();
            return items(row, &way)
                .into_iter()
                .flat_map(|it| {
                    let m = &row.own[it.who];
                    let flip = it.flip != self.mirrored();
                    let mut v = m.stand(it.at, it.size / tallest, it.angle, flip);
                    let group = if v.len() > 1 { new_id() } else { 0 };
                    for o in &mut v {
                        crate::own::dress(o, row.look, s.color, it.gaze);
                        (o.id, o.group, o.pop) = (new_id(), group, self.pop);
                        o.opacity *= self.opacity;
                        o.loose = self.loose.clone();
                    }
                    v
                })
                .collect();
        }
        items(row, &way)
            .into_iter()
            .map(|it| {
                let flip = it.flip != self.mirrored();
                // A character has no silhouette and no greys.
                let mut o =
                    if row.cast() && !matches!(row.look, Look::Shadow | Look::Grey | Look::Dots) {
                        let who: CharSpec = crate::scenery::person(row.what, it.key, &art, it.gaze);
                        let f = crate::assets::frame(&who);
                        let k = it.size / crate::scenery::TALL;
                        let up = mul([0.0, -crate::scenery::FEET], k);
                        let mut o = Object::new(
                            "Character",
                            add(it.at, crate::pose::around(up, [0.0; 2], it.angle)),
                            [f.0 * k, f.1 * k],
                            Kind::Character(who),
                        );
                        o.flip = flip;
                        o.rot = it.angle;
                        o
                    } else {
                        let one = Row {
                            what: if it.low { What::Leafy } else { row.what },
                            seed: it.key,
                            deep: 0.0,
                            turn: false,
                            from: 0.0,
                            round: 0.0,
                            pale: it.pale,
                            area: false,
                            gone: vec![],
                            shy: false,
                            gaps: vec![],
                            focus: sub(add(v[0], row.focus), it.at),
                            ..row.clone()
                        };
                        let mut o = Object::drawn(
                            row.what.name(),
                            StrokeObj {
                                width: it.size,
                                color: s.color,
                                row: Some(Box::new(one)),
                                ..StrokeObj::default()
                            },
                            &[it.at],
                            &[],
                        );
                        o.flip = flip;
                        // It turns around its foot, not around its middle.
                        o.rot = it.angle;
                        let foot = o.raw_points()[0];
                        o.pos = add(o.pos, sub(it.at, foot));
                        o
                    };
                (o.opacity, o.pop, o.sketch) = (self.opacity, self.pop, self.sketch.clone());
                o.loose = self.loose.clone();
                o
            })
            .collect()
    }
}

impl What {
    pub fn name(self) -> &'static str {
        What::ALL
            .iter()
            .find(|w| w.0 == self)
            .map_or("Stroke", |w| w.1)
    }
}

/// Another seed, for the next stroke or another version.
pub fn next_seed(seed: u32) -> u32 {
    hash(seed, 0x51ED, 1) & 0x7FFF_FFFF
}

/// Things along a line given on the page. `wide` are sizes in its points as parts of `size`.
pub fn along(row: &Row, size: f32, ink: Rgb, v: &[P], wide: &[f32], sharp: bool) -> Object {
    let mut o = Object::drawn(
        row.name(),
        StrokeObj {
            width: size,
            color: ink,
            sharp,
            row: Some(Box::new(row.clone())),
            wide: wide.to_vec(),
            ..StrokeObj::default()
        },
        v,
        &[],
    );
    o.fit_row();
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> Vec<P> {
        (0..n)
            .map(|i| [10.0 + i as f32 * 1.5, 60.0 + (i as f32 * 0.07).sin() * 9.0])
            .collect()
    }

    fn on(o: &Object) -> Vec<Item> {
        let Kind::Stroke(s) = &o.kind else {
            return vec![];
        };
        let v = o.line_points();
        items(
            s.row.as_ref().unwrap(),
            &Way::new(&v, &s.sizes(v.len()), s.row.as_ref().unwrap().from),
        )
    }

    fn far(a: &[Item], b: &[Item]) -> usize {
        a.iter()
            .filter(|x| {
                !b.iter()
                    .any(|y| x.key == y.key && len(sub(x.at, y.at)) < 0.4)
            })
            .count()
    }

    #[test]
    fn a_longer_stroke_keeps_what_was_drawn() {
        let row = Row::new(What::Crowd);
        let a = along(&row, 25.0, BLACK, &calm(&line(80), 25.0), &[], false);
        let b = along(&row, 25.0, BLACK, &calm(&line(110), 25.0), &[], false);
        let (a, b) = (on(&a), on(&b));
        assert!(b.len() > a.len() + 5 && a.len() > 15);
        // Only at the very end, where the line was still being smoothed, may someone move.
        assert!(far(&a, &b) <= 3, "{} of {}", far(&a, &b), a.len());
    }

    #[test]
    fn rubbing_leaves_the_others_in_their_places() {
        for closed in [false, true] {
            let v = if closed {
                (0..=90)
                    .map(|i| (i % 90) as f32 / 90.0 * std::f32::consts::TAU)
                    .map(|t| [100.0 + t.cos() * 60.0, 90.0 + t.sin() * 30.0])
                    .collect()
            } else {
                line(110)
            };
            let o = along(&Row::new(What::Leafy), 20.0, BLACK, &v, &[], false);
            let all = on(&o);
            let v = o.line_points();
            let mut left = vec![];
            for (p, _) in crate::draw::rub(&v, v[v.len() / 3], 8.0).unwrap() {
                let mut n = o.clone();
                n.redraw(&p, &[]);
                n.row_piece(&o);
                left.extend(on(&n));
            }
            assert!(left.len() < all.len() && left.len() > all.len() / 2);
            assert!(
                far(&left, &all) <= 1,
                "{closed} {} of {}",
                far(&left, &all),
                left.len()
            );
        }
    }

    #[test]
    fn the_same_kind_never_stands_twice_in_a_row() {
        for seed in 0..20 {
            let v: Vec<u32> = (-60..60).map(|i| dealt(i, 13, seed)).collect();
            assert!(v.windows(2).all(|w| w[0] != w[1]));
        }
    }

    #[test]
    fn some_things_go_where_the_stroke_goes() {
        for (what, _) in What::ALL.iter().filter(|w| w.0.heads()) {
            let (right, mut left) = (line(30), line(30));
            left.reverse();
            let row = Row::new(*what);
            let flips = |v: &[P]| {
                let way = Way::new(v, &vec![what.size(); v.len()], 0.0);
                items(&row, &way).iter().map(|i| i.flip).collect::<Vec<_>>()
            };
            assert!(flips(&right).iter().all(|f| !f), "{what:?}");
            assert!(flips(&left).iter().all(|f| *f), "{what:?}");
        }
    }

    #[test]
    fn outlines_are_black_and_white() {
        for (what, name) in What::ALL {
            let mut row = Row::new(*what);
            (row.look, row.vary) = (Look::Ink, 1.0);
            let v = line(40);
            let o = svg(
                &row,
                BLACK,
                &v,
                &vec![what.size(); v.len()],
                None,
                false,
                &mut |_, _, _| String::new(),
            );
            let mut seen = std::collections::BTreeSet::new();
            repaint(&o, |c| c).match_indices('#').for_each(|(i, _)| {
                seen.insert(o[i + 1..i + 7].to_lowercase());
            });
            seen.remove("ffffff");
            seen.remove(&crate::assets::hex(BLACK)[1..]);
            assert!(seen.is_empty(), "{name}: {seen:?}");
            let o = o.replace(r#"fill-opacity="0""#, "");
            assert!(!o.contains("opacity"), "{name}");
        }
    }

    #[test]
    fn the_frame_holds_the_whole_drawing() {
        let store = crate::render::Store::default();
        for (what, name) in What::ALL {
            for turn in [false, true] {
                let row = Row {
                    turn,
                    vary: 1.0,
                    deep: 1.0,
                    ..Row::new(*what)
                };
                let o = along(&row, 20.0, BLACK, &line(60), &[], false);
                let mut p = Page::print("", 160.0, 160.0);
                (p.panels, p.bleed) = (vec![], 0.0);
                let b = o.bounds().grow(1.5);
                p.objects = vec![o];
                let pm = store.render(&p, p.trim(), 2.0, false).unwrap();
                let out = pm
                    .pixels()
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| {
                        let q = [(i % 320) as f32 / 2.0, (i / 320) as f32 / 2.0];
                        c.red() < 128 && !crate::geom::contains(&b.poly(), q)
                    })
                    .count();
                assert_eq!(out, 0, "{name} {turn}");
            }
        }
    }

    #[test]
    fn strange_lines_can_be_drawn() {
        let store = crate::render::Store::default();
        let lines: [Vec<P>; 7] = [
            vec![[50.0, 50.0]],
            vec![[50.0, 50.0], [50.0, 50.0]],
            vec![[50.0, 50.0], [50.01, 50.0]],
            vec![[50.0, 90.0], [50.0, 10.0]],
            vec![[50.0, 10.0], [50.0, 90.0], [50.0, 10.0]],
            vec![
                [10.0, 10.0],
                [90.0, 10.0],
                [90.0, 90.0],
                [10.0, 90.0],
                [10.0, 10.0],
            ],
            (0..400)
                .map(|i| i as f32)
                .map(|i| [50.0 + (i * 1.7).sin() * 40.0, 50.0 + (i * 2.3).cos() * 40.0])
                .collect(),
        ];
        // Every kind on its own thread: the whole set takes a while.
        std::thread::scope(|s| {
            for (what, name) in What::ALL {
                let (store, lines) = (&store, &lines);
                s.spawn(move || {
                    for (i, v) in lines.iter().enumerate() {
                        for (size, look) in [
                            (0.5, Look::Colour),
                            (18.0, Look::Ink),
                            (120.0, Look::Shadow),
                        ] {
                            let mut row = Row::new(*what);
                            (row.look, row.dense, row.turn) = (look, 2.5, i % 2 == 1);
                            let mut o = along(&row, size, BLACK, v, &[], i == 5);
                            let mut p = Page::print("", 100.0, 100.0);
                            o.rot = 20.0;
                            p.objects = vec![o.clone()];
                            let t = std::time::Instant::now();
                            assert!(
                                store.render(&p, p.trim(), 1.0, false).is_ok(),
                                "{name} {i} {size}"
                            );
                            assert!(
                                t.elapsed().as_secs() < 60,
                                "{name} {i} {size} {:?}",
                                t.elapsed()
                            );
                            // Fitting the frame again changes nothing.
                            let (at, was) = (o.pos, o.size);
                            o.fit_row();
                            assert!(
                                len(sub(at, o.pos)) < 0.05 && len(sub(was, o.size)) < 0.05,
                                "{name} {i}"
                            );
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn a_row_survives_the_file_and_old_lines_have_none() {
        let o = along(&Row::new(What::Chain), 6.0, BLACK, &line(20), &[], false);
        let s = serde_json::to_string(&o).unwrap();
        assert!(serde_json::from_str::<Object>(&s).unwrap() == o);
        let plain = serde_json::to_string(&StrokeObj::default()).unwrap();
        assert!(!plain.contains("row"));
    }

    #[test]
    fn a_growing_area_keeps_what_already_stands_in_it() {
        for what in [What::Crowd, What::Leafy, What::Petals] {
            let row = Row {
                area: true,
                ..Row::new(what)
            };
            let at = |n: usize| {
                let v: Vec<P> = (0..n)
                    .map(|i| i as f32 / 100.0 * std::f32::consts::TAU)
                    .map(|t| [100.0 + t.cos() * 70.0, 100.0 + t.sin() * 50.0])
                    .collect();
                items(&row, &Way::new(&v, &vec![what.size() * 0.5; n], 0.0))
            };
            let (a, b) = (at(60), at(99));
            assert!(a.len() > 8 && b.len() > a.len() + 4, "{what:?} {}", a.len());
            assert_eq!(far(&a, &b), 0, "{what:?}");
            // And nothing outside.
            assert!(
                b.iter()
                    .all(|i| { ((i.at[0] - 100.0) / 71.0).hypot((i.at[1] - 100.0) / 51.0) < 1.0 })
            );
        }
    }

    #[test]
    fn a_screentone_has_only_ink_and_paper() {
        for (what, name) in What::ALL {
            let row = Row {
                look: Look::Dots,
                ..Row::new(*what)
            };
            let v = line(40);
            let o = svg(
                &row,
                BLACK,
                &v,
                &vec![what.size(); v.len()],
                None,
                false,
                &mut |_, _, _| String::new(),
            );
            repaint(&o, |c| {
                assert!(c == WHITE || c == BLACK, "{name} {c:?}");
                c
            });
            assert!(o.contains("<path"), "{name}");
        }
    }

    #[test]
    fn a_part_of_a_long_row_looks_like_the_whole() {
        // The same pixels, whether the rest of the row was left out or not.
        let store = crate::render::Store::default();
        let see = Rect::new(60.0, 10.0, 90.0, 40.0);
        for (what, name) in What::ALL {
            let row = Row::new(*what);
            if row.loose() {
                continue;
            }
            let v: Vec<P> = (0..60)
                .map(|i| i as f32 / 59.0)
                .map(|t| [t * 200.0, 30.0 + (t * 15.0).sin() * 12.0])
                .collect();
            let k = vec![what.size() * 0.7; v.len()];
            let draw = |see| {
                svg(&row, BLACK, &v, &k, see, false, &mut |_, _, _| {
                    String::new()
                })
            };
            let picture = |s: &str| {
                let s = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="60 10 30 30">{s}</svg>"##
                );
                let mut pm = resvg::tiny_skia::Pixmap::new(120, 120).unwrap();
                resvg::render(
                    &store.tree(&s, true).unwrap(),
                    Default::default(),
                    &mut pm.as_mut(),
                );
                pm
            };
            let (whole, part) = (draw(None), draw(Some(see)));
            assert!(part.len() < whole.len(), "{name}");
            let (a, b) = (picture(&whole), picture(&part));
            assert!(a.data() == b.data(), "{name}");
        }
    }
}
