//! Copying and pasting: on one page, between pages and windows, and with other programs.
use super::*;
use crate::model::Rect;

/// What was copied in Kadrino: a page that holds only the copied things.
#[derive(Clone)]
pub struct Clip {
    page: Page,
    /// Whole panels, not only the objects in them.
    whole: bool,
    /// The sign of this copy in the system clipboard.
    mark: String,
    /// Copied in another window, so the numbers of its objects mean nothing here.
    foreign: bool,
}

/// Something in the clipboard that can go on the page.
pub enum Found {
    Files(Vec<PathBuf>),
    Own(Box<Clip>),
    Picture(Arc<egui::ColorImage>),
    Words(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// The selected panel, or the place the thing comes from.
    Auto,
    At(P),
    /// Takes the place of the selected object.
    Swap,
}

/// The sign stands in a comment, so other programs see only the words.
const MARK: &str = "kadrino-copy-";
const COPY_FILE: &str = "copied.comic";
/// Stands as the script of the file when whole panels were copied.
const WHOLE: &str = "whole panels";

/// The clipboard of the system. It has to live as long as the program,
/// because on Linux the program itself hands out what was copied.
#[derive(Default)]
pub struct System(Option<arboard::Clipboard>);

impl System {
    /// Tests never touch the clipboard of the person who runs them.
    fn open(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.0.is_none() && !cfg!(test) {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut()
    }

    fn words(&mut self) -> Option<String> {
        self.open()?
            .get_text()
            .ok()
            .filter(|t| !t.trim().is_empty())
    }

    fn picture(&mut self) -> Option<Arc<egui::ColorImage>> {
        let i = self.open()?.get_image().ok()?;
        let mut raw = i.bytes.into_owned();
        if raw.len() != i.width * i.height * 4 || raw.is_empty() {
            return None;
        }
        // Some programs leave the transparency empty, which would give an invisible picture.
        if raw.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
            raw.as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|p| p[3] = 255);
        }
        Some(Arc::new(egui::ColorImage::from_rgba_unmultiplied(
            [i.width, i.height],
            &raw,
        )))
    }
}

fn png_of(i: &egui::ColorImage) -> Option<Vec<u8>> {
    let raw: Vec<u8> = i
        .pixels()
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    let mut png = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_raw(i.width() as u32, i.height() as u32, raw)?
        .write_to(&mut png, image::ImageFormat::Png)
        .ok()?;
    Some(png.into_inner())
}

fn mark_in(html: &str) -> Option<&str> {
    let s = &html[html.find(MARK)?..];
    Some(&s[..s.find("--")?])
}

fn html_of(mark: &str, words: &str) -> String {
    let safe = words
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\n', "<br>");
    format!("<!--{mark}--><span>{safe}</span>")
}

/// The code of an SVG drawing, ready to read, when the words are one.
fn svg_code(words: &str) -> Option<String> {
    let s = words.trim_start_matches('\u{feff}').trim();
    let at = s.find("<svg")?;
    if !(at == 0 || s.starts_with("<?xml") || s.starts_with("<!")) || !s.ends_with('>') {
        return None;
    }
    // Code copied from a web page often lacks the name of the format.
    Some(if s.contains("http://www.w3.org/2000/svg") {
        s.into()
    } else {
        s.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1)
    })
}

fn see_through(a: &Asset) -> bool {
    image::load_from_memory(&a.data)
        .is_ok_and(|i| i.color().has_alpha() && i.to_rgba8().pixels().any(|p| p[3] < 250))
}

fn words_of<'a>(list: impl Iterator<Item = &'a Object>) -> String {
    let all: Vec<&str> = list
        .filter_map(|o| match &o.kind {
            Kind::Bubble(b) => Some(b.text.text.trim()),
            Kind::Text(t) => Some(t.text.text.trim()),
            _ => None,
        })
        .filter(|t| !t.is_empty())
        .collect();
    all.join("\n")
}

/// A copied object with its layer and the panel it comes from.
type Piece = (Object, String, Option<(u64, Rect)>);

fn pieces(p: &Page) -> Vec<Piece> {
    let inside = p.panels.iter().flat_map(|k| {
        k.layers.iter().flat_map(move |l| {
            l.objects
                .iter()
                .map(move |o| (o.clone(), l.name.clone(), Some((k.id, k.bbox()))))
        })
    });
    let loose = p.objects.iter().map(|o| {
        let l = if !o.loose.is_empty() {
            o.loose.as_str()
        } else if matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)) {
            L_TEXT
        } else {
            L_COLOR
        };
        (o.clone(), l.to_string(), None)
    });
    inside.chain(loose).collect()
}

fn box_of<'a>(list: impl Iterator<Item = &'a Object>) -> Option<Rect> {
    list.map(|o| geom::bbox(&o.corners()))
        .reduce(|a, b| a.union(&b))
}

/// The shift that brings the box onto the page, if it fits there.
fn onto(b: Rect, page: Rect) -> P {
    let one = |lo: f32, hi: f32, a: f32, z: f32| {
        if hi - lo >= z - a {
            (a + z - lo - hi) / 2.0
        } else {
            (a - lo).max(0.0) + (z - hi).min(0.0)
        }
    };
    [
        one(b.x0, b.x1, page.x0, page.x1),
        one(b.y0, b.y1, page.y0, page.y1),
    ]
}

impl App {
    /// Turns the keys into requests before the window sees them. The program reads the clipboard
    /// itself, because the window library knows only words and pictures, not files.
    pub fn catch_clipboard(&mut self, raw: &mut egui::RawInput) {
        let windows = cfg!(target_os = "windows");
        let asked = &mut self.paste_asked;
        raw.events.retain_mut(|e| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } = e
            else {
                return true;
            };
            // Alt with Ctrl types letters such as ć on some keyboards.
            let cmd = m.command && !m.alt;
            match *key {
                Key::Cut => *e = egui::Event::Cut,
                Key::X if cmd && !m.shift => *e = egui::Event::Cut,
                Key::Delete if windows && m.shift => *e = egui::Event::Cut,
                Key::Copy => *e = egui::Event::Copy,
                Key::C if cmd => *e = egui::Event::Copy,
                Key::Insert if windows && m.ctrl => *e = egui::Event::Copy,
                Key::Paste => *asked = true,
                Key::V if cmd && !m.shift => *asked = true,
                Key::Insert if windows && m.shift => *asked = true,
                _ => return true,
            }
            !matches!(e, egui::Event::Key { .. })
        });
    }

    /// Words go to the field being written in. Returns whether the page should take the paste.
    pub fn paste_wanted(&mut self, ctx: &Context) -> bool {
        if !std::mem::take(&mut self.paste_asked) {
            return false;
        }
        if ctx.text_edit_focused()
            && (self.system.open().is_none() || self.system.words().is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            return false;
        }
        true
    }

    /// Copies the selected objects, or the selected panels when no object is selected.
    pub fn copy_picked(&mut self, ctx: &Context) {
        let ids = self.picked();
        let whole = ids.is_empty();
        let mut page = self.page().clone();
        page.fades.clear();
        page.spare.clear();
        if whole {
            page.objects.clear();
            page.panels.retain(|k| self.panels.contains(&k.id));
        } else {
            page.objects.retain(|o| ids.contains(&o.id));
            page.panels
                .iter_mut()
                .flat_map(|k| &mut k.layers)
                .for_each(|l| l.objects.retain(|o| ids.contains(&o.id)));
            page.panels.retain(|k| k.objects().next().is_some());
        }
        if page.panels.is_empty() && page.objects.is_empty() {
            return;
        }
        let words = words_of(page.all_objects());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let mark = format!("{MARK}{:x}x{now:x}", std::process::id());
        let n = page.panels.len();
        self.copied = if words.is_empty() {
            "Kadrino".into()
        } else {
            words.clone()
        };
        let done = self
            .system
            .open()
            .is_some_and(|c| c.set_html(html_of(&mark, &words), Some(words)).is_ok());
        if !done {
            ctx.copy_text(self.copied.clone());
        } else if let Some(d) = storage::data_dir() {
            // Another window, or this one after a restart, takes the copy from the file.
            let p = Project {
                pages: vec![page.clone()],
                script: if whole { WHOLE.into() } else { String::new() },
                ..Project::new(&mark)
            };
            let _ = std::fs::create_dir_all(&d);
            let _ = storage::save(&d.join(COPY_FILE), &p, &self.store);
        }
        self.clipboard = Some(Box::new(Clip {
            page,
            whole,
            mark,
            foreign: false,
        }));
        if whole {
            self.say(tf(
                "Panels copied: {n}. You can paste them on any page",
                &[&n],
            ));
        }
    }

    /// The copy with the given sign: from this window or from another one.
    fn own_copy(&self, mark: &str) -> Option<Box<Clip>> {
        if let Some(c) = self.clipboard.as_ref().filter(|c| c.mark == mark) {
            return Some(c.clone());
        }
        let f = storage::data_dir()?.join(COPY_FILE);
        let mut p = storage::load(&f, &self.store)
            .ok()
            .filter(|p| p.name == mark)?;
        let page = p.pages.swap_remove(0);
        let whole = p.script == WHOLE;
        Some(Box::new(Clip {
            page,
            whole,
            mark: mark.into(),
            foreign: true,
        }))
    }

    /// The most useful thing in the system clipboard.
    fn look(&mut self) -> Option<Found> {
        let c = self.system.open()?;
        if let Some(v) = c.get().file_list().ok().filter(|v| !v.is_empty()) {
            return Some(Found::Files(v));
        }
        let html = c.get().html().unwrap_or_default();
        if let Some(own) = mark_in(&html).and_then(|m| self.own_copy(m)) {
            return Some(Found::Own(own));
        }
        self.system
            .words()
            .map(Found::Words)
            .or_else(|| self.system.picture().map(Found::Picture))
    }

    pub fn paste_from(&mut self, ctx: &Context, place: Place) {
        match self.look() {
            Some(f) => self.put_found(f, place),
            None => {
                // The window library may still reach what the program cannot, such as on Wayland.
                self.paste_wait = Some((place, 4));
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ctx.request_repaint();
            }
        }
    }

    /// Counts the frames until the answer of the window library.
    pub fn paste_tick(&mut self, ctx: &Context) {
        if let Some((_, n)) = &mut self.paste_wait {
            *n -= 1;
            ctx.request_repaint();
            if *n == 0 {
                self.paste_wait = None;
                self.nothing_to_paste();
            }
        }
    }

    fn nothing_to_paste(&mut self) {
        self.fail("There is nothing here to paste. Copy a picture, an SVG, a text, a file or something in Kadrino first");
    }

    /// The answer of the window library: a picture, words, or the sign of the program's own copy.
    pub fn paste(&mut self, img: Option<Arc<egui::ColorImage>>, words: Option<String>) {
        let place = self.paste_wait.take().map_or(Place::Auto, |w| w.0);
        let own = words.as_ref().is_none_or(|w| *w == self.copied);
        match (img, self.clipboard.clone().filter(|_| own), words) {
            (Some(i), ..) => self.put_found(Found::Picture(i), place),
            (_, Some(c), _) => self.put_found(Found::Own(c), place),
            (.., Some(w)) if !w.trim().is_empty() => self.put_found(Found::Words(w), place),
            _ => self.nothing_to_paste(),
        }
    }

    pub fn put_found(&mut self, f: Found, place: Place) {
        // The text written until now becomes a step of its own.
        if self.editing.take().is_some() {
            self.settle_balloon();
            if self.project != self.committed {
                self.commit();
            }
        }
        let from = tr("from the clipboard");
        match f {
            Found::Files(v) => {
                // The first picture replaces the object, and the next ones lie beside it.
                let old = self.single().filter(|_| place == Place::Swap);
                let mut swapped = 0;
                for f in v {
                    let ext = f
                        .extension()
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    if matches!(ext.as_str(), "comic" | "ttf" | "otf") {
                        self.import_files(vec![f], None);
                        continue;
                    }
                    let name = f
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let source = tf(
                        "file {}",
                        &[&f.file_name().unwrap_or_default().to_string_lossy()],
                    );
                    match std::fs::read(&f) {
                        Ok(d) => {
                            let at = match &old {
                                Some(o) if swapped > 0 => {
                                    Place::At(add(o.pos, [6.0 * swapped as f32; 2]))
                                }
                                _ => place,
                            };
                            let was: Vec<u64> = self.page().all_objects().map(|o| o.id).collect();
                            self.put_picture(&name, d, &source, at);
                            if swapped > 0
                                && let Some(old) = &old
                                && let Some(o) = self
                                    .object
                                    .filter(|id| !was.contains(id))
                                    .and_then(|id| self.page_mut().object_mut(id))
                            {
                                let room = if old.fills_panel() {
                                    [old.size[0] / 2.0, old.size[1] / 2.0]
                                } else {
                                    old.size
                                };
                                o.scale(
                                    (room[0] / o.size[0].max(0.1))
                                        .min(room[1] / o.size[1].max(0.1)),
                                );
                            }
                            swapped += usize::from(old.is_some() && self.object.is_some());
                        }
                        Err(e) => self.fail(format!("{}: {e}", f.display())),
                    }
                }
            }
            Found::Own(c) if c.whole && place == Place::Swap && self.single().is_some() => {
                self.fail("A copied panel cannot replace an object. Use Paste for it")
            }
            Found::Own(c) if c.whole => self.put_panels(&c, place),
            Found::Own(c) => self.put_copies(&c, 6.0, place),
            Found::Picture(i) => {
                let Some(png) = png_of(&i) else {
                    return self.fail("Could not read the picture from the clipboard");
                };
                self.put_picture(tr("Pasted picture"), png, from, place);
            }
            Found::Words(w) => match svg_code(&w) {
                Some(s) => self.put_picture(tr("Pasted drawing"), s.into_bytes(), from, place),
                None => self.put_words(w.trim().chars().take(2000).collect(), place),
            },
        }
    }

    /// The picture in the clipboard, for uses other than the page.
    pub(super) fn copied_picture(&mut self) -> Option<Asset> {
        let from = tr("from the clipboard");
        let make = |name: &str, data: Vec<u8>, from: &str| {
            crate::render::Store::default()
                .import(name, data, tr("Own file"), from, "")
                .ok()
        };
        match self.look()? {
            Found::Picture(i) => make(tr("Pasted picture"), png_of(&i)?, from),
            Found::Files(v) => v.iter().find_map(|f| {
                make(
                    &f.file_stem()?.to_string_lossy(),
                    std::fs::read(f).ok()?,
                    &tf("file {}", &[&f.file_name()?.to_string_lossy()]),
                )
            }),
            Found::Words(w) => make(tr("Pasted drawing"), svg_code(&w)?.into_bytes(), from),
            Found::Own(c) => {
                let o = c
                    .page
                    .panels
                    .iter()
                    .flat_map(|k| k.objects())
                    .chain(&c.page.objects)
                    .find_map(|o| {
                        if let Kind::Image(i) = &o.kind {
                            Some(i.asset.clone())
                        } else {
                            None
                        }
                    })?;
                self.store.get(&o)
            }
        }
    }

    /// The only selected object, when it may change.
    fn single(&self) -> Option<Object> {
        self.object
            .filter(|id| self.more.is_empty() && !self.page().fixed(*id))
            .and_then(|id| self.page().object(id))
            .cloned()
    }

    fn put_words(&mut self, w: String, place: Place) {
        if let Some(mut o) = self.single().filter(|o| match o.kind {
            Kind::Bubble(_) => !matches!(place, Place::At(_)),
            Kind::Text(_) => place == Place::Swap,
            _ => false,
        }) {
            if let Kind::Bubble(BubbleObj { text, .. }) | Kind::Text(TextObj { text, .. }) =
                &mut o.kind
            {
                text.text = w;
            }
            return self.retext(o);
        }
        if place == Place::Swap {
            return self.fail("A text can replace only a balloon or another text");
        }
        self.accept_drop(
            Drop::Text,
            if let Place::At(p) = place {
                Some(p)
            } else {
                None
            },
        );
        (self.focus_text, self.editing) = (false, None);
        if let Some(mut o) = self.object.and_then(|id| self.page().object(id)).cloned() {
            let long = w.chars().count() > 120;
            let frame = self
                .page()
                .owner(o.id)
                .and_then(|k| self.page().panel(k))
                .map_or(self.page().safe(), |k| k.bbox());
            let room = [frame.w(), frame.h()];
            if let Kind::Text(t) = &mut o.kind {
                t.text.text = w;
                if long {
                    // A long text takes the width of the panel, in letters small enough for its height.
                    o.size[0] = (room[0] * 0.9).max(20.0);
                    t.text.size_pt =
                        crate::text::biggest_cut(&t.text, t.text.size_pt, o.size[0], room[1] * 0.9);
                }
            }
            let at = o.pos;
            let id = o.id;
            self.retext(o);
            if long && let Some(o) = self.page_mut().object_mut(id) {
                // It opens around its place, and stays inside.
                o.pos = at;
                o.pos = add(at, onto(geom::bbox(&o.corners()), frame));
            }
        }
    }

    fn put_picture(&mut self, name: &str, data: Vec<u8>, source: &str, place: Place) {
        let a = match self.store.import(name, data, tr("Own file"), source, "") {
            Ok(a) => a,
            Err(e) => return self.fail(format!("{name}: {e:#}")),
        };
        let _ = self.library.add(&a);
        match (place, self.single()) {
            (Place::At(p), _) => self.add_asset(&a, false, None, Some(p)),
            (Place::Swap, Some(o)) if !matches!(o.kind, Kind::Tone(_)) => {
                self.swap_for_picture(o, &a)
            }
            _ => {
                // A pasted picture never throws away a background that is already there.
                let free = match self.target(None).and_then(|id| self.page().panel(id)) {
                    Some(k) => !k
                        .objects()
                        .any(|o| matches!(&o.kind, Kind::Image(i) if i.fill)),
                    None => self.page().objects.is_empty(),
                };
                self.add_asset(&a, free && a.ext != "svg" && !see_through(&a), None, None);
            }
        }
    }

    /// The new picture fits in the box of the old object. A background stays a background.
    pub fn swap_for_picture(&mut self, mut o: Object, a: &Asset) {
        let was = o.clone();
        let (fill, tile) = match &o.kind {
            Kind::Image(i) => (i.fill, i.tile),
            _ => (false, None),
        };
        if !fill {
            let k = (o.size[0] / a.w).min(o.size[1] / a.h);
            // Pictures on a line keep the line and their width.
            if let Some(t) = &mut o.track {
                t.home = [t.home[0], t.home[0] * a.h / a.w.max(0.001)];
            } else {
                o.size = [a.w * k, a.h * k];
            }
        }
        if !matches!(o.kind, Kind::Image(_)) {
            (o.rot, o.flip) = (0.0, false);
            o.leave_track();
            o.spots.clear();
        }
        o.kind = Kind::Image(ImageObj {
            asset: a.id.clone(),
            fill,
            focus: a.focus,
            zoom: 1.0,
            tile,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        });
        o.name = a.name.clone();
        if let Some(x) = self.page_mut().object_mut(o.id) {
            *x = o;
            self.free_line(&was);
        }
    }

    /// Copies go to their own panels and layers, or to another panel that is selected.
    /// A copied balloon points at the copied character.
    pub fn duplicate_all(&mut self, list: &[Object], shift: f32) {
        let mut page = self.page().clone();
        let ids: Vec<u64> = list.iter().map(|o| o.id).collect();
        page.objects.retain(|o| ids.contains(&o.id));
        page.panels
            .iter_mut()
            .flat_map(|k| &mut k.layers)
            .for_each(|l| l.objects.retain(|o| ids.contains(&o.id)));
        self.put_copies(
            &Clip {
                page,
                whole: false,
                mark: String::new(),
                foreign: false,
            },
            shift,
            Place::Auto,
        );
    }

    fn put_copies(&mut self, c: &Clip, shift: f32, place: Place) {
        let list = pieces(&c.page);
        let Some(all) = box_of(list.iter().map(|x| &x.0)) else {
            return;
        };
        let old = self.single().filter(|_| place == Place::Swap);
        if let (Some(old), [(o, ..)]) = (&old, &list[..])
            && o.fills_panel() == old.fills_panel()
        {
            return self.swap_for_copy(old, o, c.foreign);
        }
        // A background stays under things that have none of their own.
        let with_back = list.iter().any(|x| x.0.fills_panel());
        let all = box_of(list.iter().map(|x| &x.0).filter(|o| !o.fills_panel())).unwrap_or(all);
        let under = old
            .as_ref()
            .filter(|o| o.fills_panel())
            .and_then(|o| self.page().owner(o.id))
            .and_then(|k| self.page().panel(k))
            .map(|k| k.bbox());
        let swapped = old.as_ref().and_then(|o| self.page().owner(o.id));
        let at = match (place, &old) {
            (Place::At(p), _) => Some(p),
            (_, Some(o)) => Some(under.map_or(o.pos, |r| r.center())),
            _ => None,
        };
        // Several things together take the room of the old one.
        let fit = |w: f32, h: f32| (w / all.w().max(0.1)).min(h / all.h().max(0.1));
        let k = match (&old, under) {
            (_, Some(r)) => fit(r.w() * 0.95, r.h() * 0.95).min(1.0),
            (Some(o), _) => fit(o.size[0], o.size[1]),
            _ => 1.0,
        };
        // Words alone keep the size of their letters in a bigger panel.
        let words = list
            .iter()
            .all(|x| matches!(x.0.kind, Kind::Bubble(_) | Kind::Text(_)));
        if let Some(o) = old.as_ref().filter(|_| under.is_none() || with_back) {
            self.page_mut().take_object(o.id);
            self.free_line(o);
        }
        if let Some(k) = swapped
            .filter(|_| with_back)
            .and_then(|k| self.page_mut().panel_mut(k))
        {
            // One background in place of the other, not both.
            k.layers.iter_mut().for_each(|l| {
                l.objects
                    .retain(|o| !matches!(&o.kind, Kind::Image(i) if i.fill))
            });
        }
        let home = |id: u64| !c.foreign && self.page().panel(id).is_some();
        // Things from many panels go to the panels lying in the same parts of the page.
        let mut from: Vec<u64> = list.iter().filter_map(|x| x.2.map(|f| f.0)).collect();
        from.dedup();
        let (was, now) = (c.page.trim(), self.page().trim());
        let like = |r: Rect| {
            if from.len() < 2 {
                return None;
            }
            let m = r.center();
            self.page()
                .panel_at([m[0] / was.w() * now.w(), m[1] / was.h() * now.h()])
        };
        let chosen = self
            .panels
            .first()
            .copied()
            .filter(|id| self.page().panel(*id).is_some());
        let new: HashMap<u64, u64> = list.iter().map(|x| (x.0.id, new_id())).collect();
        let mut links: HashMap<u64, u64> = HashMap::new();
        let mut made: Vec<(Option<u64>, String, Object)> = vec![];
        for (o, layer, from) in list {
            let mut n = o;
            // Without its panel the drawing of a stamp is a picture like any other.
            (n.id, n.edge) = (new[&n.id], false);
            if n.group != 0 {
                n.group = *links.entry(n.group).or_insert_with(new_id);
            }
            if let Kind::Bubble(b) = &mut n.kind {
                for t in &mut b.tails {
                    let known = !c.foreign && self.page().object(t.to).is_some();
                    t.to = new
                        .get(&t.to)
                        .copied()
                        .unwrap_or(if known { t.to } else { 0 });
                }
                if b.link != 0 {
                    b.link = *links.entry(b.link).or_insert_with(new_id);
                }
            }
            let to = match (at, from) {
                (Some(p), _) => swapped.or_else(|| self.target(Some(p))),
                (None, Some((f, r))) => chosen
                    .or(Some(f).filter(|f| home(*f)))
                    .or_else(|| like(r))
                    .or_else(|| self.target(None)),
                (None, None) => chosen,
            };
            if let Some(p) = at {
                n.pos = add(p, crate::geom::mul(sub(n.pos, all.center()), k));
                if k != 1.0 && !n.fills_panel() {
                    n.scale(k);
                }
            } else if let Some(b) = to.and_then(|t| self.page().panel(t)).map(|k| k.bbox()) {
                match from {
                    Some((f, _)) if home(f) && Some(f) == to => {}
                    Some((_, a)) => {
                        let h = n.size[1];
                        crate::convert::remap(&mut n, a, b);
                        if words && n.size[1] > h {
                            n.scale(h / n.size[1].max(0.1));
                        }
                    }
                    None => {
                        n.pos = add(n.pos, onto(all, b));
                    }
                }
            } else {
                n.pos = add(n.pos, onto(all, self.page().trim()));
            }
            made.push((to, layer, n));
        }
        // Copies pasted one after another do not hide each other.
        let taken = |s: P| {
            self.page()
                .all_objects()
                .any(|o| !o.fills_panel() && (o.pos[0] - s[0]).hypot(o.pos[1] - s[1]) < 0.5)
        };
        // At the edge of a panel the copies go on in another direction.
        let seen = |d: P| {
            made.iter().all(|(to, _, o)| {
                let r = (to.and_then(|t| self.page().panel(t)))
                    .map_or(self.page().bleed_rect(), |k| k.bbox());
                let b = o.bounds();
                // As much as stays of a thing that is dragged out.
                let part = |lo: f32, hi: f32, a: f32, z: f32| {
                    hi.min(z) - lo.max(a) >= ((hi - lo) * 0.25).min((z - a) * 0.5)
                };
                o.fills_panel()
                    || o.pop != Pop::None
                    || part(b.x0 + d[0], b.x1 + d[0], r.x0, r.x1)
                        && part(b.y0 + d[1], b.y1 + d[1], r.y0, r.y1)
            })
        };
        let free = |d: P| (made.iter()).all(|(.., o)| o.fills_panel() || !taken(add(o.pos, d)));
        let step = shift.max(3.0);
        let ways = [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
        let d = ways
            .iter()
            .flat_map(|w| (0..40).map(move |i| [w[0] * step * i as f32, w[1] * step * i as f32]))
            .find(|d| free(*d) && (*d == [0.0; 2] || seen(*d)))
            .unwrap_or([step, step]);
        let ids = made.iter().map(|x| x.2.id).collect();
        for (to, layer, mut o) in made {
            o.pos = add(o.pos, d);
            self.page_mut().insert(to, &layer, o);
            self.uncover(to, &layer);
        }
        self.pick_many(ids);
    }

    /// One copied thing takes the place, the size and the number of the old one.
    fn swap_for_copy(&mut self, old: &Object, new: &Object, foreign: bool) {
        let mut n = new.clone();
        if !n.fills_panel() {
            n.scale((old.size[0] / n.size[0].max(0.1)).min(old.size[1] / n.size[1].max(0.1)));
            n.pos = old.pos;
        } else {
            (n.pos, n.size) = (old.pos, old.size);
        }
        (n.id, n.group, n.loose) = (old.id, old.group, old.loose.clone());
        if let Kind::Bubble(b) = &mut n.kind {
            b.link = 0;
            b.tails
                .iter_mut()
                .filter(|t| foreign || self.page().object(t.to).is_none())
                .for_each(|t| t.to = 0);
        }
        if let Some(x) = self.page_mut().object_mut(old.id) {
            *x = n;
            self.free_line(old);
        }
    }

    fn put_panels(&mut self, c: &Clip, place: Place) {
        let mut ks = c.page.panels.clone();
        let Some(mut u) = ks.iter().map(|k| k.bbox()).reduce(|a, b| a.union(&b)) else {
            return;
        };
        let mut one = (self.panels.len() == 1)
            .then(|| self.page().panel(self.panels[0]).cloned())
            .flatten();
        if one.is_none()
            && let [k] = &self.page().panels[..]
            && k.objects().next().is_none()
            && self.page().kind != PageKind::Webtoon
        {
            // The only panel of a new page waits for contents.
            one = Some(k.clone());
        }
        // An empty panel that is selected takes the contents and keeps its own shape.
        if let (Some(k), [from], false) = (&one, &ks[..], matches!(place, Place::At(_)))
            && k.objects().next().is_none()
            && from.objects().next().is_some()
        {
            let q = crate::convert::place(from, k.bbox());
            if let Some(k) = self.page_mut().panel_mut(k.id) {
                k.layers = q.layers;
                k.drop_stamps();
            }
            return self.select_object(None);
        }
        let trim = self.page().trim();
        let strip = self.page().kind == PageKind::Webtoon;
        let k = (trim.w() / u.w()).min(if strip { f32::MAX } else { trim.h() / u.h() });
        if k < 0.999 {
            for q in &mut ks {
                let b = q.bbox();
                let on = |x: f32, y: f32| [u.x0 + (x - u.x0) * k, u.y0 + (y - u.y0) * k];
                let ([x0, y0], [x1, y1]) = (on(b.x0, b.y0), on(b.x1, b.y1));
                q.cell = None;
                *q = crate::convert::place(q, Rect::new(x0, y0, x1, y1));
            }
            u = Rect::new(u.x0, u.y0, u.x0 + u.w() * k, u.y0 + u.h() * k);
        }
        ks.iter_mut().for_each(aim::renew);
        let mut d = match place {
            Place::At(p) => sub(p, u.center()),
            _ => [0.0; 2],
        };
        if strip && !matches!(place, Place::At(_)) {
            // On a strip the panels go below the selected one, or at the end.
            let gap = self.page().gutter_y;
            let low = one.as_ref().map(|k| k.bbox().y1).or_else(|| {
                self.page()
                    .panels
                    .iter()
                    .map(|k| k.bbox().y1)
                    .reduce(f32::max)
            });
            let y = low.unwrap_or(0.0);
            aim::make_room(self.page_mut(), y, u.h() + gap);
            d = [0.0, if low.is_some() { y + gap } else { gap / 2.0 } - u.y0];
        } else {
            let taken =
                |d: P| {
                    self.page().panels.iter().map(|q| q.bbox()).any(|b| {
                        (b.x0 - u.x0 - d[0]).abs() < 0.5 && (b.y0 - u.y0 - d[1]).abs() < 0.5
                    })
                };
            for _ in 0..12 {
                if taken(d) {
                    d = add(d, [6.0, 6.0]);
                }
            }
        }
        let room = Rect::new(trim.x0, trim.y0, trim.x1, self.page().h);
        let moved = Rect::new(u.x0 + d[0], u.y0 + d[1], u.x1 + d[0], u.y1 + d[1]);
        d = add(d, onto(moved, room));
        ks.iter_mut().for_each(|q| aim::shift(q, d));
        self.select_object(None);
        self.panels = ks.iter().map(|q| q.id).collect();
        let n = ks.len();
        let i = one
            .and_then(|k| self.page().panels.iter().position(|q| q.id == k.id))
            .map_or(self.page().panels.len(), |i| i + 1);
        self.page_mut().panels.splice(i..i, ks);
        self.say(tf("Panels pasted: {n}", &[&n]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new(&Context::default(), None);
        let two = || {
            vec![
                Panel::new(Rect::new(0.0, 0.0, 100.0, 45.0).poly()),
                Panel::new(Rect::new(0.0, 50.0, 50.0, 100.0).poly()),
            ]
        };
        a.project.pages = vec![
            Page {
                panels: two(),
                ..Page::print("", 100.0, 100.0)
            },
            Page {
                panels: two(),
                ..Page::print("", 100.0, 100.0)
            },
        ];
        a.page = 0;
        a.panels.clear();
        a.select_object(None);
        a
    }

    fn say(at: P, s: &str) -> Object {
        Object::new(
            "",
            at,
            [20.0, 10.0],
            Kind::Bubble(BubbleObj::new(BubbleShape::Oval, s)),
        )
    }

    fn own(a: &App) -> Found {
        Found::Own(a.clipboard.clone().unwrap())
    }

    fn words(a: &App, id: u64) -> String {
        words_of(a.page().object(id).into_iter())
    }

    const RED: [u8; 8] = [255, 0, 0, 255, 255, 0, 0, 255];

    fn picture(clear: bool) -> Found {
        let mut p = RED;
        p[7] = if clear { 0 } else { 255 };
        Found::Picture(Arc::new(egui::ColorImage::from_rgba_unmultiplied(
            [2, 1],
            &p,
        )))
    }

    #[test]
    fn objects_go_to_another_page_and_back_to_their_panel() {
        let ctx = Context::default();
        let mut a = app();
        let (k, o) = (a.page().panels[0].id, say([90.0, 40.0], "Hey"));
        let id = o.id;
        a.page_mut().insert(Some(k), L_TEXT, o);
        a.select_object(Some(id));
        a.copy_picked(&ctx);
        a.put_found(own(&a), Place::Auto);
        a.put_found(own(&a), Place::Auto);
        let at: Vec<P> = a.page().all_objects().map(|o| o.pos).collect();
        assert_eq!(
            at,
            [[90.0, 40.0], [96.0, 46.0], [84.0, 46.0]],
            "copies do not hide each other and stay in the panel"
        );
        a.go_to(1);
        a.panels = vec![a.page().panels[1].id];
        a.put_found(own(&a), Place::Auto);
        let id = a.object.unwrap();
        assert_eq!(a.page().owner(id), Some(a.page().panels[1].id));
        let p = a.page().object(id).unwrap().pos;
        assert!(
            (p[0] - 45.0).abs() < 0.1 && p[1] > 50.0 && p[1] < 100.0,
            "{p:?}"
        );
        // What was cut comes back to the panel it was cut from.
        a.go_to(0);
        a.panels.clear();
        a.pick_all();
        a.copy_picked(&ctx);
        a.delete_selection();
        a.put_found(own(&a), Place::Auto);
        assert_eq!(a.page().panels[0].objects().count(), 3);
        a.put_found(own(&a), Place::At([20.0, 70.0]));
        assert_eq!(a.page().panels[1].objects().count(), 3);
        // Things from two panels do not crowd in one.
        a.pick_all();
        a.copy_picked(&ctx);
        a.project.pages.push(a.project.pages[1].clone());
        a.go_to(2);
        a.page_mut().panels.iter_mut().for_each(|k| {
            k.id = new_id();
            k.layers.iter_mut().for_each(|l| l.objects.clear());
        });
        a.panels.clear();
        a.put_found(own(&a), Place::Auto);
        assert_eq!(
            a.page()
                .panels
                .iter()
                .map(|k| k.objects().count())
                .collect::<Vec<_>>(),
            [3, 3]
        );
    }

    #[test]
    fn a_copy_from_another_window_brings_its_pictures_and_panels() {
        let mut a = app();
        a.panels = vec![a.page().panels[0].id];
        a.put_found(picture(false), Place::Auto);
        let k = a.page().panels[0].clone();
        let Kind::Image(i) = &k.objects().next().unwrap().kind else {
            panic!()
        };
        assert!(i.fill, "an empty panel is filled");
        let (asset, dir) = (
            i.asset.clone(),
            std::env::temp_dir().join(format!("kadrino-paste-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let mut page = a.page().clone();
        page.panels.truncate(1);
        let f = dir.join("copy.comic");
        storage::save(
            &f,
            &Project {
                pages: vec![page],
                ..Project::new("mark")
            },
            &a.store,
        )
        .unwrap();
        let mut b = app();
        let page = storage::load(&f, &b.store).unwrap().pages.remove(0);
        std::fs::remove_dir_all(&dir).unwrap();
        b.put_found(
            Found::Own(Box::new(Clip {
                page,
                whole: true,
                mark: String::new(),
                foreign: true,
            })),
            Place::Auto,
        );
        assert_eq!(b.page().panels.len(), 3);
        assert!(b.store.get(&asset).is_some());
        let mut ids: Vec<u64> = b
            .page()
            .panels
            .iter()
            .map(|k| k.id)
            .chain(b.page().all_objects().map(|o| o.id))
            .collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn panels_fill_an_empty_one_or_come_below_on_a_strip() {
        let ctx = Context::default();
        let mut a = app();
        let k = a.page().panels[0].id;
        a.page_mut()
            .insert(Some(k), L_TEXT, say([50.0, 20.0], "Hey"));
        a.panels = vec![k];
        a.copy_picked(&ctx);
        a.go_to(1);
        let was = a.page().panels[1].poly.clone();
        a.panels = vec![a.page().panels[1].id];
        a.put_found(own(&a), Place::Auto);
        assert_eq!(
            (a.page().panels.len(), a.page().panels[1].objects().count()),
            (2, 1)
        );
        assert_eq!(a.page().panels[1].poly, was);
        a.project.pages.push(Page::webtoon("", 200.0));
        a.go_to(2);
        a.page_mut().panels = vec![Panel::new(Rect::new(0.0, 10.0, 50.0, 60.0).poly())];
        a.panels.clear();
        a.put_found(own(&a), Place::Auto);
        a.put_found(own(&a), Place::Auto);
        let b: Vec<Rect> = a.page().panels.iter().map(|k| k.bbox()).collect();
        assert_eq!(b.len(), 3);
        assert!(
            b[1].y0 > b[0].y1
                && b[2].y0 > b[1].y1
                && b.iter()
                    .all(|r| r.x0 > -0.01 && r.x1 < a.page().w + 0.01 && r.y1 <= a.page().h),
            "{b:?}"
        );
    }

    #[test]
    fn a_pasted_thing_can_take_the_place_of_the_selected_one() {
        let ctx = Context::default();
        let mut a = app();
        let k = a.page().panels[0].id;
        let (one, two) = (say([20.0, 20.0], "One"), say([70.0, 20.0], "Two"));
        let (i, j) = (one.id, two.id);
        a.page_mut().insert(Some(k), L_TEXT, one);
        a.page_mut().insert(Some(k), L_TEXT, two);
        a.select_object(Some(i));
        a.copy_picked(&ctx);
        a.select_object(Some(j));
        a.put_found(own(&a), Place::Swap);
        let o = a.page().object(j).unwrap();
        assert_eq!(
            (words(&a, j).as_str(), o.pos, a.page().all_objects().count()),
            ("One", [70.0, 20.0], 2)
        );
        a.put_found(Found::Words("New words".into()), Place::Auto);
        assert_eq!(words(&a, j), "New words");
        a.put_found(picture(true), Place::Swap);
        let o = a.page().object(j).unwrap();
        assert!(matches!(&o.kind, Kind::Image(i) if !i.fill) && o.pos == [70.0, 20.0]);
        a.put_found(Found::Words("No".into()), Place::Swap);
        assert_eq!((a.page().all_objects().count(), a.status.2), (2, true));
    }

    #[test]
    fn a_picture_spares_the_background_and_svg_code_becomes_a_drawing() {
        let mut a = app();
        a.panels = vec![a.page().panels[0].id];
        a.put_found(picture(false), Place::Auto);
        a.panels = vec![a.page().panels[0].id];
        a.put_found(picture(true), Place::Auto);
        let n = a.page().panels[0]
            .objects()
            .filter(|o| o.fills_panel())
            .count();
        assert_eq!((n, a.page().panels[0].objects().count()), (1, 2));
        let code = "<svg width=\"20\" height=\"10\"><rect width=\"20\" height=\"10\" fill=\"#f00\"/></svg>";
        a.put_found(Found::Words(code.into()), Place::At([20.0, 70.0]));
        let o = a.page().object(a.object.unwrap()).unwrap();
        let Kind::Image(i) = &o.kind else {
            panic!("not a drawing")
        };
        assert_eq!(
            (a.store.get(&i.asset).unwrap().ext.as_str(), o.pos),
            ("svg", [20.0, 70.0])
        );
        assert!(svg_code("I like <svg> tags").is_none());
    }

    #[test]
    fn a_line_drawn_elsewhere_takes_its_pictures_along() {
        let mut a = app();
        let o = Object::new(
            "",
            [50.0, 20.0],
            [20.0, 8.0],
            Kind::Text(TextObj::plain("Hey")),
        );
        let (id, first) = (o.id, a.page().panels[0].id);
        a.page_mut().insert(Some(first), L_TEXT, o);
        let to = a
            .page()
            .panels
            .iter()
            .find(|k| Some(k.id) != a.page().owner(id))
            .map(|k| (k.id, k.bbox()))
            .unwrap();
        let y = to.1.center()[1];
        a.take_line_pen(super::super::LinePen::For(id));
        a.use_line(&[[to.1.x0 + 5.0, y], [to.1.x1 - 5.0, y]]);
        assert_eq!(
            (
                a.line_pen,
                a.page().owner(id),
                a.page().object(id).unwrap().pop
            ),
            (None, Some(to.0), Pop::None)
        );
        // Through several panels it runs above their borders.
        let (p, q) = (
            a.page().panels[0].bbox().center(),
            a.page().panels.last().unwrap().bbox().center(),
        );
        a.take_line_pen(super::super::LinePen::For(id));
        a.use_line(&[p, crate::geom::lerp(p, q, 0.5), q]);
        assert_eq!(a.page().object(id).unwrap().pop, Pop::Full);
        // A click instead of a line changes nothing and keeps the pen.
        let was = a.page().object(id).cloned();
        a.take_line_pen(super::super::LinePen::For(id));
        a.use_line(&[p]);
        assert!(a.line_pen.is_some() && a.page().object(id).cloned() == was);
    }

    #[test]
    fn the_sign_survives_the_clipboard() {
        let h = html_of("kadrino-copy-1fx2a", "a < b\nc");
        assert_eq!(
            mark_in(&format!("<html><body>{h}</body></html>")),
            Some("kadrino-copy-1fx2a")
        );
        assert!(h.contains("a &lt; b<br>c") && mark_in("<b>x</b>").is_none());
    }

    #[test]
    fn keys_ask_for_pasting_and_polish_letters_do_not() {
        let mut a = app();
        let key = |key, alt| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                command: true,
                alt,
                ..Default::default()
            },
        };
        let mut raw = egui::RawInput {
            events: vec![key(Key::C, true), key(Key::V, true)],
            ..Default::default()
        };
        a.catch_clipboard(&mut raw);
        assert!(!a.paste_asked && raw.events.len() == 2);
        raw.events = vec![key(Key::C, false), key(Key::V, false)];
        a.catch_clipboard(&mut raw);
        assert!(a.paste_asked && raw.events == [egui::Event::Copy]);
    }

    #[test]
    fn pasted_things_can_be_seen_and_keep_their_measure() {
        let ctx = Context::default();
        let mut a = app();
        let k = a.page().panels[0].id;
        let room = a.page().panels[0].bbox();
        a.panels = vec![k];
        a.put_found(
            Found::Words("Long words without an end. ".repeat(70)),
            Place::Auto,
        );
        let o = a.page().object(a.object.unwrap()).unwrap().clone();
        let b = crate::geom::bbox(&o.corners());
        assert!(
            b.x0 >= room.x0 - 0.1
                && b.x1 <= room.x1 + 0.1
                && b.y0 >= room.y0 - 0.1
                && b.y1 <= room.y1 + 0.1,
            "{b:?} {room:?}"
        );
        a.page_mut().take_object(o.id);

        // Cut and pasted, it comes back to its place. On a hidden layer it is shown.
        let o = say(room.center(), "Hey");
        a.page_mut().insert(Some(k), L_TEXT, o.clone());
        a.select_object(Some(o.id));
        a.copy_picked(&ctx);
        a.delete_selection();
        let own = a.clipboard.clone().unwrap();
        a.page_mut().panel_mut(k).unwrap().layer_mut(L_TEXT).visible = false;
        a.put_found(Found::Own(own.clone()), Place::Auto);
        let back = a.page().object(a.object.unwrap()).unwrap();
        assert_eq!(back.pos, o.pos);
        assert!(a.page_mut().panel_mut(k).unwrap().layer_mut(L_TEXT).visible);
        // The next copy does not hide it.
        a.put_found(Found::Own(own), Place::Auto);
        assert!(a.page().object(a.object.unwrap()).unwrap().pos != o.pos);
    }

    #[test]
    fn several_things_replace_one_and_backgrounds_do_not_pile_up() {
        let ctx = Context::default();
        let mut a = app();
        let back = |a: &mut App, k: usize, name: &str| {
            let mut o = Object::new(
                name,
                [0.0; 2],
                [1.0; 2],
                Kind::Image(ImageObj {
                    asset: name.into(),
                    fill: true,
                    focus: [0.5; 2],
                    zoom: 1.0,
                    tile: None,
                    recolor: Default::default(),
                    photo: Default::default(),
                    origin: None,
                    turn: 0.0,
                    shift: [0.0; 2],
                }),
            );
            let (id, r) = (a.page().panels[k].id, a.page().panels[k].bbox());
            (o.pos, o.size) = (r.center(), [r.w(), r.h()]);
            a.page_mut().insert(Some(id), L_BG, o.clone());
            o.id
        };
        let (k0, k1) = (a.page().panels[0].id, a.page().panels[1].id);
        let city = back(&mut a, 0, "city");
        let room = back(&mut a, 1, "room");
        let (x, y) = (say([20.0, 15.0], "One"), say([70.0, 35.0], "Two"));
        let old = Object {
            size: [14.0, 9.0],
            ..say([25.0, 75.0], "Old")
        };
        for o in [&x, &y] {
            a.page_mut().insert(Some(k0), L_TEXT, o.clone());
        }
        a.page_mut().insert(Some(k1), L_TEXT, old.clone());
        let start = a.page().clone();
        let mut run = |ids: Vec<u64>, target: u64| {
            a.project.pages[0] = start.clone();
            a.pick_many(ids);
            a.copy_picked(&ctx);
            let c = a.clipboard.clone().unwrap();
            a.pick_many(vec![target]);
            a.put_found(Found::Own(c), Place::Swap);
            a.page().panels[1].clone()
        };
        let names = |k: &Panel| {
            k.objects()
                .filter(|o| o.fills_panel())
                .map(|o| o.name.clone())
                .collect::<Vec<_>>()
        };
        let words = |k: &Panel| {
            k.objects()
                .filter(|o| !o.fills_panel())
                .cloned()
                .collect::<Vec<_>>()
        };
        // In the box of the old thing, with the background untouched.
        let k = run(vec![x.id, y.id], old.id);
        let b = box_of(words(&k).iter()).unwrap();
        assert!(
            b.w() < 14.1 && b.h() < 9.1 && (b.center()[0] - 25.0).abs() < 0.1,
            "{b:?}"
        );
        assert_eq!((words(&k).len(), names(&k)), (2, vec!["room".to_string()]));
        // Onto a background: it stays, and the things fit in the panel.
        let k = run(vec![x.id, y.id], room);
        assert_eq!((words(&k).len(), names(&k)), (3, vec!["room".to_string()]));
        let b = box_of(words(&k).iter().filter(|o| o.id != old.id)).unwrap();
        assert!(
            b.x0 > 0.0 && b.x1 < 50.0 && b.y0 > 50.0 && b.y1 < 100.0,
            "{b:?}"
        );
        // With a background of their own: one takes the place of the other.
        let k = run(vec![x.id, y.id, city], old.id);
        assert_eq!((words(&k).len(), names(&k)), (2, vec!["city".to_string()]));
    }

    #[test]
    fn letters_without_spaces_stay_readable() {
        for n in [200, 900] {
            let mut a = app();
            a.panels = vec![a.page().panels[0].id];
            a.put_found(Found::Words("abcdefghij".repeat(n / 10)), Place::Auto);
            let o = a.page().object(a.object.unwrap()).unwrap();
            let Kind::Text(t) = &o.kind else { panic!() };
            let r = a.page().panels[0].bbox();
            let b = geom::bbox(&o.corners());
            assert!(
                b.x0 >= r.x0 - 0.1
                    && b.x1 <= r.x1 + 0.1
                    && b.y0 >= r.y0 - 0.1
                    && b.y1 <= r.y1 + 0.1
            );
            assert!(
                t.text.size_pt > 13.0 || b.h() > r.h() * 0.7,
                "{n} {} {b:?}",
                t.text.size_pt
            );
        }
    }

    #[test]
    fn many_files_replace_one_thing() {
        let mut a = app();
        let k = a.page().panels[0].id;
        let old = Object {
            size: [14.0, 9.0],
            ..say([25.0, 25.0], "Old")
        };
        a.page_mut().insert(Some(k), L_TEXT, old.clone());
        a.pick_many(vec![old.id]);
        let dir = std::env::temp_dir().join(format!("kadrino-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<_> = (0..3u8)
            .map(|i| {
                let f = dir.join(format!("p{i}.png"));
                image::RgbaImage::from_pixel(
                    40 + 10 * u32::from(i),
                    30,
                    image::Rgba([80 * i, 90, 20, 255]),
                )
                .save(&f)
                .unwrap();
                f
            })
            .collect();
        a.put_found(Found::Files(files), Place::Swap);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            a.page()
                .object(old.id)
                .is_none_or(|o| matches!(o.kind, Kind::Image(_)))
        );
        let v: Vec<_> = a.page().all_objects().collect();
        assert_eq!(v.len(), 3);
        assert!(
            v.iter()
                .all(|o| matches!(o.kind, Kind::Image(_)) && o.size[0] <= 14.1 && o.size[1] <= 9.1)
        );
        assert!(v[0].pos != v[1].pos && v[1].pos != v[2].pos);
    }
}
