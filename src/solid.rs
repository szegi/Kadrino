//! Three-dimensional figures: a jointed mannequin and simple solids, turned freely and drawn as vectors.
use crate::geom::{bbox, len, sub};
use crate::model::*;
use crate::pose::{Hand, Joint};
pub use crate::puppet::Reach;
use crate::puppet::{self, Joints, Sizes, cross, dot, minus, plus, swing, times, unit};
use crate::trace::{self, V};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Figure {
    #[default]
    Person,
    Box,
    Ball,
    Cylinder,
    Cone,
    Pyramid,
    Stairs,
    House,
}

impl Figure {
    pub const ALL: [(Figure, &'static str); 8] = [
        (Figure::Person, "Mannequin"),
        (Figure::Box, "Cuboid"),
        (Figure::Ball, "Sphere"),
        (Figure::Cylinder, "Cylinder"),
        (Figure::Cone, "Cone"),
        (Figure::Pyramid, "Pyramid"),
        (Figure::Stairs, "Stairs"),
        (Figure::House, "House"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Build {
    #[default]
    Man,
    Woman,
    Child,
    Hero,
}

impl Build {
    pub const ALL: [(Build, &'static str); 4] = [
        (Build::Man, "Man"),
        (Build::Woman, "Woman"),
        (Build::Child, "Child"),
        (Build::Hero, "Superhero"),
    ];
}

/// Takes outlines, their colour and how solid it is.
type Put<'a> = &'a mut dyn FnMut(&[Vec<P>], Rgb, f32);

crate::assets::names!(Style { Volume = "3D", Drawn = "Drawing in colour", Contour = "Outline" });

/// Directions of the parts of the body: x to the figure's left on the drawing, y down, z forward.
pub struct Pose {
    pub name: &'static str,
    /// From the hips to the neck, and from the neck to the top of the head.
    torso: V,
    head: V,
    /// Turn of the shoulders against the hips, in degrees.
    twist: f32,
    arms: [[V; 2]; 2],
    legs: [[V; 2]; 2],
}

const DOWN: V = [0.0, 1.0, 0.0];
const UP: V = [0.0, -1.0, 0.0];

pub const POSES: [Pose; 12] = [
    Pose {
        name: "Standing",
        torso: UP,
        head: UP,
        twist: 0.0,
        arms: [
            [[-0.18, 1.0, 0.0], [-0.08, 1.0, 0.12]],
            [[0.18, 1.0, 0.0], [0.08, 1.0, 0.12]],
        ],
        legs: [[[-0.08, 1.0, 0.0], DOWN], [[0.08, 1.0, 0.0], DOWN]],
    },
    Pose {
        name: "Arms spread",
        torso: UP,
        head: UP,
        twist: 0.0,
        arms: [[[-1.0, 0.0, 0.0]; 2], [[1.0, 0.0, 0.0]; 2]],
        legs: [[[-0.12, 1.0, 0.0]; 2], [[0.12, 1.0, 0.0]; 2]],
    },
    Pose {
        name: "Walking",
        torso: [0.0, -1.0, 0.06],
        head: UP,
        twist: 10.0,
        arms: [
            [[-0.15, 1.0, -0.5], [-0.05, 1.0, -0.1]],
            [[0.15, 1.0, 0.4], [0.0, 0.9, 0.7]],
        ],
        legs: [
            [[0.0, 1.0, 0.5], [0.0, 1.0, 0.1]],
            [[0.0, 1.0, -0.3], [0.0, 1.0, -0.65]],
        ],
    },
    Pose {
        name: "Running",
        torso: [0.0, -1.0, 0.32],
        head: [0.0, -1.0, 0.12],
        twist: 22.0,
        arms: [
            [[-0.25, 0.7, -0.9], [-0.05, 0.9, 0.6]],
            [[0.2, 0.7, 0.8], [-0.2, -0.6, 0.9]],
        ],
        legs: [
            [[0.0, 0.55, 1.0], [0.0, 1.0, -0.35]],
            [[0.0, 1.0, -0.6], [0.0, 0.1, -1.0]],
        ],
    },
    Pose {
        name: "Sitting",
        torso: UP,
        head: UP,
        twist: 0.0,
        arms: [
            [[-0.15, 1.0, 0.25], [0.1, 0.45, 1.0]],
            [[0.15, 1.0, 0.25], [-0.1, 0.45, 1.0]],
        ],
        legs: [[[-0.18, 0.05, 1.0], DOWN], [[0.18, 0.05, 1.0], DOWN]],
    },
    Pose {
        name: "Jumping",
        torso: [0.0, -1.0, 0.1],
        head: [0.0, -1.0, 0.0],
        twist: 0.0,
        arms: [
            [[-0.8, -0.8, 0.1], [-0.3, -1.0, 0.1]],
            [[0.8, -0.8, 0.1], [0.3, -1.0, 0.1]],
        ],
        legs: [
            [[-0.45, 0.7, 0.7], [-0.1, 0.8, -0.8]],
            [[0.45, 1.0, 0.0], [0.15, 0.8, -0.8]],
        ],
    },
    Pose {
        name: "Punching",
        torso: [0.0, -1.0, 0.18],
        head: [0.0, -1.0, 0.1],
        twist: -32.0,
        arms: [
            [[-0.1, 0.05, 1.0], [0.05, 0.0, 1.0]],
            [[0.5, 0.9, -0.1], [-0.45, -0.7, 0.6]],
        ],
        legs: [
            [[-0.25, 0.8, 0.75], [0.0, 1.0, -0.15]],
            [[0.3, 1.0, -0.55], [0.1, 1.0, -0.6]],
        ],
    },
    Pose {
        name: "Pointing",
        torso: UP,
        head: [0.12, -1.0, 0.0],
        twist: 0.0,
        arms: [
            [[-0.45, 0.9, 0.0], [0.7, 0.65, 0.35]],
            [[1.0, -0.15, 0.3], [1.0, -0.2, 0.3]],
        ],
        legs: [[[-0.14, 1.0, 0.0], DOWN], [[0.14, 1.0, 0.05], DOWN]],
    },
    Pose {
        name: "Thinking",
        torso: [0.0, -1.0, 0.05],
        head: [0.08, -1.0, 0.14],
        twist: 0.0,
        arms: [
            [[-0.2, 1.0, 0.3], [0.9, 0.1, 0.5]],
            [[0.1, 1.0, 0.45], [-0.4, -1.0, 0.35]],
        ],
        legs: [[[-0.1, 1.0, 0.0], DOWN], [[0.12, 1.0, 0.1], DOWN]],
    },
    Pose {
        name: "Kneeling",
        torso: UP,
        head: UP,
        twist: 0.0,
        arms: [
            [[-0.2, 1.0, 0.3], [0.05, 0.5, 1.0]],
            [[0.2, 1.0, 0.0], [0.05, 1.0, 0.2]],
        ],
        legs: [
            [[-0.1, 0.0, 1.0], DOWN],
            [[0.1, 1.0, 0.0], [0.0, 0.05, -1.0]],
        ],
    },
    Pose {
        name: "Flying",
        torso: [0.0, -0.25, 1.0],
        head: [0.0, -0.75, 0.75],
        twist: 0.0,
        arms: [
            [[-0.1, -0.1, 1.0], [0.0, -0.1, 1.0]],
            [[0.25, 0.4, -0.9], [0.0, 0.2, -1.0]],
        ],
        legs: [
            [[-0.06, 0.25, -1.0]; 2],
            [[0.06, 0.3, -1.0], [0.0, -0.3, -1.0]],
        ],
    },
    Pose {
        name: "Lying",
        torso: [0.0, 0.0, -1.0],
        head: [0.0, -0.1, -1.0],
        twist: 0.0,
        arms: [
            [[-0.35, 0.05, 1.0], [-0.1, 0.05, 1.0]],
            [[0.35, 0.05, 1.0], [0.1, 0.05, 1.0]],
        ],
        legs: [[[-0.1, 0.0, 1.0]; 2], [[0.1, 0.0, 1.0]; 2]],
    },
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Solid {
    pub figure: Figure,
    /// Width, height and depth.
    pub dims: V,
    /// Turn to the side, tilt to see from above, and lean, in degrees.
    pub turn: V,
    /// Strength of the perspective, 0..1.
    pub depth: f32,
    pub color: Rgb,
    pub shade: bool,
    /// Thickness of the outline in mm; 0 means none.
    pub line: f32,
    pub pose: usize,
    pub build: Build,
    /// A pose set by hand; it covers the ready one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joints: Option<Joints>,
    /// A character in place of the mannequin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<Box<crate::assets::CharSpec>>,
    /// How a character is shown.
    #[serde(skip_serializing_if = "is_volume")]
    pub style: Style,
}

fn is_volume(s: &Style) -> bool {
    *s == Style::Volume
}

impl Default for Solid {
    fn default() -> Self {
        Solid {
            figure: Figure::Person,
            dims: [1.0; 3],
            turn: [-25.0, 10.0, 0.0],
            depth: 0.35,
            color: [236, 224, 206],
            shade: true,
            line: 0.5,
            pose: 0,
            build: Build::Man,
            joints: None,
            who: None,
            style: Style::Volume,
        }
    }
}

impl From<&Pose> for Joints {
    fn from(p: &Pose) -> Joints {
        Joints {
            torso: p.torso,
            head: p.head,
            twist: p.twist,
            arms: p.arms,
            legs: p.legs,
            hands: match p.name {
                "Arms spread" | "Jumping" | "Lying" => [Hand::Spread; 2],
                "Pointing" => [Hand::Fist, Hand::Point],
                _ => [Hand::Fist; 2],
            },
            ..Joints::default()
        }
    }
}

/// Size of the head, shoulders, hips, thickness and length of the body of a mannequin.
fn figure(b: Build) -> (f32, f32, f32, f32, f32) {
    match b {
        Build::Man => (1.0, 0.84, 0.36, 1.0, 1.0),
        Build::Woman => (0.96, 0.68, 0.4, 0.84, 0.97),
        Build::Child => (1.0, 0.5, 0.26, 0.74, 0.58),
        Build::Hero => (0.95, 1.08, 0.38, 1.3, 1.08),
    }
}

/// Lengths of the body of a mannequin.
fn sizes(b: Build) -> Sizes {
    let (hs, sh, hip, _, long) = figure(b);
    Sizes {
        hips: [0.0; 3],
        hip,
        spine: 2.35 * long,
        shoulder: [sh, 0.24 * long],
        arm: [1.3 * long, 1.12 * long],
        leg: [1.85 * long, 1.62 * long],
        crown: 1.3 * hs,
        face: [0.72 * hs, 0.46 * hs],
        foot: 0.6 * long,
    }
}

/// A flat face; its corners go around so that the normal looks outwards.
struct Face(Vec<V>);

/// A round body: rings of points and flat ends. Its outline is always convex.
struct Round {
    rings: Vec<Vec<V>>,
    ends: Vec<Face>,
    /// Lines on the surface that help to draw a face.
    marks: Vec<Vec<V>>,
    /// Moves the body to the front among its neighbours.
    front: f32,
}

enum Item {
    Fill(Vec<P>, Rgb),
    /// Outline and shadow of a round body.
    Body(Vec<P>, Vec<Vec<P>>),
    Mark(Vec<P>),
}

/// A finished drawing in units of the model.
pub struct Drawing {
    items: Vec<Item>,
    pub area: Rect,
}

const AROUND: usize = 24;

/// A capsule between two points; `side` is the direction of the first radius.
fn limb(a: V, b: V, side: V, ra: [f32; 2], rb: [f32; 2], front: f32) -> Round {
    let axis = unit(minus(b, a));
    let s = unit(minus(side, times(axis, dot(side, axis))));
    let t = cross(axis, s);
    let mut rings = vec![];
    let mut ring = |c: V, r: [f32; 2]| {
        rings.push(
            (0..AROUND)
                .map(|i| (i as f32 / AROUND as f32 * TAU).sin_cos())
                .map(|(q, p)| plus(c, plus(times(s, p * r[0]), times(t, q * r[1]))))
                .collect::<Vec<V>>(),
        )
    };
    for (c, r, way) in [(a, ra, -1.0), (b, rb, 1.0)] {
        for i in 0..=5 {
            let i = if way < 0.0 { i } else { 5 - i };
            let (h, k) = (i as f32 / 5.0 * PI / 2.0).sin_cos();
            let (up, wide) = (k * r[0].min(r[1]), h.max(0.02));
            ring(plus(c, times(axis, way * up)), [r[0] * wide, r[1] * wide]);
        }
    }
    Round {
        rings,
        ends: vec![],
        marks: vec![],
        front,
    }
}

fn person(pose: &Joints, build: Build) -> Vec<Round> {
    let (hs, sh, hip, fat, long) = figure(build);
    let x: V = [1.0, 0.0, 0.0];
    let up = unit(pose.torso);
    let hips: V = [0.0; 3];
    let waist = plus(hips, times(up, 0.75 * long));
    let neck = plus(hips, times(up, 2.35 * long));
    let (s, c) = pose.twist.to_radians().sin_cos();
    let wide = if up[0].abs() < 1e-4 {
        plus(times(x, c), times(cross(up, x), s))
    } else {
        pose.chest()[0]
    };
    let head = unit(pose.head);
    let shoulders = wide;
    let chin = plus(neck, times(head, 0.32 * hs));
    let mut out = vec![];
    out.push(limb(
        plus(neck, times(up, -0.2 * long)),
        plus(neck, times(head, 0.5 * hs)),
        wide,
        [0.21 * fat, 0.2 * fat],
        [0.19 * fat, 0.18 * fat],
        -0.35,
    ));
    out.push(limb(
        plus(waist, times(up, 1.12 * long)),
        plus(waist, times(up, 0.15 * long)),
        wide,
        [sh * 0.82, 0.38 * fat],
        [sh * 0.55, 0.3 * fat],
        0.15,
    ));
    out.push(limb(
        waist,
        plus(hips, times(up, 0.05)),
        x,
        [sh * 0.48, 0.29 * fat],
        [hip + 0.2 * fat, 0.33 * fat],
        0.08,
    ));
    // The head with lines of the nose and the eyes.
    let wide = if pose.look == 0.0 {
        wide
    } else {
        let (s, c) = pose.look.to_radians().sin_cos();
        let w = swing(wide, up, head);
        plus(times(w, c), times(cross(head, w), -s))
    };
    let mut h = limb(
        plus(chin, times(head, 0.2 * hs)),
        plus(chin, times(head, 0.62 * hs)),
        wide,
        [0.25 * hs, 0.28 * hs],
        [0.37 * hs, 0.42 * hs],
        0.2,
    );
    let mid = plus(chin, times(head, 0.46 * hs));
    let face = unit(cross(head, wide));
    let on = |a: f32, b: f32| {
        let (s, c) = a.sin_cos();
        let (q, p) = b.sin_cos();
        let r = 0.33 - 0.09 * (-q).max(0.0) + 0.03 * q.max(0.0);
        plus(
            mid,
            plus(
                times(wide, s * p * r * 1.08 * hs),
                plus(
                    times(face, c * p * r * 1.24 * hs),
                    times(head, q * 0.52 * hs),
                ),
            ),
        )
    };
    h.marks.push(
        (0..=16)
            .map(|i| on(0.0, -1.35 + i as f32 / 16.0 * 2.6))
            .collect(),
    );
    h.marks.push(
        (0..=16)
            .map(|i| on(-1.4 + i as f32 / 16.0 * 2.8, 0.05))
            .collect(),
    );
    out.push(h);
    let nose = plus(mid, times(face, 0.4 * hs));
    out.push(limb(
        plus(nose, times(head, 0.02)),
        plus(nose, plus(times(head, -0.12 * hs), times(face, 0.04 * hs))),
        wide,
        [0.05 * hs, 0.04],
        [0.08 * hs, 0.07 * hs],
        0.12,
    ));
    let wide = shoulders;
    for i in 0..2 {
        let side = i as f32 * 2.0 - 1.0;
        let [u, l] = pose.arms[i].map(unit);
        let a = plus(plus(neck, times(up, -0.24 * long)), times(wide, side * sh));
        let b = plus(a, times(u, 1.3 * long));
        let w = plus(b, times(l, 1.12 * long));
        out.push(limb(a, b, wide, [0.24 * fat; 2], [0.17 * fat; 2], 0.22));
        out.push(limb(b, w, wide, [0.18 * fat; 2], [0.115 * fat; 2], 0.26));
        let palm = plus(w, times(l, 0.17 * long));
        let edge = unit(cross(l, wide));
        out.push(limb(
            palm,
            plus(palm, times(l, 0.36 * long)),
            edge,
            [0.16 * fat, 0.08 * fat],
            [0.11 * fat, 0.06 * fat],
            0.3,
        ));
        let thumb = plus(
            palm,
            times(edge, if dot(edge, face) < 0.0 { -0.1 } else { 0.1 } * fat),
        );
        out.push(limb(
            thumb,
            plus(
                thumb,
                plus(
                    times(l, 0.2 * long),
                    times(edge, 0.12 * if dot(edge, face) < 0.0 { -1.0 } else { 1.0 }),
                ),
            ),
            wide,
            [0.055 * fat; 2],
            [0.045 * fat; 2],
            0.32,
        ));
        let [u, l] = pose.legs[i].map(unit);
        let a = plus(hips, times(x, side * hip));
        let b = plus(a, times(u, 1.85 * long));
        let w = plus(b, times(l, 1.62 * long));
        out.push(limb(a, b, x, [0.33 * fat; 2], [0.21 * fat; 2], 0.0));
        out.push(limb(b, w, x, [0.215 * fat; 2], [0.125 * fat; 2], 0.04));
        // The foot points forward from the shin.
        let ahead = pose.feet[i].map_or_else(|| unit(plus(cross(x, l), times(l, 0.12))), unit);
        let heel = plus(w, plus(times(l, 0.13 * long), times(ahead, -0.08 * long)));
        out.push(limb(
            heel,
            plus(heel, plus(times(ahead, 0.62 * long), times(l, 0.05 * long))),
            x,
            [0.13 * fat, 0.13 * fat],
            [0.16 * fat, 0.08 * fat],
            0.06,
        ));
    }
    out
}

/// A profile of the side view stretched along the width.
fn extrude(side: &[[f32; 2]]) -> Vec<Face> {
    let at = |x: f32, p: [f32; 2]| [x, p[0], p[1]];
    let n = side.len();
    let mut v = vec![
        Face(side.iter().map(|p| at(-0.5, *p)).collect()),
        Face(side.iter().rev().map(|p| at(0.5, *p)).collect()),
    ];
    v.extend(
        (0..n)
            .map(|i| (side[i], side[(i + 1) % n]))
            .map(|(a, b)| Face(vec![at(-0.5, b), at(-0.5, a), at(0.5, a), at(0.5, b)])),
    );
    outwards(v)
}

/// The normal of a face, not shortened.
fn normal(f: &[V]) -> V {
    (0..f.len()).fold([0.0; 3], |s, i| plus(s, cross(f[i], f[(i + 1) % f.len()])))
}

fn outwards(mut v: Vec<Face>) -> Vec<Face> {
    let volume: f32 = v.iter().map(|f| dot(f.0[0], normal(&f.0))).sum();
    if volume < 0.0 {
        v.iter_mut().for_each(|f| f.0.reverse());
    }
    v
}

/// The convex outline of points.
fn hull(mut p: Vec<P>) -> Vec<P> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| len(sub(*a, *b)) < 1e-5);
    if p.len() < 3 {
        return p;
    }
    let half = |it: &mut dyn Iterator<Item = &P>| {
        let mut h: Vec<P> = vec![];
        for q in it {
            while h.len() > 1
                && crate::geom::cross(sub(h[h.len() - 1], h[h.len() - 2]), sub(*q, h[h.len() - 1]))
                    <= 0.0
            {
                h.pop();
            }
            h.push(*q);
        }
        h.pop();
        h
    };
    let mut a = half(&mut p.iter());
    a.extend(half(&mut p.iter().rev()));
    a
}

fn mix(c: Rgb, k: f32) -> Rgb {
    // Shadows are a little cooler than the light.
    [
        (c[0] as f32 * k) as u8,
        (c[1] as f32 * (k + (1.0 - k) * 0.06)) as u8,
        (c[2] as f32 * (k + (1.0 - k) * 0.22)) as u8,
    ]
}

/// The part of a polygon where the second number is positive.
fn in_cells(all: &[Vec<P>], side: f32) -> Vec<Vec<P>> {
    // The part of an outline on one side of a line.
    let half = |v: &[P], k: usize, at: f32, sign: f32| -> Vec<P> {
        let mut out = Vec::with_capacity(v.len() + 2);
        for (i, a) in v.iter().enumerate() {
            let b = v[(i + 1) % v.len()];
            let (x, y) = ((a[k] - at) * sign, (b[k] - at) * sign);
            if x >= 0.0 {
                out.push(*a);
            }
            if (x >= 0.0) != (y >= 0.0) {
                let t = x / (x - y);
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        out
    };
    // Strips across and then down; `v` always lies beyond the line `from`.
    let strips = |v: Vec<P>, k: usize| -> Vec<Vec<P>> {
        let (lo, hi) = (v.iter()).fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p[k]), m.1.max(p[k])));
        let (mut rest, mut out) = (v, vec![]);
        let mut at = (lo / side).floor() * side + side;
        while at < hi && out.len() < 200 {
            out.push(half(&rest, k, at, -1.0));
            rest = half(&rest, k, at, 1.0);
            at += side;
        }
        out.push(rest);
        out.retain(|l| l.len() > 2);
        out
    };
    (all.iter().filter(|l| l.len() > 2))
        .flat_map(|l| strips(l.clone(), 0))
        .flat_map(|l| strips(l, 1))
        .collect()
}

fn cut(v: &[(P, [f32; 2])], k: usize) -> Vec<(P, [f32; 2])> {
    let mut out = vec![];
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        let (x, y) = (a.1[k], b.1[k]);
        if x > 0.0 {
            out.push(a);
        }
        if (x > 0.0) != (y > 0.0) {
            let t = x / (x - y);
            let m = |p: f32, q: f32| p + (q - p) * t;
            out.push((
                [m(a.0[0], b.0[0]), m(a.0[1], b.0[1])],
                [m(a.1[0], b.1[0]), m(a.1[1], b.1[1])],
            ));
        }
    }
    out
}

impl Solid {
    pub fn new(figure: Figure) -> Solid {
        let color = match figure {
            Figure::Person => [236, 224, 206],
            Figure::Ball => [229, 90, 80],
            Figure::House => [240, 206, 140],
            Figure::Stairs => [200, 204, 212],
            _ => [150, 190, 226],
        };
        let turn = if figure == Figure::Person {
            [-25.0, 8.0, 0.0]
        } else {
            [-32.0, 24.0, 0.0]
        };
        let dims = match figure {
            Figure::Cylinder | Figure::Cone => [1.0, 1.3, 1.0],
            _ => [1.0; 3],
        };
        Solid {
            figure,
            color,
            turn,
            dims,
            ..Solid::default()
        }
    }

    fn turned(&self, p: V) -> V {
        let [yaw, pitch, roll] = self.turn.map(f32::to_radians);
        let (s, c) = yaw.sin_cos();
        let p = [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s];
        let (s, c) = pitch.sin_cos();
        let p = [p[0], p[1] * c + p[2] * s, p[2] * c - p[1] * s];
        let (s, c) = roll.sin_cos();
        [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
    }

    /// The pose set by hand or the ready one.
    pub fn stance(&self) -> Joints {
        (self.joints.clone())
            .unwrap_or_else(|| Joints::from(&POSES[self.pose.min(POSES.len() - 1)]))
    }

    /// The drawing in units of the model; the middle of the model is at zero.
    pub fn drawing(&self) -> Drawing {
        if let Some(who) = self.who.as_ref().filter(|_| self.figure == Figure::Person) {
            return Drawing {
                items: vec![],
                area: self.outline_of(who),
            };
        }
        let (mut faces, mut rounds) = (vec![], vec![]);
        let circle = |y: f32, r: f32| {
            (0..AROUND * 3)
                .map(|i| (i as f32 / (AROUND * 3) as f32 * TAU).sin_cos())
                .map(|(s, c)| [c * r, y, s * r])
                .collect::<Vec<V>>()
        };
        match self.figure {
            Figure::Person => {
                rounds = person(&self.stance(), self.build);
            }
            Figure::Ball => {
                let rings = (0..=36)
                    .map(|i| (i as f32 / 36.0 * PI).sin_cos())
                    .map(|(s, c)| circle(-0.5 * c, 0.5 * s.max(0.004)))
                    .collect();
                rounds.push(Round {
                    rings,
                    ends: vec![],
                    marks: vec![],
                    front: 0.0,
                });
            }
            Figure::Cylinder | Figure::Cone => {
                let top = if self.figure == Figure::Cone {
                    0.002
                } else {
                    0.5
                };
                let rings = (0..=6)
                    .map(|i| i as f32 / 6.0)
                    .map(|t| circle(t - 0.5, top + (0.5 - top) * t))
                    .collect();
                let mut ends = vec![
                    Face(circle(0.5, 0.5)),
                    Face(circle(-0.5, top).into_iter().rev().collect()),
                ];
                if self.figure == Figure::Cone {
                    ends.pop();
                }
                // The base looks down, the lid up.
                for (f, y) in ends.iter_mut().zip([1.0, -1.0]) {
                    if normal(&f.0)[1] * y < 0.0 {
                        f.0.reverse();
                    }
                }
                rounds.push(Round {
                    rings,
                    ends,
                    marks: vec![],
                    front: 0.0,
                });
            }
            Figure::Box => faces = extrude(&[[-0.5, -0.5], [-0.5, 0.5], [0.5, 0.5], [0.5, -0.5]]),
            Figure::House => {
                faces = extrude(&[
                    [-0.5, 0.0],
                    [-0.08, 0.5],
                    [0.5, 0.5],
                    [0.5, -0.5],
                    [-0.08, -0.5],
                ])
            }
            Figure::Stairs => {
                let n = 5;
                let mut v = vec![[0.5, -0.5]];
                for i in 0..n {
                    let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                    v.push([a - 0.5, a - 0.5]);
                    v.push([a - 0.5, b - 0.5]);
                }
                v.push([0.5, 0.5]);
                faces = extrude(&v);
            }
            Figure::Pyramid => {
                let b: Vec<V> = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]
                    .iter()
                    .map(|p| [p[0], 0.5, p[1]])
                    .collect();
                let mut v = vec![Face(b.clone())];
                v.extend((0..4).map(|i| Face(vec![b[(i + 1) % 4], b[i], [0.0, -0.5, 0.0]])));
                faces = outwards(v);
            }
        }
        let body = self.figure == Figure::Person;
        let every = |rounds: &[Round], faces: &[Face]| -> Vec<V> {
            points(rounds)
                .chain(faces.iter().flat_map(|f| f.0.iter().copied()))
                .collect()
        };
        let (mut mid, mut k) = ([0.0; 3], self.dims.map(|d| d.clamp(0.05, 20.0)));
        if body {
            (mid, k) = (self.middle(), [1.0 / 7.2; 3]);
        }
        let place = |p: V| self.turned([0, 1, 2].map(|i| (p[i] - mid[i]) * k[i]));
        let all: Vec<V> = every(&rounds, &faces).into_iter().map(place).collect();
        let eye = if body {
            self.eye()
        } else {
            self.distance(all.iter().map(|p| dot(*p, *p).sqrt()).fold(0.01, f32::max))
        };
        let flat = |p: V| trace::flat(p, eye);
        let light = unit([-0.5, -0.75, 0.55]);
        let dark = |n: V| {
            let l = dot(n, light);
            if !self.shade || l > 0.45 {
                self.color
            } else if l > -0.05 {
                mix(self.color, 0.83)
            } else {
                mix(self.color, 0.66)
            }
        };
        let mut items: Vec<(f32, Vec<Item>)> = vec![];
        let visible = |f: &Face| {
            let v: Vec<V> = f.0.iter().map(|p| place(*p)).collect();
            let q: Vec<P> = v.iter().map(|p| flat(*p)).collect();
            let n = normal(&v);
            (dot(n, minus([0.0, 0.0, eye], v[0])) > 1e-6).then(|| {
                (
                    v.iter().map(|p| p[2]).sum::<f32>() / v.len() as f32,
                    q,
                    dark(unit(n)),
                )
            })
        };
        for (z, q, c) in faces.iter().filter_map(visible) {
            items.push((z, vec![Item::Fill(q, c)]));
        }
        for r in &rounds {
            let v: Vec<Vec<V>> = r
                .rings
                .iter()
                .map(|g| g.iter().map(|p| place(*p)).collect())
                .collect();
            let count: usize = v.iter().map(Vec::len).sum();
            let c = times(
                v.iter().flatten().fold([0.0; 3], |s, p| plus(s, *p)),
                1.0 / count as f32,
            );
            let mut mine = vec![];
            let mut shadow = vec![];
            let (rows, cols) = (v.len(), v[0].len());
            if self.shade {
                // Light and visibility in every point of the net.
                let at = |i: usize, j: usize| {
                    let along = minus(v[(i + 1).min(rows - 1)][j], v[i.saturating_sub(1)][j]);
                    let round = minus(v[i][(j + 1) % cols], v[i][(j + cols - 1) % cols]);
                    let mut n = unit(cross(along, round));
                    if dot(n, minus(v[i][j], c)) < 0.0 {
                        n = times(n, -1.0);
                    }
                    (
                        flat(v[i][j]),
                        [
                            0.02 - dot(n, light),
                            dot(n, unit(minus([0.0, 0.0, eye], v[i][j]))) + 0.02,
                        ],
                    )
                };
                let net: Vec<Vec<_>> = (0..rows)
                    .map(|i| (0..cols).map(|j| at(i, j)).collect())
                    .collect();
                for i in 0..rows - 1 {
                    for j in 0..cols {
                        let q = [
                            net[i][j],
                            net[i][(j + 1) % cols],
                            net[i + 1][(j + 1) % cols],
                            net[i + 1][j],
                        ];
                        let q = cut(&cut(&q, 0), 1);
                        if q.len() > 2 {
                            let mut q: Vec<P> = q.into_iter().map(|p| p.0).collect();
                            // One direction for all, so that neighbours join without gaps.
                            if crate::geom::area(&q) < 0.0 {
                                q.reverse();
                            }
                            shadow.push(q);
                        }
                    }
                }
            }
            mine.push(Item::Body(
                hull(v.iter().flatten().map(|p| flat(*p)).collect()),
                shadow,
            ));
            mine.extend(
                r.ends
                    .iter()
                    .filter_map(visible)
                    .map(|(_, q, c)| Item::Fill(q, c)),
            );
            for m in &r.marks {
                // Only the part of the line on the near side of the head.
                let m: Vec<V> = m.iter().map(|p| place(*p)).collect();
                let seen: Vec<P> = m
                    .iter()
                    .filter(|p| dot(minus(**p, c), minus([0.0, 0.0, eye], **p)) > 0.0)
                    .map(|p| flat(*p))
                    .collect();
                if seen.len() > 2 {
                    mine.push(Item::Mark(seen));
                }
            }
            items.push((c[2] + r.front * if body { k[0] } else { 1.0 }, mine));
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let area = bbox(&all.iter().map(|p| flat(*p)).collect::<Vec<_>>());
        Drawing {
            items: items.into_iter().flat_map(|i| i.1).collect(),
            area,
        }
    }

    /// Vectors of the drawing filling a rectangle `size` centred at zero.
    pub fn svg(&self, size: P) -> String {
        if let Some(who) = self.who.as_ref().filter(|_| self.figure == Figure::Person) {
            return self.character(who, size);
        }
        let d = self.drawing();
        let (c, k) = (
            d.area.center(),
            [
                size[0] / d.area.w().max(1e-4),
                size[1] / d.area.h().max(1e-4),
            ],
        );
        let path = |v: &[P], close: bool| {
            let mut s = String::new();
            for (i, p) in v.iter().enumerate() {
                let _ = write!(
                    s,
                    "{}{:.3} {:.3}",
                    if i == 0 { 'M' } else { 'L' },
                    (p[0] - c[0]) * k[0],
                    (p[1] - c[1]) * k[1]
                );
            }
            if close {
                s.push('Z');
            }
            s
        };
        let col = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        let line = if self.line > 0.0 {
            format!(
                r##" stroke="#141414" stroke-width="{:.3}" stroke-linejoin="round""##,
                self.line
            )
        } else {
            String::new()
        };
        let mut out = String::new();
        for i in &d.items {
            let _ = match i {
                Item::Fill(v, c) => write!(
                    out,
                    r##"<path d="{}" fill="{}"{line}/>"##,
                    path(v, true),
                    col(*c)
                ),
                Item::Body(v, shadow) => {
                    let o = path(v, true);
                    let _ = write!(out, r##"<path d="{o}" fill="{}"/>"##, col(self.color));
                    if !shadow.is_empty() {
                        let _ = write!(
                            out,
                            r##"<path d="{}" fill="{}"/>"##,
                            shadow.iter().map(|q| path(q, true)).collect::<String>(),
                            col(mix(self.color, 0.74))
                        );
                    }
                    if self.line > 0.0 {
                        write!(out, r##"<path d="{o}" fill="none"{line}/>"##)
                    } else {
                        Ok(())
                    }
                }
                Item::Mark(v) => write!(
                    out,
                    r##"<path d="{}" fill="none" stroke="#141414" stroke-opacity="0.45" stroke-width="{:.3}" stroke-linecap="round"/>"##,
                    path(v, false),
                    self.line.max(0.2) * 0.6
                ),
            };
        }
        out
    }
}

/// Units of the flat drawing of a character in one unit of a model.
const TALL: f32 = 400.0;

impl Solid {
    /// The viewer stands at this distance; a far one gives no perspective.
    fn distance(&self, far: f32) -> f32 {
        far * (1.45 / self.depth.clamp(0.001, 1.0)).max(1.45)
    }

    /// The same for a person. It does not depend on a pose set by hand, so that a pulled arm
    /// does not move anything else.
    fn eye(&self) -> f32 {
        if self.who.is_some() {
            return self.distance(0.56);
        }
        let mid = self.middle();
        let ready = person(
            &Joints::from(&POSES[self.pose.min(POSES.len() - 1)]),
            self.build,
        );
        let far = points(&ready)
            .map(|p| minus(p, mid))
            .map(|p| dot(p, p).sqrt() / 7.2)
            .fold(0.01, f32::max);
        self.distance(far)
    }

    /// The middle of a mannequin in the ready pose.
    fn middle(&self) -> V {
        if self.who.is_some() {
            return [0.0; 3];
        }
        let ready = person(
            &Joints::from(&POSES[self.pose.min(POSES.len() - 1)]),
            self.build,
        );
        let mut b = [[f32::MAX; 3], [f32::MIN; 3]];
        for p in points(&ready) {
            for i in 0..3 {
                b[0][i] = b[0][i].min(p[i]);
                b[1][i] = b[1][i].max(p[i]);
            }
        }
        [0, 1, 2].map(|i| (b[0][i] + b[1][i]) / 2.0)
    }

    /// How much the face of a character is seen from the front, 1 for exactly.
    fn ahead(&self) -> f32 {
        let s = self.stance().skeleton(&puppet::SIZES);
        self.turned(s.head.z)[2]
    }

    /// The room that a character takes. Asked for every frame, so the last answers are kept.
    fn outline_of(&self, who: &crate::assets::CharSpec) -> Rect {
        type Kept = std::sync::Mutex<Vec<(Solid, Rect)>>;
        static KEPT: Kept = Kept::new(vec![]);
        let lock = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, r)) = lock().iter().find(|k| k.0 == *self) {
            return *r;
        }
        let r = self.measured(who);
        let mut all = lock();
        if all.len() > 60 {
            all.remove(0);
        }
        all.push((self.clone(), r));
        r
    }

    fn measured(&self, who: &crate::assets::CharSpec) -> Rect {
        let p = puppet::build(who, &self.stance(), 0.0);
        let eye = self.eye();
        let all: Vec<P> = (p.nets.iter().flat_map(|n| n.kept()))
            .map(|p| trace::flat(self.turned(times(p, 1.0 / TALL)), eye))
            .collect();
        bbox(&all)
    }

    /// A character as vectors. Pictures made not long ago are kept, because a page is drawn
    /// again after every change of anything on it.
    fn character(&self, who: &crate::assets::CharSpec, size: P) -> String {
        type Kept = std::sync::Mutex<Vec<(Solid, P, String)>>;
        static KEPT: Kept = Kept::new(vec![]);
        let lock = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, s)) = lock().iter().find(|k| k.1 == size && k.0 == *self) {
            return s.clone();
        }
        let s = self.drawn(who, size);
        let mut all = lock();
        if all.len() > 40 {
            all.remove(0);
        }
        all.push((self.clone(), size, s.clone()));
        s
    }

    fn drawn(&self, who: &crate::assets::CharSpec, size: P) -> String {
        const INK: Rgb = [17, 17, 17];
        let eye = self.eye() * TALL;
        let seen = |p: V| self.turned(p);
        let ahead = self.ahead();
        let mut body = puppet::build(who, &self.stance(), ahead);
        let area = {
            let all: Vec<P> = (body.nets.iter().flat_map(|n| n.kept()))
                .map(|p| trace::flat(seen(p), eye))
                .collect();
            bbox(&all)
        };
        for n in &mut body.nets {
            n.pts.iter_mut().for_each(|p| *p = seen(*p));
        }
        let light = unit([-0.45, -0.7, 0.6]);
        let grid = trace::Seen::new(&body.nets, eye, light, 3.0);
        let c = area.center();
        let k = [size[0] / area.w().max(0.1), size[1] / area.h().max(0.1)];
        let put = |p: P| [(p[0] - c[0]) * k[0], (p[1] - c[1]) * k[1]];
        let mut out = String::new();
        let fill = |out: &mut String, v: &[Vec<P>], c: Rgb, opacity: f32, more: &str| {
            if v.is_empty() {
                return;
            }
            out.push_str(r##"<path d=""##);
            v.iter().for_each(|p| trace::path(out, p, &put));
            let _ = write!(out, r##"" fill="{}"{more}"##, crate::assets::hex(c));
            if opacity < 1.0 {
                let _ = write!(out, r##" fill-opacity="{opacity:.2}""##);
            }
            out.push_str("/>");
        };
        let contour = self.style == Style::Contour;
        // As on flat outlines: with ink dark colours stay black.
        let black =
            |c: Rgb| contour && who.ink && c[0] as u32 * 3 + c[1] as u32 * 6 + (c[2] as u32) < 550;
        let paint = |c: Rgb| match contour {
            true if black(c) => INK,
            true => [255; 3],
            false => c,
        };
        for layer in 0..3 {
            for m in 1..body.colors.len() as u8 {
                if body.layers[m as usize] != layer {
                    continue;
                }
                let (room, color) = (grid.room(m), paint(body.colors[m as usize]));
                // A thin line of the same colour closes the gaps between neighbours.
                let seam = |c: Rgb| {
                    format!(
                        r##" fill-rule="evenodd" stroke="{}" stroke-width="{:.3}" stroke-linejoin="round""##,
                        crate::assets::hex(c),
                        0.9 * k[1]
                    )
                };
                let all = grid.shapes(room, |i| grid.mat[i] == m);
                if self.style == Style::Volume && self.shade {
                    let tones = [0.62, 0.72, 0.81, 0.89, 0.96, 1.0, 1.07];
                    fill(
                        &mut out,
                        &all,
                        tone(color, tones[0]),
                        1.0,
                        &seam(tone(color, tones[0])),
                    );
                    for (t, from) in tones[1..]
                        .iter()
                        .zip([-0.42, -0.12, 0.16, 0.42, 0.66, 0.93])
                    {
                        let v = grid.shapes(room, |i| grid.mat[i] == m && grid.light[i] > from);
                        fill(
                            &mut out,
                            &v,
                            tone(color, *t),
                            1.0,
                            r##" fill-rule="evenodd""##,
                        );
                    }
                    continue;
                }
                fill(&mut out, &all, color, 1.0, &seam(color));
                if self.shade && !contour {
                    let v = grid.shapes(room, |i| grid.mat[i] == m && grid.light[i] < -0.08);
                    fill(
                        &mut out,
                        &v,
                        tone(color, 0.8),
                        1.0,
                        r##" fill-rule="evenodd""##,
                    );
                }
            }
            for d in body.decals.iter().filter(|d| d.layer == layer) {
                self.wrap(d, who, eye, &mut |v, c, o| {
                    fill(&mut out, v, c, o, r##" fill-rule="nonzero""##)
                });
            }
        }
        // The pen: thicker around the figure and on the side away from the light.
        let pen = who.pen();
        let rough = if contour { 0.5 } else { 0.25 };
        let around = |more: f32| -> Vec<Vec<P>> {
            grid.shapes([0, 0, grid.w, grid.h], |i| grid.mat[i] != 0)
                .into_iter()
                .flat_map(|pts| {
                    let c = trace::Chain {
                        pts,
                        closed: true,
                        free: [false; 2],
                    };
                    trace::ribbon(&c, &|s| {
                        more + pen * (1.0 + rough * (-0.55 * s[0] - 0.8 * s[1]).clamp(-1.0, 1.0))
                    })
                })
                .collect()
        };
        if who.rim {
            // A white rim that parts the figure from the background.
            let mut rim = String::new();
            fill(
                &mut rim,
                &around(2.4 / k[1]),
                [255; 3],
                1.0,
                r##" fill-rule="nonzero""##,
            );
            out.insert_str(0, &rim);
        }
        if self.style == Style::Volume {
            return out;
        }
        let line = |i: usize, j: usize, far: f32| {
            let (a, b) = (grid.mat[i], grid.mat[j]);
            let soft = body.soft.iter().any(|s| *s == (a, b) || *s == (b, a));
            // Without colours the stripes of a shirt are seen only by their edges.
            let stripe = contour
                && who.outfit == crate::assets::Outfit::Stripes
                && [i, j].iter().all(|k| grid.part[*k] == puppet::TRUNK);
            if a != b && (!soft || stripe) {
                return true;
            }
            far > match (grid.part[i], grid.part[j]) {
                (puppet::HAIR, puppet::HAIR) => 11.0,
                // The side of the nose, when its line is not drawn on the face.
                (puppet::HEAD, puppet::HEAD) if ahead < 0.72 => 4.0,
                // Ears lie close to the head.
                (p, q)
                    if p != q
                        && [p, q]
                            .iter()
                            .any(|p| (puppet::EARS..puppet::EARS + 2).contains(p)) =>
                {
                    0.8
                }
                (p, q) if p == q => 8.0,
                _ => 2.6,
            }
        };
        let both = |i: usize, j: usize| {
            black(body.colors[grid.mat[i] as usize]) && black(body.colors[grid.mat[j] as usize])
        };
        let thin = pen * if contour { 0.66 } else { 0.8 };
        let inner = |v: Vec<trace::Chain>, w: f32| -> Vec<Vec<P>> {
            v.iter().flat_map(|c| trace::ribbon(c, &|_| w)).collect()
        };
        let lines = inner(grid.creases(|i, j, d| !both(i, j) && line(i, j, d)), thin);
        // Between two black shapes the line is white.
        let cuts = inner(
            grid.creases(|i, j, d| both(i, j) && line(i, j, d)),
            pen * 0.3,
        );
        fill(&mut out, &cuts, [255; 3], 1.0, "");
        // Every ribbon apart, so that crossing ones do not cut holes in each other.
        fill(&mut out, &lines, INK, 1.0, r##" fill-rule="nonzero""##);
        fill(
            &mut out,
            &around(0.0),
            INK,
            1.0,
            r##" fill-rule="nonzero""##,
        );
        out
    }

    /// Lays a flat drawing on the surface of the body.
    fn wrap(&self, d: &puppet::Decal, who: &crate::assets::CharSpec, eye: f32, put: Put) {
        use resvg::usvg::{self, Node, Paint};
        let mut svg = format!(
            r##"<g stroke="#111111" stroke-linecap="round" stroke-linejoin="round" stroke-width="{}">{}</g>"##,
            who.pen() * 0.9,
            d.svg
        );
        if self.style == Style::Contour {
            svg = crate::assets::contours(&svg, who.ink);
        }
        let whole = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-200 -300 400 600" width="400" height="600">{svg}</svg>"##
        );
        let Ok(tree) = usvg::Tree::from_str(&whole, &Default::default()) else {
            return;
        };
        fn paths<'a>(g: &'a usvg::Group, out: &mut Vec<&'a usvg::Path>) {
            for n in g.children() {
                match n {
                    Node::Group(g) => paths(g, out),
                    Node::Path(p) => out.push(p),
                    _ => {}
                }
            }
        }
        let mut all = vec![];
        paths(tree.root(), &mut all);
        // A place on the page and how much the surface looks at the viewer.
        let at = |q: P| {
            let on = |x: f32, y: f32| self.turned((d.on)([q[0] + x, q[1] + y]));
            let p = on(0.0, 0.0);
            let n = unit(cross(
                minus(on(0.6, 0.0), on(-0.6, 0.0)),
                minus(on(0.0, 0.6), on(0.0, -0.6)),
            ));
            let eye_way = unit(minus([0.0, 0.0, eye], p));
            (trace::flat(p, eye), [dot(n, eye_way), 1.0])
        };
        for p in all {
            let mut shape = |path: &usvg::tiny_skia_path::Path, paint: &Paint, o: f32| {
                let Paint::Color(c) = paint else { return };
                let Some(path) = path.clone().transform(p.abs_transform()) else {
                    return;
                };
                let flat: Vec<Vec<P>> = crate::puppet::flatten(&path)
                    .iter()
                    .map(|l| l.iter().map(|q| [q[0] - 200.0, q[1] - 300.0]).collect())
                    .collect();
                // What goes around the edge of the body is cut into small pieces first. Cut as
                // a whole it would be closed with a straight line across the curved surface.
                let hidden = flat.iter().flatten().any(|q| at(*q).1[0] < 0.05);
                let flat = if hidden { in_cells(&flat, 4.0) } else { flat };
                let v: Vec<Vec<P>> = flat
                    .iter()
                    .map(|l| l.iter().map(|q| at(*q)).collect::<Vec<_>>())
                    .map(|l| cut(&l, 0).into_iter().map(|p| p.0).collect::<Vec<P>>())
                    .filter(|l| l.len() > 2)
                    .collect();
                put(&v, [c.red, c.green, c.blue], o);
            };
            if let Some(f) = p.fill() {
                shape(p.data(), f.paint(), f.opacity().get());
            }
            if let Some(s) = p.stroke()
                && let Some(line) = p.data().stroke(&s.to_tiny_skia(), 4.0)
            {
                shape(&line, s.paint(), s.opacity().get());
            }
        }
    }

    fn lengths(&self) -> Sizes {
        if self.who.is_some() {
            puppet::SIZES
        } else {
            sizes(self.build)
        }
    }

    /// From units of the body to the drawing.
    fn seen(&self) -> impl Fn(V) -> P {
        let (mid, eye) = (self.middle(), self.eye());
        let k = self.size_of();
        move |p: V| trace::flat(self.turned(times(minus(p, mid), k)), eye)
    }

    fn size_of(&self) -> f32 {
        if self.who.is_some() {
            1.0 / TALL
        } else {
            1.0 / 7.2
        }
    }

    /// The character with the pose and the view it has now: a figure posed by hand has none of
    /// the ready poses, and a turned one has the view closest to its turn.
    pub fn shown(&self) -> Option<crate::assets::CharSpec> {
        let mut c = (**self.who.as_ref()?).clone();
        if self.joints.as_ref().is_some_and(|j| *j != Joints::of(&c).0) {
            c.free.get_or_insert_default();
        } else if self.joints.is_some() {
            // Nothing was moved by hand since the ready pose.
            c.free = None;
        }
        c.view = self.view_now();
        Some(c)
    }

    /// Another look of the character, changed from the one it `shown`. A pose or a view chosen
    /// for it replaces the one in space.
    pub fn choose(&mut self, shown: &crate::assets::CharSpec, mut new: crate::assets::CharSpec) {
        let Some(old) = &self.who else { return };
        let pose = new.pose != shown.pose || new.free != shown.free;
        let view = new.view != shown.view;
        if !pose {
            new.free = old.free.clone();
        }
        if !view {
            new.view = old.view;
        }
        if pose {
            self.joints = Some(Joints::of(&new).0);
        }
        if view {
            self.turn[0] = yaw_of(new.view);
        }
        if old.outline != new.outline {
            self.style = if new.outline {
                Style::Contour
            } else {
                Style::Drawn
            };
        }
        self.who = Some(Box::new(new));
    }

    /// The view of a flat character closest to the way the figure is turned.
    pub fn view_now(&self) -> crate::assets::View {
        use crate::assets::View;
        let turn = ((self.turn[0] + 180.0).rem_euclid(360.0) - 180.0).abs();
        (View::ALL.iter().map(|v| v.0))
            .min_by(|a, b| {
                let away = |v| (turn - yaw_of(v).abs()).abs();
                away(*a).total_cmp(&away(*b))
            })
            .unwrap_or_default()
    }

    /// The mouth on the drawing and the length of one unit of the body there.
    pub fn mouth(&self) -> (P, f32) {
        let s = self.stance().skeleton(&self.lengths());
        (self.seen()(s.head.at([0.0, -28.0, 40.0])), self.size_of())
    }

    /// Whether it has arms and legs to pull.
    pub fn has_joints(&self) -> bool {
        self.figure == Figure::Person
    }

    /// The joints and their places on the drawing, in units of the model.
    pub fn joints(&self) -> Vec<(Joint, P)> {
        let s = self.stance().skeleton(&self.lengths());
        let to = self.seen();
        let chest = plus(s.chest.o, times(s.chest.y, self.lengths().spine * 0.4));
        let mut v = vec![(Joint::Chest, chest), (Joint::Head, s.crown)];
        // From behind the nose is out of sight.
        if self.turned(s.head.z)[2] > -0.2 {
            v.push((Joint::Nose, s.nose));
        }
        for i in 0..2 {
            v.push((Joint::Knee(i), s.legs[i][1]));
            v.push((Joint::Toe(i), s.toes[i]));
            v.push((Joint::Foot(i), s.legs[i][2]));
            v.push((Joint::Elbow(i), s.arms[i][1]));
            v.push((Joint::Hand(i), s.arms[i][2]));
        }
        v.into_iter().map(|(j, p)| (j, to(p))).collect()
    }

    /// Lines between the joints.
    pub fn bones(&self) -> Vec<Vec<P>> {
        let k = self.lengths();
        let s = self.stance().skeleton(&k);
        let mut v = vec![vec![k.hips, s.chest.o, s.crown]];
        for i in 0..2 {
            v.push(s.arms[i].to_vec());
            v.push(s.legs[i].to_vec());
            v.push(vec![s.legs[i][2], s.toes[i]]);
        }
        let to = self.seen();
        v.into_iter()
            .map(|l| l.into_iter().map(&to).collect())
            .collect()
    }

    /// The figure after pulling a joint to a place on the drawing.
    pub fn pull(&self, j: Joint, at: P, how: Reach) -> Solid {
        let k = self.size_of();
        let (mid, eye) = (self.middle(), self.eye());
        let mut new = self.stance();
        let at = at.map(|v| {
            if v.is_finite() {
                v.clamp(-3.0, 3.0)
            } else {
                0.0
            }
        });
        // The viewer looks along this direction of the body.
        let toward = self.back([0.0, 0.0, 1.0]);
        let to = |deep: f32| {
            let z = deep * k - dot(mid, toward) * k;
            let s = (eye - z).max(eye * 0.12) / eye;
            plus(times(self.back([at[0] * s, at[1] * s, z]), 1.0 / k), mid)
        };
        puppet::pull(&mut new, &self.lengths(), j, toward, &to, how);
        Solid {
            joints: Some(new),
            ..self.clone()
        }
    }

    /// Undoes the turn of the figure.
    fn back(&self, p: V) -> V {
        let rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| self.turned(a));
        rows.map(|r| dot(r, p))
    }

    /// A character of the flat kind in space, in the same pose; none for an animal on its own legs.
    pub fn of(c: &crate::assets::CharSpec) -> Option<Solid> {
        if c.pet.as_ref().is_some_and(|p| !p.human) {
            return None;
        }
        let (joints, yaw) = Joints::of(c);
        Some(Solid {
            turn: [yaw, 6.0, 0.0],
            joints: Some(joints),
            style: if c.outline {
                Style::Contour
            } else {
                Style::Volume
            },
            who: Some(Box::new(c.clone())),
            ..Solid::new(Figure::Person)
        })
    }
}

/// All points of round bodies.
fn points(rounds: &[Round]) -> impl Iterator<Item = V> + '_ {
    rounds.iter().flat_map(|r| {
        (r.rings.iter().flatten())
            .chain(r.ends.iter().flat_map(|e| &e.0))
            .copied()
    })
}

/// How a standing character of a flat view is turned.
fn yaw_of(v: crate::assets::View) -> f32 {
    use crate::assets::View;
    match v {
        View::Front => -22.0,
        View::Turned => 38.0,
        View::Side => 75.0,
        View::Back => 160.0,
    }
}

/// A colour in the light or in the shadow.
fn tone(c: Rgb, k: f32) -> Rgb {
    if k <= 1.0 {
        return mix(c, k);
    }
    c.map(|v| (v as f32 + (255.0 - v as f32) * (k - 1.0) * 3.0) as u8)
}

impl Object {
    /// A flat character becomes a figure in space or the other way round. The size and the place stay.
    pub fn change_space(&mut self) -> bool {
        match &self.kind {
            Kind::Character(c) => {
                let Some(s) = Solid::of(c) else { return false };
                let mm = self.size[1] / crate::assets::frame(c).1;
                let a = s.drawing().area;
                let mid = a.center().map(|v| v * TALL * mm);
                self.pos = self.to_page([if self.flip { -mid[0] } else { mid[0] }, mid[1]]);
                self.size = [a.w() * TALL * mm, a.h() * TALL * mm];
                self.kind = Kind::Solid(s);
            }
            Kind::Solid(s) => {
                let Some(c) = s.who.clone() else { return false };
                let a = s.drawing().area;
                let mm = self.size[1] / (a.h() * TALL).max(0.1);
                let mid = a.center().map(|v| v * TALL * mm);
                self.pos = self.to_page([if self.flip { mid[0] } else { -mid[0] }, -mid[1]]);
                let f = crate::assets::frame(&c);
                self.size = [f.0 * mm, f.1 * mm];
                self.kind = Kind::Character(*c);
            }
            _ => return false,
        }
        self.spots.clear();
        true
    }

    /// A figure as tall as `h` with its middle at a point.
    pub fn figure(name: &str, s: Solid, at: P, h: f32) -> Object {
        let a = s.drawing().area;
        Object::new(name, at, [h * a.w() / a.h(), h], Kind::Solid(s))
    }

    /// Changes a figure: its middle stays in place and the scale stays the same.
    pub fn reshape(&mut self, new: Solid) {
        let Kind::Solid(s) = &mut self.kind else {
            return;
        };
        // Counting the size again would change its last digits, and that is a change of the project.
        if *s == new {
            return;
        }
        let (a, b) = (s.drawing().area, new.drawing().area);
        let other = s.figure != new.figure;
        *s = new;
        if other {
            // Something else in the same place takes as much room: a box as tall as a person would be huge.
            let k = (self.size[0] * self.size[1] / (b.w() * b.h()).max(1e-4)).sqrt();
            self.size = [(b.w() * k).max(0.5), (b.h() * k).max(0.5)];
            return;
        }
        let k = [
            self.size[0] / a.w().max(1e-4),
            self.size[1] / a.h().max(1e-4),
        ];
        let x = if self.mirrored() { -1.0 } else { 1.0 };
        let d = sub(b.center(), a.center());
        self.pos = self.to_page([d[0] * k[0] * x, d[1] * k[1]]);
        self.size = [(b.w() * k[0]).max(0.5), (b.h() * k[1]).max(0.5)];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn someone(i: usize) -> crate::assets::CharSpec {
        use crate::assets::{CharSpec, Face, Hair, Outfit, Pose};
        CharSpec {
            hair: Hair::ALL[i % Hair::ALL.len()].0,
            outfit: Outfit::ALL[i % Outfit::ALL.len()].0,
            pose: Pose::ALL[i % Pose::ALL.len()].0,
            face: Face::ALL[i % Face::ALL.len()].0,
            ..CharSpec::default()
        }
    }

    /// Every hair, outfit, pose and face at least once, in all three kinds of drawing.
    #[test]
    fn every_character_can_stand_in_space() {
        std::thread::scope(|t| {
            for part in 0..4 {
                t.spawn(move || {
                    for i in (part..24).step_by(4) {
                        let mut s = Solid::of(&someone(i)).unwrap();
                        let k = i as f32;
                        s.turn = [k * 47.0 - 180.0, k * 11.0 % 60.0 - 30.0, 0.0];
                        s.style = Style::ALL[i % 3].0;
                        let svg = s.svg([30.0, 60.0]);
                        assert!(svg.len() > 500, "{s:?}");
                        assert!(!svg.contains("NaN") && !svg.contains("inf"), "{s:?}");
                    }
                });
            }
        });
    }

    #[test]
    fn a_character_goes_into_space_and_back() {
        let who = someone(3);
        let mut o = Object::new(
            "Character",
            [50.0, 60.0],
            [30.0, 60.0],
            Kind::Character(who),
        );
        let was = o.clone();
        assert!(o.change_space());
        let Kind::Solid(s) = &o.kind else {
            panic!("still flat")
        };
        assert!(s.has_joints() && s.who.is_some());
        assert!(o.change_space());
        assert_eq!(o.kind, was.kind);
        for i in 0..2 {
            assert!(
                (o.pos[i] - was.pos[i]).abs() < 3.0,
                "{:?} {:?}",
                o.pos,
                was.pos
            );
            assert!(
                (o.size[i] / was.size[i] - 1.0).abs() < 0.1,
                "{:?} {:?}",
                o.size,
                was.size
            );
        }
    }

    /// The hand goes where it was pulled and everything else stays, also on the page.
    #[test]
    fn a_limb_in_space_is_pulled_alone() {
        use crate::pose::Joint;
        for (turn, i) in [(0.0, 0), (35.0, 1), (-60.0, 4)] {
            let mut s = Solid::of(&someone(i)).unwrap();
            s.turn = [turn, 0.0, 0.0];
            let mut o = Object::new("3D figure", [50.0, 60.0], [30.0, 60.0], Kind::Solid(s));
            let was = o.joints();
            let elbow = was.iter().find(|j| j.0 == Joint::Elbow(1)).unwrap().1;
            let hand = was.iter().find(|j| j.0 == Joint::Hand(1)).unwrap().1;
            let to = [elbow[0] + (hand[0] - elbow[0]) * 0.5, elbow[1] + 4.0];
            o.pull(Joint::Hand(1), to, false, false);
            for ((j, a), (_, b)) in was.iter().zip(o.joints()) {
                let far = (a[0] - b[0]).hypot(a[1] - b[1]);
                match j {
                    Joint::Hand(1) => {
                        let off = (to[0] - b[0]).hypot(to[1] - b[1]);
                        assert!(off < 1.0, "{turn}: the hand is {off} mm away");
                    }
                    Joint::Elbow(1) => {}
                    _ => assert!(far < 0.3, "{turn}: {j:?} moved by {far} mm"),
                }
            }
        }
    }

    #[test]
    fn every_figure_can_be_turned_any_way() {
        for (f, _) in Figure::ALL {
            for i in 0..60 {
                let t = i as f32;
                let s = Solid {
                    turn: [t * 47.0 - 180.0, t * 31.0 - 180.0, t * 13.0],
                    depth: (t % 11.0) / 10.0,
                    pose: i % POSES.len(),
                    build: Build::ALL[i % 4].0,
                    dims: [0.2 + t % 3.0, 1.0, 0.4 + t % 2.0],
                    ..Solid::new(f)
                };
                let d = s.drawing();
                assert!(
                    d.area.w() > 0.05
                        && d.area.h() > 0.05
                        && d.area.w() < 40.0
                        && !d.items.is_empty(),
                    "{s:?}"
                );
                let svg = s.svg([30.0, 40.0]);
                assert!(!svg.contains("NaN") && !svg.contains("inf"), "{s:?}");
            }
        }
    }

    #[test]
    fn the_mannequin_faces_the_viewer() {
        let marks = |yaw: f32| {
            Solid {
                turn: [yaw, 0.0, 0.0],
                ..Solid::default()
            }
            .drawing()
            .items
            .iter()
            .filter(|i| matches!(i, Item::Mark(_)))
            .count()
        };
        assert_eq!((marks(0.0), marks(180.0)), (2, 0));
        // Turned to the right the toes point to the right of the heels.
        let d = Solid {
            turn: [90.0, 0.0, 0.0],
            depth: 0.0,
            ..Solid::default()
        }
        .drawing();
        assert!(d.area.x1 > -d.area.x0 * 0.9, "{:?}", d.area);
    }

    #[test]
    fn a_box_shows_the_right_sides() {
        let seen = |turn: V| {
            Solid {
                turn,
                depth: 0.0,
                ..Solid::new(Figure::Box)
            }
            .drawing()
            .items
            .len()
        };
        assert_eq!(
            (
                seen([0.0; 3]),
                seen([30.0, 0.0, 0.0]),
                seen([30.0, 20.0, 0.0]),
                seen([210.0, -20.0, 0.0])
            ),
            (1, 2, 3, 3)
        );
        // From above the lid is brighter than the sides and lies higher.
        let d = Solid {
            turn: [0.0, 40.0, 0.0],
            depth: 0.0,
            ..Solid::new(Figure::Box)
        }
        .drawing();
        let mut v: Vec<(f32, u8)> = d
            .items
            .iter()
            .map(|i| {
                if let Item::Fill(v, c) = i {
                    (bbox(v).center()[1], c[0])
                } else {
                    panic!()
                }
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(v[0].1 > v[1].1, "{v:?}");
    }

    #[test]
    fn turning_keeps_the_place_and_the_scale() {
        let mut o = Object::figure("", Solid::new(Figure::Ball), [50.0, 60.0], 20.0);
        o.reshape(Solid {
            turn: [70.0, -40.0, 5.0],
            ..Solid::new(Figure::Ball)
        });
        assert!(
            (o.size[1] - 20.0).abs() < 0.4 && len(sub(o.pos, [50.0, 60.0])) < 0.3,
            "{:?} {:?}",
            o.pos,
            o.size
        );
        // A longer box is wider, not lower.
        let flat = Solid {
            turn: [0.0; 3],
            depth: 0.0,
            ..Solid::new(Figure::Box)
        };
        let mut o = Object::figure("", flat.clone(), [50.0, 60.0], 20.0);
        o.reshape(Solid {
            dims: [3.0, 1.0, 1.0],
            ..flat
        });
        assert!((o.size[0] - 60.0).abs() < 0.1 && (o.size[1] - 20.0).abs() < 0.1);
    }

    #[test]
    fn an_unchanged_figure_stays_exactly_as_it_is_and_another_takes_as_much_room() {
        let mut o = Object::figure("", Solid::new(Figure::Person), [31.3, 47.7], 63.1);
        let was = o.clone();
        let Kind::Solid(s) = o.kind.clone() else {
            unreachable!()
        };
        (0..50).for_each(|_| o.reshape(s.clone()));
        assert!(o == was);
        o.reshape(Solid::new(Figure::Box));
        assert!((o.size[0] * o.size[1] / (was.size[0] * was.size[1]) - 1.0).abs() < 0.01);
        assert!(o.size[1] < was.size[1] * 0.9 && o.pos == was.pos);
    }

    #[test]
    fn a_figure_shows_the_pose_and_the_view_it_has_now() {
        use crate::assets::{Pose, View};
        let mut s = Solid::of(&someone(3)).unwrap();
        let first = s.shown().unwrap();
        assert!(first.free.is_none());
        // Turned and posed by hand, it has another view and none of the ready poses.
        s.turn[0] = 180.0;
        let ready = s.joints.clone();
        s = s.pull(Joint::Hand(0), [0.3, -0.6], Reach::Keep);
        let now = s.shown().unwrap();
        assert!(now.view == View::Back && now.free.is_some());
        // Another face changes neither.
        let (pulled, mut new) = (s.joints.clone(), now.clone());
        new.face = crate::assets::Face::Cry;
        s.choose(&now, new);
        assert!(s.joints == pulled && s.turn[0] == 180.0);
        // The same ready pose can be taken again, and the figure stays turned.
        let now = s.shown().unwrap();
        let mut new = now.clone();
        new.free = None;
        s.choose(&now, new);
        assert!(s.joints == ready && s.turn[0] == 180.0);
        let now = s.shown().unwrap();
        let mut new = now.clone();
        (new.view, new.pose) = (View::Front, Pose::Jump);
        s.choose(&now, new);
        assert!(s.shown().unwrap().view == View::Front && s.joints != ready);
    }

    #[test]
    fn small_pieces_cover_the_same_area() {
        let v = vec![[0.0, 0.0], [10.0, 1.0], [7.0, 9.0], [4.0, 3.0], [-3.0, 8.0]];
        let area = |v: &[P]| {
            let n = v.len();
            (0..n)
                .map(|i| v[i][0] * v[(i + 1) % n][1] - v[(i + 1) % n][0] * v[i][1])
                .sum::<f32>()
                / 2.0
        };
        let all = in_cells(std::slice::from_ref(&v), 2.0);
        assert!(all.len() > 8);
        assert!((all.iter().map(|l| area(l)).sum::<f32>() - area(&v)).abs() < 0.01);
    }
}
