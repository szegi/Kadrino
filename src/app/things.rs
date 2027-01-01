//! The brush of things in the window: choosing them, seeing them grow while drawing, and
//! changing them afterwards.
use super::canvas::{Drag, Map};
use super::widgets::{card, color, pick, slider, switch, tick};
use super::*;
use crate::things::{self, Family, React, Row, What};
use egui::{Pos2, RichText, Stroke, Ui, vec2};

fn size_part(ui: &mut Ui, size: &mut f32) {
    slider(ui, "item size", size, 2.0..=120.0, " mm");
}

/// What the right panel asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// A drawn line becomes a row of things.
    Dress,
    /// Back to a line.
    Bare,
    /// Every thing becomes an object of its own.
    Apart,
    /// The brush draws more of the same.
    Take,
}

/// Settings shared by the brush and a row that is already on the page.
fn row_part(ui: &mut Ui, row: &mut Row, ink: &mut Rgb) {
    switch(ui, things::Look::ALL, &mut row.look);
    if row.look == things::Look::Dots {
        slider(ui, "dot spacing", &mut row.dots, 0.3..=3.0, " mm");
    }
    let part = |ui: &mut Ui, name: &str, v: &mut f32, a: f32, b: f32| {
        let mut x = *v * 100.0;
        if slider(ui, name, &mut x, a..=b, " %") {
            *v = x / 100.0;
        }
    };
    part(ui, "density", &mut row.dense, 40.0, 250.0);
    if row.loose() {
        tick(ui, &mut row.area, tr("Fill the outlined place")).on_hover_text(tr(
            "Draw around a place, and they stand everywhere inside. The eraser takes them out one by one",
        ));
        part(ui, "depth", &mut row.deep, 0.0, 100.0);
    }
    part(ui, "variety", &mut row.vary, 0.0, 100.0);
    if row.family() != Family::Links && row.what != What::Wires && !row.fills() {
        tick(ui, &mut row.turn, tr("Turn with the line")).on_hover_text(tr(
            "Otherwise they stand upright on it, and the line is their ground",
        ));
    }
    if row.loose() {
        tick(ui, &mut row.shy, tr("Room for characters")).on_hover_text(tr(
            "They step aside from every character standing among them, also when it is moved",
        ));
    }
    if row.aware() {
        ui.label(RichText::new(tr("What they do")).color(theme::muted()));
        if switch(ui, React::ALL, &mut row.react) {
            // The window finds a new place for the point.
            row.focus = [0.0; 2];
        }
    }
    if matches!(row.look, things::Look::Colour | things::Look::Dots) && row.own.is_empty() {
        let people = row.what.cast();
        let mut own = row.tone.is_some();
        if tick(
            ui,
            &mut own,
            tr(if people {
                "Clothes in one colour"
            } else {
                "Own colour"
            }),
        )
        .changed()
        {
            row.tone = own.then(|| row.what.tone());
        }
        if let Some(c) = &mut row.tone {
            color(ui, "Main colour", c);
        }
    }
    color(ui, "Colour of the lines", ink);
}

pub(super) fn row_inspector(ui: &mut Ui, s: &mut StrokeObj) -> Option<Act> {
    let mut act = None;
    let row = s.row.as_mut()?;
    let was = row.what;
    if row.own.is_empty() && pick(ui, "what", tr("Things"), What::ALL, &mut row.what) {
        // A chain as wide as a wall is high would fill the page.
        s.width *= row.what.size() / was.size();
        if was.family() != row.what.family() {
            row.deep = Row::new(row.what).deep;
        }
        row.tone = None;
    }
    if ui
        .button(tr("Another version"))
        .on_hover_text(tr("The same line, other bricks, trees or people"))
        .clicked()
    {
        row.seed = things::next_seed(row.seed);
    }
    size_part(ui, &mut s.width);
    row_part(ui, row, &mut s.color);
    if row.react != React::None && row.aware() {
        ui.label(
            RichText::new(tr(
                "Drag the round point on the page to where they look or what they run from",
            ))
            .size(12.0)
            .color(theme::muted()),
        );
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(tr("Draw more of these"))
            .on_hover_text(tr("The brush takes the things and the settings of this row"))
            .clicked()
        {
            act = Some(Act::Take);
        }
        if row.loose()
            && ui
                .button(tr("Split into single ones"))
                .on_hover_text(tr(
                    "Each tree or person becomes an object that can be moved. People can also be posed and dressed",
                ))
                .clicked()
        {
            act = Some(Act::Apart);
        }
        if s.pts.len() > 1 && ui.button(tr("Back to a line")).clicked() {
            act = Some(Act::Bare);
        }
    });
    act
}

impl App {
    /// The things the brush draws with, and their size in mm.
    pub(super) fn thing(&self) -> Option<(&Row, f32)> {
        let b = &self.brush;
        (self.tab == Tab::Draw && b.things && matches!(b.tool, Tool::Pen | Tool::Form))
            .then(|| b.rows.get(b.thing))
            .flatten()
            .map(|r| (&r.0, r.1))
    }

    /// Takes the brush of things from the command search.
    pub(super) fn take_thing(&mut self, what: What) {
        self.open_tab(Tab::Draw);
        (self.brush.tool, self.brush.things) = (Tool::Pen, true);
        self.brush.thing = What::ALL.iter().position(|w| w.0 == what).unwrap_or(0);
        self.say("Draw a line. A click puts one thing");
    }

    pub(super) fn things_part(&mut self, ui: &mut Ui) {
        let small =
            |ui: &mut Ui, s: &str| ui.label(RichText::new(tr(s)).size(12.0).color(theme::muted()));
        small(
            ui,
            "One stroke draws them all, every time a little different. A click puts one.",
        );
        if let Some((_, size)) = self.brush.rows.get_mut(self.brush.thing) {
            size_part(ui, size);
        }
        self.own_part(ui);
        let mut group = What::ALL.get(self.brush.thing).map(|w| w.0.group());
        let groups: Vec<(Option<things::Group>, &str)> = things::Group::ALL
            .iter()
            .map(|g| (Some(g.0), g.1))
            .collect();
        if switch(ui, &groups, &mut group) {
            self.brush.thing = (What::ALL.iter())
                .position(|w| Some(w.0.group()) == group)
                .unwrap_or(0);
        }
        let list: Vec<usize> = (0..What::ALL.len())
            .filter(|i| Some(What::ALL[*i].0.group()) == group)
            .collect();
        self.cards(ui, 82.0, 70.0, list.len(), |s, ui, i, size| {
            let i = list[i];
            let (what, name) = What::ALL[i];
            let t = s.thumb(ui.ctx(), &format!("thing{i}"), || {
                let v: Vec<P> = (0..30)
                    .map(|k| k as f32 / 29.0)
                    .map(|t| {
                        [
                            5.0 + t * 38.0,
                            16.5 + (t * std::f32::consts::TAU).sin() * 1.2,
                        ]
                    })
                    .collect();
                let (size, low) = match what.family() {
                    Family::Wall => (11.0, 0.5),
                    Family::Links => match what {
                        What::Flags | What::Lights => (7.0, -9.5),
                        _ => ((what.size() * 0.8).min(9.0), -6.5),
                    },
                    _ if what == What::Grass => (8.0, 0.0),
                    _ if matches!(what, What::Petals | What::Sparkles | What::Eyes) => (6.5, -2.0),
                    _ if matches!(what, What::Dust | What::Graves | What::Army) => (11.0, 0.5),
                    _ if what == What::Cars => (7.5, 0.0),
                    _ if matches!(what, What::Clouds | What::Rocks | What::Birds) => (9.0, 0.0),
                    _ => (14.0, 1.0),
                };
                let v: Vec<P> = v.iter().map(|p| [p[0], p[1] + low]).collect();
                let mut row = Row::new(what);
                row.seed = 5 + i as u32;
                row.deep = row.deep.min(0.2);
                (
                    vec![things::along(&row, size, BLACK, &v, &[], false)],
                    [48.0, 20.0],
                )
            });
            if card(ui, size, t.as_ref(), tr(name), s.brush.thing == i).clicked() {
                s.brush.thing = i;
            }
        });
        let b = &mut self.brush;
        let Some((row, _)) = b.rows.get_mut(b.thing) else {
            return;
        };
        row_part(ui, row, &mut b.color);
        tick(ui, &mut b.far, tr("Smaller in the distance")).on_hover_text(tr(
            "Things get smaller as the line climbs the page. With the perspective grid they vanish at its horizon",
        ));
    }

    /// Brushes made of the person's own characters and drawings.
    fn own_part(&mut self, ui: &mut Ui) {
        let first = What::ALL.len();
        let n = self.brush.rows.len().saturating_sub(first);
        super::widgets::section(ui, "Own brushes");
        if n > 0 {
            self.cards(ui, 82.0, 54.0, n, |s, ui, i, size| {
                let (row, _) = &s.brush.rows[first + i];
                let own = row.own.clone();
                let mut h = std::hash::DefaultHasher::new();
                std::hash::Hash::hash(&serde_json::to_string(&own).unwrap_or_default(), &mut h);
                let key = format!("own{:x}", std::hash::Hasher::finish(&h));
                let t = s.thumb(ui.ctx(), &key, || {
                    let row = Row {
                        seed: 3,
                        ..Row::of_own(own)
                    };
                    let v: Vec<P> = (0..20).map(|k| [4.0 + k as f32 * 2.1, 17.5]).collect();
                    (
                        vec![things::along(&row, 13.0, BLACK, &v, &[], false)],
                        [48.0, 20.0],
                    )
                });
                if card(ui, size, t.as_ref(), "", s.brush.thing == first + i).clicked() {
                    s.brush.thing = first + i;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Of selected things"))
                .on_hover_text(tr(
                    "Select characters, pictures or drawings on the page first. Grouped ones count as one thing",
                ))
                .clicked()
            {
                self.brush_of_picked();
            }
            if ui
                .button(tr("Of my characters"))
                .on_hover_text(tr("A crowd of all the characters of this comic"))
                .clicked()
            {
                self.brush_of_cast();
            }
            if self.brush.thing >= first {
                ui.menu_button(tr("Delete this brush"), |ui| {
                    if ui.button(tr("Yes, delete it")).clicked() {
                        self.brush.rows.remove(self.brush.thing);
                        self.brush.thing = 0;
                        self.keep_brushes();
                        ui.close();
                    }
                });
            }
        });
        // Size, depth and the rest come back after a restart. A slider is saved when let go.
        if self.brush.rows[first..] != self.brush.kept[..] && !ui.input(|i| i.pointer.any_down()) {
            self.keep_brushes();
        }
        ui.add_space(6.0);
    }

    fn keep_brushes(&mut self) {
        let own = self.brush.rows[What::ALL.len()..].to_vec();
        self.brush.kept = own.clone();
        if let Err(e) = self.library.save_brushes(own, &self.store) {
            self.fail(format!("{e:#}"));
        }
    }

    fn own_brush(&mut self, own: Vec<crate::own::Model>, crowd: bool) {
        if own.is_empty() {
            return self.fail("Select characters, pictures or drawings on the page first");
        }
        let mut row = Row::of_own(own);
        let mut size = (row.tallest().clamp(4.0, 60.0) * 10.0).round() / 10.0;
        if crowd {
            (row.deep, size) = (0.5, 30.0);
        }
        self.brush.rows.push((row, size));
        self.brush.thing = self.brush.rows.len() - 1;
        self.open_tab(Tab::Draw);
        (self.brush.tool, self.brush.things) = (Tool::Pen, true);
        self.keep_brushes();
        self.say("Your brush is ready. Draw a line");
    }

    pub(super) fn brush_of_picked(&mut self) {
        // In the order of the page, so what lies on top stays on top.
        let ids = self.picked();
        let all: Vec<Object> = (self.page().all_objects())
            .filter(|o| ids.contains(&o.id))
            .cloned()
            .collect();
        self.own_brush(crate::own::models(&all), false);
    }

    pub(super) fn brush_of_cast(&mut self) {
        let own = crate::own::cast(&self.project);
        if own.is_empty() {
            return self.fail("There are no characters in this comic yet");
        }
        self.own_brush(own, true);
    }

    /// Rows of things see the characters that came, went or moved.
    pub(super) fn heed_all(&mut self) -> bool {
        let page = self.page();
        let calm = |o: &Object| {
            o.row()
                .is_none_or(|r| !r.shy && r.react == React::None && r.gaps.is_empty())
        };
        if page.all_objects().all(calm) {
            return false;
        }
        let mut new = vec![];
        for o in page.all_objects().filter(|o| !calm(o)) {
            let mut n = o.clone();
            if self.heed_one(page.owner(o.id), &mut n) {
                new.push(n);
            }
        }
        let any = !new.is_empty();
        for n in new {
            if let Some(o) = self.page_mut().object_mut(n.id) {
                *o = n;
            }
        }
        any
    }

    fn heed_one(&self, panel: Option<u64>, o: &mut Object) -> bool {
        let page = self.page();
        let near: Vec<&Object> = match panel.and_then(|id| page.panel(id)) {
            Some(k) => k.objects().collect(),
            // What lies on the page itself also covers the characters in panels.
            None => (page.panels.iter().flat_map(|k| k.objects()))
                .chain(&page.objects)
                .collect(),
        };
        let b = o.bounds();
        let middle = if o.row().is_some_and(|r| r.fills()) {
            b.center()
        } else {
            [b.center()[0], b.y0 - b.h() * 0.4]
        };
        // A point that nobody sees cannot be dragged.
        let seen = (panel.and_then(|id| page.panel(id))).map_or(page.trim(), |k| k.bbox());
        let edge = (seen.w().min(seen.h()) * 0.08).min(4.0);
        o.heed(
            &near,
            [
                middle[0].clamp(seen.x0 + edge, seen.x1 - edge),
                middle[1].clamp(seen.y0 + edge, seen.y1 - edge),
            ],
        )
    }

    /// A height of the things beside the pointer.
    pub(super) fn show_thing_size(&self, p: &egui::Painter, m: &Map, at: Pos2) {
        let Some((row, size)) = self.thing() else {
            return;
        };
        let long = size * m.zoom;
        let line = Stroke::new(1.5, super::GUIDE);
        if row.family() == Family::Links {
            p.circle_stroke(at, (long / 2.0).max(2.0), line);
            return;
        }
        p.line_segment([at, at - vec2(0.0, long)], line);
        for (y, w) in [(0.0, 7.0), (long, 4.0)] {
            let c = at - vec2(0.0, y);
            p.line_segment([c - vec2(w, 0.0), c + vec2(w, 0.0)], line);
        }
    }

    /// How many times smaller or bigger the things are in every point of a line, when they
    /// go into the distance.
    fn distance(&self, v: &[P], size: f32) -> Vec<f32> {
        let Some(from) = v.first().filter(|_| self.brush.far).map(|p| p[1]) else {
            return vec![];
        };
        let page = self.page();
        let horizon = self
            .perspective
            .then(|| page.h * self.vanish[1])
            .filter(|h| from - h > size * 0.2)
            .unwrap_or(from - size * 3.5);
        v.iter()
            .map(|p| ((p[1] - horizon) / (from - horizon)).clamp(0.08, 4.0))
            .collect()
    }

    /// The things of one stroke with their panels.
    fn rows_along(&self, pts: &[P], sharp: bool) -> Vec<(Option<u64>, Object)> {
        let Some((row, size)) = self.thing() else {
            return vec![];
        };
        let row = Row {
            seed: self.brush.seed,
            ..row.clone()
        };
        let calm = if sharp {
            pts.to_vec()
        } else {
            things::calm(pts, size)
        };
        let wide = self.distance(&calm, size);
        self.images(&calm)
            .into_iter()
            .map(|v| {
                let mut o = things::along(&row, size, self.brush.color, &v, &wide, sharp);
                o.pos = self.page().wrapped(o.pos);
                let panel = self.page().panel_at(v[0]);
                self.heed_one(panel, &mut o);
                (panel, o)
            })
            .collect()
    }

    pub(super) fn commit_things(&mut self, pts: &[P], sharp: bool) {
        let layer = self.brush.layer.clone();
        for (panel, o) in self.rows_along(pts, sharp) {
            if self.layer_open(panel, &layer) {
                self.page_mut().insert(panel, &layer, o);
            }
        }
        self.brush.seed = things::next_seed(self.brush.seed);
    }

    /// What the stroke being drawn will leave on the page: panel, layer and object.
    pub(super) fn growing(&self) -> Vec<(Option<u64>, String, Object)> {
        let (pts, sharp) = match &self.drag {
            Some(Drag::Draw { pts, even, .. }) => (pts, even.unwrap_or(false)),
            Some(Drag::Form { pts, sharp, .. }) => (pts, *sharp),
            _ => return vec![],
        };
        if pts.len() < 2 {
            return vec![];
        }
        let layer = &self.brush.layer;
        let shut = |panel: Option<u64>| {
            panel
                .and_then(|id| self.page().panel(id))
                .and_then(|k| k.layers.iter().find(|l| l.name == *layer))
                .is_some_and(|l| l.locked || !l.visible)
        };
        self.rows_along(pts, sharp)
            .into_iter()
            .filter(|(panel, _)| !shut(*panel))
            .enumerate()
            .map(|(i, (panel, mut o))| {
                // The same numbers in every frame, so the page is drawn again only when it changed.
                o.id = u64::MAX - 100 - i as u64;
                (panel, layer.clone(), o)
            })
            .collect()
    }

    pub(super) fn thing_act(&mut self, id: u64, act: Act) {
        match act {
            Act::Dress => {
                let b = &self.brush;
                let (row, size) = b.rows[b.thing.min(b.rows.len() - 1)].clone();
                let seed = b.seed;
                self.brush.seed = things::next_seed(seed);
                if let Some(o) = self.page_mut().object_mut(id) {
                    if let Kind::Stroke(s) = &mut o.kind {
                        (s.width, s.row) = (size, Some(Box::new(Row { seed, ..row })));
                    }
                    o.fit_row();
                }
            }
            Act::Bare => {
                if let Some(o) = self.page_mut().object_mut(id) {
                    let v = o.raw_points();
                    if let Kind::Stroke(s) = &mut o.kind {
                        (s.width, s.row) = (1.6, None);
                    }
                    o.redraw(&v, &[]);
                }
            }
            Act::Take => {
                let Some(Kind::Stroke(s)) = self.page().object(id).map(|o| o.kind.clone()) else {
                    return;
                };
                let Some(row) = s.row else { return };
                let row = Row {
                    gone: vec![],
                    gaps: vec![],
                    focus: [0.0; 2],
                    from: 0.0,
                    round: 0.0,
                    pale: 0.0,
                    ..*row
                };
                let what = row.what;
                let i = if row.own.is_empty() {
                    What::ALL.iter().position(|w| w.0 == what)
                } else {
                    (self.brush.rows.iter()).position(|r| r.0.own == row.own)
                };
                let fresh = i.is_none();
                let i = i.unwrap_or(self.brush.rows.len());
                if fresh {
                    self.brush.rows.push((row, s.width));
                } else {
                    self.brush.rows[i] = (row, s.width);
                }
                self.brush.color = s.color;
                self.take_thing(what);
                self.brush.thing = i;
                if fresh {
                    self.keep_brushes();
                }
            }
            Act::Apart => {
                let Some(o) = self.page().object(id) else {
                    return;
                };
                let new = o.row_apart();
                let n = new.len();
                if n == 0 {
                    return;
                }
                if let Some((v, i)) = self.page_mut().siblings_mut(id) {
                    v.splice(i..=i, new);
                }
                self.select_object(None);
                self.say(tf("Single things: {n}. Click one to move it", &[&n]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::len;

    fn app(what: What) -> App {
        let mut a = App::new(&Context::default(), None);
        a.project.pages = vec![Page {
            panels: vec![Panel::new(Rect::new(0.0, 0.0, 200.0, 120.0).poly())],
            ..Page::print("", 200.0, 200.0)
        }];
        a.page = 0;
        a.panels.clear();
        a.select_object(None);
        a.take_thing(what);
        // The same crowd in every run.
        a.brush.seed = 7;
        a
    }

    fn all(a: &App) -> Vec<Object> {
        a.page().all_objects().cloned().collect()
    }

    fn line() -> Vec<P> {
        (0..60)
            .map(|i| [15.0 + i as f32 * 2.8, 70.0 + (i as f32 * 0.1).sin() * 6.0])
            .collect()
    }

    #[test]
    fn a_growing_stroke_is_the_one_that_stays() {
        for (what, _) in What::ALL {
            let mut a = app(*what);
            a.drag = Some(Drag::Draw {
                pts: line(),
                still: std::time::Instant::now(),
                even: None,
            });
            let seen = a.growing();
            a.drag = None;
            a.commit_stroke(&line(), false);
            let left = all(&a);
            assert_eq!((seen.len(), left.len()), (1, 1));
            assert!(seen[0].2.kind == left[0].kind && seen[0].2.pos == left[0].pos);
            // The next one differs.
            a.commit_stroke(&line(), false);
            assert_ne!(
                all(&a)[0].row().unwrap().seed,
                all(&a)[1].row().unwrap().seed
            );
        }
    }

    #[test]
    fn a_click_puts_one_thing_and_pens_still_draw_ink() {
        let mut a = app(What::Leafy);
        a.commit_stroke(&[[50.0, 60.0]], false);
        let o = &all(&a)[0];
        assert!(o.size[1] > 20.0 && crate::geom::contains(&o.bounds().poly(), [50.0, 60.0]));
        a.brush.things = false;
        a.commit_stroke(&line(), false);
        assert!(all(&a)[1].row().is_none());
        a.thing_act(all(&a)[1].id, Act::Dress);
        assert!(all(&a)[1].row().is_some() && all(&a)[1].size[1] > 30.0);
        a.thing_act(all(&a)[1].id, Act::Bare);
        assert!(all(&a)[1].size[1] < 20.0);
    }

    #[test]
    fn a_crowd_splits_into_characters_in_their_places() {
        let mut a = app(What::Crowd);
        a.commit_stroke(&line(), false);
        let page = a.page().clone();
        let before = a.store.render(&page, page.trim(), 2.0, false).unwrap();
        a.thing_act(all(&a)[0].id, Act::Apart);
        let v = all(&a);
        assert!(v.len() > 20 && v.iter().all(|o| matches!(o.kind, Kind::Character(_))));
        // Only the paleness of the far rows is gone.
        let page = a.page().clone();
        let after = a.store.render(&page, page.trim(), 2.0, false).unwrap();
        let off = before
            .pixels()
            .iter()
            .zip(after.pixels())
            .filter(|(a, b)| a.red().abs_diff(b.red()) > 150)
            .count();
        assert!(off < before.pixels().len() / 200, "{off}");
        let mut a = app(What::Spruce);
        a.commit_stroke(&line(), false);
        a.thing_act(all(&a)[0].id, Act::Apart);
        assert!(all(&a).len() > 10 && all(&a).iter().all(|o| o.row().is_some()));
    }

    #[test]
    fn things_shrink_towards_the_horizon() {
        let mut a = app(What::Fence);
        a.brush.far = true;
        a.commit_stroke(&[[100.0, 110.0], [100.0, 100.0], [100.0, 60.0]], true);
        let o = &all(&a)[0];
        let Kind::Stroke(s) = &o.kind else { panic!() };
        assert!(
            (s.wide[0] - 1.0).abs() < 1e-3 && s.wide[2] < 0.2,
            "{:?}",
            s.wide
        );
        assert!(len(crate::geom::sub(o.raw_points()[0], [100.0, 110.0])) < 1e-2);
    }

    #[test]
    fn a_long_rubbing_does_not_multiply_the_points() {
        for what in [What::Brick, What::Crowd, What::Chain] {
            let mut a = app(what);
            a.commit_things(&line(), false);
            let count = |a: &App| -> usize { all(a).iter().map(|o| o.raw_points().len()).sum() };
            let was = count(&a);
            let m = Map {
                rect: egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 800.0)),
                center: [100.0, 100.0],
                zoom: 4.0,
            };
            let mid = line()[line().len() / 2];
            for i in 0..40 {
                a.erase(&m, [mid[0] + (i % 8) as f32, mid[1]]);
            }
            assert!(all(&a).len() > 1, "{what:?}");
            assert!(count(&a) < was * 3 + 100, "{what:?} {was} {}", count(&a));
        }
    }

    #[test]
    fn a_pattern_with_things_gets_its_picture_without_waiting() {
        let mut a = app(What::Chain);
        a.new_pattern();
        let id = a.project.patterns[0].page.id;
        let (w, h) = (a.page().w, a.page().h);
        a.take_thing(What::Chain);
        a.commit_things(&[[w * 0.1, h * 0.5], [w * 0.9, h * 0.5]], false);
        assert!(a.page().objects.iter().any(|o| o.row().is_some()));
        let ctx = Context::default();
        assert!(a.pattern_thumb(&ctx, id).is_none());
        let t = std::time::Instant::now();
        while a.pattern_thumb(&ctx, id).is_none() {
            assert!(t.elapsed().as_secs() < 30);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn hero(x: f32, foot: f32, tall: f32) -> Object {
        let who = crate::assets::CharSpec::default();
        let f = crate::assets::frame(&who);
        let k = tall / crate::scenery::TALL;
        Object::new(
            "Character",
            [x, foot - crate::scenery::FEET * k],
            [f.0 * k, f.1 * k],
            Kind::Character(who),
        )
    }

    fn outline() -> Vec<P> {
        (0..60)
            .map(|i| i as f32 / 59.0 * std::f32::consts::TAU)
            .map(|t| [100.0 + t.cos() * 80.0, 60.0 + t.sin() * 45.0])
            .collect()
    }

    fn put(a: &mut App, o: Object) -> u64 {
        let id = o.id;
        let panel = a.page().panels[0].id;
        a.page_mut().insert(Some(panel), L_INK, o);
        id
    }

    #[test]
    fn a_brush_of_my_characters_draws_them_and_comes_apart_into_them() {
        let mut a = app(What::Crowd);
        put(&mut a, hero(40.0, 80.0, 50.0));
        let mut other = hero(120.0, 80.0, 50.0);
        if let Kind::Character(c) = &mut other.kind {
            c.top = [1, 2, 3];
        }
        let ids = [all(&a)[0].id, put(&mut a, other)];
        a.pick_many(ids.to_vec());
        a.brush_of_picked();
        assert_eq!(a.thing().unwrap().0.own.len(), 2);
        a.commit_stroke(&line(), false);
        let row = all(&a).last().unwrap().clone();
        a.thing_act(row.id, Act::Apart);
        let tops: Vec<_> = (all(&a).iter().skip(2))
            .filter_map(|o| match &o.kind {
                Kind::Character(c) => Some(c.top),
                _ => None,
            })
            .collect();
        assert!(tops.len() > 4 && tops.contains(&[1, 2, 3]) && tops.iter().any(|t| t[0] != 1));
        // The comic keeps the brush with its characters.
        let p = serde_json::to_string(&row).unwrap();
        assert!(serde_json::from_str::<Object>(&p).unwrap() == row);
    }

    #[test]
    fn a_crowd_makes_room_for_a_character_wherever_it_goes() {
        let mut a = app(What::Crowd);
        let i = a.brush.thing;
        (a.brush.rows[i].0.area, a.brush.rows[i].0.shy) = (true, true);
        a.commit_stroke(&outline(), false);
        let crowd = all(&a)[0].id;
        let near = |a: &App, x: f32| {
            let o = a.page().object(crowd).unwrap();
            (o.row_apart().iter())
                .filter(|o| (o.pos[0] - x).abs() < 7.0 && (45.0..75.0).contains(&o.pos[1]))
                .count()
        };
        assert!(!a.heed_all());
        let (left, right) = (near(&a, 70.0), near(&a, 130.0));
        assert!(left > 2 && right > 2);
        let id = put(&mut a, hero(70.0, 75.0, 30.0));
        assert!(a.heed_all() && !a.heed_all());
        assert_eq!((near(&a, 70.0), near(&a, 130.0)), (0, right));
        a.page_mut().object_mut(id).unwrap().pos[0] = 130.0;
        assert!(a.heed_all());
        assert_eq!((near(&a, 70.0), near(&a, 130.0)), (left, 0));
    }

    #[test]
    fn a_stroke_drawn_later_lies_on_top() {
        let mut a = app(What::Road);
        let along = |y: f32| -> Vec<P> { (0..30).map(|i| [20.0 + i as f32 * 5.0, y]).collect() };
        a.commit_things(&along(60.0), false);
        a.take_thing(What::Cars);
        a.commit_things(&along(62.0), false);
        let whats: Vec<_> = all(&a).iter().map(|o| o.row().unwrap().what).collect();
        assert_eq!(whats, [What::Road, What::Cars]);
        let area = a.page().trim();
        for export in [true, false] {
            let pm = (a.store.render(a.page(), area, 4.0, export)).unwrap();
            // Cars have colours, a road has none.
            let n = (pm.pixels().iter())
                .filter(|c| c.red().max(c.blue()).abs_diff(c.red().min(c.blue())) > 60)
                .count();
            assert!(n > 2000, "export {export}: {n}");
        }
    }

    #[test]
    fn nobody_drawn_over_a_character_hides_its_head() {
        let mut a = app(What::Crowd);
        let i = a.brush.thing;
        (a.brush.rows[i].0.area, a.brush.rows[i].0.shy) = (true, true);
        let who = hero(100.0, 75.0, 30.0);
        let id = who.id;
        let panel = a.page().panels[0].id;
        a.page_mut().insert(Some(panel), crate::model::L_COLOR, who);
        a.commit_stroke(&outline(), false);
        a.heed_all();
        let head = [100.0, 49.0];
        let row = all(&a).into_iter().find(|o| o.id != id).unwrap();
        let hides = |o: &Object| {
            let b = o.bounds();
            b.x0 + 1.5 < head[0] && head[0] < b.x1 - 1.5 && b.y0 < head[1] && head[1] < b.y1
        };
        assert!(!row.row_apart().iter().any(hides));
    }

    #[test]
    fn a_crowd_begun_outside_a_panel_makes_room_too() {
        let mut a = app(What::Crowd);
        a.page_mut().panels = vec![Panel::new(Rect::new(30.0, 20.0, 170.0, 110.0).poly())];
        let i = a.brush.thing;
        (a.brush.rows[i].0.area, a.brush.rows[i].0.shy) = (true, true);
        let panel = a.page().panels[0].id;
        let who = hero(100.0, 75.0, 30.0);
        a.page_mut().insert(Some(panel), crate::model::L_COLOR, who);
        a.commit_stroke(
            &[
                [10.0, 30.0],
                [190.0, 30.0],
                [190.0, 105.0],
                [10.0, 105.0],
                [10.0, 30.0],
            ],
            true,
        );
        a.heed_all();
        assert_eq!(a.page().objects.len(), 1);
        assert_eq!(a.page().objects[0].row().unwrap().gaps.len(), 1);
    }

    #[test]
    fn a_straight_line_gets_shorter_and_not_huge() {
        let mut a = app(What::Crowd);
        a.brush.things = false;
        a.commit_stroke(&[[40.0, 60.0], [80.0, 60.0], [120.0, 60.0]], true);
        let o = all(&a)[0].clone();
        let wide = |o: &Object| match &o.kind {
            Kind::Stroke(s) => s.width,
            _ => panic!(),
        };
        let m = Map {
            rect: egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)),
            center: [100.0, 60.0],
            zoom: 3.0,
        };
        let c = o.to_page([o.size[0] / 2.0, o.size[1] / 2.0]);
        for (shift, by) in [
            (false, [-10.0, 0.0]),
            (false, [0.0, 8.0]),
            (true, [-10.0, 6.0]),
        ] {
            a.drag = Some(Drag::Resize {
                orig: o.clone(),
                corner: 2,
            });
            a.continue_drag(&m, add(c, by), by, shift, false);
            a.drag = None;
            let n = a.page().object(o.id).unwrap();
            assert!((n.size[0] - o.size[0] - by[0]).abs() < 0.5, "{:?}", n.size);
            assert!(wide(n) <= wide(&o) + 0.01 && wide(n) > wide(&o) * 0.7);
        }
    }

    #[test]
    fn what_lies_on_a_locked_layer_does_not_change() {
        let mut a = app(What::Crowd);
        let id = put(&mut a, hero(70.0, 75.0, 30.0));
        for l in &mut a.page_mut().panels[0].layers {
            l.locked = true;
        }
        a.select_object(Some(id));
        let was = a.page().clone();
        a.mirror();
        a.shoot(aim::Shot::Face);
        a.change_space(id);
        let c = was.object(id).unwrap().person().unwrap().clone();
        let mut new = c.clone();
        new.face = assets::Face::ALL[3].0;
        a.change_looks(&c, &new);
        assert!(*a.page() == was && a.status.0.contains("locked"));
    }

    #[test]
    fn copies_stay_in_sight() {
        let mut a = app(What::Crowd);
        let id = put(&mut a, hero(100.0, 75.0, 30.0));
        a.select_object(Some(id));
        for _ in 0..25 {
            let o = a.page().object(a.object.unwrap()).unwrap().clone();
            a.duplicate(&o, 5.0);
        }
        let v = all(&a);
        assert_eq!(v.len(), 26);
        for (i, o) in v.iter().enumerate() {
            let b = o.bounds();
            assert!(b.x1 > 3.0 && b.x0 < 197.0 && b.y1 > 7.0 && b.y0 < 113.0);
            assert!(v[..i].iter().all(|p| len(sub(p.pos, o.pos)) > 0.4));
        }
    }

    #[test]
    fn a_crowd_runs_from_the_point_that_is_dragged() {
        let mut a = app(What::Crowd);
        let i = a.brush.thing;
        (a.brush.rows[i].0.area, a.brush.rows[i].0.react) = (true, React::Flee);
        a.commit_stroke(&outline(), false);
        for x in [60.0, 130.0] {
            let id = all(&a)[0].id;
            a.page_mut()
                .object_mut(id)
                .unwrap()
                .set_row_focus([x, 60.0]);
            let o = a.page().object(id).unwrap();
            assert!(len(crate::geom::sub(o.row_focus().unwrap(), [x, 60.0])) < 0.02);
            let v = o.row_apart();
            assert!(v.len() > 20);
            // Everybody runs away from it.
            assert!(
                (v.iter().filter(|o| (o.pos[0] - x).abs() > 12.0))
                    .all(|o| o.flip == (o.pos[0] < x))
            );
        }
    }

    #[test]
    fn the_rubber_takes_single_things_out_of_an_area() {
        let mut a = app(What::Leafy);
        let i = a.brush.thing;
        a.brush.rows[i].0.area = true;
        a.commit_stroke(&outline(), false);
        let n = |a: &App| all(a).first().map_or(0, |o| o.row_apart().len());
        let was = n(&a);
        let m = Map {
            rect: egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 800.0)),
            center: [100.0, 100.0],
            zoom: 4.0,
        };
        a.erase(&m, [100.0, 60.0]);
        assert!(
            all(&a).len() == 1 && n(&a) < was && n(&a) + 12 > was,
            "{was} {}",
            n(&a)
        );
        a.brush.rub = Rub::Whole;
        a.erase(&m, [100.0, 60.0]);
        assert!(all(&a).is_empty());
    }

    #[test]
    fn looking_at_a_row_is_not_a_step_of_the_history() {
        for (what, _) in What::ALL.iter().step_by(4) {
            let mut a = app(*what);
            a.commit_stroke(&line(), false);
            a.start = false;
            a.select_object(Some(all(&a)[0].id));
            a.undo.clear();
            a.committed = a.project.clone();
            let ctx = Context::default();
            let mut frame = eframe::Frame::_new_kittest();
            for i in 0..30 {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 860.0))),
                    time: Some(i as f64 * 0.2),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut a, ui, &mut frame));
                out.textures_delta.clear();
            }
            assert!(a.object.is_some());
            assert_eq!((a.undo.len(), a.unsaved()), (0, a.dirty), "{what:?}");
            assert!(a.project == a.committed);
        }
    }

    #[test]
    fn the_point_to_run_from_is_always_in_sight() {
        let mut a = app(What::Crowd);
        let high: Vec<P> = (0..60).map(|i| [15.0 + i as f32 * 2.8, 8.0]).collect();
        a.commit_stroke(&high, false);
        let id = all(&a)[0].id;
        if let Some(Kind::Stroke(s)) = a.page_mut().object_mut(id).map(|o| &mut o.kind)
            && let Some(r) = &mut s.row
        {
            r.react = React::Flee;
        }
        assert!(a.heed_all());
        let at = a.page().object(id).unwrap().row_focus().unwrap();
        let t = a.page().trim();
        assert!(
            t.x0 < at[0] && at[0] < t.x1 && t.y0 < at[1] && at[1] < t.y1,
            "{at:?}"
        );
    }
}
