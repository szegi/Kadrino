//! The left tool rail and the panel with ready elements.
use super::widgets::{
    Glyph, ListRow, card, chips, color, glyph_button, icon, pick, section, slider, switch, title,
};
use super::*;
use egui::{Align2, FontId, RichText, Sense, Stroke, Ui, pos2, vec2};

const SHAPE_HINT: &str = "Click to add to the selected panel, or drag onto the page.";

/// The number of the category of three-dimensional figures, beside those of `assets::CATS`.
pub(super) const SOLIDS: usize = usize::MAX;

impl App {
    pub fn rail(&mut self, ui: &mut Ui) {
        egui::Panel::left("rail")
            .exact_size(78.0)
            .resizable(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(4.0);
                        let gap = (ui.available_height() - 58.0 * 9.0 - 20.0).max(0.0);
                        for t in Tab::TOP.into_iter().chain(Tab::BOTTOM) {
                            let name = tr(Tab::ALL.iter().find(|x| x.0 == t).map_or("", |x| x.1));
                            if t == Tab::BOTTOM[0] {
                                ui.add_space(gap);
                                ui.separator();
                            }
                            let (r, resp) =
                                ui.allocate_exact_size(vec2(62.0, 56.0), Sense::click());
                            let on = self.tab.button() == t;
                            let resp = resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(tf("Key {}", &[&t.key().name()]));
                            if on || resp.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    8,
                                    if on {
                                        theme::accent_soft()
                                    } else {
                                        theme::card()
                                    },
                                );
                            }
                            if on {
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(
                                        pos2(r.min.x - 7.0, r.min.y + 12.0),
                                        vec2(3.0, r.height() - 24.0),
                                    ),
                                    2,
                                    theme::accent(),
                                );
                            }
                            let col = if on {
                                theme::accent_text()
                            } else {
                                theme::ink()
                            };
                            icon(ui.painter(), pos2(r.center().x, r.min.y + 21.0), t, col);
                            ui.painter().text(
                                pos2(r.center().x, r.max.y - 10.0),
                                Align2::CENTER_CENTER,
                                name,
                                FontId::proportional(12.0),
                                col,
                            );
                            resp.widget_info(|| {
                                egui::WidgetInfo::selected(egui::Role::Button, true, on, name)
                            });
                            if resp.has_focus() {
                                ui.painter().rect_stroke(
                                    r.shrink(1.0),
                                    8,
                                    Stroke::new(2.0, theme::focus()),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if resp.clicked() {
                                // The second click on the same tab folds the panel.
                                if on && !self.roomy && !self.folded {
                                    self.folded = true;
                                    self.view.fit |= self.view.fitted;
                                } else if !on || self.roomy || self.folded {
                                    self.open_tab(if on { self.tab } else { t });
                                }
                            }
                        }
                    });
            });
    }

    pub fn side_panel(&mut self, ui: &mut Ui) {
        let mut open = !self.roomy && !self.folded;
        let was = open;
        egui::Panel::left("side")
            .default_size(300.0)
            .size_range(
                250.0..=if ui.available_width() < 1050.0 {
                    260.0
                } else {
                    460.0
                },
            )
            .resizable(true)
            .show_collapsible(ui, &mut open, |ui| {
                let _room = ui.available_width();
                let _out = egui::ScrollArea::vertical()
                    .id_salt(self.tab as u8)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.tab {
                        Tab::Panels => self.panels_tab(ui),
                        Tab::Bubbles => self.bubbles_tab(ui),
                        Tab::Text => self.text_tab(ui),
                        Tab::People => self.people_tab(ui),
                        Tab::Elements => self.elements_tab(ui),
                        Tab::Tones => self.tones_tab(ui),
                        Tab::Online => self.online_tab(ui),
                        Tab::Draw => self.draw_tab(ui),
                        Tab::Script => self.script_tab(ui),
                        Tab::Layers => self.layers_tab(ui),
                    });
                #[cfg(test)]
                super::monkey::measured("side", self.tab as u8, _out.content_size.x, _room);
            });
        // The edge of the panel was dragged or clicked twice.
        if open != was {
            (self.folded, self.roomy) = (!open, false);
        }
    }

    /// A grid of cards with a column count fitted to the width.
    pub fn cards(
        &mut self,
        ui: &mut Ui,
        min_w: f32,
        h: f32,
        n: usize,
        mut f: impl FnMut(&mut Self, &mut Ui, usize, egui::Vec2),
    ) {
        let gap = 8.0;
        let w = ui.available_width() - 4.0;
        let cols = ((w + gap) / (min_w + gap)).floor().max(1.0);
        let size = vec2((w - gap * (cols - 1.0)) / cols, h);
        // Own id for each tab, because the grid remembers column widths and kept widening the panel.
        egui::Grid::new(ui.next_auto_id().with((self.tab as u8, cols as u32)))
            .spacing(vec2(gap, gap))
            .min_col_width(size.x)
            .show(ui, |ui| {
                for i in 0..n {
                    f(self, ui, i, size);
                    if (i + 1) % cols as usize == 0 {
                        ui.end_row();
                    }
                }
            });
    }

    fn search_field(&mut self, ui: &mut Ui, hint: &str) {
        let e = ui
            .add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(hint)
                    .desired_width(if ui.layout().is_horizontal() {
                        ui.available_width() - 2.0
                    } else {
                        f32::INFINITY
                    }),
            )
            .on_hover_text("Ctrl+F");
        if std::mem::take(&mut self.find) {
            e.request_focus();
            super::canvas::select_all(ui.ctx(), e.id, &self.search);
        }
    }

    /// Shown only after "Replace…", so that the cards never jump when something gets selected.
    fn swap_row(&mut self, ui: &mut Ui, on: bool) {
        self.swap &= on;
        if self.swap {
            super::widgets::switch_with(
                ui,
                &[(false, "Add new"), (true, "Replace selected")],
                &[
                    "",
                    tr("Alt + click on a card also replaces what is selected"),
                ],
                &mut self.swap,
            );
        }
    }

    fn offer(&mut self, r: &egui::Response, d: Drop) {
        if r.double_clicked()
            && self
                .object
                .and_then(|id| self.page().object(id))
                .is_some_and(|o| matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
        {
            self.write_here();
        }
        // A double click by habit adds one thing, not two.
        if r.clicked() && !r.double_clicked() && !r.triple_clicked() {
            if (self.swap || r.ctx.input(|i| i.modifiers.alt)) && self.replace_with(&d) {
                return;
            }
            self.accept_drop(d.clone(), None);
        }
        r.dnd_set_drag_payload(d);
    }

    // ---------------------------------------------------------------- panels

    fn panels_tab(&mut self, ui: &mut Ui) {
        let hint = match self.tool {
            PanelTool::Edit => tr("Click a panel to change it, or drag its edge to resize it."),
            PanelTool::Points => tr(
                "Drag an edge to bend it. The plus splits it in half. Double-click a point to smooth a corner, right-click to remove it. The blue dots fine-tune the arc.",
            ),
            PanelTool::Knife => tr(
                "Drag a line across a panel. A nearly level or upright cut straightens itself. Alt turns this off.",
            ),
            PanelTool::Stamp if self.stamp_picture => tr(
                "Choose a stamp and click a place on the page, or drag the card there. Drag the picture to move it.",
            ),
            PanelTool::Stamp => tr(
                "Choose a stamp and click the edge of a panel. Drag along the edge for a whole row.",
            ),
            PanelTool::Add => tr("Choose a shape and draw the place for the panel on the page."),
        };
        title(ui, "Panels", hint);
        if self.tool == PanelTool::Points {
            self.points_box(ui);
        }
        if self.tool == PanelTool::Knife {
            switch(ui, &geom::Cut::ALL, &mut self.cut);
        }
        if self.tool == PanelTool::Add
            && let Some(s) = self.shape_cards(ui, self.new_shape, 99)
        {
            self.new_shape = s;
        }
        if self.tool == PanelTool::Stamp {
            self.stamp_box(ui);
        }
        // The layouts change the whole page, so they do not stand under the shapes.
        if matches!(self.tool, PanelTool::Add | PanelTool::Stamp) {
            return;
        }

        if self.page().kind == PageKind::Webtoon {
            self.new_panel_buttons(ui);
        }
        let page = Page {
            kind: PageKind::Print,
            ..self.page().clone()
        };
        // The preview always has the page's proportions, A4 for a Webtoon strip.
        let shape = if page.h > page.w * 3.0 {
            Page::print("", 210.0, 297.0)
        } else {
            Page {
                panels: vec![],
                objects: vec![],
                ..page
            }
        };
        self.search_field(ui, tr("Search layouts, e.g. fight, talk"));
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 12.0) / 2.0).clamp(90.0, 190.0);
            let now = tr(self.mood.unwrap_or("Mood"));
            // A long name is cut to its half of the row.
            let half = vec2(w, ui.spacing().interact_size.y);
            ui.allocate_ui(half, |ui| {
                theme::combo("mood")
                    .width(w)
                    .height(420.0)
                    .truncate()
                    .selected_text(now)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.mood, None, tr("Any mood"));
                        for m in layouts::MOODS {
                            ui.selectable_value(&mut self.mood, Some(m), tr(m));
                        }
                    })
            });
            let name = |n: usize| match n {
                7 => "7+".into(),
                n => n.to_string(),
            };
            ui.allocate_ui(half, |ui| {
                theme::combo("how-many")
                    .width(w)
                    .height(420.0)
                    .truncate()
                    .selected_text(if self.how_many == 0 {
                        tr("Panel count").into()
                    } else {
                        tf("Panels: {}", &[&name(self.how_many)])
                    })
                    .show_ui(ui, |ui| {
                        for n in 0..=7 {
                            ui.selectable_value(
                                &mut self.how_many,
                                n,
                                if n == 0 {
                                    tr("Any number").into()
                                } else {
                                    name(n)
                                },
                            );
                        }
                    })
            });
        });
        let fits = |i: usize| self.how_many == 0 || layouts::counts()[i].min(7) == self.how_many;
        let mut list: Vec<usize> = (0..layouts::TEMPLATES.len())
            .filter(|&i| fits(i) && layouts::TEMPLATES[i].matches(self.mood, &self.search))
            .collect();
        if self.mood.is_none() && self.search.is_empty() {
            // A few plain grids come first, they are the easiest to start from.
            let easy: Vec<usize> = list
                .iter()
                .copied()
                .filter(|&i| layouts::TEMPLATES[i].plain())
                .take(6)
                .collect();
            list.sort_by_key(|i| !easy.contains(i));
        }
        if list.is_empty() {
            ui.label(tr(
                "No such layout. Change the number of panels or the mood.",
            ));
        }
        self.cards(ui, 84.0, 122.0, list.len() + 1, |s, ui, n, size| {
            let Some(&i) = list.get(n) else {
                // The last card makes panels from the letters of a word.
                let area = Page {
                    margin: 14.0,
                    ..Page::print("", shape.w, shape.h)
                };
                let [v, _] = crate::letters::panels("ABC", area.safe(), [3.0, 3.0]);
                if layout_card(ui, size, &shape, &v, "Panels from letters")
                    .on_hover_text(tr("Type a word and every letter becomes a panel."))
                    .clicked()
                {
                    s.letters = !s.letters;
                    s.word_find = s.letters;
                }
                return;
            };
            let t = &layouts::TEMPLATES[i];
            let resp = layout_card(ui, size, &shape, &t.panels(&shape), t.name);
            let resp = resp.on_hover_text(tf(
                "{}\n{}\nPanels: {}",
                &[&tr(t.name), &tr(t.hint), &(layouts::counts()[i])],
            ));
            s.offer(&resp, Drop::Layout(i));
        });

        if self.letters {
            ui.label(
                RichText::new(tr("Type a word and every letter becomes a panel."))
                    .size(12.0)
                    .color(theme::muted()),
            );
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.word)
                        .hint_text(tr("e.g. BOOM"))
                        .char_limit(crate::letters::MAX + 3)
                        .desired_width(150.0),
                );
                if std::mem::take(&mut self.word_find) {
                    r.request_focus();
                    r.scroll_to_me(None);
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(tr("Arrange")).clicked() || enter {
                    let p = self.page();
                    let [v, mut small] =
                        crate::letters::panels(&self.word, p.safe(), [p.gutter_x, p.gutter_y]);
                    if v.is_empty() {
                        self.say("Type a word first");
                    } else {
                        self.use_layout(v);
                        self.page_mut().panels.append(&mut small);
                    }
                }
            });
        }

        section(ui, "Gaps between panels");
        let (mut gx, mut gy) = (self.page().gutter_x, self.page().gutter_y);
        let a = slider(ui, "sideways", &mut gx, 0.0..=20.0, " mm");
        let b = slider(ui, "up and down", &mut gy, 0.0..=60.0, " mm");
        if a || b {
            geom::set_gutters(self.page_mut(), gx, gy);
        }

        section(ui, "My layouts");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.layout_name)
                    .hint_text(tr("Layout name"))
                    .desired_width(128.0),
            );
            let ready = !self.layout_name.trim().is_empty() && !self.page().panels.is_empty();
            if ui
                .add_enabled(ready, egui::Button::new(tr("Save the page layout")))
                .clicked()
            {
                let l = crate::library::MyLayout::from_page(self.layout_name.trim(), self.page());
                match self.library.add_layout(l) {
                    Ok(()) => {
                        self.say(tf("Layout {} saved", &[&self.layout_name.trim()]));
                        self.layout_name.clear();
                    }
                    Err(e) => self.fail(tf(
                        "Could not save the layout: {e:#}",
                        &[&format!("{:#}", e)],
                    )),
                }
            }
        });
        let mine = self.library.layouts.clone();
        let mut gone = None;
        self.cards(ui, 84.0, 122.0, mine.len(), |s, ui, i, size| {
            let resp = layout_card(ui, size, &shape, &mine[i].panels(&shape), &mine[i].name)
                .on_hover_text(tr("Right mouse button: delete"));
            resp.context_menu(|ui| {
                if ui.button(tr("Delete layout")).clicked() {
                    gone = Some(i);
                    ui.close();
                }
            });
            s.offer(&resp, Drop::MyLayout(i));
        });
        if let Some(i) = gone
            && let Err(e) = self.library.remove_layout(i)
        {
            self.fail(tf(
                "Could not delete the layout: {e:#}",
                &[&format!("{:#}", e)],
            ));
        }

        section(ui, "Own grid");
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.grid.0)
                    .range(1..=12)
                    .prefix(tr("rows: ")),
            );
            ui.add(
                egui::DragValue::new(&mut self.grid.1)
                    .range(1..=8)
                    .prefix(tr("columns: ")),
            );
            if ui.button(tr("Create")).clicked() {
                let k = layouts::grid(self.page(), self.grid.0, self.grid.1);
                self.use_layout(k);
            }
        });
        ui.add_space(12.0);
    }

    // -------------------------------------------------------------- balloons

    fn bubbles_tab(&mut self, ui: &mut Ui) {
        title(ui, "Balloons", SHAPE_HINT);
        let one = self.more.is_empty()
            && self
                .object
                .and_then(|id| self.page().object(id))
                .is_some_and(|o| matches!(o.kind, Kind::Bubble(_)));
        self.swap_row(ui, one);
        let mine = self.library.balloons.clone();
        if !mine.is_empty() {
            section(ui, "My looks");
            let mut gone = None;
            self.cards(ui, 120.0, 100.0, mine.len(), |s, ui, i, size| {
                let (name, like) = &mine[i];
                let t = s.thumb(ui.ctx(), &format!("my balloon {like:?}"), || {
                    let mut b = like.clone();
                    (b.text.text, b.auto_size) = (tr("Hey!").into(), false);
                    let kind = b.tails.first().map_or(TailKind::Auto, |t| t.kind);
                    b.tails = vec![Tail {
                        tip: [9.0, 15.0],
                        width: 5.0,
                        bend: 0.2,
                        kind,
                        ..Tail::default()
                    }];
                    (
                        vec![Object::new("", [23.0, 13.0], [34.0, 17.0], Kind::Bubble(b))],
                        [46.0, 32.0],
                    )
                });
                let r = card(ui, size, t.as_ref(), name, false)
                    .on_hover_text(tr("Right mouse button: delete"));
                r.context_menu(|ui| {
                    if ui.button(tr("Delete the look")).clicked() {
                        gone = Some(i);
                        ui.close();
                    }
                });
                s.offer(&r, Drop::Style(Box::new(like.clone())));
            });
            if let Some(i) = gone
                && let Err(e) = self.library.remove_balloon(i)
            {
                self.fail(tf(
                    "Could not delete the look: {e:#}",
                    &[&format!("{:#}", e)],
                ));
            }
            section(ui, "Shape");
        }
        self.cards(
            ui,
            120.0,
            100.0,
            BubbleShape::ALL.len(),
            |s, ui, i, size| {
                let (shape, name) = BubbleShape::ALL[i];
                let t = s.thumb(ui.ctx(), &format!("balloon{i}"), || {
                    let mut b = BubbleObj::new(shape, tr("Hey!"));
                    b.text.size_pt = 17.0;
                    let sz = [34.0, 17.0];
                    b.auto_size = false;
                    b.tails.push(Tail {
                        tip: [9.0, 15.0],
                        width: 5.0,
                        bend: 0.2,
                        kind: if super::electric(shape) {
                            TailKind::Bolt
                        } else {
                            TailKind::Auto
                        },
                        ..Tail::default()
                    });
                    (
                        vec![Object::new("", [23.0, 13.0], sz, Kind::Bubble(b))],
                        [46.0, 32.0],
                    )
                });
                let r = card(ui, size, t.as_ref(), name, false);
                s.offer(&r, Drop::Bubble(shape));
            },
        );
        if ui
            .link(tr("Text ready? Place all the balloons at once"))
            .clicked()
        {
            (self.tab, self.texts.open, self.script_edit) = (Tab::Script, false, true);
        }
        section(ui, "Speaking together");
        self.cards(ui, 120.0, 100.0, 1, |s, ui, _, size| {
            let t = s.thumb(ui.ctx(), "balloon-together", || {
                let mut b = BubbleObj::new(BubbleShape::Oval, tr("Hey, here!"));
                b.auto_size = false;
                b.tails = [-12.0, 12.0]
                    .map(|x| Tail {
                        tip: [x, 15.0],
                        width: 5.0,
                        ..Tail::default()
                    })
                    .to_vec();
                (
                    vec![Object::new("", [23.0, 13.0], [34.0, 17.0], Kind::Bubble(b))],
                    [46.0, 32.0],
                )
            });
            let r = card(ui, size, t.as_ref(), tr("For two people"), false);
            s.offer(&r, Drop::Duo);
        });
        section(ui, "Colourful");
        self.cards(ui, 120.0, 100.0, BUBBLE_LOOKS.len(), |s, ui, i, size| {
            let t = s.thumb(ui.ctx(), &format!("balloon-colour{i}"), || {
                let mut b = BubbleObj::look(i, tr("Hey, here!"));
                b.auto_size = false;
                b.tails.push(Tail {
                    tip: [9.0, 15.0],
                    width: 5.0,
                    bend: 0.2,
                    kind: if super::electric(b.shape) {
                        TailKind::Bolt
                    } else {
                        TailKind::Auto
                    },
                    ..Tail::default()
                });
                (
                    vec![Object::new("", [23.0, 13.0], [34.0, 17.0], Kind::Bubble(b))],
                    [46.0, 32.0],
                )
            });
            let r = card(ui, size, t.as_ref(), BUBBLE_LOOKS[i].0, false);
            s.offer(&r, Drop::BubbleLook(i));
        });
        ui.add_space(4.0);
        if ui
            .add_sized(
                vec2(ui.available_width() - 4.0, 34.0),
                egui::Button::new(tr("Draw your own balloon")).selected(self.bubble_pen),
            )
            .clicked()
        {
            self.bubble_pen = !self.bubble_pen;
        }
        if self.bubble_pen {
            ui.label(tr(
                "Outline the balloon on the page. The line closes and smooths itself.",
            ));
        }
        ui.add_space(6.0);
        if ui
            .button(tr("Aim the tails at characters"))
            .on_hover_text(tr(
                "Pins the tails to the nearest characters on the page. They then follow them",
            ))
            .clicked()
        {
            self.aim_all();
        }
        ui.label(RichText::new(tr("Drag the blue dot at the end of the tail to the character’s mouth. Double-click a balloon to edit its text.")).size(12.0).color(theme::muted()));
    }

    fn text_tab(&mut self, ui: &mut Ui) {
        title(ui, "Text and sounds", SHAPE_HINT);
        let one = self.more.is_empty()
            && self
                .object
                .and_then(|id| self.page().object(id))
                .is_some_and(|o| matches!(o.kind, Kind::Text(_)));
        self.swap_row(ui, one);
        let r = ui.add_sized(
            vec2(ui.available_width(), 34.0),
            egui::Button::new(tr("Add plain text")).sense(Sense::click_and_drag()),
        );
        self.offer(&r, Drop::Text);
        let on = self.line_pen == Some(LinePen::NewText);
        if ui
            .add_sized(
                vec2(ui.available_width(), 28.0),
                egui::Button::new(tr("Text along a drawn line")).selected(on),
            )
            .on_hover_text(tr(
                "Draw a line on the page and the letters will run along it",
            ))
            .clicked()
        {
            if on {
                self.line_pen = None
            } else {
                self.take_line_pen(LinePen::NewText)
            }
        }
        ui.add_space(4.0);
        switch(
            ui,
            &[(0, "Sounds"), (1, "Letters"), (2, "Inscriptions")],
            &mut self.text_part,
        );
        ui.add_space(4.0);
        match self.text_part {
            1 => return self.letters_part(ui),
            2 => return self.inscriptions_part(ui),
            _ => {}
        }
        self.search_field(ui, tr("Search, e.g. explosion, water, steps"));
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            let all: Vec<(usize, &str)> = std::iter::once((0, "All"))
                .chain(assets::SOUNDS.iter().enumerate().map(|(i, g)| (i + 1, g.0)))
                .collect();
            chips(ui, &all, &mut self.sounds);
            ui.add_space(4.0);
        }
        let group = self.sounds;
        let list: Vec<usize> = (0..assets::sfx().len())
            .filter(|&i| {
                let x = &assets::sfx()[i];
                if q.is_empty() {
                    group == 0 || x.group + 1 == group
                } else {
                    assets::found(&q, x.tags) || x.text.to_lowercase().contains(&q)
                }
            })
            .collect();
        // One's own word: the same styles, but with the typed text.
        let own = self.search.trim().to_uppercase();
        let custom = list.is_empty() && own.chars().count() <= 16;
        let list = if custom {
            (0..assets::sfx().len()).collect()
        } else {
            list
        };
        if custom {
            ui.label(tf("Not in the set. Choose a style for “{own}”.", &[&own]));
            self.letter_cards(ui, Some(&own));
        } else if list.is_empty() {
            ui.label(tr(
                "Nothing found. For your own sound effect type up to 16 characters.",
            ));
        }
        self.cards(ui, 120.0, 84.0, list.len(), |s, ui, n, size| {
            let i = list[n];
            let x = &assets::sfx()[i];
            let t = s.thumb(ui.ctx(), &format!("sfx{i}"), || {
                let mut o = Object::new(
                    "",
                    [x.size[0] * 0.8, x.size[1]],
                    x.size,
                    Kind::Text(x.obj.clone()),
                );
                o.rot = x.rot;
                (vec![o], [x.size[0] * 1.6, x.size[1] * 2.0])
            });
            let r = card(ui, size, t.as_ref(), "", false).on_hover_text(if custom {
                &own
            } else {
                x.text
            });
            s.offer(
                &r,
                if custom {
                    Drop::OwnSfx(i, own.clone())
                } else {
                    Drop::Sfx(i)
                },
            );
        });
    }

    /// Ready looks of letters; `own` is a word typed in the search field.
    fn letter_cards(&mut self, ui: &mut Ui, own: Option<&str>) {
        let all = assets::looks();
        self.cards(ui, 120.0, 100.0, all.len(), |s, ui, i, size| {
            let (name, l) = &all[i];
            let t = s.thumb(ui.ctx(), &format!("letters{i}"), || letters_picture(l));
            let r = card(ui, size, t.as_ref(), name, false);
            let mut l = l.clone();
            if let Some(w) = own {
                l.size[0] = (l.size[0] * super::wide(&l.obj.text, w)).max(8.0);
                l.obj.text.text = w.into();
            }
            s.offer(&r, Drop::Letters(Box::new(l)));
        });
    }

    /// Looks of letters: one's own and ready ones.
    fn letters_part(&mut self, ui: &mut Ui) {
        let mine = self.library.letters.clone();
        if !mine.is_empty() {
            section(ui, "My looks");
            let mut gone = None;
            self.cards(ui, 120.0, 100.0, mine.len(), |s, ui, i, size| {
                let (name, l) = &mine[i];
                let t = s.thumb(ui.ctx(), &format!("my letters {l:?}"), || {
                    letters_picture(l)
                });
                let r = card(ui, size, t.as_ref(), name, false)
                    .on_hover_text(tr("Right mouse button: delete"));
                r.context_menu(|ui| {
                    if ui.button(tr("Delete the look")).clicked() {
                        gone = Some(i);
                        ui.close();
                    }
                });
                s.offer(&r, Drop::Letters(Box::new(l.clone())));
            });
            if let Some(i) = gone
                && let Err(e) = self.library.remove_letters(i)
            {
                self.fail(tf(
                    "Could not delete the look: {e:#}",
                    &[&format!("{:#}", e)],
                ));
            }
            section(ui, "Decorative letters");
        }
        self.letter_cards(ui, None);
    }

    /// Titles, places and other ready words.
    fn inscriptions_part(&mut self, ui: &mut Ui) {
        let all = &crate::starters::INSCRIPTIONS;
        self.cards(ui, 120.0, 100.0, all.len(), |s, ui, i, size| {
            let t = s.thumb(ui.ctx(), &format!("inscription{i}"), || {
                let r = Rect::new(0.0, 0.0, 46.0, 25.0);
                (
                    vec![crate::starters::inscription(
                        i,
                        r,
                        if i == 1 { 7.5 } else { 11.0 },
                    )],
                    [r.x1, r.y1],
                )
            });
            let r = card(ui, size, t.as_ref(), all[i].0, false);
            s.offer(&r, Drop::Inscription(i));
        });
        ui.add_space(4.0);
        if ui
            .add_sized(
                vec2(ui.available_width(), 28.0),
                egui::Button::new(tr("Meme text, top and bottom")),
            )
            .on_hover_text(tr("Big white letters with a black outline"))
            .clicked()
        {
            self.add_meme_text();
        }
        if ui
            .add_sized(
                vec2(ui.available_width(), 28.0),
                egui::Button::new(tr("Label for a person or a thing")),
            )
            .on_hover_text(tr(
                "A short caption over the selected character, as in memes",
            ))
            .clicked()
        {
            self.add_label();
        }
    }

    // ------------------------------------------------------------ characters

    fn people_tab(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Characters",
            tr("Choose a ready one or build your own. The face and pose can be changed later too."),
        );
        // The row is always there, so that the cards do not jump under the cursor.
        let one = self
            .object
            .and_then(|id| self.page().object(id))
            .is_some_and(|o| matches!(o.kind, Kind::Character(_)));
        self.swap_row(ui, one);
        if switch(
            ui,
            &[(false, tr("In colour")), (true, tr("Outlines only"))],
            &mut self.bare,
        ) {
            self.person.outline = self.bare;
            self.forget_thumb("builder");
        }
        let bare = self.bare;
        let mut cast = assets::cast();
        cast.iter_mut().for_each(|c| c.1.outline = bare);
        self.cards(ui, 84.0, 140.0, cast.len(), |s, ui, i, size| {
            let (name, spec) = &cast[i];
            let t = s.thumb(ui.ctx(), &format!("character{i}{bare}"), || {
                (vec![person_object(spec)], [60.0, 106.0])
            });
            let r = card(ui, size, t.as_ref(), name, s.person == *spec);
            if r.clicked() {
                s.person = spec.clone();
                s.forget_thumb("builder");
            }
            s.offer(&r, Drop::Person(spec.clone()));
        });
        section(ui, "Animals");
        switch(
            ui,
            &[
                (false, tr("On their own legs")),
                (true, tr("On a human body")),
            ],
            &mut self.dressed,
        );
        let pets = crate::pets::cast();
        let human = self.dressed;
        self.cards(
            ui,
            84.0,
            if human { 140.0 } else { 112.0 },
            pets.len(),
            |s, ui, i, size| {
                let (name, pet) = &pets[i];
                let spec = CharSpec {
                    outline: bare,
                    ..as_human(
                        &crate::pets::Pet {
                            human,
                            ..pet.clone()
                        },
                        i,
                    )
                };
                let t = s.thumb(ui.ctx(), &format!("pet{i}{human}{bare}"), || {
                    person_picture(&spec)
                });
                let r = card(ui, size, t.as_ref(), name, s.person == spec);
                if r.clicked() {
                    s.person = spec.clone();
                    s.forget_thumb("builder");
                }
                s.offer(&r, Drop::Person(spec));
            },
        );
        let mine = self.library.people.clone();
        if !mine.is_empty() {
            section(ui, "My characters");
            let mut gone = None;
            self.cards(ui, 84.0, 140.0, mine.len(), |s, ui, i, size| {
                let (name, spec) = (&mine[i].name, &mine[i].look);
                let t = s.thumb(ui.ctx(), &format!("mine {spec:?}"), || person_picture(spec));
                let r = card(ui, size, t.as_ref(), name, s.person == *spec)
                    .on_hover_text(tr("Right mouse button: outfits, hero card, delete"));
                r.context_menu(|ui| {
                    if ui.button(tr("Hero card…")).clicked() {
                        s.open_card(Some(i), spec, "");
                        ui.close();
                    }
                    for (n, c) in &mine[i].outfits {
                        if ui.button(tf("Place in: {n}", &[n])).clicked() {
                            s.add_person(c.clone(), None);
                            ui.close();
                        }
                    }
                    ui.separator();
                    // It is gone from every comic, so one click is not enough.
                    ui.menu_button(tr("Delete character"), |ui| {
                        if ui.button(tr("Yes, delete it")).clicked() {
                            gone = Some(i);
                            ui.close();
                        }
                    });
                });
                if r.clicked() {
                    s.person = spec.clone();
                    s.person_name = name.clone();
                    s.forget_thumb("builder");
                }
                s.offer(&r, Drop::Person(spec.clone()));
            });
            if let Some(i) = gone
                && let Err(e) = self.library.remove_person(i)
            {
                self.fail(tf(
                    "Could not delete the character: {e:#}",
                    &[&format!("{:#}", e)],
                ));
            }
        }
        section(ui, "Character builder");
        let before = self.person.clone();
        let spec = self.person.clone();
        let t = self.thumb(ui.ctx(), "builder", || person_picture(&spec));
        let r = card(
            ui,
            vec2(ui.available_width() - 4.0, 170.0),
            t.as_ref(),
            "",
            false,
        );
        self.offer(&r, Drop::Person(spec.clone()));
        let mut spec = self.person.clone();
        self.looks(ui, &mut spec);
        person_editor(ui, &mut spec, "k");
        self.person = spec;
        if self.person != before {
            self.forget_thumb("builder");
        }
        if ui.button(tr("Place in the panel")).clicked() {
            self.add_person(self.person.clone(), None);
        }
        let spec = self.person.clone();
        self.save_person(ui, &spec, false);
        if ui
            .button(tr("Hero card…"))
            .on_hover_text(tr("Name, story, powers and outfits of this character"))
            .clicked()
        {
            let saved = self.library.hero_in(&spec).map(|s| s.0);
            let name = self.person_name.clone();
            self.open_card(saved, &spec, &name);
        }
        ui.add_space(12.0);
    }

    /// A name and a button that adds the character to "My characters".
    pub fn save_person(&mut self, ui: &mut Ui, spec: &CharSpec, placed: bool) {
        // The builder and the character on the page have names of their own.
        let mut text = if placed {
            std::mem::take(&mut self.placed_name)
        } else {
            std::mem::take(&mut self.person_name)
        };
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut text)
                    .hint_text(tr("Character name"))
                    .desired_width(128.0),
            );
            let mut name = text.trim().to_string();
            let taken = |n: &str| self.library.people.iter().any(|p| p.name == n);
            // Another character under this name is not lost without asking.
            let mut go = false;
            if self
                .library
                .people
                .iter()
                .any(|p| p.name == name && p.look != *spec)
            {
                go = ui.button(tr("Replace the saved one")).clicked();
                if ui.button(tr("Save as another")).clicked() {
                    name = (2..)
                        .map(|n| format!("{name} {n}"))
                        .find(|n| !taken(n))
                        .unwrap_or(name);
                    text = name.clone();
                    go = true;
                }
            } else {
                go |= ui
                    .add_enabled(!name.is_empty(), egui::Button::new(tr("Save character")))
                    .on_hover_text(tr("Available in every comic"))
                    .clicked();
            }
            if go {
                match self.library.add_person(&name, spec.clone()) {
                    Ok(()) => self.say(tf("Character {name} saved", &[&name])),
                    Err(e) => self.fail(tf(
                        "Could not save the character: {e:#}",
                        &[&format!("{:#}", e)],
                    )),
                }
            }
        });
        *if placed {
            &mut self.placed_name
        } else {
            &mut self.person_name
        } = text;
    }

    /// The first faces and poses right in the panel, the rest under "More".
    pub fn quick_looks(&mut self, ui: &mut Ui, c: &mut CharSpec) {
        for face in [true, false] {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if face { tr("Face") } else { tr("Pose") }).color(theme::muted()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let stay = egui::containers::menu::MenuConfig::new()
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                    let title = if face {
                        tr("All faces")
                    } else {
                        tr("All poses")
                    };
                    egui::containers::menu::MenuButton::new(title)
                        .config(stay)
                        .ui(ui, |ui| self.look_cards(ui, c, face));
                });
            });
            self.some_looks(ui, c, face, 4);
        }
    }

    /// Face and pose chosen from pictures instead of a list of names.
    pub fn looks(&mut self, ui: &mut Ui, c: &mut CharSpec) {
        ui.horizontal(|ui| {
            for (title, face) in [(tr("Choose a face"), true), (tr("Choose a pose"), false)] {
                // The list stays open to try several faces in a row.
                let stay = egui::containers::menu::MenuConfig::new()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                egui::containers::menu::MenuButton::new(title)
                    .config(stay)
                    .ui(ui, |ui| self.look_cards(ui, c, face));
            }
        });
        // These cards dress a new character, not the one on the page.
        self.try_on = None;
    }

    /// Pictures of faces or poses of the same character; true after a click.
    pub fn look_cards(&mut self, ui: &mut Ui, c: &mut CharSpec, face: bool) -> bool {
        self.some_looks(ui, c, face, usize::MAX)
    }

    /// At most `few` of them in one row, the one in use always among them; `usize::MAX` shows all.
    fn some_looks(&mut self, ui: &mut Ui, c: &mut CharSpec, face: bool, few: usize) -> bool {
        let mut hit = false;
        let own = c.pet.as_ref().is_some_and(|p| !p.human);
        let n = if face {
            assets::Face::ALL.len()
        } else if own {
            crate::pets::Stance::ALL.len()
        } else {
            assets::Pose::ALL.len()
        };
        // The panel can open right under a mouse that stands still; only a mouse that moved points at a card.
        let mouse = ui.input(|i| i.pointer.latest_pos());
        let key = egui::Id::unique("mouse before the looks");
        let pass = ui.ctx().cumulative_pass_nr();
        // The thing, where the mouse was when its cards came up, and when they were last on the screen.
        type Since = (Option<u64>, Option<egui::Pos2>, u64);
        let since = ui
            .data(|d| d.get_temp::<Since>(key))
            .filter(|w| w.0 == self.object && pass <= w.2 + 2)
            .map_or(mouse, |w| w.1);
        ui.data_mut(|d| d.insert_temp::<Since>(key, (self.object, since, pass)));
        let moved = since != mouse;
        let now = match c.pet.as_ref().filter(|p| !p.human && !face) {
            Some(p) => crate::pets::Stance::ALL
                .iter()
                .position(|x| x.0 == p.stance),
            None if face => assets::Face::ALL.iter().position(|x| x.0 == c.face),
            None => assets::Pose::ALL.iter().position(|x| x.0 == c.pose),
        };
        let mut show: Vec<usize> = (0..n.min(few)).collect();
        if let (Some(i), Some(last)) = (now, show.last_mut())
            && i > *last
        {
            *last = i;
        }
        let wide = if few == usize::MAX {
            74.0
        } else {
            ((ui.available_width() - 14.0) / few as f32).min(74.0)
        };
        egui::Grid::new(("look", face, few))
            .spacing(vec2(4.0, 4.0))
            .show(ui, |ui| {
                for i in show {
                    let mut one = c.clone();
                    let (name, on) = if face {
                        one.face = assets::Face::ALL[i].0;
                        (assets::Face::ALL[i].1, c.face == one.face)
                    } else if let Some(p) = one.pet.as_mut().filter(|p| !p.human) {
                        let was = p.stance;
                        p.stance = crate::pets::Stance::ALL[i].0;
                        (crate::pets::Stance::ALL[i].1, was == p.stance)
                    } else {
                        one.pose = assets::Pose::ALL[i].0;
                        one.free = None;
                        (
                            assets::Pose::ALL[i].1,
                            c.pose == one.pose && c.free.is_none(),
                        )
                    };
                    let t = self.thumb(ui.ctx(), &format!("look{face}{one:?}"), || {
                        if !face {
                            return person_picture(&one);
                        }
                        let mut o = person_object(&CharSpec {
                            free: None,
                            ..one.clone()
                        });
                        if own {
                            let m = one.pet.as_ref().map_or([0.0; 2], |p| p.mouth());
                            o.size = [110.0 * crate::pets::FRAME.0 / crate::pets::FRAME.1, 110.0];
                            o.pos = [30.0 - m[0] * o.size[0], 42.0 - m[1] * o.size[1]];
                        } else {
                            // A close-up of the head.
                            (o.pos, o.size) = ([30.0, 98.0], [120.0, 240.0]);
                        }
                        (vec![o], [60.0, 60.0])
                    });
                    let r = card(
                        ui,
                        if face || own {
                            vec2(wide, 90.0)
                        } else {
                            vec2(wide, 122.0)
                        },
                        t.as_ref(),
                        name,
                        on,
                    );
                    if r.clicked() {
                        *c = one;
                        hit = true;
                    } else if r.hovered() && !on && moved {
                        // The page shows it before the click.
                        self.try_on = Some((c.clone(), one));
                    }
                    if i % 5 == 4 {
                        ui.end_row();
                    }
                }
            });
        hit
    }

    /// The search field and, beside it, where the pictures come from: the program, the internet or one's own files.
    fn picture_sources(&mut self, ui: &mut Ui, field: impl FnOnce(&mut Self, &mut Ui)) {
        let was = match (self.tab, self.online.shown) {
            (Tab::Online, OnlineView::Library) => 2,
            (Tab::Online, _) => 1,
            _ => 0,
        };
        let mut now = was;
        let names = [tr("Built in"), tr("Internet"), tr("My files")];
        let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
        // The list takes its room first; a row wider than the panel would push its edge at every visit.
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                theme::combo("pictures-from")
                    .width(116.0)
                    .truncate()
                    .selected_text(names[was])
                    .show_ui(ui, |ui| {
                        for (i, n) in names.into_iter().enumerate() {
                            ui.selectable_value(&mut now, i, n);
                        }
                    })
                    .response
                    .on_hover_text(tr("Where the pictures come from"));
                field(self, ui);
            },
        );
        if now != was {
            self.open_tab(if now == 0 { Tab::Elements } else { Tab::Online });
            self.online.shown = if now == 2 {
                OnlineView::Library
            } else {
                OnlineView::Search
            };
        }
    }

    fn elements_tab(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Pictures",
            tr("Free to use in your comics, also those you sell, without credits."),
        );
        self.picture_sources(ui, |s, ui| s.search_field(ui, tr("E.g. city, robot")));
        let one = self
            .object
            .and_then(|id| self.page().object(id))
            .is_some_and(|o| matches!(o.kind, Kind::Image(_)));
        self.swap_row(ui, one);
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            let mut cats: Vec<(usize, &str)> = assets::CATS.iter().copied().enumerate().collect();
            cats.insert(1, (SOLIDS, "3D figures"));
            super::widgets::chip_strip(ui, &cats, &mut self.cat);
            if self.cat == SOLIDS {
                return self.solid_cards(ui);
            }
            if assets::CATS[self.cat] == assets::STAMPS {
                let mut groups = vec![(None, "All")];
                groups.extend(crate::drawings::GROUPS.map(|g| (Some(g), g)));
                super::widgets::pick(
                    ui,
                    "stamp-group",
                    "Category",
                    &groups,
                    &mut self.stamp_group,
                );
            }
        }
        let all = assets::catalogue();
        let mut list: Vec<usize> = (0..all.len())
            .filter(|&i| all[i].cat != assets::TALL)
            .filter(|&i| {
                if q.is_empty() {
                    all[i].cat == assets::CATS[self.cat]
                        && (all[i].cat != assets::STAMPS
                            || self.stamp_group.is_none_or(|g| g == all[i].tags))
                } else {
                    [all[i].tags, all[i].name, all[i].cat]
                        .iter()
                        .any(|t| assets::found(&q, t))
                }
            })
            .collect();
        // Matches in the name come first.
        list.sort_by_key(|&i| {
            (
                !tr(all[i].name).to_lowercase().contains(&q),
                !assets::found(&q, all[i].name),
            )
        });
        if list.is_empty() {
            ui.label(tr("Not among the built-in pictures."));
            if ui.button(tr("Search online")).clicked() {
                self.online.query.text = self.search.clone();
                self.online.shown = OnlineView::Search;
                self.tab = Tab::Online;
                self.start_search(&ui.ctx().clone(), 0);
            }
        }
        // The first card brings in one's own files.
        let own = q.is_empty() as usize;
        self.cards(ui, 120.0, 112.0, list.len() + own, |s, ui, n, size| {
            let Some(n) = n.checked_sub(own) else { return s.import_card(ui, size) };
            let e = &all[list[n]];
            let store = s.store.clone();
            let t = s.thumb(ui.ctx(), &e.id, || {
                let a = store.import(e.name, e.svg.clone().into_bytes(), tr("Artwork built into Kadrino"), "Kadrino", "");
                let img = a.map(|a| ImageObj { asset: a.id, fill: false, focus: [0.5; 2], zoom: 1.0, tile: None, recolor: Default::default(), photo: Default::default(), origin: None, turn: 0.0, shift: [0.0; 2] });
                let k = 60.0 / e.w.max(e.h);
                let sz = [e.w * k, e.h * k];
                (img.into_iter().map(|i| Object::new("", [sz[0] / 2.0, sz[1] / 2.0], sz, Kind::Image(i))).collect(), sz)
            });
            let r = card(ui, size, t.as_ref(), e.name, false);
            if e.cat == assets::CATS[0] {
                r.context_menu(|ui| {
                    if ui.button(tr("Lay over the current background")).on_hover_text(tr("The new background goes on top at 50% opacity instead of replacing the old one")).clicked() {
                        s.stack_bg = true;
                        s.accept_drop(Drop::Elem(list[n]), None);
                        s.stack_bg = false;
                        ui.close();
                    }
                });
            }
            s.offer(&r, Drop::Elem(list[n]));
        });
    }

    /// Mannequins in ready poses and simple solids.
    fn solid_cards(&mut self, ui: &mut Ui) {
        use crate::solid::{Figure, POSES, Solid};
        ui.label(RichText::new(tr("Put a figure on the page and turn it freely. It helps to draw a pose or a building.")).size(12.0).color(theme::muted()));
        let mut all: Vec<(&str, Solid)> = POSES
            .iter()
            .enumerate()
            .map(|(i, p)| {
                (
                    p.name,
                    Solid {
                        pose: i,
                        ..Solid::new(Figure::Person)
                    },
                )
            })
            .collect();
        all.extend(Figure::ALL.iter().skip(1).map(|f| (f.1, Solid::new(f.0))));
        self.cards(ui, 120.0, 112.0, all.len(), |s, ui, n, size| {
            let (name, solid) = &all[n];
            let t = s.thumb(ui.ctx(), &format!("solid{n}"), || {
                let one = Object::figure(
                    "",
                    Solid {
                        line: 0.8,
                        ..solid.clone()
                    },
                    [32.0, 32.0],
                    56.0,
                );
                let k = (56.0 / one.size[0]).min(1.0);
                (
                    vec![Object {
                        size: one.size.map(|v| v * k),
                        ..one
                    }],
                    [64.0, 64.0],
                )
            });
            let r = card(ui, size, t.as_ref(), name, false);
            s.offer(&r, Drop::Solid(Box::new(solid.clone())));
        });
    }

    fn import_card(&mut self, ui: &mut Ui, size: egui::Vec2) {
        if super::widgets::plus_card(ui, size, "Your own files…")
            .on_hover_text(tr(
                "PNG, JPG, WebP, SVG and fonts. You can also drop them on the window",
            ))
            .clicked()
        {
            self.pick_files();
        }
    }

    pub fn pick_files(&mut self) {
        if cfg!(test) {
            let f = super::ask(|| None).into_iter().collect();
            return self.import_files(f, None);
        }
        #[cfg(feature = "ui-test")]
        if let Some(p) = robot::next_path() {
            return self.import_files(vec![p], None);
        }
        let f = rfd::FileDialog::new()
            .add_filter(
                tr("Images and fonts"),
                &[
                    "png", "jpg", "jpeg", "webp", "gif", "bmp", "svg", "ttf", "otf",
                ],
            )
            .pick_files();
        if let Some(f) = f {
            self.import_files(f, None);
        }
    }

    // ----------------------------------------------------------------- tones

    fn tones_tab(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Effects and tones",
            tr(
                "Click to add to the selected panel, or drag onto the page. They stay sharp in print.",
            ),
        );
        let all = crate::model::tones();
        section(ui, "Special effects");
        let fx = effects();
        self.cards(ui, 84.0, 98.0, fx.len(), |s, ui, i, size| {
            let (name, t) = &fx[i];
            let tex = s.thumb(ui.ctx(), &format!("effect{i}"), || {
                let small = if t.kind == ToneKind::Speed {
                    t.pitch * 2.0
                } else {
                    t.pitch.max(3.5)
                };
                (
                    vec![Object::new(
                        "",
                        [20.0, 20.0],
                        [40.0, 40.0],
                        Kind::Tone(ToneObj {
                            pitch: small,
                            ..t.clone()
                        }),
                    )],
                    [40.0, 40.0],
                )
            });
            let r = card(ui, size, tex.as_ref(), name, false);
            s.offer(&r, Drop::Tone(t.clone()));
        });
        section(ui, "Tones: dots and lines");
        self.cards(ui, 84.0, 98.0, all.len(), |s, ui, i, size| {
            let (name, t) = &all[i];
            let tex = s.thumb(ui.ctx(), &format!("tone{i}"), || {
                let mut o = Object::new(
                    "",
                    [10.0, 10.0],
                    [20.0, 20.0],
                    Kind::Tone(ToneObj {
                        pitch: t.pitch
                            * if matches!(t.kind, ToneKind::Speed | ToneKind::Focus) {
                                3.0
                            } else {
                                1.4
                            },
                        ..t.clone()
                    }),
                );
                o.pop = Pop::None;
                (vec![o], [20.0, 20.0])
            });
            let r = card(ui, size, tex.as_ref(), name, false);
            s.offer(&r, Drop::Tone(t.clone()));
        });
        ui.add_space(4.0);
        if ui
            .add_sized(
                vec2(ui.available_width() - 4.0, 34.0),
                egui::Button::new(tr("Effect on part of a panel")).selected(self.tone_pen),
            )
            .clicked()
        {
            self.tone_pen = !self.tone_pen;
        }
        if self.tone_pen {
            ui.label(tr("Outline a place on the page, such as a shadow or hair. Change the kind and density on the right afterwards."));
        }
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Old paper textures are in Pictures, in the Paper group. Import your own PNG tile from a file and choose Tiles on the right.")).size(12.0).color(theme::muted()));
    }

    // -------------------------------------------------- assets from the network

    fn online_tab(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Pictures",
            tr(
                "Finds only files that may be used in a comic. The licence is written under every picture.",
            ),
        );
        let mut go = false;
        let shown = self.online.shown;
        if shown != OnlineView::Sources {
            self.picture_sources(ui, |s, ui| {
                let wide = ui.available_width() - 2.0;
                if shown == OnlineView::Library {
                    ui.add(
                        egui::TextEdit::singleline(&mut s.online.filter)
                            .hint_text(tr("Filter by name"))
                            .desired_width(wide),
                    );
                    return;
                }
                let e = ui.add(
                    egui::TextEdit::singleline(&mut s.online.query.text)
                        .hint_text(tr("E.g. dragon, city"))
                        .desired_width(wide),
                );
                go = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
        }
        if self.tab != Tab::Online {
            return;
        }
        match self.online.shown {
            OnlineView::Search => {}
            OnlineView::Library => return self.library_list(ui),
            OnlineView::Sources => {
                if ui.button(tr("Back to searching")).clicked() {
                    self.online.shown = OnlineView::Search;
                }
                return self.source_list(ui);
            }
        }
        let on: Vec<&online::About> = online::SOURCES
            .iter()
            .filter(|a| !self.online.off.contains(&a.source))
            .collect();
        let Some(first) = on.first() else {
            ui.label(tr("All sources are turned off. Turn one on under Sources."));
            if ui.button(tr("Sources…")).clicked() {
                self.online.shown = OnlineView::Sources;
            }
            return;
        };
        let mut switched = false;
        if self.online.off.contains(&self.online.query.source) {
            self.online.query.source = first.source;
            switched = true;
            self.online.results.clear();
            self.online.searched.clear();
            self.online.more = false;
        }
        let ctx = ui.ctx().clone();
        let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
        let mut picked = false;
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                go |= ui.button(tr("Search")).clicked();
                let list = theme::combo("source")
                    .width(ui.available_width() - 2.0)
                    .height(360.0)
                    .truncate()
                    .selected_text(tr(self.online.query.source.about().name));
                super::widgets::combo_list(ui, list, on.len(), |ui, find| {
                    for a in on
                        .iter()
                        .filter(|a| super::widgets::found(tr(a.name), find))
                    {
                        if ui
                            .selectable_value(
                                &mut self.online.query.source,
                                a.source,
                                format!("{}  ·  {}", tr(a.name), a.license),
                            )
                            .clicked()
                        {
                            picked = true;
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui
                        .selectable_label(false, tr("Sources…"))
                        .on_hover_text(tr("Turn sources on and off"))
                        .clicked()
                    {
                        self.online.shown = OnlineView::Sources;
                        ui.close();
                    }
                });
            },
        );
        go |= picked;
        switched |= picked;
        let about = self.online.query.source.about();
        ui.label(
            RichText::new(format!(
                "{}. {}",
                tr(about.hint),
                tf("Licence: {}", &[&about.license])
            ))
            .size(12.0)
            .color(theme::muted()),
        );
        if !about.duty.is_empty() {
            let loud = about.shares();
            ui.label(RichText::new(tr(about.duty)).size(12.0).color(if loud {
                theme::accent()
            } else {
                theme::muted()
            }));
        }
        let looks = about.source.looks();
        if !looks.is_empty() {
            let q = &mut self.online.query;
            if switched || !looks.iter().any(|l| l.0 == q.look) {
                q.look = looks[0].0;
            }
            let named: Vec<_> = looks.iter().map(|l| (l.0, tr(l.1))).collect();
            go |= chips(ui, &named, &mut q.look);
        }
        if self.online.query.source == online::Source::Commons {
            let q = &mut self.online.query;
            go |= chips(
                ui,
                &[
                    (online::Media::Any, tr("Everything")),
                    (online::Media::Vector, tr("SVG vectors")),
                    (online::Media::Bitmap, tr("Photos and drawings")),
                ],
                &mut q.media,
            );
            go |= super::widgets::tick(ui, &mut q.public_domain, tr("Public domain too")).on_hover_text(tr("E.g. Golden Age comics. Public domain can depend on the country, so check the file’s page before selling.")).changed();
        }
        let is_fonts = self.online.query.source == online::Source::Fonts;
        // Small sets are shown right away.
        if switched && self.online.query.source.browsable() {
            go = true;
        }
        if go && (self.online.query.source.browsable() || !self.online.query.text.trim().is_empty())
        {
            self.start_search(&ctx, 0);
        }
        if let Some(e) = self.online.error.clone() {
            ui.colored_label(theme::accent(), e);
            if ui.button(tr("Try again")).clicked() {
                match self.online.retry.take() {
                    Some((h, at)) => self.download(h, at),
                    None => self.start_search(&ctx, self.online.query.page),
                }
            }
        }
        let searched = self.online.searched.clone();
        if !searched.is_empty()
            && searched != self.online.query.text.trim().to_lowercase()
            && !self.online.results.is_empty()
        {
            ui.label(
                RichText::new(tf("Searched in English: {searched}", &[&searched]))
                    .size(12.0)
                    .color(theme::muted()),
            );
        }
        let hits = self.online.results.clone();
        if is_fonts {
            for h in &hits {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&h.title).strong());
                        ui.hyperlink_to(
                            RichText::new(tf("{} · preview", &[&h.license])).size(12.0),
                            &h.page_url,
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::text::has_font(&h.title) {
                            ui.label(tr("Added"));
                        } else if self.online.downloads.iter().any(|d| d.0 == *h) {
                            ui.spinner();
                        } else if ui.button(tr("Download")).clicked() {
                            self.download(h.clone(), None);
                        }
                    });
                });
                ui.separator();
            }
        } else {
            self.cards(ui, 120.0, 150.0, hits.len(), |s, ui, i, size| {
                let h = &hits[i];
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    // Only what is on the screen is fetched.
                    let seen = ui.is_rect_visible(egui::Rect::from_min_size(
                        ui.next_widget_position(),
                        size,
                    ));
                    if h.license == online::UNCHECKED {
                        super::widgets::ghost(ui, size);
                        if seen {
                            s.check_license(ui.ctx(), h);
                        }
                        return;
                    }
                    let t = if seen {
                        s.web_thumb(ui.ctx(), &h.thumb)
                    } else {
                        None
                    };
                    let r = card(ui, size - vec2(0.0, 20.0), t.as_ref(), &h.title, false);
                    let who = if h.author.is_empty() {
                        String::new()
                    } else {
                        tf("\nAuthor: {}", &[&h.author])
                    };
                    let warn = if h.warning.is_empty() {
                        String::new()
                    } else {
                        tf("\nNote: {}", &[&h.warning])
                    };
                    let r = r.on_hover_text(tf(
                        "{}\nLicence: {}{who}{warn}",
                        &[&h.title, &tr(&h.license), &who, &warn],
                    ));
                    s.offer(&r, Drop::Online(h.clone()));
                    ui.horizontal(|ui| {
                        if s.online.downloads.iter().any(|d| d.0 == *h) {
                            ui.add(egui::Spinner::new().size(12.0));
                        }
                        let label = if h.warning.is_empty() {
                            h.license.clone()
                        } else {
                            tf("Careful! {}", &[&h.license])
                        };
                        ui.hyperlink_to(RichText::new(label).size(12.0), &h.page_url);
                    });
                });
            });
        }
        if self.online.job.is_some() {
            if hits.is_empty() && !is_fonts {
                self.cards(ui, 120.0, 150.0, 8, |_, ui, _, size| {
                    super::widgets::ghost(ui, size)
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Searching…"));
                });
            }
        } else if self.online.more {
            if ui.button(tr("Show more")).clicked() {
                self.start_search(&ctx, self.online.query.page + 1);
            }
        } else if self.online.results.is_empty()
            && !searched.is_empty()
            && self.online.error.is_none()
        {
            ui.label(tr(
                "Nothing found. Try a shorter phrase or an English word.",
            ));
        }
    }

    /// Every source with its licence and a switch.
    fn source_list(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(tr("The program asks only the sources that are turned on. Pictures already in a comic stay there.")).size(12.0).color(theme::muted()));
        let mut changed = false;
        ui.horizontal(|ui| {
            if ui.button(tr("Turn all on")).clicked() {
                self.online.off.clear();
                changed = true;
            }
            if ui.button(tr("Turn all off")).clicked() {
                self.online.off = online::SOURCES.iter().map(|a| a.source).collect();
                changed = true;
            }
        });
        let free = |a: &&online::About| !a.shares();
        for (head, list) in [
            (
                "Free to use, also for sale",
                online::SOURCES.iter().filter(free).collect::<Vec<_>>(),
            ),
            (
                "With conditions",
                online::SOURCES.iter().filter(|a| !free(a)).collect(),
            ),
        ] {
            section(ui, head);
            for a in list {
                let mut on = !self.online.off.contains(&a.source);
                if super::widgets::tick(ui, &mut on, tr(a.name)).changed() {
                    self.online.off.retain(|s| *s != a.source);
                    if !on {
                        self.online.off.push(a.source);
                    }
                    changed = true;
                }
                ui.indent(a.key, |ui| {
                    ui.label(RichText::new(tr(a.hint)).size(12.0).color(theme::muted()));
                    ui.hyperlink_to(
                        RichText::new(tf("Licence: {}", &[&a.license])).size(12.0),
                        a.home,
                    );
                    if !a.duty.is_empty() {
                        ui.label(RichText::new(tr(a.duty)).size(12.0).color(if free(&a) {
                            theme::muted()
                        } else {
                            theme::accent()
                        }));
                    }
                });
                ui.add_space(4.0);
            }
        }
        if changed && let Err(e) = crate::storage::write_sources_off(&self.online.off) {
            self.fail(format!("{e:#}"));
        }
        self.other_sites(ui);
    }

    fn other_sites(&mut self, ui: &mut Ui) {
        section(ui, "Other sources to download by hand");
        ui.label(RichText::new(tr("These sites offer no search for programs. Download a file in your browser and drop it on the page.")).size(12.0).color(theme::muted()));
        ui.hyperlink_to(
            tr("Humaaans: the whole CC0 set of people to put together"),
            "https://www.humaaans.com/",
        );
        ui.hyperlink_to(tr("FreeSVG: CC0 vectors"), "https://freesvg.org/");
        ui.hyperlink_to(
            tr("itch.io: CC0 packs with halftones"),
            "https://itch.io/game-assets/assets-cc0/tag-halftone",
        );
        ui.add_space(12.0);
    }

    fn library_list(&mut self, ui: &mut Ui) {
        let q = self.online.filter.trim().to_lowercase();
        let list: Vec<Asset> = self
            .library
            .items
            .iter()
            .filter(|a| q.is_empty() || a.name.to_lowercase().contains(&q))
            .cloned()
            .collect();
        if list.is_empty() {
            ui.label(tr(
                "Everything you download or import lands here. It works without the internet too.",
            ));
        }
        let mut gone = None;
        self.cards(ui, 120.0, 124.0, list.len() + 1, |s, ui, i, size| {
            let Some(i) = i.checked_sub(1) else {
                return s.import_card(ui, size);
            };
            let a = &list[i];
            let key = format!("lib-{}", a.id);
            if !s.thumbs.contains_key(&key) && s.store.get(&a.id).is_none() {
                match s.library.read(&a.id) {
                    Ok(full) => s.store.put(full),
                    Err(_) => {
                        ui.label(tf("{} (file missing)", &[&a.name]));
                        return;
                    }
                }
            }
            let t = s.thumb(ui.ctx(), &key, || {
                let k = 60.0 / a.w.max(a.h);
                let sz = [a.w * k, a.h * k];
                let img = ImageObj {
                    asset: a.id.clone(),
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
                        [sz[0] / 2.0, sz[1] / 2.0],
                        sz,
                        Kind::Image(img),
                    )],
                    sz,
                )
            });
            let r = card(ui, size, t.as_ref(), &a.name, false).on_hover_text(format!(
                "{}\n{}\n{}",
                tr(&a.name),
                tr(&a.license),
                tr(&a.source)
            ));
            r.context_menu(|ui| {
                if a.source.starts_with("https://") {
                    ui.hyperlink_to(tr("Source page"), &a.source);
                }
                if ui.button(tr("Remove from the library")).clicked() {
                    gone = Some(a.id.clone());
                    ui.close();
                }
            });
            s.offer(&r, Drop::Library(a.id.clone()));
        });
        if let Some(id) = gone
            && let Err(e) = self.library.remove(&id)
        {
            self.fail(format!("{e:#}"));
        }
        if ui.button(tr("Import files…")).clicked() {
            self.pick_files();
        }
    }

    // ----------------------------------------------------------------- drawing

    // ------------------------------------------------------------------ script

    fn script_tab(&mut self, ui: &mut Ui) {
        use crate::script::Item;
        title(
            ui,
            "Script",
            tr(
                "Paste your text, then drag the lines onto panels. They turn into balloons by themselves.",
            ),
        );
        let mut view = (self.texts.open, self.script_edit && !self.texts.open);
        if switch(
            ui,
            &[
                ((false, true), "Text"),
                ((false, false), "Lines"),
                ((true, false), "All texts"),
            ],
            &mut view,
        ) {
            (self.texts.open, self.script_edit) = view;
        }
        if self.texts.open {
            return self.texts_list(ui);
        }
        if self.script_edit {
            let hint = tr(
                "PANEL 1\nNARRATOR: The city never sleeps.\nANNA (whispers): Do you hear that?\nMARK (shouts): Run!\nSFX: BOOM!",
            );
            let old = self.project.script.clone();
            if ui
                .add(
                    egui::TextEdit::multiline(&mut self.project.script)
                        .align(egui::Align2::LEFT_TOP)
                        .hint_text(hint)
                        .desired_rows(20)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                self.script_changed(&old);
            }
            if !self.project.script.trim().is_empty()
                && ui
                    .add(super::widgets::main_button(
                        "Spread over this page’s panels",
                    ))
                    .on_hover_text(tr("Places all the balloons at once, panel by panel"))
                    .clicked()
            {
                self.spread_script();
            }
            ui.label(RichText::new(tr("Notes in brackets choose the balloon shape: whispers, shouts, thinks, over the radio.")).size(12.0).color(theme::muted()));
            return;
        }
        let items = crate::script::parse(&self.project.script);
        if items.is_empty() {
            ui.label(tr("Paste a script in the Text view first."));
            return;
        }
        if ui
            .button(tr("Spread over this page’s panels"))
            .on_hover_text(tr(
                "Places unused lines into panels, following the PANEL headings",
            ))
            .clicked()
        {
            self.spread_script();
        }
        for (i, it) in items.iter().enumerate() {
            match it {
                Item::Heading(h) => section(ui, h),
                Item::Note(n) => {
                    ui.label(RichText::new(n).italics().size(12.0).color(theme::muted()));
                }
                Item::Line { .. } | Item::Sfx(_) => {
                    let used = self.project.used_lines.contains(&i);
                    let (who, text, kind) = match it {
                        Item::Line { who, text, shape } => (
                            who.as_str(),
                            text.as_str(),
                            BubbleShape::ALL
                                .iter()
                                .find(|s| s.0 == *shape)
                                .map_or("", |s| tr(s.1)),
                        ),
                        Item::Sfx(t) => ("SFX", t.as_str(), tr("Sound effect")),
                        _ => unreachable!(),
                    };
                    let f = egui::Frame::new()
                        .fill(if used {
                            Color32::TRANSPARENT
                        } else {
                            theme::card()
                        })
                        .stroke(Stroke::new(1.0, theme::line()))
                        .corner_radius(8)
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!(
                                    "{who} · {kind}{}",
                                    if used { tr(" · on the page") } else { "" }
                                ))
                                .size(12.0)
                                .color(theme::muted()),
                            );
                            ui.add(
                                egui::Label::new(if used {
                                    RichText::new(text).color(theme::muted())
                                } else {
                                    RichText::new(text)
                                })
                                .selectable(false),
                            );
                        });
                    let r = ui
                        .interact(
                            f.response.rect,
                            egui::Id::unique(("line-item", i)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_cursor(egui::CursorIcon::Grab);
                    self.offer(&r, Drop::Script(i));
                }
            }
        }
        ui.add_space(12.0);
    }

    // ----------------------------------------------------------------- layers

    fn layers_tab(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Layers",
            tr("Each panel has its own layers. Upper ones cover lower ones."),
        );
        let order = crate::convert::reading_order(&self.page().panels, self.project.rtl);
        let picked = self
            .panels
            .first()
            .copied()
            .or_else(|| self.object.and_then(|o| self.page().owner(o)));
        let mut select = None;
        let mut action: Option<(u64, i32)> = None;
        let object = self.object;
        // Pictures only for the lists that are open: the selected panel and what lies above panels.
        let mut minis = std::collections::HashMap::new();
        let shown: Vec<Object> = self
            .page()
            .objects
            .iter()
            .chain(
                self.page()
                    .panels
                    .iter()
                    .filter(|k| Some(k.id) == picked || self.opened.contains(&k.id))
                    .flat_map(|k| k.objects()),
            )
            .cloned()
            .collect();
        for o in &shown {
            if let Some(t) = self.mini(ui.ctx(), o) {
                minis.insert(o.id, t);
            }
        }
        for k in self.page().panels.clone() {
            if let Some(t) = self.panel_mini(ui.ctx(), &k) {
                minis.insert(k.id, t);
            }
        }
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut opened = std::collections::HashSet::new();
        let page = page_of(&mut self.project, self.pattern, self.page);
        // Where every object stands, with its layer, and the row that is dragged now.
        let mut places: Vec<(u64, (u64, usize), egui::Rect)> = vec![];
        let mut held: Option<(u64, bool)> = None;
        let mut row = |ui: &mut Ui, o: &mut Object, set: (u64, usize)| {
            let name: String = match &o.kind {
                Kind::Bubble(b) => b.text.text.clone(),
                Kind::Text(t) => t.text.text.clone(),
                _ => tr(o.title()).into(),
            };
            let r = ListRow {
                id: egui::Id::unique(("layer row", o.id)),
                indent: if set.0 == 0 { 0.0 } else { 26.0 },
                picture: Some((vec2(28.0, 28.0), minis.get(&o.id))),
                name: &name,
                note: String::new(),
                on: object == Some(o.id),
                state: Some((
                    &mut o.visible,
                    &mut o.locked,
                    [
                        tr("Visible object"),
                        tr("Hidden object"),
                        tr("Unlocked object"),
                        tr("Locked"),
                    ],
                )),
            }
            .show(ui);
            places.push((o.id, set, r.rect));
            if r.clicked() {
                select = Some(o.id);
            }
            if r.dragged() || r.drag_stopped() {
                held = Some((o.id, r.drag_stopped()));
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            r.context_menu(|ui| {
                for (name, d) in [(tr("Move up"), 1), (tr("Move down"), -1)] {
                    if ui.button(name).clicked() {
                        action = Some((o.id, d));
                        ui.close();
                    }
                }
            });
        };
        if !page.objects.is_empty() {
            section(ui, "Above panels");
            for o in page.objects.iter_mut().rev() {
                row(ui, o, (0, 0));
            }
        }
        for (n, i) in order.into_iter().enumerate() {
            let k = &mut page.panels[i];
            let mut fold = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                egui::Id::unique(("layers of", k.id)),
                false,
            );
            if picked == Some(k.id) {
                fold.set_open(true);
            }
            let count = k.objects().count();
            let name = format!("{} · {count}", tf("Panel {}", &[&(n + 1)]));
            let head = ListRow {
                id: egui::Id::unique(("layer panel", k.id)),
                indent: 14.0,
                picture: Some((vec2(40.0, 28.0), minis.get(&k.id))),
                name: &name,
                note: String::new(),
                on: false,
                state: None,
            }
            .show(ui);
            theme::chevron(
                ui.painter(),
                pos2(head.rect.min.x + 10.0, head.rect.center().y),
                fold.openness(ui.ctx()),
                theme::muted(),
            );
            if head.clicked() {
                fold.toggle(ui);
            }
            if fold.is_open() {
                opened.insert(k.id);
            }
            let kid = k.id;
            fold.show_body_unindented(ui, |ui| {
                for (at, l) in k.layers.iter_mut().enumerate().rev() {
                    let id = egui::Id::unique(("layer name", kid, at));
                    let mut more: bool = ui.data(|d| d.get_temp(id.with("more"))).unwrap_or(false);
                    let mut note = vec![];
                    if l.opacity < 0.995 {
                        note.push(format!("{:.0}%", l.opacity * 100.0));
                    }
                    if !l.export {
                        note.push(tr("not exported").to_string());
                    }
                    let r = ListRow {
                        id,
                        indent: 14.0,
                        picture: None,
                        name: tr(&l.name),
                        note: note.join(" · "),
                        on: false,
                        state: Some((
                            &mut l.visible,
                            &mut l.locked,
                            [
                                tr("Visible"),
                                tr("Hidden"),
                                tr("Unlocked"),
                                tr("Locked layer"),
                            ],
                        )),
                    }
                    .show(ui)
                    .on_hover_text(tr("Click for opacity and export"));
                    if r.clicked() {
                        more = !more;
                        ui.data_mut(|d| d.insert_temp(id.with("more"), more));
                    }
                    if more {
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            ui.add(
                                egui::DragValue::new(&mut l.opacity)
                                    .range(0.0..=1.0)
                                    .speed(0.01)
                                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                                    .custom_parser(|s| {
                                        s.trim()
                                            .trim_end_matches('%')
                                            .trim()
                                            .parse::<f64>()
                                            .ok()
                                            .map(|v| v / 100.0)
                                    }),
                            )
                            .on_hover_text(tr("Layer opacity"));
                            super::widgets::tick(ui, &mut l.export, tr("Include in export"));
                        });
                    }
                    for o in l.objects.iter_mut().rev() {
                        row(ui, o, (kid, at));
                    }
                }
            });
        }
        self.opened = opened;
        // A dragged row lands among the others of its layer; a line shows where.
        if let Some((id, drop)) = held
            && let Some(set) = places.iter().find(|p| p.0 == id).map(|p| p.1)
            && let Some(y) = ui.ctx().pointer_interact_pos().map(|p| p.y)
        {
            let rest: Vec<egui::Rect> = places
                .iter()
                .filter(|p| p.1 == set && p.0 != id)
                .map(|p| p.2)
                .collect();
            let to = rest.iter().filter(|r| r.center().y < y).count();
            if let Some(r) = rest.get(to.saturating_sub(1)) {
                let line = if to == 0 { r.min.y } else { r.max.y };
                ui.painter()
                    .hline(r.x_range(), line, Stroke::new(2.0, theme::accent()));
                if drop && let Some((v, i)) = self.page_mut().siblings_mut(id) {
                    let o = v.remove(i);
                    v.insert(v.len() - to.min(v.len()), o);
                }
            }
        }
        let page = page_of(&mut self.project, self.pattern, self.page);
        if let Some((id, d)) = action
            && let Some((v, i)) = page.siblings_mut(id)
        {
            let j = (i as i32 + d).clamp(0, v.len() as i32 - 1) as usize;
            v.swap(i, j);
        }
        if let Some(id) = select {
            self.select_object(Some(id));
            self.held = Some(id);
        }
    }
}

fn convex(p: &[P]) -> bool {
    let turn = |i: usize| {
        let (a, b, c) = (p[i], p[(i + 1) % p.len()], p[(i + 2) % p.len()]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    p.len() < 12
        && ((0..p.len()).all(|i| turn(i) >= -1e-3) || (0..p.len()).all(|i| turn(i) <= 1e-3))
}

/// A card with a thumbnail of a panel layout.
fn layout_card(
    ui: &mut Ui,
    size: egui::Vec2,
    sheet_of: &Page,
    panels: &[Panel],
    name: &str,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 8, theme::card());
    }
    let area = egui::Rect::from_min_max(r.min + vec2(4.0, 5.0), r.max - vec2(4.0, 25.0));
    let k = (area.width() / sheet_of.w).min(area.height() / sheet_of.h);
    let sheet = egui::Rect::from_center_size(area.center(), vec2(sheet_of.w * k, sheet_of.h * k));
    p.rect(
        sheet,
        1,
        Color32::WHITE,
        Stroke::new(1.0, theme::edge()),
        egui::StrokeKind::Outside,
    );
    for q in panels {
        let v: Vec<_> = q
            .poly
            .iter()
            .map(|v| pos2(sheet.min.x + v[0] * k, sheet.min.y + v[1] * k))
            .collect();
        if convex(&q.poly) {
            p.add(egui::Shape::convex_polygon(
                v,
                PANEL_FILL,
                Stroke::new(1.2, INK),
            ));
        } else {
            let c = geom::centroid(&q.poly);
            let c = pos2(sheet.min.x + c[0] * k, sheet.min.y + c[1] * k);
            // A mesh has no smoothed edges, which shot across the whole panel with very narrow triangles.
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(c, PANEL_FILL);
            v.iter().for_each(|q| mesh.colored_vertex(*q, PANEL_FILL));
            let n = v.len() as u32;
            (0..n).for_each(|w| mesh.add_triangle(0, w + 1, (w + 1) % n + 1));
            p.add(egui::Shape::mesh(mesh));
            p.add(egui::Shape::closed_line(v, Stroke::new(1.2, INK)));
        }
    }
    super::widgets::elided(ui, pos2(r.center().x, r.max.y - 12.0), name, size.x);
    resp
}

pub(super) fn toggle(ui: &mut Ui, eye: bool, v: &mut bool, on: &str, off: &str) -> bool {
    let g = match (eye, *v) {
        (true, true) => Glyph::Eye,
        (true, false) => Glyph::EyeOff,
        (false, true) => Glyph::Unlocked,
        (false, false) => Glyph::Locked,
    };
    let r = glyph_button(ui, g, if *v { on } else { off });
    if r.clicked() {
        *v = !*v;
    }
    r.clicked()
}

/// The figure on a small page of its own proportions, for a picture on a card.
pub(super) fn person_picture(c: &CharSpec) -> (Vec<Object>, P) {
    if c.pet.as_ref().is_some_and(|p| !p.human) {
        let (w, h) = crate::pets::FRAME;
        return (
            vec![Object::new(
                "",
                [32.0, 33.0],
                [60.0 * w / h, 60.0],
                Kind::Character(c.clone()),
            )],
            [64.0, 64.0],
        );
    }
    if c.pet
        .as_ref()
        .is_some_and(|p| p.ears == crate::pets::Ears::Long)
    {
        // Room for the ears above the head.
        return (
            vec![Object::new(
                "",
                [30.0, 60.0],
                [45.0, 90.0],
                Kind::Character(c.clone()),
            )],
            [60.0, 106.0],
        );
    }
    (vec![person_object(c)], [60.0, 106.0])
}

/// An animal from the list; on a human body it comes with clothes.
fn as_human(p: &crate::pets::Pet, i: usize) -> CharSpec {
    use assets::{Hair, Outfit, Pose};
    let hair = Hair::Bald;
    if !p.human {
        return CharSpec {
            hair,
            pet: Some(p.clone()),
            ..CharSpec::default()
        };
    }
    let base = &assets::cast()[i % 13].1;
    // A white coat or a hood would hide the tail and ears of most of them.
    let outfit = [
        Outfit::Shirt,
        Outfit::Suit,
        Outfit::Stripes,
        Outfit::Dress,
        Outfit::Hoodie,
        Outfit::Coat,
    ][i % 6];
    let pose = [
        Pose::Stand,
        Pose::Hero,
        Pose::Wave,
        Pose::Point,
        Pose::Crossed,
    ][i % 5];
    CharSpec {
        hair,
        outfit,
        pose,
        face: assets::Face::Happy,
        top: base.top,
        bottom: base.bottom,
        pet: Some(p.clone()),
        ..CharSpec::default()
    }
}

fn person_object(c: &CharSpec) -> Object {
    // A wide pose is smaller on its card, so that it fits whole.
    let (w, h) = assets::frame(c);
    let k = (100.0 / h).min(58.0 / w).min(0.25);
    let size = if c.free.is_some() {
        [w * k, h * k]
    } else {
        [50.0, 100.0]
    };
    Object::new("", [30.0, 54.0], size, Kind::Character(c.clone()))
}

pub fn person_editor(ui: &mut Ui, c: &mut CharSpec, id: &str) -> bool {
    let before = c.clone();
    let key = |n: &str| format!("{id}{n}");
    // One character has buttons with pictures of faces and poses; many have only the names.
    if id == "w" {
        match c.pet.as_mut().filter(|p| !p.human) {
            Some(p) => pick(
                ui,
                &key("stance"),
                tr("Pose"),
                crate::pets::Stance::ALL,
                &mut p.stance,
            ),
            None => {
                let new = pick(ui, &key("pose"), tr("Pose"), assets::Pose::ALL, &mut c.pose);
                if new {
                    c.free = None;
                }
                new
            }
        };
        pick(ui, &key("face"), tr("Face"), assets::Face::ALL, &mut c.face);
    }
    pick(ui, &key("view"), tr("View"), assets::View::ALL, &mut c.view);
    ui.horizontal(|ui| {
        super::widgets::tick(ui, &mut c.blush, tr("Blush"));
        super::widgets::tick(ui, &mut c.sweat, tr("Drop of sweat"));
    });
    if id == "p" {
        super::widgets::fold(ui, "Looks and clothes", false, |ui| person_look(ui, c, id));
    } else {
        person_look(ui, c, id);
    }
    *c != before
}

/// Fur, ears, tail and extras of an animal.
fn pet_look(ui: &mut Ui, p: &mut crate::pets::Pet, id: &str) {
    use crate::pets::*;
    let key = |n: &str| format!("{id}{n}");
    pick(ui, &key("ears"), tr("Ears"), Ears::ALL, &mut p.ears);
    pick(ui, &key("snout"), tr("Muzzle"), Snout::ALL, &mut p.snout);
    pick(
        ui,
        &key("tail"),
        tr("Tail of the animal"),
        Tail::ALL,
        &mut p.tail,
    );
    pick(ui, &key("patch"), tr("Markings"), Patch::ALL, &mut p.patch);
    pick(ui, &key("extra"), tr("Extra"), Extra::ALL, &mut p.extra);
    ui.horizontal(|ui| {
        color(ui, "Fur", &mut p.fur);
        color(ui, "Muzzle", &mut p.light);
    });
    ui.horizontal(|ui| {
        if p.patch != Patch::None || p.tail == Tail::Tuft {
            color(ui, "Markings", &mut p.patch_color);
        }
        if p.extra != Extra::None {
            color(ui, "Extra", &mut p.extra_color);
        }
    });
}

/// The look without face and pose: the same hero in every panel.
pub fn person_look(ui: &mut Ui, c: &mut CharSpec, id: &str) -> bool {
    let before = c.clone();
    let key = |n: &str| format!("{id}{n}");
    let mut kind = c.pet.as_ref().map_or(0, |p| if p.human { 2 } else { 1 });
    if pick(
        ui,
        &key("being"),
        tr("Who"),
        &[
            (0, tr("Human")),
            (1, tr("Animal")),
            (2, tr("Animal on a human body")),
        ],
        &mut kind,
    ) {
        c.pet = (kind > 0).then(|| crate::pets::Pet {
            human: kind == 2,
            ..c.pet
                .clone()
                .unwrap_or_else(|| crate::pets::cast()[0].1.clone())
        });
        c.hair = if kind > 0 {
            assets::Hair::Bald
        } else {
            assets::Hair::Short
        };
    }
    super::widgets::tick(ui, &mut c.outline, tr("Outlines only"))
        .on_hover_text(tr("Black lines on white, as in a colouring book"));
    if c.outline {
        super::widgets::tick(ui, &mut c.ink, tr("Dark hair and clothes stay black"))
            .on_hover_text(tr("As in manga, with ink"));
    }
    super::widgets::tick(ui, &mut c.rim, tr("White rim"))
        .on_hover_text(tr("Parts a dark figure from a dark background"));
    slider(ui, "line thickness", &mut c.line, 0.4..=1.6, "");
    pick(ui, &key("eyes"), tr("Eyes"), assets::Eyes::ALL, &mut c.eyes);
    if c.eyes == assets::Eyes::Big {
        color(ui, "Eye colour", &mut c.iris);
    }
    if let Some(p) = &mut c.pet {
        pet_look(ui, p, id);
        if !p.human {
            super::widgets::tick(ui, &mut c.glasses, tr("Glasses"));
            return *c != before;
        }
    }
    pick(ui, &key("hair"), tr("Hair"), assets::Hair::ALL, &mut c.hair);
    pick(
        ui,
        &key("clothes"),
        tr("Clothes"),
        assets::Outfit::ALL,
        &mut c.outfit,
    );
    if c.pet.is_none() {
        ui.horizontal(|ui| {
            ui.label(tr("Skin"));
            for s in assets::SKINS {
                let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                ui.painter().circle(
                    r.center(),
                    11.0,
                    Color32::from_rgb(s[0], s[1], s[2]),
                    Stroke::new(
                        if c.skin == s { 2.5 } else { 1.0 },
                        if c.skin == s {
                            theme::accent()
                        } else {
                            theme::muted()
                        },
                    ),
                );
                if resp.on_hover_text(tr("Skin colour")).clicked() {
                    c.skin = s;
                }
            }
        });
    }
    ui.horizontal(|ui| {
        color(ui, "Hair", &mut c.hair_color);
        color(ui, "Shirt", &mut c.top);
        color(ui, "Trousers", &mut c.bottom);
    });
    ui.horizontal(|ui| {
        if c.pet.is_none() {
            super::widgets::tick(ui, &mut c.beard, tr("Beard"));
        }
        super::widgets::tick(ui, &mut c.glasses, tr("Glasses"));
    });
    *c != before
}

/// A picture of letters for a card.
fn letters_picture(l: &Letters) -> (Vec<Object>, P) {
    let far = l.obj.deco.depth_size.min(l.size[1]) + 6.0;
    let room = [l.size[0] + far * 2.0, l.size[1] * 1.3 + far];
    (
        vec![Object::new(
            "",
            [room[0] / 2.0, room[1] / 2.0],
            l.size,
            Kind::Text(l.obj.clone()),
        )],
        room,
    )
}
