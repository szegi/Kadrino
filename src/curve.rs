//! Curved panel edges: points, Bézier handles and neighbours that bend along.
//!
//! A panel keeps its finished outline as a polyline. Every curve is exactly `STEPS`
//! of its pieces, so the handles can be read back from it. Moving and scaling the
//! outline carries the curves along, and older versions of the program see a plain polygon.
use crate::geom::{self, add, cross, dot, len, lerp, mul, norm, sub};
use crate::model::{P, Panel};

pub const STEPS: usize = 24;
/// Above this many points the outline is simplified before editing.
pub const MANY: usize = 40;

/// A point of the outline and the handles of the edge that leaves it. Without handles the edge is straight.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub p: P,
    pub out: Option<[P; 2]>,
}

type Cubic = [P; 4];

fn at(c: &Cubic, t: f32) -> P {
    let s = 1.0 - t;
    let k = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
    [0, 1].map(|i| (0..4).map(|j| c[j][i] * k[j]).sum())
}

fn halves(c: &Cubic, t: f32) -> (Cubic, Cubic) {
    let (a, b, d) = (
        lerp(c[0], c[1], t),
        lerp(c[1], c[2], t),
        lerp(c[2], c[3], t),
    );
    let (e, f) = (lerp(a, b, t), lerp(b, d, t));
    let m = lerp(e, f, t);
    ([c[0], a, e, m], [m, f, d, c[3]])
}

fn part(c: &Cubic, a: f32, b: f32) -> Cubic {
    let left = halves(c, b).0;
    if a <= 0.0 {
        left
    } else {
        halves(&left, (a / b.max(1e-6)).min(1.0)).1
    }
}

/// Edge `e` as a curve. A straight one has its handles at one third and two thirds.
pub fn cubic(v: &[Node], e: usize) -> Cubic {
    let (a, b) = (v[e].p, v[(e + 1) % v.len()].p);
    let [c, d] = v[e]
        .out
        .unwrap_or([lerp(a, b, 1.0 / 3.0), lerp(a, b, 2.0 / 3.0)]);
    [a, c, d, b]
}

pub fn point(v: &[Node], e: usize, t: f32) -> P {
    at(&cubic(v, e), t)
}

pub fn plain(poly: &[P]) -> Vec<Node> {
    poly.iter().map(|p| Node { p: *p, out: None }).collect()
}

/// The polyline ready for drawing and the starts of the curves in it.
pub fn flat(v: &[Node]) -> (Vec<P>, Vec<usize>) {
    let (mut poly, mut arcs) = (vec![], vec![]);
    for (e, n) in v.iter().enumerate() {
        if n.out.is_none() {
            poly.push(n.p);
            continue;
        }
        arcs.push(poly.len());
        let c = cubic(v, e);
        poly.push(n.p);
        poly.extend((1..STEPS).map(|i| at(&c, i as f32 / STEPS as f32)));
    }
    (poly, arcs)
}

impl Panel {
    pub fn nodes(&self) -> Vec<Node> {
        let n = self.poly.len();
        let mut arcs = self.arcs.iter().copied().peekable();
        let (mut out, mut i) = (vec![], 0);
        while i < n {
            while arcs.next_if(|a| *a < i).is_some() {}
            let p = self.poly[i];
            if arcs.next_if_eq(&i).is_none() || i + STEPS > n {
                out.push(Node { p, out: None });
                i += 1;
                continue;
            }
            let (x, y, b) = (
                self.poly[i + STEPS / 3],
                self.poly[i + STEPS * 2 / 3],
                self.poly[(i + STEPS) % n],
            );
            let c = [0, 1].map(|k| (18.0 * x[k] - 9.0 * y[k] - 5.0 * p[k] + 2.0 * b[k]) / 6.0);
            let d = [0, 1].map(|k| (18.0 * y[k] - 9.0 * x[k] - 5.0 * b[k] + 2.0 * p[k]) / 6.0);
            out.push(Node {
                p,
                out: Some([c, d]),
            });
            i += STEPS;
        }
        out
    }

    /// Points for editing by hand. A dense outline, such as a heart, becomes a few curves.
    pub fn edit_nodes(&self) -> Vec<Node> {
        let v = self.nodes();
        if v.len() <= MANY {
            return v;
        }
        // Asked many times in every frame, and dense outlines take long, so the last answers are kept.
        type Known = std::collections::VecDeque<(Vec<P>, Vec<Node>)>;
        thread_local!(static LAST: std::cell::RefCell<Known> = const { std::cell::RefCell::new(Known::new()) });
        LAST.with_borrow_mut(|last| {
            if let Some(i) = last.iter().position(|l| l.0 == self.poly) {
                let l = last.remove(i).unwrap();
                last.push_back(l);
            } else {
                let f = fit(&self.poly, 0.25);
                last.push_back((self.poly.clone(), if f.len() < v.len() { f } else { v }));
                if last.len() > 32 {
                    last.pop_front();
                }
            }
            last.back().map(|l| l.1.clone()).unwrap_or_default()
        })
    }

    pub fn set_nodes(&mut self, v: &[Node]) {
        (self.poly, self.arcs) = flat(v);
    }

    /// A new outline made only of straight lines.
    pub fn set_shape(&mut self, poly: Vec<P>) {
        self.poly = poly;
        self.arcs.clear();
    }

    /// Vertices without the points inside curves.
    pub fn corners(&self) -> Vec<P> {
        if self.arcs.is_empty() {
            self.poly.clone()
        } else {
            self.nodes().iter().map(|n| n.p).collect()
        }
    }

    /// Moves the vertices; the curves travel with them.
    pub fn set_corners(&mut self, to: Vec<P>) {
        if self.arcs.is_empty() {
            self.poly = to;
        } else {
            let v = slide(&self.nodes(), &to);
            self.set_nodes(&v);
        }
    }

    /// Outline with rounded corners.
    pub fn outline(&self) -> Vec<P> {
        if self.arcs.is_empty() {
            return geom::rounded(&self.poly, self.radius);
        }
        let v = self.nodes();
        let n = v.len();
        if self.radius < 0.05 || n > 64 {
            return self.poly.clone();
        }
        let line = |e: usize| -> Vec<P> {
            let c = cubic(&v, e);
            let k = if v[e].out.is_some() { STEPS } else { 1 };
            (0..=k).map(|i| at(&c, i as f32 / k as f32)).collect()
        };
        let mut lines: Vec<Vec<P>> = (0..n).map(line).collect();
        let long: Vec<f32> = lines
            .iter()
            .map(|l| l.windows(2).map(|w| len(sub(w[1], w[0]))).sum())
            .collect();
        let cut: Vec<f32> = (0..n)
            .map(|i| {
                if smooth(&v, i) {
                    0.0
                } else {
                    self.radius
                        .min(long[i] / 2.0)
                        .min(long[(i + n - 1) % n] / 2.0)
                }
            })
            .collect();
        for e in 0..n {
            shorten(&mut lines[e], cut[e]);
            lines[e].reverse();
            shorten(&mut lines[e], cut[(e + 1) % n]);
            lines[e].reverse();
        }
        let mut out = vec![];
        for i in 0..n {
            if cut[i] > 0.0 {
                let (p, q) = (
                    lines[(i + n - 1) % n].last().copied().unwrap_or(v[i].p),
                    lines[i][0],
                );
                geom::corner(&mut out, p, v[i].p, q);
            }
            out.extend(&lines[i][..lines[i].len() - 1]);
        }
        out
    }
}

/// Cuts `r` mm off the start of the polyline.
fn shorten(l: &mut Vec<P>, r: f32) {
    let mut left = r;
    while left > 0.0 && l.len() > 1 {
        let d = len(sub(l[1], l[0]));
        if d > left {
            l[0] = lerp(l[0], l[1], left / d);
            return;
        }
        if l.len() == 2 {
            return;
        }
        left -= d;
        l.remove(0);
    }
}

pub fn slide(v: &[Node], to: &[P]) -> Vec<Node> {
    let n = v.len();
    let d: Vec<P> = v.iter().zip(to).map(|(a, b)| sub(*b, a.p)).collect();
    (0..n)
        .map(|i| Node {
            p: to[i],
            out: v[i]
                .out
                .map(|[a, b]| [add(a, d[i]), add(b, d[(i + 1) % n])]),
        })
        .collect()
}

/// Directions in and out at a point.
fn ways(v: &[Node], i: usize) -> (P, P) {
    let (a, b) = (cubic(v, (i + v.len() - 1) % v.len()), cubic(v, i));
    (norm(sub(v[i].p, a[2])), norm(sub(b[1], v[i].p)))
}

/// Whether the edges pass into each other at this point without a corner.
pub fn smooth(v: &[Node], i: usize) -> bool {
    let (a, b) = ways(v, i);
    let h = (i + v.len() - 1) % v.len();
    (v[i].out.is_some() || v[h].out.is_some()) && dot(a, b) > 0.9965
}

/// An edge with its handles on the straight line becomes a plain straight one.
fn tidy(v: &mut [Node], e: usize) {
    let c = cubic(v, e);
    let d = sub(c[3], c[0]);
    let l = dot(d, d).max(1e-9);
    let on = |p: P| {
        cross(sub(p, c[0]), norm(d)).abs() < 0.03
            && (-0.1..1.1).contains(&(dot(sub(p, c[0]), d) / l))
    };
    if on(c[1]) && on(c[2]) {
        v[e].out = None;
    }
}

/// Splits an edge in two without changing the shape and returns the new point's number.
pub fn split(v: &mut Vec<Node>, e: usize, t: f32) -> usize {
    let (a, b) = halves(&cubic(v, e), t.clamp(0.02, 0.98));
    let bent = v[e].out.is_some();
    v[e].out = bent.then_some([a[1], a[2]]);
    v.insert(
        e + 1,
        Node {
            p: a[3],
            out: bent.then_some([b[1], b[2]]),
        },
    );
    e + 1
}

/// Removes a point and joins two edges into one of a similar shape.
pub fn remove(v: &mut Vec<Node>, i: usize) -> bool {
    let n = v.len();
    if n <= 3 {
        return false;
    }
    let h = (i + n - 1) % n;
    if v[i].out.is_some() || v[h].out.is_some() {
        let (a, b) = (cubic(v, h), cubic(v, i));
        let l = |c: &Cubic| {
            (0..8)
                .map(|k| len(sub(at(c, (k + 1) as f32 / 8.0), at(c, k as f32 / 8.0))))
                .sum::<f32>()
        };
        let t = (l(&a) / (l(&a) + l(&b)).max(1e-6)).clamp(0.05, 0.95);
        v[h].out = Some([
            add(a[0], mul(sub(a[1], a[0]), 1.0 / t)),
            add(b[3], mul(sub(b[2], b[3]), 1.0 / (1.0 - t))),
        ]);
    }
    v.remove(i);
    let h = if h > i { h - 1 } else { h };
    tidy(v, h);
    true
}

/// Turns a corner into a smooth passage or a smooth passage into a corner.
pub fn set_smooth(v: &mut [Node], i: usize, on: bool) {
    let n = v.len();
    let h = (i + n - 1) % n;
    let (a, b) = (cubic(v, h), cubic(v, i));
    if on {
        let d = norm(sub(b[3], a[0]));
        v[h].out = Some([a[1], sub(v[i].p, mul(d, len(sub(v[i].p, a[0])) / 3.0))]);
        v[i].out = Some([add(v[i].p, mul(d, len(sub(b[3], v[i].p)) / 3.0)), b[2]]);
    } else {
        v[h].out = v[h].out.map(|o| [o[0], lerp(a[0], a[3], 2.0 / 3.0)]);
        v[i].out = v[i].out.map(|o| [lerp(b[0], b[3], 1.0 / 3.0), o[1]]);
    }
    tidy(v, h);
    tidy(v, i);
}

/// Turns the opposite handle of a smooth point so that the point stays smooth.
fn align(v: &mut [Node], i: usize, moved_out: bool) {
    let h = (i + v.len() - 1) % v.len();
    let (a, b) = ways(v, i);
    let p = v[i].p;
    if moved_out {
        if let Some(o) = &mut v[h].out {
            o[1] = sub(p, mul(b, len(sub(p, o[1]))));
        }
    } else if let Some(o) = &mut v[i].out {
        o[0] = add(p, mul(a, len(sub(o[0], p))));
    }
}

/// Drags the edge gripped at `t` by the vector `d`.
pub fn bend(v: &[Node], e: usize, t: f32, d: P, snap: f32) -> Vec<Node> {
    let mut out = v.to_vec();
    let c = cubic(v, e);
    let was = [smooth(v, e), smooth(v, (e + 1) % v.len())];
    let t = t.clamp(0.2, 0.8);
    let mut d = d;
    if v[e].out.is_none() {
        // A straight edge bends across, so the curve does not lean sideways.
        let l = norm(sub(c[3], c[0]));
        let n = [-l[1], l[0]];
        d = mul(n, dot(d, n));
    }
    let (x, y) = (3.0 * (1.0 - t) * (1.0 - t) * t, 3.0 * (1.0 - t) * t * t);
    let k = x * x + y * y;
    let new = [add(c[1], mul(d, x / k)), add(c[2], mul(d, y / k))];
    out[e].out = Some(new);
    let l = norm(sub(c[3], c[0]));
    if new.iter().all(|p| cross(sub(*p, c[0]), l).abs() < snap) {
        out[e].out = None;
        return out;
    }
    if was[0] {
        align(&mut out, e, true);
    }
    if was[1] {
        align(&mut out, (e + 1) % v.len(), false);
    }
    out
}

/// Sets handle `end` of edge `e`. A smooth point stays smooth unless `free`.
pub fn pull(v: &[Node], e: usize, end: usize, p: P, free: bool) -> Vec<Node> {
    let mut out = v.to_vec();
    let i = (e + end) % v.len();
    let c = cubic(v, e);
    let mut o = [c[1], c[2]];
    o[end] = p;
    out[e].out = Some(o);
    if smooth(v, i) && !free {
        align(&mut out, i, end == 0);
    }
    out
}

/// An even curve outwards (`k` positive) or into the panel.
pub fn arc(v: &mut [Node], e: usize, k: f32) {
    let c = cubic(v, e);
    let d = sub(c[3], c[0]);
    let sign = if geom::area(&flat(v).0) >= 0.0 { k } else { -k };
    let n = mul([d[1], -d[0]], sign);
    v[e].out = Some([
        add(lerp(c[0], c[3], 1.0 / 3.0), n),
        add(lerp(c[0], c[3], 2.0 / 3.0), n),
    ]);
}

/// Distance from the edge and the place on it.
pub fn nearest(v: &[Node], e: usize, p: P) -> (f32, f32) {
    let c = cubic(v, e);
    let k = if v[e].out.is_some() { STEPS } else { 1 };
    let mut best = (f32::MAX, 0.0);
    for i in 0..k {
        let (a, b) = (
            at(&c, i as f32 / k as f32),
            at(&c, (i + 1) as f32 / k as f32),
        );
        let ab = sub(b, a);
        let s = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
        let d = len(sub(p, lerp(a, b, s)));
        if d < best.0 {
            best = (d, (i as f32 + s) / k as f32);
        }
    }
    best
}

// ----------------------------------------------------------------- cutting

/// Parts of the outline on the side `n` points to, from the line through `o`.
pub fn clip(v: &[Node], o: P, n: P) -> Vec<Vec<Node>> {
    let side = |p: P| dot(sub(p, o), n);
    let mut keep: Vec<(Cubic, bool)> = vec![];
    for e in 0..v.len() {
        let c = cubic(v, e);
        let bent = v[e].out.is_some();
        let k = if bent { STEPS } else { 1 };
        let mut cuts = vec![0.0];
        for i in 0..k {
            let (mut a, mut b) = (i as f32 / k as f32, (i + 1) as f32 / k as f32);
            let sa = side(at(&c, a));
            if sa * side(at(&c, b)) >= 0.0 {
                continue;
            }
            for _ in 0..24 {
                let m = (a + b) / 2.0;
                if side(at(&c, m)) * sa > 0.0 {
                    a = m
                } else {
                    b = m
                }
            }
            cuts.push((a + b) / 2.0);
        }
        cuts.push(1.0);
        for w in cuts.windows(2).filter(|w| w[1] - w[0] > 1e-5) {
            if side(at(&c, (w[0] + w[1]) / 2.0)) > 0.0 {
                keep.push((part(&c, w[0], w[1]), bent));
            }
        }
    }
    if keep.is_empty() {
        return vec![];
    }
    // Runs of edges from entry to exit. An outline the knife missed is one closed run.
    let touch = |a: &Cubic, b: &Cubic| len(sub(b[0], a[3])) < 1e-3;
    let k = keep.len();
    let Some(first) = (0..k).find(|&i| !touch(&keep[(i + k - 1) % k].0, &keep[i].0)) else {
        return vec![lean(
            keep.iter()
                .map(|(c, bent)| Node {
                    p: c[0],
                    out: bent.then_some([c[1], c[2]]),
                })
                .collect(),
        )];
    };
    let mut runs: Vec<Vec<(Cubic, bool)>> = vec![];
    for i in 0..k {
        let x = keep[(first + i) % k];
        match runs.last_mut() {
            Some(r) if i > 0 && touch(&r[r.len() - 1].0, &x.0) => r.push(x),
            _ => runs.push(vec![x]),
        }
    }
    // The ends lie on the cut line. The inside of the panel is between the first and second, third and fourth, and so on.
    let u = |p: P| cross(sub(p, o), n);
    let mut ends: Vec<(f32, usize, bool)> = runs
        .iter()
        .enumerate()
        .flat_map(|(i, r)| [(u(r[0].0[0]), i, false), (u(r[r.len() - 1].0[3]), i, true)])
        .collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    let next = |i: usize| {
        let at = ends.iter().position(|e| e.1 == i && e.2).unwrap_or(0);
        let pair = ends[at ^ 1];
        if pair.2 { i } else { pair.1 }
    };
    let mut done = vec![false; runs.len()];
    let mut out = vec![];
    for start in 0..runs.len() {
        let (mut i, mut ring) = (start, vec![]);
        while !done[i] {
            done[i] = true;
            ring.extend(runs[i].iter().map(|(c, bent)| Node {
                p: c[0],
                out: bent.then_some([c[1], c[2]]),
            }));
            ring.push(Node {
                p: runs[i][runs[i].len() - 1].0[3],
                out: None,
            });
            i = next(i);
        }
        if ring.len() > 2 {
            out.push(lean(ring));
        }
    }
    out
}

/// Removes repeated points and those in the middle of a straight line.
fn lean(mut v: Vec<Node>) -> Vec<Node> {
    let mut i = 0;
    while v.len() > 3 && i < v.len() {
        let n = v.len();
        let h = (i + n - 1) % n;
        let (a, b) = ways(&v, i);
        let twin = v[i].out.is_none() && len(sub(v[(i + 1) % n].p, v[i].p)) < 1e-3;
        if twin
            || (v[i].out.is_none()
                && v[h].out.is_none()
                && cross(a, b).abs() < 1e-4
                && dot(a, b) > 0.0)
        {
            v.remove(i);
        } else {
            i += 1;
        }
    }
    v
}

// ------------------------------------------------------------- simplifying

/// Turns a dense polyline into a few points with curves.
pub fn fit(poly: &[P], tol: f32) -> Vec<Node> {
    let n = poly.len();
    let p = |i: usize| poly[i % n];
    if n < 8 {
        return plain(poly);
    }
    let long: Vec<f32> = (0..n).map(|i| len(sub(p(i + 1), p(i)))).collect();
    let mut order = long.clone();
    order.sort_by(f32::total_cmp);
    let big = (order[n / 2] * 5.0).max(2.0);
    let sharp: Vec<bool> = (0..n)
        .map(|i| dot(norm(sub(p(i), p(i + n - 1))), norm(sub(p(i + 1), p(i)))) < 0.906)
        .collect();
    let mut stop: Vec<bool> = (0..n)
        .map(|i| sharp[i] || long[i] > big || long[(i + n - 1) % n] > big)
        .collect();
    for axis in 0..2 {
        for sign in [1.0, -1.0] {
            let i = (0..n)
                .max_by(|a, b| (poly[*a][axis] * sign).total_cmp(&(poly[*b][axis] * sign)))
                .unwrap_or(0);
            if !(0..5).any(|k| stop[(i + n + k - 2) % n]) {
                stop[i] = true;
            }
        }
    }
    let idx: Vec<usize> = (0..n).filter(|i| stop[*i]).collect();
    let mut out = vec![];
    for (k, &a) in idx.iter().enumerate() {
        let mut b = idx[(k + 1) % idx.len()];
        if b <= a {
            b += n;
        }
        let pts: Vec<P> = (a..=b).map(p).collect();
        let from = if sharp[a] {
            sub(p(a + 1), p(a))
        } else {
            sub(p(a + 1), p(a + n - 1))
        };
        let to = if sharp[b % n] {
            sub(p(b - 1), p(b))
        } else {
            sub(p(b - 1), p(b + 1))
        };
        fit_run(&pts, norm(from), norm(to), tol, &mut out);
    }
    if out.len() < 3 { plain(poly) } else { out }
}

fn fit_run(pts: &[P], from: P, to: P, tol: f32, out: &mut Vec<Node>) {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let dir = norm(sub(b, a));
    if pts.len() == 2
        || (len(sub(b, a)) > 1e-3 && pts.iter().all(|p| cross(sub(*p, a), dir).abs() < 0.02))
    {
        out.push(Node { p: a, out: None });
        return;
    }
    let mut u = vec![0.0f32];
    for w in pts.windows(2) {
        u.push(u[u.len() - 1] + len(sub(w[1], w[0])));
    }
    let total = u[u.len() - 1].max(1e-6);
    u.iter_mut().for_each(|t| *t /= total);
    let mut worst = (f32::MAX, pts.len() / 2);
    let mut best = [a, a, b, b];
    // What counts is the distance from the curve itself, not from the point with the same number.
    let far = |q: &[P; 4]| {
        let line: Vec<P> = (0..=64).map(|i| at(q, i as f32 / 64.0)).collect();
        let gap = |p: &P| {
            line.windows(2).fold(f32::MAX, |m, w| {
                let d = sub(w[1], w[0]);
                let t = (dot(sub(*p, w[0]), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
                m.min(len(sub(*p, add(w[0], mul(d, t)))))
            })
        };
        pts.iter()
            .map(gap)
            .enumerate()
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap_or((0, 0.0))
    };
    for _ in 0..8 {
        // Least squares with fixed directions at the ends.
        let (mut c, mut x) = ([0.0f32; 3], [0.0f32; 2]);
        for (p, &t) in pts.iter().zip(&u) {
            let s = 1.0 - t;
            let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
            let (e, f) = (mul(from, b1), mul(to, b2));
            let r = sub(*p, add(mul(a, b0 + b1), mul(b, b2 + b3)));
            c = [c[0] + dot(e, e), c[1] + dot(e, f), c[2] + dot(f, f)];
            x = [x[0] + dot(e, r), x[1] + dot(f, r)];
        }
        let det = c[0] * c[2] - c[1] * c[1];
        let (mut k, mut l) = if det.abs() > 1e-9 {
            (
                (x[0] * c[2] - x[1] * c[1]) / det,
                (x[1] * c[0] - x[0] * c[1]) / det,
            )
        } else {
            (0.0, 0.0)
        };
        if k < total * 0.01 || l < total * 0.01 || k > total * 2.0 || l > total * 2.0 {
            (k, l) = (total / 3.0, total / 3.0);
        }
        let q = [a, add(a, mul(from, k)), add(b, mul(to, l)), b];
        let far = far(&q);
        if far.1 < worst.0 {
            (worst, best) = ((far.1, far.0), q);
        }
        if worst.0 < tol {
            break;
        }
        for (p, t) in pts.iter().zip(&mut u) {
            let h = 1e-2;
            let (lo, hi) = ((*t - h).max(0.0), (*t + h).min(1.0));
            let v = mul(sub(at(&q, hi), at(&q, lo)), 1.0 / (hi - lo));
            *t = (*t + dot(sub(*p, at(&q, *t)), v) / dot(v, v).max(1e-6)).clamp(0.0, 1.0);
        }
        (u[0], u[pts.len() - 1]) = (0.0, 1.0);
    }
    // A quarter of an ellipse has known handle lengths: a part of the way to where the tangents meet.
    let turn = cross(from, to);
    if worst.0 >= tol && turn.abs() > 0.1 {
        let (k, l) = (
            cross(sub(b, a), to) / turn * 0.5523,
            cross(sub(b, a), from) / turn * 0.5523,
        );
        if k > 0.0 && l > 0.0 {
            let q = [a, add(a, mul(from, k)), add(b, mul(to, l)), b];
            let f = far(&q);
            if f.1 < worst.0 {
                (worst, best) = ((f.1, f.0), q);
            }
        }
    }
    // When little is missing, the handle lengths are tuned step by step.
    let mut step = total * 0.1;
    while (tol..tol * 12.0).contains(&worst.0) && step > total * 0.002 {
        let (k, l) = (len(sub(best[1], a)), len(sub(best[2], b)));
        let near = [
            (step, 0.0),
            (-step, 0.0),
            (0.0, step),
            (0.0, -step),
            (step, -step),
            (-step, step),
            (step, step),
            (-step, -step),
        ];
        let found = near
            .iter()
            .filter(|d| k + d.0 > 0.0 && l + d.1 > 0.0)
            .map(|d| [a, add(a, mul(from, k + d.0)), add(b, mul(to, l + d.1)), b])
            .map(|q| (far(&q), q))
            .min_by(|x, y| x.0.1.total_cmp(&y.0.1));
        match found {
            Some((f, q)) if f.1 < worst.0 => (worst, best) = ((f.1, f.0), q),
            _ => step *= 0.5,
        }
    }
    if worst.0 < tol {
        out.push(Node {
            p: a,
            out: Some([best[1], best[2]]),
        });
        return;
    }
    let m = worst.1.clamp(1, pts.len() - 2);
    let mid = norm(sub(pts[m + 1], pts[m - 1]));
    fit_run(&pts[..=m], from, mul(mid, -1.0), tol, out);
    fit_run(&pts[m..], mid, to, tol, out);
}

// -------------------------------------------------------------- neighbours

/// The frame in which the bent edge is seen from above: the way along it and the height over it.
struct Look {
    along: P,
    up: P,
}

#[derive(Clone, Copy, Debug)]
struct Hit {
    e: usize,
    t: f32,
    p: P,
}

impl Look {
    /// The place of the outline exactly below point `p`. Just past the end, the end itself counts.
    fn under(&self, v: &[Node], sign: f32, p: P) -> Option<Hit> {
        let mut bits = vec![];
        for e in 0..v.len() {
            let c = cubic(v, e);
            let k = if v[e].out.is_some() { 32 } else { 1 };
            for i in 0..k {
                let (s, t) = (i as f32 / k as f32, (i + 1) as f32 / k as f32);
                let (a, b) = (at(&c, s), at(&c, t));
                let d = mul(norm(sub(b, a)), sign);
                if dot([d[1], -d[0]], self.up) > 0.05 {
                    bits.push((e, s, t, a, b));
                }
            }
        }
        let u = |q: P| dot(q, self.along);
        let (lo, hi) = bits
            .iter()
            .flat_map(|b| [u(b.3), u(b.4)])
            .fold((f32::MAX, f32::MIN), |m, x| (m.0.min(x), m.1.max(x)));
        let x = u(p);
        if x < lo - 1.5 || x > hi + 1.5 {
            return None;
        }
        let x = x.clamp(lo, hi);
        let h = dot(p, self.up);
        bits.iter()
            .filter_map(|(e, s, t, a, b)| {
                let k = (x - u(*a)) / (u(*b) - u(*a));
                (-1e-3..=1.001).contains(&k).then(|| {
                    let k = k.clamp(0.0, 1.0);
                    Hit {
                        e: *e,
                        t: s + (t - s) * k,
                        p: lerp(*a, *b, k),
                    }
                })
            })
            .filter(|q| dot(q.p, self.up) <= h + 0.3)
            .max_by(|a, b| dot(a.p, self.up).total_cmp(&dot(b.p, self.up)))
    }

    /// The same place of the edge after the change. Points follow each other, the rest keeps its place along the edge.
    fn after(&self, old: &[Node], new: &[Node], h: &Hit) -> (f32, P) {
        let n = old.len();
        for (t, i) in [(0.0, h.e), (1.0, (h.e + 1) % n)] {
            if len(sub(old[i].p, h.p)) < 0.3 {
                return (t, new[i].p);
            }
        }
        let c = cubic(new, h.e);
        let want = dot(h.p, self.along);
        let gap = |t: f32| dot(at(&c, t), self.along) - want;
        let mut best: Option<f32> = None;
        for i in 0..64 {
            let (mut a, mut b) = (i as f32 / 64.0, (i + 1) as f32 / 64.0);
            let ga = gap(a);
            if ga * gap(b) > 0.0 {
                continue;
            }
            for _ in 0..20 {
                let m = (a + b) / 2.0;
                if gap(m) * ga > 0.0 { a = m } else { b = m }
            }
            if best.is_none_or(|t| (t - h.t).abs() > (a - h.t).abs()) {
                best = Some(a);
            }
        }
        let t = best.unwrap_or(h.t);
        (t, at(&c, t))
    }
}

/// New shapes of the panels facing the changed edges of panel `i`,
/// so that the gutter stays even. `old` and `new` have the same points.
pub fn follow(
    panels: &[Panel],
    i: usize,
    old: &[Node],
    new: &[Node],
    gutter: impl Fn(P) -> f32,
) -> Vec<(usize, Vec<Node>)> {
    let n = old.len();
    let changed: Vec<bool> = (0..n).map(|e| cubic(old, e) != cubic(new, e)).collect();
    let Some(first) = (0..n).find(|&e| changed[e] && !changed[(e + n - 1) % n]) else {
        return vec![];
    };
    let count = (0..n).take_while(|k| changed[(first + k) % n]).count();
    if new.len() != n || changed.iter().filter(|c| **c).count() != count {
        return vec![];
    }
    let sign_of = |v: &[Node]| {
        if geom::area(&flat(v).0) >= 0.0 {
            1.0
        } else {
            -1.0
        }
    };
    let sign = sign_of(old);
    let run = sub(old[(first + count) % n].p, old[first].p);
    let up = mul(norm([run[1], -run[0]]), sign);
    let axis = if up[0].abs() > up[1].abs() {
        [up[0].signum(), 0.0]
    } else {
        [0.0, up[1].signum()]
    };
    // A corner of a panel is not the same as a point added on an edge.
    let corner = (1..count).any(|k| {
        let (a, b) = ways(old, (first + k) % n);
        dot(a, b) < 0.26
    });
    for up in [up, axis] {
        let look = Look {
            along: [-up[1], up[0]],
            up,
        };
        let most = gutter(up) * 1.3 + 0.5;
        let mut out = vec![];
        let mut covered = vec![false; n];
        for (qi, q) in panels.iter().enumerate().filter(|(qi, _)| *qi != i) {
            let v = q.nodes();
            if v.len() > MANY {
                continue;
            }
            let (m, qs) = (v.len(), sign_of(&v));
            let mut mine = vec![false; n];
            let mut ends: Vec<Option<(Hit, Hit, f32)>> = vec![None; m];
            for f in 0..m {
                let chord = mul(norm(sub(v[(f + 1) % m].p, v[f].p)), qs);
                if dot([chord[1], -chord[0]], up) > -0.1 {
                    continue;
                }
                let c = cubic(&v, f);
                let hits: Option<Vec<(Hit, f32)>> = (0..=8)
                    .map(|k| {
                        let p = at(&c, k as f32 / 8.0);
                        look.under(old, sign, p).map(|h| (h, dot(sub(p, h.p), up)))
                    })
                    .collect();
                let Some(hits) = hits else { continue };
                let (lo, hi) = hits
                    .iter()
                    .fold((f32::MAX, f32::MIN), |m, h| (m.0.min(h.1), m.1.max(h.1)));
                if hi - lo > 0.6
                    || lo < -0.3
                    || hi > most
                    || !hits[1..8].iter().any(|h| changed[h.0.e])
                {
                    continue;
                }
                hits[1..8].iter().for_each(|h| mine[h.0.e] = true);
                ends[f] = Some((hits[0].0, hits[8].0, (lo + hi) / 2.0));
            }
            if ends.iter().all(|e| e.is_none())
                || (corner && !(0..n).all(|e| mine[e] || !changed[e]))
            {
                continue;
            }
            // The ends first, then the bend between them.
            let mut to: Vec<P> = v.iter().map(|x| x.p).collect();
            for (f, e) in ends.iter().enumerate() {
                let Some((a, b, _)) = e else { continue };
                for (k, h) in [(f, a), ((f + 1) % m, b)] {
                    to[k] = add(v[k].p, sub(look.after(old, new, h).1, h.p));
                }
            }
            let base = slide(&v, &to);
            let mut ring = vec![];
            for (f, e) in ends.iter().enumerate() {
                let Some((a, b, h)) = e else {
                    ring.push(base[f]);
                    continue;
                };
                let (a, b) = (
                    (a.e, look.after(old, new, a).0),
                    (b.e, look.after(old, new, b).0),
                );
                let same = sign == qs;
                let mut path = walk(new, if same { b } else { a }, if same { a } else { b });
                if same {
                    path.reverse();
                    path.iter_mut().for_each(|p| p.0.reverse());
                }
                if path.is_empty() || path.len() > n {
                    ring.push(base[f]);
                    continue;
                }
                for (k, (c, bent)) in path.iter().enumerate() {
                    let c = c.map(|p| add(p, mul(up, *h)));
                    ring.push(Node {
                        p: if k == 0 { base[f].p } else { c[0] },
                        out: bent.then_some([c[1], c[2]]),
                    });
                }
            }
            let area = geom::area(&flat(&ring).0);
            if area * qs < 16.0 || ring.len() > MANY {
                continue;
            }
            covered.iter_mut().zip(&mine).for_each(|(a, b)| *a |= b);
            out.push((qi, ring));
        }
        if !out.is_empty() && (count == 1 || (0..n).all(|e| covered[e] || !changed[e])) {
            return out;
        }
    }
    vec![]
}

/// Pieces of the outline from one place to another, following the order of points.
fn walk(v: &[Node], from: (usize, f32), to: (usize, f32)) -> Vec<(Cubic, bool)> {
    let n = v.len();
    let mut out = vec![];
    let mut add = |e: usize, a: f32, b: f32| {
        let c = part(&cubic(v, e), a, b);
        if b > a && len(sub(c[3], c[0])) > 0.05 {
            out.push((c, v[e].out.is_some()));
        }
    };
    if from.0 == to.0 && to.1 >= from.1 {
        add(from.0, from.1, to.1);
        return out;
    }
    add(from.0, from.1, 1.0);
    let mut e = (from.0 + 1) % n;
    while e != to.0 {
        add(e, 0.0, 1.0);
        e = (e + 1) % n;
        if e == from.0 {
            break;
        }
    }
    add(to.0, 0.0, to.1);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Page, Rect};

    fn page(cuts: &[(P, P)]) -> Page {
        let mut p = Page::print("t", 210.0, 297.0);
        (p.gutter_x, p.gutter_y) = (5.0, 5.0);
        cuts.iter()
            .for_each(|(a, b)| assert_eq!(geom::knife(&mut p, *a, *b), 1));
        p
    }

    fn edge(k: &Panel, side: P) -> usize {
        (0..k.poly.len())
            .find(|&i| dot(geom::edge_normal(&k.poly, i), side) > 0.9)
            .unwrap()
    }

    fn gap(a: &Panel, b: &Panel) -> (f32, f32) {
        a.poly
            .iter()
            .filter(|p| p[1] > 90.0 && p[0] > 20.0 && p[0] < 190.0)
            .map(|p| geom::dist_to_poly(&b.poly, *p))
            .fold((f32::MAX, 0.0), |m, d| (m.0.min(d), m.1.max(d)))
    }

    #[test]
    fn arcs_survive_flattening_and_moving() {
        let mut k = Panel::new(Rect::new(10.0, 10.0, 110.0, 60.0).poly());
        let v = bend(&k.nodes(), 1, 0.4, [15.0, 3.0], 0.0);
        k.set_nodes(&v);
        assert_eq!(
            (k.arcs.len(), k.corners().len(), k.poly.len()),
            (1, 4, 3 + STEPS)
        );
        crate::aim::shift(&mut k, [300.0, 7.0]);
        for (a, b) in k.nodes().iter().zip(&v) {
            assert!(len(sub(sub(a.p, b.p), [300.0, 7.0])) < 1e-3);
            if let (Some(x), Some(y)) = (a.out, b.out) {
                assert!((0..2).all(|i| len(sub(sub(x[i], y[i]), [300.0, 7.0])) < 1e-2));
            }
        }
        assert_eq!(k.nodes().iter().filter(|n| n.out.is_some()).count(), 1);
    }

    #[test]
    fn splitting_keeps_the_shape_and_removing_undoes_it() {
        let k = Panel::new(Rect::new(10.0, 10.0, 110.0, 60.0).poly());
        let v = bend(&k.nodes(), 0, 0.5, [0.0, -20.0], 0.0);
        let mut w = v.clone();
        let i = split(&mut w, 0, 0.5);
        assert!(smooth(&w, i) && !smooth(&w, 0));
        assert!((geom::area(&flat(&v).0) - geom::area(&flat(&w).0)).abs() < 2.0);
        assert!(remove(&mut w, i));
        for (a, b) in cubic(&v, 0).iter().zip(cubic(&w, 0)) {
            assert!(len(sub(*a, b)) < 0.1, "{a:?} {b:?}");
        }
        set_smooth(&mut w, 1, true);
        assert!(smooth(&w, 1));
        set_smooth(&mut w, 1, false);
        assert!(!smooth(&w, 1));
    }

    #[test]
    fn neighbours_bend_with_the_edge() {
        let mut p = page(&[
            ([0.0, 100.0], [210.0, 100.0]),
            ([100.0, 105.0], [100.0, 290.0]),
        ]);
        let g = |p: &Page, i: usize, new: &[Node]| {
            let old = p.panels[i].nodes();
            follow(&p.panels, i, &old, new, |n| geom::gutter_for(p, n))
        };
        // The upper panel bulges down and both lower ones give way.
        let e = edge(&p.panels[0], [0.0, 1.0]);
        let new = bend(&p.panels[0].nodes(), e, 0.5, [0.0, 25.0], 0.0);
        let f = g(&p, 0, &new);
        assert_eq!(f.len(), 2);
        p.panels[0].set_nodes(&new);
        f.into_iter().for_each(|(i, v)| p.panels[i].set_nodes(&v));
        for i in [1, 2] {
            assert!(
                p.panels[i]
                    .poly
                    .iter()
                    .all(|v| !geom::contains(&p.panels[0].poly, *v))
            );
            assert!(p.panels[i].bbox().y0 > 102.0, "{:?}", p.panels[i].bbox());
        }
        // Going back to a straight line straightens the neighbours.
        let mut back = p.panels[0].nodes();
        back[e].out = None;
        let f = g(&p, 0, &back);
        assert_eq!(f.len(), 2);
        p.panels[0].set_nodes(&back);
        f.into_iter().for_each(|(i, v)| p.panels[i].set_nodes(&v));
        for i in [1, 2] {
            assert!(
                (p.panels[i].bbox().y0 - 102.5).abs() < 0.3
                    && p.panels[i].nodes().iter().all(|n| n.out.is_none()),
                "{:?}",
                p.panels[i].nodes()
            );
        }
    }

    #[test]
    fn a_new_point_takes_the_neighbour_along_but_a_corner_does_not() {
        let mut p = page(&[([0.0, 100.0], [210.0, 100.0])]);
        let e = edge(&p.panels[0], [0.0, 1.0]);
        for d in [[0.0, 20.0], [15.0, 10.0], [-30.0, -40.0]] {
            let mut old = p.panels[0].nodes();
            let i = if old.len() == 4 {
                split(&mut old, e, 0.5)
            } else {
                e + 1
            };
            let mut to: Vec<P> = old.iter().map(|n| n.p).collect();
            to[i] = add(to[i], d);
            let new = slide(&old, &to);
            let f = follow(&p.panels, 0, &old, &new, |n| geom::gutter_for(&p, n));
            assert_eq!(f.len(), 1, "{d:?}");
            p.panels[0].set_nodes(&new);
            f.into_iter().for_each(|(i, v)| p.panels[i].set_nodes(&v));
            assert_eq!(p.panels[1].poly.len(), 5);
            let (a, b) = gap(&p.panels[0], &p.panels[1]);
            assert!(a > 3.5 && b < 5.2, "{a} {b}");
        }
        let old = p.panels[0].nodes();
        let mut to: Vec<P> = old.iter().map(|n| n.p).collect();
        to[e] = add(to[e], [-8.0, 6.0]);
        assert!(
            follow(&p.panels, 0, &old, &slide(&old, &to), |n| geom::gutter_for(
                &p, n
            ))
            .is_empty()
        );
    }

    #[test]
    fn knife_cuts_curved_panels() {
        let mut p = page(&[]);
        let v = bend(&p.panels[0].nodes(), 0, 0.5, [0.0, 30.0], 0.0);
        p.panels[0].set_nodes(&v);
        let whole = geom::area(&p.panels[0].poly).abs();
        assert_eq!(geom::knife(&mut p, [80.0, 0.0], [80.0, 297.0]), 1);
        let sum: f32 = p.panels.iter().map(|k| geom::area(&k.poly).abs()).sum();
        assert!((whole - sum - 5.0 * 255.0).abs() < 60.0, "{whole} {sum}");
        assert!(
            p.panels
                .iter()
                .all(|k| k.arcs.len() == 1 && k.corners().len() == 4)
        );
        assert_eq!(
            geom::knife_shaped(
                &mut p,
                [0.0, 180.0],
                [210.0, 180.0],
                geom::Cut::Wave,
                &|_| None
            ),
            2
        );
        assert_eq!(p.panels.iter().map(|k| k.arcs.len()).sum::<usize>(), 2);
    }

    #[test]
    fn dense_shapes_turn_into_few_points() {
        for name in geom::SHAPES {
            let k = Panel::new(geom::shape(name, Rect::new(20.0, 20.0, 140.0, 110.0)));
            let v = k.edit_nodes();
            assert!(v.len() <= MANY, "{name}: {}", v.len());
            let (a, b) = (geom::area(&k.poly), geom::area(&flat(&v).0));
            assert!((a - b).abs() < a.abs() * 0.01, "{name}: {a} {b}");
            assert!(
                k.poly.iter().all(|p| (0..v.len())
                    .map(|e| nearest(&v, e, *p).0)
                    .fold(f32::MAX, f32::min)
                    < 0.6),
                "{name}"
            );
        }
        for h in [90.0, 45.0, 180.0] {
            assert_eq!(
                Panel::new(geom::shape("Circle", Rect::new(0.0, 0.0, 90.0, h)))
                    .edit_nodes()
                    .len(),
                4
            );
        }
    }

    #[test]
    fn rounding_keeps_the_arc() {
        let mut k = Panel::new(Rect::new(10.0, 10.0, 110.0, 60.0).poly());
        let v = bend(&k.nodes(), 0, 0.5, [0.0, -20.0], 0.0);
        k.set_nodes(&v);
        k.radius = 6.0;
        let o = k.outline();
        assert!((geom::bbox(&o).y0 - k.bbox().y0).abs() < 0.2);
        assert!(
            k.corners()
                .iter()
                .all(|c| o.iter().all(|p| len(sub(*p, *c)) > 0.5))
        );
        assert!(geom::area(&o).abs() < geom::area(&k.poly).abs());
    }

    #[test]
    fn edges_move_together_with_their_arcs() {
        let mut p = page(&[([0.0, 100.0], [210.0, 100.0])]);
        let v = bend(
            &p.panels[0].nodes(),
            edge(&p.panels[0], [0.0, -1.0]),
            0.5,
            [0.0, 20.0],
            0.0,
        );
        p.panels[0].set_nodes(&v);
        let c = p.panels[0].corners();
        let e = (0..4).find(|&i| geom::edge_normal(&c, i)[1] > 0.9).unwrap();
        let g = geom::linked_edges(&p, (0, e));
        assert_eq!(g.len(), 2);
        for (i, v) in geom::move_edges(&p.panels.clone(), &g, 12.0).unwrap() {
            p.panels[i].set_corners(v);
        }
        assert_eq!(p.panels[0].arcs.len(), 1);
        assert!((p.panels[1].bbox().y0 - p.panels[0].bbox().y1 - 5.0).abs() < 0.01);
    }
}
