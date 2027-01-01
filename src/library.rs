//! "My library": downloaded and imported assets available in every
//! project, also without the internet.
use crate::hero::Hero;
use crate::model::{Asset, P, Page, PageKind, Panel};
use crate::things::Row;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// A panel layout saved by the person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MyLayout {
    pub name: String,
    /// Panel vertices in fractions of the page's safe area.
    pub polys: Vec<Vec<P>>,
    /// Starts of the curves in each of the outlines.
    #[serde(default)]
    pub arcs: Vec<Vec<usize>>,
    /// Height of the area divided by its width, needed on a Webtoon strip.
    pub ratio: f32,
}

impl MyLayout {
    pub fn from_page(name: &str, page: &Page) -> Self {
        let r = page.safe();
        let polys = page
            .panels
            .iter()
            .map(|k| {
                k.poly
                    .iter()
                    .map(|v| [(v[0] - r.x0) / r.w(), (v[1] - r.y0) / r.h()])
                    .collect()
            })
            .collect();
        MyLayout {
            name: name.into(),
            polys,
            arcs: page.panels.iter().map(|k| k.arcs.clone()).collect(),
            ratio: r.h() / r.w(),
        }
    }

    pub fn panels(&self, page: &Page) -> Vec<Panel> {
        let r = page.safe();
        let h = if page.kind == PageKind::Webtoon {
            r.w() * self.ratio
        } else {
            r.h()
        };
        self.polys
            .iter()
            .enumerate()
            .map(|(i, k)| Panel {
                arcs: self.arcs.get(i).cloned().unwrap_or_default(),
                ..Panel::new(
                    k.iter()
                        .map(|v| [r.x0 + v[0] * r.w(), r.y0 + v[1] * h])
                        .collect(),
                )
            })
            .collect()
    }
}

/// Writes beside the old file and then puts the new one in its place, so that a program stopped
/// in the middle leaves a whole file.
fn write_whole(path: impl AsRef<std::path::Path>, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    let path = path.as_ref();
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    std::fs::write(&new, data)?;
    std::fs::rename(&new, path)
}

/// Keeps a copy of a file that the program does not understand, because the next saving would
/// replace it.
fn set_aside(d: &std::path::Path, name: &str, data: &[u8]) -> Option<PathBuf> {
    for n in 1..100 {
        let p = d.join(format!("{name}.damaged-{n}"));
        match std::fs::read(&p) {
            Ok(old) if old == data => return Some(p),
            Ok(_) => {}
            Err(_) => return std::fs::write(&p, data).ok().map(|()| p),
        }
    }
    None
}

/// None when there is no such file. A file held by another program is not an empty one,
/// and after a moment it can often be read.
fn read_held(d: &std::path::Path, name: &str) -> Result<Option<Vec<u8>>> {
    let mut left = 8;
    loop {
        match std::fs::read(d.join(name)) {
            Ok(b) => return Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) if left > 0 => {
                left -= 1;
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            Err(_) => anyhow::bail!(crate::i18n::tf(
                "Another program holds the file {name} of your library, so nothing was changed. Try again in a moment",
                &[&name]
            )),
        }
    }
}

/// A saved list. One broken thing does not take the others with it.
fn read_list<T: serde::de::DeserializeOwned>(
    d: &std::path::Path,
    name: &str,
    damaged: &mut Vec<PathBuf>,
) -> Result<Option<Vec<T>>> {
    let Some(b) = read_held(d, name)? else {
        return Ok(None);
    };
    if let Ok(all) = serde_json::from_slice(&b) {
        return Ok(Some(all));
    }
    damaged.extend(set_aside(d, name, &b));
    let all: Vec<serde_json::Value> = serde_json::from_slice(&b).unwrap_or_default();
    Ok(Some(
        (all.into_iter()
            .filter_map(|v| serde_json::from_value(v).ok()))
        .collect(),
    ))
}

fn read_brushes(d: &std::path::Path, damaged: &mut Vec<PathBuf>) -> Result<Brushes> {
    let name = "brushes.json";
    let Some(b) = read_held(d, name)? else {
        return Ok(Brushes::default());
    };
    let whole = |mut b: Brushes| {
        b.rows.iter_mut().for_each(|r| r.0.mend());
        b.rows.retain(|r| !r.0.own.is_empty() && r.1.is_finite());
        b
    };
    if let Ok(all) = serde_json::from_slice(&b) {
        return Ok(whole(all));
    }
    damaged.extend(set_aside(d, name, &b));
    let all: serde_json::Value = serde_json::from_slice(&b).unwrap_or_default();
    let rows = all["rows"].as_array().cloned().unwrap_or_default();
    Ok(whole(Brushes {
        rows: (rows.into_iter())
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
        pictures: serde_json::from_value(all["pictures"].clone()).unwrap_or_default(),
    }))
}

/// Characters saved by a version without hero cards. Their file stays as it was.
fn before_cards(d: &std::path::Path) -> Vec<Hero> {
    let all: Vec<(String, crate::assets::CharSpec)> = std::fs::read(d.join("characters.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    all.into_iter().map(|(n, c)| Hero::new(&n, c)).collect()
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Brushes {
    rows: Vec<(Row, f32)>,
    pictures: Vec<Asset>,
}

pub struct Library {
    /// Copies of files that could not be read as a whole.
    pub damaged: Vec<PathBuf>,
    /// Why a list could not be read at all.
    pub held: Option<String>,
    /// The brushes that this window knows; others in the file come from another window.
    known: Vec<(Row, f32)>,
    dir: Option<PathBuf>,
    pub items: Vec<Asset>,
    pub layouts: Vec<MyLayout>,
    /// One's own characters, so that a hero comes back in every comic.
    pub people: Vec<Hero>,
    /// Looks of balloons under names of one's own.
    pub balloons: Vec<(String, crate::model::BubbleObj)>,
    /// Looks of letters under names of one's own.
    pub letters: Vec<(String, crate::model::Letters)>,
    /// Things cut out of pictures, for stamping the edges of panels.
    pub stamps: Vec<Asset>,
}

impl Library {
    pub fn open() -> Self {
        Self::at(crate::storage::data_dir().map(|d| d.join("library")))
    }

    pub fn at(dir: Option<PathBuf>) -> Self {
        let mut l = Library {
            dir,
            items: vec![],
            layouts: vec![],
            people: vec![],
            balloons: vec![],
            letters: vec![],
            stamps: vec![],
            damaged: vec![],
            held: None,
            known: vec![],
        };
        if let Some(d) = &l.dir.clone() {
            let _ = std::fs::create_dir_all(d.join("fonts"));
            l.items = l.look(d, "index.json").unwrap_or_default();
            l.layouts = l.look(d, "layouts.json").unwrap_or_default();
            l.people = l.look(d, "heroes.json").unwrap_or_else(|| before_cards(d));
            l.people.iter_mut().for_each(Hero::mend);
            l.balloons = l.look(d, "balloons.json").unwrap_or_default();
            l.letters = l.look(d, "letters.json").unwrap_or_default();
            l.stamps = l.look(d, "stamps.json").unwrap_or_default();
            // A font is a set of files "Name.0.ttf", "Name.1.ttf".
            let mut fonts: std::collections::BTreeMap<String, Vec<PathBuf>> = Default::default();
            for e in std::fs::read_dir(d.join("fonts"))
                .into_iter()
                .flatten()
                .flatten()
            {
                let p = e.path();
                if let Some(name) = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.strip_suffix(".ttf"))
                    .and_then(|n| n.rsplit_once('.'))
                {
                    fonts.entry(name.0.into()).or_default().push(p.clone());
                }
            }
            for (name, mut files) in fonts {
                files.sort();
                crate::text::add_font(
                    &name,
                    files.iter().filter_map(|f| std::fs::read(f).ok()).collect(),
                );
            }
        }
        l
    }

    fn look<T: serde::de::DeserializeOwned>(
        &mut self,
        d: &std::path::Path,
        name: &str,
    ) -> Option<Vec<T>> {
        read_list(d, name, &mut self.damaged).unwrap_or_else(|e| {
            self.held = Some(format!("{e:#}"));
            None
        })
    }

    /// The list as it is in the file now: another window may have changed it, and a change
    /// must not take away what is there.
    fn latest<T: serde::de::DeserializeOwned>(&mut self, name: &str) -> Result<Option<Vec<T>>> {
        match self.dir.clone() {
            Some(d) => read_list(&d, name, &mut self.damaged),
            None => Ok(None),
        }
    }

    fn latest_items(&mut self) -> Result<()> {
        if let Some(v) = self.latest("index.json")? {
            self.items = v;
        }
        Ok(())
    }

    fn latest_layouts(&mut self) -> Result<()> {
        if let Some(v) = self.latest("layouts.json")? {
            self.layouts = v;
        }
        Ok(())
    }

    fn latest_people(&mut self) -> Result<()> {
        if let Some(mut v) = self.latest::<Hero>("heroes.json")? {
            v.iter_mut().for_each(Hero::mend);
            self.people = v;
        }
        Ok(())
    }

    fn latest_balloons(&mut self) -> Result<()> {
        if let Some(v) = self.latest("balloons.json")? {
            self.balloons = v;
        }
        Ok(())
    }

    fn latest_letters(&mut self) -> Result<()> {
        if let Some(v) = self.latest("letters.json")? {
            self.letters = v;
        }
        Ok(())
    }

    fn latest_stamps(&mut self) -> Result<()> {
        if let Some(v) = self.latest("stamps.json")? {
            self.stamps = v;
        }
        Ok(())
    }

    pub fn add(&mut self, a: &Asset) -> Result<()> {
        self.latest_items()?;
        if self.items.iter().any(|i| i.id == a.id) {
            return Ok(());
        }
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        write_whole(d.join(format!("{}.{}", a.id, a.ext)), &**a.data)?;
        self.items.insert(
            0,
            Asset {
                data: Default::default(),
                ..a.clone()
            },
        );
        write_whole(
            d.join("index.json"),
            serde_json::to_vec_pretty(&self.items)?,
        )?;
        Ok(())
    }

    pub fn read(&self, id: &str) -> Result<Asset> {
        let a = self
            .items
            .iter()
            .find(|i| i.id == id)
            .context(crate::i18n::tr("No such asset"))?;
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        Ok(Asset {
            data: Arc::new(std::fs::read(d.join(format!("{}.{}", a.id, a.ext)))?),
            ..a.clone()
        })
    }

    pub fn remove(&mut self, id: &str) -> Result<()> {
        self.latest_items()?;
        let Some(i) = self.items.iter().position(|a| a.id == id) else {
            return Ok(());
        };
        let a = self.items.remove(i);
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        write_whole(
            d.join("index.json"),
            serde_json::to_vec_pretty(&self.items)?,
        )?;
        std::fs::remove_file(d.join(format!("{}.{}", a.id, a.ext)))?;
        Ok(())
    }

    /// Adds a layout; the same name replaces the previous one.
    pub fn add_layout(&mut self, l: MyLayout) -> Result<()> {
        self.latest_layouts()?;
        self.layouts.retain(|x| x.name != l.name);
        self.layouts.insert(0, l);
        self.save_layouts()
    }

    pub fn remove_layout(&mut self, i: usize) -> Result<()> {
        if let Some(old) = self.layouts.get(i).cloned() {
            self.latest_layouts()?;
            self.layouts.retain(|x| x.name != old.name);
        }
        self.save_layouts()
    }

    /// Adds a character. Under a name already taken only the main look changes.
    pub fn add_person(&mut self, name: &str, c: crate::assets::CharSpec) -> Result<()> {
        self.latest_people()?;
        match self.people.iter_mut().find(|x| x.name == name) {
            Some(h) => h.look = c,
            None => self.people.insert(0, Hero::new(name, c)),
        }
        self.save_people()
    }

    /// Saves a card in place of the one with the name `old`, or as a new one.
    pub fn put_hero(&mut self, old: Option<&str>, h: Hero) -> Result<()> {
        self.latest_people()?;
        match old.and_then(|n| self.people.iter().position(|x| x.name == n)) {
            Some(i) => self.people[i] = h,
            None => self.people.insert(0, h),
        }
        self.save_people()
    }

    /// The saved character with this look and the number of its outfit; none for clothes that
    /// it had before its card was changed.
    pub fn hero_in(&self, c: &crate::assets::CharSpec) -> Option<(usize, Option<usize>)> {
        let all = || self.people.iter().enumerate();
        all()
            .find_map(|(i, h)| Some((i, Some(h.worn(c)?))))
            .or_else(|| all().find(|(_, h)| h.wore(c)).map(|(i, _)| (i, None)))
    }

    pub fn remove_person(&mut self, i: usize) -> Result<()> {
        if let Some(old) = self.people.get(i).cloned() {
            self.latest_people()?;
            let same = self.people.iter().position(|x| *x == old);
            if let Some(i) = same.or_else(|| self.people.iter().position(|x| x.name == old.name)) {
                self.people.remove(i);
            }
        }
        self.save_people()
    }

    /// Adds a look of a balloon; the same name replaces the previous one.
    pub fn add_balloon(&mut self, name: &str, b: crate::model::BubbleObj) -> Result<()> {
        self.latest_balloons()?;
        self.balloons.retain(|x| x.0 != name);
        self.balloons.insert(0, (name.into(), b));
        self.save_balloons()
    }

    pub fn remove_balloon(&mut self, i: usize) -> Result<()> {
        if let Some(old) = self.balloons.get(i).map(|x| x.0.clone()) {
            self.latest_balloons()?;
            self.balloons.retain(|x| x.0 != old);
        }
        self.save_balloons()
    }

    fn save_balloons(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        write_whole(
            d.join("balloons.json"),
            serde_json::to_vec_pretty(&self.balloons)?,
        )?;
        Ok(())
    }

    /// Adds a look of letters; the same name replaces the previous one.
    pub fn add_letters(&mut self, name: &str, b: crate::model::Letters) -> Result<()> {
        self.latest_letters()?;
        self.letters.retain(|x| x.0 != name);
        self.letters.insert(0, (name.into(), b));
        self.save_letters()
    }

    pub fn remove_letters(&mut self, i: usize) -> Result<()> {
        if let Some(old) = self.letters.get(i).map(|x| x.0.clone()) {
            self.latest_letters()?;
            self.letters.retain(|x| x.0 != old);
        }
        self.save_letters()
    }

    fn save_letters(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        write_whole(
            d.join("letters.json"),
            serde_json::to_vec_pretty(&self.letters)?,
        )?;
        Ok(())
    }

    /// Adds things cut out of a picture; the newest come first.
    pub fn add_stamps(&mut self, new: Vec<Asset>) -> Result<()> {
        self.latest_stamps()?;
        let d = self
            .dir
            .clone()
            .context(crate::i18n::tr("No data folder"))?;
        for a in new.into_iter().rev() {
            write_whole(d.join(format!("stamp-{}.{}", a.id, a.ext)), &**a.data)?;
            self.stamps.retain(|s| s.id != a.id);
            self.stamps.insert(
                0,
                Asset {
                    data: Default::default(),
                    ..a
                },
            );
        }
        Ok(write_whole(
            d.join("stamps.json"),
            serde_json::to_vec_pretty(&self.stamps)?,
        )?)
    }

    pub fn read_stamp(&self, id: &str) -> Result<Asset> {
        let a = self
            .stamps
            .iter()
            .find(|i| i.id == id)
            .context(crate::i18n::tr("No such asset"))?;
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        Ok(Asset {
            data: Arc::new(std::fs::read(d.join(format!("stamp-{}.{}", a.id, a.ext)))?),
            ..a.clone()
        })
    }

    /// Brushes made of one's own things. Their pictures go to the store.
    pub fn brushes(&mut self, store: &crate::render::Store) -> Vec<(Row, f32)> {
        let Some(d) = &self.dir else { return vec![] };
        let b = read_brushes(d, &mut self.damaged).unwrap_or_else(|e| {
            self.held = Some(format!("{e:#}"));
            Brushes::default()
        });
        for a in b.pictures {
            if let Ok(data) = std::fs::read(d.join(format!("brush-{}.{}", a.id, a.ext))) {
                store.put(Asset {
                    data: Arc::new(data),
                    ..a
                });
            }
        }
        self.known = b.rows.clone();
        b.rows
    }

    pub fn save_brushes(
        &mut self,
        mut rows: Vec<(Row, f32)>,
        store: &crate::render::Store,
    ) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        let old = read_brushes(d, &mut vec![])?;
        // Brushes made in another window stay.
        let known = std::mem::replace(&mut self.known, rows.clone());
        for r in old.rows {
            if !known.contains(&r) && !rows.contains(&r) {
                rows.push(r);
            }
        }
        let used: std::collections::BTreeSet<&String> = (rows.iter())
            .flat_map(|r| &r.0.own)
            .flat_map(|m| &m.parts)
            .filter_map(|o| match &o.kind {
                crate::model::Kind::Image(i) => Some(&i.asset),
                _ => None,
            })
            .collect();
        let mut pictures: Vec<Asset> = used.iter().filter_map(|id| store.get(id)).collect();
        for a in &pictures {
            write_whole(d.join(format!("brush-{}.{}", a.id, a.ext)), &**a.data)?;
        }
        for a in &old.pictures {
            if used.contains(&a.id) && !pictures.iter().any(|p| p.id == a.id) {
                pictures.push(a.clone());
            }
        }
        // Pictures of deleted brushes are not needed any more.
        for a in old.pictures.iter().filter(|a| !used.contains(&a.id)) {
            let _ = std::fs::remove_file(d.join(format!("brush-{}.{}", a.id, a.ext)));
        }
        let all = Brushes { rows, pictures };
        Ok(write_whole(
            d.join("brushes.json"),
            serde_json::to_vec(&all)?,
        )?)
    }

    pub fn remove_stamp(&mut self, id: &str) -> Result<()> {
        self.latest_stamps()?;
        let Some(i) = self.stamps.iter().position(|a| a.id == id) else {
            return Ok(());
        };
        let a = self.stamps.remove(i);
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        write_whole(
            d.join("stamps.json"),
            serde_json::to_vec_pretty(&self.stamps)?,
        )?;
        Ok(std::fs::remove_file(
            d.join(format!("stamp-{}.{}", a.id, a.ext)),
        )?)
    }

    fn save_people(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        Ok(write_whole(
            d.join("heroes.json"),
            serde_json::to_vec(&self.people)?,
        )?)
    }

    fn save_layouts(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        Ok(write_whole(
            d.join("layouts.json"),
            serde_json::to_vec(&self.layouts)?,
        )?)
    }

    pub fn add_font(&self, name: &str, files: &[Vec<u8>]) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?
            .join("fonts");
        let safe: String = name
            .chars()
            .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
            .collect();
        for (i, f) in files.iter().enumerate() {
            write_whole(d.join(format!("{safe}.{i}.ttf")), f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_windows_do_not_take_heroes_from_each_other() {
        let dir = std::env::temp_dir().join(format!("kadrino-two-{}", std::process::id()));
        let look = |i: usize| crate::assets::cast()[i].1.clone();
        let (mut a, mut b) = (
            Library::at(Some(dir.clone())),
            Library::at(Some(dir.clone())),
        );
        a.add_person("Zoe", look(0)).unwrap();
        b.add_person("Max", look(1)).unwrap();
        a.add_person("Ida", look(2)).unwrap();
        let names = |l: &Library| {
            let mut v: Vec<_> = l.people.iter().map(|h| h.name.clone()).collect();
            v.sort();
            v
        };
        assert_eq!(names(&a), ["Ida", "Max", "Zoe"]);
        // The place on an old list does not point at somebody else.
        let max = b.people.iter().position(|h| h.name == "Max").unwrap();
        b.remove_person(max).unwrap();
        assert_eq!(names(&Library::at(Some(dir.clone()))), ["Ida", "Zoe"]);
        // The same for brushes.
        let store = crate::render::Store::default();
        let brush = |i: usize| {
            let o = crate::model::Object::new(
                "",
                [20.0, 20.0],
                [10.0, 30.0],
                crate::model::Kind::Character(look(i)),
            );
            (Row::of_own(crate::own::models(&[o])), 20.0)
        };
        a.save_brushes(vec![brush(0)], &store).unwrap();
        b.save_brushes(vec![brush(1)], &store).unwrap();
        assert_eq!(Library::at(Some(dir.clone())).brushes(&store).len(), 2);
        a.save_brushes(vec![], &store).unwrap();
        assert_eq!(Library::at(Some(dir.clone())).brushes(&store).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_held_file_is_not_an_empty_one() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("kadrino-held-{}", std::process::id()));
        let look = || crate::assets::cast()[0].1.clone();
        Library::at(Some(dir.clone()))
            .add_person("Zoe", look())
            .unwrap();
        let file = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(dir.join("heroes.json"))
            .unwrap();
        let mut l = Library::at(Some(dir.clone()));
        assert!(l.held.is_some() && l.people.is_empty());
        assert!(l.add_person("Max", look()).is_err());
        drop(file);
        l.add_person("Max", look()).unwrap();
        assert_eq!(Library::at(Some(dir.clone())).people.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn items_persist_between_runs() {
        let d = std::env::temp_dir().join(format!("kadrino-lib-{}", std::process::id()));
        let mut l = Library::at(Some(d.clone()));
        let svg = crate::assets::catalogue()[0].svg.clone().into_bytes();
        let a = crate::render::Store::default()
            .import("City", svg.clone(), "CC0 1.0", "https://example.org", "Ann")
            .unwrap();
        l.add(&a).unwrap();
        l.add(&a).unwrap();
        let mut m = Library::at(Some(d.clone()));
        assert_eq!(m.items.len(), 1);
        assert_eq!(*m.read(&a.id).unwrap().data, svg);
        m.remove(&a.id).unwrap();
        assert!(Library::at(Some(d.clone())).items.is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn own_layouts_fit_other_page_sizes() {
        let dir = std::env::temp_dir().join(format!("kadrino-layouts-{}", std::process::id()));
        let mut l = Library::at(Some(dir.clone()));
        let mut p = Page::print("", 210.0, 297.0);
        p.panels = crate::layouts::grid(&p, 2, 2);
        l.add_layout(MyLayout::from_page("Mine", &p)).unwrap();
        let again = Library::at(Some(dir.clone()));
        assert_eq!(again.layouts, l.layouts);
        l.add_person("Zoe", crate::assets::cast()[0].1.clone())
            .unwrap();
        assert_eq!(Library::at(Some(dir.clone())).people, l.people);
        // The same name keeps the card and changes the look.
        let mut h = l.people[0].clone();
        h.about = "Likes tea".into();
        l.put_hero(Some("Zoe"), h).unwrap();
        l.add_person("Zoe", crate::assets::cast()[1].1.clone())
            .unwrap();
        assert_eq!(l.people.len(), 1);
        assert_eq!(l.people[0].about, "Likes tea");
        assert_eq!(l.hero_in(&crate::assets::cast()[1].1), Some((0, Some(0))));
        l.remove_person(0).unwrap();
        // Characters from before the cards come back when there is no newer file.
        std::fs::remove_file(dir.join("heroes.json")).unwrap();
        let old = vec![("Max", crate::assets::cast()[2].1.clone())];
        write_whole(
            dir.join("characters.json"),
            serde_json::to_vec(&old).unwrap(),
        )
        .unwrap();
        let mut l = Library::at(Some(dir.clone()));
        assert!(l.people[0].name == "Max" && l.people[0].look == old[0].1);
        l.remove_person(0).unwrap();
        assert!(Library::at(Some(dir.clone())).people.is_empty());
        let small = Page::print("", 105.0, 148.0);
        let k = again.layouts[0].panels(&small);
        assert_eq!(k.len(), 4);
        assert!(
            (k[0].bbox().x0 - small.safe().x0).abs() < 1e-3
                && (k[3].bbox().y1 - small.safe().y1).abs() < 1e-3
        );
        l.remove_layout(0).unwrap();
        assert!(Library::at(Some(dir.clone())).layouts.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn one_broken_hero_leaves_the_others_and_a_copy_of_the_file() {
        let dir = std::env::temp_dir().join(format!("kadrino-broken-{}", std::process::id()));
        let mut l = Library::at(Some(dir.clone()));
        for (i, n) in ["Zoe", "Max", "Ann"].into_iter().enumerate() {
            l.add_person(n, crate::assets::cast()[i].1.clone()).unwrap();
        }
        let file = dir.join("heroes.json");
        let mut all: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        all[1]["look"] = "nonsense".into();
        let broken = serde_json::to_vec(&all).unwrap();
        std::fs::write(&file, &broken).unwrap();
        let mut l = Library::at(Some(dir.clone()));
        assert_eq!(l.people.len(), 2);
        assert_eq!(l.damaged.len(), 1);
        l.remove_person(0).unwrap();
        assert_eq!(std::fs::read(&l.damaged[0]).unwrap(), broken);
        // A file that is not a list at all is kept too, and the same one only once.
        std::fs::write(&file, b"{").unwrap();
        for _ in 0..2 {
            let l = Library::at(Some(dir.clone()));
            assert!(l.people.is_empty());
            assert_eq!(std::fs::read(&l.damaged[0]).unwrap(), b"{");
        }
        assert!(!dir.join("heroes.json.damaged-3").exists());
        assert!(!dir.join("heroes.json.new").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
