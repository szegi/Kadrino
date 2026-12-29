//! Saves all starter pages to out/start_*.png.
fn main() {
    let store = kadrino::render::Store::default();
    for (i, s) in kadrino::starters::STARTERS.iter().enumerate() {
        let pr = s.project(&store);
        kadrino::export::png(
            format!("out/start_{i}.png").as_ref(),
            &pr.pages[0],
            &store,
            70.0,
            false,
        )
        .unwrap();
    }
}
