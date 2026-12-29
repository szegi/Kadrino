//! A sheet with every kind of balloon to look at: out/balloons.png and .pdf.
use kadrino::{bubble, export, model::*, render::Store};
fn main() {
    let mut p = Page::print("Balloons", 210.0, 150.0);
    p.panels.clear();
    p.objects.push(Object::new(
        "background",
        [105.0, 125.0],
        [210.0, 50.0],
        Kind::Tone(ToneObj::new(ToneKind::Lines)),
    ));
    let mut put = |i: usize, b: BubbleObj, size: P| {
        p.objects.push(Object::new(
            "",
            [28.0 + (i % 4) as f32 * 51.0, 20.0 + (i / 4) as f32 * 37.0],
            size,
            Kind::Bubble(b),
        ))
    };
    let tail = |mids: Vec<P>, sharp| Tail {
        tip: [16.0, 17.0],
        width: 5.0,
        bend: 0.2,
        mids,
        sharp,
        ..Tail::default()
    };
    for (i, (s, name)) in BubbleShape::ALL.iter().enumerate().skip(1) {
        let mut b = BubbleObj::new(*s, name);
        b.tails.push(tail(vec![], false));
        put(
            i - 1,
            b,
            if *s == BubbleShape::Flash {
                [44.0, 30.0]
            } else {
                [36.0, 17.0]
            },
        );
    }
    for (i, (l, name)) in Line::ALL.iter().enumerate().skip(1) {
        let mut b = BubbleObj {
            line: *l,
            ..BubbleObj::new(BubbleShape::Oval, name)
        };
        b.tails.push(tail(vec![], false));
        put(i + 7, b, [36.0, 17.0]);
    }
    for (i, sharp) in [(12, true), (13, false)] {
        let mut b = BubbleObj::new(
            BubbleShape::Oval,
            if sharp { "Bent tail" } else { "Winding tail" },
        );
        b.tails.push(Tail {
            tip: [2.0, 21.0],
            width: 5.0,
            bend: 0.0,
            mids: vec![[12.0, 12.0], [-6.0, 15.0]],
            sharp,
            ..Tail::default()
        });
        put(i, b, [36.0, 15.0]);
    }
    put(
        14,
        BubbleObj {
            fill_opacity: 0.5,
            ..BubbleObj::new(BubbleShape::Oval, "See-through")
        },
        [40.0, 18.0],
    );
    let pts: Vec<P> = (0..90)
        .map(|i| i as f32 / 90.0 * std::f32::consts::TAU)
        .map(|t| {
            [
                t.cos() * (18.0 + 3.0 * (t * 3.0).sin()),
                t.sin() * (10.0 + 2.0 * (t * 2.0).cos()),
            ]
        })
        .collect();
    let (custom, _, size) = bubble::from_drawing(&pts).unwrap();
    let mut b = BubbleObj {
        custom,
        auto_size: false,
        ..BubbleObj::new(BubbleShape::Custom, "Drawn by hand")
    };
    b.tails.push(tail(vec![], false));
    put(15, b, size);
    let store = Store::default();
    export::png("out/balloons.png".as_ref(), &p, &store, 200.0, false).unwrap();
    export::pdf(
        "out/balloons.pdf".as_ref(),
        "Balloons",
        &[&p],
        &store,
        false,
    )
    .unwrap();
}
