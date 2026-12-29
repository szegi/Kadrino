//! Line drawings for stamps, kept in `assets/stamps.txt`: each is made of parts whose common outline
//! becomes the stamp, and of lines on top.
use std::fmt::Write;
use std::sync::LazyLock;

pub const GROUPS: [&str; 13] = [
    "Animals",
    "Dinosaurs",
    "Mythical animals",
    "Characters",
    "Fruit",
    "Vegetables",
    "Toys",
    "Board games",
    "Nature",
    "City",
    "Vehicles",
    "Things",
    "Fantasy",
];
/// Groups of things with a face.
pub const ALIVE: [&str; 4] = ["Animals", "Dinosaurs", "Mythical animals", "Characters"];

pub struct Drawing {
    pub group: &'static str,
    pub name: &'static str,
    pub w: u32,
    pub h: u32,
    /// The lines alone, for the edge of a panel.
    pub svg: String,
    /// The same with a white middle, for a picture. Both colours can be changed.
    pub full: String,
}

pub static DRAWINGS: LazyLock<Vec<Drawing>> =
    LazyLock::new(|| read(include_str!("../assets/stamps.txt")));

pub fn find(name: &str) -> Option<&'static Drawing> {
    DRAWINGS.iter().find(|d| d.name == name)
}

pub fn of(group: &str) -> impl Iterator<Item = &'static Drawing> {
    DRAWINGS.iter().filter(move |d| d.group == group)
}

const LINE: f32 = 5.0;
const HOLE: &str = "rgb(0,0,0)";

fn read(all: &'static str) -> Vec<Drawing> {
    let (mut v, mut group) = (vec![], "");
    for part in all.split("\n= ") {
        // The first piece holds the head of the file; a new group stands at the end of the drawing before it.
        let (lines, next) = part
            .split_once("\n@ ")
            .map_or((part, None), |(a, b)| (a, Some(b.trim())));
        if let Some((name, w, h)) = lines.lines().next().and_then(head) {
            let (svg, full) = draw(w, h, lines.lines().skip(1));
            v.push(Drawing {
                group,
                name,
                w,
                h,
                svg,
                full,
            });
        }
        group = next.unwrap_or(group);
    }
    v
}

/// "Name width height"
fn head(l: &'static str) -> Option<(&'static str, u32, u32)> {
    let mut p = l.rsplitn(3, ' ');
    let (h, w, name) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?);
    Some((name, w, h))
}

fn draw(w: u32, h: u32, lines: impl Iterator<Item = &'static str>) -> (String, String) {
    // The outlines, the holes cut in them, and the lines on top.
    let (mut ink, mut hole, mut top) = (String::new(), String::new(), String::new());
    for (kind, d) in lines.filter_map(|l| l.split_once(' ')) {
        let put = |to: &mut String, s: String| {
            to.push_str(&s);
            if kind.ends_with('*') {
                let _ = write!(to, r#"<g transform="matrix(-1 0 0 1 {w} 0)">{s}</g>"#);
            }
        };
        let n: Vec<&str> = d.split(' ').collect();
        match kind.as_bytes()[0] {
            b'P' | b'E' => {
                let s = if kind.starts_with('P') {
                    format!(r#"<path d="{d}""#)
                } else {
                    let turn = n.get(4).map_or(String::new(), |t| {
                        format!(r#" transform="rotate({t} {} {})""#, n[0], n[1])
                    });
                    format!(
                        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}"{turn}"#,
                        n[0], n[1], n[2], n[3]
                    )
                };
                put(&mut ink, format!(r#"{s} stroke-width="{}"/>"#, 2.0 * LINE));
                put(&mut hole, format!(r#"{s} stroke="none"/>"#));
            }
            b'L' => {
                let (thick, d) = d.split_once(' ').unwrap_or(("0", d));
                let wide = thick.parse::<f32>().unwrap_or(0.0) + 2.0 * LINE;
                put(
                    &mut ink,
                    format!(r#"<path d="{d}" fill="none" stroke-width="{wide}"/>"#),
                );
                put(
                    &mut hole,
                    format!(
                        r##"<path d="{d}" fill="none" stroke="{HOLE}" stroke-width="{thick}"/>"##
                    ),
                );
            }
            b'F' => put(
                &mut top,
                format!(r##"<path d="{d}" fill="#111111" stroke-width="2"/>"##),
            ),
            b'.' => put(
                &mut top,
                format!(
                    r##"<circle cx="{}" cy="{}" r="{}" fill="#111111" stroke="none"/>"##,
                    n[0], n[1], n[2]
                ),
            ),
            _ => put(&mut top, format!(r#"<path d="{d}"/>"#)),
        }
    }
    // A little room around, so that the sides stay smooth.
    let (fw, fh) = (w + 6, h + 6);
    let round = r#"stroke-linecap="round" stroke-linejoin="round""#;
    let start = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{fw}" height="{fh}" viewBox="-3 -3 {fw} {fh}">"##
    );
    let over = format!(r##"<g fill="none" stroke-width="{LINE}">{top}</g></g></svg>"##);
    let dark = format!(r##"<g fill="#111111" stroke="#111111" {round}>"##);
    let full = format!(
        r##"{start}{dark}{ink}<g fill="#ffffff">{}</g>{over}"##,
        hole.replace(HOLE, "#ffffff")
    );
    // The colours of the mask are written as `rgb()`, so that the list of colours leaves them out.
    let svg = format!(
        r##"{start}<mask id="in" maskUnits="userSpaceOnUse" x="-3" y="-3" width="{fw}" height="{fh}"><rect x="-3" y="-3" width="{fw}" height="{fh}" fill="rgb(255,255,255)"/><g fill="{HOLE}" {round}>{hole}</g></mask>{dark}<g mask="url(#in)">{ink}</g>{over}"##
    );
    (svg, full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_is_whole_and_has_one_outline() {
        assert!(DRAWINGS.len() > 140 && GROUPS.iter().all(|g| of(g).count() >= 8));
        for (i, d) in DRAWINGS.iter().enumerate() {
            assert!(
                GROUPS.contains(&d.group) && !DRAWINGS[..i].iter().any(|o| o.name == d.name),
                "{}",
                d.name
            );
            let img =
                crate::render::to_image(&crate::render::thumb(&d.svg, 420.0).unwrap()).to_rgba8();
            let (w, h) = img.dimensions();
            // Nothing is cut off by the side of the drawing.
            let side = (0..w)
                .flat_map(|x| [(x, 0), (x, h - 1)])
                .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
            assert!(
                side.into_iter().all(|(x, y)| img.get_pixel(x, y)[3] < 200),
                "{} is cut off",
                d.name
            );
            assert_eq!(crate::contour::pieces(&img).len(), 1, "{}", d.name);
            let c = crate::stamp::Cut::drawn(d.name).unwrap();
            let b = crate::geom::bbox(&c.rings[0]);
            assert!(b.h() / b.w() > 0.3, "{}", d.name);
            // The picture has the same lines, and white where paper shows through the stamp.
            assert_eq!(
                crate::render::svg_colors(d.svg.as_bytes()),
                ["#111111"],
                "{}",
                d.name
            );
            let mut c = crate::render::svg_colors(d.full.as_bytes());
            c.sort();
            assert_eq!(c, ["#111111", "#ffffff"], "{}", d.name);
            let full =
                crate::render::to_image(&crate::render::thumb(&d.full, 420.0).unwrap()).to_rgba8();
            let other = img
                .pixels()
                .zip(full.pixels())
                .filter(|(a, b)| {
                    if a[3] > 250 {
                        b[0] > 60 || b[3] < 250
                    } else {
                        a[3] < 5 && b[3] > 250 && b[0] < 200
                    }
                })
                .count();
            assert!(other < 60, "{} {other}", d.name);
            assert!(
                full.pixels().filter(|p| p[3] > 250 && p[0] > 250).count() * 9
                    > full.pixels().len(),
                "{}",
                d.name
            );
        }
    }
}
