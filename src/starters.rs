//! Ready pages to start from: a layout, backgrounds, characters and balloons to replace.
use crate::assets::{self, Face, Pose};
use crate::i18n::tr;
use crate::layouts::{TEMPLATES, grid};
use crate::model::*;
use crate::render::Store;

/// The name of the characters from a meme pattern; one's own picture replaces them.
pub const SAMPLE: &str = "Sample character";
/// Numbers from here on are animals.
const PET: usize = 50;

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Comic,
    Meme,
}

/// A character in a panel: number in the cast, pose, face, place across and
/// height relative to the panel.
type Actor = (usize, Pose, Face, f32, f32);
/// A line: shape, text and number of the speaking character.
type Say = (BubbleShape, &'static str, Option<usize>);

pub struct Shot {
    bg: &'static str,
    cast: &'static [Actor],
    talk: &'static [Say],
    sfx: Option<usize>,
}

pub struct Starter {
    pub name: &'static str,
    pub about: &'static str,
    page: fn() -> (Page, bool),
    shots: &'static [Shot],
    /// Texts without a balloon: number of the panel, place and words.
    words: &'static [(usize, Place, &'static str)],
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// White letters with a black outline.
    Top,
    Bottom,
    /// Plain black letters in the middle of the panel.
    Middle,
    /// White letters on a dark board in the background.
    Board,
    /// A label over the character with this number.
    Over(usize),
}
use Place::{Board, Bottom, Middle, Over, Top};

use BubbleShape::{Caption, Cloud, Oval, Shout};

fn template(p: &mut Page, name: &str) {
    p.panels = TEMPLATES
        .iter()
        .find(|t| t.name == name)
        .expect("template")
        .panels(p);
}

fn strip() -> (Page, bool) {
    let mut p = Page::print("Page 1", 210.0, 75.0);
    p.margin = 6.0;
    p.panels = grid(&p, 1, 3);
    (p, false)
}

/// Wide panels, so that the whole landscape shows.
fn lesson() -> (Page, bool) {
    let mut p = Page::print("Page 1", 297.0, 210.0);
    p.panels = grid(&p, 2, 2);
    (p, false)
}

fn talk() -> (Page, bool) {
    let mut p = Page::print("Page 1", 210.0, 297.0);
    template(&mut p, "Grid 2×2");
    (p, false)
}

fn action() -> (Page, bool) {
    let mut p = Page::print("Page 1", 210.0, 297.0);
    template(&mut p, "Rows 1-2-1");
    (p, false)
}

fn manga() -> (Page, bool) {
    let mut p = Page::print("Page 1", 182.0, 257.0);
    template(&mut p, "Rows 2-1-2");
    (p, true)
}

fn cover() -> (Page, bool) {
    let mut p = Page::print("Cover", 210.0, 297.0);
    let b = p.bleed_rect();
    p.panels = vec![Panel {
        border: Border::None,
        ..Panel::new(b.poly())
    }];
    (p, false)
}

fn post() -> (Page, bool) {
    (blank_post(114.3), false)
}

/// A white bar with words over a picture.
fn bar() -> (Page, bool) {
    let mut p = web(114.3, 0.0);
    let t = p.trim();
    p.panels = [
        Rect::new(t.x0, t.y0, t.x1, 26.0),
        Rect::new(t.x0, 26.0, t.x1, t.y1),
    ]
    .into_iter()
    .map(|r| Panel {
        border: Border::None,
        ..Panel::new(r.poly())
    })
    .collect();
    (p, false)
}

fn faces() -> (Page, bool) {
    let mut p = web(91.44, 0.0);
    (p.gutter_x, p.gutter_y) = (1.2, 1.2);
    p.panels = grid(&p, 2, 2);
    p.panels.iter_mut().for_each(|k| k.border = Border::None);
    (p, false)
}

/// A page for the web: its size gives round numbers of pixels and nothing is trimmed.
fn web(h: f32, margin: f32) -> Page {
    let mut p = Page::print("Post", crate::export::WEB_W, h);
    (p.bleed, p.margin) = (0.0, margin);
    p
}

/// An empty post of the given height with one panel without a border.
pub fn blank_post(h: f32) -> Page {
    let mut p = web(h, 4.0);
    p.name = tr("Post").into();
    p.panels = vec![Panel {
        border: Border::None,
        ..Panel::new(p.trim().poly())
    }];
    p
}

fn square() -> (Page, bool) {
    let mut p = web(91.44, 4.0);
    p.panels = vec![Panel {
        border: Border::None,
        ..Panel::new(p.trim().poly())
    }];
    (p, false)
}

fn no_yes() -> (Page, bool) {
    let mut p = web(91.44, 3.0);
    p.panels = grid(&p, 2, 2);
    (p, false)
}

fn steps() -> (Page, bool) {
    let mut p = web(150.0, 3.0);
    p.panels = grid(&p, 4, 2);
    (p, false)
}

fn two() -> (Page, bool) {
    let mut p = web(114.3, 3.0);
    p.panels = grid(&p, 2, 1);
    (p, false)
}

fn four() -> (Page, bool) {
    let mut p = Page::print("Page 1", 280.0, 80.0);
    p.margin = 6.0;
    p.panels = grid(&p, 1, 4);
    (p, false)
}

/// A caption that keeps to the width `w` and height `h` around the point `at`.
fn caption(text: &str, at: P, w: f32, h: f32, em: f32, hold: Hold) -> Object {
    let mut t = TextObj::plain(text);
    t.text = TextStyle {
        caps: true,
        font: "Anton".into(),
        size_pt: em / crate::text::PT,
        color: [255; 3],
        line_h: 1.08,
        ..t.text
    };
    (t.outline, t.outline_w) = ([0; 3], em * 0.085);
    t.fit = Some(Fit {
        most_pt: t.text.size_pt,
        height: h,
        hold,
    });
    let mut o = Object::new("Meme text", at, [w, 0.0], Kind::Text(t));
    crate::app::refit(&mut o);
    o
}

/// One of the two lines of a meme in the rectangle `r`.
pub fn meme_text(text: &str, r: Rect, top: bool) -> Object {
    let em = (r.h() * 0.14).min(r.w() * 0.14);
    let gap = r.h() * 0.035;
    let at = [r.center()[0], if top { r.y0 + gap } else { r.y1 - gap }];
    caption(
        text,
        at,
        r.w() * 0.94,
        r.h().min(r.w() * 1.3) * 0.25,
        em,
        if top { Hold::Top } else { Hold::Bottom },
    )
}

/// A short caption over a head, or in the middle of `r`.
pub fn label(text: &str, r: Rect, head: Option<[f32; 3]>) -> Object {
    let em = r.h().min(r.w() * 1.3) * 0.075;
    let w = r.w() * 0.29;
    let edge = w / 2.0 + r.w() * 0.045;
    let at = head.map_or(r.center(), |m| {
        [
            m[0].clamp(r.x0 + edge, r.x1 - edge),
            (m[1] - m[2] * 2.1).max(r.y0 + em * 2.6),
        ]
    });
    Object {
        name: "Label".into(),
        ..caption(text, at, w, em * 2.6, em, Hold::Bottom)
    }
}

/// Ready inscriptions and what stands in them.
pub const INSCRIPTIONS: [(&str, &str); 7] = [
    ("Story title", "Story title"),
    ("Authors", "Story and art: first and last name"),
    ("Place and time", "Old town, 8 in the morning"),
    ("Meanwhile", "Meanwhile…"),
    ("Later", "Three hours later…"),
    ("To be continued", "To be continued…"),
    ("The End", "The End"),
];

/// A ready inscription in its usual place in the rectangle `r`; `pt` is the size of ordinary letters.
pub fn inscription(i: usize, r: Rect, pt: f32) -> Object {
    let (name, text) = INSCRIPTIONS[i];
    let text = tr(text);
    let gap = (r.w().min(r.h()) * 0.05).clamp(1.0, 6.0);
    let mut o = match i {
        0 | 6 => {
            let mut l = assets::looks()[0].1.clone();
            let n = text.chars().count() as f32;
            let w = (r.w() * 0.86).min(r.h() * 0.3 * n * 0.42);
            let size = [w, w / (n * 0.42)];
            let k = size[1] / l.size[1];
            l.obj.text.text = text.into();
            l.obj.outline_w *= k;
            l.obj.deco.depth_size *= k;
            let y = if i == 0 {
                r.y0 + gap + size[1] * 0.55
            } else {
                r.y1 - gap - size[1] * 0.65
            };
            Object::new(name, [r.center()[0], y], size, Kind::Text(l.obj))
        }
        1 => {
            let mut t = TextObj::plain(text);
            t.text = TextStyle {
                size_pt: pt,
                align: Align::Center,
                ..t.text
            };
            (t.outline_w, t.outline) = (pt * 0.03, WHITE);
            let mut o = Object::new(name, r.center(), [r.w() * 0.9, 1.0], Kind::Text(t));
            crate::app::refit(&mut o);
            o.pos = [r.center()[0], r.y1 - gap - o.size[1] / 2.0];
            o
        }
        _ => {
            let mut b = BubbleObj::new(Caption, text);
            b.text.size_pt = pt;
            let size = crate::bubble::size_within(&b, r.w() * 0.8);
            let half = [size[0] / 2.0 + gap, size[1] / 2.0 + gap];
            let at = if i == 5 {
                [r.x1 - half[0], r.y1 - half[1]]
            } else {
                [r.x0 + half[0], r.y0 + half[1]]
            };
            Object::new(name, at, size, Kind::Bubble(b))
        }
    };
    o.pop = Pop::Full;
    o
}

fn webtoon() -> (Page, bool) {
    let mut p = Page::webtoon("Episode 1", 430.0);
    let mut y = 12.0;
    for (h, gap) in [(70.0, 26.0), (90.0, 14.0), (80.0, 50.0), (100.0, 0.0)] {
        p.panels
            .push(Panel::new(Rect::new(4.0, y, 96.0, y + h).poly()));
        y += h + gap;
    }
    p.h = y + 16.0;
    (p, false)
}

pub static STARTERS: &[Starter] = &[
    Starter {
        name: "A joke in three panels",
        about: "A short strip for the web",
        page: strip,
        shots: &[
            Shot {
                bg: "bg-office",
                cast: &[(10, Pose::Phone, Face::Happy, 0.7, 0.8)],
                talk: &[(Oval, "I have a great plan!", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-office",
                cast: &[(9, Pose::Crossed, Face::Angry, 0.7, 0.8)],
                talk: &[(Oval, "What is it?", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-sea",
                cast: &[(10, Pose::Jump, Face::Laugh, 0.62, 0.66)],
                talk: &[(Shout, "A holiday!", Some(0))],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "Talk",
        about: "Four equal A4 panels",
        page: talk,
        shots: &[
            Shot {
                bg: "bg-day",
                cast: &[
                    (1, Pose::Wave, Face::Happy, 0.27, 0.66),
                    (0, Pose::Stand, Face::Calm, 0.74, 0.66),
                ],
                talk: &[(Oval, "Hi! I haven’t seen you for ages.", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-day",
                cast: &[(0, Pose::Think, Face::Smug, 0.6, 1.4)],
                talk: &[(Cloud, "Does he know?", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-room",
                cast: &[(1, Pose::Shrug, Face::Surprised, 0.6, 0.72)],
                talk: &[(Oval, "Is something wrong?", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-room",
                cast: &[
                    (1, Pose::Shock, Face::Surprised, 0.76, 0.64),
                    (0, Pose::Hold, Face::Happy, 0.27, 0.64),
                ],
                talk: &[(Oval, "Happy birthday!", Some(1))],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "Action",
        about: "A place, a clash and a punchline",
        page: action,
        shots: &[
            Shot {
                bg: "bg-night",
                cast: &[],
                talk: &[(Caption, "That night the city did not sleep.", None)],
                sfx: None,
            },
            Shot {
                bg: "bg-corridor",
                cast: &[(5, Pose::Run, Face::Scared, 0.6, 0.8)],
                talk: &[(Shout, "Run for it!", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-action",
                cast: &[],
                talk: &[],
                sfx: Some(0),
            },
            Shot {
                bg: "bg-night",
                cast: &[
                    (4, Pose::Shock, Face::Angry, 0.24, 0.72),
                    (0, Pose::Hero, Face::Smug, 0.78, 0.72),
                ],
                talk: &[(Oval, "This is not over yet!", Some(0))],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "Manga page",
        about: "B5, read from the right, screentones",
        page: manga,
        shots: &[
            Shot {
                bg: "tone",
                cast: &[(6, Pose::Stand, Face::Surprised, 0.4, 0.78)],
                talk: &[(Oval, "Who’s there?", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[(11, Pose::Shrug, Face::Smug, 0.42, 0.78)],
                talk: &[(Oval, "Only me.", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "focus",
                cast: &[(6, Pose::Shock, Face::Love, 0.5, 0.92)],
                talk: &[(BubbleShape::Flash, "You’re back!", None)],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[(11, Pose::Think, Face::Calm, 0.6, 0.78)],
                talk: &[(Cloud, "She remembers me…", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "tone",
                cast: &[(6, Pose::Wave, Face::Happy, 0.6, 0.78)],
                talk: &[(Oval, "Come in!", Some(0))],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "Cover",
        about: "A title and a hero on a full page",
        page: cover,
        shots: &[Shot {
            bg: "bg-sunset",
            cast: &[(0, Pose::Hero, Face::Smug, 0.5, 0.66)],
            talk: &[],
            sfx: None,
        }],
        words: &[],
    },
    Starter {
        name: "Webtoon episode",
        about: "A vertical strip for the phone",
        page: webtoon,
        shots: &[
            Shot {
                bg: "bg-mountain",
                cast: &[],
                talk: &[(Caption, "The third day of the journey.", None)],
                sfx: None,
            },
            Shot {
                bg: "bg-forest",
                cast: &[(10, Pose::Stand, Face::Sleepy, 0.66, 0.8)],
                talk: &[(Cloud, "Where am I?", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-forest",
                cast: &[(10, Pose::Shock, Face::Scared, 0.66, 0.8)],
                talk: &[(BubbleShape::Whisper, "Something is moving…", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-castle",
                cast: &[(7, Pose::Wave, Face::Happy, 0.62, 0.8)],
                talk: &[(Oval, "Welcome home!", Some(0))],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "A lesson in pictures",
        about: "A process step by step, for school",
        page: lesson,
        shots: &[
            Shot {
                bg: "bg-school",
                cast: &[(3, Pose::Point, Face::Happy, 0.55, 0.72)],
                talk: &[(Oval, "Where does rain come from?", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "bg-sea",
                cast: &[],
                talk: &[(
                    Caption,
                    "1. The sun warms the water and turns it into vapour.",
                    None,
                )],
                sfx: None,
            },
            Shot {
                bg: "bg-mountain",
                cast: &[],
                talk: &[(
                    Caption,
                    "2. High up the vapour cools and forms clouds.",
                    None,
                )],
                sfx: None,
            },
            Shot {
                bg: "bg-rain",
                cast: &[(1, Pose::Open, Face::Laugh, 0.62, 0.66)],
                talk: &[(Caption, "3. Drops fall to the ground.", None)],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "Post for the web",
        about: "One upright 4:5 panel",
        page: post,
        shots: &[Shot {
            bg: "bg-day",
            cast: &[(12, Pose::Jump, Face::Laugh, 0.56, 0.66)],
            talk: &[(Shout, "It’s *Friday* at last!", Some(0))],
            sfx: None,
        }],
        words: &[],
    },
    Starter {
        name: "Comic strip in four panels",
        about: "One row, as in a newspaper",
        page: four,
        shots: &[
            Shot {
                bg: "bg-room",
                cast: &[
                    (1, Pose::Point, Face::Happy, 0.28, 0.66),
                    (PET + 2, Pose::Stand, Face::Calm, 0.76, 0.42),
                ],
                talk: &[(Oval, "Sit!", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "focus",
                cast: &[(1, Pose::Point, Face::Angry, 0.42, 0.66)],
                talk: &[(Shout, "I said sit!", Some(0))],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[(PET + 2, Pose::Stand, Face::Blank, 0.5, 0.8)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-room",
                cast: &[
                    (1, Pose::Shrug, Face::Pain, 0.28, 0.66),
                    (PET + 2, Pose::Stand, Face::Smug, 0.76, 0.42),
                ],
                talk: &[(Oval, "In writing?!", Some(0))],
                sfx: None,
            },
        ],
        words: &[],
    },
    Starter {
        name: "Meme: a picture with captions",
        about: "Paste your own picture with Ctrl+V",
        page: square,
        shots: &[Shot {
            bg: "bg-room",
            cast: &[(9, Pose::Shock, Face::Scared, 0.5, 1.35)],
            talk: &[],
            sfx: None,
        }],
        words: &[
            (0, Top, "When you save the file"),
            (0, Bottom, "and it is not the right one"),
        ],
    },
    Starter {
        name: "Meme: no and yes",
        about: "One thing rejected, the other approved",
        page: no_yes,
        shots: &[
            Shot {
                bg: "#f6b8ae",
                cast: &[(10, Pose::Stop, Face::Disgust, 0.42, 1.6)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "#bfe3b4",
                cast: &[(10, Pose::Good, Face::Happy, 0.42, 1.6)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
        ],
        words: &[
            (1, Middle, "Homework on Friday"),
            (3, Middle, "Homework on Sunday at ten in the evening"),
        ],
    },
    Starter {
        name: "Meme: more and more",
        about: "Four steps, each one sillier",
        page: steps,
        shots: &[
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-room",
                cast: &[(2, Pose::Stand, Face::Calm, 0.5, 1.5)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-sunset",
                cast: &[(2, Pose::Think, Face::Smug, 0.5, 1.5)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-action",
                cast: &[(2, Pose::Hero, Face::Laugh, 0.5, 1.5)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-space",
                cast: &[(2, Pose::Fly, Face::Love, 0.5, 1.5)],
                talk: &[],
                sfx: None,
            },
        ],
        words: &[
            (0, Middle, "I read the manual"),
            (2, Middle, "I ask a friend"),
            (4, Middle, "I click everything"),
            (6, Middle, "I become the manual"),
        ],
    },
    Starter {
        name: "Meme: words on a white bar",
        about: "A comment above a picture. Paste your own with Ctrl+V",
        page: bar,
        shots: &[
            Shot {
                bg: "",
                cast: &[],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-office",
                cast: &[(9, Pose::Crossed, Face::Aside, 0.5, 1.4)],
                talk: &[],
                sfx: None,
            },
        ],
        words: &[(0, Middle, "“It will only take five minutes”")],
    },
    Starter {
        name: "Meme: who is who",
        about: "Three figures with labels",
        page: square,
        shots: &[Shot {
            bg: "bg-day",
            cast: &[
                (8, Pose::Hit, Face::Disgust, 0.18, 0.58),
                (1, Pose::Open, Face::Love, 0.5, 0.58),
                (0, Pose::Wave, Face::Smug, 0.81, 0.58),
            ],
            talk: &[],
            sfx: None,
        }],
        words: &[
            (0, Over(0), "The plan for today"),
            (0, Over(1), "Me"),
            (0, Over(2), "A new idea"),
        ],
    },
    Starter {
        name: "Meme: a truth on the board",
        about: "Somebody says it as it is",
        page: square,
        shots: &[Shot {
            bg: "bg-board",
            cast: &[(3, Pose::Point, Face::Smug, 0.22, 0.6)],
            talk: &[],
            sfx: None,
        }],
        words: &[(0, Board, "Saving the file is also work")],
    },
    Starter {
        name: "Meme: four faces of one day",
        about: "The same person, worse and worse",
        page: faces,
        shots: &[
            Shot {
                bg: "#ffe08a",
                cast: &[(12, Pose::Wave, Face::Happy, 0.5, 1.6)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "#bfe3f5",
                cast: &[(12, Pose::Phone, Face::Aside, 0.5, 1.6)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "#d9c8f0",
                cast: &[(12, Pose::Hold, Face::Blank, 0.5, 1.6)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "#f6b8ae",
                cast: &[(12, Pose::Shrug, Face::Pain, 0.5, 1.6)],
                talk: &[],
                sfx: None,
            },
        ],
        words: &[
            (0, Bottom, "8:00"),
            (1, Bottom, "10:00"),
            (2, Bottom, "14:00"),
            (3, Bottom, "Monday"),
        ],
    },
    Starter {
        name: "Meme: expectations and reality",
        about: "Two pictures that do not agree",
        page: two,
        shots: &[
            Shot {
                bg: "bg-mountain",
                cast: &[(0, Pose::Hero, Face::Smug, 0.5, 0.7)],
                talk: &[],
                sfx: None,
            },
            Shot {
                bg: "bg-room",
                cast: &[(0, Pose::Sit, Face::Sleepy, 0.5, 0.7)],
                talk: &[],
                sfx: None,
            },
        ],
        words: &[(0, Top, "Expectations"), (1, Top, "Reality")],
    },
];

impl Starter {
    pub fn sort(&self) -> Sort {
        if self.name.starts_with("Meme") || self.name.starts_with("Post") {
            Sort::Meme
        } else {
            Sort::Comic
        }
    }

    pub fn project(&self, store: &Store) -> Project {
        let mut pr = Project::new(tr(self.name));
        let (mut p, rtl) = (self.page)();
        pr.rtl = rtl;
        let ids: Vec<u64> = crate::convert::reading_order(&p.panels, rtl)
            .iter()
            .map(|&i| p.panels[i].id)
            .collect();
        for (id, s) in ids.iter().zip(self.shots) {
            fill(&mut p, *id, s, store);
            if self.name.starts_with("Meme")
                && let Some(k) = p.panel_mut(*id)
            {
                k.objects_mut()
                    .filter(|o| matches!(o.kind, Kind::Character(_)))
                    .for_each(|o| o.name = SAMPLE.into());
            }
            if rtl && let Some(k) = p.panel_mut(*id) {
                // Manga is black and white.
                for o in k.objects_mut() {
                    if let Kind::Character(c) = &mut o.kind {
                        (c.outline, c.ink) = (true, true);
                    }
                }
            }
        }
        if self.name == "Cover" {
            let mut t = assets::sfx()[0].obj.clone();
            t.text.text = tr("YOUR TITLE").into();
            t.burst = false;
            let mut o = Object::new("Title", [p.w / 2.0, 52.0], [170.0, 44.0], Kind::Text(t));
            o.pop = Pop::Full;
            p.insert(Some(ids[0]), L_TEXT, o);
        }
        for (i, place, text) in self.words {
            let k = p.panel(ids[*i]).expect("panel");
            let r = k.bbox();
            let o = match place {
                Top | Bottom => meme_text(tr(text), p.open_part(r), *place == Top),
                Over(n) => label(
                    tr(text),
                    r,
                    k.objects()
                        .filter(|o| crate::aim::speaks(o))
                        .nth(*n)
                        .map(crate::aim::mouth),
                ),
                Middle | Board => {
                    let at = if *place == Board {
                        [r.x0 + r.w() * 0.62, r.y0 + r.h() * 0.31]
                    } else {
                        r.center()
                    };
                    let (w, h) = if *place == Board {
                        (r.w() * 0.62, r.h() * 0.32)
                    } else {
                        (r.w() * 0.88, r.h() * 0.72)
                    };
                    let mut o = caption(
                        tr(text),
                        at,
                        w,
                        h,
                        (r.w() * 0.15).min(h * 0.55),
                        Hold::Middle,
                    );
                    if let Kind::Text(t) = &mut o.kind {
                        (t.text.caps, t.text.font, t.outline_w) =
                            (false, "Comic Neue Bold".into(), 0.0);
                        t.text.color = if *place == Board {
                            [244, 247, 238]
                        } else {
                            [17; 3]
                        };
                        t.text.size_pt = t.fit.map_or(t.text.size_pt, |f| f.most_pt);
                    }
                    crate::app::refit(&mut o);
                    o
                }
            };
            p.insert(Some(ids[*i]), L_TEXT, o);
        }
        crate::aim::follow(&mut p);
        p.name = tr(&p.name).into();
        pr.pages = vec![p];
        pr
    }
}

fn fill(p: &mut Page, id: u64, s: &Shot, store: &Store) {
    let b = p.panel(id).expect("panel").bbox();
    let web = p.kind == PageKind::Webtoon;
    let tone = |t: ToneObj| Object::new("Screentone", b.center(), [b.w(), b.h()], Kind::Tone(t));
    match s.bg {
        "" => {}
        c if c.starts_with('#') => {
            let v = u32::from_str_radix(&c[1..], 16).expect("colour");
            p.panel_mut(id).expect("panel").fill = Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        "tone" => p.insert(
            Some(id),
            L_BG,
            tone(ToneObj {
                from: 0.05,
                to: 0.45,
                ..ToneObj::new(ToneKind::Dots)
            }),
        ),
        "focus" => p.insert(
            Some(id),
            L_BG,
            tone(ToneObj {
                from: 0.35,
                to: 0.5,
                ..ToneObj::new(ToneKind::Focus)
            }),
        ),
        bg => {
            let e = assets::upright(
                assets::catalogue()
                    .iter()
                    .find(|e| e.id == bg)
                    .expect("background"),
                [b.w(), b.h()],
            );
            if let Ok(a) = store.import(
                e.name,
                e.svg.clone().into_bytes(),
                crate::i18n::tr("Artwork built into Kadrino"),
                "Kadrino",
                "",
            ) {
                let i = ImageObj {
                    asset: a.id,
                    fill: true,
                    focus: a.focus,
                    zoom: 1.0,
                    tile: None,
                    recolor: Default::default(),
                    photo: Default::default(),
                    origin: None,
                    turn: 0.0,
                    shift: [0.0; 2],
                };
                p.insert(
                    Some(id),
                    L_BG,
                    Object::new(e.name, b.center(), [b.w(), b.h()], Kind::Image(i)),
                );
            }
        }
    }
    let mut who = vec![];
    for (n, pose, face, x, h) in s.cast {
        let mut c = if *n >= PET {
            assets::CharSpec {
                pet: Some(crate::pets::cast()[*n - PET].1.clone()),
                ..Default::default()
            }
        } else {
            assets::cast()[*n].1.clone()
        };
        (c.pose, c.face) = (*pose, *face);
        // Dark clothes would sink into a dark sky.
        c.rim = matches!(s.bg, "bg-night" | "bg-space");
        let (fw, fh) = assets::frame(&c);
        let h = b.h() * h * 1.12;
        // The feet go below the lower edge, so the character does not hang in the air.
        let drop = if *n >= PET { 0.0 } else { h * 0.12 };
        let mut o = Object::new(
            "Character",
            [b.x0 + b.w() * x, b.y1 + drop - h / 2.0],
            [h * fw / fh, h],
            Kind::Character(c),
        );
        // Taller than the panel means from the waist up.
        if h > b.h() * 1.2 && *n < PET {
            crate::aim::frame(&mut o, crate::aim::Shot::Bust, b);
        }
        who.push(o.id);
        p.insert(Some(id), L_COLOR, o);
    }
    let mut y = b.y0 + 4.0;
    for (i, (shape, text, by)) in s.talk.iter().enumerate() {
        let mut t = BubbleObj::new(*shape, tr(text));
        // The type grows with the panel, so that it does not get lost in a big one.
        // A post for the web is read on a phone, so its letters are big.
        let post = (p.w - crate::export::WEB_W).abs() < 0.01;
        t.text.size_pt *= if web {
            1.35
        } else if post {
            1.7
        } else {
            (p.w / 172.0).clamp(1.0, 1.25)
        };
        let mut size = crate::bubble::auto_size(&t);
        size[0] = size[0].min(b.w() * 0.9);
        if let Some(k) = by.filter(|_| shape.has_tail()) {
            t.tails.push(Tail {
                width: (size[0] * 0.14).clamp(2.5, 6.0),
                bend: 0.15,
                to: who[k],
                ..Tail::default()
            });
        }
        // The balloon stands on the side opposite to the speaker.
        // With two people the balloon hangs over the one who speaks.
        let (lo, hi) = (b.x0 + 4.0 + size[0] / 2.0, b.x1 - 4.0 - size[0] / 2.0);
        let x = match by {
            Some(k) if s.cast.len() > 1 => (b.x0 + b.w() * s.cast[*k].3).clamp(lo, hi.max(lo)),
            Some(k) if s.cast[*k].3 < 0.5 => hi,
            Some(_) => lo,
            None => {
                if i % 2 == 1 {
                    hi
                } else {
                    lo
                }
            }
        };
        // Words of a character look for a place away from the faces.
        let at = if by.is_some() {
            crate::aim::free_spot(p.panel(id).expect("panel"), size, by.map(|k| who[k]))
        } else {
            [x, y + size[1] / 2.0]
        };
        let mut o = Object::new("Balloon", at, size, Kind::Bubble(t));
        o.pop = Pop::Full;
        y += size[1] + 3.0;
        p.insert(Some(id), L_TEXT, o);
    }
    if let Some(n) = s.sfx {
        let f = &assets::sfx()[n];
        let k = (b.w() * 0.68 / f.size[0]).min(b.h() * 0.6 / f.size[1]);
        let mut o = Object::new(
            "Sound effect",
            b.center(),
            f.size,
            Kind::Text(f.obj.clone()),
        );
        o.scale(k);
        o.rot = f.rot;
        o.pop = Pop::Full;
        p.insert(Some(id), L_TEXT, o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_starter_passes_the_check() {
        let store = Store::default();
        for s in STARTERS {
            let pr = s.project(&store);
            assert_eq!(pr.pages[0].panels.len(), s.shots.len(), "{}", s.name);
            let bad = crate::export::check(&pr, &store);
            assert!(bad.is_empty(), "{}: {bad:?}", s.name);
        }
    }
}
