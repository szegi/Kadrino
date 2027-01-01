//! Working on several objects at once: selecting, groups, aligning.
use super::paste::Place;
use super::*;
use crate::geom::bbox;
use egui::{RichText, Ui};

pub(super) const LOCKED: &str =
    "This is locked or lies on a locked layer, so nothing has changed. Unlock it in Layers";

impl App {
    /// All selected objects, the main one first.
    pub fn picked(&self) -> Vec<u64> {
        self.object
            .into_iter()
            .chain(self.more.iter().copied())
            .collect()
    }

    /// The selected things that may be changed. Says so when none of them may.
    pub fn picked_free(&mut self) -> Vec<u64> {
        let all = self.picked();
        let free: Vec<u64> = (all.iter().copied())
            .filter(|id| !self.page().fixed(*id))
            .collect();
        if free.is_empty() && !all.is_empty() {
            self.say(LOCKED);
        }
        free
    }

    pub fn picked_objects(&self) -> Vec<Object> {
        self.picked()
            .into_iter()
            .filter_map(|id| self.page().object(id).cloned())
            .collect()
    }

    /// Selects the given objects together with their groups.
    pub fn pick_many(&mut self, ids: Vec<u64>) {
        let mut all: Vec<u64> = vec![];
        for id in ids {
            for m in self.mates(id) {
                if !all.contains(&m) {
                    all.push(m);
                }
            }
        }
        self.select_object(None);
        if !all.is_empty() {
            self.panels.clear();
            self.object = Some(all.remove(0));
            self.more = all;
        }
    }

    /// The object and the rest of its group.
    pub(super) fn mates(&self, id: u64) -> Vec<u64> {
        let group = self.page().object(id).map_or(0, |o| o.group);
        let mut v = vec![id];
        if group != 0 {
            v.extend(
                self.page()
                    .all_objects()
                    .filter(|o| o.group == group && o.id != id && !self.page().fixed(o.id))
                    .map(|o| o.id),
            );
        }
        v
    }

    /// Shift and a click adds an object to the selection or takes it out.
    pub fn toggle_pick(&mut self, id: u64) {
        let mates = self.mates(id);
        let mut now = self.picked();
        if now.contains(&id) {
            now.retain(|x| !mates.contains(x));
        } else {
            now.extend(mates);
        }
        self.pick_many(now);
    }

    pub fn pick_all(&mut self) {
        let ids = self
            .page()
            .all_objects()
            .filter(|o| o.visible && !self.page().fixed(o.id) && !o.fills_panel())
            .map(|o| o.id)
            .collect();
        self.pick_many(ids);
    }

    /// Objects whose centre lies in the rectangle.
    pub fn pick_in(&mut self, r: crate::model::Rect, keep: bool) {
        let mut ids = if keep { self.picked() } else { vec![] };
        ids.extend(
            self.page()
                .all_objects()
                .filter(|o| o.visible && !self.page().fixed(o.id) && !o.fills_panel())
                .filter(|o| (r.x0..=r.x1).contains(&o.pos[0]) && (r.y0..=r.y1).contains(&o.pos[1]))
                .map(|o| o.id),
        );
        self.pick_many(ids);
    }

    /// Moves objects to the top or bottom of their layer.
    pub fn raise(&mut self, ids: &[u64], top: bool) {
        // Selected things keep their order among themselves.
        let mut ids: Vec<u64> = self
            .page()
            .all_objects()
            .map(|o| o.id)
            .filter(|id| ids.contains(id))
            .collect();
        if !top {
            ids.reverse();
        }
        for id in &ids {
            if let Some((v, i)) = self.page_mut().siblings_mut(*id) {
                let x = v.remove(i);
                if top { v.push(x) } else { v.insert(0, x) }
            }
        }
    }

    /// The right mouse button menu.
    pub fn menu_items(&mut self, ui: &mut Ui) {
        ui.set_min_width(190.0);
        let mut done = false;
        let mut item = |ui: &mut Ui, on: bool, n: &str| {
            let r = ui
                .add_enabled(on, egui::Button::new(n).shortcut_text(shortcut(n)))
                .clicked();
            done |= r;
            r
        };
        let list = self.picked_objects();
        let ids: Vec<u64> = list.iter().map(|o| o.id).collect();
        if !list.is_empty() {
            let shut = list.iter().all(|o| o.locked);
            if item(ui, true, tr("Copy")) {
                self.copy_picked(ui.ctx());
            }
            if item(ui, true, tr("Duplicate")) {
                self.duplicate_all(&list, 5.0);
            }
            if item(ui, true, tr("Paste")) {
                self.paste_from(ui.ctx(), Place::Auto);
            }
            if item(ui, true, tr("Paste here")) {
                self.paste_from(ui.ctx(), Place::At(self.menu_at));
            }
            if list.len() == 1 && item(ui, !shut, tr("Paste and replace")) {
                self.paste_from(ui.ctx(), Place::Swap);
            }
            if list.len() == 1
                && matches!(list[0].kind, Kind::Character(_) | Kind::Image(_))
                && item(ui, !shut, tr("Replace…"))
            {
                self.open_tab(if matches!(list[0].kind, Kind::Image(_)) {
                    Tab::Elements
                } else {
                    Tab::People
                });
                self.swap = true;
            }
            if let ([o], true) = (&list[..], matches!(list[0].kind, Kind::Image(_)))
                && item(ui, true, tr("Make a stamp"))
            {
                self.stamps_from_object(o);
            }
            if list.iter().any(crate::own::fits) && item(ui, true, tr("Make a brush")) {
                self.brush_of_picked();
            }
            ui.separator();
            if item(ui, true, tr("Bring to front")) {
                self.raise(&ids, true);
            }
            if item(ui, true, tr("Send to back")) {
                self.raise(&ids, false);
            }
            if list
                .iter()
                .any(|o| !matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
                && item(ui, !shut, tr("Mirror"))
            {
                self.mirror();
            }
            if item(ui, true, if shut { tr("Unlock") } else { tr("Lock") }) {
                for id in &ids {
                    if let Some(o) = self.page_mut().object_mut(*id) {
                        o.locked = !shut;
                    }
                }
            }
            if list.len() > 1 && item(ui, true, tr("Group or ungroup")) {
                self.regroup();
            }
            ui.separator();
            if item(ui, !shut, tr("Delete")) {
                self.delete_selection();
            }
        } else if let Some(k) = self.panels.first().copied() {
            if item(ui, true, tr("Copy the panel")) {
                self.copy_picked(ui.ctx());
            }
            if item(ui, true, tr("Paste into the panel")) {
                self.paste_from(ui.ctx(), Place::Auto);
            }
            if item(ui, true, tr("Paste here")) {
                self.paste_from(ui.ctx(), Place::At(self.menu_at));
            }
            ui.separator();
            if item(ui, true, tr("New panel before this one")) {
                self.insert_panel(k, false);
            }
            if item(ui, true, tr("New panel after this one")) {
                self.insert_panel(k, true);
            }
            if self.page().kind == PageKind::Webtoon
                && item(ui, true, tr("New episode from this panel"))
            {
                match crate::convert::episode_from(self.page(), k) {
                    Some(v) => self.put_episodes(v),
                    None => self
                        .fail("A new episode can start only at a panel with a free gap above it"),
                }
            }
            if self.tab == Tab::Panels {
                ui.separator();
                if self.page().kind == PageKind::Print
                    && self.page().panels.len() > 1
                    && item(ui, true, tr("Delete and close the gap"))
                {
                    self.give_place(k);
                }
                if item(ui, true, tr("Delete panel")) {
                    self.delete_selection();
                }
            } else if item(ui, true, tr("Change border and shape")) {
                self.tab = Tab::Panels;
            }
        } else {
            if item(ui, true, tr("Paste")) {
                self.paste_from(ui.ctx(), Place::Auto);
            }
            if item(ui, true, tr("Paste here")) {
                self.paste_from(ui.ctx(), Place::At(self.menu_at));
            }
        }
        if done {
            ui.close();
        }
    }

    /// An empty panel next to the given one. On a page they share the room, and a strip gets longer.
    pub fn insert_panel(&mut self, id: u64, after: bool) {
        let rtl = self.project.rtl;
        let p = self.page_mut();
        let Some(i) = p.panels.iter().position(|k| k.id == id) else {
            return;
        };
        // The place in the layout is shared, not the shape with its stamps.
        let home = crate::fit::homes(&p.panels[i..=i]).remove(0);
        let b = home.bbox();
        let mut new = Panel::new(b.poly());
        {
            let k = &p.panels[i];
            (
                new.border,
                new.border_w,
                new.border_color,
                new.radius,
                new.fill,
            ) = (k.border, k.border_w, k.border_color, k.radius, k.fill);
        }
        if p.kind == PageKind::Webtoon {
            let d = b.h() + p.gutter_y;
            let y = if after { b.y1 + p.gutter_y } else { b.y0 };
            aim::make_room(p, if after { b.y1 } else { b.y0 }, d);
            new.poly = crate::model::Rect::new(b.x0, y, b.x1, y + b.h()).poly();
        } else {
            let wide = b.w() >= b.h();
            let gap = if wide { p.gutter_x } else { p.gutter_y };
            if (if wide { b.w() } else { b.h() }) < gap + 24.0 {
                return self.fail("This panel is too small to fit another one next to it");
            }
            let (mut a, mut z) = (b, b);
            if wide {
                a.x1 = (b.x0 + b.x1 - gap) / 2.0;
                z.x0 = a.x1 + gap;
            } else {
                a.y1 = (b.y0 + b.y1 - gap) / 2.0;
                z.y0 = a.y1 + gap;
            }
            // In manga the next panel lies to the left, but vertically always below.
            let second = after != (wide && rtl);
            let (old, free) = if second { (a, z) } else { (z, a) };
            // A slanted panel keeps its shape in both halves.
            let fit = |r: crate::model::Rect, q: &[P]| {
                q.iter()
                    .map(|v| {
                        [
                            r.x0 + (v[0] - b.x0) / b.w() * r.w(),
                            r.y0 + (v[1] - b.y0) / b.h() * r.h(),
                        ]
                    })
                    .collect::<Vec<P>>()
            };
            let k = &mut p.panels[i];
            (new.poly, new.arcs) = (fit(free, &home.poly), home.arcs.clone());
            let was = k.clone();
            k.poly = fit(old, &k.poly);
            k.carry(&was, |v| fit(old, &[v])[0]);
            k.objects_mut()
                .for_each(|o| crate::convert::remap(o, b, old));
        }
        let me = new.id;
        p.panels.insert(if after { i + 1 } else { i }, new);
        self.select_object(None);
        self.panels = vec![me];
    }

    pub fn nudge(&mut self, d: P) {
        let free: Vec<u64> = self
            .picked()
            .into_iter()
            .filter(|id| !self.page().fixed(*id))
            .collect();
        for id in &free {
            if let Some(o) = self.page_mut().object_mut(*id) {
                o.pos = add(o.pos, d);
            }
        }
        self.settle(&free);
    }

    /// Moved things go over to the panel they ended up in and do not vanish behind its frame.
    pub fn settle(&mut self, ids: &[u64]) {
        let was: Vec<Option<u64>> = ids.iter().map(|id| self.page().owner(*id)).collect();
        for id in ids {
            self.rehome(*id);
            self.fetch_back(*id);
        }
        let moved: Vec<u64> = ids
            .iter()
            .zip(&was)
            .filter(|(id, w)| self.page().owner(**id) != **w)
            .map(|(id, _)| *id)
            .collect();
        if !moved.is_empty() {
            aim::retarget(self.page_mut(), &moved);
        }
    }

    pub fn many_props(&mut self, ui: &mut Ui) {
        let all: Vec<Object> = self.picked_objects();
        super::widgets::title(
            ui,
            &tf("Selected objects: {}", &[&all.len()]),
            tr("Drag one and all of them move. Shift and click adds or removes."),
        );
        // Several characters at once get the same outfit and colours; faces and poses stay.
        let people: Vec<(u64, assets::CharSpec)> = all
            .iter()
            .filter_map(|o| {
                if let Kind::Character(c) = &o.kind {
                    Some((o.id, c.clone()))
                } else {
                    None
                }
            })
            .collect();
        if people.len() == all.len() {
            super::widgets::section(ui, "Shared face, pose and look");
            let old = people[0].1.clone();
            let mut new = old.clone();
            super::side::person_editor(ui, &mut new, "w");
            if new != old {
                // Only what was just chosen changes, the rest stays.
                self.change_looks(&old, &new);
            }
        }
        // Several texts at once get the same letters; the words stay.
        let texts: Vec<Object> = all
            .iter()
            .filter(|o| letters(&o.kind).is_some())
            .cloned()
            .collect();
        if texts.len() == all.len() {
            super::widgets::section(ui, "Shared letters");
            let old = letters(&texts[0].kind).cloned().expect("a text");
            let mut new = old.clone();
            super::inspector::text_style(ui, &mut new);
            if new != old {
                for mut o in texts {
                    if let Some(t) = letters_mut(&mut o.kind) {
                        *t = assets::with_change(t, &old, &new);
                    }
                    self.retext(o);
                }
            }
        }
        super::widgets::section(ui, "Look");
        let old = all[0].sketch.clone();
        let mut new = old.clone();
        super::widgets::sketch_box(ui, &mut new, false);
        if new != old {
            for o in &all {
                if let Some(o) = self.page_mut().object_mut(o.id) {
                    crate::model::Sketch::carry(&old, &new, &mut o.sketch);
                }
            }
        }
        let boxes: Vec<crate::model::Rect> = all.iter().map(|o| bbox(&o.corners())).collect();
        let mut moves: Vec<P> = vec![[0.0; 2]; all.len()];
        super::widgets::section(ui, "Align");
        ui.horizontal_wrapped(|ui| {
            self.align_buttons(ui);
        });
        if all.len() > 2 {
            ui.horizontal(|ui| {
                for (name, axis) in [
                    (tr("Space out sideways"), 0),
                    (tr("Space out up and down"), 1),
                ] {
                    if ui.button(name).clicked() {
                        spread(&boxes, axis, &mut moves);
                    }
                }
            });
        }
        for (o, d) in all.iter().zip(&moves) {
            if *d != [0.0, 0.0]
                && let Some(x) = self.page_mut().object_mut(o.id).filter(|o| !o.locked)
            {
                x.pos = add(x.pos, *d);
            }
        }
        if moves.iter().any(|d| *d != [0.0, 0.0]) {
            self.settle(&all.iter().map(|o| o.id).collect::<Vec<_>>());
        }
        super::widgets::section(ui, "Actions");
        ui.horizontal_wrapped(|ui| {
            let ids: Vec<u64> = all.iter().map(|o| o.id).collect();
            for (name, top) in [(tr("Bring to front"), true), (tr("Send to back"), false)] {
                if ui.button(name).clicked() {
                    self.raise(&ids, top);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let one = all[0].group != 0 && all.iter().all(|o| o.group == all[0].group);
            if ui
                .button(if one { tr("Ungroup") } else { tr("Group") })
                .on_hover_text("Ctrl+G")
                .clicked()
            {
                self.regroup();
            }
            if ui.button(tr("Duplicate")).clicked() {
                self.duplicate_all(&all, 5.0);
            }
            if all.iter().any(crate::own::fits)
                && ui
                    .button(tr("Make a brush"))
                    .on_hover_text(tr("One stroke will draw a row of these things"))
                    .clicked()
            {
                self.brush_of_picked();
            }
            if ui.button(tr("Delete")).clicked() {
                self.delete_selection();
            }
        });
        ui.label(
            RichText::new(tr("A group is selected with one click."))
                .size(12.0)
                .color(theme::muted()),
        );
    }

    pub fn align_buttons(&mut self, ui: &mut Ui) {
        for (name, key, axis, k) in [
            ("Left", "Alt+A", 0, 0.0),
            ("Centres in a column", "Alt+H", 0, 0.5),
            ("Right", "Alt+D", 0, 1.0),
            ("Top", "Alt+W", 1, 0.0),
            ("Centres in a row", "Alt+V", 1, 0.5),
            ("Bottom", "Alt+S", 1, 1.0),
        ] {
            if align_icon(ui, axis, k)
                .on_hover_text(format!("{}   {key}", tr(name)))
                .clicked()
            {
                self.align(axis, k);
            }
        }
    }

    /// Lines up the selected objects: `k` 0 is the left or upper edge, 1 the other one.
    pub fn align(&mut self, axis: usize, k: f32) {
        let all = self.picked_objects();
        if all.len() < 2 {
            return;
        }
        let boxes: Vec<crate::model::Rect> = all.iter().map(|o| bbox(&o.corners())).collect();
        let whole = boxes.iter().skip(1).fold(boxes[0], |a, b| a.union(b));
        let at = |r: &crate::model::Rect| {
            if axis == 0 {
                r.x0 + r.w() * k
            } else {
                r.y0 + r.h() * k
            }
        };
        for (o, b) in all.iter().zip(&boxes) {
            if let Some(x) = self.page_mut().object_mut(o.id).filter(|o| !o.locked) {
                x.pos[axis] += at(&whole) - at(b);
            }
        }
        self.settle(&all.iter().map(|o| o.id).collect::<Vec<_>>());
    }

    /// Joins the selected objects into a group, and takes an existing group apart.
    pub fn regroup(&mut self) {
        let all = self.picked_objects();
        if all.len() < 2 {
            return;
        }
        let one = all[0].group != 0 && all.iter().all(|o| o.group == all[0].group);
        let g = if one { 0 } else { new_id() };
        for o in &all {
            if let Some(o) = self.page_mut().object_mut(o.id) {
                o.group = g;
            }
        }
        self.say(if one { tr("Ungrouped") } else { tr("Grouped") });
    }
}

fn letters(k: &Kind) -> Option<&TextStyle> {
    match k {
        Kind::Bubble(b) => Some(&b.text),
        Kind::Text(t) => Some(&t.text),
        _ => None,
    }
}

fn letters_mut(k: &mut Kind) -> Option<&mut TextStyle> {
    match k {
        Kind::Bubble(b) => Some(&mut b.text),
        Kind::Text(t) => Some(&mut t.text),
        _ => None,
    }
}

/// A button with two bars standing at a common line.
fn align_icon(ui: &mut Ui, axis: usize, k: f32) -> egui::Response {
    let r = ui.add_sized([36.0, 28.0], egui::Button::new(""));
    let c = r.rect.center();
    let turn = |x: f32, y: f32| {
        if axis == 0 {
            egui::vec2(x, y)
        } else {
            egui::vec2(y, x)
        }
    };
    let ink = egui::Stroke::new(1.5, theme::ink());
    let line = k * 14.0 - 7.0;
    ui.painter()
        .line_segment([c + turn(line, -8.0), c + turn(line, 8.0)], ink);
    for (y, w) in [(-3.5, 13.0), (3.5, 8.0)] {
        let x = line - w * (k - 0.5);
        ui.painter().rect_filled(
            egui::Rect::from_center_size(c + turn(x, y), turn(w, 4.0)),
            1,
            theme::muted(),
        );
    }
    r
}

/// The key next to an item of the menu.
fn shortcut(name: &str) -> &'static str {
    [
        ("Copy", "Ctrl+C"),
        ("Duplicate", "Ctrl+D"),
        ("Paste", "Ctrl+V"),
        ("Copy the panel", "Ctrl+C"),
        ("Paste into the panel", "Ctrl+V"),
        ("Paste and replace", "Ctrl+Shift+R"),
        ("Bring to front", "Ctrl+]"),
        ("Send to back", "Ctrl+["),
        ("Mirror", "H"),
        ("Group or ungroup", "Ctrl+G"),
        ("Delete", "Del"),
    ]
    .into_iter()
    .find(|x| tr(x.0) == name)
    .map_or("", |x| x.1)
}

/// Equal gaps between rectangles; the outer ones stay in place.
fn spread(boxes: &[crate::model::Rect], axis: usize, moves: &mut [P]) {
    let lo = |i: usize| if axis == 0 { boxes[i].x0 } else { boxes[i].y0 };
    let size = |i: usize| {
        if axis == 0 {
            boxes[i].w()
        } else {
            boxes[i].h()
        }
    };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|&a, &b| (lo(a) + size(a) / 2.0).total_cmp(&(lo(b) + size(b) / 2.0)));
    let (first, last) = (order[0], order[order.len() - 1]);
    let gap = (lo(last) + size(last) - lo(first) - order.iter().map(|&i| size(i)).sum::<f32>())
        / (order.len() - 1) as f32;
    let mut at = lo(first);
    for i in order {
        moves[i][axis] = at - lo(i);
        at += size(i) + gap;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn content_follows_its_panel_into_a_half() {
        // Moving the contents to half a panel keeps their place relative to the frame.
        use crate::model::*;
        let (a, b) = (
            Rect::new(10.0, 10.0, 200.0, 90.0),
            Rect::new(10.0, 10.0, 103.5, 90.0),
        );
        let mut o = Object::new(
            "t",
            [105.0, 50.0],
            [20.0, 40.0],
            Kind::Text(TextObj::plain("t")),
        );
        crate::convert::remap(&mut o, a, b);
        assert!(
            (o.pos[0] - 56.75).abs() < 0.01 && (o.pos[1] - 50.0).abs() < 0.01 && o.size[1] <= 40.01
        );
    }

    use super::*;
    use crate::model::Rect;

    #[test]
    fn equal_gaps_keep_the_ends() {
        let b = [
            Rect::new(0.0, 0.0, 10.0, 5.0),
            Rect::new(80.0, 0.0, 100.0, 5.0),
            Rect::new(12.0, 0.0, 22.0, 5.0),
        ];
        let mut m = vec![[0.0; 2]; 3];
        spread(&b, 0, &mut m);
        assert_eq!((m[0][0], m[1][0], m[2][0]), (0.0, 0.0, 28.0));
    }
}
