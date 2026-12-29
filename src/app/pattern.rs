//! Patterns without seams: a small page repeated in all directions while it is being drawn.
use super::widgets::{card, color, section, slider, tick, title};
use super::*;
use egui::{RichText, Ui, vec2};

impl App {
    /// A new square pattern, opened at once.
    pub(super) fn new_pattern(&mut self) {
        let home = self.panels.first().copied();
        let n = self.project.patterns.len() + 1;
        let p = Page { bleed: 0.0, margin: 0.0, panels: vec![], wrap: Some(Wrap::default()), ..Page::print(&tf("Pattern {n}", &[&n]), 40.0, 40.0) };
        let id = p.id;
        self.project.patterns.push(Pattern { page: p, asset: String::new() });
        self.edit_pattern(id);
        self.pattern_for = home;
    }

    pub(super) fn edit_pattern(&mut self, id: u64) {
        self.pattern_for = self.panels.first().copied();
        self.select_object(None);
        self.panels.clear();
        self.nodes = None;
        self.pattern = Some(id);
        if self.tab != Tab::Draw {
            self.open_tab(Tab::Draw);
        }
        self.view.fit = true;
    }

    /// The pattern shown now, if it still exists.
    pub(super) fn pattern_page(&self) -> Option<&Page> {
        let id = self.pattern?;
        self.project.patterns.iter().find(|p| p.page.id == id).map(|p| &p.page)
    }

    /// Back to the comic. Panels with this pattern get its new look.
    pub(super) fn leave_pattern(&mut self) {
        let Some(id) = self.pattern.take() else { return };
        self.select_object(None);
        self.nodes = None;
        self.view.fit = true;
        self.panels = self.pattern_for.take().filter(|k| self.page().panel(*k).is_some()).into_iter().collect();
        let used = self.project.patterns.iter().find(|p| p.page.id == id).is_some_and(|p| !p.asset.is_empty());
        if used {
            self.pattern_asset(id);
        }
    }

    /// Makes a picture of the pattern and puts it wherever the old one was.
    fn pattern_asset(&mut self, id: u64) -> Option<Asset> {
        let i = self.project.patterns.iter().position(|p| p.page.id == id)?;
        let page = self.project.patterns[i].page.clone();
        let made = pattern_png(&self.store, &page).and_then(|d| self.store.import(&page.name, d, tr("Own file"), &tf("pattern {}", &[&page.name]), ""));
        let a = match made {
            Ok(a) => a,
            Err(e) => {
                self.fail(format!("{e:#}"));
                return None;
            }
        };
        let old = std::mem::replace(&mut self.project.patterns[i].asset, a.id.clone());
        if !old.is_empty() && old != a.id {
            for o in self.project.pages.iter_mut().flat_map(|p| p.all_objects_mut()) {
                if let Kind::Image(x) = &mut o.kind
                    && x.asset == old
                {
                    x.asset = a.id.clone();
                }
            }
        }
        Some(a)
    }

    /// Fills the chosen panel with a pattern.
    pub(super) fn use_pattern(&mut self, id: u64) {
        self.leave_pattern();
        if self.page().panels.is_empty() {
            return self.fail("There is no panel on this page to fill with the pattern");
        }
        let Some(a) = self.pattern_asset(id) else { return };
        let w = self.project.patterns.iter().find(|p| p.page.id == id).map_or(40.0, |p| p.page.w);
        self.add_asset(&a, false, Some(w), None);
        self.say("The panel is filled with the pattern. Its size is on the right");
    }

    /// The list of patterns in the Draw tab.
    pub(super) fn pattern_list(&mut self, ui: &mut Ui) {
        section(ui, "Patterns without seams");
        if self.pattern.is_some() {
            ui.label(RichText::new(tr("Draw anywhere: every line repeats like tiles.")).size(12.0).color(theme::muted()));
            if ui.button(tr("Back to the comic")).clicked() {
                self.leave_pattern();
            }
            return;
        }
        ui.label(RichText::new(tr("Draw one tile, and it repeats in all directions. Then fill a panel with it.")).size(12.0).color(theme::muted()));
        if ui.button(tr("+ New pattern")).clicked() {
            return self.new_pattern();
        }
        let list: Vec<Page> = self.project.patterns.iter().map(|p| p.page.clone()).collect();
        for page in list {
            let id = page.id;
            ui.push_id(id, |ui| {
                ui.horizontal(|ui| {
                    let seen = Page { id: 0, ..page.clone() };
                    let key = format!("pattern{:x}", crate::render::hash(&serde_json::to_vec(&seen).unwrap_or_default()));
                    let t = self.pattern_thumb(ui.ctx(), &key, &page);
                    if card(ui, vec2(76.0, 76.0), t.as_ref(), "", false).on_hover_text(tr("Edit the pattern")).clicked() {
                        self.edit_pattern(id);
                    }
                    ui.vertical(|ui| {
                        ui.label(&page.name);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr("Fill the panel")).clicked() {
                                self.use_pattern(id);
                            }
                            if ui.button(tr("Edit")).clicked() {
                                self.edit_pattern(id);
                            }
                            if ui.button(tr("Delete")).on_hover_text(tr("Panels already filled with it stay as they are")).clicked() {
                                self.project.patterns.retain(|p| p.page.id != id);
                            }
                        });
                    });
                });
            });
        }
    }

    /// The right panel while a pattern is open.
    pub(super) fn pattern_props(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        title(ui, "Pattern without seams", tr("The dashed frame is one tile. What crosses its edge comes back on the other side."));
        let Some(id) = self.pattern else { return };
        let page = self.page_mut();
        ui.horizontal(|ui| {
            super::widgets::field(ui, "Name");
            ui.add(egui::TextEdit::singleline(&mut page.name).desired_width(120.0));
        });
        let was = (page.w, page.h);
        slider(ui, "tile width", &mut page.w, 10.0..=200.0, " mm");
        slider(ui, "tile height", &mut page.h, 10.0..=200.0, " mm");
        let fit = was != (page.w, page.h);
        let mut clear = page.wrap.is_some_and(|w| w.clear);
        if tick(ui, &mut clear, tr("Transparent background")).clicked() {
            page.wrap = Some(Wrap { clear });
        }
        if !clear {
            color(ui, "Background", &mut page.bg);
        }
        self.view.fit |= fit;
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Fill the panel")).clicked() {
                self.use_pattern(id);
            }
            if ui.button(tr("Back to the comic")).clicked() {
                self.leave_pattern();
            }
        });
    }
}

/// One tile as a PNG file, sharp enough for print.
fn pattern_png(store: &Store, page: &Page) -> anyhow::Result<Vec<u8>> {
    let px = (page.w.max(page.h) * 600.0 / 25.4).min(1600.0);
    let scale = (page.w * px / page.w.max(page.h)).round().max(8.0) / page.w;
    let pm = store.render(page, page.trim(), scale, true)?;
    Ok(pm.encode_png()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_has_no_seams_and_fills_a_panel() {
        let mut a = App::new(&Context::default(), None);
        a.start = false;
        a.project.pages = vec![Page { panels: vec![Panel::new(crate::model::Rect::new(5.0, 5.0, 95.0, 95.0).poly())], ..Page::print("", 100.0, 100.0) }];
        a.page = 0;
        a.panels = vec![a.page().panels[0].id];
        a.new_pattern();
        let id = a.pattern.unwrap();
        assert_eq!((a.page().id, a.page().w, a.project.pages.len()), (id, 40.0, 1));
        a.brush.taper = false;
        a.brush.width = 3.0;
        // Drawn far away in another repetition and across an edge of the tile.
        a.commit_stroke(&[[115.0, 90.0], [125.0, 90.0]], false);
        assert_eq!(a.page().objects.len(), 1);
        let p = a.page().objects[0].pos;
        assert!((0.0..40.0).contains(&p[0]) && (p[1] - 10.0).abs() < 0.01, "{p:?}");
        // Also in the middle of the tile, and with reflections.
        a.commit_stroke(&[[18.0, 18.0], [22.0, 24.0]], false);
        assert_eq!((a.page().objects.len(), a.page().panels.len()), (2, 0));
        a.page_mut().objects.pop();
        let page = a.page().clone();
        let pm = a.store.render(&page, page.trim(), 4.0, true).unwrap();
        let dark = |x: u32, y: u32| pm.pixel(x, y).unwrap().red() < 60;
        assert!(dark(1, 40) && dark(158, 40) && !dark(80, 40));
        // Neighbours show the same.
        let far = a.store.render(&page, crate::model::Rect::new(40.0, -40.0, 80.0, 0.0), 4.0, true).unwrap();
        assert_eq!(pm.data(), far.data());
        // The rubber works in every repetition.
        let m = super::super::canvas::Map { rect: egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 400.0)), center: [20.0, 20.0], zoom: 4.0 };
        a.erase(&m, [-1.0, -30.0]);
        assert_eq!(a.page().objects.len(), 2);
        // The bucket goes over the edges.
        a.brush.color = [255, 0, 0];
        a.pour_at([20.0, 30.0]);
        let page = a.page().clone();
        let pm = a.store.render(&page, page.trim(), 4.0, true).unwrap();
        assert!([(1, 1), (158, 1), (80, 158), (80, 80)].iter().all(|(x, y)| pm.pixel(*x, *y).unwrap().green() < 40));
        a.use_pattern(id);
        assert!(a.pattern.is_none());
        let img = |a: &App| a.page().all_objects().find_map(|o| if let Kind::Image(i) = &o.kind { Some((i.asset.clone(), i.tile)) } else { None }).unwrap();
        let first = img(&a);
        assert_eq!(first.1, Some(40.0));
        // A change of the pattern shows in the panel.
        a.edit_pattern(id);
        a.brush.color = [0, 0, 0];
        a.commit_stroke(&[[5.0, 30.0], [30.0, 35.0]], false);
        a.leave_pattern();
        assert!(img(&a).0 != first.0 && a.project.used_assets().contains(&img(&a).0));
        assert_eq!(a.project.pages.len(), 1);
    }
}
