//! How long the program takes:
//! `KADRINO_DATA=<empty folder> cargo test --release --lib speed -- --ignored --nocapture`.
//! Every line is one action of a person; times are in milliseconds.

use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, vec2};
use std::time::Instant;

struct Bench {
    ctx: Context,
    app: App,
    frame: eframe::Frame,
    time: f64,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

impl Bench {
    fn new() -> Self {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        app.start = false;
        let p = crate::demo::project(&app.store);
        app.reset(p, None);
        app.page_mut()
            .panels
            .iter_mut()
            .for_each(|k| k.layers.iter_mut().for_each(|l| l.objects.clear()));
        let mut b = Bench {
            ctx,
            app,
            frame: eframe::Frame::_new_kittest(),
            time: 0.0,
        };
        (0..8).for_each(|_| {
            b.step(vec![]);
        });
        b
    }

    fn step(&mut self, events: Vec<Event>) -> f64 {
        self.time += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 860.0))),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let t = Instant::now();
        let (app, frame) = (&mut self.app, &mut self.frame);
        let mut out = self.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, frame));
        out.textures_delta.clear();
        ms(t)
    }

    fn press(&mut self, pos: Pos2, pressed: bool) -> f64 {
        self.step(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }])
    }

    /// Where a point of the page is in the window.
    fn at(&self, p: P) -> Pos2 {
        let v = &self.app.view;
        v.rect.center() + vec2((p[0] - v.center[0]) * v.zoom, (p[1] - v.center[1]) * v.zoom)
    }

    /// Hovering, a drag of 20 steps from `a` to `b` and the end of it.
    fn drag(&mut self, name: &str, a: P, b: P) {
        let mid = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2], v[v.len() - 1])
        };
        let way = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let still = mid((0..10).map(|_| self.step(vec![])).collect());
        let hover = mid((0..10)
            .map(|i| self.step(vec![Event::PointerMoved(self.at(way(i as f32 * 0.02)))]))
            .collect());
        self.step(vec![Event::PointerMoved(self.at(a))]);
        let down = self.press(self.at(a), true);
        let pull = mid((1..=20)
            .map(|i| self.step(vec![Event::PointerMoved(self.at(way(i as f32 / 20.0)))]))
            .collect());
        let up = self.press(self.at(b), false);
        let p = self.app.shown_page();
        if std::env::var("PARTS").is_ok() {
            let (t, sizes) = (Instant::now(), self.app.store.sizes());
            let v = crate::scene::View {
                rect: p.trim(),
                scale: self.app.view.zoom,
                export: false,
                sizes: &sizes,
            };
            let svg = crate::scene::page_svg(&p, &v);
            let (a, t) = (ms(t), Instant::now());
            let xml = resvg::usvg::roxmltree::Document::parse_with_options(
                &svg,
                resvg::usvg::roxmltree::ParsingOptions {
                    allow_dtd: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .descendants()
            .count();
            let (x, t) = (ms(t), Instant::now());
            let tree = self.app.store.tree(&svg, false).unwrap();
            let (b, t) = (ms(t), Instant::now());
            let mut pm = resvg::tiny_skia::Pixmap::new(1400, 1400).unwrap();
            resvg::render(&tree, Default::default(), &mut pm.as_mut());
            println!(
                "   one core: svg {a:.0} ({} kB, {xml} nodes) xml {x:.0} parse {b:.0} render {:.0}",
                svg.len() / 1000,
                ms(t)
            );
        }
        let s = self.app.view.zoom;
        let t = Instant::now();
        self.app.store.render(&p, p.trim(), s, false).unwrap();
        let draw = ms(t);
        // The picture after one small move, as the preview thread makes it.
        let mut q = p.clone();
        let moved = match self.app.object {
            Some(id) => q.object_mut(id).map(|o| o.pos[0] += 0.5).is_some(),
            None => false,
        };
        let (mut last, mut next) = (None, 0.0);
        if moved {
            let order = |page| crate::render::Request {
                page,
                rect: p.trim(),
                scale: s,
                serial: 0,
            };
            self.app.store.follow(&order(p.clone()), &mut last).unwrap();
            let t = Instant::now();
            self.app.store.follow(&order(q), &mut last).unwrap();
            next = ms(t);
        }
        println!(
            "{name:<28} still {:6.1} hover {:6.1} press {down:6.1} drag {:6.1} (most {:6.1}) release {up:6.1} draw {draw:6.1} moved {next:6.1}  objects {}",
            still.0,
            hover.0,
            pull.0,
            pull.1,
            p.all_objects().count()
        );
    }
}

fn many(b: &mut Bench, n: usize, make: impl Fn(usize) -> Kind) {
    let panel = b.app.page().panels[0].id;
    let r = b.app.page().panels[0].bbox();
    for i in 0..n {
        let c = [(i * 37 % 100) as f32 / 100.0, (i * 61 % 97) as f32 / 97.0];
        let at = [r.x0 + c[0] * r.w(), r.y0 + c[1] * r.h()];
        let o = Object::new("x", at, [12.0, 20.0], make(i));
        b.app.page_mut().insert(Some(panel), L_COLOR, o);
    }
    (0..6).for_each(|_| {
        b.step(vec![]);
    });
}

fn middle(b: &Bench) -> (P, P) {
    let r = b.app.page().panels[0].bbox();
    (r.center(), [r.x0 + r.w() * 0.2, r.y0 + r.h() * 0.2])
}

#[test]
#[ignore = "measures, needs KADRINO_DATA"]
fn speed() {
    std::env::var("KADRINO_DATA").expect("set KADRINO_DATA to an empty test folder");
    let only = std::env::var("SPEED").unwrap_or_default();
    let want = |n: &str| only.is_empty() || only.split(',').any(|o| n.contains(o));
    for n in [0, 150, 600] {
        if want("people") {
            let mut b = Bench::new();
            many(&mut b, n, |i| {
                Kind::Character(crate::assets::CharSpec {
                    top: [i as u8, 90, 200],
                    ..Default::default()
                })
            });
            let (x, y) = middle(&b);
            b.drag(&format!("people {n}"), x, y);
        }
    }
    if want("balloons") {
        let mut b = Bench::new();
        many(&mut b, 150, |i| {
            Kind::Bubble(crate::model::BubbleObj::new(
                crate::model::BubbleShape::Oval,
                &format!("Hello {i}"),
            ))
        });
        let (x, y) = middle(&b);
        b.drag("balloons 150", x, y);
    }
    if want("stamps") {
        let mut b = Bench::new();
        (b.app.tab, b.app.tool, b.app.stamp_picture) = (Tab::Panels, PanelTool::Stamp, false);
        b.app.choose_stamp(super::stamps::List::Drawn(""), "Banana");
        b.app.stamp_way.size = 4.0;
        (0..6).for_each(|_| {
            b.step(vec![]);
        });
        let r = b.app.page().panels[0].bbox();
        b.drag(
            "stamps along an edge",
            [r.x0 + 6.0, r.y1],
            [r.x1 - 6.0, r.y1],
        );
        // All the way around: as many as one stroke can lay.
        let (mut b, size) = (Bench::new(), 4.0);
        (b.app.tab, b.app.tool, b.app.stamp_picture) = (Tab::Panels, PanelTool::Stamp, false);
        b.app.choose_stamp(super::stamps::List::Drawn(""), "Banana");
        b.app.stamp_way.size = size;
        let k = b.app.page().panels[0].clone();
        let n = (crate::stamp::around(&k.poly) / size) as usize;
        let row = super::stamps::Row {
            id: k.id,
            edge: k.poly.clone(),
            at: 0.0,
            base: b.app.page().panels.clone(),
            spots: (0..n)
                .map(|i| crate::stamp::spot(&k.poly, i as f32 * size, size * 0.2))
                .map(|s| (s, b.app.stamp_way))
                .collect(),
            follow: true,
        };
        let marks = b.app.marks(&row.spots);
        let t = Instant::now();
        crate::stamp::press(&k.poly, &marks, b.app.stamp_way.inward);
        let press = ms(t);
        let t = Instant::now();
        b.app.lay_row(&row, false);
        let frame = ms(t);
        let t = Instant::now();
        b.app.lay_row(&row, true);
        println!(
            "{n} stamps all around: press {press:.1} frame {frame:.1} release {:.1}",
            ms(t)
        );
    }
    for (what, size) in [
        (crate::things::What::Crowd, 30.0),
        (crate::things::What::Crowd, 6.0),
        (crate::things::What::Leafy, 8.0),
    ] {
        for look in [crate::things::Look::Colour, crate::things::Look::Dots] {
            if !want("crowd") {
                continue;
            }
            let mut b = Bench::new();
            b.app.open_tab(Tab::Draw);
            b.app.brush.things = true;
            let i = b
                .app
                .brush
                .rows
                .iter()
                .position(|r| r.0.what == what)
                .unwrap();
            b.app.brush.thing = i;
            let row = &mut b.app.brush.rows[i];
            row.1 = size;
            (row.0.area, row.0.look) = (true, look);
            let k = b.app.page().panels[0].bbox();
            let v: Vec<P> = (0..60)
                .map(|i| i as f32 / 59.0 * std::f32::consts::TAU)
                .map(|t| {
                    [
                        k.center()[0] + t.cos() * k.w() * 0.45,
                        k.center()[1] + t.sin() * k.h() * 0.45,
                    ]
                })
                .collect();
            b.app.commit_stroke(&v, false);
            b.app.open_tab(Tab::Bubbles);
            (0..6).for_each(|_| {
                b.step(vec![]);
            });
            let (x, y) = middle(&b);
            b.drag(&format!("crowd {what:?} {size} {look:?}"), x, y);
        }
    }
    if want("photos") {
        let mut b = Bench::new();
        let n = b.app.page().panels.len();
        for i in 0..n {
            let px = image::RgbImage::from_fn(3000, 2000, |x, y| {
                let v = (x as f32 * 0.01 + i as f32).sin() * (y as f32 * 0.013).cos();
                image::Rgb([
                    (128.0 + v * 100.0) as u8,
                    (x * 7 % 251) as u8,
                    (y * 5 % 241) as u8,
                ])
            });
            let mut data = std::io::Cursor::new(vec![]);
            px.write_to(&mut data, image::ImageFormat::Jpeg).unwrap();
            let a = b
                .app
                .store
                .import(&format!("photo{i}.jpg"), data.into_inner(), "", "", "")
                .unwrap();
            let k = b.app.page().panels[i].id;
            let at = b.app.page().panels[i].bbox().center();
            b.app.panels = vec![k];
            b.app.add_asset(&a, true, None, Some(at));
        }
        b.app.select_object(None);
        many(&mut b, 5, |_| Kind::Character(Default::default()));
        let (x, y) = middle(&b);
        b.drag("photos in every panel", x, y);
    }
    if want("start") {
        let t = Instant::now();
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let new = ms(t);
        let mut frame = eframe::Frame::_new_kittest();
        let first: Vec<String> = (0..12)
            .map(|i| {
                let t = Instant::now();
                let raw = RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 860.0))),
                    time: Some(i as f64 / 60.0),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut app, ui, &mut frame));
                out.textures_delta.clear();
                format!("{:.0}", ms(t))
            })
            .collect();
        println!("start {new:.0} frames {}", first.join(" "));
        let mut b = Bench::new();
        for (tab, _) in Tab::ALL {
            b.app.open_tab(tab);
            let v: Vec<f64> = (0..40).map(|_| b.step(vec![])).collect();
            let most = v.iter().copied().fold(0.0, f64::max);
            println!(
                "tab {} all {:.0} most {most:.0}",
                tab as u8,
                v.iter().sum::<f64>()
            );
        }
    }
    if want("export") {
        let mut b = Bench::new();
        let p = crate::demo::project(&b.app.store).pages[0].clone();
        many(&mut b, 150, |_| Kind::Character(Default::default()));
        let q = b.app.page().clone();
        for (name, p) in [("demo", p), ("150 people", q)] {
            for dpi in [300.0f32, 600.0] {
                let store = &b.app.store;
                let t = Instant::now();
                let pm = store.render(&p, p.trim(), dpi / 25.4, true).unwrap();
                let draw = ms(t);
                let file = std::env::temp_dir().join("kadrino-speed.png");
                let t = Instant::now();
                crate::export::png(&file, &p, store, dpi, false).unwrap();
                println!(
                    "export {name} {dpi} dpi {}x{}: draw {draw:.0} with the file {:.0}, {} kB",
                    pm.width(),
                    pm.height(),
                    ms(t),
                    std::fs::metadata(&file).unwrap().len() / 1000
                );
                if std::env::var("OLD").is_ok() {
                    let d = image::open(&file).unwrap().to_rgb8();
                    let mut v = vec![];
                    let mut e = png::Encoder::new(&mut v, d.width(), d.height());
                    e.set_color(png::ColorType::Rgb);
                    e.write_header()
                        .unwrap()
                        .write_image_data(d.as_raw())
                        .unwrap();
                    println!("  old {} kB", v.len() / 1000);
                }
                let _ = std::fs::remove_file(&file);
            }
            let t = Instant::now();
            crate::export::pdf_bytes("x", &[&p], &b.app.store, true).unwrap();
            println!("export {name} pdf {:.0}", ms(t));
        }
    }
    if want("book") {
        let mut b = Bench::new();
        many(&mut b, 40, |_| Kind::Character(Default::default()));
        let one = b.app.project.pages[0].clone();
        for _ in 0..60 {
            b.app.project.pages.push(Page {
                id: crate::model::new_id(),
                ..one.clone()
            });
        }
        (0..20).for_each(|_| {
            b.step(vec![]);
        });
        let (x, y) = middle(&b);
        b.drag("book of 61 pages", x, y);
        let dir = std::env::temp_dir().join("kadrino-speed.comic");
        let t = Instant::now();
        crate::storage::save(&dir, &b.app.project, &b.app.store).unwrap();
        let (save, t) = (ms(t), Instant::now());
        crate::storage::load(&dir, &Store::default()).unwrap();
        println!("book save {save:.1} load {:.1}", ms(t));
        std::fs::remove_file(dir).ok();
    }
}
