//! Text on an arc, several fonts in one balloon and joined balloons: out/words.png.
use kadrino::{bubble, export, model::*, render::Store};
fn main() {
    let mut p = Page::print("Words", 210.0, 150.0);
    p.panels.clear();
    p.bg = [214, 226, 240];
    let mut put = |i: usize, shape, text: &str, arc: f32, fixed: Option<P>| {
        let mut b = BubbleObj::new(shape, text);
        b.text.arc = arc;
        b.auto_size = fixed.is_none();
        let size = fixed.unwrap_or_else(|| bubble::auto_size(&b));
        b.tails.push(Tail {
            tip: [6.0, size[1] / 2.0 + 8.0],
            width: 4.0,
            ..Tail::default()
        });
        p.objects.push(Object::new(
            "",
            [36.0 + (i % 3) as f32 * 69.0, 24.0 + (i / 3) as f32 * 47.0],
            size,
            Kind::Bubble(b),
        ));
    };
    use BubbleShape::*;
    put(0, Oval, "What a lovely rainbow!", 0.7, None);
    put(1, Oval, "And now a bowl", -0.7, None);
    put(2, Rect, "A small bend\nin two lines", 0.35, None);
    put(
        3,
        Oval,
        "I heard a {Bangers 170%: boom} and then {Kalam: silence}",
        0.0,
        None,
    );
    put(
        4,
        Oval,
        "{Titan One 140%: Sale!} {Patrick Hand: only today}",
        0.5,
        None,
    );
    put(5, Cloud, "Round and round it goes", 1.0, None);
    put(
        6,
        Oval,
        "It has to fit in a balloon of a fixed size",
        0.6,
        Some([46.0, 20.0]),
    );
    for (i, (t, at)) in [
        ("Wait for me!", [92.0, 116.0]),
        ("I am coming too", [112.0, 128.0]),
        ("Really!", [136.0, 138.0]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut b = BubbleObj {
            link: 1,
            ..BubbleObj::new(Oval, t)
        };
        if i == 2 {
            b.tails.push(Tail {
                tip: [22.0, 4.0],
                width: 4.0,
                ..Tail::default()
            });
        }
        p.objects
            .push(Object::new("", at, bubble::auto_size(&b), Kind::Bubble(b)));
    }
    let mut t = TextObj::plain("A caption on an arc");
    t.text.arc = 0.8;
    p.objects
        .push(Object::new("", [180.0, 118.0], [50.0, 10.0], Kind::Text(t)));
    export::png(
        "out/words.png".as_ref(),
        &p,
        &Store::default(),
        200.0,
        false,
    )
    .unwrap();
}
