//! Sheets with all borders, balloons, shapes and "Fun" layouts: out/choice_*.png.
use kadrino::{export, geom, layouts, model::*, render::Store};
fn main() {
    let store = Store::default();
    let save = |name: &str, p: &Page, dpi: f32| {
        export::png(
            format!("out/choice_{name}.png").as_ref(),
            p,
            &store,
            dpi,
            false,
        )
        .unwrap()
    };
    let sheet = |h: f32| {
        let mut p = Page::print("", 210.0, h);
        p.panels.clear();
        p
    };
    let label = |t: &str| Object::new("", [0.0; 2], [36.0, 6.0], Kind::Text(TextObj::plain(t)));
    let mut p = sheet(250.0);
    for (i, f) in FRAMES.iter().enumerate() {
        let (x, y) = (8.0 + (i % 5) as f32 * 40.0, 8.0 + (i / 5) as f32 * 40.0);
        let mut k = Panel::new(Rect::new(x, y, x + 33.0, y + 30.0).poly());
        (k.border, k.border_w, k.radius, k.border_color, k.fill) =
            (f.border, f.w, f.radius, f.color, Some([222, 240, 252]));
        let mut o = label(f.name);
        o.pos = [x + 17.0, y + 15.0];
        k.layer_mut(L_TEXT).objects.push(o);
        p.panels.push(k);
    }
    save("borders", &p, 160.0);
    let mut p = sheet(222.0);
    let all = BubbleShape::ALL
        .iter()
        .map(|s| BubbleObj::new(s.0, s.1))
        .chain((0..BUBBLE_LOOKS.len()).map(|i| BubbleObj::look(i, BUBBLE_LOOKS[i].0)));
    for (i, mut b) in all.enumerate() {
        if b.shape.has_tail() {
            b.tails.push(Tail {
                tip: [12.0, 17.0],
                width: 5.0,
                bend: 0.2,
                ..Tail::default()
            });
        }
        b.text.text = format!("{}: come here!", b.text.text);
        let size = kadrino::bubble::auto_size(&b);
        p.objects.push(Object::new(
            "",
            [24.0 + (i % 5) as f32 * 41.0, 15.0 + (i / 5) as f32 * 31.0],
            size,
            Kind::Bubble(b),
        ));
    }
    save("balloons", &p, 160.0);
    let mut p = sheet(150.0);
    for (i, s) in geom::SHAPES.iter().enumerate() {
        let (x, y) = (8.0 + (i % 5) as f32 * 40.0, 6.0 + (i / 5) as f32 * 36.0);
        p.panels.push(Panel::new(geom::shape(
            s,
            Rect::new(x, y, x + 34.0, y + 30.0),
        )));
    }
    save("shapes", &p, 100.0);
    for (i, t) in layouts::TEMPLATES
        .iter()
        .filter(|t| t.moods.contains(&"Fun"))
        .enumerate()
    {
        let mut p = Page::print("", 210.0, 297.0);
        p.panels = t.panels(&p);
        p.panels.iter_mut().enumerate().for_each(|(i, k)| {
            k.fill = Some(
                [
                    [255, 224, 200],
                    [214, 236, 255],
                    [224, 246, 210],
                    [250, 220, 240],
                    [255, 244, 180],
                ][i % 5],
            )
        });
        save(&format!("layout{i:02}"), &p, 30.0);
    }
    let mut p = sheet(170.0);
    for (i, (name, t)) in effects().into_iter().enumerate() {
        let (x, y) = (5.0 + (i % 5) as f32 * 41.0, 5.0 + (i / 5) as f32 * 55.0);
        let mut k = Panel::new(Rect::new(x, y, x + 38.0, y + 50.0).poly());
        k.layer_mut(L_BG)
            .objects
            .push(Object::new(name, [0.0; 2], [1.0; 2], Kind::Tone(t)));
        p.panels.push(k);
    }
    save("effects", &p, 160.0);
    let from = layouts::TEMPLATES
        .iter()
        .position(|t| t.name == "Rows 1-2")
        .unwrap();
    let mut p = sheet(330.0);
    let one = Page {
        margin: 2.0,
        gutter_x: 1.0,
        gutter_y: 1.4,
        ..Page::print("", 30.0, 42.0)
    };
    for (i, t) in layouts::TEMPLATES[from..].iter().enumerate() {
        let (x, y) = (6.0 + (i % 6) as f32 * 34.0, 4.0 + (i / 6) as f32 * 64.0);
        for mut k in t.panels(&one) {
            k.poly.iter_mut().for_each(|q| *q = [q[0] + x, q[1] + y]);
            (k.border_w, k.fill) = (0.35, Some([253, 226, 218]));
            p.panels.push(k);
        }
        let mut b = BubbleObj::new(BubbleShape::Caption, t.name);
        (b.text.size_pt, b.stroke_w, b.fill, b.auto_size, b.text.caps) =
            (7.0, 0.0, WHITE, false, false);
        p.objects.push(Object::new(
            "",
            [x + 15.0, y + 48.0],
            [33.0, 10.0],
            Kind::Bubble(b),
        ));
    }
    save("classic", &p, 160.0);
    let mut p = Page::print("", 210.0, 150.0);
    for (i, b) in [
        Border::Film,
        Border::Pixels,
        Border::Stars,
        Border::Neon,
        Border::Wave,
        Border::Rope,
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = (10.0 + (i % 3) as f32 * 63.0, 10.0 + (i / 3) as f32 * 65.0);
        let mut k = Panel::new(Rect::new(x, y, x + 60.0, y + 60.0).poly());
        (k.border, k.border_w, k.border_color, k.fill) =
            (b, 0.9, [40, 105, 215], Some([253, 226, 218]));
        p.panels.push(k);
    }
    save("neighbours", &p, 100.0);
}
