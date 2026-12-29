//! A sheet with big eyes, ink, blush, sweat, thin lines and emoji: out/manga-look.png.
use kadrino::{assets::*, export, model::*, pets, render::Store};
fn main() {
    let mut p = Page::print("Manga", 420.0, 350.0);
    p.panels.clear();
    let mut put = |c: CharSpec, at: P, h: f32| {
        let (a, b) = frame(&c);
        p.objects
            .push(Object::new("", at, [h * a / b, h], Kind::Character(c)));
    };
    let hero = CharSpec {
        hair: Hair::Ponytail,
        hair_color: [26, 24, 32],
        outfit: Outfit::Hoodie,
        eyes: Eyes::Big,
        line: 0.6,
        ..Default::default()
    };
    for (i, (face, _)) in Face::ALL.iter().enumerate() {
        put(
            CharSpec {
                face: *face,
                blush: i % 3 == 1,
                sweat: i % 4 == 3,
                view: View::ALL[i % 3].0,
                ..hero.clone()
            },
            [34.0 + (i % 7) as f32 * 58.0, 90.0 + (i / 7) as f32 * 62.0],
            150.0,
        );
    }
    for i in 0..6 {
        let c = CharSpec {
            outline: true,
            ink: i % 2 == 0,
            eyes: if i < 4 { Eyes::Big } else { Eyes::Dots },
            line: [0.6, 1.0, 1.5][i / 2],
            ..cast()[[0, 3, 4][i / 2]].1.clone()
        };
        put(c, [30.0 + i as f32 * 36.0, 230.0], 72.0);
    }
    for i in 0..4 {
        let c = CharSpec {
            eyes: Eyes::Big,
            face: Face::ALL[i * 2].0,
            blush: i == 1,
            line: 0.7,
            hair: Hair::Bald,
            pet: Some(pets::cast()[[0, 1, 4, 7][i]].1.clone()),
            ..Default::default()
        };
        put(c, [245.0 + i as f32 * 34.0, 235.0], 34.0);
    }
    for i in 0..13 {
        let c = cast()[i].1.clone();
        put(
            CharSpec {
                view: if i % 4 == 3 { View::Turned } else { View::Back },
                ..c
            },
            [14.0 + i as f32 * 31.0, 310.0],
            72.0,
        );
    }
    for i in 0..4 {
        put(
            CharSpec {
                view: if i % 2 == 0 { View::Turned } else { View::Back },
                face: Face::Happy,
                hair: Hair::Bald,
                pet: Some(pets::cast()[[0, 3, 4, 7][i]].1.clone()),
                ..Default::default()
            },
            [385.0, 40.0 + i as f32 * 36.0],
            34.0,
        );
    }
    let mut t = TextObj::plain("XD 😂 lol ❤️ 🔥 kot 🐱 👍🏽");
    t.text.size_pt = 24.0;
    p.objects.push(Object::new(
        "",
        [330.0, 205.0],
        [160.0, 14.0],
        Kind::Text(t),
    ));
    export::png(
        std::path::Path::new("out/manga-look.png"),
        &p,
        &Store::default(),
        110.0,
        false,
    )
    .unwrap();
}
