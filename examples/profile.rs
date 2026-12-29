//! Drawing time of every object on the sample page, one by one.
use kadrino::{demo, render::Store, scene};
use std::time::Instant;
fn main() {
    let store = Store::default();
    let pr = demo::project(&store);
    let p = &pr.pages[0];
    let sizes = store.sizes();
    let time = |q: &kadrino::model::Page| {
        let svg = scene::page_svg(
            q,
            &scene::View {
                rect: q.trim(),
                scale: 3.2,
                export: false,
                sizes: &sizes,
            },
        );
        let tree = store.tree(&svg, false).unwrap();
        let mut pm = resvg::tiny_skia::Pixmap::new(672, 950).unwrap();
        resvg::render(&tree, Default::default(), &mut pm.as_mut());
        let t = Instant::now();
        for _ in 0..5 {
            resvg::render(&tree, Default::default(), &mut pm.as_mut());
        }
        t.elapsed().as_secs_f32() * 200.0
    };
    let mut empty = p.clone();
    empty
        .panels
        .iter_mut()
        .for_each(|k| k.layers.iter_mut().for_each(|l| l.objects.clear()));
    let base = time(&empty);
    println!("empty panels: {base:.1} ms");
    for (i, k) in p.panels.iter().enumerate() {
        for (j, l) in k.layers.iter().enumerate() {
            for o in &l.objects {
                let mut q = empty.clone();
                q.panels[i].layers[j].objects = vec![o.clone()];
                println!(
                    "{:<24} {:.1} ms (krycie {})",
                    o.name,
                    time(&q) - base,
                    o.opacity
                );
            }
        }
    }
}
