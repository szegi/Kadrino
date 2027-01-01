//! Sheets of the brush of things: out/things-*.png. `-- lines` and so on picks one.
use kadrino::things::{Family, Look, React, Row, What, calm};
use kadrino::{export, model::*, render::Store};
use std::f32::consts::TAU;

fn row(what: What, look: Look, size: f32, seed: u32, v: &[P]) -> Object {
    let mut o = Object::drawn(
        "",
        StrokeObj {
            width: size,
            row: Some(Box::new(Row {
                look,
                seed,
                ..Row::new(what)
            })),
            ..StrokeObj::default()
        },
        &calm(v, size),
        &[],
    );
    o.fit_row();
    o
}

fn wave(x: f32, y: f32, w: f32, h: f32) -> Vec<P> {
    (0..80)
        .map(|i| i as f32 / 79.0)
        .map(|t| [x + t * w, y + (t * TAU).sin() * h])
        .collect()
}

fn ring(c: P, r: P) -> Vec<P> {
    (0..=80)
        .map(|i| (i % 80) as f32 / 80.0 * TAU)
        .map(|t| [c[0] + t.cos() * r[0], c[1] + t.sin() * r[1]])
        .collect()
}

fn main() {
    let only = std::env::args().nth(1);
    let store = Store::default();
    let sheet = |name: &str, w: f32, h: f32, v: Vec<Object>| {
        if only.as_deref().is_some_and(|o| o != name) {
            return;
        }
        let mut p = Page::print("", w, h);
        p.panels.clear();
        p.objects = v;
        let t = std::time::Instant::now();
        export::png(
            format!("out/things-{name}.png").as_ref(),
            &p,
            &store,
            170.0,
            false,
        )
        .unwrap();
        println!("{name} {:?}", t.elapsed());
        // The dots are patterns, which a PDF draws in its own way.
        if name == "dots" {
            export::pdf("out/things-dots.pdf".as_ref(), name, &[&p], &store, false).unwrap();
        }
    };
    for (look, name) in [
        (Look::Colour, "lines"),
        (Look::Ink, "ink"),
        (Look::Shadow, "shadow"),
        (Look::Grey, "grey"),
    ] {
        for (part, kinds) in What::ALL.chunks(18).enumerate() {
            let v = kinds
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let (x, y) = ((i % 2) as f32 * 135.0 + 12.0, 44.0 + (i / 2) as f32 * 45.0);
                    let seed = 7 + (i + part * 18) as u32;
                    row(w.0, look, w.0.size(), seed, &wave(x, y, 112.0, 4.0))
                })
                .collect();
            sheet(&format!("{name}{}", part + 1), 270.0, 420.0, v);
        }
    }
    // The crowds without faces, large.
    let v = [What::Gray, What::Stares, What::Gray, What::Stares]
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            let look = [Look::Colour, Look::Colour, Look::Ink, Look::Grey][i];
            let line = wave(18.0, 62.0 + i as f32 * 64.0, 150.0, 4.0);
            row(w, look, 40.0, 3 + i as u32, &line)
        })
        .collect();
    sheet("gray", 186.0, 268.0, v);
    // All kinds in one table.
    for (look, name) in [(Look::Colour, "all"), (Look::Ink, "outlines")] {
        let v = What::ALL
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let (x, y) = ((i % 4) as f32 * 80.0 + 10.0, 38.0 + (i / 4) as f32 * 48.0);
                let lies = w.0.family() == Family::Links;
                let y = if lies { y - 9.0 } else { y };
                let size = w.0.size().min(22.0);
                row(w.0, look, size, 3 + i as u32, &wave(x, y, 60.0, 2.5))
            })
            .collect();
        sheet(name, 320.0, 600.0, v);
    }
    let long: Vec<What> = (What::ALL.iter().map(|w| w.0))
        .filter(|w| matches!(w.family(), Family::Wall | Family::Links))
        .collect();
    for (part, walls) in long.chunks(7).enumerate() {
        let mut v = vec![];
        for (i, w) in walls.iter().copied().enumerate() {
            let y = 40.0 + i as f32 * 52.0;
            v.push(row(
                w,
                Look::Colour,
                w.size(),
                3,
                &ring([42.0, y], [30.0, 14.0]),
            ));
            let s: Vec<P> = (0..90)
                .map(|i| i as f32 / 89.0)
                .map(|t| [120.0 + (t * TAU * 1.3).cos() * 34.0, y - 18.0 + t * 38.0])
                .collect();
            v.push(row(w, Look::Colour, w.size(), 4, &s));
            let mut arch = row(
                w,
                Look::Colour,
                (w.size() * 0.7).min(12.0),
                5,
                &wave(168.0, y, 85.0, 12.0),
            );
            if let Kind::Stroke(s) = &mut arch.kind {
                s.row.as_mut().unwrap().turn = true;
            }
            arch.fit_row();
            v.push(arch);
        }
        sheet(&format!("bends{}", part + 1), 270.0, 390.0, v);
    }
    let with = |mut o: Object, f: &dyn Fn(&mut Row)| {
        if let Kind::Stroke(s) = &mut o.kind {
            f(s.row.as_mut().unwrap());
        }
        o.fit_row();
        o
    };
    // Areas.
    let v = [
        What::Crowd,
        What::Leafy,
        What::Gray,
        What::Grass,
        What::Spruce,
        What::Petals,
        What::Birds,
        What::Town,
        What::Stares,
    ]
    .iter()
    .enumerate()
    .map(|(i, w)| {
        let c = [55.0 + (i % 3) as f32 * 105.0, 55.0 + (i / 3) as f32 * 95.0];
        let o = row(*w, Look::Colour, w.size() * 0.6, 7, &ring(c, [44.0, 30.0]));
        with(o, &|r| r.area = true)
    })
    .collect();
    sheet("area", 320.0, 300.0, v);
    // Dots.
    let v = [
        What::Gray,
        What::Crowd,
        What::Leafy,
        What::Town,
        What::Brick,
        What::Army,
        What::Stares,
        What::Cars,
    ]
    .iter()
    .enumerate()
    .map(|(i, w)| {
        let (x, y) = (12.0 + (i % 2) as f32 * 92.0, 42.0 + (i / 2) as f32 * 42.0);
        row(*w, Look::Dots, w.size(), 7, &wave(x, y, 76.0, 2.0))
    })
    .collect();
    sheet("dots", 190.0, 180.0, v);
    // Looking at a point, running from it, and room for a hero.
    let mut v = vec![];
    for (i, (w, react)) in [
        (What::Crowd, React::Look),
        (What::Crowd, React::Flee),
        (What::Stares, React::Look),
        (What::Eyes, React::Look),
        (What::Crowd, React::Look),
        (What::Crowd, React::None),
    ]
    .into_iter()
    .enumerate()
    {
        let c = [62.0 + (i % 2) as f32 * 120.0, 52.0 + (i / 2) as f32 * 88.0];
        let o = row(w, Look::Colour, w.size() * 0.55, 7, &ring(c, [52.0, 32.0]));
        // The point is the middle of the area, or lies far above it.
        let up = if i == 4 { -60.0 } else { 0.0 };
        v.push(with(o, &|r| {
            (r.area, r.react, r.focus) = (true, react, [-52.0, up]);
            if i == 5 {
                r.gaps = vec![[-52.0, 10.0, 5.0, 28.0]];
            }
        }));
    }
    sheet("react", 250.0, 280.0, v);
    // One's own things.
    let hero = |i: u32| {
        let who = kadrino::assets::CharSpec {
            top: [[214, 60, 52], [60, 120, 200], [240, 180, 40]][i as usize],
            hair: kadrino::assets::Hair::ALL[2 + i as usize * 3].0,
            ..Default::default()
        };
        let f = kadrino::assets::frame(&who);
        let k = 40.0 / 385.0;
        Object::new(
            "",
            [30.0 * i as f32, 0.0],
            [f.0 * k, f.1 * k],
            Kind::Character(who),
        )
    };
    let pic = |svg: &str, x: f32, size: P| {
        let a = store
            .import("x", svg.as_bytes().to_vec(), "", "", "")
            .unwrap();
        let mut o = Object::new("", [x, 5.0], size, Kind::Solid(Default::default()));
        o.kind = Kind::Image(serde_json::from_value(serde_json::json!({"asset": a.id, "fill": false, "focus": [0.5, 0.5], "zoom": 1.0, "tile": null})).unwrap());
        o
    };
    let all: Vec<Object> = (0..3).map(hero).collect();
    let pet = pic(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60"><circle cx="30" cy="34" r="24" fill="#f2a03c" stroke="#111111" stroke-width="3"/><path d="M12 18L10 2L26 12zM48 18L50 2L34 12z" fill="#c8702a" stroke="#111111" stroke-width="3"/><circle cx="22" cy="32" r="3"/><circle cx="38" cy="32" r="3"/></svg>"##,
        120.0,
        [20.0, 20.0],
    );
    let models = kadrino::own::models(&[all, vec![pet]].concat());
    let mut v = vec![];
    for (i, l) in Look::ALL.iter().enumerate() {
        let (x, y) = (12.0 + (i % 2) as f32 * 105.0, 40.0 + (i / 2) as f32 * 44.0);
        v.push(with(
            row(What::Crowd, l.0, 28.0, 7, &wave(x, y, 84.0, 2.0)),
            &|r| {
                (r.own, r.deep) = (models.clone(), if i == 0 { 0.4 } else { 0.0 });
            },
        ));
    }
    let apart = v[0].row_apart();
    for mut o in apart {
        o.pos[0] += 105.0;
        o.pos[1] += 88.0;
        v.push(o);
    }
    sheet("own", 215.0, 145.0, v);
}
