//! The sample comic and the animals drawn by hand: out/sketch.png and out/sketch.pdf.
use kadrino::{assets, export, model::*, pets, render::Store};
fn main() {
    let store = Store::default();
    let mut p = kadrino::demo::project(&store).pages[0].clone();
    for (i, k) in p.panels.iter_mut().enumerate() {
        k.sketch = Some(Sketch {
            fill: Hatch::ALL[(i + 1) % 3].0,
            seed: i as u32,
            ..Sketch::default()
        });
    }
    let t = std::time::Instant::now();
    store.render(&p, p.trim(), 4.0, false).unwrap();
    println!("first drawing {:?}", t.elapsed());
    let t = std::time::Instant::now();
    store.render(&p, p.trim(), 4.0, false).unwrap();
    println!("next drawing {:?}", t.elapsed());
    export::png("out/sketch.png".as_ref(), &p, &store, 130.0, false).unwrap();
    export::pdf("out/sketch.pdf".as_ref(), "Sketch", &[&p], &store, false).unwrap();
    let mut q = Page::print("Pets", 300.0, 130.0);
    q.panels.clear();
    for i in 0..10 {
        let c = if i < 5 {
            assets::CharSpec {
                hair: assets::Hair::Bald,
                pet: Some(pets::cast()[i * 2].1.clone()),
                ..Default::default()
            }
        } else {
            assets::cast()[i].1.clone()
        };
        let (a, b) = assets::frame(&c);
        let h = if i < 5 { 56.0 } else { 66.0 };
        let mut o = Object::new(
            "",
            [32.0 + (i % 5) as f32 * 58.0, 32.0 + (i / 5) as f32 * 62.0],
            [h * a / b, h],
            Kind::Character(assets::CharSpec {
                outline: i == 4 || i == 9,
                ..c
            }),
        );
        o.sketch = Some(Sketch {
            fill: Hatch::ALL[i % 3].0,
            rough: [1.0, 1.0, 2.0][i % 3],
            ..Sketch::default()
        });
        q.objects.push(o);
    }
    export::png("out/sketch2.png".as_ref(), &q, &store, 130.0, false).unwrap();
}
