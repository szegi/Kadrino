//! "Points" mode: splitting a panel's edge, moving points and bending into curves.
use super::canvas::{Drag, Map, reflow};
use super::widgets::section;
use super::*;
use crate::curve::{self, Node};
use crate::geom::{dot, len, lerp};
use egui::{CursorIcon, Pos2, RichText, Shape, Stroke, StrokeKind, Ui, vec2};

/// What the mouse holds or what is selected on the panel's outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Node(usize),
    Edge(usize),
    /// Handle of an edge: the edge number and its end.
    Handle(usize, usize),
    /// The plus sign in the middle of an edge.
    Middle(usize),
}

/// Dragging the outline, always counted from the state at the start of the move.
pub struct Reshape {
    id: u64,
    orig: Vec<Panel>,
    nodes: Vec<Node>,
    grip: Grip,
    t: f32,
    start: P,
}

const NEAR: f32 = 9.0;

impl App {
    pub(super) fn points_mode(&self) -> bool {
        self.tab == Tab::Panels && self.tool == PanelTool::Points
    }

    /// The panel being edited and its points.
    fn shaped(&self) -> Option<(&Panel, Vec<Node>)> {
        let [id] = self.panels[..] else { return None };
        let k = self.page().panel(id)?;
        Some((k, k.edit_nodes()))
    }

    fn grip_of(&self, id: u64, n: usize) -> Option<Grip> {
        self.grip
            .filter(|g| g.0 == id)
            .map(|g| g.1)
            .filter(|g| match g {
                Grip::Node(i) | Grip::Edge(i) | Grip::Middle(i) | Grip::Handle(i, _) => *i < n,
            })
    }

    /// Handles visible at the selected point or edge.
    fn handles(v: &[Node], grip: Option<Grip>) -> Vec<(usize, usize)> {
        let n = v.len();
        let mut out = match grip {
            Some(Grip::Node(i)) => vec![((i + n - 1) % n, 1), (i, 0)],
            Some(Grip::Edge(e) | Grip::Handle(e, _)) => vec![(e, 0), (e, 1)],
            _ => vec![],
        };
        out.retain(|h| v[h.0].out.is_some());
        out
    }

    fn hit_points(&self, m: &Map, s: Pos2) -> Option<(u64, Grip)> {
        let p = m.p(s);
        let near = |q: P| m.s(q).distance(s);
        if let Some((k, v)) = self.shaped() {
            let mut all = vec![];
            for (e, end) in Self::handles(&v, self.grip_of(k.id, v.len())) {
                all.push((near(curve::cubic(&v, e)[1 + end]), Grip::Handle(e, end)));
            }
            all.extend(
                v.iter()
                    .enumerate()
                    .map(|(i, n)| (near(n.p), Grip::Node(i))),
            );
            all.extend(
                (0..v.len())
                    .filter(|e| roomy(m, &v, *e))
                    .map(|e| (near(curve::point(&v, e, 0.5)) + 1.0, Grip::Middle(e))),
            );
            if let Some(g) = all
                .into_iter()
                .filter(|g| g.0 < NEAR)
                .min_by(|a, b| a.0.total_cmp(&b.0))
            {
                return Some((k.id, g.1));
            }
        }
        // The selected panel comes before its neighbour across the gutter.
        let mut best: Option<(f32, u64, Grip)> = None;
        for k in self
            .page()
            .panels
            .iter()
            .rev()
            .filter(|k| geom::contains(&k.bbox().grow(NEAR / m.zoom).poly(), p))
        {
            let v = k.edit_nodes();
            for e in 0..v.len() {
                let d = curve::nearest(&v, e, p).0 * m.zoom
                    - if self.panels == [k.id] { 2.0 } else { 0.0 };
                if d < NEAR && best.is_none_or(|b| d < b.0) {
                    best = Some((d, k.id, Grip::Edge(e)));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    pub(super) fn points_cursor(&self, m: &Map, s: Pos2) -> CursorIcon {
        match self.hit_points(m, s) {
            Some((_, Grip::Middle(_))) => CursorIcon::Copy,
            Some((_, Grip::Edge(_))) => CursorIcon::Grab,
            Some(_) => CursorIcon::Move,
            None => CursorIcon::Default,
        }
    }

    pub(super) fn begin_points(&mut self, m: &Map, s: Pos2) -> Option<Drag> {
        self.select_object(None);
        let start = m.p(s);
        let Some((id, mut grip)) = self.hit_points(m, s) else {
            self.panels = self.page().panel_at(start).into_iter().collect();
            self.grip = None;
            return None;
        };
        self.panels = vec![id];
        let mut nodes = self.page().panel(id)?.edit_nodes();
        let mut t = 0.0;
        match grip {
            Grip::Middle(e) => grip = Grip::Node(curve::split(&mut nodes, e, 0.5)),
            Grip::Edge(e) => {
                t = curve::nearest(&nodes, e, start).1;
                // A grip close to the middle gives an even curve.
                if (0.35..0.65).contains(&t) {
                    t = 0.5;
                }
            }
            _ => {}
        }
        self.grip = Some((id, grip));
        Some(Drag::Shape(Box::new(Reshape {
            id,
            orig: self.page().panels.clone(),
            nodes,
            grip,
            t,
            start,
        })))
    }

    pub(super) fn drag_points(
        &mut self,
        r: &Reshape,
        at: P,
        near: f32,
        snap: bool,
        shift: bool,
        alt: bool,
    ) {
        let d = sub(at, r.start);
        let new = match r.grip {
            Grip::Node(i) | Grip::Middle(i) => {
                let mut to: Vec<P> = r.nodes.iter().map(|n| n.p).collect();
                let mut p = add(to[i], d);
                if snap {
                    p = self.snap_point(p, r.id, &to, near);
                }
                to[i] = p;
                curve::slide(&r.nodes, &to)
            }
            Grip::Edge(e) => curve::bend(&r.nodes, e, r.t, d, if snap { near * 0.6 } else { 0.0 }),
            Grip::Handle(e, end) => {
                let p = add(curve::cubic(&r.nodes, e)[1 + end], d);
                curve::pull(&r.nodes, e, end, p, alt)
            }
        };
        self.reshape(r.id, &r.orig, &r.nodes, &new, !shift);
    }

    /// Puts in the new outline; neighbours across the gutter bend along with it.
    pub(super) fn reshape(
        &mut self,
        id: u64,
        orig: &[Panel],
        old: &[Node],
        new: &[Node],
        linked: bool,
    ) -> bool {
        let Some(i) = orig.iter().position(|k| k.id == id) else {
            return false;
        };
        let was = geom::area(&orig[i].poly);
        let flat = curve::flat(new).0;
        // An outline twisted into an eight would lose a part of the drawing.
        if geom::area(&flat) * was.signum() < 16.0
            || (geom::crossed(&flat) && !geom::crossed(&orig[i].poly))
        {
            return false;
        }
        let page = self.page();
        let linked = linked && self.follow;
        let own = vec![(id, crate::fit::Edit::Own(new.to_vec()))];
        if linked && crate::fit::shaped(orig) {
            self.refit(orig, &own, false);
            return true;
        }
        let mut all = if linked {
            curve::follow(orig, i, old, new, |n| geom::gutter_for(page, n))
        } else {
            vec![]
        };
        let all_alone = all.is_empty();
        all.push((i, new.to_vec()));
        let mut next = orig.to_vec();
        for (j, v) in all {
            next[j] = reflow(&orig[j], &v);
        }
        // Where the edges cannot simply bend together, the panels around fill the room that is left.
        if linked && (all_alone || crate::fit::squeezed(orig, &next, i)) {
            self.refit(orig, &own, false);
            return true;
        }
        self.page_mut().panels = next;
        true
    }

    /// A change from a button or key: splitting, bending or removing a point.
    fn alter(&mut self, linked: bool, f: impl FnOnce(&mut Vec<Node>) -> Option<Grip>) {
        let Some((id, old)) = self.shaped().map(|(k, v)| (k.id, v)) else {
            return;
        };
        let mut new = old.clone();
        let grip = f(&mut new);
        let orig = self.page().panels.clone();
        if self.reshape(id, &orig, &old, &new, linked) {
            self.grip = grip.map(|g| (id, g));
        }
    }

    pub(super) fn click_points(&mut self, m: &Map, s: Pos2) {
        self.select_object(None);
        match self.hit_points(m, s) {
            Some((id, Grip::Middle(e))) => {
                self.panels = vec![id];
                self.split_edge(e, 0.5);
                self.fresh = Some(std::time::Instant::now());
            }
            Some((id, g)) => {
                self.panels = vec![id];
                self.grip = Some((id, g));
            }
            None => {
                self.panels = self.page().panel_at(m.p(s)).into_iter().collect();
                self.grip = None;
            }
        }
    }

    pub(super) fn double_click_points(&mut self, m: &Map, s: Pos2) {
        // The second click on a plus already hits the new point and should not change it.
        if self
            .fresh
            .take()
            .is_some_and(|t| t.elapsed().as_millis() < 700)
        {
            return;
        }
        match self.hit_points(m, s) {
            Some((id, Grip::Node(i))) => {
                self.panels = vec![id];
                self.turn_node(i);
            }
            Some((id, Grip::Edge(e))) => {
                self.panels = vec![id];
                if let Some((_, v)) = self.shaped() {
                    self.split_edge(e, curve::nearest(&v, e, m.p(s)).1);
                }
            }
            _ => {}
        }
    }

    /// The right button removes a point or straightens a curve.
    pub(super) fn right_click_points(&mut self, m: &Map, s: Pos2) {
        match self.hit_points(m, s) {
            Some((id, g @ (Grip::Node(_) | Grip::Edge(_)))) => {
                self.panels = vec![id];
                self.grip = Some((id, g));
                self.delete_grip();
            }
            Some((id, Grip::Middle(e))) => {
                self.grip = Some((id, Grip::Edge(e)));
                self.delete_grip();
            }
            _ => {}
        }
    }

    fn split_edge(&mut self, e: usize, t: f32) {
        self.alter(false, |v| Some(Grip::Node(curve::split(v, e, t))));
    }

    fn turn_node(&mut self, i: usize) {
        self.alter(true, |v| {
            let on = !curve::smooth(v, i);
            curve::set_smooth(v, i, on);
            Some(Grip::Node(i))
        });
    }

    /// Delete in this mode is about a point or curve, never about the whole panel.
    pub(super) fn delete_grip(&mut self) {
        let Some((id, v)) = self.shaped().map(|(k, v)| (k.id, v)) else {
            return self.say("Click a panel first");
        };
        match self.grip_of(id, v.len()) {
            Some(Grip::Node(i)) if v.len() > 3 => self.alter(false, |v| {
                curve::remove(v, i);
                None
            }),
            Some(Grip::Node(_)) => self.say("A panel needs at least three points"),
            Some(Grip::Edge(e) | Grip::Handle(e, _)) if v[e].out.is_some() => {
                self.alter(true, |v| {
                    v[e].out = None;
                    Some(Grip::Edge(e))
                })
            }
            Some(_) => {
                self.say("This edge is already straight. Delete the whole panel in Layout mode")
            }
            None => self.say("Select a point or an edge. Delete the whole panel in Layout mode"),
        }
    }

    /// Buttons below the choice of mode.
    pub(super) fn points_box(&mut self, ui: &mut Ui) {
        let Some((id, v)) = self.shaped().map(|(k, v)| (k.id, v)) else {
            ui.label(RichText::new(tr("Click a panel on the page to see its points.")).strong());
            return;
        };
        match self.grip_of(id, v.len()) {
            Some(Grip::Node(i) | Grip::Middle(i)) => {
                section(ui, "Selected point");
                ui.horizontal_wrapped(|ui| {
                    let round = curve::smooth(&v, i);
                    if ui
                        .button(if round {
                            tr("Make a corner")
                        } else {
                            tr("Smooth")
                        })
                        .on_hover_text(tr("Double-clicking the point does the same"))
                        .clicked()
                    {
                        self.turn_node(i);
                    }
                    if ui
                        .add_enabled(v.len() > 3, egui::Button::new(tr("Delete point")))
                        .clicked()
                    {
                        self.delete_grip();
                    }
                });
            }
            Some(Grip::Edge(e) | Grip::Handle(e, _)) => {
                section(ui, "Selected edge");
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Split in half")).clicked() {
                        self.split_edge(e, 0.5);
                    }
                    for (name, k) in [(tr("Arc outwards"), 0.18), (tr("Arc inwards"), -0.18)] {
                        if ui.button(name).clicked() {
                            self.alter(true, |v| {
                                curve::arc(v, e, k);
                                Some(Grip::Edge(e))
                            });
                        }
                    }
                    if ui
                        .add_enabled(v[e].out.is_some(), egui::Button::new(tr("Straighten")))
                        .clicked()
                    {
                        self.delete_grip();
                    }
                });
            }
            None => {
                ui.label(
                    RichText::new(tr("Click an edge or a point and buttons will appear here."))
                        .size(12.0)
                        .color(theme::muted()),
                );
            }
        }
    }

    pub(super) fn draw_points(&self, p: &egui::Painter, m: &Map, resp: &egui::Response) {
        let over = resp
            .hover_pos()
            .filter(|_| resp.hovered() && self.drag.is_none())
            .and_then(|s| self.hit_points(m, s));
        let line = |v: &[Node], e: usize| -> Vec<Pos2> {
            (0..=curve::STEPS)
                .map(|i| m.s(curve::point(v, e, i as f32 / curve::STEPS as f32)))
                .collect()
        };
        if let Some((id, Grip::Edge(e))) = over
            && let Some(k) = self.page().panel(id)
        {
            p.add(Shape::line(
                line(&k.edit_nodes(), e),
                Stroke::new(4.0, SELECT.gamma_multiply(0.6)),
            ));
        }
        let Some((k, v)) = self.shaped() else { return };
        let grip = self.grip_of(k.id, v.len());
        if let Some(Grip::Edge(e) | Grip::Handle(e, _)) = grip {
            p.add(Shape::line(line(&v, e), Stroke::new(3.5, SELECT)));
        }
        let hot = |g: Grip| over == Some((k.id, g));
        if self.drag.is_none() {
            for e in (0..v.len()).filter(|e| roomy(m, &v, *e)) {
                let s = m.s(curve::point(&v, e, 0.5));
                let on = hot(Grip::Middle(e));
                p.circle(
                    s,
                    if on { 8.0 } else { 6.0 },
                    if on { GUIDE } else { Color32::WHITE },
                    Stroke::new(1.5, GUIDE),
                );
                let c = Stroke::new(1.6, if on { Color32::WHITE } else { GUIDE });
                p.line_segment([s - vec2(3.0, 0.0), s + vec2(3.0, 0.0)], c);
                p.line_segment([s - vec2(0.0, 3.0), s + vec2(0.0, 3.0)], c);
            }
        }
        for (e, end) in Self::handles(&v, grip) {
            let c = curve::cubic(&v, e);
            let (a, b) = (m.s(c[3 * end]), m.s(c[1 + end]));
            p.line_segment([a, b], Stroke::new(1.4, GUIDE));
            p.circle(
                b,
                if hot(Grip::Handle(e, end)) { 6.5 } else { 5.0 },
                GUIDE,
                Stroke::new(1.5, Color32::WHITE),
            );
        }
        for (i, n) in v.iter().enumerate() {
            let s = m.s(n.p);
            let on = grip == Some(Grip::Node(i));
            let r = if on || hot(Grip::Node(i)) { 6.5 } else { 5.0 };
            let (fill, edge) = if on {
                (SELECT, Color32::WHITE)
            } else {
                (Color32::WHITE, SELECT)
            };
            // A circle is a smooth passage, a square is a corner.
            if curve::smooth(&v, i) {
                p.circle(s, r, fill, Stroke::new(1.8, edge));
            } else {
                p.rect(
                    egui::Rect::from_center_size(s, vec2(r, r) * 1.8),
                    0,
                    fill,
                    Stroke::new(1.8, edge),
                    StrokeKind::Middle,
                );
            }
        }
    }

    /// Snaps the point to the axes of other corners, the margin and the middle of nearby points.
    pub(super) fn snap_point(&self, mut p: P, id: u64, own: &[P], near: f32) -> P {
        let page = self.page();
        let mut others: Vec<P> = page
            .panels
            .iter()
            .filter(|k| k.id != id)
            .flat_map(|k| k.corners())
            .chain(page.safe().poly())
            .chain(own.iter().copied())
            .collect();
        // Back exactly onto the straight line between its neighbours.
        let i = (0..own.len())
            .min_by(|a, b| len(sub(own[*a], p)).total_cmp(&len(sub(own[*b], p))))
            .unwrap_or(0);
        let (a, b) = (
            own[(i + own.len() - 1) % own.len()],
            own[(i + 1) % own.len()],
        );
        let ab = sub(b, a);
        let t = dot(sub(p, a), ab) / dot(ab, ab).max(1e-6);
        let on = lerp(a, b, t);
        if (0.05..0.95).contains(&t) && len(sub(on, p)) < near {
            return on;
        }
        others.push(lerp(a, b, 0.5));
        for i in 0..2 {
            if let Some(v) = others
                .iter()
                .map(|o| o[i])
                .filter(|v| (v - p[i]).abs() < near)
                .min_by(|a, b| (a - p[i]).abs().total_cmp(&(b - p[i]).abs()))
            {
                p[i] = v;
            }
        }
        p
    }
}

/// On a short edge the plus sign would cover the points.
fn roomy(m: &Map, v: &[Node], e: usize) -> bool {
    let c = curve::cubic(v, e);
    m.s(c[0]).distance(m.s(c[3])) > 44.0
}
