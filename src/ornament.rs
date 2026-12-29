//! Ornamental letters: bends of a whole word, rough edges, three-dimensional blocks and patterns.
use crate::geom::{add, bbox, lerp, noise};
use crate::model::{P, Rect, Warp};
use crate::text::Cmd;
use std::fmt::Write;

/// Contours made of short straight pieces, so that a bend also bends straight stems.
pub fn contours(c: &[Cmd], step: f32) -> Vec<Vec<P>> {
    let step = step.max(0.02);
    let count = |far: f32, least: usize| ((far / step).ceil() as usize).clamp(least, 64);
    let far = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut all: Vec<Vec<P>> = vec![];
    for x in c {
        if let Cmd::M(a) = *x {
            all.push(vec![a]);
            continue;
        }
        let Some(line) = all.last_mut() else { continue };
        let Some(&from) = line.last() else { continue };
        let (n, at): (usize, Box<dyn Fn(f32) -> P>) = match *x {
            Cmd::L(b) => (count(far(from, b), 1), Box::new(move |t| lerp(from, b, t))),
            Cmd::Q(a, b) => (
                count(far(from, a) + far(a, b), 4),
                Box::new(move |t| lerp(lerp(from, a, t), lerp(a, b, t), t)),
            ),
            Cmd::C(a, b, d) => (
                count(far(from, a) + far(a, b) + far(b, d), 4),
                Box::new(move |t| {
                    let m = lerp(a, b, t);
                    lerp(lerp(lerp(from, a, t), m, t), lerp(m, lerp(b, d, t), t), t)
                }),
            ),
            Cmd::Z => {
                let to = line[0];
                if far(from, to) < 1e-4 {
                    continue;
                }
                (
                    count(far(from, to), 1),
                    Box::new(move |t| lerp(from, to, t)),
                )
            }
            Cmd::M(_) => continue,
        };
        line.extend((1..=n).map(|i| at(i as f32 / n as f32)));
    }
    all.retain(|l| l.len() > 2);
    all
}

/// Moves a point of a word that fills the rectangle `r` with letters of the height `letter`.
pub fn warp(w: Warp, k: f32, p: P, r: Rect, letter: f32) -> P {
    use std::f32::consts::PI;
    let (m, hw, hh) = (r.center(), (r.w() / 2.0).max(0.1), (r.h() / 2.0).max(0.1));
    let (x, y) = (p[0] - m[0], p[1] - m[1]);
    let u = x / hw;
    let [x, y] = match w {
        Warp::None => [x, y],
        Warp::Wave => [x, y + k * hh * 0.7 * (u * PI).sin()],
        Warp::Ripple => {
            let n = (hw / letter.max(0.1) / 1.8).clamp(1.5, 40.0);
            [x, y + k * letter * 0.45 * (u * PI * n).sin()]
        }
        Warp::Bulge => [
            x,
            y * (1.0 + k * 0.8 * (u.clamp(-1.0, 1.0) * PI / 2.0).cos()),
        ],
        Warp::Rise => [x, y - k * u * hh * 1.2],
        Warp::Arch => [x, y - k * (hh - y) / (2.0 * hh) * hh * 1.2 * (1.0 - u * u)],
        Warp::Distance => [x * (1.0 + k * 0.6 * y / hh) / (1.0 + k.abs() * 0.6), y],
    };
    [x + m[0], y + m[1]]
}

/// Smooth noise from -1 to 1 that changes over a distance of 1.
fn drift(p: P, seed: u32) -> f32 {
    let (x, y) = (p[0].floor(), p[1].floor());
    let s = |v: f32| v * v * (3.0 - 2.0 * v);
    let (fx, fy) = (s(p[0] - x), s(p[1] - y));
    let at = |i: i32, j: i32| {
        noise(
            (x as i32 + i) as u32,
            seed.wrapping_add(((y as i32 + j) as u32).wrapping_mul(7919)),
        )
    };
    let row = |j| at(0, j) * (1.0 - fx) + at(1, j) * fx;
    (row(0) * (1.0 - fy) + row(1) * fy) * 2.0 - 1.0
}

/// Frays the edges; `k` from 0 to 1.
pub fn fray(p: P, k: f32, letter: f32, seed: u32) -> P {
    let cell = (letter * 0.13).max(0.01);
    let q = [p[0] / cell + 311.0, p[1] / cell + 173.0];
    let far = k * letter * 0.09;
    add(
        p,
        [0, 1].map(|i| (drift(q, seed + i) + 0.5 * drift(q.map(|v| v * 2.3), seed + 9 + i)) * far),
    )
}

/// The sides of letters pulled along `d`: together with the letters at both ends they make a block.
pub fn sides(c: &[Vec<P>], d: P) -> String {
    let mut s = String::new();
    for l in c {
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            let turn = (b[0] - a[0]) * d[1] - (b[1] - a[1]) * d[0];
            if turn.abs() < 1e-6 {
                continue;
            }
            // All pieces turn the same way, so overlapping ones never make a hole.
            let (a, b) = if turn > 0.0 { (a, b) } else { (b, a) };
            let _ = write!(
                s,
                "M{:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}Z",
                a[0],
                a[1],
                b[0],
                b[1],
                b[0] + d[0],
                b[1] + d[1],
                a[0] + d[0],
                a[1] + d[1]
            );
        }
    }
    s
}

/// The distance between dots or stripes; a huge word gets a sparser pattern.
fn pitch(r: Rect, letter: f32) -> f32 {
    (letter * 0.15)
        .max((r.w() * r.h() / 2500.0).sqrt())
        .max(0.05)
}

/// Dots that grow towards the bottom, as in old printed comics.
pub fn dots(r: Rect, letter: f32) -> String {
    let s = pitch(r, letter);
    let mut d = String::new();
    let rows = (r.h() / s * 2.0).ceil() as usize + 1;
    for j in 0..=rows {
        let y = r.y0 + j as f32 * s / 2.0;
        let k = s * (0.08 + 0.42 * j as f32 / rows as f32);
        let mut x = r.x0 + if j % 2 == 0 { 0.0 } else { s / 2.0 };
        while x < r.x1 + k {
            let _ = write!(
                d,
                "M{:.3} {y:.3}a{k:.3} {k:.3} 0 1 0 {:.3} 0a{k:.3} {k:.3} 0 1 0 {:.3} 0Z",
                x - k,
                2.0 * k,
                -2.0 * k
            );
            x += s;
        }
    }
    d
}

/// Slanted stripes.
pub fn stripes(r: Rect, letter: f32) -> String {
    let s = pitch(r, letter) * 1.4;
    let mut d = String::new();
    let mut x = r.x0 - r.h();
    while x < r.x1 {
        let _ = write!(
            d,
            "M{x:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}Z",
            r.y1,
            x + r.h(),
            r.y0,
            x + r.h() + s * 0.6,
            r.y0,
            x + s * 0.6,
            r.y1
        );
        x += s;
    }
    d
}

/// The rectangle around all contours.
pub fn area(c: &[Vec<P>]) -> Rect {
    bbox(&c.concat())
}
