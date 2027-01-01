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
        };
        if let Some(d) = &l.dir {
            let _ = std::fs::create_dir_all(d.join("fonts"));
            l.items = std::fs::read(d.join("index.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            l.layouts = std::fs::read(d.join("layouts.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            l.people = std::fs::read(d.join("heroes.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_else(|| before_cards(d));
            l.people.iter_mut().for_each(Hero::mend);
            l.balloons = std::fs::read(d.join("balloons.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            l.letters = std::fs::read(d.join("letters.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            l.stamps = std::fs::read(d.join("stamps.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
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

    pub fn add(&mut self, a: &Asset) -> Result<()> {
        if self.items.iter().any(|i| i.id == a.id) {
            return Ok(());
        }
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        std::fs::write(d.join(format!("{}.{}", a.id, a.ext)), &**a.data)?;
        self.items.insert(
            0,
            Asset {
                data: Default::default(),
                ..a.clone()
            },
        );
        std::fs::write(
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
        let Some(i) = self.items.iter().position(|a| a.id == id) else {
            return Ok(());
        };
        let a = self.items.remove(i);
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        std::fs::write(
            d.join("index.json"),
            serde_json::to_vec_pretty(&self.items)?,
        )?;
        std::fs::remove_file(d.join(format!("{}.{}", a.id, a.ext)))?;
        Ok(())
    }

    /// Adds a layout; the same name replaces the previous one.
    pub fn add_layout(&mut self, l: MyLayout) -> Result<()> {
        self.layouts.retain(|x| x.name != l.name);
        self.layouts.insert(0, l);
        self.save_layouts()
    }

    pub fn remove_layout(&mut self, i: usize) -> Result<()> {
        if i < self.layouts.len() {
            self.layouts.remove(i);
        }
        self.save_layouts()
    }

    /// Adds a character. Under a name already taken only the main look changes.
    pub fn add_person(&mut self, name: &str, c: crate::assets::CharSpec) -> Result<()> {
        match self.people.iter_mut().find(|x| x.name == name) {
            Some(h) => h.look = c,
            None => self.people.insert(0, Hero::new(name, c)),
        }
        self.save_people()
    }

    /// Saves a card in place of the one with the name `old`, or as a new one.
    pub fn put_hero(&mut self, old: Option<&str>, h: Hero) -> Result<()> {
        match old.and_then(|n| self.people.iter().position(|x| x.name == n)) {
            Some(i) => self.people[i] = h,
            None => self.people.insert(0, h),
        }
        self.save_people()
    }

    /// The saved character with this look and the number of its outfit.
    pub fn hero_in(&self, c: &crate::assets::CharSpec) -> Option<(usize, usize)> {
        (self.people.iter().enumerate()).find_map(|(i, h)| Some((i, h.worn(c)?)))
    }

    pub fn remove_person(&mut self, i: usize) -> Result<()> {
        if i < self.people.len() {
            self.people.remove(i);
        }
        self.save_people()
    }

    /// Adds a look of a balloon; the same name replaces the previous one.
    pub fn add_balloon(&mut self, name: &str, b: crate::model::BubbleObj) -> Result<()> {
        self.balloons.retain(|x| x.0 != name);
        self.balloons.insert(0, (name.into(), b));
        self.save_balloons()
    }

    pub fn remove_balloon(&mut self, i: usize) -> Result<()> {
        if i < self.balloons.len() {
            self.balloons.remove(i);
        }
        self.save_balloons()
    }

    fn save_balloons(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        std::fs::write(
            d.join("balloons.json"),
            serde_json::to_vec_pretty(&self.balloons)?,
        )?;
        Ok(())
    }

    /// Adds a look of letters; the same name replaces the previous one.
    pub fn add_letters(&mut self, name: &str, b: crate::model::Letters) -> Result<()> {
        self.letters.retain(|x| x.0 != name);
        self.letters.insert(0, (name.into(), b));
        self.save_letters()
    }

    pub fn remove_letters(&mut self, i: usize) -> Result<()> {
        if i < self.letters.len() {
            self.letters.remove(i);
        }
        self.save_letters()
    }

    fn save_letters(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        std::fs::write(
            d.join("letters.json"),
            serde_json::to_vec_pretty(&self.letters)?,
        )?;
        Ok(())
    }

    /// Adds things cut out of a picture; the newest come first.
    pub fn add_stamps(&mut self, new: Vec<Asset>) -> Result<()> {
        let d = self
            .dir
            .clone()
            .context(crate::i18n::tr("No data folder"))?;
        for a in new.into_iter().rev() {
            std::fs::write(d.join(format!("stamp-{}.{}", a.id, a.ext)), &**a.data)?;
            self.stamps.retain(|s| s.id != a.id);
            self.stamps.insert(
                0,
                Asset {
                    data: Default::default(),
                    ..a
                },
            );
        }
        Ok(std::fs::write(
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
    pub fn brushes(&self, store: &crate::render::Store) -> Vec<(Row, f32)> {
        let Some(d) = &self.dir else { return vec![] };
        let b: Brushes = std::fs::read(d.join("brushes.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        for a in b.pictures {
            if let Ok(data) = std::fs::read(d.join(format!("brush-{}.{}", a.id, a.ext))) {
                store.put(Asset {
                    data: Arc::new(data),
                    ..a
                });
            }
        }
        let mut rows = b.rows;
        rows.iter_mut().for_each(|r| r.0.mend());
        rows.retain(|r| !r.0.own.is_empty() && r.1.is_finite());
        rows
    }

    pub fn save_brushes(&self, rows: Vec<(Row, f32)>, store: &crate::render::Store) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        let old: Brushes = std::fs::read(d.join("brushes.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let used: std::collections::BTreeSet<&String> = (rows.iter())
            .flat_map(|r| &r.0.own)
            .flat_map(|m| &m.parts)
            .filter_map(|o| match &o.kind {
                crate::model::Kind::Image(i) => Some(&i.asset),
                _ => None,
            })
            .collect();
        let pictures: Vec<Asset> = used.iter().filter_map(|id| store.get(id)).collect();
        for a in &pictures {
            std::fs::write(d.join(format!("brush-{}.{}", a.id, a.ext)), &**a.data)?;
        }
        // Pictures of deleted brushes are not needed any more.
        for a in old.pictures.iter().filter(|a| !used.contains(&a.id)) {
            let _ = std::fs::remove_file(d.join(format!("brush-{}.{}", a.id, a.ext)));
        }
        let all = Brushes { rows, pictures };
        Ok(std::fs::write(
            d.join("brushes.json"),
            serde_json::to_vec(&all)?,
        )?)
    }

    pub fn remove_stamp(&mut self, id: &str) -> Result<()> {
        let Some(i) = self.stamps.iter().position(|a| a.id == id) else {
            return Ok(());
        };
        let a = self.stamps.remove(i);
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        std::fs::write(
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
        Ok(std::fs::write(
            d.join("heroes.json"),
            serde_json::to_vec(&self.people)?,
        )?)
    }

    fn save_layouts(&self) -> Result<()> {
        let d = self
            .dir
            .as_ref()
            .context(crate::i18n::tr("No data folder"))?;
        Ok(std::fs::write(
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
            std::fs::write(d.join(format!("{safe}.{i}.ttf")), f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        l.people[0].about = "Likes tea".into();
        l.add_person("Zoe", crate::assets::cast()[1].1.clone())
            .unwrap();
        assert_eq!(l.people.len(), 1);
        assert_eq!(l.people[0].about, "Likes tea");
        assert_eq!(l.hero_in(&crate::assets::cast()[1].1), Some((0, 0)));
        l.remove_person(0).unwrap();
        // Characters from before the cards come back when there is no newer file.
        std::fs::remove_file(dir.join("heroes.json")).unwrap();
        let old = vec![("Max", crate::assets::cast()[2].1.clone())];
        std::fs::write(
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
}
