//! Panels that share a page: when one changes, the ones around it fill the room and keep the gutter.
//!
//! Every panel has a place in the layout. A panel with a shape of its own keeps that shape, and the
//! others are worked out from the places again after each change, so changes never pile up.

use crate::clip::{self, winding};
use crate::curve::{self, Node};
use crate::geom::{self, add, area, bbox, len, sub};
use crate::model::{P, Page, Panel, Rect};
use serde::{Deserialize, Serialize};

/// The place of a panel in the layout, kept while its outline differs from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub home: Vec<Node>,
    /// The shape somebody gave this panel. Without it the panel fills its place and what others leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Vec<Node>>,
    /// The order in which shapes were given: an older one gives way to a newer one.
    #[serde(default)]
    pub turn: u32,
    /// The outline that came out of it. Another one means the panel was changed in another way since.
    made: Vec<P>,
}

/// What happens to a panel.
#[derive(Clone, Debug)]
pub enum Edit {
    /// A shape of its own.
    Own(Vec<Node>),
    /// Another place in the layout.
    Home(Vec<Node>),
}

#[derive(Clone)]
struct State {
    id: u64,
    home: Vec<Node>,
    own: Option<Vec<Node>>,
    turn: u32,
    /// The flat outlines of the place and of the shape.
    place: Vec<P>,
    shape: Vec<P>,
    /// The panels it lies on, or that lie on it.
    stack: Vec<u64>,
}

fn flat(v: &[Node]) -> Vec<P> {
    curve::flat(v).0
}

impl Panel {
    /// The place in the layout with the shape given to the panel, if the note about them still holds.
    pub fn cell(&self) -> Option<&Cell> {
        self.cell.as_deref().filter(|c| c.made == self.poly)
    }
    pub fn home(&self) -> Vec<Node> {
        self.cell().map_or_else(|| self.nodes(), |c| c.home.clone())
    }
    /// Carries the note along when the whole panel is moved or scaled.
    pub fn carry(&mut self, was: &Panel, f: impl Fn(P) -> P) {
        self.cell = was.cell().cloned().map(|mut c| {
            let all = |v: &mut Vec<Node>| v.iter_mut().for_each(|n| *n = Node { p: f(n.p), out: n.out.map(|o| o.map(&f)) });
            all(&mut c.home);
            c.own.iter_mut().for_each(all);
            c.made = self.poly.clone();
            Box::new(c)
        });
    }
}

/// Whether any panel has a shape that others adapted to.
pub fn shaped(panels: &[Panel]) -> bool {
    panels.iter().any(|k| k.cell().is_some()) && !panels.iter().any(|k| k.cell.is_some() && k.cell().is_none())
}

/// Whether panel `i` came closer to another one than it was, as when only some neighbours could follow.
pub fn squeezed(was: &[Panel], now: &[Panel], i: usize) -> bool {
    let near = |v: &[Panel], j: usize| if v[i].bbox().grow(1.0).intersects(&v[j].bbox().grow(1.0)) || was[i].bbox().grow(30.0).intersects(&was[j].bbox()) { apart(&v[i].poly, &v[j].poly) } else { f32::MAX };
    (0..was.len()).filter(|j| *j != i).any(|j| {
        let a = near(was, j);
        a > 0.3 && a < 1e6 && near(now, j) < a * 0.75
    })
}

/// The same panels, each in its own place, for finding and moving the lines of the layout.
pub fn homes(panels: &[Panel]) -> Vec<Panel> {
    panels
        .iter()
        .map(|k| {
            let mut q = Panel::new(vec![]);
            q.id = k.id;
            q.set_nodes(&k.home());
            q
        })
        .collect()
}

fn scaled(v: &[Node], a: Rect, b: Rect) -> Vec<Node> {
    let f = |p: P| [b.x0 + (p[0] - a.x0) / a.w().max(1e-3) * b.w(), b.y0 + (p[1] - a.y0) / a.h().max(1e-3) * b.h()];
    v.iter().map(|n| Node { p: f(n.p), out: n.out.map(|o| o.map(f)) }).collect()
}

fn is_box(v: &[P]) -> bool {
    let b = bbox(v);
    (area(v).abs() - b.w() * b.h()).abs() < 0.002 * b.w() * b.h()
}

/// Distance between two outlines; zero when they overlap.
fn apart(a: &[P], b: &[P]) -> f32 {
    a.iter().map(|p| geom::dist_to_poly(b, *p)).chain(b.iter().map(|p| geom::dist_to_poly(a, *p))).fold(f32::MAX, f32::min)
}

/// One panel lies on the other on purpose, as an inset does.
fn stacked(a: &State, b: &State) -> bool {
    a.stack.contains(&b.id)
}

fn covers(a: &[P], b: &[P]) -> bool {
    if !bbox(a).grow(-1.0).intersects(&bbox(b).grow(-1.0)) {
        return false;
    }
    let both = clip::trace(&[a.to_vec(), b.to_vec()], |r, p| winding(&r[0], p) != 0 && winding(&r[1], p) != 0);
    both.iter().map(|v| area(v)).sum::<f32>() > 0.1 * area(a).abs().min(area(b).abs())
}

/// The four sides, each turned so that the neighbour lies on the right.
const TURNS: [fn(P) -> P; 4] = [|p| p, |p| [-p[0], p[1]], |p| [p[1], p[0]], |p| [-p[1], p[0]]];
const BACK: [fn(P) -> P; 4] = [|p| p, |p| [-p[0], p[1]], |p| [p[1], p[0]], |p| [p[1], -p[0]]];

/// The point of the outline that stands for a corner of the rectangle around it.
fn corner(v: &[P], c: P) -> usize {
    // On a tie, as in a diamond, the top or bottom tip wins on every side.
    let far = |p: P| (p[0] - c[0]).abs() + (p[1] - c[1]).abs();
    let least = v.iter().map(|p| far(*p)).fold(f32::MAX, f32::min);
    (0..v.len()).filter(|&i| far(v[i]) < least + 0.05).min_by(|&a, &b| v[a][1].total_cmp(&v[b][1])).unwrap_or(0)
}

/// Indexes from the upper to the lower corner on the right (or left) side.
fn side(v: &[P], top: usize, end: usize, right: bool) -> Vec<usize> {
    let n = v.len();
    let walk = |a: usize, b: usize| (0..=(b + n - a) % n).map(|k| (a + k) % n).collect::<Vec<_>>();
    let mean = |w: &[usize]| w.iter().map(|&i| v[i][0]).sum::<f32>() / w.len() as f32;
    let (one, mut two) = (walk(top, end), walk(end, top));
    two.reverse();
    if (mean(&one) > mean(&two)) == right { one } else { two }
}

/// Where a neighbour stands: the side it lies on, or none for one standing across a corner.
fn beside(a: &Rect, b: &Rect) -> Option<usize> {
    let over = |a0: f32, a1: f32, b0: f32, b1: f32| a1.min(b1) - a0.max(b0);
    let (x, y) = (over(a.x0, a.x1, b.x0, b.x1), over(a.y0, a.y1, b.y0, b.y1));
    if y > 2.0 && y > x {
        Some((b.x0 + b.x1 < a.x0 + a.x1) as usize)
    } else if x > 2.0 {
        Some(2 + (b.y0 + b.y1 < a.y0 + a.y1) as usize)
    } else {
        None
    }
}

/// The part of the gutter of the page that really lies between two panels.
fn ratio(page: &Page, a: &State, b: &State) -> f32 {
    let Some(side) = beside(&bbox(&a.place), &bbox(&b.place)) else { return 1.0 };
    let g = geom::gutter_for(page, BACK[side]([1.0, 0.0]));
    let k = apart(&a.place, &b.place) / g.max(0.01);
    if k < 3.0 { k } else { 1.0 }
}

/// The places left free by `n` at the side where `q` lies, as a ring with the rings that bound it.
struct Gift {
    zone: Vec<P>,
    band: Vec<P>,
    /// Halves of the gutter along the lines shared with the panels at the next sides.
    off: Vec<Vec<P>>,
}

fn gift(page: &Page, all: &[State], n: &State, q: &State) -> Option<Gift> {
    let (nb, qb) = (bbox(&n.place), bbox(&q.place));
    // An inset takes no room from the panels around the one it lies on.
    let under = |s: &State| -> Vec<u64> { all.iter().filter(|b| b.id != s.id && area(&b.place).abs() > area(&s.place).abs() && stacked(b, s)).map(|b| b.id).collect() };
    if under(n) != under(q) {
        return None;
    }
    let s = beside(&nb, &qb)?;
    let (turn, back) = (TURNS[s], BACK[s]);
    let gutter = geom::gutter_for(page, back([1.0, 0.0]));
    let gap = apart(&n.place, &q.place);
    if gap > gutter * 3.0 + 0.5 {
        return None;
    }
    let b = bbox(&nb.poly().map_rect(turn));
    let (home, shape): (Vec<P>, Vec<P>) = (n.place.iter().map(|p| turn(*p)).collect(), n.shape.iter().map(|p| turn(*p)).collect());
    let path = |v: &[P], own: &[P]| -> Vec<P> {
        let find = |c: P| corner(own, back(c));
        side(v, find([b.x1, b.y0]), find([b.x1, b.y1]), true).into_iter().map(|i| v[i]).collect()
    };
    let (far, near) = (path(&home, &n.place), path(&shape, &n.shape));
    // Is there a panel at the next side that takes its half of the corner?
    let taken = |y: f32, low: bool| {
        all.iter().filter(|m| m.id != n.id && m.id != q.id && m.own.is_none()).any(|m| {
            let r = bbox(&m.place.iter().map(|p| turn(*p)).collect::<Vec<_>>());
            let d = if low { y - r.y1 } else { r.y0 - y };
            d > -1.0 && d < geom::gutter_for(page, back([0.0, 1.0])) * 3.0 + 0.5 && r.x0 < b.x1 - 2.0 && r.x1 > b.x1 - 2.0
        })
    };
    let mut zone: Vec<P> = far.iter().map(|p| [p[0] + gap * 2.0 + 1.0, p[1]]).collect();
    let mut off = vec![];
    let (first, last) = (near[0], near[near.len() - 1]);
    let (f0, f1) = (far[0], far[far.len() - 1]);
    let mut end = |zone: &mut Vec<P>, c: P, p: P, low: bool| {
        if (c[1] - p[1]).abs() < 0.02 * b.h() {
            return;
        }
        if (c[0] - p[0]).abs() < 0.02 * b.w() {
            // The shape touches this side there: there is no room, or it belongs to the next side.
            off.push(clip::around(&[c, p, add(c, [1e-2, 0.0])], |_| (gap - 0.02).max(0.0)));
            zone.push(c);
        } else if taken(c[1], low) {
            let next = geom::gutter_for(page, back([0.0, 1.0]));
            let g = gutter.min(next) / 2.0;
            if g > 0.05 {
                // From the shape through the corner to the middle of the crossing of the gutters.
                let x = add(c, [gap / 2.0, if low { -next / 2.0 } else { next / 2.0 }]);
                off.push(clip::around(&[c, p, add(c, [0.0, 1e-2])], |_| g));
                off.push(clip::around(&[c, x, add(c, [0.0, 1e-2])], |_| g));
            }
            zone.push(c);
        } else {
            // Up to the middle of the gutter, so the rooms left by two shapes in a row join.
            let half = geom::gutter_for(page, back([0.0, 1.0])) / 2.0 + 0.05;
            let y = if low { c[1] - half } else { c[1] + half };
            let (far, near) = ([c[0] + gap * 2.0 + 1.0, y], [p[0], y]);
            zone.extend(if low { [near, far] } else { [far, near] });
        }
    };
    end(&mut zone, f1, last, false);
    zone.extend(near.iter().rev());
    end(&mut zone, f0, first, true);
    let r = bbox(&q.place.iter().map(|p| turn(*p)).collect::<Vec<_>>());
    let band = Rect::new(b.x0 - 1.0, r.y0, r.x1 + 1.0, r.y1).poly();
    let page_side = |v: Vec<P>| v.into_iter().map(back).collect::<Vec<_>>();
    Some(Gift { zone: page_side(zone), band: page_side(band), off: off.into_iter().map(page_side).collect() })
}

trait MapRect {
    fn map_rect(&self, f: fn(P) -> P) -> Vec<P>;
}
impl MapRect for Vec<P> {
    fn map_rect(&self, f: fn(P) -> P) -> Vec<P> {
        self.iter().map(|p| f(*p)).collect()
    }
}

/// The outline of `q` among the others, or none when nothing around touches its place.
/// `done` holds the outlines of plain panels that already took their room.
fn outline(page: &Page, all: &[State], q: &State, done: &[(u64, Vec<P>)]) -> Option<Vec<Node>> {
    let most = page.gutter_x.max(page.gutter_y) * 3.0 + 2.0;
    let qb = bbox(&q.place).union(&bbox(&q.shape));
    let near = |s: &&State| s.id != q.id && !stacked(s, q) && bbox(&s.place).union(&bbox(&s.shape)).grow(most).intersects(&qb);
    let ring = |s: &State, v: &[P]| {
        let k = ratio(page, s, q);
        clip::around(v, |n| (geom::gutter_for(page, n) * k).max(0.0))
    };
    let shaped: Vec<&State> = all.iter().filter(near).filter(|s| s.own.is_some() && (q.own.is_none() || s.turn > q.turn)).collect();
    if shaped.is_empty() {
        return None;
    }
    let cut: Vec<Vec<P>> = shaped.iter().map(|s| ring(s, &s.shape)).collect();
    let gifts: Vec<Gift> = if q.own.is_none() { shaped.iter().filter_map(|n| gift(page, all, n, q)).collect() } else { vec![] };
    let reach = shaped.iter().fold(qb, |r, s| r.union(&bbox(&s.place)));
    let now = |s: &State| {
        let v = done.iter().find(|d| d.0 == s.id).map_or(&s.place, |d| &d.1);
        (s.id != q.id && !stacked(s, q) && bbox(v).grow(most).intersects(&reach)).then(|| ring(s, v))
    };
    let others: Vec<Vec<P>> = if gifts.is_empty() { vec![] } else { all.iter().filter(|s| s.own.is_none()).filter_map(now).collect() };
    let mut rings = vec![q.shape.clone()];
    rings.extend(cut.iter().chain(&others).cloned());
    for g in &gifts {
        rings.extend([g.zone.clone(), g.band.clone()]);
        rings.extend(g.off.iter().cloned());
    }
    let inside = |r: &[Vec<P>], p: P| {
        let (cuts, rest) = r[1..].split_at(cut.len());
        if cuts.iter().any(|c| winding(c, p) > 0) {
            return false;
        }
        if winding(&r[0], p) != 0 {
            return true;
        }
        let (others, mut rest) = rest.split_at(others.len());
        gifts.iter().any(|g| {
            let (one, next) = rest.split_at(2 + g.off.len());
            rest = next;
            winding(&one[0], p) != 0 && winding(&one[1], p) != 0 && !one[2..].iter().any(|o| winding(o, p) != 0)
        }) && !others.iter().any(|o| winding(o, p) > 0)
    };
    let widest = |v: Vec<Vec<P>>| v.into_iter().max_by(|a, b| area(a).total_cmp(&area(b)));
    let mut best = widest(clip::trace(&rings, inside)).unwrap_or_default();
    if !gifts.is_empty() && area(&best) < 0.4 * area(&q.shape).abs() {
        // Lines that almost cover each other can spoil the outline; then the panel only makes room.
        rings.truncate(1 + cut.len());
        let less = widest(clip::trace(&rings, |r, p| winding(&r[0], p) != 0 && !r[1..].iter().any(|c| winding(c, p) > 0))).unwrap_or_default();
        if area(&less) > area(&best) {
            best = less;
        }
    }
    if area(&best) < 16.0 {
        return None;
    }
    let mut v = closed_thin(&best, 0.02);
    if area(&q.shape) < 0.0 {
        v.reverse();
    }
    let round = curve::fit(&v, 0.12);
    let drawn = flat(&round);
    let close = |a: &[P], b: &[P]| a.iter().all(|p| (0..b.len()).any(|i| geom::dist_to_segment(*p, b[i], b[(i + 1) % b.len()]) < 0.25));
    let ok = round.len() < v.len() && !geom::crossed(&drawn) && close(&v, &drawn) && close(&drawn, &v);
    Some(if ok { round } else { curve::plain(&v) })
}

/// The panels that change with the given ones: their new outlines and places in the layout.
pub fn resolve(page: &Page, edits: &[(u64, Edit)]) -> Vec<(u64, Vec<Node>, Option<Box<Cell>>)> {
    // After a cut or another change of the layout the outlines on the page are the new places.
    let stale = page.panels.iter().any(|k| k.cell.is_some() && k.cell().is_none());
    let mut all: Vec<State> = page
        .panels
        .iter()
        .map(|k| {
            let (home, own, turn) = k.cell().filter(|_| !stale).map_or_else(|| (k.nodes(), None, 0), |c| (c.home.clone(), c.own.clone(), c.turn));
            State { id: k.id, place: flat(&home), shape: vec![], home, own, turn, stack: vec![] }
        })
        .collect();
    let last = all.iter().map(|s| s.turn).max().unwrap_or(0);
    for (i, (id, e)) in edits.iter().enumerate() {
        let Some(at) = all.iter().position(|s| s.id == *id) else { continue };
        match e {
            Edit::Own(v) => {
                // A lone circle, from a layout or an older file, stands in the middle of a rectangle.
                if all[at].own.is_none() && !is_box(&all[at].place) {
                    let r = bbox(&all[at].place).poly();
                    let least = page.gutter_x.min(page.gutter_y) * 0.7;
                    if all.iter().enumerate().all(|(j, s)| j == at || apart(&s.place, &r) > least) {
                        (all[at].home, all[at].place) = (curve::plain(&r), r);
                    }
                }
                let v_flat = flat(v);
                let same = is_box(&v_flat) && is_box(&all[at].place) && apart_box(&v_flat, &all[at].place) < 0.05;
                all[at].own = (!same).then(|| v.clone());
                all[at].turn = if same { 0 } else { last + 1 + i as u32 };
            }
            Edit::Home(v) => {
                let (a, b) = (bbox(&all[at].place), bbox(&flat(v)));
                all[at].own = all[at].own.take().map(|o| scaled(&o, a, b));
                (all[at].home, all[at].place) = (v.clone(), flat(v));
            }
        }
    }
    for s in &mut all {
        s.shape = s.own.as_ref().map_or_else(|| s.place.clone(), |o| flat(o));
    }
    for i in 0..all.len() {
        for j in 0..i {
            if covers(&all[i].place, &all[j].place) {
                let (a, b) = (all[i].id, all[j].id);
                all[i].stack.push(b);
                all[j].stack.push(a);
            }
        }
    }
    let (mut out, mut done) = (vec![], vec![]);
    for (s, k) in all.iter().zip(&page.panels) {
        let v = outline(page, &all, s, &done).unwrap_or_else(|| s.own.clone().unwrap_or_else(|| s.home.clone()));
        let made = flat(&v);
        if s.own.is_none() && made != s.place {
            done.push((s.id, made.clone()));
        }
        let cell = (s.own.is_some() || made != s.place).then(|| Box::new(Cell { home: s.home.clone(), own: s.own.clone(), turn: s.turn, made: made.clone() }));
        if made != k.poly || cell != k.cell {
            out.push((s.id, v, cell));
        }
    }
    out
}

fn apart_box(a: &[P], b: &[P]) -> f32 {
    let (a, b) = (bbox(a), bbox(b));
    [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1].into_iter().map(f32::abs).fold(0.0, f32::max)
}

/// `thin` for a closed outline: it starts at two points far from each other.
fn closed_thin(v: &[P], most: f32) -> Vec<P> {
    let a = (0..v.len()).min_by(|&i, &j| (v[i][0] + v[i][1]).total_cmp(&(v[j][0] + v[j][1]))).unwrap_or(0);
    let mut w: Vec<P> = v[a..].iter().chain(&v[..=a]).copied().collect();
    let m = (0..w.len()).max_by(|&i, &j| len(sub(w[i], w[0])).total_cmp(&len(sub(w[j], w[0])))).unwrap_or(0);
    let tail = thin(&w[m..], most);
    w.truncate(m + 1);
    let mut one = thin(&w, most);
    one.pop();
    one.extend(tail);
    one.pop();
    one
}

/// Leaves out points that lie on a straight line.
fn thin(v: &[P], most: f32) -> Vec<P> {
    let (Some(a), Some(z)) = (v.first(), v.last()) else { return vec![] };
    let d = sub(*z, *a);
    let l = len(d).max(1e-6);
    let far = |p: &P| ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]).abs() / l;
    match (1..v.len().saturating_sub(1)).max_by(|&i, &j| far(&v[i]).total_cmp(&far(&v[j]))) {
        Some(i) if far(&v[i]) > most => {
            let mut one = thin(&v[..=i], most);
            one.pop();
            one.extend(thin(&v[i..], most));
            one
        }
        _ => vec![*a, *z],
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn grid(cols: usize, rows: usize) -> Page {
        let mut p = Page::print("", 210.0, 297.0);
        (p.gutter_x, p.gutter_y) = (4.0, 6.0);
        p.panels = (0..rows * cols).map(|i| ((i % cols) as f32, (i / cols) as f32)).map(|(c, r)| Panel::new(Rect::new(10.0 + c * 64.0, 10.0 + r * 86.0, 70.0 + c * 64.0, 90.0 + r * 86.0).poly())).collect();
        p
    }

    fn give(p: &mut Page, edits: &[(u64, Edit)]) {
        for (id, v, cell) in resolve(p, edits) {
            let k = p.panel_mut(id).unwrap();
            k.set_nodes(&v);
            k.cell = cell;
        }
    }

    fn shape(p: &mut Page, i: usize, s: &str) {
        let v = geom::shape(s, bbox(&flat(&p.panels[i].home())));
        let id = p.panels[i].id;
        give(p, &[(id, Edit::Own(curve::plain(&v)))]);
    }

    /// The smallest distance between two panels of the page, compared to that of the places.
    pub fn worst(p: &Page) -> (f32, usize, usize) {
        let h = homes(&p.panels);
        let mut w = (f32::MAX, 0, 0);
        for i in 0..h.len() {
            for j in 0..i {
                let was = clip_gap(&h[i].poly, &h[j].poly).min(p.gutter_x.min(p.gutter_y));
                if was < 0.3 {
                    continue;
                }
                let now = clip_gap(&p.panels[i].poly, &p.panels[j].poly) / was;
                if now < w.0 {
                    w = (now, j, i);
                }
            }
        }
        w
    }

    fn clip_gap(a: &[P], b: &[P]) -> f32 {
        if !bbox(a).grow(12.0).intersects(&bbox(b)) {
            return 12.0;
        }
        let dense = |v: &[P]| geom::walk(v, 1.0).into_iter().map(|x| x.0).chain(v.iter().copied()).collect::<Vec<_>>();
        apart(&dense(a), b).min(apart(&dense(b), a))
    }

    fn total(p: &Page) -> f32 {
        p.panels.iter().map(|k| area(&k.poly).abs()).sum()
    }

    #[test]
    fn neighbours_take_the_room_and_keep_the_gutter() {
        for s in geom::SHAPES {
            let mut p = grid(3, 3);
            let before = total(&p) - area(&p.panels[4].poly).abs();
            shape(&mut p, 4, s);
            let after = total(&p) - area(&p.panels[4].poly).abs();
            assert_eq!(after > before + 50.0, s != "Rectangle", "{s}: {before} {after}");
            assert!(worst(&p).0 > 0.85, "{s}: {:?}", worst(&p));
        }
    }

    #[test]
    fn shapes_one_after_another_never_overlap() {
        for (cols, rows) in [(2, 2), (3, 3), (1, 3), (3, 1)] {
            for (n, a) in geom::SHAPES.iter().enumerate() {
                for b in geom::SHAPES.iter().skip(n % 6).step_by(6) {
                    let mut p = grid(cols, rows);
                    let start = p.clone();
                    let last = p.panels.len() - 1;
                    for (i, s) in [(0, a), (1, b), (last, a), (0, b), (last / 2, a)] {
                        shape(&mut p, i, s);
                        let w = worst(&p);
                        assert!(w.0 > 0.8, "{cols}x{rows} {a} {b}, step {i} {s}: {w:?}");
                        assert!(p.panels.iter().all(|k| !geom::crossed(&k.poly)), "{a} {b}");
                    }
                    // Plain rectangles again give back exactly the first layout.
                    (0..=last).for_each(|i| shape(&mut p, i, "Rectangle"));
                    assert_eq!(p, start, "{a} {b}");
                }
            }
        }
    }

    #[test]
    fn every_layout_takes_every_shape() {
        let mut bad = vec![];
        for (n, l) in crate::layouts::TEMPLATES.iter().enumerate() {
            let mut p = Page::print("", 210.0, 297.0);
            p.panels = l.panels(&p);
            let old = p.clone();
            for i in (n % 2..p.panels.len()).step_by(3) {
                p = old.clone();
                let s = geom::SHAPES[1 + (n + i * 5) % 16];
                shape(&mut p, i, s);
                let w = worst(&p);
                if w.0 < 0.55 {
                    bad.push((l.name, i, s, w));
                }
            }
        }
        assert!(bad.is_empty(), "{} {bad:?}", bad.len());
    }

    #[test]
    fn a_slanted_panel_gets_a_slanted_neighbour() {
        let mut p = grid(2, 1);
        shape(&mut p, 0, "Slanted");
        assert_eq!(p.panels[1].poly.len(), 4, "{:?}", p.panels[1].poly);
    }
}
