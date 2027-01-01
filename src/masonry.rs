//! What follows a line without gaps, for the brush of things: walls and a fence that stand on
//! the line in space, a chain of links that go through each other, and a rope.
use crate::assets::hex;
use crate::geom::{add, inset, len, lerp, mul, noise, norm, sub};
use crate::model::*;
use crate::things::{Art, Dice, Family, Row, Way, What, fitted, hash, mix, pen, turned};
use std::fmt::Write;

pub(crate) fn draw(row: &Row, way: &Way, a: &Art) -> String {
    match row.what {
        What::Chain => chain(row, way, a),
        What::Rope => rope(row, way, a),
        What::Wires => crate::trails::draw(row, way, a),
        _ if row.what.family() == Family::Links => crate::trails::draw(row, way, a),
        _ => wall(row, way, a),
    }
}

/// Without the points that lie on the way anyway: a long line has one every few hundredths of a
/// millimetre, and each of them has to be written, read and drawn.
fn sparse(v: &[P]) -> Vec<P> {
    let mut out = Vec::with_capacity(v.len() / 2);
    let mut i = 0;
    while i < v.len() {
        out.push(v[i]);
        let straight = |j: &usize| {
            (v[i + 1..*j].iter()).all(|p| crate::geom::dist_to_segment(*p, v[i], v[*j]) < 0.004)
        };
        // At most 24 points ahead, so that the checking stays quick.
        i = (i + 2..v.len().min(i + 25))
            .take_while(straight)
            .last()
            .unwrap_or(i + 1);
    }
    out
}

pub(crate) fn ring(v: &[P]) -> String {
    let v = &sparse(v);
    let mut d = String::with_capacity(v.len() * 14);
    for (i, p) in v.iter().enumerate() {
        let _ = write!(
            d,
            "{}{:.3} {:.3}",
            if i == 0 { 'M' } else { 'L' },
            p[0],
            p[1]
        );
    }
    d.push('z');
    d
}

pub(crate) fn open(v: &[P]) -> String {
    let mut d = ring(v);
    d.pop();
    d
}

/// A closed shape with its corners worn off.
fn worn(v: &[P]) -> String {
    let n = v.len();
    let mut d = String::new();
    for i in 0..n {
        let (a, b, c) = (v[i], v[(i + 1) % n], v[(i + 2) % n]);
        let (p, q) = (lerp(a, b, 0.62), lerp(b, c, 0.38));
        let _ = write!(
            d,
            "{}{:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}",
            if i == 0 { 'M' } else { 'L' },
            p[0],
            p[1],
            b[0],
            b[1],
            q[0],
            q[1]
        );
    }
    d.push('z');
    d
}

pub(crate) fn fill(o: &mut String, d: &str, c: &str) {
    let _ = write!(o, r##"<path d="{d}" fill="{c}"/>"##);
}

pub(crate) fn stroke(o: &mut String, d: &str, c: Rgb, w: f32) {
    if !d.is_empty() {
        let _ = write!(
            o,
            r##"<path d="{d}" fill="none" stroke="{}" stroke-width="{w:.3}"/>"##,
            hex(c)
        );
    }
}

// ------------------------------------------------------------------ walls

/// A piece of a wall that goes only to the right or only to the left, so it never covers itself.
struct Run {
    u: [f32; 2],
    /// 1 to the right, -1 to the left.
    side: f32,
    /// Which of its ends are ends of the whole wall.
    end: [bool; 2],
}

/// Depth looks this much shorter than width.
const FLAT: f32 = 0.55;

struct Wall<'a> {
    way: &'a Way,
    /// Half of the thickness, in sizes.
    half: f32,
    turn: bool,
}

impl Wall<'_> {
    /// The direction from the back side to the front one, on the page.
    fn out(&self, r: &Run, u: f32) -> P {
        // At the ends of a piece the direction must not come from behind the corner.
        let h = 0.05;
        if (0..2).any(|i| !r.end[i] && (u - r.u[i]).abs() < 1e-4) {
            // Where the wall turns back both pieces share one place: the back of one is the
            // front of the other.
            let d = sub(self.way.at(u + h).0, self.way.at(u - h).0);
            if d[1].abs() > 1e-6 {
                return [-d[1].signum() * r.side, 0.0];
            }
        }
        let (a, b) = ((u - h).max(r.u[0]), (u + h).min(r.u[1]));
        let d = sub(self.way.at(b).0, self.way.at(a).0);
        let d = if len(d) < 1e-6 { [r.side, 0.0] } else { d };
        let n = norm([-d[1] / FLAT * r.side, d[0] * r.side]);
        [n[0], n[1].max(0.0) * FLAT]
    }

    /// A point `h` sizes over the ground, on the front (1) or the back (-1) of the wall.
    fn at(&self, r: &Run, u: f32, h: f32, side: f32) -> P {
        let (p, k) = self.way.at(u);
        if self.turn {
            let d = self.way.dir(u, 0.12);
            return add(p, mul([d[1], -d[0]], h * k));
        }
        let p = add(p, mul(self.out(r, u), side * self.half * k));
        [p[0], p[1] - h * k]
    }

    fn along(&self, r: &Run, u: [f32; 2], h: f32, side: f32) -> Vec<P> {
        let n = ((u[1] - u[0]) / 0.07).ceil().clamp(1.0, 6000.0) as usize;
        (0..=n)
            .map(|i| self.at(r, u[0] + (u[1] - u[0]) * i as f32 / n as f32, h, side))
            .collect()
    }

    /// A rectangle on the front, bent like the wall.
    fn quad(&self, r: &Run, u: [f32; 2], h: [f32; 2]) -> Vec<P> {
        let mut v = self.along(r, u, h[0], 1.0);
        v.extend(self.along(r, u, h[1], 1.0).into_iter().rev());
        v
    }

    fn runs(&self) -> Vec<Run> {
        let (w, n) = (self.way, self.way.p.len());
        let ends = w.ends();
        if self.turn {
            return vec![Run {
                u: ends,
                side: 1.0,
                end: [!w.closed; 2],
            }];
        }
        let round = w.total();
        // A ring starts at its leftmost point, where it turns back anyway.
        let first = if w.closed {
            (0..n - 1)
                .min_by(|&i, &j| w.p[i][0].total_cmp(&w.p[j][0]))
                .unwrap_or(0)
        } else {
            0
        };
        let place = |i: usize| {
            let j = i + first;
            if j < n {
                (w.p[j], w.u[j], w.k[j])
            } else {
                (w.p[j - n + 1], w.u[j - n + 1] + round, w.k[j - n + 1])
            }
        };
        let mut out: Vec<Run> = vec![];
        let (start, u0, _) = place(0);
        let (mut side, mut from, mut far, mut turn) = (0.0, u0, start[0], u0);
        for i in 1..n {
            let (p, u, k) = place(i);
            let slack = 0.04 * k;
            if side == 0.0 {
                if (p[0] - start[0]).abs() > slack {
                    (side, far, turn) = ((p[0] - start[0]).signum(), p[0], u);
                }
            } else if (p[0] - far) * side > 0.0 {
                (far, turn) = (p[0], u);
            } else if (far - p[0]) * side > slack {
                out.push(Run {
                    u: [from, turn],
                    side,
                    end: [false; 2],
                });
                (side, from, far, turn) = (-side, turn, p[0], u);
            }
        }
        out.push(Run {
            u: [from, place(n - 1).1],
            side: if side == 0.0 { 1.0 } else { side },
            end: [false; 2],
        });
        if !w.closed {
            out[0].end[0] = true;
            out.last_mut().unwrap().end[1] = true;
        }
        out.retain(|r| r.u[1] - r.u[0] > 1e-4);
        self.sorted(out)
    }

    /// From the farthest from the viewer: where two pieces share a place across the page, the
    /// lower one stands in front.
    fn sorted(&self, runs: Vec<Run>) -> Vec<Run> {
        let n = runs.len();
        if n < 2 {
            return runs;
        }
        let lines: Vec<Vec<P>> = runs
            .iter()
            .map(|r| {
                let m = ((r.u[1] - r.u[0]) / 0.1).ceil().clamp(1.0, 400.0) as usize;
                (0..=m)
                    .map(|i| {
                        self.way
                            .at(r.u[0] + (r.u[1] - r.u[0]) * i as f32 / m as f32)
                            .0
                    })
                    .collect()
            })
            .collect();
        let span: Vec<Rect> = lines.iter().map(|v| crate::geom::bbox(v)).collect();
        let height = |i: usize, x: f32| {
            lines[i]
                .windows(2)
                .find(|w| (w[0][0] - x) * (w[1][0] - x) <= 0.0)
                .map_or(span[i].center()[1], |w| {
                    let t = (x - w[0][0]) / (w[1][0] - w[0][0]);
                    w[0][1] + (w[1][1] - w[0][1]) * if t.is_finite() { t } else { 0.5 }
                })
        };
        let mut left: Vec<usize> = (0..n).collect();
        let mut order = vec![];
        let behind = |a: usize, b: usize| -> bool {
            let (x0, x1) = (span[a].x0.max(span[b].x0), span[a].x1.min(span[b].x1));
            x1 - x0 > 1e-3 && height(a, (x0 + x1) / 2.0) < height(b, (x0 + x1) / 2.0)
        };
        while !left.is_empty() {
            // A long scribble does not need the exact order.
            let free = (n <= 80)
                .then(|| {
                    left.iter()
                        .position(|&b| !left.iter().any(|&a| a != b && behind(a, b)))
                })
                .flatten();
            let i = free.unwrap_or_else(|| {
                (0..left.len())
                    .min_by(|&i, &j| {
                        span[left[i]].center()[1].total_cmp(&span[left[j]].center()[1])
                    })
                    .unwrap()
            });
            order.push(left.remove(i));
        }
        let mut runs: Vec<Option<Run>> = runs.into_iter().map(Some).collect();
        order.into_iter().filter_map(|i| runs[i].take()).collect()
    }
}

fn wall(row: &Row, way: &Way, a: &Art) -> String {
    let what = row.what;
    let mid = way.k[way.k.len() / 2];
    let line = pen(mid).min(mid * 0.05);
    let w = Wall {
        way,
        half: match what {
            What::Castle => 0.13,
            What::Fence => 0.0,
            _ => 0.085,
        },
        turn: row.turn,
    };
    let tone = a.tone.unwrap_or(what.tone());
    let mut o = String::new();
    for r in w.runs() {
        if what == What::Fence {
            fence(&mut o, row, &w, &r, a, tone, line);
            continue;
        }
        let light = |u: f32| {
            // The light comes from the left.
            let n = if w.turn { [0.0, 1.0] } else { w.out(&r, u) };
            0.05 + 0.17 * n[0]
        };
        let mortar = mix(tone, [34, 28, 44], if a.drawn() { 0.0 } else { 0.42 });
        fill(&mut o, &ring(&w.quad(&r, r.u, [0.0, 1.0])), &a.fill(mortar));
        match what {
            What::Stone => stones(&mut o, row, &w, &r, a, tone, line, &light),
            _ => bricks(&mut o, row, &w, &r, a, tone, line, &light),
        }
        top(&mut o, row, &w, &r, a, tone, line);
        if what == What::Castle {
            slits(&mut o, row, &w, &r, a, line);
        }
        cracks(&mut o, row, &w, &r, a, line);
        // The outline.
        stroke(&mut o, &open(&w.along(&r, r.u, 0.0, 1.0)), a.ink, line);
        for (i, u) in r.u.into_iter().enumerate() {
            if !w.turn || r.end[i] {
                stroke(
                    &mut o,
                    &open(&[w.at(&r, u, 0.0, 1.0), w.at(&r, u, 1.0, 1.0)]),
                    a.ink,
                    line,
                );
            }
        }
        if what == What::Castle {
            teeth(&mut o, row, &w, &r, a, tone, line);
        }
        if !w.turn {
            tufts(&mut o, row, &w, &r, a);
        }
    }
    o
}

/// The end of a wall and its top side.
fn top(o: &mut String, row: &Row, w: &Wall, r: &Run, a: &Art, tone: Rgb, line: f32) {
    let front = w.along(r, r.u, 1.0, 1.0);
    if w.turn {
        stroke(o, &open(&front), a.ink, line);
        return;
    }
    for (i, u) in r.u.into_iter().enumerate() {
        let u2 = if i == 0 { u + 0.1 } else { u - 0.1 };
        let out = sub(w.way.at(u).0, w.way.at(u2).0);
        if !r.end[i] || out[1] < 0.004 * w.way.at(u).1 {
            continue;
        }
        let v = [
            w.at(r, u, 0.0, -1.0),
            w.at(r, u, 0.0, 1.0),
            w.at(r, u, 1.0, 1.0),
            w.at(r, u, 1.0, -1.0),
        ];
        fill(o, &ring(&v), &a.fill(mix(tone, [34, 28, 44], 0.2)));
        // Courses go around the corner.
        let n = courses(row);
        let d: String = (1..n)
            .map(|j| {
                let h = j as f32 / n as f32;
                open(&[w.at(r, u, h, -1.0), w.at(r, u, h, 1.0)])
            })
            .collect();
        stroke(o, &d, a.ink, line * 0.35);
        stroke(o, &ring(&v), a.ink, line);
    }
    let back = w.along(r, r.u, 1.0, -1.0);
    let mut v = front.clone();
    v.extend(back.iter().rev());
    fill(o, &ring(&v), &a.fill(mix(tone, [255, 250, 235], 0.45)));
    let (step, n) = fitted(
        row,
        w.way,
        if row.what == What::Castle { 0.34 } else { 0.24 } / row.dense,
    );
    let mut d = String::new();
    for i in (r.u[0] / step).ceil() as i32..=(r.u[1] / step).floor() as i32 {
        let cell = turned(i, n);
        if noise(cell as u32, row.seed ^ 91) < 0.35 {
            continue;
        }
        let u = (i as f32 + (noise(cell as u32, row.seed ^ 92) - 0.5) * 0.3 * row.vary) * step;
        if u > r.u[0] && u < r.u[1] {
            d += &open(&[w.at(r, u, 1.0, -1.0), w.at(r, u, 1.0, 1.0)]);
        }
    }
    stroke(o, &d, a.ink, line * 0.4);
    stroke(o, &open(&front), a.ink, line * 0.75);
    stroke(o, &open(&back), a.ink, line);
    for (i, u) in r.u.into_iter().enumerate() {
        if r.end[i] {
            stroke(
                o,
                &open(&[w.at(r, u, 1.0, -1.0), w.at(r, u, 1.0, 1.0)]),
                a.ink,
                line,
            );
        }
    }
}

fn courses(row: &Row) -> i32 {
    let n = if row.what == What::Castle { 5.0 } else { 7.0 };
    ((n * row.dense).round() as i32).clamp(2, 24)
}

/// Slow noise: where a drawing with ink only shows the bricks, and where it leaves them out.
fn cloud(u: f32, h: f32, seed: u32) -> f32 {
    let (x, y) = (u * 1.5, h * 2.2);
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - i), s(y - j));
    let v = |a: f32, b: f32| noise(hash((i + a) as i32 as u32, (j + b) as i32 as u32, seed), 3);
    let row = |b: f32| v(0.0, b) * (1.0 - fx) + v(1.0, b) * fx;
    row(0.0) * (1.0 - fy) + row(1.0) * fy
}

#[allow(clippy::too_many_arguments)]
fn bricks(
    o: &mut String,
    row: &Row,
    w: &Wall,
    r: &Run,
    a: &Art,
    tone: Rgb,
    line: f32,
    light: &dyn Fn(f32) -> f32,
) {
    let castle = row.what == What::Castle;
    let n = courses(row);
    let high = 1.0 / n as f32;
    let (long, round) = fitted(row, w.way, high * if castle { 1.9 } else { 2.35 });
    let gap = if castle { 0.07 } else { 0.1 } * high;
    let mut thin = String::new();
    let mut accent = String::new();
    for j in 0..n {
        let shift = if j % 2 == 0 { 0.0 } else { 0.5 };
        // The joint on the left of a brick.
        let joint = |i: i32| {
            let c = turned(i, round) as u32;
            let by = noise(hash(c, j as u32, row.seed), 1) - 0.5;
            (i as f32 + shift + by * if castle { 0.7 } else { 0.22 } * row.vary) * long
        };
        let first = (r.u[0] / long - shift).floor() as i32 - 1;
        for i in first..=first + ((r.u[1] - r.u[0]) / long) as i32 + 4 {
            let u = [joint(i).max(r.u[0]), joint(i + 1).min(r.u[1])];
            if u[1] - u[0] < gap * 1.5 {
                continue;
            }
            let key = hash(turned(i, round) as u32, j as u32, row.seed ^ 0x77);
            let mut d = Dice::new(key);
            let m = (u[0] + u[1]) / 2.0;
            let u = [u[0] + gap / 2.0, u[1] - gap / 2.0];
            let mut h = [
                j as f32 * high + gap / 2.0,
                (j + 1) as f32 * high - gap / 2.0,
            ];
            // Bricks laid by hand.
            let slip = d.from(-0.5, 0.5) * high * 0.1 * row.vary;
            h = h.map(|v| v + slip);
            let (p, q) = (w.at(r, u[0], h[0], 1.0), w.at(r, u[1], h[0], 1.0));
            let narrow = len(sub(q, p)) < 0.3 * (u[1] - u[0]) * w.way.at(m).1;
            let v = w.quad(r, u, h);
            if a.drawn() {
                if !narrow && cloud(m, h[0], row.seed) > 0.47 + d.from(-0.05, 0.05) {
                    thin += &ring(&v);
                }
                continue;
            }
            let c = mix(
                tone,
                if d.chance(0.5) {
                    [255, 226, 190]
                } else {
                    [70, 40, 60]
                },
                d.one().powi(2) * (0.12 + 0.36 * row.vary),
            );
            let l = light(m);
            let c = mix(c, if l > 0.0 { [30, 24, 48] } else { WHITE }, l.abs() * 1.5);
            fill(o, &ring(&v), &hex(c));
            if !narrow && d.chance(0.16 + 0.2 * row.vary) {
                // A shine on the upper left corner or a shadow under the brick.
                let (x, y) = (u[1] - u[0], h[1] - h[0]);
                let _ = if d.chance(0.5) {
                    write!(
                        accent,
                        "{}",
                        open(&[
                            w.at(r, u[0] + x * 0.12, h[1] - y * 0.2, 1.0),
                            w.at(r, u[0] + x * d.from(0.35, 0.7), h[1] - y * 0.2, 1.0),
                        ])
                    )
                } else {
                    write!(thin, "{}", ring(&v))
                };
            }
        }
    }
    if !a.drawn() {
        stroke(o, &accent, mix(tone, WHITE, 0.55), line * 0.4);
    }
    stroke(o, &thin, a.ink, line * 0.42);
}

#[allow(clippy::too_many_arguments)]
fn stones(
    o: &mut String,
    row: &Row,
    w: &Wall,
    r: &Run,
    a: &Art,
    tone: Rgb,
    line: f32,
    light: &dyn Fn(f32) -> f32,
) {
    let m = ((4.0 * row.dense).round() as i32).clamp(2, 14);
    let high = 1.0 / m as f32;
    let (long, round) = fitted(row, w.way, high * 1.35);
    let site = |i: i32, j: i32| -> P {
        let mut d = Dice::new(hash(turned(i, round) as u32, (j + 9) as u32, row.seed));
        let by = 0.35 + 0.45 * row.vary;
        [
            (i as f32 + if j % 2 == 0 { 0.25 } else { 0.75 } + d.from(-0.5, 0.5) * by) * long,
            (j as f32 + 0.5 + d.from(-0.5, 0.5) * by * 0.9) * high,
        ]
    };
    let mut thin = String::new();
    let mut shine = String::new();
    let first = (r.u[0] / long).floor() as i32 - 1;
    for i in first..=first + ((r.u[1] - r.u[0]) / long) as i32 + 3 {
        for j in 0..m {
            let c = site(i, j);
            // The stone is what lies nearer to its middle than to any other.
            let mut v = vec![
                [c[0] - long * 2.0, 0.0],
                [c[0] + long * 2.0, 0.0],
                [c[0] + long * 2.0, 1.0],
                [c[0] - long * 2.0, 1.0],
            ];
            for (x, y) in (-2..=2).flat_map(|x| (-2..=2).map(move |y| (x, y))) {
                if (x, y) != (0, 0) && (-1..=m).contains(&(j + y)) {
                    let q = site(i + x, j + y);
                    v = cut(&v, lerp(c, q, 0.5), sub(c, q));
                }
            }
            v = cut(&v, [r.u[0], 0.0], [1.0, 0.0]);
            v = cut(&v, [r.u[1], 0.0], [-1.0, 0.0]);
            if v.len() < 3 || crate::geom::area(&v).abs() < 0.12 * long * high {
                continue;
            }
            let v = inset(&v, high * 0.05);
            let mut d = Dice::new(hash(turned(i, round) as u32, j as u32, row.seed ^ 0x99));
            let k = w.way.at(c[0]).1;
            let b = crate::geom::bbox(&v);
            let p: Vec<P> = v.iter().map(|q| w.at(r, q[0], q[1], 1.0)).collect();
            let wide = crate::geom::bbox(&p).w();
            let narrow = !w.turn && wide < 0.3 * b.w() * k;
            let s = worn(&p);
            if a.drawn() {
                if !narrow && cloud(c[0], c[1], row.seed) > 0.4 {
                    thin += &s;
                }
                continue;
            }
            let col = mix(
                tone,
                d.pick(&[
                    [255, 244, 220],
                    [90, 84, 110],
                    [150, 120, 92],
                    [120, 140, 130],
                ]),
                d.one() * (0.14 + 0.4 * row.vary),
            );
            let l = light(c[0]);
            let col = mix(
                col,
                if l > 0.0 { [30, 24, 48] } else { WHITE },
                l.abs() * 1.5,
            );
            fill(o, &s, &hex(col));
            if narrow {
                continue;
            }
            if d.chance(0.35) {
                thin += &s;
            }
            if d.chance(0.6) {
                let y = b.y1 - b.h() * 0.24;
                let x = [b.x0 + b.w() * 0.27, b.x0 + b.w() * d.from(0.45, 0.72)];
                shine += &open(&[w.at(r, x[0], y, 1.0), w.at(r, x[1], y + b.h() * 0.04, 1.0)]);
            }
        }
    }
    stroke(o, &shine, mix(tone, WHITE, 0.65), line * 0.55);
    stroke(o, &thin, a.ink, line * 0.45);
}

/// The part of a convex shape on the side of `n` from the line through `p`.
fn cut(v: &[P], p: P, n: P) -> Vec<P> {
    let far = |q: P| crate::geom::dot(sub(q, p), n);
    let mut out = vec![];
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        let (x, y) = (far(a), far(b));
        if x >= 0.0 {
            out.push(a);
        }
        if (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0) {
            out.push(lerp(a, b, x / (x - y)));
        }
    }
    out
}

/// Narrow windows of a castle.
fn slits(o: &mut String, row: &Row, w: &Wall, r: &Run, a: &Art, line: f32) {
    let (step, n) = fitted(row, w.way, 1.25);
    for i in (r.u[0] / step).floor() as i32..=(r.u[1] / step).ceil() as i32 {
        let c = turned(i, n) as u32;
        let u = (i as f32 + 0.5 + (noise(c, row.seed ^ 31) - 0.5) * 0.4 * row.vary) * step;
        if u - 0.12 < r.u[0] || u + 0.12 > r.u[1] || noise(c, row.seed ^ 32) < 0.25 * row.vary {
            continue;
        }
        let edge = ring(&w.quad(r, [u - 0.055, u + 0.055], [0.46, 0.76]));
        if !a.drawn() {
            fill(o, &edge, &hex(mix(What::Castle.tone(), [40, 34, 50], 0.35)));
        } else {
            fill(o, &edge, "#ffffff");
        }
        stroke(o, &edge, a.ink, line * 0.45);
        fill(
            o,
            &ring(&w.quad(r, [u - 0.022, u + 0.022], [0.49, 0.73])),
            &hex(a.ink),
        );
    }
}

/// Battlements.
fn teeth(o: &mut String, row: &Row, w: &Wall, r: &Run, a: &Art, tone: Rgb, line: f32) {
    let (step, n) = fitted(row, w.way, 0.42);
    let mut all: Vec<(f32, i32)> = ((r.u[0] / step).floor() as i32..=(r.u[1] / step).ceil() as i32)
        .map(|i| (w.way.at((i as f32 + 0.5) * step).0[1], i))
        .collect();
    all.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (_, i) in all {
        let key = hash(turned(i, n) as u32, 4, row.seed);
        let mut d = Dice::new(key);
        let u = [
            ((i as f32 + 0.2) * step).max(r.u[0]),
            ((i as f32 + 0.8) * step).min(r.u[1]),
        ];
        if u[1] - u[0] < step * 0.2 {
            continue;
        }
        // Inside a tight bend there is no room for a tooth.
        let top = len(sub(w.at(r, u[1], 1.0, 1.0), w.at(r, u[0], 1.0, 1.0)));
        if w.turn && top < 0.6 * len(sub(w.way.at(u[1]).0, w.way.at(u[0]).0)) {
            continue;
        }
        // Time bites some of them.
        let high = if d.chance(0.22 * row.vary) {
            d.from(0.07, 0.15)
        } else {
            0.24
        };
        let c = mix(
            tone,
            if d.chance(0.5) { WHITE } else { [70, 60, 80] },
            d.one() * 0.25 * row.vary,
        );
        let l = if w.turn {
            0.0
        } else {
            w.out(r, (u[0] + u[1]) / 2.0)[0] * 0.2 + 0.05
        };
        let c = mix(c, if l > 0.0 { [30, 24, 48] } else { WHITE }, l.abs());
        let slope = d.from(-0.03, 0.03) * row.vary;
        let h = [1.0 + high + slope, 1.0 + high - slope];
        let mut face = w.along(r, u, 1.0, 1.0);
        let (p, q) = (w.at(r, u[0], h[0], 1.0), w.at(r, u[1], h[1], 1.0));
        face.extend([q, p]);
        if !w.turn {
            let (p2, q2) = (w.at(r, u[0], h[0], -1.0), w.at(r, u[1], h[1], -1.0));
            // The side seen when the wall goes towards the viewer.
            for (k, e) in [(0, -1.0), (1, 1.0)] {
                let along = sub(w.way.at(u[1]).0, w.way.at(u[0]).0)[1] * e;
                if along > 0.0 {
                    let v = [
                        w.at(r, u[k], 1.0, -1.0),
                        w.at(r, u[k], 1.0, 1.0),
                        w.at(r, u[k], h[k], 1.0),
                        w.at(r, u[k], h[k], -1.0),
                    ];
                    let v = ring(&v);
                    fill(o, &v, &a.fill(mix(c, [34, 28, 44], 0.25)));
                    stroke(o, &v, a.ink, line * 0.8);
                }
            }
            let t = ring(&[p, q, q2, p2]);
            fill(o, &t, &a.fill(mix(tone, [255, 250, 235], 0.5)));
            stroke(o, &t, a.ink, line * 0.8);
        }
        let face = ring(&face);
        fill(o, &face, &a.fill(c));
        stroke(o, &face, a.ink, line * 0.9);
        if d.chance(0.6) {
            let y = 1.0 + high * 0.5;
            stroke(
                o,
                &open(&[
                    w.at(r, u[0], y, 1.0),
                    w.at(r, u[0] + (u[1] - u[0]) * d.from(0.4, 1.0), y, 1.0),
                ]),
                a.ink,
                line * 0.4,
            );
        }
    }
}

fn cracks(o: &mut String, row: &Row, w: &Wall, r: &Run, a: &Art, line: f32) {
    let (step, n) = fitted(row, w.way, 1.1);
    let mut p = String::new();
    for i in (r.u[0] / step).floor() as i32..=(r.u[1] / step).ceil() as i32 {
        let mut d = Dice::new(hash(turned(i, n) as u32, 6, row.seed));
        if !d.chance(0.45 * row.vary) {
            continue;
        }
        let mut q = [(i as f32 + d.one()) * step, 1.0];
        let mut v = vec![];
        for _ in 0..4 + (d.one() * 4.0) as i32 {
            if q[0] < r.u[0] + 0.03 || q[0] > r.u[1] - 0.03 || q[1] < 0.1 {
                break;
            }
            v.push(w.at(r, q[0], q[1], 1.0));
            q = [q[0] + d.from(-0.09, 0.09), q[1] - d.from(0.05, 0.12)];
        }
        if v.len() > 2 {
            p += &open(&v);
        }
    }
    stroke(o, &p, a.ink, line * 0.6);
}

/// Grass at the foot of a wall.
fn tufts(o: &mut String, row: &Row, w: &Wall, r: &Run, a: &Art) {
    let (step, n) = fitted(row, w.way, 0.36);
    for i in (r.u[0] / step).floor() as i32..=(r.u[1] / step).ceil() as i32 {
        let key = hash(turned(i, n) as u32, 8, row.seed);
        let mut d = Dice::new(key);
        let u = (i as f32 + d.one()) * step;
        if !d.chance(0.5 * row.vary) || u < r.u[0] || u > r.u[1] {
            continue;
        }
        let (p, k) = (w.at(r, u, -0.015, 1.0), w.way.at(u).1);
        let s = k * d.from(0.1, 0.2);
        let _ = write!(
            o,
            r##"<g transform="translate({:.3} {:.3}) scale({:.5})">{}</g>"##,
            p[0],
            p[1],
            s / 100.0,
            crate::scenery::tuft(key, a, s)
        );
    }
}

// ------------------------------------------------------------------ fence

fn fence(o: &mut String, row: &Row, w: &Wall, r: &Run, a: &Art, tone: Rgb, line: f32) {
    let (step, n) = fitted(row, w.way, 0.21 / row.dense);
    let dark = [48, 30, 44];
    for h in [0.24, 0.62] {
        let v = w.quad(r, r.u, [h, h + 0.1]);
        fill(o, &ring(&v), &a.fill(mix(tone, dark, 0.35)));
        stroke(o, &ring(&v), a.ink, line * 0.7);
    }
    let from = (r.u[0] / step).floor() as i32;
    let mut all: Vec<(f32, i32)> = (from..=(r.u[1] / step).ceil() as i32)
        .map(|i| (w.way.at((i as f32 + 0.5) * step).0[1], i))
        .collect();
    all.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (_, i) in all {
        let mut d = Dice::new(hash(turned(i, n) as u32, 2, row.seed));
        let half = step * 0.4 * (1.0 - 0.12 * d.one() * row.vary);
        let m = (i as f32 + 0.5 + d.from(-0.06, 0.06) * row.vary) * step;
        if m - half < r.u[0] - step * 0.05 || m + half > r.u[1] + step * 0.05 {
            continue;
        }
        let high = 1.0 + d.from(-0.09, 0.09) * row.vary;
        let lean = d.from(-0.035, 0.035) * row.vary;
        let gone = d.chance(0.05 * row.vary);
        let high = if gone { high * d.from(0.4, 0.7) } else { high };
        let q = |x: f32, h: f32| w.at(r, m + x * half + lean * h, h, 1.0);
        let v = if gone {
            // A broken board.
            vec![
                q(-1.0, 0.03),
                q(-1.0, high),
                q(-0.4, high - 0.08),
                q(0.0, high + 0.03),
                q(0.5, high - 0.1),
                q(1.0, high - 0.02),
                q(1.0, 0.03),
            ]
        } else {
            vec![
                q(-1.0, 0.03),
                q(-1.0, high - 0.11),
                q(0.0, high),
                q(1.0, high - 0.11),
                q(1.0, 0.03),
            ]
        };
        let c = mix(
            tone,
            if d.chance(0.5) { [255, 236, 200] } else { dark },
            d.one() * (0.08 + 0.26 * row.vary),
        );
        fill(o, &ring(&v), &a.fill(c));
        let full = half * 2.0 * w.way.at(m).1;
        let wide = len(sub(q(1.0, 0.5), q(-1.0, 0.5)));
        if wide > full * 0.35 {
            if !a.drawn() {
                let s = [
                    q(0.55, 0.05),
                    q(0.55, high - 0.09),
                    q(1.0, high - 0.13),
                    q(1.0, 0.03),
                ];
                fill(o, &ring(&s), &hex(mix(c, dark, 0.22)));
            }
            let mut p = String::new();
            for _ in 0..2 {
                let (x, y, l) = (d.from(-0.6, 0.6), d.from(0.08, 0.5), d.from(0.14, 0.34));
                p += &open(&[
                    q(x, y),
                    q(x + 0.12, y + l / 2.0),
                    q(x - 0.05, (y + l).min(high - 0.15)),
                ]);
            }
            stroke(o, &p, a.ink, line * 0.32);
            for h in [0.29, 0.67] {
                if h < high - 0.1 {
                    let p = q(-0.1, h);
                    let _ = write!(
                        o,
                        r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{}"/>"##,
                        p[0],
                        p[1],
                        line * 0.5,
                        hex(a.ink)
                    );
                }
            }
        }
        stroke(o, &ring(&v), a.ink, line * 0.85);
    }
    tufts(o, row, w, r, a);
}

// ------------------------------------------------------------------ chain and rope

/// Thickness of the wire of a link, as a part of the width of the chain.
const WIRE: f32 = 0.25;

fn chain(row: &Row, way: &Way, a: &Art) -> String {
    let (pitch, n) = fitted(row, way, 1.22 / row.dense.clamp(0.6, 1.7));
    // Every second link lies across, so a ring needs an even number of them.
    let (pitch, n) = if n != i32::MAX && n % 2 == 1 {
        (pitch * n as f32 / (n + 1) as f32, n + 1)
    } else {
        (pitch, n)
    };
    let tone = a.tone.unwrap_or(row.what.tone());
    let line = pen(way.k[way.k.len() / 2] * 4.0) * 0.62;
    let [from, to] = way.ends();
    let first = (from / pitch).ceil() as i32;
    let count = (((to - from) / pitch + 0.02).floor() as i32).clamp(1, 4000);
    // The back or the front half of a link, from hook to hook.
    let half = |o: &mut String, i: i32, front: bool| {
        if i < first || i >= first + count {
            return;
        }
        let c = turned(i, n);
        let mut d = Dice::new(hash(c as u32, 12, row.seed));
        let (p, k) = way.at(i as f32 * pitch);
        let (q, k2) = way.at((i + 1) as f32 * pitch);
        let k = (k + k2) / 2.0;
        let e = sub(q, p);
        let e = if len(e) < 1e-5 { [1.0, 0.0] } else { norm(e) };
        let side = [-e[1], e[0]];
        let flat = c % 2 == 0;
        let twist = d.from(-0.32, 0.32) * row.vary;
        // How far the link is turned around the line: nearly flat, or nearly edge on.
        let open_by = if flat {
            (0.16 + twist).cos()
        } else {
            0.36 + twist * 0.25
        };
        let wire = WIRE * k;
        let mid = lerp(p, q, 0.5);
        let long = len(sub(q, p)) / 2.0 + wire * 0.5;
        let r = (0.5 - WIRE / 2.0) * k;
        let bend = r.min(long * 0.95);
        let s = if front { 1.0 } else { -1.0 } * if flat && d.chance(0.5) { -1.0 } else { 1.0 };
        let place = |x: f32, y: f32| add(mid, add(mul(e, x), mul(side, y * open_by * s)));
        let mut v = vec![];
        // A little more than a half, so that the two parts meet without a line between them.
        for j in 0..=9 {
            let t = (-0.12 + 1.12 * j as f32 / 9.0) * std::f32::consts::FRAC_PI_2;
            v.push(place(-long + bend * (1.0 - t.cos()), r * t.sin()));
        }
        for j in (0..=9).rev() {
            let t = (-0.12 + 1.12 * j as f32 / 9.0) * std::f32::consts::FRAC_PI_2;
            v.push(place(long - bend * (1.0 - t.cos()), r * t.sin()));
        }
        let path = open(&v);
        let mut put = |c: String, w: f32, d: &str| {
            let _ = write!(
                o,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{w:.3}" stroke-linecap="butt"/>"##
            );
        };
        put(hex(a.ink), wire + line * 2.0, &path);
        let rust = mix(
            tone,
            [150, 92, 58],
            (d.one() - 0.55).max(0.0) * 0.7 * row.vary,
        );
        if a.drawn() {
            put("#ffffff".into(), wire, &path);
        } else {
            put(hex(mix(rust, [30, 32, 56], 0.42)), wire, &path);
            let up: Vec<P> = v
                .iter()
                .map(|p| add(*p, mul([-0.45, -0.7], wire * 0.2)))
                .collect();
            put(hex(rust), wire * 0.56, &open(&up));
            let up: Vec<P> = v[5..v.len() - 5]
                .iter()
                .map(|p| add(*p, mul([-0.45, -0.7], wire * 0.33)))
                .collect();
            put(hex(mix(rust, WHITE, 0.75)), wire * 0.17, &open(&up));
        }
        if a.drawn() && s > 0.0 {
            let up: Vec<P> = v[7..v.len() - 8]
                .iter()
                .map(|p| add(*p, mul([0.3, 0.6], wire * 0.3)))
                .collect();
            put(hex(a.ink), line * 0.55, &open(&up));
        }
    };
    let mut o = String::new();
    // A link seen from its edge reaches farthest back and farthest to the front. So behind every
    // flat link lie the backs of both its neighbours, and before it their fronts.
    let start = first - first.rem_euclid(2) - 2;
    half(&mut o, start + 1, false);
    let mut i = start + 2;
    while i <= first + count + 1 {
        half(&mut o, i + 1, false);
        half(&mut o, i, false);
        half(&mut o, i, true);
        half(&mut o, i - 1, true);
        i += 2;
    }
    if way.closed && row.round == 0.0 && count == n {
        // The last link goes through the first one.
        half(&mut o, first + count - 1, false);
        half(&mut o, first, false);
        half(&mut o, first, true);
        half(&mut o, first + count - 1, true);
        half(&mut o, first + 1, true);
    }
    o
}

fn rope(row: &Row, way: &Way, a: &Art) -> String {
    let (step, n) = fitted(row, way, 0.44 / row.dense);
    let tone = a.tone.unwrap_or(row.what.tone());
    let line = pen(way.k[way.k.len() / 2] * 6.0) * 0.5;
    let [from, to] = way.ends();
    let at = |u: f32, y: f32| {
        let u = if way.closed { u } else { u.clamp(from, to) };
        let (p, k) = way.at(u);
        let d = way.dir(u, 0.3);
        add(p, mul([-d[1], d[0]], y * 0.5 * k))
    };
    let mut o = String::new();
    let mut lines = String::new();
    // Strands wind around: each goes from one edge to the other in a long S.
    let lean = 0.62;
    let edge = |i: i32, y: f32| {
        let c = turned(i, n) as u32;
        let by = (noise(c, row.seed ^ 21) - 0.5) * 0.4 * row.vary;
        let s = (y * 0.5 + 0.5).clamp(0.0, 1.0);
        let s = s + 0.22 * (s * std::f32::consts::TAU).sin() / std::f32::consts::TAU;
        (i as f32 + by) * step + (s - 0.5) * lean
    };
    let first = ((from - lean) / step).floor() as i32;
    for i in first..=first + ((to - from + 2.0 * lean) / step) as i32 + 2 {
        if way.closed && (i as f32 * step < from - 1e-3 || i as f32 * step >= to - 1e-3) {
            continue;
        }
        let (l, r) = (edge(i, 0.0), edge(i + 1, 0.0));
        if !way.closed && (r + lean < from || l - lean > to) {
            continue;
        }
        let ys: Vec<f32> = (0..=8).map(|j| j as f32 / 4.0 - 1.0).collect();
        let mut v: Vec<P> = ys.iter().map(|y| at(edge(i, *y), *y * 0.92)).collect();
        let round = |y: f32| {
            let (p, q) = (edge(i, y), edge(i + 1, y));
            [0.25, 0.5, 0.75].map(|t| {
                let out = 1.0 + 0.14 * (t * std::f32::consts::PI).sin();
                at(p + (q - p) * t, y * 0.92 * out)
            })
        };
        v.extend(round(1.0));
        v.extend(ys.iter().rev().map(|y| at(edge(i + 1, *y), *y * 0.92)));
        v.extend(round(-1.0).into_iter().rev());
        let mut d = Dice::new(hash(turned(i, n) as u32, 3, row.seed));
        let c = mix(
            tone,
            if d.chance(0.5) { WHITE } else { [90, 54, 50] },
            d.one() * 0.24 * row.vary,
        );
        let s = ring(&v);
        fill(&mut o, &s, &a.fill(c));
        if !a.drawn() {
            // The lower side lies in the shade.
            let low: Vec<f32> = (0..=4).map(|j| 0.3 + j as f32 * 0.155).collect();
            let mut v: Vec<P> = low.iter().map(|y| at(edge(i, *y), *y * 0.95)).collect();
            v.extend(low.iter().rev().map(|y| at(edge(i + 1, *y), *y * 0.95)));
            fill(&mut o, &ring(&v), &hex(mix(c, [70, 40, 56], 0.3)));
        }
        // Threads of the strand.
        for t in [0.36, 0.68] {
            let (y0, y1) = (d.from(-0.75, -0.2), d.from(0.1, 0.7));
            let v: Vec<P> = (0..=4)
                .map(|j| y0 + (y1 - y0) * j as f32 / 4.0)
                .map(|y| {
                    let (p, q) = (edge(i, y), edge(i + 1, y));
                    at(p + (q - p) * t, y * 0.92)
                })
                .collect();
            lines += &open(&v);
        }
        stroke(&mut o, &s, a.ink, line * 0.8);
    }
    stroke(&mut o, &lines, a.ink, line * 0.38);
    if !way.closed {
        for (u, s) in [(from, -1.0), (to, 1.0)] {
            whip(&mut o, way, row, a, tone, line, u, s);
        }
    }
    o
}

/// An end of a rope: tied with a string and frayed.
#[allow(clippy::too_many_arguments)]
fn whip(o: &mut String, way: &Way, row: &Row, a: &Art, tone: Rgb, line: f32, u: f32, s: f32) {
    let (p, k) = way.at(u);
    let e = mul(way.dir(u - s * 0.15, 0.3), s);
    let n = [-e[1], e[0]];
    let q = |x: f32, y: f32| add(p, add(mul(e, x * k), mul(n, y * k)));
    let mut d = Dice::new(row.seed ^ if s > 0.0 { 41 } else { 42 });
    for j in 0..7 {
        let y = (j as f32 / 6.0 - 0.5) * 0.84;
        let tip = q(d.from(0.45, 0.85), y * d.from(1.2, 1.9));
        let v = [
            q(-0.1, y - 0.08),
            q(0.25, y * 1.15 - 0.09),
            tip,
            q(0.25, y * 1.15 + 0.09),
            q(-0.1, y + 0.08),
        ];
        fill(o, &ring(&v), &a.fill(tone));
        stroke(o, &ring(&v), a.ink, line * 0.7);
    }
    let v = [
        q(-0.42, -0.56),
        q(0.02, -0.56),
        q(0.02, 0.56),
        q(-0.42, 0.56),
    ];
    fill(o, &worn(&v), &a.fill(mix(tone, [120, 60, 50], 0.45)));
    let turns: String = [-0.3, -0.2, -0.1]
        .iter()
        .map(|x| open(&[q(*x, -0.53), q(*x, 0.53)]))
        .collect();
    stroke(o, &turns, a.ink, line * 0.5);
    stroke(o, &worn(&v), a.ink, line * 0.9);
}
