//! Chaos monkey: random clicks, shortcuts, files and interruptions without a window or network.
//! To run: KADRINO_DATA=<empty folder> MONKEY_SEED=<seed> cargo test --lib monkey -- --ignored
use super::*;
use egui::{Event, Key, Modifiers, PointerButton, RawInput, pos2, vec2};
use std::cell::RefCell;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    pub fn n(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn f(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() % 100_000) as f32 / 100_000.0
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.n(v.len())]
    }
}

thread_local! {
    static FILES: RefCell<Option<(Rng, Vec<PathBuf>)>> = const { RefCell::new(None) };
}

/// The answer to a file window: a random file from the sandbox or "Cancel".
pub fn answer() -> Option<PathBuf> {
    FILES.with_borrow_mut(|f| {
        let (r, v) = f.as_mut()?;
        (r.n(4) > 0).then(|| r.pick(v).clone())
    })
}

const TEXTS: [&str; 13] = [
    "Hey!",
    "żółć ŹDŹBŁO",
    "👩‍👩‍👧‍👦🏳️‍🌈",
    "مرحبا بالعالم",
    "漢字かな",
    "a\u{0301}\u{0302}\u{0303}\u{200b}\u{202e}",
    "\n\n\n",
    "   ",
    "<svg onload=\"x\">&amp;\"'",
    "-999999999",
    "1e38",
    "a {Bangers 300%: *b*} {Kalam: c",
    "Veryveryveryveryveryveryveryveryveryveryveryveryveryveryverylongword",
];
const KEYS: [Key; 29] = [
    Key::Delete,
    Key::Backspace,
    Key::Escape,
    Key::Enter,
    Key::Tab,
    Key::Space,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::PageUp,
    Key::PageDown,
    Key::Home,
    Key::End,
    Key::Z,
    Key::Y,
    Key::C,
    Key::V,
    Key::X,
    Key::D,
    Key::A,
    Key::S,
    Key::N,
    Key::O,
    Key::F,
    Key::E,
    Key::K,
    Key::P,
    Key::W,
];

fn sandbox(dir: &std::path::Path) -> Vec<PathBuf> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("folder")).unwrap();
    let put = |n: &str, d: &[u8]| {
        let p = dir.join(n);
        std::fs::write(&p, d).unwrap();
        p
    };
    let mut png = vec![];
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(90, 60, |x, y| {
        image::Rgba([x as u8 * 2, y as u8 * 4, 90, if x > 60 { 0 } else { 255 }])
    }))
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .unwrap();
    let demo = dir.join("demo.comic");
    let store = Store::default();
    storage::save(&demo, &crate::demo::project(&store), &store).unwrap();
    let good = std::fs::read(&demo).unwrap();
    vec![
        put("ok.png", &png),
        put("cut.png", &png[..png.len() / 2]),
        put("empty.png", b""),
        put("fake.jpg", b"this is not a picture"),
        put("ok.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="red"/></svg>"#),
        put("zero.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0"/>"#),
        put("long.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100000 1"><rect width="100000" height="1"/></svg>"#),
        put("bad.ttf", b"\0\x01\0\0broken"),
        put("ok.ttf", crate::text::BUNDLED[4].1),
        put("empty.comic", b""),
        put("cut.comic", &good[..good.len() * 2 / 3]),
        demo,
        dir.join("new żółw.comic"),
        dir.join("new.pdf"),
        dir.join("folder"),
        dir.join("no/such/file.comic"),
    ]
}

thread_local! {
    static WIDE: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}

/// Called by the side panels: the content should not be wider than its place.
pub fn measured(place: &str, tab: u8, content: f32, room: f32) {
    if content > room + 1.0 {
        WIDE.with_borrow_mut(|w| {
            w.push(format!(
                "{place}, tab {tab}: {content:.0} in {room:.0}, {:?}",
                crate::i18n::now()
            ))
        });
    }
}

/// Every tab and every kind of selection fits in its panel, in both languages.
#[test]
#[ignore = "needs KADRINO_DATA"]
fn monkey_fits() {
    data();
    let mut bad = vec![];
    for (lang, ..) in crate::i18n::Lang::ALL {
        for tab in Tab::ALL {
            let ctx = Context::default();
            let mut app = App::new(&ctx, None);
            crate::i18n::set(lang);
            app.start = false;
            let mut p = crate::demo::project(&app.store);
            // Animals, a figure with a part out of the frame and balloons of one speaker have panels of their own.
            let layer = p.pages[0].panels[1].layer_mut(L_COLOR);
            for (name, human) in [("animal", false), ("animal in clothes", true)] {
                let pet = crate::pets::Pet {
                    human,
                    extra: crate::pets::Extra::Bell,
                    ..crate::pets::cast()[0].1.clone()
                };
                let mut o = Object::new(
                    name,
                    [60.0, 60.0],
                    [30.0, 30.0],
                    Kind::Character(crate::assets::CharSpec {
                        pet: Some(pet),
                        ..Default::default()
                    }),
                );
                o.pop = Pop::Part;
                layer.objects.push(o);
            }
            layer.objects[0].sketch = Some(Sketch::default());
            let who = layer.objects.last().map_or(0, |o| o.id);
            for _ in 0..2 {
                let mut b = BubbleObj {
                    link: 7,
                    ..BubbleObj::new(BubbleShape::Oval, "Joined")
                };
                b.tails.push(Tail {
                    to: who,
                    tip: [0.0, 20.0],
                    width: 4.0,
                    kind: TailKind::Star,
                    ..Tail::default()
                });
                (b.aura, b.neck_bend) = (Aura::Glow, 0.5);
                layer.objects.push(Object::new(
                    "joined",
                    [60.0, 30.0],
                    [30.0, 15.0],
                    Kind::Bubble(b),
                ));
            }
            for (shape, kind) in [
                (BubbleShape::Oval, TailKind::Cut),
                (BubbleShape::Shout, TailKind::Bolt),
            ] {
                let mut b = BubbleObj {
                    press: Some([1.0, 0.0]),
                    fade: Some([255, 200, 90]),
                    aura: Aura::Shadow,
                    ..BubbleObj::new(shape, "Pressed")
                };
                b.tails.push(Tail {
                    tip: [-20.0, 20.0],
                    width: 4.0,
                    kind,
                    ..Tail::default()
                });
                layer.objects.push(Object::new(
                    "pressed",
                    [90.0, 40.0],
                    [30.0, 15.0],
                    Kind::Bubble(b),
                ));
            }
            for (i, (fill, _)) in Fill::ALL.into_iter().enumerate() {
                let deco = Deco {
                    fill,
                    depth: Depth::ALL[i].0,
                    warp: Warp::ALL[i + 1].0,
                    wild: 0.5,
                    rough: 0.5,
                    ..Deco::default()
                };
                layer.objects.push(Object::new(
                    "ornament",
                    [60.0, 20.0],
                    [40.0, 15.0],
                    Kind::Text(TextObj {
                        deco,
                        stretch: i % 2 == 0,
                        burst: i == 0,
                        ..TextObj::plain("Ornament")
                    }),
                ));
            }
            for kind in 0..2 {
                let picture = layer
                    .objects
                    .iter()
                    .find(|o| matches!(o.kind, Kind::Image(_)))
                    .cloned();
                let mut o = picture.filter(|_| kind == 1).unwrap_or_else(|| {
                    Object::new(
                        "line",
                        [60.0, 40.0],
                        [40.0, 10.0],
                        Kind::Text(TextObj::plain("Along a line")),
                    )
                });
                (o.id, o.locked) = (crate::model::new_id(), false);
                o.lay_along(&crate::track::ready(kind + 2, [60.0, 60.0], 40.0));
                layer.objects.push(o);
            }
            p.pages[0].panels[0].sketch = Some(Sketch::default());
            app.reset(p, None);
            app.tab = tab.0;
            let mut run = Run {
                frame: eframe::Frame::_new_kittest(),
                app,
                time: 0.0,
                size: vec2(1360.0, 860.0),
                log: Default::default(),
                ctx,
            };
            let ids: Vec<_> = run.app.page().all_objects().map(|o| o.id).collect();
            let panels: Vec<_> = run.app.page().panels.iter().map(|k| k.id).collect();
            for n in 0..ids.len() + 4 {
                run.app.object = ids.get(n).copied();
                run.app.panels = match n.checked_sub(ids.len()) {
                    Some(1) => panels[..1].to_vec(),
                    Some(2) => panels[..2].to_vec(),
                    _ => vec![],
                };
                if n == ids.len() + 3 {
                    run.app.pick_many(ids[..3].to_vec());
                }
                run.app.page_open = n == ids.len();
                WIDE.take();
                // The panels slide in first.
                (0..if n == 0 { 30 } else { 4 }).for_each(|i| {
                    if i == 26 {
                        WIDE.take();
                    }
                    run.frame(vec![], Modifiers::NONE, |_| {});
                });
                let what = run
                    .app
                    .object
                    .and_then(|i| run.app.page().object(i))
                    .map_or(format!("no object {n}"), |o| o.name.clone());
                bad.extend(
                    WIDE.take()
                        .into_iter()
                        .next_back()
                        .map(|w| format!("{what}: {w}")),
                );
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "too wide:\n{}", bad.join("\n"));
}

/// Chance alone seldom gets to the tools for drawing, patterns, points of a line and figures.
fn try_drawing(a: &mut App, r: &mut Rng) {
    if a.export.open || a.start || a.drag.is_some() {
        return;
    }
    match r.n(6) {
        0 => {
            a.open_tab(Tab::Draw);
            a.brush.tool = *r.pick(&[Tool::Pen, Tool::Pen, Tool::Form, Tool::Bucket, Tool::Eraser]);
            a.brush.nib = r.pick(&Nib::ALL).0;
            a.brush.things = *r.pick(&[true, false]);
            if r.n(3) == 0 && a.brush.rows.len() < crate::things::What::ALL.len() + 3 {
                // A brush of one's own things, when there is something to make it of.
                let own = crate::own::cast(&a.project);
                if !own.is_empty() {
                    a.brush.rows.push((crate::things::Row::of_own(own), 30.0));
                }
            }
            a.brush.thing = r.n(a.brush.rows.len());
            let row = &mut a.brush.rows[a.brush.thing].0;
            row.look = r.pick(crate::things::Look::ALL).0;
            row.react = r.pick(crate::things::React::ALL).0;
            (row.area, row.shy) = (*r.pick(&[true, false]), *r.pick(&[true, false]));
            a.brush.far = *r.pick(&[true, false]);
            a.brush.rub = *r.pick(&[Rub::Part, Rub::Crossing, Rub::Whole]);
            a.brush.form = *r.pick(&[Form::Line, Form::Box, Form::Oval, Form::Triangle]);
            a.brush.mirror = r.pick(&Mirror::ALL).0;
            a.brush.turn = r.f(-180.0, 180.0);
            a.brush.layer = (*r.pick(&[L_INK, L_COLOR, L_SKETCH])).into();
            a.perspective = r.n(3) == 0;
        }
        1 if a.project.patterns.len() < 3 => a.new_pattern(),
        2 => {
            let all: Vec<u64> = a.project.patterns.iter().map(|p| p.page.id).collect();
            if !all.is_empty() {
                let id = *r.pick(&all);
                if r.n(2) == 0 {
                    a.use_pattern(id)
                } else {
                    a.edit_pattern(id)
                }
            }
        }
        3 => {
            let all: Vec<u64> = a
                .page()
                .all_objects()
                .filter(|o| o.is_line())
                .map(|o| o.id)
                .collect();
            if !all.is_empty() {
                let id = *r.pick(&all);
                a.toggle_nodes(id);
            }
        }
        4 => {
            // Characters go into space and back, and their arms and legs are pulled.
            let all: Vec<u64> = (a.page().all_objects())
                .filter(|o| o.has_joints())
                .map(|o| o.id)
                .collect();
            if !all.is_empty() {
                let id = *r.pick(&all);
                if r.n(2) == 0 {
                    a.change_space(id);
                }
                a.toggle_posing(id);
            }
        }
        _ => {
            let f = r.pick(&crate::solid::Figure::ALL).0;
            a.accept_drop(
                Drop::Solid(Box::new(crate::solid::Solid {
                    pose: r.n(12),
                    ..crate::solid::Solid::new(f)
                })),
                None,
            );
        }
    }
}

/// Laws that no click may break.
fn check(a: &App) {
    assert!(!a.project.pages.is_empty(), "project without pages");
    assert!(
        a.page < a.project.pages.len(),
        "page number {} of {}",
        a.page,
        a.project.pages.len()
    );
    assert!(
        a.view.zoom.is_finite() && a.view.zoom > 0.0 && a.view.center.iter().all(|v| v.is_finite()),
        "view {:?} {}",
        a.view.center,
        a.view.zoom
    );
    let ok = |v: f32| v.is_finite() && v.abs() < 1e6;
    let mut ids = std::collections::HashSet::new();
    for (i, p) in a
        .project
        .pages
        .iter()
        .chain(a.project.patterns.iter().map(|p| &p.page))
        .enumerate()
    {
        assert!(ids.insert(p.id), "repeated id of page {i}");
        assert!(
            ok(p.w) && ok(p.h) && p.w >= 1.0 && p.h >= 1.0,
            "page {i}: {} × {}",
            p.w,
            p.h
        );
        for k in &p.panels {
            assert!(ids.insert(k.id), "repeated panel id on page {i}");
            assert!(
                k.poly.len() >= 3 && k.poly.iter().flatten().all(|v| ok(*v)),
                "panel on page {i}: {:?}",
                k.poly
            );
            assert!(
                k.arcs.iter().all(|a| *a < k.poly.len()),
                "panel arcs on page {i}: {:?} of {}",
                k.arcs,
                k.poly.len()
            );
        }
        for o in p.all_objects() {
            assert!(
                ids.insert(o.id),
                "repeated id of object {} on page {i}",
                o.name
            );
            assert!(
                o.pos.iter().chain(&o.size).all(|v| ok(*v)) && o.size.iter().all(|v| *v > 0.0),
                "object {} on page {i}: {:?} {:?}",
                o.name,
                o.pos,
                o.size
            );
        }
    }
}

/// Heavier checks: drawing, saving and reading back, undoing and redoing everything.
fn deep(a: &mut App, dir: &std::path::Path) {
    let p = a.shown_page();
    a.store
        .render(&p, p.trim(), (60.0 / p.w).min(400.0 / p.h).max(0.01), true)
        .expect("drawing the page");
    let f = dir.join("check.comic");
    storage::save(&f, &a.project, &a.store).expect("save");
    let back = storage::load(&f, &Store::default()).expect("reading our own file");
    if back != a.project {
        let text = |p: &Project| serde_json::to_string_pretty(p).unwrap();
        let (x, y) = (text(&a.project), text(&back));
        let i = x
            .lines()
            .zip(y.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        let part = |s: &str| {
            s.lines()
                .skip(i.saturating_sub(12))
                .take(20)
                .collect::<Vec<_>>()
                .join("\n")
        };
        panic!(
            "saving and loading changed the project\n{}\n→\n{}",
            part(&x),
            part(&y)
        );
    }
    // The picture of an open pattern waits for the end of the work on it.
    a.leave_pattern();
    if a.project == a.committed {
        let now = a.project.clone();
        let n = a.undo.len();
        for _ in 0..n {
            a.step_history(true);
            check(a);
        }
        for _ in 0..n {
            a.step_history(false);
        }
        assert!(
            a.project == now,
            "undoing and redoing {n} changes gave another project"
        );
    }
}

struct Run {
    ctx: Context,
    app: App,
    frame: eframe::Frame,
    time: f64,
    size: egui::Vec2,
    log: std::collections::VecDeque<String>,
}

impl Run {
    fn frame(
        &mut self,
        mut events: Vec<Event>,
        modifiers: Modifiers,
        more: impl FnOnce(&mut RawInput),
    ) {
        self.time += 1.0 / 60.0;
        events.insert(0, Event::ModifiersChanged(modifiers));
        let mut raw = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), self.size)),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        more(&mut raw);
        let (app, frame) = (&mut self.app, &mut self.frame);
        let mut out = self.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, frame));
        out.textures_delta.clear();
    }
    fn button(&mut self, p: egui::Pos2, button: PointerButton, pressed: bool, m: Modifiers) {
        self.frame(
            vec![Event::PointerButton {
                pos: p,
                button,
                pressed,
                modifiers: m,
            }],
            m,
            |_| {},
        );
    }
}

/// A place where there usually is something: a card, a field on the right, the canvas or a menu.
fn spot(r: &mut Rng, s: egui::Vec2) -> egui::Pos2 {
    match r.n(12) {
        // Seven tabs from the top and two at the bottom.
        0 => pos2(
            39.0,
            match r.n(9) {
                7 => s.y - 133.0,
                8 => s.y - 75.0,
                n => 80.0 + 58.0 * n as f32,
            },
        ),
        1 => pos2(r.f(10.0, 380.0), 21.0),
        2 => pos2(r.f(10.0, s.x), s.y - 18.0),
        3 | 4 => pos2(r.f(80.0, 375.0), r.f(40.0, s.y)),
        5..=7 => pos2(r.f(s.x - 340.0, s.x), r.f(40.0, s.y)),
        8 | 9 => pos2(r.f(380.0, s.x - 345.0), r.f(40.0, s.y - 40.0)),
        _ => pos2(r.f(-5.0, s.x + 5.0), r.f(-5.0, s.y + 5.0)),
    }
}

fn act(run: &mut Run, r: &mut Rng, files: &[PathBuf]) {
    let m = match r.n(10) {
        0 => Modifiers::SHIFT,
        1 => Modifiers::ALT,
        2 => Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        },
        _ => Modifiers::NONE,
    };
    let p = spot(r, run.size);
    let what = r.n(100);
    run.log.push_back(format!(
        "{what} {p:?} {m:?} page {} tab {}",
        run.app.page, run.app.tab as u8
    ));
    if run.log.len() > 25 {
        run.log.pop_front();
    }
    match what {
        0..=44 => {
            run.frame(vec![Event::PointerMoved(p)], m, |_| {});
            let b = if r.n(8) == 0 {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            };
            for _ in 0..1 + (r.n(6) == 0) as usize {
                run.button(p, b, true, m);
                run.button(p, b, false, m);
            }
        }
        45..=64 => {
            run.frame(vec![Event::PointerMoved(p)], m, |_| {});
            run.button(p, PointerButton::Primary, true, m);
            for _ in 0..2 + r.n(5) {
                let q = spot(r, run.size);
                run.frame(vec![Event::PointerMoved(q)], m, |_| {});
            }
            match r.n(8) {
                // A key in the middle of a drag and a lost mouse.
                0 => {
                    let key = *r.pick(&KEYS);
                    run.frame(
                        vec![Event::Key {
                            key,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: m,
                        }],
                        m,
                        |_| {},
                    );
                }
                1 => run.frame(vec![Event::PointerGone], m, |_| {}),
                _ => {}
            }
            let q = spot(r, run.size);
            run.button(q, PointerButton::Primary, false, m);
        }
        65..=79 => {
            let m = if r.n(2) == 0 {
                Modifiers {
                    ctrl: true,
                    command: true,
                    shift: r.n(4) == 0,
                    ..Modifiers::NONE
                }
            } else {
                m
            };
            let key = *r.pick(&KEYS);
            let mut ev = vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: m,
            }];
            match (key, m.command) {
                (Key::C, true) => ev.push(Event::Copy),
                (Key::X, true) => ev.push(Event::Cut),
                (Key::V, true) if r.n(3) == 0 => ev.push(Event::PasteImage(Arc::new(
                    egui::ColorImage::filled([1 + r.n(40), 1 + r.n(40)], egui::Color32::RED),
                ))),
                (Key::V, true) => ev.push(Event::Paste(r.pick(&TEXTS).to_string())),
                _ => {}
            }
            run.frame(ev, m, |_| {});
            run.frame(
                vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: m,
                }],
                m,
                |_| {},
            );
        }
        80..=87 => run.frame(
            vec![Event::Text(r.pick(&TEXTS).to_string())],
            Modifiers::NONE,
            |_| {},
        ),
        88..=93 => {
            let d = vec2(0.0, r.f(-900.0, 900.0));
            run.frame(
                vec![
                    Event::PointerMoved(p),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: d,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: m,
                    },
                ],
                m,
                |_| {},
            );
        }
        94 => run.size = vec2(r.f(980.0, 2600.0), r.f(620.0, 1500.0)),
        95 => {
            let f = r.pick(files).clone();
            run.app.import_files(vec![f], None);
        }
        96 => {
            // A request to close the window at any moment.
            run.frame(vec![], m, |raw| {
                raw.viewports
                    .entry(raw.viewport_id)
                    .or_default()
                    .events
                    .push(egui::ViewportEvent::Close);
            });
        }
        97 if r.n(2) == 0 => run.time += 60.0,
        97 => {
            run.app.tab = Tab::Panels;
            run.app.tool = PanelTool::Stamp;
            match r.n(3) {
                0 => {
                    let d = r.pick(&crate::drawings::DRAWINGS);
                    run.app
                        .choose_stamp(super::stamps::List::Drawn(d.group), d.name)
                }
                _ => run
                    .app
                    .choose_stamp(super::stamps::List::Shapes, r.pick(&crate::stamp::STAMPS)),
            }
            run.app.stamp_way = crate::stamp::Way {
                size: r.f(4.0, 90.0),
                inward: r.n(2) == 0,
                flip: r.n(2) == 0,
                ..run.app.stamp_way
            };
            run.app.stamp_picture = r.n(3) == 0;
            if r.n(4) == 0 {
                let ids: Vec<u64> = run
                    .app
                    .page()
                    .panels
                    .iter()
                    .map(|k| k.id)
                    .filter(|_| r.n(3) == 0)
                    .collect();
                run.app.stamp_around(&ids);
            }
        }
        // Bending edges: the points are small, so they have to be aimed at.
        98 => {
            run.app.tab = Tab::Panels;
            run.app.tool = PanelTool::Points;
            run.app.panels = run
                .app
                .page()
                .panels
                .iter()
                .map(|k| k.id)
                .filter(|_| r.n(3) == 0)
                .take(1)
                .collect();
            for _ in 0..6 {
                run.frame(vec![], Modifiers::NONE, |_| {});
                let Some(k) = run
                    .app
                    .panels
                    .first()
                    .and_then(|id| run.app.page().panel(*id))
                else {
                    break;
                };
                let v = k.edit_nodes();
                let (a, b) = (v[r.n(v.len())], r.n(v.len()));
                let p = match (r.n(4), a.out) {
                    (0, _) => crate::geom::lerp(a.p, v[b].p, 0.5),
                    (1, Some(h)) => h[r.n(2)],
                    _ => a.p,
                };
                let view = &run.app.view;
                let mid = view.rect.center();
                let p = mid + vec2(p[0] - view.center[0], p[1] - view.center[1]) * view.zoom;
                let q = p + vec2(r.f(-150.0, 150.0), r.f(-150.0, 150.0));
                run.frame(vec![Event::PointerMoved(p)], m, |_| {});
                let b = if r.n(6) == 0 {
                    PointerButton::Secondary
                } else {
                    PointerButton::Primary
                };
                let twice = r.n(5) == 0;
                run.button(p, b, true, m);
                if twice {
                    run.button(p, b, false, m);
                    run.button(p, b, true, m);
                } else {
                    run.frame(vec![Event::PointerMoved(p + (q - p) * 0.5)], m, |_| {});
                    run.frame(vec![Event::PointerMoved(q)], m, |_| {});
                }
                run.button(if twice { p } else { q }, b, false, m);
                check(&run.app);
            }
        }
        _ => (0..10).for_each(|_| run.frame(vec![], Modifiers::NONE, |_| {})),
    }
    run.app.quitting = false;
}

fn data() -> PathBuf {
    let d = PathBuf::from(
        std::env::var("KADRINO_DATA").expect("set KADRINO_DATA to an empty test folder"),
    );
    if cfg!(feature = "online") {
        panic!("run with --no-default-features so the monkey sends no requests");
    }
    d
}

fn num(name: &str, or: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(or)
}

#[test]
#[ignore = "long; needs KADRINO_DATA"]
fn monkey_clicks() {
    let dir = data().join("sandbox");
    let start = std::time::Instant::now();
    let (first, secs) = (num("MONKEY_SEED", 1), num("MONKEY_SECONDS", 50));
    let mut total = 0;
    for seed in first.. {
        if start.elapsed().as_secs() >= secs {
            break;
        }
        let files = sandbox(&dir);
        FILES.set(Some((Rng::new(seed + 7), files.clone())));
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        crate::i18n::set(crate::i18n::Lang::ALL[(seed / 3 % 2) as usize].0);
        if seed % 3 > 0 {
            app.start = false;
            let p = crate::demo::project(&app.store);
            app.reset(p, None);
        }
        let mut run = Run {
            frame: eframe::Frame::_new_kittest(),
            app,
            time: 0.0,
            size: vec2(1360.0, 860.0),
            log: Default::default(),
            ctx,
        };
        let mut r = Rng::new(seed);
        for step in 0..num("MONKEY_STEPS", 1500) {
            let t = std::time::Instant::now();
            let mut busy = t.elapsed();
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if r.n(25) == 0 {
                    try_drawing(&mut run.app, &mut r);
                }
                act(&mut run, &mut r, &files);
                check(&run.app);
                // Undoing and redoing everything there was is not one click.
                busy = t.elapsed();
                if step % 150 == 149 {
                    deep(&mut run.app, &dir);
                }
            }));
            total += 1;
            if let Err(e) = res {
                run.log.iter().for_each(|l| println!("  {l}"));
                println!("MONKEY seed {seed} step {step}");
                std::panic::resume_unwind(e);
            }
            // Nobody waits that long for one click.
            if busy.as_secs() >= 8 {
                run.log.iter().for_each(|l| println!("  {l}"));
                panic!("MONKEY seed {seed} step {step} took {busy:?}");
            }
            if start.elapsed().as_secs() >= secs {
                break;
            }
        }
    }
    println!("Monkey: {total} actions without a crash");
}

/// Breaks a project file in hundreds of ways. The program may refuse, but must not crash.
#[test]
#[ignore = "long; needs KADRINO_DATA"]
fn monkey_files() {
    use std::io::{Read, Write};
    let dir = data().join("files");
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::default();
    let demo = dir.join("demo.comic");
    storage::save(&demo, &crate::demo::project(&store), &store).unwrap();
    let good = std::fs::read(&demo).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&good)).unwrap();
    let parts: Vec<(String, Vec<u8>)> = (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut v = vec![];
            f.read_to_end(&mut v).unwrap();
            (f.name().unwrap().to_string(), v)
        })
        .collect();
    let json: serde_json::Value =
        serde_json::from_slice(&parts.iter().find(|p| p.0 == "project.json").unwrap().1).unwrap();
    let start = std::time::Instant::now();
    let f = dir.join("broken.comic");
    let (mut n, mut opened) = (0, 0);
    for seed in num("MONKEY_SEED", 1).. {
        if start.elapsed().as_secs() >= num("MONKEY_SECONDS", 50) {
            break;
        }
        let mut r = Rng::new(seed);
        let mut what = String::new();
        let bytes = match r.n(4) {
            0 => good[..r.n(good.len())].to_vec(),
            1 => {
                let mut b = good.clone();
                for _ in 0..1 + r.n(20) {
                    let i = r.n(b.len());
                    b[i] = r.next() as u8;
                }
                b
            }
            // A valid file with an absurd value in its description.
            _ => {
                let mut j = json.clone();
                for _ in 0..1 + r.n(3) {
                    what += &format!("{}; ", spoil(&mut j, &mut r));
                }
                let mut w = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
                for (name, d) in &parts {
                    w.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                        .unwrap();
                    w.write_all(&if name == "project.json" {
                        serde_json::to_vec(&j).unwrap()
                    } else {
                        d.clone()
                    })
                    .unwrap();
                }
                w.finish().unwrap().into_inner()
            }
        };
        std::fs::write(&f, &bytes).unwrap();
        println!("seed {seed}: {what}");
        n += 1;
        let ctx = Context::default();
        let app = App::new(&ctx, None);
        let mut run = Run {
            frame: eframe::Frame::_new_kittest(),
            app,
            time: 0.0,
            size: vec2(1360.0, 860.0),
            log: Default::default(),
            ctx,
        };
        let t = std::time::Instant::now();
        run.app.open_path(f.clone());
        if run.app.path.is_some() {
            opened += 1;
            for i in 0..run.app.project.pages.len().min(4) {
                run.app.go_to(i);
                (0..3).for_each(|_| run.frame(vec![], Modifiers::NONE, |_| {}));
            }
            check(&run.app);
            deep(&mut run.app, &dir);
        }
        assert!(t.elapsed().as_secs() < 10, "opening took {:?}", t.elapsed());
    }
    println!("Files: {n} broken, {opened} of them could be opened");
}

/// Changes a random value in the JSON tree and tells which one.
fn spoil(v: &mut serde_json::Value, r: &mut Rng) -> String {
    use serde_json::{Value, json};
    match v {
        Value::Object(m) if !m.is_empty() => {
            let k = m.keys().nth(r.n(m.len())).unwrap().clone();
            format!("{k}.{}", spoil(m.get_mut(&k).unwrap(), r))
        }
        Value::Array(a) if !a.is_empty() && r.n(8) > 0 => {
            let i = r.n(a.len());
            format!("{i}.{}", spoil(&mut a[i], r))
        }
        _ => {
            let new = match v {
                Value::Number(_) => r
                    .pick(&[
                        json!(0),
                        json!(-1),
                        json!(1e30),
                        json!(-1e30),
                        json!(3.0e38),
                        json!(1e-30),
                        json!(99999),
                        json!(u64::MAX),
                        json!(1e6),
                    ])
                    .clone(),
                Value::String(_) => r
                    .pick(&[
                        json!(""),
                        json!("\u{0}\u{1}"),
                        json!("../../../x"),
                        json!("ą".repeat(20_000)),
                        json!("No Such Font"),
                    ])
                    .clone(),
                Value::Array(_) => json!([]),
                _ => json!(null),
            };
            let s = format!("{new:.60}");
            *v = new;
            s
        }
    }
}

/// Child process for the interrupted save test: keeps saving until someone kills it.
#[test]
#[ignore = "started by monkey_kill"]
fn monkey_save_forever() {
    let f = data().join("interrupted.comic");
    let store = Store::default();
    let mut p = crate::demo::project(&store);
    let mut i = 0;
    loop {
        p.name = format!("version {i}");
        storage::save(&f, &p, &store).unwrap();
        i += 1;
    }
}

/// Kills the process at a random moment of saving; the file must always open.
#[test]
#[ignore = "long; needs KADRINO_DATA"]
fn monkey_kill() {
    let f = data().join("interrupted.comic");
    let store = Store::default();
    storage::save(&f, &crate::demo::project(&store), &store).unwrap();
    let mut r = Rng::new(num("MONKEY_SEED", 1));
    let start = std::time::Instant::now();
    let mut n = 0;
    let mut names = std::collections::HashSet::new();
    while start.elapsed().as_secs() < num("MONKEY_SECONDS", 50) {
        let mut c = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["monkey_save_forever", "--ignored"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(60 + r.n(250) as u64));
        c.kill().unwrap();
        c.wait().unwrap();
        names.insert(
            storage::load(&f, &store)
                .expect("file after an interrupted save")
                .name,
        );
        n += 1;
    }
    println!(
        "Interrupted save: {n} times, {} different versions, file always whole",
        names.len()
    );
}
