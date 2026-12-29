//! A bar with page thumbnails: an overview and reordering with the mouse.
use super::*;
use egui::{Align2, FontId, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub struct Strip {
    pub open: bool,
    worker: Worker,
    /// Thumbnails with the page state they were made from.
    done: HashMap<u64, (Page, TextureHandle)>,
    busy: Option<Page>,
    /// The page the bar has already scrolled to.
    at: u64,
}

/// The page being moved, by its number.
struct Carried(usize);

impl Strip {
    pub fn new(worker: Worker) -> Self {
        Strip {
            open: true,
            worker,
            done: HashMap::new(),
            busy: None,
            at: 0,
        }
    }
}

const H: f32 = 58.0;
const WIDE: f32 = 150.0;

/// A Webtoon strip is very long, so only its beginning is shown.
fn shown(p: &Page) -> Rect {
    let t = p.trim();
    Rect {
        y1: t.y1.min(t.y0 + p.w * 1.6),
        ..t
    }
}

impl App {
    pub fn page_strip(&mut self, ui: &mut Ui) {
        // With one page the bar would only take up room.
        if !self.strip.open || self.roomy || self.project.pages.len() < 2 {
            return;
        }
        self.refresh_strip(ui);
        let mut to = None;
        let mut moved = None;
        let mut new = false;
        egui::Panel::bottom("page_strip")
            .exact_size(H + 34.0)
            .show(ui, |ui| {
                egui::ScrollArea::horizontal()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(4.0);
                            let rtl = self.project.rtl;
                            for (i, joined) in spreads(&self.project.pages, rtl) {
                                let p = &self.project.pages[i];
                                ui.add_space(if joined { 1.0 } else { 12.0 });
                                let s = shown(p);
                                let k = (H / s.h()).min(WIDE / s.w());
                                let (r, resp) = ui.allocate_exact_size(
                                    vec2((s.w() * k).max(44.0), H + 20.0),
                                    Sense::click_and_drag(),
                                );
                                let sheet = egui::Rect::from_center_size(
                                    pos2(r.center().x, r.min.y + 4.0 + H / 2.0),
                                    vec2(s.w() * k, s.h() * k),
                                );
                                let paint = ui.painter();
                                match self.strip.done.get(&p.id) {
                                    Some((_, t)) => {
                                        egui::Image::new((t.id(), sheet.size())).paint_at(ui, sheet)
                                    }
                                    None => {
                                        paint.rect_filled(sheet, 0, Color32::WHITE);
                                    }
                                }
                                let on = i == self.page;
                                paint.rect_stroke(
                                    sheet,
                                    1,
                                    if on {
                                        Stroke::new(2.5, theme::accent())
                                    } else {
                                        Stroke::new(1.0, Color32::from_rgb(190, 186, 196))
                                    },
                                    StrokeKind::Outside,
                                );
                                paint.text(
                                    pos2(r.center().x, r.max.y - 5.0),
                                    Align2::CENTER_CENTER,
                                    label(&self.project.pages, i),
                                    FontId::proportional(12.0),
                                    if on { theme::accent() } else { theme::muted() },
                                );
                                resp.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::Role::Button,
                                        true,
                                        on,
                                        &p.name,
                                    )
                                });
                                if on && self.strip.at != p.id {
                                    self.strip.at = p.id;
                                    resp.scroll_to_me(None);
                                }
                                if resp.clicked() {
                                    to = Some(i);
                                }
                                // A line shows where the page will land when dropped.
                                if let (Some(c), Some(m)) = (
                                    resp.dnd_hover_payload::<Carried>(),
                                    ui.input(|i| i.pointer.hover_pos()),
                                ) {
                                    let after = m.x > r.center().x;
                                    let x = if after { r.max.x + 5.0 } else { r.min.x - 5.0 };
                                    if c.0 != i {
                                        paint.vline(
                                            x,
                                            sheet.y_range(),
                                            Stroke::new(3.0, theme::accent()),
                                        );
                                    }
                                    if let Some(c) = resp.dnd_release_payload::<Carried>() {
                                        moved = Some((c.0, i + (after != rtl) as usize));
                                    }
                                }
                                let resp = resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tf("{}. Drag to change the order", &[&p.name]));
                                resp.dnd_set_drag_payload(Carried(i));
                            }
                            ui.add_space(12.0);
                            let (r, add) =
                                ui.allocate_exact_size(vec2(44.0, H + 20.0), Sense::click());
                            let sheet = egui::Rect::from_center_size(
                                pos2(r.center().x, r.min.y + 4.0 + H / 2.0),
                                vec2(40.0, H - 4.0),
                            );
                            let col = if add.hovered() || add.has_focus() {
                                theme::accent()
                            } else {
                                theme::muted()
                            };
                            ui.painter().rect_stroke(
                                sheet,
                                4,
                                Stroke::new(1.2, col),
                                StrokeKind::Inside,
                            );
                            for d in [vec2(7.0, 0.0), vec2(0.0, 7.0)] {
                                ui.painter().line_segment(
                                    [sheet.center() - d, sheet.center() + d],
                                    Stroke::new(1.8, col),
                                );
                            }
                            add.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Add page"))
                            });
                            new = add.on_hover_text(tr("Add page")).clicked();
                            // The free place after the last thumbnail means the end of the comic, and in manga the beginning.
                            let (r, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width().max(40.0), H + 20.0),
                                Sense::hover(),
                            );
                            if resp.dnd_hover_payload::<Carried>().is_some() {
                                ui.painter().vline(
                                    r.min.x + 5.0,
                                    r.y_range().shrink(6.0),
                                    Stroke::new(3.0, theme::accent()),
                                );
                            }
                            if let Some(c) = resp.dnd_release_payload::<Carried>() {
                                moved = Some((c.0, if rtl { 0 } else { self.project.pages.len() }));
                            }
                        });
                    });
            });
        if new {
            self.add_page();
        }
        if let Some(i) = to.filter(|&i| i != self.page) {
            self.go_to(i);
        }
        if let Some((from, gap)) = moved {
            self.move_page(from, gap);
        }
    }

    /// Moves a page to the slot `gap` (0 means the beginning).
    pub fn move_page(&mut self, from: usize, gap: usize) {
        self.leave_pattern();
        let here = self.page().id;
        move_item(&mut self.project.pages, from, gap);
        self.page = self
            .project
            .pages
            .iter()
            .position(|p| p.id == here)
            .unwrap_or(0);
    }

    /// Refreshes one outdated thumbnail at a time, except while dragging.
    fn refresh_strip(&mut self, ui: &Ui) {
        if let Some(f) = self.strip.worker.take()
            && let Some(p) = self.strip.busy.take()
        {
            let img = egui::ColorImage::from_rgba_premultiplied(
                [f.pixmap.width() as usize, f.pixmap.height() as usize],
                f.pixmap.data(),
            );
            let t = ui
                .ctx()
                .load_texture(format!("page{}", p.id), img, Default::default());
            self.strip.done.insert(p.id, (p, t));
        }
        if self.strip.busy.is_some() || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        let pages = &self.project.pages;
        self.strip
            .done
            .retain(|id, _| pages.iter().any(|p| p.id == *id));
        if let Some(p) = pages
            .iter()
            .find(|p| self.strip.done.get(&p.id).is_none_or(|d| d.0 != **p))
        {
            let s = shown(p);
            let scale = 2.0 * (H / s.h()).min(WIDE / s.w());
            self.strip.worker.request(Request {
                page: p.clone(),
                rect: s,
                scale,
                serial: 0,
            });
            self.strip.busy = Some(p.clone());
        }
    }
}

/// The number below a thumbnail; a spread has two, such as "2–3".
fn label(pages: &[Page], i: usize) -> String {
    let n = crate::spread::before(pages, i);
    match crate::spread::leaves(&pages[i]) {
        2 => format!("{}–{}", n + 1, n + 2),
        1 => (n + 1).to_string(),
        _ => tr("strip").into(),
    }
}

/// The order of thumbnails from the left and whether a page touches the previous one on the bar.
/// The first printed page stands alone, then come pairs that lie side by side in the booklet.
fn spreads(pages: &[Page], rtl: bool) -> Vec<(usize, bool)> {
    // A spread takes two pages, so odd and even are counted in booklet pages.
    let pair = |a: usize| {
        crate::spread::before(pages, a) % 2 == 1
            && pages
                .get(a + 1)
                .is_some_and(|q| crate::spread::can_join(&pages[a], q))
    };
    if rtl {
        (0..pages.len()).rev().map(|i| (i, pair(i))).collect()
    } else {
        (0..pages.len())
            .map(|i| (i, i > 0 && pair(i - 1)))
            .collect()
    }
}

fn move_item<T>(v: &mut Vec<T>, from: usize, gap: usize) {
    if from < v.len() {
        let x = v.remove(from);
        let to = if gap > from { gap - 1 } else { gap };
        v.insert(to.min(v.len()), x);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn facing_pages_touch_and_manga_runs_from_the_right() {
        let p = vec![crate::model::Page::print("", 100.0, 150.0); 4];
        assert_eq!(
            super::spreads(&p, false),
            [(0, false), (1, false), (2, true), (3, false)]
        );
        // From the left: 4, 3 and 2 together, 1; page 2 touches the 3 standing before it.
        assert_eq!(
            super::spreads(&p, true),
            [(3, false), (2, false), (1, true), (0, false)]
        );
    }

    #[test]
    fn page_lands_in_the_chosen_gap() {
        for (from, gap, want) in [
            (0, 3, "bcad"),
            (3, 0, "dabc"),
            (1, 1, "abcd"),
            (1, 2, "abcd"),
            (0, 4, "bcda"),
        ] {
            let mut v: Vec<char> = "abcd".chars().collect();
            super::move_item(&mut v, from, gap);
            assert_eq!(v.iter().collect::<String>(), want, "{from}->{gap}");
        }
    }
}
