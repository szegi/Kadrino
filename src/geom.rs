//! Panel geometry: cutting with the knife, moving edges while keeping the gutters.
use crate::curve::{self, Node};
use crate::model::{Kind, P, Page, Panel, Rect, new_id};

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn mul(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k]
}
pub fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn cross(a: P, b: P) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn len(a: P) -> f32 {
    a[0].hypot(a[1])
}
pub fn norm(a: P) -> P {
    let l = len(a);
    if l < 1e-9 {
        [1.0, 0.0]
    } else {
        mul(a, 1.0 / l)
    }
}
pub fn lerp(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

pub fn bbox(poly: &[P]) -> Rect {
    let mut r = Rect::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in poly {
        r = Rect::new(
            r.x0.min(p[0]),
            r.y0.min(p[1]),
            r.x1.max(p[0]),
            r.y1.max(p[1]),
        );
    }
    r
}

/// Signed area; positive for clockwise order on screen.
pub fn area(poly: &[P]) -> f32 {
    (0..poly.len())
        .map(|i| cross(poly[i], poly[(i + 1) % poly.len()]))
        .sum::<f32>()
        / 2.0
}

pub fn centroid(poly: &[P]) -> P {
    let a = area(poly);
    if a.abs() < 1e-6 {
        return bbox(poly).center();
    }
    let mut c = [0.0, 0.0];
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        c = add(c, mul(add(p, q), cross(p, q)));
    }
    mul(c, 1.0 / (6.0 * a))
}

pub fn contains(poly: &[P], p: P) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn dist_to_segment(p: P, a: P, b: P) -> f32 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
    len(sub(p, lerp(a, b, t)))
}

/// Removes repeated and collinear vertices.
fn clean(poly: Vec<P>) -> Vec<P> {
    let mut v: Vec<P> = Vec::with_capacity(poly.len());
    for p in poly {
        if v.last().is_none_or(|q| len(sub(p, *q)) > 1e-3) {
            v.push(p);
        }
    }
    while v.len() > 1 && len(sub(v[0], v[v.len() - 1])) <= 1e-3 {
        v.pop();
    }
    let n = v.len();
    if n < 4 {
        return v;
    }
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
            cross(norm(sub(b, a)), norm(sub(c, b))).abs() > 1e-4 || dot(sub(b, a), sub(c, b)) < 0.0
        })
        .map(|i| v[i])
        .collect()
}

/// Gutter width for an edge with normal `n` (a slant gives a value in between).
pub fn gutter_for(page: &Page, n: P) -> f32 {
    let (x, y) = (n[0] * n[0], n[1] * n[1]);
    (page.gutter_x * x + page.gutter_y * y) / (x + y).max(1e-6)
}

fn big_enough(p: &[P]) -> bool {
    p.len() >= 3 && area(p).abs() > 9.0 && bbox(p).w().min(bbox(p).h()) > 2.0
}

/// Splits a panel along line a-b, leaving a gutter `g`. A panel with a notch may give
/// several separate parts on one side.
fn split_panel(k: &Panel, a: P, b: P, g: f32) -> Option<[Vec<Vec<Node>>; 2]> {
    let d = norm(sub(b, a));
    let n = [-d[1], d[0]];
    let v = k.nodes();
    let both = [-1.0, 1.0].map(|s| {
        let mut all = curve::clip(&v, add(a, mul(n, s * g / 2.0)), mul(n, s));
        all.retain(|v| big_enough(&curve::flat(v).0));
        all
    });
    both.iter().all(|v| !v.is_empty()).then_some(both)
}

/// Whether the cut goes through any panel, even if a part would come out too narrow.
pub fn crosses(page: &Page, a: P, b: P) -> bool {
    len(sub(b, a)) >= 2.0
        && page.panels.iter().any(|k| {
            let (inside, full) = chord(&k.poly, a, b);
            full > 0.0 && inside > full * 0.35
        })
}

/// Whether an edge can be grabbed. Teeth and waves left by the knife do not count, long sides do.
pub fn movable(poly: &[P], i: usize) -> bool {
    if poly.len() <= 12 {
        return true;
    }
    let d = sub(poly[(i + 1) % poly.len()], poly[i]);
    let b = bbox(poly);
    let u = norm(d);
    len(d) >= 0.4 * (b.w() * u[0].abs() + b.h() * u[1].abs())
}

/// Whether the outline crosses itself.
pub fn crossed(poly: &[P]) -> bool {
    let n = poly.len();
    let side = |a: P, b: P, c: P| cross(sub(b, a), sub(c, a));
    let edge = |i: usize| (poly[i], poly[(i + 1) % n]);
    let left = |i: usize| edge(i).0[0].min(edge(i).1[0]);
    // From left to right, so only edges over the same stretch are compared.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| left(i).total_cmp(&left(j)));
    order.iter().enumerate().any(|(k, &i)| {
        let (a, b) = edge(i);
        let (right, y0, y1) = (a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1]));
        order[k + 1..]
            .iter()
            .take_while(|&&j| left(j) <= right)
            .filter(|&&j| (i + 1) % n != j && (j + 1) % n != i)
            .any(|&j| {
                let (c, d) = edge(j);
                if c[1].min(d[1]) > y1 || c[1].max(d[1]) < y0 {
                    return false;
                }
                side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
            })
    })
}

/// Length of segment a-b inside the polygon and length of the whole chord.
fn chord(poly: &[P], a: P, b: P) -> (f32, f32) {
    let d = norm(sub(b, a));
    let total = len(sub(b, a));
    let mut ts: Vec<f32> = vec![];
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let e = sub(q, p);
        let den = cross(d, e);
        if den.abs() < 1e-9 {
            continue;
        }
        let t = cross(sub(p, a), e) / den;
        let u = cross(sub(p, a), d) / den;
        if (0.0..1.0).contains(&u) {
            ts.push(t);
        }
    }
    ts.sort_by(f32::total_cmp);
    let mut inside = 0.0;
    let mut full = 0.0;
    for c in ts.as_chunks::<2>().0 {
        full += c[1] - c[0];
        inside += (c[1].min(total) - c[0].max(0.0)).max(0.0);
    }
    (inside, full)
}

/// Straightens a cut that is almost level or upright.
pub fn straighten(a: P, b: P, tolerance_deg: f32) -> P {
    let d = sub(b, a);
    let t = tolerance_deg.to_radians().tan();
    if d[1].abs() < d[0].abs() * t {
        [b[0], a[1]]
    } else if d[0].abs() < d[1].abs() * t {
        [a[0], b[1]]
    } else {
        b
    }
}

/// Cuts with the knife all panels that segment a-b goes through.
/// The cut drawing shows in both parts, as on paper. A balloon, a text and
/// a character leaving the frame go where their centre lies.
pub fn knife(page: &mut Page, a: P, b: P) -> usize {
    knife_keeping(page, a, b, &|_| None)
}

/// Shape of the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Straight,
    Bolt,
    Wave,
    Torn,
}

impl Cut {
    pub const ALL: [(Cut, &'static str); 4] = [
        (Cut::Straight, "Straight cut"),
        (Cut::Bolt, "Lightning"),
        (Cut::Wave, "Wave"),
        (Cut::Torn, "Tear"),
    ];

    /// Deviation from the straight line at `t` in mm, from -1 to 1.
    fn bend(self, t: f32) -> f32 {
        match self {
            Cut::Straight => 0.0,
            Cut::Bolt => 4.0 * ((t / 24.0).rem_euclid(1.0) - 0.5).abs() - 1.0,
            Cut::Wave => (t / 32.0 * std::f32::consts::TAU).sin(),
            Cut::Torn => noise((t / 2.5).round() as i32 as u32, 11) * 1.4 - 0.7,
        }
    }
}

/// Bends the edges lying along the cut. Both sides get the same
/// points, so the gap between the panels stays even.
fn wavy(poly: &[Node], a: P, d: P, g: f32, cut: Cut) -> Vec<Node> {
    let n = [-d[1], d[0]];
    let (step, high) = match cut {
        Cut::Straight => return poly.to_vec(),
        Cut::Bolt => (12.0, 4.0),
        Cut::Wave => (2.0, 3.0),
        Cut::Torn => (2.5, 1.8),
    };
    let side = |p: P| dot(sub(p, a), n).abs() - g / 2.0;
    let mut out = vec![];
    for i in 0..poly.len() {
        let (p, q) = (poly[i].p, poly[(i + 1) % poly.len()].p);
        out.push(poly[i]);
        if poly[i].out.is_some() {
            continue;
        }
        let (tp, tq) = (dot(sub(p, a), d), dot(sub(q, a), d));
        if side(p).abs() > 0.02 || side(q).abs() > 0.02 || (tq - tp).abs() < step {
            continue;
        }
        let (lo, hi) = (tp.min(tq), tp.max(tq));
        let mut ts: Vec<f32> = ((lo / step).ceil() as i32..=(hi / step).floor() as i32)
            .map(|k| k as f32 * step)
            .filter(|t| t - lo > 0.5 && hi - t > 0.5)
            .collect();
        if tq < tp {
            ts.reverse();
        }
        for t in ts {
            // Near the ends the bend fades so that it does not leave the panel.
            let soft = ((t - lo).min(hi - t) / 6.0).min(1.0);
            out.push(Node {
                p: add(
                    lerp(p, q, (t - tp) / (tq - tp)),
                    mul(n, cut.bend(t) * high * soft),
                ),
                out: None,
            });
        }
    }
    out
}

/// A knife with the chosen blade shape.
pub fn knife_shaped(
    page: &mut Page,
    a: P,
    b: P,
    cut: Cut,
    size: &dyn Fn(&str) -> Option<P>,
) -> usize {
    let old: std::collections::HashSet<u64> = page.panels.iter().map(|k| k.id).collect();
    let before: std::collections::HashMap<u64, Vec<P>> =
        page.panels.iter().map(|k| (k.id, k.poly.clone())).collect();
    let n = knife_keeping(page, a, b, size);
    if n > 0 && cut != Cut::Straight {
        let d = norm(sub(b, a));
        let g = gutter_for(page, [-d[1], d[0]]);
        for k in page
            .panels
            .iter_mut()
            .filter(|k| !old.contains(&k.id) || before.get(&k.id).is_some_and(|p| *p != k.poly))
        {
            let whole = k.bbox();
            let v = wavy(&k.nodes(), a, d, g, cut);
            k.set_nodes(&v);
            // Bending makes the panel a few millimetres bigger; the background should stay in place.
            keep_fills(k, whole, size);
        }
    }
    n
}

/// A cut on the canvas. On a Webtoon strip the gap is wide, so instead of cutting
/// it out of the drawing, the lower part and everything below moves down.
pub fn slice(page: &mut Page, a: P, b: P, cut: Cut, size: &dyn Fn(&str) -> Option<P>) -> usize {
    let (a, b) = if a[0] <= b[0] { (a, b) } else { (b, a) };
    let d = norm(sub(b, a));
    if page.kind != crate::model::PageKind::Webtoon || d[0] < d[1].abs() {
        return knife_shaped(page, a, b, cut, size);
    }
    let old: std::collections::HashMap<u64, Vec<P>> =
        page.panels.iter().map(|k| (k.id, k.poly.clone())).collect();
    let g = [page.gutter_x, page.gutter_y];
    (page.gutter_x, page.gutter_y) = (0.0, 0.0);
    let n = knife_shaped(page, a, b, cut, size);
    [page.gutter_x, page.gutter_y] = g;
    let below = |k: &Panel| {
        old.get(&k.id).is_none_or(|p| *p != k.poly) && cross(d, sub(centroid(&k.poly), a)) > 0.0
    };
    let low: Vec<u64> = page
        .panels
        .iter()
        .filter(|k| below(k))
        .map(|k| k.id)
        .collect();
    if low.is_empty() {
        return n;
    }
    let loose: Vec<u64> = page
        .objects
        .iter()
        .filter(|o| {
            page.panels
                .iter()
                .any(|k| low.contains(&k.id) && contains(&k.poly, o.pos))
        })
        .map(|o| o.id)
        .collect();
    let end = page
        .panels
        .iter()
        .filter(|k| low.contains(&k.id))
        .map(|k| k.bbox().y1)
        .fold(f32::MIN, f32::max);
    crate::aim::make_room(page, end, g[1]);
    page.panels
        .iter_mut()
        .filter(|k| low.contains(&k.id))
        .for_each(|k| crate::aim::shift(k, [0.0, g[1]]));
    page.objects
        .iter_mut()
        .filter(|o| loose.contains(&o.id))
        .for_each(|o| o.pos[1] += g[1]);
    n
}

/// Like `knife`, but the background changes neither place nor size: the function gives
/// the dimensions of the image with the given id.
pub fn knife_keeping(page: &mut Page, a: P, b: P, size: &dyn Fn(&str) -> Option<P>) -> usize {
    if len(sub(b, a)) < 2.0 {
        return 0;
    }
    let d = norm(sub(b, a));
    let g = gutter_for(page, [-d[1], d[0]]);
    let mut out = Vec::with_capacity(page.panels.len() + 1);
    let mut cuts = 0;
    for p in std::mem::take(&mut page.panels) {
        let (inside, full) = chord(&p.poly, a, b);
        let halves = (inside > full * 0.35)
            .then(|| split_panel(&p, a, b, g))
            .flatten();
        let Some([l, r]) = halves else {
            out.push(p);
            continue;
        };
        cuts += 1;
        let whole = p.bbox();
        let mut parts: Vec<Vec<Node>> = l.into_iter().chain(r).collect();
        if let [a, b] = &parts[..] {
            let (a, b) = order_pair(a.clone(), b.clone());
            parts = vec![a, b];
        }
        let polys: Vec<Vec<P>> = parts.iter().map(|v| curve::flat(v).0).collect();
        for (i, v) in parts.iter().enumerate() {
            let mut q = p.clone();
            q.set_nodes(v);
            for l in &mut q.layers {
                l.objects.retain(|o| {
                    let home = (0..polys.len()).min_by(|a, b| {
                        dist_to_poly(&polys[*a], o.pos).total_cmp(&dist_to_poly(&polys[*b], o.pos))
                    });
                    o.fills_panel()
                        || home == Some(i)
                        || (split_by_knife(o) && share(o, &polys[i]) > 0.12)
                });
            }
            if i > 0 {
                q.id = new_id();
                q.objects_mut().for_each(|o| o.id = new_id());
            }
            keep_fills(&mut q, whole, size);
            out.push(q);
        }
    }
    page.panels = out;
    cuts
}

fn split_by_knife(o: &crate::model::Object) -> bool {
    o.pop == crate::model::Pop::None
        && matches!(
            o.kind,
            Kind::Image(_) | Kind::Character(_) | Kind::Stroke(_) | Kind::Solid(_)
        )
}

/// What part of the object lies inside the outline.
fn share(o: &crate::model::Object, poly: &[P]) -> f32 {
    let n = 12;
    let at = |i: usize| (i as f32 + 0.5) / n as f32 - 0.5;
    let inside = (0..n * n)
        .filter(|i| {
            contains(
                poly,
                o.to_page([at(i % n) * o.size[0], at(i / n) * o.size[1]]),
            )
        })
        .count();
    inside as f32 / (n * n) as f32
}

/// The background and tones of a part of the panel stay where they were in the whole panel.
fn keep_fills(k: &mut Panel, whole: Rect, size: &dyn Fn(&str) -> Option<P>) {
    let now = k.bbox();
    for o in k.objects_mut() {
        let flip = o.flip;
        match &mut o.kind {
            Kind::Tone(t) if t.area.len() > 2 => {
                let ring = t.outline(whole);
                t.set_outline(&ring, now);
            }
            Kind::Image(i) if i.tile.is_some() => i.keep_tiles(whole, now),
            Kind::Image(i) if i.fill => {
                let Some(s) = size(&i.asset) else { continue };
                let side = |x: f32| if flip { 1.0 - x } else { x };
                let r = crate::scene::cover(
                    crate::scene::tilted(whole, i.turn),
                    s,
                    [side(i.focus[0]), i.focus[1]],
                    i.zoom,
                );
                let (c, w) = (now.center(), whole.center());
                i.zoom = r.w()
                    / crate::scene::cover(crate::scene::tilted(now, i.turn), s, [0.5, 0.5], 1.0)
                        .w()
                        .max(0.01);
                // The new panel centre in the turned image's own frame.
                let (sn, cs) = (-i.turn).to_radians().sin_cos();
                let d = [c[0] - w[0], c[1] - w[1]];
                let at = [w[0] + d[0] * cs - d[1] * sn, w[1] + d[0] * sn + d[1] * cs];
                i.focus = [side((at[0] - r.x0) / r.w()), (at[1] - r.y0) / r.h()];
            }
            _ => {}
        }
    }
}

fn order_pair(l: Vec<Node>, r: Vec<Node>) -> (Vec<Node>, Vec<Node>) {
    let (a, b) = (centroid(&curve::flat(&l).0), centroid(&curve::flat(&r).0));
    let vertical = (a[1] - b[1]).abs() > (a[0] - b[0]).abs();
    let l_first = if vertical { a[1] < b[1] } else { a[0] < b[0] };
    if l_first { (l, r) } else { (r, l) }
}

pub fn dist_to_poly(poly: &[P], p: P) -> f32 {
    if contains(poly, p) {
        return 0.0;
    }
    (0..poly.len())
        .map(|i| dist_to_segment(p, poly[i], poly[(i + 1) % poly.len()]))
        .fold(f32::MAX, f32::min)
}

/// Normal of edge `i` pointing outwards.
pub fn edge_normal(poly: &[P], i: usize) -> P {
    let d = norm(sub(poly[(i + 1) % poly.len()], poly[i]));
    let n = [d[1], -d[0]];
    if area(poly) >= 0.0 { n } else { mul(n, -1.0) }
}

/// Moves edges outwards by the given amounts; vertices slide along the
/// neighbouring edges. None when the panel would turn over or vanish.
pub fn offset_edges(poly: &[P], offs: &[f32]) -> Option<Vec<P>> {
    let n = poly.len();
    if offs.iter().all(|o| o.abs() < 1e-6) {
        return Some(poly.to_vec());
    }
    if n > 12 {
        return stretch(poly, offs);
    }
    let normals: Vec<P> = (0..n).map(|i| edge_normal(poly, i)).collect();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let h = (i + n - 1) % n;
        let (n0, n1) = (normals[h], normals[i]);
        let den = cross(n0, n1);
        let v = poly[i];
        // Looking for d such that d·n0 = offs[h] and d·n1 = offs[i].
        let d = if den.abs() < 0.02 {
            mul(n1, (offs[h] + offs[i]) / 2.0)
        } else {
            [
                (offs[h] * n1[1] - offs[i] * n0[1]) / den,
                (offs[i] * n0[0] - offs[h] * n1[0]) / den,
            ]
        };
        out.push(add(v, d));
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (old, new) = (sub(poly[j], poly[i]), sub(out[j], out[i]));
        if dot(old, new) <= 0.0 {
            return None;
        }
    }
    let b = bbox(&out);
    (area(&out) * area(poly) > 0.0 && area(&out).abs() > 16.0 && b.w() > 4.0 && b.h() > 4.0)
        .then_some(out)
}

/// A panel with teeth or a wave: the moved side pulls the outline, the other end stands still.
/// The outer bands travel whole, so a notch at the side keeps its shape.
fn stretch(poly: &[P], offs: &[f32]) -> Option<Vec<P>> {
    let mut out = poly.to_vec();
    for (i, o) in offs.iter().enumerate().filter(|(_, o)| o.abs() > 1e-6) {
        let n = edge_normal(poly, i);
        let (lo, hi) = poly
            .iter()
            .map(|p| dot(*p, n))
            .fold((f32::MAX, f32::MIN), |m, v| (m.0.min(v), m.1.max(v)));
        if (hi - lo) * 0.6 + o < (hi - lo) * 0.05 {
            return None;
        }
        for (p, q) in out.iter_mut().zip(poly) {
            let f = (dot(*q, n) - lo) / (hi - lo).max(1e-6);
            *p = add(*p, mul(n, o * ((f - 0.2) / 0.6).clamp(0.0, 1.0)));
        }
    }
    let b = bbox(&out);
    (area(&out) * area(poly) > 0.0 && area(&out).abs() > 16.0 && b.w() > 4.0 && b.h() > 4.0)
        .then_some(out)
}

pub type EdgeRef = (usize, usize);

/// Edges of other panels lying opposite, across the gutter.
fn facing(panels: &[Panel], gutter: impl Fn(P) -> f32, (pi, ei): EdgeRef) -> Vec<EdgeRef> {
    let poly = &panels[pi].corners();
    if !movable(poly, ei) {
        return vec![];
    }
    let n = edge_normal(poly, ei);
    let (a, b) = (poly[ei], poly[(ei + 1) % poly.len()]);
    let t = norm(sub(b, a));
    let span = len(sub(b, a));
    let g = gutter(n);
    let mut out = vec![];
    for (qi, q) in panels.iter().enumerate() {
        let q = q.corners();
        if qi == pi {
            continue;
        }
        for fi in (0..q.len()).filter(|i| movable(&q, *i)) {
            if dot(edge_normal(&q, fi), n) > -0.995 {
                continue;
            }
            let (c, d) = (q[fi], q[(fi + 1) % q.len()]);
            let dist = dot(sub(lerp(c, d, 0.5), a), n);
            if dist < -0.05 || dist > g * 1.3 + 0.5 {
                continue;
            }
            let (u, v) = (dot(sub(c, a), t), dot(sub(d, a), t));
            if u.max(v).min(span) - u.min(v).max(0.0) > 0.5 {
                out.push((qi, fi));
            }
        }
    }
    out
}

/// The whole group of edges that have to move together. `true` means the side of
/// the grabbed edge, `false` the opposite one.
pub fn linked_edges(page: &Page, start: EdgeRef) -> Vec<(EdgeRef, bool)> {
    let mut group = vec![(start, true)];
    let mut i = 0;
    while i < group.len() {
        let (e, side) = group[i];
        for f in facing(&page.panels, |n| gutter_for(page, n), e) {
            if !group.iter().any(|(x, _)| *x == f) {
                group.push((f, !side));
            }
        }
        i += 1;
    }
    group
}

/// New panel shapes after moving a group of edges by `d` outwards from
/// the grabbed panel. Always counted from the starting shapes.
pub fn move_edges(
    orig: &[Panel],
    group: &[(EdgeRef, bool)],
    d: f32,
) -> Option<Vec<(usize, Vec<P>)>> {
    let mut offs: std::collections::BTreeMap<usize, Vec<f32>> = Default::default();
    for ((pi, ei), same) in group {
        offs.entry(*pi)
            .or_insert_with(|| vec![0.0; orig[*pi].corners().len()])[*ei] =
            if *same { d } else { -d };
    }
    offs.into_iter()
        .map(|(pi, o)| Some((pi, offset_edges(&orig[pi].corners(), &o)?)))
        .collect()
}

/// Changes gutter widths on the whole page, keeping the layout.
pub fn set_gutters(page: &mut Page, gx: f32, gy: f32) {
    if page.kind != crate::model::PageKind::Webtoon && crate::fit::shaped(&page.panels) {
        // The places in the layout move, and the outlines are worked out from them.
        let mut plain = page.clone();
        plain.panels = crate::fit::homes(&page.panels);
        set_gutters(&mut plain, gx, gy);
        (page.gutter_x, page.gutter_y) = (plain.gutter_x, plain.gutter_y);
        crate::fit::rehome(page, &plain.panels);
        return;
    }
    let mut gy = gy;
    if page.kind == crate::model::PageKind::Webtoon {
        // On a strip the panels keep their height and move down.
        crate::aim::pace(page, gy);
        gy = page.gutter_y;
    }
    let new = |n: P| (gx * n[0] * n[0] + gy * n[1] * n[1]) / dot(n, n);
    let mut polys = vec![];
    for (pi, p) in page.panels.iter().enumerate() {
        let poly = p.corners();
        let offs: Vec<f32> = (0..poly.len())
            .map(|ei| {
                if facing(&page.panels, |n| gutter_for(page, n), (pi, ei)).is_empty() {
                    return 0.0;
                }
                let n = edge_normal(&poly, ei);
                (gutter_for(page, n) - new(n)) / 2.0
            })
            .collect();
        match offset_edges(&poly, &offs) {
            Some(v) => polys.push(v),
            None => return,
        }
    }
    for (p, v) in page.panels.iter_mut().zip(polys) {
        let was = p.clone();
        p.set_corners(v);
        p.hold_stamps(&was);
    }
    page.gutter_x = gx;
    page.gutter_y = gy;
}

/// Sides of a panel: top, right, bottom, left.
pub const SIDES: [(P, &str); 4] = [
    ([0.0, -1.0], "Top edge"),
    ([1.0, 0.0], "Right edge"),
    ([0.0, 1.0], "Bottom edge"),
    ([-1.0, 0.0], "Left edge"),
];

/// Pulls the given side of the panel out to the bleed line.
pub fn extend_to_bleed(page: &mut Page, id: u64, side: P) -> bool {
    if crate::fit::shaped(&page.panels) {
        // The place in the layout gets bigger, and the shape with it.
        let mut plain = page.clone();
        plain.panels = crate::fit::homes(&page.panels);
        let done = extend_to_bleed(&mut plain, id, side);
        if done {
            crate::fit::rehome(page, &plain.panels);
        }
        return done;
    }
    let r = page.bleed_rect();
    let Some(p) = page.panel_mut(id) else {
        return false;
    };
    let poly = p.corners();
    let offs: Vec<f32> = (0..poly.len())
        .map(|i| {
            if !movable(&poly, i) || dot(edge_normal(&poly, i), side) < 0.98 {
                return 0.0;
            }
            let m = lerp(poly[i], poly[(i + 1) % poly.len()], 0.5);
            if side[0] > 0.5 {
                r.x1 - m[0]
            } else if side[0] < -0.5 {
                m[0] - r.x0
            } else if side[1] > 0.5 {
                r.y1 - m[1]
            } else {
                m[1] - r.y0
            }
        })
        .collect();
    match offset_edges(&poly, &offs) {
        Some(v) if offs.iter().any(|o| o.abs() > 1e-3) => {
            let was = p.clone();
            p.set_corners(v);
            p.hold_stamps(&was);
            true
        }
        _ => false,
    }
}

/// Convex hull, used when joining panels.
pub fn hull(mut pts: Vec<P>) -> Vec<P> {
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let half = |it: &mut dyn Iterator<Item = P>| {
        let mut h: Vec<P> = vec![];
        for p in it {
            while h.len() > 1
                && cross(sub(h[h.len() - 1], h[h.len() - 2]), sub(p, h[h.len() - 1])) <= 1e-4
            {
                h.pop();
            }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut lo = half(&mut pts.iter().copied());
    lo.extend(half(&mut pts.iter().rev().copied()));
    clean(lo)
}

/// Joins panels into one, moving the contents layer by layer.
/// Whether every selected panel can be reached from the others through shared edges.
pub fn neighbours(page: &Page, ids: &[u64]) -> bool {
    let b: Vec<crate::model::Rect> = page
        .panels
        .iter()
        .filter(|p| ids.contains(&p.id))
        .map(|p| p.bbox())
        .collect();
    let near = |a: &crate::model::Rect, b: &crate::model::Rect| {
        let (x, y) = (
            a.x1.min(b.x1) - a.x0.max(b.x0),
            a.y1.min(b.y1) - a.y0.max(b.y0),
        );
        let gap = |v: f32, g: f32| v > -(g + 3.0);
        (gap(x, page.gutter_x) && y > 1.0) || (gap(y, page.gutter_y) && x > 1.0)
    };
    let mut seen = vec![0];
    let mut i = 0;
    while i < seen.len() {
        for j in 0..b.len() {
            if !seen.contains(&j) && near(&b[seen[i]], &b[j]) {
                seen.push(j);
            }
        }
        i += 1;
    }
    seen.len() >= b.len()
}

/// Common outline of the selected panels. None when it would cover another panel.
pub fn joined(page: &Page, ids: &[u64]) -> Option<Vec<P>> {
    let mine: Vec<&Panel> = page.panels.iter().filter(|p| ids.contains(&p.id)).collect();
    let straight = |k: &Panel| {
        k.arcs.is_empty()
            && (0..k.poly.len()).all(|i| {
                let d = sub(k.poly[(i + 1) % k.poly.len()], k.poly[i]);
                d[0].abs() < 0.01 || d[1].abs() < 0.01
            })
    };
    let ring = if mine.iter().all(|k| straight(k)) {
        union(&mine, [page.gutter_x, page.gutter_y])
    } else {
        None
    };
    let ring = ring.unwrap_or_else(|| hull(mine.iter().flat_map(|p| p.poly.clone()).collect()));
    // An inset already lying on one of the joined panels does no harm.
    let covers = |k: &Panel| {
        let b = k.bbox();
        let at = |i: usize| {
            [
                b.x0 + b.w() * ((i % 9) as f32 + 0.5) / 9.0,
                b.y0 + b.h() * ((i / 9) as f32 + 0.5) / 9.0,
            ]
        };
        let own: Vec<P> = (0..81).map(at).filter(|p| contains(&k.poly, *p)).collect();
        own.iter()
            .filter(|p| contains(&ring, **p) && !mine.iter().any(|m| contains(&m.poly, **p)))
            .count()
            * 20
            > own.len()
    };
    (!page
        .panels
        .iter()
        .filter(|k| !ids.contains(&k.id))
        .any(covers))
    .then_some(ring)
}

/// Union of panels with only level and upright sides, along with the gutters between them.
fn union(all: &[&Panel], g: [f32; 2]) -> Option<Vec<P>> {
    let by = [g[0] / 2.0 + 1.5, g[1] / 2.0 + 1.5];
    let grow = |poly: &[P], s: f32| -> Option<Vec<P>> {
        let offs: Vec<f32> = (0..poly.len())
            .map(|i| {
                if edge_normal(poly, i)[0].abs() > 0.5 {
                    by[0] * s
                } else {
                    by[1] * s
                }
            })
            .collect();
        let v = clean(poly.to_vec());
        if v.len() != poly.len() || v.len() > 12 {
            None
        } else {
            offset_edges(&v, &offs)
        }
    };
    let big: Vec<Vec<P>> = all
        .iter()
        .map(|k| grow(&k.poly, 1.0))
        .collect::<Option<_>>()?;
    let axis = |i: usize| {
        let mut v: Vec<f32> = big.iter().flatten().map(|p| p[i]).collect();
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        v
    };
    let (xs, ys) = (axis(0), axis(1));
    let (w, h) = (xs.len() as isize - 1, ys.len() as isize - 1);
    let full = |x: isize, y: isize| {
        x >= 0 && y >= 0 && x < w && y < h && {
            let (x, y) = (x as usize, y as usize);
            let c = [(xs[x] + xs[x + 1]) / 2.0, (ys[y] + ys[y + 1]) / 2.0];
            big.iter().any(|k| contains(k, c))
        }
    };
    // Walks around the union cell by cell, keeping filled cells on the right hand.
    let y0 = (0..h).find(|y| (0..w).any(|x| full(x, *y)))?;
    let x0 = (0..w).find(|x| full(*x, y0))?;
    let (mut at, mut dir) = ((x0, y0), (1isize, 0isize));
    let mut out = vec![];
    for _ in 0..4 * (w + 1) * (h + 1) {
        out.push([xs[at.0 as usize], ys[at.1 as usize]]);
        at = (at.0 + dir.0, at.1 + dir.1);
        if at == (x0, y0) {
            break;
        }
        // Cells ahead: right and left of the direction.
        let cell = |right: isize| {
            let (rx, ry) = (-dir.1 * right, dir.0 * right);
            let (cx, cy) = (2 * at.0 + dir.0 + rx, 2 * at.1 + dir.1 + ry);
            full((cx - 1).div_euclid(2), (cy - 1).div_euclid(2))
        };
        dir = match (cell(1), cell(-1)) {
            (false, _) => (-dir.1, dir.0),
            (true, false) => dir,
            (true, true) => (dir.1, -dir.0),
        };
    }
    grow(&clean(out), -1.0)
}

/// Removes a panel and lets its neighbours take the free place. False when
/// no neighbour fits there; the page then stays as it was.
pub fn give_place(page: &mut Page, id: u64) -> bool {
    let Some(gone) = page.panel(id).cloned() else {
        return false;
    };
    let b = gone.bbox();
    // One neighbour that together with the panel makes a plain four-sided shape.
    let mut one: Vec<(f32, u64, Vec<P>)> = page
        .panels
        .iter()
        .filter(|k| k.id != id && k.arcs.is_empty())
        .filter(|k| neighbours(page, &[k.id, id]))
        .filter_map(|k| Some((area(&k.poly).abs(), k.id, clean(joined(page, &[k.id, id])?))))
        .filter(|(a, _, ring)| {
            ring.len() == 4 && area(ring).abs() < (a + area(&gone.poly).abs()) * 1.25
        })
        .collect();
    one.sort_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((_, k, ring)) = one.into_iter().next() {
        page.panels.retain(|p| p.id != id);
        page.panel_mut(k).unwrap().set_shape(ring);
        return true;
    }
    // Otherwise a whole row or column of rectangles moves its shared edge.
    let boxy = |k: &Panel| area(&k.poly).abs() > k.bbox().w() * k.bbox().h() * 0.99;
    if !boxy(&gone) {
        return false;
    }
    let near = |a: f32, c: f32, g: f32| (a - c).abs() < g + 1.5;
    for side in 0..4 {
        let row: Vec<(u64, Rect)> = page
            .panels
            .iter()
            .filter(|k| k.id != id && boxy(k))
            .map(|k| (k.id, k.bbox()))
            .filter(|(_, r)| match side {
                0 => near(r.y1, b.y0, page.gutter_y) && r.x0 > b.x0 - 1.0 && r.x1 < b.x1 + 1.0,
                1 => near(r.y0, b.y1, page.gutter_y) && r.x0 > b.x0 - 1.0 && r.x1 < b.x1 + 1.0,
                2 => near(r.x1, b.x0, page.gutter_x) && r.y0 > b.y0 - 1.0 && r.y1 < b.y1 + 1.0,
                _ => near(r.x0, b.x1, page.gutter_x) && r.y0 > b.y0 - 1.0 && r.y1 < b.y1 + 1.0,
            })
            .collect();
        let (have, need, g) = if side < 2 {
            (
                row.iter().map(|r| r.1.w()).sum::<f32>(),
                b.w(),
                page.gutter_x,
            )
        } else {
            (
                row.iter().map(|r| r.1.h()).sum::<f32>(),
                b.h(),
                page.gutter_y,
            )
        };
        if row.is_empty() || have + g * (row.len() - 1) as f32 + 1.5 < need {
            continue;
        }
        page.panels.retain(|p| p.id != id);
        for (k, mut r) in row {
            match side {
                0 => r.y1 = b.y1,
                1 => r.y0 = b.y0,
                2 => r.x1 = b.x1,
                _ => r.x0 = b.x0,
            }
            page.panel_mut(k).unwrap().set_shape(r.poly());
        }
        return true;
    }
    false
}

/// Joins panels into the first one and returns the number of backgrounds and tones that got lost.
pub fn merge(page: &mut Page, ids: &[u64], size: &dyn Fn(&str) -> Option<P>) -> usize {
    let (Some(&first), Some(ring)) = (ids.first(), joined(page, ids)) else {
        return 0;
    };
    let mut moved = vec![];
    page.panels.retain(|p| {
        let gone = p.id != first && ids.contains(&p.id);
        if gone {
            moved.push(p.clone());
        }
        !gone
    });
    let Some(target) = page.panel_mut(first) else {
        return 0;
    };
    let whole = target.bbox();
    target.set_shape(ring);
    let mut lost = 0;
    let mut same = std::collections::HashSet::new();
    for l in moved.into_iter().flat_map(|p| p.layers) {
        for o in l.objects {
            // The same drawing on both sides of a cut comes back whole, not doubled.
            let twin = target.objects().any(|x| match (&x.kind, &o.kind) {
                (Kind::Image(a), Kind::Image(b)) if o.fills_panel() => a.fill && a.asset == b.asset,
                (Kind::Tone(a), Kind::Tone(b)) => a.kind == b.kind && a.color == b.color,
                (a, b) => {
                    a == b && len(sub(x.pos, o.pos)) < 0.05 && x.size == o.size && x.rot == o.rot
                }
            });
            if twin {
                if let Kind::Image(i) = &o.kind {
                    same.insert(i.asset.clone());
                }
            } else if o.fills_panel() {
                lost += 1;
            } else {
                target.layer_mut(&l.name).objects.push(o);
            }
        }
    }
    keep_fills(target, whole, &|a| size(a).filter(|_| same.contains(a)));
    for o in target.objects_mut() {
        if let Kind::Image(i) = &mut o.kind
            && i.fill
            && same.contains(&i.asset)
        {
            i.zoom = i.zoom.max(1.0);
        }
    }
    lost
}

/// Rounds the corners and returns the finished outline.
pub fn rounded(poly: &[P], radius: f32) -> Vec<P> {
    if radius < 0.05 || poly.len() > 64 {
        return poly.to_vec();
    }
    let n = poly.len();
    let mut out = vec![];
    for i in 0..n {
        let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
        let r = radius.min(len(sub(a, b)) / 2.0).min(len(sub(c, b)) / 2.0);
        let (p, q) = (
            add(b, mul(norm(sub(a, b)), r)),
            add(b, mul(norm(sub(c, b)), r)),
        );
        corner(&mut out, p, b, q);
    }
    out
}

/// The arc from `p` to `q` at corner `b`.
pub fn corner(out: &mut Vec<P>, p: P, b: P, q: P) {
    for k in 0..=10 {
        let t = k as f32 / 10.0;
        // A conic curve close to a circular arc for a right angle.
        let w = std::f32::consts::FRAC_1_SQRT_2;
        let (x, y, z) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * w, t * t);
        let s = x + y + z;
        out.push(mul(add(add(mul(p, x), mul(b, y)), mul(q, z)), 1.0 / s));
    }
}

/// Points every `step` mm along a closed polyline with their outer normals.
pub fn walk(poly: &[P], step: f32) -> Vec<(P, P)> {
    let sign = if area(poly) >= 0.0 { 1.0 } else { -1.0 };
    let mut out = vec![];
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let l = len(sub(b, a));
        if l < 1e-4 {
            continue;
        }
        let d = norm(sub(b, a));
        let k = (l / step).ceil().max(1.0) as usize;
        for j in 0..k {
            out.push((lerp(a, b, j as f32 / k as f32), [d[1] * sign, -d[0] * sign]));
        }
    }
    out
}

/// Ready irregular panel shapes fitted into a rectangle.
pub const SHAPES: [&str; 17] = [
    "Rectangle",
    "Circle",
    "Explosion",
    "Slanted",
    "Trapezium",
    "Hexagon",
    "Triangle",
    "Torn",
    "Heart",
    "Star",
    "Little cloud",
    "Bolt",
    "Diamond",
    "Gate",
    "Wave",
    "Arrow",
    "Puzzle piece",
];

pub fn shape(name: &str, r: Rect) -> Vec<P> {
    let at = |x: f32, y: f32| [r.x0 + r.w() * x, r.y0 + r.h() * y];
    let polar = |n: usize, f: &dyn Fn(usize) -> f32| -> Vec<P> {
        (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let k = f(i) / 2.0;
                at(0.5 + a.cos() * k, 0.5 + a.sin() * k)
            })
            .collect()
    };
    match name {
        "Circle" => polar(128, &|_| 1.0),
        "Explosion" => polar(28, &|i| {
            if i % 2 == 0 {
                0.86 + 0.14 * noise(i as u32, 5)
            } else {
                0.62 + 0.1 * noise(i as u32, 9)
            }
        }),
        "Slanted" => vec![at(0.14, 0.0), at(1.0, 0.0), at(0.86, 1.0), at(0.0, 1.0)],
        "Trapezium" => vec![at(0.0, 0.0), at(1.0, 0.12), at(1.0, 0.88), at(0.0, 1.0)],
        "Hexagon" => vec![
            at(0.2, 0.0),
            at(0.8, 0.0),
            at(1.0, 0.5),
            at(0.8, 1.0),
            at(0.2, 1.0),
            at(0.0, 0.5),
        ],
        "Triangle" => vec![at(0.5, 0.0), at(1.0, 1.0), at(0.0, 1.0)],
        "Heart" => (0..120)
            .map(|i| {
                let t = i as f32 / 120.0 * std::f32::consts::TAU;
                let y = -(13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos());
                at(0.5 + t.sin().powi(3) / 2.0, (y + 11.95) / 28.95)
            })
            .collect(),
        "Star" => polar(10, &|i| if i % 2 == 0 { 1.0 } else { 0.58 }),
        "Little cloud" => polar(160, &|i| {
            0.84 + 0.16
                * ((i % 16) as f32 / 16.0 * std::f32::consts::PI)
                    .sin()
                    .powf(0.6)
        }),
        "Bolt" => vec![
            at(0.36, 0.0),
            at(0.86, 0.0),
            at(0.64, 0.34),
            at(1.0, 0.34),
            at(0.24, 1.0),
            at(0.42, 0.52),
            at(0.0, 0.52),
        ],
        "Diamond" => vec![at(0.5, 0.0), at(1.0, 0.5), at(0.5, 1.0), at(0.0, 0.5)],
        "Gate" => {
            let mut v: Vec<P> = (0..=32)
                .map(|i| i as f32 / 32.0 * std::f32::consts::PI)
                .map(|a| at(0.5 - a.cos() / 2.0, 0.42 - a.sin() * 0.42))
                .collect();
            v.extend([at(1.0, 1.0), at(0.0, 1.0)]);
            v
        }
        "Wave" => {
            let side =
                |i: usize| 0.05 + 0.05 * (i as f32 / 60.0 * std::f32::consts::TAU * 2.0).sin();
            let mut v: Vec<P> = (0..=60).map(|i| at(i as f32 / 60.0, side(i))).collect();
            v.extend((0..=60).rev().map(|i| at(i as f32 / 60.0, 0.9 + side(i))));
            v
        }
        "Arrow" => vec![
            at(0.0, 0.0),
            at(0.78, 0.0),
            at(1.0, 0.5),
            at(0.78, 1.0),
            at(0.0, 1.0),
            at(0.16, 0.5),
        ],
        // The tabs on the right and bottom match the notches on the left and top of the next puzzle piece.
        "Puzzle piece" => {
            let arc = |c: P, r: f32, from: f32, to: f32| {
                (0..=18)
                    .map(move |i| (from + (to - from) * i as f32 / 18.0).to_radians())
                    .map(move |a| at(c[0] + a.cos() * r, c[1] + a.sin() * r))
            };
            let mut v = vec![at(0.0, 0.0)];
            v.extend(arc([0.43, 0.04], 0.1, 203.6, -23.6));
            v.push(at(0.86, 0.0));
            v.extend(arc([0.92, 0.43], 0.08, -138.6, 138.6));
            v.push(at(0.86, 0.86));
            v.extend(arc([0.43, 0.92], 0.08, -48.6, 228.6));
            v.push(at(0.0, 0.86));
            v.extend(arc([0.04, 0.43], 0.1, 113.6, -113.6));
            v
        }
        "Torn" => {
            let k = 16;
            let jag = |i: usize, s: u32| 0.06 * noise(i as u32, s);
            let mut v: Vec<P> = (0..=k)
                .map(|i| at(i as f32 / k as f32, jag(i, 1)))
                .collect();
            v.extend(
                (0..=k)
                    .rev()
                    .map(|i| at(i as f32 / k as f32, 1.0 - jag(i, 2))),
            );
            v
        }
        _ => r.poly(),
    }
}

/// The outline moved inwards by `by` millimetres.
pub fn inset(poly: &[P], by: f32) -> Vec<P> {
    let n = poly.len();
    let turn = if area(poly) < 0.0 { -1.0 } else { 1.0 };
    let inward = |a: P, b: P| {
        let d = norm(sub(b, a));
        [-d[1] * turn, d[0] * turn]
    };
    (0..n)
        .map(|i| {
            let (a, b) = (
                inward(poly[(i + n - 1) % n], poly[i]),
                inward(poly[i], poly[(i + 1) % n]),
            );
            // The vertex shift at which both edges move back evenly.
            let k = by / (1.0 + dot(a, b)).max(0.35);
            add(poly[i], mul(add(a, b), k))
        })
        .collect()
}

/// Repeatable noise 0..1.
pub fn noise(i: u32, seed: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFF_FFFF) as f32 / 16_777_215.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page::print("t", 210.0, 297.0)
    }

    #[test]
    fn knife_leaves_exact_gutters() {
        let mut p = page();
        assert_eq!(knife(&mut p, [0.0, 100.0], [210.0, 100.0]), 1);
        let (a, b) = (p.panels[0].bbox(), p.panels[1].bbox());
        assert!((b.y0 - a.y1 - 5.0).abs() < 1e-3);
        // An upright cut of the upper panel only.
        assert_eq!(knife(&mut p, [100.0, 5.0], [100.0, 98.0]), 1);
        assert_eq!(p.panels.len(), 3);
        assert!((p.panels[1].bbox().x0 - p.panels[0].bbox().x1 - 3.0).abs() < 1e-3);
    }

    #[test]
    fn knife_keeps_background_and_tone_in_place() {
        use crate::model::{ImageObj, L_BG, Object, ToneKind, ToneObj};
        for flip in [false, true] {
            let mut p = page();
            let (id, whole) = (p.panels[0].id, p.panels[0].bbox());
            let img = ImageObj {
                asset: "x".into(),
                fill: true,
                focus: [0.3, 0.6],
                zoom: 1.4,
                tile: None,
                recolor: Default::default(),
                photo: Default::default(),
                origin: None,
                turn: 0.0,
                shift: [0.0; 2],
            };
            let mut o = Object::new("background", [0.0; 2], [1.0; 2], Kind::Image(img));
            o.flip = flip;
            p.insert(Some(id), L_BG, o);
            let mut t = ToneObj::new(ToneKind::Dots);
            t.set_outline(&[[40.0, 40.0], [90.0, 50.0], [60.0, 200.0]], whole);
            p.insert(
                Some(id),
                L_BG,
                Object::new("tone", [0.0; 2], [1.0; 2], Kind::Tone(t)),
            );
            let at = |k: &Panel, i: &ImageObj| {
                crate::scene::cover(
                    k.bbox(),
                    [300.0, 200.0],
                    if flip {
                        [1.0 - i.focus[0], i.focus[1]]
                    } else {
                        i.focus
                    },
                    i.zoom,
                )
            };
            let seen = |k: &Panel| {
                k.objects()
                    .find_map(|o| {
                        if let Kind::Image(i) = &o.kind {
                            Some(at(k, i))
                        } else {
                            None
                        }
                    })
                    .unwrap()
            };
            let before = seen(&p.panels[0]);
            assert_eq!(
                knife_keeping(&mut p, [0.0, 100.0], [210.0, 100.0], &|_| Some([
                    300.0, 200.0
                ])),
                1
            );
            for k in &p.panels {
                let r = seen(k);
                assert!(
                    [
                        r.x0 - before.x0,
                        r.y0 - before.y0,
                        r.x1 - before.x1,
                        r.y1 - before.y1
                    ]
                    .iter()
                    .all(|d| d.abs() < 0.05),
                    "{r:?} {before:?}"
                );
                let ring = k
                    .objects()
                    .find_map(|o| {
                        if let Kind::Tone(t) = &o.kind {
                            Some(t.outline(k.bbox()))
                        } else {
                            None
                        }
                    })
                    .unwrap();
                assert!((ring[2][1] - 200.0).abs() < 0.01 && (ring[1][0] - 90.0).abs() < 0.01);
            }
        }
    }

    #[test]
    fn slanted_cut_keeps_perpendicular_gap() {
        let mut p = page();
        p.gutter_x = 4.0;
        p.gutter_y = 4.0;
        knife(&mut p, [90.0, 0.0], [130.0, 297.0]);
        let q = p.panels[1].poly.clone();
        let gap = p.panels[0]
            .poly
            .iter()
            .flat_map(|v| {
                (0..q.len())
                    .map(|i| dist_to_segment(*v, q[i], q[(i + 1) % q.len()]))
                    .collect::<Vec<_>>()
            })
            .fold(f32::MAX, f32::min);
        assert!((gap - 4.0).abs() < 1e-2, "{gap}");
    }

    #[test]
    fn dragging_edge_resizes_all_neighbours() {
        let mut p = page();
        knife(&mut p, [0.0, 100.0], [210.0, 100.0]);
        knife(&mut p, [100.0, 5.0], [100.0, 98.0]);
        // The lower edge of the top left panel pulls the top right and the bottom one.
        let e = (0..4)
            .find(|&i| edge_normal(&p.panels[0].poly, i)[1] > 0.9)
            .unwrap();
        let g = linked_edges(&p, (0, e));
        assert_eq!(g.len(), 3);
        for (i, v) in move_edges(&p.panels.clone(), &g, 12.0).unwrap() {
            p.panels[i].poly = v;
        }
        let b: Vec<Rect> = p.panels.iter().map(|k| k.bbox()).collect();
        assert!((b[0].y1 - b[1].y1).abs() < 1e-3);
        assert!((b[2].y0 - b[0].y1 - 5.0).abs() < 1e-3);
        assert!(move_edges(&p.panels.clone(), &g, 500.0).is_none());
    }

    #[test]
    fn gutters_can_change_later() {
        let mut p = page();
        knife(&mut p, [0.0, 100.0], [210.0, 100.0]);
        knife(&mut p, [100.0, 5.0], [100.0, 98.0]);
        set_gutters(&mut p, 8.0, 2.0);
        let b: Vec<Rect> = p.panels.iter().map(|k| k.bbox()).collect();
        assert!((b[1].x0 - b[0].x1 - 8.0).abs() < 1e-3);
        assert!((b[2].y0 - b[0].y1 - 2.0).abs() < 1e-3);
        assert!((b[0].x0 - 10.0).abs() < 1e-3);
    }

    #[test]
    fn bleed_and_merge() {
        let mut p = page();
        knife(&mut p, [0.0, 100.0], [210.0, 100.0]);
        let id = p.panels[0].id;
        assert!(extend_to_bleed(&mut p, id, [0.0, -1.0]));
        assert!((p.panels[0].bbox().y0 + 3.0).abs() < 1e-3);
        let ids: Vec<u64> = p.panels.iter().map(|k| k.id).collect();
        assert_eq!(merge(&mut p, &ids, &|_| None), 0);
        assert_eq!((p.panels.len(), p.panels[0].poly.len()), (1, 4));
    }

    #[test]
    fn shaped_knife_keeps_panels_apart_and_inside() {
        for (cut, name) in Cut::ALL {
            for (a, b) in [
                ([0.0, 140.0], [210.0, 140.0]),
                ([60.0, 0.0], [150.0, 297.0]),
            ] {
                let mut p = page();
                assert_eq!(knife_shaped(&mut p, a, b, cut, &|_| None), 1, "{name}");
                let (k, q) = (&p.panels[0].poly, &p.panels[1].poly);
                assert!(
                    cut == Cut::Straight || (k.len() > 12 && q.len() > 12),
                    "{name}"
                );
                assert!(
                    k.iter().all(|v| !contains(q, *v)) && q.iter().all(|v| !contains(k, *v)),
                    "{name}"
                );
                assert!(
                    k.iter()
                        .chain(q)
                        .all(|v| v[0] > 9.9 && v[0] < 200.1 && v[1] > 9.9 && v[1] < 287.1),
                    "{name}"
                );
            }
        }
    }

    fn pic_of(asset: &str) -> crate::model::ImageObj {
        crate::model::ImageObj {
            asset: asset.into(),
            fill: false,
            focus: [0.5; 2],
            zoom: 1.0,
            tile: None,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        }
    }

    #[test]
    fn cut_and_merged_panel_is_whole_again() {
        let mut p = page();
        let mut img = crate::model::ImageObj {
            asset: "a".into(),
            fill: true,
            focus: [0.4, 0.55],
            ..pic_of("a")
        };
        img.zoom = 1.3;
        let pic = |k: Kind| crate::model::Object::new("x", [100.0, 101.0], [40.0, 60.0], k);
        p.panels[0].layers[0].objects.push(pic(Kind::Image(img)));
        p.panels[0].layers[2]
            .objects
            .push(pic(Kind::Image(pic_of("b"))));
        let before = p.panels[0].clone();
        let size = |_: &str| Some([300.0, 200.0]);
        assert_eq!(
            knife_keeping(&mut p, [0.0, 100.0], [210.0, 100.0], &size),
            1
        );
        // The cut drawing shows in both parts.
        assert!(p.panels.iter().all(|k| k.objects().count() == 2));
        let ids: Vec<u64> = p.panels.iter().map(|k| k.id).collect();
        assert_eq!(merge(&mut p, &ids, &size), 0);
        let k = &p.panels[0];
        assert_eq!(
            (p.panels.len(), k.objects().count(), k.poly.len()),
            (1, 2, 4)
        );
        let (Kind::Image(a), Kind::Image(b)) = (
            &k.layers[0].objects[0].kind,
            &before.layers[0].objects[0].kind,
        ) else {
            panic!()
        };
        assert!(
            (a.zoom - b.zoom).abs() < 1e-3 && len(sub(a.focus, b.focus)) < 1e-3,
            "{a:?}"
        );
    }

    #[test]
    fn merging_makes_an_l_and_never_covers_a_neighbour() {
        let mut p = page();
        p.gutter_x = 5.0;
        p.panels = crate::layouts::grid(&p, 2, 2);
        let id: Vec<u64> = p.panels.iter().map(|k| k.id).collect();
        let whole = bbox(
            &p.panels
                .iter()
                .flat_map(|k| k.poly.clone())
                .collect::<Vec<_>>(),
        );
        merge(&mut p, &id[..3], &|_| None);
        assert_eq!((p.panels.len(), p.panels[0].poly.len()), (2, 6));
        let (a, b) = (p.panels[0].bbox(), whole);
        assert!(
            (a.x0 - b.x0).abs() + (a.x1 - b.x1).abs() + (a.y0 - b.y0).abs() + (a.y1 - b.y1).abs()
                < 0.01
        );
        let gap = p.panels[1]
            .poly
            .iter()
            .map(|v| dist_to_poly(&p.panels[0].poly, *v))
            .fold(f32::MAX, f32::min);
        assert!((gap - 5.0).abs() < 0.01, "{gap}");
        let mut p = page();
        p.panels = crate::layouts::grid(&p, 2, 2);
        p.panels[0].poly[2][0] -= 15.0;
        let id: Vec<u64> = p.panels.iter().map(|k| k.id).collect();
        assert!(joined(&p, &id[..3]).is_none());
        assert_eq!((merge(&mut p, &id[..3], &|_| None), p.panels.len()), (0, 4));
    }

    #[test]
    fn neighbours_take_the_place_of_a_removed_panel() {
        let mut p = page();
        (p.gutter_x, p.gutter_y) = (4.0, 6.0);
        let r = |x0, y0, x1, y1| Panel::new(Rect::new(x0, y0, x1, y1).poly());
        p.panels = vec![
            r(10.0, 10.0, 48.0, 50.0),
            r(52.0, 10.0, 90.0, 50.0),
            r(10.0, 56.0, 90.0, 90.0),
        ];
        let mut q = p.clone();
        let id = q.panels[1].id;
        assert!(give_place(&mut q, id));
        assert_eq!(q.panels.len(), 2);
        assert!(
            (q.panels[0].bbox().x1 - 90.0).abs() < 0.1,
            "{:?}",
            q.panels[0].bbox()
        );
        let id = p.panels[2].id;
        assert!(give_place(&mut p, id));
        assert!(p.panels.len() == 2 && p.panels.iter().all(|k| (k.bbox().y1 - 90.0).abs() < 0.1));
        let id = p.panels[0].id;
        assert!(give_place(&mut p, id));
        let last = p.panels[0].id;
        assert!(!give_place(&mut p, last) && p.panels.len() == 1);
    }

    #[test]
    fn cutting_a_strip_makes_it_longer() {
        let mut p = Page {
            kind: crate::model::PageKind::Webtoon,
            gutter_y: 13.0,
            ..page()
        };
        p.panels = [10.0, 110.0]
            .map(|y| Panel::new(Rect::new(10.0, y, 90.0, y + 80.0).poly()))
            .to_vec();
        let h = p.h;
        assert_eq!(
            slice(&mut p, [100.0, 50.0], [0.0, 50.0], Cut::Straight, &|_| None),
            1
        );
        let b: Vec<Rect> = p.panels.iter().map(|k| k.bbox()).collect();
        assert_eq!((b.len(), p.h), (3, h + 13.0));
        assert!(
            (b[0].y1 - 50.0).abs() < 0.01
                && (b[1].y0 - 63.0).abs() < 0.01
                && (b[1].y1 - 103.0).abs() < 0.01
                && (b[2].y0 - 123.0).abs() < 0.01,
            "{b:?}"
        );
        let id = p.panels[1].id;
        crate::aim::remove_panels(&mut p, &[id]);
        assert!(
            (p.panels[1].bbox().y0 - 63.0).abs() < 0.01,
            "{:?}",
            p.panels[1].bbox()
        );
    }

    #[test]
    fn a_notched_panel_falls_apart_under_the_knife() {
        let mut p = page();
        p.panels[0].poly = vec![
            [10.0, 10.0],
            [105.0, 200.0],
            [200.0, 10.0],
            [200.0, 287.0],
            [10.0, 287.0],
        ];
        assert_eq!(knife(&mut p, [0.0, 80.0], [210.0, 80.0]), 1);
        assert_eq!(p.panels.len(), 3);
        assert!(p.panels.iter().all(|k| !crossed(&k.poly)));
        assert!(crossed(&[
            [0.0, 0.0],
            [10.0, 10.0],
            [10.0, 0.0],
            [0.0, 10.0]
        ]));
    }

    #[test]
    fn wavy_panels_still_stretch_with_neighbours() {
        let mut p = page();
        p.gutter_x = 5.0;
        knife(&mut p, [140.0, 0.0], [140.0, 297.0]);
        knife_shaped(&mut p, [0.0, 140.0], [137.0, 140.0], Cut::Bolt, &|_| None);
        assert_eq!(p.panels.len(), 3);
        let right = p.panels.iter().position(|k| k.bbox().x0 > 140.0).unwrap();
        let c = p.panels[right].corners();
        let e = (0..4).find(|&i| edge_normal(&c, i)[0] < -0.9).unwrap();
        let g = linked_edges(&p, (right, e));
        assert_eq!(g.len(), 3);
        for (i, v) in move_edges(&p.panels.clone(), &g, 20.0).unwrap() {
            p.panels[i].set_corners(v);
        }
        let b: Vec<Rect> = p.panels.iter().map(|k| k.bbox()).collect();
        assert!(
            (0..3)
                .filter(|i| *i != right)
                .all(|i| (b[right].x0 - b[i].x1 - 5.0).abs() < 0.01),
            "{b:?}"
        );
    }

    #[test]
    fn only_touching_panels_are_neighbours() {
        let mut p = page();
        p.panels = crate::layouts::grid(&p, 3, 1);
        let id: Vec<u64> = p.panels.iter().map(|k| k.id).collect();
        assert!(neighbours(&p, &id) && neighbours(&p, &id[..2]));
        assert!(!neighbours(&p, &[id[0], id[2]]));
    }

    #[test]
    fn a_crossing_is_found_like_by_comparing_every_two_edges() {
        let plain = |v: &[P]| {
            let n = v.len();
            let side = |a: P, b: P, c: P| cross(sub(b, a), sub(c, a));
            (0..n).any(|i| {
                (i + 2..n).filter(|j| (j + 1) % n != i).any(|j| {
                    let (a, b, c, d) = (v[i], v[(i + 1) % n], v[j], v[(j + 1) % n]);
                    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
                })
            })
        };
        let mut found = [0; 2];
        for i in 0..400 {
            // A star with a wobbling radius; some of its points change places.
            let n = 5 + i % 40;
            let mut v: Vec<P> = (0..n)
                .map(|k| (k as f32 / n as f32 * std::f32::consts::TAU, k * 7 + i))
                .map(|(w, k)| (w, 20.0 + (k as f32 * 1.7).sin() * 9.0))
                .map(|(w, r)| [w.cos() * r, w.sin() * r])
                .collect();
            if i % 2 == 1 {
                v.swap(i % n, (i * 3 + 1) % n);
            }
            assert_eq!(crossed(&v), plain(&v), "{i}");
            found[crossed(&v) as usize] += 1;
        }
        assert!(found[0] > 100 && found[1] > 100, "{found:?}");
    }
}
