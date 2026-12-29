//! Measures how long the preview and the export of the sample comic take.
use kadrino::{demo, export, render::Store};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let store = Store::default();
    let pr = demo::project(&store);
    let p = &pr.pages[0];
    let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
    for (name, scale) in [
        ("fitted page", 3.2),
        ("zoom x2", 6.4),
        ("300 DPI", 300.0 / 25.4),
    ] {
        store.render(p, p.trim(), scale, false)?;
        let t = Instant::now();
        for _ in 0..5 {
            store.render(p, p.trim(), scale, false)?;
        }
        println!("{name}: {:.0} ms", ms(t) / 5.0);
    }
    let sizes = store.sizes();
    let t = Instant::now();
    let svg = kadrino::scene::page_svg(
        p,
        &kadrino::scene::View {
            rect: p.trim(),
            scale: 3.2,
            export: false,
            sizes: &sizes,
        },
    );
    println!("  SVG text: {:.1} ms, {} kB", ms(t), svg.len() / 1000);
    let t = Instant::now();
    let tree = store.tree(&svg, false)?;
    println!("  SVG parsing: {:.1} ms", ms(t));
    let mut pm = resvg::tiny_skia::Pixmap::new(672, 950).unwrap();
    let t = Instant::now();
    resvg::render(&tree, Default::default(), &mut pm.as_mut());
    println!("  drawing on one core: {:.1} ms", ms(t));
    // A 24 Mpx photo as the background of every panel.
    let im = image::RgbImage::from_fn(6000, 4000, |x, y| {
        image::Rgb([(x / 24) as u8, (y / 16) as u8, ((x ^ y) & 255) as u8])
    });
    let mut jpg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90).encode_image(&im)?;
    let t = Instant::now();
    let a = store.import("photo", jpg, "", "", "")?;
    println!("import of a 24 Mpx photo: {:.0} ms", ms(t));
    let mut q = p.clone();
    for k in &mut q.panels {
        let img = kadrino::model::ImageObj {
            asset: a.id.clone(),
            fill: true,
            focus: a.focus,
            zoom: 1.0,
            tile: None,
            shift: [0.0; 2],
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
        };
        k.layers[0].objects = vec![kadrino::model::Object::new(
            "",
            [0.0; 2],
            [1.0; 2],
            kadrino::model::Kind::Image(img),
        )];
    }
    for i in 0..3 {
        let t = Instant::now();
        store.render(&q, q.trim(), 3.2, false)?;
        println!("page with photos, try {i}: {:.0} ms", ms(t));
    }
    let t = Instant::now();
    let pdf = export::pdf_bytes("x", &[&q], &store, true)?;
    println!(
        "PDF with photos: {:.0} ms, {} MB",
        ms(t),
        pdf.len() / 1_000_000
    );
    Ok(())
}
