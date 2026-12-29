//! Makes package/icon.png and package/icon.ico from assets/icon.svg.
use image::ImageEncoder;

fn main() -> anyhow::Result<()> {
    let svg = include_str!("../assets/icon.svg");
    let png = |px: f32| -> anyhow::Result<Vec<u8>> {
        let im =
            kadrino::render::to_image(&kadrino::render::thumb(svg, px).expect("svg")).to_rgba8();
        let mut v = vec![];
        image::codecs::png::PngEncoder::new(&mut v).write_image(
            &im,
            im.width(),
            im.height(),
            image::ExtendedColorType::Rgba8,
        )?;
        Ok(v)
    };
    std::fs::write("package/icon.png", png(512.0)?)?;
    // ICO file: a header, a list and PNG images in growing sizes.
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let imgs = sizes
        .iter()
        .map(|s| png(*s as f32))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (s, d) in sizes.iter().zip(&imgs) {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((d.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += d.len();
    }
    imgs.iter().for_each(|d| ico.extend(d));
    std::fs::write("package/icon.ico", ico)?;
    Ok(())
}
