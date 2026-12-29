//! Letter-shaped panels: a word fills the page and every letter is a panel.
use crate::geom;
use crate::model::*;
use crate::text::{Cmd, Fonts};

const FONT: &str = "Titan One";
/// More letters would give panels in which nothing fits.
pub const MAX: usize = 12;

/// Outlines of the parts of a letter: the body, and separately the dots and strokes above it.
/// The holes (inside O or A) are skipped, because a panel should be one area to draw in.
fn parts(fonts: &Fonts, c: char) -> Vec<Vec<P>> {
    let mut cmds = vec![];
    fonts.line(&c.to_string(), 100.0, Some(&mut cmds));
    let mut all: Vec<Vec<P>> = vec![];
    for c in cmds {
        let last = all
            .last()
            .and_then(|r| r.last())
            .copied()
            .unwrap_or_default();
        let steps = |f: &dyn Fn(f32) -> P| (1..=8).map(|i| f(i as f32 / 8.0)).collect::<Vec<_>>();
        let pts = match c {
            Cmd::M(a) => {
                all.push(vec![a]);
                continue;
            }
            Cmd::L(a) => vec![a],
            Cmd::Q(a, b) => steps(&|t| {
                [0, 1].map(|k| {
                    (1.0 - t).powi(2) * last[k] + 2.0 * t * (1.0 - t) * a[k] + t * t * b[k]
                })
            }),
            Cmd::C(a, b, d) => steps(&|t| {
                let u = 1.0 - t;
                [0, 1].map(|k| {
                    u.powi(3) * last[k]
                        + 3.0 * t * u * u * a[k]
                        + 3.0 * t * t * u * b[k]
                        + t.powi(3) * d[k]
                })
            }),
            Cmd::Z => continue,
        };
        if let Some(r) = all.last_mut() {
            r.extend(pts);
        }
    }
    for r in &mut all {
        r.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.05);
        if r.len() > 1 && (r[0][0] - r[r.len() - 1][0]).hypot(r[0][1] - r[r.len() - 1][1]) < 0.05 {
            r.pop();
        }
    }
    all.retain(|r| r.len() > 2);
    all.sort_by(|a, b| geom::area(b).abs().total_cmp(&geom::area(a).abs()));
    let mut out: Vec<Vec<P>> = vec![];
    for r in all {
        if !out.iter().any(|o| geom::contains(o, r[0])) {
            out.push(r);
        }
    }
    out
}

/// Splitting into lines: several words give several lines, and one long word breaks
/// so that the letters keep the most natural proportions.
fn rows(text: &str, area: Rect) -> Vec<Vec<char>> {
    let mut left = MAX;
    let mut all: Vec<Vec<char>> = vec![];
    for w in text.to_uppercase().split_whitespace() {
        let w: Vec<char> = w
            .chars()
            .filter(|c| c.is_alphanumeric() || "!?&".contains(*c))
            .take(left)
            .collect();
        left -= w.len();
        all.push(w);
    }
    all.retain(|w| !w.is_empty());
    if let [w] = all.as_slice() {
        let odd = |n: usize| {
            let per = w.len().div_ceil(n) as f32;
            ((area.h() / n as f32) / (area.w() / per) / 1.25).ln().abs()
        };
        let n = (1..=w.len())
            .min_by(|a, b| odd(*a).total_cmp(&odd(*b)))
            .unwrap_or(1);
        return w
            .chunks(w.len().div_ceil(n))
            .map(<[char]>::to_vec)
            .collect();
    }
    all
}

/// Panels made of letters in `area`: the letters in reading order, and separately
/// the dots and strokes above them, because no scene fits in those.
pub fn panels(text: &str, area: Rect, gap: P) -> [Vec<Panel>; 2] {
    let fonts = Fonts::get(FONT);
    let rows = rows(text, area);
    let n = rows.len().max(1) as f32;
    let h = (area.h() - gap[1] * (n - 1.0)) / n;
    let (mut main, mut small) = (vec![], vec![]);
    for (ri, row) in rows.iter().enumerate() {
        let letters: Vec<(Vec<Vec<P>>, Rect)> = row
            .iter()
            .map(|c| parts(&fonts, *c))
            .filter(|p| !p.is_empty())
            .map(|p| {
                let b = geom::bbox(&p.concat());
                (p, b)
            })
            .collect();
        // A narrow I must not become a slit, nor a wide M take the whole line.
        let wide = |b: &Rect| b.w().clamp(38.0, 80.0);
        let sum: f32 = letters.iter().map(|l| wide(&l.1)).sum();
        let room = area.w() - gap[0] * (letters.len().max(1) - 1) as f32;
        let mut x = area.x0;
        let y = area.y0 + ri as f32 * (h + gap[1]);
        for (p, b) in &letters {
            let w = wide(b) / sum * room;
            for (i, ring) in p.iter().enumerate() {
                let poly = ring
                    .iter()
                    .map(|v| [x + (v[0] - b.x0) / b.w() * w, y + (v[1] - b.y0) / b.h() * h])
                    .collect();
                if i == 0 { &mut main } else { &mut small }.push(Panel::new(poly));
            }
            x += w + gap[0];
        }
    }
    [main, small]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_fill_the_page_without_overlapping() {
        let area = Rect::new(10.0, 10.0, 200.0, 287.0);
        for (t, n) in [
            ("BUM", 3),
            ("COMICS", 6),
            ("cat and dog", 9),
            ("ŻÓŁW", 6),
            ("O", 1),
            ("", 0),
            ("...", 0),
            ("abcdefghijklmnopqrs", 12),
            ("ABCDEF GHIJKLMNO", 12),
        ] {
            let v = panels(t, area, [4.0, 6.0]).concat();
            // Ż has a dot, Ó a stroke, and small letters become capitals.
            assert_eq!(v.len(), n, "{t}");
            if n > 0 {
                let b = v
                    .iter()
                    .map(|k| k.bbox())
                    .reduce(|a, b| Rect {
                        x0: a.x0.min(b.x0),
                        y0: a.y0.min(b.y0),
                        x1: a.x1.max(b.x1),
                        y1: a.y1.max(b.y1),
                    })
                    .unwrap();
                assert!(
                    (b.x0 - 10.0).abs() < 0.1
                        && (b.x1 - 200.0).abs() < 0.1
                        && (b.y0 - 10.0).abs() < 0.1
                        && (b.y1 - 287.0).abs() < 0.1,
                    "{t} {b:?}"
                );
            }
            for (i, a) in v.iter().enumerate() {
                assert!(geom::area(&a.poly).abs() > 20.0, "{t} {i}");
                assert!(v.iter().enumerate().all(|(j, o)| i == j || !a.poly.iter().any(|p| geom::contains(&o.poly, *p))), "{t} {i}");
            }
        }
    }
}
