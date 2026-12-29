//! Tools for drawing by hand: out/draw-tools.png and .pdf.
use kadrino::draw::{self, Form, Mirror, Sheet};
use kadrino::{export, i18n, model::*, render::Store};
use std::f32::consts::TAU;

fn line(s: StrokeObj, pts: &[P]) -> Object {
    Object::drawn("", s, pts, &[])
}

fn main() {
    if std::env::args().any(|a| a == "pl") {
        i18n::set(i18n::Lang::Polish);
    }
    let pl = i18n::now() == i18n::Lang::Polish;
    let mut p = Page::print("Drawing", 214.0, 170.0);
    p.panels.clear();
    let store = Store::default();
    let titles = if pl {
        [
            "Pędzle",
            "Równe kształty",
            "Wiadro",
            "Gumka",
            "Symetria",
            "Perspektywa",
        ]
    } else {
        [
            "Brushes",
            "Even shapes",
            "Bucket",
            "Eraser",
            "Symmetry",
            "Perspective",
        ]
    };
    let pen = |width: f32| StrokeObj {
        width,
        ..StrokeObj::default()
    };
    for (i, title) in titles.into_iter().enumerate() {
        let (x, y) = (7.0 + (i % 3) as f32 * 67.5, 7.0 + (i / 3) as f32 * 79.5);
        let r = Rect::new(x, y, x + 65.0, y + 77.0);
        let mut k = Panel::new(r.poly());
        k.fill = Some([255, 253, 247]);
        let c = [r.center()[0], r.center()[1] + 4.0];
        let mut v: Vec<Object> = vec![];
        let wobbly = |v: &[P]| -> Vec<P> {
            draw::even(v, 1.2)
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    [
                        p[0] + (i as f32 * 0.8).sin() * 0.5,
                        p[1] + (i as f32 * 0.6).cos() * 0.5,
                    ]
                })
                .collect()
        };
        match i {
            0 => {
                for (j, (name, nib, width, taper)) in BRUSHES.iter().enumerate() {
                    let at = [x + 25.0, y + 15.0 + j as f32 * 6.3];
                    let pts: Vec<P> = (0..50)
                        .map(|k| k as f32 / 49.0)
                        .map(|t| [at[0] + t * 36.0, at[1] - (t * TAU).sin() * 1.6])
                        .collect();
                    v.push(line(
                        StrokeObj {
                            nib: *nib,
                            width: width.min(4.0),
                            taper: *taper,
                            ..StrokeObj::default()
                        },
                        &pts,
                    ));
                    let mut t = TextObj::plain(i18n::tr(name));
                    t.text.size_pt = 7.0;
                    v.push(Object::new(
                        "",
                        [x + 13.0, at[1]],
                        [22.0, 5.0],
                        Kind::Text(t),
                    ));
                }
            }
            1 => {
                for (j, form) in [Form::Oval, Form::Box, Form::Triangle]
                    .into_iter()
                    .enumerate()
                {
                    let y = y + 14.0 + j as f32 * 21.0;
                    let drawn =
                        wobbly(&draw::form(form, [x + 5.0, y], [x + 27.0, y + 17.0], false).0);
                    v.push(line(pen(0.7), &drawn));
                    let (even, sharp) = draw::tidy(&drawn).expect("a shape");
                    v.push(line(
                        StrokeObj { sharp, ..pen(0.9) },
                        &even.iter().map(|p| [p[0] + 32.0, p[1]]).collect::<Vec<_>>(),
                    ));
                }
            }
            2 => {
                // A flower with breaks in its outline.
                for j in 0..6 {
                    let a = j as f32 / 6.0 * TAU;
                    let m = [c[0] + a.cos() * 15.0, c[1] + a.sin() * 15.0];
                    let petal: Vec<P> = (0..=30)
                        .map(|k| a - 2.5 + k as f32 / 30.0 * 5.0)
                        .map(|t| [m[0] + t.cos() * 7.6, m[1] + t.sin() * 7.6])
                        .collect();
                    v.push(line(pen(0.9), &petal));
                }
                v.push(line(
                    pen(0.9),
                    &(0..=40)
                        .map(|k| k as f32 / 40.0 * 6.1)
                        .map(|t| [c[0] + t.cos() * 7.6, c[1] + t.sin() * 7.6])
                        .collect::<Vec<_>>(),
                ));
            }
            3 => {
                let ring = draw::form(
                    Form::Oval,
                    [c[0] - 24.0, c[1] - 26.0],
                    [c[0] + 24.0, c[1] - 2.0],
                    false,
                )
                .0;
                for (pts, cut) in draw::rub(&ring, [c[0] - 6.0, c[1] - 26.0], 4.0).unwrap() {
                    v.push(line(
                        StrokeObj {
                            cut,
                            taper: true,
                            ..pen(1.6)
                        },
                        &pts,
                    ));
                }
                let bars: Vec<Vec<P>> = (0..4)
                    .map(|j| {
                        vec![
                            [c[0] - 20.0 + j as f32 * 13.0, c[1] + 4.0],
                            [c[0] - 20.0 + j as f32 * 13.0, c[1] + 28.0],
                        ]
                    })
                    .collect();
                for y in [10.0, 22.0] {
                    let long = [[c[0] - 27.0, c[1] + y], [c[0] + 26.0, c[1] + y]];
                    for (pts, cut) in
                        draw::rub_between(&long, &bars, [c[0], c[1] + y], 1.0).unwrap()
                    {
                        v.push(line(StrokeObj { cut, ..pen(1.2) }, &pts));
                    }
                }
                v.extend(bars.iter().map(|b| line(pen(1.2), b)));
            }
            4 => {
                for (wide, turn, color) in [(7.0, 0.0, [44, 120, 220]), (-6.0, 0.39, [229, 50, 45])]
                {
                    let pts: Vec<P> = (0..=24)
                        .map(|k| k as f32 / 24.0)
                        .map(|t| (4.0 + t * 22.0, (t * 3.1).sin() * wide))
                        .map(|(up, side)| {
                            [
                                c[0] + side * f32::cos(turn) + up * f32::sin(turn),
                                c[1] + side * f32::sin(turn) - up * f32::cos(turn),
                            ]
                        })
                        .collect();
                    v.extend(Mirror::Snow.images(c, 0.0, 4, &pts).iter().map(|q| {
                        line(
                            StrokeObj {
                                color,
                                taper: true,
                                ..pen(1.6)
                            },
                            q,
                        )
                    }));
                }
            }
            _ => {
                let far = [c[0], c[1] - 12.0];
                let mut to = |a: P, b: P| {
                    let b = draw::in_perspective(a, b, far);
                    v.push(line(
                        StrokeObj {
                            sharp: true,
                            ..pen(1.0)
                        },
                        &[a, b],
                    ));
                    b
                };
                for s in [-1.0, 1.0] {
                    for (dy, h) in [(-30.0, 62.0), (-30.0, 0.0), (32.0, 0.0)] {
                        let a = [c[0] + s * 28.0, c[1] + dy];
                        let b = if h > 0.0 {
                            [a[0], a[1] + h]
                        } else {
                            [a[0] - s * 16.0, a[1] + (far[1] - a[1]) * 0.57]
                        };
                        let end = to(a, b);
                        if h == 0.0 && dy < 0.0 {
                            to(end, [end[0], end[1] + 26.5]);
                        }
                    }
                }
                for (side, dy) in [(28.0, 32.0), (28.0, -30.0), (12.0, 6.92), (12.0, -19.74)] {
                    to([c[0] - side, c[1] + dy], [c[0] + side, c[1] + dy]);
                }
            }
        }
        let mut t = TextObj::plain(title);
        t.text.size_pt = 12.0;
        k.layer_mut(L_TEXT).objects.push(Object::new(
            "",
            [c[0], y + 6.0],
            [60.0, 8.0],
            Kind::Text(t),
        ));
        k.layer_mut(L_INK).objects = v;
        p.panels.push(k);
    }
    // Pours colour the way the program does it.
    let k = p.panels[2].clone();
    let (r, scale) = (k.bbox(), 12.0);
    let c = [r.center()[0], r.center()[1] + 4.0];
    for j in 0..7 {
        let a = j as f32 / 6.0 * TAU;
        let at = if j == 6 {
            c
        } else {
            [c[0] + a.cos() * 16.0, c[1] + a.sin() * 16.0]
        };
        let pm = store.render(&p, r, scale, false).unwrap();
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let px: Vec<[u8; 4]> = pm
            .pixels()
            .iter()
            .map(|p| [p.red(), p.green(), p.blue(), p.alpha()])
            .collect();
        let seed = ((at[1] - r.y0) * scale) as usize * w + ((at[0] - r.x0) * scale) as usize;
        let on = draw::pour(
            &Sheet {
                w,
                h,
                px: &px,
                open: &vec![true; w * h],
            },
            seed,
            4.0 * scale,
            3,
        );
        let area: Vec<Vec<P>> = draw::rings(&on, w, h, 30.0)
            .into_iter()
            .map(|v| {
                v.into_iter()
                    .map(|p| [r.x0 + p[0] / scale, r.y0 + p[1] / scale])
                    .collect()
            })
            .collect();
        let color = [
            [229, 50, 45],
            [255, 122, 26],
            [255, 214, 0],
            [64, 170, 84],
            [44, 120, 220],
            [150, 90, 200],
            [255, 236, 170],
        ][j];
        p.panels[2].layer_mut(L_COLOR).objects.push(Object::drawn(
            "",
            StrokeObj {
                color,
                ..StrokeObj::default()
            },
            &[],
            &area,
        ));
    }
    export::png("out/draw-tools.png".as_ref(), &p, &store, 200.0, false).unwrap();
    export::pdf(
        "out/draw-tools.pdf".as_ref(),
        "Drawing",
        &[&p],
        &store,
        false,
    )
    .unwrap();
}
