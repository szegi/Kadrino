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
    ("Save", "file", "Ctrl+S", |a, _| {
        a.save(false);
    }),
    ("Save as…", "file copy", "", |a, _| {
        a.save(true);
    }),
    ("Open the sample comic", "demo example", "", |a, _| {
        a.leave(AfterSave::Start(2))
    }),
    ("Import images or fonts…", "file picture", "", |a, _| {
        a.pick_files()
    }),
    (
        "Export…",
        "pdf jpg png print webtoon save picture",
        "Ctrl+E",
        |a, _| a.open_export(),
    ),
    (
        "Copy the page as a picture",
        "clipboard send",
        "Ctrl+Shift+C",
        |a, c| a.copy_page(c),
    ),
    ("Paste", "clipboard insert", "Ctrl+V", |a, c| {
        a.paste_from(c, super::paste::Place::Auto)
    }),
    (
        "Paste and replace",
        "clipboard swap",
        "Ctrl+Shift+R",
        |a, c| a.paste_from(c, super::paste::Place::Swap),
    ),
    ("New project", "start", "Ctrl+N", |a, _| a.start = true),
    ("Open…", "file", "Ctrl+O", |a, _| a.leave(AfterSave::Open)),
    ("Check before publishing", "errors problems", "", |a, _| {
        a.issues = Some(crate::export::check(&a.project, &a.store))
    }),
    ("Phone preview", "mobile webtoon scroll", "", |a, _| {
        a.phone.open = true
    }),
    ("Undo", "back", "Ctrl+Z", |a, _| a.step_history(true)),
    ("Redo", "forward", "Ctrl+Y", |a, _| a.step_history(false)),
    (
        "Page settings",
        "format size colour margin numbers manga",
        "",
        |a, _| a.show_page(),
    ),
    ("Add page", "new", "", |a, _| a.add_page()),
    ("Add page without panels", "empty cover", "", |a, _| {
        a.add_bare_page()
    }),
    ("Add Webtoon strip", "new page scroll", "", |a, _| {
        a.add_strip()
    }),
    ("Move page earlier", "order", "", |a, _| a.shift_page(false)),
    ("Move page later", "order", "", |a, _| a.shift_page(true)),
    ("Delete page", "remove", "", |a, _| a.delete_page()),
    ("Add spread", "two pages wide", "", |a, _| a.add_spread()),
    ("Duplicate page", "copy", "", |a, _| a.duplicate_page()),
    (
        "Duplicate as worksheet",
        "school empty balloons",
        "",
        |a, _| a.worksheet(),
    ),
    (
        "Make a strip from these pages…",
        "webtoon scroll",
        "",
        |a, _| a.show_webtoon = true,
    ),
    ("Whole page", "fit zoom", "F", |a, _| a.view.fit = true),
    ("Hide panels", "more room full", "P", |a, _| {
        a.roomy = !a.roomy;
        a.view.fit |= a.view.fitted;
    }),
    ("Guides", "lines margin", "", |a, _| a.guides = !a.guides),
    ("Snapping", "guides align edges", "", |a, _| {
        a.snap = !a.snap
    }),
    (
        "Larger text and buttons",
        "size zoom interface",
        "",
        |_, c| c.set_zoom_factor(((c.zoom_factor() + 0.1) * 10.0).round() / 10.0),
    ),
    (
        "Smaller text and buttons",
        "size zoom interface",
        "",
        |_, c| c.set_zoom_factor(((c.zoom_factor() - 0.1) * 10.0).round() / 10.0),
    ),
    ("Language: English", "translation", "", |a, _| {
        a.set_language(i18n::Lang::English)
    }),
    ("Language: Polish", "translation", "", |a, _| {
        a.set_language(i18n::Lang::Polish)
    }),
    ("Shades of grey", "colour black white", "G", |a, _| {
        a.grey = !a.grey;
        a.drawn = None;
    }),
    ("Light window", "theme bright day", "", |a, c| {
        a.set_look(c, Look::Light)
    }),
    ("Dark window", "theme night black", "", |a, c| {
        a.set_look(c, Look::Dark)
    }),
    ("Window as the system", "theme light dark", "", |a, c| {
        a.set_look(c, Look::System)
    }),
    ("Clear outlines", "contrast frame", "", |a, c| {
        let on = !a.edges;
        a.set_edges(c, on);
    }),
    (
        "3D figures",
        "mannequin pose solid cube box model",
        "",
        |a, _| {
            a.open_tab(Tab::Elements);
            a.search.clear();
            a.cat = super::side::SOLIDS;
        },
    ),
    (
        "New pattern without seams",
        "tile repeat wrap texture seamless",
        "",
        |a, _| a.new_pattern(),
    ),
    (
        "Symmetry",
        "mirror reflection axis left right",
        "",
        |a, _| a.turn_on(crate::draw::Mirror::Sides),
    ),
    (
        "Snowflake symmetry",
        "mirror around star axis mandala",
        "",
        |a, _| a.turn_on(crate::draw::Mirror::Snow),
    ),
    (
        "Draw a wall",
        "brick stone castle things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Brick),
    ),
    (
        "Draw a forest",
        "trees wood nature things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Leafy),
    ),
    (
        "Draw a crowd",
        "people audience mob things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Crowd),
    ),
    ("Draw a chain", "links rope things brush", "", |a, _| {
        a.take_thing(crate::things::What::Chain)
    }),
    (
        "Draw a street",
        "houses town city buildings things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Town),
    ),
    (
        "Draw a road",
        "street asphalt highway things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Road),
    ),
    (
        "Draw a railway",
        "train tracks rails things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Rails),
    ),
    ("Draw a river", "water stream things brush", "", |a, _| {
        a.take_thing(crate::things::What::River)
    }),
    ("Draw a fire", "flames burn things brush", "", |a, _| {
        a.take_thing(crate::things::What::Flames)
    }),
    (
        "Draw a grey crowd",
        "manga faceless people shadow dark mob things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Gray),
    ),
    (
        "Draw an army",
        "soldiers knights war spears things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Army),
    ),
    (
        "Draw lightning",
        "bolt electricity storm things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Bolt),
    ),
    (
        "Draw cherry petals",
        "sakura flowers manga things brush",
        "",
        |a, _| a.take_thing(crate::things::What::Petals),
    ),
    (
        "Make a brush of selected things",
        "own custom characters drawings crowd things brush",
        "",
        |a, _| a.brush_of_picked(),
    ),
    (
        "Draw a crowd of my characters",
        "own people heroes cast things brush",
        "",
        |a, _| a.brush_of_cast(),
    ),
    ("Eraser", "rub out remove line", "E", |a, _| {
        a.open_tab(Tab::Draw);
        a.brush.tool = Tool::Eraser;
    }),
    ("Bucket", "fill colour pour paint", "", |a, _| {
        a.open_tab(Tab::Draw);
        a.brush.tool = Tool::Bucket;
    }),
    ("Knife", "cut split panel", "N", |a, _| {
        a.open_tab(Tab::Panels);
        a.tool = PanelTool::Knife;
    }),
    ("Points", "bend curve arc edge bezier", "", |a, _| {
        a.open_tab(Tab::Panels);
        a.tool = PanelTool::Points;
    }),
    (
        "Stamps",
        "edge border shape press cloud drip torn",
        "",
        |a, _| {
            a.open_tab(Tab::Panels);
            a.tool = PanelTool::Stamp;
        },
    ),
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
    ("Text along a drawn line", "path curve write", "", |a, _| {
        a.take_line_pen(LinePen::NewText)
    }),
    ("Meme text, top and bottom", "letters", "", |a, _| {
        a.add_meme_text()
    }),
    ("Draw your own balloon", "speech outline", "", |a, _| {
        a.open_tab(Tab::Bubbles);
        a.bubble_pen = true;
    }),
    (
        "Aim the tails at characters",
        "balloon mouth",
        "",
        |a, _| a.aim_all(),
    ),
    (
        "Search online",
        "internet pictures download",
        "W",
        |a, _| {
            a.open_tab(Tab::Online);
            a.online.shown = OnlineView::Search;
        },
    ),
    (
        "Sources of pictures",
        "internet turn off licence",
        "",
        |a, _| {
            a.open_tab(Tab::Online);
            a.online.shown = OnlineView::Sources;
        },
    ),
    ("Save the licence list…", "credits authors", "", |a, _| {
        a.save_licenses()
    }),
    ("Quit", "close exit end", "", |_, c| {
        c.send_viewport_cmd(egui::ViewportCommand::Close)
    }),
    ("Help", "keys shortcuts", "", |a, _| a.show_help = true),
];

fn kind(a: &App, f: fn(&Kind) -> bool) -> bool {
    a.object
        .and_then(|id| a.page().object(id))
        .is_some_and(|o| f(&o.kind))
}
fn any(a: &App) -> bool {
    a.object.is_some()
}
fn replace(a: &mut App, t: Tab) {
    a.open_tab(t);
    a.swap = true;
}

type When = fn(&App) -> bool;

/// What can be done with the selected thing; only commands that fit it are on the list.
const PICKED: &[(&str, &str, &str, When, Act)] = &[
    (
        "Edit text",
        "write words balloon",
        "Enter",
        |a| kind(a, |k| matches!(k, Kind::Bubble(_) | Kind::Text(_))),
        |a, _| a.editing = a.object,
    ),
    (
        "Face and pose",
        "look emotion character",
        "Enter",
        |a| (a.object.and_then(|id| a.page().object(id))).is_some_and(Object::is_person),
        |a, _| a.look_for = a.object,
    ),
    (
        "Pose by hand",
        "arms legs head joints move bend free",
        "",
        |a| {
            a.object
                .and_then(|id| a.page().object(id))
                .is_some_and(|o| o.has_joints())
        },
        |a, _| {
            if let Some(id) = a.object {
                a.toggle_posing(id);
            }
        },
    ),
    (
        "3D version",
        "space turn solid three dimensions character",
        "",
        |a| kind(a, |k| matches!(k, Kind::Character(_))),
        |a, _| {
            if let Some(id) = a.object {
                a.change_space(id);
            }
        },
    ),
    (
        "Flat character",
        "back drawing 3D",
        "",
        |a| kind(a, |k| matches!(k, Kind::Solid(s) if s.who.is_some())),
        |a, _| {
            if let Some(id) = a.object {
                a.change_space(id);
            }
        },
    ),
    (
        "Replace…",
        "swap change",
        "",
        |a| kind(a, |k| matches!(k, Kind::Character(_))),
        |a, _| replace(a, Tab::People),
    ),
    (
        "Replace…",
        "swap change",
        "",
        |a| kind(a, |k| matches!(k, Kind::Image(_))),
        |a, _| replace(a, Tab::Elements),
    ),
    (
        "Change the look…",
        "balloon style swap replace",
        "",
        |a| kind(a, |k| matches!(k, Kind::Bubble(_))),
        |a, _| replace(a, Tab::Bubbles),
    ),
    (
        "Correct with points",
        "line stroke node shape thickness vector",
        "",
        |a| {
            kind(
                a,
                |k| matches!(k, Kind::Stroke(s) if s.area.is_empty() && s.pts.len() > 1),
            )
        },
        |a, _| {
            if let Some(id) = a.object {
                a.toggle_nodes(id);
            }
        },
    ),
    (
        "Along a drawn line",
        "path curve text picture repeat",
        "",
        |a| kind(a, |k| matches!(k, Kind::Text(_) | Kind::Image(_))),
        |a, _| {
            if let Some(id) = a.object {
                a.take_line_pen(LinePen::For(id));
            }
        },
    ),
    (
        "Change the look…",
        "text letters style swap replace",
        "",
        |a| kind(a, |k| matches!(k, Kind::Text(_))),
        |a, _| {
            a.text_part = 1;
            replace(a, Tab::Text);
        },
    ),
    (
        "Press against the panel’s border",
        "balloon edge flat stick",
        "",
        |a| kind(a, |k| matches!(k, Kind::Bubble(_))),
        |a, _| a.press_balloon(),
    ),
    (
        "Speaker outside the panel",
        "balloon tail off",
        "",
        |a| kind(a, |k| matches!(k, Kind::Bubble(b) if b.shape.has_tail())),
        |a, _| a.speaker_away(),
    ),
    ("Duplicate", "copy", "Ctrl+D", any, |a, _| {
        a.duplicate_all(&a.picked_objects(), 5.0)
    }),
    (
        "Mirror",
        "flip turn",
        "",
        |a| kind(a, |k| !matches!(k, Kind::Bubble(_) | Kind::Text(_))),
        |a, _| a.mirror(),
    ),
    ("Delete", "remove", "Delete", any, |a, _| {
        a.delete_selection()
    }),
    ("Bring to front", "above order", "]", any, |a, _| {
        a.raise(&a.picked(), true)
    }),
    ("Send to back", "below order", "[", any, |a, _| {
        a.raise(&a.picked(), false)
    }),
    (
        "New panel after this one",
        "add beside",
        "",
        |a| !any(a) && a.panels.len() == 1,
        |a, _| a.insert_panel(a.panels[0], true),
    ),
    (
        "New panel before this one",
        "add beside",
        "",
        |a| !any(a) && a.panels.len() == 1,
        |a, _| a.insert_panel(a.panels[0], false),
    ),
    (
        "Delete panel",
        "remove",
        "Delete",
        |a| !any(a) && !a.panels.is_empty(),
        |a, _| {
            a.open_tab(Tab::Panels);
            a.delete_selection();
        },
    ),
];

impl App {
    pub fn palette_window(&mut self, ctx: &Context) {
        let Some(mut pal) = self.palette.take() else {
            return;
        };
        // Tabs and pages first, then the commands, each with words to find it by.
        let mut list: Vec<(String, String, String, usize)> = vec![];
        let keys = |k: &str| {
            k.replace(
                "Ctrl",
                if cfg!(target_os = "macos") {
                    "Cmd"
                } else {
                    "Ctrl"
                },
            )
        };
        for (i, (name, words, key, when, _)) in PICKED.iter().enumerate() {
            if when(self) {
                list.push((
                    tr(name).into(),
                    format!("{name} {words} {}", tr(words)),
                    keys(key),
                    3000 + i,
                ));
            }
        }
        for (i, (name, words, key, _)) in COMMANDS.iter().enumerate() {
            list.push((
                tr(name).into(),
                format!("{name} {words} {}", tr(words)),
                keys(key),
                i,
            ));
        }
        for (i, (t, name)) in Tab::ALL.iter().enumerate() {
            list.push((
                tf("Tab: {}", &[&tr(name)]),
                format!("tab {name}"),
                t.key().name().into(),
                1000 + i,
            ));
        }
        for (i, p) in self
            .project
            .pages
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.page)
        {
            list.push((
                tf("Go to page {}: {}", &[&(i + 1), &p.name]),
                "page".into(),
                String::new(),
                2000 + i,
            ));
        }
        let mut pick = None;
        let id = egui::Id::unique("palette");
        let modal = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, 80.0)))
            .show(ctx, |ui| {
                ui.set_width(480.0);
                let (up, down, enter) = ui.input_mut(|i| {
                    (
                        i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                        i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                        i.key_pressed(Key::Enter),
                    )
                });
                let e = ui.add(
                    egui::TextEdit::singleline(&mut pal.find)
                        .id(id.with("find"))
                        .hint_text(tr("What do you want to do?"))
                        .font(FontId::proportional(16.0))
                        .desired_width(f32::INFINITY),
                );
                e.request_focus();
                if e.changed() {
                    pal.at = 0;
                }
                let q = i18n::plain(pal.find.trim());
                let words: Vec<&str> = q.split_whitespace().collect();
                list.retain(|l| {
                    words
                        .iter()
                        .all(|w| i18n::plain(&l.0).contains(w) || i18n::plain(&l.1).contains(w))
                });
                // The name itself matters more than the other words.
                list.sort_by_key(|l| {
                    (
                        !i18n::plain(&l.0).starts_with(&q),
                        !i18n::plain(&l.0).contains(&q),
                    )
                });
                // Before anything is typed: the selected thing, the commands used lately, then all of them.
                let mut heads: Vec<(usize, &str)> = vec![];
                if q.is_empty() {
                    let (mut mine, mut rest): (Vec<_>, Vec<_>) =
                        list.drain(..).partition(|l| l.3 >= 3000);
                    mine.truncate(5);
                    let mut used = vec![];
                    for name in &self.lately {
                        if let Some(i) = rest
                            .iter()
                            .position(|l| COMMANDS.get(l.3).is_some_and(|c| c.0 == *name))
                        {
                            used.push(rest.remove(i));
                        }
                    }
                    for (name, part) in [
                        ("For the selected thing", mine),
                        ("Used lately", used),
                        ("All commands", rest),
                    ] {
                        if !part.is_empty() {
                            heads.push((list.len(), name));
                            list.extend(part);
                        }
                    }
                    if heads.len() == 1 {
                        heads.clear();
                    }
                }
                let n = list.len();
                if n == 0 {
                    ui.label(tr("Nothing like that. Try another word."));
                    return;
                }
                pal.at = (pal.at.min(n - 1) + n + down as usize - (up as usize)) % n;
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .min_scrolled_height((n as f32 * 34.0).min(360.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, (name, _, key, what)) in list.iter().enumerate() {
                            if let Some(h) = heads.iter().find(|h| h.0 == i) {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new(tr(h.1))
                                            .size(12.0)
                                            .color(theme::muted()),
                                    );
                                });
                            }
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
            Some(n @ 3000..) => PICKED[n - 3000].4(self, ctx),
            Some(n @ 2000..) => self.go_to(n - 2000),
            Some(n @ 1000..) => self.open_tab(Tab::ALL[n - 1000].0),
            Some(n) => {
                self.lately.retain(|c| *c != COMMANDS[n].0);
                self.lately.insert(0, COMMANDS[n].0);
                self.lately.truncate(5);
                COMMANDS[n].3(self, ctx);
            }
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
        ui.painter().rect_filled(
            r,
            6,
            if on {
                theme::accent_soft()
            } else {
                theme::card()
            },
        );
    }
    let p = ui.painter();
    p.text(
        pos2(r.min.x + 10.0, r.center().y),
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
        pos2(r.max.x - 10.0, r.center().y),
        Align2::RIGHT_CENTER,
        key,
        FontId::proportional(12.0),
        theme::muted(),
    );
    resp
}

#[cfg(test)]
mod tests {
    /// Every command has its name in Polish too, unless it reads the same.
    #[test]
    fn names_are_translated() {
        for name in super::COMMANDS
            .iter()
            .map(|c| c.0)
            .chain(super::PICKED.iter().map(|c| c.0))
        {
            assert!(crate::i18n::polish(name).is_some(), "{name}");
        }
    }
}
