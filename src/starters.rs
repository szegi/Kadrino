//! Ready pages to start from: a layout, backgrounds, characters and balloons to replace.
use crate::assets::{self, Face, Pose};
use crate::i18n::tr;
use crate::layouts::{TEMPLATES, grid};
use crate::model::*;
use crate::render::Store;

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
}
use Place::{Bottom, Middle, Top};

use BubbleShape::{Caption, Cloud, Oval, Shout};

fn template(p: &mut Page, name: &str) {
    p.panels = TEMPLATES.iter().find(|t| t.name == name).expect("template").panels(p);
}

fn strip() -> (Page, bool) {
    let mut p = Page::print("Page 1", 210.0, 75.0);
    p.margin = 6.0;
    p.panels = grid(&p, 1, 3);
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
    p.panels = vec![Panel { border: Border::None, ..Panel::new(b.poly()) }];
    (p, false)
}

fn post() -> (Page, bool) {
    let mut p = Page::print("Post", 120.0, 150.0);
    p.margin = 5.0;
    p.panels = grid(&p, 1, 1);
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
    p.panels = vec![Panel { border: Border::None, ..Panel::new(p.trim().poly()) }];
    p
}

fn square() -> (Page, bool) {
    let mut p = web(91.44, 4.0);
    p.panels = vec![Panel { border: Border::None, ..Panel::new(p.trim().poly()) }];
    (p, false)
}

fn no_yes() -> (Page, bool) {
    let mut p = web(91.44, 3.0);
    p.panels = grid(&p, 2, 2);
    (p, false)
}

fn steps() -> (Page, bool) {
    let mut p = web(162.56, 3.0);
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

/// One of the two lines of a meme in the rectangle `r`.
pub fn meme_text(text: &str, r: Rect, top: bool) -> Object {
    let em = (r.h() * 0.11).min(r.w() * 0.095);
    let mut t = TextObj::plain(text);
    t.text = TextStyle { caps: true, font: "Titan One".into(), size_pt: em / crate::text::PT, color: [255; 3], line_h: 1.0, ..t.text };
    (t.outline, t.outline_w) = ([0; 3], em * 0.16);
    let mut o = Object::new("Meme text", r.center(), [r.w() * 0.94, em], Kind::Text(t));
    let gap = r.h() * 0.035;
    if let Kind::Text(t) = &o.kind
        && let Some(l) = crate::text::layout(&t.text, t.text.size_pt, &|_, _| r.w() * 0.94)
    {
        o.size[1] = l.tall().max(2.0);
    }
    o.pos[1] = if top { r.y0 + gap + o.size[1] / 2.0 } else { r.y1 - gap - o.size[1] / 2.0 };
    o
}

fn webtoon() -> (Page, bool) {
    let mut p = Page::webtoon("Episode 1", 430.0);
    let mut y = 12.0;
    for (h, gap) in [(70.0, 26.0), (90.0, 14.0), (80.0, 50.0), (100.0, 0.0)] {
        p.panels.push(Panel::new(Rect::new(4.0, y, 96.0, y + h).poly()));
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
            Shot { bg: "bg-office", cast: &[(10, Pose::Phone, Face::Happy, 0.7, 0.95)], talk: &[(Oval, "I have a great plan!", Some(0))], sfx: None },
            Shot { bg: "bg-office", cast: &[(9, Pose::Crossed, Face::Angry, 0.7, 0.95)], talk: &[(Oval, "What is it?", Some(0))], sfx: None },
            Shot { bg: "bg-sea", cast: &[(10, Pose::Jump, Face::Laugh, 0.68, 0.95)], talk: &[(Shout, "A holiday!", Some(0))], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "Talk",
        about: "Four equal A4 panels",
        page: talk,
        shots: &[
            Shot { bg: "bg-day", cast: &[(1, Pose::Wave, Face::Happy, 0.3, 0.7), (0, Pose::Stand, Face::Calm, 0.74, 0.7)], talk: &[(Oval, "Hi! I haven’t seen you for ages.", Some(0))], sfx: None },
            Shot { bg: "bg-day", cast: &[(0, Pose::Think, Face::Smug, 0.6, 0.78)], talk: &[(Cloud, "Does he know?", Some(0))], sfx: None },
            Shot { bg: "bg-room", cast: &[(1, Pose::Shrug, Face::Surprised, 0.6, 0.78)], talk: &[(Oval, "Is something wrong?", Some(0))], sfx: None },
            Shot { bg: "bg-room", cast: &[(1, Pose::Shock, Face::Scared, 0.26, 0.7), (0, Pose::Point, Face::Happy, 0.72, 0.7)], talk: &[(Oval, "Happy birthday!", Some(1))], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "Action",
        about: "A place, a clash and a punchline",
        page: action,
        shots: &[
            Shot { bg: "bg-night", cast: &[], talk: &[(Caption, "That night the city did not sleep.", None)], sfx: None },
            Shot { bg: "bg-corridor", cast: &[(5, Pose::Run, Face::Scared, 0.6, 0.8)], talk: &[(Shout, "Run for it!", Some(0))], sfx: None },
            Shot { bg: "bg-action", cast: &[], talk: &[], sfx: Some(0) },
            Shot { bg: "bg-night", cast: &[(4, Pose::Shock, Face::Angry, 0.22, 0.86), (0, Pose::Hero, Face::Smug, 0.76, 0.86)], talk: &[(Oval, "This is not over yet!", Some(0))], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "Manga page",
        about: "B5, read from the right, screentones",
        page: manga,
        shots: &[
            Shot { bg: "tone", cast: &[(6, Pose::Stand, Face::Surprised, 0.4, 0.78)], talk: &[(Oval, "Who’s there?", Some(0))], sfx: None },
            Shot { bg: "", cast: &[(11, Pose::Shrug, Face::Smug, 0.42, 0.78)], talk: &[(Oval, "Only me.", Some(0))], sfx: None },
            Shot { bg: "focus", cast: &[(6, Pose::Shock, Face::Love, 0.5, 0.92)], talk: &[(BubbleShape::Flash, "You’re back!", None)], sfx: None },
            Shot { bg: "", cast: &[(11, Pose::Think, Face::Calm, 0.6, 0.78)], talk: &[(Cloud, "She remembers me…", Some(0))], sfx: None },
            Shot { bg: "tone", cast: &[(6, Pose::Wave, Face::Happy, 0.6, 0.78)], talk: &[(Oval, "Come in!", Some(0))], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "Cover",
        about: "A title and a hero on a full page",
        page: cover,
        shots: &[Shot { bg: "bg-sunset", cast: &[(0, Pose::Hero, Face::Smug, 0.5, 0.66)], talk: &[], sfx: None }],
        words: &[],
    },
    Starter {
        name: "Webtoon episode",
        about: "A vertical strip for the phone",
        page: webtoon,
        shots: &[
            Shot { bg: "bg-mountain", cast: &[], talk: &[(Caption, "The third day of the journey.", None)], sfx: None },
            Shot { bg: "bg-forest", cast: &[(10, Pose::Stand, Face::Sleepy, 0.66, 0.8)], talk: &[(Cloud, "Where am I?", Some(0))], sfx: None },
            Shot { bg: "bg-forest", cast: &[(10, Pose::Shock, Face::Scared, 0.66, 0.8)], talk: &[(BubbleShape::Whisper, "Something is moving…", Some(0))], sfx: None },
            Shot { bg: "bg-castle", cast: &[(7, Pose::Wave, Face::Happy, 0.62, 0.8)], talk: &[(Oval, "Welcome home!", Some(0))], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "A lesson in pictures",
        about: "A process step by step, for school",
        page: talk,
        shots: &[
            Shot { bg: "bg-school", cast: &[(3, Pose::Point, Face::Happy, 0.7, 0.8)], talk: &[(Oval, "Where does rain come from?", Some(0))], sfx: None },
            Shot { bg: "bg-sea", cast: &[], talk: &[(Caption, "1. The sun warms the water and turns it into vapour.", None)], sfx: None },
            Shot { bg: "bg-mountain", cast: &[], talk: &[(Caption, "2. High up the vapour cools and forms clouds.", None)], sfx: None },
            Shot { bg: "bg-forest", cast: &[(1, Pose::Jump, Face::Laugh, 0.62, 0.72)], talk: &[(Caption, "3. Drops fall to the ground.", None)], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "Post for the web",
        about: "One upright 4:5 panel",
        page: post,
        shots: &[Shot { bg: "bg-day", cast: &[(12, Pose::Jump, Face::Laugh, 0.6, 0.72)], talk: &[(Shout, "It’s *Friday* at last!", Some(0))], sfx: None }],
        words: &[],
    },
    Starter {
        name: "Comic strip in four panels",
        about: "One row, as in a newspaper",
        page: four,
        shots: &[
            Shot { bg: "bg-room", cast: &[(1, Pose::Wave, Face::Happy, 0.4, 0.8)], talk: &[(Oval, "Sit!", Some(0))], sfx: None },
            Shot { bg: "bg-room", cast: &[(1, Pose::Point, Face::Angry, 0.4, 0.8)], talk: &[(Shout, "I said sit!", Some(0))], sfx: None },
            Shot { bg: "bg-room", cast: &[(1, Pose::Shrug, Face::Sad, 0.4, 0.8)], talk: &[(Oval, "Please?", Some(0))], sfx: None },
            Shot { bg: "bg-room", cast: &[(1, Pose::Shock, Face::Surprised, 0.4, 0.8)], talk: &[(Caption, "The dog wants it in writing.", None)], sfx: None },
        ],
        words: &[],
    },
    Starter {
        name: "Meme: a picture with captions",
        about: "Paste your own picture with Ctrl+V",
        page: square,
        shots: &[Shot { bg: "bg-room", cast: &[(9, Pose::Shock, Face::Scared, 0.5, 0.86)], talk: &[], sfx: None }],
        words: &[(0, Top, "When you save the file"), (0, Bottom, "and it is not the right one")],
    },
    Starter {
        name: "Meme: no and yes",
        about: "One thing rejected, the other approved",
        page: no_yes,
        shots: &[
            Shot { bg: "", cast: &[(10, Pose::Crossed, Face::Angry, 0.5, 1.25)], talk: &[], sfx: None },
            Shot { bg: "", cast: &[], talk: &[], sfx: None },
            Shot { bg: "", cast: &[(10, Pose::Point, Face::Happy, 0.45, 1.25)], talk: &[], sfx: None },
            Shot { bg: "", cast: &[], talk: &[], sfx: None },
        ],
        words: &[(1, Middle, "Homework on Friday"), (3, Middle, "Homework on Sunday at ten in the evening")],
    },
    Starter {
        name: "Meme: more and more",
        about: "Four steps, each one sillier",
        page: steps,
        shots: &[
            Shot { bg: "", cast: &[], talk: &[], sfx: None },
            Shot { bg: "bg-room", cast: &[(2, Pose::Stand, Face::Calm, 0.5, 1.5)], talk: &[], sfx: None },
            Shot { bg: "", cast: &[], talk: &[], sfx: None },
            Shot { bg: "bg-sunset", cast: &[(2, Pose::Think, Face::Smug, 0.5, 1.5)], talk: &[], sfx: None },
            Shot { bg: "", cast: &[], talk: &[], sfx: None },
            Shot { bg: "bg-action", cast: &[(2, Pose::Hero, Face::Laugh, 0.5, 1.5)], talk: &[], sfx: None },
            Shot { bg: "", cast: &[], talk: &[], sfx: None },
            Shot { bg: "bg-space", cast: &[(2, Pose::Fly, Face::Love, 0.5, 1.5)], talk: &[], sfx: None },
        ],
        words: &[(0, Middle, "I read the manual"), (2, Middle, "I ask a friend"), (4, Middle, "I click everything"), (6, Middle, "I become the manual")],
    },
    Starter {
        name: "Meme: expectations and reality",
        about: "Two pictures that do not agree",
        page: two,
        shots: &[
            Shot { bg: "bg-mountain", cast: &[(0, Pose::Hero, Face::Smug, 0.5, 0.9)], talk: &[], sfx: None },
            Shot { bg: "bg-room", cast: &[(0, Pose::Sit, Face::Sleepy, 0.5, 0.9)], talk: &[], sfx: None },
        ],
        words: &[(0, Top, "Expectations"), (1, Top, "Reality")],
    },
];

impl Starter {
    pub fn project(&self, store: &Store) -> Project {
        let mut pr = Project::new(tr(self.name));
        let (mut p, rtl) = (self.page)();
        pr.rtl = rtl;
        let ids: Vec<u64> = crate::convert::reading_order(&p.panels, rtl).iter().map(|&i| p.panels[i].id).collect();
        for (id, s) in ids.iter().zip(self.shots) {
            fill(&mut p, *id, s, store);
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
            let r = p.panel(ids[*i]).expect("panel").bbox();
            let mut o = meme_text(tr(text), r, *place == Top);
            if *place == Middle
                && let Kind::Text(t) = &mut o.kind
            {
                (t.text.caps, t.text.color, t.outline_w) = (false, [17; 3], 0.0);
                (t.text.font, t.text.size_pt) = ("Comic Neue Bold".into(), r.w().min(r.h() * 1.4) * 0.115 / crate::text::PT);
                o.size[0] = r.w() * 0.86;
                if let Some(l) = crate::text::layout(&t.text, t.text.size_pt, &|_, _| r.w() * 0.86) {
                    o.size[1] = l.tall().max(2.0);
                }
                o.pos = r.center();
            }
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
        "tone" => p.insert(Some(id), L_BG, tone(ToneObj { from: 0.05, to: 0.45, ..ToneObj::new(ToneKind::Dots) })),
        "focus" => p.insert(Some(id), L_BG, tone(ToneObj { from: 0.35, to: 0.5, ..ToneObj::new(ToneKind::Focus) })),
        bg => {
            let e = assets::catalogue().iter().find(|e| e.id == bg).expect("background");
            if let Ok(a) = store.import(e.name, e.svg.clone().into_bytes(), crate::i18n::tr("Artwork built into Kadrino"), "Kadrino", "") {
                let i = ImageObj { asset: a.id, fill: true, focus: a.focus, zoom: 1.0, tile: None, recolor: Default::default(), photo: Default::default(), origin: None, turn: 0.0, shift: [0.0; 2] };
                p.insert(Some(id), L_BG, Object::new(e.name, b.center(), [b.w(), b.h()], Kind::Image(i)));
            }
        }
    }
    let mut who = vec![];
    for (n, pose, face, x, h) in s.cast {
        let c = assets::CharSpec { pose: *pose, face: *face, ..assets::cast()[*n].1.clone() };
        let h = b.h() * h * 1.12;
        // The feet go below the lower edge, so the character does not hang in the air.
        let mut o = Object::new("Character", [b.x0 + b.w() * x, b.y1 + h * 0.12 - h / 2.0], [h / 2.0, h], Kind::Character(c));
        // Taller than the panel means from the waist up.
        if h > b.h() * 1.2 {
            crate::aim::frame(&mut o, crate::aim::Shot::Bust, b);
        }
        who.push(o.id);
        p.insert(Some(id), L_COLOR, o);
    }
    let mut y = b.y0 + 4.0;
    for (i, (shape, text, by)) in s.talk.iter().enumerate() {
        let mut t = BubbleObj::new(*shape, tr(text));
        // The type grows with the panel, so that it does not get lost in a big one.
        t.text.size_pt *= if web { 1.35 } else { (b.w() / 85.0).clamp(1.0, 1.4) };
        let mut size = crate::bubble::auto_size(&t);
        size[0] = size[0].min(b.w() * 0.9);
        if let Some(k) = by.filter(|_| shape.has_tail()) {
            t.tails.push(Tail { width: (size[0] * 0.14).clamp(2.5, 6.0), bend: 0.15, to: who[k], ..Tail::default() });
        }
        // The balloon stands on the side opposite to the speaker.
        // With two people the balloon hangs over the one who speaks.
        let (lo, hi) = (b.x0 + 4.0 + size[0] / 2.0, b.x1 - 4.0 - size[0] / 2.0);
        let x = match by {
            Some(k) if s.cast.len() > 1 => (b.x0 + b.w() * s.cast[*k].3).clamp(lo, hi.max(lo)),
            Some(k) if s.cast[*k].3 < 0.5 => hi,
            Some(_) => lo,
            None => if i % 2 == 1 { hi } else { lo },
        };
        let mut o = Object::new("Balloon", [x, y + size[1] / 2.0], size, Kind::Bubble(t));
        o.pop = Pop::Full;
        y += size[1] + 3.0;
        p.insert(Some(id), L_TEXT, o);
    }
    if let Some(n) = s.sfx {
        let f = &assets::sfx()[n];
        let k = (b.w() * 0.85 / f.size[0]).min(b.h() * 0.7 / f.size[1]);
        let mut o = Object::new("Sound effect", b.center(), f.size, Kind::Text(f.obj.clone()));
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
