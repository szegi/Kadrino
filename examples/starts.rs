//! Every starter as a small picture: out/starts/*.png.
use kadrino::{export, i18n, render::Store, starters::STARTERS};
fn main() {
    std::fs::create_dir_all("out/starts").unwrap();
    i18n::set(i18n::Lang::Polish);
    for (i, s) in STARTERS.iter().enumerate() {
        let store = Store::default();
        let p = s.project(&store).pages.remove(0);
        export::png(
            std::path::Path::new(&format!("out/starts/{i:02}.png")),
            &p,
            &store,
            500.0 / p.w.max(p.h) * 25.4,
            false,
        )
        .unwrap();
    }
}
