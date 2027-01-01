//! The Draw tab: brushes, even shapes, the bucket, the rubber, symmetry and perspective.
use super::canvas::{Drag, Map};
use super::widgets::{card, color, pick, section, slider, switch, tick, title};
use super::*;
use crate::draw::{self, Sheet};
use crate::geom::{len, sub};
use egui::{Pos2, RichText, Shape, Stroke, Ui, vec2};

/// Time of holding the pointer still that turns a line into an even shape.
const HOLD: f32 = 0.55;

impl App {
    pub(super) fn draw_tab(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Draw",
            tr("Nothing snaps while you draw. A stroke is clipped to the panel where it started."),
        );
        let small =
            |ui: &mut Ui, s: &str| ui.label(RichText::new(tr(s)).size(12.0).color(theme::muted()));
        switch(
            ui,
            &[
                (Tool::Pen, "Brush"),
                (Tool::Form, "Shapes"),
                (Tool::Bucket, "Bucket"),
                (Tool::Eraser, "Eraser"),
                (Tool::Points, "Points"),
            ],
            &mut self.brush.tool,
        );
        let tool = self.brush.tool;
        match tool {
            Tool::Pen => {
                small(
                    ui,
                    "Hold the pointer still at the end of a stroke, and a wobbly circle, rectangle, triangle or line becomes even.",
                );
            }
            Tool::Form => {
                switch(
                    ui,
                    &[
                        (Form::Line, "Line"),
                        (Form::Box, "Rectangle"),
                        (Form::Oval, "Oval"),
                        (Form::Triangle, "Triangle"),
                    ],
                    &mut self.brush.form,
                );
                small(
                    ui,
                    "Drag on the page. With Shift the sides are equal and a line keeps to even angles.",
                );
            }
            Tool::Bucket => {
                small(
                    ui,
                    "Click inside an outline to pour colour. It goes under the ink. Click poured colour to change it.",
                );
                slider(ui, "close breaks", &mut self.brush.gap, 0.0..=10.0, " mm");
                small(
                    ui,
                    "Breaks in the lines up to this width do not let the colour out.",
                );
            }
            Tool::Points => {
                small(
                    ui,
                    "Click a drawn line to show its points. Drag a point to change the shape, and the diamond beside it to change the thickness.",
                );
                let id = self.noded().map(|n| n.0.id);
                if let Some(id) = id {
                    self.nodes_part(ui, id);
                }
            }
            Tool::Eraser => {
                switch(
                    ui,
                    &[
                        (Rub::Part, "A part"),
                        (Rub::Crossing, "To a crossing"),
                        (Rub::Whole, "Whole lines"),
                    ],
                    &mut self.brush.rub,
                );
                small(
                    ui,
                    match self.brush.rub {
                        Rub::Part => "Rubs out only what you touch, on the layer chosen below.",
                        Rub::Crossing => {
                            "Rubs out a line up to the nearest lines that cross it. Good for ends that stick out."
                        }
                        Rub::Whole => "One touch removes the whole line.",
                    },
                );
            }
        }
        let pens = matches!(tool, Tool::Pen | Tool::Form);
        if pens {
            section(ui, "What the line is made of");
            switch(
                ui,
                &[(false, "Ink"), (true, "Things")],
                &mut self.brush.things,
            );
        }
        let things = pens && self.brush.things;
        if things {
            self.things_part(ui);
        }
        if !matches!(tool, Tool::Bucket | Tool::Points) && !things {
            switch(
                ui,
                &[(0.7, "Thin"), (1.6, "Medium"), (4.0, "Thick")],
                &mut self.brush.width,
            );
            slider(ui, "Thickness", &mut self.brush.width, 0.1..=12.0, " mm");
        }
        if !matches!(tool, Tool::Eraser | Tool::Points) && !things {
            color(ui, "Colour", &mut self.brush.color);
            ui.horizontal(|ui| {
                for c in [
                    BLACK,
                    WHITE,
                    [229, 50, 45],
                    [44, 120, 220],
                    [255, 214, 0],
                    [64, 170, 84],
                    [255, 122, 26],
                    [130, 130, 138],
                ] {
                    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
                    let on = self.brush.color == c;
                    ui.painter().rect(
                        r,
                        5,
                        Color32::from_rgb(c[0], c[1], c[2]),
                        Stroke::new(
                            if on { 2.5 } else { 1.0 },
                            if on { theme::accent() } else { theme::muted() },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if resp.clicked() {
                        self.brush.color = c;
                    }
                }
            });
        }
        if things {
            small(ui, "Keys: [ and ] size, E eraser, Esc ends drawing.");
        } else if tool != Tool::Points {
            small(
                ui,
                "Keys: [ and ] thickness, E eraser, Alt + click takes a colour, Esc ends drawing.",
            );
        }
        if pens && !things {
            section(ui, "Brushes");
            self.brush_cards(ui);
            if self.brush.nib == Nib::Pen {
                tick(ui, &mut self.brush.taper, tr("Tapered ends, like ink"));
            }
        }
        if !matches!(tool, Tool::Bucket | Tool::Points) {
            section(ui, "Layer");
            let all = [
                (L_SKETCH, "Sketch"),
                (L_INK, "Ink"),
                (L_COLOR, "Colour"),
                (L_BG, "Background"),
            ];
            let mut on = all
                .iter()
                .map(|a| a.0)
                .find(|n| self.brush.layer == *n)
                .unwrap_or_default();
            if switch(ui, &all, &mut on) {
                self.brush.layer = on.into();
            }
            if on == L_SKETCH {
                small(ui, "The sketch is not exported.");
            }
            section(ui, "Symmetry");
            // The axis stays from another page, or from a page to a small tile.
            let t = self.page().trim();
            if self.drag.is_none()
                && !(t.x0..=t.x1).contains(&self.brush.axis[0])
                    | !(t.y0..=t.y1).contains(&self.brush.axis[1])
            {
                self.brush.axis = self.axis_home();
            }
            let was = self.brush.mirror;
            pick(
                ui,
                "mirror",
                tr("Repeat"),
                &Mirror::ALL,
                &mut self.brush.mirror,
            );
            if was == Mirror::None && self.brush.mirror != was {
                (self.brush.axis, self.brush.turn) = (self.axis_home(), 0.0);
            }
            if matches!(self.brush.mirror, Mirror::Round | Mirror::Snow) {
                let mut n = self.brush.times as f32;
                slider(ui, "how many times", &mut n, 2.0..=24.0, "");
                self.brush.times = n.round() as usize;
            }
            if self.brush.mirror != Mirror::None {
                if self.brush.mirror.leans() {
                    slider(ui, "axis angle", &mut self.brush.turn, -180.0..=180.0, "°");
                    small(
                        ui,
                        "Drag the round handle on the page to move the middle, and the full one to lean the axis. Shift leans it in even steps.",
                    );
                } else {
                    small(ui, "Drag the round handle on the page to move the middle.");
                }
                if ui
                    .button(tr(if self.pattern.is_some() {
                        "To the middle of the tile"
                    } else {
                        "To the middle of the panel"
                    }))
                    .clicked()
                {
                    self.brush.axis = self.axis_home();
                }
            }
        }
        self.pattern_list(ui);
        section(ui, "Perspective");
        tick(ui, &mut self.perspective, tr("Show the perspective grid"));
        if self.perspective {
            tick(ui, &mut self.brush.deep, tr("Lines keep to the grid")).on_hover_text(tr(
                "A stroke becomes a straight line: towards the vanishing point, upright or level",
            ));
            let mut v = self.vanish.map(|v| v * 100.0);
            slider(ui, "vanishing point", &mut v[0], -50.0..=150.0, " %");
            slider(ui, "horizon", &mut v[1], 0.0..=100.0, " %");
            self.vanish = v.map(|v| v / 100.0);
            small(
                ui,
                "The grid helps you draw backgrounds. It is never printed or exported.",
            );
        }
    }

    /// Symmetry from the command search: the axis starts in the middle.
    pub(super) fn turn_on(&mut self, m: Mirror) {
        self.open_tab(Tab::Draw);
        if matches!(self.brush.tool, Tool::Bucket | Tool::Points) {
            self.brush.tool = Tool::Pen;
        }
        self.brush.mirror = m;
        (self.brush.axis, self.brush.turn) = (self.axis_home(), 0.0);
        self.say("Symmetry is on. Drag the round handle on the page to move the middle.");
    }

    fn brush_cards(&mut self, ui: &mut Ui) {
        self.cards(ui, 120.0, 74.0, BRUSHES.len(), |s, ui, i, size| {
            let (name, nib, width, taper) = BRUSHES[i];
            let t = s.thumb(ui.ctx(), &format!("brush{i}"), || {
                let pts: Vec<P> = (0..40)
                    .map(|k| k as f32 / 39.0)
                    .map(|t| {
                        [
                            5.0 + t * 30.0,
                            7.5 - (t * std::f32::consts::TAU).sin() * 3.6,
                        ]
                    })
                    .collect();
                (
                    vec![Object::drawn(
                        "",
                        StrokeObj {
                            nib,
                            width,
                            taper,
                            ..StrokeObj::default()
                        },
                        &pts,
                        &[],
                    )],
                    [40.0, 15.0],
                )
            });
            let b = &s.brush;
            let on = b.nib == nib
                && (nib != Nib::Pen || b.taper == taper && (b.width - width).abs() < 0.01);
            if card(ui, size, t.as_ref(), name, on).clicked() {
                (s.brush.nib, s.brush.width, s.brush.taper) = (nib, width, taper);
            }
        });
    }

    /// The middle of the selected panel, of the only one, or of the page.
    pub(super) fn axis_home(&self) -> P {
        let page = self.page();
        let one = self
            .panels
            .first()
            .copied()
            .or(self.object.and_then(|o| page.owner(o)))
            .or((page.panels.len() == 1).then(|| page.panels[0].id));
        one.and_then(|id| page.panel(id))
            .map_or(page.trim(), |k| k.bbox())
            .center()
    }

    /// The vanishing point on the page when lines keep to the grid.
    fn deep(&self) -> Option<P> {
        let page = self.page();
        (self.perspective && self.brush.deep)
            .then(|| [page.w * self.vanish[0], page.h * self.vanish[1]])
    }

    pub(super) fn images(&self, v: &[P]) -> Vec<Vec<P>> {
        self.brush
            .mirror
            .images(self.brush.axis, self.brush.turn, self.brush.times, v)
    }

    pub(super) fn begin_drawing(&mut self, m: &Map, s: Pos2) -> Drag {
        let p = m.p(s);
        if self.brush.mirror != Mirror::None
            && !matches!(self.brush.tool, Tool::Bucket | Tool::Points)
            && m.s(self.brush.axis).distance(s) < 11.0
        {
            return Drag::Axis;
        }
        if self.brush.mirror.leans()
            && !matches!(self.brush.tool, Tool::Bucket | Tool::Points)
            && self.lean_grip(m).distance(s) < 11.0
        {
            return Drag::Lean;
        }
        match self.brush.tool {
            Tool::Pen => Drag::Draw {
                pts: vec![p],
                still: std::time::Instant::now(),
                even: None,
            },
            Tool::Form => Drag::Form {
                from: p,
                pts: vec![p],
                sharp: false,
            },
            Tool::Bucket | Tool::Points => Drag::Pour,
            Tool::Eraser => {
                self.erase(m, p);
                Drag::Erase { last: p }
            }
        }
    }

    pub(super) fn click_drawing(&mut self, m: &Map, at: P) {
        match self.brush.tool {
            Tool::Pen => self.commit_stroke(&[at], false),
            Tool::Form => self.say("Drag on the page to draw a shape"),
            Tool::Bucket => self.pour_at(at),
            Tool::Points => {}
            Tool::Eraser => self.erase(m, at),
        }
    }

    pub(super) fn draw_on(
        &self,
        m: &Map,
        pts: &mut Vec<P>,
        still: &mut std::time::Instant,
        even: &mut Option<bool>,
        at: P,
    ) {
        if let Some(v) = self.deep() {
            let from = pts[0];
            *pts = vec![from, draw::in_perspective(from, at, v)];
            *even = Some(true);
            return;
        }
        if even.is_some() {
            return;
        }
        if pts
            .last()
            .is_none_or(|l| len(sub(*l, at)) > 1.2 / m.zoom.max(1.0))
        {
            pts.push(at);
            *still = std::time::Instant::now();
        } else if still.elapsed().as_secs_f32() > HOLD
            && let Some((v, sharp)) = draw::tidy(pts)
        {
            (*pts, *even) = (v, Some(sharp));
        }
    }

    pub(super) fn form_to(&self, from: P, at: P, shift: bool) -> (Vec<P>, bool) {
        let at = self
            .deep()
            .filter(|_| self.brush.form == Form::Line)
            .map_or(at, |v| draw::in_perspective(from, at, v));
        draw::form(
            self.brush.form,
            from,
            at,
            shift && (self.brush.form != Form::Line || self.deep().is_none()),
        )
    }

    pub(super) fn show_drawing(&self, m: &Map, p: &egui::Painter, pts: &[P]) {
        // A held pointer sends no events, but the time runs.
        p.ctx().request_repaint_after_secs(0.1);
        if self.thing().is_some() {
            // The things themselves come with the page; this only shows the way at once.
            for v in self.images(pts) {
                p.add(Shape::line(
                    v.iter().map(|q| m.s(*q)).collect(),
                    Stroke::new(1.5, super::GUIDE.gamma_multiply(0.7)),
                ));
            }
            return;
        }
        let c = self.brush.color;
        let fade = if self.brush.nib == Nib::Marker {
            0.55
        } else {
            1.0
        };
        let s = Stroke::new(
            (self.brush.width * m.zoom).max(1.0),
            Color32::from_rgb(c[0], c[1], c[2]).gamma_multiply(fade),
        );
        for v in self.images(pts) {
            p.add(Shape::line(v.iter().map(|q| m.s(*q)).collect(), s));
        }
    }

    /// The handle that leans the axis; it lies on the axis, a fixed way from the middle on the screen.
    fn lean_grip(&self, m: &Map) -> Pos2 {
        let b = &self.brush;
        let w = b
            .mirror
            .axes(b.turn, b.times)
            .first()
            .copied()
            .unwrap_or_default();
        let (s, k) = (w * std::f32::consts::TAU).sin_cos();
        m.s(b.axis) + vec2(k, s) * 64.0
    }

    pub(super) fn lean_axis(&mut self, at: P, steps: bool) {
        let d = sub(at, self.brush.axis);
        if len(d) < 0.01 {
            return;
        }
        let home = if self.brush.mirror == Mirror::Up {
            0.0
        } else {
            -90.0
        };
        let t = d[1].atan2(d[0]).to_degrees() - home;
        // Shift goes in steps; without it only the straight and the diagonal axis hold on lightly.
        let (step, near) = if steps { (15.0, 90.0) } else { (45.0, 2.5) };
        let even = (t / step).round() * step;
        let t = if (t - even).abs() < near { even } else { t };
        self.brush.turn = (t + 180.0).rem_euclid(360.0) - 180.0;
    }

    /// The lines of the symmetry with a handle in the middle.
    pub(super) fn show_axis(&self, p: &egui::Painter, m: &Map) {
        let (b, page) = (&self.brush, m.rect(self.page().trim()));
        if matches!(b.tool, Tool::Bucket | Tool::Points) {
            return;
        }
        let c = m.s(b.axis);
        let far = page.width() + page.height();
        if b.mirror == Mirror::None {
            return;
        }
        let clip = p.with_clip_rect(page.intersect(p.clip_rect()));
        for w in b.mirror.axes(b.turn, b.times) {
            let (s, k) = (w * std::f32::consts::TAU).sin_cos();
            clip.extend(Shape::dashed_line(
                &[c, c + vec2(k, s) * far],
                Stroke::new(1.5, super::GUIDE),
                7.0,
                5.0,
            ));
        }
        if b.mirror.leans() {
            let h = self.lean_grip(m);
            p.line_segment([c, h], Stroke::new(1.5, super::GUIDE));
            p.circle_filled(h, 6.0, super::GUIDE);
            p.circle_stroke(h, 6.0, Stroke::new(1.5, Color32::WHITE));
        }
        p.circle_filled(c, 7.0, Color32::WHITE);
        p.circle_stroke(c, 7.0, Stroke::new(2.0, super::GUIDE));
        p.circle_filled(c, 2.5, super::GUIDE);
    }

    /// Whether the layer of the brush can take a new drawing in this panel.
    pub(super) fn layer_open(&mut self, panel: Option<u64>, layer: &str) -> bool {
        let shut = panel
            .and_then(|id| self.page().panel(id))
            .and_then(|k| k.layers.iter().find(|l| l.name == layer))
            .is_some_and(|l| l.locked || !l.visible);
        if shut {
            self.fail(tf(
                "The {layer} layer is locked or hidden. Use the lock or the eye in the Layers tab",
                &[&tr(layer)],
            ));
        }
        !shut
    }

    pub(super) fn commit_stroke(&mut self, pts: &[P], sharp: bool) {
        if self.thing().is_some() {
            return self.commit_things(pts, sharp);
        }
        let b = &self.brush;
        let s = StrokeObj {
            width: b.width,
            color: b.color,
            taper: b.taper && b.nib == Nib::Pen,
            nib: b.nib,
            sharp,
            ..StrokeObj::default()
        };
        let layer = b.layer.clone();
        // The panel is chosen where the stroke began, for each reflection separately.
        for v in self.images(pts) {
            let panel = self.page().panel_at(v[0]);
            if !self.layer_open(panel, &layer) {
                continue;
            }
            let mut o = Object::drawn("Stroke", s.clone(), &v, &[]);
            o.pos = self.page().wrapped(o.pos);
            self.page_mut().insert(panel, &layer, o);
        }
    }

    /// Rubs out at a point and at its reflections.
    pub(super) fn erase(&mut self, m: &Map, at: P) {
        let (rub, layer) = (self.brush.rub, self.brush.layer.clone());
        let r = match rub {
            Rub::Part => (self.brush.width / 2.0).max(2.0 / m.zoom),
            Rub::Crossing => 4.0 / m.zoom,
            Rub::Whole => 3.0 / m.zoom.max(0.5) + self.brush.width,
        };
        for v in self.images(&[at]) {
            let page = self.page_mut();
            for at in page.repeats(v[0]) {
                rub_page(page, &layer, rub, at, r);
            }
        }
    }

    /// Pours colour into the area under a point.
    pub(super) fn pour_at(&mut self, at: P) {
        let at = self.page().wrapped(at);
        let panel = self.page().panel_at(at);
        let layer = if self.brush.layer == L_BG {
            L_BG
        } else {
            L_COLOR
        };
        if !self.layer_open(panel, layer) {
            return;
        }
        let color = self.brush.color;
        // Colour poured before under the pointer.
        let old = {
            let page = self.page();
            let spots = page.repeats(at);
            let mine = |o: &&Object| {
                o.visible
                    && !page.fixed(o.id)
                    && matches!(&o.kind, Kind::Stroke(s) if !s.area.is_empty())
                    && spots.iter().any(|p| o.hit(*p))
            };
            match panel.and_then(|id| page.panel(id)) {
                Some(k) => k.objects().filter(mine).last().map(|o| o.id),
                None => page.objects.iter().rfind(mine).map(|o| o.id),
            }
        };
        let Some(area) = self.poured_area(panel, at) else {
            return self.say("There is no room for colour here. Click inside an outline");
        };
        let size = |v: &[Vec<P>]| v.iter().map(|r| geom::area(r)).sum::<f32>().abs();
        if let Some(o) = old.and_then(|id| self.page_mut().object_mut(id)) {
            let same = size(&o.poured()) < size(&area) * 1.25 + 1.0;
            if let Kind::Stroke(s) = &mut o.kind
                && same
            {
                s.color = color;
                return;
            }
        }
        let o = Object::drawn(
            "Poured colour",
            StrokeObj {
                color,
                width: 0.0,
                ..StrokeObj::default()
            },
            &[],
            &area,
        );
        let page = self.page_mut();
        let Some(k) = panel.and_then(|id| page.panel_mut(id)) else {
            // Outside panels colour lies under everything that is there.
            let n = page
                .objects
                .iter()
                .rposition(|x| matches!(&x.kind, Kind::Stroke(s) if !s.area.is_empty()))
                .map_or(0, |i| i + 1);
            return page.objects.insert(
                n,
                Object {
                    loose: layer.into(),
                    ..o
                },
            );
        };
        let list = &mut k.layer_mut(layer).objects;
        // On a picture or a character the colour has to lie on top of it, otherwise under all the lines.
        let over = list
            .iter()
            .rposition(|x| x.visible && !matches!(x.kind, Kind::Stroke(_)) && x.hit(at))
            .map_or(0, |i| i + 1);
        let last = list
            .iter()
            .rposition(|x| matches!(&x.kind, Kind::Stroke(s) if !s.area.is_empty()))
            .map_or(0, |i| i + 1);
        list.insert(over.max(last), o);
    }

    /// The outlines of the area of one colour under a point, in mm.
    fn poured_area(&self, panel: Option<u64>, at: P) -> Option<Vec<Vec<P>>> {
        let sketch = self.brush.layer == L_SKETCH;
        let mut page = self.page().clone();
        // Words, tones and the sketch do not stop the colour.
        let stays = |o: &Object, layer: &str| {
            !matches!(o.kind, Kind::Bubble(_) | Kind::Text(_) | Kind::Tone(_))
                && (sketch || layer != L_SKETCH)
        };
        page.panels
            .retain(|k| Some(k.id) == panel || panel.is_none());
        for l in page.panels.iter_mut().flat_map(|k| &mut k.layers) {
            let name = l.name.clone();
            l.objects.retain(|o| stays(o, &name));
        }
        page.objects.retain(|o| stays(o, &o.loose));
        let k = panel.and_then(|id| page.panel(id)).cloned();
        let whole = if page.wrap.is_some() {
            Rect::new(
                at[0] - page.w * 1.5,
                at[1] - page.h * 1.5,
                at[0] + page.w * 1.5,
                at[1] + page.h * 1.5,
            )
        } else {
            page.trim()
        };
        // A long strip as a whole would have too few pixels for thin lines, so only a part of it is looked at.
        let whole = if whole.h() > 400.0 && page.wrap.is_none() {
            Rect::new(
                whole.x0,
                (at[1] - 200.0).max(whole.y0),
                whole.x1,
                (at[1] + 200.0).min(whole.y1),
            )
        } else {
            whole
        };
        let r = k.as_ref().map_or(whole, |k| k.bbox());
        if at[0] <= r.x0 || at[0] >= r.x1 || at[1] <= r.y0 || at[1] >= r.y1 {
            return None;
        }
        let scale = (1500.0 / r.w().max(r.h())).clamp(1.0, 12.0);
        let pm = self.store.render(&page, r, scale, false).ok()?;
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let px: Vec<[u8; 4]> = pm
            .pixels()
            .iter()
            .map(|p| [p.red(), p.green(), p.blue(), p.alpha()])
            .collect();
        let inside = |v: &[P]| {
            draw::filled(
                &v.iter()
                    .map(|p| [(p[0] - r.x0) * scale, (p[1] - r.y0) * scale])
                    .collect::<Vec<P>>(),
                w,
                h,
            )
        };
        // Without a panel the frames stop the colour, not their insides.
        let shut: Vec<Vec<P>> = if k.is_none() {
            page.panels.iter().map(|k| k.outline()).collect()
        } else {
            vec![]
        };
        let ring = k.as_ref().map(|k| k.outline());
        let boxed = k.as_ref().is_some_and(|k| k.is_box());
        let mut open = ring
            .as_ref()
            .filter(|_| !boxed)
            .map_or_else(|| vec![true; w * h], |v| inside(v));
        for v in &shut {
            open.iter_mut()
                .zip(inside(v))
                .for_each(|(o, shut)| *o &= !shut);
        }
        let seed = ((at[1] - r.y0) * scale) as usize * w + ((at[0] - r.x0) * scale) as usize;
        if seed >= px.len() || !open[seed] {
            return None;
        }
        let on = draw::pour(
            &Sheet {
                w,
                h,
                px: &px,
                open: &open,
            },
            seed,
            self.brush.gap * scale,
            (0.22 * scale).ceil() as usize,
        );
        let v: Vec<Vec<P>> = draw::rings(&on, w, h, 0.25 * scale * scale)
            .into_iter()
            .map(|v| {
                v.into_iter()
                    .map(|p| [r.x0 + p[0] / scale, r.y0 + p[1] / scale])
                    .collect()
            })
            .collect();
        (!v.is_empty()).then_some(v)
    }
}

/// Rubs out drawings of one layer at a point.
fn rub_page(page: &mut Page, layer: &str, how: Rub, at: P, r: f32) {
    // Only drawings near the pointer, so long lists stay quick.
    let near = |o: &Object| {
        matches!(o.kind, Kind::Stroke(_))
            && o.visible
            && !o.locked
            && o.bounds()
                .grow(r)
                .intersects(&Rect::new(at[0] - r, at[1] - r, at[0] + r, at[1] + r))
    };
    let crossing = how == Rub::Crossing;
    // Lines that can cross the ones to be rubbed out; without any of those there is nothing to look for.
    let lines = |v: &[Object], hit: &[Rect]| -> Vec<(u64, Vec<P>)> {
        v.iter()
            .filter(|o| {
                crossing
                    && o.visible
                    && o.row().is_none()
                    && hit.iter().any(|h| h.intersects(&o.bounds()))
            })
            .map(|o| (o.id, o.line_points()))
            .filter(|l| l.1.len() > 1)
            .collect()
    };
    let work =
        |list: &mut Vec<Object>, others: &[(u64, Vec<P>)], mine: &dyn Fn(&Object) -> bool| {
            let mut i = 0;
            while i < list.len() {
                if near(&list[i])
                    && mine(&list[i])
                    && let Some(new) = rubbed(&list[i], how, others, at, r)
                {
                    let n = new.len();
                    list.splice(i..=i, new);
                    i += n;
                    if crossing {
                        // One line at a time; the next one has its turn when the pointer moves on.
                        return;
                    }
                } else {
                    i += 1;
                }
            }
        };
    let hit: Vec<Rect> = page
        .objects
        .iter()
        .filter(|o| o.loose == layer && near(o))
        .map(|o| o.bounds())
        .collect();
    let others = lines(&page.objects, &hit);
    work(&mut page.objects, &others, &|o| o.loose == layer);
    for k in &mut page.panels {
        let hit: Vec<Rect> = k
            .layers
            .iter()
            .filter(|l| l.name == layer)
            .flat_map(|l| &l.objects)
            .filter(|o| near(o))
            .map(|o| o.bounds())
            .collect();
        if hit.is_empty() {
            continue;
        }
        let others: Vec<(u64, Vec<P>)> = k
            .layers
            .iter()
            .filter(|l| l.visible && l.name != L_SKETCH || l.name == layer)
            .flat_map(|l| lines(&l.objects, &hit))
            .collect();
        for l in k
            .layers
            .iter_mut()
            .filter(|l| l.name == layer && !l.locked && l.visible)
        {
            work(&mut l.objects, &others, &|_| true);
        }
    }
}

/// What is left of one drawing, or None when the rubber does not touch it.
fn rubbed(o: &Object, how: Rub, others: &[(u64, Vec<P>)], at: P, r: f32) -> Option<Vec<Object>> {
    let Kind::Stroke(s) = &o.kind else {
        return None;
    };
    if !s.area.is_empty() {
        let area = o.poured();
        if how != Rub::Part {
            return draw::within(&area, at).then(Vec::new);
        }
        let ring: Vec<P> = (0..20)
            .map(|i| (i as f32 / 20.0 * std::f32::consts::TAU).sin_cos())
            .map(|(y, x)| [at[0] + x * r, at[1] + y * r])
            .collect();
        let touched = draw::within(&area, at) || ring.iter().any(|p| draw::within(&area, *p));
        if !touched {
            return None;
        }
        let n = area.len();
        let mut all = area;
        all.push(ring);
        let left = crate::clip::trace(&all, |v, p| {
            v[..n].iter().filter(|x| x.winding(p) != 0).count() % 2 == 1 && v[n].winding(p) == 0
        });
        let left: Vec<Vec<P>> = left
            .into_iter()
            .filter(|v| geom::area(v).abs() > 0.05)
            .collect();
        if left.is_empty() {
            return Some(vec![]);
        }
        let mut new = o.clone();
        new.redraw(&[], &left);
        return Some(vec![new]);
    }
    if o.row().is_some_and(|r| r.fills()) {
        return o
            .rub_area(
                at,
                if how == Rub::Part { r } else { 0.0 },
                how == Rub::Whole,
            )
            .map(|n| n.into_iter().collect());
    }
    let v = o.line_points();
    let wide = s.widths(v.len());
    // A tree is touched by its crown too, and only the part of the ground under it goes.
    let (at, body) = match &s.row {
        Some(row) if row.upright() => (o.foot_under(at), 0.0),
        _ => (at, s.width / 2.0),
    };
    let how = if s.row.is_some() && how == Rub::Crossing {
        Rub::Part
    } else {
        how
    };
    let pieces = match how {
        Rub::Whole => draw::rub(&v, at, r).map(|_| vec![]),
        Rub::Part => draw::rub(&v, at, r + body),
        Rub::Crossing => {
            let others: Vec<Vec<P>> = others
                .iter()
                .filter(|x| x.0 != o.id)
                .map(|x| x.1.clone())
                .collect();
            draw::rub_between(&v, &others, at, r + s.width / 2.0)
        }
    }?;
    let last = pieces.len().saturating_sub(1);
    Some(
        pieces
            .into_iter()
            .enumerate()
            .map(|(i, (pts, cut))| {
                let mut n = o.clone();
                if i > 0 {
                    n.id = crate::model::new_id();
                }
                n.redraw(&pts, &[]);
                if let Kind::Stroke(x) = &mut n.kind {
                    if x.knots || !wide.is_empty() {
                        // The pieces have many points again and keep the thickness of their places.
                        x.knots = false;
                        x.wide = if wide.is_empty() {
                            vec![]
                        } else {
                            pts.iter().map(|p| draw::wide_at(&v, &wide, *p)).collect()
                        };
                    }
                    x.cut = [
                        cut[0] || s.cut[0] && i == 0,
                        cut[1] || s.cut[1] && i == last,
                    ];
                }
                n.row_piece(o);
                n
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new(&Context::default(), None);
        a.project.pages = vec![Page {
            panels: vec![Panel::new(Rect::new(0.0, 0.0, 100.0, 80.0).poly())],
            ..Page::print("", 100.0, 100.0)
        }];
        a.page = 0;
        a.panels.clear();
        a.select_object(None);
        a.open_tab(Tab::Draw);
        a
    }

    fn drawings(a: &App) -> Vec<Object> {
        a.page().all_objects().cloned().collect()
    }

    fn colour(a: &App) -> f32 {
        drawings(a)
            .iter()
            .flat_map(|o| o.poured())
            .map(|r| geom::area(&r))
            .sum()
    }

    #[test]
    fn colour_fills_an_outline_with_a_break_and_changes_when_clicked_again() {
        let mut a = app();
        // A box 40 x 30 with a break of 1.5 mm between thick lines.
        a.brush.taper = false;
        a.commit_stroke(
            &[
                [48.4, 20.0],
                [20.0, 20.0],
                [20.0, 50.0],
                [60.0, 50.0],
                [60.0, 20.0],
                [51.5, 20.0],
            ],
            true,
        );
        a.brush.color = [255, 0, 0];
        a.pour_at([40.0, 35.0]);
        assert_eq!(drawings(&a).len(), 2);
        assert!((colour(&a) - 1110.0).abs() < 30.0, "{}", colour(&a));
        // Under the ink, on the layer for colours.
        assert_eq!(
            a.page().panels[0]
                .layers
                .iter()
                .find(|l| l.name == L_COLOR)
                .unwrap()
                .objects
                .len(),
            1
        );
        a.brush.color = [0, 0, 255];
        a.pour_at([30.0, 40.0]);
        assert_eq!(drawings(&a).len(), 2);
        assert!(
            drawings(&a)
                .iter()
                .any(|o| matches!(&o.kind, Kind::Stroke(s) if s.color == [0, 0, 255]))
        );
        // Without closing breaks the colour gets out.
        a.page_mut().panels[0]
            .layers
            .iter_mut()
            .for_each(|l| l.objects.retain(|o| o.poured().is_empty()));
        a.brush.gap = 0.0;
        a.pour_at([40.0, 35.0]);
        assert!(colour(&a) > 5000.0, "{}", colour(&a));
        // Outside the page there is nothing to pour on.
        let was = drawings(&a).len();
        a.pour_at([-50.0, 500.0]);
        assert_eq!(drawings(&a).len(), was);
    }

    #[test]
    fn the_rubber_cuts_lines_and_colour() {
        let mut a = app();
        a.brush.taper = false;
        a.commit_stroke(&[[10.0, 10.0], [90.0, 10.0]], true);
        a.commit_stroke(&[[30.0, 5.0], [30.0, 40.0]], true);
        a.commit_stroke(&[[60.0, 5.0], [60.0, 40.0]], true);
        rub_page(a.page_mut(), L_INK, Rub::Crossing, [45.0, 10.0], 1.0);
        assert_eq!(drawings(&a).len(), 4);
        rub_page(a.page_mut(), L_INK, Rub::Part, [30.0, 25.0], 2.0);
        assert_eq!(drawings(&a).len(), 5);
        let mut ids: Vec<u64> = drawings(&a).iter().map(|o| o.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 5);
        // Another layer and a locked drawing stay.
        rub_page(a.page_mut(), L_SKETCH, Rub::Whole, [60.0, 25.0], 2.0);
        a.page_mut().all_objects_mut().for_each(|o| o.locked = true);
        rub_page(a.page_mut(), L_INK, Rub::Whole, [60.0, 25.0], 2.0);
        assert_eq!(drawings(&a).len(), 5);
        a.page_mut()
            .all_objects_mut()
            .for_each(|o| o.locked = false);
        rub_page(a.page_mut(), L_INK, Rub::Whole, [60.0, 25.0], 2.0);
        assert_eq!(drawings(&a).len(), 4);
        a.brush.gap = 0.0;
        a.pour_at([80.0, 60.0]);
        let was = colour(&a);
        rub_page(a.page_mut(), L_COLOR, Rub::Part, [80.0, 60.0], 5.0);
        assert!(
            (was - colour(&a) - 77.3).abs() < 2.0,
            "{was} {}",
            colour(&a)
        );
    }

    #[test]
    fn rubbing_keeps_the_growing_thickness_of_a_straight_line() {
        let mut o = Object::drawn(
            "",
            StrokeObj {
                width: 2.0,
                sharp: true,
                ..StrokeObj::default()
            },
            &[[10.0, 10.0], [90.0, 10.0]],
            &[],
        );
        if let Kind::Stroke(s) = &mut o.kind {
            s.wide = vec![0.2, 1.8];
        }
        let v = rubbed(&o, Rub::Part, &[], [50.0, 10.0], 1.0).unwrap();
        let ends: Vec<[f32; 2]> = v
            .iter()
            .map(|o| {
                if let Kind::Stroke(s) = &o.kind {
                    [s.wide[0], s.wide[s.wide.len() - 1]]
                } else {
                    [0.0; 2]
                }
            })
            .collect();
        assert_eq!(ends.len(), 2);
        assert!(
            (ends[0][0] - 0.2).abs() < 0.01 && (ends[0][1] - 0.96).abs() < 0.03,
            "{ends:?}"
        );
        assert!(
            (ends[1][0] - 1.04).abs() < 0.03 && (ends[1][1] - 1.8).abs() < 0.01,
            "{ends:?}"
        );
    }

    #[test]
    fn symmetry_repeats_drawing_and_rubbing() {
        let mut a = app();
        assert_eq!(a.axis_home(), [50.0, 40.0]);
        (a.brush.mirror, a.brush.axis) = (Mirror::Both, [50.0, 40.0]);
        a.commit_stroke(&[[10.0, 10.0], [30.0, 20.0]], false);
        // Rubbing twice keeps both ends blunt.
        let ring = Object::drawn(
            "",
            StrokeObj::default(),
            &draw::form(Form::Oval, [10.0, 10.0], [40.0, 40.0], false).0,
            &[],
        );
        let one = rubbed(&ring, Rub::Part, &[], [25.0, 10.0], 1.0)
            .unwrap()
            .remove(0);
        let two = rubbed(&one, Rub::Part, &[], [27.0, 10.0], 1.0).unwrap();
        assert!(
            two.iter().any(
                |o| matches!(&o.kind, Kind::Stroke(s) if s.cut == [true; 2] && s.pts.len() > 40)
            )
        );
        assert_eq!(drawings(&a).len(), 4);
        assert!(
            drawings(&a)
                .iter()
                .any(|o| len(sub(o.pos, [80.0, 65.0])) < 0.01)
        );
        // The handle leans the axis, and holds on to the straight one.
        a.brush.mirror = Mirror::Sides;
        a.lean_axis([70.0, 20.5], false);
        assert_eq!(a.brush.turn, 45.0);
        a.lean_axis([60.0, 38.0], false);
        assert!((a.brush.turn - 78.7).abs() < 0.1, "{}", a.brush.turn);
        a.lean_axis([60.0, 38.0], true);
        assert_eq!(a.brush.turn, 75.0);
        (a.brush.mirror, a.brush.turn) = (Mirror::Snow, 10.0);
        let was = drawings(&a).len();
        a.commit_stroke(&[[45.0, 30.0], [48.0, 25.0]], false);
        assert_eq!(drawings(&a).len(), was + 12);
        for nib in Nib::ALL {
            a.brush.nib = nib.0;
            a.commit_stroke(&[[10.0, 10.0]], false);
            a.commit_stroke(&[[10.0, 10.0], [10.0, 10.0]], true);
            a.commit_stroke(&[[10.0, 10.0], [30.0, 20.0], [40.0, 10.0]], false);
        }
        let page = a.page().clone();
        assert!(a.store.render(&page, page.trim(), 3.0, true).is_ok());
        let copy: Page = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
        assert!(copy == page);
        // Drawings from older versions still open.
        let old: StrokeObj =
            serde_json::from_str(r#"{"pts":[[0.0,0.0]],"width":1.0,"color":[0,0,0],"taper":true}"#)
                .unwrap();
        assert!(old.nib == Nib::Pen && old.area.is_empty());
    }
}
