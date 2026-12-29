//! Checks which Polish letters are missing from the font files.
fn main() {
    for f in std::env::args().skip(1) {
        let ok = std::fs::read(&f).is_ok_and(|d| kadrino::text::add_font(&f, vec![d]));
        println!(
            "{f}: {}",
            if ok {
                format!(
                    "missing “{}”",
                    kadrino::text::missing_glyphs(&f, kadrino::text::POLISH)
                )
            } else {
                "unreadable".into()
            }
        );
    }
}
