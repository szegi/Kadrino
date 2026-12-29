//! Three-dimensional figures: a jointed mannequin and simple solids, turned freely and drawn as vectors.
use crate::geom::{bbox, len, sub};
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
use std::fmt::Write;

/// A point in space: x to the right, y down, z towards the viewer.
type V = [f32; 3];

fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn times(a: V, k: f32) -> V {
    a.map(|v| v * k)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    if l < 1e-6 {
        [0.0, 0.0, 1.0]
    } else {
        times(a, 1.0 / l)
    }
}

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
        }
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

fn person(pose: &Pose, build: Build) -> Vec<Round> {
    // Head size, shoulders, hips, thickness, length of the body.
    let (hs, sh, hip, fat, long) = match build {
        Build::Man => (1.0, 0.84, 0.36, 1.0, 1.0),
        Build::Woman => (0.96, 0.68, 0.4, 0.84, 0.97),
        Build::Child => (1.0, 0.5, 0.26, 0.74, 0.58),
        Build::Hero => (0.95, 1.08, 0.38, 1.3, 1.08),
    };
    let x: V = [1.0, 0.0, 0.0];
    let up = unit(pose.torso);
    let hips: V = [0.0; 3];
    let waist = plus(hips, times(up, 0.75 * long));
    let neck = plus(hips, times(up, 2.35 * long));
    let (s, c) = pose.twist.to_radians().sin_cos();
    let wide = plus(times(x, c), times(cross(up, x), s));
    let head = unit(pose.head);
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
        let ahead = unit(plus(cross(x, l), times(l, 0.12)));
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

    /// The drawing in units of the model; the middle of the model is at zero.
    pub fn drawing(&self) -> Drawing {
        let (mut faces, mut rounds) = (vec![], vec![]);
        let circle = |y: f32, r: f32| {
            (0..AROUND * 3)
                .map(|i| (i as f32 / (AROUND * 3) as f32 * TAU).sin_cos())
                .map(|(s, c)| [c * r, y, s * r])
                .collect::<Vec<V>>()
        };
        match self.figure {
            Figure::Person => {
                rounds = person(&POSES[self.pose.min(POSES.len() - 1)], self.build);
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
        // The mannequin is as tall as the other solids, and its middle is in the middle.
        let every = |rounds: &[Round], faces: &[Face]| -> Vec<V> {
            rounds
                .iter()
                .flat_map(|r| {
                    r.rings
                        .iter()
                        .flatten()
                        .chain(r.ends.iter().flat_map(|e| &e.0))
                })
                .chain(faces.iter().flat_map(|f| &f.0))
                .copied()
                .collect()
        };
        let (mut mid, mut k) = ([0.0; 3], self.dims.map(|d| d.clamp(0.05, 20.0)));
        if body {
            let all = every(&rounds, &faces);
            let side = |i: usize| {
                all.iter()
                    .fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p[i]), m.1.max(p[i])))
            };
            mid = [0, 1, 2].map(|i| (side(i).0 + side(i).1) / 2.0);
            k = [1.0 / 7.2; 3];
        }
        let place = |p: V| self.turned([0, 1, 2].map(|i| (p[i] - mid[i]) * k[i]));
        let all: Vec<V> = every(&rounds, &faces).into_iter().map(place).collect();
        let far = all.iter().map(|p| dot(*p, *p).sqrt()).fold(0.01, f32::max);
        // The viewer stands at this distance; a far one gives no perspective.
        let eye = far * (1.45 / self.depth.clamp(0.001, 1.0)).max(1.45);
        let flat = |p: V| {
            let s = eye / (eye - p[2]);
            [p[0] * s, p[1] * s]
        };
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

impl Object {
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
}
