//! Characters in three dimensions: the same person as on the flat drawing, with the same face,
//! hair and clothes, but as a body that can be turned and posed in space.
//! Places are in units of the flat drawing: x to the right, y down, z towards the viewer.
use crate::assets::{self, CharSpec, Face, Hair, Outfit, Traits, View, darker};
use crate::model::{P, Rgb};
use crate::pets::{Ears, Extra, Patch, Snout, Tail};
use crate::pose::{Free, Gaze, Hand, Joint, Layer};
use crate::trace::{Net, V};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

pub fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn times(a: V, k: f32) -> V {
    a.map(|v| v * k)
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    if l < 1e-6 {
        [0.0, 0.0, 1.0]
    } else {
        times(a, 1.0 / l)
    }
}
fn far(a: V, b: V) -> f32 {
    let d = minus(a, b);
    dot(d, d).sqrt()
}
fn blend(a: V, b: V, t: f32) -> V {
    plus(times(a, 1.0 - t), times(b, t))
}
/// Turns a direction around an axis.
fn spin(v: V, axis: V, a: f32) -> V {
    let (s, c) = a.sin_cos();
    plus(
        plus(times(v, c), times(cross(axis, v), s)),
        times(axis, dot(axis, v) * (1.0 - c)),
    )
}
/// The shortest turn that brings one direction to another, done to a third one.
pub fn swing(v: V, from: V, to: V) -> V {
    let axis = cross(from, to);
    let s = dot(axis, axis).sqrt();
    if s < 1e-5 {
        return if dot(from, to) > 0.0 {
            v
        } else {
            spin(v, [1.0, 0.0, 0.0], PI)
        };
    }
    spin(v, times(axis, 1.0 / s), s.atan2(dot(from, to)))
}

const UP: V = [0.0, -1.0, 0.0];
const DOWN: V = [0.0, 1.0, 0.0];

/// A pose in space: directions of the parts of the body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Joints {
    /// From the hips to the neck, and from the neck to the top of the head.
    pub torso: V,
    pub head: V,
    /// Turn of the shoulders against the hips and of the face against the shoulders, in degrees.
    pub twist: f32,
    pub look: f32,
    pub arms: [[V; 2]; 2],
    pub legs: [[V; 2]; 2],
    /// Where the toes point; without it the foot follows the leg.
    pub feet: [Option<V>; 2],
    pub hands: [Hand; 2],
    /// The hand that holds a phone.
    pub phone: Option<usize>,
}

impl Default for Joints {
    fn default() -> Self {
        Joints {
            torso: UP,
            head: UP,
            twist: 0.0,
            look: 0.0,
            arms: [[[-0.2, 1.0, 0.0], DOWN], [[0.2, 1.0, 0.0], DOWN]],
            legs: [[[-0.05, 1.0, 0.0], DOWN], [[0.05, 1.0, 0.0], DOWN]],
            feet: [None; 2],
            hands: [Hand::Fist; 2],
            phone: None,
        }
    }
}

/// Lengths of the body.
pub struct Sizes {
    pub hips: V,
    /// Half of the distance between the hip joints.
    pub hip: f32,
    /// From the hips to the neck.
    pub spine: f32,
    /// Shoulder: to the side and below the neck.
    pub shoulder: P,
    pub arm: P,
    pub leg: P,
    /// From the neck to the top of the head, to the middle of the face, and to the tip of the nose.
    pub crown: f32,
    pub face: P,
    pub foot: f32,
}

pub const SIZES: Sizes = Sizes {
    hips: [0.0, 60.0, 0.0],
    hip: 14.0,
    spine: 126.0,
    shoulder: [34.0, 20.0],
    arm: [51.0, 47.0],
    leg: [55.0, 59.0],
    crown: 120.0,
    face: [47.0, 56.0],
    foot: 26.0,
};

/// A place with its own directions.
#[derive(Clone, Copy)]
pub struct Frame {
    pub o: V,
    pub x: V,
    pub y: V,
    pub z: V,
}

impl Frame {
    pub fn at(&self, p: V) -> V {
        plus(
            self.o,
            plus(
                times(self.x, p[0]),
                plus(times(self.y, p[1]), times(self.z, p[2])),
            ),
        )
    }
    fn way(&self, v: V) -> V {
        plus(
            times(self.x, v[0]),
            plus(times(self.y, v[1]), times(self.z, v[2])),
        )
    }
    fn inside(&self, p: V) -> V {
        let d = minus(p, self.o);
        [dot(d, self.x), dot(d, self.y), dot(d, self.z)]
    }
}

/// Places of the joints in space.
pub struct Skeleton {
    /// Zero in the neck, y down along the spine.
    pub chest: Frame,
    pub head: Frame,
    /// Shoulder, elbow, hand; hip, knee, ankle.
    pub arms: [[V; 3]; 2],
    pub legs: [[V; 3]; 2],
    /// Directions of the feet and the places of the toes.
    pub feet: [V; 2],
    pub toes: [V; 2],
    pub crown: V,
    pub nose: V,
}

impl Joints {
    pub fn chest(&self) -> [V; 3] {
        let up = unit(self.torso);
        let a = self.twist.to_radians();
        let turn = |v: V| spin(swing(v, UP, up), up, a);
        [
            turn([1.0, 0.0, 0.0]),
            times(up, -1.0),
            turn([0.0, 0.0, 1.0]),
        ]
    }

    pub fn skeleton(&self, k: &Sizes) -> Skeleton {
        let [x, y, z] = self.chest();
        let up = unit(self.torso);
        let neck = plus(k.hips, times(up, k.spine));
        let chest = Frame { o: neck, x, y, z };
        let top = unit(self.head);
        let turn = |v: V| spin(swing(v, up, top), top, -self.look.to_radians());
        let head = Frame {
            o: neck,
            x: turn(x),
            y: times(top, -1.0),
            z: turn(z),
        };
        let limb = |a: V, d: &[V; 2], l: P| {
            let b = plus(a, times(unit(d[0]), l[0]));
            [a, b, plus(b, times(unit(d[1]), l[1]))]
        };
        let side = |i: usize| i as f32 * 2.0 - 1.0;
        let arms = [0, 1].map(|i| {
            let a = chest.at([side(i) * k.shoulder[0], k.shoulder[1], 0.0]);
            limb(a, &self.arms[i], k.arm)
        });
        let legs = [0, 1].map(|i| {
            let a = plus(k.hips, [side(i) * k.hip, 0.0, 0.0]);
            limb(a, &self.legs[i], k.leg)
        });
        let feet = [0, 1].map(|i| match self.feet[i] {
            Some(f) => unit(f),
            None => {
                let shin = unit(self.legs[i][1]);
                let ahead = unit(cross([1.0, 0.0, 0.0], shin));
                unit(plus(
                    ahead,
                    plus(times(shin, 0.05), [side(i) * 0.3, 0.0, 0.0]),
                ))
            }
        });
        Skeleton {
            toes: [0, 1].map(|i| plus(legs[i][2], times(feet[i], k.foot))),
            crown: head.at([0.0, -k.crown, 0.0]),
            nose: head.at([0.0, -k.face[0], k.face[1]]),
            chest,
            head,
            arms,
            legs,
            feet,
        }
    }

    /// Repairs damaged numbers.
    pub fn mend(&mut self) {
        let well = Joints::default();
        let good = |v: &V| v.iter().all(|c| c.is_finite() && c.abs() < 1e3) && dot(*v, *v) > 1e-6;
        let fix = |v: &mut V, w: V| {
            if !good(v) {
                *v = w;
            }
        };
        fix(&mut self.torso, UP);
        fix(&mut self.head, UP);
        for (l, w) in
            (self.arms.iter_mut().chain(&mut self.legs)).zip(well.arms.iter().chain(&well.legs))
        {
            fix(&mut l[0], w[0]);
            fix(&mut l[1], w[1]);
        }
        for f in &mut self.feet {
            *f = f.filter(good);
        }
        for a in [&mut self.twist, &mut self.look] {
            *a = if a.is_finite() {
                a.clamp(-120.0, 120.0)
            } else {
                0.0
            };
        }
        self.phone = self.phone.filter(|i| *i < 2);
    }

    /// Left and right change places.
    pub fn mirror(&mut self) {
        let m = |v: V| [-v[0], v[1], v[2]];
        self.torso = m(self.torso);
        self.head = m(self.head);
        self.twist = -self.twist;
        self.look = -self.look;
        self.arms = [self.arms[1].map(m), self.arms[0].map(m)];
        self.legs = [self.legs[1].map(m), self.legs[0].map(m)];
        self.feet = [self.feet[1].map(m), self.feet[0].map(m)];
        self.hands.reverse();
        self.phone = self.phone.map(|i| 1 - i);
    }

    /// The pose of a flat character in space, and how far the figure should be turned so that
    /// it looks alike.
    pub fn of(s: &CharSpec) -> (Joints, f32) {
        use crate::assets::Pose;
        let k = &SIZES;
        let f = s.free.clone().unwrap_or_else(|| Free::ready(s.pose));
        let own = s.free.is_some();
        // Poses drawn as seen from the side: the right of the drawing is the front of the body.
        let aside = if own {
            s.view == View::Side
        } else {
            matches!(
                s.pose,
                Pose::Run | Pose::Punch | Pose::Kick | Pose::Hit | Pose::Fall
            )
        };
        let yaw = match s.view {
            View::Side => 75.0,
            _ if aside => 55.0,
            _ if !own && s.pose == Pose::Fly => 58.0,
            View::Front => -22.0,
            View::Turned => 38.0,
            View::Back => 160.0,
        };
        let (s1, c1) = f.lean.to_radians().sin_cos();
        let (s2, c2) = (f.lean + f.head).to_radians().sin_cos();
        let up = |s: f32, c: f32| if aside { [0.0, -c, s] } else { [s, -c, 0.0] };
        let mut j = Joints {
            torso: up(s1, c1),
            head: up(s2, c2),
            hands: f.hands,
            phone: f.phone,
            ..Joints::default()
        };
        let to = match f.gaze {
            Gaze::Same => yaw,
            Gaze::Front => 0.0,
            Gaze::Left => -38.0,
            Gaze::Right => 38.0,
            Gaze::FarLeft => -85.0,
            Gaze::FarRight => 85.0,
            Gaze::Away => 180.0,
        };
        j.look = ((to - yaw + 180.0_f32).rem_euclid(360.0) - 180.0).clamp(-85.0, 85.0);
        let [x, y, z] = j.chest();
        for i in 0..2 {
            let out = i as f32 * 2.0 - 1.0;
            // From the root of the limb to a joint, in the directions of the body.
            let way = |a: P, b: P, whole: f32| {
                let d = [b[0] - a[0], b[1] - a[1]];
                let short = (whole * whole - d[0] * d[0] - d[1] * d[1]).max(0.0).sqrt();
                (d, short)
            };
            let l = f.arms[i];
            let (d, _) = way(l[0], l[2], k.arm[0] + k.arm[1]);
            let (e, bent) = way(l[0], l[1], k.arm[0]);
            // A limb drawn much shorter points at the viewer.
            let drawn = |l: &[P; 3]| {
                crate::geom::len(crate::geom::sub(l[1], l[0]))
                    + crate::geom::len(crate::geom::sub(l[2], l[1]))
            };
            let whole = k.arm[0] + k.arm[1];
            let toward = if own && drawn(&l) < whole * 0.8 {
                (whole * whole * 0.96 - d[0] * d[0] - d[1] * d[1])
                    .max(0.0)
                    .sqrt()
            } else {
                0.0
            };
            // In a ready pose it is only drawn too short.
            let grown = |d: P, l: &[P; 3], whole: f32| {
                let near = !aside && l[2][0].abs() < 44.0;
                let k = if own || near {
                    1.0
                } else {
                    (whole / drawn(l)).clamp(1.0, 2.0)
                };
                d.map(|v| v * k)
            };
            let d = grown(d, &l, whole);
            let (hand, hint) = if aside {
                ([out * 6.0, d[1], d[0]], [out * bent.min(18.0), e[1], e[0]])
            } else {
                let [hx, hy] = l[2];
                let deep = match f.layers[i] {
                    Layer::Back => -34.0,
                    _ if toward > 0.0 => toward,
                    _ if hx.abs() < 44.0 && (-180.0..-58.0).contains(&hy) => 58.0,
                    _ if hx.abs() < 40.0 && (-58.0..66.0).contains(&hy) => {
                        37.0 - hx.abs() * 0.35 + if i == 0 { 9.0 } else { 0.0 }
                    }
                    _ => 6.0,
                };
                (
                    [d[0], d[1], deep],
                    [e[0], e[1], if deep > 20.0 { 8.0 } else { -bent.min(20.0) }],
                )
            };
            let local = |v: V| plus(times(x, v[0]), plus(times(y, v[1]), times(z, v[2])));
            j.arms[i] = bend(local(hand), local(hint), k.arm);
            let l = f.legs[i];
            let (d, _) = way(l[0], l[2], k.leg[0] + k.leg[1]);
            let (e, bent) = way(l[0], l[1], k.leg[0]);
            let whole = k.leg[0] + k.leg[1];
            let toward = if own && drawn(&l) < whole * 0.8 {
                (whole * whole * 0.96 - d[0] * d[0] - d[1] * d[1])
                    .max(0.0)
                    .sqrt()
            } else {
                0.0
            };
            let d = if aside { grown(d, &l, whole) } else { d };
            let sits = !own && s.pose == Pose::Sit;
            j.legs[i] = if sits {
                [[out * 0.28, 0.1, 1.0], DOWN]
            } else if aside {
                bend([out * 4.0, d[1], d[0]], [0.0, e[1], e[0]], k.leg)
            } else {
                bend([d[0], d[1], toward], [e[0], e[1], bent.max(6.0)], k.leg)
            };
            j.feet[i] = f.feet[i].and_then(|a| {
                let (s, c) = a.to_radians().sin_cos();
                match aside {
                    true => Some([0.0, s, c]),
                    // Feet drawn to the sides stand forward in space.
                    false => (s.abs() > 0.45).then_some([c * 0.6, s, 0.5]),
                }
            });
        }
        if !own && s.pose == Pose::Fly {
            j.torso = [0.0, -0.55, 0.85];
            j.head = [0.0, -0.9, 0.45];
            j.arms = [
                [[-0.5, 0.5, -0.5], [-0.1, 0.5, -0.8]],
                [[0.12, -0.35, 1.0], [0.0, -0.3, 1.0]],
            ];
            j.legs = [
                [[-0.06, 0.55, -0.9]; 2],
                [[0.08, 0.75, -0.7], [0.0, 0.0, -1.0]],
            ];
        }
        (j, yaw)
    }
}

/// Directions of a limb that reaches a place; the middle joint goes as near the hint as it can.
/// All places are counted from the root.
pub fn bend(to: V, hint: V, l: P) -> [V; 2] {
    let whole = l[0] + l[1];
    let d = far(to, [0.0; 3]).max(0.01);
    let r = d.clamp((l[0] - l[1]).abs() + 0.02 * whole, whole * 0.9995);
    let way = times(to, 1.0 / d);
    let along = (r * r + l[0] * l[0] - l[1] * l[1]) / (2.0 * r);
    let up = (l[0] * l[0] - along * along).max(0.0).sqrt();
    let mut pole = minus(hint, times(way, dot(hint, way)));
    if dot(pole, pole) < 1e-3 * whole {
        // A straight limb bends forward, or down when it points at the viewer.
        let v = if way[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            DOWN
        };
        pole = minus(v, times(way, dot(v, way)));
    }
    let mid = plus(times(way, along), times(unit(pole), up));
    [unit(mid), unit(minus(times(way, r), mid))]
}

/// How far a pulled joint goes in depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// It stays as far from the viewer as it is.
    Keep,
    /// The limb is stretched towards the viewer.
    Near,
    /// The limb is stretched away from the viewer.
    Away,
}

/// Pulls a joint. `to` tells the place under the pointer at a depth, `eye` is the direction to
/// the viewer.
pub fn pull(j: &mut Joints, k: &Sizes, joint: Joint, eye: V, to: &dyn Fn(f32) -> V, how: Reach) {
    let s = j.skeleton(k);
    let deep = |p: V| dot(p, eye);
    // The place on a sphere around the root seen under the pointer.
    let ball = |root: V, r: f32, back: bool| {
        let sign = if back { -1.0 } else { 1.0 };
        let (mut p, mut z) = (to(deep(root)), deep(root));
        // Perspective moves the place a little when the depth changes.
        for _ in 0..4 {
            let q = to(z);
            let d = minus(q, root);
            let side = minus(d, times(eye, dot(d, eye)));
            z = deep(root) + sign * (r * r - dot(side, side)).max(0.0).sqrt();
            p = to(z);
        }
        p
    };
    match joint {
        Joint::Hand(i) | Joint::Foot(i) => {
            let arm = matches!(joint, Joint::Hand(_));
            let (l, size) = if arm {
                (s.arms[i], k.arm)
            } else {
                (s.legs[i], k.leg)
            };
            let whole = size[0] + size[1];
            let mut at = match how {
                Reach::Keep => to(deep(l[2])),
                _ => ball(l[0], whole * 0.995, how == Reach::Away),
            };
            if how == Reach::Keep {
                // A hand does not go into the body: it slides over the nearer side of it.
                let unit = k.spine / SIZES.spine;
                let hits = |p: V| {
                    let (c, h) = (s.chest.inside(p), s.head.inside(p));
                    let egg = |p: V, m: V, r: V| {
                        (0..3)
                            .map(|i| ((p[i] / unit - m[i]) / r[i]).powi(2))
                            .sum::<f32>()
                            < 1.0
                    };
                    c[1] / unit > 0.0
                        && c[1] / unit < 140.0
                        && egg([c[0], 0.0, c[2]], [0.0; 3], [46.0, 1.0, 36.0])
                        || egg(h, [0.0, -59.0, 0.0], [56.0, 64.0, 58.0])
                };
                let sign = if deep(l[2]) < deep(s.chest.at([0.0, k.spine * 0.4, 0.0])) - 4.0 * unit
                {
                    -1.0
                } else {
                    1.0
                };
                let z = deep(l[2]);
                let step = 3.0 * unit;
                if arm && hits(at) {
                    at = (1..50)
                        .map(|n| to(z + sign * n as f32 * step))
                        .find(|p| !hits(*p))
                        .unwrap_or(at);
                }
            }
            let new = bend(minus(at, l[0]), minus(l[1], l[0]), size);
            if arm {
                j.arms[i] = new;
            } else {
                // The foot keeps its place against the shin.
                j.feet[i] = j.feet[i].map(|f| swing(unit(f), unit(j.legs[i][1]), new[1]));
                j.legs[i] = new;
            }
        }
        Joint::Elbow(i) | Joint::Knee(i) => {
            let arm = matches!(joint, Joint::Elbow(_));
            let (l, size) = if arm {
                (s.arms[i], k.arm)
            } else {
                (s.legs[i], k.leg)
            };
            let back = match how {
                Reach::Keep => deep(l[1]) < deep(l[0]),
                h => h == Reach::Away,
            };
            let way = unit(minus(ball(l[0], size[0], back), l[0]));
            if arm {
                j.arms[i][0] = way;
            } else {
                j.legs[i][0] = way;
            }
        }
        Joint::Toe(i) => {
            let a = s.legs[i][2];
            let back = match how {
                Reach::Keep => deep(s.toes[i]) < deep(a),
                h => h == Reach::Away,
            };
            j.feet[i] = Some(unit(minus(ball(a, k.foot, back), a)));
        }
        Joint::Chest => {
            let c = plus(k.hips, times(unit(j.torso), k.spine * 0.6));
            let back = match how {
                Reach::Keep => deep(c) < deep(k.hips),
                h => h == Reach::Away,
            };
            let new = unit(minus(ball(k.hips, k.spine * 0.6, back), k.hips));
            let old = unit(j.torso);
            // Arms and the head go along.
            let go = |v: V| swing(unit(v), old, new);
            j.arms = j.arms.map(|a| a.map(go));
            j.head = go(j.head);
            j.torso = new;
        }
        Joint::Head => {
            let c = s.crown;
            let back = match how {
                Reach::Keep => deep(c) < deep(s.head.o),
                h => h == Reach::Away,
            };
            let way = unit(minus(ball(s.head.o, k.crown, back), s.head.o));
            let up = unit(j.torso);
            // A neck does not bend further than this.
            let most = 65f32.to_radians();
            let a = dot(way, up).clamp(-1.0, 1.0).acos();
            j.head = if a > most {
                spin(up, unit(cross(up, way)), most)
            } else {
                way
            };
        }
        Joint::Nose => {
            let miss = |look: f32| {
                let n = Joints { look, ..j.clone() }.skeleton(k).nose;
                // Of two places seen alike the nearer one counts.
                let d = minus(to(deep(n)), n);
                dot(d, d).sqrt() + 0.02 * k.spine / SIZES.spine * (look - j.look).abs()
            };
            let best = |v: &mut dyn Iterator<Item = f32>| {
                v.map(|a| (miss(a), a))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map_or(j.look, |x| x.1)
            };
            let rough = best(&mut (-19..=19).map(|i| i as f32 * 5.0));
            j.look = best(&mut (-9..=9).map(|i| (rough + i as f32 * 0.5).clamp(-95.0, 95.0)));
        }
    }
}

/// A flat drawing lying on a surface: places on the drawing are changed to places in space.
pub struct Decal {
    pub svg: String,
    pub on: Box<dyn Fn(P) -> V>,
    /// Drawn right after the materials of this and earlier layers.
    pub layer: usize,
}

pub struct Puppet {
    pub nets: Vec<Net>,
    /// Colours of the materials; the first one is not used.
    pub colors: Vec<Rgb>,
    pub decals: Vec<Decal>,
    /// Pairs of materials with no line between them.
    pub soft: Vec<(u8, u8)>,
    /// Material layers: 0 for the trunk, 1 for the head, 2 for all the rest.
    pub layers: Vec<usize>,
}

/// Parts of the body; the same material of two parts gets a line where one lies before the other.
pub const TRUNK: u8 = 1;
pub const HEAD: u8 = 2;
pub const HAIR: u8 = 3;
const NECK: u8 = 4;
pub const EARS: u8 = 5;
const HOOD: u8 = 7;
const CAPE: u8 = 8;
const TAIL: u8 = 9;
const HAT: u8 = 10;
const ARMS: u8 = 20;
const LEGS: u8 = 40;

/// A point of a rounded oval; the angle in degrees goes from the front to the right.
fn oval(a: f32, w: f32, front: f32, back: f32, p: f32) -> P {
    let (s, c) = a.to_radians().sin_cos();
    let r = (s.abs().powf(p) + c.abs().powf(p)).powf(-1.0 / p);
    [w * s * r, if c > 0.0 { front } else { back } * c * r]
}

/// The angle where the front of the oval has this place across.
fn across(x: f32, w: f32, p: f32) -> f32 {
    let t = (x / w.max(0.01)).clamp(-1.0, 1.0);
    t.atan2((1.0 - t.abs().powf(p)).max(0.0).powf(1.0 / p))
        .to_degrees()
}

/// A value between the points of a table.
fn along(t: &[P], x: f32) -> f32 {
    let i = t
        .iter()
        .position(|p| p[0] >= x)
        .unwrap_or(t.len() - 1)
        .max(1);
    let (a, b) = (t[i - 1], t[i]);
    let k = ((x - a[0]) / (b[0] - a[0]).max(1e-4)).clamp(0.0, 1.0);
    a[1] + (b[1] - a[1]) * k
}

/// Angle of a place of the unrolled surface in -180..180.
fn angle(u: f32) -> f32 {
    (u + 180.0).rem_euclid(360.0) - 180.0
}

const TOP: f32 = -178.0;
const CHIN: f32 = -72.0;

/// Half of the width of the head at a height, as on the flat drawing.
fn cheek(y: f32) -> f32 {
    if y <= -132.0 {
        let t = ((y - TOP) / 46.0).max(0.0).sqrt();
        96.0 * t * (1.0 - t) + 46.0 * t * t
    } else {
        let t = (116.0 - (13456.0 - 224.0 * (y + 132.0)).max(0.0).sqrt()) / 112.0;
        46.0 * (1.0 - t * t).max(0.0)
    }
}

/// Half of the width and the depth of the trunk at a height.
const TRUNK_W: [P; 9] = [
    [-66.0, 13.0],
    [-63.0, 27.0],
    [-58.0, 35.0],
    [-50.0, 37.5],
    [14.0, 34.5],
    [48.0, 32.5],
    [66.0, 32.0],
    [76.0, 25.0],
    [84.0, 5.0],
];
const TRUNK_D: [P; 7] = [
    [-66.0, 9.0],
    [-58.0, 16.0],
    [-36.0, 23.0],
    [14.0, 20.0],
    [60.0, 22.0],
    [74.0, 18.0],
    [84.0, 3.0],
];

struct Maker {
    p: Puppet,
    neck: Frame,
}

fn range(from: f32, to: f32, n: usize) -> Vec<f32> {
    (0..=n)
        .map(|i| from + (to - from) * i as f32 / n as f32)
        .collect()
}

impl Maker {
    fn color(&mut self, c: Rgb, layer: usize) -> u8 {
        self.p.colors.push(c);
        self.p.layers.push(layer);
        (self.p.colors.len() - 1) as u8
    }

    /// A surface over angles all around and heights.
    fn round(
        &mut self,
        part: u8,
        cols: usize,
        rows: &[f32],
        f: impl Fn(f32, f32) -> V,
        paint: impl Fn(P) -> u8 + 'static,
    ) {
        let (mut pts, mut uv) = (vec![], vec![]);
        for v in rows {
            for j in 0..cols {
                let u = j as f32 / cols as f32 * 360.0;
                pts.push(f(u, *v));
                uv.push([u, *v]);
            }
        }
        self.p.nets.push(Net {
            pts,
            uv,
            cols,
            round: true,
            part,
            paint: Box::new(paint),
        });
    }

    fn ball(&mut self, part: u8, f: &Frame, c: V, r: V, m: u8) {
        self.round(
            part,
            24,
            &range(0.0, 180.0, 14),
            |u, v| {
                let ((s, k), (t, h)) = (u.to_radians().sin_cos(), v.to_radians().sin_cos());
                f.at([c[0] + r[0] * s * t, c[1] - r[1] * h, c[2] + r[2] * k * t])
            },
            move |_| m,
        );
    }

    /// A tube along places with a radius in each, with round ends. `side` is the direction of
    /// the first radius, and `p` makes the section more like a box.
    fn tube(&mut self, part: u8, way: &[(V, P)], side: V, p: f32, m: u8) {
        let n = way.len();
        let mut rings: Vec<(V, V, P)> = vec![];
        let dir = |i: usize| unit(minus(way[(i + 1).min(n - 1)].0, way[i.saturating_sub(1)].0));
        let cap = |i: usize, k: f32, sign: f32| {
            let (s, c) = (k * PI / 2.0).sin_cos();
            let (at, r) = way[i];
            let d = dir(i);
            (
                plus(at, times(d, sign * c * r[0].min(r[1]))),
                d,
                r.map(|r| (r * s).max(0.02)),
            )
        };
        rings.extend((0..5).map(|k| cap(0, k as f32 / 5.0, -1.0)));
        rings.extend((0..n).map(|i| (way[i].0, dir(i), way[i].1)));
        rings.extend((0..5).rev().map(|k| cap(n - 1, k as f32 / 5.0, 1.0)));
        // The first radius is carried along without twisting.
        let mut s = side;
        let mut last = rings[0].1;
        let frames: Vec<(V, V, V, P)> = rings
            .iter()
            .map(|(c, d, r)| {
                s = swing(s, last, *d);
                last = *d;
                let x = unit(minus(s, times(*d, dot(s, *d))));
                (*c, x, cross(*d, x), *r)
            })
            .collect();
        let rows = range(0.0, (frames.len() - 1) as f32, frames.len() - 1);
        self.round(
            part,
            20,
            &rows,
            |u, v| {
                let (c, x, y, r) = frames[v as usize];
                let q = oval(u, r[0], r[1], r[1], p);
                plus(c, plus(times(x, q[0]), times(y, q[1])))
            },
            move |_| m,
        );
    }

    /// An arm or a leg: straight parts with a soft bend between them.
    fn limb(&mut self, part: u8, l: &[V; 3], r: [f32; 3], side: V, m: u8) {
        let [a, b, c] = *l;
        let soft = 0.32;
        let (p, q) = (blend(b, a, soft), blend(b, c, soft));
        let mut way: Vec<(V, P)> = vec![];
        for i in 0..4 {
            let t = i as f32 / 4.0;
            way.push((blend(a, p, t), [r[0] + (r[1] - r[0]) * t * (1.0 - soft); 2]));
        }
        for i in 0..=8 {
            let t = i as f32 / 8.0;
            way.push((blend(blend(p, b, t), blend(b, q, t), t), [r[1]; 2]));
        }
        for i in 1..=4 {
            let t = i as f32 / 4.0;
            way.push((blend(q, c, t), [r[1] + (r[2] - r[1]) * t; 2]));
        }
        self.tube(part, &way, side, 2.0, m);
    }

    fn cone(&mut self, part: u8, a: V, b: V, r: P, side: V, m: u8) {
        let way: Vec<(V, P)> = (0..=6)
            .map(|i| i as f32 / 6.0)
            .map(|t| (blend(a, b, t), r.map(|r| r * (1.0 - t).powf(0.85) + 0.8)))
            .collect();
        self.tube(part, &way, side, 2.0, m);
    }

    fn hand(&mut self, i: usize, s: &Skeleton, hand: Hand, m: u8) {
        let [_, b, c] = s.arms[i];
        let l = unit(minus(c, b));
        let front = s.chest.z;
        // The hand is wide across the direction of the look.
        let edge = {
            let e = cross(l, front);
            if dot(e, e) < 0.05 { s.chest.x } else { unit(e) }
        };
        let flat = cross(edge, l);
        let part = ARMS + i as u8 * 8 + 1;
        let f = Frame {
            o: c,
            x: edge,
            y: l,
            z: flat,
        };
        self.ball(part, &f, [0.0, 0.0, 0.0], [12.0, 12.5, 10.5], m);
        let mut finger = |n: u8, a: f32, from: f32, to: f32| {
            let (s, k) = a.sin_cos();
            let d = f.way([s, k, 0.0]);
            let at = |r: f32| plus(c, times(d, r));
            self.tube(
                part + n,
                &[(at(from), [6.2; 2]), (at(to), [5.6; 2])],
                flat,
                2.0,
                m,
            );
        };
        // The thumb is on the upper side.
        let up = if dot(edge, UP) > 0.0 { 1.0 } else { -1.0 };
        match hand {
            Hand::Fist => {}
            Hand::Spread => {
                for (n, a) in [-0.95, -0.32, 0.32, 0.95].into_iter().enumerate() {
                    finger(n as u8 + 1, a, 6.0, 19.0);
                }
            }
            Hand::Point => finger(1, 0.0, 6.0, 27.0),
            Hand::Thumb => finger(1, up * 1.35, 5.0, 24.0),
        }
    }

    fn shoe(&mut self, i: usize, s: &Skeleton, m: u8) {
        let f = s.feet[i];
        let shin = unit(minus(s.legs[i][2], s.legs[i][1]));
        let mut down = minus(shin, times(f, dot(shin, f)));
        if dot(down, down) < 0.02 {
            down = DOWN;
        }
        let down = unit(minus(down, times(f, dot(down, f))));
        let side = cross(down, f);
        let o = s.legs[i][2];
        let high = [[0.0, 20.0], [0.35, 25.0], [0.62, 17.0], [1.0, 11.0]];
        self.round(
            LEGS + i as u8 * 4 + 1,
            24,
            &range(0.0, 1.0, 16),
            |u, v| {
                // Round heel and toes, flat sole.
                let end = (1.0 - (2.0 * v - 1.0).abs().powi(5)).max(0.0).sqrt();
                let h = along(&high, v) * end.max(0.03);
                let w = (10.0 + 2.5 * (v * PI).sin()) * end.max(0.03);
                let q = oval(u, w, h, 4.0 * end.max(0.03), 2.4);
                let at = plus(times(f, -12.0 + 40.0 * v), times(down, 14.0 - q[1]));
                plus(o, plus(at, times(side, q[0])))
            },
            move |_| m,
        );
    }

    fn at_neck(&self, p: V) -> V {
        self.neck.at([p[0], p[1] + 66.0, p[2]])
    }
}

/// Half of the width and of the depth of the clothes at a height.
fn girth(o: Outfit, y: f32) -> P {
    let two = |w: &[P], d: &[P]| [along(w, y), along(d, y)];
    match o {
        Outfit::Dress if y > -40.0 => two(
            &[[-40.0, 36.0], [14.0, 29.0], [104.0, 58.0]],
            &[[-40.0, 22.5], [14.0, 18.0], [104.0, 40.0]],
        ),
        Outfit::Coat if y > 14.0 => two(
            &[[14.0, 36.0], [110.0, 43.0]],
            &[[14.0, 22.0], [110.0, 32.0]],
        ),
        Outfit::Suit if y > 14.0 => {
            two(&[[14.0, 35.0], [76.0, 36.0]], &[[14.0, 21.0], [76.0, 25.0]])
        }
        _ => two(&TRUNK_W, &TRUNK_D),
    }
}

/// The place on the trunk for an angle and a height of the flat drawing.
fn trunk(s: &Skeleton, outfit: Outfit) -> impl Fn(f32, f32) -> V + Clone + 'static {
    let chest = s.chest;
    let hips = chest.at([0.0, SIZES.spine, 0.0]);
    let thighs = [0, 1].map(|i| unit(minus(s.legs[i][1], s.legs[i][0])));
    let roots = [s.legs[0][0], s.legs[1][0]];
    let mean = times(plus(thighs[0], thighs[1]), 0.5);
    let up = times(chest.y, -1.0);
    // The hips lie between the directions of the trunk and of the legs.
    let base = unit(minus(times(up, 1.0), times(mean, 0.45)));
    let across_of = |up: V| {
        let x: V = [1.0, 0.0, 0.0];
        let x = unit(minus(x, times(up, dot(x, up))));
        (x, cross(x, times(up, -1.0)))
    };
    let (bx, bz) = across_of(base);
    let (tx, tz) = across_of(unit(times(mean, -1.0)));
    let skirt = matches!(outfit, Outfit::Dress | Outfit::Coat);
    move |a: f32, y: f32| {
        let [w, d] = girth(outfit, y);
        // From the hips to the ribs the body turns into the direction of the chest.
        let t = ((60.0 - y) / 70.0).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let x = unit(blend(bx, chest.x, t));
        let z = unit(blend(bz, chest.z, t));
        let mut o = if y <= 60.0 {
            plus(hips, times(up, 60.0 - y))
        } else {
            minus(hips, times(base, y - 60.0))
        };
        if !skirt || y <= 60.0 {
            let q = oval(a, w, d, d * 0.92, 2.4);
            return plus(o, plus(times(x, q[0]), times(z, q[1])));
        }
        // A skirt goes around both thighs and lies square to them.
        let t = ((y - 60.0) / 22.0).min(1.0);
        let (x, z) = (unit(blend(bx, tx, t)), unit(blend(bz, tz, t)));
        let c = [0, 1].map(|i| plus(roots[i], times(thighs[i], (y - 60.0) * 0.98)));
        o = times(plus(c[0], c[1]), 0.5);
        let apart = times(minus(c[1], c[0]), 0.5);
        let apart = [dot(apart, x), dot(apart, z)];
        let l = apart[0].hypot(apart[1]).max(0.1);
        let k = (y - 60.0) / 50.0;
        // On a seated figure it lies on the thighs instead of standing like a bell.
        let d = d * (1.0 - 0.5 * k.min(1.0) * (1.0 - unit(mean)[1].max(0.0)));
        let q = oval(a, w - 14.0 - 3.0 * k, d, d * 0.92, 2.4);
        let way = (q[0] * apart[0] + q[1] * apart[1]) / (l * w * 0.5);
        let way = way.clamp(-1.0, 1.0);
        plus(
            o,
            plus(
                times(x, q[0] + apart[0] * way),
                times(z, q[1] + apart[1] * way),
            ),
        )
    }
}

/// How far the nose, the snout or the beard stands out of the head.
fn bump(s: &CharSpec, x: f32, y: f32) -> f32 {
    let dome = |cy: f32, rx: f32, ry: f32, h: f32| {
        let r = (x / rx).powi(2) + ((y - cy) / ry).powi(2);
        h * (1.0 - r / 1.25).max(0.0).powf(1.4)
    };
    match &s.pet {
        Some(p) => match p.snout {
            Snout::Small => dome(-98.0, 28.0, 22.0, 10.0),
            Snout::Long => dome(-97.0, 31.0, 25.0, 15.0),
            Snout::Pig => dome(-113.0, 19.0, 12.0, 16.0),
            Snout::Cow => dome(-97.0, 39.0, 26.0, 13.0),
            Snout::Beak => {
                let k = (1.0 - (y + 111.0).abs() / 13.0).min(1.0 - x.abs() / 15.0);
                26.0 * k.max(0.0)
            }
        },
        None => {
            let low = if y > -110.0 { 4.5 } else { 10.0 };
            11.0 * (-(x / 5.5).powi(2) - ((y + 110.0) / low).powi(2)).exp()
        }
    }
}

/// Upper border of the beard at an angle.
fn whiskers(a: f32) -> f32 {
    along(
        &[
            [0.0, -107.0],
            [20.0, -103.5],
            [46.0, -101.0],
            [68.0, -112.0],
            [92.0, -126.0],
            [100.0, -60.0],
        ],
        a.abs(),
    )
}

/// The place on the head for an angle and a height, in the directions of the head.
fn skull(s: &CharSpec, nose: bool) -> impl Fn(f32, f32) -> V + 'static {
    let s = s.clone();
    move |a: f32, y: f32| {
        let w = cheek(y) * if s.pet.is_some() { 1.065 } else { 1.0 };
        let q = oval(a, w, w * 0.95, w * 0.97, 2.25);
        let jaw = 6.0 * ((y + 108.0) / 36.0).clamp(0.0, 1.0);
        let (mut x, mut y1, mut z) = (q[0], y, q[1] + jaw);
        if q[1] > 0.0 && nose {
            z += bump(&s, x, y);
        }
        if s.beard && s.pet.is_none() && y > whiskers(a) {
            // It makes the jaw bigger.
            let k = ((y - whiskers(a)) / 9.0).min(1.0) * 5.0;
            let l = x.hypot(z).max(1.0);
            (x, z) = (x + x / l * k, z + z / l * k);
            y1 += 9.0 * ((y + 96.0) / 24.0).clamp(0.0, 1.0);
        }
        [x, y1 + 66.0, z]
    }
}

/// Lower border of the hair, from the forehead to the nape, for the shell over the head.
fn hairline(h: Hair) -> &'static [P] {
    match h {
        Hair::Short => &[
            [-180.0, -95.0],
            [-130.0, -97.0],
            [-110.0, -112.0],
            [-100.0, -134.0],
            [-92.0, -134.0],
            [-84.0, -122.0],
            [-72.0, -130.0],
            [-58.0, -148.0],
            [-38.0, -159.0],
            [-24.0, -153.0],
            [-10.0, -148.0],
            [8.0, -152.0],
            [24.0, -158.0],
            [44.0, -154.0],
            [62.0, -144.0],
            [74.0, -130.0],
            [84.0, -122.0],
            [92.0, -134.0],
            [100.0, -134.0],
            [110.0, -112.0],
            [130.0, -97.0],
            [180.0, -95.0],
        ],
        Hair::Long => &[
            [-180.0, -10.0],
            [-150.0, -14.0],
            [-120.0, -10.0],
            [-84.0, -16.0],
            [-72.0, -40.0],
            [-68.0, -112.0],
            [-56.0, -134.0],
            [-30.0, -152.0],
            [14.0, -166.0],
            [40.0, -156.0],
            [58.0, -138.0],
            [68.0, -112.0],
            [72.0, -40.0],
            [84.0, -16.0],
            [120.0, -10.0],
            [150.0, -14.0],
            [180.0, -10.0],
        ],
        Hair::Bob => &[
            [-180.0, -78.0],
            [-120.0, -80.0],
            [-62.0, -84.0],
            [-54.0, -92.0],
            [-50.0, -120.0],
            [-46.0, -150.0],
            [0.0, -151.0],
            [46.0, -150.0],
            [50.0, -120.0],
            [54.0, -92.0],
            [62.0, -84.0],
            [120.0, -80.0],
            [180.0, -78.0],
        ],
        Hair::Bun | Hair::Ponytail => &[
            [-180.0, -98.0],
            [-130.0, -100.0],
            [-108.0, -116.0],
            [-98.0, -134.0],
            [-86.0, -126.0],
            [-60.0, -146.0],
            [-30.0, -160.0],
            [0.0, -165.0],
            [30.0, -160.0],
            [60.0, -146.0],
            [86.0, -126.0],
            [98.0, -134.0],
            [108.0, -116.0],
            [130.0, -100.0],
            [180.0, -98.0],
        ],
        Hair::Side => &[
            [-180.0, -96.0],
            [-130.0, -98.0],
            [-108.0, -114.0],
            [-98.0, -132.0],
            [-86.0, -118.0],
            [-74.0, -124.0],
            [-58.0, -144.0],
            [-46.0, -146.0],
            [-22.0, -137.0],
            [0.0, -134.0],
            [20.0, -138.0],
            [40.0, -148.0],
            [52.0, -152.0],
            [66.0, -140.0],
            [80.0, -122.0],
            [90.0, -122.0],
            [98.0, -132.0],
            [108.0, -114.0],
            [130.0, -98.0],
            [180.0, -96.0],
        ],
        Hair::Spiky => &[
            [-180.0, -92.0],
            [-160.0, -104.0],
            [-140.0, -92.0],
            [-120.0, -108.0],
            [-104.0, -104.0],
            [-94.0, -134.0],
            [-82.0, -124.0],
            [-64.0, -142.0],
            [-44.0, -148.0],
            [-32.0, -157.0],
            [-16.0, -142.0],
            [0.0, -158.0],
            [14.0, -142.0],
            [32.0, -157.0],
            [56.0, -150.0],
            [72.0, -136.0],
            [82.0, -124.0],
            [94.0, -134.0],
            [104.0, -104.0],
            [120.0, -108.0],
            [140.0, -92.0],
            [160.0, -104.0],
            [180.0, -92.0],
        ],
        Hair::Curly => &[
            [-180.0, -90.0],
            [-120.0, -94.0],
            [-88.0, -112.0],
            [-70.0, -120.0],
            [-56.0, -142.0],
            [-36.0, -150.0],
            [-22.0, -155.0],
            [-6.0, -147.0],
            [10.0, -155.0],
            [24.0, -148.0],
            [44.0, -152.0],
            [60.0, -138.0],
            [72.0, -118.0],
            [88.0, -112.0],
            [120.0, -94.0],
            [180.0, -90.0],
        ],
        Hair::Cap => &[
            [-180.0, -141.0],
            [-90.0, -143.0],
            [0.0, -151.0],
            [90.0, -143.0],
            [180.0, -141.0],
        ],
        Hair::Bald | Hair::Mohawk => &[],
    }
}

/// The place on the shell of hair, a little above the head.
fn shell(h: Hair, a: f32, y: f32) -> V {
    let (mut w, mut back) = if y < -132.0 {
        let k = (1.0 - ((-132.0 - y) / 62.0).powf(2.3))
            .max(0.0)
            .powf(1.0 / 2.3);
        (51.0 * k, 51.0 * k)
    } else {
        let w = cheek(y.min(-84.0)) + 5.0;
        (w, w)
    };
    if y >= -132.0 {
        match h {
            Hair::Long => {
                w = along(&[[-132.0, 51.0], [-60.0, 56.0], [-10.0, 48.0]], y);
                back = along(&[[-132.0, 51.0], [-80.0, 48.0], [-10.0, 40.0]], y);
            }
            Hair::Bob => {
                w = along(&[[-132.0, 51.0], [-98.0, 57.0], [-78.0, 53.0]], y);
                back = along(&[[-132.0, 51.0], [-100.0, 52.0], [-78.0, 46.0]], y);
            }
            _ => {}
        }
    }
    let q = oval(a, w, w * 0.96, back, 2.2);
    [q[0], y + 66.0, q[1]]
}

impl Maker {
    fn hair(&mut self, s: &CharSpec, k: &Skeleton, m: u8) {
        let f = k.head;
        let h = s.hair;
        let at = |p: V| f.at([p[0], p[1] + 66.0, p[2]]);
        let side = f.x;
        let line = hairline(h);
        if !line.is_empty() {
            let low = line.iter().fold(f32::MIN, |a, p| a.max(p[1]));
            let mut rows: Vec<f32> = (0..=14)
                .map(|i| -132.0 - 62.0 * (i as f32 / 14.0 * PI / 2.0).cos())
                .collect();
            if low > -130.0 {
                rows.extend(
                    range(-132.0, low + 1.0, ((low + 132.0) / 6.0) as usize + 1)
                        .iter()
                        .skip(1),
                );
            }
            self.round(
                HAIR,
                72,
                &rows,
                |a, y| f.at(shell(h, a, y)),
                move |[a, y]| if y < along(line, angle(a)) { m } else { 0 },
            );
        }
        match h {
            Hair::Bun => self.ball(HAIR, &f, [0.0, -118.0, -34.0], [18.0, 17.0, 18.0], m),
            Hair::Ponytail => {
                let way = [
                    ([0.0, -164.0, -40.0], 9.0),
                    ([0.0, -166.0, -58.0], 14.0),
                    ([0.0, -146.0, -76.0], 18.0),
                    ([0.0, -116.0, -80.0], 17.0),
                    ([0.0, -84.0, -72.0], 11.0),
                    ([0.0, -58.0, -62.0], 2.0),
                ]
                .map(|(p, r)| (at(p), [r, r * 0.8]));
                self.tube(HAIR, &way, side, 2.0, m);
            }
            Hair::Curly => {
                for (y, n, from, r) in [
                    (-184.0, 5, 0.0, 15.0),
                    (-166.0, 11, 0.0, 15.0),
                    (-144.0, 9, 58.0, 15.0),
                    (-122.0, 8, 72.0, 14.0),
                    (-103.0, 6, 96.0, 13.0),
                ] {
                    for i in 0..n {
                        // Around the whole head, or from one temple to the other over the nape.
                        let a = if from == 0.0 {
                            i as f32 / n as f32 * 360.0 + y
                        } else {
                            from + i as f32 / (n - 1) as f32 * (360.0 - 2.0 * from)
                        };
                        let p = shell(h, a, y);
                        self.ball(HAIR, &f, p, [r, r, r], m);
                    }
                }
            }
            Hair::Spiky => {
                for (y, n, from, long, up) in [
                    (-186.0, 3, 0.0, 26.0, 1.0),
                    (-172.0, 7, 0.0, 30.0, 0.55),
                    (-150.0, 8, 66.0, 30.0, 0.15),
                    (-124.0, 6, 98.0, 28.0, -0.1),
                ] {
                    for i in 0..n {
                        let a = if from == 0.0 {
                            i as f32 / n as f32 * 360.0 + y * 1.3
                        } else {
                            from + i as f32 / (n - 1) as f32 * (360.0 - 2.0 * from)
                        };
                        let p = shell(h, a, y);
                        let d = unit([p[0], (p[1] + 62.0) * 0.6 - up * 40.0, p[2]]);
                        let a = minus(p, times(d, 8.0));
                        self.cone(
                            HAIR,
                            f.at(a),
                            f.at(plus(a, times(d, long))),
                            [15.0, 13.0],
                            side,
                            m,
                        );
                    }
                }
            }
            Hair::Mohawk => {
                // A crest over the middle of the head, with teeth.
                self.round(
                    HAIR,
                    28,
                    &range(-42.0, 128.0, 60),
                    |u, v| {
                        let (s, c) = v.to_radians().sin_cos();
                        let tooth = ((v + 42.0) / 170.0 * 7.0).fract();
                        let end = (((v + 42.0) / 14.0).min((128.0 - v) / 14.0)).clamp(0.05, 1.0);
                        let (t, k) = u.to_radians().sin_cos();
                        let high = 13.0 + (15.0 - 15.0 * tooth) * end + 6.0 * end;
                        let r = 44.0 + high * k.max(0.0).powf(1.3);
                        [0.0; 3]
                            .iter()
                            .zip([t * 9.0 * end, -r * c * 1.12 + 7.0 - 66.0 + 4.0, -r * s])
                            .map(|(a, b)| a + b)
                            .collect::<Vec<f32>>()
                            .try_into()
                            .map(|p: V| f.at(p))
                            .unwrap_or(f.o)
                    },
                    move |_| m,
                );
            }
            Hair::Cap => {
                // The visor.
                self.round(
                    HAT,
                    40,
                    &range(0.0, 1.0, 8),
                    |u, v| {
                        let q = oval(u, 44.0 * v, 40.0 * v, 40.0 * v, 2.6);
                        let z = 44.0 + q[1];
                        f.at([
                            q[0],
                            -87.0 + 4.0 * v * v + (z - 40.0).max(0.0) * 0.12 + q[0] * q[0] * 0.004,
                            z,
                        ])
                    },
                    move |_| m,
                );
            }
            _ => {}
        }
    }

    fn animal(&mut self, s: &CharSpec, k: &Skeleton) {
        let Some(p) = &s.pet else { return };
        let f = k.head;
        let [fur, light, spot] = [
            self.color(p.fur, 2),
            self.color(p.light, 2),
            self.color(p.patch_color, 2),
        ];
        let at = |x: f32, y: f32, z: f32| f.at([x, y + 66.0, z]);
        let back = matches!(s.face, Face::Angry | Face::Scared | Face::Sad | Face::Cry);
        for side in [-1.0, 1.0] {
            let part = EARS + if side > 0.0 { 1 } else { 0 };
            // Laid back when angry or scared.
            let z = if back { -16.0 } else { 0.0 };
            match p.ears {
                Ears::Pointy => {
                    let tip = at(side * if back { 60.0 } else { 47.0 }, -198.0 - z * 0.3, z);
                    self.cone(
                        part,
                        at(side * 31.0, -152.0, 0.0),
                        tip,
                        [21.0, 11.0],
                        f.x,
                        fur,
                    );
                    let ahead = times(f.z, 6.5);
                    let base = plus(at(side * 33.0, -158.0, 0.0), ahead);
                    self.cone(
                        part,
                        base,
                        plus(blend(base, tip, 0.72), times(f.z, -0.5)),
                        [11.0, 5.5],
                        f.x,
                        light,
                    );
                }
                Ears::Round | Ears::Big => {
                    let big = p.ears == Ears::Big;
                    let (x, r) = if big { (45.0, 29.0) } else { (35.0, 17.0) };
                    let c = [side * x, -97.0, z * 0.4];
                    self.ball(part, &f, c, [r, r, r * 0.4], fur);
                    self.ball(
                        part,
                        &f,
                        [c[0], c[1], c[2] + r * 0.2],
                        [r * 0.6, r * 0.6, r * 0.28],
                        light,
                    );
                }
                Ears::Long => {
                    let lean = if back { 22.0 } else { 4.0 };
                    let way = [
                        (-160.0, 13.0),
                        (-185.0, 16.0),
                        (-212.0, 15.0),
                        (-232.0, 8.0),
                    ];
                    let row = |m: f32, d: f32| {
                        way.map(|(y, r): (f32, f32)| {
                            let t = (-160.0 - y) / 72.0;
                            (
                                at(
                                    side * (20.0 + lean * t),
                                    y * if m < 1.0 { 0.985 } else { 1.0 },
                                    z * t + d,
                                ),
                                [r * m, r * 0.45 * m],
                            )
                        })
                    };
                    self.tube(part, &row(1.0, 0.0), f.x, 2.0, fur);
                    self.tube(part, &row(0.55, 4.6), f.x, 2.0, light);
                }
                Ears::Floppy => {
                    let c = if p.patch == Patch::None {
                        self.color(darker(p.fur, 0.72), 2)
                    } else {
                        spot
                    };
                    let up = if matches!(s.face, Face::Happy | Face::Laugh | Face::Surprised) {
                        14.0
                    } else {
                        0.0
                    };
                    let way = [
                        (at(side * 34.0, -168.0, 0.0), [10.0, 9.0]),
                        (at(side * 52.0, -160.0, 0.0), [13.0, 9.0]),
                        (at(side * (59.0 + up * 0.5), -134.0 - up, 2.0), [17.0, 7.0]),
                        (at(side * (59.0 + up), -108.0 - up * 1.4, 4.0), [14.0, 6.0]),
                    ];
                    self.tube(part, &way, f.z, 2.0, c);
                }
                Ears::Horns => {
                    let horn = self.color([243, 230, 200], 2);
                    let way = [
                        (at(side * 26.0, -164.0, 0.0), [9.0; 2]),
                        (at(side * 42.0, -172.0, 0.0), [7.5; 2]),
                        (at(side * 48.0, -186.0, 0.0), [5.0; 2]),
                        (at(side * 42.0, -200.0, 0.0), [1.5; 2]),
                    ];
                    self.tube(part, &way, f.x, 2.0, horn);
                    let way = [
                        (at(side * 42.0, -140.0, 0.0), [10.0, 6.0]),
                        (at(side * 62.0, -147.0, 0.0), [13.0, 7.0]),
                        (at(side * 78.0, -142.0, 0.0), [6.0, 4.0]),
                    ];
                    self.tube(part, &way, f.y, 2.0, fur);
                }
                Ears::None => {}
            }
        }
        if p.patch == Patch::Mane {
            self.ball(HAIR, &f, [0.0, -59.0, -20.0], [62.0, 62.0, 34.0], spot);
            for i in 0..16 {
                let (s, c) = (i as f32 / 16.0 * TAU).sin_cos();
                let q = |r: f32| f.at([s * r, -59.0 - c * r, -12.0]);
                self.cone(HAIR, q(44.0), q(78.0), [14.0, 14.0], f.z, spot);
            }
        }
        // The tail hangs out of the clothes.
        let b = |x: f32, y: f32, z: f32| self.at_neck([x, y, z]);
        let (way, tip): (Vec<(V, P)>, Option<u8>) = match p.tail {
            Tail::None => (vec![], None),
            Tail::Thin | Tail::Tuft => (
                [
                    (0.0, 54.0, -18.0),
                    (8.0, 74.0, -46.0),
                    (18.0, 66.0, -72.0),
                    (24.0, 34.0, -80.0),
                    (22.0, 8.0, -72.0),
                ]
                .map(|(x, y, z)| (b(x, y, z), [6.5; 2]))
                .to_vec(),
                (p.tail == Tail::Tuft).then_some(spot),
            ),
            Tail::Bushy => (
                [
                    (0.0, 54.0, -18.0, 7.0),
                    (10.0, 72.0, -46.0, 14.0),
                    (22.0, 52.0, -72.0, 20.0),
                    (28.0, 14.0, -80.0, 17.0),
                    (26.0, -14.0, -74.0, 4.0),
                ]
                .map(|(x, y, z, r)| (b(x, y, z), [r; 2]))
                .to_vec(),
                None,
            ),
            Tail::Short => (
                vec![
                    (b(0.0, 54.0, -20.0), [10.0; 2]),
                    (b(0.0, 46.0, -32.0), [10.0; 2]),
                ],
                None,
            ),
            Tail::Curly => (
                (0..=14)
                    .map(|i| i as f32 / 14.0)
                    .map(|t| {
                        let (s, c) = (t * TAU * 1.4).sin_cos();
                        (
                            b(s * 11.0, 48.0 - c * 11.0 + 6.0, -22.0 - t * 22.0),
                            [4.5; 2],
                        )
                    })
                    .collect(),
                None,
            ),
        };
        if way.len() > 1 {
            self.tube(TAIL, &way, [1.0, 0.0, 0.0], 2.0, fur);
        }
        if p.tail == Tail::Bushy {
            let end: Vec<(V, P)> = way[3..]
                .iter()
                .map(|(p, r)| (*p, r.map(|r| r + 1.0)))
                .collect();
            self.tube(TAIL, &end, [1.0, 0.0, 0.0], 2.0, light);
        }
        if let (Some(m), Some(end)) = (tip, way.last()) {
            let at = Frame {
                o: end.0,
                ..self.neck
            };
            self.ball(TAIL, &at, [0.0; 3], [12.0, 15.0, 12.0], m);
        }
        let extra = self.color(p.extra_color, 2);
        let n = self.neck;
        if matches!(p.extra, Extra::Collar | Extra::Bell | Extra::Scarf) {
            let way: Vec<(V, P)> = (0..=24)
                .map(|i| (i as f32 / 24.0 * TAU).sin_cos())
                .map(|(s, c)| (n.at([s * 23.0, 1.0 + c * 4.0, c * 21.0]), [6.0; 2]))
                .collect();
            self.tube(NECK, &way, n.y, 2.0, extra);
        }
        if p.extra == Extra::Bell {
            let gold = self.color([255, 211, 61], 2);
            self.ball(NECK + 60, &n, [0.0, 14.0, 26.0], [9.5; 3], gold);
        }
        if p.extra == Extra::Scarf {
            self.cone(
                NECK,
                n.at([0.0, 6.0, 20.0]),
                n.at([0.0, 50.0, 26.0]),
                [22.0, 4.0],
                n.x,
                extra,
            );
        }
        if p.extra == Extra::Bow {
            let c = [30.0, -102.0, 26.0];
            for d in [-1.0, 1.0] {
                let far = plus(c, [d * 23.0, d * 8.0, 0.0]);
                self.cone(HAT, f.at(far), f.at(c), [13.0, 7.0], f.y, extra);
            }
            self.ball(HAT + 1, &f, plus(c, [0.0, 0.0, 3.0]), [7.5; 3], extra);
        }
        if p.extra == Extra::Crown {
            self.round(
                HAT,
                60,
                &range(0.0, 1.0, 6),
                |u, v| {
                    let (s, c) = u.to_radians().sin_cos();
                    let r = 30.0 - 3.0 * v;
                    f.at([s * r, -132.0 + 30.0 * v, c * r])
                },
                move |[u, v]| {
                    let t = (u / 60.0).rem_euclid(1.0);
                    if v > (0.5 - (t - 0.5).abs()) * 0.9 {
                        extra
                    } else {
                        0
                    }
                },
            );
        }
    }
}

/// Builds the body with everything it wears. `ahead` says how much the face is seen from the
/// front, 1 for exactly.
pub fn build(s: &CharSpec, j: &Joints, ahead: f32) -> Puppet {
    let k = j.skeleton(&SIZES);
    let mut m = Maker {
        p: Puppet {
            nets: vec![],
            colors: vec![[0; 3]],
            decals: vec![],
            soft: vec![],
            layers: vec![2],
        },
        neck: k.chest,
    };
    let fur = s.pet.as_ref().map(|p| p.fur);
    let skin_color = fur.unwrap_or(s.skin);
    let top = m.color(s.top, 0);
    let bottom = m.color(s.bottom, 0);
    let shade = m.color(darker(s.top, 0.78), 0);
    let black = m.color([17, 17, 17], 0);
    let face = m.color(skin_color, 1);
    let beard = m.color(s.hair_color, 1);
    let sleeve = m.color(s.top, 2);
    let trousers = m.color(s.bottom, 2);
    let skin = m.color(skin_color, 2);
    let hair = m.color(s.hair_color, 2);
    let shoes = m.color([43, 43, 51], 2);
    let dark = m.color(darker(s.top, 0.78), 2);
    let cape = m.color(darker(s.bottom, 0.8), 2);
    // The same cloth in another layer.
    m.p.soft.extend([
        (top, sleeve),
        (bottom, trousers),
        (face, skin),
        (top, shade),
        (shade, dark),
    ]);
    m.p.soft.push((beard, hair));

    // The trunk.
    let body = trunk(&k, s.outfit);
    let hem = match s.outfit {
        Outfit::Dress => 104.0,
        Outfit::Coat => 110.0,
        Outfit::Suit => 76.0,
        _ => 84.0,
    };
    let mut rows = vec![-66.0, -64.5, -63.0, -60.5, -58.0, -54.0];
    rows.extend(range(-50.0, 66.0, 24));
    if hem > 90.0 {
        rows.extend(range(66.0, hem, 9).iter().skip(1));
    } else {
        rows.extend(range(66.0, hem, 7).iter().skip(1));
    }
    let outfit = s.outfit;
    let f = body.clone();
    m.round(TRUNK, 64, &rows, f, move |[a, y]| match outfit {
        Outfit::Dress | Outfit::Suit => top,
        Outfit::Coat if (13.5..22.5).contains(&y) => black,
        Outfit::Coat => top,
        _ if y > 48.0 => bottom,
        Outfit::Stripes => {
            // A little lower in the front, as on the flat drawing.
            let d = y - 4.0 * a.to_radians().cos().max(0.0);
            if [-34.0, -8.0, 18.0].iter().any(|b| (d - b).abs() < 4.5) {
                shade
            } else {
                top
            }
        }
        _ => top,
    });
    let leg = if s.outfit == Outfit::Dress {
        skin
    } else {
        trousers
    };
    if hem != 84.0 {
        let hips = Frame {
            o: SIZES.hips,
            ..k.chest
        };
        m.ball(LEGS + 12, &hips, [0.0, 4.0, 0.0], [27.0, 20.0, 17.0], leg);
    }
    let on = {
        let body = body.clone();
        let o = s.outfit;
        move |q: P| {
            let w = girth(o, q[1])[0];
            body(across(q[0], w, 2.4), q[1])
        }
    };
    let c = crate::assets::hex(darker(s.top, 0.78));
    let cloth = match s.outfit {
        Outfit::Dress => r##"<path d="M-29 14 Q0 22 29 14" fill="none"/>"##.to_string(),
        Outfit::Coat => r##"<path d="M0 -56 L0 13 M0 23 V108 M-20 -62 L0 -30 L20 -62" fill="none"/>"##.into(),
        Outfit::Suit => r##"<path d="M-15 -62 L0 -8 L15 -62z" fill="#ffffff"/><path d="M-5 -60 H5 L7 -22 L0 -10 L-7 -22z" fill="#c0303a"/><path d="M-17 -62 L-24 -34 L0 -6 L24 -34 L17 -62 M0 -6 V75" fill="none"/>"##.into(),
        Outfit::Cape => format!(r##"<path d="M0 -40 L18 -26 L0 8 L-18 -26z" fill="{c}"/>"##),
        Outfit::Hoodie => format!(r##"<path d="M-22 44 L-16 16 H16 L22 44z" fill="{c}"/><path d="M-9 -54 V-26 M9 -54 V-26" fill="none" stroke="#ffffff" stroke-width="4"/>"##),
        _ => String::new(),
    };
    if !cloth.is_empty() {
        m.p.decals.push(Decal {
            svg: cloth,
            on: Box::new(on),
            layer: 0,
        });
    }

    // Arms and legs.
    for i in 0..2 {
        let part = ARMS + i as u8 * 8;
        m.limb(part, &k.arms[i], [11.5, 10.5, 10.0], k.chest.z, sleeve);
        m.hand(i, &k, j.hands[i], skin);
        let part = LEGS + i as u8 * 4;
        m.limb(part, &k.legs[i], [14.5, 12.5, 11.0], [0.0, 0.0, 1.0], leg);
        m.shoe(i, &k, shoes);
    }
    if let Some(i) = j.phone {
        let (h, up) = (k.arms[i][2], times(k.chest.y, -1.0));
        let at = plus(h, times(k.chest.z, 9.0));
        let way = [
            (plus(at, times(up, -4.0)), [8.0, 3.0]),
            (plus(at, times(up, 32.0)), [8.0, 3.0]),
        ];
        m.tube(ARMS + i as u8 * 8 + 7, &way, k.chest.x, 6.0, shoes);
    }

    // The neck, the head and its face.
    let way = [
        (k.chest.at([0.0, 8.0, 0.0]), [13.0, 12.0]),
        (k.chest.o, [11.0, 11.0]),
        (k.head.at([0.0, -22.0, 0.0]), [11.0, 11.0]),
    ];
    m.tube(NECK, &way, k.chest.x, 2.0, skin);
    let rows: Vec<f32> = (0..=56)
        .map(|i| -125.0 - 52.98 * (i as f32 / 56.0 * PI).cos())
        .collect();
    let (h, place) = (k.head, skull(s, true));
    let bearded = s.beard && s.pet.is_none();
    m.round(
        HEAD,
        96,
        &rows,
        |a, y| h.at(place(a, y)),
        move |[a, y]| {
            if bearded && y > whiskers(angle(a)) {
                beard
            } else {
                face
            }
        },
    );
    if s.pet.is_none() {
        // Long hair covers the ears.
        for x in [-45.0, 45.0]
            .into_iter()
            .filter(|_| !matches!(s.hair, Hair::Long | Hair::Bob))
        {
            m.ball(
                EARS + (x > 0.0) as u8,
                &h,
                [x, -56.0, -3.0],
                [9.0, 11.5, 7.0],
                skin,
            );
        }
        m.hair(s, &k, hair);
    } else {
        // Hair of an animal lies between its ears.
        if s.hair != Hair::Bald {
            m.hair(s, &k, hair);
        }
        m.animal(s, &k);
    }
    let mut svg = String::new();
    let look = Traits {
        view: View::Front,
        ..s.traits(s.pet.is_none() && ahead > 0.72)
    };
    match &s.pet {
        Some(p) => p.front(
            &mut svg,
            s.face,
            Traits {
                nose: false,
                ..look
            },
        ),
        None => assets::features(&mut svg, s.face, look),
    }
    if s.glasses {
        svg.push_str(assets::GLASSES);
    }
    // The nose of a human is drawn as a line, so the drawing does not climb it.
    let place = skull(s, s.pet.is_some());
    let wide = if s.pet.is_some() { 1.065 } else { 1.0 };
    let cow = (s.pet.as_ref()).is_some_and(|p| p.snout == Snout::Cow);
    m.p.decals.push(Decal {
        svg,
        on: Box::new(move |[x, y]| {
            let y = y.clamp(TOP + 0.5, CHIN - 0.5);
            let w = cheek(y) * wide;
            // The muzzle of a cow is wider than its chin; drawn flat it would reach the neck.
            let x = match (x.abs() / w.max(0.01) - 0.7) / 0.25 {
                far if cow && y > -112.0 && far > 0.0 => {
                    x.signum() * w * (0.7 + 0.25 * (1.0 - (-far).exp()))
                }
                _ => x,
            };
            let mut p = place(across(x, w, 2.25), y);
            // Whiskers stick out into the air.
            p[0] += (x.abs() - w).max(0.0) * x.signum();
            h.at(p)
        }),
        layer: 1,
    });

    // What hangs on the back.
    if s.outfit == Outfit::Hoodie {
        m.ball(HOOD, &k.chest, [0.0, -3.0, -13.0], [34.0, 14.0, 20.0], dark);
    }
    if s.outfit == Outfit::Cape {
        let (c, down) = (
            k.chest,
            unit(plus(
                plus(times(k.chest.y, 0.6), times(DOWN, 0.7)),
                times(k.chest.z, -0.3),
            )),
        );
        let (cols, rows) = (41, 30);
        let (mut pts, mut uv) = (vec![], vec![]);
        for r in 0..=rows {
            for q in 0..cols {
                let (v, u) = (
                    r as f32 / rows as f32,
                    q as f32 / (cols - 1) as f32 * 2.0 - 1.0,
                );
                // From the shoulders, around the back and down in folds.
                let top = c.at([
                    u * 31.0,
                    4.0 + 6.0 * (1.0 - u * u),
                    -6.0 - 14.0 * (1.0 - u * u),
                ]);
                let fold = (u * 8.5).cos() * 8.0 * v;
                let p = plus(top, times(down, v * 194.0));
                pts.push(plus(
                    p,
                    plus(
                        times(c.x, u * 44.0 * v),
                        times(c.z, fold - 10.0 * v * (1.0 - u * u)),
                    ),
                ));
                uv.push([u, v]);
            }
        }
        m.p.nets.push(Net {
            pts,
            uv,
            cols,
            round: false,
            part: CAPE,
            paint: Box::new(move |[u, v]| {
                if v < 0.94 + 0.05 * (u * 8.5 + PI).cos() {
                    cape
                } else {
                    0
                }
            }),
        });
    }
    m.p
}

/// Lines of a path as points close enough to follow a curved surface.
pub fn flatten(p: &resvg::usvg::tiny_skia_path::Path) -> Vec<Vec<P>> {
    use resvg::usvg::tiny_skia_path::PathSegment::*;
    let mut out: Vec<Vec<P>> = vec![];
    let mut now: Vec<P> = vec![];
    let go = |now: &mut Vec<P>, long: f32, f: &dyn Fn(f32) -> P| {
        let n = (long / 2.5).ceil().clamp(1.0, 60.0) as usize;
        now.extend((1..=n).map(|i| f(i as f32 / n as f32)));
    };
    for s in p.segments() {
        let a = now.last().copied().unwrap_or([0.0; 2]);
        let mix = |a: P, b: P, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let long = |a: P, b: P| crate::geom::len(crate::geom::sub(a, b));
        match s {
            MoveTo(q) => {
                if now.len() > 2 {
                    out.push(std::mem::take(&mut now));
                }
                now = vec![[q.x, q.y]];
            }
            LineTo(q) => {
                let q = [q.x, q.y];
                go(&mut now, long(a, q), &|t| mix(a, q, t));
            }
            QuadTo(b, q) => {
                let (b, q) = ([b.x, b.y], [q.x, q.y]);
                go(&mut now, (long(a, b) + long(b, q)) * 1.6, &|t| {
                    mix(mix(a, b, t), mix(b, q, t), t)
                });
            }
            CubicTo(b, c, q) => {
                let (b, c, q) = ([b.x, b.y], [c.x, c.y], [q.x, q.y]);
                go(
                    &mut now,
                    (long(a, b) + long(b, c) + long(c, q)) * 1.6,
                    &|t| {
                        let (x, y, z) = (mix(a, b, t), mix(b, c, t), mix(c, q, t));
                        mix(mix(x, y, t), mix(y, z, t), t)
                    },
                );
            }
            Close => {
                if let Some(q) = now.first().copied() {
                    go(&mut now, long(a, q), &|t| mix(a, q, t));
                }
            }
        }
    }
    if now.len() > 2 {
        out.push(now);
    }
    out
}
