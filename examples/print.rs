//! Time and contents of a 1200 DPI black and white PNG.
use kadrino::{export, render::Store, starters};
fn main() {
    let store = Store::default();
    let pr = starters::STARTERS[3].project(&store);
    let t = std::time::Instant::now();
    let f = std::path::Path::new("out/bw1200.png");
    export::png_ink(f, &pr.pages[0], &store, 1200.0, true, export::Ink::Mono).unwrap();
    println!(
        "{:.1} s, {} B",
        t.elapsed().as_secs_f32(),
        std::fs::metadata(f).unwrap().len()
    );
}
