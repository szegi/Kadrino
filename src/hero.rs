//! Hero cards: a character with a name, outfits, faces, powers and a story, kept for every comic.
//! A card is also a page made of ordinary objects, so it can be changed like any other.
use crate::assets::{CharSpec, Face, frame};
use crate::i18n::tr;
use crate::model::*;
use crate::text;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Power {
    pub name: String,
    /// 1..=5
    pub level: u8,
}

impl Default for Power {
    fn default() -> Self {
        Power {
            name: String::new(),
            level: 3,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hero {
    pub name: String,
    /// A short line under the name.
    pub motto: String,
    pub about: String,
    pub look: CharSpec,
    /// Other clothes of the same character.
    pub outfits: Vec<(String, CharSpec)>,
    /// Faces shown on the card.
    pub faces: Vec<Face>,
    pub powers: Vec<Power>,
    /// Looks from before changes of the card, by which characters drawn earlier are known.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub past: Vec<CharSpec>,
}

/// Most of each on one card.
pub const POWERS: usize = 6;
pub const FACES: usize = 4;
pub const OUTFITS: usize = 4;

/// The look alone: characters that differ only in the pose and mood wear the same.
fn bare(c: &CharSpec) -> CharSpec {
    let mut c = CharSpec::default().posed_as(c);
    if let Some(p) = &mut c.pet {
        p.stance = crate::pets::Stance::Sit;
    }
    c
}

impl Hero {
    pub fn new(name: &str, look: CharSpec) -> Hero {
        Hero {
            name: name.into(),
            look,
            faces: vec![Face::Happy, Face::Angry, Face::Surprised, Face::Sad],
            ..Hero::default()
        }
    }

    /// Number 0 is the main look, the next ones are the outfits.
    pub fn wearing(&self, i: usize) -> &CharSpec {
        i.checked_sub(1)
            .and_then(|i| self.outfits.get(i))
            .map_or(&self.look, |o| &o.1)
    }

    /// Which of the looks the character on a page has.
    pub fn worn(&self, c: &CharSpec) -> Option<usize> {
        let c = bare(c);
        (0..=self.outfits.len()).find(|i| bare(self.wearing(*i)) == c)
    }

    /// Whether it looked like this before its card was changed.
    pub fn wore(&self, c: &CharSpec) -> bool {
        self.past.contains(&bare(c))
    }

    /// Remembers the looks of the card before a change.
    pub fn remember(&mut self, before: &Hero) {
        for i in 0..=before.outfits.len() {
            let c = bare(before.wearing(i));
            if self.worn(&c).is_none() && !self.past.contains(&c) {
                self.past.push(c);
            }
        }
        // The oldest ones go first.
        let many = self.past.len().saturating_sub(40);
        self.past.drain(..many);
    }

    /// A name for the next outfit that no other one has.
    pub fn next_outfit(&self) -> String {
        (self.outfits.len() + 2..)
            .map(|n| crate::i18n::tf("Outfit {n}", &[&n]))
            .find(|n| self.outfits.iter().all(|o| o.0 != *n))
            .unwrap_or_default()
    }

    /// Repairs what a file changed by hand may hold.
    pub fn mend(&mut self) {
        self.powers
            .iter_mut()
            .for_each(|p| p.level = p.level.clamp(1, 5));
        for c in std::iter::once(&mut self.look).chain(self.outfits.iter_mut().map(|o| &mut o.1)) {
            if let Some(f) = &mut c.free {
                f.mend();
            }
        }
    }

    /// The card as a page of the same size as this one, so that the whole comic prints alike.
    pub fn page_like(&self, like: &Page) -> Page {
        let mut p = self.page();
        let w = if like.spread { like.w / 2.0 } else { like.w };
        let k = (w / p.w).min(like.h / p.h);
        let by = [(w - p.w * k) / 2.0, (like.h - p.h * k) / 2.0];
        for o in &mut p.objects {
            o.scale(k);
            o.pos = [o.pos[0] * k + by[0], o.pos[1] * k + by[1]];
        }
        p.margin *= k;
        (p.w, p.h, p.bleed) = (w, like.h, like.bleed);
        p
    }

    /// The card as a page of a comic, 120 by 168 mm.
    pub fn page(&self) -> Page {
        let (w, h, edge) = (120.0, 168.0, 6.0);
        let name = match self.name.trim() {
            "" => tr("Hero card"),
            n => n,
        };
        let mut p = Page::print(name, w, h);
        p.margin = edge;
        p.panels.clear();
        let (main, second) = colours(&self.look);
        let dark = main.map(|v| (v as f32 * 0.42) as u8);
        p.bg = mix(main, WHITE, 0.8);

        // The name across the top on a dark strip that reaches the edges of the paper.
        let line = self.motto.trim();
        let top = if line.is_empty() { 24.0 } else { 31.0 };
        let mut strip = panel(Rect::new(-3.0, -3.0, w + 3.0, top));
        (strip.border, strip.fill) = (Border::None, Some(dark));
        p.panels.push(strip);
        put(
            &mut p,
            name,
            "Bangers",
            44.0,
            Rect::new(edge, 4.0, w - edge, 21.0),
            mix(second, WHITE, 0.55),
            Align::Center,
        );
        if !line.is_empty() {
            put(
                &mut p,
                line,
                "Comic Neue Bold",
                12.0,
                Rect::new(edge, 21.5, w - edge, 28.5),
                WHITE,
                Align::Center,
            );
        }

        // From the bottom: the story and the row of faces.
        let mut low = h - edge;
        let about = self.about.trim();
        if !about.is_empty() {
            let mut st = style(about, "Comic Neue Bold", 11.0, BLACK, Align::Center);
            let room = w - 2.0 * edge - 7.0;
            st.size_pt = text::biggest_cut(&st, 11.0, room, 34.0);
            let tall = text::layout_in(&st, st.size_pt, room).map_or(20.0, |l| l.tall());
            let r = Rect::new(edge, low - tall - 6.0, w - edge, low);
            let mut k = panel(r);
            k.radius = 2.0;
            p.panels.push(k);
            put(
                &mut p,
                about,
                "Comic Neue Bold",
                st.size_pt,
                Rect::new(r.x0 + 3.5, r.y0 + 3.0, r.x1 - 3.5, r.y1 - 3.0),
                BLACK,
                Align::Center,
            );
            low = r.y0 - 4.0;
        }
        let human = self.look.pet.as_ref().is_none_or(|p| p.human);
        let n = self.faces.len().min(FACES);
        if n > 0 {
            let gap = 3.0;
            let side = (w - 2.0 * edge - gap * (n - 1) as f32) / n as f32;
            let r = Rect::new(edge, low - 24.0, w - edge, low);
            for (i, f) in self.faces.iter().take(n).enumerate() {
                let x = r.x0 + i as f32 * (side + gap);
                let c = CharSpec {
                    face: *f,
                    pose: crate::assets::Pose::Stand,
                    free: None,
                    view: crate::assets::View::Front,
                    ..self.look.clone()
                };
                let mut k = panel(Rect::new(x, r.y0, x + side, r.y1));
                k.fill = Some(mix(if i % 2 == 0 { second } else { main }, WHITE, 0.55));
                let b = k.bbox();
                let mut o = figure(&c, b.center(), 60.0);
                crate::aim::frame(&mut o, crate::aim::Shot::Face, b);
                k.layer_mut(L_COLOR).objects.push(o);
                p.panels.push(k);
            }
            low = r.y0 - 4.0;
        }

        // The rest: the hero on the left, powers and outfits on the right.
        let powers: Vec<&Power> = self
            .powers
            .iter()
            .filter(|p| !p.name.trim().is_empty())
            .take(POWERS)
            .collect();
        let wear = self.outfits.len().min(OUTFITS);
        let high = top + 5.0;
        let alone = powers.is_empty() && wear == 0;
        let split = if alone { w - edge } else { 60.0 };
        let mut k = panel(Rect::new(edge, high, split, low));
        k.fill = Some(mix(second, WHITE, 0.45));
        let b = k.bbox();
        k.layer_mut(L_BG).objects.push(Object::new(
            "Screentone",
            b.center(),
            [b.w(), b.h()],
            Kind::Tone(ToneObj {
                from: 0.0,
                to: 0.4,
                pitch: 2.6,
                color: mix(main, WHITE, 0.25),
                ..ToneObj::new(ToneKind::Dots)
            }),
        ));
        let mut o = figure(&self.look, b.center(), 100.0);
        // Hands may leave the frame at the top, the feet stand on its lower edge.
        o.scale(
            (b.w() * if human { 1.15 } else { 0.92 } / o.size[0]).min(b.h() * 0.96 / o.size[1]),
        );
        o.pos = [b.center()[0], b.y1 - 2.0 - o.size[1] / 2.0];
        o.pop = Pop::Full;
        k.layer_mut(L_COLOR).objects.push(o);
        p.panels.push(k);
        if alone {
            return p;
        }
        let (x0, x1, mut y) = (split + 5.0, w - edge, high);
        let title = |p: &mut Page, y: &mut f32, s: &str| {
            put(
                p,
                s,
                "Bangers",
                17.0,
                Rect::new(x0, *y, x1, *y + 6.5),
                dark,
                Align::Left,
            );
            *y += 7.5;
        };
        // Outfits take the lower part, powers what is left above.
        let shelf = if wear == 0 {
            0.0
        } else if powers.is_empty() {
            low - high
        } else {
            (low - high) * 0.44
        };
        if !powers.is_empty() {
            title(&mut p, &mut y, tr("Powers"));
            let room = low - shelf - y - if wear > 0 { 3.0 } else { 0.0 };
            let step = (room / powers.len() as f32).min(13.0);
            for q in powers {
                let words = step * 0.56;
                put(
                    &mut p,
                    q.name.trim(),
                    "Comic Neue Bold",
                    11.0,
                    Rect::new(x0, y, x1, y + words),
                    BLACK,
                    Align::Left,
                );
                let bar = Rect::new(x0, y + words + 0.3, x1, y + step * 0.86);
                for (from, to, c) in [
                    (0, q.level.min(5), main),
                    (q.level.min(5), 5, mix(main, WHITE, 0.72)),
                ] {
                    if to > from {
                        p.objects.push(pips(bar, from, to, c));
                    }
                }
                y += step;
            }
            y = low - shelf;
        }
        if wear > 0 {
            title(&mut p, &mut y, tr("Outfits"));
            let gap = 2.5;
            let cols = if wear > 2 && powers_wide(low - y) {
                2
            } else {
                wear
            };
            let rows = wear.div_ceil(cols);
            let cell = [
                (x1 - x0 - gap * (cols - 1) as f32) / cols as f32,
                (low - y - gap * (rows - 1) as f32) / rows as f32,
            ];
            for (i, (name, c)) in self.outfits.iter().take(wear).enumerate() {
                let (a, b) = (
                    x0 + (i % cols) as f32 * (cell[0] + gap),
                    y + (i / cols) as f32 * (cell[1] + gap),
                );
                let words = if name.trim().is_empty() { 0.0 } else { 4.5 };
                let mut k = panel(Rect::new(a, b, a + cell[0], b + cell[1] - words));
                k.fill = Some(mix(colours(c).0, WHITE, 0.7));
                let r = k.bbox();
                let mut o = figure(c, r.center(), 60.0);
                o.scale((r.w() * 0.96 / o.size[0]).min(r.h() * 0.94 / o.size[1]));
                o.pos = [r.center()[0], r.center()[1] + r.h() * 0.01];
                k.layer_mut(L_COLOR).objects.push(o);
                p.panels.push(k);
                if words > 0.0 {
                    let r = Rect::new(a, b + cell[1] - words + 0.4, a + cell[0], b + cell[1]);
                    put(
                        &mut p,
                        name.trim(),
                        "Comic Neue Bold",
                        8.5,
                        r,
                        BLACK,
                        Align::Center,
                    );
                }
            }
        }
        p
    }
}

/// A tall room holds two rows of outfits.
fn powers_wide(h: f32) -> bool {
    h > 60.0
}

/// Two colours of the card, taken from the clothes or the fur.
fn colours(c: &CharSpec) -> (Rgb, Rgb) {
    let bright = |c: Rgb| c.iter().map(|v| *v as u32).sum::<u32>();
    // White or black clothes would make a card without colour.
    let well = |c: Rgb| {
        let (lo, hi) = (*c.iter().min().unwrap(), *c.iter().max().unwrap());
        hi - lo > 40 && (120..700).contains(&bright(c))
    };
    let all = match &c.pet {
        Some(p) if !p.human => vec![p.fur, p.extra_color],
        _ => vec![c.top, c.bottom, c.hair_color],
    };
    let mut good = all.into_iter().filter(|c| well(*c));
    let main = good.next().unwrap_or([60, 104, 176]);
    (main, good.next().unwrap_or([244, 190, 70]))
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k).round() as u8)
}

fn panel(r: Rect) -> Panel {
    Panel::new(r.poly())
}

/// A character with its middle at a point; `h` is the height of the usual drawing area.
fn figure(c: &CharSpec, at: P, h: f32) -> Object {
    let (a, b) = frame(c);
    let k = h / crate::assets::CHAR_H;
    Object::new("Character", at, [a * k, b * k], Kind::Character(c.clone()))
}

fn style(words: &str, font: &str, pt: f32, color: Rgb, align: Align) -> TextStyle {
    TextStyle {
        color,
        align,
        caps: false,
        ..TextStyle::new(words, font, pt)
    }
}

/// Words as big as the room allows, in its middle; a long text starts at the top.
fn put(p: &mut Page, words: &str, font: &str, most: f32, r: Rect, color: Rgb, align: Align) {
    let mut st = style(words, font, most, color, align);
    st.size_pt = text::biggest_cut(&st, most, r.w(), r.h());
    let Some(l) = text::layout_in(&st, st.size_pt, r.w()) else {
        return;
    };
    let size = [r.w(), l.tall().max(1.0)];
    p.objects.push(Object::new(
        "Text",
        r.center(),
        size,
        Kind::Text(TextObj {
            text: st,
            ..TextObj::plain("")
        }),
    ));
}

/// Slanted marks of the level of a power, from number `from` to `to` out of five.
fn pips(r: Rect, from: u8, to: u8, color: Rgb) -> Object {
    let step = r.w() / 5.0;
    let lean = r.h() * 0.35;
    let x = |i: f32| r.x0 + step * i;
    let all = Rect::new(x(from as f32), r.y0, x(to as f32), r.y1);
    let area = (from..to)
        .map(|i| {
            let (a, b) = (x(i as f32), x(i as f32 + 1.0) - lean - 0.9);
            [[a + lean, r.y0], [b + lean, r.y0], [b, r.y1], [a, r.y1]]
                .map(|q| {
                    [
                        (q[0] - all.center()[0]) / all.w(),
                        (q[1] - all.center()[1]) / all.h(),
                    ]
                })
                .to_vec()
        })
        .collect();
    Object::new(
        "Drawing",
        all.center(),
        [all.w(), all.h()],
        Kind::Stroke(StrokeObj {
            area,
            color,
            sharp: true,
            ..StrokeObj::default()
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::cast;

    pub fn full() -> Hero {
        let look = cast()[0].1.clone();
        Hero {
            motto: "Never late for tea".into(),
            about: "Found a key in the park and opened a door that was not there. ".repeat(4),
            outfits: (1..5)
                .map(|i| (format!("Outfit {i}"), cast()[i].1.clone()))
                .collect(),
            powers: (0..7)
                .map(|i| Power {
                    name: format!("A quite long name of power {i}"),
                    level: i % 5 + 1,
                })
                .collect(),
            ..Hero::new("Captain Marmalade", look)
        }
    }

    #[test]
    fn every_card_fits_its_page() {
        let store = crate::render::Store::default();
        let f = full();
        let none = Hero::new("", cast()[1].1.clone());
        let pet = CharSpec {
            pet: Some(crate::pets::cast()[0].1.clone()),
            ..CharSpec::default()
        };
        for h in [
            Hero {
                powers: vec![],
                ..f.clone()
            },
            Hero {
                outfits: vec![],
                ..f.clone()
            },
            Hero {
                about: String::new(),
                faces: vec![],
                ..f.clone()
            },
            Hero {
                look: pet,
                ..f.clone()
            },
            Hero {
                faces: vec![],
                ..none.clone()
            },
            none,
            f,
        ] {
            let p = h.page();
            for k in &p.panels[1..] {
                let (b, s) = (k.bbox(), p.safe());
                assert!(b.w() > 8.0 && b.h() > 8.0, "{b:?}");
                assert!(b.x0 > s.x0 - 0.1 && b.x1 < s.x1 + 0.1 && b.y1 < s.y1 + 0.1);
                for q in p.panels.iter().filter(|q| q.id != k.id) {
                    let c = q.bbox();
                    assert!(!b.grow(-0.1).intersects(&c), "{b:?} {c:?}");
                }
            }
            for o in &p.objects {
                assert!(o.pos[1] + o.size[1] / 2.0 < p.h - 5.0, "{:?}", o.pos);
            }
            assert!(store.render(&p, p.trim(), 2.0, true).is_ok());
        }
    }

    #[test]
    fn a_hero_knows_its_clothes_in_any_pose() {
        let h = full();
        let mut c = h.outfits[2].1.clone();
        c.pose = crate::assets::Pose::Jump;
        c.face = Face::Cry;
        c = crate::pose::pull(&c, crate::pose::Joint::Head, [60.0, -150.0], false);
        assert_eq!(h.worn(&c), Some(3));
        c.top = [1, 2, 3];
        assert_eq!(h.worn(&c), None);
        // After a change of the card the one drawn earlier is still the same hero.
        let was = h.outfits[2].1.clone();
        let mut new = h.clone();
        new.outfits[2].1.top = [1, 2, 3];
        new.remember(&h);
        assert!(new.worn(&was).is_none() && new.wore(&was) && !new.wore(&c));
        assert_eq!(new.past.len(), 1);
        assert_eq!(h.wearing(9), &h.look);
    }
}
