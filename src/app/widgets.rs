//! Small interface elements: icons, cards, colours.
use super::*;
use egui::{Pos2, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// A tool icon drawn as vectors in a 24×24 square.
pub fn icon(p: &egui::Painter, c: Pos2, tab: Tab, col: Color32) {
    let s = Stroke::new(1.8, col);
    let at = |x: f32, y: f32| pos2(c.x - 12.0 + x, c.y - 12.0 + y);
    let line = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Pos2> = pts.iter().map(|q| at(q.0, q.1)).collect();
        p.add(if closed { egui::Shape::closed_line(v, s) } else { egui::Shape::line(v, s) });
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: u8| {
        p.rect_stroke(egui::Rect::from_min_max(at(x0, y0), at(x1, y1)), r, s, StrokeKind::Middle);
    };
    match tab {
        Tab::Panels => {
            rect(2.0, 2.0, 22.0, 10.0, 1);
            line(&[(2.0, 13.0), (13.0, 13.0), (10.0, 22.0), (2.0, 22.0)], true);
            line(&[(16.0, 13.0), (22.0, 13.0), (22.0, 22.0), (13.0, 22.0)], true);
        }
        Tab::Bubbles => line(&[(5.0, 3.0), (19.0, 3.0), (22.0, 6.0), (22.0, 13.0), (19.0, 16.0), (12.0, 16.0), (6.0, 22.0), (7.0, 16.0), (5.0, 16.0), (2.0, 13.0), (2.0, 6.0)], true),
        Tab::Text => {
            line(&[(3.0, 7.0), (3.0, 3.0), (21.0, 3.0), (21.0, 7.0)], false);
            line(&[(12.0, 3.0), (12.0, 21.0)], false);
            line(&[(8.0, 21.0), (16.0, 21.0)], false);
        }
        Tab::People => {
            p.circle_stroke(at(12.0, 7.0), 5.0, s);
            line(&[(3.0, 22.0), (4.0, 17.5), (8.0, 15.0), (16.0, 15.0), (20.0, 17.5), (21.0, 22.0)], false);
        }
        Tab::Elements => {
            p.circle_stroke(at(7.0, 7.0), 4.5, s);
            line(&[(17.0, 2.0), (22.0, 11.0), (12.5, 11.0)], true);
            rect(2.5, 14.0, 11.0, 22.0, 1);
            line(&[(18.0, 13.0), (22.0, 18.0), (18.0, 23.0), (14.0, 18.0)], true);
        }
        Tab::Tones => {
            for i in 0..4 {
                for j in 0..4 {
                    p.circle_filled(at(4.0 + i as f32 * 5.4, 4.0 + j as f32 * 5.4), 0.7 + j as f32 * 0.6, col);
                }
            }
        }
        Tab::Online => {
            p.circle_stroke(at(10.0, 10.0), 7.0, s);
            line(&[(15.2, 15.2), (22.0, 22.0)], false);
        }
        Tab::Draw => {
            line(&[(3.0, 21.0), (5.0, 15.0), (17.0, 3.0), (21.0, 7.0), (9.0, 19.0)], true);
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
pub fn card(ui: &mut Ui, size: Vec2, tex: Option<&TextureHandle>, label: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let hover = resp.hovered() || resp.dragged();
    let p = ui.painter();
    p.rect_filled(r, 8, CARD);
    let edge = if on { Stroke::new(2.0, ACCENT) } else if hover { Stroke::new(1.5, MUTED) } else { Stroke::new(1.0, super::LINE) };
    p.rect_stroke(r, 8, edge, StrokeKind::Inside);
    if resp.has_focus() {
        p.rect_stroke(r.expand(1.0), 9, Stroke::new(2.0, INK), StrokeKind::Outside);
    }
    let text_h = if label.is_empty() { 0.0 } else { 20.0 };
    let area = egui::Rect::from_min_max(r.min + vec2(6.0, 6.0), r.max - vec2(6.0, 4.0 + text_h));
    match tex {
        Some(t) => {
            let s = t.resolution_vec2();
            let k = (area.width() / s.x).min(area.height() / s.y);
            let uv = egui::Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            p.image(t.id(), egui::Rect::from_center_size(area.center(), s * k), uv, Color32::WHITE);
        }
        None => {
            p.text(area.center(), egui::Align2::CENTER_CENTER, "…", egui::FontId::proportional(16.0), MUTED);
        }
    }
    if !label.is_empty() {
        elided(ui, pos2(r.center().x, r.max.y - 12.0), label, r.width() - 10.0);
    }
    resp.on_hover_cursor(egui::CursorIcon::Grab)
}

pub fn elided(ui: &Ui, at: Pos2, label: &str, width: f32) {
    let label = tr(label);
    // A name that is too long first shrinks and wraps to a second line, and only then gets an ellipsis.
    let mut g = ui.painter().layout_no_wrap(label.into(), egui::FontId::proportional(12.0), INK);
    if g.size().x > width {
        let mut job = egui::text::LayoutJob::single_section(label.into(), egui::TextFormat { line_height: Some(11.5), ..egui::TextFormat::simple(egui::FontId::proportional(10.5), INK) });
        job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 2, ..Default::default() };
        job.halign = egui::Align::Center;
        g = ui.painter().layout_job(job);
    }
    ui.painter().galley(at - g.rect.center().to_vec2(), g, INK);
}

/// A colour field with a few quick samples.
/// A colour sample that opens a palette: ready colours with one click,
/// and sliders for an exact choice below.
/// A place for the small picture of an object in a list.
pub fn small_picture(ui: &mut Ui, t: Option<&egui::TextureHandle>) {
    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 4, CARD);
    if let Some(t) = t {
        let s = t.resolution_vec2();
        let fit = egui::Rect::from_center_size(r.center(), s * (24.0 / s.x.max(s.y).max(1.0)));
        ui.painter().image(t.id(), fit, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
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
        ctx.data(|d| d.get_temp::<Dropper>(Dropper::key())).filter(|d| d.got.is_none())
    }
    pub fn give(self, ctx: &egui::Context, c: Rgb) {
        ctx.data_mut(|d| d.insert_temp(Dropper::key(), Dropper { got: Some(c), ..self }));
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
        let line = if on || resp.hovered() { Stroke::new(2.0, ACCENT) } else { Stroke::new(1.0, Color32::from_gray(150)) };
        ui.painter().rect(r.shrink(1.0), 4, of(c), line, StrokeKind::Inside);
        resp
    };
    let r = button(ui, *c, vec2(40.0, 22.0), false).on_hover_text(tr("Change colour"));
    let recent = egui::Id::unique("recent-colours");
    let note = |ui: &Ui, c: Rgb| ui.data_mut(|d| {
        let v: &mut Vec<Rgb> = d.get_temp_mut_or_default(recent);
        v.retain(|x| *x != c);
        v.insert(0, c);
        v.truncate(8);
    });
    let asked = ui.data(|d| d.get_temp::<Dropper>(Dropper::key()));
    if let Some(got) = asked.filter(|d| d.who == r.id).and_then(|d| d.got) {
        Dropper::stop(ui.ctx());
        note(ui, got);
        *c = got;
        ch = true;
    }
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for (name, key) in [("In this comic", egui::Id::unique("comic-colours")), ("Recently used", recent)] {
            let list: Vec<Rgb> = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            if !list.is_empty() {
                ui.label(egui::RichText::new(tr(name)).size(12.0).color(MUTED));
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
        ui.label(egui::RichText::new(tr("Ready colours")).size(12.0).color(MUTED));
        let hues: [Rgb; 8] = [[226, 50, 40], [245, 130, 30], [255, 205, 40], [70, 175, 75], [40, 175, 190], [40, 105, 215], [130, 75, 200], [235, 90, 150]];
        let greys: [Rgb; 8] = [[0, 0, 0], [70, 70, 74], [140, 140, 146], [205, 205, 210], [255, 255, 255], [120, 74, 40], [200, 145, 95], [250, 215, 180]];
        let mix = |c: Rgb, to: f32, k: f32| c.map(|v| (v as f32 + (to - v as f32) * k).round() as u8);
        egui::Grid::new("palette").spacing(vec2(4.0, 4.0)).show(ui, |ui| {
            for row in [greys, hues, hues.map(|c| mix(c, 255.0, 0.45)), hues.map(|c| mix(c, 255.0, 0.75)), hues.map(|c| mix(c, 0.0, 0.45))] {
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
        if ui.button(tr("Take from the page")).on_hover_text(tr("Then click any place on the page")).clicked() {
            ui.data_mut(|d| d.insert_temp(Dropper::key(), Dropper { who: r.id, got: None }));
            ui.close();
        }
        ui.collapsing(tr("Exact colour"), |ui| {
            // A shade of grey does not remember its hue, so the sliders keep it separately.
            let key = ui.scope_id().with("hsv");
            let kept: Option<(Rgb, Hsva)> = ui.data(|d| d.get_temp(key));
            let mut h = kept.filter(|k| k.0 == *c).map_or_else(|| Hsva::from_srgb(*c), |k| k.1);
            let mut moved = ui.add(egui::Slider::new(&mut h.h, 0.0..=1.0).text(tr("hue"))).changed();
            moved |= ui.add(egui::Slider::new(&mut h.s, 0.0..=1.0).text(tr("saturation"))).changed();
            moved |= ui.add(egui::Slider::new(&mut h.v, 0.0..=1.0).text(tr("brightness"))).changed();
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

pub fn title(ui: &mut Ui, text: &str, hint: &str) {
    ui.add_space(2.0);
    bold(ui, tr(text), 18.0);
    if !hint.is_empty() {
        ui.label(egui::RichText::new(tr(hint)).size(12.5).color(MUTED));
    }
    ui.add_space(4.0);
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    bold(ui, tr(text), 14.0);
}

/// A part of a panel that folds away. The choice stays until the program closes.
pub fn fold<R>(ui: &mut Ui, text: &str, open: bool, add: impl FnOnce(&mut Ui) -> R) {
    ui.add_space(6.0);
    let real = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("real-bold")).unwrap_or(false));
    let family = if real { egui::FontFamily::Name("bold".into()) } else { egui::FontFamily::Proportional };
    let head = egui::RichText::new(tr(text)).font(egui::FontId::new(14.0, family)).color(super::INK);
    egui::CollapsingHeader::new(head).id_salt((text, open)).default_open(open).show_unindented(ui, add);
}

/// Bold letters. Where the window has no bold face, the letters are drawn a second time beside.
fn bold(ui: &mut Ui, text: &str, size: f32) {
    if ui.data(|d| d.get_temp::<bool>(egui::Id::unique("real-bold")).unwrap_or(false)) {
        ui.label(egui::RichText::new(text).font(egui::FontId::new(size, egui::FontFamily::Name("bold".into()))).color(super::INK));
        return;
    }
    let r = ui.label(egui::RichText::new(text).size(size).color(super::INK));
    let g = ui.painter().layout(text.into(), egui::FontId::proportional(size), super::INK, r.rect.width() + 1.0);
    ui.painter().galley(r.rect.min + egui::vec2(size * 0.035, 0.0), g, super::INK);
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
    let s = if v.abs() >= 100.0 { format!("{v:.1}") } else { format!("{v:.2}") };
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { if crate::i18n::now() == crate::i18n::Lang::Polish { s.replace('.', ",") } else { s.into() } }
}

/// A field's label in a fixed column on the left, so that the fields start in one line.
pub fn field(ui: &mut Ui, label: &str) {
    let mut c = tr(label).chars();
    let name = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
    ui.allocate_ui_with_layout(vec2(104.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(104.0);
        ui.add(egui::Label::new(egui::RichText::new(name).size(13.0)).wrap());
    });
}

/// A toggle with a visible background also when it is not selected.
pub fn chip(ui: &mut Ui, on: bool, text: impl Into<egui::WidgetText>) -> Response {
    let mut b = egui::Button::selectable(on, text.into()).frame_when_inactive(true);
    if on {
        b = b.stroke(Stroke::new(1.5, ACCENT));
    }
    ui.add(b)
}

/// A `chip` that writes the chosen value at once.
pub fn choice<T: PartialEq>(ui: &mut Ui, cur: &mut T, v: T, text: impl Into<egui::WidgetText>) -> Response {
    let r = chip(ui, *cur == v, text);
    if r.clicked() {
        *cur = v;
    }
    r
}

/// The button and Ctrl+B: emphasizes the selected letters or the word at the cursor of field `id`.
pub fn strong_button(ui: &mut Ui, id: egui::Id, text: &mut String) -> bool {
    let press = ui.button(tr("Emphasise word")).on_hover_text(tr("Ctrl + B. Typing stars works too: *word*")).clicked();
    let key = ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::B));
    if !press && !key {
        return false;
    }
    let range = egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range());
    let n = text.chars().count();
    let (a, b) = range.map_or((n, n), |r| (r.primary.index.into(), r.secondary.index.into()));
    let (new, a, b) = crate::model::emphasize(text, a, b);
    let ch = new != *text;
    if ch && let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), id) {
        let at = |i: usize| egui::text::CCursor::new(i);
        s.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(a), at(b))));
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
    let (a, b) = state.as_ref().and_then(|s| s.cursor.char_range()).map_or((n, n), |r| (r.primary.index.into(), r.secondary.index.into()));
    let now = face_at(text, a.min(b)).or_else(|| face_at(text, a.max(b)));
    let mut want = None;
    // The list stays open, so that the size can be changed a few times in a row.
    let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let pop = egui::containers::menu::MenuButton::new(tr("Font of the word")).config(stay).ui(ui, |ui| {
        ui.label(egui::RichText::new(tr("For the selected words, or the word at the cursor")).size(12.0).color(MUTED));
        ui.horizontal(|ui| {
            for (name, k) in [("A−", 1.0 / 1.2), ("A+", 1.2)] {
                if ui.add_sized([38.0, 26.0], egui::Button::new(egui::RichText::new(name).strong())).on_hover_text(tr("Smaller or larger letters")).clicked() {
                    // Without another typeface the word keeps the main one, only its size changes.
                    let f = now.clone().unwrap_or(Face { font: String::new(), scale: 1.0 });
                    want = Some(Some(Face { scale: (f.scale * k).clamp(0.3, 3.0), ..f }));
                }
            }
            if ui.add_enabled(now.is_some(), egui::Button::new(tr("As the rest"))).clicked() {
                want = Some(None);
                ui.close();
            }
        });
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for f in crate::text::font_names() {
                if ui.selectable_label(now.as_ref().is_some_and(|n| n.font == f), &f).clicked() {
                    want = Some(Some(Face { scale: now.as_ref().map_or(1.0, |n| n.scale), font: f }));
                    ui.close();
                }
            }
        });
    });
    pop.0.on_hover_text(tr("Several fonts in one text. The text field shows them as {Bangers: pow}"));
    let Some(face) = want else { return false };
    // The caller knows the main typeface.
    let face = face.map(|f| if f.font.is_empty() { Face { font: ui.data(|d| d.get_temp(id.with("main"))).unwrap_or_else(|| "Comic Neue Bold".into()), ..f } } else { f });
    let (new, a, b) = set(text, a, b, face);
    let ch = new != *text;
    if ch && let Some(mut s) = state {
        let at = |i: usize| egui::text::CCursor::new(i);
        s.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(a), at(b))));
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
    ui.checkbox(&mut on, tr("Drawn by hand")).on_hover_text(tr("As if sketched with a pencil and marker. Photos stay as they are"));
    if on != s.is_some() {
        *s = on.then(|| crate::model::Sketch { seed: crate::model::new_id() as u32 % 10_000, ..Default::default() });
    }
    let Some(k) = s else { return };
    if panel {
        ui.checkbox(&mut k.inside, tr("Also what is inside the panel"));
    }
    slider(ui, "trembling", &mut k.rough, 0.2..=2.0, "");
    pick(ui, "sketch-fill", tr("Colours"), &crate::model::Hatch::ALL, &mut k.fill);
    if k.fill != crate::model::Hatch::Solid {
        slider(ui, "stroke gap", &mut k.gap, 0.4..=3.0, "");
    }
    if ui.button(tr("Draw it once more")).on_hover_text(tr("The hand goes a little differently")).clicked() {
        k.seed = (k.seed * 31 + 17) % 9973;
    }
}

/// The most important button of a window.
pub fn main_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(tr(text)).color(Color32::WHITE).strong()).fill(ACCENT).min_size(vec2(0.0, 30.0))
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

pub fn pick<T: PartialEq + Copy>(ui: &mut Ui, id: &str, label: &str, all: &[(T, &str)], cur: &mut T) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        field(ui, label);
        egui::ComboBox::from_id_salt(id).width(150.0).height(340.0).selected_text(all.iter().find(|a| a.0 == *cur).map_or("?", |a| tr(a.1))).show_ui(ui, |ui| {
            for (v, n) in all {
                ch |= ui.selectable_value(cur, *v, tr(n)).changed();
            }
        });
    });
    ch
}

pub fn slider(ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, unit: &str) -> bool {
    ui.horizontal(|ui| {
        field(ui, label);
        let wide = (ui.available_width() - 82.0).clamp(56.0, 150.0);
        // A slider rounds the value already when drawn, and that is not a change made by a person.
        let mut x = *v;
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = wide;
            ui.visuals_mut().selection.bg_fill = ACCENT;
            let w = &mut ui.visuals_mut().widgets;
            for (s, edge) in [(&mut w.inactive, super::EDGE), (&mut w.hovered, MUTED), (&mut w.active, ACCENT)] {
                s.fg_stroke = Stroke::new(1.5, edge);
            }
            ui.add(egui::Slider::new(&mut x, range.clone()).show_value(false).trailing_fill(true).clamping(egui::SliderClamping::Edits));
        });
        let span = (range.end() - range.start()).abs();
        ui.add_sized(vec2(66.0, ui.spacing().interact_size.y), egui::DragValue::new(&mut x).range(range).clamp_existing_to_range(false).speed(span / 200.0).suffix(unit).max_decimals(2).custom_formatter(number));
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
        egui::ComboBox::from_id_salt("font").width(170.0).height(360.0).selected_text(cur.as_str()).show_ui(ui, |ui| {
            for f in crate::text::font_names() {
                // Each typeface shows itself, as long as the window has it.
                let own = egui::FontFamily::Name(f.as_str().into());
                let known = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("real-bold")).unwrap_or(false)) && crate::text::BUNDLED.iter().any(|(n, _)| *n == f);
                let label = egui::RichText::new(&f).size(16.0);
                ch |= ui.selectable_value(cur, f.clone(), if known { label.family(own) } else { label }).changed();
            }
        });
    });
    ch
}

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Eye,
    EyeOff,
    Locked,
    Unlocked,
    Up,
    Down,
    Undo,
    Redo,
}

/// A small button with a drawn sign; the window font has no such symbols.
pub fn glyph_button(ui: &mut Ui, g: Glyph, hint: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(hint);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 5, CARD);
    }
    if resp.has_focus() {
        p.rect_stroke(r, 5, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    }
    let col = if matches!(g, Glyph::EyeOff | Glyph::Locked) { ACCENT } else { INK };
    let s = Stroke::new(1.4, col);
    let c = r.center();
    let line = |v: &[(f32, f32)]| {
        p.add(egui::Shape::line(v.iter().map(|q| c + vec2(q.0, q.1)).collect(), s));
    };
    match g {
        Glyph::Eye | Glyph::EyeOff => {
            line(&[(-7.0, 0.0), (-4.0, -3.2), (0.0, -4.4), (4.0, -3.2), (7.0, 0.0), (4.0, 3.2), (0.0, 4.4), (-4.0, 3.2), (-7.0, 0.0)]);
            p.circle_filled(c, 2.0, col);
            if g == Glyph::EyeOff {
                line(&[(-6.0, 6.0), (6.0, -6.0)]);
            }
        }
        Glyph::Locked | Glyph::Unlocked => {
            p.rect_filled(egui::Rect::from_min_max(c + vec2(-5.0, -1.0), c + vec2(5.0, 6.0)), 1, col);
            let dy = if g == Glyph::Locked { -1.0 } else { -3.5 };
            line(&[(-3.0, -1.0), (-3.0, -4.0), (-1.5, -6.5), (1.5, -6.5), (3.0, -4.0), (3.0, dy)]);
        }
        Glyph::Undo | Glyph::Redo => {
            let k = if g == Glyph::Undo { 1.0 } else { -1.0 };
            let turn = |v: &[(f32, f32)]| line(&v.iter().map(|q| (q.0 * k, q.1)).collect::<Vec<_>>());
            turn(&[(-2.5, -7.0), (-6.5, -3.0), (-2.5, 1.0)]);
            turn(&[(-6.5, -3.0), (2.0, -3.0), (4.6, -1.9), (6.0, 0.8), (5.4, 3.8), (3.2, 5.6), (0.0, 6.0), (-2.5, 6.0)]);
        }
        Glyph::Up => line(&[(-4.0, 2.0), (0.0, -2.5), (4.0, 2.0)]),
        Glyph::Down => line(&[(-4.0, -2.0), (0.0, 2.5), (4.0, -2.0)]),
    }
    resp
}
