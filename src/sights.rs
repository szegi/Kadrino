//! More single things for the brush of things: houses, cars, palms, cacti, mushrooms, rocks,
//! flames, clouds and birds. As in `scenery`, a thing stands at [0, 0] and is about 100 units tall.
use crate::assets::hex;
use crate::geom::{add, lerp, mul, norm, sub};
use crate::masonry::ring;
use crate::model::*;
use crate::scenery::{line, shape};
use crate::things::{Art, Dice, What, mix};
use crate::trails::soft;
use std::f32::consts::{PI, TAU};
use std::fmt::Write;

const DARK: Rgb = [30, 28, 56];
const GLASS: Rgb = [176, 220, 240];

/// `tone` is the colour of this one, `kind` a number dealt so that neighbours differ.
pub(crate) fn draw(what: What, d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    match what {
        What::Town => house(d, a, w, kind),
        What::Cars => car(d, a, w, kind),
        What::Palms => palm(d, a, tone, w),
        What::Cacti => cactus(d, a, tone, w, kind),
        What::Mushrooms => mushrooms(d, a, tone, w, kind),
        What::Rocks => rock(d, a, tone, w),
        What::Flames => flame(d, a, tone, w),
        What::Clouds => cloud(d, a, tone, w),
        _ => bird(d, a, tone, w, kind),
    }
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> String {
    ring(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
}

pub(crate) fn disc(o: &mut String, c: P, r: f32, fill: &str, ink: Option<(Rgb, f32)>) {
    let _ = match ink {
        Some((i, w)) => write!(
            o,
            r##"<circle cx="{:.2}" cy="{:.2}" r="{r:.2}" fill="{fill}" stroke="{}" stroke-width="{w:.2}"/>"##,
            c[0],
            c[1],
            hex(i)
        ),
        None => write!(
            o,
            r##"<circle cx="{:.2}" cy="{:.2}" r="{r:.2}" fill="{fill}"/>"##,
            c[0], c[1]
        ),
    };
}

/// One of many paints, or shades of the chosen colour.
fn paint(d: &mut Dice, a: &Art, many: &[Rgb], kind: u32) -> Rgb {
    match a.tone {
        Some(c) => mix(
            c,
            if d.chance(0.5) { WHITE } else { DARK },
            d.one() * 0.4 * a.vary,
        ),
        None => many[kind as usize % many.len()],
    }
}

// ------------------------------------------------------------------ streets

fn house(d: &mut Dice, a: &Art, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let wall = paint(
        d,
        a,
        &[
            [240, 206, 150],
            [214, 116, 92],
            [150, 188, 204],
            [236, 226, 206],
            [186, 144, 172],
            [166, 190, 142],
            [228, 164, 104],
        ],
        kind,
    );
    let roof = d.pick(&[[158, 70, 58], [96, 86, 104], [128, 88, 66], [74, 98, 116]]);
    // What it is: 0 a cottage, 1 a tenement with a gable, 2 a block, 3 a tower.
    let form = [0, 1, 2, 0, 1, 3, 0, 2, 1, 0, 2, 1, 0][kind as usize % 13];
    let (half, high) = match form {
        0 => (d.from(27.0, 34.0), d.from(34.0, 46.0)),
        1 => (d.from(19.0, 25.0), d.from(68.0, 88.0)),
        2 => (d.from(24.0, 30.0), d.from(78.0, 112.0)),
        _ => (d.from(13.0, 16.0), d.from(82.0, 96.0)),
    };
    let ink = Some((a.ink, w));
    let thin = w * 0.6;
    if form < 2 && d.chance(0.75) {
        // The chimney stands behind the roof.
        let x = half * d.from(0.35, 0.55);
        shape(
            &mut o,
            &rect(x - 4.0, -high - 30.0, x + 4.0, -high),
            &a.fill([176, 92, 74]),
            ink,
        );
        shape(
            &mut o,
            &rect(x - 5.5, -high - 33.0, x + 5.5, -high - 28.0),
            &a.fill([140, 70, 62]),
            ink,
        );
    }
    let body = rect(-half, -high, half, 0.0);
    shape(&mut o, &body, &a.fill(wall), None);
    if !a.drawn() {
        shape(
            &mut o,
            &rect(half * 0.55, -high, half, 0.0),
            &hex(mix(wall, DARK, 0.16)),
            None,
        );
        shape(
            &mut o,
            &rect(-half, -7.0, half, 0.0),
            &hex(mix(wall, DARK, 0.28)),
            None,
        );
    }
    shape(&mut o, &body, "none", ink);
    // Windows in even rows, a few of them lit.
    let (cols, rows) = match form {
        0 => (2, 1),
        3 => (1, 3),
        _ => (
            if half > 23.0 { 3 } else { 2 },
            ((high - 24.0) / 19.0).floor().max(1.0) as i32,
        ),
    };
    let tall = if form == 0 { 14.0 } else { 11.0 };
    let door = d.pick(&[-1.0f32, 0.0, 1.0]);
    let place = |i: i32| ((i as f32 + 0.5) / cols as f32 * 2.0 - 1.0) * half * 0.9;
    let deep = high - if form == 0 { 8.0 } else { 7.0 };
    for r in 0..rows {
        for c in 0..cols {
            let x = place(c);
            let y = -deep + r as f32 * 19.0;
            let lit = d.chance(0.3);
            let s = 4.2 + 3.0 / cols as f32;
            let pane = rect(x - s, y, x + s, y + tall);
            let glass = if lit {
                [255, 226, 130]
            } else {
                [112, 156, 188]
            };
            shape(&mut o, &pane, &a.fill(glass), Some((a.ink, thin)));
            line(
                &mut o,
                &format!(
                    "M{x:.2} {y:.2}V{:.2}M{:.2} {:.2}H{:.2}",
                    y + tall,
                    x - s,
                    y + tall * 0.42,
                    x + s
                ),
                a.ink,
                thin * 0.7,
            );
            if form == 0 || form == 1 && d.chance(0.35) {
                shape(
                    &mut o,
                    &rect(x - s - 1.8, y + tall, x + s + 1.8, y + tall + 3.4),
                    &a.fill(if d.chance(0.5) {
                        [112, 168, 84]
                    } else {
                        [226, 220, 206]
                    }),
                    Some((a.ink, thin)),
                );
            }
        }
    }
    // The door, in a free place at the ground.
    let x = if form == 0 {
        0.0
    } else {
        door * half * 0.5 * f32::from(form != 3)
    };
    let dh = if form == 0 { 21.0 } else { 15.0 };
    let paint = d.pick(&[[120, 70, 52], [64, 108, 96], [150, 56, 56], [62, 76, 122]]);
    shape(
        &mut o,
        &format!(
            "M{:.2} 0V{:.2}Q{x:.2} {:.2} {:.2} {:.2}V0z",
            x - 5.2,
            -dh + 3.0,
            -dh - 2.5,
            x + 5.2,
            -dh + 3.0
        ),
        &a.fill(paint),
        Some((a.ink, thin)),
    );
    disc(&mut o, [x + 3.0, -dh * 0.45], 0.9, &hex(a.ink), None);
    match form {
        0 => {
            let e = half + 5.0;
            let top = high + d.from(22.0, 30.0);
            let slope = half * d.from(0.42, 0.72);
            let p = ring(&[
                [-e, -high + 2.0],
                [-slope, -top],
                [slope, -top],
                [e, -high + 2.0],
            ]);
            shape(&mut o, &p, &a.fill(roof), ink);
            let mut tiles = String::new();
            for i in 0..7 {
                let (x, t) = (d.from(-0.7, 0.7) * slope, d.from(0.15, 0.85));
                let y = -high - (top - high) * t;
                let _ = write!(tiles, "M{:.2} {y:.2}q2.5 3 5 0", x - 2.5 + i as f32 * 0.3);
            }
            line(&mut o, &tiles, a.ink, thin * 0.7);
        }
        1 => {
            let s = half / 3.0;
            let p = if d.chance(0.5) {
                // A gable with steps.
                let mut v = vec![[-half - 1.5, -high]];
                for i in 0..3 {
                    let x = -half - 1.5 + i as f32 * s;
                    v.extend([
                        [x, -high - 7.0 * (i + 1) as f32],
                        [x + s, -high - 7.0 * (i + 1) as f32],
                    ]);
                }
                let r: Vec<P> = v.iter().rev().map(|p| [-p[0], p[1]]).collect();
                v.extend(r);
                ring(&v)
            } else {
                ring(&[
                    [-half - 3.0, -high],
                    [0.0, -high - 26.0],
                    [half + 3.0, -high],
                ])
            };
            shape(&mut o, &p, &a.fill(mix(wall, roof, 0.55)), ink);
            disc(
                &mut o,
                [0.0, -high - 8.5],
                3.6,
                &a.fill([112, 156, 188]),
                Some((a.ink, thin)),
            );
        }
        2 => {
            shape(
                &mut o,
                &rect(-half - 2.5, -high - 5.0, half + 2.5, -high),
                &a.fill(mix(wall, DARK, 0.3)),
                ink,
            );
            if d.chance(0.6) {
                let x = half * d.from(-0.6, 0.6);
                let y = -high - 5.0;
                line(
                    &mut o,
                    &format!(
                        "M{x:.2} {y:.2}v-14M{:.2} {:.2}h9M{:.2} {:.2}h6",
                        x - 4.5,
                        y - 12.0,
                        x - 3.0,
                        y - 8.5
                    ),
                    a.ink,
                    w * 0.8,
                );
            }
        }
        _ => {
            let e = half + 4.0;
            let p = ring(&[[-e, -high], [0.0, -high - 36.0], [e, -high]]);
            shape(&mut o, &p, &a.fill(roof), ink);
            line(
                &mut o,
                &format!("M0 {:.2}v-9l7 2.5l-7 2.5", -high - 36.0),
                a.ink,
                w * 0.8,
            );
        }
    }
    o
}

fn car(d: &mut Dice, a: &Art, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let mut c = paint(
        d,
        a,
        &[
            [214, 62, 54],
            [66, 128, 200],
            [240, 238, 232],
            [92, 156, 98],
            [72, 74, 90],
            [238, 150, 60],
            [130, 196, 206],
        ],
        kind,
    );
    // It drives to the right: outline, windows and the places of the wheels.
    let form = [0, 1, 2, 3, 0, 4, 2, 0, 1, 5, 0, 2, 4, 1, 0, 2][kind as usize % 16];
    let taxi = form == 4;
    if taxi && a.tone.is_none() {
        c = [250, 200, 50];
    }
    let ink = Some((a.ink, w));
    let (body, glass, wheels): (&str, &[&str], [f32; 2]) = match form {
        // A van.
        1 => (
            "M-104 -20V-92Q-104 -102 -94 -102H44Q58 -102 66 -90L82 -62L100 -54Q108 -50 108 -40V-20Q108 -14 100 -14H-98Q-104 -14 -104 -20z",
            &["M28 -90H44Q52 -90 57 -81L67 -62H28z"],
            [-62.0, 66.0],
        ),
        // A small one.
        2 | 5 => (
            "M-82 -22V-54Q-80 -66 -66 -70L-50 -94Q-46 -100 -36 -100H12Q22 -100 28 -92L48 -64L74 -57Q84 -54 84 -42V-22Q84 -14 76 -14H-74Q-82 -14 -82 -22z",
            &[
                "M-52 -68L-40 -88H-12V-68z",
                "M-4 -68V-88H12Q17 -88 21 -82L31 -68z",
            ],
            [-48.0, 50.0],
        ),
        // A bus.
        3 => (
            "M-132 -22V-108Q-132 -118 -122 -118H118Q130 -118 131 -106L134 -56V-22Q134 -14 126 -14H-124Q-132 -14 -132 -22z",
            &[
                "M-120 -104H-86V-70H-120z",
                "M-78 -104H-44V-70H-78z",
                "M-36 -104H-2V-70H-36z",
                "M6 -104H40V-70H6z",
                "M100 -104H119L122 -62H100z",
            ],
            [-84.0, 80.0],
        ),
        _ => (
            "M-112 -24V-50Q-112 -60 -100 -62L-70 -66L-46 -90Q-40 -96 -30 -96H18Q28 -96 35 -90L62 -64L98 -57Q112 -54 112 -42V-24Q112 -14 102 -14H-102Q-112 -14 -112 -24z",
            &[
                "M-54 -65L-35 -84H-10V-65z",
                "M-2 -65V-84H17Q23 -84 27 -80L44 -65z",
            ],
            [-66.0, 68.0],
        ),
    };
    if taxi {
        shape(
            &mut o,
            &rect(-22.0, -109.0, 12.0, -95.0),
            &a.fill([250, 246, 230]),
            ink,
        );
    }
    shape(&mut o, body, &a.fill(c), ink);
    let nose = [82.0, 104.0, 80.0, 130.0, 108.0, 80.0][form as usize];
    let nose = if form == 0 { 108.0 } else { nose };
    let nose = if form == 1 { 104.0 } else { nose };
    let tail = [-109.0, -101.0, -79.0, -129.0, -109.0, -79.0][form as usize];
    if !a.drawn() {
        // The lower part is in the shade.
        shape(
            &mut o,
            &rect(tail, -32.0, nose - 1.0, -16.0),
            &hex(mix(c, DARK, 0.24)),
            None,
        );
        shape(
            &mut o,
            &rect(tail + 4.0, -52.0, nose - 14.0, -48.5),
            &hex(mix(c, WHITE, 0.45)),
            None,
        );
    }
    for g in glass {
        shape(&mut o, g, &a.fill(GLASS), Some((a.ink, w * 0.75)));
    }
    let mut thin = String::new();
    match form {
        3 => {
            shape(
                &mut o,
                "M50 -104H90V-20H50z",
                &a.fill(GLASS),
                Some((a.ink, w * 0.75)),
            );
            thin += "M70 -104V-20M-126 -62H44";
        }
        1 => thin += "M20 -96V-18M-96 -58H12M28 -50h9",
        2 | 5 => thin += "M-8 -66V-20M32 -62V-22M4 -52h9",
        _ => thin += "M-6 -63V-20M46 -62L40 -20M4 -52h9M-56 -62L-52 -44",
    }
    line(&mut o, &thin, a.ink, w * 0.6);
    // Lamps and bumpers.
    shape(
        &mut o,
        &rect(nose - 10.0, -46.0, nose, -35.0),
        &a.fill([255, 236, 150]),
        Some((a.ink, w * 0.7)),
    );
    shape(
        &mut o,
        &rect(tail, -46.0, tail + 7.0, -35.0),
        &a.fill([206, 44, 50]),
        Some((a.ink, w * 0.7)),
    );
    let r = if matches!(form, 1 | 3) { 21.0 } else { 19.0 };
    for x in wheels {
        // The arch of the body over the wheel.
        disc(&mut o, [x, -r + 1.0], r + 4.0, &hex(a.ink), None);
        disc(&mut o, [x, -r], r, &a.fill([52, 50, 62]), ink);
        disc(
            &mut o,
            [x, -r],
            r * 0.52,
            &a.fill([206, 210, 220]),
            Some((a.ink, w * 0.7)),
        );
        let t = d.from(0.0, TAU);
        let spokes: String = (0..5)
            .map(|i| (t + i as f32 / 5.0 * TAU).sin_cos())
            .map(|(s, k)| {
                format!(
                    "M{:.2} {:.2}L{:.2} {:.2}",
                    x + k * r * 0.14,
                    -r + s * r * 0.14,
                    x + k * r * 0.44,
                    -r + s * r * 0.44
                )
            })
            .collect();
        line(&mut o, &spokes, a.ink, w * 0.6);
    }
    o
}

// ------------------------------------------------------------------ nature

fn palm(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let (bend, top) = (d.from(-20.0, 20.0), -d.from(66.0, 80.0));
    let at = |t: f32| [bend * t * t, top * t];
    let wide = |t: f32| 5.4 - 2.6 * t + 3.0 * (1.0 - t).powi(6);
    let trunk = [172, 128, 84];
    let mut v: Vec<P> = (0..=8)
        .map(|i| i as f32 / 8.0)
        .map(|t| add(at(t), [-wide(t), 0.0]))
        .collect();
    v.extend(
        (0..=8)
            .rev()
            .map(|i| i as f32 / 8.0)
            .map(|t| add(at(t), [wide(t), 0.0])),
    );
    shape(&mut o, &ring(&v), &a.fill(trunk), Some((a.ink, w)));
    if !a.drawn() {
        let mut v: Vec<P> = (0..=8)
            .map(|i| i as f32 / 8.0)
            .map(|t| add(at(t), [wide(t) * 0.15, 0.0]))
            .collect();
        v.extend(
            (0..=8)
                .rev()
                .map(|i| i as f32 / 8.0)
                .map(|t| add(at(t), [wide(t) - w * 0.5, 0.0])),
        );
        shape(&mut o, &ring(&v), &hex(mix(trunk, DARK, 0.25)), None);
    }
    let rings: String = (1..9)
        .map(|i| (i as f32 + d.from(-0.2, 0.2)) / 9.5)
        .map(|t| {
            let (p, r) = (at(t), wide(t));
            format!("M{:.2} {:.2}q{:.2} 3.4 {:.2} 0", p[0] - r, p[1], r, r * 1.7)
        })
        .collect();
    line(&mut o, &rings, a.ink, w * 0.6);
    let c = at(1.0);
    // Leaves from the back ones to the front ones.
    let mut all: Vec<f32> = [0.33, 0.67, 0.2, 0.8, 0.05, 0.95, -0.08, 1.08]
        .map(|t| PI * (t + d.from(-0.04, 0.04)))
        .to_vec();
    if d.chance(0.5) {
        all.swap(0, 1);
    }
    for (j, turn) in all.into_iter().enumerate() {
        let (s, k) = turn.sin_cos();
        let long = d.from(36.0, 46.0);
        let tip = add(c, [k * long, -s * long * 0.55 + 19.0 * k.abs() + 2.0]);
        let mid = add(c, [k * long * 0.62, -s * long * 0.7 - 12.0]);
        let on = |t: f32| lerp(lerp(c, mid, t), lerp(mid, tip, t), t);
        let nor = |t: f32| {
            let e = norm(sub(on((t + 0.05).min(1.0)), on((t - 0.05).max(0.0))));
            let n = [-e[1], e[0]];
            if n[1] < 0.0 { mul(n, -1.0) } else { n }
        };
        let col = mix(
            tone,
            if j % 2 == 0 {
                [18, 70, 66]
            } else {
                [226, 232, 110]
            },
            d.from(0.04, 0.24),
        );
        // Smooth above, with cuts between the fingers below.
        let mut v: Vec<P> = (0..=8)
            .map(|i| i as f32 / 8.0)
            .map(|t| add(on(t), mul(nor(t), -4.2 * (t * PI).sin().max(0.0))))
            .collect();
        let m = 7;
        for i in (0..m).rev() {
            let (t0, t1) = ((i as f32 + 1.0) / m as f32, i as f32 / m as f32);
            let deep = 10.5 * (t1 * 2.6 + 0.55).min(1.0) * (1.12 - t1 * 0.75);
            v.push(add(on(t0 * 0.98), add(mul(nor(t0), deep), [k * 3.0, 0.0])));
            v.push(add(on(t1 + 0.03), mul(nor(t1), 2.2)));
        }
        shape(&mut o, &ring(&v), &a.fill(col), Some((a.ink, w * 0.85)));
        let rib: Vec<String> = (0..=6)
            .map(|i| on(i as f32 / 6.4))
            .map(|p| format!("{:.2} {:.2}", p[0], p[1]))
            .collect();
        line(&mut o, &format!("M{}", rib.join("L")), a.ink, w * 0.5);
    }
    for i in 0..(d.one() * 4.0) as i32 {
        let p = add(
            c,
            [i as f32 * 6.0 - 6.0 + d.from(-1.0, 1.0), d.from(3.0, 6.0)],
        );
        disc(
            &mut o,
            p,
            4.2,
            &a.fill([134, 88, 56]),
            Some((a.ink, w * 0.8)),
        );
    }
    o
}

/// A fat line with round ends: an arm of a cactus.
fn fat(o: &mut String, d: &str, a: &Art, c: Rgb, thick: f32, w: f32) {
    line(o, d, a.ink, thick + w * 2.0);
    line(o, d, if a.drawn() { WHITE } else { c }, thick);
}

fn cactus(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let bloom = d.pick(&[[246, 104, 150], [255, 196, 64], [250, 246, 240]]);
    let flower = |o: &mut String, c: P, r: f32| {
        let v: Vec<P> = (0..10)
            .map(|i| (i as f32 / 10.0 * TAU).sin_cos())
            .enumerate()
            .map(|(i, (s, k))| {
                let r = if i % 2 == 0 { r } else { r * 0.5 };
                add(c, [k * r, s * r])
            })
            .collect();
        shape(o, &soft(&v), &a.fill(bloom), Some((a.ink, w * 0.7)));
    };
    let shade = mix(tone, [16, 50, 66], 0.26);
    let mut spines = String::new();
    match kind % 4 {
        3 => {
            // A round one with ribs.
            let r = [d.from(27.0, 34.0), d.from(24.0, 30.0)];
            let c = [0.0, -r[1] * 0.92];
            let egg = |k: f32| {
                format!(
                    "M{:.2} {:.2}A{:.2} {:.2} 0 1 1 {:.2} {1:.2}A{2:.2} {3:.2} 0 1 1 {0:.2} {1:.2}z",
                    -r[0] * k,
                    c[1],
                    r[0] * k,
                    r[1],
                    r[0] * k
                )
            };
            shape(&mut o, &egg(1.0), &a.fill(tone), None);
            if !a.drawn() {
                let _ = write!(
                    o,
                    r##"<path d="M{0:.2} {1:.2}A{2:.2} {3:.2} 0 0 1 0 0Q{4:.2} {5:.2} {4:.2} {6:.2}A{2:.2} {3:.2} 0 0 1 {0:.2} {1:.2}z" fill="{7}"/>"##,
                    r[0],
                    c[1],
                    r[0],
                    r[1],
                    r[0] * 0.35,
                    c[1] * 0.4,
                    c[1] * 1.7,
                    hex(shade)
                );
            }
            shape(&mut o, &egg(1.0), "none", Some((a.ink, w)));
            for k in [0.3, 0.68] {
                line(&mut o, &egg(k), a.ink, w * 0.6);
            }
            for _ in 0..12 {
                let (t, k) = (d.from(0.0, TAU), d.from(0.1, 0.85));
                let p = add(c, [t.cos() * r[0] * k, t.sin() * r[1] * k]);
                let _ = write!(spines, "M{:.2} {:.2}l2.4 -2.6m-2.4 0l2.4 2.6", p[0], p[1]);
            }
            line(&mut o, &spines, a.ink, w * 0.5);
            flower(&mut o, [0.0, c[1] - r[1]], 7.5);
        }
        2 => {
            // Flat ears that grow out of each other.
            let mut ear = |o: &mut String, foot: P, turn: f32, r: f32| -> P {
                let (s, k) = turn.sin_cos();
                let at = |x: f32, y: f32| add(foot, [x * k + y * s, x * s - y * k]);
                let v = [
                    at(0.0, 0.0),
                    at(-r * 0.62, r * 0.45),
                    at(-r * 0.86, r * 1.35),
                    at(0.0, r * 2.15),
                    at(r * 0.86, r * 1.35),
                    at(r * 0.62, r * 0.45),
                ];
                shape(o, &soft(&v), &a.fill(tone), Some((a.ink, w)));
                if !a.drawn() {
                    let v = [
                        at(r * 0.2, r * 0.25),
                        at(r * 0.38, r * 1.0),
                        at(r * 0.2, r * 1.75),
                        at(r * 0.74, r * 1.32),
                        at(r * 0.55, r * 0.55),
                    ];
                    shape(o, &soft(&v), &hex(shade), None);
                }
                let mut p = String::new();
                for _ in 0..6 {
                    let q = at(d.from(-0.45, 0.45) * r, d.from(0.5, 1.6) * r);
                    let _ = write!(p, "M{:.2} {:.2}l2.2 -2.4m-2.2 0l2.2 2.4", q[0], q[1]);
                }
                line(o, &p, a.ink, w * 0.5);
                at(0.0, r * 1.9)
            };
            let l = ear(&mut o, [-9.0, -32.0], -0.62, 13.0);
            let r = ear(&mut o, [9.0, -34.0], 0.6, 14.5);
            let m = ear(&mut o, [0.0, 0.0], 0.04, 21.0);
            let t = ear(&mut o, [m[0], m[1] + 3.0], -0.1, 13.5);
            for p in [l, r, t] {
                if a.vary > 0.05 {
                    flower(&mut o, p, 5.4);
                }
            }
        }
        _ => {
            let high = d.from(78.0, 98.0);
            let mut paths = vec![];
            for s in [-1.0, 1.0] {
                if paths.len() == 1 && d.chance(0.2) {
                    continue;
                }
                let (y, x) = (-high * d.from(0.34, 0.55), s * d.from(21.0, 26.0));
                let up = d.from(18.0, 32.0);
                paths.push(format!(
                    "M0 {y:.2}H{:.2}Q{x:.2} {y:.2} {x:.2} {:.2}V{:.2}",
                    x - s * 8.0,
                    y - 8.0,
                    y - up
                ));
            }
            let arms = paths.join("");
            let trunk = format!("M0 -1V{:.2}", -high + 8.0);
            fat(&mut o, &arms, a, tone, 11.0, w);
            fat(&mut o, &trunk, a, tone, 16.0, w);
            // The arms grow out of the trunk without a line between.
            line(&mut o, &arms, if a.drawn() { WHITE } else { tone }, 11.0);
            if !a.drawn() {
                line(&mut o, &format!("M4.8 -3V{:.2}", -high + 9.0), shade, 5.5);
            }
            // Flat at the ground.
            line(&mut o, "M-8 0H8", a.ink, w);
            line(
                &mut o,
                &format!(
                    "M-3 -7V{:.2}M2.5 -4V{:.2}",
                    -high * d.from(0.6, 0.85),
                    -high * d.from(0.5, 0.8)
                ),
                a.ink,
                w * 0.55,
            );
            for i in 0..9 {
                let (y, s) = (
                    -high * (i as f32 + 0.8) / 10.0,
                    if i % 2 == 0 { 1.0 } else { -1.0 },
                );
                let _ = write!(spines, "M{:.2} {y:.2}l{:.2} -2.4", s * 7.6, s * 4.4);
            }
            line(&mut o, &spines, a.ink, w * 0.6);
            if d.chance(0.55) {
                flower(&mut o, [0.0, -high], 6.5);
            }
        }
    }
    o
}

fn mushrooms(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let mut one = |o: &mut String, x: f32, high: f32, form: u32| {
        let cap = match form {
            0 => tone,
            1 => mix(
                tone,
                [168, 112, 66],
                if a.tone.is_some() { 0.3 } else { 0.92 },
            ),
            _ => mix(
                tone,
                [232, 190, 120],
                if a.tone.is_some() { 0.4 } else { 0.85 },
            ),
        };
        let lean = d.from(-5.0, 5.0);
        let (half, dome, stem) = match form {
            0 => (high * 0.4, high * 0.42, high * 0.105),
            1 => (high * 0.42, high * 0.34, high * 0.17),
            _ => (high * 0.24, high * 0.5, high * 0.07),
        };
        let y = -high + dome;
        let t = x + lean;
        let pale = [246, 236, 214];
        let foot = format!(
            "M{:.2} 0Q{:.2} {:.2} {:.2} {:.2}H{:.2}Q{:.2} {:.2} {:.2} 0Q{x:.2} 3 {0:.2} 0z",
            x - stem * 1.55,
            x - stem * 0.8,
            y * 0.5,
            t - stem,
            y,
            t + stem,
            x + stem * 0.9,
            y * 0.5,
            x + stem * 1.55
        );
        shape(o, &foot, &a.fill(pale), Some((a.ink, w)));
        if !a.drawn() {
            shape(
                o,
                &format!(
                    "M{:.2} -1Q{:.2} {:.2} {:.2} {y:.2}H{:.2}Q{:.2} {:.2} {:.2} -1z",
                    x + stem * 0.3,
                    x + stem * 0.1,
                    y * 0.5,
                    t + stem * 0.2,
                    t + stem - w * 0.4,
                    x + stem * 0.8,
                    y * 0.5,
                    x + stem * 1.3
                ),
                &hex(mix(pale, [120, 90, 110], 0.3)),
                None,
            );
        }
        if form == 0 {
            // The ring under the cap.
            shape(
                o,
                &format!(
                    "M{:.2} {:.2}Q{t:.2} {:.2} {:.2} {1:.2}l3 7Q{t:.2} {:.2} {:.2} {:.2}z",
                    t - stem,
                    y * 0.72,
                    y * 0.72 + 4.0,
                    t + stem,
                    y * 0.72 + 11.0,
                    t - stem - 3.0,
                    y * 0.72 + 7.0
                ),
                &a.fill(mix(pale, WHITE, 0.5)),
                Some((a.ink, w * 0.7)),
            );
        }
        // Gills under the brim, then the cap.
        let brim = dome * 0.2;
        shape(
            o,
            &format!(
                "M{:.2} {y:.2}Q{t:.2} {:.2} {:.2} {y:.2}Q{t:.2} {:.2} {0:.2} {y:.2}z",
                t - half,
                y + brim * 2.0,
                t + half,
                y - brim * 2.0
            ),
            &a.fill(mix(pale, cap, 0.25)),
            Some((a.ink, w)),
        );
        let top = format!(
            "M{:.2} {y:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {y:.2}Q{t:.2} {:.2} {0:.2} {y:.2}z",
            t - half,
            t - half * 0.86,
            y - dome * 1.32,
            t + half * 0.86,
            y - dome * 1.32,
            t + half,
            y + brim
        );
        shape(o, &top, &a.fill(cap), None);
        if !a.drawn() {
            shape(
                o,
                &format!(
                    "M{:.2} {:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {y:.2}Q{:.2} {:.2} {0:.2} {1:.2}z",
                    t + half * 0.1,
                    y + brim * 0.5,
                    t + half * 0.75,
                    y - dome * 0.2,
                    t + half * 0.6,
                    y - dome * 0.85,
                    t + half,
                    t + half * 0.5,
                    y + brim * 0.55
                ),
                &hex(mix(cap, DARK, 0.2)),
                None,
            );
        }
        if form == 0 {
            for (x, h, r) in [
                (-0.52, 0.3, 0.1),
                (-0.12, 0.66, 0.14),
                (0.34, 0.42, 0.12),
                (-0.14, 0.22, 0.08),
                (0.66, 0.16, 0.07),
            ] {
                let p = [
                    t + (x + d.from(-0.06, 0.06)) * half,
                    y - (h + d.from(-0.05, 0.05)) * dome,
                ];
                disc(
                    o,
                    p,
                    half * r * d.from(0.85, 1.2),
                    &a.fill([252, 248, 238]),
                    a.drawn().then_some((a.ink, w * 0.6)),
                );
            }
        } else {
            line(
                o,
                &format!(
                    "M{:.2} {:.2}q{:.2} {:.2} {:.2} {:.2}",
                    t - half * 0.62,
                    y - dome * 0.42,
                    half * 0.1,
                    -dome * 0.28,
                    half * 0.42,
                    -dome * 0.36
                ),
                if a.drawn() {
                    a.ink
                } else {
                    mix(cap, WHITE, 0.6)
                },
                w * 0.8,
            );
        }
        shape(o, &top, "none", Some((a.ink, w)));
    };
    let form = [0, 1, 0, 2, 0, 1, 2][kind as usize % 7];
    let big = 84.0 + (kind % 5) as f32 * 4.0;
    let side = if kind % 2 == 0 { 1.0 } else { -1.0 };
    if kind % 3 != 0 {
        one(&mut o, side * 27.0, big * 0.55, form);
    }
    one(&mut o, 0.0, big, form);
    if kind % 4 == 1 || form == 2 {
        one(&mut o, -side * 20.0, big * 0.42, form);
    }
    o
}

fn rock(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let (half, high) = (d.from(44.0, 66.0), d.from(56.0, 100.0));
    let n = 6;
    // The outline from the left foot over the top.
    let v: Vec<P> = (0..=n)
        .map(|i| PI * (1.0 - i as f32 / n as f32))
        .map(|t| {
            let r = d.from(0.82, 1.1);
            [
                t.cos() * half * if t.sin() < 0.1 { 1.0 } else { r },
                -t.sin().powf(0.75) * high * r,
            ]
        })
        .map(|p| [p[0], p[1].min(0.0)])
        .collect();
    let body = ring(&v);
    shape(&mut o, &body, &a.fill(tone), Some((a.ink, w * 1.2)));
    // An edge goes down from the top and parts the light side from the dark one.
    let top = v[3];
    let mid = [top[0] + d.from(-4.0, 12.0), -high * d.from(0.42, 0.58)];
    let foot = [mid[0] + d.from(-6.0, 12.0), 0.0];
    let left = lerp(v[1], v[2], d.from(0.3, 0.7));
    if !a.drawn() {
        let dark = mix(tone, DARK, 0.28);
        shape(
            &mut o,
            &ring(&[top, v[4], v[5], v[6], foot, mid]),
            &hex(dark),
            None,
        );
        shape(
            &mut o,
            &ring(&[v[2], top, mid, left]),
            &hex(mix(tone, WHITE, 0.32)),
            None,
        );
    }
    let mut p = format!(
        "M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}M{:.2} {:.2}L{:.2} {:.2}",
        top[0],
        top[1],
        mid[0],
        mid[1],
        foot[0],
        -high * 0.12,
        mid[0],
        mid[1],
        left[0],
        left[1]
    );
    for _ in 0..4 {
        let q = [d.from(0.15, 0.7) * half, -high * d.from(0.1, 0.45)];
        let _ = write!(
            p,
            "M{:.2} {:.2}l{:.2} {:.2}",
            q[0],
            q[1],
            d.from(4.0, 9.0),
            d.from(5.0, 11.0)
        );
    }
    line(&mut o, &p, a.ink, w * 0.65);
    shape(&mut o, &body, "none", Some((a.ink, w * 1.2)));
    // A smaller stone leans on it.
    if d.chance(0.6) {
        let s = if d.chance(0.5) { 1.0 } else { -1.0 };
        let (c, r) = ([s * half * 0.85, 0.0], d.from(14.0, 22.0));
        let v = [
            add(c, [-r, 0.0]),
            add(c, [-r * 0.85, -r * 0.75]),
            add(c, [-r * 0.1, -r * 1.15]),
            add(c, [r * 0.8, -r * 0.7]),
            add(c, [r, 0.0]),
        ];
        shape(
            &mut o,
            &ring(&v),
            &a.fill(mix(tone, WHITE, 0.12)),
            Some((a.ink, w)),
        );
        line(
            &mut o,
            &format!(
                "M{:.2} {:.2}l{:.2} {:.2}l{:.2} {:.2}",
                v[2][0],
                v[2][1],
                r * 0.2,
                r * 0.5,
                r * 0.65,
                r * 0.1
            ),
            a.ink,
            w * 0.6,
        );
    }
    o
}

fn flame(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let (half, high) = (d.from(28.0, 36.0), d.from(76.0, 108.0));
    let (l, r) = (d.from(0.42, 0.62), d.from(0.5, 0.74));
    let lean = d.from(-8.0, 12.0);
    // Three tongues; `k` makes the inner flames smaller.
    let fire = |k: f32| {
        let (x, y) = (half * k, high * k.powf(1.25));
        format!(
            "M0 1C{:.2} 2 {:.2} {:.2} {:.2} {:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}C{:.2} {:.2} {:.2} 2 0 1z",
            -x * 1.1,
            -x * 1.35,
            -y * 0.3,
            -x * 0.92,
            -y * l,
            // Down between the left tongue and the middle one.
            -x * 0.75,
            -y * l * 0.66,
            -x * 0.5,
            -y * l * 0.62,
            -x * 0.42,
            -y * l * 0.72,
            // The middle tongue.
            -x * 0.5,
            -y * 0.76,
            lean * k - x * 0.05,
            -y * 0.8,
            lean * k,
            -y,
            x * 0.42,
            -y * 0.8,
            x * 0.4,
            -y * 0.55,
            x * 0.42,
            -y * r * 0.6,
            x * 0.58,
            -y * r * 0.62,
            x * 0.8,
            -y * r * 0.76,
            x * 0.9,
            -y * r,
            x * 1.35,
            -y * 0.34,
            x * 1.1
        )
    };
    shape(&mut o, &fire(1.0), &a.fill(tone), Some((a.ink, w)));
    let (mid, core) = (mix(tone, [255, 176, 40], 0.7), [255, 240, 150]);
    if a.drawn() {
        line(&mut o, &fire(0.62), a.ink, w * 0.7);
    } else {
        shape(&mut o, &fire(0.74), &hex(mid), None);
        shape(&mut o, &fire(0.46), &hex(core), None);
    }
    for _ in 0..3 {
        if d.chance(0.6) {
            let p = [d.from(-0.9, 0.9) * half, -high * d.from(0.92, 1.12)];
            let r = d.from(1.6, 3.4);
            let v = [
                add(p, [0.0, -r * 1.7]),
                add(p, [r, 0.0]),
                add(p, [0.0, r]),
                add(p, [-r, 0.0]),
            ];
            shape(&mut o, &soft(&v), &a.fill(mid), Some((a.ink, w * 0.6)));
        }
    }
    o
}

fn cloud(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let half = d.from(62.0, 92.0);
    let mut puffs: Vec<(P, f32)> = vec![];
    let n = 5;
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
        let r = (18.0 + 20.0 * (1.0 - t * t)) * d.from(0.85, 1.18);
        puffs.push(([t * half * 0.76, -r * 0.95 - 3.0 * (1.0 - t * t)], r));
    }
    let base = format!("M{:.2} 0H{:.2}V-14H{0:.2}z", -half * 0.76, half * 0.76);
    for pass in 0..2 {
        // First the outline of all of them together, then the inside over it.
        for (c, r) in &puffs {
            disc(
                &mut o,
                *c,
                *r,
                &a.fill(tone),
                (pass == 0).then_some((a.ink, w * 2.0)),
            );
        }
        shape(
            &mut o,
            &base,
            &a.fill(tone),
            (pass == 0).then_some((a.ink, w * 2.0)),
        );
    }
    if !a.drawn() {
        let low = mix(tone, [92, 132, 186], 0.26);
        let v: Vec<P> = (0..=8)
            .map(|i| i as f32 / 8.0 * 2.0 - 1.0)
            .map(|t| {
                [
                    t * half * 0.84,
                    -12.0 - 5.0 * (t * 9.0).sin() * (1.0 - t * t),
                ]
            })
            .chain([[half * 0.74, -1.0], [-half * 0.74, -1.0]])
            .collect();
        shape(&mut o, &soft(&v), &hex(low), None);
    }
    let mut p = String::new();
    for (c, r) in puffs.iter().skip(1).take(3) {
        if d.chance(0.75) {
            let t = d.from(3.4, 4.2);
            let r = r * 0.68;
            let e = t + d.from(0.8, 1.4);
            let _ = write!(
                p,
                "M{:.2} {:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {:.2}",
                c[0] + t.cos() * r,
                c[1] + t.sin() * r,
                c[0] + e.cos() * r,
                c[1] + e.sin() * r
            );
        }
    }
    line(&mut o, &p, a.ink, w * 0.6);
    o
}

fn bird(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let ink = Some((a.ink, w));
    // It flies to the right; the wings are up, level or down.
    let up = [1.0, 0.55, -0.75, 0.9, -0.4, 0.25, 0.75][kind as usize % 7] + d.from(-0.12, 0.12);
    let y = -46.0;
    let wing = |x: f32, long: f32| {
        let tip = [x - 24.0 - 6.0 * up.abs(), y - long * up];
        let v = [
            [x + 13.0, y - 1.0],
            [x + 8.0, y - long * up * 0.62 - 7.0],
            tip,
            add(tip, [-1.0, 9.0]),
            [x - 18.0, y - long * up * 0.52 + 2.0],
            [x - 19.0, y - long * up * 0.22 + 5.0],
            [x - 13.0, y + 3.0],
        ];
        ring(&v)
    };
    let dark = mix(tone, DARK, 0.3);
    shape(&mut o, &wing(8.0, 40.0), &a.fill(dark), ink);
    // Tail, body with the head, beak.
    shape(
        &mut o,
        &format!(
            "M-26 {:.1}L-52 {:.1}L-46 {:.1}L-53 {:.1}L-24 {:.1}z",
            y - 4.0,
            y - 9.0,
            y - 2.0,
            y + 5.0,
            y + 5.0
        ),
        &a.fill(dark),
        ink,
    );
    shape(
        &mut o,
        &format!("M42 {:.1}L56 {:.1}L41 {:.1}z", y - 9.0, y - 3.5, y - 1.0),
        &a.fill([246, 170, 50]),
        Some((a.ink, w * 0.8)),
    );
    let body = format!(
        "M-32 {:.1}C-18 {:.1} 8 {:.1} 22 {:.1}C28 {:.1} 45 {:.1} 45 {:.1}C45 {:.1} 30 {:.1} 18 {:.1}C2 {:.1} -20 {:.1} -32 {:.1}z",
        y,
        y - 11.0,
        y - 13.0,
        y - 12.0,
        y - 20.0,
        y - 17.0,
        y - 5.0,
        y + 5.0,
        y + 9.0,
        y + 11.0,
        y + 14.0,
        y + 9.0,
        y
    );
    shape(&mut o, &body, &a.fill(tone), None);
    if !a.drawn() {
        shape(
            &mut o,
            &format!(
                "M-26 {:.1}C-10 {:.1} 14 {:.1} 38 {:.1}C32 {:.1} 24 {:.1} 18 {:.1}C2 {:.1} -18 {:.1} -26 {:.1}z",
                y + 2.0,
                y + 5.0,
                y + 5.0,
                y + 2.0,
                y + 6.0,
                y + 9.0,
                y + 10.0,
                y + 12.5,
                y + 8.0,
                y + 2.0
            ),
            &hex(mix(tone, WHITE, 0.62)),
            None,
        );
    }
    shape(&mut o, &body, "none", ink);
    disc(&mut o, [34.0, y - 8.0], 2.6, &hex(a.ink), None);
    shape(
        &mut o,
        &wing(0.0, 46.0),
        &a.fill(mix(tone, WHITE, 0.12)),
        ink,
    );
    let feathers = format!(
        "M-6 {:.1}L-20 {:.1}M-1 {:.1}L-12 {:.1}",
        y - 46.0 * up * 0.3,
        y - 46.0 * up * 0.66,
        y - 46.0 * up * 0.15,
        y - 46.0 * up * 0.42
    );
    line(&mut o, &feathers, a.ink, w * 0.6);
    o
}
