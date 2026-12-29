//! Three-dimensional figures: out/solids.png and .pdf.
use kadrino::solid::{Build, Figure, POSES, Solid};
use kadrino::{export, model::*, render::Store};

fn main() {
    let mut p = Page::print("Figures", 240.0, 160.0);
    p.panels.clear();
    let all: Vec<Solid> = POSES
        .iter()
        .enumerate()
        .map(|(i, _)| Solid {
            pose: i,
            build: Build::ALL[[0, 1, 0, 3, 2, 1, 3, 0, 1, 0, 3, 1][i]].0,
            turn: [[-25.0, 25.0, -50.0, 60.0][i % 4], 8.0, 0.0],
            ..Solid::new(Figure::Person)
        })
        .chain(Figure::ALL.iter().skip(1).map(|f| Solid::new(f.0)))
        .chain([
            Solid {
                turn: [180.0, 0.0, 0.0],
                ..Solid::new(Figure::Person)
            },
            Solid {
                turn: [-30.0, 60.0, 0.0],
                depth: 0.8,
                ..Solid::new(Figure::Person)
            },
            Solid {
                turn: [20.0, -35.0, 0.0],
                depth: 0.9,
                build: Build::Hero,
                ..Solid::new(Figure::Person)
            },
            Solid {
                shade: false,
                pose: 3,
                turn: [90.0, 0.0, 0.0],
                ..Solid::new(Figure::Person)
            },
            Solid {
                dims: [3.0, 0.5, 1.0],
                turn: [35.0, 30.0, 0.0],
                depth: 0.7,
                ..Solid::new(Figure::Box)
            },
        ])
        .collect();
    for (i, s) in all.into_iter().enumerate() {
        let at = [20.0 + (i % 6) as f32 * 40.0, 20.0 + (i / 6) as f32 * 40.0];
        let mut o = Object::figure("", s, at, 34.0);
        let k = (34.0 / o.size[0]).min(1.0);
        o.size = o.size.map(|v| v * k);
        p.objects.push(o);
    }
    export::png(
        "out/solids.png".as_ref(),
        &p,
        &Store::default(),
        180.0,
        false,
    )
    .unwrap();
    export::pdf(
        "out/solids.pdf".as_ref(),
        "Figures",
        &[&p],
        &Store::default(),
        false,
    )
    .unwrap();
}
