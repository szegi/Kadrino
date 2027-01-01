//! Correcting a drawn line with points: its shape and its thickness.
use super::canvas::{Drag, Map};
use super::widgets::{section, slider};
use super::*;
use crate::geom::{dist_to_segment, len, norm, sub};
use egui::{Pos2, Shape, Stroke, Ui, vec2};

const NEAR: f32 = 9.0;
/// Distance of a handle of the thickness from the edge of the line, in points of the screen.
const OUT: f32 = 12.0;

/// The line whose points are shown, and the chosen point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nodes {
    pub id: u64,
    pub at: Option<usize>,
}

/// The place of the handle of the thickness beside a point.
fn wide_handle(m: &Map, v: &[P], i: usize, w: f32) -> Pos2 {
    let closed = v.len() > 3 && v[0] == v[v.len() - 1];
    let n = v.len();
    let (a, b) = match i {
        0 if closed => (v[n - 2], v[1]),
        _ => (v[i.saturating_sub(1)], v[(i + 1).min(n - 1)]),
    };
    let d = if len(sub(b, a)) < 1e-4 {
        [1.0, 0.0]
    } else {
        norm(sub(b, a))
    };
    m.s(v[i]) + vec2(d[1], -d[0]) * (w / 2.0 * m.zoom + OUT)
}

impl App {
    /// The line being corrected, its points on the page and their thickness.
    pub(super) fn noded(&self) -> Option<(&Object, Vec<P>, Vec<f32>)> {
        let n = self.nodes.filter(|n| {
            self.object == Some(n.id)
                && self.more.is_empty()
                && (self.tab != Tab::Draw || self.brush.tool == Tool::Points)
                && self.tab != Tab::Panels
        })?;
        let o = self
            .page()
            .object(n.id)
            .filter(|o| o.is_line() && !self.page().fixed(o.id))?;
        let (v, w) = o.line_nodes();
        Some((o, v, w))
    }

    /// Starts or ends correcting the selected line.
    pub(super) fn toggle_nodes(&mut self, id: u64) {
        if self.nodes.is_some_and(|n| n.id == id) {
            self.nodes = None;
            return;
        }
        if self.tab == Tab::Draw || self.tab == Tab::Panels {
            self.tab = Tab::Draw;
            self.brush.tool = Tool::Points;
        }
        self.select_object(Some(id));
        self.nodes = Some(Nodes { id, at: None });
        self.say(
            "Drag a point to change the line, and the diamond beside it to change the thickness",
        );
    }

    fn hit_node(&self, m: &Map, s: Pos2) -> Option<(usize, bool)> {
        let (o, v, w) = self.noded()?;
        let Kind::Stroke(x) = &o.kind else {
            return None;
        };
        if let Some(i) = self.nodes.and_then(|n| n.at).filter(|i| *i < v.len())
            && wide_handle(m, &v, i, x.width * w[i]).distance(s) < NEAR
        {
            return Some((i, true));
        }
        let far = |i: usize| m.s(v[i]).distance(s);
        (0..v.len())
            .filter(|i| far(*i) < NEAR)
            .min_by(|a, b| far(*a).total_cmp(&far(*b)))
            .map(|i| (i, false))
    }

    /// The piece of the line under the pointer.
    fn hit_piece(&self, m: &Map, s: Pos2) -> Option<usize> {
        let (o, v, _) = self.noded()?;
        let (p, line) = (m.p(s), o.line_points());
        let sub_steps = if line.len() > v.len() && v.len() > 2 && o.has_nodes() {
            4
        } else {
            1
        };
        let i = (0..line.len().max(1) - 1).min_by(|&i, &j| {
            dist_to_segment(p, line[i], line[i + 1]).total_cmp(&dist_to_segment(
                p,
                line[j],
                line[j + 1],
            ))
        })?;
        if dist_to_segment(p, line[i], line[i + 1]) * m.zoom > NEAR {
            return None;
        }
        if o.has_nodes() {
            return Some((i / sub_steps).min(v.len().saturating_sub(2)));
        }
        // The line still has all its points: the nearest piece between two nodes.
        (0..v.len() - 1).min_by(|&i, &j| {
            dist_to_segment(p, v[i], v[i + 1]).total_cmp(&dist_to_segment(p, v[j], v[j + 1]))
        })
    }

    pub(super) fn begin_nodes(&mut self, m: &Map, s: Pos2) -> Option<Drag> {
        let id = self.noded()?.0.id;
        if let Some((index, wide)) = self.hit_node(m, s) {
            self.nodes = Some(Nodes {
                id,
                at: Some(index),
            });
            return Some(if wide {
                Drag::Wide { id, index }
            } else {
                Drag::Node { id, index }
            });
        }
        let i = self.hit_piece(m, s)?;
        let index = self.add_node(id, i, m.p(s));
        Some(Drag::Node { id, index })
    }

    /// The "Points" tool: takes the line under the pointer. False when there is none.
    pub(super) fn take_line(&mut self, m: &Map, s: Pos2) -> bool {
        // In a pattern every repetition can be taken; the points show in the tile of the line.
        let page = self.page();
        let spots = page.repeats(m.p(s));
        let far = |o: &Object, p: P| {
            o.line_points()
                .windows(2)
                .map(|w| dist_to_segment(p, w[0], w[1]))
                .fold(f32::MAX, f32::min)
                * m.zoom
        };
        let near = |o: &Object, p: P| {
            o.bounds()
                .grow(NEAR / m.zoom)
                .intersects(&crate::model::Rect::new(p[0], p[1], p[0], p[1]))
        };
        let best = page
            .all_objects()
            .filter(|o| o.is_line() && o.visible && !page.fixed(o.id))
            .flat_map(|o| {
                spots
                    .iter()
                    .filter(move |p| near(o, **p))
                    .map(move |p| (far(o, *p), o.id))
            })
            .filter(|x| x.0 < 14.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, id)) = best else {
            self.select_object(None);
            self.nodes = None;
            return false;
        };
        self.select_object(Some(id));
        self.nodes = Some(Nodes { id, at: None });
        true
    }

    fn add_node(&mut self, id: u64, piece: usize, at: P) -> usize {
        if let Some(o) = self.page_mut().object_mut(id) {
            let (mut v, mut w) = o.line_nodes();
            let k = (w[piece] + w[piece + 1]) / 2.0;
            v.insert(piece + 1, at);
            w.insert(piece + 1, k);
            o.set_line_nodes(&v, w);
        }
        self.nodes = Some(Nodes {
            id,
            at: Some(piece + 1),
        });
        piece + 1
    }

    /// A click in the mode of points; false when it was meant for something else.
    pub(super) fn click_nodes(&mut self, m: &Map, s: Pos2) -> bool {
        let Some(id) = self.noded().map(|n| n.0.id) else {
            return false;
        };
        let hit = self.hit_node(m, s);
        if hit.is_some() || self.hit_piece(m, s).is_some() {
            self.nodes = Some(Nodes {
                id,
                at: hit.map(|h| h.0),
            });
            return true;
        }
        false
    }

    /// A double click removes a point or adds one; on another line it starts correcting it.
    pub(super) fn double_click_nodes(&mut self, m: &Map, s: Pos2) -> bool {
        let Some(id) = self.noded().map(|n| n.0.id) else {
            return false;
        };
        if let Some((i, _)) = self.hit_node(m, s) {
            self.nodes = Some(Nodes { id, at: Some(i) });
            self.delete_node();
        } else if let Some(i) = self.hit_piece(m, s) {
            self.add_node(id, i, m.p(s));
        } else {
            return false;
        }
        true
    }

    /// Removes the chosen point; false when there is none.
    pub(super) fn delete_node(&mut self) -> bool {
        let Some((id, i, n)) = self
            .noded()
            .and_then(|(o, v, _)| Some((o.id, self.nodes?.at.filter(|i| *i < v.len())?, v.len())))
        else {
            return false;
        };
        if let Some(o) = self.page_mut().object_mut(id) {
            let (mut v, mut w) = o.line_nodes();
            let closed = v[0] == v[n - 1];
            if n > if closed { 4 } else { 2 } {
                v.remove(i);
                w.remove(i);
                if closed && (i == 0 || i == n - 1) {
                    // A closed line starts in the next point.
                    if i == 0 {
                        (v[n - 2], w[n - 2]) = (v[0], w[0]);
                    } else {
                        (v[0], w[0]) = (v[n - 2], w[n - 2]);
                    }
                }
                o.set_line_nodes(&v, w);
            }
        }
        self.nodes = Some(Nodes { id, at: None });
        true
    }

    pub(super) fn drag_node(&mut self, m: &Map, id: u64, index: usize, at: P, wide: bool) {
        let Some(o) = self.page_mut().object_mut(id) else {
            return;
        };
        let (mut v, mut w) = o.line_nodes();
        let Kind::Stroke(s) = &o.kind else { return };
        if index >= v.len() {
            return;
        }
        let n = v.len();
        let closed = n > 3 && v[0] == v[n - 1];
        let twin = (closed && (index == 0 || index == n - 1)).then_some(n - 1 - index);
        if wide {
            let near = len(sub(at, v[index])) - OUT / m.zoom;
            w[index] = (near * 2.0 / s.width.max(0.05)).clamp(0.05, 4.0);
        } else {
            v[index] = at;
        }
        if let Some(t) = twin {
            (v[t], w[t]) = (v[index], w[index]);
        }
        o.set_line_nodes(&v, w);
    }

    pub(super) fn show_nodes(&self, m: &Map, p: &egui::Painter) {
        let Some((o, v, w)) = self.noded() else {
            return;
        };
        let Kind::Stroke(s) = &o.kind else { return };
        p.add(Shape::line(
            o.line_points().iter().map(|q| m.s(*q)).collect(),
            Stroke::new(1.2, GUIDE),
        ));
        let at = self.nodes.and_then(|n| n.at);
        if let Some(i) = at.filter(|i| *i < v.len()) {
            let (a, b) = (m.s(v[i]), wide_handle(m, &v, i, s.width * w[i]));
            p.line_segment([a, b], Stroke::new(1.4, GUIDE));
            p.add(Shape::convex_polygon(
                [
                    vec2(0.0, -7.0),
                    vec2(7.0, 0.0),
                    vec2(0.0, 7.0),
                    vec2(-7.0, 0.0),
                ]
                .map(|d| b + d)
                .to_vec(),
                GUIDE,
                Stroke::new(1.5, Color32::WHITE),
            ));
        }
        for (i, q) in v.iter().enumerate() {
            let on = at == Some(i);
            p.circle_filled(m.s(*q), 5.5, if on { GUIDE } else { Color32::WHITE });
            p.circle_stroke(
                m.s(*q),
                5.5,
                Stroke::new(2.0, if on { Color32::WHITE } else { GUIDE }),
            );
        }
    }

    /// The part of the right panel about the points of a line.
    pub(super) fn nodes_part(&mut self, ui: &mut Ui, id: u64) {
        section(ui, "Points of the line");
        let on = self.noded().is_some_and(|n| n.0.id == id);
        if ui
            .add(theme::chip(on, tr("Correct with points").into()))
            .on_hover_text(tr(
                "Shows points on the line. The same with a double click on the line",
            ))
            .clicked()
        {
            self.toggle_nodes(id);
            return;
        }
        if !on {
            return;
        }
        ui.label(egui::RichText::new(tr("Pull the line anywhere to add a point. A double click on a point or Delete removes it.")).size(12.0).color(theme::muted()));
        let Some((_, v, w)) = self.noded() else {
            return;
        };
        let at = self.nodes.and_then(|n| n.at).filter(|i| *i < v.len());
        let mut new = w.clone();
        if let Some(i) = at {
            let mut pc = w[i] * 100.0;
            if slider(ui, "thickness here", &mut pc, 5.0..=400.0, " %") {
                new[i] = pc / 100.0;
                if v.len() > 3 && v[0] == v[v.len() - 1] && (i == 0 || i == v.len() - 1) {
                    new[v.len() - 1 - i] = new[i];
                }
            }
        }
        // The ends alone cannot make a thick middle, so a short line gets points between them.
        let (dense, _) = Object::between(&v, &w);
        let (n, m) = (w.len(), dense.len());
        let mut line = v.clone();
        let place = |i: usize, n: usize| i as f32 / (n - 1).max(1) as f32;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Even"))
                .on_hover_text(tr("The same thickness everywhere"))
                .clicked()
            {
                new = vec![1.0; n];
            }
            if ui.button(tr("Thick middle")).clicked() {
                new = (0..m)
                    .map(|i| 0.25 + 1.35 * (place(i, m) * std::f32::consts::PI).sin())
                    .collect();
                line = dense;
            }
            if ui.button(tr("Thin to thick")).clicked() {
                new = (0..n).map(|i| 0.2 + 1.5 * place(i, n)).collect();
            }
            if ui.button(tr("Thick to thin")).clicked() {
                new = (0..n).map(|i| 1.7 - 1.5 * place(i, n)).collect();
            }
        });
        if new != w
            && let Some(o) = self.page_mut().object_mut(id)
        {
            o.set_line_nodes(&line, new);
        }
        if at.is_some() && ui.button(tr("Remove the point")).clicked() {
            self.delete_node();
        }
    }
}

impl Object {
    /// A drawn line, not poured colour or a dot.
    pub fn is_line(&self) -> bool {
        matches!(&self.kind, Kind::Stroke(s) if s.area.is_empty() && s.pts.len() > 1)
    }

    pub fn has_nodes(&self) -> bool {
        matches!(&self.kind, Kind::Stroke(s) if s.knots || s.sharp)
    }

    /// A few points of the page that give the shape of the line, and the thickness in each.
    pub fn line_nodes(&self) -> (Vec<P>, Vec<f32>) {
        let Kind::Stroke(s) = &self.kind else {
            return (vec![], vec![]);
        };
        let v = self.raw_points();
        let wide = s.widths(v.len());
        let w = |i: usize| wide.get(i).copied().unwrap_or(1.0);
        if s.knots || s.sharp && v.len() < 40 || v.len() < 4 {
            return (v.clone(), (0..v.len()).map(w).collect());
        }
        let long: f32 = v.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        let far = (0..v.len())
            .max_by(|&i, &j| len(sub(v[i], v[0])).total_cmp(&len(sub(v[j], v[0]))))
            .unwrap_or(0);
        let mut most = (long * 0.004).max(0.08);
        let few = loop {
            let mut one = crate::fit::thin(&v[..=far], most);
            if far + 1 < v.len() {
                one.pop();
                one.extend(crate::fit::thin(&v[far..], most));
            }
            if one.len() <= 24 {
                break one;
            }
            most *= 1.35;
        };
        let near = |p: &P| {
            (0..v.len())
                .min_by(|&i, &j| len(sub(v[i], *p)).total_cmp(&len(sub(v[j], *p))))
                .unwrap_or(0)
        };
        let k = few.iter().map(|p| w(near(p))).collect();
        (few, k)
    }

    /// A straight line with three points added between its two ends; other lines stay as they are.
    fn between(v: &[P], w: &[f32]) -> (Vec<P>, Vec<f32>) {
        if v.len() != 2 {
            return (v.to_vec(), w.to_vec());
        }
        let at = |i: usize| i as f32 / 4.0;
        (
            (0..5)
                .map(|i| crate::geom::lerp(v[0], v[1], at(i)))
                .collect(),
            (0..5).map(|i| w[0] + (w[1] - w[0]) * at(i)).collect(),
        )
    }

    pub fn set_line_nodes(&mut self, v: &[P], w: Vec<f32>) {
        self.redraw(v, &[]);
        if let Kind::Stroke(s) = &mut self.kind {
            s.knots = !s.sharp;
            s.wide = if w.iter().all(|k| (k - 1.0).abs() < 1e-3) {
                vec![]
            } else {
                w
            };
        }
        self.fit_row();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave() -> Object {
        let v: Vec<P> = (0..90)
            .map(|i| i as f32 / 89.0)
            .map(|t| {
                [
                    20.0 + t * 60.0,
                    40.0 + (t * std::f32::consts::TAU).sin() * 12.0,
                ]
            })
            .collect();
        Object::drawn(
            "Stroke",
            StrokeObj {
                width: 1.0,
                ..StrokeObj::default()
            },
            &v,
            &[],
        )
    }

    #[test]
    fn points_keep_the_shape_of_the_line() {
        let mut o = wave();
        let was = o.line_points();
        let (v, w) = o.line_nodes();
        assert!(
            (5..25).contains(&v.len()) && w.iter().all(|k| *k == 1.0),
            "{}",
            v.len()
        );
        o.set_line_nodes(&v, w);
        let now = o.line_points();
        let off = was
            .iter()
            .map(|p| {
                now.windows(2)
                    .map(|s| dist_to_segment(*p, s[0], s[1]))
                    .fold(f32::MAX, f32::min)
            })
            .fold(0.0, f32::max);
        assert!(off < 0.8, "{off}");
        // Asked again they are the same points.
        let again = o.line_nodes().0;
        assert!(
            again.len() == v.len() && again.iter().zip(&v).all(|(a, b)| len(sub(*a, *b)) < 1e-3)
        );
    }

    #[test]
    fn a_point_moves_and_the_thickness_stays_with_the_line() {
        let mut a = App::new(&Context::default(), None);
        a.project.pages = vec![Page::print("", 100.0, 100.0)];
        a.page = 0;
        let o = wave();
        let id = o.id;
        a.page_mut().insert(None, L_INK, o);
        a.tab = Tab::Elements;
        a.toggle_nodes(id);
        let m = Map {
            rect: egui::Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0)),
            center: [50.0, 50.0],
            zoom: 4.0,
        };
        let n = a.noded().unwrap().1.len();
        // Pulling the line adds a point.
        let at = a.noded().unwrap().0.line_points()[4];
        let hit = a.begin_nodes(&m, m.s(at));
        assert!(hit.is_some());
        let i = a.nodes.unwrap().at.unwrap();
        a.drag_node(&m, id, i, [30.0, 80.0], false);
        assert!(len(sub(a.noded().unwrap().1[i], [30.0, 80.0])) < 0.01);
        a.drag_node(&m, id, i, [30.0, 80.0 + OUT / 4.0 + 1.5], true);
        assert!((a.noded().unwrap().2[i] - 3.0).abs() < 0.01);
        let o = a.page().object(id).unwrap().clone();
        let page = a.page().clone();
        assert!(a.store.render(&page, page.trim(), 2.0, true).is_ok() && o.line_points().len() > n);
        a.nodes = Some(Nodes { id, at: Some(i) });
        assert!(a.delete_node());
        assert!(a.noded().unwrap().1.iter().all(|p| p[1] < 60.0));
        a.select_object(None);
        assert!(a.noded().is_none() && !a.delete_node());
    }

    #[test]
    fn corners_of_an_uneven_shape_are_filled() {
        let mut p = Page::print("", 100.0, 100.0);
        let v = [
            [20.0, 20.0],
            [80.0, 20.0],
            [80.0, 70.0],
            [20.0, 70.0],
            [20.0, 20.0],
        ];
        let mut o = Object::drawn(
            "",
            StrokeObj {
                width: 4.0,
                sharp: true,
                ..StrokeObj::default()
            },
            &v,
            &[],
        );
        o.set_line_nodes(&v, vec![0.5, 1.5, 1.0, 2.0, 0.5]);
        p.insert(None, L_INK, o);
        let pm = Store::default().render(&p, p.trim(), 5.0, true).unwrap();
        let dark =
            |x: f32, y: f32| pm.pixel((x * 5.0) as u32, (y * 5.0) as u32).unwrap().red() < 60;
        // The corners, and the sides right beside them, where the line used to be cut off.
        for q in v {
            assert!(dark(q[0], q[1]));
        }
        assert!(dark(78.0, 20.0) && dark(80.0, 22.0) && dark(22.0, 70.0) && dark(20.0, 68.0));
        assert!(!dark(50.0, 45.0) && !dark(75.0, 25.0));
    }

    #[test]
    fn a_straight_line_can_have_a_thick_middle() {
        let (v, w) = Object::between(&[[0.0, 0.0], [40.0, 0.0]], &[1.0, 2.0]);
        assert_eq!((v.len(), v[2], w[2]), (5, [20.0, 0.0], 1.5));
    }

    #[test]
    fn rubbing_a_quick_stroke_keeps_its_curve() {
        let mut a = App::new(&Context::default(), None);
        a.project.pages = vec![Page::print("", 100.0, 100.0)];
        a.page = 0;
        let o = Object::drawn(
            "",
            StrokeObj {
                width: 1.0,
                ..StrokeObj::default()
            },
            &[[10.0, 50.0], [50.0, 10.0], [90.0, 50.0]],
            &[],
        );
        let was = crate::scene::smooth(&crate::scene::smooth(&o.raw_points()));
        a.page_mut().insert(None, L_INK, o);
        a.brush.layer = L_INK.into();
        (a.brush.rub, a.brush.width) = (crate::app::Rub::Part, 3.0);
        let m = Map {
            rect: egui::Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0)),
            center: [50.0, 50.0],
            zoom: 4.0,
        };
        a.erase(&m, was[was.len() / 2]);
        assert_eq!(a.page().objects.len(), 2);
        for p in a.page().objects.iter().flat_map(|o| o.line_points()) {
            assert!(
                was.windows(2).any(|s| dist_to_segment(p, s[0], s[1]) < 1.0),
                "{p:?}"
            );
        }
    }
}
