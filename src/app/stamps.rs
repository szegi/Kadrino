//! The "Stamps" tool: shapes pressed on the edges of panels.
use super::canvas::{Drag, Map};
use super::theme::{GUIDE, SELECT};
use super::*;
use crate::drawings;
use crate::online::Look;
use crate::stamp::{self, Cut, STAMPS, Spot, Way, locate, places, press, spot};
use egui::{RichText, Shape, Stroke, Ui};

/// Which stamps are listed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum List {
    Shapes,
    /// A group of the line drawings.
    Drawn(&'static str),
    /// Icons from the network, by their addresses.
    Tabler,
    Own,
}

/// The icons found for stamps, apart from the search in Pictures.
pub struct Icons {
    text: String,
    look: Look,
    /// Set after the first search.
    asked: bool,
    page: u32,
    hits: Vec<Hit>,
    more: bool,
    job: Option<online::Job<online::Results>>,
    error: Option<String>,
    /// Icons on their way: the key and the finished stamp.
    coming: Vec<(String, online::Job<Cut>)>,
    lost: std::collections::HashSet<String>,
}

impl Default for Icons {
    fn default() -> Self {
        Icons {
            text: String::new(),
            look: Look::Outline,
            asked: false,
            page: 0,
            hits: vec![],
            more: false,
            job: None,
            error: None,
            coming: vec![],
            lost: Default::default(),
        }
    }
}

/// Stamps in a row along the edge the panel had at the start; `at` is the place of the last one.
pub struct Row {
    pub(super) id: u64,
    pub(super) edge: Vec<P>,
    pub(super) at: f32,
    pub(super) base: Vec<Panel>,
    pub(super) spots: Vec<(Spot, Way)>,
    pub(super) follow: bool,
}

impl App {
    /// The stamp of a card. Its outline is looked for only once.
    fn cut(&mut self, list: List, name: &str) -> Option<Arc<Cut>> {
        let key = format!("{list:?} {name}");
        if let Some(c) = self.stamp_cuts.get(&key) {
            return c.clone();
        }
        let c = match list {
            List::Shapes => Some(Cut::built_in(name)),
            List::Drawn(_) => Cut::drawn(name),
            // Not here yet; `poll_icons` puts it in.
            List::Tabler => return None,
            List::Own => self.library.read_stamp(name).ok().and_then(Cut::picture),
        };
        let c = c.map(Arc::new);
        self.stamp_cuts.insert(key, c.clone());
        c
    }

    pub(super) fn choose_stamp(&mut self, list: List, name: &str) {
        let Some(c) = self.cut(list, name) else {
            return self.fail("Could not read this stamp");
        };
        self.take_stamp(c);
    }

    pub(super) fn take_stamp(&mut self, c: Arc<Cut>) {
        // The feet of a thing sink a little, so that it grows out of the edge.
        self.stamp_way.sunk = if c.drawing.is_some() { 0.04 } else { 0.0 };
        if c.drawing.is_some() && self.stamp.drawing.is_none() {
            self.stamp_way.size = self.stamp_way.size.max(35.0);
        }
        self.stamp = c;
    }

    fn find_icons(&mut self, ctx: &Context, page: u32) {
        let i = &mut self.icons;
        (i.asked, i.page, i.error) = (true, page, None);
        i.lost.clear();
        if page == 0 {
            i.hits.clear();
            i.coming.clear();
            i.more = false;
        }
        // An empty field shows something to start with.
        let text = if i.text.trim().is_empty() {
            "animal".into()
        } else {
            i.text.clone()
        };
        let q = online::Query {
            text,
            source: online::Source::Tabler,
            media: online::Media::Any,
            look: i.look,
            public_domain: false,
            page,
        };
        let c = ctx.clone();
        i.job = Some(online::spawn(
            move || c.request_repaint(),
            move || online::search(&q),
        ));
    }

    /// Brings one icon and looks for its outline, both in the background.
    fn bring_icon(&mut self, ctx: &Context, h: &Hit) {
        let i = &mut self.icons;
        if i.coming.len() >= 6 || i.lost.contains(&h.file) || i.coming.iter().any(|c| c.0 == h.file)
        {
            return;
        }
        let (h, c) = (h.clone(), ctx.clone());
        i.coming.push((
            h.file.clone(),
            online::spawn(
                move || c.request_repaint(),
                move || {
                    let svg = online::fetch(&h.file)?;
                    Cut::icon(&h.title, &svg, &h.license, &h.page_url, &h.author)
                        .ok_or_else(|| anyhow::anyhow!("{}", tr("Could not read the picture")))
                },
            ),
        ));
    }

    pub(super) fn poll_icons(&mut self, ctx: &Context) {
        let i = &mut self.icons;
        if let Some(r) = i.job.as_ref().and_then(|j| j.try_recv().ok()) {
            i.job = None;
            match r {
                Ok(r) => {
                    // "cat" is written like the other names, so that the known ones get translated.
                    i.hits.extend(r.hits.into_iter().map(|h| {
                        let mut c = h.title.chars();
                        let title = c
                            .next()
                            .map_or(String::new(), |a| a.to_uppercase().chain(c).collect());
                        Hit { title, ..h }
                    }));
                    i.more = r.more;
                }
                Err(e) => i.error = Some(e),
            }
        }
        for n in (0..i.coming.len()).rev() {
            let Ok(r) = i.coming[n].1.try_recv() else {
                continue;
            };
            let (key, _) = i.coming.remove(n);
            match r {
                Ok(c) => {
                    self.stamp_cuts
                        .insert(format!("{:?} {key}", List::Tabler), Some(Arc::new(c)));
                }
                Err(e) => {
                    i.error = Some(e);
                    i.lost.insert(key);
                }
            }
        }
        if i.job.is_some() || !i.coming.is_empty() {
            ctx.request_repaint_after_secs(0.15);
        }
    }

    /// The search over the cards. Says if there is anything to show under it.
    fn icon_search(&mut self, ui: &mut Ui) -> bool {
        if self.online.off.contains(&online::Source::Tabler) {
            ui.label(tr("Tabler Icons is turned off in the list of sources."));
            if ui.button(tr("Turn it on")).clicked() {
                self.online.off.retain(|s| *s != online::Source::Tabler);
                if let Err(e) = crate::storage::write_sources_off(&self.online.off) {
                    self.fail(format!("{e:#}"));
                }
            }
            return false;
        }
        let ctx = ui.ctx().clone();
        let mut go = !self.icons.asked;
        let row = egui::vec2(ui.available_width() - 4.0, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                go |= ui.button(tr("Search")).clicked();
                let wide = ui.available_width() - 2.0;
                let e = ui.add(
                    egui::TextEdit::singleline(&mut self.icons.text)
                        .hint_text(tr("E.g. cat, house, cloud"))
                        .desired_width(wide),
                );
                go |= e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            },
        );
        go |= super::widgets::switch(
            ui,
            &[(Look::Outline, "Outline"), (Look::Mono, "Filled")],
            &mut self.icons.look,
        );
        if go {
            self.find_icons(&ctx, 0);
        }
        if let Some(e) = self.icons.error.clone() {
            ui.colored_label(theme::accent(), e);
            if ui.button(tr("Try again")).clicked() {
                if self.icons.hits.is_empty() {
                    self.find_icons(&ctx, 0);
                } else if self.icons.lost.is_empty() {
                    self.find_icons(&ctx, self.icons.page);
                } else {
                    self.icons.lost.clear();
                    self.icons.error = None;
                }
            }
        } else if self.icons.job.is_none() && self.icons.hits.is_empty() {
            ui.label(tr("Nothing found. Try another word."));
        }
        true
    }

    /// Makes stamps of the things in a picture.
    pub(super) fn stamps_from(&mut self, name: &str, data: &[u8], from: &Asset) {
        let Some(img) = crate::render::preview(data, 1600.0) else {
            return self.fail("Could not read the picture");
        };
        let found = crate::contour::pieces(&img.to_rgba8());
        if found.is_empty() {
            return self
                .fail("No outline found. Choose a picture on a plain or transparent background");
        }
        let several = found.len() > 1;
        let new: Vec<Asset> = found
            .into_iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let mut png = std::io::Cursor::new(vec![]);
                p.image.write_to(&mut png, image::ImageFormat::Png).ok()?;
                let name = if several {
                    format!("{name} {}", i + 1)
                } else {
                    name.to_string()
                };
                crate::render::Store::default()
                    .import(
                        &name,
                        png.into_inner(),
                        &from.license,
                        &from.source,
                        &from.author,
                    )
                    .ok()
            })
            .collect();
        let many = new.len();
        let first = new.first().map(|a| a.id.clone());
        for a in &new {
            self.stamp_cuts.remove(&format!("{:?} {}", List::Own, a.id));
        }
        if let Err(e) = self.library.add_stamps(new) {
            return self.fail(format!("{e:#}"));
        }
        (self.tab, self.tool, self.stamp_list) = (Tab::Panels, PanelTool::Stamp, List::Own);
        if let Some(id) = first {
            self.choose_stamp(List::Own, &id);
        }
        self.say(tf(
            "New stamps: {many}. Press them on the edge of a panel",
            &[&many],
        ));
    }

    /// Stamps from the picture on the page.
    pub(super) fn stamps_from_object(&mut self, o: &Object) {
        let Kind::Image(i) = &o.kind else { return };
        let Some(a) = self.store.get(&i.asset) else {
            return self.fail("Could not read the picture");
        };
        self.stamps_from(tr(&a.name), &a.data, &a);
    }

    fn stamps_from_file(&mut self) {
        let Some(f) = ask(|| {
            rfd::FileDialog::new()
                .add_filter(
                    tr("Images"),
                    &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg"],
                )
                .pick_file()
        }) else {
            return;
        };
        let name = f
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let data = match std::fs::read(&f) {
            Ok(d) => d,
            Err(e) => return self.fail(format!("{}: {e}", f.display())),
        };
        // Turned the right way up and measured like every other picture.
        let source = tf(
            "file {}",
            &[&f.file_name().unwrap_or_default().to_string_lossy()],
        );
        match crate::render::Store::default().import(&name, data, tr("Own file"), &source, "") {
            Ok(a) => self.stamps_from(&name, &a.data, &a),
            Err(e) => self.fail(format!("{name}: {e:#}")),
        }
    }

    fn stamps_from_clipboard(&mut self) {
        match self.copied_picture() {
            Some(a) => self.stamps_from(tr("Stamp"), &a.data, &a),
            None => self.fail("There is no picture in the clipboard"),
        }
    }

    /// The panel whose edge lies nearest, unless it is too far for the stamp.
    fn edge_near(&self, m: &Map, p: P) -> Option<(u64, f32)> {
        let most = (self.stamp_way.size * 0.6).max(14.0 / m.zoom);
        let far = |k: &Panel| locate(&k.poly, p);
        self.page()
            .panels
            .iter()
            .map(|k| (k.id, far(k)))
            .filter(|x| x.1.1 < most)
            .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
            .map(|x| (x.0, x.1.0))
    }

    /// Presses the stamps on the panel. The things inside stay where they are. As long as a row
    /// grows (not `done`), its outline keeps all the points: looking for curves takes long.
    fn press_on(&mut self, id: u64, marks: &[Vec<P>], follow: bool, done: bool) -> bool {
        let orig = self.page().panels.clone();
        let Some(k) = orig.iter().find(|k| k.id == id) else {
            return false;
        };
        let inward = self.stamp_way.inward;
        let on = |v: &[P]| press(v, marks, inward).filter(|v| !geom::crossed(v));
        let Some(mut v) = on(&k.poly) else {
            return false;
        };
        if follow {
            // Cuts made for the neighbours are not a part of the shape. A stamp on such a cut is an exception.
            let whole = k.whole();
            let (seen, full) = (
                geom::area(&v).abs() - geom::area(&k.poly).abs(),
                geom::area(&whole).abs(),
            );
            if let Some(w) =
                on(&whole).filter(|w| (geom::area(w).abs() - full).abs() > 0.6 * seen.abs())
            {
                v = w;
            }
        }
        // Straight walls stay straight: curves come in only where they take the place of many points.
        let nodes = done
            .then(|| fit::few_points(v.clone()))
            .filter(|n| n.len() * 2 < v.len())
            .unwrap_or_else(|| crate::curve::plain(&v));
        let grows = !self.stamp_way.inward;
        if follow {
            self.refit(&orig, &[(id, fit::Edit::Press(nodes))], false);
        } else if let Some(k) = self.page_mut().panel_mut(id) {
            let was = k.clone();
            k.press_over(&nodes);
            k.hold_stamps(&was);
            // Without room made for it the stamp would hide under the neighbour.
            let all = &mut self.page_mut().panels;
            if let Some(i) = all.iter().position(|k| k.id == id).filter(|_| grows) {
                let k = all.remove(i);
                all.push(k);
            }
        }
        let was: HashMap<u64, P> = orig
            .iter()
            .flat_map(|k| k.objects())
            .map(|o| (o.id, o.pos))
            .collect();
        for o in self
            .page_mut()
            .panels
            .iter_mut()
            .flat_map(|k| k.objects_mut())
        {
            o.pos = was.get(&o.id).copied().unwrap_or(o.pos);
        }
        true
    }

    /// Lays the pictures of the stamps in the panel.
    fn draw_stamps(&mut self, id: u64, at: &[(Spot, Way)], group: u64) {
        if !self.stamp_drawn {
            return;
        }
        let cut = self.stamp.clone();
        let Some((a, _)) = &cut.drawing else { return };
        let mut a = a.clone();
        if self.stamp_way.inward {
            // The neighbours may grow into the hole, so the drawing brings its own paper.
            let c = self.page().bg;
            let known = self
                .stamp_paper
                .clone()
                .filter(|p| p.0 == a.id && p.1 == c)
                .map(|p| p.2);
            if let Some(b) = known.or_else(|| cut.on_paper(c)) {
                self.stamp_paper = Some((a.id.clone(), c, b.clone()));
                a = b;
            }
        }
        if self.store.get(&a.id).is_none() {
            self.store.put(a.clone());
        }
        for (s, w) in at {
            let Some(mut o) = cut.object(*s, *w) else {
                continue;
            };
            (o.group, o.name) = (group, tr(&a.name).into());
            if let Kind::Image(i) = &mut o.kind {
                i.asset = a.id.clone();
            }
            // A stamp pressed into the panel lies outside of its outline.
            o.pop = if w.inward { Pop::Full } else { Pop::None };
            self.page_mut().insert(Some(id), L_COLOR, o);
        }
        self.uncover(Some(id), L_COLOR);
    }

    fn one_stamp(&mut self, id: u64, edge: &[P], s: f32, shift: bool) {
        let (at, way) = (spot(edge, s, self.stamp_way.size * 0.2), self.stamp_way);
        let marks = self.stamp.lay(at, way);
        if self.press_on(id, &marks, self.follow && !shift, true) {
            self.draw_stamps(id, &[(at, way)], 0);
        } else {
            self.say("The stamp is too big for this panel. Make it smaller");
        }
    }

    pub(super) fn stamping_pictures(&self) -> bool {
        self.tab == Tab::Panels && self.tool == PanelTool::Stamp && self.stamp_picture
    }

    /// Lays the stamp on the page as an ordinary picture.
    pub(super) fn lay_picture(&mut self, c: &Cut, at: P) {
        let Some((a, size)) = c.full() else {
            return self.fail("Could not read this stamp");
        };
        if self.store.get(&a.id).is_none() {
            self.store.put(a.clone());
        }
        self.add_asset(&a, false, None, Some(at));
        let (wide, flip) = (self.stamp_way.size, self.stamp_way.flip);
        if let Some(o) = self.object.and_then(|id| self.page_mut().object_mut(id)) {
            (o.size, o.flip) = (geom::mul(size, wide), flip);
        }
        // It may lie under a balloon, and it still is the thing to move now.
        self.held = self.object;
    }

    /// Whether the cursor is on the selected picture or its handles.
    fn on_picture(&self, m: &Map, s: egui::Pos2) -> bool {
        let Some(o) = self
            .object
            .and_then(|id| self.page().object(id))
            .filter(|o| !o.fills_panel())
        else {
            return false;
        };
        o.hit(m.p(s)) || super::canvas::on_handle(o, m, s)
    }

    /// A click with a picture for a stamp. The one just laid stays alone after a double click; Shift adds one on it.
    pub(super) fn picture_at(&mut self, m: &Map, s: egui::Pos2, shift: bool) -> bool {
        if !shift && self.on_picture(m, s) {
            return true;
        }
        let p = m.p(s);
        let r = self.page().bleed_rect();
        if p[0] < r.x0 || p[0] > r.x1 || p[1] < r.y0 || p[1] > r.y1 {
            return false;
        }
        self.tip = None;
        self.lay_picture(&self.stamp.clone(), p);
        true
    }

    /// A drag moves the selected picture, or lays a new one and takes it along.
    pub(super) fn grab_picture(&mut self, m: &Map, s: egui::Pos2) -> bool {
        self.picture_at(m, s, false)
    }

    /// A click; returns whether an edge was near enough.
    pub(super) fn stamp_at(&mut self, m: &Map, p: P, shift: bool) -> bool {
        let Some((id, s)) = self.edge_near(m, p) else {
            return false;
        };
        self.tip = None;
        self.select_object(None);
        self.panels = vec![id];
        let edge = self
            .page()
            .panel(id)
            .map(|k| k.poly.clone())
            .unwrap_or_default();
        self.one_stamp(id, &edge, s, shift);
        true
    }

    pub(super) fn begin_stamps(&mut self, m: &Map, p: P, shift: bool) -> Option<Drag> {
        if self.stamp_picture {
            return None;
        }
        let (id, at) = self.edge_near(m, p)?;
        // The hint did its work, and it covers the top of the page.
        self.tip = None;
        self.select_object(None);
        self.panels = vec![id];
        let mut row = Row {
            id,
            edge: self.page().panel(id)?.poly.clone(),
            at,
            base: self.page().panels.clone(),
            spots: vec![],
            follow: self.follow && !shift,
        };
        self.add_stamp(&mut row);
        self.lay_row(&row, false);
        Some(Drag::Stamp(Box::new(row)))
    }

    /// One more stamp in the row, unless it takes too much of the panel.
    fn add_stamp(&mut self, row: &mut Row) {
        row.spots.push((
            spot(&row.edge, row.at, self.stamp_way.size * 0.2),
            self.stamp_way,
        ));
        // Only this one: a long row is checked as a whole when it is laid.
        let one = &row.spots[row.spots.len() - 1..];
        if press(&row.edge, &self.marks(one), self.stamp_way.inward).is_none() {
            row.spots.pop();
            self.say("The stamp is too big for this panel. Make it smaller");
        }
    }

    pub(super) fn marks(&self, at: &[(Spot, Way)]) -> Vec<Vec<P>> {
        at.iter()
            .flat_map(|(s, w)| self.stamp.lay(*s, *w))
            .collect()
    }

    /// The whole row pressed on the panels from before the drag.
    /// At the end, `done`, with room made by the neighbours.
    pub(super) fn lay_row(&mut self, row: &Row, done: bool) -> bool {
        self.page_mut().panels = row.base.clone();
        let marks = self.marks(&row.spots);
        let laid = !marks.is_empty() && self.press_on(row.id, &marks, done && row.follow, done);
        if laid {
            self.draw_stamps(row.id, &row.spots, 0);
        }
        laid
    }

    /// The next stamps of the row, one beside another.
    pub(super) fn drag_stamps(&mut self, row: &mut Row, p: P) {
        let all = stamp::around(&row.edge);
        let was = row.spots.len();
        for _ in 0..40 {
            let d = (locate(&row.edge, p).0 - row.at + all / 2.0).rem_euclid(all) - all / 2.0;
            if d.abs() < self.stamp_way.size {
                break;
            }
            row.at += self.stamp_way.size * d.signum();
            // The row is checked as a whole below; checking each of forty would stop the pointer.
            row.spots.push((
                spot(&row.edge, row.at, self.stamp_way.size * 0.2),
                self.stamp_way,
            ));
        }
        if row.spots.len() != was && !self.lay_row(row, false) {
            // Together they would take too much of the panel.
            row.spots.truncate(was);
            self.lay_row(row, false);
            self.say("The stamp is too big for this panel. Make it smaller");
        }
    }

    /// The outline gets its curves and the neighbours make room once, for the whole row.
    pub(super) fn finish_stamps(&mut self, row: &Row) {
        self.lay_row(row, true);
    }

    /// Stamps along the whole edge of the given panels.
    pub(super) fn stamp_around(&mut self, ids: &[u64]) {
        for id in ids {
            let Some(edge) = self.page().panel(*id).map(|k| k.poly.clone()) else {
                continue;
            };
            let deep = self.stamp_way.inward && self.stamp.drawing.is_some();
            let tall = if deep {
                self.stamp.tall() * self.stamp_way.size
            } else {
                0.0
            };
            let at: Vec<(Spot, Way)> = places(&edge, self.stamp_way.size, tall)
                .into_iter()
                .map(|(s, step)| {
                    (
                        s,
                        Way {
                            size: step * 0.98,
                            ..self.stamp_way
                        },
                    )
                })
                .collect();
            let marks = self.marks(&at);
            if !marks.is_empty() && self.press_on(*id, &marks, self.follow, true) {
                self.draw_stamps(*id, &at, crate::model::new_id());
            } else {
                self.say("The stamp is too big for this panel. Make it smaller");
            }
        }
    }

    /// What a click will do.
    pub(super) fn show_stamp(&self, m: &Map, p: &egui::Painter, at: P) {
        if self.stamp_picture {
            if self.on_picture(m, m.s(at)) {
                return;
            }
            // The picture will have its middle under the cursor.
            let b = crate::geom::bbox(&self.stamp.rings.concat());
            let (c, k) = (b.center(), self.stamp_way.size);
            let k = [if self.stamp_way.flip { -k } else { k }, -k];
            for v in &self.stamp.rings {
                p.add(Shape::closed_line(
                    v.iter()
                        .map(|q| m.s([at[0] + (q[0] - c[0]) * k[0], at[1] + (q[1] - c[1]) * k[1]]))
                        .collect(),
                    Stroke::new(2.0, SELECT),
                ));
            }
            return;
        }
        let Some((id, s)) = self.edge_near(m, at) else {
            return;
        };
        let Some(k) = self.page().panel(id) else {
            return;
        };
        let marks = self
            .stamp
            .lay(spot(&k.poly, s, self.stamp_way.size * 0.2), self.stamp_way);
        let line = |v: &[P]| v.iter().map(|q| m.s(*q)).collect::<Vec<_>>();
        for v in &marks {
            p.add(Shape::closed_line(line(v), Stroke::new(1.2, GUIDE)));
        }
        if let Some(v) = press(&k.poly, &marks, self.stamp_way.inward) {
            p.add(Shape::closed_line(line(&v), Stroke::new(2.5, SELECT)));
        }
    }

    pub(super) fn stamp_box(&mut self, ui: &mut Ui) {
        let mut lists = vec![(List::Shapes, "Shapes")];
        lists.extend(drawings::GROUPS.iter().map(|g| (List::Drawn(g), *g)));
        if cfg!(feature = "online") {
            lists.push((List::Tabler, "Tabler Icons"));
        }
        lists.push((List::Own, "Your own"));
        super::widgets::pick(ui, "stamp-list", "Category", &lists, &mut self.stamp_list);
        let mut way = if self.stamp_picture {
            None
        } else {
            Some(self.stamp_way.inward)
        };
        if super::widgets::switch(
            ui,
            &[
                (Some(false), "Outwards"),
                (Some(true), "Into the panel"),
                (None, "Picture"),
            ],
            &mut way,
        ) {
            self.stamp_picture = way.is_none();
            self.stamp_way.inward = way.unwrap_or(self.stamp_way.inward);
        }
        let picture = self.stamp_picture;
        super::widgets::slider(ui, "width", &mut self.stamp_way.size, 4.0..=120.0, " mm");
        ui.horizontal_wrapped(|ui| {
            super::widgets::tick(ui, &mut self.stamp_way.flip, tr("Mirror"));
            if self.stamp.drawing.is_some() && !picture {
                super::widgets::tick(ui, &mut self.stamp_drawn, tr("With the drawing"))
                    .on_hover_text(tr("Without it only the edge of the panel takes the shape"));
            }
        });
        let ids = self.panels.clone();
        if picture {
            ui.label(
                RichText::new(tr(
                    "Colours, size and turn of the picture are on the right.",
                ))
                .size(12.0)
                .color(theme::muted()),
            );
        } else if ui
            .add_enabled(
                !ids.is_empty(),
                egui::Button::new(tr("Stamp the whole edge")),
            )
            .on_hover_text(tr("Stamps side by side all around the selected panel"))
            .on_disabled_hover_text(tr("Click a panel first"))
            .clicked()
        {
            self.stamp_around(&ids);
        }
        let list = self.stamp_list;
        if list == List::Own {
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("From a file…")).on_hover_text(tr("A picture on a plain or transparent background. Each separate thing becomes a stamp")).clicked() {
                    self.stamps_from_file();
                }
                if ui.button(tr("From the clipboard")).clicked() {
                    self.stamps_from_clipboard();
                }
            });
            if self.library.stamps.is_empty() {
                ui.label(RichText::new(tr("Add a picture on a plain background, also with many drawings at once. The program finds the outline of each. A picture from the page: right mouse button, “Make a stamp”.")).size(12.0).color(theme::muted()));
                return;
            }
        }
        if list == List::Tabler && !self.icon_search(ui) {
            return;
        }
        // The key of the stamp and the name under it.
        let all: Vec<(String, String)> = match list {
            List::Shapes => STAMPS
                .iter()
                .map(|n| (n.to_string(), n.to_string()))
                .collect(),
            List::Drawn(g) => drawings::of(g)
                .map(|d| (d.name.to_string(), d.name.to_string()))
                .collect(),
            List::Tabler => self
                .icons
                .hits
                .iter()
                .map(|h| (h.file.clone(), h.title.clone()))
                .collect(),
            List::Own => self
                .library
                .stamps
                .iter()
                .map(|a| (a.id.clone(), a.name.clone()))
                .collect(),
        };
        let inward = self.stamp_way.inward;
        let mut gone = None;
        self.cards(
            ui,
            70.0,
            if list == List::Shapes { 80.0 } else { 92.0 },
            all.len(),
            |s, ui, i, size| {
                let (key, name) = &all[i];
                // Finding outlines takes a while, so the cards fill up one by one.
                if list == List::Tabler && !s.stamp_cuts.contains_key(&format!("{list:?} {key}")) {
                    if ui
                        .is_rect_visible(egui::Rect::from_min_size(ui.next_widget_position(), size))
                    {
                        let h = s.icons.hits[i].clone();
                        s.bring_icon(ui.ctx(), &h);
                    }
                    if !s.icons.lost.contains(key) {
                        return super::widgets::ghost(ui, size);
                    }
                }
                let made = s.stamp_cuts.contains_key(&format!("{list:?} {key}"));
                let cut = if made || s.thumb_budget > 0 {
                    s.cut(list, key)
                } else {
                    None
                };
                let drawn = s.stamp_drawn;
                let t = cut.as_ref().and_then(|c| {
                    if let Some((a, _)) = c
                        .drawing
                        .as_ref()
                        .filter(|d| drawn && s.store.get(&d.0.id).is_none())
                    {
                        s.store.put(a.clone());
                    }
                    if picture {
                        let store = s.store.clone();
                        return s.thumb(ui.ctx(), &format!("stamp {list:?} {key} picture"), || {
                            picture_card(c, &store)
                        });
                    }
                    s.thumb_panel(
                        ui.ctx(),
                        &format!("stamp {list:?} {key} {inward} {drawn}"),
                        || stamp_card(c, inward, drawn),
                    )
                });
                let on = cut.as_ref().is_some_and(|c| Arc::ptr_eq(c, &s.stamp))
                    || (list == List::Shapes && s.stamp.drawing.is_none() && s.stamp.name == *name);
                let resp = super::widgets::card(ui, size, t.as_ref(), name, on);
                if resp.clicked() {
                    s.choose_stamp(list, key);
                }
                if let Some(c) = cut {
                    resp.dnd_set_drag_payload(Drop::Stamp(c));
                }
                if list == List::Tabler {
                    let h = &s.icons.hits[i];
                    resp.on_hover_text(tf(
                        "{}\nLicence: {}{who}{warn}",
                        &[&h.title, &h.license, &tf("\nAuthor: {}", &[&h.author]), &""],
                    ));
                } else if list == List::Own {
                    resp.on_hover_text(tr("Right mouse button: delete"))
                        .context_menu(|ui| {
                            if ui.button(tr("Delete stamp")).clicked() {
                                gone = Some(key.clone());
                                ui.close();
                            }
                        });
                }
            },
        );
        if list == List::Tabler {
            if self.icons.job.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Searching…"));
                });
            } else if self.icons.more && ui.button(tr("Show more")).clicked() {
                let ctx = ui.ctx().clone();
                self.find_icons(&ctx, self.icons.page + 1);
            }
            ui.hyperlink_to(
                RichText::new(tr(
                    "Tabler Icons, MIT licence. The licence list saves the author for you.",
                ))
                .size(12.0),
                "https://tabler.io/icons",
            );
        }
        if let Some(id) = gone {
            // A stamp that is not in the list any more should not be pressed by accident.
            if self.stamp.drawing.as_ref().is_some_and(|d| d.0.id == id) {
                self.choose_stamp(List::Shapes, STAMPS[0]);
            }
            if let Err(e) = self.library.remove_stamp(&id) {
                self.fail(format!("{e:#}"));
            }
        }
        if picture {
            return;
        }
        ui.label(RichText::new(tr("Neighbouring panels make room for the stamp when “Neighbours” is on. Shift turns this off for one stamp.")).size(12.0).color(theme::muted()));
    }
}

/// The stamp as it will look on the page.
fn picture_card(c: &Cut, store: &crate::render::Store) -> (Vec<Object>, P) {
    let Some((a, size)) = c.full() else {
        return (vec![], [46.0, 38.0]);
    };
    if store.get(&a.id).is_none() {
        store.put(a.clone());
    }
    let k = (43.0 / size[0]).min(35.0 / size[1]);
    let img = crate::model::ImageObj {
        asset: a.id,
        fill: false,
        focus: a.focus,
        zoom: 1.0,
        tile: None,
        recolor: Default::default(),
        photo: Default::default(),
        origin: None,
        turn: 0.0,
        shift: [0.0; 2],
    };
    (
        vec![Object::new(
            "",
            [23.0, 19.0],
            geom::mul(size, k),
            Kind::Image(img),
        )],
        [46.0, 38.0],
    )
}

/// A piece of a panel with the stamp pressed on it.
fn stamp_card(c: &Cut, inward: bool, drawn: bool) -> (Panel, P) {
    let shape = c.drawing.is_none();
    let b = c.rings.iter().flatten().fold(0.0f32, |m, p| m.max(p[1]));
    // A picture takes the whole card, whatever its proportions.
    let size = if shape {
        19.0
    } else {
        30.0f32.min(26.0 / b.max(0.1))
    };
    let (top, foot) = if shape {
        (if inward { 5.0 } else { 20.0 }, 33.0)
    } else if inward {
        (3.0, 36.0)
    } else {
        (29.0, 36.0)
    };
    let r = crate::model::Rect::new(3.0, top, 43.0, foot).poly();
    let at = spot(&r, 20.0, 1.0);
    let way = Way {
        sunk: if shape { 0.0 } else { 0.04 },
        ..Way::plain(size, inward)
    };
    let mut q = Panel::new(press(&r, &c.lay(at, way), inward).unwrap_or(r));
    (q.border_w, q.fill) = (1.0, Some([253, 226, 218]));
    if let Some(mut o) = c.object(at, way).filter(|_| drawn) {
        o.pop = if inward { Pop::Full } else { Pop::None };
        q.layer_mut(L_COLOR).objects.push(o);
    }
    (q, [46.0, if shape { 36.0 } else { 38.0 }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawings::DRAWINGS;

    fn app() -> App {
        let mut a = App::new(&Context::default(), None);
        a.project.pages = vec![crate::fit::tests::grid(2, 2)];
        a.page = 0;
        a
    }

    #[test]
    fn neighbours_make_room_and_the_contents_stay() {
        for name in STAMPS {
            let mut a = app();
            (a.stamp, a.follow) = (Arc::new(Cut::built_in(name)), true);
            let k = &a.page().panels[0];
            let (id, b) = (k.id, k.bbox());
            let o = Object::new(
                "",
                b.center(),
                [10.0, 10.0],
                Kind::Text(TextObj::plain("x")),
            );
            let oid = o.id;
            a.page_mut().insert(Some(id), L_TEXT, o);
            let edge = a.page().panels[0].poly.clone();
            let s = locate(&edge, [b.x1, b.center()[1]]).0;
            a.one_stamp(id, &edge, s, false);
            assert!(a.page().panels[0].bbox().x1 > b.x1 + 2.0, "{name}");
            assert_eq!(a.page().object(oid).unwrap().pos, b.center());
            assert!(
                crate::fit::tests::worst(a.page()).0 > 0.8,
                "{name} {:?}",
                crate::fit::tests::worst(a.page())
            );
        }
    }

    #[test]
    fn a_drag_makes_a_row_and_the_whole_edge_takes_stamps() {
        let mut a = app();
        a.follow = false;
        let (id, edge) = (a.page().panels[0].id, a.page().panels[0].poly.clone());
        let b = a.page().panels[0].bbox();
        (a.stamp_way, a.stamp) = (Way::plain(10.0, true), Arc::new(Cut::built_in("Spike")));
        let was = geom::area(&edge).abs();
        let at = locate(&edge, [b.x0 + 10.0, b.y0]).0;
        let mut row = Row {
            id,
            edge: edge.clone(),
            at,
            base: a.page().panels.clone(),
            spots: vec![],
            follow: false,
        };
        a.drag_stamps(&mut row, [b.x0 + 41.0, b.y0]);
        let lost = was - geom::area(&a.page().panels[0].poly).abs();
        assert!(
            (lost / 27.0 - 3.0).abs() < 0.4,
            "three bites, not {}",
            lost / 27.0
        );
        let id = a.page().panels[3].id;
        a.stamp_around(&[id]);
        assert!(a.page().panels[3].poly.len() > 40 && !geom::crossed(&a.page().panels[3].poly));
    }

    #[test]
    fn a_drawing_comes_with_the_stamp_and_a_picture_becomes_a_stamp() {
        let mut a = app();
        a.library = crate::library::Library::at(Some(
            std::env::temp_dir().join(format!("kadrino-stamps-{}", std::process::id())),
        ));
        (a.follow, a.stamp_list) = (true, List::Drawn("Animals"));
        for name in DRAWINGS.iter().map(|d| d.name) {
            a.choose_stamp(List::Drawn("Animals"), name);
            for inward in [false, true] {
                a.project.pages = vec![crate::fit::tests::grid(2, 2)];
                a.stamp_way.inward = inward;
                let (id, edge) = (a.page().panels[3].id, a.page().panels[3].poly.clone());
                let b = a.page().panels[3].bbox();
                let was = geom::area(&edge).abs();
                a.one_stamp(id, &edge, locate(&edge, [b.center()[0], b.y1]).0, false);
                let k = a.page().panel(id).unwrap();
                assert!(
                    (geom::area(&k.poly).abs() > was) != inward,
                    "{name} {inward}"
                );
                assert_eq!(k.objects().count(), 1);
                assert!(
                    a.store
                        .get(&a.stamp.drawing.as_ref().unwrap().0.id)
                        .is_some()
                );
            }
        }
        a.stamp_drawn = false;
        a.stamp_around(&[a.page().panels[0].id]);
        assert_eq!(a.page().panels[0].objects().count(), 0);

        // Two drawings on white paper.
        let mut img = image::RgbaImage::from_pixel(300, 150, image::Rgba([255; 4]));
        for (x, y, p) in img.enumerate_pixels_mut() {
            if [(70.0f32, 50.0), (220.0, 42.0)]
                .iter()
                .any(|c| ((x as f32 - c.0).hypot(y as f32 - 75.0) - c.1).abs() < 2.0)
            {
                *p = image::Rgba([0, 80, 200, 255]);
            }
        }
        let mut png = std::io::Cursor::new(vec![]);
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let from = a
            .store
            .import(
                "Rings",
                png.into_inner(),
                "CC0 1.0",
                "https://example.org",
                "Ann",
            )
            .unwrap();
        a.stamps_from("Rings", &from.data, &from);
        assert_eq!(a.library.stamps.len(), 2);
        assert!(
            a.library
                .stamps
                .iter()
                .all(|s| s.author == "Ann" && s.license == "CC0 1.0")
        );
        assert!((geom::area(&a.stamp.rings[0]).abs() - 0.785).abs() < 0.03);
        let id = a.library.stamps[1].id.clone();
        a.library.remove_stamp(&id).unwrap();
        assert!(a.library.read_stamp(&id).is_err());
        let left = a.library.stamps[0].id.clone();
        assert!(a.library.read_stamp(&left).is_ok());
        a.library.remove_stamp(&left).unwrap();
    }

    /// Lines of an icon in a square of 24 units, as the sets give them.
    fn icon(d: &str) -> Option<Cut> {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path stroke="none" d="M0 0h24v24H0z" fill="none"/>{d}</svg>"#
        );
        Cut::icon("Icon", svg.as_bytes(), "MIT", "https://example.org", "Ann")
    }

    #[test]
    fn icons_become_full_stamps_and_keep_their_author() {
        let full = |c: &Cut| {
            let b = geom::bbox(&c.rings[0]);
            geom::area(&c.rings[0]).abs() / (b.w() * b.h())
        };
        // A closed square, one with gaps in its sides, two parts one over the other, and a wave.
        let whole = icon(r#"<path d="M4 4h16v16h-16z"/>"#).unwrap();
        assert!(full(&whole) > 0.95);
        let gaps = icon(r#"<path d="M11 4h-7v16h7M13 4h7v16h-7"/>"#).unwrap();
        assert!(full(&gaps) > 0.9, "{}", full(&gaps));
        let two = icon(r#"<path d="M4 4h16v6h-16zM4 12h16v8h-16z"/>"#).unwrap();
        assert!(two.tall() > 0.9, "{}", two.tall());
        assert!(icon(r#"<path d="M3 12c3 -4 6 -4 9 0s6 4 9 0"/>"#).is_some());
        assert!(icon("").is_none() && Cut::icon("x", b"not a picture", "", "", "").is_none());

        let mut a = app();
        let key = "https://example.org/icon.svg";
        a.stamp_cuts
            .insert(format!("{:?} {key}", List::Tabler), Some(Arc::new(gaps)));
        a.choose_stamp(List::Tabler, key);
        let (id, edge, b) = {
            let k = &a.page().panels[3];
            (k.id, k.poly.clone(), k.bbox())
        };
        a.one_stamp(id, &edge, locate(&edge, [b.center()[0], b.y0]).0, false);
        let o = a
            .page()
            .panel(id)
            .unwrap()
            .objects()
            .next()
            .unwrap()
            .clone();
        let Kind::Image(i) = &o.kind else { panic!() };
        let s = a.store.get(&i.asset).unwrap();
        assert_eq!(
            (s.license.as_str(), s.author.as_str(), s.source.as_str()),
            ("MIT", "Ann", "https://example.org")
        );
    }

    #[test]
    #[ignore = "needs the network"]
    fn live_icons_become_stamps() {
        let mut bad = vec![];
        for (text, look) in [
            ("animal", Look::Outline),
            ("animal", Look::Mono),
            ("building", Look::Outline),
            ("food", Look::Outline),
            ("weather", Look::Outline),
        ] {
            let q = online::Query {
                text: text.into(),
                source: online::Source::Tabler,
                media: online::Media::Any,
                look,
                public_domain: false,
                page: 0,
            };
            let hits = online::search(&q).unwrap().hits;
            assert!(hits.len() > 2, "{text}");
            for h in hits {
                let c = Cut::icon(
                    &h.title,
                    &online::fetch(&h.file).unwrap(),
                    &h.license,
                    &h.page_url,
                    &h.author,
                );
                let v = c.map_or(0.0, |c| geom::area(&c.rings[0]).abs());
                if v < 0.1 {
                    bad.push((h.title, v));
                }
            }
        }
        assert!(bad.len() < 6, "{bad:?}");
    }

    #[test]
    fn neighbours_always_make_room_for_drawings() {
        let (mut bad, mut slow) = (vec![], 0.0f32);
        for name in DRAWINGS.iter().map(|d| d.name) {
            let mut a = app();
            (a.follow, a.stamp_drawn) = (true, false);
            a.choose_stamp(List::Drawn("Animals"), name);
            for size in [18.0, 27.0, 35.0, 48.0] {
                for part in [0.21, 0.37, 0.5, 0.68, 0.83] {
                    for side in 0..2 {
                        a.project.pages = vec![crate::fit::tests::grid(2, 2)];
                        a.stamp_way.size = size;
                        let (id, edge, b) = {
                            let k = &a.page().panels[3];
                            (k.id, k.poly.clone(), k.bbox())
                        };
                        let p = if side == 0 {
                            [b.x0, b.y0 + part * b.h()]
                        } else {
                            [b.x0 + part * b.w(), b.y0]
                        };
                        let t = std::time::Instant::now();
                        a.one_stamp(id, &edge, locate(&edge, p).0, false);
                        slow = slow.max(t.elapsed().as_secs_f32());
                        let w = crate::fit::tests::worst(a.page());
                        if w.0 < 0.8 {
                            bad.push((name, size, part, side, w));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} {bad:?}", bad.len());
        assert!(slow < 2.0, "{slow}");
    }

    #[test]
    fn a_stamp_goes_on_the_page_as_a_picture() {
        let mut a = app();
        (a.tab, a.tool, a.stamp_picture) = (Tab::Panels, PanelTool::Stamp, true);
        a.stamp_way.size = 20.0;
        let shape = a
            .page()
            .panels
            .iter()
            .map(|k| k.poly.clone())
            .collect::<Vec<_>>();
        let c = a.page().panels[3].bbox().center();
        let icon = icon(r#"<path d="M4 4h16v16h-16z"/>"#).unwrap();
        for (n, cut) in [
            Cut::drawn("Cow").unwrap(),
            Cut::built_in("Cloud"),
            Cut::built_in("Ears"),
            icon,
        ]
        .into_iter()
        .enumerate()
        {
            a.stamp = Arc::new(cut);
            a.accept_drop(Drop::Stamp(a.stamp.clone()), Some(c));
            let o = a.page().object(a.object.unwrap()).unwrap().clone();
            assert_eq!(a.page().panels[3].objects().count(), n + 1);
            assert!(
                !o.edge && o.rot == 0.0 && o.pos == c && (20.0..30.0).contains(&o.size[0]),
                "{:?}",
                o.size
            );
            let Kind::Image(i) = &o.kind else { panic!() };
            let s = a.store.get(&i.asset).unwrap();
            let mut colors = crate::render::svg_colors(&s.data);
            colors.sort();
            assert_eq!(colors, ["#111111", "#ffffff"], "{}", s.name);
            let img = crate::render::preview(&s.data, 200.0).unwrap().to_rgba8();
            // White inside, nothing in the corner, and as wide as it is on the page.
            assert!(
                img.pixels().filter(|p| p.0 == [255; 4]).count() * 4 > img.pixels().len(),
                "{}",
                s.name
            );
            assert!(img.get_pixel(0, 0)[3] < 200);
            assert!(
                (s.w / s.h - o.size[0] / o.size[1]).abs() < 0.03,
                "{} {} {:?}",
                s.w,
                s.h,
                o.size
            );
        }
        assert_eq!(
            shape,
            a.page()
                .panels
                .iter()
                .map(|k| k.poly.clone())
                .collect::<Vec<_>>()
        );
        // An icon keeps its author, and the animal can speak.
        let last = a.page().object(a.object.unwrap()).unwrap().clone();
        let Kind::Image(i) = &last.kind else { panic!() };
        assert_eq!(a.store.get(&i.asset).unwrap().author, "Ann");
        assert!(crate::aim::speaks(
            a.page().panels[3].objects().next().unwrap()
        ));
    }

    #[test]
    fn a_long_row_is_quick_and_its_drawings_go_with_the_panel() {
        let mut a = app();
        (a.follow, a.stamp_way) = (true, Way::plain(8.0, false));
        a.stamp = Arc::new(Cut::built_in("Wave"));
        let (id, edge, b) = {
            let k = &a.page().panels[0];
            (k.id, k.poly.clone(), k.bbox())
        };
        let mut row = Row {
            id,
            edge: edge.clone(),
            at: locate(&edge, [b.x0 + 4.0, b.y0]).0,
            base: a.page().panels.clone(),
            spots: vec![],
            follow: true,
        };
        let t = std::time::Instant::now();
        for p in [
            [b.x1 - 4.0, b.y0],
            [b.x1, b.center()[1]],
            [b.x1, b.y1 - 4.0],
            [b.x0 + 4.0, b.y1],
        ] {
            a.drag_stamps(&mut row, p);
        }
        a.finish_stamps(&row);
        assert!(row.spots.len() > 20, "{}", row.spots.len());
        let s = t.elapsed().as_secs_f32();
        assert!(s < 6.0, "{s}");
        let w = crate::fit::tests::worst(a.page());
        assert!(w.0 > 0.8, "{w:?}");

        let mut a = app();
        a.follow = true;
        a.choose_stamp(List::Drawn("Animals"), "Dog");
        let (id, edge, b) = {
            let k = &a.page().panels[3];
            (k.id, k.poly.clone(), k.bbox())
        };
        a.one_stamp(id, &edge, locate(&edge, [b.center()[0], b.y1]).0, false);
        let orig = a.page().panels.clone();
        let place = crate::model::Rect::new(b.x0, b.y0, b.x1 - b.w() / 2.0, b.y1);
        a.refit(
            &orig,
            &[(id, fit::Edit::Home(crate::curve::plain(&place.poly())))],
            false,
        );
        let k = a.page().panel(id).unwrap();
        let (was, now) = (
            orig[3].objects().next().unwrap(),
            k.objects().next().unwrap(),
        );
        assert!(
            (now.size[0] - was.size[0] / 2.0).abs() < 0.1
                && (now.size[1] - was.size[1]).abs() < 0.1
        );
        assert!((now.pos[0] - b.x0 - (was.pos[0] - b.x0) / 2.0).abs() < 0.1);
    }

    #[test]
    fn a_plain_bar_becomes_a_stamp_and_deep_stamps_keep_apart() {
        let c = Cut::drawn("Dog").unwrap();
        let p = c.on_paper([250, 240, 230]).unwrap();
        let img = crate::render::preview(&p.data, 300.0).unwrap().to_rgba8();
        let part =
            img.pixels().filter(|p| p.0 == [250, 240, 230, 255]).count() * 100 / img.pixels().len();
        assert!((20..70).contains(&part), "{part}");
        let bar = image::RgbaImage::from_pixel(200, 50, image::Rgba([200, 30, 30, 255]));
        let mut png = std::io::Cursor::new(vec![]);
        bar.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let a = crate::render::Store::default()
            .import("Bar", png.into_inner(), "", "", "")
            .unwrap();
        let cut = Cut::picture(a).unwrap();
        assert!((geom::area(&cut.rings[0]).abs() - 0.25).abs() < 0.01);
        assert!(cut.on_paper([1, 2, 3]).is_some());
        let v = crate::model::Rect::new(0.0, 0.0, 120.0, 90.0).poly();
        let tall = c.tall() * 25.0;
        let all: Vec<crate::model::Rect> = places(&v, 25.0, tall)
            .into_iter()
            .map(|(s, w)| geom::bbox(&c.lay(s, Way::plain(w, true))[0]))
            .collect();
        assert!(all.len() >= 6, "{}", all.len());
        for i in 0..all.len() {
            assert!((0..i).all(|j| !all[i].grow(-0.5).intersects(&all[j].grow(-0.5))));
        }
    }

    /// Points of the outline at every drawing, measured in the frame of the drawing.
    fn marks_of(p: &crate::model::Page) -> Vec<(u64, u64, Vec<P>)> {
        p.panels
            .iter()
            .flat_map(|k| {
                let v = k.whole();
                k.objects()
                    .filter(|o| o.edge)
                    .map(move |o| {
                        let b = geom::bbox(&o.corners()).grow(-0.8);
                        let at = v
                            .iter()
                            .filter(|q| q[0] > b.x0 && q[0] < b.x1 && q[1] > b.y0 && q[1] < b.y1)
                            .map(|q| o.to_local(*q))
                            .map(|q| [q[0] / o.size[0], q[1] / o.size[1]])
                            .collect();
                        let at: Vec<P> = at;
                        assert!(at.len() > 5, "{} {} {:?} {}", o.name, at.len(), b, v.len());
                        (k.id, o.id, at)
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The longest way from a drawing to the outline it belongs to.
    fn loose(p: &crate::model::Page, marks: &[(u64, u64, Vec<P>)]) -> f32 {
        let mut worst = 0.0f32;
        for (k, o, at) in marks {
            let (Some(k), Some(o)) = (p.panel(*k), p.object(*o)) else {
                continue;
            };
            assert!(at.len() > 5);
            let v = k.whole();
            for q in at {
                worst = worst.max(geom::dist_to_poly(
                    &v,
                    o.to_page([q[0] * o.size[0], q[1] * o.size[1]]),
                ));
            }
        }
        worst
    }

    #[test]
    fn drawings_never_come_off_the_edge() {
        let make = |over: bool| {
            let mut a = app();
            a.follow = !over;
            let ids: Vec<u64> = a.page().panels.iter().map(|k| k.id).collect();
            // The first panel sticks out into the second, the second into the first, and two more beside.
            for (i, name, side, inward) in [
                (0, "Dog", 1, false),
                (1, "Cat", 3, false),
                (0, "Cat", 2, true),
                (3, "Rabbit", 1, false),
                (2, "Fox", 2, false),
                (3, "Dog", 0, true),
            ] {
                a.choose_stamp(List::Drawn("Animals"), name);
                (a.stamp_way.size, a.stamp_way.inward, a.stamp_drawn) = (14.0, inward, true);
                let k = a.page().panel(ids[i]).unwrap();
                let b = geom::bbox(&crate::curve::flat(&k.home()).0);
                let t = if i == 0 { 0.25 } else { 0.7 };
                let at = [
                    [b.x0 + b.w() * t, b.y0],
                    [b.x1, b.y0 + b.h() * t],
                    [b.x0 + b.w() * t, b.y1],
                    [b.x0, b.y0 + b.h() * t],
                ][side];
                let edge = k.poly.clone();
                a.one_stamp(ids[i], &edge, locate(&edge, at).0, false);
            }
            assert_eq!(a.page().all_objects().filter(|o| o.edge).count(), 6);
            (a, ids)
        };
        for over in [false, true] {
            let (a, ids) = make(over);
            let (start, marks) = (a.page().clone(), marks_of(a.page()));
            assert!(loose(&start, &marks) < 0.05);
            if !over {
                assert!(
                    crate::fit::tests::worst(&start).0 > 0.8,
                    "{:?}",
                    crate::fit::tests::worst(&start)
                );
            }
            type Act = Box<dyn Fn(&mut App)>;
            let mut acts: Vec<(String, Act)> = vec![];
            for (x, y) in [(9.0, 6.0), (4.0, 14.0), (0.0, 6.0), (1.0, 1.0)] {
                acts.push((
                    format!("gutters {x} {y}"),
                    Box::new(move |a| geom::set_gutters(a.page_mut(), x, y)),
                ));
            }
            for id in ids.clone() {
                for (d, name) in geom::SIDES {
                    acts.push((
                        format!("bleed {name} {id}"),
                        Box::new(move |a| assert!(geom::extend_to_bleed(a.page_mut(), id, d))),
                    ));
                }
                acts.push((
                    format!("give place {id}"),
                    Box::new(move |a| a.give_place(id)),
                ));
                acts.push((
                    format!("panel beside {id}"),
                    Box::new(move |a| a.insert_panel(id, true)),
                ));
                for corner in 0..4 {
                    acts.push((
                        format!("corner {corner} of {id}"),
                        Box::new(move |a| {
                            let orig = a.page().panels.clone();
                            a.scale_panel(&orig, id, corner, [7.0, -5.0]);
                        }),
                    ));
                }
            }
            for (w, h, bleed, margin) in [
                (297.0, 210.0, 3.0, 10.0),
                (148.0, 210.0, 3.0, 10.0),
                (150.0, 297.0, 3.0, 10.0),
                (210.0, 297.0, 0.0, 10.0),
                (210.0, 297.0, 5.0, 25.0),
                (200.0, 200.0, 3.0, 5.0),
            ] {
                acts.push((
                    format!("page {w} {h} {bleed} {margin}"),
                    Box::new(move |a| {
                        super::super::inspector::reshape(a.page_mut(), w, h, bleed, margin)
                    }),
                ));
            }
            for follow in [true, false] {
                for (name, f) in &acts {
                    let mut a = app();
                    a.project.pages[0] = start.clone();
                    a.follow = follow;
                    f(&mut a);
                    let far = loose(a.page(), &marks);
                    assert!(far < 0.35, "{name}, over {over}, follow {follow}: {far}");
                    if !over && follow && !name.contains("bleed") {
                        let w = crate::fit::tests::worst(a.page());
                        assert!(w.0 > -0.1, "{name}: {w:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn round_panels_only_make_room() {
        for inward in [false, true] {
            let mut a = app();
            let ring = |x: f32| {
                Panel::new(geom::shape(
                    "Circle",
                    crate::model::Rect::new(x, 50.0, x + 40.0, 90.0),
                ))
            };
            a.page_mut().panels = vec![ring(10.0), ring(53.0), ring(96.0)];
            let was = a.page().panels.clone();
            a.stamp_way = Way::plain(14.0, inward);
            let i = usize::from(inward);
            let edge = was[i].poly.clone();
            a.one_stamp(
                was[i].id,
                &edge,
                locate(&edge, [was[i].bbox().x1, 70.0]).0,
                false,
            );
            for (k, w) in a
                .page()
                .panels
                .iter()
                .zip(&was)
                .filter(|(k, _)| k.id != was[i].id)
            {
                let out = k
                    .poly
                    .iter()
                    .map(|p| {
                        if geom::contains(&w.poly, *p) {
                            0.0
                        } else {
                            geom::dist_to_poly(&w.poly, *p)
                        }
                    })
                    .fold(0.0, f32::max);
                assert!(out < 0.3, "{inward} {out}");
            }
        }
    }
}
