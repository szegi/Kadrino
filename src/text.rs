//! Fonts, shaping and line breaking. Letters are turned into curves, which
//! makes the screen, PNG and PDF look identical.
use crate::model::{Align, P, STRONG, TextStyle};
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use rustybuzz::{Face, UnicodeBuffer};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

pub const PT: f32 = 25.4 / 72.0;
pub const POLISH: &str = "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ";

/// One typeface; several files, because Fontsource splits characters into subsets.
type Files = Arc<Vec<Arc<Vec<u8>>>>;

/// The pieces of a line in the order they are drawn. Without letters written from right to
/// left it is the line itself.
fn by_direction(run: &str) -> Vec<(&str, Option<rustybuzz::Direction>)> {
    use rustybuzz::Direction::{LeftToRight, RightToLeft};
    use unicode_bidi::{BidiClass, BidiInfo, bidi_class};
    if !(run.chars()).any(|c| matches!(bidi_class(c), BidiClass::R | BidiClass::AL)) {
        return vec![(run, None)];
    }
    let all = BidiInfo::new(run, None);
    let mut parts = vec![];
    for p in &all.paragraphs {
        let (levels, runs) = all.visual_runs(p, p.range.clone());
        for r in runs {
            let d = if levels[r.start].is_rtl() {
                RightToLeft
            } else {
                LeftToRight
            };
            parts.push((&run[r], Some(d)));
        }
    }
    parts
}

fn registry() -> &'static RwLock<BTreeMap<String, Files>> {
    static R: OnceLock<RwLock<BTreeMap<String, Files>>> = OnceLock::new();
    R.get_or_init(|| {
        let mut m = BTreeMap::new();
        for (name, data) in BUNDLED {
            m.insert(name.to_string(), Arc::new(vec![Arc::new(data.to_vec())]));
        }
        RwLock::new(m)
    })
}

macro_rules! font {
    ($n:literal, $f:literal) => {
        ($n, include_bytes!(concat!("../assets/fonts/", $f)) as &[u8])
    };
}

pub const BUNDLED: &[(&str, &[u8])] = &[
    font!("Comic Neue", "ComicNeue-Regular.ttf"),
    font!("Comic Neue Bold", "ComicNeue-Bold.ttf"),
    font!("Comic Neue Italic", "ComicNeue-Italic.ttf"),
    font!("Comic Neue Bold Italic", "ComicNeue-BoldItalic.ttf"),
    font!("Bangers", "Bangers-Regular.ttf"),
    font!("Kalam", "Kalam-Regular.ttf"),
    font!("Kalam Bold", "Kalam-Bold.ttf"),
    font!("Patrick Hand", "PatrickHand-Regular.ttf"),
    font!("Titan One", "TitanOne-Regular.ttf"),
    font!("Sigmar One", "SigmarOne-Regular.ttf"),
    font!("Anton", "Anton-Regular.ttf"),
];

/// Emoji in one colour, from the set that comes with egui (Noto Emoji, SIL OFL).
fn emoji() -> Option<&'static Arc<Vec<u8>>> {
    static E: OnceLock<Option<Arc<Vec<u8>>>> = OnceLock::new();
    E.get_or_init(|| {
        egui::FontDefinitions::default()
            .font_data
            .get("NotoEmoji-Regular")
            .map(|f| Arc::new((*f.font).as_ref().to_vec()))
    })
    .as_ref()
}

/// Marks that only join or colour emoji and have no shape of their own.
fn unseen(c: char) -> bool {
    matches!(
        c,
        '\u{FE0E}' | '\u{FE0F}' | '\u{200D}' | '\u{1F3FB}'..='\u{1F3FF}'
    )
}

pub fn font_names() -> Vec<String> {
    registry().read().unwrap().keys().cloned().collect()
}

pub fn has_font(name: &str) -> bool {
    registry().read().unwrap().contains_key(name)
}

/// Registers a downloaded font; rejects files that cannot be read.
pub fn add_font(name: &str, files: Vec<Vec<u8>>) -> bool {
    if files.is_empty() || files.iter().any(|f| Face::from_slice(f, 0).is_none()) {
        return false;
    }
    registry().write().unwrap().insert(
        name.into(),
        Arc::new(files.into_iter().map(Arc::new).collect()),
    );
    true
}

pub fn font_files(name: &str) -> Option<Files> {
    registry().read().unwrap().get(name).cloned()
}

/// Characters of `text` that the typeface cannot draw.
pub fn missing_glyphs(font: &str, text: &str) -> String {
    let Some(files) = font_files(font) else {
        return text.into();
    };
    let faces: Vec<Face> = files
        .iter()
        .chain(emoji())
        .filter_map(|f| Face::from_slice(f, 0))
        .collect();
    text.chars()
        .filter(|c| {
            !c.is_whitespace() && !unseen(*c) && !faces.iter().any(|f| f.glyph_index(*c).is_some())
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    M(P),
    L(P),
    Q(P, P),
    C(P, P, P),
    Z,
}

pub fn map(cmds: &mut [Cmd], f: impl Fn(P) -> P) {
    for c in cmds {
        *c = match *c {
            Cmd::M(a) => Cmd::M(f(a)),
            Cmd::L(a) => Cmd::L(f(a)),
            Cmd::Q(a, b) => Cmd::Q(f(a), f(b)),
            Cmd::C(a, b, d) => Cmd::C(f(a), f(b), f(d)),
            Cmd::Z => Cmd::Z,
        }
    }
}

pub fn to_d(cmds: &[Cmd]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(cmds.len() * 16);
    for c in cmds {
        let _ = match c {
            Cmd::M(a) => write!(s, "M{:.3} {:.3}", a[0], a[1]),
            Cmd::L(a) => write!(s, "L{:.3} {:.3}", a[0], a[1]),
            Cmd::Q(a, b) => write!(s, "Q{:.3} {:.3} {:.3} {:.3}", a[0], a[1], b[0], b[1]),
            Cmd::C(a, b, d) => {
                write!(
                    s,
                    "C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                    a[0], a[1], b[0], b[1], d[0], d[1]
                )
            }
            Cmd::Z => write!(s, "Z"),
        };
    }
    s
}

/// Contours of one glyph as ranges of commands, each with its corners and signed area.
fn rings(c: &[Cmd]) -> Vec<(std::ops::Range<usize>, Vec<P>, f32)> {
    let mut all: Vec<(std::ops::Range<usize>, Vec<P>, f32)> = vec![];
    for (i, x) in c.iter().enumerate() {
        if matches!(x, Cmd::M(_)) {
            all.push((i..i, vec![], 0.0));
        }
        let Some(r) = all.last_mut() else { continue };
        r.0.end = i + 1;
        match *x {
            Cmd::M(a) | Cmd::L(a) | Cmd::Q(_, a) | Cmd::C(_, _, a) => r.1.push(a),
            Cmd::Z => {}
        }
    }
    for r in &mut all {
        r.2 = (0..r.1.len())
            .map(|i| (r.1[i], r.1[(i + 1) % r.1.len()]))
            .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
            .sum::<f32>()
            / 2.0;
    }
    all
}

/// Contours that run like a hole although they stick out of the letter.
fn stray(c: &[Cmd]) -> Vec<std::ops::Range<usize>> {
    let all = rings(c);
    let Some(main) = all
        .iter()
        .map(|r| r.2)
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
    else {
        return vec![];
    };
    let solid: Vec<&Vec<P>> = all
        .iter()
        .filter(|r| r.2 * main > 0.0)
        .map(|r| &r.1)
        .collect();
    all.iter()
        .filter(|r| {
            r.2 * main < 0.0
                && r.1
                    .iter()
                    .filter(|p| !solid.iter().any(|s| crate::geom::contains(s, **p)))
                    .count()
                    * 4
                    > r.1.len()
        })
        .map(|r| r.0.clone())
        .collect()
}

/// Some fonts draw the tail of "ę" the other way round, and where it meets the letter there is a hole.
fn mend(c: &mut [Cmd]) {
    for r in stray(c) {
        let part = &mut c[r];
        let mut pts = vec![];
        for x in part.iter() {
            match *x {
                Cmd::M(a) | Cmd::L(a) | Cmd::Q(_, a) | Cmd::C(_, _, a) => pts.push(a),
                Cmd::Z => {}
            }
        }
        let n = pts.len();
        let mut new = vec![Cmd::M(pts[n - 1])];
        for (i, x) in part[1..n].iter().enumerate().rev() {
            new.push(match *x {
                Cmd::Q(a, _) => Cmd::Q(a, pts[i]),
                Cmd::C(a, b, _) => Cmd::C(b, a, pts[i]),
                _ => Cmd::L(pts[i]),
            });
        }
        part[..n].copy_from_slice(&new);
    }
}

struct Pen<'a> {
    out: &'a mut Vec<Cmd>,
    k: f32,
    o: P,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> P {
        [self.o[0] + x * self.k, self.o[1] - y * self.k]
    }
}

impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.out.push(Cmd::M(self.p(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.out.push(Cmd::L(self.p(x, y)));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.out.push(Cmd::Q(self.p(a, b), self.p(x, y)));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.out
            .push(Cmd::C(self.p(a, b), self.p(c, d), self.p(x, y)));
    }
    fn close(&mut self) {
        self.out.push(Cmd::Z);
    }
}

pub struct Fonts {
    main: Files,
    fallback: Files,
    /// Typeface of emphasized words. Without one, ordinary letters get a slant.
    strong: Option<Files>,
    /// Spacing between letters as a part of the type size.
    gap: f32,
    /// Typefaces of single words and their sizes compared with the rest.
    words: Vec<(Files, f32)>,
    /// How unevenly the letters stand (0 to 1) and the number of the draw.
    pub wild: (f32, u32),
}

/// A stronger weight of the typeface.
fn heavier(name: &str) -> String {
    match name {
        "Comic Neue Bold" | "Comic Neue Italic" => "Comic Neue Bold Italic".into(),
        n => format!("{n} Bold"),
    }
}

impl Fonts {
    pub fn get(name: &str) -> Self {
        let r = registry().read().unwrap();
        let fallback = r["Comic Neue Bold"].clone();
        Fonts {
            main: r.get(name).cloned().unwrap_or_else(|| fallback.clone()),
            fallback,
            strong: r.get(&heavier(name)).cloned(),
            gap: 0.0,
            words: vec![],
            wild: (0.0, 0),
        }
    }

    pub fn of(st: &TextStyle) -> Self {
        let main = Self::get(&st.font);
        let words = crate::words::parse(&st.text)
            .1
            .into_iter()
            .map(|f| {
                (
                    font_files(&f.font).unwrap_or_else(|| main.fallback.clone()),
                    f.scale,
                )
            })
            .collect();
        Fonts {
            gap: if st.spacing.is_finite() {
                st.spacing.clamp(-0.1, 1.0)
            } else {
                0.0
            },
            words,
            ..main
        }
    }

    /// Lines with bigger words stand further apart.
    fn tallest(&self) -> f32 {
        1.0 + (self.words.iter().map(|w| w.1).fold(1.0, f32::max) - 1.0) * 0.95
    }

    /// Draws a line from point (0, 0) on the baseline; returns its width in mm.
    pub fn line(&self, text: &str, size_mm: f32, out: Option<&mut Vec<Cmd>>) -> f32 {
        self.run(text, size_mm, out, None)
    }

    /// The same with the start, middle and width of every letter.
    pub fn glyphs(
        &self,
        text: &str,
        size_mm: f32,
        out: &mut Vec<Cmd>,
        marks: &mut Vec<(usize, f32, f32)>,
    ) -> f32 {
        self.run(text, size_mm, Some(out), Some(marks))
    }

    fn run(
        &self,
        text: &str,
        size_mm: f32,
        mut out: Option<&mut Vec<Cmd>>,
        mut marks: Option<&mut Vec<(usize, f32, f32)>>,
    ) -> f32 {
        let faces: Vec<Face> = self
            .main
            .iter()
            .chain(self.fallback.iter())
            .chain(emoji())
            .filter_map(|f| Face::from_slice(f, 0))
            .collect();
        let plain = faces.len();
        // Spaces in the emoji set are very wide.
        let icons = if emoji().is_some() { plain - 1 } else { plain };
        let bold: Vec<Face> = self
            .strong
            .iter()
            .flat_map(|f| f.iter())
            .filter_map(|f| Face::from_slice(f, 0))
            .collect();
        let other: Vec<(Vec<Face>, f32)> = self
            .words
            .iter()
            .map(|(f, k)| {
                (
                    f.iter().filter_map(|f| Face::from_slice(f, 0)).collect(),
                    *k,
                )
            })
            .collect();
        // Spaced-out letters must not stick together into ligatures.
        let features = if self.gap == 0.0 {
            vec![]
        } else {
            ["liga", "clig"]
                .iter()
                .filter_map(|t| format!("-{t}").parse().ok())
                .collect::<Vec<rustybuzz::Feature>>()
        };
        let mut x = 0.0;
        let mut run = String::new();
        // A run has one typeface: a number in `faces` or `bold`, or in the word's own typeface.
        let mut cur = (0, None);
        let mut strong = false;
        let mut word: Option<usize> = None;
        let mut count = 0u32;
        let mut flush = |run: &mut String,
                         (fi, own): (usize, Option<usize>),
                         strong: bool,
                         word: Option<usize>,
                         x: &mut f32| {
            if run.is_empty() {
                return;
            }
            let face = if let Some(o) = own {
                &other[o].0[fi]
            } else if fi < plain {
                &faces[fi]
            } else {
                &bold[fi - plain]
            };
            let slant = if bold.is_empty() || word.is_some() {
                0.22
            } else {
                0.0
            };
            // The space after a bigger word is bigger too.
            let k = size_mm * own.or(word).map_or(1.0, |w| other[w].1) / face.units_per_em() as f32;
            let shaped: Vec<_> = (by_direction(run).into_iter())
                .map(|(part, back)| {
                    let mut b = UnicodeBuffer::new();
                    b.push_str(part);
                    b.guess_segment_properties();
                    if let Some(d) = back {
                        b.set_direction(d);
                    }
                    rustybuzz::shape(face, &features, b)
                })
                .collect();
            let glyphs =
                (shaped.iter()).flat_map(|g| g.glyph_infos().iter().zip(g.glyph_positions()));
            for (i, p) in glyphs {
                if let Some(out) = out.as_deref_mut() {
                    let o = [*x + p.x_offset as f32 * k, -p.y_offset as f32 * k];
                    let from = out.len();
                    face.outline_glyph(GlyphId(i.glyph_id as u16), &mut Pen { out, k, o });
                    mend(&mut out[from..]);
                    if let Some(m) = marks.as_deref_mut().filter(|_| out.len() > from) {
                        let wide = p.x_advance as f32 * k;
                        // A mark over a letter has no width of its own and goes with the letter.
                        if wide > 0.0 || m.is_empty() {
                            m.push((from, *x + wide / 2.0, wide));
                        }
                    }
                    if strong && slant > 0.0 {
                        map(&mut out[from..], |p| [p[0] - p[1] * slant, p[1]]);
                    }
                    if self.wild.0 > 0.0 && out.len() > from {
                        count += 1;
                        let n = |k: u32| {
                            (crate::geom::noise(
                                count * 4 + k,
                                self.wild.1.wrapping_add(text.len() as u32),
                            ) - 0.5)
                                * 2.0
                                * self.wild.0
                        };
                        let (turn, grow, up) = (
                            (n(0) * 0.2).sin_cos(),
                            1.0 + n(1) * 0.16,
                            n(2) * size_mm * 0.1,
                        );
                        let mid = [*x + p.x_advance as f32 * k / 2.0, -size_mm * 0.35];
                        map(&mut out[from..], |p| {
                            let q = [(p[0] - mid[0]) * grow, (p[1] - mid[1]) * grow];
                            [
                                mid[0] + q[0] * turn.1 - q[1] * turn.0,
                                mid[1] + q[0] * turn.0 + q[1] * turn.1 + up,
                            ]
                        });
                    }
                }
                *x += p.x_advance as f32 * k
                    + if p.x_advance != 0 {
                        self.gap * size_mm
                    } else {
                        0.0
                    };
            }
            run.clear();
        };
        for c in text.chars() {
            if STRONG.contains(&c) {
                flush(&mut run, cur, strong, word, &mut x);
                strong = c == STRONG[0];
                continue;
            }
            if crate::words::is_mark(c) {
                flush(&mut run, cur, strong, word, &mut x);
                word = crate::words::number(c).filter(|w| *w < other.len());
                continue;
            }
            if unseen(c) {
                continue;
            }
            let has = |f: &Face| f.glyph_index(c).is_some();
            let fi = if c.is_whitespace() {
                if cur == (icons, None) { (0, None) } else { cur }
            } else if let Some((w, i)) =
                word.and_then(|w| Some((w, other[w].0.iter().position(has)?)))
            {
                (i, Some(w))
            } else {
                (
                    strong
                        .then(|| bold.iter().position(has).map(|i| i + plain))
                        .flatten()
                        .or_else(|| faces.iter().position(has))
                        .unwrap_or(0),
                    None,
                )
            };
            if fi != cur {
                flush(&mut run, cur, strong, word, &mut x);
                cur = fi;
            }
            run.push(c);
        }
        flush(&mut run, cur, strong, word, &mut x);
        // There is no space after the last letter, otherwise the line would stand off-centre.
        if x > 0.0 { x - self.gap * size_mm } else { x }
    }

    /// Height of capitals as a fraction of the type size.
    pub fn cap_height(&self) -> f32 {
        Face::from_slice(&self.main[0], 0)
            .and_then(|f| Some(f.capital_height()? as f32 / f.units_per_em() as f32))
            .filter(|c| (0.3..1.2).contains(c))
            .unwrap_or(0.7)
    }
}

pub struct Layout {
    pub lines: Vec<(String, f32)>,
    pub line_h: f32,
    pub size_mm: f32,
    /// See `TextStyle::arc`.
    pub arc: f32,
}

/// The greatest bend: how many radians the longest line takes.
const FULL_ARC: f32 = 2.2;

impl Layout {
    /// Places a point of straight text on the arc; `mid` is the height of the line's middle.
    /// Every line runs along its own circle, so the letters keep their shape.
    pub fn bend(&self, p: P, mid: f32) -> P {
        let (w, a) = (self.width(), self.arc.clamp(-1.0, 1.0) * FULL_ARC);
        if w < 0.1 || a.abs() < 0.02 {
            return p;
        }
        let up = a.signum();
        // A rainbow has its centre below. The inner lines of a tall text stay away from it.
        let r = (w / a.abs()).max(self.height() / 2.0 + w * 0.4);
        let t = p[0] / (r - up * mid);
        let sag = r * (1.0 - (w / 2.0 / r).min(1.6).cos());
        let far = r - up * p[1];
        [far * t.sin(), up * (r - far * t.cos() - sag / 2.0)]
    }

    /// Corners and middles of the lines after bending: line edges at a few places.
    pub fn frame(&self) -> Vec<P> {
        let top = -self.height() / 2.0;
        // The letters themselves are lower than the line.
        let pad = (self.line_h - self.size_mm * 0.8).max(0.0) / 2.0;
        self.lines
            .iter()
            .enumerate()
            .flat_map(|(i, l)| {
                let y = top + i as f32 * self.line_h;
                [y + pad, y + self.line_h - pad]
                    .into_iter()
                    .flat_map(move |y| {
                        (0..=8).map(move |k| {
                            (
                                [l.1 * (k as f32 / 8.0 - 0.5), y],
                                top + (i as f32 + 0.5) * self.line_h,
                            )
                        })
                    })
            })
            .map(|(p, mid)| self.bend(p, mid))
            .collect()
    }

    /// Height of the drawn text, also when bent.
    pub fn tall(&self) -> f32 {
        if self.arc == 0.0 {
            self.height()
        } else {
            self.height().max(crate::geom::bbox(&self.frame()).h())
        }
    }
    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.line_h
    }
    pub fn width(&self) -> f32 {
        self.lines.iter().map(|l| l.1).fold(0.0, f32::max)
    }
    /// Curves of a text centred around (0, 0).
    pub fn paths(&self, fonts: &Fonts, align: Align, box_w: f32) -> Vec<Cmd> {
        let mut all = vec![];
        let cap = fonts.cap_height() * self.size_mm;
        let top = -self.height() / 2.0;
        let box_w = if self.arc == 0.0 { box_w } else { self.width() };
        for (i, (t, w)) in self.lines.iter().enumerate() {
            let x = match align {
                Align::Left => -box_w / 2.0,
                Align::Center => -w / 2.0,
                Align::Right => box_w / 2.0 - w,
            };
            let y = top + (i as f32 + 0.5) * self.line_h + cap / 2.0;
            let mut c = vec![];
            fonts.line(t, self.size_mm, Some(&mut c));
            let mid = top + (i as f32 + 0.5) * self.line_h;
            map(&mut c, |p| self.bend([p[0] + x, p[1] + y], mid));
            all.extend(c);
        }
        all
    }
}

/// Breaks the text into lines. `width_at(y0, y1)` gives the width available for a line
/// lying between y0 and y1 (relative to the centre). None when the text does not fit.
pub fn layout(st: &TextStyle, size_pt: f32, width_at: &dyn Fn(f32, f32) -> f32) -> Option<Layout> {
    layout_of(st, size_pt, width_at, 60)
}

/// In a column of one width the number of lines comes out by itself.
fn column(st: &TextStyle, size_pt: f32, w: f32) -> Option<Layout> {
    layout_of(st, size_pt, &|_, _| w, 0)
}

/// Tries `tries` numbers of lines, or takes as many as it needs with zero.
fn layout_of(
    st: &TextStyle,
    size_pt: f32,
    width_at: &dyn Fn(f32, f32) -> f32,
    tries: usize,
) -> Option<Layout> {
    let fonts = Fonts::of(st);
    let size_mm = size_pt * PT;
    let line_h = size_mm * st.line_h * fonts.tallest();
    let arc = if st.arc.is_finite() && !st.vertical {
        st.arc
    } else {
        0.0
    };
    let text = st.flow();
    let space =
        fonts.line("a a", size_mm, None) - fonts.line("aa", size_mm, None) + fonts.gap * size_mm;
    let paras: Vec<Vec<(&str, f32)>> = text
        .lines()
        .map(|l| {
            l.split_whitespace()
                .map(|w| (w, fonts.line(w, size_mm, None)))
                .collect()
        })
        .collect();
    if paras.is_empty() {
        return Some(Layout {
            lines: vec![],
            line_h,
            size_mm,
            arc,
        });
    }
    let range = if tries == 0 {
        1_000_000..1_000_001
    } else {
        paras.len()..paras.len() + tries
    };
    'n: for n in range {
        let top = -(n as f32) * line_h / 2.0;
        let mut lines: Vec<(String, f32)> = vec![];
        for para in &paras {
            let mut cur = String::new();
            let mut cw = 0.0;
            for (w, ww) in para {
                let avail =
                    |i: usize| width_at(top + i as f32 * line_h, top + (i + 1) as f32 * line_h);
                if !cur.is_empty() && cw + space + ww > avail(lines.len()) {
                    lines.push((std::mem::take(&mut cur), cw));
                    cw = 0.0;
                }
                if lines.len() >= n || (cur.is_empty() && *ww > avail(lines.len())) {
                    continue 'n;
                }
                if !cur.is_empty() {
                    cur.push(' ');
                    cw += space;
                }
                cur.push_str(w);
                cw += ww;
            }
            lines.push((cur, cw));
        }
        if lines.len() <= n {
            even(&mut lines, &paras, space, &|i| {
                width_at(top + i as f32 * line_h, top + (i + 1) as f32 * line_h)
            });
            return Some(Layout {
                lines,
                line_h,
                size_mm,
                arc,
            });
        }
    }
    None
}

/// Moves words between the lines, without adding any, so that the lines fill their
/// room evenly and no short word is left alone at an end.
fn even(
    lines: &mut Vec<(String, f32)>,
    paras: &[Vec<(&str, f32)>],
    space: f32,
    room: &dyn Fn(usize) -> f32,
) {
    // Long texts read better as a plain column.
    if lines.len() < 2 || lines.len() > 8 || paras.iter().any(|p| p.len() > 60) {
        return;
    }
    let mut out = vec![];
    let mut from = 0;
    for para in paras {
        let words: usize = para.len();
        // How many of the lines belong to this paragraph.
        let (mut n, mut seen) = (0, 0);
        while from + n < lines.len() && (seen < words || n == 0) {
            seen += lines[from + n].0.split_whitespace().count();
            n += 1;
        }
        let mut sum = vec![0.0f32];
        para.iter().for_each(|w| sum.push(sum[sum.len() - 1] + w.1));
        let wide = |a: usize, b: usize| sum[b] - sum[a] + space * (b - a).saturating_sub(1) as f32;
        let widest = (0..n)
            .map(|i| room(from + i))
            .fold(1.0, f32::max)
            .min(sum[words].max(1.0));
        let short = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).count() == 1;
        let cost = |i: usize, a: usize, b: usize| {
            let (w, r) = (wide(a, b), room(from + i));
            if w > r {
                return f32::MAX;
            }
            // In a very wide room only the lengths of the lines matter.
            let r = r.min(widest);
            ((r - w) / r).max(0.0).powi(2)
                + if b < words && short(para[b - 1].0) {
                    0.15
                } else {
                    0.0
                }
        };
        // best[i][b]: the first b words on the first i lines.
        let mut best = vec![vec![(f32::MAX, 0usize); words + 1]; n + 1];
        best[0][0].0 = 0.0;
        for i in 0..n {
            for a in 0..=words {
                if best[i][a].0 == f32::MAX {
                    continue;
                }
                for b in a + 1..=words {
                    let c = cost(i, a, b);
                    if c == f32::MAX {
                        break;
                    }
                    let c = c + best[i][a].0;
                    if c < best[i + 1][b].0 {
                        best[i + 1][b] = (c, a);
                    }
                }
            }
        }
        if words == 0 || best[n][words].0 == f32::MAX {
            out.extend(lines[from..from + n].iter().cloned());
        } else {
            let (mut cuts, mut b) = (vec![words], words);
            for i in (1..=n).rev() {
                b = best[i][b].1;
                cuts.push(b);
            }
            cuts.reverse();
            out.extend(cuts.windows(2).map(|c| {
                (
                    para[c[0]..c[1]]
                        .iter()
                        .map(|w| w.0)
                        .collect::<Vec<_>>()
                        .join(" "),
                    wide(c[0], c[1]),
                )
            }));
        }
        from += n;
    }
    if out.len() == lines.len() {
        *lines = out;
    }
}

/// The biggest letters, not above `most`, whose text fits the width whole and the height.
pub fn biggest(st: &TextStyle, most: f32, w: f32, h: f32) -> f32 {
    let mut pt = most;
    for _ in 0..24 {
        if column(st, pt, w).is_some_and(|l| l.tall() <= h) {
            return pt;
        }
        pt *= 0.95;
    }
    pt
}

/// The same for any text: words wider than the column are cut.
pub fn biggest_cut(st: &TextStyle, most: f32, w: f32, h: f32) -> f32 {
    let mut pt = most;
    for _ in 0..24 {
        if layout_in(st, pt, w).is_some_and(|l| l.tall() <= h) {
            break;
        }
        pt *= 0.95;
    }
    pt
}

/// A layout in the given width that always succeeds: a word wider than that is cut,
/// best after a sign such as a dash.
pub fn layout_in(st: &TextStyle, size_pt: f32, w: f32) -> Option<Layout> {
    if let Some(l) = column(st, size_pt, w) {
        return Some(l);
    }
    let fonts = Fonts::of(st);
    let long = |s: &str| {
        fonts.line(
            &if st.caps { s.to_uppercase() } else { s.into() },
            size_pt * PT,
            None,
        ) > w * 0.98
    };
    let mut text = String::new();
    for part in st.text.split_inclusive(char::is_whitespace) {
        let word = part.trim_end();
        if word.contains(['{', '}', '*']) || !long(word) {
            text.push_str(part);
            continue;
        }
        let mut piece = String::new();
        for c in word.chars() {
            piece.push(c);
            if piece.chars().count() > 1 && long(&piece) {
                let at = piece[..piece.len() - c.len_utf8()]
                    .rfind(['-', '_', '.', '/', '@'])
                    .map_or(piece.len() - c.len_utf8(), |i| i + 1);
                text.push_str(&piece[..at]);
                text.push(' ');
                piece = piece[at..].into();
            }
        }
        text.push_str(&piece);
        text.push_str(&part[word.len()..]);
    }
    let cut = TextStyle { text, ..st.clone() };
    column(&cut, size_pt, w).or_else(|| column(st, size_pt, f32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_words_beside_hebrew_keep_their_order() {
        let parts = by_direction("abc");
        assert!(parts.len() == 1 && parts[0].1.is_none());
        let parts = by_direction("\u{5d0}\u{5d1} Zażółć");
        let latin = parts.iter().find(|p| p.0.contains("Zażółć")).unwrap();
        assert_eq!(latin.1, Some(rustybuzz::Direction::LeftToRight));
        assert!(parts.len() > 1);
    }

    #[test]
    fn polish_letters_have_no_accidental_holes() {
        for (font, _) in BUNDLED {
            for c in "ąćęłńóśźżĄĆĘŁŃÓŚŹŻaeQ8%".chars() {
                let mut out = vec![];
                Fonts::get(font).line(&c.to_string(), 10.0, Some(&mut out));
                assert!(stray(&out).is_empty(), "{font} {c}");
            }
        }
    }

    #[test]
    fn emoji_have_shapes() {
        assert!(emoji().is_some());
        assert_eq!(missing_glyphs("Bangers", "XD 😂 ❤️ 👍🏽"), "");
        let shape = |s: &str| {
            let mut v = vec![];
            Fonts::get("Bangers").line(s, 10.0, Some(&mut v));
            to_d(&v)
        };
        assert_ne!(shape("😂"), shape("🔥"));
        assert_eq!(shape("❤️"), shape("❤"));
    }

    #[test]
    fn words_in_another_font_and_an_arc_change_the_drawing() {
        let st = |t: &str| TextStyle {
            caps: false,
            ..TextStyle::new(t, "Comic Neue", 12.0)
        };
        let lay = |s: &TextStyle| layout(s, 12.0, &|_, _| 1e6).unwrap();
        let (a, b, c) = (
            lay(&st("oh boom oh")),
            lay(&st("oh {Bangers: boom} oh")),
            lay(&st("oh {Bangers 200%: boom} oh")),
        );
        assert!((a.width() - b.width()).abs() > 0.1 && c.width() > b.width() + 5.0);
        assert_eq!(a.line_h, b.line_h);
        assert!(c.line_h > b.line_h * 1.5);
        assert_eq!(st("oh {Bangers: *boom*} oh").letters(), "oh boom oh");
        assert_eq!(
            st("oh {Bangers: boom} oh").fonts(),
            ["Comic Neue", "Bangers"]
        );
        // Capitals do not spoil the name of the font.
        assert_eq!(
            TextStyle {
                caps: true,
                ..st("oh {Bangers: boom} oh")
            }
            .letters(),
            "OH BOOM OH"
        );
        let up = lay(&TextStyle {
            arc: 1.0,
            ..st("a long line of text")
        });
        let e = [up.width() / 2.0, 0.0];
        assert!(
            up.bend([0.0, 0.0], 0.0)[1] < 0.0
                && up.bend(e, 0.0)[1] > up.bend([0.0, 0.0], 0.0)[1] + 2.0
        );
        let down = lay(&TextStyle {
            arc: -1.0,
            ..st("a long line of text")
        });
        assert!((down.bend(e, 0.0)[1] + up.bend(e, 0.0)[1]).abs() < 1e-3);
        assert!(up.tall() > up.height() * 1.5);
    }

    #[test]
    fn bundled_fonts_have_polish_letters() {
        for (n, _) in BUNDLED {
            assert_eq!(missing_glyphs(n, POLISH), "", "{n}");
        }
    }

    #[test]
    fn wrapping_respects_width_and_keeps_words() {
        let st = TextStyle::new(
            "The quick brown fox żółć jumps over a lazy dog",
            "Comic Neue Bold",
            10.0,
        );
        let l = layout(&st, 10.0, &|_, _| 35.0).unwrap();
        assert!(l.lines.len() > 1 && l.width() <= 35.0);
        let joined: Vec<String> = l.lines.iter().map(|x| x.0.clone()).collect();
        assert_eq!(joined.join(" "), st.shown());
        assert!(layout(&st, 10.0, &|_, _| 4.0).is_none());
    }

    #[test]
    fn vertical_text_puts_one_letter_in_a_line() {
        let mut st = TextStyle::new("Bar żur", "Comic Neue Bold", 10.0);
        let wide = layout(&st, 10.0, &|_, _| 100.0).unwrap();
        st.vertical = true;
        let l = layout(&st, 10.0, &|_, _| 100.0).unwrap();
        assert_eq!(
            l.lines.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["B", "A", "R", "", "Ż", "U", "R"]
        );
        assert!(l.width() < wide.width() / 3.0 && l.height() > wide.height() * 6.0);
    }

    #[test]
    fn stars_make_one_word_strong_and_stray_stars_stay() {
        let st = |t: &str| TextStyle {
            caps: false,
            ..TextStyle::new(t, "Comic Neue", 12.0)
        };
        assert_eq!(st("This *is* it").letters(), "This is it");
        assert_eq!(
            st("2 * 3 * 4, a*b*c i ***").letters(),
            "2 * 3 * 4, a*b*c i ***"
        );
        let l = |t: &str| layout(&st(t), 12.0, &|_, _| 1e6).unwrap();
        assert!(l("This *is it*").width() > l("This is it").width());
        // The emphasis goes on through a broken line.
        let two = layout(&st("*one two*"), 12.0, &|_, _| 12.0).unwrap();
        assert!(
            two.lines.len() == 2
                && two
                    .lines
                    .iter()
                    .all(|l| l.0.starts_with(STRONG[0]) && l.0.ends_with(STRONG[1]))
        );
        for f in font_names() {
            let s = TextStyle {
                font: f.clone(),
                ..st("*Ąż*")
            };
            assert!(
                !layout(&s, 12.0, &|_, _| 1e6)
                    .unwrap()
                    .paths(&Fonts::of(&s), Align::Center, 10.0)
                    .is_empty(),
                "{f}"
            );
        }
    }

    #[test]
    fn emphasis_toggles_and_spacing_widens() {
        let emphasize = |t: &str, a, b| crate::model::emphasize(t, a, b).0;
        assert_eq!(emphasize("Not mine!", 5, 5), "Not *mine!*");
        assert_eq!(emphasize("Not *mine!*", 6, 6), "Not mine!");
        assert_eq!(emphasize("Not mine!", 4, 8), "Not *mine*!");
        assert_eq!(emphasize("Not *mine*!", 5, 9), "Not mine!");
        assert_eq!(emphasize("", 0, 0), "");
        assert_eq!(emphasize("a  b", 2, 2), "a  b");
        // A second time with the same selection undoes the first, also when a part was already bold.
        for (t, want) in [
            ("Get out now", "*Get out now*"),
            ("You *get* out!", "*You get out!*"),
            ("one\ntwo", "*one*\n*two*"),
        ] {
            let (s, a, b) = crate::model::emphasize(t, 0, t.chars().count());
            assert_eq!((s.as_str(), a, b), (want, 0, want.chars().count()));
            assert_eq!(emphasize(&s, a, b), t.replace('*', ""));
        }
        assert_eq!(emphasize("Get out now", 0, 11), "*Get out now*");
        let w = |s: f32| {
            layout(
                &TextStyle {
                    spacing: s,
                    ..TextStyle::new("ann ha", "Bangers", 12.0)
                },
                12.0,
                &|_, _| 1e6,
            )
            .unwrap()
            .width()
        };
        assert!(
            (w(0.2) - w(0.0) - 5.0 * 0.2 * 12.0 * PT).abs() < 0.2,
            "{} {}",
            w(0.2),
            w(0.0)
        );
    }

    #[test]
    fn lines_are_even_and_a_very_long_word_is_cut() {
        let st = TextStyle {
            caps: false,
            ..TextStyle::new("I still have a lot of work to do", "Comic Neue", 10.0)
        };
        let plain = layout(&st, 10.0, &|_, _| 1e6).unwrap().width();
        let l = layout(&st, 10.0, &|_, _| plain * 0.62).unwrap();
        assert_eq!(l.lines.len(), 2);
        assert!(
            (l.lines[0].1 - l.lines[1].1).abs() < plain * 0.2,
            "{:?}",
            l.lines
        );
        let long = TextStyle {
            text: "Save as final_final_v7_REALLY_the_last_one.png".into(),
            ..st
        };
        let l = layout_in(&long, 10.0, 25.0).unwrap();
        assert!(
            l.lines.len() > 2 && l.lines.iter().all(|x| x.1 <= 25.0),
            "{:?}",
            l.lines
        );
        assert_eq!(
            l.lines
                .iter()
                .flat_map(|x| x.0.chars())
                .filter(|c| !c.is_whitespace())
                .collect::<String>(),
            long.text.replace(' ', "")
        );
    }
}
