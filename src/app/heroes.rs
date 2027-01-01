//! The window of a hero card and the saved characters in the left panel.
use super::side::{person_look, person_picture};
use super::widgets::{chip, main_button, section};
use super::*;
use crate::assets::Face;
use crate::export;
use crate::hero::{FACES, Hero, OUTFITS, POWERS, Power};
use egui::{RichText, Ui, vec2};

/// The card being filled in.
pub struct Card {
    pub hero: Hero,
    /// The name under which it is saved, and what is saved.
    old: Option<String>,
    was: Option<Hero>,
    /// A new card as it was opened. Closed without a change, it is not saved.
    blank: Option<Hero>,
    /// The look shown for changes: 0 is the main one, the next are the outfits.
    wear: usize,
    shown: Option<(Hero, TextureHandle)>,
    changed: f64,
}

/// What to do after the window has been drawn.
enum Act {
    Place,
    Page,
    Picture,
}

impl App {
    /// Opens the card of a saved character, or a new one for this look.
    pub(super) fn open_card(&mut self, saved: Option<usize>, look: &CharSpec, name: &str) {
        let one = saved.and_then(|i| self.library.people.get(i)).cloned();
        self.look_for = None;
        let hero = (one.clone()).unwrap_or_else(|| Hero::new(name.trim(), look.clone()));
        self.card = Some(Card {
            old: one.as_ref().map(|h| h.name.clone()),
            blank: one.is_none().then(|| hero.clone()),
            hero,
            was: one,
            wear: 0,
            shown: None,
            changed: 0.0,
        });
    }

    /// Saves the card when something in it changed. False when it could not be written.
    fn keep_card(&mut self, c: &mut Card) -> bool {
        if c.was.as_ref() == Some(&c.hero) {
            return true;
        }
        let mut name = c.hero.name.trim().to_string();
        if name.is_empty() {
            name = tr("My hero").into();
        }
        // Two heroes under one name would be mixed up, so the other one gets a number.
        let taken = |n: &str| {
            c.old.as_deref() != Some(n) && self.library.people.iter().any(|p| p.name == n)
        };
        if taken(&name) {
            name = (2..)
                .map(|n| format!("{name} {n}"))
                .find(|n| !taken(n))
                .unwrap_or(name);
        }
        c.hero.name = name.clone();
        c.hero.powers.retain(|p| !p.name.trim().is_empty());
        if let Some(was) = &c.was {
            c.hero.remember(was);
        }
        match self.library.put_hero(c.old.as_deref(), c.hero.clone()) {
            Ok(()) => {
                c.old = Some(name.clone());
                c.was = Some(c.hero.clone());
                self.say(tf("The card of {name} is saved", &[&name]));
                true
            }
            Err(e) => {
                self.fail(tf(
                    "Could not save the character: {e:#}",
                    &[&format!("{:#}", e)],
                ));
                false
            }
        }
    }

    /// Saves what was written on an open card before the comic is closed.
    pub(super) fn keep_open_card(&mut self) {
        if let Some(mut c) = self.card.take()
            && c.blank.as_ref() != Some(&c.hero)
            && !self.keep_card(&mut c)
        {
            self.card = Some(c);
        }
    }

    pub(super) fn card_window(&mut self, ctx: &Context) {
        let Some(mut card) = self.card.take() else {
            return;
        };
        let mut act = None;
        let mut done = false;
        let open = super::dialogs::dialog(ctx, "Hero card", 880.0, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    self.card_picture(ui, &mut card);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add(main_button("Place in the panel")).clicked() {
                            act = Some(Act::Place);
                        }
                        done = ui
                            .button(tr("Done"))
                            .on_hover_text(tr("Saves the card. Closing the window saves it too"))
                            .clicked();
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .button(tr("Card as a page"))
                            .on_hover_text(tr("Adds the card after this page. Everything on it can be moved and changed"))
                            .clicked()
                        {
                            act = Some(Act::Page);
                        }
                        if ui
                            .button(tr("Save a picture…"))
                            .on_hover_text(tr("A PNG file to show or print"))
                            .clicked()
                        {
                            act = Some(Act::Picture);
                        }
                    });
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 8.0);
                    self.card_form(ui, &mut card);
                });
            });
        });
        match act {
            None if open && !done => {
                self.card = Some(card);
                return;
            }
            Some(Act::Picture) => {
                if self.keep_card(&mut card) {
                    self.save_card(&card.hero);
                }
                self.card = Some(card);
                return;
            }
            // Nobody asked to save a card that was only looked at.
            None if !done && card.blank.as_ref() == Some(&card.hero) => return,
            _ => {}
        }
        if !self.keep_card(&mut card) {
            // What was written must not get lost with the window.
            self.card = Some(card);
            return;
        }
        match act {
            Some(Act::Place) => self.add_person(card.hero.wearing(card.wear).clone(), None),
            Some(Act::Page) => {
                self.leave_pattern();
                let like = (self.project.pages.iter()).find(|p| p.kind == PageKind::Print);
                let page = like.map_or_else(|| card.hero.page(), |p| card.hero.page_like(p));
                self.project.pages.insert(self.page + 1, page);
                self.go_to(self.page + 1);
            }
            _ => {}
        }
    }

    fn save_card(&mut self, h: &Hero) {
        let name = format!("{}.png", file_name(&h.name));
        let Some(mut p) = ask(|| {
            rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .set_file_name(name)
                .save_file()
        }) else {
            return;
        };
        if p.extension().is_none() {
            p.set_extension("png");
        }
        match export::png(&p, &h.page(), &self.store, 300.0, false) {
            Ok(()) => self.say(tf("Saved {}", &[&p.display()])),
            Err(e) => self.fail(format!("{e:#}")),
        }
    }

    fn card_picture(&mut self, ui: &mut Ui, card: &mut Card) {
        let now = ui.input(|i| i.time);
        let (r, _) = ui.allocate_exact_size(vec2(330.0, 462.0), egui::Sense::hover());
        if card.shown.as_ref().is_none_or(|s| s.0 != card.hero) {
            // While somebody types, the picture waits for a pause.
            let first = card.shown.is_none();
            if first || now - card.changed > 0.3 {
                let p = card.hero.page();
                let scale = 330.0 * ui.pixels_per_point().max(1.0) / p.w;
                if let Ok(pm) = self.store.render(&p, p.trim(), scale, false) {
                    let img = egui::ColorImage::from_rgba_premultiplied(
                        [pm.width() as usize, pm.height() as usize],
                        pm.data(),
                    );
                    let t = ui.load_texture("hero-card", img, Default::default());
                    card.shown = Some((card.hero.clone(), t));
                }
            } else {
                ui.request_repaint_after_secs(0.32);
            }
        }
        if let Some((_, t)) = &card.shown {
            egui::Image::new(t).paint_at(ui, r);
        }
        ui.painter().rect_stroke(
            r,
            0,
            egui::Stroke::new(1.0, theme::line()),
            egui::StrokeKind::Outside,
        );
    }

    fn card_form(&mut self, ui: &mut Ui, card: &mut Card) {
        let before = card.hero.clone();
        let h = &mut card.hero;
        let wide = ui.available_width();
        ui.add(
            egui::TextEdit::singleline(&mut h.name)
                .hint_text(tr("Name of the hero"))
                .font(egui::FontId::proportional(18.0))
                .desired_width(wide),
        );
        ui.add(
            egui::TextEdit::singleline(&mut h.motto)
                .hint_text(tr(
                    "A line under the name, for example a nickname or a saying",
                ))
                .desired_width(wide),
        );
        ui.add(
            egui::TextEdit::multiline(&mut h.about)
                .hint_text(tr("Who is it? Where do they come from, what do they like, what are they afraid of?"))
                .desired_rows(4)
                .desired_width(wide),
        );

        section(ui, "Powers");
        let mut gone = None;
        for (i, p) in h.powers.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut p.name)
                        .id_salt(("power", i))
                        .hint_text(tr("For example: talks to cats"))
                        .desired_width(wide - 190.0),
                );
                for n in 1..=5 {
                    let (r, resp) = ui.allocate_exact_size(vec2(20.0, 24.0), egui::Sense::click());
                    let resp = resp.on_hover_text(tr("How strong it is"));
                    resp.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::Button,
                            true,
                            p.level >= n,
                            n.to_string(),
                        )
                    });
                    ui.painter().rect_filled(
                        r.shrink2(vec2(2.0, 5.0)),
                        2,
                        if p.level >= n {
                            theme::accent()
                        } else {
                            theme::line()
                        },
                    );
                    if resp.clicked() {
                        p.level = n;
                    }
                }
                if super::widgets::glyph_button(ui, super::widgets::Glyph::Close, tr("Remove"))
                    .clicked()
                {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            h.powers.remove(i);
        }
        if ui
            .add_enabled(
                h.powers.len() < POWERS,
                egui::Button::new(tr("Add a power")),
            )
            .clicked()
        {
            h.powers.push(Power::default());
        }

        section(ui, "Looks");
        let mut gone = None;
        let count = h.outfits.len();
        ui.horizontal_wrapped(|ui| {
            for i in 0..=count {
                let c = card.hero.wearing(i).clone();
                let name = match i.checked_sub(1) {
                    None => tr("Main").to_string(),
                    Some(k) => card.hero.outfits[k].0.clone(),
                };
                let t = self.thumb(ui.ctx(), &format!("mine {c:?}"), || person_picture(&c));
                let r =
                    super::widgets::card(ui, vec2(74.0, 118.0), t.as_ref(), &name, card.wear == i);
                if r.clicked() {
                    card.wear = i;
                }
            }
        });
        let h = &mut card.hero;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(count < OUTFITS, egui::Button::new(tr("New outfit")))
                .on_hover_text(tr("The same character in other clothes"))
                .clicked()
            {
                let look = h.wearing(card.wear).clone();
                h.outfits.push((h.next_outfit(), look));
                card.wear = count + 1;
            }
            if let Some(k) = card.wear.checked_sub(1)
                && let Some(o) = h.outfits.get_mut(k)
            {
                ui.add(
                    egui::TextEdit::singleline(&mut o.0)
                        .hint_text(tr("Name of the outfit"))
                        .desired_width(140.0),
                );
                if ui.button(tr("Remove the outfit")).clicked() {
                    gone = Some(k);
                }
            }
        });
        if let Some(k) = gone {
            h.outfits.remove(k);
        }
        card.wear = card.wear.min(h.outfits.len());
        let c = match card.wear.checked_sub(1) {
            Some(k) => &mut h.outfits[k].1,
            None => &mut h.look,
        };
        super::widgets::fold(ui, "Looks and clothes", false, |ui| {
            person_look(ui, c, "card")
        });

        section(ui, "Faces on the card");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for (f, name) in Face::ALL {
                let on = h.faces.iter().position(|x| x == f);
                if chip(ui, on.is_some(), tr(name)).clicked() {
                    match on {
                        Some(i) => {
                            h.faces.remove(i);
                        }
                        None => {
                            // The newest choice replaces the oldest one.
                            if h.faces.len() >= FACES {
                                h.faces.remove(0);
                            }
                            h.faces.push(*f);
                        }
                    }
                }
            }
        });
        ui.label(
            RichText::new(tf("Up to {n} faces", &[&FACES]))
                .size(12.0)
                .color(theme::muted()),
        );
        ui.add_space(10.0);
        if *h != before {
            card.changed = ui.input(|i| i.time);
        }
    }

    /// For a character on the page: its other outfits and the way to its card.
    pub(super) fn hero_part(&mut self, ui: &mut Ui, c: &mut CharSpec) {
        let saved = self.library.hero_in(c);
        if let Some((i, now)) = saved {
            let h = self.library.people[i].clone();
            if !h.outfits.is_empty() || now.is_none() {
                section(ui, "Outfit");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    for k in 0..=h.outfits.len() {
                        let name = k
                            .checked_sub(1)
                            .map_or(tr("Main"), |k| h.outfits[k].0.as_str());
                        if chip(ui, Some(k) == now, name).clicked() {
                            *c = c.posed_as(h.wearing(k));
                        }
                    }
                });
            }
        }
        let name = self.placed_name.clone();
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Hero card…"))
                .on_hover_text(tr("Name, story, powers and outfits of this character"))
                .clicked()
            {
                self.open_card(saved.map(|s| s.0), c, &name);
            }
            // Another look of a hero who already has a card.
            if saved.is_none() && !self.library.people.is_empty() {
                ui.menu_button(tr("Add as an outfit of…"), |ui| {
                    let all: Vec<String> =
                        self.library.people.iter().map(|h| h.name.clone()).collect();
                    for (i, n) in all.iter().enumerate() {
                        let full = self.library.people[i].outfits.len() >= OUTFITS;
                        if ui.add_enabled(!full, egui::Button::new(n)).clicked() {
                            self.open_card(Some(i), c, "");
                            if let Some(card) = &mut self.card {
                                let k = card.hero.outfits.len();
                                let name = card.hero.next_outfit();
                                card.hero.outfits.push((name, c.clone()));
                                card.wear = k + 1;
                            }
                            ui.close();
                        }
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_keeps_its_hero_under_a_name_of_its_own() {
        let dir = std::env::temp_dir().join(format!("kadrino-card-{}", std::process::id()));
        let mut a = App::new(&Context::default(), None);
        a.library = Library::at(Some(dir.clone()));
        let look = assets::cast()[0].1.clone();
        for want in ["Zoe", "Zoe 2"] {
            a.open_card(None, &look, "Zoe");
            let mut c = a.card.take().unwrap();
            assert!(a.keep_card(&mut c));
            assert_eq!(c.hero.name, want);
        }
        // A saved card changes in its place, also with a new name.
        a.open_card(Some(1), &look, "");
        let mut c = a.card.take().unwrap();
        assert_eq!(c.hero.name, "Zoe");
        c.hero.name = "Zoe the Great".into();
        c.hero.powers = vec![Power::default()];
        assert!(a.keep_card(&mut c));
        assert!(a.library.people.len() == 2 && a.library.people[1].name == "Zoe the Great");
        assert!(a.library.people[1].powers.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_card_only_looked_at_is_not_saved_and_a_written_one_is_not_lost() {
        let dir = std::env::temp_dir().join(format!("kadrino-blank-{}", std::process::id()));
        let mut a = App::new(&Context::default(), None);
        a.library = Library::at(Some(dir.clone()));
        let look = assets::cast()[0].1.clone();
        a.open_card(None, &look, "");
        a.keep_open_card();
        assert!(a.card.is_none() && a.library.people.is_empty());
        a.open_card(None, &look, "");
        a.card.as_mut().unwrap().hero.about = "Likes the rain".into();
        a.keep_open_card();
        assert!(a.card.is_none() && a.library.people.len() == 1);
        // Two outfits never have the same name, also after one in the middle is removed.
        let mut h = a.library.people[0].clone();
        for _ in 0..3 {
            h.outfits.push((h.next_outfit(), look.clone()));
        }
        h.outfits.remove(0);
        h.outfits.push((h.next_outfit(), look.clone()));
        let names: std::collections::BTreeSet<_> = h.outfits.iter().map(|o| &o.0).collect();
        assert_eq!(names.len(), 3);
        // The card takes the size of the comic.
        let like = Page::print("", 210.0, 297.0);
        let p = h.page_like(&like);
        assert_eq!((p.w, p.h, p.bleed), (like.w, like.h, like.bleed));
        assert!((p.objects.iter()).all(|o| o.pos[0] < p.w && o.pos[1] < p.h && o.pos[1] > 0.0));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
