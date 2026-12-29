//! All built-in backgrounds as pages of a colouring book, plain and drawn by hand: out/contours.png.
use kadrino::{assets, export, model::*, render::Store};
fn main() {
    let store = Store::default();
    let mut q = Page::print("x", 300.0, 200.0);
    q.panels.clear();
    for (i, e) in assets::catalogue()
        .iter()
        .filter(|e| e.cat == "Backgrounds")
        .take(20)
        .enumerate()
    {
        let a = store
            .import(e.name, e.svg.clone().into_bytes(), "", "", "")
            .unwrap();
        let k = 54.0 / a.w;
        let img = ImageObj {
            asset: a.id,
            fill: false,
            focus: [0.5; 2],
            zoom: 1.0,
            tile: None,
            recolor: [("lines".to_string(), "1".to_string())].into(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        };
        let mut o = Object::new(
            "",
            [32.0 + (i % 5) as f32 * 58.0, 24.0 + (i / 5) as f32 * 46.0],
            [a.w * k, a.h * k],
            Kind::Image(img),
        );
        o.sketch = (i % 2 == 1).then(Sketch::default);
        q.objects.push(o);
    }
    export::png("out/contours.png".as_ref(), &q, &store, 130.0, false).unwrap();
}
