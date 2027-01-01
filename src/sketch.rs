//! A hand-drawn look: outlines tremble and are drawn twice, fills turn into strokes of a
//! marker. Works on any vector drawing, so characters, balloons, pictures and borders all
//! go through the same code. The idea is known from Rough.js; the code here is our own.
use crate::assets::hex;
use crate::geom::noise;
use crate::model::{Hatch, P, Rect, Rgb, Sketch};
use resvg::tiny_skia::{Path, PathSegment, Stroke as Pen};
use resvg::usvg::{FillRule, Group, Node, Options, Paint, Transform, Tree};
use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

/// Smooth noise from -1 to 1.
fn field(x: f32, y: f32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let at = |a: f32, b: f32| {
        noise(
            (((i + a) as i32).wrapping_mul(7919) ^ ((j + b) as i32).wrapping_mul(104_729)) as u32
                & 0xF_FFFF,
            seed,
        ) * 2.0
            - 1.0
    };
    let (u, v) = (s(u), s(v));
    (at(0.0, 0.0) * (1.0 - u) + at(1.0, 0.0) * u) * (1.0 - v)
        + (at(0.0, 1.0) * (1.0 - u) + at(1.0, 1.0) * u) * v
}

/// A trembling hand: neighbouring points move together, so shapes that touched still touch.
pub struct Hand {
    /// Size of the drawing; the strength of the tremble follows it.
    size: f32,
    force: f32,
    seed: u32,
}

impl Hand {
    pub fn new(size: f32, s: &Sketch) -> Self {
        Hand {
            size: size.max(0.01),
            force: s.rough.clamp(0.0, 4.0),
            seed: s.seed,
        }
    }
    /// The place where the hand puts point `p`; `pass` 1 is the second, less careful line.
    pub fn at(&self, p: P, pass: u32) -> P {
        let (a, b) = (self.size / 5.0, self.size / 17.0);
        let k = self.size * 0.0065 * self.force * if pass == 0 { 1.0 } else { 1.5 };
        let s = self.seed.wrapping_mul(31).wrapping_add(pass * 17) % 100_000;
        let d = |n: u32| {
            (field(p[0] / a, p[1] / a, s + n) * 1.1 + field(p[0] / b, p[1] / b, s + n + 1) * 0.55)
                * k
        };
        [p[0] + d(3), p[1] + d(7)]
    }
    /// A closed outline after the tremble, with points dense enough to show it.
    pub fn ring(&self, poly: &[P], pass: u32) -> Vec<P> {
        let step = self.size / 90.0;
        (0..poly.len())
            .flat_map(|i| {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / step)
                    .ceil()
                    .clamp(1.0, 200.0) as usize;
                (0..n)
                    .map(move |k| k as f32 / n as f32)
                    .map(move |t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
            })
            .map(|p| self.at(p, pass))
            .collect()
    }
}

/// A path as lines of points; the flag tells a closed line.
fn flat(path: &Path, step: f32) -> Vec<(Vec<P>, bool)> {
    let mut out: Vec<(Vec<P>, bool)> = vec![];
    let p2 = |p: resvg::tiny_skia::Point| [p.x, p.y];
    let gap = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    for s in path.segments() {
        if let PathSegment::MoveTo(p) = s {
            out.push((vec![p2(p)], false));
            continue;
        }
        let Some((line, closed)) = out.last_mut() else {
            continue;
        };
        let a = *line.last().unwrap_or(&[0.0; 2]);
        let first = line.first().copied().unwrap_or(a);
        let parts = |l: f32| (l / step).ceil().clamp(1.0, 400.0) as usize;
        let mut walk =
            |n: usize, f: &dyn Fn(f32) -> P| line.extend((1..=n).map(|k| f(k as f32 / n as f32)));
        match s {
            PathSegment::LineTo(b) => {
                let b = p2(b);
                walk(parts(gap(a, b)), &|t| {
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                });
            }
            PathSegment::QuadTo(b, c) => {
                let (b, c) = (p2(b), p2(c));
                walk(parts(gap(a, b) + gap(b, c)).max(3), &|t| {
                    [0, 1].map(|i| {
                        a[i] * (1.0 - t).powi(2) + 2.0 * b[i] * t * (1.0 - t) + c[i] * t * t
                    })
                });
            }
            PathSegment::CubicTo(b, c, d) => {
                let (b, c, d) = (p2(b), p2(c), p2(d));
                walk(parts(gap(a, b) + gap(b, c) + gap(c, d)).max(4), &|t| {
                    let u = 1.0 - t;
                    [0, 1].map(|i| {
                        a[i] * u * u * u
                            + 3.0 * b[i] * t * u * u
                            + 3.0 * c[i] * t * t * u
                            + d[i] * t * t * t
                    })
                });
            }
            PathSegment::Close => {
                if gap(a, first) > 1e-4 {
                    let b = first;
                    walk(parts(gap(a, b)), &|t| {
                        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                    });
                }
                *closed = true;
            }
            PathSegment::MoveTo(_) => {}
        }
    }
    out
}

fn d_of(lines: &[(Vec<P>, bool)], move_by: impl Fn(P) -> P) -> String {
    let mut d = String::new();
    for (l, closed) in lines.iter().filter(|l| l.0.len() > 1) {
        for (i, p) in l.iter().enumerate() {
            let p = move_by(*p);
            let _ = write!(
                d,
                "{}{:.2} {:.2}",
                if i == 0 { 'M' } else { 'L' },
                p[0],
                p[1]
            );
        }
        if *closed {
            d.push('Z');
        }
    }
    d
}

/// Strokes of a marker inside a shape, every end a little elsewhere.
fn hatch(lines: &[(Vec<P>, bool)], even: bool, gap: f32, angle: f32, seed: u32) -> String {
    let (s, c) = angle.to_radians().sin_cos();
    let turn = |p: P| [p[0] * c + p[1] * s, -p[0] * s + p[1] * c];
    let back = |p: P| [p[0] * c - p[1] * s, p[0] * s + p[1] * c];
    let rings: Vec<Vec<P>> = lines
        .iter()
        .map(|l| l.0.iter().map(|p| turn(*p)).collect())
        .collect();
    let (lo, hi) = rings
        .iter()
        .flatten()
        .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
    let mut d = String::new();
    let n = ((hi - lo) / gap).clamp(0.0, 600.0) as u32;
    for i in 0..=n {
        let y = lo + (i as f32 + 0.5) * gap;
        let mut cuts: Vec<(f32, i32)> = vec![];
        for r in &rings {
            for k in 0..r.len() {
                let (a, b) = (r[k], r[(k + 1) % r.len()]);
                if (a[1] <= y) != (b[1] <= y) {
                    cuts.push((
                        a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]),
                        if a[1] <= y { 1 } else { -1 },
                    ));
                }
            }
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        // An outline that crosses itself still gives one stroke.
        let mut spans: Vec<P> = vec![];
        let mut wind = 0;
        for w in cuts.windows(2) {
            wind += if even { 1 } else { w[0].1 };
            let inside = if even { wind % 2 != 0 } else { wind != 0 };
            let (a, b) = (w[0].0, w[1].0);
            match spans.last_mut() {
                Some(s) if inside && a - s[1] < 1e-3 => s[1] = b,
                _ if inside => spans.push([a, b]),
                _ => {}
            }
        }
        for [a, b] in spans.into_iter().filter(|s| s[1] - s[0] >= gap) {
            let j = |n: u32| (noise(i * 5 + n, seed) - 0.5) * gap;
            // Ends stay short of the edge or barely touch it.
            let (p, m, q) = (
                back([a + gap * 0.45 + j(0) * 0.4, y + j(1) * 0.6]),
                back([(a + b) / 2.0, y + j(2) * 0.7]),
                back([b - gap * 0.45 + j(3) * 0.4, y + j(4) * 0.6]),
            );
            let _ = write!(
                d,
                "M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}",
                p[0], p[1], m[0], m[1], q[0], q[1]
            );
        }
    }
    d
}

struct Draw<'a> {
    out: String,
    hand: Hand,
    how: &'a Sketch,
    /// Prefix of ids, unique in the whole page.
    id: &'a str,
    n: u32,
    /// Only black outlines on white, by a steady hand.
    lines: bool,
}

/// Ink stays ink also in a colouring book.
fn ink(c: Rgb) -> bool {
    c.iter().map(|v| *v as u32).sum::<u32>() < 70
}

pub(crate) fn plain(p: &Paint) -> Option<Rgb> {
    let mean = |stops: &[resvg::usvg::Stop]| {
        let n = stops.len().max(1) as u32;
        let sum = stops.iter().fold([0u32; 3], |a, s| {
            [
                a[0] + s.color().red as u32,
                a[1] + s.color().green as u32,
                a[2] + s.color().blue as u32,
            ]
        });
        sum.map(|v| (v / n) as u8)
    };
    match p {
        Paint::Color(c) => Some([c.red, c.green, c.blue]),
        Paint::LinearGradient(g) => Some(mean(g.stops())),
        Paint::RadialGradient(g) => Some(mean(g.stops())),
        Paint::Pattern(_) => None,
    }
}

/// Things this code cannot redraw: photos, masks, filters and patterns.
pub fn foreign(g: &Group) -> bool {
    g.mask().is_some()
        || !g.filters().is_empty()
        || g.children().iter().any(|n| match n {
            Node::Group(g) => foreign(g),
            Node::Image(_) => true,
            Node::Path(p) => {
                p.fill()
                    .is_some_and(|f| matches!(f.paint(), Paint::Pattern(_)))
                    || p.stroke()
                        .is_some_and(|s| matches!(s.paint(), Paint::Pattern(_)))
            }
            Node::Text(_) => false,
        })
}

impl Draw<'_> {
    fn step(&self) -> f32 {
        self.hand.size / 110.0
    }

    fn fill(&mut self, lines: &[(Vec<P>, bool)], even: bool, c: Rgb, opacity: f32) {
        let hand = &self.hand;
        let d = d_of(lines, |p| hand.at(p, 0));
        if d.is_empty() {
            return;
        }
        let rule = if even {
            r##" fill-rule="evenodd""##
        } else {
            ""
        };
        let (lo, hi) =
            lines
                .iter()
                .flat_map(|l| &l.0)
                .fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| {
                    (
                        [a[0].min(p[0]), a[1].min(p[1])],
                        [b[0].max(p[0]), b[1].max(p[1])],
                    )
                });
        let gap = hand.size * 0.018 * self.how.gap.clamp(0.3, 4.0);
        let bright = c.iter().map(|v| *v as u32).sum::<u32>();
        // Small, black and white shapes stay full: eyes would get lost.
        let narrow = (hi[0] - lo[0]).min(hi[1] - lo[1]);
        let whole = self.how.fill == Hatch::Solid
            || narrow < hand.size * 0.035
            || !(90..=735).contains(&bright);
        // Paper shows between the strokes, but a night stays a night.
        let ink = if bright < 300 { 0.72 } else { 0.3 };
        let base = if whole {
            c
        } else {
            c.map(|v| (v as f32 * ink + 255.0 * (1.0 - ink)) as u8)
        };
        let _ = write!(
            self.out,
            r##"<path d="{d}" fill="{}" fill-opacity="{opacity:.3}"{rule}/>"##,
            hex(base)
        );
        if whole {
            return;
        }
        // A narrow shape gets denser strokes, so that it does not lose them.
        let gap = gap.min(narrow / 3.0);
        let moved: Vec<(Vec<P>, bool)> = lines
            .iter()
            .map(|l| (l.0.iter().map(|p| hand.at(*p, 0)).collect(), l.1))
            .collect();
        let angles: &[f32] = if self.how.fill == Hatch::Cross {
            &[-41.0, 49.0]
        } else {
            &[-41.0]
        };
        for (k, a) in angles.iter().enumerate() {
            let d = hatch(
                &moved,
                even,
                gap,
                *a,
                self.how.seed % 1000 + k as u32 * 50 + self.n % 40,
            );
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{}" stroke-opacity="{opacity:.3}" stroke-width="{:.3}" stroke-linecap="round"/>"##,
                hex(c),
                gap * if angles.len() > 1 { 0.38 } else { 0.5 }
            );
        }
        self.n += 1;
    }

    /// The path as a line of a colouring book.
    fn contour(&mut self, p: &resvg::usvg::Path, path: &Path, scale: f32) {
        let (step, thin) = (self.step(), self.hand.size * 0.005);
        let shown = |c: Option<Rgb>, o: f32| c.filter(|_| o > 0.55);
        let fill = p
            .fill()
            .and_then(|f| shown(plain(f.paint()), f.opacity().get()));
        let line = p
            .stroke()
            .and_then(|s| Some((shown(plain(s.paint()), s.opacity().get())?, s)));
        let d = d_of(&flat(path, step), |p| p);
        if let Some(c) = fill {
            let rule = if p.fill().is_some_and(|f| f.rule() == FillRule::EvenOdd) {
                r##" fill-rule="evenodd""##
            } else {
                ""
            };
            let edge = if line.is_none() && !ink(c) {
                format!(r##" stroke="#111111" stroke-width="{thin:.3}" stroke-linejoin="round""##)
            } else {
                String::new()
            };
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="{}"{rule}{edge}/>"##,
                if ink(c) { "#111111" } else { "#ffffff" }
            );
        }
        let Some((c, s)) = line else { return };
        let w = s.width().get() * scale;
        let cap = if matches!(s.linecap(), resvg::usvg::LineCap::Round) {
            "round"
        } else {
            "butt"
        };
        let mut put = |c: &str, w: f32| {
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{w:.3}" stroke-linejoin="round" stroke-linecap="{cap}"/>"##
            );
        };
        if ink(c) || w < thin * 3.0 {
            put("#111111", if ink(c) { w } else { w.min(thin) });
        } else {
            // A thick colour line, such as a sleeve, gets an outline of its own.
            put("#111111", w + thin);
            put("#ffffff", w - thin);
        }
    }

    fn path(&mut self, p: &resvg::usvg::Path) {
        if !p.is_visible() {
            return;
        }
        let t = p.abs_transform();
        let Some(path) = p.data().clone().transform(t) else {
            return;
        };
        let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
        let step = self.step();
        if self.lines {
            return self.contour(p, &path, scale);
        }
        let fill = |me: &mut Self| {
            if let Some(f) = p.fill()
                && let Some(c) = plain(f.paint())
            {
                me.fill(
                    &flat(&path, step),
                    f.rule() == FillRule::EvenOdd,
                    c,
                    f.opacity().get(),
                );
            }
        };
        let line = |me: &mut Self| {
            let Some(s) = p.stroke() else { return };
            let Some(c) = plain(s.paint()) else { return };
            let w = s.width().get() * scale;
            let round = matches!(s.linecap(), resvg::usvg::LineCap::Round);
            let dashed = s.dasharray().is_some_and(|d| !d.is_empty());
            if w > me.hand.size * if ink(c) { 0.028 } else { 0.012 } && !dashed {
                // A thick line is a shape of its own, for example a sleeve.
                let cap = match s.linecap() {
                    resvg::usvg::LineCap::Butt => resvg::tiny_skia::LineCap::Butt,
                    resvg::usvg::LineCap::Round => resvg::tiny_skia::LineCap::Round,
                    resvg::usvg::LineCap::Square => resvg::tiny_skia::LineCap::Square,
                };
                let join = if matches!(s.linejoin(), resvg::usvg::LineJoin::Round) {
                    resvg::tiny_skia::LineJoin::Round
                } else {
                    resvg::tiny_skia::LineJoin::Miter
                };
                let pen = Pen {
                    width: w,
                    line_cap: cap,
                    line_join: join,
                    ..Pen::default()
                };
                if let Some(o) = path.stroke(&pen, 200.0 / me.hand.size.max(1.0)) {
                    me.fill(&flat(&o, step), false, c, s.opacity().get());
                }
                return;
            }
            let dash = s.dasharray().map_or(String::new(), |d| {
                format!(
                    r##" stroke-dasharray="{}""##,
                    d.iter()
                        .map(|v| format!("{:.3}", v * scale))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            });
            let lines = flat(&path, step);
            // Two lines side by side, as when somebody goes over an outline again.
            for (pass, k, o) in [(0, 0.85, 1.0), (1, 0.5, 0.8)] {
                if pass == 1 && dashed {
                    continue;
                }
                let hand = &me.hand;
                let d = d_of(&lines, |p| hand.at(p, pass));
                let _ = write!(
                    me.out,
                    r##"<path d="{d}" fill="none" stroke="{}" stroke-opacity="{:.3}" stroke-width="{:.3}" stroke-linejoin="round" stroke-linecap="{}"{dash}/>"##,
                    hex(c),
                    s.opacity().get() * o,
                    w * k,
                    if round || !dashed { "round" } else { "butt" }
                );
            }
        };
        if p.paint_order() == resvg::usvg::PaintOrder::StrokeAndFill {
            line(self);
            fill(self);
        } else {
            fill(self);
            line(self);
        }
    }

    /// Outlines of a clip in the coordinates of the whole drawing, so they move like everything else.
    fn clip_shape(&self, g: &Group, t: Transform, d: &mut String) {
        for n in g.children() {
            match n {
                Node::Path(p) => {
                    if let Some(path) = p.data().clone().transform(t.pre_concat(p.abs_transform()))
                    {
                        d.push_str(&d_of(&flat(&path, self.step()), |p| self.hand.at(p, 0)));
                    }
                }
                Node::Group(g) => self.clip_shape(g, t, d),
                Node::Text(text) => self.clip_shape(text.flattened(), t, d),
                Node::Image(_) => {}
            }
        }
    }

    fn group(&mut self, g: &Group) {
        let mut open = String::new();
        // Shadows and lights have no outline.
        if self.lines && g.opacity().get() < 0.55 {
            return;
        }
        if !self.lines && g.opacity().get() < 0.999 {
            let _ = write!(open, r##" opacity="{:.3}""##, g.opacity().get());
        }
        if let Some(c) = g.clip_path() {
            let mut d = String::new();
            self.clip_shape(
                c.root(),
                g.abs_transform().pre_concat(c.transform()),
                &mut d,
            );
            self.n += 1;
            let id = format!("{}{}", self.id, self.n);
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
}

/// The drawing made by hand, in the coordinates of the tree. None when it holds something
/// that cannot be redrawn, such as a photo.
pub fn redraw(t: &Tree, how: &Sketch, id: &str) -> Option<String> {
    if foreign(t.root()) {
        return None;
    }
    let size = t.size().width().max(t.size().height());
    let mut d = Draw {
        out: String::new(),
        hand: Hand::new(size, how),
        how,
        id,
        n: 0,
        lines: false,
    };
    d.group(t.root());
    Some(d.out)
}

/// The drawing as a page of a colouring book: black outlines, white inside.
pub fn outlines(t: &Tree) -> Option<String> {
    if foreign(t.root()) {
        return None;
    }
    let how = Sketch {
        rough: 0.0,
        ..Sketch::default()
    };
    let mut d = Draw {
        out: String::new(),
        hand: Hand::new(t.size().width().max(t.size().height()), &how),
        how: &how,
        id: "l",
        n: 0,
        lines: true,
    };
    d.group(t.root());
    Some(d.out)
}

/// The same for a piece of SVG that lies in the rectangle `r`. The last drawings are remembered,
/// because the preview asks for the same ones in every band.
pub fn redraw_part(svg: &str, r: Rect, how: &Sketch) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<u64, Option<String>>>> = Mutex::new(None);
    let mut h = DefaultHasher::new();
    svg.hash(&mut h);
    format!("{r:?}{how:?}").hash(&mut h);
    let key = h.finish();
    if let Some(d) = KNOWN.lock().unwrap().as_ref().and_then(|m| m.get(&key)) {
        return d.clone();
    }
    // Equal drawings may share their ids.
    let d = part(svg, r, how, &format!("h{key:x}-"));
    let mut all = KNOWN.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    if all.len() > 300 {
        all.clear();
    }
    all.insert(key, d.clone());
    d
}

fn part(svg: &str, r: Rect, how: &Sketch, id: &str) -> Option<String> {
    // The numbers are made bigger, because thin lines in millimetres would lose their digits.
    let k = 1000.0 / r.w().max(r.h()).max(0.01);
    let whole = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}"><g transform="scale({k}) translate({} {})">{svg}</g></svg>"##,
        (r.w() * k).max(1.0),
        (r.h() * k).max(1.0),
        -r.x0,
        -r.y0
    );
    let t = Tree::from_str(&whole, &Options::default()).ok()?;
    let d = redraw(&t, how, id)?;
    Some(format!(
        r##"<g transform="translate({} {}) scale({})">{d}</g>"##,
        r.x0,
        r.y0,
        1.0 / k
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_drawn_can_be_sketched() {
        for fill in [Hatch::Solid, Hatch::Lines, Hatch::Cross] {
            let how = Sketch {
                fill,
                ..Sketch::default()
            };
            for e in crate::assets::catalogue()
                .iter()
                .filter(|e| e.cat != "Paper")
            {
                let t = Tree::from_str(&e.svg, &Options::default()).unwrap();
                let d = redraw(&t, &how, "s").unwrap_or_else(|| panic!("{}", e.id));
                let whole = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">{d}</svg>"##,
                    e.w, e.h
                );
                assert!(
                    Tree::from_str(&whole, &Options::default())
                        .is_ok_and(|t| t.root().has_children()),
                    "{}",
                    e.id
                );
                assert!(!d.contains("NaN") && !d.contains("inf"), "{}", e.id);
            }
        }
        // The colouring book has only black and white, and no background turns into an empty sheet.
        for e in crate::assets::catalogue()
            .iter()
            .filter(|e| e.cat == "Backgrounds")
        {
            let d = outlines(&Tree::from_str(&e.svg, &Options::default()).unwrap()).unwrap();
            assert!(d.matches(r##"stroke="#111111""##).count() > 4, "{}", e.id);
            assert!(
                d.match_indices('#').all(|(i, _)| ["#111111", "#ffffff"]
                    .iter()
                    .any(|c| d[i..].starts_with(c))
                    || d[i..].starts_with("#l")),
                "{}",
                e.id
            );
        }
        // A clip in a small drawing shown big moves with what it cuts.
        let t = Tree::from_str(r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="480" viewBox="0 0 24 24"><clipPath id="c"><circle cx="12" cy="12" r="10"/></clipPath><g clip-path="url(#c)"><rect width="24" height="24" fill="#cc3333"/></g></svg>"##, &Options::default()).unwrap();
        let how = Sketch {
            rough: 2.0,
            fill: Hatch::Solid,
            ..Sketch::default()
        };
        let d = redraw(&t, &how, "s").unwrap();
        let mut pm = resvg::tiny_skia::Pixmap::new(480, 480).unwrap();
        resvg::render(&Tree::from_str(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="480">{d}</svg>"##), &Options::default()).unwrap(), Transform::identity(), &mut pm.as_mut());
        for (x, y, inside) in [
            (240, 240, true),
            (80, 240, true),
            (400, 240, true),
            (240, 400, true),
            (20, 20, false),
            (460, 460, false),
        ] {
            assert_eq!(pm.pixel(x, y).unwrap().alpha() > 0, inside, "{x} {y}");
        }
        assert!(
            redraw_part(
                "<path d='",
                Rect::new(0.0, 0.0, 1.0, 1.0),
                &Sketch::default()
            )
            .is_none()
        );
    }

    #[test]
    fn touching_shapes_still_touch_and_the_seed_changes_the_hand() {
        let a = Hand::new(100.0, &Sketch::default());
        let b = Hand::new(
            100.0,
            &Sketch {
                seed: 5,
                ..Sketch::default()
            },
        );
        let mut moved = 0.0f32;
        for i in 0..50 {
            let p = [i as f32 * 2.0, 100.0 - i as f32];
            let (q, near) = (a.at(p, 0), a.at([p[0] + 0.01, p[1]], 0));
            assert!((q[0] - near[0]).hypot(q[1] - near[1]) < 0.05);
            assert!((q[0] - p[0]).hypot(q[1] - p[1]) < 3.0);
            moved = moved.max((q[0] - b.at(p, 0)[0]).abs());
        }
        assert!(moved > 0.1);
    }
}
