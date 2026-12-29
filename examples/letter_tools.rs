//! A sheet with looks of letters, their ornaments and ready inscriptions: out/letter-tools.png and .pdf.
use kadrino::{assets, export, i18n, model::*, render::Store, starters};
fn main() {
    if std::env::args().any(|a| a == "pl") {
        i18n::set(i18n::Lang::Polish);
    }
    let mut p = Page::print("Letters", 214.0, 250.0);
    p.panels.clear();
    let mut all: Vec<Object> = vec![];
    for (_, l) in assets::looks() {
        all.push(Object::new(
            "",
            [0.0; 2],
            [40.0, 16.0],
            Kind::Text({
                let mut t = TextObj {
                    stretch: true,
                    ..TextObj::plain(&l.obj.text.text)
                };
                t.wear(l, [40.0, 16.0]);
                t
            }),
        ));
    }
    for (warp, name) in Warp::ALL.into_iter().skip(1) {
        let mut t = TextObj {
            stretch: true,
            deco: Deco {
                warp,
                ..Deco::default()
            },
            ..TextObj::plain(i18n::tr(name))
        };
        t.text = TextStyle {
            color: [44, 90, 200],
            font: "Titan One".into(),
            ..t.text
        };
        all.push(Object::new("", [0.0; 2], [40.0, 11.0], Kind::Text(t)));
    }
    let n = all.len();
    for i in 0..n + 7 {
        let (x, y) = (7.0 + (i % 4) as f32 * 50.5, 7.0 + (i / 4) as f32 * 39.5);
        let r = Rect::new(x, y, x + 48.0, y + 37.0);
        let mut k = Panel::new(r.poly());
        k.fill = Some([188, 214, 232]);
        let mut o = all
            .get(i)
            .cloned()
            .unwrap_or_else(|| starters::inscription(i - n, r, 8.0));
        if i < n {
            o.pos = r.center();
        }
        o.pop = Pop::Full;
        k.layer_mut(L_TEXT).objects.push(o);
        p.panels.push(k);
    }
    let store = Store::default();
    export::png("out/letter-tools.png".as_ref(), &p, &store, 200.0, false).unwrap();
    export::pdf(
        "out/letter-tools.pdf".as_ref(),
        "Letters",
        &[&p],
        &store,
        false,
    )
    .unwrap();
}
