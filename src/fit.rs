//! Neighbours that take the room left by a panel with a new shape, with the same gutter.

use crate::curve::{self, Node};
use crate::geom;
use crate::model::{P, Page, Rect};

/// Accuracy of the outline in millimetres.
const STEP: f32 = 0.3;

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

/// New outlines of the panels around a panel that had the rectangle `was` and now has the shape `now`.
pub fn around(page: &Page, id: u64, was: Rect, now: &[P], skip: &[u64]) -> Vec<(u64, Vec<Node>)> {
    let mut out: Vec<(u64, Vec<Node>)> = vec![];
    for (turn, back) in TURNS.iter().zip(BACK) {
        let gutter = geom::gutter_for(page, back([1.0, 0.0]));
        let b = geom::bbox(&was.poly().into_iter().map(turn).collect::<Vec<_>>());
        let me: Vec<P> = now.iter().map(|p| turn(*p)).collect();
        // The tie in `corner` has to be settled on the page, not on the turned picture.
        let find = |c: P| corner(now, back(c));
        let (top, end) = (find([b.x1, b.y0]), find([b.x1, b.y1]));
        let line: Vec<P> = side(&me, top, end, true).into_iter().map(|i| me[i]).collect();
        // Points that must stay at a distance: the side itself and the borders shared with the next sides.
        let mut keep: Vec<(P, f32)> = vec![];
        let mut add = |a: P, z: P, r: f32| {
            let n = (geom::len(geom::sub(z, a)) / STEP).ceil().max(1.0) as usize;
            keep.extend((0..=n).map(|k| ([0, 1].map(|i| a[i] + (z[i] - a[i]) * k as f32 / n as f32), r)));
        };
        line.windows(2).for_each(|w| add(w[0], w[1], gutter));
        for (c, p) in [([b.x1, b.y0], line[0]), ([b.x1, b.y1], line[line.len() - 1])] {
            let flat = (c[1] - p[1]).abs() < 0.02 * b.h();
            if !flat {
                add(c, p, if (c[0] - p[0]).abs() < 0.02 * b.w() { gutter } else { gutter / 2.0 });
            }
        }
        for q in page.panels.iter().filter(|q| q.id != id && !skip.contains(&q.id)) {
            let nodes = out.iter().find(|x| x.0 == q.id).map_or_else(|| q.nodes(), |x| x.1.clone());
            let v: Vec<P> = nodes.iter().map(|n| turn(n.p)).collect();
            let r = geom::bbox(&v);
            if r.x0 < b.x0 || r.y1.min(b.y1) - r.y0.max(b.y0) < 2.0 {
                continue;
            }
            let near = side(&v, corner(&v, [r.x0, r.y0]), corner(&v, [r.x0, r.y1]), false);
            // The side as it is now, with its curves.
            let n = v.len();
            let old: Vec<P> = near
                .windows(2)
                .flat_map(|w| {
                    let ahead = (w[0] + 1) % n == w[1];
                    let e = if ahead { w[0] } else { w[1] };
                    let steps = if nodes[e].out.is_some() { 16 } else { 1 };
                    let nodes = &nodes;
                    (0..=steps).map(move |k| {
                        let t = k as f32 / steps as f32;
                        turn(curve::point(nodes, e, if ahead { t } else { 1.0 - t }))
                    })
                })
                .collect();
            let home = old.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
            if old.len() < 2 || (home - b.x1 - gutter).abs() > gutter * 0.3 + 0.5 {
                continue;
            }
            let (y0, y1) = (old[0][1], old[old.len() - 1][1]);
            let before = |y: f32| {
                old.windows(2)
                    .filter(|w| y >= w[0][1].min(w[1][1]) - 1e-3 && y <= w[0][1].max(w[1][1]) + 1e-3)
                    .map(|w| if (w[1][1] - w[0][1]).abs() < 1e-3 { w[0][0].max(w[1][0]) } else { w[0][0] + (w[1][0] - w[0][0]) * (y - w[0][1]) / (w[1][1] - w[0][1]) })
                    .fold(f32::MIN, f32::max)
            };
            let after = |y: f32| {
                if y < b.y0 - 1e-3 || y > b.y1 + 1e-3 {
                    return before(y);
                }
                let x = keep.iter().filter(|(p, r)| (p[1] - y).abs() <= *r).map(|(p, r)| p[0] + (r * r - (p[1] - y).powi(2)).sqrt()).fold(f32::MIN, f32::max);
                if x == f32::MIN { home } else { x.min(home) }
            };
            let mut ys: Vec<f32> = (0..=240).map(|k| y0 + (y1 - y0) * k as f32 / 240.0).collect();
            ys.extend(old.iter().chain(&line).map(|p| p[1]).chain([b.y0 - 0.01, b.y0, b.y1, b.y1 + 0.01]).filter(|y| *y > y0 && *y < y1));
            ys.sort_by(f32::total_cmp);
            let path = thin(&ys.into_iter().map(|y| [after(y), y]).collect::<Vec<_>>(), STEP);
            // The rest of the outline stays, together with its curves.
            let (first, last) = (near[0], near[near.len() - 1]);
            let ahead = near.len() < 2 || (first + 1) % n == near[1];
            let (from, to) = if ahead { (last, first) } else { (first, last) };
            let mut new: Vec<Node> = (0..(to + n - from) % n).map(|k| nodes[(from + k) % n]).collect();
            let mut path: Vec<Node> = path.into_iter().map(|p| Node { p: back(p), out: None }).collect();
            if !ahead {
                path.reverse();
            }
            // Both ends of the path stand for the old corners; the far one keeps its curve.
            let bend = new.first().and_then(|x| x.out);
            if !new.is_empty() {
                new.remove(0);
            }
            if let Some(z) = path.last_mut() {
                z.out = bend;
            }
            path.extend(new);
            let flat = curve::flat(&path).0;
            if geom::crossed(&flat) || geom::area(&flat).abs() < 16.0 {
                continue;
            }
            match out.iter_mut().find(|x| x.0 == q.id) {
                Some(x) => x.1 = path,
                None => out.push((q.id, path)),
            }
        }
    }
    out.retain(|(id, v)| page.panel(*id).is_some_and(|k| k.nodes() != *v));
    out
}

/// Leaves out points that lie on a straight line.
fn thin(v: &[P], most: f32) -> Vec<P> {
    let (Some(a), Some(z)) = (v.first(), v.last()) else { return vec![] };
    let d = geom::sub(*z, *a);
    let l = geom::len(d).max(1e-6);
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
mod tests {
    use super::*;
    use crate::model::Panel;

    fn grid(cols: usize, rows: usize) -> Page {
        let mut p = Page::print("", 210.0, 297.0);
        (p.gutter_x, p.gutter_y) = (4.0, 6.0);
        p.panels = (0..rows * cols).map(|i| ((i % cols) as f32, (i / cols) as f32)).map(|(c, r)| Panel::new(Rect::new(10.0 + c * 64.0, 10.0 + r * 86.0, 70.0 + c * 64.0, 90.0 + r * 86.0).poly())).collect();
        p
    }

    fn apart(a: &[P], b: &[P]) -> f32 {
        let one = |a: &[P], b: &[P]| {
            let dense = (0..a.len()).flat_map(|i| (0..20).map(move |k| (i, k as f32 / 20.0))).map(|(i, t)| { let z = a[(i + 1) % a.len()]; [a[i][0] + (z[0] - a[i][0]) * t, a[i][1] + (z[1] - a[i][1]) * t] });
            dense.map(|p| if geom::contains(b, p) { 0.0 } else { (0..b.len()).map(|i| geom::dist_to_segment(p, b[i], b[(i + 1) % b.len()])).fold(f32::MAX, f32::min) }).fold(f32::MAX, f32::min)
        };
        one(a, b).min(one(b, a))
    }

    #[test]
    fn neighbours_take_the_room_and_keep_the_gutter() {
        for s in geom::SHAPES {
            let mut p = grid(3, 3);
            let (id, was) = (p.panels[4].id, p.panels[4].bbox());
            let now = geom::shape(s, was);
            let all = around(&p, id, was, &now, &[]);
            let sum = |p: &Page| p.panels.iter().filter(|k| k.id != id).map(|k| geom::area(&k.poly).abs()).sum::<f32>();
            let before = sum(&p);
            p.panels[4].set_shape(now);
            for (q, v) in all {
                p.panel_mut(q).unwrap().set_nodes(&v);
            }
            assert!(sum(&p) >= before - 5.0, "{s}");
            assert_eq!(sum(&p) > before + 50.0, s != "Rectangle", "{s}: {before} {}", sum(&p));
            for i in 0..9 {
                for j in 0..i {
                    let d = apart(&p.panels[i].poly, &p.panels[j].poly);
                    assert!(d > 3.0, "{s}: panels {j} and {i} are {d} mm apart");
                }
            }
        }
    }

    #[test]
    fn a_slanted_panel_gets_a_slanted_neighbour() {
        let p = grid(2, 1);
        let was = p.panels[0].bbox();
        let v = around(&p, p.panels[0].id, was, &geom::shape("Slanted", was), &[]);
        assert_eq!((v.len(), v[0].1.len()), (1, 4), "{v:?}");
        assert!(around(&p, p.panels[0].id, was, &geom::shape("Slanted", was), &[p.panels[1].id]).is_empty());
    }
}
