//! A sheet with characters from the side and from behind, every pose and the backgrounds.
use kadrino::assets::{self, *};
fn sheet(name: &str, w: u32, h: u32, body: String) {
    let s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="#cfe6ee"/>{body}</svg>"##
    );
    let t = resvg::usvg::Tree::from_str(&s, &resvg::usvg::Options::default()).unwrap();
    let mut p = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
    resvg::render(&t, Default::default(), &mut p.as_mut());
    p.save_png(name).unwrap();
}
fn main() {
    let cast = assets::cast();
    let at = |i: usize, n: usize, c: &CharSpec, k: f32, dx: f32, dy: f32, top: f32| {
        format!(
            r##"<g transform="translate({} {}) scale({k})">{}</g>"##,
            (i % n) as f32 * dx + dx / 2.0,
            (i / n) as f32 * dy + top,
            character(c)
        )
    };
    let mut s = String::new();
    for (i, (h, _)) in Hair::ALL.iter().enumerate() {
        for (j, v) in [View::Turned, View::Side, View::Back]
            .into_iter()
            .enumerate()
        {
            let c = CharSpec {
                hair: *h,
                view: v,
                face: Face::ALL[i].0,
                beard: i == 6,
                glasses: i == 3,
                ..cast[i % cast.len()].1.clone()
            };
            s += &at(
                j * 11 + i,
                11,
                &CharSpec {
                    pose: Pose::Stand,
                    ..c
                },
                0.75,
                170.0,
                310.0,
                155.0,
            );
        }
    }
    sheet("out/people.png", 1870, 930, s);
    let mut s = String::new();
    for (i, (p, _)) in Pose::ALL.iter().enumerate() {
        for (j, v) in [View::Front, View::Side].into_iter().enumerate() {
            s += &at(
                j * 19 + i + j,
                20,
                &CharSpec {
                    pose: *p,
                    view: v,
                    face: Face::Angry,
                    ..cast[(i + 1) % 4].1.clone()
                },
                0.45,
                110.0,
                200.0,
                95.0,
            );
        }
    }
    for (i, (f, _)) in Face::ALL.iter().enumerate() {
        s += &format!(
            r##"<g transform="translate({} 640) scale(1.3)">{}</g>"##,
            i as f32 * 165.0 + 80.0,
            character(&CharSpec {
                face: *f,
                view: View::Side,
                eyes: if i % 3 == 2 { Eyes::Big } else { Eyes::Dots },
                ..cast[1].1.clone()
            })
        );
    }
    sheet("out/poses.png", 2200, 700, s);
    let mut s = String::new();
    for (i, e) in catalogue()
        .iter()
        .filter(|e| e.cat == "Backgrounds")
        .enumerate()
    {
        s += &format!(
            r##"<svg x="{}" y="{}" width="480" height="320" viewBox="0 0 600 400">{}</svg>"##,
            i % 4 * 490,
            i / 4 * 330,
            e.svg
                .replace("sky\"", &format!("sky{i}\""))
                .replace("#sky)", &format!("#sky{i})"))
        );
    }
    sheet("out/places.png", 1950, 1320, s);
    let mut s = String::new();
    for (i, e) in catalogue().iter().filter(|e| e.cat == TALL).enumerate() {
        s += &format!(
            r##"<svg x="{}" y="{}" width="390" height="624" viewBox="0 0 400 640">{}</svg>"##,
            i % 5 * 400,
            i / 5 * 634,
            e.svg
                .replace("sky\"", &format!("sky{i}\""))
                .replace("#sky)", &format!("#sky{i})"))
        );
    }
    sheet("out/tall.png", 1990, 1260, s);
}
