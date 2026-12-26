//! One field that finds every command (Ctrl+K).
use super::*;
use egui::{Align2, FontId, Sense, Ui, pos2, vec2};

#[derive(Default)]
pub struct Palette {
    find: String,
    at: usize,
}

type Act = fn(&mut App, &Context);

/// A name in the menu, more words to find it by, the key and what it does.
const COMMANDS: &[(&str, &str, &str, Act)] = &[
    ("New project", "start", "Ctrl+N", |a, _| a.start = true),
    ("Open…", "file", "Ctrl+O", |a, _| a.leave(AfterSave::Open)),
    ("Save", "file", "Ctrl+S", |a, _| {
        a.save(false);
    }),
    ("Save as…", "file copy", "", |a, _| {
        a.save(true);
    }),
    ("Open the sample comic", "demo example", "", |a, _| a.leave(AfterSave::Start(2))),
    ("Import images or fonts…", "file picture", "", |a, _| a.pick_files()),
    ("Export…", "pdf jpg png print webtoon save picture", "Ctrl+E", |a, _| a.open_export()),
    ("Copy the page as a picture", "clipboard send", "Ctrl+Shift+C", |a, c| a.copy_page(c)),
    ("Check before publishing", "errors problems", "", |a, _| a.issues = Some(crate::export::check(&a.project, &a.store))),
    ("Phone preview", "mobile webtoon scroll", "", |a, _| a.phone.open = true),
    ("Undo", "back", "Ctrl+Z", |a, _| a.step_history(true)),
    ("Redo", "forward", "Ctrl+Y", |a, _| a.step_history(false)),
    ("Page settings", "format size colour margin numbers manga", "", |a, _| a.show_page()),
    ("Add page", "new", "", |a, _| a.add_page()),
    ("Add page without panels", "empty cover", "", |a, _| a.add_bare_page()),
    ("Add Webtoon strip", "new page scroll", "", |a, _| a.add_strip()),
    ("Move page earlier", "order", "", |a, _| a.shift_page(false)),
    ("Move page later", "order", "", |a, _| a.shift_page(true)),
    ("Delete page", "remove", "", |a, _| a.delete_page()),
    ("Delete what is selected", "remove object panel", "Delete", |a, _| {
        if a.object.is_none() && a.panels.is_empty() {
            return a.say("Nothing is selected");
        }
        a.delete_selection();
    }),
    ("Duplicate what is selected", "copy object panel", "Ctrl+D", |a, _| {
        let all = a.picked_objects();
        if all.is_empty() {
            return a.say("Nothing is selected");
        }
        a.duplicate_all(&all, 5.0);
    }),
    ("Add spread", "two pages wide", "", |a, _| a.add_spread()),
    ("Duplicate page", "copy", "", |a, _| a.duplicate_page()),
    ("Duplicate as worksheet", "school empty balloons", "", |a, _| a.worksheet()),
    ("Make a strip from these pages…", "webtoon scroll", "", |a, _| a.show_webtoon = true),
    ("Whole page", "fit zoom", "F", |a, _| a.view.fit = true),
    ("More room", "hide panels full", "P", |a, _| {
        a.roomy = !a.roomy;
        a.view.fit |= a.view.fitted;
    }),
    ("Guides", "lines margin", "", |a, _| a.guides = !a.guides),
    ("Snapping", "guides align edges", "", |a, _| a.snap = !a.snap),
    ("Larger text and buttons", "size zoom interface", "", |_, c| c.set_zoom_factor(((c.zoom_factor() + 0.1) * 10.0).round() / 10.0)),
    ("Smaller text and buttons", "size zoom interface", "", |_, c| c.set_zoom_factor(((c.zoom_factor() - 0.1) * 10.0).round() / 10.0)),
    ("Language: English", "translation", "", |a, _| a.set_language(i18n::Lang::English)),
    ("Language: Polish", "translation", "", |a, _| a.set_language(i18n::Lang::Polish)),
    ("Shades of grey", "colour black white", "G", |a, _| {
        a.grey = !a.grey;
        a.drawn = None;
    }),
    ("Light window", "theme bright day", "", |a, c| a.set_look(c, Look::Light)),
    ("Dark window", "theme night black", "", |a, c| a.set_look(c, Look::Dark)),
    ("Window as the system", "theme light dark", "", |a, c| a.set_look(c, Look::System)),
    ("Clear outlines", "contrast frame", "", |a, c| {
        let on = !a.edges;
        a.set_edges(c, on);
    }),
    ("Knife", "cut split panel", "N", |a, _| {
        a.open_tab(Tab::Panels);
        a.tool = PanelTool::Knife;
    }),
    ("Points", "bend curve arc edge bezier", "", |a, _| {
        a.open_tab(Tab::Panels);
        a.tool = PanelTool::Points;
    }),
    ("New panel", "add frame draw", "", |a, _| {
        a.open_tab(Tab::Panels);
        a.tool = PanelTool::Add;
    }),
    ("Panels from letters", "word alphabet layout", "", |a, _| {
        a.open_tab(Tab::Panels);
        (a.letters, a.word_find) = (true, true);
    }),
    ("Add plain text", "write caption letters", "", |a, _| {
        a.open_tab(Tab::Text);
        a.accept_drop(Drop::Text, None);
    }),
    ("Meme text, top and bottom", "letters", "", |a, _| a.add_meme_text()),
    ("Draw your own balloon", "speech outline", "", |a, _| {
        a.open_tab(Tab::Bubbles);
        a.bubble_pen = true;
    }),
    ("Aim the tails at characters", "balloon mouth", "", |a, _| a.aim_all()),
    ("Search online", "internet pictures download", "W", |a, _| {
        a.open_tab(Tab::Online);
        a.online.shown = OnlineView::Search;
    }),
    ("Sources of pictures", "internet turn off licence", "", |a, _| {
        a.open_tab(Tab::Online);
        a.online.shown = OnlineView::Sources;
    }),
    ("Save the licence list…", "credits authors", "", |a, _| a.save_licenses()),
    ("Quit", "close exit end", "", |_, c| c.send_viewport_cmd(egui::ViewportCommand::Close)),
    ("Help", "keys shortcuts", "", |a, _| a.show_help = true),
];

impl App {
    pub fn palette_window(&mut self, ctx: &Context) {
        let Some(mut pal) = self.palette.take() else { return };
        // Tabs and pages first, then the commands, each with words to find it by.
        let mut list: Vec<(String, String, String, usize)> = vec![];
        for (i, (name, words, key, _)) in COMMANDS.iter().enumerate() {
            list.push((tr(name).into(), format!("{name} {words} {}", tr(words)), key.replace("Ctrl", if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }), i));
        }
        for (i, (t, name)) in Tab::ALL.iter().enumerate() {
            list.push((tf("Tab: {}", &[&tr(name)]), format!("tab {name}"), t.key().name().into(), 1000 + i));
        }
        for (i, p) in self.project.pages.iter().enumerate().filter(|(i, _)| *i != self.page) {
            list.push((tf("Go to page {}: {}", &[&(i + 1), &p.name]), "page".into(), String::new(), 2000 + i));
        }
        let mut pick = None;
        let id = egui::Id::unique("palette");
        let modal = egui::Modal::new(id).area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, 80.0))).show(ctx, |ui| {
            ui.set_width(480.0);
            let (up, down, enter) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::ArrowDown), i.key_pressed(Key::Enter)));
            let e = ui.add(egui::TextEdit::singleline(&mut pal.find).id(id.with("find")).hint_text(tr("What do you want to do?")).font(FontId::proportional(16.0)).desired_width(f32::INFINITY));
            e.request_focus();
            if e.changed() {
                pal.at = 0;
            }
            let q = i18n::plain(pal.find.trim());
            let words: Vec<&str> = q.split_whitespace().collect();
            list.retain(|l| words.iter().all(|w| i18n::plain(&l.0).contains(w) || i18n::plain(&l.1).contains(w)));
            // The name itself matters more than the other words.
            list.sort_by_key(|l| (!i18n::plain(&l.0).starts_with(&q), !i18n::plain(&l.0).contains(&q)));
            let n = list.len();
            if n == 0 {
                ui.label(tr("Nothing like that. Try another word."));
                return;
            }
            pal.at = (pal.at.min(n - 1) + n + down as usize - (up as usize)) % n;
            egui::ScrollArea::vertical().max_height(360.0).min_scrolled_height((n as f32 * 34.0).min(360.0)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (name, _, key, what)) in list.iter().enumerate() {
                    let r = row(ui, name, key, i == pal.at);
                    if i == pal.at && (up || down) {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() || (enter && i == pal.at) {
                        pick = Some(*what);
                    }
                }
            });
        });
        if pick.is_some() {
            // The command works on the page, so nothing may cover it.
            self.close_windows();
        }
        match pick {
            Some(n @ 2000..) => self.go_to(n - 2000),
            Some(n @ 1000..) => self.open_tab(Tab::ALL[n - 1000].0),
            Some(n) => COMMANDS[n].3(self, ctx),
            None if modal.should_close() => {}
            None => self.palette = Some(pal),
        }
        if self.palette.is_none() {
            ctx.memory_mut(|m| m.surrender_focus(id.with("find")));
        }
    }
}

fn row(ui: &mut Ui, name: &str, key: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on || resp.hovered() {
        ui.painter().rect_filled(r, 6, if on { theme::accent_soft() } else { theme::card() });
    }
    let p = ui.painter();
    p.text(pos2(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER, name, FontId::proportional(14.0), if on { theme::accent_text() } else { theme::ink() });
    p.text(pos2(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER, key, FontId::proportional(12.0), theme::muted());
    resp
}

#[cfg(test)]
mod tests {
    /// Every command has its name in Polish too, unless it reads the same.
    #[test]
    fn names_are_translated() {
        for (name, ..) in super::COMMANDS {
            assert!(crate::i18n::polish(name).is_some(), "{name}");
        }
    }
}
