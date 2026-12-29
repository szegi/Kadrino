//! Saves a sheet with all characters and elements: out/characters.png, out/elements.png.
use image::{RgbaImage, imageops::overlay};
use kadrino::assets::{self, CharSpec, Face, Hair, Outfit, Pose};
use kadrino::render::{thumb, to_image};

fn sheet(items: &[(String, f32)], cols: u32, w: u32, h: u32, path: &str) {
    let mut im = RgbaImage::from_pixel(
        cols * w,
        (items.len() as u32).div_ceil(cols) * h,
        image::Rgba([236, 232, 240, 255]),
    );
    for (i, (svg, px)) in items.iter().enumerate() {
        let t = to_image(&thumb(svg, *px).expect("svg")).to_rgba8();
        overlay(
            &mut im,
            &t,
            (i as u32 % cols * w + 4) as i64,
            (i as u32 / cols * h + 4) as i64,
        );
    }
    im.save(path).unwrap();
}

fn main() {
    let d = CharSpec::default;
    let mut all: Vec<CharSpec> = Pose::ALL
        .iter()
        .map(|p| CharSpec { pose: p.0, ..d() })
        .collect();
    all.extend(Face::ALL.iter().map(|f| CharSpec { face: f.0, ..d() }));
    all.extend(Hair::ALL.iter().map(|h| CharSpec { hair: h.0, ..d() }));
    all.extend(Outfit::ALL.iter().map(|o| CharSpec { outfit: o.0, ..d() }));
    all.extend(assets::cast().into_iter().map(|c| c.1));
    let svg = |c: &CharSpec| {
        (
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-100 -204 200 400">{}</svg>"##,
                assets::character(c)
            ),
            220.0,
        )
    };
    sheet(
        &all.iter().map(svg).collect::<Vec<_>>(),
        13,
        118,
        228,
        "out/characters.png",
    );
    sheet(
        &assets::catalogue()
            .iter()
            .map(|e| (e.svg.clone(), 180.0))
            .collect::<Vec<_>>(),
        9,
        188,
        188,
        "out/elements.png",
    );
}
