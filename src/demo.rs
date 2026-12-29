//! The sample comic, put together only from built-in elements.
use crate::assets::{self, Face, Pose};
use crate::i18n::tr;
use crate::layouts::TEMPLATES;
use crate::model::*;
use crate::render::Store;

pub fn project(store: &Store) -> Project {
    let mut pr = Project::new(tr("Night alarm"));
    pr.script = tr("PAGE 1\nPANEL 1\nNARRATOR: The city. Two minutes past midnight.\nPANEL 2\nZOE (thinks): That sound again…\nPANEL 3\nALEX: Zoe, can you hear me? Something landed on the roof!\nZOE: On my way.\nPANEL 4\nSFX: BOOM!\nPANEL 5\nALIEN: Excuse me. Is this the stop for home?").into();
    let p = &mut pr.pages[0];
    p.panels = TEMPLATES
        .iter()
        .find(|t| t.name == "Rows 2-1-2")
        .expect("template")
        .panels(p);
    let order = crate::convert::reading_order(&p.panels, false);
    let ids: Vec<u64> = order.iter().map(|&i| p.panels[i].id).collect();

    let elem = |id: &str, fill: bool, tile: Option<f32>| {
        let e = assets::catalogue()
            .iter()
            .find(|e| e.id == id)
            .expect("element");
        let a = store
            .import(
                e.name,
                e.svg.clone().into_bytes(),
                crate::i18n::tr("Artwork built into Kadrino"),
                "Kadrino",
                "",
            )
            .expect("built-in SVG");
        let i = ImageObj {
            asset: a.id,
            fill,
            focus: a.focus,
            zoom: 1.0,
            tile,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        };
        Object::new(e.name, [0.0; 2], [1.0; 2], Kind::Image(i))
    };
    let person = |n: usize, pose: Pose, face: Face| assets::CharSpec {
        pose,
        face,
        ..assets::cast()[n].1.clone()
    };
    // Place in panel fractions, height in mm.
    let mut put = |k: usize, layer: &str, at: P, size: P, mut o: Object, pop: Pop| -> P {
        let b = p.panel(ids[k]).expect("panel").bbox();
        o.pos = [b.x0 + b.w() * at[0], b.y0 + b.h() * at[1]];
        o.size = size;
        o.pop = pop;
        let pos = o.pos;
        p.insert(Some(ids[k]), layer, o);
        pos
    };
    let who =
        |c: assets::CharSpec| Object::new("Character", [0.0; 2], [1.0; 2], Kind::Character(c));
    let tone = |k: ToneKind, from: f32, to: f32, color: Rgb| {
        Object::new(
            "Screentone",
            [0.0; 2],
            [1.0; 2],
            Kind::Tone(ToneObj {
                from,
                to,
                color,
                ..ToneObj::new(k)
            }),
        )
    };
    let say = |shape: BubbleShape, text: &str, tip: Option<P>| {
        let mut b = BubbleObj::new(shape, tr(text));
        let size = crate::bubble::auto_size(&b);
        b.tails.extend(tip.map(|tip| Tail {
            tip,
            width: 5.0,
            bend: 0.2,
            ..Tail::default()
        }));
        (
            size,
            Object::new("Balloon", [0.0; 2], size, Kind::Bubble(b)),
        )
    };

    put(
        0,
        L_BG,
        [0.5; 2],
        [1.0; 2],
        elem("bg-night", true, None),
        Pop::None,
    );
    let (s, o) = say(
        BubbleShape::Caption,
        "The city. Two minutes past midnight.",
        None,
    );
    put(0, L_TEXT, [0.32, 0.12], s, o, Pop::Full);

    put(
        1,
        L_BG,
        [0.5; 2],
        [1.0; 2],
        elem("bg-room", true, None),
        Pop::None,
    );
    put(
        1,
        L_BG,
        [0.5; 2],
        [1.0; 2],
        tone(ToneKind::Dots, 0.4, 0.05, [40, 36, 90]),
        Pop::None,
    );
    put(
        1,
        L_COLOR,
        [0.68, 0.72],
        [50.0, 100.0],
        who(person(0, Pose::Think, Face::Calm)),
        Pop::None,
    );
    let (s, o) = say(BubbleShape::Cloud, "That sound again…", Some([19.0, 15.0]));
    put(1, L_TEXT, [0.27, 0.17], s, o, Pop::Full);

    put(
        2,
        L_BG,
        [0.5; 2],
        [1.0; 2],
        elem("bg-lab", true, None),
        Pop::None,
    );
    put(
        2,
        L_COLOR,
        [0.2, 0.7],
        [46.0, 92.0],
        who(person(1, Pose::Wave, Face::Scared)),
        Pop::None,
    );
    put(
        2,
        L_COLOR,
        [0.84, 0.52],
        [52.0, 104.0],
        who(person(0, Pose::Run, Face::Angry)),
        Pop::Full,
    );
    let (s, o) = say(
        BubbleShape::Oval,
        "Zoe, can you hear me? Something landed on the roof!",
        Some([-26.0, 10.0]),
    );
    put(2, L_TEXT, [0.49, 0.2], s, o, Pop::Full);
    let (s, o) = say(BubbleShape::Oval, "On my way.", Some([22.0, -8.0]));
    put(2, L_TEXT, [0.6, 0.76], s, o, Pop::Full);

    put(
        3,
        L_BG,
        [0.5; 2],
        [1.0; 2],
        tone(ToneKind::Focus, 0.25, 0.55, [229, 50, 45]),
        Pop::None,
    );
    let f = &assets::sfx()[0];
    let mut o = Object::new("BOOM!", [0.0; 2], f.size, Kind::Text(f.obj.clone()));
    o.rot = f.rot;
    put(3, L_TEXT, [0.5, 0.5], [54.0, 27.0], o, Pop::Full);

    put(
        4,
        L_BG,
        [0.5; 2],
        [1.0; 2],
        elem("bg-space", true, None),
        Pop::None,
    );
    put(
        4,
        L_COLOR,
        [0.78, 0.66],
        [46.0, 92.0],
        who(person(7, Pose::Wave, Face::Surprised)),
        Pop::Top,
    );
    let (s, o) = say(
        BubbleShape::Oval,
        "Excuse me. Is this the stop for home?",
        Some([33.0, 11.0]),
    );
    put(4, L_TEXT, [0.3, 0.25], s, o, Pop::Full);
    // Tails go to the mouth of whoever the sketch aimed at.
    for p in &mut pr.pages {
        for k in &mut p.panels {
            let who: Vec<(u64, [f32; 3])> = k
                .objects()
                .filter(|o| crate::aim::speaks(o))
                .map(|o| (o.id, crate::aim::mouth(o)))
                .collect();
            for o in k.objects_mut() {
                let tips: Vec<P> = if let Kind::Bubble(b) = &o.kind {
                    b.tails.iter().map(|t| o.to_page(t.tip)).collect()
                } else {
                    vec![]
                };
                if let Kind::Bubble(b) = &mut o.kind {
                    for (t, at) in b.tails.iter_mut().zip(tips) {
                        let far = |m: &[f32; 3]| (m[0] - at[0]).hypot(m[1] - at[1]);
                        t.to = who
                            .iter()
                            .min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))
                            .map_or(0, |w| w.0);
                    }
                }
            }
        }
        crate::aim::follow(p);
    }
    reserve_ids(pr.max_id());
    pr.used_lines = (0..40).collect();
    pr
}
