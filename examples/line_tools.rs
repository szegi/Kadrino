//! Texts and pictures along lines: out/line-tools.png and .pdf.
use kadrino::{assets, export, i18n, model::*, render::Store, track};
fn main() {
    if std::env::args().any(|a| a == "pl") {
        i18n::set(i18n::Lang::Polish);
    }
    let pl = i18n::now() == i18n::Lang::Polish;
    let mut p = Page::print("Lines", 214.0, 170.0);
    p.panels.clear();
    let store = Store::default();
    let words = if pl {
        [
            "Dzi\u{119}kuj\u{119} za wszystko!",
            "La la la, \u{15b}piewam sobie weso\u{142}o",
            "Gdzie ja jestem? Co si\u{119} dzieje?",
        ]
    } else {
        [
            "Thank you for everything!",
            "La la la, I sing all day long",
            "Where am I? What is going on?",
        ]
    };
    let looks = assets::looks();
    for i in 0..6 {
        let (x, y) = (7.0 + (i % 3) as f32 * 67.5, 7.0 + (i / 3) as f32 * 79.5);
        let r = Rect::new(x, y, x + 65.0, y + 77.0);
        let mut k = Panel::new(r.poly());
        k.fill = Some(
            [
                [250, 236, 196],
                [204, 226, 240],
                [226, 214, 240],
                [240, 240, 244],
                [206, 232, 200],
                [250, 214, 214],
            ][i],
        );
        let c = r.center();
        let mut o = if i < 3 {
            let mut t = TextObj::plain(words[i]);
            t.wear(&looks[[0, 7, 4][i]].1, [60.0, 9.0]);
            t.stretch = false;
            t.text.size_pt = 26.0;
            Object::new("", c, [60.0, 9.0], Kind::Text(t))
        } else {
            let a = {
                let e = assets::catalogue()
                    .iter()
                    .find(|e| e.id == ["pr-shoe", "pr-paw", "em-heart"][i - 3])
                    .expect("a picture");
                store
                    .import(e.name, e.svg.clone().into_bytes(), "", "", "")
                    .expect("a picture")
            };
            let w = [13.0, 8.0, 8.0][i - 3];
            Object::new(
                "",
                c,
                [w, w * a.h / a.w],
                Kind::Image(ImageObj {
                    asset: a.id.clone(),
                    fill: false,
                    focus: a.focus,
                    zoom: 1.0,
                    tile: None,
                    recolor: Default::default(),
                    photo: Default::default(),
                    origin: None,
                    turn: 0.0,
                    shift: [0.0; 2],
                }),
            )
        };
        o.lay_along(&track::ready([1, 2, 4, 2, 4, 3][i], c, 56.0));
        if let Some(t) = &mut o.track {
            t.steps = i == 3 || i == 4;
            t.grow = if i == 4 { -0.5 } else { 0.0 };
            t.upright = i == 5;
        }
        o.pop = Pop::Full;
        k.layer_mut(L_TEXT).objects.push(o);
        p.panels.push(k);
    }
    export::png("out/line-tools.png".as_ref(), &p, &store, 200.0, false).unwrap();
    export::pdf("out/line-tools.pdf".as_ref(), "Lines", &[&p], &store, false).unwrap();
}
