//! Things known from manga, for the brush of things: a grey crowd without faces, people made of
//! shadow with staring eyes, heads seen from behind, an army, hands that reach out, eyes in the
//! dark, a dark aura, petals, sparkles, dust and graves. A thing stands at [0, 0] and is about
//! 100 units tall.
use crate::assets::hex;
use crate::geom::{add, mul, norm, sub};
use crate::masonry::ring;
use crate::model::*;
use crate::scenery::{line, shape};
use crate::sights::disc;
use crate::things::{Art, Dice, What, mix};
use crate::trails::soft;
use std::f32::consts::{PI, TAU};
use std::fmt::Write;

const DARK: Rgb = [22, 22, 28];

/// `gaze` is the direction in which everybody looks.
pub(crate) fn draw(
    what: What,
    d: &mut Dice,
    a: &Art,
    w: f32,
    kind: u32,
    gaze: Option<P>,
) -> String {
    let tone = a.tone.unwrap_or(what.tone());
    // Greys only get lighter or darker, never warmer.
    let tone = mix(
        tone,
        if d.chance(0.5) { WHITE } else { DARK },
        d.one() * 0.24 * a.vary,
    );
    match what {
        What::Gray | What::Stares | What::Army => folk(what, d, a, tone, w, kind, gaze),
        What::Heads => head(d, a, tone, w, kind),
        What::Hands => hand(d, a, tone, w),
        What::Eyes => eyes(d, a, w, kind, gaze),
        What::Aura => aura(d, a, tone, w),
        What::Petals => petals(d, a, tone, w, kind),
        What::Sparkles => sparkles(d, a, tone, w, kind),
        What::Dust => dust(d, a, tone, w),
        _ => grave(d, a, tone, w, kind),
    }
}

/// The right half of an outline and its mirror image.
fn both(v: &[P]) -> Vec<P> {
    let mut all = v.to_vec();
    all.extend(v.iter().rev().map(|p| [-p[0], p[1]]));
    all
}

// ------------------------------------------------------------------ people

fn paint(o: &mut String, d: &str, c: &str, w: f32) {
    let _ = write!(
        o,
        r##"<path d="{d}" fill="none" stroke="{c}" stroke-width="{w:.2}"/>"##
    );
}

struct Cloth {
    skin: String,
    hair: String,
    top: String,
    low: String,
    /// Colour of the lines.
    ink: Rgb,
    fold: f32,
}

fn folk(
    what: What,
    d: &mut Dice,
    a: &Art,
    tone: Rgb,
    w: f32,
    kind: u32,
    gaze: Option<P>,
) -> String {
    let mut o = String::new();
    let (dark, army) = (what == What::Stares, what == What::Army);
    let c = if dark {
        // One black mass; only thin light lines part the people.
        let c = a.fill(a.tone.unwrap_or(what.tone()));
        Cloth {
            skin: c.clone(),
            hair: c.clone(),
            top: c.clone(),
            low: c,
            ink: if a.drawn() {
                a.ink
            } else {
                mix(a.tone.unwrap_or(what.tone()), WHITE, 0.34)
            },
            fold: 0.45,
        }
    } else {
        let hair = mix(tone, DARK, d.from(0.3, 0.75));
        Cloth {
            skin: a.fill(mix(tone, WHITE, 0.2)),
            hair: a.fill(hair),
            top: a.fill(mix(tone, DARK, d.from(0.0, 0.3))),
            low: a.fill(mix(tone, DARK, d.from(0.28, 0.5))),
            ink: a.ink,
            fold: 0.55,
        }
    };
    let w = if dark { w * 0.7 } else { w * 0.85 };
    let b = d.from(0.9, 1.14);
    // 0 a jacket, 1 a long coat, 2 a skirt, 3 a sweater.
    let form = if army {
        0
    } else {
        [0, 1, 3, 2, 0, 3, 1, 2, 3, 0, 1, 2, 3][kind as usize % 13]
    };
    let ink = Some((c.ink, w));
    // Legs and shoes.
    for s in [-1.0, 1.0] {
        let x = s * d.from(3.8, 5.4) * b;
        let bare = form == 2;
        let (t, k) = if bare { (2.3, 2.0) } else { (4.0, 3.3) };
        let leg = ring(&[
            [s * 0.4, -46.0],
            [s * 8.6 * b, -46.0],
            [x + s * t, -24.0],
            [x + s * k, -2.0],
            [x - s * k, -2.0],
            [x - s * t, -24.0],
        ]);
        shape(&mut o, &leg, if bare { &c.skin } else { &c.low }, ink);
        let shoe = [
            [x - 3.4, -3.2],
            [x + 3.4, -3.2],
            [x + 4.2 + s, 0.6],
            [x + 4.2 + s, 0.6],
            [x - 4.2 + s, 0.6],
            [x - 4.2 + s, 0.6],
        ];
        shape(&mut o, &soft(&shoe), &c.hair, ink);
        if !bare {
            line(
                &mut o,
                &format!(
                    "M{:.2} -25l{:.2} 2.2M{:.2} -8l{:.2} -1.8",
                    x - 2.4,
                    3.4,
                    x - 1.6,
                    3.6
                ),
                c.ink,
                w * c.fold,
            );
        }
    }
    let long = [d.from(-45.0, -41.0), d.from(-27.0, -17.0), -28.0, -44.0][form];
    let wide = [10.6, 12.6, 13.6, 10.2][form] * b;
    let hair = kind % 11;
    // Long hair falls behind the shoulders.
    if matches!(hair, 1 | 6) && !army {
        let y = d.from(-66.0, -56.0);
        let v = both(&[
            [0.0, -96.5],
            [7.6, -94.0],
            [8.4, -82.0],
            [9.0, y],
            [9.0, y],
            [4.0, y + 2.0],
        ]);
        shape(&mut o, &soft(&v), &c.hair, ink);
    }
    shape(
        &mut o,
        &ring(&[[-2.6, -84.0], [2.6, -84.0], [3.4, -75.0], [-3.4, -75.0]]),
        &c.skin,
        ink,
    );
    let coat = both(&[
        [2.6, -79.2],
        [9.0 * b, -77.4],
        [12.6 * b, -74.0],
        [11.4 * b, -63.0],
        [if form == 2 { 7.4 } else { 9.4 } * b, -55.0],
        [wide, long],
        [wide, long],
        [wide, long],
    ]);
    shape(&mut o, &soft(&coat), &c.top, ink);
    let mut fold = String::new();
    match form {
        0 | 1 if !army => {
            let _ = write!(
                fold,
                "M-3 -78.6L0 -63L3 -78.6M0 -63V{:.2}M-1.4 -76L0 -72L1.4 -76M2 -57v1.2M2 -51v1.2",
                long
            );
        }
        2 => fold += "M-7 -54Q0 -52 7 -54M-5 -50L-7.5 -31M0 -50V-30M5 -50L7.5 -31",
        _ => fold += "M-4 -77.5Q0 -73.5 4 -77.5M-8 -48Q0 -46.4 8 -48M4 -66l3 4",
    }
    line(&mut o, &fold, c.ink, w * c.fold);
    // Arms: down, a hand in the pocket, a bag, a telephone at the ear.
    for s in [-1.0, 1.0] {
        let pose = if army {
            s as i32 + 1
        } else {
            (d.one() * 7.0) as i32
        };
        let from = [s * 10.6 * b, -73.0];
        let (mid, to) = match pose {
            3 => ([s * 17.5 * b, -60.0], [s * 9.0 * b, -49.0]),
            4 if s > 0.0 => ([s * 18.0 * b, -58.0], [s * 8.6, -84.0]),
            5 => ([s * 15.0 * b, -58.0], [s * 2.0, -60.0]),
            _ if army && s > 0.0 => ([s * 17.0 * b, -62.0], [s * 17.0, -58.0]),
            _ => (
                [s * (13.6 + d.from(0.0, 2.0)) * b, -60.0],
                [s * (12.4 + d.from(-0.6, 2.0)) * b, -43.0],
            ),
        };
        if !army && pose == 6 && form != 2 {
            // A bag in the hand.
            let (x, y) = (to[0], to[1]);
            line(
                &mut o,
                &format!("M{:.2} {:.2}q2.6 -6 5.2 0", x - 2.6, y + 6.0),
                c.ink,
                w,
            );
            shape(
                &mut o,
                &ring(&[
                    [x - 6.0, y + 5.0],
                    [x + 6.0, y + 5.0],
                    [x + 6.6, y + 15.0],
                    [x - 6.6, y + 15.0],
                ]),
                &c.hair,
                ink,
            );
        }
        let p = format!(
            "M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}",
            from[0], from[1], mid[0], mid[1], to[0], to[1]
        );
        // The hand sticks out of the sleeve.
        let out = norm(sub(to, mid));
        disc(&mut o, add(to, mul(out, 2.6)), 2.1, &c.skin, ink);
        line(&mut o, &p, c.ink, 4.8 + w * 2.0);
        paint(&mut o, &p, &c.top, 4.8);
    }
    // The head, a little turned or bowed.
    let (hx, hy) = (d.from(-1.6, 1.6) * a.vary * 2.0, -88.0 + d.from(-0.6, 1.4));
    let (hx, hy) = gaze.map_or((hx, hy), |g| (g[0] * 2.4, -88.0 + g[1] * 1.2));
    let face = [
        [hx - 6.3, hy - 4.0],
        [hx - 5.9, hy + 3.4],
        [hx - 2.2, hy + 8.0],
        [hx + 2.2, hy + 8.0],
        [hx + 5.9, hy + 3.4],
        [hx + 6.3, hy - 4.0],
        [hx + 4.0, hy - 9.0],
        [hx - 4.0, hy - 9.0],
    ];
    shape(&mut o, &soft(&face), &c.skin, ink);
    if army {
        helmet(&mut o, d, a, tone, w, kind, [hx, hy]);
        return o;
    }
    let at = |v: &[P]| soft(&v.iter().map(|p| add(*p, [hx, hy])).collect::<Vec<_>>());
    let h = match hair {
        // Short with a parting.
        0 | 7 => at(&[
            [-6.6, 1.0],
            [-7.4, -5.0],
            [-4.0, -10.6],
            [3.0, -11.0],
            [7.4, -6.0],
            [6.8, 1.0],
            [5.6, -3.4],
            [1.6, -5.0],
            [-1.0, -6.0],
            [-5.0, -3.0],
        ]),
        // Long: a fringe over the hair behind.
        1 | 6 => at(&[
            [-7.4, 9.0],
            [-8.0, -4.0],
            [-4.4, -10.8],
            [4.4, -10.8],
            [8.0, -4.0],
            [7.4, 9.0],
            [5.6, 4.0],
            [5.6, -3.0],
            [0.0, -5.4],
            [-5.6, -3.0],
            [-5.6, 4.0],
        ]),
        // Spikes, as heroes of the second row have.
        2 | 9 => ring(
            &[
                [-6.6, 0.0],
                [-9.6, -4.0],
                [-7.0, -5.6],
                [-8.6, -10.6],
                [-4.4, -9.4],
                [-2.6, -13.8],
                [0.6, -10.4],
                [4.6, -13.2],
                [5.0, -9.2],
                [9.2, -9.0],
                [7.0, -5.0],
                [9.0, -2.4],
                [6.4, 0.4],
                [5.0, -4.0],
                [2.0, -2.2],
                [0.4, -5.0],
                [-2.6, -2.2],
                [-4.4, -4.6],
            ]
            .map(|p| add(p, [hx, hy])),
        ),
        // A bob.
        3 => at(&[
            [-8.0, 5.0],
            [-8.4, 5.0],
            [-8.4, -4.0],
            [-4.0, -10.8],
            [4.0, -10.8],
            [8.4, -4.0],
            [8.4, 5.0],
            [8.0, 5.0],
            [5.0, 4.6],
            [5.4, -2.0],
            [-5.4, -2.0],
            [-5.0, 4.6],
        ]),
        // A bun on the top.
        4 => {
            disc(&mut o, [hx, hy - 12.0], 3.9, &c.hair, ink);
            at(&[
                [-6.6, 0.0],
                [-7.2, -5.0],
                [-4.0, -10.0],
                [4.0, -10.0],
                [7.2, -5.0],
                [6.6, 0.0],
                [4.6, -4.4],
                [-4.6, -4.4],
            ])
        }
        // A cap.
        5 => {
            let cap = at(&[
                [-7.0, -3.0],
                [-7.4, -6.0],
                [-4.0, -11.4],
                [4.0, -11.4],
                [7.4, -6.0],
                [7.0, -3.0],
            ]);
            shape(&mut o, &cap, &c.hair, ink);
            at(&[
                [-7.6, -3.8],
                [0.0, -5.4],
                [7.6, -3.8],
                [7.6, -1.8],
                [0.0, -3.0],
                [-7.6, -1.8],
            ])
        }
        // Curls.
        8 => crate::scenery::leaves(d, [hx, hy - 4.8], [8.2, 7.0], 9),
        // A hat with a brim.
        10 => {
            let hat = at(&[
                [-6.0, -4.0],
                [-5.6, -12.4],
                [-5.6, -12.4],
                [5.6, -12.4],
                [5.6, -12.4],
                [6.0, -4.0],
            ]);
            shape(&mut o, &hat, &c.hair, ink);
            at(&[
                [-11.0, -4.4],
                [0.0, -6.8],
                [11.0, -4.4],
                [11.0, -3.0],
                [0.0, -2.0],
                [-11.0, -3.0],
            ])
        }
        _ => unreachable!("eleven kinds of hair"),
    };
    shape(&mut o, &h, &c.hair, ink);
    if !dark && !a.drawn() && d.chance(0.5) {
        // Gloom over the face.
        let p: String = (0..4)
            .map(|i| {
                let x = hx - 3.0 + i as f32 * 2.0;
                format!("M{x:.2} {:.2}v{:.2}", hy - 3.4, d.from(3.0, 6.0))
            })
            .collect();
        line(&mut o, &p, c.ink, w * 0.35);
    }
    if dark {
        stare(
            &mut o,
            d,
            kind,
            [hx, hy],
            a.vary,
            a.drawn().then_some((a.ink, w * 0.5)),
            gaze,
        );
    }
    o
}

/// White eyes and sometimes a wide grin on a black face.
fn stare(
    o: &mut String,
    d: &mut Dice,
    kind: u32,
    c: P,
    vary: f32,
    ink: Option<(Rgb, f32)>,
    gaze: Option<P>,
) {
    let dark = ink.map_or(DARK, |i| i.0);
    let (sad, look) = (d.chance(0.25), d.from(-0.5, 0.5) * vary);
    for s in [-1.0, 1.0] {
        let x = c[0] + s * 2.9;
        let y = c[1] - 0.4;
        match kind % 4 {
            0 | 3 => {
                disc(o, [x, y], 1.9, "#ffffff", ink);
                let p = gaze.map_or([x + look, y], |g| [x + g[0] * 1.1, y + g[1] * 1.0]);
                disc(
                    o,
                    p,
                    if gaze.is_some() { 0.75 } else { 0.55 },
                    &hex(dark),
                    None,
                );
            }
            _ => {
                // Slanted to the nose, or away from it.
                let t = if sad { -1.0 } else { 1.0 };
                let v = ring(&[
                    [x + s * 2.3, y - 1.5 * t],
                    [x - s * 1.9, y + 0.9 * t],
                    [x + s * 1.2, y + 1.5],
                ]);
                shape(o, &v, "#ffffff", ink);
            }
        }
    }
    if kind % 5 < 2 {
        let (x, y) = (c[0], c[1] + 3.3);
        shape(
            o,
            &format!(
                "M{:.2} {y:.2}Q{x:.2} {:.2} {:.2} {y:.2}Q{x:.2} {:.2} {:.2} {y:.2}z",
                x - 3.8,
                y + 2.0,
                x + 3.8,
                y + 5.2,
                x - 3.8
            ),
            "#ffffff",
            ink,
        );
        line(
            o,
            &format!(
                "M{:.2} {:.2}v2M{x:.2} {:.2}v2.6M{:.2} {:.2}v2",
                x - 1.6,
                y + 0.8,
                y + 0.9,
                x + 1.6,
                y + 0.8
            ),
            dark,
            0.35,
        );
    }
}

fn helmet(o: &mut String, d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32, c: P) {
    let ink = Some((a.ink, w));
    let iron = a.fill(mix(tone, WHITE, 0.26));
    let dark = a.fill(mix(tone, DARK, 0.55));
    let at = |v: &[P]| v.iter().map(|p| add(*p, c)).collect::<Vec<_>>();
    // The shade under the rim hides the face.
    shape(
        o,
        &soft(&at(&[
            [-5.6, -3.0],
            [5.6, -3.0],
            [5.0, 2.6],
            [0.0, 4.0],
            [-5.0, 2.6],
        ])),
        &dark,
        None,
    );
    shape(
        o,
        &soft(&at(&[
            [-8.0, -1.4],
            [-8.0, -1.4],
            [-7.4, -8.0],
            [0.0, -14.0],
            [7.4, -8.0],
            [8.0, -1.4],
            [8.0, -1.4],
            [0.0, -3.2],
        ])),
        &iron,
        ink,
    );
    line(
        o,
        &format!("M{:.2} {:.2}V{:.2}", c[0], c[1] - 11.6, c[1] - 3.0),
        a.ink,
        w * 0.6,
    );
    // Shoulder plates and a belt.
    for s in [-1.0, 1.0] {
        let v = [
            [s * 5.0, -78.4],
            [s * 13.0, -77.4],
            [s * 16.0, -70.0],
            [s * 9.0, -68.6],
        ];
        shape(o, &soft(&v), &iron, ink);
    }
    shape(
        o,
        &ring(&[[-9.8, -55.5], [9.8, -55.5], [10.2, -51.0], [-10.2, -51.0]]),
        &dark,
        ink,
    );
    // A spear, or a banner now and then.
    let x = 17.0;
    let top = -d.from(118.0, 126.0);
    let pole = format!("M{x} 0V{top:.2}");
    line(o, &pole, a.ink, 2.0 + w * 2.0);
    line(
        o,
        &pole,
        if a.drawn() {
            WHITE
        } else {
            mix(tone, DARK, 0.3)
        },
        2.0,
    );
    if kind % 6 == 2 {
        let wave = d.from(-2.0, 2.0);
        shape(
            o,
            &format!(
                "M{x} {:.2}q9 {:.2} 18 0t18 0l-7 11l7 11q-9 {1:.2} -18 0t-18 0z",
                top + 2.0,
                -3.0 + wave
            ),
            &dark,
            ink,
        );
    } else {
        shape(
            o,
            &ring(&[
                [x - 3.0, top],
                [x, top - 13.0],
                [x + 3.0, top],
                [x, top + 3.5],
            ]),
            &iron,
            ink,
        );
    }
    if kind % 3 == 0 {
        disc(o, [-9.0, -52.0], 13.5, &iron, ink);
        disc(o, [-9.0, -52.0], 9.6, &dark, Some((a.ink, w * 0.6)));
        disc(o, [-9.0, -52.0], 2.8, &iron, Some((a.ink, w * 0.6)));
    }
}

/// Head and shoulders from behind: the audience at the bottom of a panel.
fn head(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let ink = Some((a.ink, w));
    let (b, tall) = (d.from(0.9, 1.1), d.from(-4.0, 4.0));
    let top = a.fill(mix(tone, DARK, d.from(0.0, 0.3)));
    let hair_tone = mix(tone, DARK, d.from(0.3, 0.7));
    let hair = a.fill(hair_tone);
    let skin = a.fill(mix(tone, WHITE, 0.22));
    let shoulders = both(&[
        [8.0, -45.0],
        [20.0, -41.0],
        [40.0 * b, -33.0],
        [47.0 * b, -16.0],
        [49.0 * b, 2.0],
        [49.0 * b, 2.0],
        [49.0 * b, 2.0],
    ]);
    shape(
        &mut o,
        &ring(&[[-8.0, -60.0], [8.0, -60.0], [10.0, -38.0], [-10.0, -38.0]]),
        &skin,
        ink,
    );
    shape(&mut o, &soft(&shoulders), &top, ink);
    line(
        &mut o,
        "M-10 -43Q0 -36 10 -43M-34 -20Q-32 -10 -33 0M34 -20Q32 -10 33 0M-6 -22l3 9",
        a.ink,
        w * 0.55,
    );
    let (x, y) = (d.from(-3.0, 3.0), -69.0 + tall * 0.6);
    for s in [-1.0, 1.0] {
        disc(&mut o, [x + s * 18.0, y + 3.0], 4.4, &skin, ink);
    }
    let at = |v: &[P]| soft(&v.iter().map(|p| add(*p, [x, y])).collect::<Vec<_>>());
    let skull = [
        [-18.0, 0.0],
        [-18.4, -14.0],
        [-9.0, -25.0],
        [9.0, -25.0],
        [18.4, -14.0],
        [18.0, 0.0],
        [13.0, 13.0],
        [6.0, 18.0],
        [-6.0, 18.0],
        [-13.0, 13.0],
    ];
    // Lines along which the hair falls.
    let mut comb = String::new();
    let mut strands = |from: P, v: &[P]| {
        for p in v {
            let _ = write!(
                comb,
                "M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}",
                x + from[0] + p[0] * 0.25,
                y + from[1],
                x + p[0] * 1.02,
                y + (from[1] + p[1]) * 0.5 - 3.0,
                x + p[0],
                y + p[1]
            );
        }
    };
    match kind % 8 {
        0 | 5 => {
            shape(&mut o, &at(&skull), &hair, ink);
            strands(
                [0.0, -17.0],
                &[
                    [-12.0, 4.0],
                    [-6.0, 10.0],
                    [1.0, 11.0],
                    [7.0, 10.0],
                    [13.0, 3.0],
                ],
            );
        }
        1 => {
            // Long hair over the shoulders.
            let v = both(&[
                [9.0, -26.0],
                [19.0, -15.0],
                [21.0, 6.0],
                [23.0, 38.0],
                [23.0, 38.0],
                [8.0, 42.0],
            ]);
            shape(&mut o, &at(&v), &hair, ink);
            strands(
                [0.0, -18.0],
                &[
                    [-16.0, 32.0],
                    [-8.0, 36.0],
                    [0.0, 30.0],
                    [8.0, 36.0],
                    [16.0, 32.0],
                ],
            );
        }
        2 => {
            let v: Vec<P> = (0..18)
                .map(|i| PI * (0.9 + 1.2 * i as f32 / 17.0))
                .enumerate()
                .map(|(i, t)| {
                    let r = if i % 2 == 0 { 18.0 } else { d.from(25.0, 30.0) };
                    [x + t.cos() * r, y - 4.0 + t.sin() * r]
                })
                .chain([
                    [x + 12.0, y + 15.0],
                    [x + 4.0, y + 11.0],
                    [x - 3.0, y + 17.0],
                    [x - 10.0, y + 12.0],
                ])
                .collect();
            shape(&mut o, &ring(&v), &hair, ink);
            strands([0.0, -10.0], &[[-10.0, 2.0], [0.0, 6.0], [10.0, 2.0]]);
        }
        3 => {
            shape(&mut o, &at(&skull), &hair, ink);
            disc(&mut o, [x, y - 25.0], 9.5, &hair, ink);
            strands(
                [0.0, -13.0],
                &[[-12.0, 6.0], [-5.0, 12.0], [5.0, 12.0], [12.0, 6.0]],
            );
        }
        4 => {
            // A cap.
            shape(&mut o, &at(&skull), &hair, ink);
            let v = both(&[
                [0.0, -27.5],
                [12.0, -25.0],
                [19.6, -12.0],
                [19.6, -1.0],
                [19.6, -1.0],
            ]);
            shape(&mut o, &at(&v), &top, ink);
            let _ = write!(
                comb,
                "M{x:.2} {:.2}V{:.2}M{:.2} {:.2}a7 6 0 0 1 14 0",
                y - 26.0,
                y - 8.0,
                x - 7.0,
                y - 1.5
            );
        }
        6 => {
            // A ponytail.
            shape(&mut o, &at(&skull), &hair, ink);
            strands(
                [0.0, -6.0],
                &[[-14.0, -12.0], [14.0, -12.0], [-9.0, 12.0], [9.0, 12.0]],
            );
            let v = [
                [-4.0, -10.0],
                [4.0, -10.0],
                [9.0, 10.0],
                [5.0, 30.0],
                [0.0, 37.0],
                [-6.0, 28.0],
                [-8.0, 8.0],
            ];
            shape(&mut o, &at(&v), &hair, ink);
        }
        _ => {
            let crown = crate::scenery::leaves(d, [x, y - 6.0], [22.0, 21.0], 12);
            shape(&mut o, &crown, &hair, ink);
            let _ = write!(
                comb,
                "M{:.2} {:.2}q4 -5 8 0M{:.2} {:.2}q4 -5 8 0M{:.2} {:.2}q4 -5 8 0",
                x - 12.0,
                y - 8.0,
                x + 2.0,
                y - 13.0,
                x - 3.0,
                y + 3.0
            );
        }
    }
    let shine = if a.drawn() {
        a.ink
    } else {
        mix(hair_tone, WHITE, 0.3)
    };
    line(&mut o, &comb, shine, w * 0.55);
    o
}

// ------------------------------------------------------------------ dread

fn hand(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let (lean, high) = (d.from(-16.0, 16.0), d.from(50.0, 62.0));
    let wrist = [lean, -high];
    let palm = [lean * 1.15, -high - 12.0];
    let side = if d.chance(0.5) { 1.0 } else { -1.0 };
    let mut parts: Vec<(String, f32)> = vec![
        (
            format!(
                "M0 4Q{:.2} {:.2} {:.2} {:.2}",
                -lean * 0.4,
                -high * 0.5,
                wrist[0],
                wrist[1]
            ),
            11.0,
        ),
        (
            format!(
                "M{:.2} {:.2}L{:.2} {:.2}",
                wrist[0], wrist[1], palm[0], palm[1]
            ),
            15.0,
        ),
        (
            format!(
                "M{:.2} {:.2}H{:.2}",
                palm[0] - 4.0,
                palm[1] - 1.0,
                palm[0] + 4.0
            ),
            14.0,
        ),
    ];
    for i in 0..5 {
        // The thumb stands apart.
        let thumb = i == 0;
        let t = if thumb {
            -1.25
        } else {
            -0.5 + (i - 1) as f32 * 0.36
        } + d.from(-0.1, 0.1);
        let t = t * side;
        let long = if thumb {
            15.0
        } else {
            [21.0, 25.0, 24.0, 18.0][i - 1]
        } * d.from(0.9, 1.1);
        let foot = add(palm, [t.sin() * 9.0, -t.cos() * 6.0]);
        let mid = add(foot, [t.sin() * long * 0.62, -t.cos() * long * 0.62]);
        // The tips claw inwards or outwards.
        let bend = t + side * d.from(-0.9, 0.5);
        let tip = add(mid, [bend.sin() * long * 0.6, -bend.cos() * long * 0.6]);
        parts.push((
            format!("M{:.2} {:.2}L{:.2} {:.2}", foot[0], foot[1], mid[0], mid[1]),
            5.6,
        ));
        parts.push((
            format!("M{:.2} {:.2}L{:.2} {:.2}", mid[0], mid[1], tip[0], tip[1]),
            4.0,
        ));
    }
    let mut o = String::new();
    let rim = if a.drawn() {
        a.ink
    } else {
        mix(tone, WHITE, 0.4)
    };
    for (p, k) in &parts {
        line(&mut o, p, rim, k + w * 1.5);
    }
    for (p, k) in &parts {
        line(&mut o, p, if a.drawn() { WHITE } else { tone }, *k);
    }
    line(
        &mut o,
        &format!(
            "M{:.2} {:.2}q3 2 6 0M{:.2} {:.2}l1 9M{:.2} {:.2}l-1 8",
            palm[0] - 3.0,
            palm[1] + 2.0,
            wrist[0] - 2.0,
            wrist[1] + 6.0,
            wrist[0] + 2.5,
            wrist[1] + 9.0
        ),
        rim,
        w * 0.6,
    );
    o
}

/// Eyes in a patch of darkness; the patches of a whole row join.
fn eyes(d: &mut Dice, a: &Art, w: f32, kind: u32, gaze: Option<P>) -> String {
    let g = gaze.unwrap_or_default();
    let mut o = String::new();
    let n = 13;
    let dark = a.tone.unwrap_or(What::Eyes.tone());
    let v: Vec<P> = (0..n)
        .map(|i| i as f32 / n as f32 * TAU)
        .map(|t| {
            let r = d.from(0.84, 1.1);
            [t.cos() * 78.0 * r, -50.0 + t.sin() * 46.0 * r]
        })
        .collect();
    let ink = a.drawn().then_some((a.ink, w));
    shape(&mut o, &soft(&v), &a.fill(dark), ink);
    let (big, x0) = (d.from(0.85, 1.15), d.from(-8.0, 8.0));
    let iris = if a.drawn() {
        a.ink
    } else {
        mix(dark, WHITE, 0.1)
    };
    let blink = kind % 13 == 7;
    for s in [-1.0, 1.0] {
        let c = [x0 + s * 24.0 * big, -50.0];
        let at = |x: f32, y: f32| [c[0] + s * x * big, c[1] + y * big];
        let eye = match kind % 5 {
            // Angry, round, a cat, sleepy, wide open.
            0 => soft(&[
                at(-17.0, 7.0),
                at(-17.0, 7.0),
                at(2.0, -6.0),
                at(19.0, -17.0),
                at(19.0, -17.0),
                at(14.0, 7.0),
                at(-3.0, 12.0),
            ]),
            1 | 4 => soft(
                &(0..8)
                    .map(|i| i as f32 / 8.0 * TAU)
                    .map(|t| at(t.cos() * 16.5, t.sin() * 16.5))
                    .collect::<Vec<_>>(),
            ),
            2 => soft(&[
                at(-18.0, 3.0),
                at(-18.0, 3.0),
                at(-2.0, -14.0),
                at(18.0, -7.0),
                at(18.0, -7.0),
                at(4.0, 12.0),
            ]),
            _ => soft(&[
                at(-17.0, -1.0),
                at(-17.0, -1.0),
                at(17.0, -3.0),
                at(17.0, -3.0),
                at(8.0, 12.0),
                at(-9.0, 12.0),
            ]),
        };
        if blink {
            line(
                &mut o,
                &format!("M{:.2} -50q{:.2} 8 {:.2} 0", c[0] - 14.0, 14.0, 28.0),
                if a.drawn() { a.ink } else { WHITE },
                w * 1.6,
            );
            continue;
        }
        shape(&mut o, &eye, "#ffffff", ink);
        match kind % 5 {
            2 => {
                let x = g[0] * 7.0;
                let v = [at(x, -10.0), at(x + 3.0, 0.0), at(x, 9.0), at(x - 3.0, 0.0)];
                shape(&mut o, &ring(&v), &hex(iris), None);
            }
            k => disc(
                &mut o,
                at(g[0] * 8.0, 1.0 + g[1] * 5.0),
                [5.4, 3.6, 0.0, 5.0, 7.6][k as usize] * big,
                &hex(iris),
                None,
            ),
        }
    }
    o
}

/// Wisps of darkness that rise from the ground.
fn aura(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    for i in 0..3 {
        let (x, high) = (
            (i as f32 - 1.0) * 15.0 + d.from(-5.0, 5.0),
            d.from(58.0, 108.0),
        );
        let (sway, by, r) = (d.from(7.0, 13.0), d.from(0.0, TAU), d.from(8.0, 12.0));
        let n = 14;
        let mid = |t: f32| x + sway * (t * 5.2 + by).sin() * t;
        let wide = |t: f32| r * (1.0 - t).powf(0.8) * (1.0 + 0.35 * (t * 9.0 + by).sin());
        let edge = |s: f32, t: f32| [mid(t) + s * wide(t), -high * t + 3.0];
        let mut v: Vec<P> = (0..=n).map(|j| edge(-1.0, j as f32 / n as f32)).collect();
        v.extend((0..n).rev().map(|j| edge(1.0, j as f32 / n as f32)));
        // A light edge parts the wisps.
        let rim = if a.drawn() {
            a.ink
        } else {
            mix(tone, WHITE, 0.3)
        };
        shape(&mut o, &ring(&v), &a.fill(tone), Some((rim, w * 0.7)));
        let p: Vec<String> = (2..11)
            .map(|j| j as f32 / n as f32)
            .map(|t| format!("{:.2} {:.2}", mid(t) + wide(t) * 0.3, -high * t + 3.0))
            .collect();
        line(&mut o, &format!("M{}", p.join("L")), rim, w * 0.5);
    }
    o
}

// ------------------------------------------------------------------ mood

fn petals(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let one = |o: &mut String, c: P, turn: f32, long: f32, wide: f32, tone: Rgb| {
        let (s, k) = turn.sin_cos();
        let at = |x: f32, y: f32| add(c, [x * k - y * s, x * s + y * k]);
        // A petal of a cherry has a notch at the end.
        let v = [
            at(0.0, 0.0),
            at(0.0, 0.0),
            at(long * 0.4, -wide),
            at(long * 0.86, -wide * 0.8),
            at(long, -wide * 0.3),
            at(long, -wide * 0.3),
            at(long * 0.87, 0.0),
            at(long * 0.87, 0.0),
            at(long, wide * 0.3),
            at(long, wide * 0.3),
            at(long * 0.86, wide * 0.8),
            at(long * 0.4, wide),
        ];
        shape(o, &soft(&v), &a.fill(tone), Some((a.ink, w * 0.75)));
        let (p, q) = (at(long * 0.12, 0.0), at(long * 0.5, 0.0));
        line(
            o,
            &format!("M{:.2} {:.2}L{:.2} {:.2}", p[0], p[1], q[0], q[1]),
            if a.drawn() {
                a.ink
            } else {
                mix(tone, [200, 60, 110], 0.5)
            },
            w * 0.6,
        );
    };
    if kind % 5 == 0 {
        // A whole flower.
        let t = d.from(0.0, TAU);
        for i in 0..5 {
            one(
                &mut o,
                [0.0, -50.0],
                t + i as f32 / 5.0 * TAU,
                46.0,
                21.0,
                tone,
            );
        }
        let core = if a.drawn() {
            a.ink
        } else {
            mix(tone, [214, 60, 112], 0.6)
        };
        for i in 0..7 {
            let (s, k) = (t + i as f32 / 7.0 * TAU).sin_cos();
            line(
                &mut o,
                &format!("M0 -50l{:.2} {:.2}", k * 13.0, s * 13.0),
                core,
                w * 0.6,
            );
            disc(&mut o, [k * 14.0, -50.0 + s * 14.0], 2.0, &hex(core), None);
        }
        return o;
    }
    // Seen from the side a falling petal is narrow.
    for i in 0..1 + kind % 2 {
        let c = [i as f32 * 62.0 - 20.0, -d.from(20.0, 80.0)];
        let (long, wide) = (d.from(38.0, 50.0), d.from(8.0, 21.0));
        one(
            &mut o,
            c,
            d.from(-0.6, 1.5),
            long,
            wide,
            mix(tone, WHITE, d.one() * 0.35),
        );
    }
    o
}

fn sparkles(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let star = |o: &mut String, c: P, r: f32| {
        let v = |k: f32| {
            format!(
                "M{x:.2} {:.2}Q{x:.2} {y:.2} {:.2} {y:.2}Q{x:.2} {y:.2} {x:.2} {:.2}Q{x:.2} {y:.2} {:.2} {y:.2}Q{x:.2} {y:.2} {x:.2} {:.2}z",
                c[1] - r * k,
                c[0] + r * k * 0.7,
                c[1] + r * k,
                c[0] - r * k * 0.7,
                c[1] - r * k,
                x = c[0],
                y = c[1]
            )
        };
        shape(o, &v(1.0), &a.fill(tone), Some((a.ink, w * 0.8)));
        if !a.drawn() {
            shape(o, &v(0.55), "#ffffff", None);
        }
    };
    let bubble = |o: &mut String, c: P, r: f32| {
        disc(
            o,
            c,
            r,
            &a.fill(mix(tone, WHITE, 0.72)),
            Some((a.ink, w * 0.65)),
        );
        line(
            o,
            &format!(
                "M{:.2} {:.2}A{r1:.2} {r1:.2} 0 0 1 {:.2} {:.2}",
                c[0] - r * 0.6,
                c[1],
                c[0],
                c[1] - r * 0.6,
                r1 = r * 0.6
            ),
            if a.drawn() { a.ink } else { WHITE },
            w * 0.8,
        );
    };
    match kind % 4 {
        0 => star(&mut o, [0.0, -50.0], 50.0),
        1 => {
            star(&mut o, [-12.0, -58.0], 36.0);
            bubble(&mut o, [26.0, -24.0], d.from(7.0, 12.0));
        }
        2 => {
            bubble(&mut o, [0.0, -46.0], d.from(16.0, 26.0));
            star(&mut o, [28.0, -78.0], 18.0);
        }
        _ => {
            star(&mut o, [14.0, -42.0], 26.0);
            star(&mut o, [-22.0, -74.0], 16.0);
            bubble(&mut o, [-20.0, -24.0], 6.0);
        }
    }
    o
}

fn dust(d: &mut Dice, a: &Art, tone: Rgb, w: f32) -> String {
    let mut o = String::new();
    let mut v: Vec<(P, f32)> = vec![];
    for i in 0..4 {
        let r = d.from(15.0, 25.0) * if i == 1 || i == 2 { 1.25 } else { 0.9 };
        v.push((
            [
                (i as f32 - 1.5) * 25.0 + d.from(-4.0, 4.0),
                -r * d.from(0.8, 1.5),
            ],
            r,
        ));
    }
    for ink in [true, false] {
        for (c, r) in &v {
            disc(
                &mut o,
                *c,
                *r,
                &a.fill(tone),
                ink.then_some((a.ink, w * 2.0)),
            );
        }
    }
    if !a.drawn() {
        for (c, r) in &v {
            let low = add(*c, [r * 0.16, r * 0.3]);
            disc(
                &mut o,
                low,
                r * 0.64,
                &hex(mix(tone, [120, 100, 90], 0.2)),
                None,
            );
        }
    }
    // Each puff curls.
    let mut p = String::new();
    for (c, r) in &v {
        let (by, s) = (d.from(0.0, TAU), if d.chance(0.5) { 1.0 } else { -1.0 });
        for j in 0..=12 {
            let t = j as f32 / 12.0;
            let q = add(
                *c,
                mul(
                    [(by + s * t * 4.6).cos(), (by + s * t * 4.6).sin()],
                    r * (0.66 - 0.5 * t),
                ),
            );
            let _ = write!(
                p,
                "{}{:.2} {:.2}",
                if j == 0 { "M" } else { "L" },
                q[0],
                q[1]
            );
        }
    }
    line(&mut o, &p, a.ink, w * 0.65);
    for _ in 0..3 {
        let c = [d.from(-54.0, 54.0), -d.from(52.0, 84.0)];
        disc(
            &mut o,
            c,
            d.from(1.8, 4.5),
            &a.fill(tone),
            Some((a.ink, w * 0.7)),
        );
    }
    o
}

fn grave(d: &mut Dice, a: &Art, tone: Rgb, w: f32, kind: u32) -> String {
    let mut o = String::new();
    let ink = Some((a.ink, w));
    let side = a.fill(mix(tone, DARK, 0.3));
    let face = a.fill(tone);
    let (b, h) = (d.from(20.0, 27.0), d.from(52.0, 74.0));
    let mut thin = String::new();
    match kind % 4 {
        // A round top, drawn twice for its thickness.
        0 | 3 => {
            let p = |x: f32| {
                format!(
                    "M{:.2} 0V{:.2}A{b:.2} {b:.2} 0 0 1 {:.2} {:.2}V0z",
                    x - b,
                    -h + b,
                    x + b,
                    -h + b
                )
            };
            shape(&mut o, &p(6.0), &side, ink);
            shape(&mut o, &p(0.0), &face, ink);
            let _ = write!(
                thin,
                "M0 {:.2}v22M-7 {:.2}h14M{:.2} {:.2}h{:.2}M{:.2} {:.2}h{:.2}",
                -h + 13.0,
                -h + 20.0,
                -b * 0.55,
                -h * 0.36,
                b * 1.1,
                -b * 0.4,
                -h * 0.24,
                b * 0.8
            );
        }
        1 => {
            // A cross.
            let h = h + 18.0;
            let p = |x: f32| {
                [
                    [-6.0, 0.0],
                    [-6.0, -h * 0.58],
                    [-22.0, -h * 0.58],
                    [-22.0, -h * 0.58 - 12.0],
                    [-6.0, -h * 0.58 - 12.0],
                    [-6.0, -h],
                    [6.0, -h],
                    [6.0, -h * 0.58 - 12.0],
                    [22.0, -h * 0.58 - 12.0],
                    [22.0, -h * 0.58],
                    [6.0, -h * 0.58],
                    [6.0, 0.0],
                ]
                .map(|q| add(q, [x, 0.0]))
            };
            shape(&mut o, &ring(&p(5.0)), &side, ink);
            shape(&mut o, &ring(&p(0.0)), &face, ink);
            shape(
                &mut o,
                &ring(&[[-16.0, 0.0], [-13.0, -11.0], [17.0, -11.0], [20.0, 0.0]]),
                &face,
                ink,
            );
        }
        _ => {
            // A pillar on a base.
            let h = h + 20.0;
            shape(
                &mut o,
                &ring(&[
                    [11.0, -12.0],
                    [8.0, -h + 9.0],
                    [15.0, -h + 9.0],
                    [18.0, -12.0],
                ]),
                &side,
                ink,
            );
            shape(
                &mut o,
                &ring(&[
                    [-11.0, -12.0],
                    [-8.0, -h + 9.0],
                    [3.5, -h - 4.0],
                    [15.0, -h + 9.0],
                    [8.0, -h + 9.0],
                    [11.0, -12.0],
                ]),
                &face,
                ink,
            );
            shape(
                &mut o,
                &ring(&[[-20.0, 0.0], [-20.0, -12.0], [24.0, -12.0], [24.0, 0.0]]),
                &side,
                ink,
            );
            let _ = write!(
                thin,
                "M-8 {:.2}H8M-4 {:.2}h8M-4 {:.2}h8",
                -h + 9.0,
                -h * 0.5,
                -h * 0.42
            );
        }
    }
    if d.chance(0.6) {
        let x = d.from(-0.5, 0.3) * b;
        let _ = write!(thin, "M{x:.2} {:.2}l4 6l-3 5l5 7", -h * 0.7);
    }
    line(&mut o, &thin, a.ink, w * 0.65);
    // Grass at the foot.
    let mut blades = String::new();
    for i in 0..7 {
        let x = -b - 4.0 + i as f32 * (b * 2.0 + 14.0) / 6.0 + d.from(-2.0, 2.0);
        let _ = write!(
            blades,
            "M{x:.2} 1l{:.2} {:.2}l{:.2} {:.2}",
            d.from(-5.0, 1.0),
            -d.from(6.0, 13.0),
            4.0,
            9.0
        );
    }
    line(
        &mut o,
        &blades,
        if a.drawn() { a.ink } else { [58, 84, 62] },
        w * 0.9,
    );
    o
}
