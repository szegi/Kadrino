//! What lies along a line, for the brush of things: a road, rails, a river, barbed wire, ivy,
//! flags, lights and footprints. Sizes are parts of the size of the row.
use crate::assets::hex;
use crate::geom::{add, lerp, mul, noise, norm, sub};
use crate::masonry::{fill, open, ring, stroke};
use crate::model::*;
use crate::things::{Art, Dice, Row, Way, What, fitted, hash, mix, pen, turned};
use std::f32::consts::{PI, TAU};
use std::fmt::Write;

const DARK: Rgb = [34, 30, 48];

struct Trail<'a> {
    row: &'a Row,
    way: &'a Way,
    a: &'a Art,
    tone: Rgb,
    line: f32,
    from: f32,
    to: f32,
}

pub(crate) fn draw(row: &Row, way: &Way, a: &Art) -> String {
    let [from, to] = way.ends();
    let mid = way.k[way.k.len() / 2];
    let thick = match row.what {
        What::Road | What::Rails | What::River => pen(mid * 1.4),
        What::Wires => pen(mid),
        What::Crack | What::Bolt => pen(mid * 2.0) * 0.8,
        What::Prints => pen(mid * 1.5) * 0.8,
        _ => pen(mid * 3.0) * 0.62,
    };
    let t = Trail {
        row,
        way,
        a,
        tone: a.tone.unwrap_or(row.what.tone()),
        line: thick.min(mid * 0.06),
        from,
        to,
    };
    match row.what {
        What::Rails => t.rails(),
        What::River => t.river(),
        What::Barbed => t.barbed(),
        What::Ivy => t.ivy(),
        What::Flags => t.flags(),
        What::Lights => t.lights(),
        What::Prints => t.prints(),
        What::Bolt => t.bolt(),
        What::Crack => t.crack(),
        What::Wires => t.wires(),
        _ => t.road(),
    }
}

/// A closed outline that goes softly between the points.
pub(crate) fn soft(v: &[P]) -> String {
    let n = v.len();
    let m = |i: usize| lerp(v[i % n], v[(i + 1) % n], 0.5);
    let mut d = format!("M{:.3} {:.3}", m(n - 1)[0], m(n - 1)[1]);
    for (i, c) in v.iter().enumerate() {
        let q = m(i);
        let _ = write!(d, "Q{:.3} {:.3} {:.3} {:.3}", c[0], c[1], q[0], q[1]);
    }
    d + "z"
}

impl Trail<'_> {
    /// A point `y` sizes beside the line; positive is the right side of the way.
    fn at(&self, u: f32, y: f32) -> P {
        let u = if self.way.closed {
            u
        } else {
            u.clamp(self.from, self.to)
        };
        let (p, k) = self.way.at(u);
        let d = self.way.dir(u, 0.42);
        // On the inner side of a sharp turn the edge must not run past the middle of the turn.
        let (a, b) = (self.way.dir(u - 0.3, 0.25), self.way.dir(u + 0.3, 0.25));
        let turn = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]) / 0.6;
        let y = if y * turn > 0.92 { 0.92 / turn } else { y };
        add(p, mul([-d[1], d[0]], y * k))
    }

    /// The line `y` sizes beside the way, which may change with the place.
    fn beside(&self, u: [f32; 2], y: impl Fn(f32) -> f32) -> Vec<P> {
        let n = ((u[1] - u[0]) / 0.08).ceil().clamp(8.0, 6000.0) as usize;
        (0..=n)
            .map(|i| u[0] + (u[1] - u[0]) * i as f32 / n as f32)
            .map(|u| self.at(u, y(u)))
            .collect()
    }

    fn band(&self, u: [f32; 2], a: impl Fn(f32) -> f32, b: impl Fn(f32) -> f32) -> String {
        let mut v = self.beside(u, a);
        v.extend(self.beside(u, b).into_iter().rev());
        ring(&v)
    }

    fn all(&self) -> [f32; 2] {
        [self.from, self.to]
    }

    /// A hair shorter than the whole way, so that a dark band does not show from under the end
    /// of a light one.
    fn within(&self) -> [f32; 2] {
        let by = if self.way.closed {
            0.0
        } else {
            0.004_f32.min((self.to - self.from) * 0.1)
        };
        [self.from + by, self.to - by]
    }

    /// Width of the outline in sizes.
    fn rim(&self) -> f32 {
        self.line / self.way.k[self.way.k.len() / 2]
    }

    /// Cells of the way: number, middle and dice of their own.
    fn cells(&self, step: f32, salt: u32) -> Vec<(i32, f32, Dice)> {
        let (step, n) = fitted(self.row, self.way, step);
        let first = (self.from / step).floor() as i32;
        let last = first + ((self.to - self.from) / step).min(4000.0) as i32 + 1;
        (first..=last)
            .map(|i| {
                let c = turned(i, n);
                (
                    c,
                    (i as f32 + 0.5) * step,
                    Dice::new(hash(c as u32, salt, self.row.seed)),
                )
            })
            .filter(|x| x.1 >= self.from && x.1 < self.to)
            .collect()
    }

    fn vary(&self) -> f32 {
        self.row.vary
    }

    fn road(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let e = self.rim();
        fill(
            &mut o,
            &self.band(self.within(), |_| -0.5 - e, |_| 0.5 + e),
            &hex(a.ink),
        );
        fill(
            &mut o,
            &self.band(self.all(), |_| -0.5, |_| 0.5),
            &a.fill(mix(self.tone, WHITE, 0.42)),
        );
        if a.drawn() {
            for y in [-0.42, 0.42] {
                stroke(
                    &mut o,
                    &open(&self.beside(self.all(), |_| y)),
                    a.ink,
                    self.line * 0.5,
                );
            }
        } else {
            fill(
                &mut o,
                &self.band(self.all(), |_| -0.44, |_| 0.44),
                &hex(self.tone),
            );
            // Darker tracks of the wheels.
            for y in [-0.24, 0.24] {
                fill(
                    &mut o,
                    &self.band(self.all(), |_| y - 0.07, |_| y + 0.07),
                    &hex(mix(self.tone, DARK, 0.13)),
                );
            }
            for y in [-0.395, 0.395] {
                fill(
                    &mut o,
                    &self.band(self.all(), |_| y - 0.014, |_| y + 0.014),
                    "#f4f1e6",
                );
            }
        }
        let mut thin = String::new();
        for (_, u, _) in self.cells(0.62 / self.row.dense, 1) {
            let v = [
                (u - 0.17).max(self.from),
                (u + 0.17 / self.row.dense.max(1.0)).min(self.to),
            ];
            let d = self.band(v, |_| -0.024, |_| 0.024);
            if a.drawn() {
                thin += &d;
            } else {
                fill(&mut o, &d, "#f4f1e6");
            }
        }
        for (_, u, mut d) in self.cells(0.5, 2) {
            let y = d.from(-0.36, 0.36);
            if d.chance(0.34 * self.vary()) {
                // A crack.
                let mut v = vec![self.at(u, y)];
                let (mut x, mut z) = (u, y);
                for _ in 0..3 {
                    x += d.from(0.03, 0.11);
                    z = (z + d.from(-0.09, 0.09)).clamp(-0.38, 0.38);
                    v.push(self.at(x, z));
                }
                thin += &open(&v);
            } else if d.chance(0.5) {
                for _ in 0..3 {
                    let (x, z) = (u + d.from(-0.12, 0.12), y + d.from(-0.05, 0.05));
                    thin += &open(&[self.at(x, z), self.at(x + 0.014, z)]);
                }
            }
        }
        stroke(&mut o, &thin, a.ink, self.line * 0.42);
        o
    }

    fn rails(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let e = self.rim();
        let wild =
            |s: f32| move |u: f32| s * (0.5 + 0.05 * noise((u * 9.0).floor() as i32 as u32, 7));
        let gravel = [172, 164, 156];
        if !a.drawn() {
            fill(
                &mut o,
                &self.band(self.all(), wild(-1.0), wild(1.0)),
                &hex(gravel),
            );
        }
        let mut dots = String::new();
        for (_, u, mut d) in self.cells(0.11, 3) {
            for _ in 0..if a.drawn() { 1 } else { 3 } {
                let (x, y) = (u + d.from(-0.06, 0.06), d.from(-0.52, 0.52));
                let (p, r) = (self.at(x, y), d.from(0.012, 0.026) * self.way.at(x).1);
                if a.drawn() {
                    if y.abs() > 0.38 {
                        dots += &soft(&[
                            add(p, [-r, 0.0]),
                            add(p, [0.0, -r]),
                            add(p, [r, 0.0]),
                            add(p, [0.0, r]),
                        ]);
                    }
                    continue;
                }
                let c = mix(gravel, if d.chance(0.5) { WHITE } else { DARK }, 0.32);
                let _ = write!(
                    o,
                    r##"<circle cx="{:.3}" cy="{:.3}" r="{r:.3}" fill="{}"/>"##,
                    p[0],
                    p[1],
                    hex(c)
                );
            }
        }
        stroke(&mut o, &dots, a.ink, self.line * 0.4);
        // Sleepers.
        for (_, u, mut d) in self.cells(0.27 / self.row.dense, 4) {
            let lean = d.from(-0.02, 0.02) * self.vary();
            let (l, r) = (
                0.42 + d.from(-0.02, 0.03) * self.vary(),
                0.42 + d.from(-0.02, 0.03) * self.vary(),
            );
            let h = 0.05;
            let v = [
                self.at(u - h + lean, -l),
                self.at(u + h + lean, -l),
                self.at(u + h - lean, r),
                self.at(u - h - lean, r),
            ];
            let c = mix(
                self.tone,
                if d.chance(0.5) { WHITE } else { DARK },
                d.one() * 0.3 * self.vary(),
            );
            fill(&mut o, &ring(&v), &a.fill(c));
            stroke(&mut o, &ring(&v), a.ink, self.line * 0.75);
            let y = d.from(-0.15, 0.05);
            stroke(
                &mut o,
                &open(&[self.at(u, y), self.at(u, y + d.from(0.05, 0.14))]),
                a.ink,
                self.line * 0.4,
            );
        }
        for y in [-0.27, 0.27] {
            for (h, c) in [
                (0.034 + e * 0.9, hex(a.ink)),
                (0.034, a.fill([140, 146, 162])),
            ] {
                fill(&mut o, &self.band(self.all(), |_| y - h, |_| y + h), &c);
            }
            if !a.drawn() {
                fill(
                    &mut o,
                    &self.band(self.all(), |_| y - 0.022, |_| y - 0.004),
                    "#eef1f6",
                );
            }
        }
        o
    }

    fn river(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let (e, wild) = (self.rim(), 0.16 * self.vary());
        // A ring must meet itself, so its banks are waves that fit into its length.
        let round = self.way.total().max(0.1);
        let n = (round / 1.9).round().max(1.0);
        let seed = self.row.seed;
        let bank = move |s: f32, out: f32| {
            move |u: f32| {
                let t = u / round * TAU * n;
                let by = noise(seed, s as i32 as u32) * TAU;
                s * (0.42 + wild * (0.6 * (t + by).sin() + 0.4 * (t * 2.0 + by * 3.0).sin()) + out)
            }
        };
        let (l, r) = (|out: f32| bank(-1.0, out), |out: f32| bank(1.0, out));
        fill(&mut o, &self.band(self.within(), l(e), r(e)), &hex(a.ink));
        fill(
            &mut o,
            &self.band(self.all(), l(0.0), r(0.0)),
            &a.fill(mix(self.tone, WHITE, 0.55)),
        );
        if !a.drawn() {
            fill(
                &mut o,
                &self.band(self.all(), l(-0.045), r(-0.045)),
                &hex(self.tone),
            );
            fill(
                &mut o,
                &self.band(self.all(), l(-0.17), r(-0.17)),
                &hex(mix(self.tone, [24, 60, 140], 0.17)),
            );
        }
        let (mut light, mut thin) = (String::new(), String::new());
        for (_, u, mut d) in self.cells(0.3 / self.row.dense, 5) {
            for _ in 0..2 {
                let y = d.from(-0.27, 0.27);
                let (x, long) = (u + d.from(-0.15, 0.15), d.from(0.12, 0.34));
                let v = self.beside([x, x + long], |t| y + 0.02 * ((t - x) / long * TAU).sin());
                if d.chance(0.55) {
                    light += &open(&v);
                } else {
                    thin += &open(&v);
                }
            }
        }
        if a.drawn() {
            stroke(&mut o, &thin, a.ink, self.line * 0.6);
        } else {
            stroke(&mut o, &light, [226, 246, 255], self.line * 0.95);
            stroke(
                &mut o,
                &thin,
                mix(self.tone, [20, 40, 110], 0.5),
                self.line * 0.6,
            );
        }
        // Stones that stick out of the water.
        for (_, u, mut d) in self.cells(1.3, 6) {
            if !d.chance(0.75 * self.vary()) {
                continue;
            }
            let (p, k) = (self.at(u, d.from(-0.24, 0.24)), self.way.at(u).1);
            let r = d.from(0.05, 0.09) * k;
            let v: Vec<P> = (0..7)
                .map(|i| i as f32 / 7.0 * TAU)
                .map(|t| {
                    let r = r * d.from(0.8, 1.15);
                    add(p, [t.cos() * r * 1.3, t.sin() * r * 0.85])
                })
                .collect();
            let s = soft(&v);
            fill(&mut o, &s, &a.fill([162, 160, 168]));
            stroke(&mut o, &s, a.ink, self.line * 0.7);
            let (x, y) = (p[0] - r * 1.5, p[1] + r * 0.95);
            let foam = open(&[[x, y], add(p, [0.0, r * 1.3]), [p[0] + r * 1.5, y]]);
            stroke(
                &mut o,
                &foam,
                if a.drawn() { a.ink } else { WHITE },
                self.line * 0.6,
            );
        }
        o
    }

    fn barbed(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let (step, _) = fitted(self.row, self.way, 1.05 / self.row.dense);
        let k = self.way.k[self.way.k.len() / 2];
        let wire = 0.085 * k;
        let put = |o: &mut String, d: &str, c: Rgb| {
            stroke(o, d, a.ink, wire + self.line * 1.6);
            stroke(o, d, if a.drawn() { WHITE } else { c }, wire);
        };
        let wave = |s: f32| self.beside(self.all(), |u| s * 0.07 * (u / step * TAU * 1.5).sin());
        // The wires pass over each other in turns.
        put(&mut o, &open(&wave(1.0)), mix(self.tone, DARK, 0.25));
        put(&mut o, &open(&wave(-1.0)), self.tone);
        for (_, u, mut d) in self.cells(1.05 / self.row.dense, 7) {
            for s in [-1.0, 1.0] {
                let by = d.from(-0.09, 0.09) * self.vary();
                let v = [
                    self.at(u - 0.17 * s + by, -0.44),
                    self.at(u - 0.05 * s, -0.08),
                    self.at(u + 0.05 * s, 0.08),
                    self.at(u + 0.17 * s - by, 0.44),
                ];
                // Cut at a slant, the ends are sharp.
                let e = norm(sub(v[3], v[0]));
                let n = mul([-e[1], e[0]], wire * 0.62);
                let p = [
                    v[0],
                    add(v[1], n),
                    add(v[2], n),
                    v[3],
                    sub(v[2], n),
                    sub(v[1], n),
                ];
                fill(&mut o, &ring(&p), &a.fill(mix(self.tone, WHITE, 0.3)));
                stroke(&mut o, &ring(&p), a.ink, self.line * 0.8);
            }
            for x in [-0.07, 0.0, 0.07] {
                put(
                    &mut o,
                    &open(&[self.at(u + x - 0.02, -0.14), self.at(u + x + 0.02, 0.14)]),
                    mix(self.tone, WHITE, 0.15),
                );
            }
        }
        o
    }

    fn ivy(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let k = self.way.k[self.way.k.len() / 2];
        let (step, _) = fitted(self.row, self.way, 0.3 / self.row.dense);
        let sway = |u: f32| 0.07 * (u / step * PI * 0.5).sin();
        let stem = open(&self.beside(self.all(), sway));
        stroke(&mut o, &stem, a.ink, 0.07 * k + self.line * 1.7);
        stroke(
            &mut o,
            &stem,
            if a.drawn() { WHITE } else { [122, 92, 62] },
            0.07 * k,
        );
        // A curl here and there.
        for (_, u, mut d) in self.cells(1.1, 8) {
            if !d.chance(0.8 * self.vary()) {
                continue;
            }
            let s = if d.chance(0.5) { 1.0_f32 } else { -1.0 };
            let v: Vec<P> = (0..=22)
                .map(|i| i as f32 / 22.0)
                .map(|t| {
                    let (r, w) = (0.12 * (1.0 - t * 0.7), t * TAU * 1.15);
                    self.at(
                        u + 0.16 * t + r * w.sin(),
                        s * (0.26 + 0.16 * t - r * w.cos()),
                    )
                })
                .collect();
            stroke(&mut o, &open(&v), a.ink, self.line * 0.9);
        }
        for (i, u, mut d) in self.cells(0.3 / self.row.dense, 9) {
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (p, q) = (self.at(u, sway(u)), self.at(u + 0.16, s * d.from(0.2, 0.3)));
            stroke(&mut o, &open(&[p, q]), a.ink, self.line * 1.3);
            let e = norm(sub(q, p));
            let turn = d.from(-0.6, 0.6) * self.vary();
            let (sin, cos) = turn.sin_cos();
            let e = [e[0] * cos - e[1] * sin, e[0] * sin + e[1] * cos];
            let n = [-e[1], e[0]];
            let r = self.way.at(u).1 * 0.3 * (1.0 + d.from(-0.3, 0.3) * self.vary());
            let leaf = |x: f32, y: f32| add(q, add(mul(e, x * r), mul(n, y * r)));
            if d.chance(0.1 * self.vary()) {
                // A small flower in place of a leaf.
                let c = leaf(0.35, 0.0);
                for j in 0..5 {
                    let (y, x) = (j as f32 / 5.0 * TAU).sin_cos();
                    let _ = write!(
                        o,
                        r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{}" stroke="{}" stroke-width="{:.3}"/>"##,
                        c[0] + x * r * 0.36,
                        c[1] + y * r * 0.36,
                        r * 0.27,
                        a.fill([250, 244, 252]),
                        hex(a.ink),
                        self.line * 0.7
                    );
                }
                let _ = write!(
                    o,
                    r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{}"/>"##,
                    c[0],
                    c[1],
                    r * 0.2,
                    if a.drawn() {
                        hex(a.ink)
                    } else {
                        "#f0b429".into()
                    }
                );
                continue;
            }
            // Five points, as ivy has.
            let v = [
                (0.0, 0.1),
                (-0.18, 0.55),
                (0.22, 0.5),
                (0.42, 0.78),
                (0.62, 0.36),
                (1.15, 0.0),
                (0.62, -0.36),
                (0.42, -0.78),
                (0.22, -0.5),
                (-0.18, -0.55),
                (0.0, -0.1),
            ]
            .map(|(x, y)| leaf(x, y));
            let c = mix(
                self.tone,
                if d.chance(0.5) {
                    [214, 224, 96]
                } else {
                    [16, 62, 60]
                },
                d.one() * 0.45 * self.vary(),
            );
            fill(&mut o, &ring(&v), &a.fill(c));
            if !a.drawn() {
                let half: Vec<P> = v[5..].to_vec();
                fill(&mut o, &ring(&half), &hex(mix(c, [16, 50, 60], 0.24)));
            }
            stroke(&mut o, &ring(&v), a.ink, self.line);
            let veins = open(&[leaf(0.0, 0.0), leaf(0.85, 0.0)])
                + &open(&[leaf(0.2, 0.0), leaf(0.38, 0.4)])
                + &open(&[leaf(0.2, 0.0), leaf(0.38, -0.4)]);
            stroke(&mut o, &veins, a.ink, self.line * 0.45);
        }
        o
    }

    /// A string with a little shine.
    fn string(&self, o: &mut String, c: Rgb) {
        let k = self.way.k[self.way.k.len() / 2];
        let d = open(&self.beside(self.all(), |_| 0.0));
        stroke(o, &d, self.a.ink, 0.045 * k + self.line * 1.5);
        stroke(o, &d, if self.a.drawn() { WHITE } else { c }, 0.045 * k);
    }

    fn flags(&self) -> String {
        const PARTY: [Rgb; 6] = [
            [232, 72, 64],
            [255, 200, 56],
            [58, 150, 220],
            [96, 184, 92],
            [244, 134, 60],
            [156, 104, 204],
        ];
        let (a, mut o) = (self.a, String::new());
        let step = 0.74 / self.row.dense;
        let (step, _) = fitted(self.row, self.way, step);
        for (i, u, mut d) in self.cells(0.74 / self.row.dense, 10) {
            let half = 0.43 * step;
            let (u0, u1) = ((u - half).max(self.from), (u + half).min(self.to));
            if u1 - u0 < half {
                continue;
            }
            let (l, r) = (self.at(u0, 0.0), self.at(u1, 0.0));
            let k = self.way.at(u).1;
            // They hang straight down and the wind moves them a little.
            let wind = d.from(-0.24, 0.3) * self.vary();
            // From a steep string they fly to the side.
            let side = (0.42 - (r[0] - l[0]).abs() / k).max(0.0) * 1.7;
            let tip = add(
                lerp(l, r, 0.5),
                [(wind + side) * k, (0.95 - side * 0.7) * k],
            );
            let (cl, cr) = (
                add(lerp(l, tip, 0.5), [wind * 0.3 * k, 0.0]),
                add(lerp(r, tip, 0.5), [wind * 0.3 * k, 0.0]),
            );
            let mut v: Vec<P> = self.beside([u0, u1], |_| 0.0);
            let bend = |a: P, c: P, b: P, t: f32| lerp(lerp(a, c, t), lerp(c, b, t), t);
            v.extend((1..=6).map(|j| bend(r, cr, tip, j as f32 / 6.0)));
            v.extend((1..6).map(|j| bend(tip, cl, l, j as f32 / 6.0)));
            let c = match a.tone {
                Some(c) if i % 2 == 0 => c,
                Some(_) => WHITE,
                None => PARTY[i.rem_euclid(6) as usize],
            };
            fill(&mut o, &ring(&v), &a.fill(c));
            if !a.drawn() {
                let s = [lerp(l, r, 0.62), r, bend(r, cr, tip, 0.5), tip];
                fill(&mut o, &ring(&s), &hex(mix(c, DARK, 0.16)));
            } else if i % 2 == 0 {
                let s: String = (1..5)
                    .map(|j| j as f32 / 5.0)
                    .map(|t| open(&[lerp(l, tip, t), lerp(r, tip, t)]))
                    .collect();
                stroke(&mut o, &s, a.ink, self.line * 0.5);
            }
            stroke(&mut o, &ring(&v), a.ink, self.line);
        }
        self.string(&mut o, [240, 232, 214]);
        o
    }

    fn lights(&self) -> String {
        const BULBS: [Rgb; 5] = [
            [255, 92, 84],
            [255, 214, 74],
            [96, 200, 120],
            [84, 170, 250],
            [250, 142, 214],
        ];
        let (a, mut o) = (self.a, String::new());
        let all: Vec<_> = self
            .cells(0.95 / self.row.dense, 11)
            .into_iter()
            .map(|(i, u, mut d)| {
                let (p, k) = self.way.at(u);
                let lean = d.from(-0.5, 0.5) * self.vary();
                let c = a.tone.unwrap_or(BULBS[i.rem_euclid(5) as usize]);
                (p, k * (1.0 + d.from(-0.12, 0.12) * self.vary()), lean, c)
            })
            .collect();
        if row_glows(a) {
            for (p, k, lean, c) in &all {
                let q = add(*p, [-lean.sin() * 0.5 * k, lean.cos() * 0.5 * k]);
                for (r, f) in [(0.72, 0.16), (0.5, 0.24)] {
                    let _ = write!(
                        o,
                        r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{}" fill-opacity="{f}"/>"##,
                        q[0],
                        q[1],
                        r * k,
                        hex(mix(*c, WHITE, 0.25))
                    );
                }
            }
        }
        self.string(&mut o, [58, 96, 74]);
        for (p, k, lean, c) in all {
            let (s, co) = lean.sin_cos();
            let at = |x: f32, y: f32| add(p, mul([x * co - y * s, x * s + y * co], k));
            let bulb = [
                (-0.09, 0.24),
                (-0.25, 0.42),
                (-0.22, 0.68),
                (0.0, 0.94),
                (0.22, 0.68),
                (0.25, 0.42),
                (0.09, 0.24),
            ]
            .map(|(x, y)| at(x, y));
            fill(&mut o, &soft(&bulb), &a.fill(c));
            if !a.drawn() {
                let core = [(-0.1, 0.42), (0.08, 0.42), (0.08, 0.68), (-0.08, 0.68)]
                    .map(|(x, y)| at(x, y));
                fill(&mut o, &soft(&core), &hex(mix(c, WHITE, 0.72)));
            } else {
                stroke(
                    &mut o,
                    &open(&[at(-0.1, 0.42), at(-0.1, 0.58)]),
                    a.ink,
                    self.line * 0.6,
                );
            }
            stroke(&mut o, &soft(&bulb), a.ink, self.line);
            let cap =
                [(-0.12, 0.02), (0.12, 0.02), (0.14, 0.27), (-0.14, 0.27)].map(|(x, y)| at(x, y));
            fill(&mut o, &ring(&cap), &a.fill([70, 108, 86]));
            stroke(&mut o, &ring(&cap), a.ink, self.line * 0.85);
        }
        o
    }

    /// A jagged line: places along the way with their distance from it and their width.
    fn jagged(&self, step: f32, far: f32, salt: u32) -> Vec<(P, f32)> {
        let mut v: Vec<(P, f32)> = self
            .cells(step, salt)
            .into_iter()
            .map(|(i, u, mut d)| {
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                let by = d.from(-0.4, 0.4) * step * self.vary();
                let y = s * far * (1.0 + d.from(-0.8, 0.5) * self.vary());
                (self.at(u + by, y), d.from(0.6, 1.3))
            })
            .collect();
        if self.way.closed && self.row.round == 0.0 && v.len() > 2 {
            v.push(v[0]);
        } else {
            v.insert(0, (self.at(self.from, 0.0), 0.0));
            v.push((self.at(self.to, 0.0), 0.0));
        }
        v
    }

    /// A band around jagged points, `k` mm wide.
    fn shard(v: &[(P, f32)], k: f32) -> String {
        let n = v.len();
        let side = |s: f32, i: usize| {
            let e = sub(v[(i + 1).min(n - 1)].0, v[i.saturating_sub(1)].0);
            let e = if e == [0.0; 2] { [1.0, 0.0] } else { norm(e) };
            add(v[i].0, mul([-e[1], e[0]], s * v[i].1 * k))
        };
        let mut all: Vec<P> = (0..n).map(|i| side(1.0, i)).collect();
        all.extend((0..n).rev().map(|i| side(-1.0, i)));
        ring(&all)
    }

    /// Short jagged lines that leave the main one.
    fn twigs(&self, main: &[(P, f32)], share: f32, long: f32, salt: u32) -> Vec<Vec<(P, f32)>> {
        let mut out = vec![];
        for i in 1..main.len().saturating_sub(1) {
            let mut d = Dice::new(hash(i as u32, salt, self.row.seed));
            if !d.chance(share) {
                continue;
            }
            let (a, b) = (main[i - 1].0, main[i].0);
            let e = sub(b, a);
            if e == [0.0; 2] {
                continue;
            }
            let (s, c) = d.from(-0.5, 0.5).sin_cos();
            let e = norm(e);
            let e = [e[0] * c - e[1] * s, e[0] * s + e[1] * c];
            let k = self.way.k[self.way.k.len() / 2] * long * d.from(0.6, 1.0);
            let n = [-e[1], e[0]];
            let bend = d.from(-0.22, 0.22);
            out.push(vec![
                (b, main[i].1 * 0.7),
                (add(b, mul(add(e, mul(n, bend)), k * 0.4)), 0.5),
                (add(b, mul(add(e, mul(n, -bend * 0.6)), k * 0.72)), 0.3),
                (add(b, mul(e, k)), 0.0),
            ]);
        }
        out
    }

    fn bolt(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let k = self.way.k[self.way.k.len() / 2];
        let main = self.jagged(0.42 / self.row.dense, 0.17, 13);
        let mut all = self.twigs(&main, 0.45, 0.72, 14);
        all.push(main);
        if row_glows(a) {
            for (w, f) in [(0.46, 0.16), (0.24, 0.3)] {
                for v in &all {
                    let p: Vec<P> = v.iter().map(|p| p.0).collect();
                    let _ = write!(
                        o,
                        r##"<path d="{}" fill="none" stroke="{}" stroke-opacity="{f}" stroke-width="{:.3}"/>"##,
                        open(&p),
                        hex(self.tone),
                        w * k
                    );
                }
            }
        }
        for v in &all {
            stroke(&mut o, &Self::shard(v, 0.055 * k), a.ink, self.line * 2.0);
        }
        for v in &all {
            fill(&mut o, &Self::shard(v, 0.055 * k), &a.fill(self.tone));
        }
        for v in &all {
            fill(&mut o, &Self::shard(v, 0.03 * k), "#ffffff");
        }
        o
    }

    fn crack(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let k = self.way.k[self.way.k.len() / 2];
        let main = self.jagged(0.3 / self.row.dense, 0.1, 15);
        let twigs = self.twigs(&main, 0.6, 0.85, 16);
        let edge = if a.drawn() {
            a.ink
        } else {
            mix(self.tone, WHITE, 0.55)
        };
        // The far edge catches the light, so the gap looks deep.
        for (v, w) in twigs.iter().map(|v| (v, 0.05)).chain([(&main, 0.1)]) {
            let low: Vec<(P, f32)> = (v.iter())
                .map(|(p, r)| (add(*p, [0.02 * k, 0.05 * k]), *r))
                .collect();
            let d = Self::shard(&low, w * k);
            fill(&mut o, &d, &a.fill(edge));
            stroke(&mut o, &d, a.ink, self.line * 0.5);
        }
        for (v, w) in twigs.iter().map(|v| (v, 0.05)).chain([(&main, 0.1)]) {
            let d = Self::shard(v, w * k);
            fill(&mut o, &d, &a.fill(self.tone));
            stroke(&mut o, &d, a.ink, self.line * 0.8);
        }
        // Chips of stone along the edges.
        for (_, u, mut d) in self.cells(0.34, 17) {
            if !d.chance(0.8 * self.vary()) {
                continue;
            }
            let s = if d.chance(0.5) { 1.0_f32 } else { -1.0 };
            let (c, r) = (self.at(u, s * d.from(0.22, 0.42)), d.from(0.02, 0.055) * k);
            let v: Vec<P> = (0..5)
                .map(|i| i as f32 / 5.0 * TAU)
                .map(|t| add(c, [t.cos() * r * d.from(0.8, 1.4), t.sin() * r * 0.8]))
                .collect();
            fill(&mut o, &ring(&v), &a.fill(mix(self.tone, WHITE, 0.45)));
            stroke(&mut o, &ring(&v), a.ink, self.line * 0.6);
        }
        o
    }

    /// Poles with wires that hang between them.
    fn wires(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        let mut poles: Vec<(P, f32, Dice)> = self
            .cells(1.5 / self.row.dense, 18)
            .into_iter()
            .map(|(_, u, mut d)| {
                let by = d.from(-0.14, 0.14) * self.vary();
                let (p, k) = self.way.at(u + by);
                (p, k * (1.0 + d.from(-0.05, 0.05) * self.vary()), d)
            })
            .collect();
        if poles.is_empty() {
            let (p, k) = self.way.at((self.from + self.to) / 2.0);
            poles.push((p, k, Dice::new(self.row.seed)));
        }
        // Where the wires hold: along the two arms.
        const HOLD: [P; 6] = [
            [-0.17, -0.95],
            [-0.08, -0.95],
            [0.1, -0.95],
            [0.18, -0.95],
            [-0.12, -0.82],
            [0.13, -0.82],
        ];
        let mut hang = String::new();
        let mut link = |p: &(P, f32, Dice), q: &(P, f32, Dice), salt: u32| {
            for (i, h) in HOLD.iter().enumerate() {
                let (b, c) = (add(p.0, mul(*h, p.1)), add(q.0, mul(*h, q.1)));
                let low = noise(salt, self.row.seed ^ i as u32) * 0.1 + 0.12;
                let m = add(lerp(b, c, 0.5), [0.0, low * (p.1 + q.1) / 2.0]);
                let _ = write!(
                    hang,
                    "M{:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}",
                    b[0], b[1], m[0], m[1], c[0], c[1]
                );
            }
        };
        for (i, w) in poles.windows(2).enumerate() {
            link(&w[0], &w[1], i as u32);
        }
        if self.way.closed && self.row.round == 0.0 && poles.len() > 2 {
            link(&poles[poles.len() - 1], &poles[0], 99);
        }
        stroke(&mut o, &hang, a.ink, self.line * 0.5);
        poles.sort_by(|x, y| x.0[1].total_cmp(&y.0[1]));
        for (p, k, mut d) in poles {
            let at = |x: f32, y: f32| add(p, [x * k, y * k]);
            let part = |o: &mut String, v: &[P], c: Rgb| {
                let v: Vec<P> = v.iter().map(|q| at(q[0], q[1])).collect();
                fill(o, &ring(&v), &a.fill(c));
                stroke(o, &ring(&v), a.ink, self.line);
            };
            let block =
                |x0: f32, y0: f32, x1: f32, y1: f32| [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            let dark = mix(self.tone, DARK, 0.45);
            part(
                &mut o,
                &[[-0.026, 0.0], [-0.017, -1.0], [0.017, -1.0], [0.026, 0.0]],
                self.tone,
            );
            if !a.drawn() {
                let v = [[0.006, 0.0], [0.004, -0.99], [0.014, -0.99], [0.021, 0.0]]
                    .map(|q| at(q[0], q[1]));
                fill(&mut o, &ring(&v), &hex(mix(self.tone, DARK, 0.25)));
            }
            part(&mut o, &block(-0.2, -0.94, 0.21, -0.915), dark);
            part(&mut o, &block(-0.15, -0.81, 0.16, -0.787), dark);
            for h in HOLD {
                part(
                    &mut o,
                    &block(h[0] - 0.008, h[1] - 0.008, h[0] + 0.008, h[1] + 0.012),
                    WHITE,
                );
            }
            if d.chance(0.6) {
                // A transformer.
                let s = if d.chance(0.5) { 1.0_f32 } else { -1.0 };
                let (x0, x1) = (s * 0.022, s * 0.1);
                part(
                    &mut o,
                    &block(x0.min(x1), -0.74, x0.max(x1), -0.6),
                    mix(self.tone, WHITE, 0.3),
                );
                stroke(
                    &mut o,
                    &(open(&[at(x0, -0.7), at(x1, -0.7)]) + &open(&[at(x0, -0.64), at(x1, -0.64)])),
                    a.ink,
                    self.line * 0.5,
                );
            }
            // Steps for the one who climbs it.
            let steps: String = (0..6)
                .map(|i| {
                    (
                        if i % 2 == 0 { 0.04 } else { -0.04 },
                        -0.25 - i as f32 * 0.055,
                    )
                })
                .map(|(x, y)| open(&[at(0.0, y), at(x, y)]))
                .collect();
            stroke(&mut o, &steps, a.ink, self.line * 0.7);
        }
        o
    }

    fn prints(&self) -> String {
        let (a, mut o) = (self.a, String::new());
        for (i, u, mut d) in self.cells(0.62 / self.row.dense, 12) {
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (_, k) = self.way.at(u);
            let e = self.way.dir(u, 0.5);
            let turn = s * 0.14 + d.from(-0.16, 0.16) * self.vary();
            let (sin, cos) = turn.sin_cos();
            let e = [e[0] * cos - e[1] * sin, e[0] * sin + e[1] * cos];
            let n = [-e[1], e[0]];
            let c = self.at(u, s * (0.23 + d.from(-0.04, 0.04) * self.vary()));
            // `y` grows away from the other foot.
            let at = |x: f32, y: f32| add(c, add(mul(e, x * k), mul(n, y * s * k)));
            let sole = [
                (0.5, 0.0),
                (0.44, 0.13),
                (0.2, 0.18),
                (-0.02, 0.1),
                (-0.06, -0.07),
                (0.18, -0.15),
                (0.4, -0.15),
            ]
            .map(|(x, y)| at(x, y));
            let heel = [
                (-0.14, -0.1),
                (-0.14, 0.11),
                (-0.32, 0.12),
                (-0.42, 0.0),
                (-0.32, -0.12),
            ]
            .map(|(x, y)| at(x, y));
            for v in [soft(&sole), soft(&heel)] {
                fill(&mut o, &v, &a.fill(self.tone));
                stroke(&mut o, &v, a.ink, self.line * 0.8);
            }
            let tread: String = [0.05, 0.15, 0.25, 0.35]
                .iter()
                .map(|x| (*x, 0.1))
                .chain([(-0.21, 0.07), (-0.3, 0.07)])
                .map(|(x, h)| open(&[at(x, -h), at(x + 0.02, 0.0), at(x, h)]))
                .collect();
            stroke(
                &mut o,
                &tread,
                if a.drawn() {
                    a.ink
                } else {
                    mix(self.tone, DARK, 0.5)
                },
                self.line * 0.7,
            );
        }
        o
    }
}

/// Glow would only blur a black drawing.
fn row_glows(a: &Art) -> bool {
    a.look == crate::things::Look::Colour
}
