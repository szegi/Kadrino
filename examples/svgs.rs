//! Contact sheet of SVG files: `svgs out.png a.svg b.svg …`.
use kadrino::{export, model::*, render::Store};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let store = Store::default();
    let mut q = Page::print("x", 300.0, 200.0);
    q.panels.clear();
    for (i, f) in a[1..].iter().enumerate() {
        match store.import(f, std::fs::read(f).unwrap(), "", "", "") {
            Ok(a) => {
                let k = 46.0 / a.w.max(a.h);
                let img = ImageObj {
                    asset: a.id,
                    fill: false,
                    focus: [0.5; 2],
                    zoom: 1.0,
                    tile: None,
                    recolor: Default::default(),
                    photo: Default::default(),
                    origin: None,
                    turn: 0.0,
                    shift: [0.0; 2],
                };
                q.objects.push(Object::new(
                    "",
                    [25.0 + (i % 6) as f32 * 49.0, 24.0 + (i / 6) as f32 * 48.0],
                    [a.w * k, a.h * k],
                    Kind::Image(img),
                ));
            }
            Err(e) => println!("{f}: {e:#}"),
        }
    }
    export::png(a[0].as_ref(), &q, &store, 110.0, false).unwrap();
}
