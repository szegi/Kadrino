//! Cutting and joining outlines: all outlines are split where they cross, and only the pieces
//! with the wanted area on one side stay.
use crate::model::P;
use std::collections::HashMap;

type D = [f64; 2];

/// The longest break between two ends that is still closed.
const BREAK: f64 = 0.05;

/// How many times ring `v` goes around point `p`.
pub fn winding(v: &[P], p: P) -> i32 {
    (0..v.len())
        .map(|i| crossing(v[i], v[(i + 1) % v.len()], p))
        .sum()
}

/// The share of one edge in `winding`.
fn crossing(a: P, b: P, p: P) -> i32 {
    if (a[1] <= p[1]) == (b[1] <= p[1]) {
        return 0;
    }
    let up = b[1] > a[1];
    let side = (b[0] as f64 - a[0] as f64) * (p[1] as f64 - a[1] as f64)
        - (p[0] as f64 - a[0] as f64) * (b[1] as f64 - a[1] as f64);
    if (side > 0.0) == up {
        if up { 1 } else { -1 }
    } else {
        0
    }
}

/// An outline with its edges sorted by height, so that asking about many points is quick.
pub struct Ring {
    top: f32,
    step: f32,
    rows: Vec<Vec<[P; 2]>>,
    left: f32,
    right: f32,
    low: f32,
}

impl Ring {
    pub fn new(v: &[P]) -> Self {
        let low = |i: usize| v.iter().map(|p| p[i]).fold(f32::MAX, f32::min);
        let high = |i: usize| v.iter().map(|p| p[i]).fold(f32::MIN, f32::max);
        let n = (v.len() / 4).clamp(1, 400);
        let (top, step) = (low(1), ((high(1) - low(1)) / n as f32).max(1e-6));
        let mut r = Ring {
            top,
            step,
            rows: vec![vec![]; n],
            left: low(0),
            right: high(0),
            low: high(1),
        };
        for i in 0..v.len() {
            let e = [v[i], v[(i + 1) % v.len()]];
            let (a, b) = (r.row(e[0][1].min(e[1][1])), r.row(e[0][1].max(e[1][1])));
            (a..=b).for_each(|k| r.rows[k].push(e));
        }
        r
    }

    fn row(&self, y: f32) -> usize {
        (((y - self.top) / self.step).max(0.0) as usize).min(self.rows.len() - 1)
    }

    /// The same as `winding`.
    pub fn winding(&self, p: P) -> i32 {
        if p[0] < self.left || p[0] > self.right || p[1] < self.top || p[1] > self.low {
            return 0;
        }
        self.rows[self.row(p[1])]
            .iter()
            .map(|e| crossing(e[0], e[1], p))
            .sum()
    }
}

/// Outlines of the area where `inside` is true. It gets the rings, and the area may end only at them.
/// The outer outlines have a positive area, the holes a negative one.
pub fn trace(rings: &[Vec<P>], inside: impl Fn(&[Ring], P) -> bool) -> Vec<Vec<P>> {
    let quick = |v: &[Vec<P>]| v.iter().map(|v| Ring::new(v)).collect::<Vec<_>>();
    let known = quick(rings);
    let (mut best, whole) = attempt(rings, |p| inside(&known, p));
    if whole {
        return best;
    }
    let size = |v: &[Vec<P>]| v.iter().map(|r| crate::geom::area(r)).sum::<f32>();
    // Lines that nearly cover each other can break the outline. Moved by a hair they cross properly.
    for n in 1..6 {
        let moved: Vec<Vec<P>> = rings
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let a = (i * 5 + n) as f32 * 2.4;
                let d = [a.cos() * 0.003 * n as f32, a.sin() * 0.003 * n as f32];
                v.iter().map(|p| crate::geom::add(*p, d)).collect()
            })
            .collect();
        let known = quick(&moved);
        let (out, whole) = attempt(&moved, |p| inside(&known, p));
        if whole {
            return out;
        }
        // An outline that broke is missing, so the biggest result lost the least.
        if size(&out) > size(&best) {
            best = out;
        }
    }
    best
}

/// The outlines and whether all of them closed.
fn attempt(rings: &[Vec<P>], inside: impl Fn(P) -> bool) -> (Vec<Vec<P>>, bool) {
    // Points closer than this are one point, in millimetres: just above the precision of the numbers.
    let grid = rings
        .iter()
        .flatten()
        .flatten()
        .fold(0.0f64, |m, v| m.max(v.abs() as f64 * 5e-7))
        .max(1e-4);
    let key = |p: D| ((p[0] / grid).round() as i64, (p[1] / grid).round() as i64);
    let snap = |p: D| [(p[0] / grid).round() * grid, (p[1] / grid).round() * grid];
    let mut lines: Vec<(D, D)> = vec![];
    for v in rings {
        for i in 0..v.len() {
            let [a, b] = [v[i], v[(i + 1) % v.len()]].map(|p| snap([p[0] as f64, p[1] as f64]));
            if key(a) != key(b) {
                lines.push((a, b));
            }
        }
    }
    // Every line is cut where another one crosses, touches or lies along it.
    // The cut goes through the very same point in both, so no gaps appear.
    let mut cuts: Vec<Vec<(f64, D)>> = vec![vec![]; lines.len()];
    let meet = |i: usize, p: D, cuts: &mut Vec<Vec<(f64, D)>>| {
        let (a, b) = lines[i];
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = d[0].hypot(d[1]);
        let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (l * l);
        let off = ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]).abs() / l;
        if off < grid * 1.5 && t > 0.0 && t < 1.0 {
            cuts[i].push((t, p));
        }
    };
    // From left to right, so only lines over the same stretch are compared.
    let left = |i: usize| lines[i].0[0].min(lines[i].1[0]);
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|&i, &j| left(i).total_cmp(&left(j)));
    for (n, &i) in order.iter().enumerate() {
        let (a, b) = lines[i];
        let right = a[0].max(b[0]) + grid;
        for &j in order[n + 1..].iter().take_while(|&&j| left(j) <= right) {
            let (c, d) = lines[j];
            if a[1].max(b[1]) + grid < c[1].min(d[1]) || c[1].max(d[1]) + grid < a[1].min(b[1]) {
                continue;
            }
            [c, d].into_iter().for_each(|p| meet(i, p, &mut cuts));
            [a, b].into_iter().for_each(|p| meet(j, p, &mut cuts));
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
            let den = u[0] * v[1] - u[1] * v[0];
            if den.abs() < 1e-12 {
                continue;
            }
            let w = [c[0] - a[0], c[1] - a[1]];
            let (t, s) = (
                (w[0] * v[1] - w[1] * v[0]) / den,
                (w[0] * u[1] - w[1] * u[0]) / den,
            );
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s) {
                let x = snap([a[0] + u[0] * t, a[1] + u[1] * t]);
                cuts[i].push((t, x));
                cuts[j].push((s, x));
            }
        }
    }
    let mut next: HashMap<(i64, i64), Vec<D>> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    let mut from = vec![];
    for (i, (a, b)) in lines.iter().enumerate() {
        let mut ts = std::mem::take(&mut cuts[i]);
        ts.extend([(-1.0, *a), (2.0, *b)]);
        ts.sort_by(|x, y| x.0.total_cmp(&y.0));
        let pts: Vec<D> = ts.iter().map(|t| t.1).collect();
        for w in pts.windows(2) {
            let (p, q) = (w[0], w[1]);
            let (kp, kq) = (key(p), key(q));
            if kp == kq || !seen.insert((kp.min(kq), kp.max(kq))) {
                continue;
            }
            let d = [q[0] - p[0], q[1] - p[1]];
            let l = d[0].hypot(d[1]);
            let e = (l * 0.2).min(grid * 3.0) / l;
            let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            // With a positive area the inside lies on this side of the way.
            let left = inside([(m[0] - d[1] * e) as f32, (m[1] + d[0] * e) as f32]);
            let right = inside([(m[0] + d[1] * e) as f32, (m[1] - d[0] * e) as f32]);
            if left != right {
                let (p, q) = if left { (p, q) } else { (q, p) };
                next.entry(key(p)).or_default().push(q);
                from.push(p);
            }
        }
    }
    let (mut out, mut whole) = (vec![], true);
    for start in from {
        // Another outline went this way already.
        if next.get(&key(start)).is_none_or(|w| w.is_empty()) {
            continue;
        }
        let mut ring = vec![];
        let (mut at, mut dir) = (start, None::<D>);
        loop {
            // Nearly equal lines may leave a tiny break; the way goes on from the nearest open end.
            if next.get(&key(at)).is_none_or(|w| w.is_empty()) {
                let far = |k: &(i64, i64)| {
                    ((k.0 - key(at).0).pow(2) + (k.1 - key(at).1).pow(2)) as f64 * grid * grid
                };
                let open = next
                    .iter()
                    .filter(|w| !w.1.is_empty())
                    .map(|w| *w.0)
                    .min_by(|a, b| far(a).total_cmp(&far(b)).then(a.cmp(b)));
                let near = open.filter(|k| far(k) < BREAK * BREAK && far(k) < far(&key(start)));
                match near {
                    Some(k) => at = [k.0 as f64 * grid, k.1 as f64 * grid],
                    None if far(&key(start)) < BREAK * BREAK => at = start,
                    None => break,
                }
                if key(at) == key(start) {
                    break;
                }
            }
            let Some(ways) = next.get_mut(&key(at)) else {
                break;
            };
            // Where outlines touch, the sharpest turn inwards keeps them apart.
            let turn = |q: &D| {
                let v = [q[0] - at[0], q[1] - at[1]];
                dir.map_or(0.0, |d| {
                    (d[0] * v[1] - d[1] * v[0]).atan2(d[0] * v[0] + d[1] * v[1])
                })
            };
            let i = (0..ways.len())
                .max_by(|x, y| turn(&ways[*x]).total_cmp(&turn(&ways[*y])))
                .unwrap_or(0);
            let q = ways.swap_remove(i);
            ring.push([at[0] as f32, at[1] as f32]);
            dir = Some([q[0] - at[0], q[1] - at[1]]);
            at = q;
            if key(at) == key(start) {
                break;
            }
        }
        if key(at) != key(start) {
            whole = false;
        } else if ring.len() > 2 {
            out.push(ring);
        }
    }
    (out, whole)
}

/// A ring at the distance `by(normal)` around an outline. It may cross itself;
/// the area is where `winding` is above zero.
pub fn around(poly: &[P], by: impl Fn(P) -> f32) -> Vec<P> {
    use crate::geom::{add, area, cross, dot, len, mul, sub};
    let mut v = poly.to_vec();
    v.dedup_by(|a, b| len(sub(*a, *b)) < 1e-3);
    while v.len() > 1 && len(sub(v[0], v[v.len() - 1])) < 1e-3 {
        v.pop();
    }
    if area(&v) < 0.0 {
        v.reverse();
    }
    let n = v.len();
    let normal = |i: usize| crate::geom::edge_normal(&v, i % n);
    let mut out = vec![];
    for (i, &at) in v.iter().enumerate() {
        let (a, b) = (normal(i + n - 1), normal(i));
        let (p, q) = (mul(a, by(a)), mul(b, by(b)));
        let (c, d) = (cross(a, b), dot(a, b));
        if c < -1e-4 {
            // An inner corner: through the corner itself, so the area is counted right.
            out.extend([add(at, p), at, add(at, q)]);
        } else if d > -0.2 {
            // A mitre: the point at the right distance from both edges.
            let x = if c.abs() < 1e-3 {
                q
            } else {
                [
                    (by(a) * b[1] - by(b) * a[1]) / c,
                    (by(b) * a[0] - by(a) * b[0]) / c,
                ]
            };
            out.push(add(at, x));
        } else {
            let (from, turn) = (a[1].atan2(a[0]), c.atan2(d));
            let k = 24;
            out.extend(
                (0..=k)
                    .map(|j| from + turn * j as f32 / k as f32)
                    .map(|w| [w.cos(), w.sin()])
                    .map(|m| add(at, mul(m, by(m)))),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom;
    use crate::model::Rect;

    #[test]
    fn areas_are_joined_and_cut() {
        let (a, b) = (
            Rect::new(0.0, 0.0, 10.0, 10.0).poly(),
            Rect::new(5.0, 0.0, 15.0, 10.0).poly(),
        );
        let is = |v: &[P], p: P| winding(v, p) != 0;
        let area = |f: &dyn Fn(P) -> bool| {
            trace(&[a.clone(), b.clone()], |_, p| f(p))
                .iter()
                .map(|v| geom::area(v))
                .sum::<f32>()
        };
        assert!((area(&|p| is(&a, p) || is(&b, p)) - 150.0).abs() < 0.1);
        assert!((area(&|p| is(&a, p) && !is(&b, p)) - 50.0).abs() < 0.1);
        assert!((area(&|p| is(&a, p) && is(&b, p)) - 50.0).abs() < 0.1);
    }

    #[test]
    fn a_ring_keeps_its_distance() {
        for s in geom::SHAPES {
            let v = geom::shape(s, Rect::new(20.0, 20.0, 90.0, 70.0));
            let r = around(&v, |_| 4.0);
            for ring in trace(std::slice::from_ref(&r), |r, p| r[0].winding(p) > 0)
                .iter()
                .filter(|o| geom::area(o) > 0.0)
            {
                for p in ring {
                    let d = geom::dist_to_poly(&v, *p);
                    assert!(d > 3.9 && d < 7.5, "{s}: {d}");
                }
            }
        }
    }
}
