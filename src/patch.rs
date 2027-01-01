//! What changed between two versions of a page, so that the preview draws only that part again.

use crate::model::{Kind, Object, Page, Panel, Rect};
use std::collections::HashMap;

/// A little more than what is drawn: thin lines and soft edges lie on the border.
const SPARE: f32 = 1.5;

/// The places that look different in `new`. `None` when the whole page has to be drawn.
pub fn changed(old: &Page, new: &Page) -> Option<Vec<Rect>> {
    if old.wrap.is_some() || new.wrap.is_some() || old.id != new.id {
        return None;
    }
    if bare(old) != bare(new) {
        return None;
    }
    let mut out = vec![];
    compare(&old.objects, &new.objects, None, &mut out)?;
    for (a, b) in old.panels.iter().zip(&new.panels) {
        for (l, m) in a.layers.iter().zip(&b.layers) {
            compare(&l.objects, &m.objects, Some(b), &mut out)?;
        }
    }
    Some(joined(out))
}

/// The page without its objects.
fn bare(p: &Page) -> Page {
    let mut p = p.clone();
    p.objects.clear();
    for l in p.panels.iter_mut().flat_map(|k| &mut k.layers) {
        l.objects.clear();
    }
    p
}

fn link(o: &Object) -> u64 {
    match &o.kind {
        Kind::Bubble(b) => b.link,
        _ => 0,
    }
}

fn compare(a: &[Object], b: &[Object], k: Option<&Panel>, out: &mut Vec<Rect>) -> Option<()> {
    if a == b {
        return Some(());
    }
    let (was, now): (HashMap<u64, &Object>, HashMap<u64, &Object>) = (
        a.iter().map(|o| (o.id, o)).collect(),
        b.iter().map(|o| (o.id, o)).collect(),
    );
    // Two objects with one number, or a different order, are too much to follow.
    let same = a.iter().filter(|o| now.contains_key(&o.id)).map(|o| o.id);
    if was.len() != a.len()
        || now.len() != b.len()
        || !same.eq(b.iter().filter(|o| was.contains_key(&o.id)).map(|o| o.id))
    {
        return None;
    }
    let place = |o: &Object| match k {
        Some(k) if o.fills_panel() => k.bbox().grow(k.border_w * 4.0 + 3.0),
        _ => o.bounds(),
    };
    let mut links = vec![];
    let mut add = |o: &Object| {
        out.push(place(o).grow(SPARE));
        links.push(link(o));
    };
    for o in a {
        match now.get(&o.id) {
            Some(n) if *n == o => {}
            Some(n) => {
                add(o);
                add(n);
            }
            None => add(o),
        }
    }
    b.iter().filter(|o| !was.contains_key(&o.id)).for_each(add);
    // Joined balloons are one drawing.
    links.retain(|l| *l != 0);
    let all = a.iter().chain(b).filter(|o| links.contains(&link(o)));
    out.extend(all.map(|o| place(o).grow(SPARE)));
    Some(())
}

/// Places lying on one another, or nearly, become one.
fn joined(mut v: Vec<Rect>) -> Vec<Rect> {
    let size = |r: &Rect| r.w() * r.h();
    loop {
        let near = (0..v.len())
            .flat_map(|i| (i + 1..v.len()).map(move |j| (i, j)))
            .find(|&(i, j)| size(&v[i].union(&v[j])) <= (size(&v[i]) + size(&v[j])) * 1.1);
        match near {
            Some((i, j)) => {
                let r = v.swap_remove(j);
                v[i] = v[i].union(&r);
            }
            None if v.len() > 4 => {
                let r = v.iter().copied().reduce(|a, b| a.union(&b));
                return r.into_iter().collect();
            }
            None => return v,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Request, Store};
    use resvg::tiny_skia::Pixmap;

    /// Edges may be rounded a little differently in single pixels. A lost or doubled piece would
    /// make many of them in one place.
    fn same(a: &Pixmap, b: &Pixmap, what: &str) {
        let (w, mut spots) = (a.width() as usize, HashMap::new());
        for (i, (x, y)) in a.pixels().iter().zip(b.pixels()).enumerate() {
            let far = [
                x.red().abs_diff(y.red()),
                x.green().abs_diff(y.green()),
                x.blue().abs_diff(y.blue()),
            ];
            if far.iter().any(|d| *d > 40) {
                *spots.entry((i % w / 16, i / w / 16)).or_insert(0) += 1;
            }
        }
        let most = spots.iter().max_by_key(|s| *s.1);
        assert!(most.is_none_or(|s| *s.1 < 12), "{what}: {most:?} of 256");
        let all: i32 = spots.values().sum();
        assert!(all < 200, "{what}: {all} pixels");
    }

    /// Draws `new` on the picture of `old` and as a whole; the two must look the same.
    fn alike(store: &Store, old: &Page, new: &Page, what: &str) {
        let order = |p: &Page| Request {
            page: p.clone(),
            rect: p.trim(),
            scale: 2.0,
            serial: 0,
        };
        let mut last = None;
        store.follow(&order(old), &mut last).unwrap();
        let a = store.follow(&order(new), &mut last).unwrap().unwrap();
        let b = store.render(new, new.trim(), 2.0, false).unwrap();
        same(&a, &b, what);
    }

    /// The preview takes parts that were read before (`crate::parts`), the export writes all out.
    #[test]
    fn the_preview_looks_like_the_export() {
        use crate::things::{Look, Row, What};
        let store = Store::default();
        let pages = crate::demo::project(&store).pages;
        let mut all: Vec<(String, Page)> = (pages.into_iter().enumerate())
            .map(|(i, p)| (format!("demo {i}"), p))
            .collect();
        let line: Vec<[f32; 2]> = (0..30).map(|i| [15.0 + i as f32 * 6.0, 60.0]).collect();
        for what in [What::Crowd, What::Leafy, What::Town, What::Lights] {
            for (n, look) in [Look::Colour, Look::Dots].into_iter().enumerate() {
                let mut p = Page::print("", 210.0, 120.0);
                for (i, y) in [0.0, 45.0].into_iter().enumerate() {
                    let row = Row {
                        look,
                        seed: 5 + i as u32,
                        ..Row::new(what)
                    };
                    let v: Vec<_> = line.iter().map(|p| [p[0], p[1] + y]).collect();
                    let o = crate::things::along(&row, 25.0, [20, 20, 30], &v, &[], false);
                    p.objects.push(o);
                }
                all.push((format!("{}, {n}", Row::new(what).name()), p));
            }
        }
        for (name, p) in all {
            let a = store.render(&p, p.trim(), 3.0, false).unwrap();
            let b = store.render(&p, p.trim(), 3.0, true).unwrap();
            same(&a, &b, &name);
        }
    }

    #[test]
    fn a_patched_picture_looks_like_a_new_one() {
        let store = Store::default();
        let page = crate::demo::project(&store).pages[0].clone();
        let all: Vec<u64> = page.all_objects().map(|o| o.id).collect();
        for id in all {
            let name = page.object(id).unwrap().name.clone();
            let (mut moved, mut gone) = (page.clone(), page.clone());
            let o = moved.object_mut(id).unwrap();
            (o.pos[0], o.pos[1], o.rot) = (o.pos[0] + 9.0, o.pos[1] - 6.0, 12.0);
            alike(&store, &page, &moved, &name);
            gone.object_mut(id).unwrap().visible = false;
            alike(&store, &page, &gone, &name);
            alike(&store, &gone, &page, &name);
        }
    }

    #[test]
    fn tiles_make_the_same_page_as_one_piece() {
        let store = Store::default();
        let pages = crate::demo::project(&store).pages;
        for (n, page) in pages.iter().enumerate() {
            let (r, k) = (page.trim(), 2.0);
            let a = store.render(page, r, k, false).unwrap();
            let svg = crate::scene::page_svg(
                page,
                &crate::scene::View {
                    rect: r,
                    scale: k,
                    export: false,
                    sizes: &store.sizes(),
                },
            );
            let mut b = Pixmap::new(a.width(), a.height()).unwrap();
            let tree = store.tree(&svg, false).unwrap();
            resvg::render(&tree, Default::default(), &mut b.as_mut());
            same(&a, &b, &format!("page {n}"));
        }
    }

    #[test]
    fn a_small_move_is_a_small_place() {
        let store = Store::default();
        let page = crate::demo::project(&store).pages[0].clone();
        assert_eq!(changed(&page, &page), Some(vec![]));
        let id = (page.all_objects())
            .find(|o| matches!(o.kind, Kind::Bubble(_)))
            .map(|o| o.id);
        let mut new = page.clone();
        new.object_mut(id.unwrap()).unwrap().pos[0] += 1.0;
        let v = changed(&page, &new).unwrap();
        assert!(v.len() == 1 && v[0].w() * v[0].h() < page.w * page.h * 0.2);
        // A panel, a colour of the page or a different order need the whole page.
        new.panels[0].border_w += 1.0;
        assert_eq!(changed(&page, &new), None);
        let mut new = page.clone();
        let l = (new.panels.iter_mut().flat_map(|k| &mut k.layers))
            .find(|l| l.objects.len() > 1)
            .unwrap();
        l.objects.reverse();
        assert_eq!(changed(&page, &new), None);
    }
}
