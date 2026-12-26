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

pub fn used_fonts(pages: &[Page]) -> BTreeSet<String> {
    let mut f = BTreeSet::new();
    for o in pages.iter().flat_map(|p| p.objects.iter().chain(p.panels.iter().flat_map(|k| k.objects()))) {
        match &o.kind {
            Kind::Bubble(b) => f.extend(b.text.fonts()),
            Kind::Text(t) => f.extend(t.text.fonts()),
            _ => {}
        };
    }
    f
}

/// Writes next to the file and swaps it only at the end, so that a crash during
/// saving does not destroy the previous version.
pub fn save(path: &Path, project: &Project, store: &Store) -> Result<()> {
    let tmp = path.with_extension("comic-tmp");
    let write = || -> Result<()> {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let packed = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let plain = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        z.start_file("project.json", packed)?;
        z.write_all(&serde_json::to_vec_pretty(project)?)?;
        let used: Vec<Asset> = project.used_assets().iter().filter_map(|id| store.get(id)).collect();
        z.start_file("assets.json", packed)?;
        z.write_all(&serde_json::to_vec_pretty(&used)?)?;
        for a in &used {
            z.start_file(format!("assets/{}.{}", a.id, a.ext), if a.ext == "svg" { packed } else { plain })?;
            z.write_all(&a.data)?;
        }
        let mut fonts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in used_fonts(&project.pages) {
            if text::BUNDLED.iter().any(|b| b.0 == name) {
                continue;
            }
            for (i, f) in text::font_files(&name).iter().flat_map(|v| v.iter()).enumerate() {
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
            Some(std::io::ErrorKind::PermissionDenied) => "The file or folder is read-only. Save under another name",
            Some(std::io::ErrorKind::StorageFull) => "The disk is full",
            _ => return Err(e.context(crate::i18n::tf("Could not save {}", &[&path.display()]))),
        };
        bail!(crate::i18n::tf("Could not save {}. {hint}", &[&path.display(), &tr(hint)]));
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
    let mut z = zip::ZipArchive::new(open(path)?).map_err(|_| anyhow::anyhow!(tr("The file is damaged or is not a Kadrino project. Choose a .comic file")))?;
    let mut read = |name: &str| -> Result<Vec<u8>> {
        let f = z.by_name(name)?;
        if f.size() > MAX_ENTRY {
            bail!(crate::i18n::tf("The file {name} in the project is too big", &[&name]));
        }
        let mut v = vec![];
        f.take(MAX_ENTRY).read_to_end(&mut v)?;
        Ok(v)
    };
    let mut project: Project = serde_json::from_slice(&read("project.json")?).context(tr("Damaged project description"))?;
    if project.version > crate::model::VERSION {
        bail!(tr("The project was saved in a newer version of the program"));
    }
    if project.pages.is_empty() {
        bail!(tr("The project has no pages"));
    }
    project.mend();
    let assets: Vec<Asset> = serde_json::from_slice(&read("assets.json")?)?;
    for mut a in assets {
        // One missing image does not close the way to the rest of the work.
        if let Ok(data) = read(&format!("assets/{}.{}", a.id, a.ext)) {
            a.data = Arc::new(data);
            store.put(a);
        }
    }
    if let Ok(f) = read("fonts.json") {
        let fonts: BTreeMap<String, Vec<String>> = serde_json::from_slice(&f)?;
        for (name, files) in fonts {
            let data = files.iter().map(|f| read(f)).collect::<Result<Vec<_>>>()?;
            text::add_font(&name, data);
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
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let at = |name| Some(directories::ProjectDirs::from("", "", name)?.data_local_dir().to_path_buf());
        Some(moved(at("ComicTool")?, at("Kadrino")?))
    })
    .clone()
}

/// Moves the libraries and the backup from the folder with the old name. When that fails, the old one stays in use.
fn moved(old: PathBuf, new: PathBuf) -> PathBuf {
    if new.exists() || !old.is_dir() {
        return new;
    }
    let ok = new.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::rename(&old, &new).is_ok();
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
    Ok(std::fs::write(d.join("language.txt"), Lang::ALL[l as usize].1)?)
}

/// Online sources that the person turned off, one name in a line.
pub fn read_sources_off() -> Vec<crate::online::Source> {
    let s = data_dir().and_then(|d| std::fs::read_to_string(d.join("sources-off.txt")).ok()).unwrap_or_default();
    crate::online::SOURCES.iter().filter(|a| s.lines().any(|l| l.trim() == a.key)).map(|a| a.source).collect()
}

pub fn write_sources_off(off: &[crate::online::Source]) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    let s: String = off.iter().map(|s| format!("{}\n", s.about().key)).collect();
    Ok(std::fs::write(d.join("sources-off.txt"), s)?)
}

/// Projects opened or saved lately, the newest first.
pub fn read_recent() -> Vec<PathBuf> {
    let s = data_dir().and_then(|d| std::fs::read_to_string(d.join("recent.txt")).ok()).unwrap_or_default();
    s.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()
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
    Some(data_dir()?.join("recent").join(format!("{:016x}.png", h.finish())))
}

/// Descriptions that were already shown once.
pub fn read_hints() -> std::collections::HashSet<String> {
    let s = data_dir().and_then(|d| std::fs::read_to_string(d.join("hints-seen.txt")).ok()).unwrap_or_default();
    s.lines().map(str::to_string).collect()
}

/// A lost note only means that a description shows once more.
pub fn note_hint(key: &str) {
    use std::io::Write;
    if let Some(d) = data_dir() {
        let _ = std::fs::create_dir_all(&d);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("hints-seen.txt")) {
            let _ = writeln!(f, "{key}");
        }
    }
}

/// Lists that were left unfolded with "More".
pub fn read_more() -> std::collections::BTreeSet<String> {
    let s = data_dir().and_then(|d| std::fs::read_to_string(d.join("more.txt")).ok()).unwrap_or_default();
    s.lines().map(str::to_string).collect()
}

/// A lost note only means that a list starts folded.
pub fn note_more(what: &str, open: bool) {
    let mut v = read_more();
    if open { v.insert(what.into()) } else { v.remove(what) };
    if let Some(d) = data_dir() {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("more.txt"), v.into_iter().collect::<Vec<_>>().join("\n"));
    }
}

/// The light, the dark or the system theme.
pub fn read_look() -> crate::app::Look {
    let s = data_dir().and_then(|d| std::fs::read_to_string(d.join("theme.txt")).ok()).unwrap_or_default();
    crate::app::Look::ALL.iter().find(|l| l.2 == s.trim()).map_or_else(Default::default, |l| l.0)
}

pub fn write_look(look: crate::app::Look) -> Result<()> {
    let d = data_dir().context(tr("No data folder"))?;
    std::fs::create_dir_all(&d)?;
    Ok(std::fs::write(d.join("theme.txt"), crate::app::Look::ALL.iter().find(|l| l.0 == look).map_or("", |l| l.2))?)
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
    let s = SavedExport { format: e.format, dpi: e.dpi, bleed: e.bleed, split: e.split, all: e.all, platform: e.platform, jpeg: e.jpeg, ink: e.ink as u8, booklet: e.booklet, gray: e.gray };
    Ok(std::fs::write(d.join("export.json"), serde_json::to_vec(&s)?)?)
}

pub fn read_export(e: &mut crate::app::ExportState) {
    use crate::export::{Ink, PLATFORMS};
    let Some(s) = data_dir().and_then(|d| std::fs::read(d.join("export.json")).ok()).and_then(|v| serde_json::from_slice::<SavedExport>(&v).ok()) else { return };
    (e.format, e.dpi, e.bleed, e.split, e.all) = (s.format.min(3), s.dpi.clamp(72.0, 1200.0), s.bleed, s.split, s.all);
    (e.platform, e.jpeg, e.booklet, e.gray) = (s.platform.min(PLATFORMS.len() - 1), s.jpeg, s.booklet, s.gray);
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

pub fn autosave_path() -> Option<PathBuf> {
    let d = data_dir()?;
    std::fs::create_dir_all(&d).ok()?;
    Some(d.join("autosave.comic"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn project_survives_save_and_load() {
        let store = Store::default();
        let svg = crate::assets::catalogue()[0].svg.clone();
        let a = store.import("City", svg.into_bytes(), "own", "built-in", "").unwrap();
        let mut p = Project::new("Test żółw");
        let img = ImageObj { asset: a.id.clone(), fill: true, focus: a.focus, zoom: 1.0, tile: None, recolor: Default::default(), photo: Default::default(), origin: None, turn: 0.0, shift: [0.0; 2] };
        p.pages[0].panels[0].layer_mut(L_BG).objects.push(Object::new("background", [0.0; 2], [1.0; 2], Kind::Image(img)));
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
        assert!(p.pages[0].panels.iter().all(|a| p.pages[1].panels.iter().all(|b| a.id != b.id)));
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
}
