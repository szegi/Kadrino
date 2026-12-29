//! Stamps: a shape pressed on the edge of a panel bends its outline in that place,
//! outwards or into the panel.
use crate::clip;
use crate::geom::{self, add, dot, lerp, mul, norm, sub};
use crate::model::P;
use std::f32::consts::TAU;

pub const STAMPS: [&str; 14] = [
    "Round",
    "Cloud",
    "Spike",
    "Wave",
    "Drip",
    "Flame",
    "Torn",
    "Crack",
    "Bite",
    "Steps",
    "Puzzle tab",
    "Ears",
    "Heart",
    "Star",
];

/// A stamp ready to press.
#[derive(Clone, Debug)]
pub struct Cut {
    pub name: String,
    /// One unit wide: the edge of the panel lies at 0, outside is above it.
    pub rings: Vec<Vec<P>>,
    /// The picture the outline comes from, and its place in the measure of `rings`.
    pub drawing: Option<(crate::model::Asset, crate::model::Rect)>,
}

/// How a stamp is laid on the edge.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub size: f32,
    pub inward: bool,
    pub flip: bool,
    /// The part of its height hidden behind the edge.
    pub sunk: f32,
}

impl Way {
    pub fn plain(size: f32, inward: bool) -> Self {
        Way {
            size,
            inward,
            flip: false,
            sunk: 0.0,
        }
    }
}

impl Cut {
    pub fn built_in(name: &str) -> Self {
        Cut {
            name: name.into(),
            rings: rings(name),
            drawing: None,
        }
    }

    /// One of the line drawings that come with the program.
    pub fn drawn(name: &str) -> Option<Self> {
        let svg = &crate::drawings::find(name)?.svg;
        let img = crate::render::to_image(&crate::render::thumb(svg, 420.0)?).to_rgba8();
        let one = crate::contour::pieces(&img).into_iter().next()?;
        let a = crate::render::Store::default()
            .import(
                name,
                svg.clone().into_bytes(),
                crate::i18n::tr("Artwork built into Kadrino"),
                "Kadrino",
                "",
            )
            .ok()?;
        Some(Cut::around(a, one, &img))
    }

    /// The whole drawing around the piece that was cut out of it.
    fn around(a: crate::model::Asset, one: crate::contour::Piece, img: &image::RgbaImage) -> Self {
        let k = one.frame.w() / one.image.width() as f32;
        let (x0, y1) = (one.frame.x0 - one.at[0] * k, one.frame.y1 + one.at[1] * k);
        let frame = crate::model::Rect::new(
            x0,
            y1 - img.height() as f32 * k,
            x0 + img.width() as f32 * k,
            y1,
        );
        Cut {
            name: a.name.clone(),
            rings: vec![one.ring],
            drawing: Some((a, frame)),
        }
    }

    /// An icon from a set. Its lines are made thinner, closer to the border of a panel.
    pub fn icon(name: &str, svg: &[u8], license: &str, source: &str, author: &str) -> Option<Self> {
        let svg = std::str::from_utf8(svg)
            .ok()?
            .replace("stroke-width=\"2\"", "stroke-width=\"0.75\"");
        let img = crate::render::to_image(&crate::render::thumb(&svg, 480.0)?).to_rgba8();
        let one = crate::contour::icon(&img)?;
        let a = crate::render::Store::default()
            .import(name, svg.into_bytes(), license, source, author)
            .ok()?;
        Some(Cut::around(a, one, &img))
    }

    /// The outline of a picture that holds one thing.
    pub fn picture(a: crate::model::Asset) -> Option<Self> {
        let img = crate::render::preview(&a.data, 1200.0)?.to_rgba8();
        let one = crate::contour::cut_out(&img, true)
            .into_iter()
            .max_by_key(|p| p.image.width() * p.image.height())?;
        Some(Cut::around(a, one, &img))
    }

    /// The drawing with paper inside its outline, so that nothing under it shows through.
    pub fn on_paper(&self, c: crate::model::Rgb) -> Option<crate::model::Asset> {
        let (a, b) = self.drawing.as_ref()?;
        let store = crate::render::Store::default();
        let put = |w: f32, h: f32| -> Vec<Vec<P>> {
            self.rings
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|p| [(p[0] - b.x0) / b.w() * w, (b.y1 - p[1]) / b.h() * h])
                        .collect()
                })
                .collect()
        };
        let data = if a.ext == "svg" {
            let s = std::str::from_utf8(&a.data).ok()?;
            let at = s.find('>')? + 1;
            let d: String = put(a.w, a.h).into_iter().map(line).collect();
            format!(
                "{}<path d=\"{d}\" fill=\"#{:02x}{:02x}{:02x}\"/>{}",
                &s[..at],
                c[0],
                c[1],
                c[2],
                &s[at..]
            )
            .into_bytes()
        } else {
            let mut img = crate::render::decode(&a.data).ok()?.to_rgba8();
            let rings: Vec<clip::Ring> = put(img.width() as f32, img.height() as f32)
                .iter()
                .map(|r| clip::Ring::new(r))
                .collect();
            for (x, y, p) in img.enumerate_pixels_mut() {
                if p[3] < 255
                    && rings
                        .iter()
                        .any(|r| r.winding([x as f32 + 0.5, y as f32 + 0.5]) != 0)
                {
                    let k = p[3] as f32 / 255.0;
                    *p = image::Rgba([0, 1, 2, 3].map(|i| {
                        if i == 3 {
                            255
                        } else {
                            (p[i] as f32 * k + c[i] as f32 * (1.0 - k)) as u8
                        }
                    }));
                }
            }
            let mut png = std::io::Cursor::new(vec![]);
            img.write_to(&mut png, image::ImageFormat::Png).ok()?;
            png.into_inner()
        };
        store
            .import(&a.name, data, &a.license, &a.source, &a.author)
            .ok()
    }

    /// The stamp as a picture of its own, with a white middle, and its size in the measure of `rings`.
    pub fn full(&self) -> Option<(crate::model::Asset, P)> {
        let store = crate::render::Store::default();
        let ours = crate::i18n::tr("Artwork built into Kadrino");
        let Some((a, b)) = &self.drawing else {
            // The shapes have no drawing: their outline gets a line around.
            let all = self.rings.iter().flatten();
            let r = all
                .fold(crate::model::Rect::new(0.0, 0.0, 0.0, 0.0), |r, p| {
                    crate::model::Rect::new(
                        r.x0.min(p[0]),
                        r.y0.min(p[1]),
                        r.x1.max(p[0]),
                        r.y1.max(p[1]),
                    )
                })
                .grow(0.03);
            let (w, h) = (r.w() * 200.0, r.h() * 200.0);
            let d: String = self
                .rings
                .iter()
                .map(|v| {
                    line(
                        v.iter()
                            .map(|p| [(p[0] - r.x0) * 200.0, (r.y1 - p[1]) * 200.0]),
                    )
                })
                .collect();
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.1}" height="{h:.1}" viewBox="0 0 {w:.1} {h:.1}"><path d="{d}" fill="#111111" stroke="#111111" stroke-width="10" stroke-linejoin="round"/><path d="{d}" fill="#ffffff"/></svg>"##
            );
            return Some((
                store
                    .import(&self.name, svg.into_bytes(), ours, "Kadrino", "")
                    .ok()?,
                [r.w(), r.h()],
            ));
        };
        let own = crate::drawings::find(&a.name).filter(|d| d.svg.as_bytes() == &a.data[..]);
        let whole = if let Some(d) = own {
            store
                .import(d.name, d.full.clone().into_bytes(), ours, "Kadrino", "")
                .ok()?
        } else if a.ext == "svg" {
            // An icon takes the colour of the text around it; here it gets one that can be changed.
            let p = self.on_paper([255; 3])?;
            let svg = std::str::from_utf8(&p.data)
                .ok()?
                .replace("currentColor", "#111111");
            store
                .import(&a.name, svg.into_bytes(), &a.license, &a.source, &a.author)
                .ok()?
        } else {
            a.clone()
        };
        Some((whole, [b.w(), b.h()]))
    }

    pub fn tall(&self) -> f32 {
        self.rings
            .iter()
            .map(|r| geom::bbox(r).y1)
            .fold(0.0, f32::max)
    }

    /// The ways to the right and up of a stamp on the page, and its foot.
    fn axes(&self, s: Spot, w: Way) -> (P, P, P) {
        // Into the panel the stamp is turned around, not mirrored.
        let k = if w.inward { -w.size } else { w.size };
        let up = mul(s.out, k);
        (
            mul(s.along, if w.flip { -k } else { k }),
            up,
            sub(s.at, mul(up, self.tall() * w.sunk)),
        )
    }

    /// The stamp lying on the page.
    pub fn lay(&self, s: Spot, w: Way) -> Vec<Vec<P>> {
        let (right, up, foot) = self.axes(s, w);
        let put = |p: &P| add(foot, add(mul(right, p[0]), mul(up, p[1])));
        self.rings
            .iter()
            .map(|v| v.iter().map(put).collect())
            .collect()
    }

    /// The picture lying under the stamp.
    pub fn object(&self, s: Spot, w: Way) -> Option<crate::model::Object> {
        use crate::model::{ImageObj, Kind, Object};
        let (a, b) = self.drawing.as_ref()?;
        let (right, up, foot) = self.axes(s, w);
        let c = b.center();
        let pos = add(foot, add(mul(right, c[0]), mul(up, c[1])));
        let img = ImageObj {
            asset: a.id.clone(),
            fill: false,
            focus: a.focus,
            zoom: 1.0,
            tile: None,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        };
        let mut o = Object::new(
            &a.name,
            pos,
            [b.w() * w.size, b.h() * w.size],
            Kind::Image(img),
        );
        // Up on the page is a negative y.
        o.rot = up[0].atan2(-up[1]).to_degrees();
        o.flip = w.flip;
        o.edge = true;
        Some(o)
    }
}

/// Where a stamp lies: a point of the edge, the way along it and the way out of the panel.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: P,
    along: P,
    out: P,
}

fn line(r: impl IntoIterator<Item = P>) -> String {
    r.into_iter()
        .enumerate()
        .map(|(i, p)| format!("{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, p[0], p[1]))
        .collect::<String>()
        + "Z"
}

fn circle(c: P, r: f32) -> Vec<P> {
    (0..28)
        .map(|i| (i as f32 / 28.0 * TAU).sin_cos())
        .map(|(s, k)| [c[0] + r * k, c[1] + r * s])
        .collect()
}

/// Bent lines through (control point, end) pairs.
fn bent(start: P, to: &[(P, P)]) -> Vec<P> {
    let mut v = vec![start];
    for (c, e) in to {
        let a = v[v.len() - 1];
        v.extend(
            (1..=8)
                .map(|i| i as f32 / 8.0)
                .map(|t| lerp(lerp(a, *c, t), lerp(*c, *e, t), t)),
        );
    }
    v
}

/// The rings of a stamp one unit wide: the edge of the panel lies at 0, outside is above it.
fn rings(name: &str) -> Vec<Vec<P>> {
    let turned = |s: &str, up: f32| {
        vec![
            geom::shape(s, crate::model::Rect::new(-0.5, -0.5, 0.5, 0.5))
                .into_iter()
                .map(|p| [p[0], up - p[1]])
                .collect(),
        ]
    };
    match name {
        "Cloud" => vec![
            circle([0.0, 0.26], 0.29),
            circle([-0.28, 0.1], 0.21),
            circle([0.28, 0.1], 0.21),
            vec![[-0.4, -0.1], [0.4, -0.1], [0.4, 0.05], [-0.4, 0.05]],
        ],
        "Spike" => vec![vec![[-0.33, -0.1], [0.33, -0.1], [0.0, 1.0]]],
        "Wave" => {
            let mut v: Vec<P> = (0..=20)
                .map(|i| i as f32 / 20.0 - 0.5)
                .map(|x| [x, 0.21 * (1.0 + (x * TAU).cos()) - 0.005])
                .collect();
            v.extend([[0.5, -0.1], [-0.5, -0.1]]);
            vec![v]
        }
        "Drip" => {
            let mut v = bent([-0.42, -0.02], &[([-0.17, 0.0], [-0.14, 0.4])]);
            v.push([-0.14, 0.75]);
            v.extend(
                (1..=10)
                    .map(|i| i as f32 / 10.0 * TAU / 2.0)
                    .map(|a| [-0.14 * a.cos(), 0.78 + 0.16 * a.sin()]),
            );
            v.push([0.14, 0.4]);
            v.extend(
                bent([0.14, 0.4], &[([0.17, 0.0], [0.42, -0.02])])
                    .into_iter()
                    .skip(1),
            );
            v.extend([[0.42, -0.1], [-0.42, -0.1]]);
            vec![v]
        }
        "Flame" => {
            let mut v = bent(
                [-0.42, -0.08],
                &[
                    ([-0.55, 0.3], [-0.3, 0.6]),
                    ([-0.32, 0.38], [-0.17, 0.28]),
                    ([-0.2, 0.7], [0.06, 1.0]),
                    ([0.0, 0.62], [0.18, 0.3]),
                    ([0.3, 0.42], [0.31, 0.68]),
                    ([0.56, 0.3], [0.42, -0.08]),
                ],
            );
            v.dedup();
            vec![v]
        }
        "Torn" => vec![vec![
            [-0.5, -0.1],
            [-0.44, 0.12],
            [-0.33, 0.02],
            [-0.25, 0.27],
            [-0.14, 0.1],
            [-0.04, 0.38],
            [0.05, 0.14],
            [0.14, 0.24],
            [0.21, 0.06],
            [0.33, 0.3],
            [0.4, 0.04],
            [0.5, -0.1],
        ]],
        "Crack" => vec![vec![
            [-0.17, -0.1],
            [0.18, -0.1],
            [0.05, 0.3],
            [0.2, 0.36],
            [-0.06, 1.0],
            [0.0, 0.52],
            [-0.17, 0.44],
        ]],
        "Bite" => vec![
            (0..72)
                .map(|i| i as f32 / 72.0 * TAU)
                .map(|a| (a, 0.42 + 0.08 * (a * 4.0).sin().abs()))
                .map(|(a, r)| [r * a.cos(), r * a.sin() + 0.04])
                .collect(),
        ],
        "Steps" => vec![vec![
            [-0.5, -0.1],
            [-0.5, 0.18],
            [-0.3, 0.18],
            [-0.3, 0.36],
            [-0.1, 0.36],
            [-0.1, 0.54],
            [0.1, 0.54],
            [0.1, 0.36],
            [0.3, 0.36],
            [0.3, 0.18],
            [0.5, 0.18],
            [0.5, -0.1],
        ]],
        "Puzzle tab" => vec![
            circle([0.0, 0.42], 0.27),
            vec![[-0.13, -0.1], [0.13, -0.1], [0.13, 0.3], [-0.13, 0.3]],
        ],
        "Ears" => vec![
            vec![[-0.5, -0.1], [-0.08, -0.1], [-0.38, 0.62]],
            vec![[0.08, -0.1], [0.5, -0.1], [0.38, 0.62]],
        ],
        "Heart" => turned("Heart", 0.22),
        "Star" => turned("Star", 0.2),
        _ => vec![circle([0.0, 0.06], 0.49)],
    }
}

/// The outline after pressing the stamps, or nothing when too little of the panel would stay.
pub fn press(poly: &[P], stamps: &[Vec<P>], inward: bool) -> Option<Vec<P>> {
    let mut all = vec![poly.to_vec()];
    all.extend_from_slice(stamps);
    let out = clip::trace(&all, |r, p| {
        let own = r[0].winding(p) != 0;
        if own != inward {
            own
        } else {
            r[1..].iter().any(|s| s.winding(p) != 0) != inward
        }
    });
    let mut v = out
        .into_iter()
        .max_by(|a, b| geom::area(a).total_cmp(&geom::area(b)))?;
    let was = geom::area(poly);
    if geom::area(&v) < (was.abs() * 0.3).max(16.0) {
        return None;
    }
    if was < 0.0 {
        v.reverse();
    }
    Some(v)
}

fn long(poly: &[P]) -> Vec<f32> {
    (0..poly.len())
        .map(|i| geom::len(sub(poly[(i + 1) % poly.len()], poly[i])))
        .collect()
}

/// The way along the outline to the place nearest to `p`, and how far it is.
pub fn locate(poly: &[P], p: P) -> (f32, f32) {
    let (mut s, mut best) = (0.0, (0.0, f32::MAX));
    for (i, l) in long(poly).into_iter().enumerate() {
        let a = poly[i];
        let d = sub(poly[(i + 1) % poly.len()], a);
        let t = (dot(sub(p, a), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
        let off = geom::len(sub(p, add(a, mul(d, t))));
        if off < best.1 {
            best = (s + l * t, off);
        }
        s += l;
    }
    best
}

pub fn around(poly: &[P]) -> f32 {
    long(poly).iter().sum()
}

fn point(poly: &[P], s: f32) -> P {
    let l = long(poly);
    let mut s = s.rem_euclid(l.iter().sum::<f32>().max(1e-6));
    for (i, l) in l.iter().enumerate() {
        if s <= *l && *l > 0.0 {
            return lerp(poly[i], poly[(i + 1) % poly.len()], s / l);
        }
        s -= l;
    }
    poly[0]
}

/// The place `s` mm along the outline. The direction is taken from a piece `reach` mm long to
/// each side, so on a corner the stamp points along its middle.
pub fn spot(poly: &[P], s: f32, reach: f32) -> Spot {
    // With a positive area the outside lies on the left of the way. The other way round turns it back.
    let k = if geom::area(poly) < 0.0 { -1.0 } else { 1.0 };
    let along = mul(norm(sub(point(poly, s + reach), point(poly, s - reach))), k);
    Spot {
        at: point(poly, s),
        along,
        out: [along[1], -along[0]],
    }
}

/// Places for stamps all around: as many as fit between the corners, evenly.
/// Those `tall` ones that go into the panel stay away from the corners, where they would meet.
pub fn places(poly: &[P], size: f32, tall: f32) -> Vec<(Spot, f32)> {
    let n = poly.len();
    let l = long(poly);
    let total: f32 = l.iter().sum();
    let ways: Vec<P> = (0..n)
        .map(|i| norm(sub(poly[(i + 1) % n], poly[i])))
        .collect();
    let mut s = 0.0;
    let mut stops = vec![];
    for i in 0..n {
        if dot(ways[(i + n - 1) % n], ways[i]) < 0.85 {
            stops.push(s);
        }
        s += l[i];
    }
    let tall = if stops.is_empty() { 0.0 } else { tall };
    if stops.is_empty() {
        stops.push(0.0);
    }
    let mut out = vec![];
    for (i, a) in stops.iter().enumerate() {
        let b = stops.get(i + 1).copied().unwrap_or(stops[0] + total);
        // A side too short for that takes one stamp in the middle.
        let (a, b) = if tall == 0.0 {
            (*a, b)
        } else {
            let room = (b - a - 2.0 * tall).max(if b - a > size { size } else { 0.0 });
            ((a + b - room) / 2.0, (a + b + room) / 2.0)
        };
        let many = ((b - a) / size).round() as usize;
        if many == 0 {
            continue;
        }
        let step = (b - a) / many as f32;
        out.extend((0..many).map(|j| (spot(poly, a + step * (j as f32 + 0.5), step * 0.2), step)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rect;

    fn lay(name: &str, s: Spot, size: f32, inward: bool) -> Vec<Vec<P>> {
        Cut::built_in(name).lay(s, Way::plain(size, inward))
    }

    #[test]
    fn the_picture_lies_exactly_under_its_outline() {
        let c = Cut::drawn("Duck").unwrap();
        let mut v = Rect::new(10.0, 10.0, 90.0, 70.0).poly();
        for turn in [false, true] {
            if turn {
                v.reverse();
            }
            for side in [[40.0, 10.0], [90.0, 40.0], [40.0, 70.0], [10.0, 40.0]] {
                for (inward, flip) in [(false, false), (false, true), (true, false), (true, true)] {
                    let at = spot(&v, locate(&v, side).0, 2.0);
                    let w = Way {
                        size: 20.0,
                        inward,
                        flip,
                        sunk: 0.05,
                    };
                    let (ring, o) = (c.lay(at, w).remove(0), c.object(at, w).unwrap());
                    // The outline in the measure of the object fits its drawing: the tail is on the right.
                    let l: Vec<P> = ring
                        .iter()
                        .map(|p| o.to_local(*p))
                        .map(|p| [if flip { -p[0] } else { p[0] }, p[1]])
                        .collect();
                    let b = geom::bbox(&l);
                    assert!(
                        b.x0 > -o.size[0] / 2.0 - 0.1
                            && b.x1 < o.size[0] / 2.0 + 0.1
                            && b.y0 > -o.size[1] / 2.0 - 0.1
                            && b.y1 < o.size[1] / 2.0 + 0.1
                    );
                    let top = |r: bool| {
                        l.iter()
                            .filter(|p| (p[0] > 0.0) == r)
                            .fold(0.0f32, |m, p| m.min(p[1]))
                    };
                    assert!(
                        top(false) < top(true) - 0.5,
                        "the head stands higher than the tail {side:?} {inward} {flip}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_stamp_grows_or_bites_the_edge() {
        for (w, turn) in [(90.0, false), (60.0, true)] {
            let mut v = Rect::new(10.0, 10.0, 10.0 + w, 70.0).poly();
            if turn {
                v.reverse();
            }
            let was = geom::area(&v);
            for name in STAMPS {
                for size in [6.0, 14.0, 25.0] {
                    for side in [
                        [10.0 + w / 2.0, 8.0],
                        [9.0, 40.0],
                        [10.0 + w, 41.0],
                        [30.0, 71.0],
                    ] {
                        let (s, off) = locate(&v, side);
                        assert!(off < 2.1);
                        let at = spot(&v, s, size * 0.2);
                        let o = press(&v, &lay(name, at, size, false), false).unwrap();
                        let i = press(&v, &lay(name, at, size, true), true).unwrap();
                        assert!(
                            geom::area(&o) * was.signum() > was.abs() + size * size * 0.08,
                            "{name} {size} out"
                        );
                        assert!(
                            geom::area(&i) * was.signum() < was.abs() - size * size * 0.08,
                            "{name} {size} in"
                        );
                        assert!(!geom::crossed(&o) && !geom::crossed(&i), "{name}");
                        // Nothing changes away from the stamp.
                        let far = v.iter().filter(|c| geom::len(sub(**c, at.at)) > size * 1.3);
                        assert!(
                            far.clone().all(|c| geom::dist_to_poly(&o, *c) < 0.02
                                && geom::dist_to_poly(&i, *c) < 0.02),
                            "{name}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn stamps_go_all_around_evenly() {
        let v = Rect::new(0.0, 0.0, 80.0, 40.0).poly();
        let p = places(&v, 10.0, 0.0);
        assert_eq!(p.len(), 24);
        assert!(p.iter().all(|s| (s.1 - 10.0).abs() < 0.01));
        for name in STAMPS {
            for inward in [false, true] {
                let all: Vec<Vec<P>> = p
                    .iter()
                    .flat_map(|(s, step)| lay(name, *s, step * 0.98, inward))
                    .collect();
                let q = press(&v, &all, inward).unwrap_or_else(|| panic!("{name} {inward}"));
                assert!((geom::area(&q).abs() > 3200.0) != inward, "{name}");
            }
        }
        assert!(
            places(
                &geom::shape("Circle", Rect::new(0.0, 0.0, 50.0, 50.0)),
                10.0,
                5.0
            )
            .len()
                > 12
        );
    }

    #[test]
    fn a_stamp_cannot_eat_the_panel() {
        let v = Rect::new(0.0, 0.0, 20.0, 20.0).poly();
        assert!(press(&v, &lay("Round", spot(&v, 10.0, 2.0), 60.0, true), true).is_none());
    }
}
