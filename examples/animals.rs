//! A sheet with the animals and the newer poses.
use kadrino::assets;
fn main() {
    let mut s = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="860" viewBox="0 0 1260 900"><rect width="1260" height="900" fill="#cfe6ee"/>"##,
    );
    for (i, e) in assets::catalogue()
        .iter()
        .filter(|e| e.cat == "Animals")
        .enumerate()
    {
        s += &format!(
            r##"<svg x="{}" y="{}" width="200" height="200" overflow="visible">{}</svg>"##,
            i % 6 * 210 + 5,
            i / 6 * 220 + 10,
            e.svg
        );
    }
    s += "</svg>";
    let t = resvg::usvg::Tree::from_str(&s, &resvg::usvg::Options::default()).unwrap();
    let mut p = resvg::tiny_skia::Pixmap::new(1200, 860).unwrap();
    resvg::render(&t, Default::default(), &mut p.as_mut());
    p.save_png("out/animals.png").unwrap();
}
