//! Drawings of single things for the brush of things: trees, grass and people, each a little
//! different. A thing stands at [0, 0] and is about 100 units tall.
use crate::assets::{self, CharSpec, Face, Hair, Outfit, Pose, SKINS, View, hex};
use crate::geom::{add, mul, sub};
use crate::model::*;
use crate::pose::{self, Joint};
use crate::things::{Art, Dice, Family, Gaze, Item, What, mix, pen};
use std::f32::consts::{PI, TAU};
use std::fmt::Write;

/// Height of a person and the place of the feet in the units of `assets::character`.
pub(crate) const TALL: f32 = 385.0;
pub(crate) const FEET: f32 = 192.0;

pub(crate) fn draw(what: What, it: &Item, a: &Art) -> String {
    // Width of the main lines in the units of the drawing.
    let w = pen(it.size) * 100.0 / it.size.max(0.01);
    // Outlines have no greys, so far rows are drawn with a thinner pen.
    let thin = if a.drawn() { 1.0 - it.pale * 1.3 } else { 1.0 };
    let w = w * thin;
    let mut d = Dice::new(it.key);
    let tone = tint(a.tone.unwrap_or(what.tone()), &mut d, a.vary);
    let tone = if what == What::Clouds {
        // Clouds are white or a little grey, never green or yellow.
        mix(
            a.tone.unwrap_or(what.tone()),
            [198, 210, 228],
            d.one() * 0.4 * a.vary,
        )
    } else {
        tone
    };
    let kind = it.key & 15;
    match what {
        _ if it.low && what == What::Bare => grass(&mut d, a, [150, 146, 104], w * 0.5, false),
        _ if it.low => bush(&mut d, a, mix(tone, [40, 90, 60], 0.25), w * 0.8),
        What::Leafy => match kind % 7 {
            0 | 4 => oak(&mut d, a, tone, w),
            2 => poplar(&mut d, a, tone, w),
            5 => birch(&mut d, a, tone, w),
            _ => round_tree(&mut d, a, tone, w),
        },
        What::Spruce => spruce(&mut d, a, tone, w, kind),
        What::Bare => bare(&mut d, a, tone, w),
        What::Grass => grass(&mut d, a, tone, w * 0.6, kind % 4 == 1),
        _ if what.manga() => {
            // The drawing may be mirrored later, and the eyes must not.
            let side = if it.flip { -1.0 } else { 1.0 };
            let eyes = it.gaze.map(|g| {
                let l = g.to[0].hypot(g.to[1]).max(1e-3) * if g.flee { -1.0 } else { 1.0 };
                [g.to[0] / l * side, g.to[1] / l]
            });
            crate::manga::draw(what, &mut Dice::new(it.key), a, w, kind, eyes)
        }
        _ if what.family() == Family::Plants => crate::sights::draw(what, &mut d, a, tone, w, kind),
        _ => {
            let mut who = person(what, it.key, a, it.gaze);
            who.line *= thin;
            let mm = it.size / TALL;
            let s = assets::character_at(&who, mm);
            let s = if a.ink == BLACK {
                s
            } else {
                s.replace("#111111", &hex(a.ink))
            };
            // Half clear glasses would turn the lines behind them grey.
            let s = if a.drawn() {
                s.replace(r#"fill-opacity="0.35""#, r#"fill-opacity="0""#)
            } else {
                s
            };
            let k = 100.0 / TALL;
            format!(
                r##"<g transform="translate(0 {:.3}) scale({k:.5})">{s}</g>"##,
                -FEET * k
            )
        }
    }
}

/// The colour of one of many: a little lighter, darker, warmer or colder.
fn tint(c: Rgb, d: &mut Dice, vary: f32) -> Rgb {
    let warm = mix(c, [222, 190, 70], d.one().powi(3) * 0.55 * vary);
    let to = if d.chance(0.5) { WHITE } else { [20, 50, 60] };
    mix(warm, to, d.one() * 0.26 * vary)
}

pub(crate) fn shape(o: &mut String, d: &str, fill: &str, line: Option<(Rgb, f32)>) {
    let _ = match line {
        Some((c, w)) => write!(
            o,
            r##"<path d="{d}" fill="{fill}" stroke="{}" stroke-width="{w:.2}"/>"##,
            hex(c)
        ),
        None => write!(o, r##"<path d="{d}" fill="{fill}"/>"##),
    };
}

pub(crate) fn line(o: &mut String, d: &str, c: Rgb, w: f32) {
    let _ = write!(
        o,
        r##"<path d="{d}" fill="none" stroke="{}" stroke-width="{w:.2}"/>"##,
        hex(c)
    );
}

// ------------------------------------------------------------------ trees

/// An outline of leaves: round bumps along an ellipse, flatter at the bottom.
pub(crate) fn leaves(d: &mut Dice, c: P, r: P, n: usize) -> String {
    let start = d.from(0.0, TAU);
    let mut at: Vec<P> = vec![];
    for i in 0..n {
        let t = start + (i as f32 + d.from(-0.27, 0.27)) / n as f32 * TAU;
        let (s, k) = t.sin_cos();
        let far = d.from(0.93, 1.07);
        let low = if s > 0.0 { 0.78 } else { 1.0 };
        at.push([c[0] + k * r[0] * far, c[1] + s * r[1] * far * low]);
    }
    let mut p = format!("M{:.2} {:.2}", at[0][0], at[0][1]);
    for i in 0..n {
        let (a, b) = (at[i], at[(i + 1) % n]);
        let l = crate::geom::len(sub(b, a));
        let _ = write!(
            p,
            "A{0:.2} {0:.2} 0 0 1 {1:.2} {2:.2}",
            l * d.from(0.53, 0.68),
            b[0],
            b[1]
        );
    }
    p + "z"
}

/// A crown: the dark side, the light side and a few leaves drawn inside.
fn crown(o: &mut String, d: &mut Dice, a: &Art, tone: Rgb, w: f32, c: P, r: P) {
    let n = ((r[0] + r[1]) * 0.21).round().clamp(7.0, 14.0) as usize;
    let dark = mix(tone, [22, 60, 66], 0.24);
    let body = leaves(d, c, r, n);
    shape(o, &body, &a.fill(dark), Some((a.ink, w * 2.0)));
    // The outline is drawn under the inside, so a crown in front covers half of the line behind it.
    shape(o, &body, &a.fill(dark), None);
    if !a.drawn() {
        let light = leaves(
            d,
            [c[0] - r[0] * 0.1, c[1] - r[1] * 0.12],
            [r[0] * 0.8, r[1] * 0.78],
            n.saturating_sub(1),
        );
        shape(o, &light, &hex(tone), None);
        let shine = leaves(
            d,
            [c[0] - r[0] * 0.26, c[1] - r[1] * 0.34],
            [r[0] * 0.42, r[1] * 0.36],
            6,
        );
        shape(o, &shine, &hex(mix(tone, [255, 250, 190], 0.3)), None);
    }
    // Edges of clumps of leaves: rows of bumps that follow the outline. Single arcs would look
    // like closed eyes.
    let mut p = String::new();
    let side = d.from(0.35, 0.8);
    for (mid, far, bumps) in [
        (side, d.from(0.62, 0.74), 4),
        (side + d.from(1.5, 2.1), d.from(0.45, 0.6), 2),
        (side - d.from(1.3, 1.8), d.from(0.35, 0.6), 3),
    ] {
        if bumps == 3 && !a.drawn() && d.chance(0.5) {
            continue;
        }
        let wide = 0.4 / far.max(0.5);
        let at = |i: f32| {
            let t: f32 = mid + (i - bumps as f32 / 2.0) * wide;
            [c[0] + t.cos() * r[0] * far, c[1] + t.sin() * r[1] * far]
        };
        for i in 0..bumps {
            let (from, to) = (at(i as f32), at(i as f32 + 1.0));
            if i == 0 {
                let _ = write!(p, "M{:.2} {:.2}", from[0], from[1]);
            }
            let s = crate::geom::len(crate::geom::sub(to, from)) * d.from(0.52, 0.66);
            let _ = write!(p, "A{s:.2} {s:.2} 0 0 1 {:.2} {:.2}", to[0], to[1]);
        }
    }
    line(o, &p, a.ink, w * 0.62);
}

/// A trunk from the ground to `top` with spread roots.
fn trunk(o: &mut String, d: &mut Dice, a: &Art, c: Rgb, w: f32, top: f32, half: f32) {
    let (x, l, r) = (
        d.from(-2.5, 2.5),
        d.from(1.7, 2.3) * half,
        d.from(1.7, 2.3) * half,
    );
    let body = format!(
        "M{:.2} 0Q{:.2} -3 {:.2} {:.2}L{:.2} {top:.2}H{:.2}L{:.2} {:.2}Q{:.2} -3 {:.2} 0Q{:.2} 1.6 {:.2} 0.6Q{:.2} 2 {:.2} 0z",
        -l,
        -half * 1.05,
        -half * 0.95,
        top * 0.35,
        x - half * 0.72,
        x + half * 0.72,
        half * 0.95,
        top * 0.35,
        half * 1.05,
        r,
        half * 0.8,
        0.0,
        -half * 0.8,
        -l
    );
    shape(o, &body, &a.fill(c), Some((a.ink, w)));
    if !a.drawn() {
        let side = format!(
            "M{:.2} -1Q{:.2} -4 {:.2} {:.2}L{:.2} {top:.2}H{:.2}L{:.2} {:.2}Q{:.2} -4 {:.2} -0.5z",
            half * 0.15,
            half * 0.1,
            half * 0.1,
            top * 0.35,
            x + half * 0.1,
            x + half * 0.55,
            half * 0.75,
            top * 0.35,
            half * 0.85,
            half * 1.35,
        );
        shape(o, &side, &hex(mix(c, [30, 22, 40], 0.28)), None);
    }
    let mut p = String::new();
    for _ in 0..3 {
        let (x, y) = (d.from(-0.55, 0.55) * half, top * d.from(0.12, 0.6));
        let _ = write!(
            p,
            "M{x:.2} {y:.2}q{:.2} {:.2} 0 {:.2}",
            d.from(-1.0, 1.0),
            -2.0,
            -d.from(3.0, 6.5)
        );
    }
    line(o, &p, a.ink, w * 0.55);
}

const BARK: Rgb = [138, 92, 58];

fn round_tree(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let foot = d.from(22.0, 36.0);
    let r = [d.from(25.0, 33.0), (100.0 - foot) / 2.0 + 5.0];
    let half = d.from(3.6, 5.0);
    let bark = tint(BARK, d, 0.5);
    trunk(&mut o, d, a, bark, w, -foot - 14.0, half);
    let c = [d.from(-3.0, 3.0), -100.0 + r[1]];
    crown(&mut o, d, a, tone, w, c, r);
    o
}

/// A wide tree with branches and several crowns.
fn oak(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let foot = d.from(26.0, 36.0);
    let half = d.from(4.6, 6.2);
    let bark = tint(mix(BARK, [90, 70, 60], 0.3), d, 0.5);
    let side = if d.chance(0.5) { 1.0 } else { -1.0 };
    let (x, y) = (d.from(19.0, 25.0), d.from(4.0, 13.0));
    let back = [-side * x * 0.9, -foot - 24.0 - y];
    let r = [d.from(19.0, 23.0), d.from(16.0, 20.0)];
    crown(&mut o, d, a, mix(tone, [22, 60, 66], 0.16), w, back, r);
    let mut p = String::new();
    for (s, l) in [(side, 1.0), (-side, 0.8)] {
        let _ = write!(
            p,
            "M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}",
            s,
            -foot * 0.72,
            s * 6.0,
            -foot * 1.05,
            s * 17.0 * l,
            -foot * 1.22
        );
    }
    line(&mut o, &p, a.ink, half * 0.8 + w * 2.0);
    let c = a.fill(bark);
    let _ = write!(
        o,
        r##"<path d="{p}" fill="none" stroke="{c}" stroke-width="{:.2}"/>"##,
        half * 0.8
    );
    trunk(&mut o, d, a, bark, w, -foot - 12.0, half);
    let r = [d.from(23.0, 28.0), d.from(23.0, 27.0)];
    let c = [side * d.from(-5.0, 3.0), -100.0 + r[1]];
    crown(&mut o, d, a, tone, w, c, r);
    let r = [d.from(18.0, 22.0), d.from(15.0, 18.0)];
    crown(
        &mut o,
        d,
        a,
        mix(tone, [255, 250, 190], 0.07),
        w,
        [side * x, -foot - 15.0 - y * 0.4],
        r,
    );
    o
}

fn poplar(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let foot = d.from(12.0, 20.0);
    let bark = tint(BARK, d, 0.5);
    let half = d.from(2.8, 3.8);
    trunk(&mut o, d, a, bark, w, -foot - 14.0, half);
    let r = [d.from(14.5, 18.5), (103.0 - foot) / 2.0 + 3.0];
    let c = [d.from(-2.0, 2.0), -103.0 + r[1]];
    crown(&mut o, d, a, mix(tone, [30, 110, 70], 0.2), w, c, r);
    o
}

fn birch(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let foot = d.from(34.0, 44.0);
    trunk(&mut o, d, a, [240, 238, 230], w, -foot - 16.0, 2.9);
    let mut p = String::new();
    for i in 0..5 {
        let y = -foot * (0.14 + 0.18 * i as f32) + d.from(-1.5, 1.5);
        let l = d.from(1.4, 3.0);
        let _ = if i % 2 == 0 {
            write!(p, "M-2.6 {y:.2}h{l:.2}")
        } else {
            write!(p, "M2.4 {y:.2}h-{l:.2}")
        };
    }
    line(&mut o, &p, a.ink, w * 0.9);
    let tone = mix(tone, [214, 220, 90], 0.3);
    let r = [d.from(18.0, 22.0), (100.0 - foot) / 2.0 + 5.0];
    let c = [d.from(-3.0, 3.0), -100.0 + r[1]];
    crown(&mut o, d, a, tone, w, c, r);
    o
}

fn bush(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let r = [d.from(40.0, 58.0), d.from(34.0, 46.0)];
    crown(&mut o, d, a, tone, w, [0.0, -r[1] * 0.72], r);
    if d.chance(0.6) {
        let s = if d.chance(0.5) { 1.0 } else { -1.0 };
        let q = [r[0] * 0.66, r[1] * 0.68];
        crown(
            &mut o,
            d,
            a,
            mix(tone, [255, 250, 190], 0.1),
            w,
            [s * r[0] * 0.85, -q[1] * 0.7],
            q,
        );
    }
    o
}

fn spruce(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let n = 4 + (kind % 4) as usize;
    let foot = d.from(7.0, 13.0);
    let wide = [27.0, 21.0, 31.0, 24.0, 18.0][kind as usize % 5] * d.from(0.93, 1.07);
    let bark = tint([112, 78, 56], d, 0.4);
    trunk(&mut o, d, a, bark, w, -foot - 8.0, 2.8);
    let step = (100.0 - foot) / (n as f32 + 0.75);
    let bend = d.from(-2.5, 2.5) * a.vary;
    let dark = mix(tone, [14, 40, 62], 0.36);
    for t in 0..n {
        let u = t as f32 / n as f32;
        let half = wide * (1.0 - u).powf(0.82) * d.from(0.92, 1.08) + 2.0;
        let low = -foot - step * t as f32;
        let top = [bend * (u + 1.0 / n as f32), (low - step * 1.75).max(-100.0)];
        let mid = bend * u;
        // The lower edge: branches that hang with their tips down.
        let teeth = ((half / 5.0).round() as usize).clamp(2, 6) * 2 + 1;
        let mut edge: Vec<P> = vec![];
        for i in 0..=teeth {
            let x = i as f32 / teeth as f32 * 2.0 - 1.0;
            let sag = (1.0 - x * x) * step * 0.22;
            let tip = if i % 2 == 0 { 0.0 } else { 1.0 };
            let x = x + if i == 0 || i == teeth {
                0.0
            } else {
                d.from(-0.05, 0.05)
            };
            edge.push([mid + x * half, low + sag - tip * step * d.from(0.17, 0.3)]);
        }
        // Both outer tips point down and out.
        edge[teeth][1] = low;
        let part = |edge: &[P], first: &str| {
            let mut p = String::from(first);
            for (i, q) in edge.iter().enumerate() {
                let _ = if i == 0 {
                    write!(p, "{:.2} {:.2}", q[0], q[1])
                } else {
                    let b = edge[i - 1];
                    write!(
                        p,
                        "Q{:.2} {:.2} {:.2} {:.2}",
                        (q[0] + b[0]) / 2.0,
                        b[1].max(q[1]) - (b[1] - q[1]).abs() * 0.25,
                        q[0],
                        q[1]
                    )
                };
            }
            p
        };
        let side = |s: f32| [top[0] + s * half * 0.26, top[1] + (low - top[1]) * 0.62];
        let (l, r) = (side(-1.0), side(1.0));
        let whole = part(
            &edge,
            &format!("M{:.2} {:.2}Q{:.2} {:.2} ", top[0], top[1], l[0], l[1]),
        ) + &format!("Q{:.2} {:.2} {:.2} {:.2}z", r[0], r[1], top[0], top[1]);
        let body = mix(tone, [250, 246, 180], u * 0.14);
        shape(&mut o, &whole, &a.fill(body), None);
        if !a.drawn() {
            let half = &edge[teeth / 2 + 1..];
            let shade = part(
                half,
                &format!(
                    "M{:.2} {:.2}Q{:.2} {:.2} ",
                    top[0],
                    top[1],
                    top[0] + 1.0,
                    (top[1] + low) / 2.0
                ),
            ) + &format!("Q{:.2} {:.2} {:.2} {:.2}z", r[0], r[1], top[0], top[1]);
            shape(&mut o, &shade, &hex(dark), None);
        }
        shape(&mut o, &whole, "none", Some((a.ink, w)));
        let mut p = String::new();
        for i in 0..2 + usize::from(a.drawn()) * 3 {
            let x = if a.drawn() {
                d.from(0.0, 0.7)
            } else {
                d.from(-0.6, 0.1)
            };
            let y = low - step * d.from(0.35, 0.95);
            let _ = write!(
                p,
                "M{:.2} {y:.2}q{:.2} {:.2} {:.2} {:.2}",
                mid + x * half * 0.7 + i as f32 * 0.2,
                x * 1.2,
                step * 0.12,
                x * 4.0,
                step * 0.24
            );
        }
        line(&mut o, &p, a.ink, w * 0.5);
    }
    o
}

/// A tree without leaves: every branch divides into thinner ones.
fn bare(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    struct Limb {
        at: P,
        way: f32,
        long: f32,
        half: f32,
        left: u32,
    }
    let mut p = String::new();
    let mut fine = String::new();
    let half = d.from(3.6, 5.0);
    let lean = d.from(-0.09, 0.09);
    let mut todo = vec![Limb {
        at: [0.0, 0.0],
        way: -PI / 2.0 + lean,
        long: d.from(25.0, 32.0),
        half,
        left: 5,
    }];
    let mut top = 0.0_f32;
    while let Some(b) = todo.pop() {
        let first = b.left == 5;
        let kink = d.from(-0.16, 0.16);
        let dir = |t: f32| [t.cos(), t.sin()];
        let m = add(b.at, mul(dir(b.way + kink), b.long * 0.5));
        let e = add(m, mul(dir(b.way - kink), b.long * 0.5));
        top = top.min(e[1]);
        let n = |t: f32, r: f32| mul([-t.sin(), t.cos()], r);
        let thin = b.half * if b.left == 1 { 0.25 } else { 0.68 };
        if b.left <= 2 {
            let _ = write!(
                fine,
                "M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}",
                b.at[0], b.at[1], m[0], m[1], e[0], e[1]
            );
        } else {
            let (r0, r1) = (
                n(b.way, b.half * if first { 1.25 } else { 1.0 }),
                n(b.way, thin),
            );
            let rm = mul(add(r0, r1), if first { 0.42 } else { 0.5 });
            let (u, v) = (sub(b.at, r0), add(b.at, r0));
            let _ = write!(
                p,
                "M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}A{4:.2} {4:.2} 0 0 1 {:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}z",
                u[0],
                u[1],
                m[0] - rm[0],
                m[1] - rm[1],
                e[0] - r1[0],
                e[1] - r1[1],
                e[0] + r1[0],
                e[1] + r1[1],
                m[0] + rm[0],
                m[1] + rm[1],
                v[0],
                v[1],
            );
            if first {
                // Roots.
                for s in [-1.0, 1.0] {
                    let x = d.from(1.9, 2.8) * half * s;
                    let (from, to) = (s * half * 0.2, s * half * 1.1);
                    let _ = if s < 0.0 {
                        write!(p, "M{x:.2} 0.6Q{to:.2} -2 {to:.2} -9H{from:.2}V0.6z")
                    } else {
                        write!(p, "M{from:.2} 0.6V-9H{to:.2}Q{to:.2} -2 {x:.2} 0.6z")
                    };
                }
            }
        }
        if b.left == 1 {
            continue;
        }
        let two = b.left > 1 && (first || d.chance(0.8));
        let spread = d.from(0.3, 0.62);
        let up = |t: f32| t + (-PI / 2.0 - t) * 0.14;
        let turn = d.from(-0.16, 0.16);
        for s in if two { vec![-1.0, 1.0] } else { vec![turn] } {
            todo.push(Limb {
                at: e,
                way: up(b.way + s * spread + turn),
                long: b.long * d.from(0.62, 0.84),
                half: b.half * if two { 0.62 } else { 0.68 },
                left: b.left - 1,
            });
        }
        // A twig from the side.
        if d.chance(0.55) && b.left > 2 {
            let s = if d.chance(0.5) { 1.0 } else { -1.0 };
            todo.push(Limb {
                at: m,
                way: up(b.way + s * d.from(0.6, 1.0)),
                long: b.long * d.from(0.4, 0.6),
                half: b.half * 0.36,
                left: 2,
            });
        }
    }
    let k = 100.0 / -top.min(-40.0);
    let c = a.fill(tone);
    let ink = hex(a.ink);
    let twig = half * 0.17;
    format!(
        r##"<g transform="scale({k:.4})"><path d="{fine}" fill="none" stroke="{ink}" stroke-width="{:.2}"/><path d="{p}" fill="{ink}" stroke="{ink}" stroke-width="{:.2}"/><path d="{p}" fill="{c}"/><path d="{fine}" fill="none" stroke="{}" stroke-width="{twig:.2}"/></g>"##,
        twig + w * if a.drawn() { 0.1 } else { 0.9 },
        w * 1.7,
        if a.drawn() { &ink } else { &c }
    )
}

// ------------------------------------------------------------------ grass

fn grass(d: &mut Dice, a: &Art, tone: Rgb, w: f32, flower: bool) -> String {
    let mut o = String::new();
    let n = 5 + (d.one() * 5.0) as i32;
    let mut v: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let x = (i as f32 + d.from(0.1, 0.9)) / n as f32 * 2.0 - 1.0;
            (x, d.from(48.0, 92.0) * (1.0 - 0.38 * x * x))
        })
        .collect();
    // The low ones at the sides lie behind.
    v.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    if flower {
        let (x, h) = (d.from(-8.0, 8.0), d.from(80.0, 104.0));
        let c = d.pick(&[
            [255, 255, 255],
            [246, 112, 122],
            [255, 206, 66],
            [150, 130, 230],
        ]);
        line(
            &mut o,
            &format!("M{x:.1} 0Q{:.1} {:.1} {x:.1} {:.1}", x + 6.0, -h * 0.5, -h),
            a.ink,
            w * 2.2,
        );
        let p: String = (0..5)
            .map(|i| {
                let (s, k) = (i as f32 / 5.0 * TAU + x).sin_cos();
                format!(
                    r##"<circle cx="{:.2}" cy="{:.2}" r="6.4"/>"##,
                    x + k * 7.6,
                    -h + s * 7.6
                )
            })
            .collect();
        let _ = write!(
            o,
            r##"<g fill="{}" stroke="{}" stroke-width="{w:.2}">{p}</g><circle cx="{x:.2}" cy="{:.2}" r="4.6" fill="{}"/>"##,
            a.fill(c),
            hex(a.ink),
            -h,
            if a.drawn() {
                hex(a.ink)
            } else {
                "#e8a020".into()
            }
        );
    }
    for (x, h) in v {
        let foot = x * 17.0;
        let tip = [foot + x * d.from(14.0, 36.0) + d.from(-7.0, 7.0), -h];
        let b = d.from(3.6, 5.6);
        let c = [foot + x * 5.0, -h * 0.62];
        let p = format!(
            "M{:.2} 1Q{:.2} {:.2} {:.2} {:.2}Q{:.2} {:.2} {:.2} 1z",
            foot - b,
            c[0] - b * 0.7,
            c[1],
            tip[0],
            tip[1],
            c[0] + b * 1.1,
            c[1] + 5.0,
            foot + b
        );
        let col = mix(
            tone,
            if d.chance(0.5) {
                [20, 70, 60]
            } else {
                [240, 240, 130]
            },
            d.one() * 0.3,
        );
        shape(&mut o, &p, &a.fill(col), Some((a.ink, w)));
    }
    o
}

// ------------------------------------------------------------------ people

/// Clothes that look well next to each other.
const CLOTHES: [Rgb; 16] = [
    [214, 60, 52],
    [58, 104, 176],
    [240, 190, 60],
    [74, 146, 96],
    [236, 236, 232],
    [122, 82, 158],
    [232, 120, 52],
    [70, 78, 98],
    [96, 178, 190],
    [226, 128, 152],
    [150, 104, 70],
    [42, 46, 58],
    [168, 200, 90],
    [172, 60, 84],
    [142, 170, 212],
    [210, 186, 150],
];
const TROUSERS: [Rgb; 7] = [
    [48, 74, 122],
    [52, 54, 64],
    [110, 86, 66],
    [88, 104, 124],
    [168, 150, 120],
    [70, 84, 66],
    [36, 40, 56],
];
const HAIRS: [Rgb; 9] = [
    [74, 46, 31],
    [34, 28, 30],
    [118, 72, 38],
    [212, 164, 84],
    [160, 74, 40],
    [52, 36, 32],
    [170, 168, 170],
    [92, 58, 40],
    [224, 200, 150],
];

/// Somebody from a crowd.
pub(crate) fn person(what: What, key: u32, a: &Art, gaze: Option<Gaze>) -> CharSpec {
    // Everybody runs like in a panic, only the dead go on as they were.
    let what = match gaze {
        Some(g) if g.flee && what != What::Zombies => What::Panic,
        _ => what,
    };
    let mut d = Dice::new(key ^ 0x3C3C);
    let (kind, dealt) = (key & 15, (key >> 4 & 15) as usize);
    let hair = [
        Hair::Short,
        Hair::Long,
        Hair::Side,
        Hair::Ponytail,
        Hair::Curly,
        Hair::Bob,
        Hair::Cap,
        Hair::Bun,
        Hair::Spiky,
        Hair::Bald,
        Hair::Short,
        Hair::Long,
        Hair::Mohawk,
    ][kind as usize % 13];
    // Long hair and dresses often go together, a mohawk with a suit seldom.
    let soft = matches!(hair, Hair::Long | Hair::Ponytail | Hair::Bun);
    let outfit = if soft && d.chance(0.45) {
        Outfit::Dress
    } else {
        d.pick(&[
            Outfit::Shirt,
            Outfit::Shirt,
            Outfit::Hoodie,
            Outfit::Stripes,
            Outfit::Coat,
            Outfit::Suit,
        ])
    };
    use Pose::*;
    let (poses, faces): (&[Pose], &[Face]) = match what {
        What::Fans => (
            &[Shock, Shock, Wave, Jump, Open, Good, Hero, Shock],
            &[
                Face::Happy,
                Face::Laugh,
                Face::Happy,
                Face::Love,
                Face::Surprised,
            ],
        ),
        What::Mob => (
            &[Punch, Shock, Point, Shock, Hero, Open, Stop],
            &[Face::Angry, Face::Angry, Face::Disgust, Face::Angry],
        ),
        What::Panic => (
            &[Run, Run, Run, Run, Fall],
            &[Face::Scared, Face::Surprised, Face::Cry, Face::Scared],
        ),
        What::Queue => (
            &[Stand, Hold, Crossed, Phone, Stand, Think],
            &[Face::Calm, Face::Blank, Face::Sleepy, Face::Calm, Face::Sad],
        ),
        What::Zombies => (
            &[Point],
            &[Face::Blank, Face::Disgust, Face::Angry, Face::Blank],
        ),
        What::Backs => (
            &[Stand, Stand, Stand, Crossed, Shock, Wave, Hold],
            &[Face::Calm],
        ),
        _ => (
            &[
                Stand, Stand, Crossed, Phone, Think, Hold, Shrug, Stand, Wave,
            ],
            &[
                Face::Calm,
                Face::Happy,
                Face::Aside,
                Face::Smug,
                Face::Blank,
                Face::Surprised,
                Face::Laugh,
                Face::Sleepy,
                Face::Calm,
            ],
        ),
    };
    let view = match what {
        _ if gaze.is_some() => gaze.map_or(View::Front, |g| g.view()),
        What::Backs => View::Back,
        What::Panic | What::Zombies => View::Turned,
        What::Queue => View::Side,
        What::Crowd => d.pick(&[
            View::Front,
            View::Front,
            View::Turned,
            View::Turned,
            View::Side,
        ]),
        _ => d.pick(&[View::Front, View::Front, View::Turned]),
    };
    let top = match a.tone {
        // A team or a uniform: everybody in shades of one colour.
        Some(c) => mix(
            c,
            if d.chance(0.5) { WHITE } else { [20, 24, 40] },
            d.one() * 0.35 * a.vary,
        ),
        None => CLOTHES[dealt],
    };
    let mut c = CharSpec {
        pose: d.pick(poses),
        face: d.pick(faces),
        hair,
        outfit,
        skin: if what == What::Zombies {
            d.pick(&[
                [142, 178, 118],
                [122, 164, 128],
                [164, 184, 132],
                [128, 156, 146],
            ])
        } else {
            SKINS[..5][(d.one() * 5.0) as usize % 5]
        },
        hair_color: d.pick(&HAIRS),
        top,
        bottom: d.pick(&TROUSERS),
        beard: !soft && outfit != Outfit::Dress && d.chance(0.2),
        glasses: view != View::Back && d.chance(0.17),
        outline: a.drawn(),
        ink: false,
        view,
        sweat: what == What::Panic && d.chance(0.5),
        ..CharSpec::default()
    };
    if what == What::Zombies {
        // Both arms reach forward.
        let arms = pose::Free::of(&c).arms;
        let far = if arms[0][2][0].abs() > arms[1][2][0].abs() {
            0
        } else {
            1
        };
        let to = add(arms[far][2], [0.0, d.from(20.0, 38.0)]);
        c = pose::pull(&c, Joint::Hand(1 - far), to, false);
    }
    if a.vary < 0.05 {
        return c;
    }
    // Nobody stands exactly like in the ready pose.
    let by = 26.0 * a.vary;
    let free = pose::Free::of(&c);
    let loud = matches!(what, What::Fans | What::Mob);
    for i in 0..2 {
        let held = matches!(c.pose, Crossed | Phone | Think | Hold);
        let (x, y) = if held {
            (0.12, 0.12)
        } else if loud && free.arms[i][2][1] < -60.0 {
            (1.6, 1.4)
        } else {
            (0.7, 0.5)
        };
        let to = add(free.arms[i][2], [d.from(-by, by) * x, d.from(-by, by) * y]);
        c = pose::pull(
            &c,
            Joint::Hand(i),
            pose::around(to, [0.0, 60.0], free.lean),
            false,
        );
    }
    if let Some(f) = &mut c.free {
        f.head += d.from(-14.0, 14.0) * a.vary;
        if what != What::Panic {
            f.lean += d.from(-4.0, 4.0) * a.vary;
        }
    }
    c
}

/// A small tuft for the foot of a wall.
pub(crate) fn tuft(key: u32, a: &Art, size: f32) -> String {
    let w = pen(size * 4.0) * 0.45 * 100.0 / size.max(0.01);
    grass(&mut Dice::new(key), a, [126, 172, 84], w, false)
}
