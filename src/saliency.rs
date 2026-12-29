//! Looks for the most important place of an image, so that cropping does not cut characters off.
use crate::model::P;
use image::{DynamicImage, imageops::FilterType};

/// A point 0..1: the centre of gravity of contrast, saturation and skin tones.
pub fn focus(img: &DynamicImage) -> P {
    let im = img.resize(64, 64, FilterType::Triangle).to_rgba8();
    let (w, h) = (im.width() as i32, im.height() as i32);
    if w < 4 || h < 4 {
        return [0.5, 0.5];
    }
    let px = |x: i32, y: i32| {
        let p = im
            .get_pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32)
            .0;
        p.map(|v| v as f32 / 255.0)
    };
    // The average colour of the edge is treated as the background.
    let mut bg = [0.0f32; 3];
    let mut n = 0.0;
    for x in 0..w {
        for y in 0..h {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                let p = px(x, y);
                (0..3).for_each(|i| bg[i] += p[i]);
                n += 1.0;
            }
        }
    }
    bg = bg.map(|v| v / n);
    let lum = |p: [f32; 4]| p[0] * 0.3 + p[1] * 0.59 + p[2] * 0.11;
    let (mut sx, mut sy, mut sw) = (0.0, 0.0, 0.0);
    for y in 0..h {
        for x in 0..w {
            let p = px(x, y);
            let edge = (lum(px(x + 1, y)) - lum(px(x - 1, y))).abs()
                + (lum(px(x, y + 1)) - lum(px(x, y - 1))).abs();
            let diff = (0..3).map(|i| (p[i] - bg[i]).abs()).sum::<f32>() / 3.0;
            let max = p[0].max(p[1]).max(p[2]);
            let sat = max - p[0].min(p[1]).min(p[2]);
            let skin = p[0] > 0.37
                && p[1] > 0.15
                && p[0] > p[1]
                && p[1] > p[2]
                && (0.06..0.6).contains(&(p[0] - p[2]));
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let prior = 1.0
                - 0.6
                    * (((u - 0.5) * 2.0).powi(2) + ((v - 0.45) * 2.0).powi(2))
                        .sqrt()
                        .min(1.0);
            let s = (edge + diff * 1.2 + sat * 0.4 + if skin { 0.35 } else { 0.0 }) * prior * p[3];
            let s = s * s * s;
            sx += u * s;
            sy += v * s;
            sw += s;
        }
    }
    if sw < 1e-6 {
        [0.5, 0.5]
    } else {
        [sx / sw, sy / sw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_off_centre_subject() {
        let mut im = image::RgbImage::from_pixel(300, 200, image::Rgb([120, 160, 200]));
        for (x, y, p) in im.enumerate_pixels_mut() {
            if (x as i32 - 230).pow(2) + (y as i32 - 80).pow(2) < 30 * 30 {
                *p = image::Rgb([230, 170, 130]);
            }
        }
        let f = focus(&DynamicImage::ImageRgb8(im));
        assert!(
            (f[0] - 0.767).abs() < 0.08 && (f[1] - 0.4).abs() < 0.08,
            "{f:?}"
        );
    }
}
