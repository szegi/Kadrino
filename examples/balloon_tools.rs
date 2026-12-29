//! A sheet with the tails, borders, spikes and shadows of balloons: out/balloon-tools.png and .pdf.
use kadrino::{aim, bubble, export, model::*, render::Store};
fn main() {
    let mut p = Page::print("Balloons", 214.0, 190.0);
    p.panels.clear();
    let t = |tip: P| Tail {
        tip,
        width: 5.0,
        bend: 0.2,
        ..Tail::default()
    };
    let b = |s, w: &str| BubbleObj {
        auto_size: false,
        tails: vec![t([12.0, 19.0])],
        ..BubbleObj::new(s, w)
    };
    let polish = std::env::args().any(|a| a == "pl");
    let n = |en: &'static str, pl: &'static str| if polish { pl } else { en };
    let mut all: Vec<Vec<(BubbleObj, P)>> = vec![];
    let names = [
        "Plain",
        "Lightning",
        "Circles",
        "Line",
        "Little star",
        "Speaker outside",
        "Inward",
    ];
    let pl = [
        "Zwykły",
        "Błyskawica",
        "Kółka",
        "Linia",
        "Gwiazdka",
        "Mówi ktoś spoza kadru",
        "Do środka",
    ];
    for (i, (kind, _)) in TailKind::ALL.into_iter().enumerate() {
        let tip = if kind == TailKind::Cut {
            [-30.0, 14.0]
        } else {
            [12.0, 19.0]
        };
        all.push(vec![(
            BubbleObj {
                tails: vec![Tail { kind, ..t(tip) }],
                ..b(BubbleShape::Oval, n(names[i], pl[i]))
            },
            [0.0, -4.0],
        )]);
    }
    all.push(vec![(
        BubbleObj {
            tails: vec![Tail {
                root: 0.8,
                ..t([12.0, 19.0])
            }],
            ..b(BubbleShape::Rect, n("Tail moved", "Ogonek przesunięty"))
        },
        [0.0, -4.0],
    )]);
    all.push(vec![(
        BubbleObj {
            spikes: [0.6, 1.6],
            ..b(BubbleShape::Shout, n("Few", "Mało"))
        },
        [0.0, -4.0],
    )]);
    all.push(vec![(
        BubbleObj {
            spikes: [1.8, 0.6],
            ..b(BubbleShape::Shout, n("Many", "Dużo"))
        },
        [0.0, -4.0],
    )]);
    for d in [[0.0, -1.0], [1.0, 0.0]] {
        all.push(vec![(
            BubbleObj {
                press: Some(d),
                auto_size: true,
                tails: vec![],
                ..b(
                    BubbleShape::Oval,
                    n("Pressed against the border", "Dosunięty do ramki"),
                )
            },
            [d[0] * 14.0, d[1] * 10.0],
        )]);
    }
    for i in 14..BUBBLE_LOOKS.len() {
        let kind = if i == 17 {
            TailKind::Bolt
        } else {
            TailKind::Auto
        };
        let words = [
            "Narrator",
            n("Bare words", "Same słowa"),
            n("Glow", "Poświata"),
            n("Telephone", "Telefon"),
        ][i - 14];
        all.push(vec![(
            BubbleObj {
                auto_size: false,
                tails: vec![Tail {
                    kind,
                    ..t([12.0, 19.0])
                }],
                ..BubbleObj::look(i, words)
            },
            [0.0, -4.0],
        )]);
    }
    for (air, words) in [
        (0.0, n("No air", "Bez oddechu")),
        (3.5, n("With air", "Z oddechem")),
    ] {
        all.push(vec![(
            BubbleObj {
                air,
                auto_size: true,
                tails: vec![],
                ..b(BubbleShape::Oval, words)
            },
            [0.0, 0.0],
        )]);
    }
    for (k, aura) in [Aura::Shadow, Aura::Glow].into_iter().enumerate() {
        let one = |words: &str, tails| BubbleObj {
            link: 5 + k as u64,
            neck: 0.8,
            neck_bend: 0.6,
            aura,
            aura_size: 1.4,
            aura_color: [120, 60, 160],
            auto_size: true,
            tails,
            ..b(BubbleShape::Oval, words)
        };
        all.push(vec![
            (one(n("Joined", "Połączone"), vec![]), [-9.0, -9.0]),
            (one(n("by a bend", "łukiem"), vec![]), [9.0, 9.0]),
        ]);
    }
    for (i, list) in all.into_iter().enumerate() {
        let (x, y) = (7.0 + (i % 4) as f32 * 50.5, 7.0 + (i / 4) as f32 * 35.5);
        let mut k = Panel::new(Rect::new(x, y, x + 48.0, y + 33.0).poly());
        k.fill = Some([214, 226, 236]);
        for (b, d) in list {
            let size = if b.auto_size {
                bubble::auto_size(&b)
            } else {
                [34.0, 15.0]
            };
            let mut o = Object::new(
                "",
                [x + 24.0 + d[0], y + 16.5 + d[1]],
                size,
                Kind::Bubble(b),
            );
            o.pop = Pop::Full;
            k.layer_mut(L_TEXT).objects.push(o);
        }
        p.panels.push(k);
    }
    aim::follow(&mut p);
    let store = Store::default();
    export::png("out/balloon-tools.png".as_ref(), &p, &store, 200.0, false).unwrap();
    export::pdf(
        "out/balloon-tools.pdf".as_ref(),
        "Balloons",
        &[&p],
        &store,
        false,
    )
    .unwrap();
}
