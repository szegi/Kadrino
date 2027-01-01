//! Greys of printed manga: every colour of a drawing becomes black dots on white, and the
//! darker it is, the bigger they are. The dots lie in one grid for the whole drawing, whatever
//! turned or scaled its parts.
use crate::assets::hex;
use crate::model::{BLACK, Rgb, WHITE};
use resvg::tiny_skia::{PathSegment, Transform};
use resvg::usvg::{FillRule, Group, LineCap, LineJoin, Node, Options, Path, Tree};
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};

/// How many different greys there are.
const LEVELS: usize = 11;

/// What a colour becomes in print.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tone {
    Ink,
    Paper,
    Dots(usize),
}

pub(crate) fn light(c: Rgb) -> f32 {
    (c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11) / 255.0
}

/// The part of the paper covered with ink. Skin and other light colours stay white, as in manga.
fn cover(c: Rgb) -> f32 {
    ((0.78 - light(c)) * 1.0 + 0.04).clamp(0.0, 1.0)
}

pub(crate) fn tone(c: Rgb, ink: Rgb) -> Tone {
    let dark = cover(c);
    if c == ink || dark > 0.68 {
        Tone::Ink
    } else if dark < 0.05 {
        Tone::Paper
    } else {
        Tone::Dots(((dark * LEVELS as f32).round() as usize).clamp(1, LEVELS - 1))
    }
}

/// Whether the point of a grid with dots `pitch` apart is black, for a picture made of pixels.
pub(crate) fn black(c: Rgb, x: f32, y: f32, pitch: f32) -> bool {
    let dark = cover(c);
    if dark > 0.68 || dark < 0.05 {
        return dark > 0.5;
    }
    let s = pitch * std::f32::consts::SQRT_2;
    let (u, v) = (x / s * std::f32::consts::TAU, y / s * std::f32::consts::TAU);
    // A hill on every dot: black where it rises above the light.
    (2.0 + u.cos() * v.cos() * 2.0) / 4.0 > 1.0 - dark
}

struct Draw {
    out: String,
    id: String,
    n: usize,
    pitch: f32,
    ink: Rgb,
    used: [bool; LEVELS],
}

fn d_of(p: &resvg::tiny_skia::Path) -> String {
    let mut d = String::new();
    for s in p.segments() {
        let _ = match s {
            PathSegment::MoveTo(p) => write!(d, "M{:.3} {:.3}", p.x, p.y),
            PathSegment::LineTo(p) => write!(d, "L{:.3} {:.3}", p.x, p.y),
            PathSegment::QuadTo(a, p) => write!(d, "Q{:.3} {:.3} {:.3} {:.3}", a.x, a.y, p.x, p.y),
            PathSegment::CubicTo(a, b, p) => write!(
                d,
                "C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                a.x, a.y, b.x, b.y, p.x, p.y
            ),
            PathSegment::Close => write!(d, "Z"),
        };
    }
    d
}

impl Draw {
    fn dots(&self, i: usize) -> String {
        format!("dots{i}-{:.0}-{}", self.pitch * 1000.0, &hex(self.ink)[1..])
    }

    fn paint(&mut self, c: Rgb) -> String {
        match tone(c, self.ink) {
            Tone::Ink => hex(self.ink),
            Tone::Paper => hex(WHITE),
            Tone::Dots(i) => {
                self.used[i] = true;
                format!("url(#{})", self.dots(i))
            }
        }
    }

    fn path(&mut self, p: &Path) {
        let t = p.abs_transform();
        let Some(path) = p.data().clone().transform(t).filter(|_| p.is_visible()) else {
            return;
        };
        let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
        let d = d_of(&path);
        if let Some(f) = p.fill()
            && let Some(c) = crate::sketch::plain(f.paint())
        {
            let c = self.paint(c);
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="{c}" fill-opacity="{:.3}"{}/>"##,
                f.opacity().get(),
                if f.rule() == FillRule::EvenOdd {
                    r##" fill-rule="evenodd""##
                } else {
                    ""
                }
            );
        }
        if let Some(s) = p.stroke()
            && let Some(c) = crate::sketch::plain(s.paint())
        {
            let w = s.width().get() * scale;
            // Dots would tear a thin line to pieces.
            let c = match tone(c, self.ink) {
                Tone::Dots(_) if w < self.pitch * 1.65 => {
                    hex(if light(c) < 0.38 { self.ink } else { WHITE })
                }
                _ => self.paint(c),
            };
            let dash = s.dasharray().map_or(String::new(), |d| {
                let d: Vec<String> = d.iter().map(|v| format!("{:.3}", v * scale)).collect();
                format!(r##" stroke-dasharray="{}""##, d.join(" "))
            });
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-opacity="{:.3}" stroke-width="{w:.4}" stroke-linecap="{}" stroke-linejoin="{}"{dash}/>"##,
                s.opacity().get(),
                match s.linecap() {
                    LineCap::Butt => "butt",
                    LineCap::Round => "round",
                    LineCap::Square => "square",
                },
                if matches!(s.linejoin(), LineJoin::Round) {
                    "round"
                } else {
                    "miter"
                }
            );
        }
    }

    fn clip(g: &Group, t: Transform, d: &mut String) {
        for n in g.children() {
            match n {
                Node::Path(p) => {
                    if let Some(p) = p.data().clone().transform(t.pre_concat(p.abs_transform())) {
                        *d += &d_of(&p);
                    }
                }
                Node::Group(g) => Self::clip(g, t, d),
                _ => {}
            }
        }
    }

    fn group(&mut self, g: &Group) {
        let mut open = String::new();
        if g.opacity().get() < 0.999 {
            let _ = write!(open, r##" opacity="{:.3}""##, g.opacity().get());
        }
        if let Some(c) = g.clip_path() {
            let mut d = String::new();
            Self::clip(
                c.root(),
                g.abs_transform().pre_concat(c.transform()),
                &mut d,
            );
            self.n += 1;
            let id = format!("{}-{}", self.id, self.n);
            let _ = write!(
                self.out,
                r##"<clipPath id="{id}"><path d="{}"/></clipPath>"##,
                if d.is_empty() { "M0 0" } else { &d }
            );
            let _ = write!(open, r##" clip-path="url(#{id})""##);
        }
        if !open.is_empty() {
            let _ = write!(self.out, "<g{open}>");
        }
        for n in g.children() {
            match n {
                Node::Group(g) => self.group(g),
                Node::Path(p) => self.path(p),
                Node::Text(t) => self.group(t.flattened()),
                Node::Image(_) => {}
            }
        }
        if !open.is_empty() {
            self.out.push_str("</g>");
        }
    }

    /// The grids themselves. Two dots in a square tile make lines at 45 degrees.
    fn grids(&self) -> String {
        let s = self.pitch * std::f32::consts::SQRT_2;
        let mut o = String::new();
        for i in (0..LEVELS).filter(|i| self.used[*i]) {
            let dark = i as f32 / LEVELS as f32;
            // Dots of the dark half have grown together, and what is left are white ones.
            let (ground, dot, part) = if dark > 0.5 {
                (self.ink, WHITE, 1.0 - dark)
            } else {
                (WHITE, self.ink, dark)
            };
            let r = self.pitch * (part / std::f32::consts::PI).sqrt();
            let _ = write!(
                o,
                r##"<pattern id="{}" patternUnits="userSpaceOnUse" width="{s:.4}" height="{s:.4}"><rect width="{s:.4}" height="{s:.4}" fill="{}"/><g fill="{}">"##,
                self.dots(i),
                hex(ground),
                hex(dot)
            );
            for c in [[0.0, 0.0], [s, 0.0], [0.0, s], [s, s], [s / 2.0, s / 2.0]] {
                let _ = write!(
                    o,
                    r##"<circle cx="{:.4}" cy="{:.4}" r="{r:.4}"/>"##,
                    c[0], c[1]
                );
            }
            o.push_str("</g></pattern>");
        }
        o
    }
}

/// The drawing printed with dots `pitch` apart. Photos inside it are left out.
pub(crate) fn toned(t: &Tree, pitch: f32, ink: Rgb, id: &str) -> String {
    let mut d = Draw {
        out: String::new(),
        id: id.into(),
        n: 0,
        pitch,
        ink,
        used: [false; LEVELS],
    };
    d.group(t.root());
    d.grids() + &d.out
}

/// The same for a piece of SVG.
pub(crate) fn toned_part(svg: &str, pitch: f32, ink: Rgb) -> Option<String> {
    let mut h = DefaultHasher::new();
    svg.hash(&mut h);
    let whole = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">{svg}</svg>"##
    );
    let t = Tree::from_str(&whole, &Options::default()).ok()?;
    Some(toned(&t, pitch, ink, &format!("t{:x}", h.finish())))
}

/// A picture made of pixels printed with dots, big enough for the dots to be round.
pub(crate) fn toned_picture(img: &image::DynamicImage, pitch: f32) -> image::RgbaImage {
    let most = img.width().max(img.height()).max(1) as f32;
    let k = (9.0 / pitch.max(0.01)).clamp(1.0, (2400.0 / most).max(1.0));
    let big = img
        .resize(
            (img.width() as f32 * k) as u32,
            (img.height() as f32 * k) as u32,
            image::imageops::FilterType::Triangle,
        )
        .to_rgba8();
    let mut out = big;
    for (x, y, p) in out.enumerate_pixels_mut() {
        let c = [p[0], p[1], p[2]];
        let c = if black(c, x as f32, y as f32, pitch * k) {
            BLACK
        } else {
            WHITE
        };
        (p[0], p[1], p[2]) = (c[0], c[1], c[2]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_colours_get_more_ink_than_light_ones() {
        let part = |c: Rgb| {
            let svg = format!(r##"<rect width="40" height="40" fill="{}"/>"##, hex(c));
            let d = toned_part(&svg, 2.0, BLACK).unwrap();
            let whole = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40">{d}</svg>"##
            );
            let t = Tree::from_str(&whole, &Options::default()).unwrap();
            let mut p = resvg::tiny_skia::Pixmap::new(200, 200).unwrap();
            resvg::render(&t, Transform::from_scale(5.0, 5.0), &mut p.as_mut());
            p.pixels()
                .iter()
                .map(|c| 255.0 - c.red() as f32)
                .sum::<f32>()
                / 255.0
                / 4e4
        };
        let v: Vec<f32> = [200u8, 150, 100, 60, 0].map(|g| part([g; 3])).into();
        assert!(v.windows(2).all(|w| w[1] > w[0] + 0.04), "{v:?}");
        assert!(
            v[0] < 0.01 && v[4] > 0.9 && (v[1] - 0.23).abs() < 0.08,
            "{v:?}"
        );
    }
}
