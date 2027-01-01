//! Drawing by hand: rubbing out parts of lines, even shapes, symmetry, perspective and pouring colour.
use crate::geom::{add, bbox, contains, cross, dist_to_segment, dot, len, lerp, mul, norm, sub};
use crate::model::*;
use std::f32::consts::{PI, TAU};

// ------------------------------------------------------------------ rubbing out

/// What is left of a line and which of its ends are cuts.
pub type Piece = (Vec<P>, [bool; 2]);

/// The line without the given stretches. Places are the number of a point and a fraction of the way to the next.
fn without(v: &[P], cuts: &[(f32, f32)]) -> Vec<Piece> {
    let end = (v.len() - 1) as f32;
    let at = |t: f32| {
        let i = (t as usize).min(v.len() - 2);
        lerp(v[i], v[i + 1], t - i as f32)
    };
    let mut out: Vec<(Piece, f32, f32)> = vec![];
    let mut from = 0.0;
    for &(a, b) in cuts.iter().chain([(end + 1.0, end + 1.0)].iter()) {
        let to = a.min(end);
        if to > from {
            let mut p = vec![at(from)];
            p.extend((from.floor() as usize + 1..to.ceil() as usize).map(|i| v[i]));
            p.push(at(to));
            out.push(((p, [from > 0.0, to < end]), from, to));
        }
        from = from.max(b);
    }
    // A closed line that was cut is one line from cut to cut.
    if v.len() > 3
        && v[0] == v[v.len() - 1]
        && out.len() > 1
        && out[0].1 == 0.0
        && out[out.len() - 1].2 == end
    {
        let (first, _, _) = out.remove(0);
        let (last, _, _) = out.last_mut().unwrap();
        last.0.extend(&first.0[1..]);
        last.1[1] = first.1[1];
    }
    out.into_iter()
        .map(|x| x.0)
        .filter(|p| p.0.windows(2).map(|w| len(sub(w[1], w[0]))).sum::<f32>() > 0.3)
        .collect()
}

/// Rubs out the part of a line within `r` of a point. None when the rubber does not touch it.
pub fn rub(v: &[P], at: P, r: f32) -> Option<Vec<Piece>> {
    if v.len() < 2 {
        return v.first().filter(|p| len(sub(**p, at)) < r).map(|_| vec![]);
    }
    let mut cuts: Vec<(f32, f32)> = vec![];
    for i in 0..v.len() - 1 {
        let (d, f) = (sub(v[i + 1], v[i]), sub(v[i], at));
        let (a, b, c) = (dot(d, d).max(1e-12), dot(f, d), dot(f, f) - r * r);
        let q = b * b - a * c;
        if q <= 0.0 {
            continue;
        }
        let (t0, t1) = (
            ((-b - q.sqrt()) / a).max(0.0),
            ((-b + q.sqrt()) / a).min(1.0),
        );
        if t0 < t1 {
            let (t0, t1) = (i as f32 + t0, i as f32 + t1);
            match cuts.last_mut() {
                Some(l) if l.1 >= t0 - 1e-3 => l.1 = t1,
                _ => cuts.push((t0, t1)),
            }
        }
    }
    (!cuts.is_empty()).then(|| without(v, &cuts))
}

/// Places on line `a` where line `b` crosses it. With `own` it is the same line.
fn crossings(a: &[P], b: &[P], own: bool, out: &mut Vec<f32>) {
    if a.len() < 2 || b.len() < 2 || !bbox(a).grow(0.1).intersects(&bbox(b).grow(0.1)) {
        return;
    }
    for i in 0..a.len() - 1 {
        let d = sub(a[i + 1], a[i]);
        for j in 0..b.len() - 1 {
            if own && i.abs_diff(j) < 2 || own && i.min(j) == 0 && i.max(j) == a.len() - 2 {
                continue;
            }
            let (e, f) = (sub(b[j + 1], b[j]), sub(b[j], a[i]));
            let k = cross(d, e);
            if k.abs() < 1e-9 {
                continue;
            }
            let (t, u) = (cross(f, e) / k, cross(f, d) / k);
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                out.push(i as f32 + t);
            }
        }
    }
}

/// Rubs out a line from one crossing with other lines to the next. None when the rubber does not touch it.
pub fn rub_between(v: &[P], others: &[Vec<P>], at: P, r: f32) -> Option<Vec<Piece>> {
    if v.len() < 2 {
        return rub(v, at, r);
    }
    let far = |i: usize| dist_to_segment(at, v[i], v[i + 1]);
    let i = (0..v.len() - 1).min_by(|&i, &j| far(i).total_cmp(&far(j)))?;
    if far(i) > r {
        return None;
    }
    let d = sub(v[i + 1], v[i]);
    let u = i as f32 + (dot(sub(at, v[i]), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
    let mut all = vec![];
    others.iter().for_each(|o| crossings(v, o, false, &mut all));
    crossings(v, v, true, &mut all);
    let end = (v.len() - 1) as f32;
    let lo = all
        .iter()
        .copied()
        .filter(|t| *t < u - 1e-3)
        .fold(-1.0, f32::max);
    let hi = all
        .iter()
        .copied()
        .filter(|t| *t > u + 1e-3)
        .fold(end + 1.0, f32::min);
    let cuts = if v[0] == v[v.len() - 1] && !all.is_empty() && (lo < 0.0 || hi > end) {
        // Around the place where a closed line starts.
        let (first, last) = all
            .iter()
            .fold((end, 0.0f32), |m, t| (m.0.min(*t), m.1.max(*t)));
        vec![(-1.0, first), (last, end + 1.0)]
    } else {
        vec![(lo, hi)]
    };
    Some(without(v, &cuts))
}

// ------------------------------------------------------------------ even shapes

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Line,
    Box,
    Oval,
    Triangle,
}

fn oval(c: P, rx: f32, ry: f32, turn: f32) -> Vec<P> {
    let (s, k) = turn.sin_cos();
    let mut v: Vec<P> = (0..56)
        .map(|i| {
            let (y, x) = (i as f32 / 56.0 * TAU).sin_cos();
            [
                c[0] + x * rx * k - y * ry * s,
                c[1] + x * rx * s + y * ry * k,
            ]
        })
        .collect();
    v.push(v[0]);
    v
}

/// The direction snapped to steps of 15 degrees.
pub fn even_angle(a: P, b: P) -> P {
    let d = sub(b, a);
    let step = PI / 12.0;
    let (s, c) = ((d[1].atan2(d[0]) / step).round() * step).sin_cos();
    add(a, mul([c, s], dot(d, [c, s])))
}

/// A shape stretched from one corner to another, with equal sides when `even`. Points and whether it has corners.
pub fn form(kind: Form, a: P, b: P, even: bool) -> (Vec<P>, bool) {
    let mut d = sub(b, a);
    if even && kind != Form::Line {
        let m = d[0].abs().max(d[1].abs());
        d = [m.copysign(d[0]), m.copysign(d[1])];
    }
    let b = if kind == Form::Line {
        if even { even_angle(a, b) } else { b }
    } else {
        add(a, d)
    };
    match kind {
        Form::Line => (vec![a, b], true),
        Form::Box => (vec![a, [b[0], a[1]], b, [a[0], b[1]], a], true),
        Form::Oval => (
            oval(lerp(a, b, 0.5), (d[0] / 2.0).abs(), (d[1] / 2.0).abs(), 0.0),
            false,
        ),
        Form::Triangle => {
            let top = [(a[0] + b[0]) / 2.0, a[1]];
            (vec![top, b, [a[0], b[1]], top], true)
        }
    }
}

/// Points at equal distances along a line.
pub fn even(v: &[P], step: f32) -> Vec<P> {
    let Some(&first) = v.first() else {
        return vec![];
    };
    let total: f32 = v.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    if !total.is_finite() {
        return vec![first];
    }
    let n = (total / step.max(1e-3)).round().clamp(1.0, 4000.0);
    let step = total / n;
    let (mut out, mut left) = (vec![first], step);
    for w in v.windows(2) {
        let l = len(sub(w[1], w[0]));
        let mut at = left;
        while at <= l && l > 0.0 {
            out.push(lerp(w[0], w[1], at / l));
            at += step;
        }
        left = at - l;
    }
    let last = v[v.len() - 1];
    if len(sub(out[out.len() - 1], last)) > step * 0.5 {
        out.push(last);
    } else if out.len() > 1 {
        *out.last_mut().unwrap() = last;
    }
    out
}

/// Moves the thickness from the points of a line to other points of the same way.
pub fn carry(old: &[P], k: &[f32], new: &[P]) -> Vec<f32> {
    if k.is_empty() || old.len() < 2 || k.len() != old.len() {
        return vec![];
    }
    let far = |v: &[P]| {
        let mut at = 0.0;
        let mut d = vec![0.0];
        d.extend(v.windows(2).map(|w| {
            at += len(sub(w[1], w[0]));
            at
        }));
        let all = at.max(1e-6);
        d.iter().map(|x| x / all).collect::<Vec<f32>>()
    };
    let (a, b) = (far(old), far(new));
    let mut i = 0;
    b.iter()
        .map(|x| {
            while i + 2 < a.len() && a[i + 1] < *x {
                i += 1;
            }
            let t = ((x - a[i]) / (a[i + 1] - a[i]).max(1e-6)).clamp(0.0, 1.0);
            k[i] + (k[i + 1] - k[i]) * t
        })
        .collect()
}

/// The thickness of a line at the place nearest to a point.
pub fn wide_at(line: &[P], k: &[f32], p: P) -> f32 {
    let mut best = (f32::MAX, k.first().copied().unwrap_or(1.0));
    for (w, k) in line.windows(2).zip(k.windows(2)) {
        let d = sub(w[1], w[0]);
        let t = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
        let far = len(sub(p, lerp(w[0], w[1], t)));
        if far < best.0 {
            best = (far, k[0] + (k[1] - k[0]) * t);
        }
    }
    best.1
}

/// Which of the points (x + 0.5, y + 0.5) of a grid lie inside an outline.
pub fn filled(v: &[P], w: usize, h: usize) -> Vec<bool> {
    let mut out = vec![false; w * h];
    let mut cuts: Vec<f32> = vec![];
    for (y, row) in out.chunks_mut(w.max(1)).enumerate() {
        let at = y as f32 + 0.5;
        cuts.clear();
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            if (a[1] > at) != (b[1] > at) {
                cuts.push(a[0] + (at - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        cuts.sort_by(f32::total_cmp);
        for c in cuts.as_chunks::<2>().0 {
            let px = |x: f32| ((x - 0.5).ceil().max(0.0) as usize).min(w);
            let (a, b) = (px(c[0]), px(c[1]));
            row[a..b.max(a)].fill(true);
        }
    }
    out
}

/// The even shape that a wobbly line was meant to be: a straight line, an oval, a box or a triangle.
pub fn tidy(drawn: &[P]) -> Option<(Vec<P>, bool)> {
    let (&a, &z) = (drawn.first()?, drawn.last()?);
    let long: f32 = drawn.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    if long < 3.0 {
        return None;
    }
    let gap = len(sub(a, z));
    let off = drawn
        .iter()
        .map(|p| dist_to_segment(*p, a, z))
        .fold(0.0, f32::max);
    if gap > long * 0.8 && off < gap * 0.09 {
        return Some((vec![a, crate::geom::straighten(a, z, 5.0)], true));
    }
    if gap > long * 0.17 {
        return None;
    }
    let v = even(drawn, long / 96.0);
    let n = v.len() as f32;
    let c = mul(v.iter().fold([0.0; 2], |s, p| add(s, *p)), 1.0 / n);
    let size = bbox(&v);
    let big = size.w().hypot(size.h());
    // The direction in which the shape is the longest.
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in &v {
        let d = sub(*p, c);
        (xx, xy, yy) = (xx + d[0] * d[0], xy + d[0] * d[1], yy + d[1] * d[1]);
    }
    let turn = 0.5 * (2.0 * xy).atan2(xx - yy);
    let frame = |turn: f32| {
        let (s, k) = turn.sin_cos();
        let b = bbox(
            &v.iter()
                .map(|p| [p[0] * k + p[1] * s, p[1] * k - p[0] * s])
                .collect::<Vec<_>>(),
        );
        let m = b.center();
        (
            [m[0] * k - m[1] * s, m[0] * s + m[1] * k],
            b.w() / 2.0,
            b.h() / 2.0,
        )
    };
    let upright = |t: f32, by: f32| {
        let q = (t / (PI / 2.0)).round() * PI / 2.0;
        if (t - q).abs() < by { q } else { t }
    };
    let (mut mid, mut rx, mut ry) = frame(turn);
    let mut lean = turn;
    if (rx - ry).abs() < rx.max(ry) * 0.2 {
        (mid, rx, ry) = frame(0.0);
        (rx, ry, lean) = ((rx + ry) / 2.0, (rx + ry) / 2.0, 0.0);
    } else if upright(turn, 0.25) != turn {
        lean = 0.0;
        (mid, rx, ry) = frame(0.0);
    }
    let ring = oval(mid, rx, ry, lean);
    let miss = |ring: &[P]| {
        v.iter()
            .map(|p| {
                ring.windows(2)
                    .map(|w| dist_to_segment(*p, w[0], w[1]))
                    .fold(f32::MAX, f32::min)
            })
            .sum::<f32>()
            / n
            / big
    };
    // Corners: the farthest points, without those that lie on a straight side.
    let far =
        (0..v.len()).max_by(|&i, &j| len(sub(v[i], v[0])).total_cmp(&len(sub(v[j], v[0]))))?;
    let mut q = crate::fit::thin(&v[..=far], big * 0.075);
    q.pop();
    q.extend(crate::fit::thin(&v[far..], big * 0.075));
    q.pop();
    while q.len() > 3 {
        let m = q.len();
        let flat = |i: usize| dist_to_segment(q[i], q[(i + m - 1) % m], q[(i + 1) % m]);
        let i = (0..m).min_by(|&i, &j| flat(i).total_cmp(&flat(j)))?;
        if flat(i) > big * 0.09 {
            break;
        }
        q.remove(i);
    }
    let mut best = (miss(&ring), ring, false);
    if matches!(q.len(), 3 | 4) {
        let m = q.len();
        let side = |i: usize| sub(q[(i + 1) % m], q[i]);
        let right =
            m == 4 && (0..4).all(|i| dot(norm(side(i)), norm(side((i + 1) % 4))).abs() < 0.3);
        let mut ring = q.clone();
        if right {
            let i = (0..4).max_by(|&i, &j| len(side(i)).total_cmp(&len(side(j))))?;
            let t = upright(side(i)[1].atan2(side(i)[0]), 0.15);
            let (c, rx, ry) = frame(t);
            let (s, k) = t.sin_cos();
            ring = [[-rx, -ry], [rx, -ry], [rx, ry], [-rx, ry]]
                .iter()
                .map(|p| [c[0] + p[0] * k - p[1] * s, c[1] + p[0] * s + p[1] * k])
                .collect();
        }
        ring.push(ring[0]);
        let e = miss(&ring);
        if e < best.0 {
            best = (e, ring, true);
        }
    }
    (best.0 < 0.06).then_some((best.1, best.2))
}

// -------------------------------------------------------- symmetry, perspective

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    None,
    /// The left and the right side.
    Sides,
    /// The top and the bottom.
    Up,
    Both,
    /// Around a point, like a snowflake.
    Round,
    /// Around a point, and every arm has two alike halves.
    Snow,
}

impl Mirror {
    pub const ALL: [(Mirror, &'static str); 6] = [
        (Mirror::None, "None"),
        (Mirror::Sides, "Left and right"),
        (Mirror::Up, "Top and bottom"),
        (Mirror::Both, "Four sides"),
        (Mirror::Round, "Around"),
        (Mirror::Snow, "Snowflake"),
    ];

    /// The line and all its reflections; the line itself comes first. `turn` leans the axis, in degrees.
    pub fn images(self, c: P, turn: f32, times: usize, v: &[P]) -> Vec<Vec<P>> {
        let times = times.clamp(2, 24);
        let around = |i: usize| i as f32 / times as f32 * TAU;
        // How the line is reflected, when it is, and then how far it goes around.
        let ways: Vec<([f32; 2], f32)> = match self {
            Mirror::None => vec![],
            Mirror::Sides => vec![([-1.0, 1.0], 0.0)],
            Mirror::Up => vec![([1.0, -1.0], 0.0)],
            Mirror::Both => vec![([-1.0, 1.0], 0.0), ([1.0, -1.0], 0.0), ([-1.0, -1.0], 0.0)],
            Mirror::Round => (1..times).map(|i| ([1.0, 1.0], around(i))).collect(),
            Mirror::Snow => (1..times * 2)
                .map(|i| ([if i % 2 == 1 { -1.0 } else { 1.0 }, 1.0], around(i / 2)))
                .collect(),
        };
        let rot = |d: P, a: f32| {
            let (s, k) = a.sin_cos();
            [d[0] * k - d[1] * s, d[0] * s + d[1] * k]
        };
        let lean = turn.to_radians();
        let copy = |(f, a): ([f32; 2], f32)| {
            v.iter()
                .map(|p| {
                    let d = rot(sub(*p, c), -lean);
                    add(c, rot([d[0] * f[0], d[1] * f[1]], a + lean))
                })
                .collect()
        };
        std::iter::once(v.to_vec())
            .chain(ways.into_iter().map(copy))
            .collect()
    }

    /// The directions of the lines shown on the page, as parts of a full turn from the right.
    pub fn axes(self, turn: f32, times: usize) -> Vec<f32> {
        let star = |n: usize| (0..n).map(|i| i as f32 / n as f32 - 0.25).collect();
        let v: Vec<f32> = match self {
            Mirror::None => vec![],
            Mirror::Sides => vec![-0.25, 0.25],
            Mirror::Up => vec![0.0, 0.5],
            Mirror::Both => star(4),
            Mirror::Round => return star(times),
            Mirror::Snow => star(times * 2),
        };
        v.into_iter().map(|w| w + turn / 360.0).collect()
    }

    /// Whether the angle of the axis changes anything.
    pub fn leans(self) -> bool {
        !matches!(self, Mirror::None | Mirror::Round)
    }
}

/// The end of a line that keeps to the perspective: towards the vanishing point, upright or level.
pub fn in_perspective(from: P, to: P, vanish: P) -> P {
    let d = sub(to, from);
    let deep = sub(vanish, from);
    let ways = [
        [1.0, 0.0],
        [0.0, 1.0],
        if len(deep) > 0.5 {
            norm(deep)
        } else {
            [1.0, 0.0]
        },
    ];
    let w = ways
        .into_iter()
        .max_by(|a, b| dot(d, *a).abs().total_cmp(&dot(d, *b).abs()))
        .unwrap_or([1.0, 0.0]);
    add(from, mul(w, dot(d, w)))
}

// --------------------------------------------------------------- pouring colour

/// A picture of the place where colour is poured, three bytes and one spare for each pixel.
pub struct Sheet<'a> {
    pub w: usize,
    pub h: usize,
    pub px: &'a [[u8; 4]],
    /// Pixels that can be painted at all.
    pub open: &'a [bool],
}

/// Everything within one step of `on`; with `all` also across corners.
fn wider(
    on: &mut [bool],
    edge: &mut Vec<usize>,
    w: usize,
    h: usize,
    all: bool,
    free: &dyn Fn(usize) -> bool,
) {
    let mut next = vec![];
    for &i in edge.iter() {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ]
        .into_iter()
        .take(if all { 8 } else { 4 })
        {
            let (x, y) = (x + dx, y + dy);
            if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
                continue;
            }
            let j = y as usize * w + x as usize;
            if !on[j] && free(j) {
                on[j] = true;
                next.push(j);
            }
        }
    }
    *edge = next;
}

/// The area of one colour around a pixel. Breaks in the lines up to `gap` pixels wide do not let the colour out,
/// and in the end it goes `under` pixels below the lines.
pub fn pour(s: &Sheet, seed: usize, gap: f32, under: usize) -> Vec<bool> {
    let (w, h, n) = (s.w, s.h, s.w * s.h);
    let c = s.px[seed];
    let near = |i: usize| s.open[i] && (0..3).all(|k| s.px[i][k].abs_diff(c[k]) < 40);
    let clear: Vec<bool> = (0..n).map(near).collect();
    let flood = |free: &dyn Fn(usize) -> bool| {
        let mut on = vec![false; n];
        let mut edge = vec![seed];
        on[seed] = true;
        while !edge.is_empty() {
            wider(&mut on, &mut edge, w, h, false, free);
        }
        on
    };
    let mut on = flood(&|i| clear[i]);
    if gap >= 1.0 {
        // The distance to the nearest line, in thirds of a pixel.
        let mut far: Vec<u32> = clear.iter().map(|c| if *c { 1 << 20 } else { 0 }).collect();
        for back in [false, true] {
            for k in 0..n {
                let i = if back { n - 1 - k } else { k };
                let (x, y) = (i % w, i / w);
                let mut d = far[i];
                let (left, right) = if back {
                    (x + 1 < w, x > 0)
                } else {
                    (x > 0, x + 1 < w)
                };
                let step = |a: usize, b: usize| if back { a + b } else { a - b };
                if left {
                    d = d.min(far[step(i, 1)] + 3);
                }
                if if back { y + 1 < h } else { y > 0 } {
                    d = d.min(far[step(i, w)] + 3);
                    if left {
                        d = d.min(far[step(i, w + 1)] + 4);
                    }
                    if right {
                        d = d.min(far[step(i, w - 1)] + 4);
                    }
                }
                far[i] = d;
            }
        }
        // In a place narrower than the break there is nothing to close.
        let half = (gap / 2.0).min(far[seed] as f32 / 3.0 - 1.0);
        if half >= 0.5 {
            let mut tight = flood(&|i| far[i] as f32 > half * 3.0);
            let count = |v: &[bool]| v.iter().filter(|x| **x).count();
            // Back to the lines. The room behind a break grows too, so both meet in the break.
            let mut other: Vec<bool> = (0..n)
                .map(|i| far[i] as f32 > half * 3.0 && !tight[i])
                .collect();
            let list = |v: &[bool]| (0..n).filter(|i| v[*i]).collect::<Vec<usize>>();
            let (mut edge, mut outer) = (list(&tight), list(&other));
            for k in 0..(half * 1.25).ceil() as usize + 1 {
                wider(&mut tight, &mut edge, w, h, k % 2 == 1, &|i| {
                    clear[i] && !other[i]
                });
                wider(&mut other, &mut outer, w, h, k % 2 == 1, &|i| {
                    clear[i] && !tight[i]
                });
            }
            if count(&tight) as f32 * 1.12 < count(&on) as f32 {
                on = tight;
            }
        }
    }
    let mut edge: Vec<usize> = (0..n).filter(|i| on[*i]).collect();
    for k in 0..under {
        wider(&mut on, &mut edge, w, h, k % 2 == 0, &|_| true);
    }
    on
}

/// Outlines of the marked pixels, in pixels, smoothed a little. Specks and pinholes smaller than `least` are left out.
pub fn rings(on: &[bool], w: usize, h: usize, least: f32) -> Vec<Vec<P>> {
    let is = |x: isize, y: isize| {
        x >= 0 && y >= 0 && x < w as isize && y < h as isize && on[y as usize * w + x as usize]
    };
    let ways: [(isize, isize); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    // Whether an edge leaves the corner in a direction with a marked pixel on its right.
    let edge = |x: isize, y: isize, d: usize| match d {
        0 => is(x, y) && !is(x, y - 1),
        1 => is(x - 1, y) && !is(x, y),
        2 => is(x - 1, y - 1) && !is(x - 1, y),
        _ => is(x, y - 1) && !is(x - 1, y - 1),
    };
    let mut seen = vec![false; (w + 1) * (h + 1)];
    let mut out = vec![];
    for y in 0..=h as isize {
        for x in 0..=w as isize {
            if !edge(x, y, 0) || seen[y as usize * (w + 1) + x as usize] {
                continue;
            }
            let (mut p, mut d) = ((x, y), 0);
            let mut ring: Vec<P> = vec![];
            loop {
                if d == 0 {
                    seen[p.1 as usize * (w + 1) + p.0 as usize] = true;
                }
                // Middles of the edges cut off the corners of the pixels.
                ring.push([
                    p.0 as f32 + ways[d].0 as f32 / 2.0,
                    p.1 as f32 + ways[d].1 as f32 / 2.0,
                ]);
                p = (p.0 + ways[d].0, p.1 + ways[d].1);
                // Where two pixels touch by a corner the outline keeps to its own one.
                d = [(d + 1) % 4, d, (d + 3) % 4]
                    .into_iter()
                    .find(|d| edge(p.0, p.1, *d))
                    .unwrap_or(d);
                if (p, d) == ((x, y), 0) || ring.len() > 4 * w * h {
                    break;
                }
            }
            if crate::geom::area(&ring).abs() < least || ring.len() < 4 {
                continue;
            }
            let far = (0..ring.len())
                .max_by(|&i, &j| len(sub(ring[i], ring[0])).total_cmp(&len(sub(ring[j], ring[0]))))
                .unwrap_or(0);
            let mut v = crate::fit::thin(&ring[..=far], 0.6);
            v.pop();
            ring.push(ring[0]);
            v.extend(crate::fit::thin(&ring[far..], 0.6));
            v.pop();
            if v.len() > 2 {
                out.push(v);
            }
        }
    }
    out
}

/// Whether a point lies in an area with holes.
pub fn within(rings: &[Vec<P>], p: P) -> bool {
    rings
        .iter()
        .filter(|r| r.len() > 2 && contains(r, p))
        .count()
        % 2
        == 1
}

impl Object {
    /// The stored points of a drawn line on the page.
    pub fn raw_points(&self) -> Vec<P> {
        let Kind::Stroke(s) = &self.kind else {
            return vec![];
        };
        self.on_page(&s.pts)
    }

    /// The way of a drawn line on the page, also when it has only a few points.
    pub fn line_points(&self) -> Vec<P> {
        let v = self.raw_points();
        let Kind::Stroke(s) = &self.kind else {
            return v;
        };
        // A quick stroke has few points too, and it is drawn bent between them.
        let long: f32 = v.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        let sparse = !s.sharp && v.len() > 2 && long > 1.5 * v.len() as f32;
        if s.knots || sparse {
            crate::scene::smooth(&v)
        } else {
            v
        }
    }

    /// The outlines of a poured colour on the page.
    pub fn poured(&self) -> Vec<Vec<P>> {
        let Kind::Stroke(s) = &self.kind else {
            return vec![];
        };
        s.area.iter().map(|r| self.on_page(r)).collect()
    }

    fn on_page(&self, v: &[P]) -> Vec<P> {
        let x = if self.mirrored() { -1.0 } else { 1.0 };
        v.iter()
            .map(|p| self.to_page([p[0] * self.size[0] * x, p[1] * self.size[1]]))
            .collect()
    }

    /// A drawn line or a poured colour from points of the page. It takes the look from `s`.
    pub fn drawn(name: &str, s: StrokeObj, pts: &[P], area: &[Vec<P>]) -> Object {
        let mut o = Object::new(name, [0.0; 2], [1.0; 2], Kind::Stroke(s));
        o.redraw(pts, area);
        o
    }

    /// Gives a drawn line other points of the page.
    pub fn redraw(&mut self, pts: &[P], area: &[Vec<P>]) {
        if self.row().is_some() && !pts.is_empty() {
            // Things stay turned and mirrored as they were: that changes the way they look.
            let x = if self.mirrored() { -1.0 } else { 1.0 };
            let size = self.size;
            let v = pts
                .iter()
                .map(|p| self.to_local(*p))
                .map(|p| [p[0] * x / size[0], p[1] / size[1]])
                .collect();
            if let Kind::Stroke(s) = &mut self.kind {
                s.pts = v;
            }
            return self.fit_row();
        }
        let b = if area.is_empty() {
            bbox(pts)
        } else {
            bbox(&area.concat())
        };
        let (c, size) = (b.center(), [b.w().max(0.2), b.h().max(0.2)]);
        let rel = |v: &[P]| {
            v.iter()
                .map(|p| [(p[0] - c[0]) / size[0], (p[1] - c[1]) / size[1]])
                .collect::<Vec<P>>()
        };
        (self.pos, self.size, self.rot, self.flip) = (c, size, 0.0, false);
        if let Kind::Stroke(s) = &mut self.kind {
            (s.pts, s.area) = (rel(pts), area.iter().map(|r| rel(r)).collect());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wobbly(ring: &[P], by: f32) -> Vec<P> {
        let v = even(ring, 1.5);
        v.iter()
            .enumerate()
            .map(|(i, p)| {
                add(
                    *p,
                    [(i as f32 * 0.9).sin() * by, (i as f32 * 0.7).cos() * by],
                )
            })
            .collect()
    }

    #[test]
    fn the_rubber_takes_only_what_it_touches() {
        let line = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]];
        let v = rub(&line, [10.0, 0.5], 2.0).unwrap();
        assert_eq!((v.len(), v[0].1, v[1].1), (2, [false, true], [true, false]));
        assert!(
            (v[0].0.last().unwrap()[0] - 8.06).abs() < 0.02 && (v[1].0[0][0] - 11.94).abs() < 0.02
        );
        assert!(rub(&line, [10.0, 3.0], 2.0).is_none());
        assert_eq!(rub(&line, [0.0, 0.0], 3.0).unwrap().len(), 1);
        assert!(rub(&[[5.0, 5.0]], [5.0, 5.0], 1.0).unwrap().is_empty());
        // A cut circle is one open line.
        let ring = oval([0.0; 2], 10.0, 10.0, 0.0);
        let v = rub(&ring, [0.0, 10.0], 3.0).unwrap();
        assert_eq!((v.len(), v[0].1), (1, [true, true]));
    }

    #[test]
    fn the_rubber_can_stop_at_crossings() {
        let line = vec![[0.0, 0.0], [30.0, 0.0]];
        let posts = vec![
            vec![[10.0, -5.0], [10.0, 5.0]],
            vec![[20.0, -5.0], [20.0, 5.0]],
        ];
        let v = rub_between(&line, &posts, [15.0, 0.2], 1.0).unwrap();
        assert_eq!(v.len(), 2);
        assert!((v[0].0[1][0] - 10.0).abs() < 0.01 && (v[1].0[0][0] - 20.0).abs() < 0.01);
        let v = rub_between(&line, &posts, [28.0, 0.0], 1.0).unwrap();
        assert!(v.len() == 1 && (v[0].0[1][0] - 20.0).abs() < 0.01);
        assert!(
            rub_between(&line, &[], [15.0, 0.0], 1.0)
                .unwrap()
                .is_empty()
        );
        assert!(rub_between(&line, &posts, [15.0, 4.0], 1.0).is_none());
        // On a circle crossed twice only one arc goes, also the one where the circle starts.
        let ring = oval([0.0; 2], 10.0, 10.0, 0.0);
        let cut = vec![vec![[5.0, -20.0], [5.0, 20.0]]];
        for (at, left) in [([10.0, 0.0], true), ([-10.0, 0.0], false)] {
            let v = rub_between(&ring, &cut, at, 1.0).unwrap();
            assert_eq!(v.len(), 1);
            assert!(
                v[0].0
                    .iter()
                    .all(|p| if left { p[0] < 5.1 } else { p[0] > 4.9 }),
                "{at:?}"
            );
        }
    }

    #[test]
    fn wobbly_shapes_become_even() {
        let kind = |v: &[P]| tidy(v).map(|(v, corners)| (v.len(), corners));
        assert_eq!(
            kind(&wobbly(&[[0.0, 0.0], [40.0, 1.0]], 0.4)),
            Some((2, true))
        );
        assert_eq!(
            tidy(&wobbly(&[[0.0, 0.0], [40.0, 1.0]], 0.0)).unwrap().0[1][1],
            0.0
        );
        for (rx, ry, t) in [(15.0, 15.0, 0.0), (20.0, 10.0, 0.0), (20.0, 9.0, 0.6)] {
            let (v, corners) = tidy(&wobbly(&oval([50.0, 50.0], rx, ry, t), 0.5)).unwrap();
            assert!(!corners && v.len() > 40, "{rx} {ry} {t}");
            let b = bbox(&v);
            assert!((b.center()[0] - 50.0).abs() < 1.0 && (b.center()[1] - 50.0).abs() < 1.0);
        }
        let square = form(Form::Box, [0.0, 0.0], [30.0, 20.0], false).0;
        let (v, corners) = tidy(&wobbly(&square, 0.5)).unwrap();
        assert!(corners && v.len() == 5 && v[0][1] == v[1][1], "{v:?}");
        // It works from any point on the outline.
        let mut late = square[1..4].to_vec();
        late.insert(0, [15.0, 0.0]);
        late.extend([[0.0, 0.0], [15.0, 0.0]]);
        assert_eq!(kind(&wobbly(&late, 0.4)), Some((5, true)));
        assert_eq!(
            kind(&wobbly(
                &form(Form::Triangle, [0.0, 0.0], [30.0, 26.0], false).0,
                0.4
            )),
            Some((4, true))
        );
        // A curve and a scribble stay as they are.
        assert_eq!(kind(&[[0.0, 0.0], [10.0, 12.0], [20.0, 0.0]]), None);
        assert_eq!(
            kind(&[
                [0.0, 0.0],
                [30.0, 5.0],
                [0.0, 10.0],
                [30.0, 15.0],
                [0.0, 20.0],
                [2.0, 2.0]
            ]),
            None
        );
    }

    #[test]
    fn reflections_and_perspective() {
        let v = [[2.0, 3.0], [4.0, 5.0]];
        assert_eq!(
            Mirror::Sides.images([10.0, 0.0], 0.0, 0, &v)[1],
            vec![[18.0, 3.0], [16.0, 5.0]]
        );
        assert_eq!(Mirror::Both.images([0.0; 2], 0.0, 0, &v).len(), 4);
        // An axis leaning by 45 degrees swaps the two directions, one lying flat works like top and bottom.
        let near = |a: &[P], b: &[P]| {
            a.len() == b.len() && a.iter().zip(b).all(|(p, q)| len(sub(*p, *q)) < 0.001)
        };
        assert!(near(
            &Mirror::Sides.images([0.0; 2], 45.0, 0, &[[3.0, 0.0]])[1],
            &[[0.0, -3.0]]
        ));
        assert!(near(
            &Mirror::Sides.images([1.0, 2.0], 90.0, 0, &v)[1],
            &Mirror::Up.images([1.0, 2.0], 0.0, 0, &v)[1]
        ));
        // In a snowflake a line has a partner on the other side of every axis.
        let all = Mirror::Snow.images([5.0, 5.0], 20.0, 6, &[[9.0, 4.0]]);
        assert_eq!(all.len(), 12);
        for w in Mirror::Snow.axes(20.0, 6) {
            let (s, k) = (w * TAU).sin_cos();
            assert!(all.iter().all(|a| {
                let d = sub(a[0], [5.0, 5.0]);
                let along = d[0] * k + d[1] * s;
                let q = [5.0 + 2.0 * along * k - d[0], 5.0 + 2.0 * along * s - d[1]];
                all.iter().any(|b| len(sub(b[0], q)) < 0.001)
            }));
        }
        let r = Mirror::Round.images([0.0; 2], 0.0, 6, &v);
        assert!(
            r.len() == 6 && r.iter().all(|x| (len(x[0]) - len(v[0])).abs() < 1e-3) && r[0] == v
        );
        let q = in_perspective([0.0, 0.0], [20.0, 9.0], [100.0, 50.0]);
        assert!((q[1] / q[0] - 0.5).abs() < 1e-3);
        assert_eq!(
            in_perspective([0.0, 0.0], [20.0, 1.0], [100.0, 50.0])[1],
            0.0
        );
        assert_eq!(
            in_perspective([0.0, 0.0], [1.0, 20.0], [100.0, 50.0])[0],
            0.0
        );
        assert!(
            in_perspective([5.0, 5.0], [9.0, 9.0], [5.0, 5.0])
                .iter()
                .all(|v| v.is_finite())
        );
    }

    /// A black box on white with a break `hole` pixels wide in its right side.
    fn boxed(hole: usize) -> (Vec<[u8; 4]>, usize, usize) {
        let (w, h) = (120, 100);
        let mut px = vec![[255; 4]; w * h];
        for y in 20..80 {
            for x in 20..90 {
                let line = !(23..87).contains(&x) || !(23..77).contains(&y);
                let gap = x >= 87 && (50..50 + hole).contains(&y);
                if line && !gap {
                    px[y * w + x] = [0, 0, 0, 255];
                }
            }
        }
        (px, w, h)
    }

    #[test]
    fn colour_stays_inside_a_line_with_a_break() {
        let count = |hole: usize, gap: f32| {
            let (px, w, h) = boxed(hole);
            pour(
                &Sheet {
                    w,
                    h,
                    px: &px,
                    open: &vec![true; w * h],
                },
                40 * w + 50,
                gap,
                0,
            )
            .iter()
            .filter(|x| **x)
            .count()
        };
        let whole = 64 * 54;
        assert_eq!(count(0, 0.0), whole);
        assert_eq!(count(0, 10.0), whole);
        assert!(count(6, 0.0) > whole * 2);
        assert!(
            (count(6, 10.0) as f32 / whole as f32 - 1.0).abs() < 0.03,
            "{}",
            count(6, 10.0)
        );
        // From outside the colour does not get past the break either.
        let (px, w, h) = boxed(6);
        let on = pour(
            &Sheet {
                w,
                h,
                px: &px,
                open: &vec![true; w * h],
            },
            0,
            10.0,
            0,
        );
        assert!(!(23..85).any(|x| on[53 * w + x]) && on[53 * w + 92]);
        // A break wider than allowed lets it out.
        assert!(count(30, 10.0) > whole * 2);
    }

    #[test]
    fn poured_colour_has_outlines_with_holes() {
        let (px, w, h) = boxed(0);
        let open = vec![true; w * h];
        let s = Sheet {
            w,
            h,
            px: &px,
            open: &open,
        };
        let inside = rings(&pour(&s, 40 * w + 50, 0.0, 2), w, h, 9.0);
        assert_eq!(inside.len(), 1);
        let b = bbox(&inside[0]);
        assert!(
            (b.x0 - 21.0).abs() < 0.6 && (b.y1 - 79.0).abs() < 0.6,
            "{b:?}"
        );
        // Around the box the colour has a hole.
        let round = rings(&pour(&s, 0, 0.0, 0), w, h, 9.0);
        assert_eq!(round.len(), 2);
        assert!(within(&round, [5.0, 5.0]) && !within(&round, [50.0, 40.0]));
        // Two pixels touching by a corner do not break the outline.
        let on: Vec<bool> = (0..36).map(|i| (i % 6 < 3) == (i / 6 < 3)).collect();
        assert_eq!(rings(&on, 6, 6, 0.0).len(), 2);
    }
}
