//! Converts a printed page into a vertical Webtoon strip and back.
use crate::geom;
use crate::model::*;

/// Reading order: rows from top to bottom, and within a row from the left
/// (or from the right in manga).
pub fn reading_order(panels: &[Panel], rtl: bool) -> Vec<usize> {
    rows(panels, rtl).concat()
}

/// Rows of panels. Panels stacked beside a tall panel
/// are read after it, as a column.
pub fn rows(panels: &[Panel], rtl: bool) -> Vec<Vec<usize>> {
    let b: Vec<Rect> = panels.iter().map(|p| p.bbox()).collect();
    let mut left: Vec<usize> = (0..panels.len()).collect();
    left.sort_by(|&i, &j| b[i].y0.total_cmp(&b[j].y0));
    let mut out = vec![];
    while !left.is_empty() {
        // A row closes at a level that no panel crosses.
        let mut row = vec![left.remove(0)];
        let mut bottom = b[row[0]].y1;
        while let Some(k) = left
            .iter()
            .position(|&i| b[i].y0 < bottom - 0.25 * b[i].h().min(b[row[0]].h()))
        {
            let i = left.remove(k);
            bottom = bottom.max(b[i].y1);
            row.push(i);
        }
        sort_group(&b, &mut row, rtl);
        out.push(row);
    }
    out
}

/// Inside a row columns come first, and panels top to bottom within a column.
fn sort_group(b: &[Rect], row: &mut Vec<usize>, rtl: bool) {
    let mut left = std::mem::take(row);
    left.sort_by(|&i, &j| {
        if rtl {
            b[j].x1.total_cmp(&b[i].x1)
        } else {
            b[i].x0.total_cmp(&b[j].x0)
        }
    });
    while !left.is_empty() {
        let first = left.remove(0);
        let (mut x0, mut x1) = (b[first].x0, b[first].x1);
        let mut col = vec![first];
        while let Some(k) = left.iter().position(|&i| {
            let o = x1.min(b[i].x1) - x0.max(b[i].x0);
            o > 0.5 * b[i].w().min(x1 - x0)
        }) {
            let i = left.remove(k);
            x0 = x0.min(b[i].x0);
            x1 = x1.max(b[i].x1);
            col.push(i);
        }
        if col.len() > 2 && col.len() < b.len() {
            // A column may have rows of its own (for example 1-2-1).
            col.sort_by(|&i, &j| {
                let same = (b[i].y0 - b[j].y0).abs() < 0.3 * b[i].h().min(b[j].h());
                if same {
                    if rtl {
                        b[j].x0.total_cmp(&b[i].x0)
                    } else {
                        b[i].x0.total_cmp(&b[j].x0)
                    }
                } else {
                    b[i].y0.total_cmp(&b[j].y0)
                }
            });
        } else {
            col.sort_by(|&i, &j| b[i].y0.total_cmp(&b[j].y0));
        }
        row.extend(col);
    }
}

/// Moves an object from rectangle `a` to `b`, keeping its proportions.
pub fn remap(o: &mut Object, a: Rect, b: Rect) {
    if o.edge {
        // The drawing of a stamp has to match the outline, whatever happens to the proportions.
        return o.follow_edge(a, b);
    }
    let u = (o.pos[0] - a.x0) / a.w();
    let v = (o.pos[1] - a.y0) / a.h();
    o.pos = [b.x0 + u * b.w(), b.y0 + v * b.h()];
    // The scale follows from how the object fits in both panels, so going
    // back to the old layout brings the old size back too.
    let fit = |r: Rect| (r.w() / o.size[0].max(0.1)).min(r.h() / o.size[1].max(0.1));
    let k = fit(b) / fit(a).max(1e-3);
    o.scale(k);
}

/// The same panel in a new place and scale. Background images crop themselves.
pub fn place(p: &Panel, to: Rect) -> Panel {
    let a = p.bbox();
    let mut q = p.clone();
    q.poly = p
        .poly
        .iter()
        .map(|v| {
            [
                to.x0 + (v[0] - a.x0) / a.w() * to.w(),
                to.y0 + (v[1] - a.y0) / a.h() * to.h(),
            ]
        })
        .collect();
    let k = (to.w() / a.w()).min(to.h() / a.h());
    q.radius *= k;
    crate::aim::renew(&mut q);
    for o in q.objects_mut() {
        remap(o, a, to);
    }
    q
}

/// Loose objects of the page assigned to the nearest panels, so that they
/// stay with their scene after the conversion.
fn attach_loose(page: &Page) -> Page {
    let mut p = page.clone();
    // Far from each other the panels need no room cut out for the neighbours.
    p.panels.iter_mut().for_each(Panel::alone);
    for mut o in std::mem::take(&mut p.objects) {
        let near = p.panels.iter_mut().min_by(|a, b| {
            geom::dist_to_poly(&a.poly, o.pos).total_cmp(&geom::dist_to_poly(&b.poly, o.pos))
        });
        match near {
            Some(k) => {
                if o.pop == Pop::None {
                    o.pop = Pop::Full;
                }
                k.layer_mut(L_TEXT).objects.push(o);
            }
            None => p.objects.push(o),
        }
    }
    p
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pacing {
    /// Gap between panels of the same row, in strip mm.
    pub inside: f32,
    /// Gap before a new row.
    pub between: f32,
    /// Gap before a big panel that should have its moment.
    pub dramatic: f32,
}

impl Default for Pacing {
    fn default() -> Self {
        Pacing {
            inside: 10.0,
            between: 26.0,
            dramatic: 55.0,
        }
    }
}

/// Lays pages out as one vertical strip.
pub fn to_webtoon(pages: &[Page], pacing: Pacing, rtl: bool) -> Page {
    let mut out = Page::webtoon("Webtoon", 10.0);
    let full = out.w - 2.0 * out.margin;
    let mut y = 12.0;
    for (n, page) in pages
        .iter()
        .filter(|p| p.kind == PageKind::Print && !p.panels.is_empty())
        .enumerate()
    {
        let page = attach_loose(page);
        if n == 0 {
            out.bg = page.bg;
        }
        let safe = page.safe();
        for (ri, row) in rows(&page.panels, rtl).into_iter().enumerate() {
            for (ci, i) in row.into_iter().enumerate() {
                let src = &page.panels[i];
                let b = src.bbox();
                let share = b.w() * b.h() / (safe.w() * safe.h());
                if n + ri + ci > 0 {
                    y += if share > 0.4 {
                        pacing.dramatic
                    } else if ci == 0 {
                        pacing.between
                    } else {
                        pacing.inside
                    };
                }
                // Very tall panels get narrower to fit on a phone screen.
                let w = if b.h() / b.w() > 2.2 {
                    full * 0.72
                } else {
                    full
                };
                let h = w * b.h() / b.w();
                // Narrow panels in a row are moved sideways, leading the eye down.
                let x = if w < full && ci % 2 == 1 {
                    out.margin + full - w
                } else {
                    out.margin + if w < full { 0.0 } else { (full - w) / 2.0 }
                };
                let mut k = place(src, Rect::new(x, y, x + w, y + h));
                k.objects_mut().for_each(|o| readable(o, out.w));
                out.panels.push(k);
                y += h;
            }
        }
    }
    out.h = y + 16.0;
    crate::aim::follow(&mut out);
    out
}

/// Places where the strip can be split without crossing a panel, with the number of the panel below the cut.
fn breaks(p: &Page) -> Vec<(f32, u64, usize)> {
    let mut v: Vec<(Rect, u64)> = p.panels.iter().map(|k| (k.bbox(), k.id)).collect();
    v.sort_by(|a, b| a.0.y0.total_cmp(&b.0.y0));
    let (mut out, mut end) = (vec![], f32::MIN);
    for (i, (b, id)) in v.iter().enumerate() {
        if i > 0 && b.y0 >= end - 0.01 {
            out.push(((end + b.y0) / 2.0, *id, i));
        }
        end = end.max(b.y1);
    }
    out
}

/// Splits the strip into episodes of about `per` panels.
pub fn episodes(p: &Page, per: usize) -> Vec<Page> {
    let per = per.max(1);
    let (mut cuts, mut from) = (vec![], 0);
    let all = breaks(p);
    for (i, (y, _, n)) in all.iter().enumerate() {
        // The cut goes before the panel that would exceed the count. Panels standing side by side stay together.
        let next = all.get(i + 1).map_or(p.panels.len(), |b| b.2);
        if next - from > per {
            cuts.push(*y);
            from = *n;
        }
    }
    split(p, &cuts)
}

/// Splits the strip so that the given panel starts a new episode. None when another panel stands beside it.
pub fn episode_from(p: &Page, panel: u64) -> Option<Vec<Page>> {
    let y = breaks(p).into_iter().find(|b| b.1 == panel)?.0;
    Some(split(p, &[y]))
}

fn split(p: &Page, cuts: &[f32]) -> Vec<Page> {
    let mut left = p.clone();
    let base = p.name.trim_end_matches(|c: char| c.is_ascii_digit());
    let first = p.name[base.len()..].parse::<usize>().unwrap_or(1);
    let base = base.trim_end();
    let mut out = vec![];
    let edges: Vec<f32> = [f32::MIN]
        .into_iter()
        .chain(cuts.iter().copied())
        .chain([f32::MAX])
        .collect();
    for (n, w) in edges.windows(2).enumerate() {
        let on = |y: f32| w[0] <= y && y < w[1];
        let mut q = Page {
            id: if n == 0 { p.id } else { new_id() },
            name: format!("{base} {}", first.saturating_add(n)),
            panels: vec![],
            objects: vec![],
            fades: vec![],
            ..left.clone()
        };
        q.panels = left
            .panels
            .extract_if(.., |k| on(k.bbox().center()[1]))
            .collect();
        q.objects = left.objects.extract_if(.., |o| on(o.pos[1])).collect();
        let tops = || {
            q.panels
                .iter()
                .map(|k| k.bbox())
                .chain(q.objects.iter().map(|o| o.bounds()))
        };
        // The first episode keeps its beginning and the last one its end.
        let from = if n == 0 {
            0.0
        } else {
            tops().map(|b| b.y0).fold(f32::MAX, f32::min) - 12.0
        };
        let to = if n == cuts.len() {
            p.h
        } else {
            tops().map(|b| b.y1).fold(f32::MIN, f32::max) + 16.0
        };
        q.panels
            .iter_mut()
            .for_each(|k| crate::aim::shift(k, [0.0, -from]));
        q.objects.iter_mut().for_each(|o| o.pos[1] -= from);
        for f in &p.fades {
            if f.y + f.len <= from {
                q.bg = f.color;
            } else if f.y < to {
                q.fades.push(Fade {
                    y: f.y - from,
                    ..*f
                });
            }
        }
        q.h = (to - from).max(10.0);
        out.push(q);
    }
    out
}

/// The smallest type comfortable on a phone, in strip points.
const PHONE_PT: f32 = 11.0;

/// A wide panel shrinks on the strip along with its balloons, so the type goes back
/// to a readable size, and the balloon grows and stays on screen.
fn readable(o: &mut Object, page_w: f32) {
    if let Kind::Bubble(b) = &mut o.kind
        && b.text.size_pt < PHONE_PT
    {
        let k = PHONE_PT / b.text.size_pt;
        b.text.size_pt = PHONE_PT;
        let mut new = if b.auto_size {
            crate::bubble::auto_size(b)
        } else {
            o.size.map(|v| v * k)
        };
        if new[0] > page_w * 0.9 {
            new = [page_w * 0.9, new[1] * new[0] / (page_w * 0.9)];
        }
        for t in &mut b.tails {
            for i in 0..2 {
                t.tip[i] *= new[i] / o.size[i];
                t.mids.iter_mut().for_each(|m| m[i] *= new[i] / o.size[i]);
            }
        }
        o.size = new;
        o.pos[0] = o.pos[0].clamp(new[0] / 2.0 + 2.0, page_w - new[0] / 2.0 - 2.0);
    }
}

/// On a wide page the strip's type would grow with the panel and cover the faces.
fn printable(o: &mut Object) {
    let Kind::Bubble(b) = &mut o.kind else { return };
    let most = if matches!(b.shape, BubbleShape::Shout | BubbleShape::Flash) {
        15.0
    } else {
        10.0
    };
    if b.text.size_pt > most {
        let k = most / b.text.size_pt;
        b.text.size_pt = most;
        o.size = o.size.map(|v| v * k);
        // The top edge stays where it was.
        o.pos[1] -= o.size[1] * (1.0 / k - 1.0) / 2.0;
        for t in &mut b.tails {
            // The tip keeps pointing at the same place.
            t.tip[1] += o.size[1] * (1.0 / k - 1.0) / 2.0;
        }
    }
}

/// Puts the strip back into pages of the pattern's format.
pub fn to_print(strip: &Page, format: &Page, rtl: bool) -> Vec<Page> {
    let strip = attach_loose(strip);
    let format = &Page {
        w: if format.spread {
            format.w / 2.0
        } else {
            format.w
        },
        spread: false,
        ..format.clone()
    };
    let order = reading_order(&strip.panels, false);
    let safe = format.safe();
    // Rows are built as in a gallery: panels are added until their common
    // height falls to the target.
    let target = safe.h() / 3.2;
    let mut rows: Vec<(Vec<usize>, f32)> = vec![];
    let mut cur: Vec<usize> = vec![];
    let aspect = |i: usize| {
        let b = strip.panels[i].bbox();
        (b.w() / b.h()).clamp(0.45, 3.5)
    };
    let height = |r: &[usize]| {
        (safe.w() - format.gutter_x * (r.len() - 1) as f32)
            / r.iter().map(|&i| aspect(i)).sum::<f32>()
    };
    for (n, &i) in order.iter().enumerate() {
        cur.push(i);
        let h = height(&cur);
        if h <= target * 1.25 || cur.len() == 3 || n + 1 == order.len() {
            rows.push((std::mem::take(&mut cur), h.min(safe.h() * 0.62)));
        }
    }
    let mut pages = vec![];
    let mut at = 0;
    while at < rows.len() {
        let mut used = 0.0;
        let mut end = at;
        while end < rows.len() {
            let add = rows[end].1 + if end > at { format.gutter_y } else { 0.0 };
            if end > at && used + add > safe.h() * 1.08 {
                break;
            }
            used += add;
            end += 1;
        }
        let gaps = format.gutter_y * (end - at - 1) as f32;
        let content: f32 = rows[at..end].iter().map(|r| r.1).sum();
        // Rows are stretched to a full page, but by no more than 60%.
        let k = ((safe.h() - gaps) / content).min(1.6);
        let mut p = Page {
            id: new_id(),
            name: crate::i18n::tf("Page {} (from strip)", &[&(pages.len() + 1)]),
            kind: PageKind::Print,
            panels: vec![],
            objects: vec![],
            bg: strip.bg,
            ..format.clone()
        };
        let mut y = safe.y0;
        for (row, h) in &rows[at..end] {
            let h = h * k;
            let total: f32 = row.iter().map(|&i| aspect(i)).sum();
            let w = safe.w() - format.gutter_x * (row.len() - 1) as f32;
            let mut placed: Vec<&usize> = row.iter().collect();
            if rtl {
                placed.reverse();
            }
            let mut x = safe.x0;
            for &i in placed {
                let pw = w * aspect(i) / total;
                let mut k = place(&strip.panels[i], Rect::new(x, y, x + pw, y + h));
                k.objects_mut().for_each(printable);
                p.panels.push(k);
                x += pw + format.gutter_x;
            }
            y += h + format.gutter_y;
        }
        pages.push(p);
        at = end;
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::TEMPLATES;

    fn demo(name: &str) -> Page {
        let mut p = Page::print("a", 210.0, 297.0);
        p.panels = TEMPLATES
            .iter()
            .find(|t| t.name == name)
            .unwrap()
            .panels(&p);
        p
    }

    #[test]
    fn order_follows_rows_and_tall_columns() {
        let p = demo("Big with a column");
        let o = reading_order(&p.panels, false);
        let b: Vec<Rect> = o.iter().map(|&i| p.panels[i].bbox()).collect();
        assert!(b[0].h() > 200.0 && b[1].y0 < b[2].y0 && b[2].y0 < b[3].y0);
        let p = demo("Grid 2×2");
        let o = reading_order(&p.panels, true);
        assert!(p.panels[o[0]].bbox().x0 > 100.0 && p.panels[o[0]].bbox().y0 < 20.0);
    }

    #[test]
    fn there_and_back_keeps_every_panel_and_object() {
        for t in TEMPLATES {
            let mut p = demo(t.name);
            for k in 0..p.panels.len() {
                let c = p.panels[k].bbox().center();
                let mut b = Object::new(
                    "d",
                    c,
                    [30.0, 20.0],
                    Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "Hey")),
                );
                b.pop = Pop::Full;
                p.panels[k].layer_mut(L_TEXT).objects.push(b);
            }
            p.objects.push(Object::new(
                "loose",
                [50.0, 50.0],
                [9.0, 9.0],
                Kind::Text(TextObj::plain("x")),
            ));
            let count = |v: &[Page]| {
                v.iter()
                    .map(|p| {
                        p.objects.len()
                            + p.panels.iter().map(|k| k.objects().count()).sum::<usize>()
                    })
                    .sum::<usize>()
            };
            let s = to_webtoon(&[p.clone(), p.clone()], Pacing::default(), false);
            assert_eq!(s.panels.len(), p.panels.len() * 2, "{}", t.name);
            assert_eq!(
                count(std::slice::from_ref(&s)),
                count(&[p.clone(), p.clone()])
            );
            for w in s.panels.windows(2) {
                assert!(w[1].bbox().y0 >= w[0].bbox().y1 + 9.9, "{}", t.name);
            }
            let back = to_print(&s, &p, false);
            assert_eq!(
                back.iter().map(|b| b.panels.len()).sum::<usize>(),
                s.panels.len()
            );
            assert_eq!(count(&back), count(std::slice::from_ref(&s)));
            for b in &back {
                for k in &b.panels {
                    let r = k.bbox();
                    assert!(
                        r.x0 > 9.9 && r.x1 < 200.1 && r.y0 > 9.9 && r.y1 < 287.2,
                        "{} {r:?}",
                        t.name
                    );
                }
            }
        }
    }

    #[test]
    fn strip_lettering_does_not_swell_on_paper() {
        let mut p = demo("Two bands");
        let id = p.panels[0].id;
        let mut b = BubbleObj::new(BubbleShape::Oval, "Nobody will believe this story of ours.");
        b.text.size_pt = 9.0;
        let size = crate::bubble::auto_size(&b);
        p.insert(
            Some(id),
            L_TEXT,
            Object::new("Balloon", [60.0, 60.0], size, Kind::Bubble(b)),
        );
        let strip = to_webtoon(&[p.clone()], Pacing::default(), false);
        for q in to_print(&strip, &p, false) {
            for o in q.all_objects() {
                assert!(matches!(&o.kind, Kind::Bubble(b) if b.text.size_pt <= 10.01));
            }
        }
    }

    #[test]
    fn long_strip_splits_into_episodes_without_losing_anything() {
        let mut p = Page::webtoon("Episode 3", 10.0);
        for i in 0..23 {
            let y = 12.0 + i as f32 * 60.0;
            p.panels
                .push(Panel::new(Rect::new(4.0, y, 96.0, y + 50.0).poly()));
        }
        // Two panels side by side must not end up in different episodes.
        p.panels[9].poly = Rect::new(4.0, 552.0, 48.0, 602.0).poly();
        p.panels[10].poly = Rect::new(52.0, 552.0, 96.0, 602.0).poly();
        p.h = 23.0 * 60.0 + 20.0;
        p.fades.push(Fade {
            y: 100.0,
            len: 20.0,
            color: [1, 2, 3],
        });
        p.objects.push(Object::new(
            "",
            [50.0, 700.0],
            [10.0, 5.0],
            Kind::Text(TextObj::plain("x")),
        ));
        let v = episodes(&p, 10);
        assert_eq!(
            v.iter().map(|q| q.panels.len()).collect::<Vec<_>>(),
            [9, 10, 4]
        );
        assert_eq!(
            v.iter().map(|q| q.name.as_str()).collect::<Vec<_>>(),
            ["Episode 3", "Episode 4", "Episode 5"]
        );
        assert_eq!(
            (
                v[1].objects.len(),
                v[1].bg,
                v[0].fades.len(),
                v[1].fades.len()
            ),
            (1, [1, 2, 3], 1, 0)
        );
        for q in &v {
            assert!(
                q.panels
                    .iter()
                    .all(|k| k.bbox().y0 >= 11.9 && k.bbox().y1 <= q.h)
            );
        }
        assert_eq!(episodes(&p, 100).len(), 1);
        assert_eq!(episode_from(&p, p.panels[5].id).unwrap()[0].panels.len(), 5);
        assert!(
            episode_from(&p, p.panels[10].id).is_none()
                || episode_from(&p, p.panels[9].id).is_none()
        );
    }
}
