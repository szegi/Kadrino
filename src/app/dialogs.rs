//! Top and bottom bars and the windows: export, phone, check, help.
use super::widgets::Glyph;
use super::*;
use crate::export;
use egui::{Align2, FontId, RichText, Sense, Ui, pos2, vec2};

/// Phone name, screen width and height in mm.
const PHONES: [(&str, f32, f32); 3] = [
    ("6.1-inch phone", 65.0, 141.0),
    ("Small 5.4-inch phone", 58.0, 125.0),
    ("Large 6.7-inch phone", 71.0, 154.0),
];

impl App {
    pub fn top_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("top").exact_size(44.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let frame = ui.visuals().widgets.inactive;
                // Menus have no background until the pointer comes.
                let bare = &mut ui.visuals_mut().widgets.inactive;
                (bare.weak_bg_fill, bare.bg_stroke) = (Color32::TRANSPARENT, egui::Stroke::NONE);
                ui.menu_button(tr("File"), |ui| {
                    if ui.add(super::widgets::item(tr("New project   Ctrl+N"))).clicked() {
                        // The current comic stays until a new start is chosen.
                        self.start = true;
                    }
                    if ui.add(super::widgets::item(tr("Open…   Ctrl+O"))).clicked() {
                        self.leave(AfterSave::Open);
                    }
                    if ui.button(tr("Open the sample comic")).clicked() {
                        self.leave(AfterSave::Start(2));
                    }
                    ui.separator();
                    if ui.add(super::widgets::item(tr("Save   Ctrl+S"))).clicked() {
                        self.save(false);
                    }
                    if ui.button(tr("Save as…")).clicked() {
                        self.save(true);
                    }
                    ui.separator();
                    if ui.button(tr("Import images or fonts…")).clicked() {
                        self.pick_files();
                    }
                    if ui.add(super::widgets::item(tr("Export…   Ctrl+E"))).clicked() {
                        self.open_export();
                    }
                    if ui.add_enabled(self.export.last.is_some(), super::widgets::item(tr("Export again   Ctrl+Shift+E"))).on_hover_text(tr("The same settings and the same place")).clicked() {
                        self.run_export(ui.ctx(), true);
                    }
                    if ui.add(super::widgets::item(tr("Copy the page as a picture   Ctrl+Shift+C"))).on_hover_text(tr("To paste into a chat or a post")).clicked() {
                        self.copy_page(ui.ctx());
                    }
                    if ui.button(tr("Check before publishing")).clicked() {
                        self.issues = Some(export::check(&self.project, &self.store));
                    }
                    if ui.button(tr("Save the licence list…")).clicked() {
                        self.save_licenses();
                    }
                    ui.separator();
                    if ui.button(tr("Quit")).clicked() {
                        self.leave(AfterSave::Quit);
                    }
                });
                ui.menu_button(tr("Page"), |ui| {
                    if ui.button(tr("Page settings")).clicked() {
                        self.show_page();
                    }
                    ui.separator();
                    if ui.button(tr("Add page")).clicked() {
                        self.add_page();
                    }
                    if ui.button(tr("Add page without panels")).on_hover_text(tr("An empty page for a cover or one big picture")).clicked() {
                        self.add_bare_page();
                    }
                    if ui.button(tr("Add spread")).on_hover_text(tr("One wide canvas for two facing pages")).clicked() {
                        self.add_spread();
                    }
                    if ui.button(tr("Add Webtoon strip")).clicked() {
                        self.add_strip();
                    }
                    if ui.button(tr("Duplicate page")).clicked() {
                        self.duplicate_page();
                    }
                    if ui.button(tr("Duplicate as worksheet")).on_hover_text(tr("The same pictures with empty balloons to fill in by pen")).clicked() {
                        self.worksheet();
                    }
                    if ui.button(tr("Move earlier")).clicked() {
                        self.shift_page(false);
                    }
                    if ui.button(tr("Move later")).clicked() {
                        self.shift_page(true);
                    }
                    ui.separator();
                    if ui.add_enabled(self.project.pages.len() > 1, egui::Button::new(tr("Delete page"))).clicked() {
                        self.delete_page();
                    }
                });
                ui.menu_button(tr("View"), |ui| {
                    ui.label(tr("Size of text and buttons"));
                    ui.horizontal(|ui| {
                        let z = ui.ctx().zoom_factor();
                        for (name, k) in [(tr("Smaller"), -0.1), (tr("Larger"), 0.1)] {
                            if ui.button(name).clicked() {
                                ui.ctx().set_zoom_factor(((z + k) * 10.0).round() / 10.0);
                            }
                        }
                        ui.label(format!("{:.0}%", z * 100.0));
                    });
                    ui.separator();
                    let mut l = i18n::now();
                    if super::widgets::switch(ui, &Lang::ALL.map(|(l, _, name)| (l, name)), &mut l) {
                        self.set_language(l);
                    }
                    let mut l = self.look;
                    if super::widgets::switch(ui, &Look::ALL.map(|(l, name, _)| (l, name)), &mut l) {
                        self.set_look(ui.ctx(), l);
                    }
                    ui.separator();
                    let mut edges = self.edges;
                    if super::widgets::tick(ui, &mut edges, tr("Clear outlines")).on_hover_text(tr("A frame around every button and field")).changed() {
                        self.set_edges(ui.ctx(), edges);
                    }
                    super::widgets::tick(ui, &mut self.guides, tr("Guides"));
                    super::widgets::tick(ui, &mut self.snap, tr("Snapping (Alt turns it off for a moment)"));
                    if super::widgets::tick(ui, &mut self.grey, format!("{}   G", tr("Shades of grey"))).on_hover_text(tr("Shows how the page will look without colour. The colours stay in the project")).changed() {
                        self.drawn = None;
                    }
                    if ui.add(super::widgets::item(tr("Whole page   F"))).clicked() {
                        self.view.fit = true;
                    }
                });
                if ui.button(tr("Find…")).on_hover_text(tr("Ctrl + K. One field that finds every command")).clicked() {
                    self.palette = Some(Default::default());
                }
                if ui.button(tr("Help")).clicked() {
                    self.show_help = !self.show_help;
                }
                ui.separator();
                let can = !self.undo.is_empty() || self.project != self.committed;
                if ui.add_enabled_ui(can, |ui| super::widgets::glyph_button(ui, Glyph::Undo, &format!("{}   Ctrl+Z", tr("Undo")))).inner.clicked() {
                    self.step_history(true);
                }
                if ui.add_enabled_ui(!self.redo.is_empty(), |ui| super::widgets::glyph_button(ui, Glyph::Redo, &format!("{}   Ctrl+Y", tr("Redo")))).inner.clicked() {
                    self.step_history(false);
                }
                ui.separator();
                ui.add(egui::TextEdit::singleline(&mut self.project.name).desired_width(180.0).background_color(Color32::TRANSPARENT)).on_hover_text(tr("Project name"));
                // In a small window the buttons on the right matter more.
                let room = ui.available_width() > 360.0;
                ui.label(RichText::new(if !room { "" } else if self.path.is_none() { tr("Not saved to a file yet") } else if self.dirty { tr("Unsaved changes") } else { tr("Saved.") }).size(12.0).color(theme::muted()));
                ui.visuals_mut().widgets.inactive = frame;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = egui::Button::new(RichText::new(tr("Export")).color(theme::on_accent()).strong()).fill(theme::accent());
                    if ui.add(b).clicked() {
                        self.open_export();
                    }
                    if super::widgets::chip(ui, self.phone.open, tr("Phone preview")).clicked() {
                        self.phone.open = !self.phone.open;
                    }
                });
            });
        });
    }

    pub fn bottom_bar(&mut self, ui: &mut Ui) {
        egui::Panel::bottom("bottom")
            .exact_size(36.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let n = self.project.pages.len();
                    if ui
                        .add_enabled(self.page > 0, egui::Button::new("‹"))
                        .on_hover_text(tr("Previous page"))
                        .clicked()
                    {
                        self.go_to(self.page - 1);
                    }
                    let mut to = self.page;
                    theme::combo("pages")
                        .width(74.0)
                        .selected_text(format!("{}/{n}", self.page + 1))
                        .show_ui(ui, |ui| {
                            for (i, p) in self.project.pages.iter().enumerate() {
                                ui.selectable_value(&mut to, i, format!("{}. {}", i + 1, p.name));
                            }
                        });
                    if to != self.page {
                        self.go_to(to);
                    }
                    if ui
                        .add_enabled(self.page + 1 < n, egui::Button::new("›"))
                        .on_hover_text(tr("Next page"))
                        .clicked()
                    {
                        self.go_to(self.page + 1);
                    }
                    if ui.button(tr("+ Page")).clicked() {
                        self.add_page();
                    }
                    if n > 1
                        && super::widgets::chip(ui, self.strip.open, tr("Thumbnails")).clicked()
                    {
                        self.strip.open = !self.strip.open;
                        self.view.fit = true;
                    }
                    if super::widgets::chip(ui, self.roomy, tr("Hide panels"))
                        .on_hover_text(tr(
                            "Key P. More room for the page; click a tab to bring the panels back",
                        ))
                        .clicked()
                    {
                        self.roomy = !self.roomy;
                        self.view.fit = true;
                    }
                    ui.separator();
                    if self.grey
                        && super::widgets::chip(ui, true, tr("Shades of grey"))
                            .on_hover_text(tr("Key G"))
                            .clicked()
                    {
                        self.grey = false;
                        self.drawn = None;
                    }
                    if self.tab == Tab::Draw {
                        let what = if self.brush.tool == Tool::Eraser {
                            tr("Eraser").to_string()
                        } else if self.brush.tool == Tool::Bucket {
                            tr("Bucket").to_string()
                        } else if self.brush.tool == Tool::Points {
                            tr("Points").to_string()
                        } else if let Some((row, _)) = self.thing() {
                            tr(row.name()).to_string()
                        } else {
                            tf(
                                "Drawing: {} mm",
                                &[&super::widgets::number(self.brush.width as f64, 0..=1)],
                            )
                        };
                        if super::widgets::chip(ui, true, what)
                            .on_hover_text(tr("Esc ends drawing"))
                            .clicked()
                        {
                            self.tab = self.back_tab;
                        }
                    }
                    let (s, left, bad) = &self.status;
                    if *left > 0.0 {
                        let t = RichText::new(s).color(if *bad {
                            theme::accent()
                        } else {
                            theme::ink()
                        });
                        if let Some(p) = self
                            .export
                            .saved
                            .clone()
                            .filter(|_| !*bad && s.starts_with(tr("Saved")))
                            && ui.button(tr("Show in folder")).clicked()
                        {
                            reveal(&p);
                        }
                        // A long message leaves room for the zoom buttons.
                        let w = (ui.available_width() - 220.0).max(60.0);
                        let whole = egui::WidgetText::from(t.clone()).into_galley(
                            ui,
                            Some(egui::TextWrapMode::Extend),
                            f32::INFINITY,
                            egui::TextStyle::Body,
                        );
                        let r = ui
                            .allocate_ui(vec2(w, 24.0), |ui| ui.add(egui::Label::new(t).truncate()))
                            .inner
                            .on_hover_text(s);
                        // What went wrong has to be readable as a whole.
                        if *bad && whole.size().x > w {
                            egui::Area::new(egui::Id::unique("whole-message"))
                                .order(egui::Order::Tooltip)
                                .interactable(false)
                                .pivot(egui::Align2::LEFT_BOTTOM)
                                .fixed_pos(r.rect.left_top() - vec2(0.0, 8.0))
                                .show(ui.ctx(), |ui| {
                                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                                        ui.set_width(460.0);
                                        ui.label(s);
                                    });
                                });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Fit")).on_hover_text(tr("Key F")).clicked() {
                            self.view.fit = true;
                        }
                        if ui.button("+").clicked() {
                            self.zoom_by(1.25);
                        }
                        // 100% means the page size at 96 points per inch.
                        ui.label(format!("{:.0}%", self.view.zoom * 25.4 / 96.0 * 100.0));
                        if ui.button("-").clicked() {
                            self.zoom_by(0.8);
                        }
                    });
                });
            });
    }

    /// Opens the settings of the page in the right panel.
    pub fn show_page(&mut self) {
        self.select_object(None);
        self.panels.clear();
        self.roomy = false;
        self.keep_page_panel(true);
    }

    pub fn set_language(&mut self, l: Lang) {
        i18n::set(l);
        // The pictures of ready pages and sound effects have words on them.
        self.thumbs.clear();
        if let Err(e) = storage::write_lang(l) {
            self.fail(format!("{e:#}"));
        }
    }

    pub fn open_export(&mut self) {
        // A strip is usually saved as Webtoon files, a page in other ways.
        let web = self.page().kind == PageKind::Webtoon;
        self.export.go = false;
        self.export.done = None;
        self.export.look = self.page;
        if web != (self.export.format == 2) {
            self.export.format = if web { 2 } else { 3 };
        }
        self.export.notes = export::check(&self.project, &self.store)
            .iter()
            .filter(|i| !i.minor)
            .count();
        self.refresh_pattern();
        self.export.open = true;
    }

    /// Choosing how to start: an empty page, a ready pattern, a sample or a file.
    fn start_window(&mut self, ctx: &Context) {
        if !self.start || self.recovery.is_some() || self.ask_save.is_some() {
            return;
        }
        use crate::starters::{STARTERS, Sort};
        let mut pick = None;
        let (mut open, mut gone) = (None, None);
        let id = egui::Id::unique("start");
        let modal = egui::Modal::new(id).show(ctx, |ui| {
            ui.set_width(816.0);
            ui.horizontal(|ui| {
                super::widgets::heading(ui, "How shall we start?");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::widgets::glyph_button(ui, Glyph::Close, tr("Close")).clicked() {
                        pick = Some(99);
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (i, n) in [
                    tr("Empty A4 page"),
                    tr("Empty Webtoon strip"),
                    tr("Sample comic"),
                    tr("Open a file…"),
                ]
                .into_iter()
                .enumerate()
                {
                    if ui.button(n).clicked() {
                        pick = Some(i);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Empty post:"));
                for (i, n) in ["1080×1080", "1080×1350", "1080×1920"]
                    .into_iter()
                    .enumerate()
                {
                    if ui.button(n).clicked() {
                        pick = Some(4 + i);
                    }
                }
            });
            let recent = self
                .recent
                .get_or_insert_with(|| {
                    storage::read_recent()
                        .into_iter()
                        .filter(|p| p.is_file())
                        .take(5)
                        .collect()
                })
                .clone();
            if !recent.is_empty() {
                super::widgets::section(ui, "Recent projects");
                ui.horizontal(|ui| {
                    for f in &recent {
                        let t = self.recent_thumb(ui.ctx(), f);
                        let name = f
                            .file_stem()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                        let r =
                            super::widgets::card(ui, vec2(150.0, 150.0), t.as_ref(), &name, false)
                                .on_hover_text(f.display().to_string())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if r.clicked() {
                            open = Some(f.clone());
                        }
                        r.context_menu(|ui| {
                            if ui
                                .button(tr("Take off this list"))
                                .on_hover_text(tr("The file stays where it is"))
                                .clicked()
                            {
                                gone = Some(f.clone());
                                ui.close();
                            }
                        });
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(tr("Or take a ready page:"));
                super::widgets::switch(
                    ui,
                    &[(Sort::Comic, "Comics"), (Sort::Meme, "Memes and posts")],
                    &mut self.ready,
                );
            });
            let tall = (ctx.content_rect().height()
                - if recent.is_empty() { 260.0 } else { 460.0 })
            .clamp(160.0, 620.0);
            egui::ScrollArea::vertical()
                .min_scrolled_height(tall)
                .max_height(tall)
                .show(ui, |ui| {
                    egui::Grid::new("starters")
                        .spacing(vec2(10.0, 10.0))
                        .show(ui, |ui| {
                            let sort = self.ready;
                            for (n, (i, s)) in STARTERS
                                .iter()
                                .enumerate()
                                .filter(|(_, s)| s.sort() == sort)
                                .enumerate()
                            {
                                let t =
                                    self.page_thumb(ui.ctx(), &format!("starter{i}"), |store| {
                                        s.project(store).pages.remove(0)
                                    });
                                if super::widgets::card(
                                    ui,
                                    vec2(190.0, 200.0),
                                    t.as_ref(),
                                    s.name,
                                    false,
                                )
                                .on_hover_text(tr(s.about))
                                .clicked()
                                {
                                    pick = Some(10 + i);
                                }
                                if n % 4 == 3 {
                                    ui.end_row();
                                }
                            }
                        })
                });
        });
        if let Some(f) = gone {
            let _ = storage::forget_recent(&f);
            self.recent = None;
        }
        if let Some(f) = open {
            self.start = false;
            return self.leave(AfterSave::OpenPath(f));
        }
        if modal.should_close() {
            pick = pick.or(Some(99));
        }
        let Some(n) = pick else { return };
        self.start = false;
        match n {
            // Closing the window changes nothing.
            99 => {}
            3 => self.leave(AfterSave::Open),
            n => self.leave(AfterSave::Start(n)),
        }
    }

    pub(super) fn begin_with(&mut self, n: usize) {
        let p = match n {
            0 => Project::new(tr("My comic")),
            1 => {
                let mut p = Project::new(tr("My webtoon"));
                p.pages = vec![Page::webtoon(tr("Episode 1"), 300.0)];
                p
            }
            2 => crate::demo::project(&self.store),
            4..=6 => {
                let mut p = Project::new(tr("My post"));
                p.pages = vec![crate::starters::blank_post([91.44, 114.3, 162.56][n - 4])];
                p
            }
            n => crate::starters::STARTERS[n - 10].project(&self.store),
        };
        self.drop_autosave();
        self.reset(p, None);
        if n >= 10 && crate::starters::STARTERS[n - 10].name.starts_with("Meme") {
            // A meme starts with its words.
            self.open_tab(super::Tab::Text);
            let first = self
                .page()
                .all_objects()
                .find(|o| matches!(&o.kind, Kind::Text(t) if t.fit.is_some()))
                .map(|o| o.id);
            self.select_object(first);
        }
    }

    /// A copy of the page in which the balloons wait for words.
    pub(super) fn worksheet(&mut self) {
        self.duplicate_page();
        let p = self.page_mut();
        p.name = p.name.replace(tr("(copy)"), tr("(worksheet)"));
        for o in p.all_objects_mut() {
            if let Kind::Bubble(b) = &mut o.kind {
                b.text.text.clear();
                b.auto_size = false;
            }
        }
        if p.kind == PageKind::Print && !p.spread && p.h > 120.0 {
            // The panels move down and leave room for a name at the top.
            let (s, room) = (p.safe(), 11.0);
            let to = |y: f32| s.y1 - (s.y1 - y) * (s.h() - room) / s.h();
            for k in &mut p.panels {
                let a = k.bbox();
                k.poly.iter_mut().for_each(|v| v[1] = to(v[1]));
                let b = k.bbox();
                k.objects_mut().for_each(|o| crate::convert::remap(o, a, b));
            }
            p.objects.iter_mut().for_each(|o| o.pos[1] = to(o.pos[1]));
            let mut t = crate::model::TextObj::plain(tr(
                "Name: ______________________________   Class: ________",
            ));
            t.text = crate::model::TextStyle {
                caps: false,
                align: crate::model::Align::Left,
                font: "Comic Neue".into(),
                size_pt: (s.w() * 0.062).clamp(6.0, 12.0),
                ..t.text
            };
            p.insert(
                None,
                L_TEXT,
                Object::new(
                    "Student’s name",
                    [s.center()[0], s.y0 + 4.0],
                    [s.w(), 7.0],
                    Kind::Text(t),
                ),
            );
        }
        self.say("The worksheet is ready. The balloons are empty, the pictures stay");
    }

    pub(super) fn add_page(&mut self) {
        self.leave_pattern();
        let cur = self.page().clone();
        let n = self.project.pages.len() + 1;
        let w = if cur.spread { cur.w / 2.0 } else { cur.w };
        let mut p = if cur.kind == PageKind::Print {
            Page::print(&tf("Page {n}", &[&n]), w, cur.h)
        } else {
            Page::print(&tf("Page {n}", &[&n]), 210.0, 297.0)
        };
        if cur.kind == PageKind::Print {
            (p.bleed, p.margin, p.gutter_x, p.gutter_y, p.bg) =
                (cur.bleed, cur.margin, cur.gutter_x, cur.gutter_y, cur.bg);
            p.panels = vec![Panel::new(p.safe().poly())];
        }
        self.project.pages.insert(self.page + 1, p);
        self.go_to(self.page + 1);
    }

    pub(super) fn add_spread(&mut self) {
        self.leave_pattern();
        let like = Some(self.page())
            .filter(|p| p.kind == PageKind::Print)
            .cloned()
            .unwrap_or_else(|| Page::print("", 210.0, 297.0));
        self.project
            .pages
            .insert(self.page + 1, crate::spread::blank(&like, tr("Spread")));
        self.go_to(self.page + 1);
        self.view.fit = true;
        // Two-page layouts are visible right away.
        (self.mood, self.how_many) = (Some("Spread"), 0);
        self.warn_spread();
    }

    fn warn_spread(&mut self) {
        if crate::spread::misplaced(&self.project.pages, self.page) {
            self.say("In a booklet a spread should start on page 2, 4, 6… Add one page before it");
        }
    }

    pub fn join_next(&mut self) {
        self.leave_pattern();
        let i = self.page;
        let new = crate::spread::join(
            &self.project.pages[i],
            &self.project.pages[i + 1],
            self.project.rtl,
        );
        self.project.pages.splice(i..i + 2, [new]);
        self.go_to(i);
        self.view.fit = true;
        self.warn_spread();
    }

    pub fn split_spread(&mut self) {
        self.leave_pattern();
        let i = self.page;
        let new = crate::spread::split(&self.project.pages[i], self.project.rtl);
        self.project.pages.splice(i..i + 1, new);
        self.go_to(i);
        self.view.fit = true;
    }

    pub(super) fn duplicate_page(&mut self) {
        self.leave_pattern();
        let mut p = self.page().clone();
        p.id = new_id();
        p.name = tf("{} (copy)", &[&p.name.trim_end_matches(tr(" (copy)"))]);
        for k in &mut p.panels {
            aim::renew(k);
        }
        p.objects.iter_mut().for_each(|o| o.id = new_id());
        self.project.pages.insert(self.page + 1, p);
        self.go_to(self.page + 1);
    }

    /// Licences of the program itself, its fonts and libraries.
    fn save_own_licences(&mut self) {
        const TEXTS: [&str; 13] = [
            include_str!("../../NOTICE"),
            include_str!("../../LICENSE-ARTWORK.md"),
            include_str!("../../LICENSE"),
            include_str!("../../assets/ui/Inter-OFL.txt"),
            include_str!("../../assets/licenses/NotoEmoji-OFL.txt"),
            include_str!("../../assets/fonts/Anton-OFL.txt"),
            include_str!("../../assets/fonts/Bangers-OFL.txt"),
            include_str!("../../assets/fonts/ComicNeue-OFL.txt"),
            include_str!("../../assets/fonts/Kalam-OFL.txt"),
            include_str!("../../assets/fonts/PatrickHand-OFL.txt"),
            include_str!("../../assets/fonts/SigmarOne-OFL.txt"),
            include_str!("../../assets/fonts/TitanOne-OFL.txt"),
            include_str!("../../THIRD-PARTY.md"),
        ];
        let Some(p) = ask(|| {
            rfd::FileDialog::new()
                .set_file_name("Kadrino-licences.txt")
                .save_file()
        }) else {
            return;
        };
        match std::fs::write(
            &p,
            TEXTS.join("\n\n----------------------------------------\n\n"),
        ) {
            Ok(()) => self.say(tf("Saved {}", &[&p.display()])),
            Err(e) => self.fail(format!("{e}")),
        }
    }

    pub(super) fn save_licenses(&mut self) {
        if let Some(p) = ask(|| {
            rfd::FileDialog::new()
                .set_file_name(tr("licences.txt"))
                .save_file()
        }) {
            match std::fs::write(&p, export::license_report(&self.project, &self.store)) {
                Ok(()) => self.say(tf("Saved {}", &[&p.display()])),
                Err(e) => self.fail(format!("{e}")),
            }
        }
    }

    pub fn dialogs(&mut self, ctx: &Context) {
        self.start_window(ctx);
        self.export_window(ctx);
        self.palette_window(ctx);
        self.webtoon_window(ctx);
        self.phone_window(ctx);
        self.issues_window(ctx);
        self.help_window(ctx);
        self.look_window(ctx);
        self.card_window(ctx);
        if let Some(p) = self.recovery.clone() {
            egui::Modal::new(egui::Id::unique("recovery")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading(tr("Recover your last work?"));
                ui.label(tr("The program closed before your changes were saved. There is an automatic copy of them."));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(super::widgets::main_button("Recover")).clicked() {
                        self.recovery = None;
                        let open = self.waiting.take();
                        match storage::load(&p, &self.store) {
                            Ok(q) => {
                                self.reset(q, None);
                                self.dirty = true;
                                self.say("Project recovered. Save it under a name of your own");
                            }
                            Err(e) => {
                                // The next copy would replace it, and it may still be mended.
                                let kept = storage::keep_bad_copy(&p);
                                if let Some(p) = open {
                                    self.open_path(p);
                                }
                                self.fail(match kept {
                                    Some(q) => tf(
                                        "The copy cannot be read: {}. It stays here: {}",
                                        &[&format!("{e:#}"), &q.display()],
                                    ),
                                    None => tf("The copy cannot be read: {e:#}", &[&format!("{:#}", e)]),
                                });
                            }
                        }
                    }
                    if ui.button(tr("Delete the copy")).clicked() {
                        self.recovery = None;
                        self.drop_autosave();
                        if let Some(p) = self.waiting.take() {
                            self.open_path(p);
                        }
                    }
                });
            });
        }
        if self.ask_over {
            egui::Modal::new(egui::Id::unique("ask-over")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading(tr("The file has changed on the disk"));
                ui.label(tr("Another window or program has changed this project since you opened it. Saving here replaces that version."));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let other = ui.add(super::widgets::main_button("Save as…")).clicked();
                    let over = ui.button(tr("Replace it")).clicked();
                    if over {
                        self.seen = self.path.as_deref().and_then(storage::stamp);
                    }
                    if other || over || ui.button(tr("Cancel")).clicked() {
                        self.ask_over = false;
                    }
                    if (other || over)
                        && self.save(other)
                        && let Some(t) = self.ask_save.take()
                    {
                        self.finish_leave(t);
                    }
                });
            });
        } else if self.ask_save.is_some() {
            let m = egui::Modal::new(egui::Id::unique("ask-save")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading(tr("Save changes?"));
                ui.label(tf(
                    "The project “{}” has unsaved changes.",
                    &[&self.project.name],
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(super::widgets::main_button("Save")).clicked()
                        && self.save(false)
                        && let Some(t) = self.ask_save.take()
                    {
                        self.finish_leave(t);
                    }
                    if ui.button(tr("Don’t save")).clicked()
                        && let Some(t) = self.ask_save.take()
                    {
                        self.finish_leave(t);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.ask_save = None;
                    }
                });
            });
            if m.should_close() {
                self.ask_save = None;
            }
        }
    }

    fn export_window(&mut self, ctx: &Context) {
        if let Some(r) = self.export.job.as_ref().and_then(|j| j.try_recv().ok()) {
            self.export.job = None;
            match r {
                Ok((s, p)) => {
                    self.export.saved = Some(p);
                    let left = std::mem::take(&mut self.export.left);
                    if self.export.open {
                        self.export.done = Some(format!("{s}{left}"));
                    }
                    self.say(s + &left);
                    // A confirmation with a button stays longer than an ordinary message.
                    self.status.1 = 30.0;
                }
                Err(_)
                    if self
                        .export
                        .track
                        .stop
                        .load(std::sync::atomic::Ordering::Relaxed) =>
                {
                    self.say("Export stopped")
                }
                Err(e) => self.fail(tf("Export failed: {e}", &[&e])),
            }
        }
        let mut open = self.export.open;
        let mut go = false;
        let mut look = false;
        let mut copy = false;
        let mut problem = None;
        if !open {
            return;
        }
        let picture = self.export_picture(ctx);
        let mut shut = false;
        let modal = egui::Modal::new(egui::Id::unique("export")).show(ctx, |ui| {
            ui.set_width(720.0);
            ui.horizontal(|ui| {
                super::widgets::heading(ui, "Export");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    shut = super::widgets::glyph_button(ui, Glyph::Close, tr("Close")).clicked();
                });
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(290.0);
                self.export_look(ui, picture.as_ref());
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
            ui.set_width(400.0);
            ui.set_min_height(430.0);
            if let Some(s) = self.export.done.clone() {
                ui.add_space(120.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 22.0, theme::accent());
                    let c = r.center();
                    ui.painter().add(egui::Shape::line(vec![c + vec2(-9.0, 0.0), c + vec2(-3.0, 7.0), c + vec2(10.0, -7.0)], egui::Stroke::new(3.5, theme::on_accent())));
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(s).wrap());
                    ui.add_space(8.0);
                    if ui.add(super::widgets::main_button("Show in folder")).clicked()
                        && let Some(p) = &self.export.saved
                    {
                        reveal(p);
                    }
                    if ui.button(tr("Export something else")).clicked() {
                        self.export.done = None;
                    }
                });
                return;
            }
            let wide = self.project.pages.iter().any(|p| p.spread);
            let count = crate::spread::before(&self.project.pages, self.project.pages.len());
            let pixels = {
                let (p, k) = (self.page(), export::share_scale(self.page()));
                format!("{:.0}×{:.0}", p.w * k, p.h * k)
            };
            let first = (self.page().w, self.page().h);
            let e = &mut self.export;
            // Four purposes, each with the kind of file it makes.
            egui::Grid::new("purposes").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                for (n, (i, name, about)) in [(3, tr("To send"), tr("JPG image")), (0, tr("To print"), "PDF"), (1, tr("Pictures"), "PNG"), (2, "Webtoon", tr("files for the site"))].into_iter().enumerate() {
                    if purpose(ui, name, about, e.format == i).clicked() {
                        e.format = i;
                    }
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(8.0);
            match e.format {
                3 => {
                    ui.label(tf("A JPG ready to send or post: {} pixels, no bleed.", &[&pixels]));
                }
                2 => {
                    theme::combo("platform").width(300.0).selected_text(tr(export::PLATFORMS[e.platform].0)).show_ui(ui, |ui| {
                        for (i, p) in export::PLATFORMS.iter().enumerate() {
                            ui.selectable_value(&mut e.platform, i, tr(p.0));
                        }
                    });
                    super::widgets::switch(ui, &[(true, "JPG"), (false, "PNG")], &mut e.jpeg);
                    ui.label(RichText::new(tr("The strip is cut in the gaps between panels. A panel is cut only when it is taller than the limit.")).size(12.0).color(theme::muted()));
                }
                f => {
                    if f == 0 {
                        let mut on = if e.booklet { 1 } else if e.bleed || e.cmyk { 2 } else { 0 };
                        let hints = [tr("The page has exactly the size of the sheet"), tr("Two pages on each A4 sheet, to fold in half and staple"), tr("With bleed for trimming and a choice of colours")];
                        if super::widgets::switch_with(ui, &[(0, "Home printer"), (1, "Booklet to fold"), (2, "Print shop")], &hints, &mut on) {
                            (e.booklet, e.bleed) = (on == 1, on == 2);
                            e.cmyk &= on == 2;
                        }
                        if e.booklet {
                            let blank = count.next_multiple_of(4) - count;
                            let papers = crate::booklet::papers(count);
                            ui.label(tf("A4 sheets: {papers}, comic pages: {count}{}.", &[&papers, &count, &(if blank > 0 { tf(", blank at the end: {blank}", &[&blank]) } else { String::new() })]));
                            for (i, s) in [tr("Print on both sides and flip along the short edge."), tr("Fold all the sheets together in half."), tr("Staple along the fold.")].into_iter().enumerate() {
                                ui.label(RichText::new(format!("{}. {s}", i + 1)).size(12.0).color(theme::muted()));
                            }
                        }
                        if !e.cmyk {
                            super::widgets::tick(ui, &mut e.gray, tr("Shades of grey")).on_hover_text(tr("Saves colour ink and shows how a photocopy will look"));
                        }
                    }
                    let web = self.project.pages.iter().all(|p| (p.w - export::WEB_W).abs() < 0.01 && p.bleed == 0.0);
                    if f == 1 && web {
                        // A post is measured in pixels, not in dots per inch.
                        e.bleed = false;
                        let (w, h) = (1080.0, first.1 / first.0 * 1080.0);
                        let name = |k: f32| format!("{:.0}×{:.0}", w * k, h * k);
                        super::widgets::switch(ui, &[(300.0, &name(1.0)), (600.0, &name(2.0))], &mut e.dpi);
                    } else if f == 1 {
                        super::widgets::switch(ui, &[(150.0, "150 DPI"), (300.0, "300 DPI"), (600.0, "600 DPI"), (1200.0, "1200 DPI")], &mut e.dpi);
                        if super::widgets::switch(ui, &[(export::Ink::Color, "Colour"), (export::Ink::Gray, "Shades of grey"), (export::Ink::Mono, "Black and white")], &mut e.ink) && e.ink == export::Ink::Mono {
                            e.dpi = e.dpi.max(600.0);
                        }
                        if e.ink == export::Ink::Mono {
                            ui.label(RichText::new(tr("No grey edges, for manga with screentones. Colour pictures will turn into blots.")).size(12.0).color(theme::muted()));
                        }
                    }
                    if (f == 1 && !web) || e.bleed || e.cmyk {
                        super::widgets::tick(ui, &mut e.bleed, tr("Include bleed, the margin that gets trimmed")).on_hover_text(tr("Only a print shop needs it"));
                    }
                    if wide && !e.booklet {
                        super::widgets::tick(ui, &mut e.split, tr("Spreads as two pages")).on_hover_text(tr("Print shops want it this way. Untick it for reading on screen"));
                    }
                    if f == 0 && (e.bleed || e.cmyk) {
                        super::widgets::switch(ui, &[(false, "RGB colours"), (true, "CMYK colours")], &mut e.cmyk);
                        if e.cmyk {
                            press_choice(ui, e, &mut problem);
                        }
                        let about = if e.cmyk {
                            tr("Black outlines and letters use black ink only. Bright, saturated colours will print calmer than on screen.")
                        } else {
                            tr("Good for digital printing and reading on screen. Ask the print shop whether it accepts RGB.")
                        };
                        ui.label(RichText::new(about).size(12.0).color(theme::muted()));
                        ui.label(RichText::new(tr("Letters and outlines stay sharp at any zoom. The file carries the trim lines for the print shop (TrimBox, BleedBox).")).size(12.0).color(theme::muted()));
                    }
                }
            }
            if e.format != 0 || !e.booklet {
                super::widgets::switch(ui, &[(true, "All pages"), (false, "Current page only")], &mut e.all);
                // PNG leaves the strips out when there are ordinary pages.
                let prints = self.project.pages.iter().filter(|p| p.kind == PageKind::Print).count();
                let files = if e.format == 1 && prints > 0 { prints } else { self.project.pages.len() };
                if e.all && matches!(e.format, 1 | 3) && files > 1 {
                    ui.label(RichText::new(tf("One file for each page: {}", &[&files])).size(12.0).color(theme::muted()));
                }
            }
            ui.add_space(8.0);
            if e.job.is_some() {
                use std::sync::atomic::Ordering::Relaxed;
                let (done, total) = (e.track.done.load(Relaxed), e.track.total.load(Relaxed).max(1));
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if total > 1 { tf("Saving {} of {total}…", &[&done.clamp(1, total), &total]) } else { tr("Saving…").into() });
                    let stop = e.track.stop.load(Relaxed);
                    if ui.add_enabled(!stop, egui::Button::new(if stop { tr("Stopping…") } else { tr("Stop") })).clicked() {
                        e.track.stop.store(true, Relaxed);
                    }
                });
            } else {
                let ready = !(e.format == 0 && e.cmyk) || e.profiles.as_ref().is_some_and(|p| !p.is_empty());
                if e.notes > 0 {
                    ui.horizontal(|ui| {
                        ui.colored_label(theme::accent_text(), tf("To fix before publishing: {}", &[&e.notes]));
                        look = ui.button(tr("Show")).clicked();
                    });
                }
                ui.horizontal(|ui| {
                    go = ui.add_enabled(ready, super::widgets::main_button("Choose a place and save")).on_hover_text("Enter").clicked() || (ready && std::mem::take(&mut e.go));
                    copy = matches!(e.format, 1 | 3) && ui.button(tr("Copy picture")).on_hover_text("Ctrl+Shift+C").clicked();
                });
            }
            });
            });
        });
        open = !(shut || modal.should_close());
        self.export.open = open;
        if look {
            self.export.open = false;
            self.issues = Some(export::check(&self.project, &self.store));
        }
        if let Some(p) = problem {
            self.fail(p);
        }
        if copy {
            self.export.open = false;
            self.copy_page(ctx);
        }
        if go {
            self.run_export(ctx, false);
        }
        if self.export.job.is_some() {
            ctx.request_repaint_after_secs(0.1);
        }
    }

    /// A small picture of the page that is going to be saved, in the chosen shades.
    fn export_picture(&mut self, ctx: &Context) -> Option<egui::TextureHandle> {
        let e = &self.export;
        let i = if e.all {
            e.look.min(self.project.pages.len() - 1)
        } else {
            self.page
        };
        let ink = match e.format {
            1 => e.ink,
            0 if e.gray && !e.cmyk => export::Ink::Gray,
            _ => export::Ink::Color,
        };
        let page = crate::numbers::shown(&self.project, i);
        if let Some((p, k, t)) = &e.picture
            && *k == ink
            && *p == page
        {
            return Some(t.clone());
        }
        let r = page.trim();
        // A long strip keeps a readable width and scrolls.
        let most = 8000.0_f32.min(ctx.input(|i| i.max_texture_side) as f32 - 2.0);
        let k = if r.h() > r.w() * 2.0 {
            (532.0 / r.w()).min(most / r.h())
        } else {
            760.0 / r.w().max(r.h())
        };
        let pm = self.store.render(&page, r, k, true).ok()?;
        let mut data = pm.data().to_vec();
        if ink != export::Ink::Color {
            for c in data.as_chunks_mut::<4>().0 {
                let g = ((c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114 + 500) / 1000)
                    as u8;
                let g = if ink == export::Ink::Gray {
                    g
                } else if g >= 128 {
                    255
                } else {
                    0
                };
                *c = [g, g, g, 255];
            }
        }
        let img = egui::ColorImage::from_rgba_premultiplied(
            [pm.width() as usize, pm.height() as usize],
            &data,
        );
        let t = ctx.load_texture("export", img, Default::default());
        self.export.picture = Some((page, ink, t.clone()));
        Some(t)
    }

    /// The left side of the window: the page, its size and arrows to the other pages.
    fn export_look(&mut self, ui: &mut Ui, t: Option<&egui::TextureHandle>) {
        let n = self.project.pages.len();
        let i = if self.export.all {
            self.export.look.min(n - 1)
        } else {
            self.page
        };
        let (r, _) = ui.allocate_exact_size(vec2(290.0, 390.0), Sense::hover());
        ui.painter().rect_filled(r, 8, theme::desk());
        if let Some(t) = t {
            let s = t.resolution_vec2();
            if s.y > s.x * 2.0 {
                let w = r.width() - 24.0;
                ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink(12.0)), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("export-strip", i))
                        .max_height(r.height() - 24.0)
                        .show(ui, |ui| ui.image((t.id(), vec2(w, w * s.y / s.x))));
                });
            } else {
                let k = ((r.width() - 24.0) / s.x).min((r.height() - 24.0) / s.y);
                let at = egui::Rect::from_center_size(r.center(), s * k);
                ui.painter()
                    .rect_filled(at.expand(1.0), 1, Color32::from_black_alpha(60));
                ui.painter().image(
                    t.id(),
                    at,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        let p = &self.project.pages[i];
        // The file is larger than the page by its bleed.
        let full = export::area(p, self.export.bleed);
        let size = match self.export.format {
            0 => format!(
                "{} × {} mm",
                super::widgets::number(full.w() as f64, 0..=1),
                super::widgets::number(full.h() as f64, 0..=1)
            ),
            1 => {
                let k = self.export.dpi / 25.4;
                format!("{:.0} × {:.0} px", full.w() * k, full.h() * k)
            }
            2 => {
                let w = export::PLATFORMS[self.export.platform].1 as f32;
                format!("{w:.0} × {:.0} px", w * p.h / p.w)
            }
            _ => {
                let k = export::share_scale(p);
                format!("{:.0} × {:.0} px", p.w * k, p.h * k)
            }
        };
        ui.horizontal(|ui| {
            if self.export.all && n > 1 {
                if ui
                    .add_enabled(i > 0, egui::Button::new("‹"))
                    .on_hover_text(tr("Previous page"))
                    .clicked()
                {
                    self.export.look = i - 1;
                }
                ui.label(format!("{}/{n}", i + 1));
                if ui
                    .add_enabled(i + 1 < n, egui::Button::new("›"))
                    .on_hover_text(tr("Next page"))
                    .clicked()
                {
                    self.export.look = i + 1;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(size).size(12.0).color(theme::muted()))
            });
        });
    }

    /// Saves the pages; `again` means the same place as before, without a question.
    pub fn run_export(&mut self, ctx: &Context, again: bool) {
        if self.export.job.is_some() {
            return;
        }
        if again {
            // The kind of file belongs to its place: a picture must not land in a PDF.
            self.export.format = self.export.last_format;
        }
        self.refresh_pattern();
        let numbered = crate::numbers::all(&self.project);
        let whole = numbered.len();
        let want = if self.export.format == 2 {
            PageKind::Webtoon
        } else {
            PageKind::Print
        };
        // An image to send works for every kind of page.
        let strips = !numbered
            .iter()
            .enumerate()
            .any(|(i, p)| p.kind == PageKind::Print && (self.export.all || i == self.page));
        // A strip alone becomes one long PNG.
        let any = self.export.format == 3 || (self.export.format == 1 && strips);
        let booklet = self.export.format == 0 && self.export.booklet;
        let mut pages: Vec<Page> = if self.export.all || booklet {
            numbered
                .into_iter()
                .filter(|p| any || p.kind == want)
                .collect()
        } else {
            vec![numbered[self.page].clone()]
        };
        if want == PageKind::Webtoon {
            // Without a ready strip one is made on the fly from the printed pages.
            if self.export.all && pages.is_empty() {
                pages = vec![crate::convert::to_webtoon(
                    &self.project.pages,
                    self.pacing,
                    self.project.rtl,
                )];
            } else if !self.export.all && pages[0].kind == PageKind::Print {
                pages = vec![crate::convert::to_webtoon(
                    &pages,
                    self.pacing,
                    self.project.rtl,
                )];
            }
        }
        // A project with strips alone still makes a PDF, just as the current page does.
        if pages.is_empty() && self.export.format == 0 {
            pages = crate::numbers::all(&self.project);
        }
        // Saving should say what is missing from the files.
        let left = if self.export.all
            && self.export.format != 3
            && pages.len() < whole
            && numbered_has(&self.project, want)
        {
            whole - pages.len()
        } else {
            0
        };
        self.export.left = if left == 0 {
            String::new()
        } else {
            tf(
                ". Skipped {}: {left}",
                &[
                    &(if want == PageKind::Print {
                        tr("Webtoon strips")
                    } else {
                        tr("ordinary pages")
                    }),
                    &left,
                ],
            )
        };
        if (self.export.split || booklet) && self.export.format < 2 {
            pages = crate::spread::sheets(pages, self.project.rtl);
        }
        if pages.is_empty() {
            return self.fail("This project has only a Webtoon strip. Choose “Webtoon files”, or “Lay the strip out on A4 pages” in the page settings");
        }
        let name = self.project.name.clone();
        let safe = file_name(&name);
        let dialog = rfd::FileDialog::new();
        let target = self.export.last.clone().filter(|_| again).or_else(|| {
            ask(|| match self.export.format {
                0 => dialog
                    .add_filter("PDF", &["pdf"])
                    .set_file_name(format!("{safe}.pdf"))
                    .save_file(),
                3 if pages.len() == 1 => dialog
                    .add_filter("JPG", &["jpg"])
                    .set_file_name(format!("{safe}.jpg"))
                    .save_file(),
                1 if pages.len() == 1 => dialog
                    .add_filter("PNG", &["png"])
                    .set_file_name(format!("{safe}.png"))
                    .save_file(),
                _ => dialog.set_title(tr("Folder for the files")).pick_folder(),
            })
        });
        let Some(target) = target else { return };
        // A folder kept from before does not suit one file, and the other way round.
        let one =
            self.export.format == 0 || (matches!(self.export.format, 1 | 3) && pages.len() == 1);
        if again && one == target.is_dir() {
            return self.open_export();
        }
        self.export.last = Some(target.clone());
        self.export.last_format = self.export.format;
        let _ = storage::write_export(&self.export);
        let (store, c) = (self.store.clone(), ctx.clone());
        let (format, dpi, bleed, jpeg, plat) = (
            self.export.format,
            self.export.dpi,
            self.export.bleed,
            self.export.jpeg,
            export::PLATFORMS[self.export.platform],
        );
        let e = &self.export;
        let (ink, opts) = (
            e.ink,
            export::PdfOpts {
                bleed,
                rtl: self.project.rtl,
                booklet,
                gray: e.gray && !e.cmyk,
            },
        );
        let press = e
            .profiles
            .as_ref()
            .and_then(|p| p.get(e.profile))
            .filter(|_| e.cmyk)
            .map(|p| p.1.clone());
        let track = Arc::new(export::Track::default());
        // A strip splits into an unknown number of files, so only pages are counted.
        track.total.store(
            if format == 2 { 0 } else { pages.len() },
            std::sync::atomic::Ordering::Relaxed,
        );
        self.export.track = track.clone();
        self.export.job = Some(online::spawn(
            move || c.request_repaint(),
            move || {
                export::follow(track);
                match format {
                    0 => {
                        let r: Vec<&Page> = pages.iter().collect();
                        match press {
                            Some(icc) => export::pdf_cmyk(&target, &name, &r, &store, opts, &icc)?,
                            None => export::pdf(&target, &name, &r, &store, opts)?,
                        }
                        Ok((tf("Saved {}", &[&target.display()]), target))
                    }
                    3 if pages.len() == 1 => {
                        export::share(&target, &pages[0], &store)?;
                        Ok((tf("Saved {}", &[&target.display()]), target))
                    }
                    3 => {
                        let target = export::fresh_dir(&target, &safe)?;
                        for (i, p) in pages.iter().enumerate() {
                            export::tick()?;
                            export::share(
                                &target.join(format!("{safe}_{:03}.jpg", i + 1)),
                                p,
                                &store,
                            )?;
                        }
                        Ok((
                            tf("Images saved: {} in {}", &[&pages.len(), &target.display()]),
                            target,
                        ))
                    }
                    1 if pages.len() == 1 => {
                        let p = &pages[0];
                        export::png_ink(
                            &target,
                            p,
                            &store,
                            dpi.min(60_000.0 / p.h * 25.4),
                            bleed,
                            ink,
                        )?;
                        Ok((tf("Saved {}", &[&target.display()]), target))
                    }
                    1 => {
                        let target = export::fresh_dir(&target, &safe)?;
                        for (i, p) in pages.iter().enumerate() {
                            export::tick()?;
                            export::png_ink(
                                &target.join(format!("{safe}_{:03}.png", i + 1)),
                                p,
                                &store,
                                dpi,
                                bleed,
                                ink,
                            )?;
                        }
                        Ok((
                            tf(
                                "PNG files saved: {} in {}",
                                &[&pages.len(), &target.display()],
                            ),
                            target,
                        ))
                    }
                    _ => {
                        let target = export::fresh_dir(&target, &safe)?;
                        let mut files = vec![];
                        for (i, p) in pages.iter().enumerate() {
                            let stem = if pages.len() > 1 {
                                format!("{safe}_{}", i + 1)
                            } else {
                                safe.clone()
                            };
                            files.push(export::webtoon(
                                &target,
                                &stem,
                                p,
                                &store,
                                export::Slices {
                                    width: plat.1,
                                    max_height: plat.2,
                                    max_bytes: plat.3,
                                    jpeg,
                                },
                            )?);
                        }
                        Ok((
                            tf(
                                "{} in {}",
                                &[
                                    &export::all_episodes(&files, plat.0.starts_with("WEBTOON")),
                                    &target.display(),
                                ],
                            ),
                            target,
                        ))
                    }
                }
            },
        ));
    }

    fn webtoon_window(&mut self, ctx: &Context) {
        if !self.show_webtoon {
            return;
        }
        let mut go = None;
        self.show_webtoon = dialog(ctx, "Pages to a Webtoon strip", 380.0, |ui| {
            ui.label(tr("The panels line up one below another in reading order. A longer gap slows the pace."));
            super::widgets::slider(ui, "in a row", &mut self.pacing.inside, 2.0..=60.0, " mm");
            super::widgets::slider(
                ui,
                "between rows",
                &mut self.pacing.between,
                2.0..=120.0,
                " mm",
            );
            super::widgets::slider(
                ui,
                "before a big panel",
                &mut self.pacing.dramatic,
                2.0..=200.0,
                " mm",
            );
            ui.horizontal(|ui| {
                for (n, p) in [
                    (tr("Fast"), [5.0, 12.0, 25.0]),
                    (tr("Steady"), [10.0, 26.0, 55.0]),
                    (tr("Slow"), [20.0, 50.0, 110.0]),
                ] {
                    if ui.button(n).clicked() {
                        self.pacing = crate::convert::Pacing {
                            inside: p[0],
                            between: p[1],
                            dramatic: p[2],
                        };
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("All pages")).clicked() {
                    go = Some(true);
                }
                if ui.button(tr("Only this page")).clicked() {
                    go = Some(false);
                }
            });
            ui.label(
                RichText::new(tr(
                    "The strip becomes a new page. The originals stay unchanged.",
                ))
                .size(12.0)
                .color(theme::muted()),
            );
        });
        if let Some(all) = go {
            self.leave_pattern();
            let src = if all {
                self.project.pages.clone()
            } else {
                vec![self.page().clone()]
            };
            let w = crate::convert::to_webtoon(&src, self.pacing, self.project.rtl);
            self.project.pages.push(w);
            self.go_to(self.project.pages.len() - 1);
            self.show_webtoon = false;
        }
    }

    fn phone_window(&mut self, ctx: &Context) {
        if !self.phone.open {
            return;
        }
        let ppp = ctx.pixels_per_point();
        if self.phone.ppi <= 0.0 {
            self.phone.ppi = 96.0 * ppp;
        }
        let mut open = true;
        egui::Window::new(tr("Phone preview"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::RIGHT_TOP)
            .default_pos(pos2(ctx.content_rect().right() - 4.0, 50.0))
            .show(ctx, |ui| {
                let dev = PHONES[self.phone.device];
                ui.horizontal(|ui| {
                    theme::combo("phone")
                        .width(160.0)
                        .selected_text(tr(dev.0))
                        .show_ui(ui, |ui| {
                            for (i, p) in PHONES.iter().enumerate() {
                                ui.selectable_value(&mut self.phone.device, i, tr(p.0));
                            }
                        });
                    super::widgets::tick(ui, &mut self.phone.real_size, tr("Real size"));
                });
                // Screen points per millimetre of the phone.
                let real = self.phone.ppi / 25.4 / ppp;
                let room = ctx.content_rect().height() - 210.0;
                let k = if self.phone.real_size {
                    real
                } else {
                    (room / dev.2).min(4.2)
                };
                if self.phone.real_size {
                    super::widgets::tick(
                        ui,
                        &mut self.phone.calibrate,
                        tr("Calibrate the monitor"),
                    );
                    if self.phone.calibrate {
                        ui.label(
                            RichText::new(tr(
                                "Hold a bank card to the screen and match the width of the bar.",
                            ))
                            .size(12.0),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.phone.ppi, 60.0..=400.0).show_value(false),
                        );
                        let (r, _) =
                            ui.allocate_exact_size(vec2(85.6 * real, 16.0), Sense::hover());
                        ui.painter().rect_filled(r, 3, GUIDE);
                    }
                }
                let screen = vec2(dev.1 * k, dev.2 * k);
                let (r, resp) =
                    ui.allocate_exact_size(screen + vec2(16.0, 24.0), Sense::click_and_drag());
                ui.painter()
                    .rect_filled(r, 20, Color32::from_rgb(24, 24, 28));
                let s = egui::Rect::from_center_size(r.center(), screen);
                let page = &self.project.pages[self.page];
                let zoom = screen.x / page.w;
                let seen = screen.y / zoom;
                let max = (page.h - seen).max(0.0);
                let mut dy = resp.drag_delta().y;
                if resp.contains_pointer() {
                    dy += ctx.input(|i| i.smooth_scroll_delta().y) * 1.5;
                }
                self.phone.scroll = (self.phone.scroll - dy / zoom).clamp(0.0, max);
                let top = self.phone.scroll;
                let p = ui.painter_at(s);
                p.rect_filled(s, 0, Color32::from_rgb(page.bg[0], page.bg[1], page.bg[2]));
                let want = crate::model::Rect::new(
                    0.0,
                    (top - 20.0).max(0.0),
                    page.w,
                    (top + seen + 20.0).min(page.h),
                );
                let scale = zoom * ppp;
                let ph = &mut self.phone;
                let key = (
                    self.serial,
                    [
                        (want.y0 * scale) as i32,
                        (want.y1 * scale) as i32,
                        (scale * 1000.0) as i32,
                        page.id as i32,
                    ],
                );
                if ph.asked != Some(key) {
                    ph.asked = Some(key);
                    ph.worker.request(Request {
                        page: page.clone(),
                        rect: want,
                        scale,
                        serial: self.serial,
                    });
                }
                if let Some(f) = ph.worker.take() {
                    let img = egui::ColorImage::from_rgba_premultiplied(
                        [f.pixmap.width() as usize, f.pixmap.height() as usize],
                        f.pixmap.data(),
                    );
                    ph.tex = Some((
                        ctx.load_texture("phone", img, egui::TextureOptions::LINEAR),
                        f.rect,
                        f.page,
                    ));
                }
                if let Some((t, q, id)) = &ph.tex
                    && *id == page.id
                {
                    let a = pos2(s.min.x, s.min.y + (q.y0 - top) * zoom);
                    let to = egui::Rect::from_min_size(a, vec2(screen.x, q.h() * zoom));
                    p.image(
                        t.id(),
                        to,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                if max > 0.0 {
                    let h = (seen / page.h * screen.y).max(24.0);
                    let y = s.min.y + (screen.y - h) * top / max;
                    p.rect_filled(
                        egui::Rect::from_min_size(pos2(s.max.x - 5.0, y), vec2(3.0, h)),
                        2,
                        Color32::from_black_alpha(110),
                    );
                    ui.label(
                        RichText::new(tr("Scroll with the wheel or drag with the cursor."))
                            .size(12.0)
                            .color(theme::muted()),
                    );
                }
            });
        self.phone.open = open;
    }

    fn issues_window(&mut self, ctx: &Context) {
        let Some(list) = self.issues.clone() else {
            return;
        };
        let mut open = true;
        let mut jump = None;
        egui::Window::new(tr("Check before publishing")).order(egui::Order::Foreground).open(&mut open).collapsible(false).default_pos(ctx.content_rect().center() - vec2(200.0, 160.0)).default_width(400.0).default_height(320.0).show(ctx, |ui| {
            if list.is_empty() {
                ui.label(tr("No problems found. Balloons don’t overlap, text is inside the safe area and the images have enough pixels."));
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (minor, head) in [(false, tr("To fix")), (true, tr("Worth a look"))] {
                    // The same note in many places takes one line, with the places below it.
                    let mut groups: Vec<(&str, Vec<&export::Issue>)> = vec![];
                    for i in list.iter().filter(|i| i.minor == minor) {
                        match groups.iter_mut().find(|g| g.0 == i.text) {
                            Some(g) => g.1.push(i),
                            None => groups.push((&i.text, vec![i])),
                        }
                    }
                    if groups.is_empty() {
                        continue;
                    }
                    super::widgets::section(ui, head);
                    for (text, all) in groups {
                        ui.label(text);
                        ui.horizontal_wrapped(|ui| {
                            for i in all {
                                if ui.button(self.place(i)).clicked() {
                                    jump = Some((i.page, i.object));
                                }
                            }
                        });
                    }
                }
            });
            if ui.button(tr("Check again")).clicked() {
                self.issues = Some(export::check(&self.project, &self.store));
            }
        });
        if let Some((p, o)) = jump {
            if p != self.page {
                self.go_to(p);
            }
            if o == 0 {
                // The note is about the whole booklet, there is nothing to select.
                self.select_object(None);
            } else if self.page().panel(o).is_some() {
                self.select_object(None);
                self.panels = vec![o];
                self.tab = Tab::Panels;
            } else {
                if self.tab == Tab::Panels {
                    self.tab = Tab::Layers;
                }
                self.select_object(Some(o));
            }
        }
        if !open {
            self.issues = None;
        }
    }

    /// "Page 1, panel 2" for a note from the check.
    fn place(&self, i: &export::Issue) -> String {
        let Some(p) = self.project.pages.get(i.page) else {
            return "?".into();
        };
        let owner = p.owner(i.object).unwrap_or(i.object);
        let nr = crate::convert::reading_order(&p.panels, self.project.rtl)
            .iter()
            .position(|&k| p.panels[k].id == owner);
        nr.map_or(p.name.clone(), |n| tf("{}, panel {}", &[&p.name, &(n + 1)]))
    }

    /// Faces and poses after a double click on a character.
    fn look_window(&mut self, ctx: &Context) {
        // The window belongs to the selected character: it follows the selection and closes with it.
        if self.look_for.is_some() && self.object != self.look_for {
            self.look_for = self
                .object
                .filter(|id| self.page().object(*id).is_some_and(Object::is_person));
        }
        let fresh = !std::mem::replace(&mut self.look_open, self.look_for.is_some());
        let Some(id) = self.look_for else { return };
        let Some(c) = self.page().object(id).and_then(Object::person) else {
            self.look_for = None;
            return;
        };
        let (mut open, mut new) = (true, c.clone());
        let mut w = egui::Window::new(tr("Face and pose"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(false);
        if fresh && let Some(o) = self.page().object(id) {
            // It opens beside the character, on the side with more room.
            let (v, b) = (&self.view, crate::geom::bbox(&o.corners()));
            let x = |mm: f32| v.rect.center().x + (mm - v.center[0]) * v.zoom;
            let y = v.rect.center().y + (b.y0 - v.center[1]) * v.zoom;
            let (l, r) = (x(b.x0) - 440.0, x(b.x1) + 14.0);
            let left = r + 430.0 > v.rect.max.x && x(b.x0) - v.rect.min.x > v.rect.max.x - x(b.x1);
            w = w.current_pos(pos2(
                if left { l } else { r }.clamp(v.rect.min.x - 200.0, v.rect.max.x + 100.0),
                y.clamp(
                    v.rect.min.y + 6.0,
                    (v.rect.max.y - 560.0).max(v.rect.min.y + 6.0),
                ),
            ));
        }
        w.show(ctx, |ui| {
            ui.label(
                RichText::new(tr(
                    "Arrows change the face, with Shift the pose. Enter closes.",
                ))
                .size(12.0)
                .color(theme::muted()),
            );
            let key = egui::Id::unique("look-tab");
            let mut face = ui.data(|d| d.get_temp(key)).unwrap_or(true);
            super::widgets::switch(ui, &[(true, tr("Face")), (false, tr("Pose"))], &mut face);
            ui.data_mut(|d| d.insert_temp(key, face));
            if !face
                && c.pet.as_ref().is_none_or(|p| p.human)
                && ui
                    .button(tr("Pose by hand"))
                    .on_hover_text(tr("Shows dots on the arms, legs and head to drag"))
                    .clicked()
            {
                self.toggle_posing(id);
            }
            egui::ScrollArea::vertical()
                .id_salt(face)
                .min_scrolled_height(320.0)
                .max_height(520.0)
                .show(ui, |ui| self.look_cards(ui, &mut new, face));
        });
        if new != c {
            self.change_looks(&c, &new);
        }
        if self.try_on.is_some() {
            // This window comes after the page, which shows the try in the next frame.
            ctx.request_repaint();
        }
        if !open {
            self.look_for = None;
        }
    }

    fn help_window(&mut self, ctx: &Context) {
        if !self.show_help {
            return;
        }
        self.show_help = dialog(ctx, "Help", 580.0, |ui| {
            super::widgets::section(ui, "Your first comic in 5 steps");
            for (i, s) in [
                tr("In the Panels tab click a ready page layout."),
                tr("Select a panel, then click a background in Pictures."),
                tr("In Characters click a hero. Double-click them to change the face and pose."),
                tr("In Balloons click a shape and start typing. The tail finds the character by itself."),
                tr("Export saves an image to send or a PDF to print."),
            ].into_iter().enumerate() {
                ui.label(format!("{}. {s}", i + 1));
            }
            super::widgets::section(ui, "Shortcuts and gestures");
            egui::Grid::new("shortcuts")
                .num_columns(2)
                .spacing([18.0, 5.0])
                .show(ui, |ui| {
                    for (k, v) in [
                        (tr("Wheel, Ctrl + wheel"), tr("scroll and zoom")),
                        (tr("Space or middle button"), tr("move the view")),
                        (
                            tr("Shift + click or a rectangle"),
                            tr("select several objects"),
                        ),
                        ("Ctrl+A, Ctrl+G", tr("select all, group or ungroup")),
                        ("F", tr("whole page in the window")),
                        ("Ctrl + K", tr("find any command")),
                        ("P", tr("hide and show the side panels")),
                        (tr("Ctrl + plus, minus, 0"), tr("zoom the page, whole page")),
                        ("Ctrl + N, Ctrl + F", tr("new project, search")),
                        ("Ctrl + Shift + E", tr("export again to the same file")),
                        ("Alt + A, D, W, S, H, V", tr("align selected objects")),
                        (tr("Alt + click on a card"), tr("replace what is selected")),
                        (
                            tr("Esc while dragging"),
                            tr("the thing goes back to its place"),
                        ),
                        ("N", tr("knife for cutting panels")),
                        (
                            tr("Panels, Points"),
                            tr("bend an edge; the plus splits it in half"),
                        ),
                        (
                            tr("Double-click an edge"),
                            tr("add a corner; right-click removes it"),
                        ),
                        (
                            tr("Shift while dragging an edge"),
                            tr("the neighbours stay in place"),
                        ),
                        (
                            tr("Alt on a blue dot"),
                            tr("bends only one side of the point"),
                        ),
                        (
                            "Tab, Shift + Tab",
                            tr("next or previous object, while writing the next text"),
                        ),
                        (
                            "Enter",
                            tr("write in a balloon, choose the face of a character"),
                        ),
                        ("Ctrl + Enter", tr("end writing")),
                        ("Shift + B", tr("another balloon like the last one")),
                        ("1, 2, 3", tr("character close-up, waist up, whole")),
                        ("H", tr("mirror")),
                        ("Ctrl + ], Ctrl + [", tr("to the front, to the back")),
                        ("G", tr("shades of grey")),
                        (
                            "K, B, T, C, I",
                            tr("panels, balloons, text, characters, pictures"),
                        ),
                        (
                            "X, W, R, S, L",
                            tr("effects, Internet, drawing, script, layers"),
                        ),
                        (
                            "[, ], E, Esc",
                            tr("while drawing: thickness, eraser, the end"),
                        ),
                        ("Ctrl + Tab", tr("walk over the buttons")),
                        (tr("Double-click a balloon"), tr("edit the text")),
                        (
                            tr("Double-click a character"),
                            tr("choose the face and pose"),
                        ),
                        (tr("Arrows, Shift + arrows"), tr("move by 0.5 or 5 mm")),
                        (
                            tr("Shift on a corner"),
                            tr("change proportions; in a balloon the letters stay the same"),
                        ),
                        (tr("Ctrl + drag"), tr("a copy in a new place")),
                        (tr("Right button on the page"), tr("menu with actions")),
                        (tr("Ctrl + B in a text field"), tr("emphasise a word")),
                        (tr("Alt while dragging"), tr("no snapping")),
                        ("Ctrl + S, O, E", tr("save, open, export")),
                        (
                            tr("Panel dropped on a panel"),
                            tr("swap contents; with Alt no swap"),
                        ),
                        ("Ctrl + D, C, X, V", tr("duplicate and clipboard")),
                        (
                            "Ctrl + Shift + R",
                            tr("paste in place of the selected object"),
                        ),
                        ("Delete", tr("delete the selection")),
                        ("Ctrl + Z, Ctrl + Y", tr("undo and redo")),
                        ("Page Up, Page Down", tr("change page")),
                    ] {
                        ui.label(RichText::new(k).strong());
                        ui.label(v);
                        ui.end_row();
                    }
                });
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Kadrino {}, © 2026 szegi. {}",
                    env!("CARGO_PKG_VERSION"),
                    tr("Code: Apache License 2.0")
                ))
                .font(FontId::proportional(12.0))
                .color(theme::muted()),
            );
            ui.label(RichText::new(tr("Built-in pictures: all rights reserved. You may publish and sell the comics you make with them.")).size(12.0).color(theme::muted()));
            ui.label(RichText::new(tr("Window letters: Inter, SIL Open Font License 1.1. The fonts for comics and the one-colour emoji are under the same licence.")).size(12.0).color(theme::muted()));
            if ui.button(tr("Save the full licence texts…")).clicked() {
                self.save_own_licences();
            }
        });
    }
}

/// A window in the middle over the dimmed program. Says whether it stays open.
pub(super) fn dialog(
    ctx: &Context,
    title: &'static str,
    width: f32,
    add: impl FnOnce(&mut Ui),
) -> bool {
    let mut shut = false;
    let tall = ctx.content_rect().height() - 140.0;
    let modal = egui::Modal::new(egui::Id::unique(title)).show(ctx, |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            super::widgets::heading(ui, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                shut = super::widgets::glyph_button(ui, Glyph::Close, tr("Close")).clicked();
            });
        });
        egui::ScrollArea::vertical()
            .max_height(tall)
            .min_scrolled_height(tall)
            .show(ui, add);
    });
    !(shut || modal.should_close())
}

/// A big button for a purpose of the export.
fn purpose(ui: &mut Ui, name: &str, about: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(196.0, 52.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{name}, {about}"))
    });
    let p = ui.painter();
    p.rect_filled(
        r,
        8,
        if on {
            theme::accent_soft()
        } else if resp.hovered() {
            theme::hover()
        } else {
            theme::card()
        },
    );
    if on || resp.has_focus() {
        p.rect_stroke(
            r,
            8,
            egui::Stroke::new(
                2.0,
                if resp.has_focus() {
                    theme::focus()
                } else {
                    theme::accent()
                },
            ),
            egui::StrokeKind::Inside,
        );
    }
    p.text(
        pos2(r.min.x + 14.0, r.min.y + 18.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(14.0),
        if on {
            theme::accent_text()
        } else {
            theme::ink()
        },
    );
    p.text(
        pos2(r.min.x + 14.0, r.min.y + 36.0),
        Align2::LEFT_CENTER,
        about,
        FontId::proportional(12.0),
        theme::muted(),
    );
    resp
}

fn numbered_has(p: &Project, kind: PageKind) -> bool {
    p.pages.iter().any(|p| p.kind == kind)
}

/// Choosing the printer's profile: a system name or a file from the printer.
fn press_choice(ui: &mut egui::Ui, e: &mut ExportState, problem: &mut Option<String>) {
    let list = e.profiles.get_or_insert_with(crate::cmyk::installed);
    e.profile = e.profile.min(list.len().saturating_sub(1));
    if list.is_empty() {
        ui.label(tr("No CMYK profile found on this computer. Get one from your print shop and choose the .icc file."));
    } else {
        theme::combo("profile")
            .width(300.0)
            .selected_text(&list[e.profile].0)
            .show_ui(ui, |ui| {
                for (i, p) in list.iter().enumerate() {
                    ui.selectable_value(&mut e.profile, i, &p.0);
                }
            });
    }
    if ui.button(tr("Choose the print shop’s profile…")).clicked()
        && let Some(p) = super::ask(|| {
            rfd::FileDialog::new()
                .add_filter(tr("ICC profile"), &["icc", "icm"])
                .pick_file()
        })
    {
        match crate::cmyk::Press::open(&p) {
            Ok(_) => {
                list.retain(|x| x.1 != p);
                list.insert(
                    0,
                    (
                        p.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        p,
                    ),
                );
                e.profile = 0;
            }
            Err(x) => *problem = Some(format!("{x:#}")),
        }
    }
}

/// Opens the folder with the saved file in the system file manager.
fn reveal(p: &std::path::Path) {
    if cfg!(test) {
        return;
    }
    let dir = if p.is_dir() {
        p
    } else {
        p.parent().unwrap_or(p)
    };
    let tool = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(tool).arg(dir).spawn();
}
