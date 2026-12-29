//! Outlines of things in a picture: a sheet with many drawings gives an outline of each of them.
use crate::geom;
use crate::model::{P, Rect};
use image::{Rgba, RgbaImage};
use std::collections::{HashMap, VecDeque};

/// Bigger pictures are made smaller first: an outline needs no more detail.
const MOST_PX: u32 = 1600;
const MOST_PIECES: usize = 40;

pub struct Piece {
    /// The outline in a measure where the thing is one unit wide: its middle at x 0, its feet at y 0, up is positive.
    pub ring: Vec<P>,
    /// The place of `image` in the same measure; `y0` is the bottom.
    pub frame: Rect,
    /// The thing cut out of the picture.
    pub image: RgbaImage,
    /// Where its top left corner was in the picture, in pixels of the smaller copy.
    pub at: P,
}

/// Points of `on` and everything at most `r` pixels from them, in a square.
fn grown(on: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let pass = |src: &[bool], len: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| {
        let mut out = vec![false; src.len()];
        for l in 0..lines {
            let mut left = 0;
            for i in 0..len + r {
                if i < len && src[at(l, i)] {
                    left = 2 * r + 1;
                }
                if left > 0 {
                    left -= 1;
                    if i >= r {
                        out[at(l, i - r)] = true;
                    }
                }
            }
        }
        out
    };
    let rows = pass(on, w, h, &|l, i| l * w + i);
    pass(&rows, h, w, &|l, i| i * w + l)
}

/// The colour met most often at the edge of the picture.
fn paper(img: &RgbaImage) -> Rgba<u8> {
    let (w, h) = img.dimensions();
    let mut seen: HashMap<[u8; 3], (usize, Rgba<u8>)> = HashMap::new();
    let edge = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
    for (x, y) in edge {
        let p = *img.get_pixel(x, y);
        seen.entry([p[0] / 16, p[1] / 16, p[2] / 16])
            .or_insert((0, p))
            .0 += 1;
    }
    seen.into_values()
        .max_by_key(|v| (v.0, v.1.0))
        .map_or(Rgba([255; 4]), |v| v.1)
}

/// Every separate thing in the picture, from the top left. Nothing when there is no plain background around them.
pub fn pieces(img: &RgbaImage) -> Vec<Piece> {
    let (w, h) = img.dimensions();
    // A card with rounded corners has little of the background, but it is there.
    let corners = w > 0
        && h > 0
        && [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
            .iter()
            .filter(|c| img.get_pixel(c.0, c.1)[3] < 40)
            .count()
            >= 3;
    let clear = corners || img.pixels().filter(|p| p[3] < 40).count() * 50 > img.pixels().len();
    cut_out(img, clear)
}

/// The same for a picture known to have a transparent background, or none, or a plain one.
pub fn cut_out(img: &RgbaImage, clear: bool) -> Vec<Piece> {
    cut_out_over(img, clear, 0)
}

/// The outline of an icon on a transparent background. Its lines may have gaps and its parts may lie apart:
/// the gaps are closed only as much as it takes to get one full shape.
pub fn icon(img: &RgbaImage) -> Option<Piece> {
    let long = img.width().max(img.height()) as f32;
    let ink = img.enumerate_pixels().filter(|p| p.2[3] >= 100).fold(
        [f32::MAX, f32::MAX, 0.0, 0.0],
        |b: [f32; 4], (x, y, _)| {
            [
                b[0].min(x as f32),
                b[1].min(y as f32),
                b[2].max(x as f32),
                b[3].max(y as f32),
            ]
        },
    );
    let ink = Rect::new(ink[0], ink[1], ink[2] + 1.0, ink[3] + 1.0);
    let most = |v: Vec<Piece>| {
        v.into_iter().max_by(|a, b| {
            (geom::area(&a.ring).abs() * (a.image.width() as f32).powi(2))
                .total_cmp(&(geom::area(&b.ring).abs() * (b.image.width() as f32).powi(2)))
        })
    };
    let mut open = None;
    for gap in [0.01, 0.03, 0.06, 0.1, 0.16, 0.24, 0.32] {
        let Some(p) = most(cut_out_over(img, true, (gap * long) as usize)) else {
            continue;
        };
        let (w, h) = (p.image.width() as f32, p.image.height() as f32);
        let full = geom::area(&p.ring).abs() * w * w > 0.3 * w * h;
        if w > 0.85 * ink.w() && h > 0.85 * ink.h() {
            if full {
                return Some(p);
            }
            open = open.or(Some(p));
        }
    }
    // Only lines, like a wave, or parts far away from each other.
    open.or_else(|| most(cut_out(img, true)))
}

/// `gap` is the widest break in a line that gets closed, in pixels.
fn cut_out_over(img: &RgbaImage, clear: bool, gap: usize) -> Vec<Piece> {
    let (w, h) = img.dimensions();
    if w < 8 || h < 8 {
        return vec![];
    }
    let small;
    let img = if w.max(h) > MOST_PX {
        let k = MOST_PX as f32 / w.max(h) as f32;
        small = image::imageops::resize(
            img,
            ((w as f32 * k) as u32).max(8),
            ((h as f32 * k) as u32).max(8),
            image::imageops::FilterType::Triangle,
        );
        &small
    } else {
        img
    };
    let back = paper(img);
    let empty =
        |p: &Rgba<u8>| p[3] < 100 || (!clear && (0..3).all(|i| p[i].abs_diff(back[i]) < 36));
    // A margin of empty pixels joins the background from all sides.
    let r = (img.width().max(img.height()) as usize / 500)
        .clamp(2, 3)
        .max(gap / 2);
    let pad = r + 2;
    let (w, h) = (
        img.width() as usize + 2 * pad,
        img.height() as usize + 2 * pad,
    );
    let mut ink = vec![false; w * h];
    for (x, y, p) in img.enumerate_pixels() {
        ink[(y as usize + pad) * w + x as usize + pad] = !empty(p);
    }
    // Small breaks in a drawn line are closed, so that the inside does not leak out.
    let wall = grown(&ink, w, h, r);
    let mut out = vec![false; w * h];
    let mut next = VecDeque::from([0usize]);
    out[0] = true;
    let sides = |i: usize| {
        let (x, y) = (i % w, i / w);
        [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
        .into_iter()
        .flatten()
    };
    while let Some(i) = next.pop_front() {
        for j in sides(i) {
            if !out[j] && !wall[j] {
                out[j] = true;
                next.push_back(j);
            }
        }
    }
    let solid: Vec<bool> = grown(&out, w, h, r).into_iter().map(|o| !o).collect();
    let mut mark = vec![0u32; w * h];
    let mut found: Vec<([usize; 4], usize)> = vec![];
    for i in 0..w * h {
        if !solid[i] || mark[i] != 0 {
            continue;
        }
        let n = found.len() as u32 + 1;
        let (mut b, mut many) = ([w, h, 0, 0], 0);
        mark[i] = n;
        next.push_back(i);
        while let Some(i) = next.pop_front() {
            many += 1;
            b = [
                b[0].min(i % w),
                b[1].min(i / w),
                b[2].max(i % w),
                b[3].max(i / w),
            ];
            for j in sides(i) {
                if solid[j] && mark[j] == 0 {
                    mark[j] = n;
                    next.push_back(j);
                }
            }
        }
        found.push((b, many));
    }
    let long = |b: &[usize; 4]| (b[2] - b[0]).max(b[3] - b[1]) + 1;
    let top = found.iter().map(|f| long(&f.0)).max().unwrap_or(0);
    let area = img.pixels().len();
    let mut kept: Vec<(u32, [usize; 4])> = found
        .iter()
        .enumerate()
        .filter(|(_, (b, many))| {
            long(b) * 5 >= top && long(b) >= 12 && *many >= 40 && (clear || *many * 100 < area * 97)
        })
        .map(|(i, f)| (i as u32 + 1, f.0))
        .collect();
    // In rows, as they are read.
    kept.sort_by_key(|k| k.1[1] + k.1[3]);
    type Part = (u32, [usize; 4]);
    let mut rows: Vec<(usize, Vec<Part>)> = vec![];
    for k in kept {
        let mid = (k.1[1] + k.1[3]) / 2;
        match rows.last_mut().filter(|r| mid < r.0) {
            Some(r) => r.1.push(k),
            None => rows.push((mid + (k.1[3] - k.1[1]) / 2, vec![k])),
        }
    }
    rows.iter_mut().for_each(|r| r.1.sort_by_key(|k| k.1[0]));
    let place = |x: usize, y: usize| {
        *img.get_pixel(
            (x.saturating_sub(pad) as u32).min(img.width() - 1),
            (y.saturating_sub(pad) as u32).min(img.height() - 1),
        )
    };
    rows.into_iter()
        .flat_map(|r| r.1)
        .take(MOST_PIECES)
        .filter_map(|(n, b)| {
            let inside = |x: usize, y: usize| x < w && y < h && mark[y * w + x] == n;
            let ring = around(b, &inside)?;
            let k = geom::bbox(&ring);
            if k.w() < 4.0 || k.h() < 4.0 {
                return None;
            }
            let unit = |p: P| [(p[0] - (k.x0 + k.x1) / 2.0) / k.w(), (k.y1 - p[1]) / k.w()];
            // A drawing made of lines keeps the lines only, so that the scene shows through.
            let (mut many, mut blank) = (0, 0);
            for (x, y) in (b[1]..=b[3])
                .flat_map(|y| (b[0]..=b[2]).map(move |x| (x, y)))
                .filter(|q| inside(q.0, q.1))
            {
                many += 1;
                blank += empty(&place(x, y)) as usize;
            }
            let lines = !clear && blank * 2 > many;
            let image = RgbaImage::from_fn(
                (b[2] - b[0] + 1) as u32,
                (b[3] - b[1] + 1) as u32,
                |x, y| {
                    let (x, y) = (b[0] + x as usize, b[1] + y as usize);
                    if !inside(x, y) {
                        return Rgba([0; 4]);
                    }
                    let p = place(x, y);
                    if lines { lifted(p, back) } else { p }
                },
            );
            let (lo, hi) = (
                unit([b[0] as f32, b[3] as f32 + 1.0]),
                unit([b[2] as f32 + 1.0, b[1] as f32]),
            );
            Some(Piece {
                ring: ring.into_iter().map(unit).collect(),
                frame: Rect::new(lo[0], lo[1], hi[0], hi[1]),
                image,
                at: [b[0] as f32 - pad as f32, b[1] as f32 - pad as f32],
            })
        })
        .collect()
}

/// The paint alone, as if it lay on glass and not on the paper.
fn lifted(p: Rgba<u8>, back: Rgba<u8>) -> Rgba<u8> {
    let a = (0..3)
        .map(|i| {
            let (c, b) = (p[i] as f32, back[i] as f32);
            if c < b {
                (b - c) / b.max(1.0)
            } else {
                (c - b) / (255.0 - b).max(1.0)
            }
        })
        .fold(0.0, f32::max);
    if a < 0.03 {
        return Rgba([0; 4]);
    }
    let c = |i: usize| ((p[i] as f32 - (1.0 - a) * back[i] as f32) / a).clamp(0.0, 255.0) as u8;
    Rgba([c(0), c(1), c(2), (a * 255.0) as u8])
}

/// The outer outline of the marked pixels, without the stairs.
fn around(b: [usize; 4], inside: &impl Fn(usize, usize) -> bool) -> Option<Vec<P>> {
    // The first pixel in reading order has nothing above it, so its upper edge is a part of the outer outline.
    let (x0, y0) = (b[1]..=b[3])
        .flat_map(|y| (b[0]..=b[2]).map(move |x| (x, y)))
        .find(|q| inside(q.0, q.1))?;
    // Goes along the edges of pixels with the thing on the right.
    let (mut x, mut y, mut dx, mut dy) = (x0 as i64, y0 as i64, 1i64, 0i64);
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && inside(x as usize, y as usize);
    let mut mids: Vec<P> = vec![];
    loop {
        mids.push([x as f32 + dx as f32 / 2.0, y as f32 + dy as f32 / 2.0]);
        (x, y) = (x + dx, y + dy);
        // Pixels ahead of the corner: on the right and on the left of the way.
        let ahead = |side: i64| on(x + (dx - 1 - dy * side) / 2, y + (dy - 1 + dx * side) / 2);
        (dx, dy) = if !ahead(1) {
            (-dy, dx)
        } else if ahead(-1) {
            (dy, -dx)
        } else {
            (dx, dy)
        };
        if (x, y, dx, dy) == (x0 as i64, y0 as i64, 1, 0) {
            break;
        }
        if mids.len() > 200_000 {
            return None;
        }
    }
    let n = mids.len();
    if n < 12 {
        return None;
    }
    let soft: Vec<P> = (0..n)
        .map(|i| {
            let s = (0..5)
                .map(|j| mids[(i + n + j - 2) % n])
                .fold([0.0; 2], geom::add);
            [s[0] / 5.0, s[1] / 5.0]
        })
        .collect();
    let far = (0..n).max_by(|&i, &j| {
        geom::len(geom::sub(soft[i], soft[0])).total_cmp(&geom::len(geom::sub(soft[j], soft[0])))
    })?;
    let most = ((b[2] - b[0]).max(b[3] - b[1]) as f32 * 0.003).max(0.6);
    let mut v = crate::fit::thin(&soft[..=far], most);
    v.pop();
    let mut rest = soft[far..].to_vec();
    rest.push(soft[0]);
    v.extend(crate::fit::thin(&rest, most));
    v.pop();
    (v.len() >= 3).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(paper: [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(600, 300, Rgba(paper));
        // A ring, a full square and a speck.
        for (x, y, p) in img.enumerate_pixels_mut() {
            let d = ((x as f32 - 120.0).powi(2) + (y as f32 - 150.0).powi(2)).sqrt();
            if (d - 80.0).abs() < 3.0 && !(x == 200 && y > 148 && y < 151) {
                *p = Rgba([40, 90, 200, 255]);
            }
            if (300..=420).contains(&x) && (100..=180).contains(&y) {
                *p = Rgba([200, 30, 30, 255]);
            }
            if (590..=594).contains(&x) && y < 4 {
                *p = Rgba([250, 0, 100, 255]);
            }
        }
        img
    }

    #[test]
    fn a_sheet_gives_the_outline_of_each_thing() {
        for paper in [[255, 255, 255, 255], [0, 0, 0, 0], [20, 60, 40, 255]] {
            let v = pieces(&sheet(paper));
            assert_eq!(v.len(), 2, "{paper:?}");
            let (ring, square) = (&v[0], &v[1]);
            let a = geom::area(&ring.ring).abs();
            assert!((a - std::f32::consts::PI / 4.0).abs() < 0.03, "{a}");
            assert!((geom::area(&square.ring).abs() - 81.0 / 121.0).abs() < 0.03);
            assert!(
                ring.ring.len() < 90 && square.ring.len() < 14,
                "{} {}",
                ring.ring.len(),
                square.ring.len()
            );
            for p in &v {
                let b = geom::bbox(&p.ring);
                assert!((b.x0 + 0.5).abs() < 0.01 && b.y0.abs() < 0.01 && !geom::crossed(&p.ring));
            }
            // The middle of a line drawing is clear, a painted thing stays whole.
            let mid = |p: &Piece| p.image.get_pixel(p.image.width() / 2, p.image.height() / 2)[3];
            assert!(mid(ring) < 30 && mid(square) == 255);
        }
    }

    #[test]
    fn rounded_corners_do_not_hide_the_card() {
        let img = RgbaImage::from_fn(200, 200, |x, y| {
            let far = |v: u32| (v as f32 - 99.5).abs() - 90.0;
            let (dx, dy) = (far(x), far(y));
            if dx > 0.0 && dy > 0.0 && dx.hypot(dy) > 9.0 {
                Rgba([0; 4])
            } else if (x as f32 - 100.0).hypot(y as f32 - 100.0) < 40.0 {
                Rgba([250, 220, 0, 255])
            } else {
                Rgba([0, 140, 60, 255])
            }
        });
        let v = pieces(&img);
        assert_eq!(v.len(), 1);
        assert!(geom::area(&v[0].ring).abs() > 0.97);
    }

    #[test]
    fn no_plain_background_gives_nothing() {
        assert!(pieces(&RgbaImage::from_pixel(80, 80, Rgba([9, 9, 9, 255]))).is_empty());
        let noise = RgbaImage::from_fn(90, 90, |x, y| {
            Rgba([
                (x * 53 % 251) as u8,
                (y * 97 % 241) as u8,
                (x * y % 255) as u8,
                255,
            ])
        });
        pieces(&noise);
        pieces(&RgbaImage::new(2, 900));
    }
}
