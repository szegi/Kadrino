//! All texts of the comic in one list, with find and replace.
use super::widgets::section;
use super::*;
use egui::{RichText, Ui};

#[derive(Default)]
pub struct Texts {
    pub open: bool,
    find: String,
    put: String,
}

fn text_of(o: &Object) -> Option<&str> {
    match &o.kind {
        Kind::Bubble(b) => Some(&b.text.text),
        Kind::Text(t) => Some(&t.text.text),
        _ => None,
    }
}

fn set_text(o: &mut Object, s: String) {
    match &mut o.kind {
        Kind::Bubble(b) => b.text.text = s,
        Kind::Text(t) => t.text.text = s,
        _ => return,
    }
    refit(o);
}

/// Texts of a page in reading order.
fn in_order(p: &Page, rtl: bool) -> Vec<u64> {
    let mut out = vec![];
    let mut take = |mut v: Vec<&Object>| {
        v.retain(|o| text_of(o).is_some());
        v.sort_by(|a, b| a.pos[1].total_cmp(&b.pos[1]));
        out.extend(v.iter().map(|o| o.id));
    };
    for i in crate::convert::reading_order(&p.panels, rtl) {
        take(p.panels[i].objects().collect());
    }
    take(p.objects.iter().collect());
    out
}

/// Places where `find` occurs in the text, ignoring letter case.
fn spots(text: &str, find: &str) -> Vec<std::ops::Range<usize>> {
    let low = |c: char| c.to_lowercase().next().unwrap_or(c);
    let want: Vec<char> = find.chars().map(low).collect();
    let all: Vec<(usize, char)> = text.char_indices().collect();
    let (mut out, mut i) = (vec![], 0);
    while !want.is_empty() && i + want.len() <= all.len() {
        if all[i..i + want.len()]
            .iter()
            .zip(&want)
            .all(|(a, b)| low(a.1) == *b)
        {
            let end = i + want.len();
            out.push(all[i].0..all.get(end).map_or(text.len(), |e| e.0));
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// Replaces the text in all texts; returns the number of changed places.
pub fn replace(project: &mut Project, find: &str, put: &str) -> usize {
    if find.is_empty() {
        return 0;
    }
    let mut n = 0;
    for p in &mut project.pages {
        for id in in_order(p, false) {
            let Some(o) = p.object_mut(id) else { continue };
            let mut new = text_of(o).unwrap_or_default().to_string();
            let hits = spots(&new, find);
            if !hits.is_empty() {
                let was = geom::bbox(&o.corners());
                hits.iter()
                    .rev()
                    .for_each(|r| new.replace_range(r.clone(), put));
                set_text(o, new);
                aim::keep_in(p, id, was);
                n += hits.len();
            }
        }
    }
    n
}

/// Puts translations in; returns the number of changed texts and of rows that match nothing.
pub fn translate(project: &mut Project, rows: &[crate::lang::Row]) -> (usize, usize) {
    let mut found = std::collections::HashSet::new();
    let mut n = 0;
    for p in &mut project.pages {
        for id in in_order(p, false) {
            let Some(o) = p.object_mut(id) else { continue };
            let old = text_of(o).unwrap_or_default().to_string();
            // First the same text object, then the same wording, because the number may have changed.
            let Some(i) = rows
                .iter()
                .position(|r| r.id == id && r.text == old)
                .or_else(|| rows.iter().position(|r| r.text == old))
            else {
                continue;
            };
            found.insert(i);
            let was = geom::bbox(&o.corners());
            set_text(o, rows[i].new.clone());
            aim::keep_in(p, id, was);
            n += 1;
        }
    }
    (n, rows.len() - found.len())
}

impl App {
    fn save_sheet(&mut self) {
        let rtl = self.project.rtl;
        let rows: Vec<crate::lang::Row> = self
            .project
            .pages
            .iter()
            .flat_map(|p| {
                in_order(p, rtl).into_iter().filter_map(|id| {
                    Some(crate::lang::Row {
                        id,
                        page: p.name.clone(),
                        text: text_of(p.object(id)?)?.to_string(),
                        new: String::new(),
                    })
                })
            })
            .filter(|r| !r.text.trim().is_empty())
            .collect();
        if rows.is_empty() {
            return self.fail("There is no text on the pages yet");
        }
        let name = tf("{} translation.csv", &[&file_name(&self.project.name)]);
        let Some(path) = ask(|| {
            rfd::FileDialog::new()
                .add_filter(tr("CSV sheet"), &["csv"])
                .set_file_name(name)
                .save_file()
        }) else {
            return;
        };
        match std::fs::write(&path, crate::lang::write(&rows)) {
            Ok(()) => {
                self.say(tf("Saved {}", &[&path.display()]));
                self.export.saved = Some(path);
            }
            Err(e) => self.fail(tf("Could not save the sheet: {e}", &[&e])),
        }
    }

    fn load_sheet(&mut self) {
        let Some(path) = ask(|| {
            rfd::FileDialog::new()
                .add_filter(tr("CSV sheet"), &["csv", "txt"])
                .pick_file()
        }) else {
            return;
        };
        let rows = match std::fs::read(&path) {
            Ok(b) => crate::lang::read(&crate::lang::decode(&b)),
            Err(e) => return self.fail(tf("Could not read the sheet: {e}", &[&e])),
        };
        let Some(rows) = rows else {
            return self.fail("This is not a CSV sheet saved by this program");
        };
        // The new project does not overwrite the old one only if the old one is already on disk.
        if self.path.is_none() || self.unsaved() {
            return self.fail("Save the project first so this language version is not lost");
        }
        let (n, lost) = translate(&mut self.project, &rows);
        if n == 0 {
            return self.fail("No row of the sheet has a translation that matches this comic");
        }
        self.path = None;
        self.project.name += tr(" (translation)");
        let more = if lost > 0 {
            tf(". Rows without a match: {lost}", &[&lost])
        } else {
            String::new()
        };
        self.say(tf(
            "Texts translated: {n}{more}. Save this version under a new name",
            &[&n, &more],
        ));
    }

    pub fn texts_list(&mut self, ui: &mut Ui) {
        let w = ui.available_width() - 6.0;
        ui.add(
            egui::TextEdit::singleline(&mut self.texts.find)
                .hint_text(tr("Find"))
                .desired_width(w),
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.texts.put)
                .hint_text(tr("Replace with"))
                .desired_width(w),
        );
        let find = self.texts.find.clone();
        if ui
            .add_enabled(!find.is_empty(), egui::Button::new(tr("Replace all")))
            .clicked()
        {
            let n = replace(&mut self.project, &find, &self.texts.put.clone());
            self.say(if n == 0 {
                tr("No such text").into()
            } else {
                tf("Places replaced: {n}", &[&n])
            });
            if n > 0 {
                // The list now shows what was made.
                self.texts.find = std::mem::take(&mut self.texts.put);
            }
        }
        super::widgets::part(ui, tr("Translation into another language"), |ui| {
            ui.label(RichText::new(tr("Save the sheet, type the translations in the last column and load it back. This makes a separate project and leaves this one unchanged.")).size(12.0).color(theme::muted()));
            ui.horizontal(|ui| {
                if ui.button(tr("Save sheet…")).clicked() {
                    self.save_sheet();
                }
                if ui.button(tr("Load sheet…")).clicked() {
                    self.load_sheet();
                }
            });
        });
        let rtl = self.project.rtl;
        let (mut go, mut any) = (None, false);
        for (i, p) in self.project.pages.iter_mut().enumerate() {
            let ids: Vec<u64> = in_order(p, rtl)
                .into_iter()
                .filter(|id| {
                    p.object(*id)
                        .and_then(text_of)
                        .is_some_and(|t| find.is_empty() || !spots(t, &find).is_empty())
                })
                .collect();
            if ids.is_empty() {
                continue;
            }
            any = true;
            section(ui, &p.name);
            for id in ids {
                let Some(o) = p.object_mut(id) else { continue };
                let mut s = text_of(o).unwrap_or_default().to_string();
                let e = ui.add(
                    egui::TextEdit::multiline(&mut s)
                        .id_salt(("text-row", id))
                        .desired_rows(1)
                        .desired_width(w),
                );
                if e.changed() {
                    let was = geom::bbox(&o.corners());
                    set_text(o, s);
                    aim::keep_in(p, id, was);
                }
                if e.gained_focus() {
                    go = Some((i, id));
                }
            }
        }
        if !any {
            ui.label(
                RichText::new(if find.is_empty() {
                    tr("There is no text on the pages yet.")
                } else {
                    tr("No text contains what you are looking for.")
                })
                .color(theme::muted()),
            );
        }
        // The canvas shows the text being corrected.
        if let Some((page, id)) = go {
            if page != self.page {
                self.go_to(page);
            }
            self.select_object(Some(id));
        }
        ui.add_space(12.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_goes_to_the_right_bubbles() {
        use crate::lang::Row;
        let mut pr = crate::starters::STARTERS[1].project(&Store::default());
        let ids = in_order(&pr.pages[0], false);
        let old = |pr: &Project, id| {
            text_of(pr.pages[0].object(id).unwrap())
                .unwrap()
                .to_string()
        };
        let second = old(&pr, ids[1]);
        let rows = [
            Row {
                id: ids[0],
                page: String::new(),
                text: old(&pr, ids[0]),
                new: "Hi!".into(),
            },
            Row {
                id: 0,
                page: String::new(),
                text: second,
                new: "Does he know?".into(),
            },
            Row {
                id: 1,
                page: String::new(),
                text: "none".into(),
                new: "x".into(),
            },
        ];
        assert_eq!(translate(&mut pr, &rows), (2, 1));
        assert_eq!(
            (old(&pr, ids[0]).as_str(), old(&pr, ids[1]).as_str()),
            ("Hi!", "Does he know?")
        );
    }

    #[test]
    fn replaces_in_all_pages_and_refits_bubbles() {
        let store = Store::default();
        let mut pr = crate::starters::STARTERS[1].project(&store);
        pr.pages.push(pr.pages[0].clone());
        let first = in_order(&pr.pages[0], false)[0];
        let old = text_of(pr.pages[0].object(first).unwrap())
            .unwrap()
            .to_string();
        let before = pr.pages[0].object(first).unwrap().size;
        assert_eq!(
            replace(
                &mut pr,
                &old,
                "This is a much longer line than before, really"
            ),
            2
        );
        let o = pr.pages[1].object(first).unwrap();
        assert!(text_of(o).unwrap().starts_with("This is"));
        assert!(o.size[0] * o.size[1] > before[0] * before[1]);
        assert_eq!(replace(&mut pr, "", "x"), 0);
        assert_eq!(replace(&mut pr, "THIS IS A", "Was"), 2);
        assert_eq!(spots("Żółw i żółw", "ŻÓŁW").len(), 2);
    }
}
