//! Right panel: properties of the selected object, panel or page.
use super::widgets::{color, font_pick, pick, section, slider, title};
use super::*;
use crate::aim::Shot;
use egui::{RichText, Ui};

use crate::export::WEB_W;

const FORMATS: [(&str, f32, f32); 11] = [
    ("A4", 210.0, 297.0),
    ("A5", 148.0, 210.0),
    ("B5 JIS (manga)", 182.0, 257.0),
    ("B5", 176.0, 250.0),
    ("US comic book", 168.0, 260.0),
    ("European album", 215.0, 290.0),
    ("Square post 1080×1080 px", WEB_W, 91.44),
    ("Vertical post 1080×1350 px", WEB_W, 114.3),
    ("Story 1080×1920 px", WEB_W, 162.56),
    ("Horizontal strip", 210.0, 75.0),
    ("Square", 210.0, 210.0),
];

/// The mark of a closed panel of the page among the remembered choices.
pub const NO_PAGE_PANEL: &str = "page panel closed";

/// Width of the right panel with its edge.
pub const WIDTH: f32 = 344.0;

impl App {
    /// With nothing selected the panel is about the page, unless it was closed or the window is small.
    pub fn page_shown(&self) -> bool {
        self.page_asked || self.page_open && self.view.full.width() - WIDTH >= 500.0
    }

    /// The person closes the panel of the page or wants it back; the program remembers it.
    pub fn keep_page_panel(&mut self, open: bool) {
        (self.page_open, self.page_asked) = (open, open);
        self.view.fit |= self.view.fitted;
        crate::storage::note_more(NO_PAGE_PANEL, !open);
    }

    /// Beside the selected thing, the page or nothing.
    pub fn inspector_panel(&mut self, ui: &mut Ui) {
        let any = self.page_shown()
            || self.pattern.is_some()
            || !self.panels.is_empty()
            || self
                .object
                .is_some_and(|id| self.page().object(id).is_some());
        let mut open = any && !self.roomy;
        egui::Panel::right("properties")
            .exact_size(WIDTH)
            .resizable(false)
            .show_collapsible(ui, &mut open, |ui| {
                let _room = ui.available_width();
                let _out = egui::ScrollArea::vertical()
                    .id_salt("properties")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width() - 10.0);
                        if self.picked_objects().len() > 1 {
                            self.many_props(ui);
                        } else if let Some(o) =
                            self.object.and_then(|id| self.page().object(id)).cloned()
                        {
                            self.object_props(ui, o);
                        } else if !self.panels.is_empty() {
                            self.panel_props(ui);
                        } else if self.pattern.is_some() {
                            self.pattern_props(ui);
                        } else {
                            self.page_props(ui);
                        }
                        ui.add_space(16.0);
                    });
                #[cfg(test)]
                super::monkey::measured("properties", self.tab as u8, _out.content_size.x, _room);
            });
    }

    fn object_props(&mut self, ui: &mut Ui, orig: Object) {
        let mut o = orig.clone();
        title(
            ui,
            match &o.kind {
                Kind::Image(_) => tr("Image"),
                Kind::Character(_) => tr("Character"),
                Kind::Bubble(_) => tr("Balloon"),
                Kind::Text(_) => tr("Text"),
                Kind::Stroke(s) if !s.area.is_empty() => tr("Poured colour"),
                Kind::Stroke(s) if s.row.is_some() => {
                    tr(s.row.as_ref().map_or("Stroke", |r| r.name()))
                }
                Kind::Stroke(_) => tr("Stroke"),
                Kind::Solid(_) => tr("3D figure"),
                Kind::Tone(t) if matches!(t.kind, ToneKind::Focus | ToneKind::Speed) => {
                    tr("Effect")
                }
                Kind::Tone(_) => tr("Screentone"),
            },
            "",
        );
        let mut fit = false;
        let mut gone = false;
        let mut dup = false;
        let mut order = None;
        let mut join = false;
        let mut whole = None;
        let (mut press, mut away) = (false, None);
        let mut save: Option<(String, BubbleObj)> = None;
        let mut line = None;
        let mut under = false;
        let mut thing = None;
        // Between the flat drawing and three dimensions.
        let mut flat = false;
        let mut save_text: Option<(String, Letters)> = None;
        let mut restyle = None;
        let mut shot = None;
        let owner = self.page().owner(o.id);
        match &mut o.kind {
            Kind::Bubble(b) => {
                fit |= text_box(ui, &mut b.text, &mut self.focus_text);
                let mut shapes = BubbleShape::ALL.to_vec();
                if !b.custom.is_empty() {
                    shapes.push((BubbleShape::Custom, tr("Custom")));
                }
                if pick(ui, "shape", tr("Shape"), &shapes, &mut b.shape) {
                    fit = true;
                }
                fit |= text_style(ui, &mut b.text);
                fit |= slider(ui, "text on an arc", &mut b.text.arc, -1.0..=1.0, "");
                section(ui, "Look");
                ui.horizontal(|ui| {
                    color(ui, "Fill", &mut b.fill);
                    color(ui, "Outline", &mut b.stroke);
                });
                ui.horizontal(|ui| {
                    if ui
                        .button(tr("Change the look…"))
                        .on_hover_text(tr(
                            "Choose a ready or your own balloon on the left. The words stay",
                        ))
                        .clicked()
                    {
                        self.open_tab(Tab::Bubbles);
                        self.swap = true;
                    }
                });
                if owner.is_some() && b.shape != BubbleShape::Flash {
                    let mut on = b.press.is_some();
                    press = super::widgets::tick(ui, &mut on, tr("Press against the panel’s border")).on_hover_text(tr("The balloon sticks to the nearest border and is flat there. Pull it away to let it go")).changed();
                }
                let mut more_tail = false;
                ui.horizontal(|ui| {
                    if b.shape.has_tail() {
                        more_tail = ui.button(tr("Add tail")).on_hover_text(tr("Several tails help when characters speak together")).clicked();
                    }
                    if ui.button(tr("Join with the nearest")).on_hover_text(tr("Merges the balloon with the nearest one in the same panel. Both can still be moved")).clicked() {
                        join = true;
                    }
                });
                let voice = b.tails.iter().map(|t| t.to).find(|t| *t != 0);
                let same = voice.map_or(0, |v| self.voices(orig.id, v).len());
                if same > 1 || b.link != 0 {
                    ui.horizontal_wrapped(|ui| {
                    if same > 1 && ui.button(tr("Join all of this character")).on_hover_text(tr("All balloons of the speaker in this panel become one shape with one tail")).clicked() {
                        whole = voice;
                    }
                    if b.link != 0 && ui.button(tr("Separate")).clicked() {
                        b.link = 0;
                    }
                });
                }
                if b.shape.has_tail() {
                    let mut rm = None;
                    let many = b.tails.len() > 1;
                    for (i, t) in b.tails.iter_mut().enumerate() {
                        let name = if many {
                            tf("Tail {}", &[&(i + 1)])
                        } else {
                            tr("Tail").to_string()
                        };
                        ui.push_id(("tail", i), |ui| {
                            super::widgets::part(ui, name, |ui| {
                                let was = t.kind.of(b.shape);
                                let mut kind = was;
                                if pick(ui, "tail", tr("Kind"), &TailKind::ALL, &mut kind) {
                                    t.kind = kind;
                                    if kind == TailKind::Cut {
                                        away = Some(i);
                                    }
                                }
                                if kind != TailKind::Line {
                                    slider(ui, "width", &mut t.width, 1.0..=20.0, " mm");
                                }
                                if !matches!(kind, TailKind::Cut | TailKind::Inward) {
                                    let mut long = (1.0 - t.short) * 100.0;
                                    slider(ui, "length", &mut long, 10.0..=100.0, " %");
                                    t.short = 1.0 - long / 100.0;
                                }
                                slider(ui, "place on the edge", &mut t.root, -1.0..=1.0, "");
                                if t.to != 0 {
                                    ui.horizontal(|ui| {
                                        ui.label(tr("Follows the character"));
                                        if ui.button(tr("Let go of the character")).clicked() {
                                            t.to = 0;
                                        }
                                    });
                                }
                                // A lightning and a notch have their own bends.
                                let bends = !matches!(kind, TailKind::Bolt | TailKind::Inward);
                                if !bends {
                                } else if t.mids.is_empty() {
                                    slider(ui, "bend", &mut t.bend, -1.0..=1.0, "");
                                } else {
                                    super::widgets::tick(ui, &mut t.sharp, tr("Sharp bends"));
                                }
                                ui.horizontal(|ui| {
                                    if bends
                                        && t.mids.len() < 6
                                        && ui
                                            .button(tr("Bend the tail"))
                                            .on_hover_text(tr("Drag the white point on the page"))
                                            .clicked()
                                    {
                                        // A new point halfway along the last piece, measured from the balloon's edge.
                                        let far = (t.tip[0] / (o.size[0] / 2.0))
                                            .hypot(t.tip[1] / (o.size[1] / 2.0))
                                            .max(1.0);
                                        let from = t
                                            .mids
                                            .last()
                                            .copied()
                                            .unwrap_or(t.tip.map(|v| v / far));
                                        let d = [t.tip[0] - from[0], t.tip[1] - from[1]];
                                        t.mids.push([
                                            from[0] + d[0] * 0.5 - d[1] * 0.25,
                                            from[1] + d[1] * 0.5 + d[0] * 0.25,
                                        ]);
                                    }
                                    if bends
                                        && !t.mids.is_empty()
                                        && ui.button(tr("Remove a bend")).clicked()
                                    {
                                        t.mids.pop();
                                    }
                                });
                                if ui.button(tr("Delete tail")).clicked() {
                                    rm = Some(i);
                                }
                            })
                        });
                    }
                    if let Some(i) = rm {
                        b.tails.remove(i);
                    }
                }
                if more_tail {
                    let s = if b.tails.len() % 2 == 0 { 1.0 } else { -1.0 };
                    b.tails.push(Tail {
                        tip: [o.size[0] * 0.3 * s, o.size[1] * 0.5 + 9.0],
                        width: 4.0,
                        bend: 0.1,
                        ..Tail::default()
                    });
                }
                if b.link != 0 {
                    super::widgets::part(ui, tr("Connector"), |ui| {
                        slider(ui, "width", &mut b.neck, 0.2..=2.5, "×");
                        slider(ui, "bend", &mut b.neck_bend, -1.0..=1.0, "");
                    });
                }
                super::widgets::part(ui, tr("Shadow and gradient"), |ui| {
                    if pick(ui, "aura", tr("Behind"), &Aura::ALL, &mut b.aura) {
                        // A shadow is dark, a glow in black would look like dirt.
                        b.aura_color = if b.aura == Aura::Glow {
                            [255, 214, 90]
                        } else {
                            BLACK
                        };
                        b.aura_size = if b.aura == Aura::Glow { 2.0 } else { 1.0 };
                    }
                    if b.aura != Aura::None {
                        slider(ui, "how far", &mut b.aura_size, 0.2..=8.0, " mm");
                        color(ui, "Colour behind", &mut b.aura_color);
                    }
                    if b.link == 0 {
                        let mut on = b.fade.is_some();
                        if super::widgets::tick(ui, &mut on, tr("Gradient")).changed() {
                            b.fade = on.then(|| b.fill.map(|v| (v as f32 * 0.78) as u8));
                        }
                        if let Some(c) = &mut b.fade {
                            color(ui, "Colour at the bottom", c);
                        }
                    }
                });
                super::widgets::part(ui, tr("Room for the text"), |ui| {
                    fit |= slider(ui, "air", &mut b.air, 0.0..=10.0, " mm");
                    let mut at = b.text_at.map(|v| v * 100.0);
                    let moved = slider(ui, "sideways", &mut at[0], -35.0..=35.0, " %")
                        | slider(ui, "up and down", &mut at[1], -35.0..=35.0, " %");
                    if moved {
                        b.text_at = at.map(|v| v / 100.0);
                        fit = true;
                    }
                    if b.text_at != [0.0; 2] && ui.button(tr("Back to the middle")).clicked() {
                        b.text_at = [0.0; 2];
                        fit = true;
                    }
                });
                super::widgets::part(ui, tr("More balloon settings"), |ui| {
                    if crate::bubble::spiky(b.shape) {
                        fit |= slider(ui, "how many spikes", &mut b.spikes[0], 0.4..=2.5, "×");
                        fit |= slider(ui, "their depth", &mut b.spikes[1], 0.2..=2.0, "×");
                    }
                    if b.shape != BubbleShape::Custom
                        && super::widgets::tick(ui, &mut b.auto_size, tr("Balloon fits its text"))
                            .on_hover_text(tr("When off, the text shrinks to fit the balloon"))
                            .changed()
                    {
                        fit = true;
                    }
                    let mut see = b.fill_opacity * 100.0;
                    slider(ui, "fill opacity", &mut see, 0.0..=100.0, " %");
                    b.fill_opacity = see / 100.0;
                    slider(ui, "Thickness", &mut b.stroke_w, 0.0..=2.5, " mm");
                    if b.shape == BubbleShape::Flash {
                        slider(ui, "dash spacing", &mut b.flash.gap, 0.3..=4.0, " mm");
                        slider(ui, "dash length", &mut b.flash.length, 0.05..=1.0, "");
                        slider(ui, "roughness", &mut b.flash.rough, 0.0..=1.0, "");
                    } else {
                        pick(ui, "line", tr("Line"), &Line::ALL, &mut b.line);
                    }
                    ui.label(tr("Use this lettering and line for other balloons:"))
                        .on_hover_text(tr("Shouts keep their own lettering"));
                    ui.horizontal(|ui| {
                        if ui.button(tr("On this page")).clicked() {
                            restyle = Some((b.clone(), false));
                        }
                        if ui.button(tr("In the whole comic")).clicked() {
                            restyle = Some((b.clone(), true));
                        }
                    });
                    ui.horizontal(|ui| {
                        let name = &mut self.look_name;
                        ui.add(egui::TextEdit::singleline(name).hint_text(tr("Name of the look")).desired_width(128.0));
                        let ok = !name.trim().is_empty();
                        if ui.add_enabled(ok, egui::Button::new(tr("Save the look"))).on_hover_text(tr("It will wait in the Balloons tab, in every comic. The same name replaces the old one")).clicked() {
                            let name = std::mem::take(name).trim().to_string();
                            let like = BubbleObj { link: 0, press: None, text_at: [0.0; 2], text: TextStyle { text: String::new(), ..b.text.clone() }, tails: b.tails.first().map(|t| Tail { to: 0, mids: vec![], ..t.clone() }).into_iter().collect(), ..b.clone() };
                            save = Some((name, like));
                        }
                    });
                    if matches!(
                        b.shape,
                        BubbleShape::Shout
                            | BubbleShape::Cloud
                            | BubbleShape::Shaky
                            | BubbleShape::Flash
                    ) && ui.button(tr("Random shape")).clicked()
                    {
                        b.seed = b.seed.wrapping_mul(31).wrapping_add(17) % 9973;
                    }
                });
            }
            Kind::Text(t) => {
                fit |= text_box(ui, &mut t.text, &mut self.focus_text);
                fit |= text_style(ui, &mut t.text);
                if let Some(x) = &mut o.track {
                    slider(ui, "move along the line", &mut x.shift, -1.0..=1.0, "");
                } else {
                    if !t.stretch {
                        fit |= slider(ui, "text on an arc", &mut t.text.arc, -1.0..=1.0, "");
                    }
                    fit |= super::widgets::tick(
                        ui,
                        &mut t.stretch,
                        tr("Effect lettering (stretches)"),
                    )
                    .changed();
                }
                track_part(ui, &mut o.track, true, &mut line);
                section(ui, "Look");
                if ui
                    .button(tr("Change the look…"))
                    .on_hover_text(tr(
                        "Choose ready or your own letters on the left. The words stay",
                    ))
                    .clicked()
                {
                    self.open_tab(Tab::Text);
                    self.text_part = 1;
                    self.swap = true;
                }
                let letter = t.letter(o.size);
                super::widgets::part(ui, tr("Outline"), |ui| {
                    slider(ui, "inner", &mut t.outline_w, 0.0..=5.0, " mm");
                    color(ui, "Inner outline colour", &mut t.outline);
                    slider(ui, "outer", &mut t.outline2_w, 0.0..=5.0, " mm");
                    color(ui, "Outer outline colour", &mut t.outline2);
                    super::widgets::tick(ui, &mut t.deco.hollow, tr("See-through letters"))
                        .on_hover_text(tr(
                            "Outlines only, so a big word does not hide the picture",
                        ));
                });
                let x = &mut t.deco;
                super::widgets::part(ui, tr("Filling"), |ui| {
                    if pick(ui, "filling", tr("Kind"), &Fill::ALL, &mut x.fill) && x.fill2 == WHITE
                    {
                        x.fill2 = t.text.color.map(|v| (v as f32 * 0.6) as u8);
                    }
                    if x.fill != Fill::Solid {
                        color(ui, "Second colour", &mut x.fill2);
                    }
                });
                super::widgets::part(ui, tr("Shadow and 3D"), |ui| {
                    if pick(ui, "depth", tr("Behind"), &Depth::ALL, &mut x.depth) {
                        (x.depth_color, x.depth_size) = match x.depth {
                            Depth::Block => {
                                (t.text.color.map(|v| (v as f32 * 0.5) as u8), letter * 0.15)
                            }
                            Depth::Glow => ([255, 214, 90], letter * 0.15),
                            _ => (BLACK, letter * 0.08),
                        };
                        x.depth_size = x.depth_size.max(0.3);
                    }
                    if x.depth != Depth::None {
                        slider(ui, "how far", &mut x.depth_size, 0.2..=20.0, " mm");
                        if x.depth != Depth::Glow {
                            slider(ui, "direction", &mut x.depth_dir, -180.0..=180.0, "°");
                        }
                        color(ui, "Colour behind", &mut x.depth_color);
                    }
                });
                super::widgets::part(ui, tr("Shape of the letters"), |ui| {
                    if o.track.is_none() {
                        pick(ui, "warp", tr("Bend"), &Warp::ALL, &mut x.warp);
                    }
                    if x.warp != Warp::None && o.track.is_none() {
                        slider(ui, "strength", &mut x.warp_k, -1.0..=1.0, "");
                    }
                    slider(ui, "uneven letters", &mut x.wild, 0.0..=1.0, "");
                    slider(ui, "frayed edges", &mut x.rough, 0.0..=1.0, "");
                    if (x.wild > 0.0 || x.rough > 0.0)
                        && ui
                            .button(tr("Draw again"))
                            .on_hover_text(tr("Other random letters"))
                            .clicked()
                    {
                        x.seed = x.seed.wrapping_mul(31).wrapping_add(17) % 9973;
                    }
                    if t.stretch {
                        slider(ui, "arc", &mut t.arc, -1.0..=1.0, "");
                        slider(ui, "letters grow", &mut t.grow, -1.0..=1.0, "");
                        slider(ui, "slant", &mut t.slant, -40.0..=40.0, "°");
                        super::widgets::tick(ui, &mut t.burst, tr("Burst behind"));
                        if t.burst {
                            color(ui, "Burst colour", &mut t.burst_color);
                        }
                    }
                });
                super::widgets::part(ui, tr("Save the look"), |ui| {
                    ui.horizontal(|ui| {
                        let name = &mut self.look_name;
                        ui.add(egui::TextEdit::singleline(name).hint_text(tr("Name of the look")).desired_width(128.0));
                        if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Save"))).on_hover_text(tr("It will wait in the Text tab, in every comic. The same name replaces the old one")).clicked() {
                            save_text = Some((std::mem::take(name).trim().to_string(), Letters { obj: TextObj { fit: None, ..t.clone() }, size: o.track.as_ref().map_or(o.size, |x| x.home) }));
                        }
                    });
                });
            }
            Kind::Image(i) => {
                if let Some(a) = self.store.get(&i.asset) {
                    ui.label(tr(&a.name));
                    ui.label(
                        RichText::new(tf("Licence: {}", &[&tr(&a.license)]))
                            .size(12.0)
                            .color(theme::muted()),
                    );
                    if a.source.starts_with("https://") {
                        ui.hyperlink_to(RichText::new(tr("Source page")).size(12.0), &a.source);
                    }
                    let mut mode = if i.tile.is_some() { 2 } else { i.fill as u8 };
                    let all = [
                        (0u8, tr("Free")),
                        (1, tr("Fills the panel")),
                        (2, tr("Tiles")),
                    ];
                    if owner.is_some()
                        && o.track.is_none()
                        && pick(ui, "mode", tr("Fit mode"), &all, &mut mode)
                    {
                        // Rotation moves from the picture to the object and back.
                        let was = if i.fill { i.turn } else { o.rot };
                        i.fill = mode == 1;
                        (i.turn, o.rot) = if i.fill {
                            (was, 0.0)
                        } else if mode == 0 {
                            (0.0, was)
                        } else {
                            (i.turn, 0.0)
                        };
                        i.tile = (mode == 2).then_some(30.0);
                        if mode == 0 {
                            let k = (o.size[0] * 0.6 / a.w).min(o.size[1] * 0.6 / a.h);
                            o.size = [a.w * k, a.h * k];
                        }
                    }
                    if ui
                        .button(tr("Replace image…"))
                        .on_hover_text(tr("The new image gets the same place, zoom and photo look"))
                        .clicked()
                        && let Some(f) = super::ask(|| {
                            rfd::FileDialog::new()
                                .add_filter(
                                    tr("Images"),
                                    &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg"],
                                )
                                .pick_file()
                        })
                    {
                        let name = f
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let new = std::fs::read(&f)
                            .map_err(anyhow::Error::from)
                            .and_then(|d| {
                                self.store.import(
                                    &name,
                                    d,
                                    tr("Own file"),
                                    &tf(
                                        "file {}",
                                        &[&f.file_name().unwrap_or_default().to_string_lossy()],
                                    ),
                                    "",
                                )
                            });
                        match new {
                            Ok(new) => {
                                let _ = self.library.add(&new);
                                // The same width, the height follows the new proportions.
                                let size = o.track.as_mut().map_or(&mut o.size, |t| &mut t.home);
                                size[1] = size[0] * new.h / new.w.max(0.001);
                                (i.asset, i.origin) = (new.id.clone(), None);
                                i.recolor.clear();
                                o.name = new.name.clone();
                                if new.ext == "svg" {
                                    i.photo = Default::default();
                                } else if i.photo != Default::default() {
                                    // The look is computed again from the new photo.
                                    let want = std::mem::take(&mut i.photo);
                                    ui.data_mut(|d| {
                                        d.insert_temp(
                                            egui::Id::unique(("photo-look", orig.id)),
                                            want,
                                        )
                                    });
                                }
                            }
                            Err(e) => self.fail(format!("{name}: {e:#}")),
                        }
                    }
                    track_part(ui, &mut o.track, false, &mut line);
                    if let Some(t) = &mut i.tile {
                        slider(ui, "tile width", t, 3.0..=200.0, " mm");
                        slider(ui, "rotation", &mut i.turn, -180.0..=180.0, "°");
                    } else if i.fill {
                        slider(ui, "zoom", &mut i.zoom, 1.0..=12.0, "×");
                        slider(ui, "rotation", &mut i.turn, -180.0..=180.0, "°");
                        ui.label(RichText::new(tr("When the panel changes shape, the image reframes itself around the chosen point. Drag the image to choose it.")).size(12.0).color(theme::muted()));
                        if ui
                            .button(tr("Centre on the subject"))
                            .on_hover_text(tr(
                                "Looks for figures and contrast, without the internet",
                            ))
                            .clicked()
                        {
                            i.focus = a.focus;
                        }
                    }
                    if a.ext != "svg" {
                        section(ui, "Photo to comic");
                        // The choice waits next to the project and enters it with the finished image,
                        // so it is undone in one step.
                        let key = egui::Id::unique(("photo-look", orig.id));
                        let job = self
                            .photo_jobs
                            .iter()
                            .find(|j| j.id == orig.id)
                            .map(|j| j.want);
                        let held = ui.data(|d| d.get_temp::<Photo>(key));
                        let shown = held.or(job).unwrap_or(i.photo);
                        let mut want = shown;
                        ui.horizontal_wrapped(|ui| {
                            for (v, n) in PhotoLook::ALL {
                                if super::widgets::chip(ui, want.look == v, tr(n)).clicked() {
                                    want.look = v;
                                }
                            }
                        });
                        super::widgets::tick(ui, &mut want.cut, tr("Remove background"))
                            .on_hover_text(tr(
                                "Works best with a plain background: a wall, sky or paper",
                            ));
                        if want.cut {
                            let mut v = want.reach * 100.0;
                            slider(ui, "how much to remove", &mut v, 0.0..=100.0, " %");
                            want.reach = v / 100.0;
                        }
                        // The photo is computed only after the slider is released.
                        let wait = want != shown || held.is_some();
                        let ready = wait && !ui.input(|s| s.pointer.any_down());
                        ui.data_mut(|d| {
                            if wait && !ready {
                                d.insert_temp(key, want);
                            } else {
                                d.remove::<Photo>(key);
                            }
                        });
                        if ready {
                            self.photo_jobs.retain(|j| j.id != orig.id);
                            let from = i.origin.clone().unwrap_or_else(|| i.asset.clone());
                            if want.look == PhotoLook::Plain && !want.cut {
                                (i.asset, i.origin, i.photo) = (from, None, want);
                            } else {
                                let (store, src, ctx) =
                                    (self.store.clone(), from.clone(), ui.ctx().clone());
                                let job = online::spawn(
                                    move || ctx.request_repaint(),
                                    move || store.restyle(&src, want),
                                );
                                self.photo_jobs.push(PhotoJob {
                                    id: orig.id,
                                    from,
                                    want,
                                    job,
                                });
                            }
                        }
                        if self.photo_jobs.iter().any(|j| j.id == orig.id) {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(tr("Changing the photo…"));
                            });
                        }
                    }
                    if a.ext == "svg" {
                        let cols = crate::render::svg_colors(&a.data);
                        if !cols.is_empty() {
                            section(ui, "Colours");
                            let mut bare = i.recolor.contains_key(crate::render::LINES);
                            let can = self.store.sketchable(&i.asset);
                            if can
                                && super::widgets::tick(ui, &mut bare, tr("Outlines only"))
                                    .on_hover_text(tr(
                                        "Black lines on white, as in a colouring book",
                                    ))
                                    .changed()
                            {
                                i.recolor.clear();
                                if bare {
                                    i.recolor.insert(crate::render::LINES.into(), "1".into());
                                }
                            }
                            ui.horizontal_wrapped(|ui| {
                                for c in cols.iter().take(if bare { 0 } else { 14 }) {
                                    let cur = i.recolor.get(c).unwrap_or(c);
                                    let v = u32::from_str_radix(&cur[1..], 16).unwrap_or(0);
                                    let mut rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
                                    if super::widgets::palette(ui, &mut rgb) {
                                        i.recolor.insert(c.clone(), assets::hex(rgb));
                                    }
                                }
                            });
                            if !bare
                                && !i.recolor.is_empty()
                                && ui.button(tr("Restore colours")).clicked()
                            {
                                i.recolor.clear();
                            }
                        }
                    }
                }
            }
            Kind::Character(_) => {
                // Turning into an animal changes the size too, so the whole object is dressed at the end.
                let Kind::Character(mut spec) = o.kind.clone() else {
                    unreachable!()
                };
                let c = &mut spec;
                let home = owner
                    .and_then(|k| self.page().panel(k))
                    .map_or(self.page().safe(), |k| k.bbox());
                ui.horizontal(|ui| {
                    super::widgets::field(ui, "Shot");
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().button_padding.x = 7.0;
                    for (n, t) in [
                        (tr("Close-up"), Shot::Face),
                        (tr("Waist up"), Shot::Bust),
                        (tr("Whole"), Shot::Whole),
                    ] {
                        if ui
                            .button(n)
                            .on_hover_text(tr(
                                "Sets the size and place of the character in the panel",
                            ))
                            .clicked()
                        {
                            shot = Some((t, home));
                        }
                    }
                });
                self.quick_looks(ui, c);
                self.posing_part(ui, orig.id, c);
                if c.pet.as_ref().is_none_or(|p| p.human)
                    && ui
                        .button(tr("3D version"))
                        .on_hover_text(tr("The same character as a figure that can be turned"))
                        .clicked()
                {
                    flat = true;
                }
                side::person_editor(ui, c, "p");
                super::widgets::tick(ui, &mut self.alike, tr("Change matching characters too"))
                    .on_hover_text(tr(
                        "Clothes, hair and colours change in the whole comic. Faces and poses stay",
                    ));
                self.hero_part(ui, &mut spec);
                self.save_person(ui, &spec, true);
                o.dress(spec);
            }
            Kind::Stroke(s) if !s.area.is_empty() => {
                color(ui, "Colour", &mut s.color);
            }
            Kind::Stroke(s) if s.row.is_some() => {
                let was = s.clone();
                thing = super::things::row_inspector(ui, s);
                // Counting the frame again would change its last digits, and that is a change
                // of the project: a step to undo in every frame.
                if *s != was {
                    o.fit_row();
                }
            }
            Kind::Stroke(s) => {
                pick(ui, "nib", tr("Brush"), &Nib::ALL, &mut s.nib);
                slider(ui, "Thickness", &mut s.width, 0.1..=12.0, " mm");
                color(ui, "Colour", &mut s.color);
                if s.nib == Nib::Pen {
                    super::widgets::tick(ui, &mut s.taper, tr("Tapered ends"));
                }
                if s.pts.len() > 1
                    && ui
                        .button(tr("Make it a row of things"))
                        .on_hover_text(tr(
                            "A wall, a forest, a crowd or a chain goes along this line",
                        ))
                        .clicked()
                {
                    thing = Some(super::things::Act::Dress);
                }
            }
            Kind::Solid(s) => {
                let mut new = s.clone();
                if let Some(who) = &s.who {
                    use crate::solid::Style;
                    section(ui, "Kind of drawing");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                        for (style, name) in Style::ALL {
                            if super::widgets::chip(ui, new.style == *style, tr(name)).clicked() {
                                new.style = *style;
                            }
                        }
                    });
                    let mut c = s.shown().unwrap_or_else(|| (**who).clone());
                    c.outline = new.style == Style::Contour;
                    let was = c.clone();
                    if new.style == Style::Contour {
                        super::widgets::tick(ui, &mut c.ink, tr("Dark hair and clothes black"));
                    }
                    self.quick_looks(ui, &mut c);
                    self.posing_space(ui, orig.id, &mut new);
                    side::person_editor(ui, &mut c, "p");
                    if c != was {
                        new.choose(&was, c);
                    } else if let Some(w) = &mut new.who {
                        w.outline = c.outline;
                    }
                    if ui
                        .button(tr("Flat character"))
                        .on_hover_text(tr("Back to the flat drawing, in its own pose"))
                        .clicked()
                    {
                        flat = true;
                    }
                } else if s.has_joints() {
                    self.posing_space(ui, orig.id, &mut new);
                }
                solid_props(ui, &mut new);
                if ui.button(tr("Draw over it")).on_hover_text(tr("The figure goes to the Sketch layer, half see-through, and is not exported. You draw on the Ink layer")).clicked() {
                    under = true;
                }
                o.reshape(new);
            }
            Kind::Tone(t) => {
                pick(ui, "kind", tr("Kind"), &ToneKind::ALL, &mut t.kind);
                if t.kind == ToneKind::Focus {
                    slider(ui, "ray spacing", &mut t.pitch, 0.6..=60.0, "");
                } else {
                    slider(ui, "dot spacing", &mut t.pitch, 0.4..=8.0, " mm");
                    if t.is_screen() {
                        ui.horizontal(|ui| {
                            let mut lpi = t.lpi().round();
                            if ui.add(egui::DragValue::new(&mut lpi).range(4.0..=63.0).max_decimals(0)).changed() {
                                t.pitch = 25.4 / lpi;
                            }
                            ui.label(tr("lines per inch")).on_hover_text(tr("This is how print shops give tone density. Manga usually has 50–60"));
                        });
                    }
                }
                match t.kind {
                    ToneKind::Focus => {
                        ui.label(
                            RichText::new(tr(
                                "Drag the blue dot on the page to where the rays should start.",
                            ))
                            .size(12.0)
                            .color(theme::muted()),
                        );
                        slider(ui, "empty middle", &mut t.from, -0.3..=0.8, "");
                        slider(ui, "line weight", &mut t.to, 0.03..=1.0, "");
                        let y = &mut t.rays;
                        slider(ui, "length", &mut y.reach, 0.1..=1.0, "");
                        slider(ui, "roughness", &mut y.rough, 0.0..=0.8, "");
                        slider(ui, "twist", &mut y.bend, -1.0..=1.0, "");
                        pick(ui, "made-of", tr("Made of"), &Stamp::ALL, &mut y.stamp);
                        if y.stamp == Stamp::Line {
                            pick(ui, "ends", tr("Ends"), &Taper::ALL, &mut y.taper);
                        }
                        super::widgets::tick(ui, &mut y.dots, tr("Made of dots"));
                        ui.add(
                            egui::Slider::new(&mut y.group, 0..=20).text(tr("lines in a group")),
                        );
                        if y.group > 0 {
                            ui.add(
                                egui::Slider::new(&mut y.gap, 1..=20)
                                    .text(tr("gap between groups")),
                            );
                        }
                        ui.add(
                            egui::Slider::new(&mut y.jags, 0..=40).text(tr("teeth in the middle")),
                        );
                        if y.jags > 0 {
                            slider(ui, "tooth height", &mut y.jag, 0.05..=0.9, "");
                        }
                        pick(
                            ui,
                            "middle",
                            tr("Middle shape"),
                            &[
                                (0, tr("Oval")),
                                (3, tr("Triangle")),
                                (4, tr("Diamond")),
                                (5, tr("Pentagon")),
                                (6, tr("Hexagon")),
                            ],
                            &mut y.sides,
                        );
                        let mut filled = y.ground.is_some();
                        super::widgets::tick(ui, &mut filled, tr("Coloured middle"));
                        y.ground = filled.then_some(y.ground.unwrap_or(WHITE));
                        if let Some(g) = &mut y.ground {
                            color(ui, "Middle colour", g);
                        }
                    }
                    ToneKind::Speed => {
                        slider(ui, "length", &mut t.from, 0.0..=1.0, "");
                        slider(ui, "line thickness", &mut t.to, 0.05..=1.5, "");
                        slider(ui, "direction", &mut t.angle, -180.0..=180.0, "°");
                    }
                    _ => {
                        slider(ui, "darkness from", &mut t.from, 0.0..=1.0, "");
                        slider(ui, "darkness to", &mut t.to, 0.0..=1.0, "");
                        slider(ui, "fade direction", &mut t.grad_angle, 0.0..=360.0, "°");
                        slider(ui, "dot angle", &mut t.angle, 0.0..=90.0, "°");
                    }
                }
                color(ui, "Colour", &mut t.color);
                if !t.area.is_empty() && ui.button(tr("Stretch over the whole panel")).clicked() {
                    t.area.clear();
                }
            }
        }

        if let Some(k) = owner.filter(|_| o.fills_panel())
            && ui
                .button(tr("Change the panel’s border and shape"))
                .clicked()
        {
            self.select_object(None);
            self.panels = vec![k];
            self.tab = Tab::Panels;
        }
        let rare = matches!(o.kind, Kind::Character(_) | Kind::Bubble(_));
        super::widgets::fold(ui, "Position and actions", !rare, |ui| {
            if owner.is_some() && !o.fills_panel() {
                pick(ui, "border", tr("Border"), &Pop::ALL, &mut o.pop);
                if o.pop == Pop::None && ui.button(tr("Break the frame!")).clicked() {
                    o.pop = Pop::Full;
                }
                if o.pop == Pop::Part {
                    spots(ui, &mut o);
                }
            }
            let mut pc = o.opacity * 100.0;
            if slider(ui, "opacity", &mut pc, 0.0..=100.0, "%") {
                o.opacity = pc / 100.0;
            }
            // Only where it changes something: not on photos, tones and plain lettering.
            let can = match &o.kind {
                Kind::Tone(_) => false,
                Kind::Image(i) => self.store.sketchable(&i.asset),
                Kind::Text(t) => t.stretch,
                _ => true,
            };
            if can {
                super::widgets::sketch_box(ui, &mut o.sketch, false);
            }
            if !o.fills_panel() {
                slider(ui, "rotation", &mut o.rot, -180.0..=180.0, "°");
            }
            if matches!(
                o.kind,
                Kind::Image(_) | Kind::Character(_) | Kind::Stroke(_) | Kind::Solid(_)
            ) {
                super::widgets::tick(ui, &mut o.flip, tr("Mirror image"));
            }
            super::widgets::tick(ui, &mut o.locked, tr("Locked"));
            ui.horizontal(|ui| {
                if ui
                    .button(tr("Bring to front"))
                    .on_hover_text(tr(
                        "Within its own layer. Balloons always lie above characters",
                    ))
                    .clicked()
                {
                    order = Some(true);
                }
                if ui.button(tr("Send to back")).clicked() {
                    order = Some(false);
                }
            });
            ui.horizontal(|ui| {
                dup = ui.button(tr("Duplicate")).clicked();
                gone = ui.button(tr("Delete")).clicked();
            });
        });
        if flat {
            o.change_space();
        }
        if let Some((s, home)) = shot {
            aim::frame(&mut o, s, home);
        }
        if fit {
            self.retext(o.clone());
            o = self.page().object(orig.id).cloned().unwrap_or(o);
        }
        if let (Kind::Character(a), Kind::Character(b)) = (&orig.kind, &o.kind)
            && self.alike
            && a != b
        {
            let bare = |c: &assets::CharSpec| assets::CharSpec {
                pose: a.pose,
                face: a.face,
                view: a.view,
                blush: a.blush,
                sweat: a.sweat,
                free: None,
                pet: c.pet.clone().map(|p| crate::pets::Pet {
                    stance: crate::pets::Stance::Sit,
                    ..p
                }),
                ..c.clone()
            };
            let (old, new) = (bare(a), b.clone());
            for x in self
                .project
                .pages
                .iter_mut()
                .flat_map(|p| p.all_objects_mut())
            {
                if let Kind::Character(c) = &x.kind
                    && bare(c) == old
                {
                    let c = c.posed_as(&new);
                    x.dress(c);
                }
            }
        }
        if let (Kind::Bubble(a), Kind::Bubble(b)) = (&orig.kind, &o.kind) {
            let look = |b: &BubbleObj| {
                (
                    b.text.font.clone(),
                    b.text.size_pt,
                    b.text.caps,
                    b.text.line_h,
                )
            };
            if look(a) != look(b) && !matches!(b.shape, BubbleShape::Shout | BubbleShape::Flash) {
                self.last_text = Some(look(b));
            }
        }
        // What is locked can only be unlocked, shown or hidden.
        if o != orig && self.page().fixed(orig.id) {
            let only = Object {
                locked: o.locked,
                visible: o.visible,
                ..orig.clone()
            };
            if o != only {
                self.say(super::multi::LOCKED);
                o = only;
            }
        }
        if o != orig
            && let Some(x) = self.page_mut().object_mut(orig.id)
        {
            *x = o.clone();
            self.share_look(&orig, &o);
        }
        if self.tab != Tab::Draw
            && self
                .page()
                .object(orig.id)
                .is_some_and(|x| x.is_line() && !self.page().fixed(x.id))
        {
            self.nodes_part(ui, orig.id);
        }
        if under {
            self.draw_over(orig.id);
        }
        if let Some(act) = thing {
            self.thing_act(orig.id, act);
        }
        if let Some(top) = order
            && let Some((v, i)) = self.page_mut().siblings_mut(orig.id)
        {
            let x = v.remove(i);
            if top { v.push(x) } else { v.insert(0, x) }
        }
        if join && !self.join_bubble(orig.id) {
            self.fail("There is no other balloon in this panel");
        }
        if press {
            self.press_balloon();
        }
        if let Some(i) = away {
            aim::send_away(self.page_mut(), orig.id, i);
        }
        match line {
            Some(LineAct::Draw) => self.take_line_pen(LinePen::For(orig.id)),
            Some(LineAct::Ready(i)) => self.ready_line(orig.id, i),
            Some(LineAct::Turn) => {
                if let Some(x) = self.page_mut().object_mut(orig.id) {
                    let mut p = x.track_points();
                    p.reverse();
                    x.set_track_points(&p);
                }
            }
            Some(LineAct::Leave) => {
                if let Some(x) = self.page_mut().object_mut(orig.id) {
                    x.leave_track();
                    refit(x);
                }
            }
            None => {}
        }
        if let Some((name, like)) = save_text {
            match self.library.add_letters(&name, like) {
                Ok(()) => self.say(tf("Look {name} saved", &[&name])),
                Err(e) => self.fail(tf("Could not save the look: {e:#}", &[&format!("{:#}", e)])),
            }
        }
        if let Some((name, like)) = save {
            match self.library.add_balloon(&name, like) {
                Ok(()) => self.say(tf("Look {name} saved", &[&name])),
                Err(e) => self.fail(tf("Could not save the look: {e:#}", &[&format!("{:#}", e)])),
            }
        }
        if let Some(who) = whole {
            self.join_voice(orig.id, who);
        }
        if let Some((like, all)) = restyle {
            let n = self.restyle_bubbles(&like, all);
            self.say(tf("Balloons changed: {n}", &[&n]));
        }
        if dup {
            self.duplicate(&o, 5.0);
        }
        if gone {
            self.delete_selection();
        }
    }

    /// A figure becomes a guide to draw over.
    fn draw_over(&mut self, id: u64) {
        let page = self.page_mut();
        let owner = page.owner(id);
        let Some((v, i)) = page.siblings_mut(id) else {
            return;
        };
        let mut o = v.remove(i);
        o.opacity = 0.45;
        page.insert(owner, L_SKETCH, o);
        self.select_object(None);
        self.panels = owner.into_iter().collect();
        self.open_tab(Tab::Draw);
        (self.brush.tool, self.brush.layer) = (Tool::Pen, L_INK.into());
        self.say("The figure is on the Sketch layer. Draw over it, it will not be exported");
    }

    /// Joined balloons are drawn as one shape, so a change of the look of one changes them all.
    pub fn share_look(&mut self, old: &Object, new: &Object) {
        fn look(o: &Object) -> Option<(BubbleObj, f32, Option<Sketch>)> {
            let Kind::Bubble(b) = &o.kind else {
                return None;
            };
            // Only what the whole group has in common.
            (b.link != 0).then(|| {
                let c = BubbleObj {
                    link: b.link,
                    fill: b.fill,
                    stroke: b.stroke,
                    stroke_w: b.stroke_w,
                    aura: b.aura,
                    aura_color: b.aura_color,
                    aura_size: b.aura_size,
                    neck: b.neck,
                    neck_bend: b.neck_bend,
                    ..BubbleObj::new(BubbleShape::Oval, "")
                };
                (c, o.opacity, o.sketch.clone())
            })
        }
        let (Some(a), Some(b)) = (look(old), look(new)) else {
            return;
        };
        if a == b || a.0.link != b.0.link {
            return;
        }
        let Some((v, _)) = self.page_mut().siblings_mut(new.id) else {
            return;
        };
        for o in v.iter_mut() {
            if let Kind::Bubble(x) = &mut o.kind
                && x.link == b.0.link
            {
                (x.fill, x.stroke, x.stroke_w) = (b.0.fill, b.0.stroke, b.0.stroke_w);
                (x.aura, x.aura_color, x.aura_size) = (b.0.aura, b.0.aura_color, b.0.aura_size);
                (x.neck, x.neck_bend) = (b.0.neck, b.0.neck_bend);
                (o.opacity, o.sketch) = (b.1, b.2.clone());
            }
        }
    }

    /// Balloons in the layer of balloon `id` whose tail follows the given character.
    fn voices(&self, id: u64, who: u64) -> Vec<u64> {
        let p = self.page();
        let all = p
            .panels
            .iter()
            .flat_map(|k| &k.layers)
            .map(|l| &l.objects)
            .chain([&p.objects])
            .find(|v| v.iter().any(|o| o.id == id));
        all.into_iter()
            .flatten()
            .filter(|o| matches!(&o.kind, Kind::Bubble(b) if b.tails.iter().any(|t| t.to == who)))
            .map(|o| o.id)
            .collect()
    }

    /// Joins all balloons of one character: in reading order, with one tail from the nearest of them.
    pub fn join_voice(&mut self, id: u64, who: u64) {
        let ids = self.voices(id, who);
        let Some(goal) = self.page().object(who).map(|o| o.pos) else {
            return;
        };
        let Some((v, _)) = self.page_mut().siblings_mut(id) else {
            return;
        };
        // The group is drawn as a chain, so the order in the layer matters.
        let mut group: Vec<(usize, Object)> = v
            .iter()
            .enumerate()
            .filter(|(_, o)| ids.contains(&o.id))
            .map(|(i, o)| (i, o.clone()))
            .collect();
        if group.len() < 2 {
            return;
        }
        let places: Vec<usize> = group.iter().map(|g| g.0).collect();
        group.sort_by(|a, b| a.1.pos[1].total_cmp(&b.1.pos[1]));
        let far = |o: &Object| (o.pos[0] - goal[0]).hypot(o.pos[1] - goal[1]);
        let near = group
            .iter()
            .min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))
            .map(|g| g.1.id);
        for (i, (_, mut o)) in places.into_iter().zip(group) {
            if let Kind::Bubble(b) = &mut o.kind {
                b.link = id;
                if Some(o.id) != near {
                    b.tails.retain(|t| t.to != who);
                }
            }
            v[i] = o;
        }
    }

    /// Joins the balloon with the nearest balloon of the same layer it is not joined with yet.
    fn join_bubble(&mut self, id: u64) -> bool {
        let Some((v, i)) = self.page_mut().siblings_mut(id) else {
            return false;
        };
        let at = v[i].pos;
        let Kind::Bubble(BubbleObj { link: mine, .. }) = v[i].kind else {
            return false;
        };
        let link = |o: &Object| {
            if let Kind::Bubble(b) = &o.kind {
                Some(b.link)
            } else {
                None
            }
        };
        let far = |o: &Object| (o.pos[0] - at[0]).hypot(o.pos[1] - at[1]);
        let near = v
            .iter()
            .enumerate()
            .filter(|(j, o)| *j != i && link(o).is_some_and(|l| l == 0 || l != mine))
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map(|x| x.0);
        let Some(j) = near else { return false };
        let theirs = link(&v[j]).unwrap_or(0);
        // Two existing groups melt into one.
        let to = if mine != 0 {
            mine
        } else if theirs != 0 {
            theirs
        } else {
            id
        };
        for (k, o) in v.iter_mut().enumerate() {
            if let Kind::Bubble(b) = &mut o.kind
                && (k == i || k == j || (b.link != 0 && b.link == theirs))
            {
                b.link = to;
            }
        }
        true
    }

    /// Ready borders as pictures; a clicked one changes the given panel.
    pub fn frame_cards(&mut self, ui: &mut Ui, k: &mut Panel) {
        // A few of the most common first, the rest after a click.
        let shown = more_or_fewer(ui, "borders", 4, FRAMES.len());
        self.cards(ui, 70.0, 80.0, shown, |s, ui, i, size| {
            let f = &FRAMES[i];
            let t = s.thumb_panel(ui.ctx(), &format!("border{i}"), || {
                let mut q = Panel::new(crate::model::Rect::new(5.0, 5.0, 41.0, 31.0).poly());
                (q.border, q.border_w, q.radius, q.border_color, q.fill) =
                    (f.border, f.w, f.radius * 0.6, f.color, Some(WHITE));
                (q, [46.0, 36.0])
            });
            let on = (k.border, k.border_w, k.radius, k.border_color)
                == (f.border, f.w, f.radius, f.color);
            if super::widgets::card(ui, size, t.as_ref(), f.name, on).clicked() {
                (k.border, k.border_w, k.radius, k.border_color) =
                    (f.border, f.w, f.radius, f.color);
            }
        });
        more_button(ui, "borders", 4, FRAMES.len());
    }

    /// Panel shapes as pictures; returns the name of the clicked one.
    /// Only the first `few` of them before a click on "More".
    pub fn shape_cards(&mut self, ui: &mut Ui, cur: &str, few: usize) -> Option<&'static str> {
        let mut out = None;
        let n = more_or_fewer(ui, "shapes", few, geom::SHAPES.len());
        self.cards(ui, 70.0, 80.0, n, |s, ui, i, size| {
            let t = s.thumb_panel(ui.ctx(), &format!("shape{i}"), || {
                let mut q = Panel::new(geom::shape(
                    geom::SHAPES[i],
                    crate::model::Rect::new(4.0, 3.0, 42.0, 33.0),
                ));
                (q.border_w, q.fill) = (1.0, Some([253, 226, 218]));
                (q, [46.0, 36.0])
            });
            if super::widgets::card(
                ui,
                size,
                t.as_ref(),
                geom::SHAPES[i],
                cur == geom::SHAPES[i],
            )
            .clicked()
            {
                out = Some(geom::SHAPES[i]);
            }
        });
        more_button(ui, "shapes", few, geom::SHAPES.len());
        out
    }

    fn panel_props(&mut self, ui: &mut Ui) {
        let ids = self.panels.clone();
        let n = ids.len();
        title(
            ui,
            &if n == 1 {
                tr("Panel").into()
            } else {
                tf("Selected panels: {n}", &[&n])
            },
            "",
        );
        let Some(first) = self.page().panel(ids[0]).cloned() else {
            self.panels.clear();
            return;
        };
        let b = first.bbox();
        if n == 1 {
            ui.horizontal(|ui| {
                let (mut w, mut h) = (b.w(), b.h());
                let drag = |ui: &mut Ui, v: &mut f32| {
                    ui.add(
                        egui::DragValue::new(v)
                            .speed(0.5)
                            .range(10.0..=5000.0)
                            .suffix(" mm")
                            .custom_formatter(super::widgets::number)
                            .custom_parser(|t| t.replace(',', ".").parse().ok()),
                    )
                    .changed()
                };
                super::widgets::field(ui, "size");
                let mut on = drag(ui, &mut w);
                on |= drag(ui, &mut h);
                if on {
                    let orig = self.page().panels.clone();
                    self.scale_panel(&orig, first.id, 2, [w - b.w(), h - b.h()]);
                }
            });
        }
        super::widgets::fold(ui, "Shape", true, |ui| {
            if let Some(s) = self.shape_cards(ui, "", 4) {
                self.give_shape(&ids, s);
            }
        });
        let mut k = first.clone();
        let (mut here, mut all) = (false, false);
        super::widgets::fold(ui, "Border", true, |ui| {
            self.frame_cards(ui, &mut k);
            slider(ui, "line weight", &mut k.border_w, 0.0..=5.0, " mm");
            super::widgets::part(ui, tr("More about the border"), |ui| {
                pick(ui, "style", tr("Style"), &Border::ALL, &mut k.border);
                slider(ui, "rounding", &mut k.radius, 0.0..=30.0, " mm");
                color(ui, "Border colour", &mut k.border_color);
                here = ui.button(tr("This border on the whole page")).clicked();
                all = ui.button(tr("This border on all pages")).clicked();
            });
        });
        super::widgets::fold(ui, "Panel background", false, |ui| {
            let mut filled = k.fill.is_some();
            super::widgets::tick(ui, &mut filled, tr("Filled with colour"));
            k.fill = filled.then_some(k.fill.unwrap_or(WHITE));
            if let Some(c) = &mut k.fill {
                color(ui, "Colour", c);
            }
        });
        super::widgets::fold(ui, "Look", false, |ui| {
            super::widgets::sketch_box(ui, &mut k.sketch, true);
            if k.sketch != first.sketch {
                for id in &ids {
                    if let Some(p) = self.page_mut().panel_mut(*id) {
                        Sketch::carry(&first.sketch, &k.sketch, &mut p.sketch);
                    }
                }
            }
            let here = ui.button(tr("This look on the whole page")).clicked();
            let all = ui.button(tr("This look on all pages")).clicked();
            if here || all {
                let now = self.page;
                for p in self
                    .project
                    .pages
                    .iter_mut()
                    .enumerate()
                    .filter(|(i, _)| all || *i == now)
                    .flat_map(|(_, p)| &mut p.panels)
                {
                    p.sketch = k.sketch.clone();
                }
            }
        });
        let look = |k: &Panel| (k.border, k.border_w, k.radius, k.border_color, k.fill);
        if look(&k) != look(&first) {
            for id in &ids {
                if let Some(p) = self.page_mut().panel_mut(*id) {
                    (p.border, p.border_w, p.radius, p.border_color, p.fill) = look(&k);
                }
            }
        }
        if here || all {
            let now = self.page;
            for p in self
                .project
                .pages
                .iter_mut()
                .enumerate()
                .filter(|(i, _)| all || *i == now)
                .flat_map(|(_, p)| &mut p.panels)
            {
                (p.border, p.border_w, p.radius, p.border_color) =
                    (k.border, k.border_w, k.radius, k.border_color);
            }
        }
        if n == 1 {
            self.effect_list(ui, &first);
        }
        if self.page().kind == PageKind::Print {
            super::widgets::fold(ui, "Panel to the paper edge", false, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut go = vec![];
                    for (d, name) in geom::SIDES {
                        if ui.button(tr(name)).clicked() {
                            go.push(d);
                        }
                    }
                    if ui.button(tr("All")).clicked() {
                        go.extend(geom::SIDES.map(|s| s.0));
                    }
                    for d in go {
                        for id in &ids {
                            geom::extend_to_bleed(self.page_mut(), *id, d);
                        }
                    }
                })
            });
        }
        if n == 1 && self.page().kind == PageKind::Webtoon {
            section(ui, "Pacing");
            let above = self
                .page()
                .panels
                .iter()
                .filter(|p| p.id != first.id)
                .map(|p| p.bbox().y1)
                .filter(|y| *y <= b.y0 + 0.01)
                .fold(0.0, f32::max);
            let mut gap = b.y0 - above;
            if slider(ui, "gap above the panel", &mut gap, 0.0..=200.0, " mm") {
                aim::make_room(self.page_mut(), b.y0, gap - (b.y0 - above));
            }
        }
        if n == 1 {
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("Shift and click selects several panels at once."))
                    .size(12.0)
                    .color(theme::muted()),
            );
        }
    }

    /// What can be done with the selected panels, for the bar beside them.
    pub fn panel_actions(&mut self, ui: &mut Ui) {
        let ids = self.panels.clone();
        let n = ids.len();
        let Some(first) = ids.first().and_then(|id| self.page().panel(*id)).cloned() else {
            return;
        };
        if n == 1
            && ui
                .button(tr("Duplicate"))
                .on_hover_text(tr("A copy of the panel with everything in it"))
                .clicked()
        {
            self.duplicate_panel(&first);
        }
        if n == 1 {
            ui.menu_button(tr("Add beside"), |ui| {
                for (name, after) in [(tr("Panel before"), false), (tr("Panel after"), true)] {
                    if ui.button(name).on_hover_text(tr("An empty panel next to it. On an A4 page they share the space; a strip gets longer")).clicked() {
                        self.insert_panel(first.id, after);
                    }
                }
            });
        }
        if n > 1 && ui.button(tr("Merge panels")).clicked() {
            self.merge_panels(&ids);
        }
        if self.tab != Tab::Panels
            && ui
                .button(tr("Border and shape"))
                .on_hover_text(tr("Opens the Panels tab, where the layout can be changed"))
                .clicked()
        {
            self.open_tab(Tab::Panels);
        }
        ui.menu_button(tr("More"), |ui| {
            for (name, front) in [(tr("Bring to front"), true), (tr("Send to back"), false)] {
                if ui.button(name).on_hover_text(tr("Useful when one panel lies on another")).clicked() {
                    let p = self.page_mut();
                    let (mut mine, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut p.panels).into_iter().partition(|k| ids.contains(&k.id));
                    if front {
                        rest.append(&mut mine);
                        p.panels = rest;
                    } else {
                        mine.append(&mut rest);
                        p.panels = mine;
                    }
                }
            }
            if n == 1 && ui.button(tr("Episode thumbnail…")).on_hover_text(tr("Saves a 300×300 square of this panel for WEBTOON and Tapas, without balloons")).clicked() {
                self.save_thumb(&first);
            }
            ui.separator();
            if ui.button(tr("Clear panel")).clicked() {
                for id in &ids {
                    if let Some(p) = self.page_mut().panel_mut(*id) {
                        p.layers.iter_mut().for_each(|l| l.objects.clear());
                    }
                }
            }
            if n == 1 && self.page().kind == PageKind::Print && self.page().panels.len() > 1 && ui.button(tr("Delete and close the gap")).on_hover_text(tr("The neighbouring panels grow into the free space")).clicked() {
                self.give_place(ids[0]);
            }
        });
        // Outside the Panels tab the layout stays as it is.
        if self.tab == Tab::Panels {
            ui.separator();
            if ui
                .add(super::widgets::delete_button())
                .on_hover_text("Delete")
                .clicked()
            {
                self.delete_selection();
            }
        }
    }

    fn duplicate_panel(&mut self, first: &Panel) {
        let mut c = first.clone();
        aim::renew(&mut c);
        let b = first.bbox();
        let p = self.page_mut();
        if p.kind == PageKind::Webtoon {
            let d = b.h() + p.gutter_y;
            aim::make_room(p, b.y1, d);
            aim::shift(&mut c, [0.0, d]);
        } else {
            aim::shift(&mut c, [6.0, 6.0]);
        }
        self.panels = vec![c.id];
        let at = self
            .page()
            .panels
            .iter()
            .position(|k| k.id == first.id)
            .map_or(0, |i| i + 1);
        self.page_mut().panels.insert(at, c);
    }

    fn merge_panels(&mut self, ids: &[u64]) {
        if !geom::neighbours(self.page(), ids) {
            self.fail("Only neighbouring panels can be merged");
        } else if geom::joined(self.page(), ids).is_none() {
            self.fail("The merged panel would cover its neighbour. Select panels that together make a rectangle or an L");
        } else {
            let sizes = self.store.sizes();
            let lost = geom::merge(self.page_mut(), ids, &|a| sizes.get(a).copied());
            self.panels = vec![ids[0]];
            if lost > 0 {
                self.say(tf("The first selected panel kept its background. Backgrounds and tones lost: {lost}. Undo brings them back", &[&lost]));
            }
        }
    }

    /// Every effect and tone of the panel, the top one first.
    fn effect_list(&mut self, ui: &mut Ui, k: &Panel) {
        let list: Vec<Object> = k
            .layers
            .iter()
            .rev()
            .flat_map(|l| l.objects.iter().rev())
            .filter(|o| matches!(o.kind, Kind::Tone(_)))
            .cloned()
            .collect();
        if list.is_empty() && k.sketch.is_none() {
            return;
        }
        section(ui, "Effects in this panel");
        let (mut open, mut gone) = (None, None);
        for o in &list {
            let mini = self.mini(ui.ctx(), o);
            ui.push_id(o.id, |ui| {
                ui.horizontal(|ui| {
                    let mut seen = o.visible;
                    if super::side::toggle(
                        ui,
                        true,
                        &mut seen,
                        tr("Visible effect"),
                        tr("Hidden effect"),
                    ) && let Some(o) = self.page_mut().object_mut(o.id)
                    {
                        o.visible = seen;
                    }
                    super::widgets::small_picture(ui, mini.as_ref());
                    if ui
                        .add_sized(
                            egui::vec2(120.0, 32.0),
                            egui::Button::new(tr(o.title())).truncate(),
                        )
                        .on_hover_text(tr("Opens the settings of this effect"))
                        .clicked()
                    {
                        open = Some(o.id);
                    }
                    if ui
                        .add_enabled(!o.locked, egui::Button::new(tr("Delete")))
                        .clicked()
                    {
                        gone = Some(o.id);
                    }
                })
            });
        }
        if k.sketch.is_some() {
            ui.horizontal(|ui| {
                ui.add_space(32.0 + ui.spacing().item_spacing.x);
                super::widgets::small_picture(ui, None);
                ui.add_sized(
                    egui::vec2(120.0, 32.0),
                    egui::Label::new(tr("Drawn by hand")).truncate(),
                )
                .on_hover_text(tr("Its settings are under Look"));
                if ui.button(tr("Delete")).clicked()
                    && let Some(p) = self.page_mut().panel_mut(k.id)
                {
                    p.sketch = None;
                }
            });
        }
        if let Some(id) = gone
            && let Some(p) = self.page_mut().panel_mut(k.id)
        {
            p.layers
                .iter_mut()
                .for_each(|l| l.objects.retain(|o| o.id != id));
        }
        if let Some(id) = open {
            self.select_object(Some(id));
        }
    }

    fn save_thumb(&mut self, k: &Panel) {
        let name = tf("{} thumbnail.jpg", &[&file_name(&self.project.name)]);
        let Some(path) = ask(|| {
            rfd::FileDialog::new()
                .add_filter("JPG", &["jpg"])
                .set_file_name(name)
                .save_file()
        }) else {
            return;
        };
        match crate::export::thumb(&path, self.page(), k, &self.store) {
            Ok(()) => {
                self.say(tf("Thumbnail saved: {}", &[&path.display()]));
                self.export.saved = Some(path);
            }
            Err(e) => self.fail(format!("{e:#}")),
        }
    }

    /// Background colour changes along the strip.
    fn fade_props(&mut self, ui: &mut Ui) {
        section(ui, "Background changes colour");
        let middle = self.view.center[1];
        let p = self.page_mut();
        let mut rm = None;
        for (i, f) in p.fades.iter_mut().enumerate() {
            ui.push_id(("fade", i), |ui| {
                ui.horizontal(|ui| {
                    color(ui, "to this colour", &mut f.color);
                    if ui.button(tr("Delete")).clicked() {
                        rm = Some(i);
                    }
                });
                slider(ui, "from", &mut f.y, 0.0..=p.h, " mm");
                slider(ui, "fade length", &mut f.len, 0.0..=200.0, " mm");
            });
        }
        if let Some(i) = rm {
            p.fades.remove(i);
        }
        ui.horizontal_wrapped(|ui| {
            for (name, c) in [
                (tr("Night falls"), [22, 24, 52]),
                (tr("Day breaks"), WHITE),
                (tr("Memory"), [244, 232, 208]),
                (tr("Horror"), [70, 10, 16]),
            ] {
                if ui
                    .button(name)
                    .on_hover_text(tr("Starts at the place in the middle of the screen"))
                    .clicked()
                {
                    p.fades.push(crate::model::Fade {
                        y: middle.clamp(0.0, p.h),
                        len: 40.0,
                        color: c,
                    });
                }
            }
        });
    }

    /// Adds a panel of the chosen height at the end of the strip.
    pub fn new_panel_buttons(&mut self, ui: &mut Ui) {
        section(ui, "New panel at the bottom");
        let mut add = None;
        ui.horizontal(|ui| {
            for (name, h) in [
                (tr("Low"), 45.0),
                (tr("Regular"), 80.0),
                (tr("Tall"), 130.0),
            ] {
                if ui.button(name).clicked() {
                    add = Some(h);
                }
            }
        });
        if let Some(h) = add {
            let p = self.page_mut();
            let end = p
                .panels
                .iter()
                .map(|k| k.bbox().y1)
                .fold(f32::MIN, f32::max);
            let y = if p.panels.is_empty() {
                12.0
            } else {
                end + p.gutter_y
            };
            let k = Panel::new(Rect::new(p.margin, y, p.w - p.margin, y + h).poly());
            let (id, mid) = (k.id, [p.w / 2.0, y + h / 2.0]);
            p.panels.push(k);
            aim::fit_strip(p);
            self.select_object(None);
            self.panels = vec![id];
            self.view.center = mid;
        }
    }

    fn page_props(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            title(ui, "Page settings", "");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if super::widgets::glyph_button(
                    ui,
                    super::widgets::Glyph::Close,
                    tr("Hide until needed. It comes back with Page, Page settings"),
                )
                .clicked()
                {
                    self.keep_page_panel(false);
                }
            });
        });
        let web = self.page().kind == PageKind::Webtoon;
        ui.horizontal(|ui| {
            super::widgets::field(ui, "Name");
            ui.add(egui::TextEdit::singleline(&mut self.page_mut().name).desired_width(150.0));
        });
        if web {
            let p = self.page_mut();
            let most = (p.h + 2000.0).max(6000.0);
            slider(ui, "strip length", &mut p.h, 50.0..=most, " mm");
            aim::fit_strip(p);
            if ui.button(tr("Trim to content")).clicked() {
                let end = p.panels.iter().map(|k| k.bbox().y1).fold(20.0, f32::max);
                p.h = end + 16.0;
            }
            self.new_panel_buttons(ui);
            self.fade_props(ui);
        } else {
            // On a spread the format is about one page.
            let times = if self.page().spread { 2.0 } else { 1.0 };
            let cur = (self.page().w / times, self.page().h);
            let land = cur.0 > cur.1;
            let name = FORMATS
                .iter()
                .find(|f| (f.1, f.2) == cur || (f.2, f.1) == cur)
                .map_or(tr("Custom"), |f| f.0);
            let mut new = cur;
            ui.horizontal(|ui| {
                super::widgets::field(ui, "Format");
                theme::combo("format")
                    .width(200.0)
                    .height(440.0)
                    .truncate()
                    .selected_text(tr(name))
                    .show_ui(ui, |ui| {
                        for (n, w, h) in FORMATS {
                            let label = if w == WEB_W {
                                tr(n).to_string()
                            } else {
                                format!("{} ({w}×{h} mm)", tr(n))
                            };
                            if ui.selectable_label(n == name, label).clicked() {
                                new = (w, h);
                            }
                        }
                    });
            });
            ui.horizontal(|ui| {
                super::widgets::field(ui, "Size");
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.x = 7.0;
                if cur.0 == WEB_W || cur.1 == WEB_W {
                    // A picture for the web is measured in pixels.
                    ui.label(format!(
                        "{:.0} × {:.0} px",
                        cur.0 / WEB_W * 1080.0,
                        cur.1 / WEB_W * 1080.0
                    ));
                } else {
                    ui.add(
                        egui::DragValue::new(&mut new.0)
                            .range(30.0..=1000.0)
                            .max_decimals(1)
                            .suffix(" mm"),
                    );
                    ui.label("×");
                    ui.add(
                        egui::DragValue::new(&mut new.1)
                            .range(30.0..=1000.0)
                            .max_decimals(1)
                            .suffix(" mm"),
                    );
                }
                if ui
                    .button(tr("Rotate"))
                    .on_hover_text(if land {
                        tr("To portrait")
                    } else {
                        tr("To landscape")
                    })
                    .clicked()
                {
                    new = (cur.1, cur.0);
                }
            });
            if new != cur {
                let p = self.page_mut();
                // Nothing is trimmed off a picture for the web, so all of it is shown.
                let web = new.0 == WEB_W && cur.0 != WEB_W;
                let (bleed, margin) = if web {
                    (0.0, p.margin.min(4.0))
                } else {
                    (p.bleed, p.margin)
                };
                reshape(p, new.0 * times, new.1, bleed, margin);
                self.view.fit = true;
                if (new.0 / new.1 / (cur.0 / cur.1) - 1.0).abs() > 0.4
                    && self.page().panels.len() > 1
                {
                    self.say("The page has other proportions now. The Panels tab (K) has layouts that keep the contents");
                }
            }
            // The pages of a booklet should share one format.
            let one = |p: &Page| {
                [
                    p.w / if p.spread { 2.0 } else { 1.0 },
                    p.h,
                    p.bleed,
                    p.margin,
                ]
            };
            let like = one(self.page());
            let odd = |p: &Page| p.kind == PageKind::Print && one(p) != like;
            let n = self.project.pages.iter().filter(|p| odd(p)).count();
            if n > 0
                && ui
                    .button(tf("Use this format for the other pages ({n})", &[&n]))
                    .on_hover_text(tr(
                        "Size, bleed and margin. Panels and pictures adapt to the new paper",
                    ))
                    .clicked()
            {
                for p in self.project.pages.iter_mut().filter(|p| odd(p)) {
                    let w = like[0] * if p.spread { 2.0 } else { 1.0 };
                    reshape(p, w, like[1], like[2], like[3]);
                }
                self.say(tf("Pages changed: {n}", &[&n]));
            }
            let i = self.page;
            if self.page().spread {
                if ui.button(tr("Split the spread into two pages")).clicked() {
                    self.split_spread();
                }
            } else if self
                .project
                .pages
                .get(i + 1)
                .is_some_and(|q| crate::spread::can_join(&self.project.pages[i], q))
                && ui
                    .button(tr("Join with the next page"))
                    .on_hover_text(tr("Makes a spread: one wide canvas"))
                    .clicked()
            {
                self.join_next();
            }
            super::widgets::part(ui, tr("Print shop settings"), |ui| {
                let p = self.page_mut();
                let mut bleed = p.bleed;
                if slider(ui, "bleed", &mut bleed, 0.0..=10.0, " mm") {
                    let (w, h, m) = (p.w, p.h, p.margin);
                    reshape(p, w, h, bleed, m);
                }
                slider(ui, "margin", &mut p.margin, 0.0..=30.0, " mm");
                ui.add(egui::Label::new(RichText::new(tr("The red line is where the paper is cut, the blue one is the safe area for text.")).size(12.0).color(theme::muted())).wrap());
            });
        }
        color(ui, "Page colour", &mut self.page_mut().bg);
        super::widgets::fold(ui, "Reading and page numbers", false, |ui| {
            super::widgets::tick(
                ui,
                &mut self.project.rtl,
                tr("Read from right to left (manga)"),
            );
            if !web {
                let mut on = self.project.numbers.is_some();
                if super::widgets::tick(ui, &mut on, tr("Number the pages")).changed() {
                    self.project.numbers = on.then(Default::default);
                }
                if let Some(n) = &mut self.project.numbers {
                    use crate::numbers::Place;
                    super::widgets::switch(
                        ui,
                        &[(Place::Outer, "Outer corner"), (Place::Center, "Middle")],
                        &mut n.place,
                    );
                    super::widgets::tick(ui, &mut n.skip_first, tr("No number on the first page"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut n.first).range(0..=999));
                        ui.label(tr("first page number"));
                    });
                    slider(ui, "letter size", &mut n.size_pt, 6.0..=16.0, " pt");
                }
            }
        });
        super::widgets::fold(ui, "Webtoon and print", web, |ui| {
            if web {
                ui.horizontal(|ui| {
                if ui.button(tr("Split into episodes")).on_hover_text(tr("Cuts only between panels. The right-click menu starts an episode from a chosen panel")).clicked() {
                    let v = crate::convert::episodes(self.page(), self.per_episode);
                    self.put_episodes(v);
                }
                ui.label(tr("every"));
                ui.add(egui::DragValue::new(&mut self.per_episode).range(1..=200).suffix(tr(" panels")));
            });
                if ui
                    .button(tr("Lay the strip out on A4 pages"))
                    .on_hover_text(tr("Adds new pages, the strip stays unchanged"))
                    .clicked()
                {
                    self.convert_to_print();
                }
            } else if ui.button(tr("Make a strip from these pages…")).clicked() {
                self.show_webtoon = true;
            }
        });
    }

    pub fn put_episodes(&mut self, v: Vec<Page>) {
        if v.len() < 2 {
            return self
                .fail("The strip is too short for two episodes. Use fewer panels per episode");
        }
        let n = v.len();
        self.project.pages.splice(self.page..=self.page, v);
        self.go_to(self.page);
        self.say(tf("Strip split into episodes: {n}", &[&n]));
    }

    pub fn convert_to_print(&mut self) {
        let like = self
            .project
            .pages
            .iter()
            .find(|p| p.kind == PageKind::Print)
            .cloned()
            .unwrap_or_else(|| Page::print("", 210.0, 297.0));
        let new = crate::convert::to_print(self.page(), &like, self.project.rtl);
        let (at, n) = (self.project.pages.len(), new.len());
        if n == 0 {
            return self.fail("The strip has no panels yet");
        }
        self.project.pages.extend(new);
        self.go_to(at);
        self.say(tf("Pages added: {n}", &[&n]));
    }
}

/// How many of the cards show: a few or all, as the person last chose.
fn more_or_fewer(ui: &Ui, what: &'static str, few: usize, all: usize) -> usize {
    let key = egui::Id::unique("more").with(what);
    // The choice from the last run is read once.
    let open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or_else(|| {
        let was = crate::storage::read_more().contains(what);
        ui.data_mut(|d| d.insert_temp(key, was));
        was
    });
    if open { all } else { few.min(all) }
}

fn more_button(ui: &mut Ui, what: &'static str, few: usize, all: usize) {
    if few >= all {
        return;
    }
    let key = egui::Id::unique("more").with(what);
    let open = ui.data(|d| d.get_temp::<bool>(key).unwrap_or(false));
    if ui
        .button(if open {
            tr("Fewer").into()
        } else {
            tf("More ({})", &[&(all - few)])
        })
        .clicked()
    {
        ui.data_mut(|d| d.insert_temp(key, !open));
        crate::storage::note_more(what, !open);
    }
}

/// Changes the page format or bleed along with the panel layout and contents.
/// What reached the bleed still reaches it, and the area inside the margins scales on its own.
pub(super) fn reshape(p: &mut Page, w: f32, h: f32, bleed: f32, margin: f32) {
    let (safe, edge) = (p.safe(), p.bleed_rect());
    let old = (p.w, p.h, p.bleed, p.margin);
    (p.w, p.h, p.bleed, p.margin) = (w, h, bleed, margin);
    let (to, out) = (p.safe(), p.bleed_rect());
    if to.w() < 10.0 || to.h() < 10.0 {
        (p.w, p.h, p.bleed, p.margin) = old;
        return;
    }
    // Three pieces: edge, middle, edge.
    let line = |v: f32, a: [f32; 4], b: [f32; 4]| {
        let i = if v < a[1] {
            0
        } else if v > a[2] {
            2
        } else {
            1
        };
        let d = a[i + 1] - a[i];
        if d > 0.01 {
            b[i] + (v - a[i]) / d * (b[i + 1] - b[i])
        } else {
            v - a[1] + b[1]
        }
    };
    let at = |v: P| {
        [
            line(
                v[0],
                [edge.x0, safe.x0, safe.x1, edge.x1],
                [out.x0, to.x0, to.x1, out.x1],
            ),
            line(
                v[1],
                [edge.y0, safe.y0, safe.y1, edge.y1],
                [out.y0, to.y0, to.y1, out.y1],
            ),
        ]
    };
    let from: Vec<_> = p.panels.iter().map(|k| (k.id, k.bbox())).collect();
    if crate::fit::shaped(&p.panels) {
        // The places in the layout go to the new page, and the outlines are worked out from them.
        let mut homes = crate::fit::homes(&p.panels);
        homes
            .iter_mut()
            .flat_map(|k| &mut k.poly)
            .for_each(|v| *v = at(*v));
        crate::fit::rehome(p, &homes);
    } else {
        for k in &mut p.panels {
            let was = k.clone();
            k.poly.iter_mut().for_each(|v| *v = at(*v));
            k.hold_stamps(&was);
        }
    }
    for (k, (_, a)) in p.panels.iter_mut().zip(from) {
        let b = k.bbox();
        k.objects_mut()
            .filter(|o| !o.edge)
            .for_each(|o| crate::convert::remap(o, a, b));
    }
    p.objects
        .iter_mut()
        .for_each(|o| crate::convert::remap(o, safe, to));
}

/// Parts of the picture that stick out of the frame.
fn spots(ui: &mut Ui, o: &mut Object) {
    let parts = if let Kind::Character(c) = &o.kind {
        assets::parts(c)
    } else {
        vec![("Any place", [0.0, -0.35, 0.18])]
    };
    if o.spots.is_empty() {
        // A hand is what breaks the frame most often.
        o.spots.push(
            parts
                .iter()
                .find(|p| p.0 == "Right hand")
                .unwrap_or(&parts[0])
                .1,
        );
    }
    ui.label(RichText::new(tr("Drag the blue circle on the page to the part that should stick out. The white point changes its size.")).size(12.0).color(theme::muted()));
    ui.horizontal_wrapped(|ui| {
        for (name, at) in parts {
            let on = o.spots.iter().position(|s| *s == at);
            if super::widgets::chip(ui, on.is_some(), tr(name)).clicked() {
                match on {
                    Some(i) if o.spots.len() > 1 => {
                        o.spots.remove(i);
                    }
                    None if o.spots.len() < 8 => o.spots.push(at),
                    _ => {}
                }
            }
        }
        if o.spots.len() > 1 && ui.button(tr("Remove the last circle")).clicked() {
            o.spots.pop();
        }
    });
}

fn text_box(ui: &mut Ui, t: &mut TextStyle, focus: &mut bool) -> bool {
    // Every object has its own field, so that undo in it never brings the text of another one.
    let subject: u64 = ui
        .data(|d| d.get_temp(egui::Id::unique("subject")))
        .unwrap_or(0);
    let e = ui.add(
        egui::TextEdit::multiline(&mut t.text)
            .id_salt(("text-box", subject))
            .align(egui::Align2::LEFT_TOP)
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    // Asked before the store opens: both take the same lock.
    let on = e.has_focus();
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("writing"), on));
    if std::mem::take(focus) {
        e.request_focus();
        // The placeholder text gets selected so it can be typed over at once.
        super::canvas::select_all(ui.ctx(), e.id, &t.text);
    }
    ui.horizontal(|ui| super::widgets::word_tools(ui, e.id, t))
        .inner
        | e.changed()
}

/// What to do with the line of a text or picture.
enum LineAct {
    Draw,
    Ready(usize),
    Turn,
    Leave,
}

/// Settings of a three-dimensional figure.
fn solid_props(ui: &mut Ui, s: &mut crate::solid::Solid) {
    use crate::solid::{Build, Figure, POSES};
    let who = s.who.is_some();
    if !who {
        let was = s.figure;
        pick(ui, "figure", tr("Figure"), &Figure::ALL, &mut s.figure);
        if s.figure != was {
            s.color = crate::solid::Solid::new(s.figure).color;
        }
        if s.figure == Figure::Person {
            let all: Vec<(usize, &str)> = POSES.iter().map(|p| p.name).enumerate().collect();
            if pick(ui, "solid-pose", tr("Pose"), &all, &mut s.pose) {
                s.joints = None;
            }
            pick(ui, "build", tr("Build"), &Build::ALL, &mut s.build);
        } else {
            for (i, n) in ["width", "height", "depth"].into_iter().enumerate() {
                slider(ui, n, &mut s.dims[i], 0.1..=5.0, "");
            }
        }
    }
    section(ui, "Turn");
    ui.label(RichText::new(tr("Drag the ring in the middle of the figure. With Shift it leans to the side. The corners change its size.")).size(12.0).color(theme::muted()));
    ui.horizontal_wrapped(|ui| {
        for (n, t) in [
            ("Front", [0.0, 0.0]),
            ("Side", [90.0, 0.0]),
            ("Back", [180.0, 0.0]),
            ("From above", [-30.0, 50.0]),
            ("From below", [-30.0, -40.0]),
        ] {
            if ui.button(tr(n)).clicked() {
                s.turn = [t[0], t[1], 0.0];
            }
        }
    });
    slider(ui, "to the side", &mut s.turn[0], -180.0..=180.0, "°");
    slider(ui, "up and down", &mut s.turn[1], -180.0..=180.0, "°");
    slider(ui, "lean", &mut s.turn[2], -180.0..=180.0, "°");
    let mut pc = s.depth * 100.0;
    if slider(ui, "perspective", &mut pc, 0.0..=100.0, " %") {
        s.depth = pc / 100.0;
    }
    if who {
        if s.style != crate::solid::Style::Contour {
            super::widgets::tick(ui, &mut s.shade, tr("Shadow"));
        }
        return;
    }
    section(ui, "Look");
    color(ui, "Colour", &mut s.color);
    super::widgets::tick(ui, &mut s.shade, tr("Shadow"));
    slider(ui, "outline", &mut s.line, 0.0..=3.0, " mm");
}

/// Settings of a line along which the letters or pictures run.
fn track_part(
    ui: &mut Ui,
    track: &mut Option<crate::track::Track>,
    text: bool,
    act: &mut Option<LineAct>,
) {
    let on = track.is_some();
    let name = if text {
        "Text along a line"
    } else {
        "Pictures along a line"
    };
    super::widgets::part_open(ui, tr(name), on, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr(if on {
                    "Draw the line again"
                } else {
                    "Draw a line"
                }))
                .on_hover_text(tr("Draw it on the page with the mouse held down"))
                .clicked()
            {
                *act = Some(LineAct::Draw);
            }
        });
        ui.label(tr("Or take a ready line:"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
            for (i, n) in crate::track::LINES.iter().enumerate() {
                if super::widgets::chip(ui, false, tr(n)).clicked() {
                    *act = Some(LineAct::Ready(i));
                }
            }
        });
        let Some(t) = track else { return };
        ui.label(
            RichText::new(tr("Drag the white points on the page to change the line."))
                .size(12.0)
                .color(theme::muted()),
        );
        if !text {
            slider(ui, "picture width", &mut t.item, 1.0..=100.0, " mm");
            slider(ui, "distance", &mut t.gap, -20.0..=100.0, " mm");
        }
        slider(ui, "above the line", &mut t.away, -30.0..=30.0, " mm");
        slider(ui, "growing", &mut t.grow, -1.0..=1.0, "");
        if !text {
            slider(ui, "rotation of each", &mut t.turn, -180.0..=180.0, "°");
            super::widgets::tick(ui, &mut t.upright, tr("Always upright"));
            super::widgets::tick(ui, &mut t.steps, tr("Left and right in turn")).on_hover_text(tr(
                "Every second one lies on the other side and is mirrored, like footprints",
            ));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Turn the line around")).clicked() {
                *act = Some(LineAct::Turn);
            }
            if ui.button(tr("Take off the line")).clicked() {
                *act = Some(LineAct::Leave);
            }
        });
    });
}

pub(super) fn text_style(ui: &mut Ui, t: &mut TextStyle) -> bool {
    let mut ch = font_pick(ui, &mut t.font);
    ui.horizontal(|ui| {
        for (name, k) in [("A−", 1.0 / 1.15), ("A+", 1.15)] {
            if ui
                .add_sized(
                    [38.0, 26.0],
                    egui::Button::new(RichText::new(name).strong()),
                )
                .on_hover_text(tr("Smaller or larger letters"))
                .clicked()
            {
                t.size_pt = (t.size_pt * k).clamp(4.0, 96.0);
                ch = true;
            }
        }
        ch |= ui
            .add(
                egui::DragValue::new(&mut t.size_pt)
                    .range(4.0..=96.0)
                    .speed(0.2)
                    .max_decimals(1)
                    .custom_formatter(super::widgets::number)
                    .suffix(" pt"),
            )
            .changed();
        ui.label(tr("letter size"));
    });
    ch |= slider(ui, "line spacing", &mut t.line_h, 0.8..=2.0, "");
    let mut gap = t.spacing * 100.0;
    if slider(ui, "letter spacing", &mut gap, -8.0..=60.0, " %") {
        t.spacing = gap / 100.0;
        ch = true;
    }
    ch |= pick(
        ui,
        "alignment",
        tr("Alignment"),
        &[
            (Align::Left, tr("Left")),
            (Align::Center, tr("Centre")),
            (Align::Right, tr("Right")),
        ],
        &mut t.align,
    );
    ui.horizontal(|ui| {
        ch |= super::widgets::tick(ui, &mut t.caps, tr("CAPITALS")).changed();
        ch |= super::widgets::tick(ui, &mut t.vertical, tr("Vertical"))
            .on_hover_text(tr("Letters one below another, as on a shop sign"))
            .changed();
        color(ui, "Colour", &mut t.color);
    });
    let miss = crate::text::missing_glyphs(&t.font, &t.letters());
    if !miss.is_empty() {
        ui.colored_label(
            theme::accent(),
            tf("This font has no characters: {miss}", &[&miss]),
        );
        if miss.chars().any(|c| c as u32 > 0x2600) {
            ui.label(
                RichText::new(tr(
                    "Newer emoji can be added as pictures: Pictures, Internet, source Noto Emoji.",
                ))
                .size(12.0)
                .color(theme::muted()),
            );
        }
    }
    ch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_without_panels_takes_people_and_a_whole_background() {
        let mut a = App::new(&egui::Context::default(), None);
        a.project.pages = vec![Page::print("", 100.0, 140.0)];
        a.page = 0;
        a.page_mut().panels.clear();
        a.add_person(assets::cast()[0].1.clone(), None);
        let n = |id: &str| assets::catalogue().iter().position(|e| e.id == id).unwrap();
        a.add_elem(n("bg-sea"), None);
        a.add_elem(n("bg-room"), None);
        let o = &a.page().objects;
        assert_eq!(o.len(), 2, "the second background replaces the first");
        assert!(matches!(o[0].kind, Kind::Image(_)) && matches!(o[1].kind, Kind::Character(_)));
        let (r, b) = (a.page().bleed_rect(), geom::bbox(&o[0].corners()));
        assert!(
            b.x0 <= r.x0 + 0.01
                && b.y0 <= r.y0 + 0.01
                && b.x1 >= r.x1 - 0.01
                && b.y1 >= r.y1 - 0.01
        );
    }

    #[test]
    fn the_clipboard_gives_pictures_words_or_copied_objects() {
        let mut a = App::new(&egui::Context::default(), None);
        let ctx = egui::Context::default();
        let n = |a: &App| a.page().all_objects().count();
        let was = n(&a);
        a.paste(None, Some("Hello from a chat".into()));
        let id = a.object.unwrap();
        assert!(
            matches!(&a.page().object(id).unwrap().kind, Kind::Text(t) if t.text.text == "Hello from a chat")
        );
        // A copied object comes back as an object, although the clipboard holds its words.
        a.copy_picked(&ctx);
        a.paste(None, Some(a.copied.clone()));
        assert_eq!(n(&a), was + 2);
        let red = egui::ColorImage::from_rgba_unmultiplied([2, 1], &[255, 0, 0, 255, 0, 0, 0, 0]);
        a.paste(Some(Arc::new(red)), None);
        let id = a.object.unwrap();
        let Kind::Image(i) = &a.page().object(id).unwrap().kind else {
            panic!("not a picture")
        };
        assert!(a.store.get(&i.asset).is_some());
        a.add_meme_text();
        assert!(
            a.page()
                .all_objects()
                .filter(|o| matches!(&o.kind, Kind::Text(t) if t.text.caps))
                .count()
                >= 2
        );
    }

    #[test]
    fn the_tab_key_walks_over_objects_and_texts() {
        let mut a = App::new(&egui::Context::default(), None);
        let mut p = Page::print("", 100.0, 100.0);
        p.panels = vec![
            Panel::new(crate::model::Rect::new(0.0, 0.0, 100.0, 45.0).poly()),
            Panel::new(crate::model::Rect::new(0.0, 50.0, 100.0, 100.0).poly()),
        ];
        let say = |at: P| {
            Object::new(
                "",
                at,
                [20.0, 10.0],
                Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "Hey")),
            )
        };
        let list = [
            say([50.0, 60.0]),
            Object::new(
                "",
                [50.0, 30.0],
                [10.0, 20.0],
                Kind::Character(assets::cast()[0].1.clone()),
            ),
            say([50.0, 10.0]),
        ];
        let ids = [list[2].id, list[1].id, list[0].id];
        for (o, k) in list.into_iter().zip([1, 0, 0]) {
            let k = p.panels[k].id;
            p.insert(Some(k), L_COLOR, o);
        }
        a.project.pages = vec![p];
        a.committed = a.project.clone();
        a.panels.clear();
        let mut walk = |back, words| {
            a.step_object(back, words);
            a.object.unwrap()
        };
        assert_eq!(
            [
                walk(false, false),
                walk(false, false),
                walk(false, false),
                walk(false, false)
            ],
            [ids[0], ids[1], ids[2], ids[0]]
        );
        assert_eq!(
            [walk(false, true), walk(false, true), walk(true, false)],
            [ids[2], ids[0], ids[2]]
        );
        // A deleted object comes back selected.
        a.delete_selection();
        assert_eq!(a.object, None);
        a.step_history(true);
        assert_eq!(a.object, Some(ids[2]));
        // Faces change for all selected characters, the outfit stays.
        a.select_object(Some(ids[1]));
        let face = |a: &App| {
            if let Kind::Character(c) = &a.page().object(ids[1]).unwrap().kind {
                (c.face, c.hair)
            } else {
                panic!()
            }
        };
        let was = face(&a);
        a.next_look(1, true);
        assert!(face(&a).0 != was.0 && face(&a).1 == was.1);
        a.next_look(-1, true);
        assert_eq!(face(&a), was);
    }

    #[test]
    fn work_on_many_things_at_once() {
        let ctx = egui::Context::default();
        let mut a = App::new(&ctx, None);
        let mut p = Page::print("", 100.0, 100.0);
        p.panels = vec![
            Panel::new(crate::model::Rect::new(0.0, 0.0, 100.0, 45.0).poly()),
            Panel::new(crate::model::Rect::new(0.0, 50.0, 100.0, 100.0).poly()),
        ];
        let ids = [p.panels[0].id, p.panels[1].id];
        a.project.pages = vec![p];
        a.page = 0;
        // One background goes to both selected panels.
        a.panels = ids.to_vec();
        let back = assets::catalogue()
            .iter()
            .position(|e| e.cat == "Backgrounds")
            .unwrap();
        a.accept_drop(Drop::Elem(back), None);
        assert!(
            a.page()
                .panels
                .iter()
                .all(|k| k.objects().filter(|o| o.fills_panel()).count() == 1)
        );
        assert_eq!(a.panels, ids);
        // Lining up by the left edge.
        let add = |a: &mut App, x: f32| {
            let o = Object::new(
                "",
                [x, 20.0],
                [10.0, 20.0],
                Kind::Character(assets::cast()[0].1.clone()),
            );
            let id = o.id;
            a.page_mut().insert(Some(ids[0]), L_COLOR, o);
            id
        };
        let (one, two) = (add(&mut a, 20.0), add(&mut a, 60.0));
        a.select_object(Some(one));
        a.more = vec![two];
        a.align(0, 0.0);
        let x = |a: &App, id| a.page().object(id).unwrap().pos[0];
        assert!((x(&a, one) - 20.0).abs() < 0.01 && (x(&a, two) - 20.0).abs() < 0.01);
        // A clicked card replaces the person: same place, same face.
        a.select_object(Some(one));
        assert!(a.replace_with(&Drop::Person(assets::cast()[1].1.clone())));
        let o = a.page().object(one).unwrap();
        let Kind::Character(c) = &o.kind else {
            panic!()
        };
        assert_eq!(
            (c.hair, c.face),
            (assets::cast()[1].1.hair, assets::cast()[0].1.face)
        );
        // Deleting says so, and typing starts right beside a new balloon.
        a.delete_selection();
        assert!(a.toast.is_some());
        a.accept_drop(Drop::Bubble(BubbleShape::Oval), None);
        assert!(a.editing.is_some() && a.editing == a.object);
    }

    #[test]
    fn a_long_caption_stays_in_its_narrow_panel() {
        let mut a = App::new(&egui::Context::default(), None);
        a.page_mut().panels = vec![Panel::new(
            crate::model::Rect::new(10.0, 10.0, 60.0, 90.0).poly(),
        )];
        a.panels = vec![a.page().panels[0].id];
        let id = a.add_bubble(BubbleObj::new(BubbleShape::Caption, "And so"), None);
        let mut o = a.page().object(id).unwrap().clone();
        if let Kind::Bubble(b) = &mut o.kind {
            b.text.text =
                "And so everybody in the whole town learned what had happened to the router".into();
            b.text.size_pt = 14.0;
        }
        a.retext(o);
        let o = a.page().object(id).unwrap();
        assert!(
            o.size[0] <= 48.0
                && o.pos[0] - o.size[0] / 2.0 > 9.0
                && o.pos[0] + o.size[0] / 2.0 < 61.0,
            "{:?} {:?}",
            o.pos,
            o.size
        );
    }

    #[test]
    fn a_look_changes_the_balloon_but_not_its_words() {
        let mut a = App::new(&egui::Context::default(), None);
        let mut p = Page::print("", 100.0, 100.0);
        p.panels = vec![Panel::new(p.trim().poly())];
        let id = p.panels[0].id;
        a.project.pages = vec![p];
        let mut b = BubbleObj::new(BubbleShape::Oval, "These words stay");
        b.tails.push(Tail {
            tip: [3.0, 14.0],
            width: 4.0,
            ..Tail::default()
        });
        a.put(
            Some(id),
            L_TEXT,
            Object::new("b", [30.0, 30.0], bubble::auto_size(&b), Kind::Bubble(b)),
        );
        let now = |a: &App| {
            if let Some(Kind::Bubble(b)) =
                a.object.and_then(|i| a.page().object(i)).map(|o| &o.kind)
            {
                b.clone()
            } else {
                unreachable!()
            }
        };
        let i = BUBBLE_LOOKS.iter().position(|l| l.0 == "Sunset").unwrap();
        assert!(a.replace_with(&Drop::BubbleLook(i)));
        let b = now(&a);
        assert_eq!(
            (b.text.text.as_str(), b.fill, b.aura),
            ("These words stay", BUBBLE_LOOKS[i].2, Aura::Glow)
        );
        assert!((b.tails[0].tip[1] - 14.0).abs() < 6.0);
        // One's own look brings its letters and kind of tail, also to a new balloon.
        let mut like = BubbleObj::new(BubbleShape::Rect, "");
        (like.text.size_pt, like.air) = (15.0, 2.0);
        like.tails.push(Tail {
            kind: TailKind::Bolt,
            width: 6.0,
            ..Tail::default()
        });
        assert!(a.replace_with(&Drop::Style(Box::new(like.clone()))));
        a.last_text = Some(("Bangers".into(), 8.0, false, 1.0));
        let first = now(&a);
        a.accept_drop(Drop::Style(Box::new(like)), None);
        for b in [first, now(&a)] {
            assert_eq!(
                (
                    b.shape,
                    b.text.size_pt,
                    b.air,
                    b.tails[0].kind,
                    b.tails[0].width
                ),
                (BubbleShape::Rect, 15.0, 2.0, TailKind::Bolt, 6.0)
            );
        }
        assert_eq!(
            a.page()
                .all_objects()
                .filter(|o| matches!(o.kind, Kind::Bubble(_)))
                .count(),
            2
        );
    }

    #[test]
    fn letters_change_their_look_but_not_their_word() {
        let mut a = App::new(&egui::Context::default(), None);
        a.add_sfx(1, Some("MY WORD"), None);
        let now = |a: &App| a.object.and_then(|i| a.page().object(i)).cloned().unwrap();
        let old = now(&a);
        let like = assets::looks()[0].1.clone();
        assert!(a.replace_with(&Drop::Letters(Box::new(like.clone()))));
        let new = now(&a);
        let Kind::Text(t) = &new.kind else {
            unreachable!()
        };
        assert_eq!(
            (t.text.text.as_str(), new.size, t.deco.depth, t.burst),
            ("MY WORD", old.size, Depth::Block, false)
        );
        // Widths keep their proportion to the letters.
        assert!(
            (t.deco.depth_size / new.size[1] - like.obj.deco.depth_size / like.size[1]).abs()
                < 1e-3
        );
        // Ordinary text stays ordinary text.
        a.accept_drop(Drop::Text, None);
        assert!(a.replace_with(&Drop::Sfx(0)));
        assert!(
            matches!(&now(&a).kind, Kind::Text(t) if !t.stretch && !t.burst && t.text.font == "Bangers")
        );
    }

    #[test]
    fn inscriptions_stay_in_the_panel_and_step_aside() {
        let mut a = App::new(&egui::Context::default(), None);
        let mut p = Page::print("", 120.0, 100.0);
        p.panels = vec![Panel::new(p.trim().poly())];
        let r = p.trim();
        a.project.pages = vec![p];
        for i in 0..crate::starters::INSCRIPTIONS.len() {
            a.add_inscription(i, None);
            let b = geom::bbox(&a.object.and_then(|i| a.page().object(i)).unwrap().corners());
            assert!(
                b.x0 > r.x0 - 0.1 && b.x1 < r.x1 + 0.1 && b.y0 > r.y0 - 0.1 && b.y1 < r.y1 + 0.1,
                "{i} {b:?}"
            );
        }
        let all: Vec<Rect> = a
            .page()
            .all_objects()
            .map(|o| geom::bbox(&o.corners()))
            .collect();
        assert!(!all[2].intersects(&all[3]) && !all[3].intersects(&all[4]));
    }

    #[test]
    fn balloons_of_one_speaker_become_one_shape_with_one_tail() {
        let mut a = App::new(&egui::Context::default(), None);
        let mut p = Page::print("", 100.0, 100.0);
        p.panels = vec![Panel::new(p.trim().poly())];
        let who = Object::new(
            "",
            [50.0, 80.0],
            [20.0, 40.0],
            Kind::Character(assets::cast()[0].1.clone()),
        );
        let say = |at: P, to| {
            let mut b = BubbleObj::new(BubbleShape::Oval, "Hey");
            b.tails.push(Tail {
                to,
                tip: [0.0, 12.0],
                width: 4.0,
                ..Tail::default()
            });
            Object::new("", at, [20.0, 10.0], Kind::Bubble(b))
        };
        // The lower balloon was made first and a stranger's stands between them.
        let list = [
            say([50.0, 45.0], who.id),
            say([20.0, 20.0], 1_000_000),
            say([40.0, 15.0], who.id),
        ];
        let (id, speaker) = (list[2].id, who.id);
        p.panels[0].layer_mut(L_TEXT).objects.extend(list);
        p.panels[0].layer_mut(L_COLOR).objects.push(who);
        a.project.pages = vec![p];
        a.page = 0;
        a.join_voice(id, speaker);
        let v: Vec<(f32, u64, usize)> = a.page().panels[0]
            .objects()
            .filter_map(|o| {
                if let Kind::Bubble(b) = &o.kind {
                    Some((o.pos[1], b.link, b.tails.len()))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(v, [(15.0, id, 0), (20.0, 0, 1), (45.0, id, 1)]);
        // The look of any of them is the look of the whole shape; a stranger keeps his own.
        let other = a.page().panels[0]
            .objects()
            .find(|o| o.pos[1] == 45.0)
            .unwrap()
            .clone();
        let mut new = other.clone();
        new.sketch = Some(Sketch::default());
        let Kind::Bubble(b) = &mut new.kind else {
            unreachable!()
        };
        b.fill = [1, 2, 3];
        a.share_look(&other, &new);
        let v: Vec<bool> = a.page().panels[0]
            .objects()
            .filter_map(|o| {
                if let Kind::Bubble(b) = &o.kind {
                    Some(o.sketch.is_some() && b.fill == [1, 2, 3])
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(v, [true, false, true]);
    }

    #[test]
    fn new_format_and_new_bleed_keep_panels_on_the_edge() {
        let mut p = Page::print("", 210.0, 297.0);
        p.panels = vec![
            Panel::new(p.bleed_rect().poly()),
            Panel::new(p.safe().poly()),
        ];
        for (w, h, bleed) in [
            (148.0, 210.0, p.bleed),
            (148.0, 210.0, 5.0),
            (210.0, 297.0, 0.0),
            (210.0, 297.0, 3.0),
        ] {
            let m = p.margin;
            reshape(&mut p, w, h, bleed, m);
            for (k, want) in [(0, p.bleed_rect()), (1, p.safe())] {
                let b = p.panels[k].bbox();
                assert!(
                    (b.x0 - want.x0).abs() < 0.01 && (b.y1 - want.y1).abs() < 0.01,
                    "{b:?} {want:?}"
                );
            }
        }
    }
}
