//! The single source of truth about how a page looks: turns it into SVG, from which
//! both the preview and the PNG and PDF files are made.
use crate::assets::{frame, hex};
use crate::bubble;
use crate::geom::{self, add, bbox, lerp, mul, noise, norm, sub};
use crate::model::*;
use crate::ornament;
use crate::sketch::Hand;
use crate::text::{self, Fonts};
use std::collections::HashMap;
use std::fmt::Write;

pub struct View<'a> {
    pub rect: Rect,
    /// Pixels per millimetre; controls the level of detail of tones.
    pub scale: f32,
    /// The export skips the working layers.
    pub export: bool,
    /// Proportions (width, height) of images by id.
    pub sizes: &'a HashMap<String, P>,
}

pub fn path_d(poly: &[P]) -> String {
    let mut s = String::with_capacity(poly.len() * 14);
    for (i, p) in poly.iter().enumerate() {
        let _ = write!(
            s,
            "{}{:.3} {:.3}",
            if i == 0 { 'M' } else { 'L' },
            p[0],
            p[1]
        );
    }
    s.push('Z');
    s
}

/// The same without closing.
fn open_d(line: &[P]) -> String {
    let mut s = path_d(line);
    s.pop();
    s
}

/// Placement of an image that fills the panel: always covers the panel and keeps
/// the `focus` point as close to the centre as possible.
pub fn cover(area: Rect, size: P, focus: P, zoom: f32) -> Rect {
    let k = (area.w() / size[0].max(0.01)).max(area.h() / size[1].max(0.01)) * zoom.max(0.05);
    let (w, h) = (size[0] * k, size[1] * k);
    let place = |lo: f32, hi: f32, len: f32, f: f32| {
        let mid = (lo + hi) / 2.0;
        if len <= hi - lo {
            mid - len / 2.0
        } else {
            (mid - f * len).clamp(hi - len, lo)
        }
    };
    let (x, y) = (
        place(area.x0, area.x1, w, focus[0]),
        place(area.y0, area.y1, h, focus[1]),
    );
    Rect::new(x, y, x + w, y + h)
}

/// The area that an image turned by `turn` degrees around the panel's centre must cover.
pub fn tilted(a: Rect, turn: f32) -> Rect {
    if turn == 0.0 {
        return a;
    }
    let (s, c) = turn.to_radians().sin_cos();
    let (w, h) = (
        a.w() * c.abs() + a.h() * s.abs(),
        a.w() * s.abs() + a.h() * c.abs(),
    );
    let m = a.center();
    Rect::new(
        m[0] - w / 2.0,
        m[1] - h / 2.0,
        m[0] + w / 2.0,
        m[1] + h / 2.0,
    )
}

/// Stops of the background gradient; a passage starts no earlier than the previous one ends.
fn fade_stops(page: &Page) -> String {
    let mut v = page.fades.clone();
    v.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut now = page.bg;
    let mut end = 0.0f32;
    let mut out = String::new();
    for f in v {
        let from = f.y.max(end);
        end = from.max(f.y + f.len);
        for (y, c) in [(from, now), (end, f.color)] {
            let _ = write!(
                out,
                r##"<stop offset="{:.6}" stop-color="{}"/>"##,
                (y / page.h.max(1.0)).clamp(0.0, 1.0),
                hex(c)
            );
        }
        now = f.color;
    }
    out
}

/// How far the border reaches outside the panel's outline, in mm.
fn reach(p: &Panel) -> f32 {
    p.border_w
        * match p.border {
            Border::None => 0.0,
            Border::Solid | Border::Shadow | Border::Dashed => 0.5,
            Border::Rainbow => 0.7,
            Border::Dotted => 0.9,
            Border::Double | Border::Rough | Border::Brush | Border::Crayon => 1.5,
            Border::Rope => 2.0,
            Border::Hearts | Border::Stars => 2.6,
            Border::Wave | Border::Zigzag | Border::Stamp => 2.7,
            Border::Pixels => 3.0,
            Border::Neon => 3.5,
            Border::Film => 4.0,
        }
}

/// A panel with a wide border steps back by as much as the border needs to fit in half
/// the gap and not enter the neighbour. Panels laid on each other change nothing.
fn tuck(all: &[Panel], i: usize) -> Panel {
    let mut p = all[i].clone();
    let need = reach(&p);
    if need <= 1.0 {
        return p;
    }
    let area = p.bbox().grow(need * 2.0);
    let gap = all
        .iter()
        .enumerate()
        .filter(|(j, q)| *j != i && q.bbox().intersects(&area))
        .filter(|(_, q)| {
            !q.poly.iter().any(|v| geom::contains(&p.poly, *v))
                && !p.poly.iter().any(|v| geom::contains(&q.poly, *v))
        })
        .flat_map(|(_, q)| {
            q.poly
                .iter()
                .map(|v| geom::dist_to_poly(&p.poly, *v))
                .chain(p.poly.iter().map(|v| geom::dist_to_poly(&q.poly, *v)))
        })
        .fold(f32::MAX, f32::min);
    let most = p.bbox().w().min(p.bbox().h()) * 0.12;
    // A light slit still stays between the borders.
    let by = (need - gap / 2.0 + 0.3).min(most);
    if by > 0.05 {
        p.poly = geom::inset(&p.poly, by);
    }
    p
}

/// Panels tremble by the same amount in millimetres, whatever their size.
const HAND: f32 = 90.0;

/// The hand-drawn look of an object: its own or that of the panel.
fn hand_of<'a>(o: &'a Object, panel: Option<&'a Panel>) -> Option<&'a Sketch> {
    o.sketch
        .as_ref()
        .or(panel.and_then(|p| p.sketch.as_ref()).filter(|s| s.inside))
}

/// How far the trembling hand can move an edge of a drawing of this size.
fn sway(size: f32, how: Option<&Sketch>) -> f32 {
    how.map_or(0.0, |s| size * 0.011 * s.rough)
}

/// The panel's outline as it is drawn, also by hand.
fn edge(p: &Panel) -> Vec<P> {
    let o = p.outline();
    p.sketch
        .as_ref()
        .map_or(o.clone(), |s| Hand::new(HAND, s).ring(&o, 0))
}

pub fn page_svg(page: &Page, v: &View) -> String {
    let mut s = Svg {
        out: String::with_capacity(32 * 1024),
        next: 0,
        of: String::new(),
        seen: true,
        v,
    };
    let r = v.rect;
    let _ = write!(
        s.out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{:.3}" height="{:.3}" viewBox="{:.4} {:.4} {:.4} {:.4}">"##,
        r.w() * v.scale,
        r.h() * v.scale,
        r.x0,
        r.y0,
        r.w(),
        r.h()
    );
    if !page.fades.is_empty() {
        let _ = write!(
            s.out,
            r##"<linearGradient id="sky" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{:.3}">{}</linearGradient>"##,
            page.h,
            fade_stops(page)
        );
    }
    // Half a millimetre to spare covers a pixel sticking out of the page after rounding.
    let b = page.bleed_rect().grow(0.5);
    if let Some(w) = page.wrap {
        tiles(&mut s, page, w.clear);
        s.out.push_str("</svg>");
        return s.out;
    }
    let _ = write!(
        s.out,
        r##"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"##,
        b.x0,
        b.y0,
        b.w(),
        b.h(),
        if page.fades.is_empty() {
            hex(page.bg)
        } else {
            "url(#sky)".into()
        }
    );
    let clip = s.clip(&path_d(&b.poly()));
    let _ = write!(s.out, r##"<g clip-path="url(#{clip})">"##);
    let tucked: Vec<Panel> = (0..page.panels.len())
        .map(|i| tuck(&page.panels, i))
        .collect();
    for p in &tucked {
        s.panel(p);
    }
    for p in &tucked {
        s.popped(p);
    }
    let mut seen = vec![];
    for o in page
        .objects
        .iter()
        .filter(|o| !v.export || o.loose != L_SKETCH)
    {
        if !s.linked(&page.objects, o, &mut seen, None) {
            s.object(o, None);
        }
    }
    s.out.push_str("</g></svg>");
    s.out
}

/// A pattern without seams: every object shows in all repetitions of the page that are in view.
fn tiles(s: &mut Svg, page: &Page, clear: bool) {
    let r = s.v.rect;
    if !clear {
        let _ = write!(
            s.out,
            r##"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"##,
            r.x0 - 0.5,
            r.y0 - 0.5,
            r.w() + 1.0,
            r.h() + 1.0,
            hex(page.bg)
        );
    }
    for o in page
        .objects
        .iter()
        .filter(|o| o.visible && (!s.v.export || o.loose != L_SKETCH))
    {
        let b = o.bounds();
        let span = |lo: f32, hi: f32, a: f32, z: f32, step: f32| {
            let first = ((lo - z) / step).ceil() as i32;
            first..=(((hi - a) / step).floor() as i32).min(first + 60)
        };
        for i in span(r.y0, r.y1, b.y0, b.y1, page.h) {
            for j in span(r.x0, r.x1, b.x0, b.x1, page.w) {
                let (x, y) = (j as f32 * page.w, i as f32 * page.h);
                let v = View {
                    rect: Rect::new(r.x0 - x, r.y0 - y, r.x1 - x, r.y1 - y),
                    ..*s.v
                };
                let mut one = Svg {
                    out: std::mem::take(&mut s.out),
                    next: s.next,
                    of: format!("{i}.{j}."),
                    seen: true,
                    v: &v,
                };
                let _ = write!(one.out, r##"<g transform="translate({x:.4} {y:.4})">"##);
                one.object(o, None);
                one.out.push_str("</g>");
                (s.out, s.next) = (one.out, one.next);
            }
        }
    }
}

/// The object alone without a background, in a rectangle of its size centred at zero.
pub fn object_svg(o: &Object, v: &View) -> String {
    let mut s = Svg {
        out: String::new(),
        next: 0,
        of: String::new(),
        seen: false,
        v,
    };
    let r = v.rect;
    let _ = write!(
        s.out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{:.3}" height="{:.3}" viewBox="{:.4} {:.4} {:.4} {:.4}">"##,
        r.w() * v.scale,
        r.h() * v.scale,
        r.x0,
        r.y0,
        r.w(),
        r.h()
    );
    s.body(o, o.sketch.as_ref());
    s.out.push_str("</svg>");
    s.out
}

/// Whether the page has something long that is always described whole, whatever part is in view:
/// a repeated pattern, or a crowd drawn with a trembling hand.
pub(crate) fn never_in_parts(page: &Page) -> bool {
    let long = |o: &Object, p: Option<&Panel>| {
        matches!(&o.kind, Kind::Stroke(s) if s.row.is_some()) && hand_of(o, p).is_some()
    };
    page.wrap.is_some()
        || page.objects.iter().any(|o| long(o, None))
        || (page.panels.iter()).any(|p| p.objects().any(|o| long(o, Some(p))))
}

struct Svg<'a> {
    out: String,
    next: u32,
    /// The object being drawn: its description has to be the same every time (`crate::parts`).
    of: String,
    /// The rectangle of the view is measured on the page, not from the middle of one object.
    seen: bool,
    v: &'a View<'a>,
}

impl Svg<'_> {
    fn id(&mut self) -> String {
        self.next += 1;
        format!("i{}-{}", self.of, self.next)
    }

    fn clip(&mut self, d: &str) -> String {
        let id = self.id();
        let _ = write!(
            self.out,
            r##"<clipPath id="{id}"><path d="{d}"/></clipPath>"##
        );
        id
    }

    fn shown(&self, l: &Layer) -> bool {
        l.visible && (l.export || !self.v.export) && !l.objects.is_empty()
    }

    fn panel(&mut self, p: &Panel) {
        if !p
            .bbox()
            .grow(p.border_w * 8.0 + 2.0)
            .intersects(&self.v.rect)
        {
            return;
        }
        let outline = edge(p);
        let d = path_d(&outline);
        if p.border == Border::Shadow {
            let s = p.border_w * 4.0;
            // The shadow does not show through a panel without a fill.
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="{}" transform="translate({s:.3} {s:.3})"/><path d="{d}" fill="#ffffff"/>"##,
                hex(p.border_color)
            );
        }
        if let Some(c) = p.fill {
            let _ = write!(self.out, r##"<path d="{d}" fill="{}"/>"##, hex(c));
        }
        let clip = self.clip(&d);
        let _ = write!(self.out, r##"<g clip-path="url(#{clip})">"##);
        for l in &p.layers {
            if !self.shown(l) {
                continue;
            }
            let _ = write!(self.out, r##"<g opacity="{:.3}">"##, l.opacity);
            let mut seen = vec![];
            for o in l
                .objects
                .iter()
                .filter(|o| matches!(o.pop, Pop::None | Pop::Part) || o.fills_panel())
            {
                if self.linked(&l.objects, o, &mut seen, Some(p)) {
                    continue;
                }
                self.object(o, Some(p));
            }
            self.out.push_str("</g>");
        }
        self.out.push_str("</g>");
        self.border(p, &outline, &d);
        if let Some(s) = &p.sketch
            && matches!(p.border, Border::Solid | Border::Shadow | Border::Double)
            && p.border_w > 0.0
        {
            // The border drawn once more, less carefully.
            let again = Hand::new(HAND, s).ring(&p.outline(), 1);
            let _ = write!(
                self.out,
                r##"<path d="{}" fill="none" stroke="{}" stroke-opacity="0.8" stroke-width="{:.3}" stroke-linejoin="round"/>"##,
                path_d(&again),
                hex(p.border_color),
                p.border_w * 0.55
            );
        }
    }

    /// Objects leaving the frame, drawn after all panels.
    fn popped(&mut self, p: &Panel) {
        for l in &p.layers {
            if !self.shown(l) {
                continue;
            }
            let mut seen = vec![];
            for o in l
                .objects
                .iter()
                .filter(|o| o.pop != Pop::None && !o.fills_panel())
            {
                if self.linked(&l.objects, o, &mut seen, Some(p)) {
                    continue;
                }
                if o.pop == Pop::Part {
                    // The rest was drawn inside the panel, here come only the circles over the border.
                    // A see-through picture would be darker where both overlap, so there only the outside is drawn.
                    if o.spots.is_empty() || !o.visible {
                        continue;
                    }
                    let d: String = o
                        .spots
                        .iter()
                        .map(|s| o.spot(s))
                        .map(|(c, r)| {
                            path_d(
                                &(0..40)
                                    .map(|i| (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos())
                                    .map(|(s, k)| [c[0] + k * r, c[1] + s * r])
                                    .collect::<Vec<P>>(),
                            )
                        })
                        .collect();
                    let clip = self.clip(&d);
                    let _ = write!(
                        self.out,
                        r##"<g opacity="{:.3}" clip-path="url(#{clip})">"##,
                        l.opacity
                    );
                    if o.opacity * l.opacity < 0.995 {
                        let mut hole = edge(p);
                        let far = p.bbox().grow(5000.0).poly();
                        if (geom::area(&hole) < 0.0) == (geom::area(&far) < 0.0) {
                            hole.reverse();
                        }
                        let out = self.clip(&(path_d(&far) + &path_d(&hole)));
                        let _ = write!(self.out, r##"<g clip-path="url(#{out})">"##);
                        self.object(o, Some(p));
                        self.out.push_str("</g></g>");
                    } else {
                        self.object(o, Some(p));
                        self.out.push_str("</g>");
                    }
                    continue;
                }
                let b = p.bbox();
                let c = b.center();
                let far = 5000.0;
                let half = match o.pop {
                    Pop::Top => Some(Rect::new(-far, -far, far, c[1])),
                    Pop::Bottom => Some(Rect::new(-far, c[1], far, far)),
                    Pop::Left => Some(Rect::new(-far, -far, c[0], far)),
                    Pop::Right => Some(Rect::new(c[0], -far, far, far)),
                    _ => None,
                };
                let _ = write!(self.out, r##"<g opacity="{:.3}">"##, l.opacity);
                if let Some(h) = half {
                    let mut poly = edge(p);
                    // Both parts must have the same orientation, because the union uses the nonzero rule.
                    if geom::area(&poly) < 0.0 {
                        poly.reverse();
                    }
                    let clip = self.clip(&(path_d(&poly) + &path_d(&h.poly())));
                    let _ = write!(self.out, r##"<g clip-path="url(#{clip})">"##);
                    self.object(o, Some(p));
                    self.out.push_str("</g>");
                } else {
                    self.object(o, Some(p));
                }
                self.out.push_str("</g>");
            }
        }
    }

    fn border(&mut self, p: &Panel, outline: &[P], d: &str) {
        let (w, c) = (p.border_w, hex(p.border_color));
        if w <= 0.0 {
            return;
        }
        let round = if p.radius > 0.05 || outline.len() > 16 {
            "round"
        } else {
            "miter"
        };
        let _ = match p.border {
            Border::None => Ok(()),
            Border::Solid | Border::Shadow => {
                write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linejoin="{round}" stroke-miterlimit="8"/>"##
                )
            }
            Border::Dashed => write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-dasharray="{} {}" stroke-linecap="round"/>"##,
                w * 5.0,
                w * 3.5
            ),
            Border::Double => {
                let _ = write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{}"/>"##,
                    w * 3.0
                );
                write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="#ffffff" stroke-width="{w}"/>"##
                )
            }
            Border::Dotted => write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-dasharray="0.001 {}" stroke-linecap="round"/>"##,
                w * 1.8,
                w * 3.0
            ),
            Border::Wave | Border::Zigzag | Border::Stamp => {
                // A full band with a wavy outer edge: the panel's contents never stick out.
                let step = (w * 0.35).clamp(0.12, 0.6);
                let pts = geom::walk(outline, step);
                let around = pts.len() as f32;
                let n = (around * step / (w * 6.0)).round().max(4.0);
                let edge: Vec<P> = pts
                    .iter()
                    .enumerate()
                    .map(|(i, (q, nrm))| {
                        let t = (i as f32 / around * n).fract();
                        let k = match p.border {
                            Border::Wave => 0.5 - 0.5 * (t * std::f32::consts::TAU).cos(),
                            Border::Zigzag => 1.0 - (t * 2.0 - 1.0).abs(),
                            _ => (t * std::f32::consts::PI).sin().sqrt(),
                        };
                        add(*q, mul(*nrm, w * (0.3 + 2.4 * k)))
                    })
                    .collect();
                let inner: Vec<P> = pts
                    .iter()
                    .map(|(q, nrm)| sub(*q, mul(*nrm, w * 0.5)))
                    .collect();
                write!(
                    self.out,
                    r##"<path d="{}{}" fill-rule="evenodd" fill="{c}"/>"##,
                    path_d(&edge),
                    path_d(&inner)
                )
            }
            Border::Film => write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-linejoin="{round}"/><path d="{d}" fill="none" stroke="#ffffff" stroke-width="{}" stroke-dasharray="{} {}"/>"##,
                w * 8.0,
                w * 3.6,
                w * 3.2,
                w * 3.6
            ),
            Border::Rainbow => {
                let pts = geom::walk(outline, 0.8);
                let n = pts.len().max(1);
                let size = n.div_ceil(72);
                for (i, part) in pts.chunks(size).enumerate() {
                    let last = pts[((i + 1) * size) % n].0;
                    let line: Vec<P> = part.iter().map(|p| p.0).chain([last]).collect();
                    let hue = (i * size) as f32 / n as f32 * 6.0;
                    let ch = |k: f32| {
                        (((hue + k) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0) * 225.0 + 25.0
                    };
                    let one = hex([ch(0.0) as u8, ch(4.0) as u8, ch(2.0) as u8]);
                    let _ = write!(
                        self.out,
                        r##"<path d="{}" fill="none" stroke="{one}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"##,
                        path_d(&line).trim_end_matches('Z'),
                        w * 1.4
                    );
                }
                Ok(())
            }
            Border::Hearts | Border::Stars => {
                let _ = write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-linejoin="round"/>"##,
                    w * 0.6
                );
                let step = 0.4;
                let pts = geom::walk(outline, step);
                let count = ((pts.len() as f32 * step) / (w * 7.0)).round().max(4.0) as usize;
                let name = if p.border == Border::Hearts {
                    "Heart"
                } else {
                    "Star"
                };
                let half = w * 2.3;
                let all: String = (0..count)
                    .map(|i| pts[i * pts.len() / count].0)
                    .map(|q| {
                        path_d(&geom::shape(
                            name,
                            Rect::new(q[0] - half, q[1] - half, q[0] + half, q[1] + half),
                        ))
                    })
                    .collect();
                write!(
                    self.out,
                    r##"<path d="{all}" fill="{c}" stroke="#ffffff" stroke-width="{}" stroke-linejoin="round"/>"##,
                    w * 0.5
                )
            }
            Border::Crayon => {
                let pts = geom::walk(outline, 1.4);
                for pass in 0..4u32 {
                    let line: Vec<P> = pts
                        .iter()
                        .enumerate()
                        .map(|(i, (q, nrm))| {
                            add(
                                *q,
                                mul(
                                    *nrm,
                                    w * 2.2 * (noise(i as u32, p.id as u32 + pass * 31) - 0.5),
                                ),
                            )
                        })
                        .collect();
                    let _ = write!(
                        self.out,
                        r##"<path d="{}" fill="none" stroke="{c}" stroke-opacity="0.6" stroke-width="{}" stroke-linejoin="round"/>"##,
                        path_d(&line),
                        w * 0.75
                    );
                }
                Ok(())
            }
            Border::Pixels => write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-linejoin="miter"/><path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-dasharray="{} {}"/>"##,
                w * 2.0,
                w * 6.0,
                w * 2.0,
                w * 2.0
            ),
            Border::Rope => {
                let _ = write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="#111111" stroke-width="{}" stroke-linejoin="round"/><path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-linejoin="round"/>"##,
                    w * 4.0,
                    w * 3.0
                );
                let marks: String = geom::walk(outline, w * 2.0)
                    .iter()
                    .map(|(q, n)| {
                        let along = [-n[1], n[0]];
                        let (a, b) = (
                            add(add(*q, mul(*n, w * 1.4)), mul(along, w * 0.8)),
                            sub(sub(*q, mul(*n, w * 1.4)), mul(along, w * 0.8)),
                        );
                        format!("M{:.2} {:.2}L{:.2} {:.2}", a[0], a[1], b[0], b[1])
                    })
                    .collect();
                write!(
                    self.out,
                    r##"<path d="{marks}" fill="none" stroke="#111111" stroke-width="{}"/>"##,
                    w * 0.45
                )
            }
            Border::Neon => {
                for (k, a) in [(7.0, 0.16), (4.6, 0.25), (2.6, 0.55)] {
                    let _ = write!(
                        self.out,
                        r##"<path d="{d}" fill="none" stroke="{c}" stroke-opacity="{a}" stroke-width="{}" stroke-linejoin="round"/>"##,
                        w * k
                    );
                }
                write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="#ffffff" stroke-width="{}" stroke-linejoin="round"/>"##,
                    w * 0.8
                )
            }
            Border::Rough | Border::Brush => {
                let rough = p.border == Border::Rough;
                let seed = p.id as u32;
                let pts = geom::walk(outline, if rough { 1.1 } else { 2.5 });
                let n = pts.len();
                let (mut a, mut b) = (vec![], vec![]);
                for (i, (q, nrm)) in pts.iter().enumerate() {
                    let (n1, n2) = (noise(i as u32, seed), noise(i as u32, seed + 77));
                    let (o, inn) = if rough {
                        (w * (0.15 + 1.5 * n1 * n1), w * (0.15 + 1.3 * n2 * n2))
                    } else {
                        let t = i as f32 / n as f32 * std::f32::consts::TAU;
                        let k = 0.75 + 0.45 * (t * 5.0 + seed as f32).sin() * (t * 3.0).cos();
                        (w * (k * 0.6 + 0.25 * n1), w * (k * 0.6 + 0.25 * n2))
                    };
                    a.push(add(*q, mul(*nrm, o)));
                    b.push(sub(*q, mul(*nrm, inn)));
                }
                write!(
                    self.out,
                    r##"<path d="{}{}" fill-rule="evenodd" fill="{c}"/>"##,
                    path_d(&a),
                    path_d(&b)
                )
            }
        };
    }

    fn object(&mut self, o: &Object, panel: Option<&Panel>) {
        if !o.visible {
            return;
        }
        let area = panel.map(|p| p.bbox());
        let fills = o.fills_panel();
        let how = hand_of(o, panel);
        let vis = if fills {
            area.unwrap_or_else(|| o.bounds())
        } else {
            o.bounds()
        };
        if !vis.intersects(&self.v.rect) {
            return;
        }
        let _ = write!(self.out, r##"<g opacity="{:.3}">"##, o.opacity);
        if fills {
            let r = area.unwrap_or_else(|| {
                let [w, h] = o.size;
                Rect::new(
                    o.pos[0] - w / 2.0,
                    o.pos[1] - h / 2.0,
                    o.pos[0] + w / 2.0,
                    o.pos[1] + h / 2.0,
                )
            });
            // What fills a trembling frame reaches a little under it.
            let r = r.grow(sway(HAND, panel.and_then(|p| p.sketch.as_ref())));
            match &o.kind {
                Kind::Tone(t) if t.area.len() > 2 => {
                    let ring = t.outline(r);
                    let id = self.clip(&path_d(&ring));
                    let _ = write!(self.out, r##"<g clip-path="url(#{id})">"##);
                    self.tone(t, crate::geom::bbox(&ring));
                    self.out.push_str("</g>");
                }
                Kind::Tone(t) => self.tone(t, r),
                Kind::Image(i) => self.filling_image(i, r, o.flip, how),
                _ => {}
            }
        } else {
            let _ = write!(
                self.out,
                r##"<g transform="translate({:.4} {:.4}) rotate({:.3})"##,
                o.pos[0], o.pos[1], o.rot
            );
            self.out.push_str(if o.mirrored() {
                r##" scale(-1 1)">"##
            } else {
                r##"">"##
            });
            let of = format!("{}{:x}", self.of, o.id);
            let (of, next) = (std::mem::replace(&mut self.of, of), self.next);
            self.next = 0;
            let before = std::mem::take(&mut self.out);
            self.body(o, how);
            let part = std::mem::replace(&mut self.out, before);
            (self.of, self.next) = (of, next);
            let kept = (!self.v.export && part.len() > crate::parts::LONG)
                .then(|| crate::parts::picture(&part, || part.clone()))
                .flatten();
            self.out.push_str(kept.as_ref().unwrap_or(&part));
            self.out.push_str("</g>");
        }
        self.out.push_str("</g>");
    }

    /// The address of a picture for `Store::resolve`: colours to change and the hand-drawn look.
    fn href(i: &ImageObj, how: Option<&Sketch>) -> String {
        let mut h = format!("asset:{}", i.asset);
        for (k, (a, b)) in i.recolor.iter().enumerate() {
            let _ = write!(
                h,
                "{}{}-{}",
                if k == 0 { '?' } else { ',' },
                a.trim_start_matches('#'),
                b.trim_start_matches('#')
            );
        }
        if let Some(s) = how {
            let _ = write!(
                h,
                "~{:.2},{},{:.2},{}",
                s.rough, s.fill as u8, s.gap, s.seed
            );
        }
        h
    }

    /// What `f` draws, drawn by hand when `how` is given. The drawing lies in the rectangle `r`.
    fn by_hand(&mut self, how: Option<&Sketch>, r: Rect, f: impl FnOnce(&mut Self)) {
        let Some(how) = how else { return f(self) };
        let before = std::mem::take(&mut self.out);
        f(self);
        let part = std::mem::replace(&mut self.out, before);
        if !self.v.export && part.len() > crate::parts::LONG {
            let key = (&part, format!("{how:?} {r:?}"));
            let make = || crate::sketch::redraw_part(&part, r, how).unwrap_or(part.clone());
            if let Some(d) = crate::parts::picture(&key, make) {
                return self.out.push_str(&d);
            }
        }
        match crate::sketch::redraw_part(&part, r, how) {
            Some(d) => self.out.push_str(&d),
            None => self.out.push_str(&part),
        }
    }

    fn image(&mut self, href: &str, r: Rect) {
        let _ = write!(
            self.out,
            r##"<image xlink:href="{href}" x="{:.4}" y="{:.4}" width="{:.4}" height="{:.4}" preserveAspectRatio="none"/>"##,
            r.x0,
            r.y0,
            r.w().max(0.01),
            r.h().max(0.01)
        );
    }

    fn filling_image(&mut self, i: &ImageObj, area: Rect, flip: bool, how: Option<&Sketch>) {
        let size = self.v.sizes.get(&i.asset).copied().unwrap_or([1.0, 1.0]);
        let href = Self::href(i, how);
        // The edges of a trembling background must not come into view.
        let k = (area.w() / size[0].max(0.01)).max(area.h() / size[1].max(0.01));
        let area = if i.tile.is_none() {
            area.grow(sway(k * size[0].max(size[1]), how))
        } else {
            area
        };
        if let Some(t) = i.tile {
            let (w, h) = (t.max(2.0), t.max(2.0) * size[1] / size[0]);
            // Tiles are laid directly: an SVG pattern would lose sharpness when scaled.
            let vis = self.v.rect;
            // Neighbouring tiles overlap by half a pixel, otherwise their soft edges let the paper through.
            let lap = (0.5 / self.v.scale.max(0.01)).clamp(0.02, 0.15);
            let m = area.center();
            if i.turn != 0.0 {
                let _ = write!(
                    self.out,
                    r##"<g transform="rotate({:.3} {:.4} {:.4})">"##,
                    i.turn, m[0], m[1]
                );
            }
            // What has to be covered, seen from the turned grid.
            let (sn, cs) = (-i.turn).to_radians().sin_cos();
            let seen = |r: Rect| {
                crate::geom::bbox(
                    &r.poly()
                        .iter()
                        .map(|p| {
                            [
                                m[0] + (p[0] - m[0]) * cs - (p[1] - m[1]) * sn,
                                m[1] + (p[0] - m[0]) * sn + (p[1] - m[1]) * cs,
                            ]
                        })
                        .collect::<Vec<_>>(),
                )
            };
            let (vis, all) = (seen(vis), seen(area));
            // The grid starts before the panel, by the rest of the shift.
            let first = |lo: f32, base: f32, step: f32| lo - (lo - base).rem_euclid(step);
            let from = [
                first(all.x0, area.x0 + i.shift[0], w),
                first(all.y0, area.y0 + i.shift[1], h),
            ];
            let (mut y, mut n) = (from[1], 0);
            while y < all.y1 && n < 4000 {
                let mut x = from[0];
                while x < all.x1 && n < 4000 {
                    let r = Rect::new(x, y, x + w, y + h);
                    if r.grow(lap).intersects(&vis) {
                        if flip {
                            let _ = write!(
                                self.out,
                                r##"<g transform="translate({:.4} 0) scale(-1 1)">"##,
                                r.x0 + r.x1
                            );
                        }
                        self.image(&href, r.grow(lap));
                        if flip {
                            self.out.push_str("</g>");
                        }
                        n += 1;
                    }
                    x += w;
                }
                y += h;
            }
            if i.turn != 0.0 {
                self.out.push_str("</g>");
            }
            return;
        }
        let focus = if flip {
            [1.0 - i.focus[0], i.focus[1]]
        } else {
            i.focus
        };
        let r = cover(tilted(area, i.turn), size, focus, i.zoom);
        if i.turn != 0.0 {
            let m = area.center();
            let _ = write!(
                self.out,
                r##"<g transform="rotate({:.3} {:.4} {:.4})">"##,
                i.turn, m[0], m[1]
            );
        }
        if flip {
            let _ = write!(
                self.out,
                r##"<g transform="translate({:.4} 0) scale(-1 1)">"##,
                r.x0 + r.x1
            );
            self.image(&href, r);
            self.out.push_str("</g>");
        } else {
            self.image(&href, r);
        }
        if i.turn != 0.0 {
            self.out.push_str("</g>");
        }
    }

    fn body(&mut self, o: &Object, how: Option<&Sketch>) {
        let [w, h] = o.size;
        let area = Rect::new(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0);
        match &o.kind {
            Kind::Image(i) if o.track.is_some() => {
                let href = Self::href(i, how);
                let t = o.track.as_ref().expect("a line");
                let s = self.v.sizes.get(&i.asset).copied().unwrap_or(t.home);
                let (w, h) = (t.item, t.item * s[1] / s[0].max(0.01));
                for x in t.spots(o.size) {
                    let _ = write!(
                        self.out,
                        r##"<g transform="translate({:.4} {:.4}) rotate({:.3}) scale({:.4} {:.4})">"##,
                        x.at[0],
                        x.at[1],
                        x.angle,
                        if o.flip != x.other { -x.scale } else { x.scale },
                        x.scale
                    );
                    self.image(&href, Rect::new(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0));
                    self.out.push_str("</g>");
                }
            }
            Kind::Image(i) => self.image(
                &Self::href(i, how),
                if o.loose == L_BG {
                    area.grow(sway(w.max(h), how))
                } else {
                    area
                },
            ),
            Kind::Character(c) => {
                let (fw, fh) = frame(c);
                self.by_hand(how, area, |s| {
                    let _ = write!(
                        s.out,
                        r##"<g transform="scale({:.5} {:.5})">{}</g>"##,
                        w / fw,
                        h / fh,
                        crate::assets::character_at(c, h / fh)
                    );
                });
            }
            Kind::Bubble(b) => {
                // Letters stay readable: only the balloon is drawn by hand.
                self.by_hand(how, area, |s| s.bubble(b, o.size));
                self.bubble_text(b, o.size);
            }
            // Captions stay as they are too, sound effects do not.
            Kind::Text(t) => {
                // Marker strokes would make a title pale, so it gets them only when asked by itself.
                let calm = how
                    .filter(|_| t.stretch && o.sketch.is_none())
                    .map(|s| Sketch {
                        fill: crate::model::Hatch::Solid,
                        ..s.clone()
                    });
                self.by_hand(calm.as_ref().or(how.filter(|_| t.stretch)), area, |s| {
                    s.text(t, o.size, o.track.as_ref())
                })
            }
            Kind::Stroke(s) => {
                // Of a long row only the part in view; the trembling hand needs all of it.
                let see = (how.is_none() && s.row.is_some() && self.seen).then(|| {
                    let c = self.v.rect.poly();
                    let x = if o.mirrored() { -1.0 } else { 1.0 };
                    let c: Vec<P> = c
                        .iter()
                        .map(|p| o.to_local(*p))
                        .map(|p| [p[0] * x, p[1]])
                        .collect();
                    geom::bbox(&c)
                });
                self.by_hand(how, area, |me| me.stroke(s, o.size, see))
            }
            Kind::Solid(s) => self.by_hand(how, area, |me| me.out.push_str(&s.svg(o.size))),
            Kind::Tone(_) => {}
        }
    }

    fn bubble(&mut self, b: &BubbleObj, size: P) {
        let o = bubble::outline(b, size);
        let (fill, stroke, w) = (hex(b.fill), hex(b.stroke), b.stroke_w);
        let dash = match b.line {
            Line::Dotted => format!(
                r##" stroke-linecap="round" stroke-dasharray="0.001 {}""##,
                w * 2.4
            ),
            Line::Dashed => format!(r##" stroke-dasharray="{} {}""##, w * 7.0, w * 4.0),
            _ if b.shape == BubbleShape::Whisper => {
                format!(r##" stroke-dasharray="{} {}""##, w * 4.0, w * 3.5)
            }
            _ => String::new(),
        };
        let join = if matches!(
            b.shape,
            BubbleShape::Shout
                | BubbleShape::Caption
                | BubbleShape::Radio
                | BubbleShape::Fire
                | BubbleShape::Star
                | BubbleShape::Pixel
        ) {
            "miter"
        } else {
            "round"
        };
        // Pen and double outlines are made of separate shapes.
        let plain = matches!(b.line, Line::Solid | Line::Dashed | Line::Dotted)
            && b.shape != BubbleShape::Flash;
        let style = format!(
            r##"fill="{fill}" fill-opacity="{:.3}" stroke="{stroke}" stroke-width="{}" stroke-linejoin="{join}"{dash}"##,
            b.fill_opacity,
            if plain || b.shape == BubbleShape::Cloud {
                w
            } else {
                0.0
            }
        );
        self.aura(b, |me, style| me.silhouette(&o, style, w));
        let style = match b.fade.filter(|_| b.fill_opacity > 0.0) {
            Some(to) => {
                let id = self.id();
                let _ = write!(
                    self.out,
                    r##"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="0" y1="{:.3}" x2="0" y2="{:.3}"><stop offset="0" stop-color="{fill}"/><stop offset="1" stop-color="{}"/></linearGradient>"##,
                    -size[1] / 2.0,
                    size[1] / 2.0,
                    hex(to)
                );
                style.replacen(
                    &format!(r##"fill="{fill}""##),
                    &format!(r##"fill="url(#{id})""##),
                    1,
                )
            }
            None => style,
        };
        for l in &o.threads {
            let _ = write!(
                self.out,
                r##"<path d="{}" fill="none" stroke="{stroke}" stroke-width="{:.3}" stroke-linecap="round" stroke-linejoin="round"/>"##,
                open_d(l),
                w * 1.2
            );
        }
        for (c, r) in &o.puffs {
            let _ = write!(
                self.out,
                r##"<ellipse cx="{:.3}" cy="{:.3}" rx="{:.3}" ry="{:.3}" {style}/>"##,
                c[0],
                c[1],
                r * 1.15,
                r * 0.9
            );
        }
        for s in &o.stars {
            let _ = write!(self.out, r##"<path d="{}" fill="{stroke}"/>"##, path_d(s));
        }
        if b.line != Line::Double || !o.lines.is_empty() {
            let _ = write!(self.out, r##"<path d="{}" {style}/>"##, path_d(&o.body));
        }
        if !o.lines.is_empty() {
            let d: String = o.lines.iter().map(|l| path_d(l)).collect();
            let _ = write!(self.out, r##"<path d="{d}" fill="{stroke}"/>"##);
        } else if b.line == Line::Double {
            let outer = crate::geom::walk(&o.body, 0.6)
                .into_iter()
                .map(|(p, n)| [p[0] + n[0] * w * 2.2, p[1] + n[1] * w * 2.2])
                .collect::<Vec<_>>();
            // The outer line carries the fill, so that the background does not show between the lines.
            let line = format!(
                r##"stroke="{stroke}" stroke-width="{}" stroke-linejoin="{join}""##,
                w * 0.7
            );
            let fill = if b.fade.is_some() && b.fill_opacity > 0.0 {
                style.split('"').nth(1).unwrap_or(&fill).to_string()
            } else {
                fill
            };
            let _ = write!(
                self.out,
                r##"<path d="{}" fill="{fill}" fill-opacity="{:.3}" {line}/><path d="{}" fill="none" {line}/>"##,
                path_d(&outer),
                b.fill_opacity,
                path_d(&o.body)
            );
        } else if b.line == Line::Pen {
            let _ = write!(
                self.out,
                r##"<path d="{}" fill="{stroke}" fill-rule="evenodd"/>"##,
                bubble::pen_ring(&o.body, w)
            );
        }
        self.bubble_marks(b, size);
    }

    /// The whole shape of a balloon in one colour.
    fn silhouette(&mut self, o: &bubble::Outline, style: &str, w: f32) {
        let mut d = path_d(&o.body);
        o.lines.iter().for_each(|l| d += &path_d(l));
        o.stars.iter().for_each(|l| d += &path_d(l));
        let _ = write!(self.out, r##"<path d="{d}" {style}/>"##);
        for (c, r) in &o.puffs {
            let _ = write!(
                self.out,
                r##"<ellipse cx="{:.3}" cy="{:.3}" rx="{:.3}" ry="{:.3}" {style}/>"##,
                c[0],
                c[1],
                r * 1.15,
                r * 0.9
            );
        }
        // A line has no inside, so in a shadow it is only as wide as itself.
        if style.contains(r##"stroke-width="0""##) {
            for l in &o.threads {
                let _ = write!(
                    self.out,
                    r##"<path d="{}" {} stroke-width="{:.3}"/>"##,
                    open_d(l),
                    style
                        .replace("fill=", "stroke=")
                        .replace(r##"stroke-width="0""##, r##"fill="none""##),
                    w * 1.2
                );
            }
        }
    }

    /// The shadow or glow behind a balloon; `draw` gives its shape in a given style.
    fn aura(&mut self, b: &BubbleObj, mut draw: impl FnMut(&mut Self, &str)) {
        let (col, size) = (hex(b.aura_color), b.aura_size);
        match b.aura {
            Aura::None => {}
            Aura::Shadow => {
                let _ = write!(
                    self.out,
                    r##"<g transform="translate({size:.3} {size:.3})">"##
                );
                draw(self, &format!(r##"fill="{col}" stroke-width="0""##));
                self.out.push_str("</g>");
            }
            Aura::Glow => {
                for i in (1..=6).rev() {
                    draw(
                        self,
                        &format!(
                            r##"fill="none" stroke="{col}" stroke-opacity="0.16" stroke-linejoin="round" stroke-width="{:.3}""##,
                            b.stroke_w + size * 2.0 * i as f32 / 6.0
                        ),
                    );
                }
            }
        }
    }

    /// Notes, letters Z and drops around the balloon.
    fn bubble_marks(&mut self, b: &BubbleObj, size: P) {
        let d: String = bubble::marks(b.shape, size)
            .iter()
            .map(|m| path_d(m))
            .collect();
        if !d.is_empty() {
            let _ = write!(self.out, r##"<path d="{d}" fill="{}"/>"##, hex(b.stroke));
        }
    }

    fn bubble_text(&mut self, b: &BubbleObj, size: P) {
        if let Some(l) = bubble::fit_text(b, size) {
            let fonts = Fonts::of(&b.text);
            let box_w = if matches!(b.shape, BubbleShape::Rect | BubbleShape::Caption) {
                size[0] - 3.2
            } else {
                l.width()
            };
            let d = text::to_d(&l.paths(&fonts, b.text.align, box_w));
            let m = bubble::text_middle(b, size);
            let at = if m == [0.0; 2] {
                String::new()
            } else {
                format!(r##" transform="translate({:.3} {:.3})""##, m[0], m[1])
            };
            let _ = write!(
                self.out,
                r##"<path d="{d}"{at} fill="{}"/>"##,
                hex(b.text.color)
            );
        }
    }

    /// Draws a whole group of joined balloons at the first of them: all outlines
    /// first, then the fills, so lines inside the group vanish.
    /// Returns true when the object belongs to a group and need not be drawn any more.
    fn linked(
        &mut self,
        all: &[Object],
        o: &Object,
        seen: &mut Vec<u64>,
        panel: Option<&Panel>,
    ) -> bool {
        let link = |o: &Object| {
            if let Kind::Bubble(b) = &o.kind {
                b.link
            } else {
                0
            }
        };
        let id = link(o);
        if id == 0 || !o.visible {
            return false;
        }
        if seen.contains(&id) {
            return true;
        }
        let group: Vec<(&Object, &BubbleObj)> = all
            .iter()
            .filter(|x| x.visible && link(x) == id)
            .filter_map(|x| {
                if let Kind::Bubble(b) = &x.kind {
                    Some((x, b))
                } else {
                    None
                }
            })
            .collect();
        if group.len() < 2 {
            return false;
        }
        seen.push(id);
        let area = group.iter().map(|g| g.0.bounds()).reduce(|a, b| {
            Rect::new(
                a.x0.min(b.x0),
                a.y0.min(b.y0),
                a.x1.max(b.x1),
                a.y1.max(b.y1),
            )
        });
        let Some(area) = area.filter(|a| a.intersects(&self.v.rect)) else {
            return true;
        };
        let first = group[0].1;
        let (fill, ink, w) = (hex(first.fill), hex(first.stroke), first.stroke_w);
        let _ = write!(
            self.out,
            r##"<g opacity="{:.3}" stroke-linejoin="round" stroke-linecap="butt">"##,
            group[0].0.opacity
        );
        let place = |o: &Object| {
            format!(
                "translate({:.4} {:.4}) rotate({:.3})",
                o.pos[0], o.pos[1], o.rot
            )
        };
        let how = group
            .iter()
            .find_map(|g| g.0.sketch.as_ref())
            .or(hand_of(group[0].0, panel));
        // The shadow or glow comes first, then the lines, then the fills.
        let back = hex(first.aura_color);
        let mut passes: Vec<(&str, f32, f32, f32)> = match first.aura {
            Aura::None => vec![],
            Aura::Shadow => vec![(&back, w * 2.0, first.aura_size, 1.0)],
            Aura::Glow => (1..=6)
                .rev()
                .map(|i| {
                    (
                        back.as_str(),
                        w * 2.0 + first.aura_size * 2.0 * i as f32 / 6.0,
                        0.0,
                        0.16,
                    )
                })
                .collect(),
        };
        passes.extend([
            (ink.as_str(), w * 2.0, 0.0, 1.0),
            (fill.as_str(), 0.0, 0.0, 1.0),
        ]);
        let last = passes.len() - 1;
        self.by_hand(how, area, |me| for (pass, (col, extra, off, see)) in passes.into_iter().enumerate() {
            let _ = write!(me.out, r##"<g opacity="{see}" transform="translate({off:.3} {off:.3})">"##);
            for g in group.windows(2) {
                let (a, b) = (g[0].0, g[1].0);
                let band = (a.size[1].min(b.size[1]) * 0.35).clamp(2.5, 9.0) * first.neck;
                let (m, d) = (geom::lerp(a.pos, b.pos, 0.5), sub(b.pos, a.pos));
                let m = add(m, mul([-d[1], d[0]], first.neck_bend * 0.8));
                let _ = write!(me.out, r##"<path d="M{:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}" fill="none" stroke="{col}" stroke-width="{:.3}"/>"##, a.pos[0], a.pos[1], m[0], m[1], b.pos[0], b.pos[1], band + extra);
            }
            for (o, b) in &group {
                let shape = bubble::outline(b, o.size);
                if pass != last && !shape.lines.is_empty() {
                    let d: String = shape.lines.iter().map(|l| path_d(l)).collect();
                    let _ = write!(me.out, r##"<path transform="{}" d="{d}" fill="{ink}"/>"##, place(o));
                }
                let _ = write!(me.out, r##"<g transform="{}" fill="{col}" stroke="{col}" stroke-width="{extra}">"##, place(o));
                for (c, r) in &shape.puffs {
                    let _ = write!(me.out, r##"<ellipse cx="{:.3}" cy="{:.3}" rx="{:.3}" ry="{:.3}"/>"##, c[0], c[1], r * 1.15, r * 0.9);
                }
                if pass != last {
                    for s in &shape.stars {
                        let _ = write!(me.out, r##"<path d="{}" stroke-width="{:.3}"/>"##, path_d(s), extra - w * 2.0);
                    }
                    for l in &shape.threads {
                        let _ = write!(me.out, r##"<path d="{}" fill="none" stroke-width="{:.3}" stroke-linecap="round"/>"##, open_d(l), w * 1.2 + extra - w * 2.0);
                    }
                }
                let _ = write!(me.out, r##"<path d="{}"/></g>"##, path_d(&shape.body));
            }
            me.out.push_str("</g>");
        });
        for (o, b) in &group {
            let _ = write!(self.out, r##"<g transform="{}">"##, place(o));
            self.bubble_marks(b, o.size);
            self.bubble_text(b, o.size);
            self.out.push_str("</g>");
        }
        self.out.push_str("</g>");
        true
    }

    fn text(&mut self, t: &TextObj, size: P, track: Option<&crate::track::Track>) {
        let mut small = t.clone();
        if let Some(k) = track.map(|x| x.squeeze(&t.text, size)) {
            // Letters that have to fit on a short line shrink together with their outlines.
            for v in [
                &mut small.text.size_pt,
                &mut small.outline_w,
                &mut small.outline2_w,
                &mut small.deco.depth_size,
            ] {
                *v *= k;
            }
            small.burst = false;
            small.deco.warp = Warp::None;
        }
        let t = &small;
        let (x, letter) = (&t.deco, t.letter(size));
        let mut fonts = Fonts::of(&t.text);
        fonts.wild = (x.wild.clamp(0.0, 1.0), x.seed);
        let wrap = if t.stretch { f32::MAX } else { size[0] };
        let mut c = if let Some(x) = track {
            x.letters(&t.text, &fonts, size)
        } else if let Some(l) = text::layout_in(&t.text, t.text.size_pt, wrap) {
            l.paths(
                &fonts,
                t.text.align,
                if t.stretch { l.width() } else { size[0] },
            )
        } else {
            return;
        };
        if t.stretch && track.is_none() {
            stretch(&mut c, t, size);
        }
        // Only ornaments need letters made of short pieces.
        let fine = x.warp != Warp::None || x.rough > 0.0;
        let mut lines = if fine || x.depth == Depth::Block || x.fill != Fill::Solid {
            ornament::contours(&c, letter * 0.045)
        } else {
            vec![]
        };
        if fine {
            let r = ornament::area(&lines);
            for p in lines.iter_mut().flatten() {
                *p = ornament::fray(
                    ornament::warp(x.warp, x.warp_k, *p, r, letter),
                    x.rough,
                    letter,
                    x.seed,
                );
            }
        }
        let d = if fine {
            lines.iter().map(|l| path_d(l)).collect()
        } else {
            text::to_d(&c)
        };
        if t.burst {
            let n = 13;
            let star: Vec<P> = (0..n * 2)
                .map(|i| {
                    let a = i as f32 / (n * 2) as f32 * std::f32::consts::TAU - 1.5;
                    let r = if i % 2 == 0 {
                        0.92 + 0.22 * noise(i, 6)
                    } else {
                        0.68 + 0.08 * noise(i, 8)
                    };
                    [a.cos() * r * size[0] * 0.72, a.sin() * r * size[1] * 0.98]
                })
                .collect();
            let _ = write!(
                self.out,
                r##"<path d="{}" fill="{}" stroke="{}" stroke-width="0.9"/>"##,
                path_d(&star),
                hex(t.burst_color),
                hex(t.outline2)
            );
        }
        // See-through letters without any outline would vanish.
        let bare = x.hollow && t.outline_w + t.outline2_w <= 0.0;
        let edge = if bare {
            letter * 0.03
        } else {
            t.outline_w + t.outline2_w
        };
        let layer = |w: f32, col: Rgb| {
            format!(
                r##"fill="{}" stroke="{}" stroke-width="{:.3}" stroke-linejoin="round""##,
                if x.hollow { "none".into() } else { hex(col) },
                hex(col),
                w * 2.0
            )
        };
        let (sn, cs) = x.depth_dir.to_radians().sin_cos();
        let far = [cs * x.depth_size, sn * x.depth_size];
        match x.depth {
            Depth::None => {}
            Depth::Block if !x.hollow => {
                let sides = ornament::sides(&lines, far);
                let back = if t.outline2_w > 0.0 {
                    vec![(edge, t.outline2), (t.outline_w, x.depth_color)]
                } else {
                    vec![(edge, x.depth_color)]
                };
                for (w, col) in back {
                    let how = layer(w, col);
                    let _ = write!(
                        self.out,
                        r##"<path d="{sides}" {how}/><path d="{d}" transform="translate({:.3} {:.3})" {how}/>"##,
                        far[0], far[1]
                    );
                }
            }
            Depth::Shadow | Depth::Block => {
                let _ = write!(
                    self.out,
                    r##"<path d="{d}" transform="translate({:.3} {:.3})" {}/>"##,
                    far[0],
                    far[1],
                    layer(edge, x.depth_color)
                );
            }
            Depth::Glow => {
                for i in (1..=6).rev() {
                    let _ = write!(
                        self.out,
                        r##"<path d="{d}" fill="none" stroke="{}" stroke-opacity="0.16" stroke-linejoin="round" stroke-width="{:.3}"/>"##,
                        hex(x.depth_color),
                        (edge + x.depth_size * i as f32 / 6.0) * 2.0
                    );
                }
            }
        }
        for (w, col) in [
            (t.outline_w + t.outline2_w, t.outline2),
            (t.outline_w, t.outline),
        ] {
            if w > 0.0 {
                let _ = write!(self.out, r##"<path d="{d}" {}/>"##, layer(w, col));
            }
        }
        if x.hollow {
            if bare {
                let _ = write!(
                    self.out,
                    r##"<path d="{d}" {}/>"##,
                    layer(edge, t.text.color)
                );
            }
            return;
        }
        let ink = hex(t.text.color);
        if x.fill == Fill::Solid || lines.is_empty() {
            let _ = write!(self.out, r##"<path d="{d}" fill="{ink}"/>"##);
            return;
        }
        let (r, ink2) = (ornament::area(&lines), hex(x.fill2));
        if x.fill == Fill::Fade {
            let id = self.id();
            let _ = write!(
                self.out,
                r##"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="0" y1="{:.3}" x2="0" y2="{:.3}"><stop offset="0" stop-color="{ink}"/><stop offset="1" stop-color="{ink2}"/></linearGradient><path d="{d}" fill="url(#{id})"/>"##,
                r.y0, r.y1
            );
        } else {
            let marks = if x.fill == Fill::Dots {
                ornament::dots(r, letter)
            } else {
                ornament::stripes(r, letter)
            };
            let id = self.clip(&d);
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="{ink}"/><g clip-path="url(#{id})"><path d="{marks}" fill="{ink2}"/></g>"##
            );
        }
    }

    /// One of the things of a brush made by the person, standing at [0, 0].
    fn model(
        &mut self,
        m: &crate::own::Model,
        by: f32,
        gaze: Option<crate::things::Gaze>,
        row: &crate::things::Row,
        ink: Rgb,
    ) -> String {
        // Everything is in view, because it is repeated in many places.
        let v = View {
            rect: Rect::new(-1e5, -1e5, 1e5, 1e5),
            // Written out, because the row is kept as a whole.
            export: true,
            ..*self.v
        };
        self.next += 1;
        let mut s = Svg {
            out: String::new(),
            next: 1_000_000 + self.next * 1000,
            of: format!("{}m", self.of),
            seen: true,
            v: &v,
        };
        for mut o in m.stand([0.0; 2], by, 0.0, false) {
            crate::own::dress(&mut o, row.look, ink, gaze);
            s.object(&o, None);
        }
        s.out
    }

    fn stroke(&mut self, s: &StrokeObj, size: P, see: Option<Rect>) {
        let real =
            |v: &[P]| -> Vec<P> { v.iter().map(|p| [p[0] * size[0], p[1] * size[1]]).collect() };
        let pts = real(&s.pts);
        let col = hex(s.color);
        if !s.area.is_empty() {
            let d: String = s.area.iter().map(|r| path_d(&real(r))).collect();
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="{col}" fill-rule="evenodd"/>"##
            );
            return;
        }
        if let Some(row) = &s.row {
            let v = if s.sharp { pts } else { smooth(&pts) };
            let wide = s.widths(v.len());
            let k: Vec<f32> = (0..v.len())
                .map(|i| s.width * wide.get(i).copied().unwrap_or(1.0))
                .collect();
            // By hand the whole row is changed, and then it is kept as a whole.
            let keep = !self.v.export && see.is_some();
            let mut own =
                |m: &crate::own::Model, by: f32, gaze| self.model(m, by, gaze, row, s.color);
            let d = crate::things::svg(row, s.color, &v, &k, see, keep, &mut own);
            self.out += &d;
            return;
        }
        if pts.len() < 2 {
            let _ = write!(
                self.out,
                r##"<circle r="{}" fill="{col}"/>"##,
                s.width / 2.0
            );
            return;
        }
        let sm = if s.sharp { pts.clone() } else { smooth(&pts) };
        if s.nib != Nib::Pen {
            return self.textured(s, &sm, &s.widths(sm.len()));
        }
        let closed = pts.len() > 3 && pts[0] == pts[pts.len() - 1];
        let ks = s.widths(sm.len());
        // A closed line and a shape with corners have no ends to thin.
        let thin = s.taper && !closed && s.cut != [true; 2];
        if !thin && ks.is_empty() {
            let mut d = path_d(&sm);
            if !closed {
                d.pop();
            }
            let _ = write!(
                self.out,
                r##"<path d="{d}" fill="none" stroke="{col}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"##,
                s.width
            );
            return;
        }
        let total: f32 = sm
            .windows(2)
            .map(|w| geom::len(sub(w[1], w[0])))
            .sum::<f32>()
            .max(0.01);
        let (sm, ks) = if s.sharp {
            let v = crate::draw::even(&sm, (total / 40.0).max(0.3));
            let k = crate::draw::carry(&sm, &ks, &v);
            if !thin {
                return self.edges(&pts, &s.widths(pts.len()), s.width, &col);
            }
            (v, k)
        } else {
            (sm, ks)
        };
        let wide = |i: usize| ks.get(i).copied().unwrap_or(1.0);
        let run = (s.width * 7.0).min(total * 0.45);
        let mut at = 0.0;
        let (mut a, mut b) = (vec![], vec![]);
        for i in 0..sm.len() {
            if i > 0 {
                at += geom::len(sub(sm[i], sm[i - 1]));
            }
            let dir = norm(sub(sm[(i + 1).min(sm.len() - 1)], sm[i.saturating_sub(1)]));
            let end = |cut: bool, d: f32| if cut || !thin { 1.0 } else { d / run };
            let k = end(s.cut[0], at)
                .min(end(s.cut[1], total - at))
                .clamp(0.0, 1.0)
                .sqrt()
                .max(0.06)
                * wide(i);
            let nrm = mul([-dir[1], dir[0]], s.width / 2.0 * k);
            a.push(add(sm[i], nrm));
            b.push(sub(sm[i], nrm));
        }
        a.extend(b.into_iter().rev());
        let _ = write!(self.out, r##"<path d="{}" fill="{col}"/>"##, path_d(&a));
        // Round ends, and round corners of a shape with an uneven line.
        let n = sm.len() - 1;
        let mut dots: Vec<(P, f32)> = [(0, s.cut[0]), (n, s.cut[1])]
            .into_iter()
            .filter(|e| !thin || e.1)
            .map(|(i, _)| (sm[i], wide(i)))
            .collect();
        if s.sharp && !s.wide.is_empty() {
            dots.extend(pts.iter().copied().zip(s.widths(pts.len())));
        }
        for (p, k) in dots {
            let _ = write!(
                self.out,
                r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{col}"/>"##,
                p[0],
                p[1],
                s.width / 2.0 * k
            );
        }
    }

    /// A shape with corners and an uneven line: every side is a piece of its own, and a dot in
    /// each corner joins them round, as in an even line.
    fn edges(&mut self, pts: &[P], ks: &[f32], width: f32, col: &str) {
        let half = |i: usize| width / 2.0 * ks.get(i).copied().unwrap_or(1.0);
        let mut d = String::new();
        for i in 0..pts.len() - 1 {
            let (a, b) = (pts[i], pts[i + 1]);
            if geom::len(sub(b, a)) < 1e-4 {
                continue;
            }
            let w = norm(sub(b, a));
            let n = [-w[1], w[0]];
            d += &path_d(&[
                add(a, mul(n, half(i))),
                add(b, mul(n, half(i + 1))),
                sub(b, mul(n, half(i + 1))),
                sub(a, mul(n, half(i))),
            ]);
        }
        // All sides go around the same way, so where they overlap nothing is cut out.
        let _ = write!(self.out, r##"<path d="{d}" fill="{col}"/>"##);
        for (i, p) in pts.iter().enumerate() {
            let _ = write!(
                self.out,
                r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{col}"/>"##,
                p[0],
                p[1],
                half(i)
            );
        }
    }

    /// A line drawn with something else than a pen; `ks` is its thickness in every point, or nothing when even.
    fn textured(&mut self, s: &StrokeObj, line: &[P], ks: &[f32]) {
        use crate::geom::noise;
        let (w, col) = (s.width, hex(s.color));
        let open = |v: &[P]| {
            let mut d = path_d(v);
            d.pop();
            d
        };
        let way = |v: &[P], i: usize| {
            let d = sub(v[(i + 1).min(v.len() - 1)], v[i.saturating_sub(1)]);
            if geom::len(d) < 1e-5 {
                [1.0, 0.0]
            } else {
                norm(d)
            }
        };
        // The thickness in the points of a line made again with even steps.
        let again = |v: &[P]| {
            let k = crate::draw::carry(line, ks, v);
            move |i: usize| k.get(i).copied().unwrap_or(1.0)
        };
        let _ = match s.nib {
            Nib::Pen => Ok(()),
            Nib::Marker if !ks.is_empty() => {
                let (mut a, mut b) = (vec![], vec![]);
                for (i, p) in line.iter().enumerate() {
                    let d = way(line, i);
                    let h = mul([-d[1], d[0]], w / 2.0 * ks[i]);
                    a.push(add(*p, h));
                    b.push(sub(*p, h));
                }
                a.extend(b.into_iter().rev());
                write!(
                    self.out,
                    r##"<path d="{}" fill="{col}" fill-opacity="0.55"/>"##,
                    path_d(&a)
                )
            }
            Nib::Dots if !ks.is_empty() => {
                let v = crate::draw::even(line, w * 1.9);
                let k = again(&v);
                v.iter().enumerate().try_for_each(|(i, p)| {
                    write!(
                        self.out,
                        r##"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="{col}"/>"##,
                        p[0],
                        p[1],
                        w / 2.0 * k(i)
                    )
                })
            }
            Nib::Dashes if !ks.is_empty() => {
                let v = crate::draw::even(line, w * 0.7);
                let k = again(&v);
                (0..v.len()).step_by(8).try_for_each(|i| {
                    let part = &v[i..(i + 5).min(v.len())];
                    write!(self.out, r##"<path d="{}" fill="none" stroke="{col}" stroke-width="{:.3}" stroke-linecap="round" stroke-linejoin="round"/>"##, open(part), w * k(i + part.len() / 2))
                })
            }
            Nib::Marker => write!(
                self.out,
                r##"<path d="{}" fill="none" stroke="{col}" stroke-opacity="0.55" stroke-width="{w}" stroke-linejoin="round"/>"##,
                open(line)
            ),
            Nib::Dots => write!(
                self.out,
                r##"<path d="{}" fill="none" stroke="{col}" stroke-width="{w}" stroke-linecap="round" stroke-dasharray="0.001 {:.3}"/>"##,
                open(line),
                w * 1.9
            ),
            Nib::Dashes => write!(
                self.out,
                r##"<path d="{}" fill="none" stroke="{col}" stroke-width="{w}" stroke-linecap="round" stroke-dasharray="{:.3} {:.3}"/>"##,
                open(line),
                w * 3.0,
                w * 2.6
            ),
            Nib::Flat => {
                let v = crate::draw::even(line, (w * 0.25).clamp(0.2, 1.0));
                let k = again(&v);
                // Each piece is a slanted strip, so sharp turns leave no holes.
                let h = mul(
                    [
                        std::f32::consts::FRAC_1_SQRT_2,
                        -std::f32::consts::FRAC_1_SQRT_2,
                    ],
                    w / 2.0,
                );
                let mut d = String::new();
                for (i, q) in v.windows(2).enumerate() {
                    let h = mul(h, k(i));
                    let ring = [add(q[0], h), add(q[1], h), sub(q[1], h), sub(q[0], h)];
                    d.push_str(&path_d(&if geom::area(&ring) < 0.0 {
                        [ring[3], ring[2], ring[1], ring[0]]
                    } else {
                        ring
                    }));
                }
                write!(
                    self.out,
                    r##"<path d="{d}" fill="{col}" stroke="{col}" stroke-width="{:.3}" stroke-linejoin="round"/>"##,
                    w * 0.12
                )
            }
            Nib::Hatch => {
                let v = crate::draw::even(line, (w * 0.2).max(0.35));
                let k = again(&v);
                let mut d = String::new();
                for (i, p) in v.iter().enumerate() {
                    let n = |k: u32| noise(i as u32, k) - 0.5;
                    let h = mul([0.5, -0.866], w * k(i) * (0.5 + 0.12 * n(3)));
                    let c = add(*p, [n(5) * w * 0.06, n(7) * w * 0.12]);
                    d.push_str(&open(&[sub(c, h), add(c, h)]));
                }
                write!(
                    self.out,
                    r##"<path d="{d}" fill="none" stroke="{col}" stroke-width="{:.3}" stroke-linecap="round"/>"##,
                    (w * 0.055).clamp(0.12, 0.4)
                )
            }
            Nib::Pencil | Nib::Chalk => {
                let chalk = s.nib == Nib::Chalk;
                let n = (w / if chalk { 0.3 } else { 0.22 })
                    .round()
                    .clamp(3.0, if chalk { 16.0 } else { 9.0 }) as u32;
                let v = crate::draw::even(line, if chalk { 1.1 } else { 0.8 });
                let k = again(&v);
                let _ = write!(
                    self.out,
                    r##"<g fill="none" stroke="{col}" stroke-opacity="{}" stroke-width="{:.3}" stroke-linejoin="round">"##,
                    if chalk { 0.85 } else { 0.6 },
                    w / n as f32 * if chalk { 1.0 } else { 1.25 }
                );
                for j in 0..n {
                    let lane = (j as f32 / (n - 1) as f32 - 0.5) * w * 0.82;
                    let one: Vec<P> = (0..v.len())
                        .map(|i| {
                            let d = way(&v, i);
                            add(
                                v[i],
                                mul(
                                    [-d[1], d[0]],
                                    lane * k(i)
                                        + (noise(i as u32, j * 31 + 5) - 0.5) * w / n as f32 * 1.6,
                                ),
                            )
                        })
                        .collect();
                    // Breaks of different lengths look like the grain of the paper; the outer lines break more often.
                    let side = (lane.abs() / (w * 0.41)).powi(2);
                    let dash: Vec<String> = (0..8)
                        .map(|k| noise(k, j * 17 + 3))
                        .enumerate()
                        .map(|(k, r)| {
                            format!(
                                "{:.2}",
                                if k % 2 == 0 {
                                    (0.6 + 3.4 * r) * (1.2 - 0.6 * side)
                                } else {
                                    (0.08 + 0.5 * r)
                                        * (if chalk { 0.9 } else { 0.45 })
                                        * (0.5 + side)
                                }
                            )
                        })
                        .collect();
                    let _ = write!(
                        self.out,
                        r##"<path d="{}" stroke-dasharray="{}"/>"##,
                        open(&one),
                        dash.join(" ")
                    );
                }
                write!(self.out, "</g>")
            }
        };
    }

    fn tone(&mut self, t: &ToneObj, r: Rect) {
        let col = hex(t.color);
        let c = r.center();
        let vis = self.v.rect.grow(t.pitch * 2.0);
        let radius = r.w().hypot(r.h()) / 2.0 + t.pitch;
        // Opacity at a point of the page, measured along the gradient's direction.
        let ga = t.grad_angle.to_radians();
        let g = [ga.cos(), ga.sin()];
        let span = (g[0].abs() * r.w() + g[1].abs() * r.h()).max(0.1);
        let cov = |p: P| {
            let k = (geom::dot(sub(p, c), g) / span + 0.5).clamp(0.0, 1.0);
            (t.from + (t.to - t.from) * k).clamp(0.0, 1.0)
        };
        let gradient = (t.from - t.to).abs() > 0.004;
        let pitch = t.pitch.max(0.25);
        match t.kind {
            ToneKind::Focus | ToneKind::Speed => return self.rays(t, r),
            _ if pitch * self.v.scale < 2.3 => {
                // Too fine for this zoom: a uniform grey instead of moiré.
                let id = self.id();
                let e = mul(g, span / 2.0);
                let (p, q) = (sub(c, e), add(c, e));
                let _ = write!(
                    self.out,
                    r##"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}"><stop offset="0" stop-color="{col}" stop-opacity="{}"/><stop offset="1" stop-color="{col}" stop-opacity="{}"/></linearGradient><path d="{}" fill="url(#{id})"/>"##,
                    p[0],
                    p[1],
                    q[0],
                    q[1],
                    t.from,
                    t.to,
                    path_d(&r.poly())
                );
                return;
            }
            _ => {}
        }
        // Small preview dots: octagons in tiles, because these draw
        // several times faster and the difference cannot be seen on screen.
        let quick = !self.v.export;
        let cell = 40.0 / self.v.scale;
        let mut cells: std::collections::BTreeMap<(i32, i32), String> = Default::default();
        let mut dot = |x: P, rad: f32, scale: f32| {
            let d = cells
                .entry(((x[1] / cell).floor() as i32, (x[0] / cell).floor() as i32))
                .or_default();
            if rad * scale < 4.0 {
                // The radius is enlarged so that the octagon has the area of the circle.
                let (a, b) = (rad * 1.027 * 0.924, rad * 1.027 * 0.383);
                for (i, (px, py)) in [
                    (a, b),
                    (b, a),
                    (-b, a),
                    (-a, b),
                    (-a, -b),
                    (-b, -a),
                    (b, -a),
                    (a, -b),
                ]
                .into_iter()
                .enumerate()
                {
                    let _ = write!(
                        d,
                        "{}{:.2} {:.2}",
                        if i == 0 { "M" } else { "L" },
                        x[0] + px,
                        x[1] + py
                    );
                }
                d.push('z');
            } else {
                let _ = write!(
                    d,
                    "M{:.3} {:.3}a{rad:.3} {rad:.3} 0 1 0 {:.3} 0a{rad:.3} {rad:.3} 0 1 0 {:.3} 0z",
                    x[0] - rad,
                    x[1],
                    rad * 2.0,
                    -rad * 2.0
                );
            }
        };
        let sets: &[f32] = if t.kind == ToneKind::Cross {
            &[0.0, 90.0]
        } else {
            &[0.0]
        };
        for extra in sets {
            let a = (t.angle + extra).to_radians();
            let (u, n) = ([a.cos(), a.sin()], [-a.sin(), a.cos()]);
            let k = (radius / pitch).ceil() as i32;
            for row in -k..=k {
                let m = add(c, mul(n, row as f32 * pitch));
                let Some((p, q)) = clip_line(m, u, &r.grow(pitch), &vis, pitch, c) else {
                    continue;
                };
                match t.kind {
                    ToneKind::Dots if !gradient && !quick => {
                        let d = 2.0 * pitch * (t.from / std::f32::consts::PI).sqrt();
                        if d > 0.0 {
                            let _ = write!(
                                self.out,
                                r##"<path d="M{:.3} {:.3}L{:.3} {:.3}" fill="none" stroke="{col}" stroke-width="{d:.4}" stroke-linecap="round" stroke-dasharray="0.001 {pitch:.4}"/>"##,
                                p[0], p[1], q[0], q[1]
                            );
                        }
                    }
                    ToneKind::Dots | ToneKind::Grain => {
                        let cnt = (geom::len(sub(q, p)) / pitch).round() as i32;
                        for j in 0..=cnt {
                            let mut x = add(p, mul(u, j as f32 * pitch));
                            let mut rad = pitch * (cov(x) / std::f32::consts::PI).sqrt();
                            if t.kind == ToneKind::Grain {
                                let key = ((x[0] / pitch).round() as i32).wrapping_mul(7919) as u32
                                    ^ ((x[1] / pitch).round() as i32) as u32;
                                x = add(
                                    x,
                                    [
                                        (noise(key, t.seed) - 0.5) * pitch,
                                        (noise(key, t.seed + 1) - 0.5) * pitch,
                                    ],
                                );
                                rad *= 0.35 + noise(key, t.seed + 2);
                            }
                            if rad * self.v.scale > 0.12 {
                                dot(x, rad, self.v.scale);
                            }
                        }
                    }
                    _ => {
                        let share = if t.kind == ToneKind::Cross { 0.55 } else { 1.0 };
                        let (wa, wb) = (pitch * cov(p) * share / 2.0, pitch * cov(q) * share / 2.0);
                        let _ = write!(
                            self.out,
                            r##"<path d="{}" fill="{col}"/>"##,
                            path_d(&[
                                add(p, mul(n, wa)),
                                add(q, mul(n, wb)),
                                sub(q, mul(n, wb)),
                                sub(p, mul(n, wa))
                            ])
                        );
                    }
                }
            }
        }
        for d in cells.values() {
            let _ = write!(self.out, r##"<path d="{d}" fill="{col}"/>"##);
        }
    }

    fn rays(&mut self, t: &ToneObj, r: Rect) {
        let mut d = String::new();
        let diag = r.w().hypot(r.h());
        if t.kind == ToneKind::Focus {
            let (ground, parts) = focus(t, r);
            if let Some(g) = t.rays.ground {
                let _ = write!(
                    self.out,
                    r##"<path d="{}" fill="{}"/>"##,
                    path_d(&ground),
                    hex(g)
                );
            }
            if t.rays.dots {
                let id = self.clip(&parts.concat());
                let _ = write!(self.out, r##"<g clip-path="url(#{id})">"##);
                let dots = ToneObj {
                    color: t.color,
                    from: 0.5,
                    to: 0.5,
                    pitch: 1.3,
                    ..ToneObj::new(ToneKind::Dots)
                };
                self.tone(&dots, r);
                self.out.push_str("</g>");
                return;
            }
            for p in parts {
                let _ = write!(self.out, r##"<path d="{p}" fill="{}"/>"##, hex(t.color));
            }
        } else {
            let a = t.angle.to_radians();
            let (u, n) = ([a.cos(), a.sin()], [-a.sin(), a.cos()]);
            let k = (diag / 2.0 / t.pitch.max(0.3)).ceil() as i32;
            for i in -k..=k {
                let key = (i + k) as u32;
                let off = i as f32 + noise(key, t.seed) - 0.5;
                let m = add(r.center(), mul(n, off * t.pitch.max(0.3)));
                let w = t.pitch * (0.15 + noise(key, t.seed + 1)) * t.to * 0.8;
                let tip = lerp(
                    m,
                    sub(m, mul(u, diag * 0.5)),
                    noise(key, t.seed + 2) * (1.0 - t.from),
                );
                let end = add(m, mul(u, diag * 0.6));
                d += &path_d(&[tip, add(end, mul(n, w)), sub(end, mul(n, w))]);
            }
        }
        if !d.is_empty() {
            let _ = write!(self.out, r##"<path d="{d}" fill="{}"/>"##, hex(t.color));
        }
    }
}

/// Rays around a centre: the outline of the empty centre and paths of a dozen
/// rays each, because smaller pieces draw faster.
fn focus(t: &ToneObj, r: Rect) -> (Vec<P>, Vec<String>) {
    use crate::model::{Stamp, Taper};
    use std::f32::consts::{PI, TAU};
    let y = &t.rays;
    let c = [r.x0 + r.w() * t.center[0], r.y0 + r.h() * t.center[1]];
    let n = (720.0 / t.pitch.max(0.5)).clamp(6.0, 720.0) as u32;
    // The empty centre in panel halves, with teeth and polygon sides.
    let base = |a: f32| {
        let mut k = (0.3 + t.from).max(0.0);
        if y.jags > 0 {
            let u = (a / TAU * y.jags as f32).rem_euclid(1.0);
            k *= 1.0 - y.jag.clamp(0.0, 0.95) * (1.0 - (u * 2.0 - 1.0).abs());
        }
        if y.sides >= 3 {
            let w = TAU / y.sides as f32;
            k *= (w / 2.0).cos() / ((a + PI / 2.0).rem_euclid(w) - w / 2.0).cos();
        }
        k
    };
    let on = |a: f32, k: f32| {
        [
            c[0] + a.cos() * r.w() / 2.0 * k,
            c[1] + a.sin() * r.h() / 2.0 * k,
        ]
    };
    let ground = (0..360)
        .map(|i| i as f32 / 360.0 * TAU)
        .map(|a| on(a, base(a)))
        .collect();
    let edge = |v: f32, lo: f32, hi: f32| {
        if v.abs() < 1e-4 {
            f32::MAX
        } else {
            (if v > 0.0 { hi } else { lo }) / v
        }
    };
    let wild = (y.rough / 0.35).clamp(0.0, 1.0);
    let (mut out, mut d) = (vec![], String::new());
    for i in 0..n {
        if y.group > 0 {
            let size = y.group + y.gap;
            // Groups have different numbers of strokes.
            let keep = y.group as f32 * (0.45 + 0.55 * noise(i / size, t.seed + 5));
            if (i % size) as f32 >= keep.max(1.0) {
                continue;
            }
        }
        let a = (i as f32 + noise(i, t.seed) * 0.8 * wild) / n as f32 * TAU;
        let half = PI / n as f32
            * (1.0 + (1.4 * noise(i, t.seed + 1) - 0.7) * wild)
            * (t.to * 2.0).clamp(0.05, 2.0);
        let p0 = on(a, base(a) + y.rough * noise(i, t.seed + 2));
        let near = geom::len(sub(p0, c));
        // A ray ends just past the panel's edge: the rest would be clipped anyway.
        let exit = edge(a.cos(), r.x0 - c[0], r.x1 - c[0])
            .min(edge(a.sin(), r.y0 - c[1], r.y1 - c[1]))
            .max(0.0);
        let whole = (exit * (1.08 + y.bend.abs() * 0.8) + 1.0).min(r.w().hypot(r.h()) * 1.3);
        let far = near + (whole - near) * y.reach.clamp(0.02, 1.0);
        if near >= far {
            continue;
        }
        let at = |dist: f32, side: f32| {
            let a = a + side + y.bend * 1.4 * (dist - near) / whole;
            [c[0] + a.cos() * dist, c[1] + a.sin() * dist]
        };
        if y.stamp != Stamp::Line {
            let mut dist = near;
            while dist < far {
                let size = (dist * half * 0.9).clamp(0.5, 12.0);
                dist += size;
                let q = at(dist, 0.0);
                let name = match y.stamp {
                    Stamp::Star => "Star",
                    Stamp::Heart => "Heart",
                    _ => "Circle",
                };
                d += &path_d(&geom::shape(
                    name,
                    Rect::new(q[0] - size, q[1] - size, q[0] + size, q[1] + size),
                ));
                dist += size * 1.9;
            }
        } else if y.taper == Taper::Inner && y.bend.abs() < 0.01 {
            d += &path_d(&[p0, at(far, -half), at(far, half)]);
        } else {
            let k = 10;
            let wide = |u: f32| match y.taper {
                Taper::Inner => u,
                Taper::Both => (u * PI).sin(),
                Taper::Outer => 1.0 - u,
            };
            let side = |s: f32| {
                (0..=k)
                    .map(move |j| j as f32 / k as f32)
                    .map(move |u| (u, s))
            };
            let ring: Vec<P> = side(-1.0)
                .chain(side(1.0).rev())
                .map(|(u, s)| at(near + (far - near) * u, s * half * wide(u)))
                .collect();
            d += &path_d(&ring);
        }
        if i % 12 == 11 {
            out.push(std::mem::take(&mut d));
        }
    }
    out.push(d);
    out.retain(|d| !d.is_empty());
    (ground, out)
}

/// The piece of a line through `m` in direction `u` that fits in both
/// rectangles; its start lies on a grid with step `pitch`, so that dots
/// do not swim when scrolling.
fn clip_line(m: P, u: P, a: &Rect, b: &Rect, pitch: f32, origin: P) -> Option<(P, P)> {
    let (mut lo, mut hi) = (f32::MIN, f32::MAX);
    for r in [a, b] {
        for (o, d, x0, x1) in [(m[0], u[0], r.x0, r.x1), (m[1], u[1], r.y0, r.y1)] {
            if d.abs() < 1e-6 {
                if o < x0 || o > x1 {
                    return None;
                }
                continue;
            }
            let (s, e) = ((x0 - o) / d, (x1 - o) / d);
            lo = lo.max(s.min(e));
            hi = hi.min(s.max(e));
        }
    }
    let base = geom::dot(sub(m, origin), u);
    let lo = ((lo + base) / pitch).floor() * pitch - base;
    let hi = ((hi + base) / pitch).ceil() * pitch - base;
    (hi > lo).then(|| (add(m, mul(u, lo)), add(m, mul(u, hi))))
}

/// Fits the lettering to the object's size and applies the distortions.
fn stretch(c: &mut [text::Cmd], t: &TextObj, size: P) {
    let mut pts = vec![];
    for x in c.iter() {
        match *x {
            text::Cmd::M(a) | text::Cmd::L(a) => pts.push(a),
            text::Cmd::Q(a, b) => pts.extend([a, b]),
            text::Cmd::C(a, b, d) => pts.extend([a, b, d]),
            text::Cmd::Z => {}
        }
    }
    if pts.is_empty() {
        return;
    }
    let b = bbox(&pts);
    let (kx, ky) = (size[0] / b.w().max(0.1), size[1] / b.h().max(0.1));
    let m = b.center();
    let tan = t.slant.to_radians().tan();
    text::map(c, |p| {
        let (x, y) = ((p[0] - m[0]) * kx, (p[1] - m[1]) * ky);
        let u = x / (size[0] / 2.0);
        let y = y * (1.0 + t.grow * u * 0.55);
        let y = y + t.arc * (u * u - 0.5) * size[1] * 0.6;
        [x - y * tan, y]
    });
}

/// Smooths a drawn stroke with a Catmull-Rom curve.
pub fn smooth(p: &[P]) -> Vec<P> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
    let mut out = vec![p[0]];
    for i in 0..p.len() as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 1..=4 {
            let t = k as f32 / 4.0;
            let f = |j: usize| {
                0.5 * (2.0 * b[j]
                    + (c[j] - a[j]) * t
                    + (2.0 * a[j] - 5.0 * b[j] + 4.0 * c[j] - d[j]) * t * t
                    + (3.0 * b[j] - a[j] - 3.0 * c[j] + d[j]) * t * t * t)
            };
            out.push([f(0), f(1)]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ornaments_of_letters_draw_with_every_text() {
        let mut all = vec![];
        for (warp, _) in Warp::ALL {
            for (n, (depth, _)) in Depth::ALL.into_iter().enumerate() {
                let fill = Fill::ALL[n].0;
                all.extend([false, true].map(|hollow| Deco {
                    warp,
                    depth,
                    fill,
                    hollow,
                    rough: n as f32 / 3.0,
                    wild: 0.5,
                    ..Deco::default()
                }));
            }
        }
        for deco in all {
            for (words, stretch) in [
                ("BOOM!", true),
                ("Two\nlines", true),
                ("Ordinary text", false),
                ("", true),
                (" ", false),
                (".", true),
            ] {
                let t = TextObj {
                    deco,
                    stretch,
                    outline_w: 0.5,
                    ..TextObj::plain(words)
                };
                let o = Object::new("", [50.0, 50.0], [40.0, 15.0], Kind::Text(t.clone()));
                // Old programs did not have ornaments, and a plain text does not mention them.
                let copy: Object =
                    serde_json::from_str(&serde_json::to_string(&o).unwrap()).unwrap();
                assert_eq!(copy, o);
                let mut p = Page::print("", 100.0, 100.0);
                p.panels.clear();
                p.objects = vec![o.clone()];
                let r = o.bounds();
                let pm = crate::render::Store::default()
                    .render(&p, Rect::new(0.0, 0.0, 100.0, 100.0), 2.0, true)
                    .unwrap();
                let back = pm.pixel(1, 1).unwrap();
                for (i, px) in pm.pixels().iter().enumerate() {
                    let at = [
                        (i % pm.width() as usize) as f32 / 2.0,
                        (i / pm.width() as usize) as f32 / 2.0,
                    ];
                    assert!(
                        *px == back
                            || (at[0] > r.x0 - 1.0
                                && at[0] < r.x1 + 1.0
                                && at[1] > r.y0 - 1.0
                                && at[1] < r.y1 + 1.0),
                        "{deco:?} {words} {at:?} {r:?}"
                    );
                }
            }
        }
        assert!(
            !serde_json::to_string(&TextObj::plain("x"))
                .unwrap()
                .contains("deco")
        );
    }

    #[test]
    fn cover_always_covers_and_centres_focus() {
        let a = Rect::new(10.0, 10.0, 60.0, 110.0);
        for f in [[0.0, 0.0], [0.5, 0.5], [0.8, 0.3], [1.0, 1.0]] {
            let r = cover(a, [300.0, 200.0], f, 1.0);
            assert!(
                r.x0 <= a.x0 + 1e-3
                    && r.x1 >= a.x1 - 1e-3
                    && r.y0 <= a.y0 + 1e-3
                    && r.y1 >= a.y1 - 1e-3
            );
        }
        let r = cover(a, [300.0, 200.0], [0.6, 0.5], 1.0);
        assert!((r.x0 + r.w() * 0.6 - a.center()[0]).abs() < 1e-3);
    }

    #[test]
    fn every_effect_draws_rays_around_its_center() {
        let r = Rect::new(10.0, 10.0, 110.0, 160.0);
        for (name, mut t) in crate::model::effects() {
            if t.kind != ToneKind::Focus {
                continue;
            }
            for center in [[0.5, 0.5], [0.0, 1.0], [1.3, -0.3]] {
                t.center = center;
                let (ground, parts) = focus(&t, r);
                assert!(!parts.is_empty(), "{name} {center:?}");
                assert!(
                    parts
                        .iter()
                        .all(|p| !p.contains("NaN") && !p.contains("inf")),
                    "{name}"
                );
                assert!(
                    geom::contains(
                        &ground,
                        [r.x0 + r.w() * center[0], r.y0 + r.h() * center[1]]
                    ),
                    "{name}"
                );
            }
        }
        // Gaps between groups take away some of the strokes.
        let len = |g| {
            focus(
                &ToneObj {
                    rays: crate::model::Rays {
                        group: g,
                        ..Default::default()
                    },
                    ..ToneObj::new(ToneKind::Focus)
                },
                r,
            )
            .1
            .concat()
            .len()
        };
        assert!(len(5) < len(0) * 3 / 4);
    }

    #[test]
    fn wide_borders_leave_the_gap_to_their_neighbours() {
        let mut a = Panel::new(Rect::new(10.0, 10.0, 60.0, 60.0).poly());
        let b = Panel::new(Rect::new(63.0, 10.0, 110.0, 60.0).poly());
        (a.border, a.border_w) = (Border::Film, 0.5);
        let t = tuck(&[a.clone(), b.clone()], 0);
        // The film reaches 2 mm, half of the gap is 1.5 mm.
        assert!(
            (t.bbox().x1 - 59.2).abs() < 0.01 && (t.bbox().x0 - 10.8).abs() < 0.01,
            "{:?}",
            t.bbox()
        );
        // A plain border and a panel without neighbours stay in place.
        assert_eq!(tuck(&[a.clone(), b.clone()], 1).poly, b.poly);
        assert_eq!(tuck(&[a.clone()], 0).poly, a.poly);
        // So does a panel laid on the middle of another.
        let over = Panel::new(Rect::new(20.0, 20.0, 40.0, 40.0).poly());
        assert_eq!(tuck(&[a.clone(), over], 0).poly, a.poly);
    }

    #[test]
    fn strip_background_changes_color_and_stays_changed() {
        let store = crate::render::Store::default();
        let mut p = Page::webtoon("w", 100.0);
        p.fades = vec![
            Fade {
                y: 70.0,
                len: 10.0,
                color: [255, 0, 0],
            },
            Fade {
                y: 20.0,
                len: 20.0,
                color: [0, 0, 0],
            },
        ];
        let pm = store.render(&p, p.trim(), 1.0, true).unwrap();
        let red = |y: u32| {
            (
                pm.pixel(50, y).unwrap().red(),
                pm.pixel(50, y).unwrap().green(),
            )
        };
        assert_eq!((red(5), red(55), red(95)), ((255, 255), (0, 0), (255, 0)));
        assert!((100..160).contains(&red(30).0));
    }

    #[test]
    fn sketch_outside_panels_stays_out_of_the_file() {
        let mut p = Page::print("t", 100.0, 100.0);
        p.panels.clear();
        let o = Object::new(
            "Balloon",
            [50.0; 2],
            [20.0; 2],
            Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "Hey")),
        );
        let sizes = HashMap::new();
        let svg = |p: &Page, export: bool| {
            page_svg(
                p,
                &View {
                    rect: Rect::new(0.0, 0.0, 100.0, 100.0),
                    scale: 2.0,
                    export,
                    sizes: &sizes,
                },
            )
            .len()
        };
        let blank = svg(&p, true);
        p.insert(None, L_SKETCH, o.clone());
        assert_eq!(svg(&p, true), blank);
        assert!(svg(&p, false) > blank);
        p.insert(None, L_TEXT, o);
        assert!(svg(&p, true) > blank);
    }
}
