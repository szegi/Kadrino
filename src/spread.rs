//! A spread: two facing booklet pages as one wide canvas.
use crate::model::*;

/// Within this many millimetres of the fold text starts to vanish in the spine.
pub const FOLD: f32 = 6.0;

/// How many booklet pages this canvas takes.
pub fn leaves(p: &Page) -> usize {
    match p.kind {
        PageKind::Webtoon => 0,
        PageKind::Print if p.spread => 2,
        PageKind::Print => 1,
    }
}

/// How many booklet pages lie before canvas `i`.
pub fn before(pages: &[Page], i: usize) -> usize {
    pages[..i].iter().map(leaves).sum()
}

/// A spread must start on the second, fourth… page, otherwise its
/// halves end up on two sides of the same sheet.
pub fn misplaced(pages: &[Page], i: usize) -> bool {
    pages[i].spread && before(pages, i).is_multiple_of(2)
}

/// An empty spread in the format of two pages like `like`.
pub fn blank(like: &Page, name: &str) -> Page {
    let w = if like.spread { like.w } else { like.w * 2.0 };
    let mut p = Page {
        id: new_id(),
        name: name.into(),
        w,
        spread: true,
        panels: vec![],
        objects: vec![],
        ..like.clone()
    };
    p.panels.push(Panel::new(p.safe().poly()));
    p
}

pub fn can_join(a: &Page, b: &Page) -> bool {
    a.kind == PageKind::Print
        && b.kind == PageKind::Print
        && !a.spread
        && !b.spread
        && (a.w - b.w).abs() < 0.5
        && (a.h - b.h).abs() < 0.5
}

fn shift(p: &mut Page, x: f32) {
    p.panels
        .iter_mut()
        .for_each(|k| crate::aim::shift(k, [x, 0.0]));
    p.objects.iter_mut().for_each(|o| o.pos[0] += x);
}

/// Glues two consecutive pages; in manga the first one lies on the right.
pub fn join(first: &Page, second: &Page, rtl: bool) -> Page {
    let (mut left, mut right) = if rtl {
        (second.clone(), first.clone())
    } else {
        (first.clone(), second.clone())
    };
    shift(&mut right, left.w);
    left.panels.append(&mut right.panels);
    left.objects.append(&mut right.objects);
    Page {
        id: first.id,
        name: first.name.clone(),
        w: left.w * 2.0,
        bg: first.bg,
        spread: true,
        ..left
    }
}

/// Splits a spread into two pages in reading order. A panel lying on the
/// fold goes whole to the page with its centre and adapts to it.
pub fn split(p: &Page, rtl: bool) -> [Page; 2] {
    let w = p.w / 2.0;
    let make = |side: usize| {
        let mut q = Page {
            w,
            spread: false,
            panels: vec![],
            objects: vec![],
            ..p.clone()
        };
        let safe = q.safe();
        let x0 = w * side as f32;
        let mine = |x: f32| (x > w + 0.01) == (side == 1);
        q.panels = p
            .panels
            .iter()
            .filter(|k| mine(k.bbox().center()[0]))
            .cloned()
            .collect();
        q.objects = p
            .objects
            .iter()
            .filter(|o| mine(o.pos[0]))
            .cloned()
            .collect();
        shift(&mut q, -x0);
        for k in &mut q.panels {
            let b = k.bbox();
            let over = if side == 0 { b.x1 > w } else { b.x0 < 0.0 };
            if over {
                let r = if side == 0 {
                    Rect {
                        x1: safe.x1,
                        x0: b.x0.min(safe.x1 - 20.0),
                        ..b
                    }
                } else {
                    Rect {
                        x0: safe.x0,
                        x1: b.x1.max(safe.x0 + 20.0),
                        ..b
                    }
                };
                *k = crate::convert::place(k, r);
            }
        }
        if q.panels.is_empty() {
            q.panels.push(Panel::new(safe.poly()));
        }
        q
    };
    let mut out = if rtl {
        [make(1), make(0)]
    } else {
        [make(0), make(1)]
    };
    out[1].id = new_id();
    out[1].name += " (second half)";
    out
}

/// Pages for the printer: a spread gives two halves of the same canvas,
/// each with its own bleed. The drawing at the fold matches to the pixel.
pub fn sheets(pages: Vec<Page>, rtl: bool) -> Vec<Page> {
    pages
        .into_iter()
        .flat_map(|p| {
            if !p.spread {
                return vec![p];
            }
            let half = |h| Page {
                half: h,
                ..p.clone()
            };
            if rtl {
                vec![half(Half::Right), half(Half::Left)]
            } else {
                vec![half(Half::Left), half(Half::Right)]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(name: &str) -> Page {
        let mut p = Page::print(name, 100.0, 150.0);
        p.objects.push(Object::new(
            name,
            [30.0, 40.0],
            [10.0, 10.0],
            Kind::Text(TextObj::plain(name)),
        ));
        p
    }

    #[test]
    fn joining_and_splitting_brings_both_pages_back() {
        for rtl in [false, true] {
            let (a, b) = (page("a"), page("b"));
            let s = join(&a, &b, rtl);
            assert_eq!(
                (s.w, s.h, s.panels.len(), s.objects.len()),
                (200.0, 150.0, 2, 2)
            );
            let x = s.objects.iter().find(|o| o.name == "a").unwrap().pos[0];
            assert_eq!(x > 100.0, rtl);
            let [c, d] = split(&s, rtl);
            assert_eq!(
                (&c.panels, &c.objects, c.w, c.spread),
                (&a.panels, &a.objects, a.w, false)
            );
            assert_eq!((&d.panels, &d.objects), (&b.panels, &b.objects));
        }
    }

    #[test]
    fn a_panel_on_the_fold_fits_on_one_page() {
        let [a, b] = split(&blank(&page("x"), "r"), false);
        assert!(
            a.panels[0].bbox().x1 <= 90.01 && a.panels[0].bbox().x0 >= 9.99,
            "{:?}",
            a.panels[0].bbox()
        );
        assert_eq!(b.panels.len(), 1);
    }

    #[test]
    fn spreads_count_as_two_leaves_and_must_start_on_the_left() {
        let one = page("x");
        let v = vec![
            one.clone(),
            blank(&one, "r"),
            one.clone(),
            one.clone(),
            blank(&one, "r"),
            Page::webtoon("w", 50.0),
        ];
        assert_eq!((before(&v, 2), before(&v, 5)), (3, 7));
        // The second spread takes pages 6 and 7, so it lies well too.
        assert!(!misplaced(&v, 1) && !misplaced(&v, 4));
        assert!(misplaced(&v[1..], 0));
        assert_eq!(sheets(v, false).len(), 8);
    }

    #[test]
    fn halves_meet_exactly_on_the_fold() {
        let store = crate::render::Store::default();
        let mut p = blank(&page("x"), "r");
        p.panels[0].fill = Some([200, 30, 30]);
        let v = sheets(vec![p.clone()], false);
        let shot = |p: &Page| {
            store
                .render(p, crate::export::area(p, false), 2.0, true)
                .unwrap()
        };
        let (l, r, all) = (shot(&v[0]), shot(&v[1]), shot(&p));
        assert_eq!((l.width(), r.width(), all.width()), (200, 200, 400));
        for y in [30, 150, 260] {
            assert_eq!(l.pixel(199, y), all.pixel(199, y));
            assert_eq!(r.pixel(0, y), all.pixel(200, y));
        }
        // A PDF for the printer has two pages one sheet wide, with bleed.
        let pdf =
            crate::export::pdf_bytes("r", &v.iter().collect::<Vec<_>>(), &store, true).unwrap();
        let doc = lopdf::Document::load_mem(&pdf).unwrap();
        let wide: Vec<f32> = doc
            .get_pages()
            .values()
            .map(|id| {
                doc.get_dictionary(*id)
                    .unwrap()
                    .get(b"MediaBox")
                    .unwrap()
                    .as_array()
                    .unwrap()[2]
                    .as_float()
                    .unwrap()
            })
            .collect();
        assert_eq!(wide.len(), 2);
        assert!(
            wide.iter().all(|w| (w - 106.0 * 72.0 / 25.4).abs() < 0.1),
            "{wide:?}"
        );
        assert_eq!(
            crate::export::area(&v[1], true),
            Rect::new(97.0, -3.0, 203.0, 153.0)
        );
    }
}
