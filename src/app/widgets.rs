//! Small interface elements: icons, cards, colours.
use super::*;
use egui::{Pos2, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// A tool icon drawn as vectors in a 24×24 square.
pub fn icon(p: &egui::Painter, c: Pos2, tab: Tab, col: Color32) {
    let s = Stroke::new(1.8, col);
    let at = |x: f32, y: f32| pos2(c.x - 12.0 + x, c.y - 12.0 + y);
    let line = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Pos2> = pts.iter().map(|q| at(q.0, q.1)).collect();
        p.add(if closed {
            egui::Shape::closed_line(v, s)
        } else {
            egui::Shape::line(v, s)
        });
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: u8| {
        p.rect_stroke(
            egui::Rect::from_min_max(at(x0, y0), at(x1, y1)),
            r,
            s,
            StrokeKind::Middle,
        );
    };
    match tab {
        Tab::Panels => {
            rect(2.0, 2.0, 22.0, 10.0, 1);
            line(
                &[(2.0, 13.0), (13.0, 13.0), (10.0, 22.0), (2.0, 22.0)],
                true,
            );
            line(
                &[(16.0, 13.0), (22.0, 13.0), (22.0, 22.0), (13.0, 22.0)],
                true,
            );
        }
        Tab::Bubbles => line(
            &[
                (5.0, 3.0),
                (19.0, 3.0),
                (22.0, 6.0),
                (22.0, 13.0),
                (19.0, 16.0),
                (12.0, 16.0),
                (6.0, 22.0),
                (7.0, 16.0),
                (5.0, 16.0),
                (2.0, 13.0),
                (2.0, 6.0),
            ],
            true,
        ),
        Tab::Text => {
            line(&[(3.0, 7.0), (3.0, 3.0), (21.0, 3.0), (21.0, 7.0)], false);
            line(&[(12.0, 3.0), (12.0, 21.0)], false);
            line(&[(8.0, 21.0), (16.0, 21.0)], false);
        }
        Tab::People => {
            p.circle_stroke(at(12.0, 7.0), 5.0, s);
            line(
                &[
                    (3.0, 22.0),
                    (4.0, 17.5),
                    (8.0, 15.0),
                    (16.0, 15.0),
                    (20.0, 17.5),
                    (21.0, 22.0),
                ],
                false,
            );
        }
        Tab::Elements => {
            p.circle_stroke(at(7.0, 7.0), 4.5, s);
            line(&[(17.0, 2.0), (22.0, 11.0), (12.5, 11.0)], true);
            rect(2.5, 14.0, 11.0, 22.0, 1);
            line(
                &[(18.0, 13.0), (22.0, 18.0), (18.0, 23.0), (14.0, 18.0)],
                true,
            );
        }
        Tab::Tones => {
            for i in 0..4 {
                for j in 0..4 {
                    p.circle_filled(
                        at(4.0 + i as f32 * 5.4, 4.0 + j as f32 * 5.4),
                        0.7 + j as f32 * 0.6,
                        col,
                    );
                }
            }
        }
        Tab::Online => {
            p.circle_stroke(at(10.0, 10.0), 7.0, s);
            line(&[(15.2, 15.2), (22.0, 22.0)], false);
        }
        Tab::Draw => {
            line(
                &[
                    (3.0, 21.0),
                    (5.0, 15.0),
                    (17.0, 3.0),
                    (21.0, 7.0),
                    (9.0, 19.0),
                ],
                true,
            );
            line(&[(14.0, 6.0), (18.0, 10.0)], false);
        }
        Tab::Script => {
            rect(4.0, 2.0, 20.0, 22.0, 2);
            for y in [7.0, 11.5, 16.0] {
                line(&[(8.0, y), (if y > 15.0 { 13.0 } else { 16.0 }, y)], false);
            }
        }
        Tab::Layers => {
            line(&[(12.0, 2.0), (22.0, 7.5), (12.0, 13.0), (2.0, 7.5)], true);
            line(&[(2.0, 12.0), (12.0, 17.5), (22.0, 12.0)], false);
            line(&[(2.0, 16.5), (12.0, 22.0), (22.0, 16.5)], false);
        }
    }
}

/// A card with a thumbnail that can be clicked or dragged onto the canvas.
pub fn card(
    ui: &mut Ui,
    size: Vec2,
    tex: Option<&TextureHandle>,
    label: &str,
    on: bool,
) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let hover = resp.hovered() || resp.dragged();
    let p = ui.painter();
    let text_h = if label.is_empty() { 0.0 } else { 24.0 };
    let tile = egui::Rect::from_min_max(r.min, r.max - vec2(0.0, text_h));
    let up = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("up"), hover, motion(ui.ctx(), 0.12));
    if up > 0.0 {
        p.add(
            egui::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha((up * 60.0) as u8),
            }
            .as_shape(tile, 8),
        );
    }
    p.rect_filled(tile, 8, PAPER * theme::tint(up));
    if on {
        p.rect_stroke(
            tile,
            8,
            Stroke::new(2.0, theme::accent()),
            StrokeKind::Inside,
        );
    }
    if resp.has_focus() {
        p.rect_stroke(
            tile,
            8,
            Stroke::new(2.0, theme::focus()),
            StrokeKind::Outside,
        );
    }
    let area = tile.shrink(6.0);
    let area = egui::Rect::from_center_size(area.center(), area.size() * (1.0 + up * 0.02));
    match tex {
        Some(t) => {
            let s = t.resolution_vec2();
            let k = (area.width() / s.x).min(area.height() / s.y);
            let uv = egui::Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            p.image(
                t.id(),
                egui::Rect::from_center_size(area.center(), s * k),
                uv,
                theme::tint(up),
            );
        }
        None => {
            p.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                "…",
                egui::FontId::proportional(16.0),
                INK,
            );
        }
    }
    if !label.is_empty() {
        elided(
            ui,
            pos2(r.center().x, r.max.y - 12.0),
            label,
            r.width() - 10.0,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::Grab)
}

/// A card with a plus that opens something instead of adding a picture.
pub fn plus_card(ui: &mut Ui, size: Vec2, label: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let tile = egui::Rect::from_min_max(r.min, r.max - vec2(0.0, 24.0));
    let p = ui.painter();
    p.rect(
        tile,
        8,
        if resp.hovered() {
            theme::card()
        } else {
            theme::panel()
        },
        Stroke::new(1.0, theme::edge()),
        StrokeKind::Inside,
    );
    if resp.has_focus() {
        p.rect_stroke(
            tile,
            8,
            Stroke::new(2.0, theme::focus()),
            StrokeKind::Outside,
        );
    }
    let (c, s) = (tile.center(), Stroke::new(1.8, theme::ink()));
    p.line_segment([c - vec2(9.0, 0.0), c + vec2(9.0, 0.0)], s);
    p.line_segment([c - vec2(0.0, 9.0), c + vec2(0.0, 9.0)], s);
    elided(
        ui,
        pos2(r.center().x, r.max.y - 12.0),
        label,
        r.width() - 10.0,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(label)));
    resp
}

/// A row of the list of layers. Its picture and name always show; the eye and the padlock only
/// when the row is in use or when they say something unusual.
pub struct ListRow<'a> {
    pub id: egui::Id,
    pub indent: f32,
    /// The size of the place for a picture and the picture.
    pub picture: Option<(Vec2, Option<&'a TextureHandle>)>,
    pub name: &'a str,
    pub note: String,
    pub on: bool,
    /// Whether it is seen and whether it is locked, with a hint for each state.
    pub state: Option<(&'a mut bool, &'a mut bool, [&'a str; 4])>,
}

impl ListRow<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let resp = ui.interact(r, self.id, Sense::click_and_drag());
        // The keyboard may stand on one of the buttons inside.
        let inside: bool = ui.data(|d| d.get_temp(self.id)).unwrap_or(false);
        let near = self.on || inside || resp.has_focus() || ui.rect_contains_pointer(r);
        if self.on || near {
            ui.painter().rect_filled(
                r,
                6,
                if self.on {
                    theme::accent_soft()
                } else {
                    theme::card()
                },
            );
        }
        if resp.has_focus() {
            ui.painter()
                .rect_stroke(r, 6, Stroke::new(2.0, theme::focus()), StrokeKind::Inside);
        }
        let (mut x, mut right) = (r.min.x + 6.0 + self.indent, r.max.x - 2.0);
        if let Some((size, t)) = self.picture {
            let place = egui::Rect::from_center_size(pos2(x + size.x / 2.0, r.center().y), size);
            ui.painter().rect_filled(place, 4, PAPER * theme::tint(0.0));
            if let Some(t) = t {
                let s = t.resolution_vec2();
                let fit = egui::Rect::from_center_size(
                    place.center(),
                    s * ((size.x - 2.0) / s.x.max(1.0)).min((size.y - 2.0) / s.y.max(1.0)),
                );
                ui.painter().image(
                    t.id(),
                    fit,
                    egui::Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                    theme::tint(near as u8 as f32),
                );
            }
            x += size.x + 8.0;
        }
        let mut kept = false;
        if let Some((seen, locked, hints)) = self.state {
            for (g, usual, hint, v) in [
                (
                    if *locked {
                        Glyph::Locked
                    } else {
                        Glyph::Unlocked
                    },
                    !*locked,
                    hints[2 + *locked as usize],
                    locked,
                ),
                (
                    if *seen { Glyph::Eye } else { Glyph::EyeOff },
                    *seen,
                    hints[!*seen as usize],
                    seen,
                ),
            ] {
                let place = egui::Rect::from_center_size(
                    pos2(right - 16.0, r.center().y),
                    vec2(32.0, 32.0),
                );
                // The place is always counted, so that the rows below keep their names for the program.
                let mut spot = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(self.id.with(right as i32))
                        .max_rect(place),
                );
                if near || !usual {
                    let b = glyph_button(&mut spot, g, hint);
                    kept |= b.has_focus();
                    if b.clicked() {
                        *v = !*v;
                    }
                    right -= 32.0;
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(self.id, kept));
        if !near && !self.note.is_empty() {
            let g = ui.painter().layout_no_wrap(
                self.note,
                egui::FontId::proportional(12.0),
                theme::muted(),
            );
            right -= g.size().x + 6.0;
            ui.painter().galley(
                pos2(right, r.center().y - g.size().y / 2.0),
                g,
                theme::muted(),
            );
        }
        let col = if self.on {
            theme::accent_text()
        } else {
            theme::ink()
        };
        let mut job = egui::text::LayoutJob::simple_singleline(
            self.name.replace('\n', " "),
            egui::TextStyle::Button.resolve(ui.style()),
            col,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x - 6.0).max(20.0));
        let g = ui.painter().layout_job(job);
        ui.painter()
            .galley(pos2(x, r.center().y - g.size().y / 2.0), g, col);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.on, self.name)
        });
        resp
    }
}

/// A grey card in the place of a picture that is still on its way.
pub fn ghost(ui: &mut Ui, size: Vec2) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr("Loading…")));
    let still = motion(ui.ctx(), 1.0) == 0.0;
    let wave = if still {
        0.0
    } else {
        (ui.input(|i| i.time) * 3.0 - r.min.x as f64 * 0.01).sin() as f32 * 0.5 + 0.5
    };
    let col = theme::card().lerp_to_gamma(theme::hover(), wave);
    ui.painter().rect_filled(
        egui::Rect::from_min_max(r.min, r.max - vec2(0.0, 44.0)),
        8,
        col,
    );
    for (y, w) in [(36.0, 0.7), (16.0, 0.45)] {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(pos2(r.min.x, r.max.y - y), vec2(r.width() * w, 8.0)),
            4,
            col,
        );
    }
    if !still {
        ui.ctx().request_repaint_after_secs(0.05);
    }
}

pub fn elided(ui: &Ui, at: Pos2, label: &str, width: f32) {
    elided_in(ui, at, label, width, 12.0, theme::ink());
}

pub fn elided_in(ui: &Ui, at: Pos2, label: &str, width: f32, size: f32, col: Color32) {
    let label = tr(label);
    // A name that is too long first wraps to a second line, and only then gets an ellipsis.
    let mut g = ui
        .painter()
        .layout_no_wrap(label.into(), egui::FontId::proportional(size), col);
    if g.size().x > width {
        let mut job = egui::text::LayoutJob::single_section(
            label.into(),
            egui::TextFormat {
                line_height: Some(12.5),
                ..egui::TextFormat::simple(egui::FontId::proportional(size.min(12.0)), col)
            },
        );
        job.wrap = egui::text::TextWrapping {
            max_width: width,
            max_rows: 2,
            ..Default::default()
        };
        job.halign = egui::Align::Center;
        g = ui.painter().layout_job(job);
    }
    ui.painter().galley(at - g.rect.center().to_vec2(), g, col);
}

/// Seconds of a movement, or nothing when the system asks for less of it.
pub fn motion(ctx: &egui::Context, time: f32) -> f32 {
    if ctx.style_of(ctx.theme()).animation_time == 0.0 {
        0.0
    } else {
        time
    }
}

/// A tick box: an outline when empty, filled with the accent when ticked.
pub fn tick(ui: &mut Ui, v: &mut bool, text: impl Into<egui::WidgetText>) -> Response {
    let on = *v;
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for (s, edge) in [
            (&mut w.inactive, theme::edge()),
            (&mut w.hovered, theme::ink()),
            (&mut w.active, theme::focus()),
        ] {
            let (fill, line) = if on {
                (theme::accent(), theme::accent())
            } else {
                (theme::panel(), edge)
            };
            (s.bg_fill, s.bg_stroke, s.fg_stroke) = (
                fill,
                Stroke::new(1.5, line),
                Stroke::new(2.0, theme::on_accent()),
            );
        }
        w.active.bg_stroke = Stroke::new(2.0, theme::focus());
        let text: egui::WidgetText = text.into();
        ui.checkbox(v, text)
    })
    .inner
}

/// A colour field with a few quick samples.
/// A colour sample that opens a palette: ready colours with one click,
/// and sliders for an exact choice below.
/// A place for the small picture of an object in a list.
pub fn small_picture(ui: &mut Ui, t: Option<&egui::TextureHandle>) {
    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 4, PAPER);
    if let Some(t) = t {
        let s = t.resolution_vec2();
        let fit = egui::Rect::from_center_size(r.center(), s * (24.0 / s.x.max(s.y).max(1.0)));
        ui.painter().image(
            t.id(),
            fit,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// Taking a colour from the page: which colour button asked and what was clicked.
#[derive(Clone, Copy)]
pub struct Dropper {
    who: egui::Id,
    pub got: Option<Rgb>,
}

impl Dropper {
    fn key() -> egui::Id {
        egui::Id::unique("dropper")
    }
    /// The one that waits for a click on the page.
    pub fn waiting(ctx: &egui::Context) -> Option<Dropper> {
        ctx.data(|d| d.get_temp::<Dropper>(Dropper::key()))
            .filter(|d| d.got.is_none())
    }
    pub fn give(self, ctx: &egui::Context, c: Rgb) {
        ctx.data_mut(|d| {
            d.insert_temp(
                Dropper::key(),
                Dropper {
                    got: Some(c),
                    ..self
                },
            )
        });
        ctx.request_repaint();
    }
    pub fn stop(ctx: &egui::Context) {
        ctx.data_mut(|d| d.remove::<Dropper>(Dropper::key()));
    }
}

pub fn palette(ui: &mut Ui, c: &mut Rgb) -> bool {
    use egui::ecolor::Hsva;
    let of = |c: Rgb| Color32::from_rgb(c[0], c[1], c[2]);
    let mut ch = false;
    let button = |ui: &mut Ui, c: Rgb, size: Vec2, on: bool| {
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        let line = if on || resp.hovered() {
            Stroke::new(2.0, theme::accent())
        } else {
            Stroke::new(1.0, Color32::from_gray(150))
        };
        ui.painter()
            .rect(r.shrink(1.0), 4, of(c), line, StrokeKind::Inside);
        resp
    };
    let r = button(ui, *c, vec2(40.0, 22.0), false).on_hover_text(tr("Change colour"));
    let recent = egui::Id::unique("recent-colours");
    let note = |ui: &Ui, c: Rgb| {
        ui.data_mut(|d| {
            let v: &mut Vec<Rgb> = d.get_temp_mut_or_default(recent);
            v.retain(|x| *x != c);
            v.insert(0, c);
            v.truncate(8);
        })
    };
    let asked = ui.data(|d| d.get_temp::<Dropper>(Dropper::key()));
    if let Some(got) = asked.filter(|d| d.who == r.id).and_then(|d| d.got) {
        Dropper::stop(ui.ctx());
        note(ui, got);
        *c = got;
        ch = true;
    }
    egui::Popup::menu(&r)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            for (name, key) in [
                ("In this comic", egui::Id::unique("comic-colours")),
                ("Recently used", recent),
            ] {
                let list: Vec<Rgb> = ui.data(|d| d.get_temp(key)).unwrap_or_default();
                if !list.is_empty() {
                    ui.label(
                        egui::RichText::new(tr(name))
                            .size(12.0)
                            .color(theme::muted()),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for one in list {
                            if button(ui, one, vec2(28.0, 28.0), one == *c).clicked() {
                                *c = one;
                                ch = true;
                                ui.close();
                            }
                        }
                    });
                }
            }
            ui.label(
                egui::RichText::new(tr("Ready colours"))
                    .size(12.0)
                    .color(theme::muted()),
            );
            let hues: [Rgb; 8] = [
                [226, 50, 40],
                [245, 130, 30],
                [255, 205, 40],
                [70, 175, 75],
                [40, 175, 190],
                [40, 105, 215],
                [130, 75, 200],
                [235, 90, 150],
            ];
            let greys: [Rgb; 8] = [
                [0, 0, 0],
                [70, 70, 74],
                [140, 140, 146],
                [205, 205, 210],
                [255, 255, 255],
                [120, 74, 40],
                [200, 145, 95],
                [250, 215, 180],
            ];
            let mix =
                |c: Rgb, to: f32, k: f32| c.map(|v| (v as f32 + (to - v as f32) * k).round() as u8);
            egui::Grid::new("palette")
                .spacing(vec2(4.0, 4.0))
                .show(ui, |ui| {
                    for row in [
                        greys,
                        hues,
                        hues.map(|c| mix(c, 255.0, 0.45)),
                        hues.map(|c| mix(c, 255.0, 0.75)),
                        hues.map(|c| mix(c, 0.0, 0.45)),
                    ] {
                        for one in row {
                            if button(ui, one, vec2(28.0, 28.0), one == *c).clicked() {
                                *c = one;
                                note(ui, one);
                                ch = true;
                                ui.close();
                            }
                        }
                        ui.end_row();
                    }
                });
            if ui
                .button(tr("Take from the page"))
                .on_hover_text(tr("Then click any place on the page"))
                .clicked()
            {
                ui.data_mut(|d| {
                    d.insert_temp(
                        Dropper::key(),
                        Dropper {
                            who: r.id,
                            got: None,
                        },
                    )
                });
                ui.close();
            }
            egui::CollapsingHeader::new(tr("Exact colour"))
                .icon(theme::fold_icon)
                .show(ui, |ui| {
                    // A shade of grey does not remember its hue, so the sliders keep it separately.
                    let key = ui.scope_id().with("hsv");
                    let kept: Option<(Rgb, Hsva)> = ui.data(|d| d.get_temp(key));
                    let mut h = kept
                        .filter(|k| k.0 == *c)
                        .map_or_else(|| Hsva::from_srgb(*c), |k| k.1);
                    let mut moved = ui
                        .add(egui::Slider::new(&mut h.h, 0.0..=1.0).text(tr("hue")))
                        .changed();
                    moved |= ui
                        .add(egui::Slider::new(&mut h.s, 0.0..=1.0).text(tr("saturation")))
                        .changed();
                    moved |= ui
                        .add(egui::Slider::new(&mut h.v, 0.0..=1.0).text(tr("brightness")))
                        .changed();
                    if moved {
                        *c = h.to_srgb();
                        ch = true;
                    }
                    ui.data_mut(|d| d.insert_temp(key, (*c, h)));
                    if ch && ui.input(|i| i.pointer.any_released()) {
                        note(ui, *c);
                    }
                    ui.horizontal(|ui| {
                        for (v, name) in c.iter_mut().zip(["R ", "G ", "B "]) {
                            ch |= ui.add(egui::DragValue::new(v).prefix(name)).changed();
                        }
                    });
                });
        });
    ch
}

pub fn color(ui: &mut Ui, label: &str, c: &mut Rgb) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ch = palette(ui, c);
        ui.label(tr(label));
    });
    ch
}

/// Which descriptions are known, unfolded by hand and on the screen, with the time.
#[derive(Clone)]
struct Hints {
    seen: std::collections::HashSet<String>,
    open: std::collections::HashSet<String>,
    last: std::collections::HashMap<String, f64>,
}

impl Hints {
    fn with<R>(ui: &Ui, f: impl FnOnce(&mut Hints) -> R) -> R {
        ui.data_mut(|d| {
            f(
                d.get_temp_mut_or_insert_with(egui::Id::unique("hints"), || Hints {
                    seen: storage::read_hints(),
                    open: Default::default(),
                    last: Default::default(),
                }),
            )
        })
    }
}

/// Whether a description shows now. By itself it does so only the first time.
fn hint_shown(ui: &Ui, key: &str) -> bool {
    let now = ui.input(|i| i.time);
    Hints::with(ui, |h| {
        if h.open.contains(key) || h.seen.contains(key) {
            return h.open.contains(key);
        }
        match h.last.insert(key.into(), now) {
            None => storage::note_hint(key),
            Some(t) if now - t > 1.0 => {
                h.seen.insert(key.into());
                return false;
            }
            _ => {}
        }
        true
    })
}

/// True only the first time ever this is asked about.
pub fn first_time(ui: &Ui, key: &str) -> bool {
    let new = Hints::with(ui, |h| h.seen.insert(key.into()));
    if new {
        storage::note_hint(key);
    }
    new
}

/// The name of a tab or a window and its description, folded under "?" after the first time.
pub fn title(ui: &mut Ui, text: &str, hint: &str) {
    if !ui.layout().is_horizontal() {
        ui.add_space(8.0);
    }
    let mut shown = false;
    ui.horizontal(|ui| {
        bold(ui, tr(text), 16.0, theme::ink());
        if hint.is_empty() {
            return;
        }
        shown = hint_shown(ui, text);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            if glyph_button(ui, Glyph::Help, tr("What is this tab for?")).clicked() {
                shown = !shown;
                Hints::with(ui, |h| {
                    h.seen.insert(text.into());
                    if shown {
                        h.open.insert(text.into())
                    } else {
                        h.open.remove(text)
                    }
                });
            }
        });
    });
    if shown {
        ui.label(
            egui::RichText::new(tr(hint))
                .size(12.0)
                .color(theme::muted()),
        );
    }
    ui.add_space(4.0);
}

/// The name of a big window.
pub fn heading(ui: &mut Ui, text: &str) {
    bold(ui, tr(text), 22.0, theme::ink());
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(16.0);
    bold(ui, tr(text), 14.0, theme::muted());
}

/// A part of a panel that folds away. The choice stays until the program closes.
pub fn fold<R>(ui: &mut Ui, text: &str, open: bool, add: impl FnOnce(&mut Ui) -> R) {
    ui.add_space(12.0);
    let real = ui.data(|d| {
        d.get_temp::<bool>(egui::Id::unique("real-bold"))
            .unwrap_or(false)
    });
    let family = if real {
        egui::FontFamily::Name("bold".into())
    } else {
        egui::FontFamily::Proportional
    };
    let head = egui::RichText::new(tr(text))
        .font(egui::FontId::new(14.0, family))
        .color(theme::muted());
    egui::CollapsingHeader::new(head)
        .id_salt((text, open))
        .default_open(open)
        .icon(theme::fold_icon)
        .show_unindented(ui, add);
}

/// A smaller part that starts folded.
pub fn part(ui: &mut Ui, text: impl Into<egui::WidgetText>, add: impl FnOnce(&mut Ui)) {
    part_open(ui, text, false, add);
}

/// The same, unfolded from the start when `open` says so.
pub fn part_open(
    ui: &mut Ui,
    text: impl Into<egui::WidgetText>,
    open: bool,
    add: impl FnOnce(&mut Ui),
) {
    let text = text.into();
    let id = (text.text().to_owned(), open);
    egui::CollapsingHeader::new(text)
        .id_salt(id)
        .default_open(open)
        .icon(theme::fold_icon)
        .show(ui, add);
}

/// Bold letters. Where the window has no bold face, the letters are drawn a second time beside.
fn bold(ui: &mut Ui, text: &str, size: f32, col: Color32) {
    if ui.data(|d| {
        d.get_temp::<bool>(egui::Id::unique("real-bold"))
            .unwrap_or(false)
    }) {
        ui.label(
            egui::RichText::new(text)
                .font(egui::FontId::new(
                    size,
                    egui::FontFamily::Name("bold".into()),
                ))
                .color(col),
        );
        return;
    }
    let r = ui.label(egui::RichText::new(text).size(size).color(col));
    let g = ui.painter().layout(
        text.into(),
        egui::FontId::proportional(size),
        col,
        r.rect.width() + 1.0,
    );
    ui.painter()
        .galley(r.rect.min + egui::vec2(size * 0.035, 0.0), g, col);
}

/// A menu item. The key is written after three spaces and stands at the right edge.
pub fn item(text: &str) -> egui::Button<'_> {
    match text.split_once("   ") {
        Some((name, key)) => egui::Button::new(name).shortcut_text(key),
        None => egui::Button::new(text),
    }
}

/// A number without needless zeros, with a comma when the interface is Polish.
pub fn number(v: f64, _: std::ops::RangeInclusive<usize>) -> String {
    // With big numbers the hundredths add nothing and only stretch the panel.
    let s = if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    };
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        if crate::i18n::now() == crate::i18n::Lang::Polish {
            s.replace('.', ",")
        } else {
            s.into()
        }
    }
}

/// A field's label in a fixed column on the left, so that the fields start in one line.
pub fn field(ui: &mut Ui, label: &str) {
    let mut c = tr(label).chars();
    let name = c
        .next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
    ui.allocate_ui_with_layout(
        vec2(104.0, 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(104.0);
            ui.add(egui::Label::new(egui::RichText::new(name)).wrap());
        },
    );
}

/// A toggle with a visible background also when it is not selected.
pub fn chip(ui: &mut Ui, on: bool, text: impl Into<egui::WidgetText>) -> Response {
    ui.add(theme::chip(on, text.into()))
}

/// The button and Ctrl+B: emphasizes the selected letters or the word at the cursor of field `id`.
pub fn strong_button(ui: &mut Ui, id: egui::Id, text: &mut String) -> bool {
    let press = ui
        .button(tr("Emphasise word"))
        .on_hover_text(tr("Ctrl + B. Typing stars works too: *word*"))
        .clicked();
    let key = ui.memory(|m| m.has_focus(id))
        && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::B));
    if !press && !key {
        return false;
    }
    let range = egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range());
    let n = text.chars().count();
    let (a, b) = range.map_or((n, n), |r| {
        (r.primary.index.into(), r.secondary.index.into())
    });
    let (new, a, b) = crate::model::emphasize(text, a, b);
    let ch = new != *text;
    if ch && let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), id) {
        let at = |i: usize| egui::text::CCursor::new(i);
        s.cursor
            .set_char_range(Some(egui::text::CCursorRange::two(at(a), at(b))));
        s.store(ui.ctx(), id);
    }
    *text = new;
    ch
}

/// Typeface and size of the selected words, or of the word at the cursor of field `id`.
pub fn word_font(ui: &mut Ui, id: egui::Id, text: &mut String) -> bool {
    use crate::words::{Face, face_at, set};
    let state = egui::TextEdit::load_state(ui.ctx(), id);
    let n = text.chars().count();
    let (a, b) = state
        .as_ref()
        .and_then(|s| s.cursor.char_range())
        .map_or((n, n), |r| {
            (r.primary.index.into(), r.secondary.index.into())
        });
    let now = face_at(text, a.min(b)).or_else(|| face_at(text, a.max(b)));
    let mut want = None;
    // The list stays open, so that the size can be changed a few times in a row.
    let stay = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let pop = egui::containers::menu::MenuButton::new(tr("Font of the word"))
        .config(stay)
        .ui(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("For the selected words, or the word at the cursor"))
                    .size(12.0)
                    .color(theme::muted()),
            );
            ui.horizontal(|ui| {
                for (name, k) in [("A−", 1.0 / 1.2), ("A+", 1.2)] {
                    if ui
                        .add_sized(
                            [38.0, 26.0],
                            egui::Button::new(egui::RichText::new(name).strong()),
                        )
                        .on_hover_text(tr("Smaller or larger letters"))
                        .clicked()
                    {
                        // Without another typeface the word keeps the main one, only its size changes.
                        let f = now.clone().unwrap_or(Face {
                            font: String::new(),
                            scale: 1.0,
                        });
                        want = Some(Some(Face {
                            scale: (f.scale * k).clamp(0.3, 3.0),
                            ..f
                        }));
                    }
                }
                if ui
                    .add_enabled(now.is_some(), egui::Button::new(tr("As the rest")))
                    .clicked()
                {
                    want = Some(None);
                    ui.close();
                }
            });
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .show(ui, |ui| {
                    for f in crate::text::font_names() {
                        if ui
                            .selectable_label(now.as_ref().is_some_and(|n| n.font == f), &f)
                            .clicked()
                        {
                            want = Some(Some(Face {
                                scale: now.as_ref().map_or(1.0, |n| n.scale),
                                font: f,
                            }));
                            ui.close();
                        }
                    }
                });
        });
    pop.0.on_hover_text(tr(
        "Several fonts in one text. The text field shows them as {Bangers: pow}",
    ));
    let Some(face) = want else { return false };
    // The caller knows the main typeface.
    let face = face.map(|f| {
        if f.font.is_empty() {
            Face {
                font: ui
                    .data(|d| d.get_temp(id.with("main")))
                    .unwrap_or_else(|| "Comic Neue Bold".into()),
                ..f
            }
        } else {
            f
        }
    });
    let (new, a, b) = set(text, a, b, face);
    let ch = new != *text;
    if ch && let Some(mut s) = state {
        let at = |i: usize| egui::text::CCursor::new(i);
        s.cursor
            .set_char_range(Some(egui::text::CCursorRange::two(at(a), at(b))));
        s.store(ui.ctx(), id);
    }
    *text = new;
    ch
}

/// Both tools for single words, under a text field.
pub fn word_tools(ui: &mut Ui, id: egui::Id, t: &mut crate::model::TextStyle) -> bool {
    ui.data_mut(|d| d.insert_temp(id.with("main"), t.font.clone()));
    let strong = strong_button(ui, id, &mut t.text);
    word_font(ui, id, &mut t.text) || strong
}

/// Switching on and adjusting the hand-drawn look; `panel` adds the choice between the border and everything.
pub fn sketch_box(ui: &mut Ui, s: &mut Option<crate::model::Sketch>, panel: bool) {
    let mut on = s.is_some();
    tick(ui, &mut on, tr("Drawn by hand")).on_hover_text(tr(
        "As if sketched with a pencil and marker. Photos stay as they are",
    ));
    if on != s.is_some() {
        *s = on.then(|| crate::model::Sketch {
            seed: crate::model::new_id() as u32 % 10_000,
            ..Default::default()
        });
    }
    let Some(k) = s else { return };
    if panel {
        tick(ui, &mut k.inside, tr("Also what is inside the panel"));
    }
    slider(ui, "trembling", &mut k.rough, 0.2..=2.0, "");
    pick(
        ui,
        "sketch-fill",
        tr("Colours"),
        &crate::model::Hatch::ALL,
        &mut k.fill,
    );
    if k.fill != crate::model::Hatch::Solid {
        slider(ui, "stroke gap", &mut k.gap, 0.4..=3.0, "");
    }
    if ui
        .button(tr("Draw it once more"))
        .on_hover_text(tr("The hand goes a little differently"))
        .clicked()
    {
        k.seed = (k.seed * 31 + 17) % 9973;
    }
}

/// The most important button of a window.
pub fn main_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(tr(text))
            .color(theme::on_accent())
            .strong(),
    )
    .fill(theme::accent())
    .min_size(vec2(0.0, 32.0))
}

/// A row of toggled labels; returns true when the choice changed.
pub fn chips<T: PartialEq + Copy>(ui: &mut Ui, all: &[(T, &str)], cur: &mut T) -> bool {
    let mut ch = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        for (v, n) in all {
            if chip(ui, cur == v, tr(n)).clicked() && cur != v {
                *cur = *v;
                ch = true;
            }
        }
    });
    ch
}

/// The same labels in one row that scrolls sideways, also with the plain wheel; its edge fades where there is more.
pub fn chip_strip<T: PartialEq + Copy>(ui: &mut Ui, all: &[(T, &str)], cur: &mut T) -> bool {
    let mut ch = false;
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal()
        .id_salt("chips")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for (v, n) in all {
                    let r = chip(ui, cur == v, tr(n));
                    if r.gained_focus() || r.clicked() {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() && cur != v {
                        *cur = *v;
                        ch = true;
                    }
                }
            });
        });
    ui.style_mut().always_scroll_the_only_direction = false;
    ch
}

/// One of a few: joined fields, the chosen one raised. Returns true when the choice changed.
pub fn switch<T: PartialEq + Copy>(ui: &mut Ui, all: &[(T, &str)], cur: &mut T) -> bool {
    switch_with(ui, all, &[], cur)
}

/// A `switch` with a hint for each field.
pub fn switch_with<T: PartialEq + Copy>(
    ui: &mut Ui,
    all: &[(T, &str)],
    hints: &[&str],
    cur: &mut T,
) -> bool {
    const H: f32 = 32.0;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text: Vec<f32> = all
        .iter()
        .map(|a| {
            ui.painter()
                .layout_no_wrap(tr(a.1).into(), font.clone(), theme::ink())
                .size()
                .x
        })
        .collect();
    let (n, sum) = (all.len() as f32, text.iter().sum::<f32>());
    let room = ui.available_width() - 4.0;
    let widest = text.iter().fold(0.0f32, |a, b| a.max(*b)) + 20.0;
    // Fields of one width where they fit, then as wide as their names, and at last separate labels.
    let wide: Vec<f32> = if widest * n <= room {
        vec![widest; all.len()]
    } else if sum + 12.0 * n <= room {
        let pad = ((room - sum) / n).min(20.0);
        text.iter().map(|w| w + pad).collect()
    } else {
        return chips(ui, all, cur);
    };
    let (r, whole) =
        ui.allocate_exact_size(vec2(wide.iter().sum::<f32>() + 4.0, H), Sense::hover());
    ui.painter().rect_filled(r, 8, theme::track());
    let at = all.iter().position(|a| a.0 == *cur);
    let id = |i: usize| whole.id.with(i);
    let mut to = None;
    // Tab stops once, on the chosen field; the arrows go through the rest.
    if let Some(i) = at.filter(|&i| ui.memory(|m| m.has_focus(id(i)))) {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id(i),
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        let (left, right) = ui.input_mut(|k| {
            (
                k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                k.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            )
        });
        let next = if right {
            i + 1
        } else if left && i > 0 {
            i - 1
        } else {
            i
        };
        if next != i && next < all.len() {
            to = Some(next);
            ui.memory_mut(|m| m.request_focus(id(next)));
        }
    }
    let mut x = r.min.x + 2.0;
    for (i, a) in all.iter().enumerate() {
        let cell = egui::Rect::from_min_size(pos2(x, r.min.y + 2.0), vec2(wide[i], H - 4.0));
        x += wide[i];
        let (on, can) = (at == Some(i), ui.is_enabled());
        let sense = if !can {
            Sense::hover()
        } else if on || at.is_none() || to == Some(i) {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let mut resp = ui.interact(cell, id(i), sense);
        if can {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        if let Some(h) = hints.get(i).filter(|h| !h.is_empty()) {
            resp = resp.on_hover_text(*h);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, can, on, tr(a.1)));
        if on {
            ui.painter().rect(
                cell,
                6,
                theme::panel(),
                Stroke::new(1.0, theme::edge()),
                StrokeKind::Inside,
            );
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(
                cell,
                6,
                Stroke::new(2.0, theme::focus()),
                StrokeKind::Inside,
            );
        }
        let col = if on || can && resp.hovered() {
            theme::ink()
        } else {
            theme::muted()
        };
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            tr(a.1),
            font.clone(),
            col,
        );
        if resp.clicked() && !on {
            to = Some(i);
        }
    }
    let Some(i) = to else { return false };
    *cur = all[i].0;
    ui.ctx().request_repaint();
    true
}

/// The button that deletes, in its own colour.
pub fn delete_button() -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(tr("Delete")).color(theme::danger()))
}

/// Whether a name on a list holds the searched letters.
pub fn found(name: &str, find: &str) -> bool {
    find.is_empty() || crate::i18n::plain(name).contains(&crate::i18n::plain(find.trim()))
}

/// An open list with a search field above it when it is long. A chosen row calls `ui.close()`.
pub fn combo_list(
    ui: &mut Ui,
    list: egui::ComboBox<'_>,
    n: usize,
    rows: impl FnOnce(&mut Ui, &str),
) {
    list.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let key = ui.scope_id().with("find");
            // A list opened again starts from the whole of it, not from the last search.
            let now = ui.ctx().cumulative_pass_nr();
            let (seen, was): (u64, String) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let mut find = if seen + 1 >= now { was } else { String::new() };
            if n >= 10 {
                let fresh = !ui.ctx().memory(|m| m.focused().is_some_and(|f| f == key));
                let e = ui.add(
                    egui::TextEdit::singleline(&mut find)
                        .id(key)
                        .hint_text(tr("Find"))
                        .desired_width(f32::INFINITY),
                );
                if fresh && find.is_empty() {
                    e.request_focus();
                }
            }
            rows(ui, &find);
            ui.data_mut(|d| d.insert_temp(key, (now, find)));
        });
}

pub fn pick<T: PartialEq + Copy>(
    ui: &mut Ui,
    id: &str,
    label: &str,
    all: &[(T, &str)],
    cur: &mut T,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        field(ui, label);
        let now = all.iter().find(|a| a.0 == *cur).map_or("?", |a| tr(a.1));
        combo_list(
            ui,
            theme::combo(id)
                .width(150.0)
                .height(340.0)
                .selected_text(now),
            all.len(),
            |ui, find| {
                for (v, n) in all.iter().filter(|a| found(tr(a.1), find)) {
                    if ui.selectable_value(cur, *v, tr(n)).clicked() {
                        ch = true;
                        ui.close();
                    }
                }
            },
        );
    });
    ch
}

pub fn slider(
    ui: &mut Ui,
    label: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
) -> bool {
    ui.horizontal(|ui| {
        field(ui, label);
        let wide = (ui.available_width() - 82.0).clamp(56.0, 150.0);
        // A slider rounds the value already when drawn, and that is not a change made by a person.
        let mut x = *v;
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = wide;
            ui.spacing_mut().interact_size.y = 20.0;
            ui.visuals_mut().selection.bg_fill = theme::ink();
            let w = &mut ui.visuals_mut().widgets;
            for (s, edge) in [
                (&mut w.inactive, theme::ink()),
                (&mut w.hovered, theme::accent()),
                (&mut w.active, theme::accent()),
            ] {
                (s.fg_stroke, s.bg_stroke) = (Stroke::new(2.0, edge), Stroke::NONE);
            }
            let r = ui.add(
                egui::Slider::new(&mut x, range.clone())
                    .show_value(false)
                    .trailing_fill(true)
                    .clamping(egui::SliderClamping::Edits),
            );
            // The value from when the thing was selected waits for a double click.
            let what: Option<u64> = ui.data(|d| d.get_temp(egui::Id::unique("subject")));
            let key = r.id.with(("first", what));
            let first = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(key, || *v));
            if r.double_clicked() {
                x = first;
            }
            r.on_hover_text(tr("Double-click brings the value back"));
        });
        let span = (range.end() - range.start()).abs();
        ui.add_sized(
            vec2(66.0, ui.spacing().interact_size.y),
            egui::DragValue::new(&mut x)
                .range(range)
                .clamp_existing_to_range(false)
                .speed(span / 200.0)
                .suffix(unit)
                .max_decimals(2)
                .custom_formatter(number),
        );
        let moved = (x - *v).abs() > 0.0051_f32.max(v.abs() * 1e-5);
        if moved {
            *v = x;
        }
        moved
    })
    .inner
}

pub fn font_pick(ui: &mut Ui, cur: &mut String) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        field(ui, "Font");
        let all = crate::text::font_names();
        let now = cur.clone();
        combo_list(
            ui,
            theme::combo("font")
                .width(170.0)
                .height(360.0)
                .selected_text(now),
            all.len(),
            |ui, find| {
                for f in all.into_iter().filter(|f| found(f, find)) {
                    // Each typeface shows itself, as long as the window has it.
                    let own = egui::FontFamily::Name(f.as_str().into());
                    let known = ui.data(|d| {
                        d.get_temp::<bool>(egui::Id::unique("real-bold"))
                            .unwrap_or(false)
                    }) && crate::text::BUNDLED.iter().any(|(n, _)| *n == f);
                    let label = egui::RichText::new(&f).size(16.0);
                    if ui
                        .selectable_value(
                            cur,
                            f.clone(),
                            if known { label.family(own) } else { label },
                        )
                        .clicked()
                    {
                        ch = true;
                        ui.close();
                    }
                }
            },
        );
    });
    ch
}

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Eye,
    EyeOff,
    Locked,
    Unlocked,
    Undo,
    Redo,
    Help,
    Close,
    Layout,
    Points,
    Knife,
    Stamp,
    Add,
    Around,
    Apart,
}

/// Signs of the tools for panels.
pub fn mode_icon(p: &egui::Painter, c: Pos2, g: Glyph, col: Color32) {
    let s = Stroke::new(1.7, col);
    let at = |x: f32, y: f32| c + vec2(x, y);
    let line = |v: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            v.iter().map(|q| at(q.0, q.1)).collect(),
            s,
        ));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_stroke(
            egui::Rect::from_min_max(at(x0, y0), at(x1, y1)),
            1,
            s,
            StrokeKind::Middle,
        );
    };
    match g {
        Glyph::Layout => {
            rect(-9.0, -9.0, 9.0, -1.5);
            rect(-9.0, 1.5, -1.0, 9.0);
            rect(2.0, 1.5, 9.0, 9.0);
        }
        Glyph::Points => {
            line(&[
                (-8.0, 7.0),
                (-6.5, 0.0),
                (-2.0, -5.0),
                (4.0, -7.0),
                (8.0, -7.0),
            ]);
            for q in [(-8.0, 7.0), (8.0, -7.0)] {
                p.circle_filled(at(q.0, q.1), 3.0, col);
            }
        }
        Glyph::Knife => {
            line(&[(-9.0, 9.0), (-1.0, 1.0)]);
            line(&[
                (-1.0, 1.0),
                (7.0, -9.0),
                (9.0, -7.0),
                (2.0, 4.0),
                (-1.0, 1.0),
            ]);
        }
        Glyph::Stamp => {
            line(&[(-8.0, 9.0), (8.0, 9.0)]);
            line(&[
                (-7.0, 5.0),
                (-7.0, 1.0),
                (-2.0, 0.0),
                (-3.0, -5.0),
                (-1.5, -8.5),
                (1.5, -8.5),
                (3.0, -5.0),
                (2.0, 0.0),
                (7.0, 1.0),
                (7.0, 5.0),
                (-7.0, 5.0),
            ]);
        }
        Glyph::Add => {
            rect(-9.0, -9.0, 9.0, 9.0);
            line(&[(-4.0, 0.0), (4.0, 0.0)]);
            line(&[(0.0, -4.0), (0.0, 4.0)]);
        }
        _ => {
            rect(-3.0, -9.0, 3.0, 9.0);
            line(&[(-5.5, 0.0), (-10.0, 0.0)]);
            line(&[(-8.0, -2.5), (-10.5, 0.0), (-8.0, 2.5)]);
            line(&[(5.5, 0.0), (10.0, 0.0)]);
            line(&[(8.0, -2.5), (10.5, 0.0), (8.0, 2.5)]);
            if g == Glyph::Apart {
                line(&[(-9.0, 9.0), (9.0, -9.0)]);
            }
        }
    }
}

/// A small button with a drawn sign; the window font has no such symbols.
pub fn glyph_button(ui: &mut Ui, g: Glyph, hint: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 8, theme::hover());
    }
    if resp.has_focus() {
        p.rect_stroke(r, 8, Stroke::new(2.0, theme::focus()), StrokeKind::Inside);
    }
    let col = if matches!(g, Glyph::EyeOff | Glyph::Locked) {
        theme::accent()
    } else {
        theme::ink()
    };
    let s = Stroke::new(1.4, col);
    let c = r.center();
    let line = |v: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            v.iter().map(|q| c + vec2(q.0, q.1)).collect(),
            s,
        ));
    };
    match g {
        Glyph::Eye | Glyph::EyeOff => {
            line(&[
                (-7.0, 0.0),
                (-4.0, -3.2),
                (0.0, -4.4),
                (4.0, -3.2),
                (7.0, 0.0),
                (4.0, 3.2),
                (0.0, 4.4),
                (-4.0, 3.2),
                (-7.0, 0.0),
            ]);
            p.circle_filled(c, 2.0, col);
            if g == Glyph::EyeOff {
                line(&[(-6.0, 6.0), (6.0, -6.0)]);
            }
        }
        Glyph::Locked | Glyph::Unlocked => {
            p.rect_filled(
                egui::Rect::from_min_max(c + vec2(-5.0, -1.0), c + vec2(5.0, 6.0)),
                1,
                col,
            );
            let dy = if g == Glyph::Locked { -1.0 } else { -3.5 };
            line(&[
                (-3.0, -1.0),
                (-3.0, -4.0),
                (-1.5, -6.5),
                (1.5, -6.5),
                (3.0, -4.0),
                (3.0, dy),
            ]);
        }
        Glyph::Undo | Glyph::Redo => {
            let k = if g == Glyph::Undo { 1.0 } else { -1.0 };
            let turn =
                |v: &[(f32, f32)]| line(&v.iter().map(|q| (q.0 * k, q.1)).collect::<Vec<_>>());
            turn(&[(-2.5, -7.0), (-6.5, -3.0), (-2.5, 1.0)]);
            turn(&[
                (-6.5, -3.0),
                (2.0, -3.0),
                (4.6, -1.9),
                (6.0, 0.8),
                (5.4, 3.8),
                (3.2, 5.6),
                (0.0, 6.0),
                (-2.5, 6.0),
            ]);
        }
        Glyph::Help => {
            p.circle_stroke(c, 8.5, s);
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(12.0),
                col,
            );
        }
        Glyph::Close => {
            line(&[(-4.5, -4.5), (4.5, 4.5)]);
            line(&[(4.5, -4.5), (-4.5, 4.5)]);
        }
        Glyph::Layout
        | Glyph::Points
        | Glyph::Knife
        | Glyph::Stamp
        | Glyph::Add
        | Glyph::Around
        | Glyph::Apart => mode_icon(p, c, g, col),
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_change_a_switch_once_the_keyboard_is_there() {
        let ctx = egui::Context::default();
        let mut cur = 0;
        let step = |keys: &[egui::Key], cur: &mut i32| {
            let events = keys
                .iter()
                .map(|&key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect();
            let screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0)));
            for events in [events, vec![]] {
                let raw = egui::RawInput {
                    events,
                    screen_rect,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    switch_with(ui, &[(0, "a"), (1, "b"), (2, "c")], &[], cur);
                });
                out.textures_delta.clear();
            }
        };
        step(&[], &mut cur);
        step(&[egui::Key::ArrowRight], &mut cur);
        assert_eq!(cur, 0, "the arrows are free until the keyboard is here");
        step(&[egui::Key::Tab], &mut cur);
        step(&[egui::Key::ArrowRight], &mut cur);
        assert_eq!(cur, 1);
        step(&[egui::Key::ArrowRight], &mut cur);
        step(&[egui::Key::ArrowRight], &mut cur);
        assert_eq!(cur, 2, "it stops at the end");
        step(&[egui::Key::ArrowLeft], &mut cur);
        assert_eq!(cur, 1);
    }
}
