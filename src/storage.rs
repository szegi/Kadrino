//! The `.comic` project file: a ZIP archive with a description, images and fonts.
use crate::i18n::{Lang, tr};
use crate::model::{Asset, Kind, Page, Project, reserve_ids};
use crate::render::Store;
use crate::text;
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::write::SimpleFileOptions;

const MAX_ENTRY: u64 = 512 * 1024 * 1024;

pub fn used_fonts<'a>(pages: impl Iterator<Item = &'a Page>) -> BTreeSet<String> {
    let mut f = BTreeSet::new();
    for o in pages.flat_map(|p| {
        p.objects
            .iter()
            .chain(p.panels.iter().flat_map(|k| k.objects()))
            .flat_map(|o| std::iter::once(o).chain(o.own_parts()))
    }) {
        match &o.kind {
            Kind::Bubble(b) => f.extend(b.text.fonts()),
            Kind::Text(t) => f.extend(t.text.fonts()),
            _ => {}
        };
    }
    f
}

/// A damaged file can hold numbers that no drawing survives, such as 1e39, which means infinity here.
/// They become zero, and `Project::mend` deals with the rest.
fn tame(json: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    fn walk(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Number(n)
                if n.is_f64() && n.as_f64().is_none_or(|x| x.abs() > 1e6) =>
            {
                *v = 0.0.into()
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(walk),
            serde_json::Value::Object(o) => o.values_mut().for_each(walk),
            _ => {}
        }
    }
    // Ordinary projects have no such numbers and are not read twice.
    let digit = |b: u8| b.is_ascii_digit();
    let big = json
        .windows(3)
        .any(|w| digit(w[0]) && matches!(w[1], b'e' | b'E') && (w[2] == b'+' || digit(w[2])));
    let long = json.split(|b| !digit(*b)).any(|n| n.len() > 18);
    if !big && !long {
        return json.into();
    }
    match serde_json::from_slice::<serde_json::Value>(json) {
        Ok(mut v) => {
            walk(&mut v);
            serde_json::to_vec(&v).map_or(json.into(), Into::into)
        }
        Err(_) => json.into(),
    }
}

/// Writes next to the file and swaps it only at the end, so that a crash during
/// saving does not destroy the previous version.
pub fn save(path: &Path, project: &Project, store: &Store) -> Result<()> {
    let tmp = path.with_extension("comic-tmp");
    let write = || -> Result<()> {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let packed =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let plain = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file("project.json", packed)?;
        z.write_all(&serde_json::to_vec_pretty(project)?)?;
        let used: Vec<Asset> = project
            .used_assets()
            .iter()
            .filter_map(|id| store.get(id))
            .collect();
        z.start_file("assets.json", packed)?;
        z.write_all(&serde_json::to_vec_pretty(&used)?)?;
        for a in &used {
            z.start_file(
                format!("assets/{}.{}", a.id, a.ext),
                if a.ext == "svg" { packed } else { plain },
            )?;
            z.write_all(&a.data)?;
        }
        let mut fonts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in used_fonts(project.every_page()) {
            if text::BUNDLED.iter().any(|b| b.0 == name) {
                continue;
            }
            for (i, f) in text::font_files(&name)
                .iter()
                .flat_map(|v| v.iter())
                .enumerate()
            {
                let file = format!("fonts/{}-{i}.ttf", fonts.len());
                z.start_file(&file, packed)?;
                z.write_all(f)?;
                fonts.entry(name.clone()).or_default().push(file);
            }
        }
        z.start_file("fonts.json", packed)?;
        z.write_all(&serde_json::to_vec_pretty(&fonts)?)?;
        z.finish()?.sync_all()?;
        Ok(())
    };
    if let Err(e) = write().and_then(|_| Ok(std::fs::rename(&tmp, path)?)) {
        let _ = std::fs::remove_file(&tmp);
        let why = e.downcast_ref::<std::io::Error>().map(|e| e.kind());
        let hint = match why {
            Some(std::io::ErrorKind::NotFound) => "No such folder. Choose another place",
            Some(std::io::ErrorKind::PermissionDenied) => {
                "The file or folder is read-only. Save under another name"
            }
            Some(std::io::ErrorKind::StorageFull) => "The disk is full",
            _ => return Err(e.context(crate::i18n::tf("Could not save {}", &[&path.display()]))),
        };
        bail!(crate::i18n::tf(
            "Could not save {}. {hint}",
            &[&path.display(), &tr(hint)]
        ));
    }
    Ok(())
}

fn open(path: &Path) -> Result<std::fs::File> {
    std::fs::File::open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => anyhow::anyhow!(tr("No such file. It may have been moved")),
        std::io::ErrorKind::PermissionDenied => anyhow::anyhow!(tr("No access to the file")),
        _ => e.into(),
    })
}

pub fn load(path: &Path, store: &Store) -> Result<Project> {
    let mut z = zip::ZipArchive::new(open(path)?).map_err(|_| {
        anyhow::anyhow!(tr(
            "The file is damaged or is not a Kadrino project. Choose a .comic file"
        ))
    })?;
    let mut read = |name: &str| -> Result<Vec<u8>> {
        let f = z.by_name(name)?;
        if f.size() > MAX_ENTRY {
            bail!(crate::i18n::tf(
                "The file {name} in the project is too big",
                &[&name]
            ));
        }
        let mut v = vec![];
        f.take(MAX_ENTRY).read_to_end(&mut v)?;
        Ok(v)
    };
    #[derive(serde::Deserialize)]
    struct Made {
        #[serde(default)]
        version: u32,
    }
    let text = read("project.json")?;
    // A newer project can hold things unknown here, so its number is read before the rest.
    if serde_json::from_slice::<Made>(&text).is_ok_and(|m| m.version > crate::model::VERSION) {
        bail!(tr(
            "The project was saved in a newer version of the program"
        ));
    }
    let mut project: Project =
        serde_json::from_slice(&tame(&text)).context(tr("Damaged project description"))?;
    if project.pages.is_empty() {
        bail!(tr("The project has no pages"));
    }
    project.mend();
    // One missing image or font does not close the way to the rest of the work.
    let assets: Vec<serde_json::Value> = read("assets.json")
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    for mut a in assets
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Asset>(v).ok())
    {
        if let Ok(data) = read(&format!("assets/{}.{}", a.id, a.ext)) {
            if a.ext == "svg" && crate::render::too_deep(&data) {
                continue;
            }
            a.data = Arc::new(data);
            store.put(a);
        }
    }
    if let Ok(f) = read("fonts.json") {
        let fonts: BTreeMap<String, Vec<String>> = serde_json::from_slice(&f).unwrap_or_default();
        for (name, files) in fonts {
            let data: Vec<_> = files.iter().filter_map(|f| read(f).ok()).collect();
            if !data.is_empty() {
                text::add_font(&name, data);
            }
        }
    }
    reserve_ids(project.max_id());
    Ok(project)
}

/// The program's data folder. The KADRINO_DATA variable can point to another one,
/// for example on a USB stick.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("KADRINO_DATA") {
        return Some(d.into());
    }
    // Tests must never write to the folder of the person who runs them.
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("kadrino-tests-{}", std::process::id())));
    }
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let at = |name| {
            Some(
                directories::ProjectDirs::from("", "", name)?
                    .data_local_dir()
                    .to_path_buf(),
            )
        };
        Some(moved(at("ComicTool")?, at("Kadrino")?))
    })
    .clone()
}

/// Moves the libraries and the backup from the folder with the old name. When that fails, the old one stays in use.
fn moved(old: PathBuf, new: PathBuf) -> PathBuf {
    if new.exists() || !old.is_dir() {
        return new;
    }
    let ok = new
        .parent()
        .is_some_and(|p| std::fs::create_dir_all(p).is_ok())
        && std::fs::rename(&old, &new).is_ok();
    if ok { new } else { old }
}

/// The language chosen in the View menu.
pub fn read_lang() -> Option<Lang> {
    let s = std::fs::read_to_string(data_dir()?.join("language.txt")).ok()?;
    Lang::ALL.iter().find(|l| l.1 == s.trim()).map(|l| l.0)
}

pub fn write_lang(l: Lang) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    Ok(std::fs::write(
        d.join("language.txt"),
        Lang::ALL[l as usize].1,
    )?)
}

/// Online sources that the person turned off, one name in a line.
pub fn read_sources_off() -> Vec<crate::online::Source> {
    let s = data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("sources-off.txt")).ok())
        .unwrap_or_default();
    crate::online::SOURCES
        .iter()
        .filter(|a| s.lines().any(|l| l.trim() == a.key))
        .map(|a| a.source)
        .collect()
}

pub fn write_sources_off(off: &[crate::online::Source]) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    let s: String = off.iter().map(|s| format!("{}\n", s.about().key)).collect();
    Ok(std::fs::write(d.join("sources-off.txt"), s)?)
}

/// Projects opened or saved lately, the newest first.
pub fn read_recent() -> Vec<PathBuf> {
    let s = data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("recent.txt")).ok())
        .unwrap_or_default();
    s.lines()
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect()
}

pub fn note_recent(path: &Path, picture: Option<&[u8]>) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(d.join("recent"))?;
    let path = std::path::absolute(path)?;
    if let (Some(b), Some(f)) = (picture, recent_picture(&path)) {
        std::fs::write(f, b)?;
    }
    let mut v = read_recent();
    v.retain(|p| *p != path);
    v.insert(0, path);
    for old in v.drain(v.len().min(8)..) {
        if let Some(f) = recent_picture(&old) {
            let _ = std::fs::remove_file(f);
        }
    }
    write_recent(&v)
}

fn write_recent(v: &[PathBuf]) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    let s: String = v.iter().map(|p| format!("{}\n", p.display())).collect();
    Ok(std::fs::write(d.join("recent.txt"), s)?)
}

/// Takes a project off the list; the project itself stays.
pub fn forget_recent(path: &Path) -> Result<()> {
    if let Some(f) = recent_picture(path) {
        let _ = std::fs::remove_file(f);
    }
    let mut v = read_recent();
    v.retain(|p| p != path);
    write_recent(&v)
}

pub fn recent_picture(path: &Path) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    path.hash(&mut h);
    Some(
        data_dir()?
            .join("recent")
            .join(format!("{:016x}.png", h.finish())),
    )
}

/// Descriptions that were already shown once.
pub fn read_hints() -> std::collections::HashSet<String> {
    let s = data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("hints-seen.txt")).ok())
        .unwrap_or_default();
    s.lines().map(str::to_string).collect()
}

/// A lost note only means that a description shows once more.
pub fn note_hint(key: &str) {
    use std::io::Write;
    if let Some(d) = data_dir() {
        let _ = std::fs::create_dir_all(&d);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(d.join("hints-seen.txt"))
        {
            let _ = writeln!(f, "{key}");
        }
    }
}

/// Lists that were left unfolded with "More".
pub fn read_more() -> std::collections::BTreeSet<String> {
    let s = data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("more.txt")).ok())
        .unwrap_or_default();
    s.lines().map(str::to_string).collect()
}

/// A lost note only means that a list starts folded.
pub fn note_more(what: &str, open: bool) {
    let mut v = read_more();
    if open {
        v.insert(what.into())
    } else {
        v.remove(what)
    };
    if let Some(d) = data_dir() {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(
            d.join("more.txt"),
            v.into_iter().collect::<Vec<_>>().join("\n"),
        );
    }
}

/// The light, the dark or the system theme.
pub fn read_look() -> crate::app::Look {
    let s = data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("theme.txt")).ok())
        .unwrap_or_default();
    crate::app::Look::ALL
        .iter()
        .find(|l| l.2 == s.trim())
        .map_or_else(Default::default, |l| l.0)
}

pub fn write_look(look: crate::app::Look) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    Ok(std::fs::write(
        d.join("theme.txt"),
        crate::app::Look::ALL
            .iter()
            .find(|l| l.0 == look)
            .map_or("", |l| l.2),
    )?)
}

/// Whether the panels around a changed one adapt to it.
pub fn read_follow() -> bool {
    !data_dir().is_some_and(|d| d.join("neighbours-stay.txt").exists())
}

pub fn write_follow(on: bool) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    let f = d.join("neighbours-stay.txt");
    if on && f.exists() {
        std::fs::remove_file(f)?;
    } else if !on {
        std::fs::write(f, "")?;
    }
    Ok(())
}

/// The export settings used last, kept for the next run.
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedExport {
    format: usize,
    dpi: f32,
    bleed: bool,
    split: bool,
    all: bool,
    platform: usize,
    jpeg: bool,
    ink: u8,
    booklet: bool,
    gray: bool,
}

pub fn write_export(e: &crate::app::ExportState) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    let s = SavedExport {
        format: e.format,
        dpi: e.dpi,
        bleed: e.bleed,
        split: e.split,
        all: e.all,
        platform: e.platform,
        jpeg: e.jpeg,
        ink: e.ink as u8,
        booklet: e.booklet,
        gray: e.gray,
    };
    Ok(std::fs::write(
        d.join("export.json"),
        serde_json::to_vec(&s)?,
    )?)
}

pub fn read_export(e: &mut crate::app::ExportState) {
    use crate::export::{Ink, PLATFORMS};
    let Some(s) = data_dir()
        .and_then(|d| std::fs::read(d.join("export.json")).ok())
        .and_then(|v| serde_json::from_slice::<SavedExport>(&v).ok())
    else {
        return;
    };
    (e.format, e.dpi, e.bleed, e.split, e.all) = (
        s.format.min(3),
        s.dpi.clamp(72.0, 1200.0),
        s.bleed,
        s.split,
        s.all,
    );
    (e.platform, e.jpeg, e.booklet, e.gray) = (
        s.platform.min(PLATFORMS.len() - 1),
        s.jpeg,
        s.booklet,
        s.gray,
    );
    e.ink = [Ink::Color, Ink::Gray, Ink::Mono][s.ink.min(2) as usize];
}

/// Older versions had Polish file names in the data folder. Existing new files are never replaced.
pub fn rename_old_files() {
    const NAMES: [(&str, &str); 7] = [
        ("autozapis.comic", "autosave.comic"),
        ("wielkosc.txt", "ui-scale.txt"),
        ("biblioteka", "library"),
        ("library/czcionki", "library/fonts"),
        ("library/spis.json", "library/index.json"),
        ("library/uklady.json", "library/layouts.json"),
        ("library/postacie.json", "library/characters.json"),
    ];
    let Some(d) = data_dir() else { return };
    for (old, new) in NAMES.map(|(a, b)| (d.join(a), d.join(b))) {
        if old.exists() && !new.exists() {
            let _ = std::fs::rename(old, new);
        }
    }
}

/// The place of the automatic copy. Every open window has one of its own, and a window takes
/// over a copy left by one that did not close properly.
pub fn autosave_path() -> Option<PathBuf> {
    static MINE: std::sync::OnceLock<Option<(PathBuf, Option<std::fs::File>)>> =
        std::sync::OnceLock::new();
    MINE.get_or_init(|| {
        let d = data_dir()?;
        std::fs::create_dir_all(&d).ok()?;
        Some(free_copy(&d).unwrap_or_else(|| (d.join("autosave.comic"), None)))
    })
    .as_ref()
    .map(|m| m.0.clone())
}

/// A copy that no open window holds: first one with something in it.
fn free_copy(d: &Path) -> Option<(PathBuf, Option<std::fs::File>)> {
    let all: Vec<PathBuf> = (1..=50)
        .map(|n| match n {
            1 => d.join("autosave.comic"),
            n => d.join(format!("autosave-{n}.comic")),
        })
        .collect();
    let (full, empty): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| p.exists());
    full.into_iter().chain(empty).find_map(|p| {
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(p.with_extension("lock"))
            .ok()?;
        // The system lets go of the lock also after a crash.
        match f.try_lock() {
            Err(std::fs::TryLockError::WouldBlock) => None,
            _ => Some((p, Some(f))),
        }
    })
}

/// Puts an automatic copy that cannot be read under another name, so that the next copy does
/// not replace it.
pub fn keep_bad_copy(p: &Path) -> Option<PathBuf> {
    (1..1000)
        .map(|n| p.with_file_name(format!("autosave-damaged-{n}.comic")))
        .find(|q| !q.exists())
        .filter(|q| std::fs::rename(p, q).is_ok())
}

/// When and how big a file was, to notice that another program has changed it.
pub fn stamp(p: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn every_window_has_its_own_copy_and_takes_over_a_lost_one() {
        let d = std::env::temp_dir().join(format!("kadrino-copies-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let a = free_copy(&d).unwrap();
        let b = free_copy(&d).unwrap();
        assert!(a.0 != b.0);
        std::fs::write(&b.0, "work").unwrap();
        assert!(free_copy(&d).unwrap().0 != b.0);
        let lost = b.0.clone();
        drop((a, b));
        assert_eq!(free_copy(&d).unwrap().0, lost);
        // A copy that cannot be read makes room for the next one and stays.
        let kept = keep_bad_copy(&lost).unwrap();
        assert!(!lost.exists() && std::fs::read(kept).unwrap() == b"work");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_lost_font_or_picture_does_not_close_the_project() {
        use std::io::Write;
        let p = std::env::temp_dir().join(format!("kadrino-lost-{}.comic", std::process::id()));
        let write = |project: &str| {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            for (name, text) in [
                ("project.json", project),
                ("assets.json", r#"[{"id": 5}]"#),
                ("fonts.json", r#"{"Gone": ["fonts/0-0.ttf"]}"#),
            ] {
                z.start_file(name, SimpleFileOptions::default()).unwrap();
                z.write_all(text.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        };
        let store = Store::default();
        write(&serde_json::to_string(&Project::new("A")).unwrap());
        assert_eq!(load(&p, &store).unwrap().name, "A");
        write(r#"{"version": 9999, "pages": [{"kind": "Hologram"}]}"#);
        let e = format!("{:#}", load(&p, &store).unwrap_err());
        assert!(e.contains("newer version"), "{e}");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn project_survives_save_and_load() {
        let store = Store::default();
        let svg = crate::assets::catalogue()[0].svg.clone();
        let a = store
            .import("City", svg.into_bytes(), "own", "built-in", "")
            .unwrap();
        let mut p = Project::new("Test żółw");
        let img = ImageObj {
            asset: a.id.clone(),
            fill: true,
            focus: a.focus,
            zoom: 1.0,
            tile: None,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        };
        p.pages[0].panels[0]
            .layer_mut(L_BG)
            .objects
            .push(Object::new(
                "background",
                [0.0; 2],
                [1.0; 2],
                Kind::Image(img),
            ));
        let f = std::env::temp_dir().join(format!("kadrino-test-{}.comic", std::process::id()));
        save(&f, &p, &store).unwrap();
        let other = Store::default();
        let q = load(&f, &other).unwrap();
        std::fs::remove_file(&f).unwrap();
        assert_eq!(p, q);
        assert_eq!(other.get(&a.id).unwrap().data, a.data);
        assert!(new_id() > q.max_id());
    }

    #[test]
    fn broken_numbers_are_mended() {
        let mut p = Project::new("t");
        p.pages.push(p.pages[0].clone());
        p.pages[1].id = u64::MAX;
        p.pages[1].h = -1.0;
        p.mend();
        assert!(p.pages[1].id < 1 << 60 && p.pages[1].id != p.pages[0].id && p.pages[1].h > 0.0);
        assert!(
            p.pages[0]
                .panels
                .iter()
                .all(|a| p.pages[1].panels.iter().all(|b| a.id != b.id))
        );
    }

    #[test]
    fn data_from_the_old_name_is_kept() {
        let d = std::env::temp_dir().join(format!("kadrino-data-{}", std::process::id()));
        let (old, new) = (d.join("ComicTool/data"), d.join("Kadrino/data"));
        assert_eq!(moved(old.clone(), new.clone()), new);
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("a"), "1").unwrap();
        assert_eq!(moved(old.clone(), new.clone()), new);
        assert!(new.join("a").exists() && !old.exists());
        // The old folder no longer overwrites the new one.
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(moved(old.clone(), new.clone()), new);
        assert!(old.exists() && new.join("a").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_damaged_project_with_endless_numbers_can_be_drawn() {
        let mut p = Project::new("p");
        let mut page = Page::print("", 100.0, 100.0);
        page.insert(
            None,
            L_INK,
            Object::drawn(
                "",
                StrokeObj {
                    width: 1.0,
                    ..StrokeObj::default()
                },
                &[[10.0, 10.0], [50.0, 30.0], [90.0, 10.0]],
                &[],
            ),
        );
        let mut t = Object::new(
            "",
            [50.0, 50.0],
            [40.0, 8.0],
            Kind::Text(TextObj::plain("wave")),
        );
        t.lay_along(&[[10.0, 50.0], [90.0, 60.0]]);
        page.insert(None, L_TEXT, t);
        page.insert(
            None,
            L_TEXT,
            Object::new(
                "",
                [50.0, 80.0],
                [30.0, 15.0],
                Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "A")),
            ),
        );
        p.pages = vec![page];
        let plain = serde_json::to_vec(&p).unwrap();
        assert!(matches!(tame(&plain), std::borrow::Cow::Borrowed(_)));
        // Every number with a fraction in turn becomes endless.
        fn spoil(v: &mut serde_json::Value, left: &mut usize) {
            match v {
                serde_json::Value::Number(n) if n.is_f64() => {
                    if *left == 0 {
                        *v = 1e39.into();
                    }
                    *left = left.wrapping_sub(1);
                }
                serde_json::Value::Array(a) => a.iter_mut().for_each(|v| spoil(v, left)),
                serde_json::Value::Object(o) => o.values_mut().for_each(|v| spoil(v, left)),
                _ => {}
            }
        }
        let store = Store::default();
        for i in 0..10_000 {
            let (mut v, mut left) = (
                serde_json::from_slice::<serde_json::Value>(&plain).unwrap(),
                i,
            );
            spoil(&mut v, &mut left);
            if left <= i {
                assert!(i > 40, "{i}");
                return;
            }
            let mut p: Project =
                serde_json::from_slice(&tame(&serde_json::to_vec(&v).unwrap())).unwrap();
            p.mend();
            let page = p.pages[0].clone();
            // A page without a size is refused with an error; it must only not stop the program.
            let _ = store.render(&page, page.trim(), 0.5, true);
        }
        panic!("no end");
    }
}
