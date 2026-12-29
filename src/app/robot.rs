//! Plays gestures from a file (variable KADRINO_ROBOT) to check the real
//! window without a person. Available only with the `ui-test` feature.
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, pos2};
use std::collections::VecDeque;

enum Step {
    Wait(u32),
    Size(egui::Vec2),
    Move(Pos2),
    /// A piece of a smooth move in a recording.
    Glide(Pos2),
    Button(Pos2, bool, Modifiers),
    Text(String),
    Key(Key, Modifiers),
    Mods(Modifiers),
    Right(Pos2),
    Wheel(f32),
    Shot(String),
    /// Starts (or with no folder ends) saving every few frames, for the recordings in the README.
    Film(Option<String>),
    Quit,
}

/// The next path from KADRINO_FILES (separated by semicolons) instead of the system window.
pub fn next_path() -> Option<std::path::PathBuf> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let v = std::env::var("KADRINO_FILES").ok()?;
    v.split(';')
        .nth(N.fetch_add(1, Ordering::Relaxed))
        .map(Into::into)
}

pub struct Robot {
    steps: VecDeque<Step>,
    wait: u32,
    film: Option<String>,
    frame: u32,
    at: Pos2,
    down: bool,
}

/// In a recording one saved picture comes every so many frames of the window.
const PACE: u32 = 5;

impl Robot {
    pub fn from_env() -> Option<Self> {
        let src = std::fs::read_to_string(std::env::var("KADRINO_ROBOT").ok()?).ok()?;
        let mut steps = VecDeque::new();
        for l in src
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (cmd, rest) = l.split_once(' ').unwrap_or((l, ""));
            let mut mods = Modifiers::NONE;
            let mut num = vec![];
            for w in rest.split_whitespace() {
                match w {
                    "shift" => mods.shift = true,
                    "alt" => mods.alt = true,
                    "ctrl" => (mods.ctrl, mods.command) = (true, true),
                    w => num.extend(w.parse::<f32>()),
                }
            }
            let at = |i: usize| pos2(num[i], num[i + 1]);
            match cmd {
                "wait" => steps.push_back(Step::Wait(num[0] as u32)),
                "move" => steps.push_back(Step::Move(at(0))),
                "click" | "double" | "right" => {
                    steps.push_back(Step::Move(at(0)));
                    if cmd == "right" {
                        steps.push_back(Step::Right(at(0)));
                    }
                    for _ in 0..match cmd {
                        "double" => 2,
                        "click" => 1,
                        _ => 0,
                    } {
                        steps.push_back(Step::Button(at(0), true, mods));
                        steps.push_back(Step::Button(at(0), false, mods));
                    }
                }
                "drag" => {
                    steps.push_back(Step::Move(at(0)));
                    steps.push_back(Step::Button(at(0), true, mods));
                    for i in 1..=12 {
                        steps.push_back(Step::Move(at(0) + (at(2) - at(0)) * (i as f32 / 12.0)));
                    }
                    steps.push_back(Step::Wait(1));
                    steps.push_back(Step::Button(at(2), false, mods));
                }
                // A stroke through the following points: x y x y …
                "path" => {
                    steps.push_back(Step::Move(at(0)));
                    steps.push_back(Step::Button(at(0), true, mods));
                    (1..num.len() / 2).for_each(|i| steps.push_back(Step::Move(at(i * 2))));
                    steps.push_back(Step::Button(at((num.len() / 2 - 1) * 2), false, mods));
                }
                // The same, with the pointer held still before the end.
                "hold" => {
                    steps.push_back(Step::Move(at(0)));
                    steps.push_back(Step::Button(at(0), true, mods));
                    (1..num.len() / 2).for_each(|i| steps.push_back(Step::Move(at(i * 2))));
                    steps.push_back(Step::Wait(80));
                    steps.push_back(Step::Button(at((num.len() / 2 - 1) * 2), false, mods));
                }
                "wheel" => steps.push_back(Step::Wheel(num[0])),
                "text" => steps.push_back(Step::Text(rest.replace("\\n", "\n"))),
                "key" => {
                    let k = rest
                        .split_whitespace()
                        .filter_map(Key::from_name)
                        .next_back()
                        .expect("key");
                    steps.push_back(Step::Key(k, mods));
                }
                "shot" => steps.push_back(Step::Shot(rest.into())),
                "size" => steps.push_back(Step::Size(egui::vec2(num[0], num[1]))),
                "film" => steps.push_back(Step::Film(Some(rest.into()))),
                "cut" => steps.push_back(Step::Film(None)),
                "quit" => steps.push_back(Step::Quit),
                _ => panic!("Unknown robot command: {l}"),
            }
            steps.push_back(Step::Wait(2));
        }
        Some(Robot {
            steps,
            wait: 20,
            film: None,
            frame: 0,
            at: pos2(680.0, 430.0),
            down: false,
        })
    }

    pub fn step(&mut self, ctx: &Context, raw: &mut RawInput) {
        ctx.request_repaint();
        // The real mouse must not disturb the test.
        raw.events.retain(|e| {
            !matches!(
                e,
                Event::PointerMoved(_)
                    | Event::PointerButton { .. }
                    | Event::PointerGone
                    | Event::MouseWheel { .. }
                    | Event::Key { .. }
                    | Event::Text(_)
                    | Event::ModifiersChanged(_)
            )
        });
        if let Some(dir) = &self.film {
            if self.frame.is_multiple_of(PACE) {
                let path = format!("{dir}/{:04}.png", self.frame / PACE);
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |img| {
                        std::thread::spawn(move || save(&img, &path));
                    }),
                ));
            }
            self.frame += 1;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        match self.steps.pop_front() {
            Some(Step::Wait(n)) => self.wait = n,
            Some(Step::Size(s)) => ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(s)),
            // A recording shows the way of the pointer and the typing, a test jumps.
            Some(Step::Move(p)) if self.film.is_some() && self.at.distance(p) > 1.0 => {
                let n = if self.down {
                    5.0
                } else {
                    (self.at.distance(p) / 22.0).clamp(4.0, 30.0)
                };
                let left = p - self.at;
                for i in (1..=n as u32).rev() {
                    let t = i as f32 / n.floor();
                    let t = if self.down {
                        t
                    } else {
                        t * t * (3.0 - 2.0 * t)
                    };
                    self.steps.push_front(Step::Glide(self.at + left * t));
                }
            }
            Some(Step::Move(p) | Step::Glide(p)) => {
                self.at = p;
                raw.events.push(Event::PointerMoved(p));
            }
            Some(Step::Text(t)) if self.film.is_some() && t.chars().count() > 1 => {
                for c in t.chars().rev() {
                    self.steps.push_front(Step::Wait(1));
                    // A field takes a new line only from the key.
                    self.steps.push_front(if c == '\n' {
                        Step::Key(Key::Enter, Modifiers::NONE)
                    } else {
                        Step::Text(c.into())
                    });
                }
            }
            Some(Step::Film(dir)) => {
                if let Some(d) = &dir {
                    let _ = std::fs::create_dir_all(d);
                }
                (self.film, self.frame) = (dir, 0);
            }
            Some(Step::Button(pos, pressed, modifiers)) => {
                self.down = pressed;
                if self.film.is_some() {
                    self.wait = 6;
                }
                if pressed {
                    raw.events.push(Event::ModifiersChanged(modifiers));
                }
                raw.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                });
                if !pressed {
                    self.steps.push_front(Step::Mods(Modifiers::NONE));
                }
            }
            Some(Step::Right(pos)) => {
                for pressed in [true, false] {
                    raw.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            Some(Step::Mods(m)) => raw.events.push(Event::ModifiersChanged(m)),
            Some(Step::Text(t)) => raw.events.push(Event::Text(t)),
            Some(Step::Key(key, modifiers)) => {
                raw.events.push(Event::ModifiersChanged(modifiers));
                for pressed in [true, false] {
                    raw.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    });
                }
                self.steps.push_front(Step::Mods(Modifiers::NONE));
            }
            Some(Step::Wheel(y)) => raw.events.push(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }),
            Some(Step::Shot(path)) => {
                self.wait = 6;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |img| {
                        save(&img, &path);
                    }),
                ));
            }
            Some(Step::Quit) => std::process::exit(0),
            None => {}
        }
    }

    /// The pointer in a recording: an arrow with a ring while the button is down.
    pub fn draw(&self, ctx: &Context) {
        if self.film.is_none() {
            return;
        }
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Debug,
            egui::Id::unique("robot-pointer"),
        ));
        if self.down {
            p.circle(
                self.at,
                17.0,
                egui::Color32::from_rgba_unmultiplied(198, 61, 36, 70),
                egui::Stroke::new(2.0, super::theme::accent()),
            );
        }
        let v = |k: &[(f32, f32)]| {
            k.iter()
                .map(|q| self.at + egui::vec2(q.0, q.1) * 1.35)
                .collect::<Vec<_>>()
        };
        let ink = egui::Stroke::new(1.6, egui::Color32::BLACK);
        // Two convex pieces, then the outline over both.
        for part in [
            &[(0.0, 0.0), (0.0, 16.0), (11.5, 11.5)][..],
            &[(3.6, 12.6), (6.9, 20.0), (9.8, 18.8), (6.6, 11.4)][..],
        ] {
            p.add(egui::Shape::convex_polygon(
                v(part),
                egui::Color32::WHITE,
                egui::Stroke::NONE,
            ));
        }
        p.add(egui::Shape::closed_line(
            v(&[
                (0.0, 0.0),
                (0.0, 16.0),
                (3.6, 12.6),
                (6.9, 20.0),
                (9.8, 18.8),
                (6.6, 11.8),
                (11.5, 11.5),
            ]),
            ink,
        ));
    }
}

fn save(img: &egui::ColorImage, path: &str) {
    let px: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
    if let Some(i) =
        image::RgbaImage::from_raw(img.resolution()[0] as u32, img.resolution()[1] as u32, px)
    {
        let _ = i.save(path);
    }
}
