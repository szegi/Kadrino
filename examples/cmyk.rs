//! Saves the sample comic as RGB and CMYK PDF files for comparison.
use kadrino::{cmyk, demo, export, render::Store};
fn main() {
    let store = Store::default();
    let p = demo::project(&store);
    let pages: Vec<_> = p.pages.iter().collect();
    let rgb = export::pdf_bytes("Night alarm", &pages, &store, true).unwrap();
    for (name, path) in cmyk::installed() {
        let t = std::time::Instant::now();
        let out = cmyk::Press::open(&path)
            .and_then(|k| k.convert(&rgb))
            .unwrap();
        println!(
            "{name}: {} kB -> {} kB, {:?}, {:?}",
            rgb.len() / 1024,
            out.len() / 1024,
            t.elapsed(),
            cmyk::leftovers(&out).unwrap()
        );
        std::fs::write(format!("out/cmyk-{name}.pdf"), out).unwrap();
    }
}
