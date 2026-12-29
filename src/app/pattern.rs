//! Patterns without seams: a small page repeated in all directions while it is being drawn.
use super::widgets::{card, color, section, slider, tick, title};
use super::*;
use egui::{RichText, Ui, vec2};

impl App {
    /// A new square pattern, opened at once.
    pub(super) fn new_pattern(&mut self) {
        self.leave_pattern();
        let home = self.panels.first().copied();
        let n = self.project.patterns.len() + 1;
        let p = Page {
            bleed: 0.0,
            margin: 0.0,
            panels: vec![],
            wrap: Some(Wrap::default()),
            ..Page::print(&tf("Pattern {n}", &[&n]), 40.0, 40.0)
        };
        let id = p.id;
        self.project.patterns.push(Pattern {
            page: p,
            asset: String::new(),
        });
        self.edit_pattern(id);
        self.pattern_for = home;
    }

    pub(super) fn edit_pattern(&mut self, id: u64) {
        self.leave_pattern();
        self.pattern_for = self.panels.first().copied();
        self.select_object(None);
        self.panels.clear();
        self.nodes = None;
        self.pattern = Some(id);
        // Symmetry works around the middle of the tile, and in the comic it returns to its place.
        self.axis_before = Some((self.brush.axis, self.brush.turn));
        (self.brush.axis, self.brush.turn) = (self.axis_home(), 0.0);
        if self.tab != Tab::Draw {
            self.open_tab(Tab::Draw);
        }
        self.view.fit = true;
    }

    /// The pattern shown now, if it still exists.
    pub(super) fn pattern_page(&self) -> Option<&Page> {
        let id = self.pattern?;
        self.project
            .patterns
            .iter()
            .find(|p| p.page.id == id)
            .map(|p| &p.page)
    }

    /// Back to the comic. Panels with this pattern get its new look.
    pub(super) fn leave_pattern(&mut self) {
        self.refresh_pattern();
        self.shut_pattern();
    }

    /// Closes the view of the pattern and changes nothing in the project.
    pub(super) fn shut_pattern(&mut self) {
        if self.pattern.take().is_none() {
            return;
        }
        if let Some(a) = self.axis_before.take() {
            (self.brush.axis, self.brush.turn) = a;
        }
        self.select_object(None);
        self.nodes = None;
        self.view.fit = true;
        self.panels = self
            .pattern_for
            .take()
            .filter(|k| self.page().panel(*k).is_some())
            .into_iter()
            .collect();
    }

    /// The open pattern shows its present look in the panels, also before it is closed.
    pub(super) fn refresh_pattern(&mut self) {
        if let Some(id) = self.pattern {
            self.redraw_patterns(&[id]);
        }
    }

    /// New pictures of patterns used in panels. The picture follows from the drawing, so it is not
    /// a step of its own for undoing.
    pub(super) fn redraw_patterns(&mut self, ids: &[u64]) {
        let used: Vec<u64> = self
            .project
            .patterns
            .iter()
            .filter(|p| !p.asset.is_empty() && ids.contains(&p.page.id))
            .map(|p| p.page.id)
            .collect();
        if used.is_empty() {
            return;
        }
        if self.project != self.committed {
            self.commit();
        }
        used.into_iter().for_each(|id| {
            self.pattern_asset(id);
        });
        if self.project != self.committed {
            self.committed = self.project.clone();
            (self.dirty, self.autosave_due) = (true, true);
        }
    }

    /// Makes a picture of the pattern and puts it wherever the old one was.
    fn pattern_asset(&mut self, id: u64) -> Option<Asset> {
        let i = self.project.patterns.iter().position(|p| p.page.id == id)?;
        let page = self.project.patterns[i].page.clone();
        let made = pattern_png(&self.store, &page).and_then(|d| {
            self.store.import(
                &page.name,
                d,
                tr("Own file"),
                &tf("pattern {}", &[&page.name]),
                "",
            )
        });
        let a = match made {
            Ok(a) => a,
            Err(e) => {
                self.fail(format!("{e:#}"));
                return None;
            }
        };
        let old = std::mem::replace(&mut self.project.patterns[i].asset, a.id.clone());
        if !old.is_empty() && old != a.id {
            // Layers of removed panels wait in `spare`. A picture of a pattern inside a pattern stays as
            // it was: two patterns holding each other would never stop changing.
            let all = self.project.pages.iter_mut().flat_map(|p| {
                let Page {
                    objects,
                    panels,
                    spare,
                    ..
                } = p;
                objects.iter_mut().chain(
                    panels
                        .iter_mut()
                        .flat_map(|k| &mut k.layers)
                        .chain(spare.iter_mut().flatten())
                        .flat_map(|l| &mut l.objects),
                )
            });
            for o in all {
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
        if self.page().panels.len() > 1 && self.panels.is_empty() && self.object.is_none() {
            return self.fail("Click the panel first, then fill it with the pattern");
        }
        let Some(a) = self.pattern_asset(id) else {
            return;
        };
        let w = self
            .project
            .patterns
            .iter()
            .find(|p| p.page.id == id)
            .map_or(40.0, |p| p.page.w);
        self.add_asset(&a, false, Some(w), None);
        self.say("The panel is filled with the pattern. Its size is on the right");
    }

    /// The list of patterns in the Draw tab.
    pub(super) fn pattern_list(&mut self, ui: &mut Ui) {
        section(ui, "Patterns without seams");
        if self.pattern.is_some() {
            ui.label(
                RichText::new(tr("Draw anywhere: every line repeats like tiles."))
                    .size(12.0)
                    .color(theme::muted()),
            );
            if ui.button(tr("Back to the comic")).clicked() {
                self.leave_pattern();
            }
            return;
        }
        ui.label(
            RichText::new(tr(
                "Draw one tile, and it repeats in all directions. Then fill a panel with it.",
            ))
            .size(12.0)
            .color(theme::muted()),
        );
        if ui.button(tr("+ New pattern")).clicked() {
            return self.new_pattern();
        }
        let list: Vec<(u64, String)> = self
            .project
            .patterns
            .iter()
            .map(|p| (p.page.id, p.page.name.clone()))
            .collect();
        self.pattern_pictures
            .retain(|id, _| list.iter().any(|p| p.0 == *id));
        for (id, name) in list {
            ui.push_id(id, |ui| {
                ui.horizontal(|ui| {
                    let t = self.pattern_thumb(ui.ctx(), id);
                    if card(ui, vec2(76.0, 76.0), t.as_ref(), "", false)
                        .on_hover_text(tr("Edit the pattern"))
                        .clicked()
                    {
                        self.edit_pattern(id);
                    }
                    ui.vertical(|ui| {
                        ui.label(&name);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr("Fill the panel")).clicked() {
                                self.use_pattern(id);
                            }
                            if ui.button(tr("Edit")).clicked() {
                                self.edit_pattern(id);
                            }
                            if ui
                                .button(tr("Delete"))
                                .on_hover_text(tr("Panels already filled with it stay as they are"))
                                .clicked()
                            {
                                self.project.patterns.retain(|p| p.page.id != id);
                                self.deleted(tf("Deleted the pattern {}", &[&name]));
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
        title(
            ui,
            "Pattern without seams",
            tr("The dashed frame is one tile. What crosses its edge comes back on the other side."),
        );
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
        a.project.pages = vec![Page {
            panels: vec![Panel::new(
                crate::model::Rect::new(5.0, 5.0, 95.0, 95.0).poly(),
            )],
            ..Page::print("", 100.0, 100.0)
        }];
        a.page = 0;
        a.panels = vec![a.page().panels[0].id];
        a.new_pattern();
        let id = a.pattern.unwrap();
        assert_eq!(
            (a.page().id, a.page().w, a.project.pages.len()),
            (id, 40.0, 1)
        );
        a.brush.taper = false;
        a.brush.width = 3.0;
        // Drawn far away in another repetition and across an edge of the tile.
        a.commit_stroke(&[[115.0, 90.0], [125.0, 90.0]], false);
        assert_eq!(a.page().objects.len(), 1);
        let p = a.page().objects[0].pos;
        assert!(
            (0.0..40.0).contains(&p[0]) && (p[1] - 10.0).abs() < 0.01,
            "{p:?}"
        );
        // Also in the middle of the tile, and with reflections.
        a.commit_stroke(&[[18.0, 18.0], [22.0, 24.0]], false);
        assert_eq!((a.page().objects.len(), a.page().panels.len()), (2, 0));
        a.page_mut().objects.pop();
        let page = a.page().clone();
        let pm = a.store.render(&page, page.trim(), 4.0, true).unwrap();
        let dark = |x: u32, y: u32| pm.pixel(x, y).unwrap().red() < 60;
        assert!(dark(1, 40) && dark(158, 40) && !dark(80, 40));
        // Neighbours show the same.
        let far = a
            .store
            .render(
                &page,
                crate::model::Rect::new(40.0, -40.0, 80.0, 0.0),
                4.0,
                true,
            )
            .unwrap();
        assert_eq!(pm.data(), far.data());
        // The rubber works in every repetition.
        let m = super::super::canvas::Map {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 400.0)),
            center: [20.0, 20.0],
            zoom: 4.0,
        };
        a.erase(&m, [-1.0, -30.0]);
        assert_eq!(a.page().objects.len(), 2);
        // The bucket goes over the edges.
        a.brush.color = [255, 0, 0];
        a.pour_at([20.0, 30.0]);
        let page = a.page().clone();
        let pm = a.store.render(&page, page.trim(), 4.0, true).unwrap();
        assert!(
            [(1, 1), (158, 1), (80, 158), (80, 80)]
                .iter()
                .all(|(x, y)| pm.pixel(*x, *y).unwrap().green() < 40)
        );
        a.use_pattern(id);
        assert!(a.pattern.is_none());
        let img = |a: &App| {
            a.page()
                .all_objects()
                .find_map(|o| {
                    if let Kind::Image(i) = &o.kind {
                        Some((i.asset.clone(), i.tile))
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        let first = img(&a);
        assert_eq!(first.1, Some(40.0));
        a.commit();
        // A change of the pattern shows in the panel.
        a.brush.axis = [70.0, 90.0];
        a.edit_pattern(id);
        assert_eq!(a.brush.axis, [20.0, 20.0]);
        a.brush.color = [0, 0, 0];
        a.commit_stroke(&[[5.0, 30.0], [30.0, 35.0]], false);
        a.commit();
        a.leave_pattern();
        assert_eq!(a.brush.axis, [70.0, 90.0]);
        assert!(img(&a).0 != first.0 && a.project.used_assets().contains(&img(&a).0));
        assert_eq!(a.project.pages.len(), 1);
        // Undoing the drawing brings back the old picture as well, in one step, and it can be redone.
        let (second, steps) = (img(&a), a.undo.len());
        a.step_history(true);
        assert!(img(&a).0 == first.0 && a.undo.len() == steps - 1 && a.redo.len() == 1);
        a.step_history(false);
        assert!(img(&a).0 == second.0 && a.redo.is_empty());
    }

    /// Two pages; the second has a panel with a pattern, which is open and changed.
    fn open_and_changed() -> (App, u64, String) {
        let mut a = App::new(&Context::default(), None);
        a.start = false;
        let page = || Page {
            panels: vec![Panel::new(
                crate::model::Rect::new(5.0, 5.0, 95.0, 95.0).poly(),
            )],
            ..Page::print("", 100.0, 100.0)
        };
        a.project.pages = vec![page(), page()];
        a.go_to(1);
        a.panels = vec![a.page().panels[0].id];
        a.new_pattern();
        let id = a.pattern.unwrap();
        a.brush.color = [200, 0, 0];
        a.commit_stroke(&[[5.0, 5.0], [30.0, 30.0]], false);
        a.use_pattern(id);
        a.commit();
        let old = a.project.patterns[0].asset.clone();
        a.go_to(0);
        a.edit_pattern(id);
        a.commit_stroke(&[[5.0, 30.0], [30.0, 5.0]], false);
        a.commit();
        (a, id, old)
    }

    fn filled(a: &App) -> String {
        a.project
            .pages
            .iter()
            .flat_map(|p| p.all_objects())
            .find_map(|o| {
                if let Kind::Image(i) = &o.kind {
                    Some(i.asset.clone())
                } else {
                    None
                }
            })
            .unwrap()
    }

    #[test]
    fn commands_for_pages_leave_the_open_pattern() {
        for f in [
            App::add_page,
            App::add_spread,
            App::duplicate_page,
            |a: &mut App| a.move_page(0, 2),
        ] as [fn(&mut App); 4]
        {
            let (mut a, _, old) = open_and_changed();
            f(&mut a);
            assert!(a.pattern.is_none() && filled(&a) != old);
            assert!(
                a.project
                    .pages
                    .iter()
                    .all(|p| p.wrap.is_none() && p.w >= 100.0)
            );
        }
    }

    #[test]
    fn a_file_saved_with_an_open_pattern_has_its_new_look_and_its_font() {
        let (mut a, id, old) = open_and_changed();
        let mut t = TextObj::plain("wave");
        t.text.font = "My own font".into();
        a.page_mut().insert(
            None,
            L_TEXT,
            Object::new("", [20.0, 20.0], [20.0, 8.0], Kind::Text(t)),
        );
        assert!(crate::storage::used_fonts(a.project.every_page()).contains("My own font"));
        let path =
            std::env::temp_dir().join(format!("kadrino-pattern-{}.comic", std::process::id()));
        a.path = Some(path.clone());
        assert!(a.save(false));
        let p = crate::storage::load(&path, &Store::default()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(p.patterns[0].asset != old && filled(&a) == p.patterns[0].asset);
        // The pattern stays open, and saving is not a step to undo.
        assert_eq!((a.pattern, a.dirty), (Some(id), false));
    }

    #[test]
    fn undoing_with_an_open_pattern_gets_to_the_beginning() {
        let (mut a, _, old) = open_and_changed();
        a.leave_pattern();
        let new = filled(&a);
        a.edit_pattern(a.project.patterns[0].page.id);
        let n = a.undo.len();
        for i in 1..=n {
            a.step_history(true);
            assert_eq!((a.undo.len(), a.redo.len()), (n - i, i));
        }
        a.step_history(false);
        while !a.redo.is_empty() {
            a.step_history(false);
        }
        a.leave_pattern();
        assert!(filled(&a) == new && new != old);
    }

    #[test]
    fn a_change_of_a_pattern_inside_the_window_reaches_its_objects() {
        let (mut a, ..) = open_and_changed();
        let before = a.project.pages.clone();
        a.page_mut().insert(
            None,
            L_TEXT,
            Object::new(
                "",
                [20.0, 20.0],
                [20.0, 12.0],
                Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "A")),
            ),
        );
        let like = BubbleObj {
            stroke_w: 2.0,
            ..BubbleObj::new(BubbleShape::Oval, "B")
        };
        assert_eq!(a.restyle_bubbles(&like, false), 1);
        assert!(a.project.pages == before);
    }
}
