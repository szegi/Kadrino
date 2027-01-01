//! Poses of flat characters set by hand: where the joints are and how they move when pulled.
//! Places are in units of the drawing: x -100..100 to the right, y -200..200 down.
use crate::assets::{CHAR_H, CHAR_W, CharSpec, Pose, View, names};
use crate::geom::{add, len, norm, sub};
use crate::model::P;
use serde::{Deserialize, Serialize};

names!(Hand { Fist = "Fist", Spread = "Open hand", Point = "Pointing finger", Thumb = "Raised thumb" });
names!(Layer { Auto = "By itself", Front = "In front of the body", Face = "Over the face", Back = "Behind the back" });
names!(Gaze { Same = "As the body", Front = "To the viewer", Left = "A little to the left", Right = "A little to the right", FarLeft = "Left, in profile", FarRight = "Right, in profile", Away = "Away from the viewer" });

/// A pose set by hand. It lies over the ready one, which comes back when this is taken away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Free {
    /// Shoulder, elbow and hand, left and right on the drawing, before the body leans.
    pub arms: [[P; 3]; 2],
    /// Hip, knee and ankle.
    pub legs: [[P; 3]; 2],
    /// How far the body above the hips leans, and how far the head tilts on the neck, in degrees.
    pub lean: f32,
    pub head: f32,
    pub gaze: Gaze,
    pub hands: [Hand; 2],
    pub layers: [Layer; 2],
    /// The way the toes point, in degrees clockwise from the right; without it the foot follows the shin.
    pub feet: [Option<f32>; 2],
    /// The hand that holds a phone.
    pub phone: Option<usize>,
}

impl Default for Free {
    fn default() -> Self {
        Free::ready(Pose::Stand)
    }
}

/// What can be pulled on the page. The numbers are 0 for left and 1 for right on the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    Elbow(usize),
    Hand(usize),
    Knee(usize),
    Foot(usize),
    Toe(usize),
    Head,
    Chest,
    /// Only in three dimensions: the way the face looks.
    Nose,
}

/// Where an arm lies among the other parts of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Under,
    Over,
    Top,
}

/// Middle of the hips and of the neck, around which the body leans and the head tilts.
const HIPS: P = [0.0, 60.0];
const NECK: P = [0.0, -66.0];
const CROWN: P = [0.0, -186.0];
const CHEST: P = [0.0, -16.0];
/// Usual lengths of the upper and lower part.
const ARM: P = [50.0, 48.0];
const LEG: P = [55.0, 59.0];

pub(crate) fn around(q: P, c: P, degrees: f32) -> P {
    let (s, k) = degrees.to_radians().sin_cos();
    let d = sub(q, c);
    [c[0] + d[0] * k - d[1] * s, c[1] + d[0] * s + d[1] * k]
}

impl Free {
    /// The ready pose written as places of the joints.
    pub fn ready(p: Pose) -> Free {
        use Pose::*;
        let real = |l: crate::assets::Limbs| l.map(|q| q.map(|p| [p.0 as f32, p.1 as f32]));
        let arms = real(crate::assets::arms(p));
        let hand = |i: usize| {
            let y = arms[i][2][1];
            match p {
                Shock | Shrug | Jump | Open | Hit | Fall => Hand::Spread,
                Wave | Stop if y < -60.0 => Hand::Spread,
                Point if y < -20.0 => Hand::Point,
                Good if y < -20.0 => Hand::Thumb,
                _ => Hand::Fist,
            }
        };
        Free {
            arms,
            legs: real(crate::assets::legs(p)),
            lean: crate::assets::lean(p),
            head: 0.0,
            gaze: Gaze::Same,
            hands: [hand(0), hand(1)],
            layers: match p {
                Crossed | Hold => [Layer::Front; 2],
                Think | Phone => [Layer::Auto, Layer::Face],
                _ => [Layer::Auto; 2],
            },
            feet: [
                Some(if matches!(p, Run | Punch | Hit) {
                    0.0
                } else {
                    180.0
                }),
                Some(0.0),
            ],
            phone: (p == Phone).then_some(1),
        }
    }

    /// A start for changes by hand: the figure looks the same and its joints are loose.
    pub fn of(s: &CharSpec) -> Free {
        if let Some(f) = &s.free {
            return f.clone();
        }
        let mut f = Free::ready(s.pose);
        if s.view == View::Side {
            // The ready pose is already squeezed for this view.
            f.arms = squeeze(f.arms);
            f.legs = squeeze(f.legs);
            for l in f.arms.iter_mut().chain(&mut f.legs) {
                let d = l[0][0] / 0.4 - l[0][0];
                l.iter_mut().for_each(|q| q[0] += d);
            }
        }
        // Hands find their own layer, only one with a phone stays over the face.
        f.layers = f.layers.map(|l| {
            if l == Layer::Face && f.phone.is_some() {
                l
            } else {
                Layer::Auto
            }
        });
        // Feet that stand in the usual way follow the shin.
        for (i, a) in [180.0, 0.0].into_iter().enumerate() {
            if f.feet[i] == Some(a) {
                f.feet[i] = None;
            }
        }
        f
    }

    /// Repairs damaged numbers.
    pub fn mend(&mut self) {
        let well = Free::default();
        let good = |v: f32| v.is_finite() && v.abs() < 500.0;
        for (l, w) in
            (self.arms.iter_mut().chain(&mut self.legs)).zip(well.arms.iter().chain(&well.legs))
        {
            if !l.iter().flatten().all(|v| good(*v)) {
                *l = *w;
            }
        }
        for v in [&mut self.lean, &mut self.head] {
            *v = if v.is_finite() {
                v.clamp(-180.0, 180.0)
            } else {
                0.0
            };
        }
        for v in &mut self.feet {
            *v = v.filter(|a| good(*a));
        }
        self.phone = self.phone.filter(|i| *i < 2);
    }

    /// Left and right change places; the face stays.
    pub fn mirror(&mut self) {
        let turn = |l: [[P; 3]; 2]| {
            let m = |q: [P; 3]| q.map(|p| [-p[0], p[1]]);
            [m(l[1]), m(l[0])]
        };
        self.arms = turn(self.arms);
        self.legs = turn(self.legs);
        self.lean = -self.lean;
        self.head = -self.head;
        self.hands.reverse();
        self.layers.reverse();
        self.feet = [self.feet[1], self.feet[0]].map(|a| a.map(|a| 180.0 - a));
        self.phone = self.phone.map(|i| 1 - i);
        self.gaze = match self.gaze {
            Gaze::Left => Gaze::Right,
            Gaze::Right => Gaze::Left,
            Gaze::FarLeft => Gaze::FarRight,
            Gaze::FarRight => Gaze::FarLeft,
            g => g,
        };
    }
}

/// From the side the joints lie behind each other.
fn squeeze(mut l: [[P; 3]; 2]) -> [[P; 3]; 2] {
    for q in &mut l {
        let k = |x: f32, low: f32, high: f32| (x * if x < 0.0 { low } else { high }).trunc();
        q[0][0] = k(q[0][0], 0.4, 0.4);
        q[1][0] = k(q[1][0], 0.7, 0.9);
        q[2][0] = k(q[2][0], 0.75, 1.0);
    }
    l
}

/// How far a limb moves in profile, so that its root lies near the middle of the body.
fn aside(s: &CharSpec, root: P) -> f32 {
    if s.view == View::Side {
        root[0] * -0.6
    } else {
        0.0
    }
}

/// The pose as it is drawn: joints in their places for the view.
pub(crate) struct Body {
    pub arms: [[P; 3]; 2],
    pub legs: [[P; 3]; 2],
    pub lean: f32,
    pub head: f32,
    pub hands: [Hand; 2],
    pub order: [Order; 2],
    /// Direction of each shoe, 1 to the right or -1 to the left, and its turn in degrees.
    pub feet: [(f32, f32); 2],
    pub phone: Option<usize>,
    /// The view of the head and whether it is drawn mirrored.
    pub look: (View, bool),
}

impl Body {
    pub fn of(s: &CharSpec) -> Body {
        let own = s.free.is_some();
        let f = s.free.clone().unwrap_or_else(|| Free::ready(s.pose));
        let side = s.view == View::Side;
        let set = |l: [[P; 3]; 2]| {
            if own {
                l.map(|q| q.map(|p| [p[0] + aside(s, q[0]), p[1]]))
            } else if side {
                squeeze(l)
            } else {
                l
            }
        };
        let (arms, legs) = (set(f.arms), set(f.legs));
        let order = [0, 1].map(|i| {
            let [x, y] = arms[i][2];
            let layer = match f.layers[i] {
                Layer::Auto if own && x.abs() < 40.0 && y < -52.0 && y > -180.0 => Layer::Face,
                Layer::Auto if own && x.abs() < 28.0 && (-52.0..64.0).contains(&y) => Layer::Front,
                l => l,
            };
            match (s.view, layer) {
                (View::Back, Layer::Back) => Order::Over,
                (View::Back, _) | (_, Layer::Back) => Order::Under,
                (_, Layer::Front) => Order::Over,
                (_, Layer::Face) => Order::Top,
                // The near arm in profile.
                _ if side && i == 1 => Order::Over,
                _ => Order::Under,
            }
        });
        let feet = [0, 1].map(|i| match f.feet[i] {
            _ if side && !own => (1.0, 0.0),
            Some(a) => {
                let a = (a + 180.0).rem_euclid(360.0) - 180.0;
                if a.abs() <= 90.0 {
                    (1.0, a)
                } else {
                    (-1.0, (a + 360.0).rem_euclid(360.0) - 180.0)
                }
            }
            None => {
                // A shin far from upright takes the foot with it.
                let d = sub(legs[i][2], legs[i][1]);
                let t = (-d[0]).atan2(d[1]).to_degrees();
                let turn = t.signum() * (t.abs() - 35.0).max(0.0);
                (if i == 0 && !side { -1.0 } else { 1.0 }, turn)
            }
        });
        Body {
            arms,
            legs,
            lean: f.lean,
            head: f.head,
            hands: f.hands,
            order,
            feet,
            phone: f.phone,
            look: match f.gaze {
                Gaze::Same => (s.view, false),
                Gaze::Front => (View::Front, false),
                Gaze::Left => (View::Turned, true),
                Gaze::Right => (View::Turned, false),
                Gaze::FarLeft => (View::Side, true),
                Gaze::FarRight => (View::Side, false),
                Gaze::Away => (View::Back, false),
            },
        }
    }

    /// Where a point of the upper body ends up after the lean.
    pub fn leaned(&self, q: P) -> P {
        around(q, HIPS, self.lean)
    }

    /// The same for a point of the head, which also tilts.
    pub fn tilted(&self, q: P) -> P {
        self.leaned(around(q, NECK, self.head))
    }

    fn toe(&self, i: usize) -> P {
        let ((dir, turn), a) = (self.feet[i], self.legs[i][2]);
        around([a[0] + 23.0 * dir, a[1] + 12.0], a, turn)
    }
}

/// Size of the drawing area, centred at zero: a wide pose needs more than the usual one.
pub(crate) fn area(s: &CharSpec) -> (f32, f32) {
    if s.free.is_none() {
        return (CHAR_W, CHAR_H);
    }
    let b = Body::of(s);
    let mut far = [CHAR_W / 2.0, CHAR_H / 2.0];
    let mut reach = |q: P, r: f32| {
        far = [far[0].max(q[0].abs() + r), far[1].max(q[1].abs() + r)];
    };
    reach(b.tilted([0.0, -128.0]), 72.0);
    for i in 0..2 {
        b.arms[i].iter().for_each(|q| reach(b.leaned(*q), 12.0));
        b.legs[i].iter().for_each(|q| reach(*q, 12.0));
        reach(b.toe(i), 4.0);
    }
    (far[0].ceil() * 2.0, far[1].ceil() * 2.0)
}

/// The places that can be pulled.
pub fn joints(s: &CharSpec) -> Vec<(Joint, P)> {
    let b = Body::of(s);
    let mut v = vec![
        (Joint::Chest, b.leaned(CHEST)),
        (Joint::Head, b.tilted(CROWN)),
    ];
    for i in 0..2 {
        v.push((Joint::Knee(i), b.legs[i][1]));
        v.push((Joint::Toe(i), b.toe(i)));
        v.push((Joint::Foot(i), b.legs[i][2]));
        v.push((Joint::Elbow(i), b.leaned(b.arms[i][1])));
        v.push((Joint::Hand(i), b.leaned(b.arms[i][2])));
    }
    v
}

/// Lines between the joints, shown while posing.
pub fn bones(s: &CharSpec) -> Vec<Vec<P>> {
    let b = Body::of(s);
    let mut v = vec![vec![HIPS, b.leaned(CHEST), b.leaned(NECK), b.tilted(CROWN)]];
    for i in 0..2 {
        v.push(b.arms[i].iter().map(|q| b.leaned(*q)).collect());
        v.push(b.legs[i].to_vec());
        v.push(vec![b.legs[i][2], b.toe(i)]);
    }
    v
}

/// The end of a limb goes to a place and the middle joint bends for it.
fn reach(l: &mut [P; 3], to: P, usual: P) {
    let own = |a: P, b: P, u: f32| len(sub(b, a)).clamp(u * 0.6, u * 1.12);
    let (mut a, mut b) = (own(l[0], l[1], usual[0]), own(l[1], l[2], usual[1]));
    let d = sub(to, l[0]);
    let far = len(d).max(0.01);
    let whole = usual[0] + usual[1];
    if far > a + b && whole > a + b {
        // A shortened limb stretches back to its usual length.
        let t = ((far - a - b) / (whole - a - b)).min(1.0);
        a += (usual[0] - a) * t;
        b += (usual[1] - b) * t;
    }
    let way = [d[0] / far, d[1] / far];
    let r = far.clamp((a - b).abs() + 1.0, a + b);
    let along = (r * r + a * a - b * b) / (2.0 * r);
    let up = (a * a - along * along).max(0.0).sqrt();
    let at = |k: f32| {
        [
            l[0][0] + way[0] * along - way[1] * up * k,
            l[0][1] + way[1] * along + way[0] * up * k,
        ]
    };
    // It keeps bending to the side it bends to now.
    let (p, q) = (at(1.0), at(-1.0));
    l[1] = if len(sub(p, l[1])) <= len(sub(q, l[1])) {
        p
    } else {
        q
    };
    l[2] = add(l[0], [way[0] * r, way[1] * r]);
}

/// The character after pulling a joint to a place. `alone` moves only this joint, which
/// makes the limb shorter or longer, as when it points at the viewer.
pub fn pull(s: &CharSpec, j: Joint, to: P, alone: bool) -> CharSpec {
    let to = to.map(|v| {
        if v.is_finite() {
            v.clamp(-450.0, 450.0)
        } else {
            0.0
        }
    });
    let mut f = Free::of(s);
    let up = around(to, HIPS, -f.lean);
    let angle = |q: P, c: P| (q[0] - c[0]).atan2(c[1] - q[1]).to_degrees();
    match j {
        Joint::Chest => f.lean = angle(to, HIPS).clamp(-110.0, 110.0),
        Joint::Head => f.head = angle(up, NECK).clamp(-60.0, 60.0),
        Joint::Nose => {}
        Joint::Toe(i) => {
            let a = Body::of(&CharSpec {
                free: Some(f.clone()),
                ..s.clone()
            })
            .legs[i][2];
            // The toes lie a little lower than the ankle.
            let d = sub(to, a);
            let dir = if d[0] < 0.0 { 1.0 } else { -1.0 };
            f.feet[i] = Some((d[1].atan2(d[0]).to_degrees() + dir * 27.5).round());
        }
        Joint::Elbow(i) | Joint::Hand(i) | Joint::Knee(i) | Joint::Foot(i) => {
            let arm = matches!(j, Joint::Elbow(_) | Joint::Hand(_));
            let (l, to, usual) = if arm {
                (&mut f.arms[i], up, ARM)
            } else {
                (&mut f.legs[i], to, LEG)
            };
            let to = [to[0] - aside(s, l[0]), to[1]];
            let k = if matches!(j, Joint::Elbow(_) | Joint::Knee(_)) {
                1
            } else {
                2
            };
            let short = |a: P, b: P, most: f32| {
                let d = sub(b, a);
                let k = len(d).clamp(4.0, most) / len(d).max(0.01);
                add(a, [d[0] * k, d[1] * k])
            };
            if alone {
                l[k] = short(l[k - 1], to, usual[k - 1] * 1.6);
            } else if k == 2 {
                reach(l, to, usual);
            } else {
                let far = len(sub(l[1], l[0])).clamp(usual[0] * 0.6, usual[0] * 1.12);
                let d = sub(to, l[0]);
                if len(d) > 0.5 {
                    let w = norm(d);
                    let at = add(l[0], [w[0] * far, w[1] * far]);
                    l[2] = add(l[2], sub(at, l[1]));
                    l[1] = at;
                }
            }
        }
    }
    CharSpec {
        free: Some(f),
        ..s.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{self, character, frame};

    fn at(s: &CharSpec, j: Joint) -> P {
        joints(s).iter().find(|x| x.0 == j).unwrap().1
    }

    #[test]
    fn loosening_a_ready_pose_moves_nothing() {
        for (p, _) in Pose::ALL {
            for (v, _) in View::ALL {
                let s = CharSpec {
                    pose: *p,
                    view: *v,
                    ..CharSpec::default()
                };
                let f = CharSpec {
                    free: Some(Free::of(&s)),
                    ..s.clone()
                };
                for ((a, x), (b, y)) in joints(&s).into_iter().zip(joints(&f)) {
                    let toe = matches!(a, Joint::Toe(_));
                    assert!(a == b && (toe || len(sub(x, y)) < 1.0), "{p:?} {v:?} {a:?}");
                }
                let (a, b) = (Body::of(&s), Body::of(&f));
                assert_eq!((a.hands, a.look), (b.hands, b.look), "{p:?} {v:?}");
            }
        }
    }

    #[test]
    fn a_pulled_hand_goes_to_its_place_and_the_arm_keeps_its_length() {
        for lean in [0.0, 40.0] {
            for v in [View::Front, View::Side] {
                let mut s = CharSpec {
                    view: v,
                    ..CharSpec::default()
                };
                let mut f = Free::of(&s);
                f.lean = lean;
                s.free = Some(f);
                let root = Body::of(&s).arms[1][0];
                let to = Body::of(&s).leaned(add(root, [40.0, -60.0]));
                let n = pull(&s, Joint::Hand(1), to, false);
                assert!(len(sub(at(&n, Joint::Hand(1)), to)) < 0.1);
                let a = n.free.as_ref().unwrap().arms[1];
                assert!(len(sub(a[1], a[0])) > 45.0 && len(sub(a[2], a[1])) > 40.0);
                // Too far away: a straight arm points there.
                let n = pull(&s, Joint::Hand(1), [440.0, 0.0], false);
                let a = n.free.as_ref().unwrap().arms[1];
                assert!((len(sub(a[2], a[0])) - 98.0).abs() < 6.0, "{a:?}");
                // Alone, the hand leaves the elbow where it was.
                let was = at(&s, Joint::Elbow(1));
                let n = pull(&s, Joint::Hand(1), to, true);
                assert!(len(sub(at(&n, Joint::Elbow(1)), was)) < 0.01);
            }
        }
    }

    #[test]
    fn every_pull_gives_a_whole_drawing_inside_its_area() {
        let mut s = CharSpec::default();
        let mut n = 7u32;
        let mut next = || {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            (n >> 16) as f32 % 601.0 - 300.0
        };
        for i in 0..400 {
            let all = joints(&s);
            let j = all[i % all.len()].0;
            s.view = View::ALL[i / 12 % 4].0;
            s = pull(&s, j, [next(), next()], i % 5 == 0);
            let (w, h) = frame(&s);
            assert!(
                (200.0..700.0).contains(&w) && (400.0..800.0).contains(&h),
                "{w} {h}"
            );
            for (_, q) in joints(&s) {
                assert!(
                    q[0].abs() <= w / 2.0 && q[1].abs() <= h / 2.0,
                    "{q:?} {w} {h}"
                );
            }
            let svg = character(&s);
            assert!(!svg.contains("NaN") && !svg.contains("inf"));
            let m = assets::mouth(&s);
            assert!(m[0].abs() < 0.5 && m[1].abs() < 0.5);
        }
    }

    #[test]
    fn a_mirrored_pose_mirrored_again_is_the_same() {
        let s = pull(&CharSpec::default(), Joint::Hand(0), [-90.0, -90.0], false);
        let s = pull(&s, Joint::Toe(1), [70.0, 150.0], false);
        let f = s.free.unwrap();
        let mut g = f.clone();
        g.mirror();
        assert!(g != f && g.arms[1][2][0] > 60.0);
        g.mirror();
        assert_eq!(f, g);
    }

    #[test]
    fn damaged_numbers_are_repaired() {
        let mut f = Free::default();
        f.arms[0][1][0] = f32::NAN;
        f.lean = f32::INFINITY;
        f.feet[1] = Some(f32::NAN);
        f.mend();
        assert!(f.arms == Free::default().arms && f.lean == 0.0 && f.feet[1].is_none());
    }
}
