//! Drawings that were read once. The preview draws the same people, words and crowds again after
//! every change, and reading their description takes longer than drawing them. So a longer part
//! of a page goes to it as a picture with an address (`part:`), and `render::Store` finds the
//! drawing here. The export has everything written out.

use resvg::usvg::{Options, Tree};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Shorter ones are read as quickly as they are found here.
pub(crate) const LONG: usize = 1500;

/// How many bytes of descriptions are kept; what is made of them takes several times more.
const KEPT: usize = 24_000_000;

/// What was needed just now stays, whatever its size: the address may be still on its way.
const FRESH: Duration = Duration::from_secs(20);

struct Part {
    tree: Arc<OnceLock<Option<(Tree, usize)>>>,
    used: Instant,
}

static PARTS: Mutex<Option<HashMap<String, Part>>> = Mutex::new(None);

/// A drawing known by `key`, as an SVG element. `make` writes it when it is needed for the first
/// time. `None` when it cannot be kept: it has pictures inside, or it is broken.
pub(crate) fn picture(key: &impl Hash, make: impl FnOnce() -> String) -> Option<String> {
    let half = |salt: u8| {
        let mut h = DefaultHasher::new();
        (salt, key).hash(&mut h);
        h.finish()
    };
    let name = format!("{:016x}{:016x}", half(1), half(2));
    let cell = {
        let mut all = PARTS.lock().unwrap();
        let all = all.get_or_insert_default();
        let now = Instant::now();
        let p = all.entry(name.clone()).or_insert_with(|| Part {
            tree: Default::default(),
            used: now,
        });
        p.used = now;
        p.tree.clone()
    };
    let mut new = false;
    let known = cell.get_or_init(|| {
        new = true;
        read(&make())
    });
    let ok = known.is_some();
    if new {
        tidy();
    }
    // The element is as big as the box below, so it is never left out as lying beside the view;
    // `vendor/resvg` looks at what is really drawn.
    ok.then(|| {
        format!(
            r##"<image xlink:href="part:{name}" x="-4096" y="-4096" width="8192" height="8192"/>"##
        )
    })
}

fn read(part: &str) -> Option<(Tree, usize)> {
    if part.contains("<image") {
        return None;
    }
    let whole = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="8192" height="8192" viewBox="-4096 -4096 8192 8192">{part}</svg>"##
    );
    let t = Tree::from_str(&whole, &Options::default()).ok()?;
    Some((t, part.len()))
}

/// Forgets what was not needed for the longest time.
fn tidy() {
    let mut all = PARTS.lock().unwrap();
    let Some(all) = all.as_mut() else { return };
    let size = |p: &Part| p.tree.get().and_then(|t| t.as_ref()).map_or(100, |t| t.1);
    let mut sum: usize = all.values().map(size).sum();
    if sum <= KEPT {
        return;
    }
    let mut old: Vec<(Instant, String)> = (all.iter())
        .filter(|p| p.1.used.elapsed() > FRESH)
        .map(|(k, p)| (p.used, k.clone()))
        .collect();
    old.sort();
    for (_, k) in old {
        if sum <= KEPT * 3 / 4 {
            break;
        }
        sum -= all.remove(&k).as_ref().map_or(0, size);
    }
}

/// The drawing with this address.
pub(crate) fn find(name: &str) -> Option<Tree> {
    let cell = {
        let mut all = PARTS.lock().unwrap();
        let p = all.as_mut()?.get_mut(name)?;
        p.used = Instant::now();
        p.tree.clone()
    };
    cell.get()?.as_ref().map(|t| t.0.clone())
}
