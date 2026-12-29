//! A photo like from a comic: simplified colours, ink, dots and cutting out the background.
use image::{DynamicImage, Rgba, RgbaImage, imageops};
use std::collections::VecDeque;

use crate::model::{Photo, PhotoLook};

/// Longer side after the change; enough for a full A4 page at about 200 DPI.
const MAX_PX: u32 = 2400;

type Rgb = [f32; 3];

pub fn apply(img: &DynamicImage, p: Photo) -> DynamicImage {
    let img = if img.width().max(img.height()) > MAX_PX {
        img.resize(MAX_PX, MAX_PX, imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    let src = img.to_rgba8();
    let (w, h) = (src.width() as usize, src.height() as usize);
    let px: Vec<Rgb> = src
        .pixels()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    let mut alpha: Vec<f32> = src.pixels().map(|p| p[3] as f32 / 255.0).collect();
    if p.cut {
        let soft = blur3(&px, w, h, 1);
        let mask = keep(&soft, &alpha, w, h, p.reach);
        for (a, m) in alpha.iter_mut().zip(mask) {
            *a *= m;
        }
    }
    // Transparent places count as white paper. Otherwise the outline would fall on their side and vanish.
    let px: Vec<Rgb> = if p.look == PhotoLook::Plain {
        px
    } else {
        px.iter()
            .zip(&alpha)
            .map(|(c, a)| c.map(|v| v * a + 255.0 * (1.0 - a)))
            .collect()
    };
    let out = match p.look {
        PhotoLook::Plain => px,
        PhotoLook::Comic => {
            let flat = posterize(&smooth(&px, w, h, unit(w, h)), 6.0);
            let lines = ink(&px, w, h);
            flat.iter()
                .zip(&lines)
                .map(|(c, l)| c.map(|v| v * l))
                .collect()
        }
        PhotoLook::Ink => {
            let light = smooth(&px, w, h, unit(w, h));
            // Black floods the darkest places, the rest is lines only.
            let mean = px.iter().map(|c| luma(*c)).sum::<f32>() / px.len().max(1) as f32;
            let black = (mean * 0.5).clamp(18.0, 70.0);
            ink(&px, w, h)
                .iter()
                .zip(&light)
                .map(|(l, c)| [255.0 * l * smoothstep(black - 1.5, black + 1.5, luma(*c)); 3])
                .collect()
        }
        PhotoLook::Dots => {
            let flat = smooth(&px, w, h, unit(w, h));
            let lines = ink(&px, w, h);
            dots(&flat, w, h)
                .iter()
                .zip(&lines)
                .map(|(c, l)| c.map(|v| v * l))
                .collect()
        }
        PhotoLook::Gray => posterize(&smooth(&px, w, h, unit(w, h)), 6.0)
            .iter()
            .zip(&ink(&px, w, h))
            .map(|(c, l)| [luma(*c) * l; 3])
            .collect(),
    };
    DynamicImage::ImageRgba8(RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let i = y as usize * w + x as usize;
        let c = out[i].map(|v| v.clamp(0.0, 255.0) as u8);
        Rgba([c[0], c[1], c[2], (alpha[i] * 255.0) as u8])
    }))
}

/// Smoothing radius depending on the image size.
fn unit(w: usize, h: usize) -> usize {
    (w.max(h) / 320).clamp(1, 8)
}

fn luma(c: Rgb) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A box blur in both directions, done twice.
fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |v: &[f32], n: usize, m: usize| -> Vec<f32> {
        // The result is turned, so two passes restore the orientation.
        let mut out = vec![0.0; v.len()];
        for y in 0..m {
            let row = &v[y * n..(y + 1) * n];
            let at = |x: isize| row[x.clamp(0, n as isize - 1) as usize];
            let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
            for x in 0..n {
                out[x * m + y] = sum / (2 * r + 1) as f32;
                sum += at(x as isize + r as isize + 1) - at(x as isize - r as isize);
            }
        }
        out
    };
    let mut v = pass(&pass(v, w, h), h, w);
    v = pass(&pass(&v, w, h), h, w);
    v
}

fn blur3(px: &[Rgb], w: usize, h: usize, r: usize) -> Vec<Rgb> {
    let ch: Vec<Vec<f32>> = (0..3)
        .map(|k| blur(&px.iter().map(|c| c[k]).collect::<Vec<_>>(), w, h, r))
        .collect();
    (0..px.len())
        .map(|i| [ch[0][i], ch[1][i], ch[2][i]])
        .collect()
}

/// Kuwahara filter: smooth patches of colour with sharp borders.
fn smooth(px: &[Rgb], w: usize, h: usize, r: usize) -> Vec<Rgb> {
    // Partial sums of three colours, brightness and its square.
    let mut sat = vec![[0f64; 5]; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = [0f64; 5];
        for x in 0..w {
            let c = px[y * w + x];
            let l = luma(c) as f64;
            for (s, v) in row
                .iter_mut()
                .zip([c[0] as f64, c[1] as f64, c[2] as f64, l, l * l])
            {
                *s += v;
            }
            let up = sat[y * (w + 1) + x + 1];
            sat[(y + 1) * (w + 1) + x + 1] = std::array::from_fn(|k| up[k] + row[k]);
        }
    }
    let sum = |x0: usize, y0: usize, x1: usize, y1: usize| -> ([f64; 5], f64) {
        let at = |x: usize, y: usize| sat[y * (w + 1) + x];
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        (
            std::array::from_fn(|k| d[k] - b[k] - c[k] + a[k]),
            ((x1 - x0) * (y1 - y0)) as f64,
        )
    };
    let mut out = Vec::with_capacity(px.len());
    for y in 0..h {
        for x in 0..w {
            let (l, t) = (x.saturating_sub(r), y.saturating_sub(r));
            let (rr, b) = ((x + r + 1).min(w), (y + r + 1).min(h));
            let best = [
                (l, t, x + 1, y + 1),
                (x, t, rr, y + 1),
                (l, y, x + 1, b),
                (x, y, rr, b),
            ]
            .into_iter()
            .map(|(x0, y0, x1, y1)| {
                let (s, n) = sum(x0, y0, x1, y1);
                (
                    s[4] / n - (s[3] / n).powi(2),
                    [(s[0] / n) as f32, (s[1] / n) as f32, (s[2] / n) as f32],
                )
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
            out.push(best.map_or(px[y * w + x], |b| b.1));
        }
    }
    out
}

/// A few levels of brightness and stronger colours.
fn posterize(px: &[Rgb], steps: f32) -> Vec<Rgb> {
    px.iter()
        .map(|c| {
            let l = luma(*c);
            let s = l / 255.0 * steps;
            // A narrow passage between levels, without jaggies.
            let q = (s.floor() + smoothstep(0.35, 0.65, s.fract())) / steps * 255.0;
            let q = 14.0 + q * 0.97;
            c.map(|v| q + (v - l) * 1.45)
        })
        .collect()
}

/// Ink lines from the difference of two blurs: 0 is a line, 1 is clean paper.
fn ink(px: &[Rgb], w: usize, h: usize) -> Vec<f32> {
    let l: Vec<f32> = px.iter().map(|c| luma(*c)).collect();
    let r = unit(w, h);
    let (a, b) = (blur(&l, w, h, r.div_ceil(2)), blur(&l, w, h, r * 2));
    a.iter()
        .zip(&b)
        .map(|(a, b)| smoothstep(-11.0, -5.0, a - b))
        .collect()
}

/// Dots as in old print: the darker, the bigger.
fn dots(px: &[Rgb], w: usize, h: usize) -> Vec<Rgb> {
    let pitch = (w.max(h) as f32 / 130.0).max(4.0);
    let (s, c) = std::f32::consts::FRAC_PI_4.sin_cos();
    (0..px.len())
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let (u, v) = ((x * c + y * s) / pitch, (y * c - x * s) / pitch);
            let (cu, cv) = (u.floor() + 0.5, v.floor() + 0.5);
            // A dot takes its colour from its centre, so each one is uniform.
            let (mx, my) = ((cu * c - cv * s) * pitch, (cu * s + cv * c) * pitch);
            let m = px[(my.clamp(0.0, h as f32 - 1.0) as usize) * w
                + mx.clamp(0.0, w as f32 - 1.0) as usize];
            let l = luma(m);
            let light = m.map(|k| 255.0 - (255.0 - (l + (k - l) * 1.4)) * 0.38);
            let dark = m.map(|k| (l + (k - l) * 1.7) * 0.72);
            let r = (1.0 - l / 255.0).sqrt() * 0.72;
            let d = ((u - cu).powi(2) + (v - cv).powi(2)).sqrt();
            let t = smoothstep(r - 0.6 / pitch, r + 0.6 / pitch, d);
            std::array::from_fn(|k| dark[k] + (light[k] - dark[k]) * t)
        })
        .collect()
}

fn dist(a: Rgb, b: Rgb) -> f32 {
    // A difference in hue counts more than in brightness, because backgrounds are often lit unevenly.
    let (la, lb) = (luma(a), luma(b));
    let c: f32 = (0..3).map(|k| ((a[k] - la) - (b[k] - lb)).powi(2)).sum();
    (c * 1.6 + (la - lb).powi(2)).sqrt()
}

/// Mask of the figure: 1 stays, 0 is background. The background spreads from the photo's edges over similar colours.
fn keep(px: &[Rgb], alpha: &[f32], w: usize, h: usize, reach: f32) -> Vec<f32> {
    let t = 12.0 + reach.clamp(0.0, 1.0) * 90.0;
    // The bottom is skipped, because the figure itself usually crosses it.
    let edge: Vec<usize> = (0..w)
        .chain((0..h * 7 / 10).flat_map(|y| [y * w, y * w + w - 1]))
        .collect();
    // The most common colours of the edge.
    let mut groups: Vec<(Rgb, usize)> = vec![];
    for &i in &edge {
        match groups.iter_mut().find(|g| dist(g.0, px[i]) < 26.0) {
            Some(g) => {
                g.1 += 1;
                let k = 1.0 / g.1 as f32;
                g.0 = std::array::from_fn(|c| g.0[c] + (px[i][c] - g.0[c]) * k);
            }
            None => groups.push((px[i], 1)),
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.1));
    let main: Vec<Rgb> = groups
        .iter()
        .take(6)
        .filter(|g| g.1 * 12 >= edge.len())
        .map(|g| g.0)
        .collect();
    let far = |i: usize| {
        main.iter()
            .map(|m| dist(*m, px[i]))
            .fold(f32::MAX, f32::min)
    };
    let mut back = vec![false; px.len()];
    let mut q: VecDeque<usize> = VecDeque::new();
    let start = |i: usize, back: &mut Vec<bool>, q: &mut VecDeque<usize>| {
        if !back[i] && (alpha[i] < 0.1 || far(i) < t) {
            back[i] = true;
            q.push_back(i);
        }
    };
    for i in (0..w)
        .flat_map(|x| [x, (h - 1) * w + x])
        .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]))
    {
        start(i, &mut back, &mut q);
    }
    while let Some(i) = q.pop_front() {
        let (x, y) = (i % w, i / w);
        for j in [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
        .into_iter()
        .flatten()
        {
            if back[j] {
                continue;
            }
            let f = far(j);
            // A soft shadow or gradient is background too, a sharp border is not.
            if alpha[j] < 0.1 || f < t || (f < t * 1.7 && dist(px[i], px[j]) < 2.5) {
                back[j] = true;
                q.push_back(j);
            }
        }
    }
    let m: Vec<f32> = back.iter().map(|b| if *b { 0.0 } else { 1.0 }).collect();
    // A blur and a threshold eat the background's fringe, and the edge stays soft.
    blur(&m, w, h, 1)
        .iter()
        .map(|v| smoothstep(0.45, 0.95, *v))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn portrait() -> DynamicImage {
        // A red circle on a blue gradient background, with a white dot inside.
        DynamicImage::ImageRgba8(RgbaImage::from_fn(300, 200, |x, y| {
            let d = ((x as f32 - 150.0).powi(2) + (y as f32 - 110.0).powi(2)).sqrt();
            if d < 12.0 {
                Rgba([90, 150, 235, 255])
            } else if d < 60.0 {
                Rgba([210, 50, 40, 255])
            } else {
                Rgba([80 + (y / 8) as u8, 140 + (y / 8) as u8, 230, 255])
            }
        }))
    }

    #[test]
    fn cutting_removes_the_background_and_keeps_the_middle() {
        let r = apply(
            &portrait(),
            Photo {
                cut: true,
                ..Photo::default()
            },
        )
        .to_rgba8();
        for (x, y) in [(3, 3), (290, 190), (150, 20), (20, 110)] {
            assert_eq!(r.get_pixel(x, y)[3], 0, "background {x},{y}");
        }
        // The background colour surrounded by the figure stays.
        for (x, y) in [(150, 110), (150, 70), (110, 110)] {
            assert_eq!(r.get_pixel(x, y)[3], 255, "figure {x},{y}");
        }
    }

    #[test]
    fn ink_outlines_a_cut_out_shape() {
        let img = RgbaImage::from_fn(200, 200, |x, y| {
            if (x as f32 - 100.0).hypot(y as f32 - 100.0) < 60.0 {
                Rgba([40, 170, 80, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let r = apply(
            &DynamicImage::ImageRgba8(img),
            Photo {
                look: PhotoLook::Ink,
                ..Photo::default()
            },
        )
        .to_rgba8();
        assert!(r.pixels().filter(|p| p[3] == 255 && p[0] < 90).count() > 300);
    }

    #[test]
    fn looks_keep_the_size_and_transparency() {
        let mut img = portrait().to_rgba8();
        img.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
        for (look, _) in PhotoLook::ALL {
            let r = apply(
                &DynamicImage::ImageRgba8(img.clone()),
                Photo {
                    look,
                    ..Photo::default()
                },
            )
            .to_rgba8();
            assert_eq!(
                (r.dimensions(), r.get_pixel(0, 0)[3], r.get_pixel(9, 9)[3]),
                ((300, 200), 0, 255)
            );
            if matches!(look, PhotoLook::Ink | PhotoLook::Gray) {
                assert!(r.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
            }
        }
        assert!(apply(&DynamicImage::new_rgb8(4000, 3000), Photo::default()).width() <= MAX_PX);
    }
}
