//! Procedural balloons: outline, tails and fitting to the text.
use crate::geom::{add, contains, dot, len, lerp, mul, noise, norm, sub};
use crate::model::{BubbleObj, BubbleShape as S, P, Tail};
use crate::text::{self, Layout};
use std::f32::consts::TAU;

/// Radius of the flash's white centre relative to the whole balloon.
const FLASH_IN: f32 = 0.68;

/// Closed outline of a balloon around (0, 0), without tails.
pub fn contour(shape: S, w: f32, h: f32, seed: u32) -> Vec<P> {
    let (a, b) = (w / 2.0, h / 2.0);
    let polar = |n: usize, f: &dyn Fn(f32, usize) -> f32| -> Vec<P> {
        (0..n)
            .map(|i| {
                let t = i as f32 / n as f32 * TAU;
                let r = f(t, i);
                [t.cos() * a * r, t.sin() * b * r]
            })
            .collect()
    };
    match shape {
        // A superellipse: a bit fuller than an ellipse, the text has more room.
        S::Oval | S::Whisper | S::Custom => (0..120)
            .map(|i| {
                let t = i as f32 / 120.0 * TAU;
                let p = |v: f32| v.signum() * v.abs().powf(2.0 / 2.35);
                [p(t.cos()) * a, p(t.sin()) * b]
            })
            .collect(),
        S::Rect => crate::geom::rounded(&[[-a, -b], [a, -b], [a, b], [-a, b]], (a.min(b) * 0.45).min(5.0)),
        S::Caption => vec![[-a, -b], [a, -b], [a, b], [-a, b]],
        S::Cloud => {
            let k = (((w + h) / 7.0).round() as usize).clamp(8, 22);
            polar(k * 14, &|_, i| {
                let u = (i % 14) as f32 / 14.0;
                let size = 0.09 + 0.05 * noise((i / 14) as u32, seed);
                0.9 + size * (u * std::f32::consts::PI).sin().powf(0.6) - 0.02
            })
        }
        S::Shout => {
            let k = (((w + h) / 5.0).round() as usize).clamp(11, 30);
            polar(k * 2, &|_, i| {
                let r = noise(i as u32, seed);
                if i % 2 == 0 { 0.88 + 0.22 * r } else { 0.70 + 0.06 * r }
            })
        }
        S::Radio => {
            let k = (((w + h) / 3.0).round() as usize).clamp(16, 60);
            polar(k * 2, &|_, i| if i % 2 == 0 { 1.0 } else { 0.9 })
        }
        // The white centre; `flash_lines` adds the strokes.
        S::Flash => polar(120, &|_, _| FLASH_IN),
        S::Heart => (0..120)
            .map(|i| {
                let t = i as f32 / 120.0 * TAU;
                let y = -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
                [t.sin().powi(3) * a, (y - 2.5) / 14.5 * b]
            })
            .collect(),
        S::Star => (0..10)
            .map(|i| {
                let t = i as f32 / 10.0 * TAU - TAU / 4.0;
                let r = if i % 2 == 0 { 1.0 } else { 0.66 };
                [t.cos() * a * r, t.sin() * b * r]
            })
            .collect(),
        // Drops of different lengths run down at the bottom.
        S::Slime => polar(200, &|t, _| {
            let low = t.sin().max(0.0).sqrt();
            let k = (t / TAU * 18.0).floor();
            let drop = (t / TAU * 18.0 * std::f32::consts::PI).sin().abs().powf(1.6);
            0.8 + low * drop * (0.1 + 0.16 * noise(k as u32, seed))
        }),
        S::Ice => {
            let k = 11;
            let mut v = vec![[-0.94 * a, -0.9 * b], [0.94 * a, -0.9 * b], [a, 0.6 * b]];
            for i in (0..k).rev() {
                let x = |i: f32| (i / k as f32 * 2.0 - 1.0) * 0.94 * a;
                v.push([x(i as f32 + 0.5), b * (0.78 + 0.3 * noise(i, seed))]);
                if i > 0 {
                    v.push([x(i as f32), 0.64 * b]);
                }
            }
            v.push([-a, 0.6 * b]);
            v
        }
        // Flames grow upwards.
        S::Fire => polar(36, &|t, i| {
            let up = (0.5 - 0.5 * t.sin()).powf(1.5);
            if i % 2 == 0 { 0.8 + 0.22 * up * (0.5 + 0.5 * noise(i as u32, seed)) } else { 0.74 - 0.08 * up }
        }),
        S::Robot => {
            let (x, y) = (0.84 * a, 0.62 * b);
            vec![[-x, -b], [x, -b], [a, -y], [a, y], [x, b], [-x, b], [-a, y], [-a, -y]]
        }
        S::Ghost => polar(160, &|t, _| 0.91 + 0.07 * (t * 9.0 + seed as f32).sin()),
        // A smaller middle leaves room in the corners for the signs from `marks`.
        S::Song => polar(160, &|t, _| 0.82 + 0.035 * (t * 6.0).sin()),
        S::Sleep => polar(120, &|_, _| 0.84),
        S::Tears => polar(160, &|t, _| 0.82 + 0.025 * (t * 11.0 + seed as f32).sin()),
        S::Pixel => {
            let u = a.min(b) * 0.17;
            let quarter = [[a, b - 3.0 * u], [a - u, b - 3.0 * u], [a - u, b - 2.0 * u], [a - 2.0 * u, b - 2.0 * u], [a - 2.0 * u, b - u], [a - 3.0 * u, b - u], [a - 3.0 * u, b]];
            let mut v = quarter.to_vec();
            v.extend(quarter.iter().rev().map(|p| [-p[0], p[1]]));
            v.extend(quarter.iter().map(|p| [-p[0], -p[1]]));
            v.extend(quarter.iter().rev().map(|p| [p[0], -p[1]]));
            v
        }
        S::Shaky => polar(160, &|t, _| {
            let s = seed as f32;
            0.95 + 0.028 * (t * 9.0 + s).sin() + 0.022 * (t * 14.0 + s * 2.1).sin()
        }),
    }
}

/// Signs in the balloon's corners: notes, letters Z and drops.
pub fn marks(shape: S, size: P) -> Vec<Vec<P>> {
    let (a, b) = (size[0] / 2.0, size[1] / 2.0);
    let u = (a.min(b) * 0.3).clamp(1.6, 5.0);
    let place = |v: &[P], x: f32, y: f32, k: f32| -> Vec<P> { v.iter().map(|p| [x * a + p[0] * u * k, y * b + p[1] * u * k]).collect() };
    let note: Vec<P> = {
        // Head, stem and flag in one outline.
        let mut v: Vec<P> = (0..=20).map(|i| (i as f32 / 20.0 * 330.0).to_radians()).map(|t| [-0.05 + t.cos() * 0.36, 0.6 + t.sin() * 0.28]).collect();
        v.extend([[0.19, 0.4], [0.19, -0.9], [0.31, -0.9], [0.75, -0.4], [0.62, 0.0], [0.31, -0.45], [0.31, 0.6]]);
        v
    };
    let zed = [[-0.5, -0.6], [0.5, -0.6], [0.5, -0.34], [-0.1, 0.34], [0.5, 0.34], [0.5, 0.6], [-0.5, 0.6], [-0.5, 0.34], [0.1, -0.34], [-0.5, -0.34]];
    let drop: Vec<P> = (0..24).map(|i| i as f32 / 24.0 * TAU).map(|t| [0.42 * t.sin() * (t / 2.0).sin(), -0.75 * t.cos()]).collect();
    match shape {
        S::Song => vec![place(&note, 0.84, -0.8, 1.0), place(&note, -0.9, -0.72, 0.8), place(&note, -0.82, 0.84, 0.7)],
        S::Sleep => vec![place(&zed, 0.66, -0.72, 0.6), place(&zed, 0.82, -0.92, 0.85), place(&zed, 0.99, -1.2, 1.15)],
        S::Tears => vec![place(&drop, -0.8, 0.82, 1.0), place(&drop, -0.95, 0.5, 0.7), place(&drop, 0.88, 0.72, 0.85), place(&drop, -0.55, 1.05, 0.65)],
        _ => vec![],
    }
}

/// Puts a tail into the outline. Does nothing when the tip lies inside the balloon.
fn add_tail(c: Vec<P>, t: &Tail) -> Vec<P> {
    let (tip, width, bend) = (t.tip, t.width, t.bend);
    if contains(&c, tip) || len(tip) < 0.1 {
        return c;
    }
    let mids: Vec<P> = t.mids.iter().copied().filter(|p| !contains(&c, *p)).collect();
    // The tail leaves the balloon towards its first bend.
    let d = norm(*mids.first().unwrap_or(&tip));
    let nrm = [-d[1], d[0]];
    let half = width / 2.0;
    let within = |p: &P| dot(*p, d) > 0.0 && dot(*p, nrm).abs() < half;
    // The outline is turned so that it starts opposite the tail.
    let n = c.len();
    let start = (0..n).min_by(|&i, &j| dot(norm(c[i]), d).total_cmp(&dot(norm(c[j]), d))).unwrap_or(0);
    let rot: Vec<P> = (0..n).map(|i| c[(start + i) % n]).collect();
    // Exact entry points on the outline: where it crosses the sides of the wedge.
    let side = |p: &P| dot(*p, nrm);
    let facing = |i: usize| dot(rot[i], d) > 0.0;
    let mut enter = None;
    let mut leave = None;
    for i in 0..n - 1 {
        let (p, q) = (rot[i], rot[i + 1]);
        if !(facing(i) && facing(i + 1)) {
            continue;
        }
        for lim in [-half, half] {
            let (u, v) = (side(&p) - lim, side(&q) - lim);
            if u * v < 0.0 || (v == 0.0 && u != 0.0) {
                let x = lerp(p, q, u / (u - v));
                if enter.is_none() {
                    enter = Some((i, x));
                }
                leave = Some((i, x));
            }
        }
    }
    let (Some((i0, p0)), Some((i1, p1))) = (enter, leave) else { return c };
    if i0 == i1 && !rot.iter().any(within) && len(sub(p0, p1)) < 0.05 {
        return c;
    }
    let mut out: Vec<P> = rot[..=i0].to_vec();
    out.push(p0);
    if !mids.is_empty() {
        let mut path = vec![lerp(p0, p1, 0.5)];
        path.extend(mids);
        path.push(tip);
        let path = if t.sharp { path } else { spline(&path) };
        let total: f32 = path.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        let sign = side(&p0).signum();
        let (mut one, mut two, mut gone) = (vec![], vec![], 0.0);
        for i in 1..path.len() - 1 {
            let (a, b) = (norm(sub(path[i], path[i - 1])), norm(sub(path[i + 1], path[i])));
            gone += len(sub(path[i], path[i - 1]));
            let u = norm(add(a, b));
            // At a sharp bend the tail keeps the same thickness.
            let r = half * (1.0 - gone / total.max(0.01)) / dot(u, a).max(0.5) * sign;
            let n = [-u[1] * r, u[0] * r];
            // In a tight turn the inner edge would go backwards and make a little loop.
            for (v, q) in [(&mut one, add(path[i], n)), (&mut two, sub(path[i], n))] {
                if v.last().is_none_or(|l: &P| dot(sub(q, *l), u) > 0.0) {
                    v.push(q);
                }
            }
        }
        out.extend(one);
        out.push(tip);
        out.extend(two.into_iter().rev());
        out.push(p1);
        out.extend_from_slice(&rot[i1 + 1..]);
        return out;
    }
    let l = len(tip);
    let shift = mul(nrm, bend * l * 0.35);
    let curve = |a: P, b: P, toward: f32| {
        let m = add(lerp(a, b, toward), shift);
        (1..12).map(move |k| {
            let t = k as f32 / 12.0;
            lerp(lerp(a, m, t), lerp(m, b, t), t)
        })
    };
    out.extend(curve(p0, tip, 0.45));
    out.push(tip);
    out.extend(curve(tip, p1, 0.55));
    out.push(p1);
    out.extend_from_slice(&rot[i1 + 1..]);
    out
}

/// A smooth curve through all points (Catmull-Rom).
pub fn spline(p: &[P]) -> Vec<P> {
    let n = p.len();
    let mut out = vec![];
    for i in 0..n.saturating_sub(1) {
        let (a, b, c, d) = (p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(n - 1)]);
        out.extend((0..10).map(|k| {
            let t = k as f32 / 10.0;
            std::array::from_fn(|j| 0.5 * (2.0 * b[j] + (c[j] - a[j]) * t + (2.0 * a[j] - 5.0 * b[j] + 4.0 * c[j] - d[j]) * t * t + (3.0 * b[j] - a[j] - 3.0 * c[j] + d[j]) * t * t * t))
        }));
    }
    out.extend(p.last());
    out
}

/// Turns a freehand stroke into a closed, smoothed outline in fractions
/// of its size. Also returns the centre and size in mm.
pub fn from_drawing(pts: &[P]) -> Option<(Vec<P>, P, P)> {
    let ring: Vec<P> = pts.iter().chain(pts.first()).copied().collect();
    let total: f32 = ring.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    if total < 20.0 {
        return None;
    }
    // Equal spacing, and then an average with the neighbours removes hand shake.
    let n = 72;
    let mut even = Vec::with_capacity(n);
    let (mut i, mut gone) = (0, 0.0);
    for k in 0..n {
        let want = total * k as f32 / n as f32;
        while i + 2 < ring.len() && gone + len(sub(ring[i + 1], ring[i])) < want {
            gone += len(sub(ring[i + 1], ring[i]));
            i += 1;
        }
        let step = len(sub(ring[i + 1], ring[i])).max(1e-4);
        even.push(lerp(ring[i], ring[i + 1], ((want - gone) / step).clamp(0.0, 1.0)));
    }
    for _ in 0..2 {
        even = (0..n).map(|i| add(mul(even[i], 0.5), mul(add(even[(i + n - 1) % n], even[(i + 1) % n]), 0.25))).collect();
    }
    let r = crate::geom::bbox(&even);
    let (c, size) = (r.center(), [r.w(), r.h()]);
    if size[0] < 6.0 || size[1] < 5.0 || crate::geom::area(&even).abs() < size[0] * size[1] * 0.3 {
        return None;
    }
    Some((even.iter().map(|p| [(p[0] - c[0]) / size[0], (p[1] - c[1]) / size[1]]).collect(), c, size))
}

/// An outline of varying thickness, as under pen pressure: thicker on the sides
/// facing down and right.
pub fn pen_ring(body: &[P], w: f32) -> String {
    let pts = crate::geom::walk(body, 0.7);
    let side = |k: f32| -> Vec<P> { pts.iter().map(|(p, n)| add(*p, mul(*n, k * w * (0.28 + 0.75 * (0.5 + 0.5 * dot(*n, [0.6, 0.8])))))).collect() };
    crate::scene::path_d(&side(1.0)) + &crate::scene::path_d(&side(-0.6))
}

/// Flash strokes: slender diamonds around the edge.
fn flash_lines(b: &BubbleObj, size: P) -> Vec<[P; 4]> {
    let (rx, ry) = (size[0] / 2.0, size[1] / 2.0);
    let round = std::f32::consts::PI * (rx + ry) * FLASH_IN;
    let n = (round / b.flash.gap.max(0.25)).clamp(12.0, 900.0) as u32;
    let long = (1.0 - FLASH_IN) * b.flash.length.clamp(0.05, 1.0);
    (0..n)
        .map(|i| {
            let r = |k: u32| noise(i, b.seed + k);
            let a = (i as f32 + r(1) * 0.7) / n as f32 * TAU;
            let at = |a: f32, k: f32| [a.cos() * rx * k, a.sin() * ry * k];
            let rough = b.flash.rough.clamp(0.0, 1.0);
            let inner = FLASH_IN - 0.02 - 0.09 * rough * r(2);
            let outer = FLASH_IN + long * (1.0 - rough * 0.75 * r(3));
            let half = (0.12 + 0.3 * r(4)) * b.stroke_w.max(0.05) / 0.4 * b.flash.gap.max(0.25) / round * TAU;
            [at(a, inner), at(a - half, FLASH_IN + 0.02), at(a, outer), at(a + half, FLASH_IN + 0.02)]
        })
        .collect()
}

pub struct Outline {
    /// Separate strokes around a flash balloon; the centre itself then has no outline.
    pub lines: Vec<[P; 4]>,
    pub body: Vec<P>,
    /// Circles leading from the cloud to the thinking character: centre and radius.
    pub puffs: Vec<(P, f32)>,
}

pub fn outline(b: &BubbleObj, size: P) -> Outline {
    let mut body = if b.shape == S::Custom && b.custom.len() > 2 {
        b.custom.iter().map(|p| [p[0] * size[0], p[1] * size[1]]).collect()
    } else {
        contour(b.shape, size[0], size[1], b.seed)
    };
    let lines = if b.shape == S::Flash { flash_lines(b, size) } else { vec![] };
    let mut puffs = vec![];
    for t in &b.tails {
        match b.shape {
            S::Caption | S::Flash => {}
            S::Cloud => {
                let edge = body
                    .iter()
                    .copied()
                    .max_by(|p, q| dot(norm(*p), norm(t.tip)).total_cmp(&dot(norm(*q), norm(t.tip))))
                    .unwrap_or([0.0, 0.0]);
                if !contains(&body, t.tip) {
                    for (k, r) in [(0.22, 0.42), (0.6, 0.28), (0.95, 0.17)] {
                        let off = mul(norm([-t.tip[1], t.tip[0]]), t.bend * len(sub(t.tip, edge)) * k * (1.0 - k));
                        puffs.push((add(lerp(edge, t.tip, k), off), t.width * r));
                    }
                }
            }
            _ => {
                // Long straight sides are divided, because the tail looks for room between points.
                let dense = crate::geom::walk(&body, 1.0).into_iter().map(|p| p.0).collect();
                body = add_tail(dense, t)
            }
        }
    }
    Outline { lines, body, puffs }
}

/// Width available for a line of text at the given height of the balloon.
pub fn text_width(shape: S, size: P, y0: f32, y1: f32) -> f32 {
    let (a, b) = (size[0] / 2.0, size[1] / 2.0);
    let y = y0.abs().max(y1.abs());
    match shape {
        S::Rect | S::Caption => {
            let pad = 1.6;
            if y > b - pad * 0.6 { 0.0 } else { (a - pad) * 2.0 }
        }
        _ => {
            let k = match shape {
                S::Oval | S::Whisper => 0.93,
                S::Cloud => 0.84,
                S::Shout => 0.70,
                S::Flash => FLASH_IN - 0.09,
                _ => 0.85,
            };
            let t = y / (b * k);
            if t >= 1.0 { 0.0 } else { 2.0 * a * k * (1.0 - t * t).sqrt() }
        }
    }
}

/// The same for an outline drawn by hand: the text is centred, so the closer
/// of the two edges counts.
fn custom_width(c: &[P], size: P, y0: f32, y1: f32) -> f32 {
    let mut free = f32::MAX;
    for k in 0..=4 {
        let y = lerp([y0, 0.0], [y1, 0.0], k as f32 / 4.0)[0] / size[1];
        if !contains(c, [0.0, y]) {
            return 0.0;
        }
        for i in 0..c.len() {
            let (p, q) = (c[i], c[(i + 1) % c.len()]);
            if (p[1] > y) != (q[1] > y) {
                free = free.min(lerp(p, q, (y - p[1]) / (q[1] - p[1]))[0].abs() * size[0]);
            }
        }
    }
    (free * 2.0 * 0.92 - 1.0).max(0.0)
}

/// Outline in fractions of the size for balloons whose text goes around notches.
fn ring(b: &BubbleObj) -> Option<Vec<P>> {
    match b.shape {
        S::Custom if b.custom.len() > 2 => Some(b.custom.clone()),
        S::Heart | S::Star | S::Slime | S::Ice | S::Fire | S::Robot | S::Ghost | S::Song | S::Sleep | S::Tears | S::Pixel => Some(contour(b.shape, 1.0, 1.0, b.seed)),
        _ => None,
    }
}

fn room(b: &BubbleObj, ring: &Option<Vec<P>>, size: P, y0: f32, y1: f32) -> f32 {
    match ring {
        Some(c) => custom_width(c, size, y0, y1),
        None => text_width(b.shape, size, y0, y1),
    }
}

/// Whether text bent into an arc stays inside.
fn inside(b: &BubbleObj, ring: &Option<Vec<P>>, size: P, l: &Layout) -> bool {
    b.text.arc == 0.0 || l.frame().iter().all(|p| p[0].abs() * 2.0 <= room(b, ring, size, p[1], p[1]) + 0.01)
}

/// Text laid out inside the balloon. Without `auto_size` the type size shrinks
/// until everything fits.
pub fn fit_text(b: &BubbleObj, size: P) -> Option<Layout> {
    let mut pt = b.text.size_pt;
    let ring = ring(b);
    while pt > 2.0 {
        if let Some(l) = text::layout(&b.text, pt, &|y0, y1| room(b, &ring, size, y0, y1)).filter(|l| inside(b, &ring, size, l)) {
            return Some(l);
        }
        pt *= 0.94;
    }
    None
}

/// The smallest neat balloon size that holds the text.
pub fn auto_size(b: &BubbleObj) -> P {
    size_within(b, f32::MAX)
}

/// The size that fits the text, not wider than `most`: a longer text makes the balloon taller.
pub fn size_within(b: &BubbleObj, most: f32) -> P {
    let em = b.text.size_pt * text::PT;
    let chars = b.text.text.chars().count().max(2) as f32;
    let aspect = match b.shape {
        S::Caption => 2.8,
        S::Heart | S::Star => 1.2,
        _ => 1.55,
    };
    // Vertical text and one's own line breaks set the balloon's proportions themselves.
    let own = (b.text.vertical || b.text.text.trim().contains('\n')).then(|| text::layout(&b.text, b.text.size_pt, &|_, _| 1e6)).flatten().filter(|l| l.width() < (em * 24.0).min(most * 0.8));
    let aspect = own.as_ref().map_or(aspect, |l| ((l.width() + em) / (l.height() + em * 0.5)).clamp(0.2, 5.0));
    let ring = ring(b);
    let mut h = if own.is_some() { em * 1.3 } else { (chars * em * em * 0.5 / aspect).sqrt().max(em * 1.3) };
    for _ in 0..110 {
        let s = [(h * aspect).min(most), h];
        let fit = |s: P| text::layout(&b.text, b.text.size_pt, &|y0, y1| room(b, &ring, s, y0, y1)).filter(|l| inside(b, &ring, s, l));
        if let Some(l) = fit(s).filter(|l| own.as_ref().is_none_or(|o| o.lines.len() == l.lines.len())) {
            // One long word pushes the balloon sideways but need not make it taller.
            let mut s = s;
            while s[1] > l.height() * 2.2 && fit([s[0], s[1] * 0.95]).is_some_and(|m| m.lines.len() == l.lines.len()) {
                s[1] *= 0.95;
            }
            // A slightly bigger balloon may save an ugly break, such as one short word in a line.
            let ugly = |l: &text::Layout| {
                let end = l.lines.len();
                l.lines.iter().enumerate().filter(|(i, (t, _))| end > 1 && (t.chars().filter(|c| c.is_alphanumeric()).count() < 5 || (i + 1 < end && t.split_whitespace().last().is_some_and(|w| w.chars().filter(|c| c.is_alphanumeric()).count() == 1)))).count()
            };
            let bad = ugly(&l);
            if bad > 0 && own.is_none() {
                for k in [1.06, 1.12, 1.18, 1.25] {
                    let t = [(s[0] * k * 1.04).min(most), s[1] * k * 0.98];
                    if fit(t).is_some_and(|m| ugly(&m) < bad) {
                        return t;
                    }
                }
            }
            return s;
        }
        h *= 1.05;
    }
    // A single word wider than that wins with the limit.
    if most < f32::MAX { auto_size(b) } else { [h * aspect, h] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Tail;

    #[test]
    fn bubble_keeps_my_line_breaks_and_vertical_one_is_tall() {
        let mut b = BubbleObj::new(S::Oval, "I don’t know\nwhat to do\nwith this dragon");
        let l = fit_text(&b, auto_size(&b)).unwrap();
        assert_eq!(l.lines.len(), 3);
        b.text = crate::model::TextStyle { text: "Restaurants".into(), vertical: true, ..b.text };
        let s = auto_size(&b);
        assert!(s[1] > s[0] * 2.0, "{s:?}");
    }

    #[test]
    fn a_long_caption_in_a_narrow_panel_grows_down() {
        let b = BubbleObj::new(S::Caption, "The next morning everybody in the whole town already knew what had happened to the old router");
        let s = size_within(&b, 40.0);
        assert!(auto_size(&b)[0] > 45.0 && s[0] <= 40.0 && s[1] > auto_size(&b)[1], "{s:?} {:?}", auto_size(&b));
        assert!(fit_text(&b, s).is_some());
    }

    #[test]
    fn tail_reaches_tip_for_every_shape_and_direction() {
        for (shape, _) in S::ALL {
            if !shape.has_tail() || shape == S::Cloud {
                continue;
            }
            for k in 0..16 {
                let a = k as f32 / 16.0 * TAU;
                let tip = [a.cos() * 40.0, a.sin() * 40.0];
                let mut b = BubbleObj::new(shape, "Yes");
                b.tails.push(Tail { tip, width: 5.0, bend: 0.3, ..Tail::default() });
                let base = contour(shape, 40.0, 25.0, b.seed);
                let o = outline(&b, [40.0, 25.0]).body;
                assert!(o.iter().any(|p| len(sub(*p, tip)) < 1e-3), "{shape:?} {k}");
                // The balloon's centre stays in the middle, and the area hardly changes.
                assert!(contains(&o, [0.0, 0.0]));
                let (x, y) = (crate::geom::area(&base).abs(), crate::geom::area(&o).abs());
                assert!(y > x * 0.95 && y < x * 1.35, "{shape:?} {k}: {x} {y}");
            }
        }
    }

    #[test]
    fn slanted_tail_leaves_a_flat_side() {
        for (shape, _) in S::ALL.iter().filter(|s| s.0.has_tail() && s.0 != S::Cloud) {
            for tip in [[16.0, 17.0], [-30.0, 12.0], [25.0, -11.0]] {
                let mut b = BubbleObj::new(*shape, "Yes");
                b.tails.push(Tail { tip, width: 5.0, bend: 0.2, ..Tail::default() });
                assert!(outline(&b, [36.0, 17.0]).body.iter().any(|p| len(sub(*p, tip)) < 1e-3), "{shape:?} {tip:?}");
            }
        }
    }

    #[test]
    fn bent_tail_goes_through_its_points() {
        for sharp in [false, true] {
            let mut b = BubbleObj::new(S::Oval, "Yes");
            let mid = [40.0, 5.0];
            b.tails.push(Tail { tip: [35.0, 40.0], width: 5.0, mids: vec![mid], sharp, ..Tail::default() });
            let o = outline(&b, [40.0, 25.0]).body;
            assert!(o.iter().any(|p| len(sub(*p, b.tails[0].tip)) < 1e-3));
            assert!(contains(&o, mid) && contains(&o, [0.0, 0.0]), "{sharp}");
            // The straight way to the tip is empty, because the tail goes around.
            assert!(!contains(&o, [22.0, 26.0]));
        }
    }

    #[test]
    fn drawn_bubble_holds_its_text() {
        let pts: Vec<P> = (0..200).map(|i| i as f32 / 200.0 * TAU).map(|t| [100.0 + t.cos() * (30.0 + (t * 3.0).sin() * 4.0), 50.0 + t.sin() * 18.0]).collect();
        let (custom, c, size) = from_drawing(&pts).unwrap();
        assert!((c[0] - 100.0).abs() < 4.0 && (c[1] - 50.0).abs() < 2.0 && size[0] > 55.0);
        let mut b = BubbleObj::new(S::Custom, "A hand-drawn balloon holds text too");
        b.custom = custom;
        assert!(fit_text(&b, size).unwrap().size_mm > 1.5);
        assert!(from_drawing(&[[0.0, 0.0], [90.0, 0.0]]).is_none());
    }

    #[test]
    fn one_long_word_gives_a_low_bubble() {
        for shape in [S::Caption, S::Rect, S::Oval] {
            let s = auto_size(&BubbleObj::new(shape, "Incomprehensible"));
            assert!(s[0] > s[1] * 2.0, "{shape:?} {s:?}");
        }
    }

    #[test]
    fn auto_sized_bubble_fits_text_at_full_size() {
        for (shape, _) in S::ALL {
            let b = BubbleObj::new(shape, "You won’t believe what I found in the old mill’s cellar!");
            let l = fit_text(&b, auto_size(&b)).unwrap();
            assert!((l.size_mm - b.text.size_pt * text::PT).abs() < 1e-3);
        }
    }
}
