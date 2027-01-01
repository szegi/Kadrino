//! A line drawn by hand, along which run the letters of a text or copies of a picture.
use crate::geom::{add, bbox, len, lerp, mul, norm, sub};
use crate::model::*;
use crate::text::{self, Cmd, Fonts};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    /// Points through which the line goes, in fractions of the object's size.
    pub pts: Vec<P>,
    /// Width of one picture, in mm.
    pub item: f32,
    /// Distance between pictures, in mm.
    pub gap: f32,
    /// How far above the line everything stands, in mm.
    pub away: f32,
    /// Shift of a text along the line, from -1 to 1.
    pub shift: f32,
    /// Rotation of every picture, in degrees.
    pub turn: f32,
    /// Pictures stand upright instead of turning with the line.
    pub upright: bool,
    /// Every second picture lies on the other side and is mirrored, like footprints.
    pub steps: bool,
    /// Growing towards the end, from -1 to 1.
    pub grow: f32,
    /// The size of the object and the kind of the text before it got the line.
    pub home: P,
    pub stretch: bool,
    /// The rest of what the line changed: it comes back when the object leaves the line.
    #[serde(skip_serializing_if = "Before::none")]
    pub before: Before,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    pub rot: f32,
    pub fit: Option<crate::model::Fit>,
    pub fill: bool,
    pub tile: Option<f32>,
    /// The size of the letters and the one they got on the line.
    pub letters: P,
}

impl Before {
    fn none(&self) -> bool {
        *self == Before::default()
    }
}

impl Default for Track {
    fn default() -> Self {
        Track {
            pts: vec![],
            item: 10.0,
            gap: 1.5,
            away: 0.0,
            shift: 0.0,
            turn: 0.0,
            upright: false,
            steps: false,
            grow: 0.0,
            home: [10.0; 2],
            stretch: false,
            before: Before::default(),
        }
    }
}

/// Ready lines.
pub const LINES: [&str; 5] = ["Straight", "Arch", "Wave", "Circle", "Spiral"];

/// A ready line around a point, `w` wide.
pub fn ready(kind: usize, at: P, w: f32) -> Vec<P> {
    use std::f32::consts::TAU;
    let round = |n: usize, f: &dyn Fn(f32) -> P| -> Vec<P> {
        (0..=n)
            .map(|i| add(at, mul(f(i as f32 / n as f32), w / 2.0)))
            .collect()
    };
    match kind {
        0 => round(2, &|t| [t * 2.0 - 1.0, 0.0]),
        1 => round(4, &|t| {
            [-(t * TAU / 2.0).cos(), 0.35 - (t * TAU / 2.0).sin() * 0.7]
        }),
        2 => round(8, &|t| [t * 2.0 - 1.0, -(t * TAU * 2.0).sin() * 0.22]),
        // The circle starts at the bottom, so a centred text comes to its top.
        3 => round(8, &|t| [-(t * TAU).sin(), (t * TAU).cos()]),
        _ => round(12, &|t| {
            [
                -(t * TAU * 1.75).sin() * (1.0 - 0.75 * t),
                (t * TAU * 1.75).cos() * (1.0 - 0.75 * t),
            ]
        }),
    }
}

/// A few points that give the shape of a line drawn by hand.
pub fn few(drawn: &[P]) -> Vec<P> {
    let (Some(&a), Some(&z)) = (drawn.first(), drawn.last()) else {
        return vec![];
    };
    let long: f32 = drawn.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    let mut v = drawn.to_vec();
    if len(sub(a, z)) < long * 0.08 && v.len() > 4 {
        *v.last_mut().unwrap() = a;
    }
    // A closed line has no direction from its start to its end, so it is taken in two halves.
    let far = (0..v.len())
        .max_by(|&i, &j| len(sub(v[i], a)).total_cmp(&len(sub(v[j], a))))
        .unwrap_or(0);
    let mut most = (long * 0.012).max(0.2);
    loop {
        let mut one = crate::fit::thin(&v[..=far], most);
        if far + 1 < v.len() {
            one.pop();
            one.extend(crate::fit::thin(&v[far..], most));
        }
        if one.len() <= 14 {
            if one.len() == 2 {
                one.insert(1, lerp(one[0], one[1], 0.5));
            }
            return one;
        }
        most *= 1.4;
    }
}

/// A place on the line measured from its start.
pub struct Way {
    pts: Vec<P>,
    at: Vec<f32>,
    pub closed: bool,
}

impl Way {
    pub fn total(&self) -> f32 {
        self.at.last().copied().unwrap_or(0.0)
    }

    pub fn point(&self, d: f32) -> P {
        let total = self.total();
        let d = if self.closed {
            d.rem_euclid(total.max(1e-3))
        } else {
            d
        };
        let n = self.pts.len();
        if n < 2 {
            return self.pts.first().copied().unwrap_or([0.0; 2]);
        }
        // Outside its ends the line goes straight on.
        let i = self.at.partition_point(|x| *x <= d).clamp(1, n - 1);
        let k = (d - self.at[i - 1]) / (self.at[i] - self.at[i - 1]).max(1e-4);
        lerp(self.pts[i - 1], self.pts[i], k)
    }

    /// Room for letters `high` tall, counted from the start of the line for every point of it.
    /// In a hollow the tops of the letters come together, so it holds fewer of them.
    fn room(&self, high: f32) -> Vec<f32> {
        let top: Vec<P> = (0..self.pts.len())
            .map(|i| {
                let d = self.dir(self.at[i], high);
                add(self.pts[i], mul([d[1], -d[0]], high))
            })
            .collect();
        let mut sum = 0.0;
        (0..self.pts.len())
            .map(|i| {
                if i > 0 {
                    let (low, d) = (
                        self.at[i] - self.at[i - 1],
                        sub(self.pts[i], self.pts[i - 1]),
                    );
                    // Tops that go backwards have no room at all.
                    let up = crate::geom::dot(sub(top[i], top[i - 1]), d) / low.max(1e-4);
                    sum += up.clamp(low * 0.2, low);
                }
                sum
            })
            .collect()
    }

    /// Direction of a thing `wide` across standing at `d`.
    pub fn dir(&self, d: f32, wide: f32) -> P {
        let h = (wide / 2.0).max(0.05);
        let v = sub(self.point(d + h), self.point(d - h));
        if len(v) < 1e-4 { [1.0, 0.0] } else { norm(v) }
    }
}

/// One picture on the line.
pub struct Spot {
    pub at: P,
    pub angle: f32,
    pub scale: f32,
    pub other: bool,
}

impl Track {
    pub fn closed(&self) -> bool {
        self.pts.len() > 3 && self.pts.first() == self.pts.last()
    }

    /// The smooth line in mm, measured from the middle of the object.
    pub fn way(&self, size: P) -> Way {
        let p: Vec<P> = self
            .pts
            .iter()
            .map(|v| [v[0] * size[0], v[1] * size[1]])
            .collect();
        let (n, closed) = (p.len() as isize, self.closed());
        let mut pts: Vec<P> = p.first().copied().into_iter().collect();
        let at = |i: isize| {
            if closed {
                p[i.rem_euclid(n - 1) as usize]
            } else {
                p[i.clamp(0, n - 1) as usize]
            }
        };
        for i in 0..n - 1 {
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            for k in 1..=16 {
                let t = k as f32 / 16.0;
                let f = |j: usize| {
                    0.5 * (2.0 * b[j]
                        + (c[j] - a[j]) * t
                        + (2.0 * a[j] - 5.0 * b[j] + 4.0 * c[j] - d[j]) * t * t
                        + (3.0 * b[j] - a[j] - 3.0 * c[j] + d[j]) * t * t * t)
                };
                pts.push([f(0), f(1)]);
            }
        }
        pts.dedup_by(|a, b| len(sub(*a, *b)) < 1e-4);
        let mut sum = 0.0;
        let at = (0..pts.len())
            .map(|i| {
                sum += if i > 0 {
                    len(sub(pts[i], pts[i - 1]))
                } else {
                    0.0
                };
                sum
            })
            .collect();
        Way { pts, at, closed }
    }

    /// Places of the pictures: evenly from one end of the line to the other.
    pub fn spots(&self, size: P) -> Vec<Spot> {
        let way = self.way(size);
        let (total, item) = (way.total(), self.item.max(0.3));
        let step = (item + self.gap).max(item * 0.15);
        let n = if way.closed {
            (total / step).round()
        } else {
            ((total - item) / step).floor() + 1.0
        }
        .clamp(1.0, 600.0)
        .max(1.0) as usize;
        let scale = |i: usize| {
            if n < 2 {
                1.0
            } else {
                1.0 + self.grow.clamp(-1.0, 1.0) * 0.7 * (2.0 * i as f32 / (n - 1) as f32 - 1.0)
            }
        };
        // Bigger pictures take more room.
        let mut at = vec![0.0];
        for i in 1..n {
            at.push(at[i - 1] + (scale(i - 1) + scale(i)) / 2.0);
        }
        let (from, room) = if way.closed {
            (0.0, total * (n - 1) as f32 / n as f32)
        } else {
            (
                item * scale(0) / 2.0,
                total - item * (scale(0) + scale(n - 1)) / 2.0,
            )
        };
        let whole = at[n - 1].max(1e-3);
        (0..n)
            .map(|i| {
                let d = if n < 2 {
                    total / 2.0
                } else {
                    from + at[i] / whole * room
                };
                let (k, other) = (scale(i), self.steps && i % 2 == 1);
                let dir = way.dir(d, item * k);
                let side = if !self.steps {
                    0.0
                } else if other {
                    -0.45
                } else {
                    0.45
                } * item
                    * k;
                let p = add(way.point(d), mul([dir[1], -dir[0]], self.away + side));
                Spot {
                    at: p,
                    angle: if self.upright {
                        0.0
                    } else {
                        dir[1].atan2(dir[0]).to_degrees()
                    } + self.turn,
                    scale: k,
                    other,
                }
            })
            .collect()
    }

    /// How many times the letters must shrink to fit on the line.
    pub fn squeeze(&self, t: &TextStyle, size: P) -> f32 {
        let w = one_line(t).map_or(0.0, |l| l.1);
        let way = self.way(size);
        // Smaller letters find more room; the odd steps come from below.
        (0..5).fold(1.0, |k, _| {
            (way.room(t.size_pt * k * TALL + self.away)
                .last()
                .copied()
                .unwrap_or(0.0)
                / w.max(0.1))
            .min(1.0)
        })
    }

    /// Curves of the letters standing on the line.
    pub fn letters(&self, t: &TextStyle, fonts: &Fonts, size: P) -> Vec<Cmd> {
        let Some((line, w)) = one_line(t) else {
            return vec![];
        };
        let way = self.way(size);
        let (mut c, mut marks) = (vec![], vec![]);
        fonts.glyphs(&line, t.size_pt * text::PT, &mut c, &mut marks);
        let room = way.room(t.size_pt * TALL + self.away);
        let all = room.last().copied().unwrap_or(0.0);
        let free = (all - w).max(0.0);
        let from = match t.align {
            Align::Left => 0.0,
            Align::Center => free / 2.0,
            Align::Right => free,
        } + self.shift * if way.closed { all / 2.0 } else { free };
        let from = if way.closed {
            from
        } else {
            from.clamp(0.0, free)
        };
        let g = self.grow.clamp(-1.0, 1.0) * 0.6;
        for (i, &(a, mid, wide)) in marks.iter().enumerate() {
            let end = marks.get(i + 1).map_or(c.len(), |m| m.0);
            let u = (mid / w.max(0.1)).clamp(0.0, 1.0);
            let k = 1.0 + g * (2.0 * u - 1.0);
            let mut d = from + w * (u + g * (u * u - u));
            if way.closed {
                d = d.rem_euclid(all.max(1e-3));
            }
            let j = room
                .partition_point(|x| *x <= d)
                .clamp(1, room.len().max(2) - 1);
            if j < room.len() {
                let s = (d - room[j - 1]) / (room[j] - room[j - 1]).max(1e-4);
                d = way.at[j - 1] + s * (way.at[j] - way.at[j - 1]);
            }
            let (p, dir) = (way.point(d), way.dir(d, wide * k));
            text::map(&mut c[a..end], |q| {
                let (x, y) = ((q[0] - mid) * k, q[1] * k - self.away);
                [
                    p[0] + x * dir[0] - y * dir[1],
                    p[1] + x * dir[1] + y * dir[0],
                ]
            });
        }
        c
    }
}

/// Height of a capital letter in mm for one point of size, a little less than the whole.
const TALL: f32 = text::PT * 0.62;

/// The whole text in one line and its width.
fn one_line(t: &TextStyle) -> Option<(String, f32)> {
    let flat = TextStyle {
        text: t.text.split_whitespace().collect::<Vec<_>>().join(" "),
        vertical: false,
        arc: 0.0,
        ..t.clone()
    };
    text::layout(&flat, t.size_pt, &|_, _| 1e6)?
        .lines
        .into_iter()
        .next()
}

impl Object {
    /// Points of the line on the page.
    pub fn track_points(&self) -> Vec<P> {
        self.track
            .iter()
            .flat_map(|t| &t.pts)
            .map(|v| self.to_page([v[0] * self.size[0], v[1] * self.size[1]]))
            .collect()
    }

    /// Leads the line through other points of the page. The object always reaches as far as the points.
    pub fn set_track_points(&mut self, pts: &[P]) {
        if pts.len() < 2 || self.track.is_none() {
            return;
        }
        let l: Vec<P> = pts.iter().map(|p| self.to_local(*p)).collect();
        let b = bbox(&l);
        let m = b.center();
        self.pos = self.to_page(m);
        self.size = [b.w().max(3.0), b.h().max(3.0)];
        let size = self.size;
        if let Some(t) = &mut self.track {
            t.pts = l
                .iter()
                .map(|p| [(p[0] - m[0]) / size[0], (p[1] - m[1]) / size[1]])
                .collect();
        }
    }

    /// Lays the text or picture along a line given on the page.
    pub fn lay_along(&mut self, pts: &[P]) {
        let mut pts = pts.to_vec();
        if pts.len() < 2 || !matches!(self.kind, Kind::Text(_) | Kind::Image(_)) {
            return;
        }
        let long: f32 = pts.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        if self.track.is_none() {
            let mut t = Track {
                home: self.size.map(|v| v.clamp(0.1, 1e4)),
                before: Before {
                    rot: self.rot,
                    ..Before::default()
                },
                ..Track::default()
            };
            match &mut self.kind {
                Kind::Text(x) => {
                    // Letters keep their height; the line decides about everything else.
                    let was = x.text.size_pt;
                    x.text.size_pt = (x.letter(self.size) / 0.7 / text::PT).clamp(4.0, 96.0);
                    (t.stretch, x.stretch) = (x.stretch, false);
                    t.before.letters = [was, x.text.size_pt];
                    t.before.fit = x.fit.take();
                }
                Kind::Image(i) => {
                    (t.before.fill, t.before.tile) = (std::mem::take(&mut i.fill), i.tile.take());
                    t.item = self.size[0].min((long / 8.0).max(4.0));
                    t.gap = t.item * 0.15;
                }
                _ => {}
            }
            self.rot = 0.0;
            self.track = Some(t);
        }
        // Letters drawn from right to left would stand on their heads.
        if matches!(self.kind, Kind::Text(_))
            && pts.first() != pts.last()
            && pts[pts.len() - 1][0] < pts[0][0]
        {
            pts.reverse();
        }
        self.set_track_points(&pts);
    }

    /// Takes the text or picture off its line.
    pub fn leave_track(&mut self) {
        let Some(t) = self.track.take() else { return };
        self.size = t.home;
        if self.rot == 0.0 {
            self.rot = t.before.rot;
        }
        match &mut self.kind {
            Kind::Text(x) => {
                (x.stretch, x.fit) = (t.stretch, t.before.fit);
                // Letters made bigger or smaller on the line keep that size.
                if t.before.letters[1] > 0.0 && x.text.size_pt == t.before.letters[1] {
                    x.text.size_pt = t.before.letters[0];
                }
            }
            Kind::Image(i) => (i.fill, i.tile) = (t.before.fill, t.before.tile),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_on(line: &[P], words: &str) -> Object {
        let mut o = Object::new(
            "",
            [50.0, 50.0],
            [40.0, 8.0],
            Kind::Text(TextObj::plain(words)),
        );
        o.lay_along(line);
        o
    }

    fn drawn(o: &Object) -> Vec<P> {
        let Kind::Text(t) = &o.kind else {
            unreachable!()
        };
        let tr = o.track.as_ref().unwrap();
        let mut st = t.text.clone();
        st.size_pt *= tr.squeeze(&st, o.size);
        crate::ornament::contours(&tr.letters(&st, &Fonts::of(&st), o.size), 0.5)
            .concat()
            .into_iter()
            .map(|p| o.to_page(p))
            .collect()
    }

    #[test]
    fn letters_stand_on_the_line_and_never_leave_it() {
        for (kind, name) in LINES.iter().enumerate() {
            for words in [
                "Hop",
                "A much longer text that has to shrink to find room on this line, word after word",
                "*Two*\nlines",
            ] {
                let o = text_on(&ready(kind, [60.0, 60.0], 70.0), words);
                let way = o.track.as_ref().unwrap().way(o.size);
                let line: Vec<P> = (0..=400)
                    .map(|i| o.to_page(way.point(way.total() * i as f32 / 400.0)))
                    .collect();
                let all = drawn(&o);
                assert!(all.len() > 20);
                for p in all {
                    let far = line
                        .iter()
                        .map(|q| len(sub(*q, p)))
                        .fold(f32::MAX, f32::min);
                    assert!(far < 6.0, "{} {words} {p:?} {far}", name);
                }
            }
        }
        // Drawn from the right, the text still reads from the left and stands on the line.
        let o = text_on(&[[90.0, 50.0], [50.0, 50.0], [10.0, 50.0]], "Hop");
        assert!(o.track_points()[0][0] < 11.0);
        let b = bbox(&drawn(&o));
        assert!(b.y0 < 48.0 && b.y1 < 52.0, "{b:?}");
        assert!(text_on(&ready(0, [50.0; 2], 40.0), "").bounds().w() > 0.0);
    }

    #[test]
    fn letters_do_not_run_into_each_other_in_a_hollow() {
        let line = [
            [0.0, 0.0],
            [12.0, 14.0],
            [24.0, 18.0],
            [36.0, 14.0],
            [48.0, 0.0],
        ];
        let o = text_on(&line, "HHHHHHHHHHHHHHHHHH");
        let Kind::Text(t) = &o.kind else {
            unreachable!()
        };
        let tr = o.track.as_ref().unwrap();
        let mut st = t.text.clone();
        st.size_pt = 20.0;
        st.size_pt *= tr.squeeze(&st, o.size);
        let c = crate::ornament::contours(&tr.letters(&st, &Fonts::of(&st), o.size), 0.2);
        assert!(c.len() == 18 && st.size_pt < 20.0, "{}", c.len());
        for w in c.windows(2) {
            assert!(
                !w[0].iter().any(|p| crate::geom::contains(&w[1], *p)),
                "{:?}",
                w[0][0]
            );
        }
    }

    #[test]
    fn pictures_stand_evenly_and_stay_on_the_line() {
        let base = Track {
            item: 6.0,
            gap: 2.0,
            ..Track::default()
        };
        for (kind, name) in LINES.iter().enumerate() {
            for grow in [0.0, 1.0, -0.6] {
                let mut o = Object::new("", [0.0; 2], [6.0; 2], Kind::Text(TextObj::plain("")));
                o.track = Some(Track {
                    grow,
                    ..base.clone()
                });
                o.set_track_points(&ready(kind, [0.0; 2], 80.0));
                let t = o.track.as_ref().unwrap();
                let (s, way) = (t.spots(o.size), t.way(o.size));
                assert!(s.len() > 5, "{} {}", name, s.len());
                if grow == 0.0 && kind == 0 {
                    let steps: Vec<f32> = s.windows(2).map(|w| w[1].at[0] - w[0].at[0]).collect();
                    assert!(
                        steps
                            .iter()
                            .all(|d| (d - steps[0]).abs() < 0.01 && *d >= 7.9)
                    );
                    assert!(
                        (s[0].at[0] + 37.0).abs() < 0.1
                            && (s[s.len() - 1].at[0] - 37.0).abs() < 0.1
                    );
                }
                assert!(
                    s.iter()
                        .all(|x| x.at.iter().all(|v| v.is_finite()) && x.scale > 0.0)
                );
                assert!(way.total() > 60.0);
            }
        }
        // A line shorter than the picture holds one.
        assert_eq!(
            Track {
                pts: vec![[-0.5, 0.0], [0.5, 0.0]],
                ..base
            }
            .spots([2.0, 3.0])
            .len(),
            1
        );
    }

    #[test]
    fn a_line_can_be_led_elsewhere_and_taken_away() {
        let mut o = text_on(&ready(2, [60.0, 60.0], 70.0), "Hop");
        o.rot = 30.0;
        let mut p = o.track_points();
        p[2] = [80.0, 20.0];
        o.set_track_points(&p);
        assert!(
            o.track_points()
                .iter()
                .zip(&p)
                .all(|(a, b)| len(sub(*a, *b)) < 0.01)
        );
        let copy: Object = serde_json::from_str(&serde_json::to_string(&o).unwrap()).unwrap();
        assert_eq!(copy, o);
        o.leave_track();
        assert_eq!((o.size, o.track.is_none()), ([40.0, 8.0], true));
        // Many points of a drawn circle become a few, and the circle stays closed.
        let round: Vec<P> = (0..=200)
            .map(|i| (i as f32 / 200.0 * 6.2).sin_cos())
            .map(|(s, c)| [50.0 + 30.0 * s, 50.0 + 30.0 * c])
            .collect();
        let v = few(&round);
        assert!(
            v.len() > 5 && v.len() <= 14 && v[0] == v[v.len() - 1],
            "{v:?}"
        );
        assert_eq!(few(&[[0.0; 2], [5.0, 0.0], [10.0, 0.0]]).len(), 3);
    }

    #[test]
    fn leaving_the_line_brings_back_what_was_before() {
        let mut o = Object::new(
            "",
            [50.0, 50.0],
            [40.0, 8.0],
            Kind::Text(TextObj::plain("wave")),
        );
        o.rot = 20.0;
        if let Kind::Text(t) = &mut o.kind {
            t.stretch = true;
        }
        let was = o.clone();
        o.lay_along(&[[10.0, 50.0], [50.0, 30.0], [90.0, 60.0]]);
        assert!(o.rot == 0.0);
        o.leave_track();
        let words = |o: &Object| {
            if let Kind::Text(t) = &o.kind {
                t.clone()
            } else {
                unreachable!()
            }
        };
        assert!(words(&o) == words(&was));
        assert_eq!((o.size, o.rot), (was.size, was.rot));
    }
}
