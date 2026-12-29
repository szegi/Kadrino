//! Cost of working with a long comic: 60 sample pages.
use kadrino::{demo, render::Store, storage};
use std::time::Instant;
fn main() {
    let store = Store::default();
    let mut p = demo::project(&store);
    let one = p.pages[0].clone();
    p.pages = vec![one; 60];
    let t = Instant::now();
    let q = p.clone();
    println!("copy for undo: {:?}", t.elapsed());
    let t = Instant::now();
    println!("comparison in every frame: {} {:?}", p == q, t.elapsed());
    let f = std::env::temp_dir().join(format!("kadrino-big-{}.comic", std::process::id()));
    let t = Instant::now();
    storage::save(&f, &p, &store).unwrap();
    println!(
        "save: {:?}, {} kB",
        t.elapsed(),
        std::fs::metadata(&f).unwrap().len() / 1024
    );
    let t = Instant::now();
    storage::load(&f, &store).unwrap();
    println!("load: {:?}", t.elapsed());
    std::fs::remove_file(f).unwrap();
}
