//! Sheets with characters in three dimensions: out/space-*.png.
//! `cargo run --release --example space -- name columns` where the name says what to show.
use kadrino::assets::{self, *};
use kadrino::solid::{Solid, Style};
use kadrino::{export, model::*, render::Store};

fn sheet(name: &str, cols: usize, all: Vec<Object>) {
    let cell = [46.0, 62.0];
    let rows = all.len().div_ceil(cols);
    let mut p = Page::print("", cell[0] * cols as f32, cell[1] * rows as f32);
    p.panels.clear();
    for (i, mut o) in all.into_iter().enumerate() {
        let k = (42.0 / o.size[0]).min(56.0 / o.size[1]).min(1.0);
        o.size = o.size.map(|v| v * k);
        o.pos = [
            cell[0] * ((i % cols) as f32 + 0.5),
            cell[1] * ((i / cols) as f32 + 0.5),
        ];
        p.objects.push(o);
    }
    let store = Store::default();
    let t = std::time::Instant::now();
    export::png(
        format!("out/space-{name}.png").as_ref(),
        &p,
        &store,
        if name == "big" { 280.0 } else { 130.0 },
        false,
    )
    .unwrap();
    println!("{name} {:?}", t.elapsed());
}

fn flat(c: &CharSpec) -> Object {
    let f = assets::frame(c);
    Object::new(
        "",
        [0.0; 2],
        [54.0 * f.0 / f.1, 54.0],
        Kind::Character(c.clone()),
    )
}

fn space(c: &CharSpec, turn: Option<[f32; 3]>, style: Style) -> Object {
    let mut s = Solid::of(c).unwrap();
    s.style = style;
    s.turn = turn.unwrap_or(s.turn);
    let a = s.drawing().area;
    let k = 54.0;
    Object::new("", [0.0; 2], [a.w() * k, a.h() * k], Kind::Solid(s))
}

fn main() {
    let what = std::env::args().nth(1).unwrap_or_default();
    let cast = assets::cast();
    let stand = |c: &CharSpec| CharSpec {
        pose: Pose::Stand,
        ..c.clone()
    };
    let mut all = vec![];
    let is = |n: &str| what == n || what.is_empty();
    if is("cast") {
        for (_, c) in cast.iter().take(8) {
            all.push(flat(c));
            all.extend([Style::Volume, Style::Drawn, Style::Contour].map(|s| space(c, None, s)));
        }
        sheet("cast", 8, std::mem::take(&mut all));
    }
    if is("hair") {
        for (h, _) in Hair::ALL {
            let c = CharSpec {
                hair: *h,
                face: Face::Happy,
                ..stand(&cast[1].1)
            };
            for y in [0.0, 40.0, 90.0, 180.0] {
                all.push(space(
                    &c,
                    Some([y, 5.0, 0.0]),
                    if y == 40.0 {
                        Style::Volume
                    } else {
                        Style::Drawn
                    },
                ));
            }
        }
        sheet("hair", 12, std::mem::take(&mut all));
    }
    if is("wear") {
        for (o, _) in Outfit::ALL {
            let c = CharSpec {
                outfit: *o,
                ..stand(&cast[2].1)
            };
            for (p, y) in [
                (Pose::Stand, -25.0),
                (Pose::Kick, 40.0),
                (Pose::Sit, -40.0),
                (Pose::Stand, 160.0),
            ] {
                all.push(space(
                    &CharSpec {
                        pose: p,
                        ..c.clone()
                    },
                    Some([y, 8.0, 0.0]),
                    Style::Drawn,
                ));
            }
        }
        sheet("wear", 8, std::mem::take(&mut all));
    }
    if is("pose") {
        for (p, _) in Pose::ALL {
            let c = CharSpec {
                pose: *p,
                ..cast[0].1.clone()
            };
            all.push(flat(&c));
            all.push(space(&c, None, Style::Drawn));
        }
        sheet("pose", 10, std::mem::take(&mut all));
    }
    if what == "big" {
        let c = |i: usize| cast[i].1.clone();
        let hug = CharSpec {
            outfit: Outfit::Dress,
            pose: Pose::Sit,
            ..c(5)
        };
        for (c, y) in [
            (c(1), 35.0),
            (hug, -35.0),
            (
                CharSpec {
                    pose: Pose::Fly,
                    ..c(0)
                },
                58.0,
            ),
        ] {
            all.extend([Style::Volume, Style::Contour].map(|s| space(&c, Some([y, 10.0, 0.0]), s)));
        }
        sheet("big", 3, std::mem::take(&mut all));
    }
    if is("sides") {
        for (_, p) in kadrino::pets::cast() {
            let c = CharSpec {
                pet: Some(kadrino::pets::Pet { human: true, ..p }),
                outfit: Outfit::Stripes,
                ..stand(&cast[1].1)
            };
            for y in [60.0, 90.0, 120.0] {
                all.push(space(&c, Some([y, 5.0, 0.0]), Style::Drawn));
            }
        }
        sheet("sides", 9, std::mem::take(&mut all));
    }
    if is("pets") {
        for (_, p) in kadrino::pets::cast() {
            let c = CharSpec {
                pet: Some(kadrino::pets::Pet { human: true, ..p }),
                hair: Hair::Bald,
                ..stand(&cast[0].1)
            };
            all.push(flat(&c));
            all.push(space(&c, Some([-30.0, 5.0, 0.0]), Style::Drawn));
        }
        sheet("pets", 10, std::mem::take(&mut all));
    }
}
