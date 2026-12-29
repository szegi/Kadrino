//! Looks of one photo side by side: cargo run --example photo -- file.jpg
use kadrino::model::{Photo, PhotoLook};

fn main() {
    let img = image::open(std::env::args().nth(1).expect("give a file")).unwrap();
    for (look, name) in PhotoLook::ALL {
        let t = std::time::Instant::now();
        let cut = look == PhotoLook::Plain || look == PhotoLook::Dots;
        kadrino::photo::apply(
            &img,
            Photo {
                look,
                cut,
                ..Photo::default()
            },
        )
        .save(format!("out/photo_{name}.png"))
        .unwrap();
        println!("{name}: {} ms", t.elapsed().as_millis());
    }
}
