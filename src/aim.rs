//! Balloon tails that keep pointing at a character's mouth, and room on the strip.
use crate::model::*;
use std::collections::HashMap;

/// A character or animal from the set: tails point at these.
pub fn speaks(o: &Object) -> bool {
    match &o.kind {
        Kind::Character(_) => true,
        Kind::Solid(s) => s.who.is_some(),
        Kind::Image(i) => !i.fill && i.tile.is_none() && crate::assets::talks(&o.name),
        _ => false,
    }
}

/// Where the character's mouth is and the radius at which a tail stops.
pub fn mouth(o: &Object) -> [f32; 3] {
    if let Some(m) = o.mouth_in_space() {
        return m;
    }
    // The mouth sits about a quarter of the way down the figure.
    if matches!(o.kind, Kind::Image(_)) {
        // Animals have their mouth in the middle of the picture and a big head.
        return [o.pos[0], o.pos[1], o.size[1] * 0.27];
    }
    if let Kind::Character(p) = &o.kind
        && let Some(p) = p.pet.as_ref().filter(|p| !p.human)
    {
        let m = p.mouth();
        let at = o.to_page([
            m[0] * o.size[0] * if o.flip { -1.0 } else { 1.0 },
            m[1] * o.size[1],
        ]);
        return [at[0], at[1], o.size[1] * 0.19];
    }
    let m = if let Kind::Character(p) = &o.kind {
        crate::assets::mouth(p)
    } else {
        [0.0, -0.235]
    };
    let at = o.to_page([
        m[0] * o.size[0] * if o.flip { -1.0 } else { 1.0 },
        m[1] * o.size[1],
    ]);
    [at[0], at[1], o.size[1] * 0.14]
}

/// How much of a character a panel shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    Face,
    Bust,
    Whole,
}

/// Sets the size and place of a character for a close-up, a bust or the whole figure.
pub fn frame(o: &mut Object, s: Shot, r: Rect) {
    let half = mouth(o)[2] * 1.12;
    let fit = r.h().min(r.w() * 1.3);
    let k = match s {
        Shot::Face => fit * 0.33 / half,
        Shot::Bust => fit * 0.2 / half,
        Shot::Whole => (r.h() * 0.86 / o.size[1]).min(r.w() * 0.9 / o.size[0]),
    };
    o.scale(k);
    let m = mouth(o);
    let head = [m[0], m[1] - m[2] * 0.6];
    let x = head[0].clamp(r.x0 + r.w() * 0.25, r.x1 - r.w() * 0.25);
    let d = match s {
        Shot::Face => [
            r.center()[0] - head[0],
            r.center()[1] + r.h() * 0.05 - head[1],
        ],
        Shot::Bust => [x - head[0], r.y0 + r.h() * 0.4 - head[1]],
        Shot::Whole => [
            x - head[0],
            r.y1 - r.h() * 0.04 - o.pos[1] - o.size[1] / 2.0,
        ],
    };
    o.pos = crate::geom::add(o.pos, d);
}

/// A free place for a balloon: away from faces and other texts, inside the panel
/// outline and as close as possible to whoever speaks.
pub fn free_spot(k: &Panel, size: P, who: Option<u64>) -> P {
    let r = k.bbox();
    // A balloon that only touches the frame looks like a mistake.
    let gap = (r.w().min(r.h()) * 0.05).clamp(1.5, 3.0);
    let half = [size[0] / 2.0 + gap, size[1] / 2.0 + gap];
    let cover = |a: Rect, b: Rect| {
        (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0) * (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0)
    };
    let around = |c: P, w: f32, h: f32| {
        Rect::new(
            c[0] - w / 2.0,
            c[1] - h / 2.0,
            c[0] + w / 2.0,
            c[1] + h / 2.0,
        )
    };
    let mut busy: Vec<(Rect, f32)> = vec![];
    let mut speaker = None;
    for o in k.objects().filter(|o| o.visible && !o.fills_panel()) {
        match o.kind {
            _ if speaks(o) => {
                let m = mouth(o);
                let head = [m[0], m[1] - m[2] * 0.6];
                // The face stays clear; in a small panel a balloon may rather cover some hair than the belly.
                busy.push((
                    around([m[0], m[1] - m[2] * 0.3], m[2] * 2.4, m[2] * 2.2),
                    4.0,
                ));
                busy.push((around(head, m[2] * 3.2, m[2] * 3.6), 1.2));
                busy.push((around(o.pos, o.size[0] * 0.6, o.size[1]), 1.0));
                if speaker.is_none() || Some(o.id) == who {
                    speaker = Some(head);
                }
            }
            Kind::Bubble(_) | Kind::Text(_) => {
                busy.push((around(o.pos, o.size[0], o.size[1]), 6.0))
            }
            _ => {}
        }
    }
    let mut best = (f32::MAX, crate::geom::centroid(&k.poly));
    for i in 0..=12 {
        for j in 0..=12 {
            let along = |lo: f32, hi: f32, h: f32, t: f32| {
                if hi - lo > 2.0 * h {
                    lo + h + (hi - lo - 2.0 * h) * t
                } else {
                    (lo + hi) / 2.0
                }
            };
            let c = [
                along(r.x0, r.x1, half[0], i as f32 / 12.0),
                along(r.y0, r.y1, half[1], j as f32 / 12.0),
            ];
            let me = around(c, half[0] * 2.0, half[1] * 2.0);
            let mut cost: f32 = busy.iter().map(|(b, w)| cover(me, *b) * w).sum::<f32>()
                / (size[0] * size[1]).max(1.0);
            // Slanted panels: the balloon's corners must not stick out of the outline.
            cost += [[-0.4, -0.4], [0.4, -0.4], [0.4, 0.4], [-0.4, 0.4]]
                .iter()
                .filter(|d| {
                    !crate::geom::contains(&k.poly, [c[0] + d[0] * size[0], c[1] + d[1] * size[1]])
                })
                .count() as f32
                * 0.6;
            cost += 0.25 * (c[1] - r.y0) / r.h().max(1.0);
            if let Some(h) = speaker {
                cost += 0.25 * (c[0] - h[0]).hypot(c[1] - h[1]) / r.w().hypot(r.h()).max(1.0);
                // Comics are read top to bottom, so a balloon below the head is a last resort.
                cost += if c[1] > h[1] { 0.8 } else { 0.0 };
            }
            if cost < best.0 {
                best = (cost, c);
            }
        }
    }
    best.1
}

/// The part of a face hidden by a rectangle, from 0 to 1.
pub fn hides(m: [f32; 3], r: Rect) -> f32 {
    let f = Rect::new(
        m[0] - m[2],
        m[1] - m[2] * 1.3,
        m[0] + m[2],
        m[1] + m[2] * 0.7,
    );
    let (w, h) = (
        f.x1.min(r.x1) - f.x0.max(r.x0),
        f.y1.min(r.y1) - f.y0.max(r.y0),
    );
    if w > 0.0 && h > 0.0 {
        w * h / (f.w() * f.h()).max(0.01)
    } else {
        0.0
    }
}

/// Finds a new place for the balloon `id`; whoever it would still cover moves down.
pub fn settle(k: &mut Panel, id: u64, who: Option<u64>) {
    let Some(size) = k.objects().find(|o| o.id == id).map(|o| o.size) else {
        return;
    };
    let mut rest = k.clone();
    rest.layers
        .iter_mut()
        .for_each(|l| l.objects.retain(|o| o.id != id));
    let mut pos = free_spot(&rest, size, who);
    let r = k.bbox();
    let covered = |k: &Panel, pos: P| {
        k.objects()
            .filter(|o| speaks(o) && o.visible)
            .map(|o| (o.id, mouth(o)))
            .find(|(_, m)| {
                hides(
                    *m,
                    Rect::new(
                        pos[0] - size[0] / 2.0,
                        pos[1] - size[1] / 2.0,
                        pos[0] + size[0] / 2.0,
                        pos[1] + size[1] / 2.0,
                    ),
                ) > 0.06
            })
    };
    if let Some((hit, m)) = covered(k, pos)
        && size[1] < r.h() * 0.6
    {
        pos[1] = r.y0 + size[1] / 2.0 + 1.5;
        // The chin stays in the panel.
        let down = (pos[1] + size[1] / 2.0 + m[2] * 1.75 - m[1]).min(r.y1 - m[2] * 0.9 - m[1]);
        if let Some(o) = k.objects_mut().find(|o| o.id == hit && !o.locked)
            && down > 0.0
        {
            o.pos[1] += down;
        }
    }
    if let Some(o) = k.objects_mut().find(|o| o.id == id) {
        o.pos = pos;
    }
}

/// Balloons that stick out after the panel changed shape go back inside.
pub fn pull_in(k: &mut Panel) {
    let (ring, c) = (k.poly.clone(), crate::geom::centroid(&k.poly));
    for o in k
        .objects_mut()
        .filter(|o| matches!(o.kind, Kind::Bubble(_)) && !o.locked)
    {
        for _ in 0..20 {
            if [[-0.42, -0.42], [0.42, -0.42], [0.42, 0.42], [-0.42, 0.42]]
                .iter()
                .all(|d| {
                    crate::geom::contains(
                        &ring,
                        [o.pos[0] + d[0] * o.size[0], o.pos[1] + d[1] * o.size[1]],
                    )
                })
            {
                break;
            }
            o.pos = [
                o.pos[0] + (c[0] - o.pos[0]) * 0.08,
                o.pos[1] + (c[1] - o.pos[1]) * 0.08,
            ];
        }
    }
}

/// An object that was inside the panel or the page before a change goes back in after it grew.
pub fn keep_in(page: &mut Page, id: u64, was: Rect) {
    let holds = |r: Rect| {
        was.x0 >= r.x0 - 0.5 && was.y0 >= r.y0 - 0.5 && was.x1 <= r.x1 + 0.5 && was.y1 <= r.y1 + 0.5
    };
    let panel = page.owner(id).and_then(|k| page.panel(k)).map(|k| k.bbox());
    let rooms: Vec<Rect> = panel
        .into_iter()
        .chain([page.safe(), page.trim()])
        .filter(|r| holds(*r))
        .collect();
    let Some(o) = page.object_mut(id) else { return };
    let b = crate::geom::bbox(&o.corners());
    let Some(r) = rooms
        .iter()
        .find(|r| r.w() >= b.w() && r.h() >= b.h())
        .or(rooms.last())
    else {
        return;
    };
    let push = |lo: f32, hi: f32, a: f32, z: f32| {
        if hi - lo > z - a {
            (a + z - lo - hi) / 2.0
        } else {
            (a - lo).max(0.0) + (z - hi).min(0.0)
        }
    };
    o.pos = crate::geom::add(
        o.pos,
        [push(b.x0, b.x1, r.x0, r.x1), push(b.y0, b.y1, r.y0, r.y1)],
    );
}

pub fn tail_down(size: P) -> P {
    [
        size[0] * 0.18,
        size[1] * 0.5 + (size[1] * 0.5).clamp(5.0, 14.0),
    ]
}

/// Tip of the tail in the balloon's own coordinates, aimed at the mouth.
pub fn tip(o: &Object, m: [f32; 3]) -> P {
    let puffs = matches!(&o.kind, Kind::Bubble(b) if b.tails.first().map_or(TailKind::Auto, |t| t.kind).of(b.shape) == TailKind::Puffs);
    let size = o.size;
    let d = o.to_local([m[0], m[1]]);
    // Thought circles end in front of the head, not on the hair.
    let stop = if puffs { m[2] * 1.9 } else { m[2] };
    // The tail ends just before the face; a mouth covered by the balloon is skipped.
    // When the character stands far away, the tail only shows the direction.
    let len = d[0].hypot(d[1]).max(0.1);
    let edge = 1.0
        / (d[0] / (size[0] / 2.0))
            .hypot(d[1] / (size[1] / 2.0))
            .max(1e-3);
    let k = (1.0 - stop / len).min(edge + 2.2 * size[0].hypot(size[1]) / len);
    if k > edge * 1.25 {
        return [d[0] * k, d[1] * k];
    }
    // Right beside the face the tail lies on the cheek, but it still shows who speaks.
    // Only a mouth under the balloon itself cannot be pointed at.
    if edge < 0.87 {
        [
            d[0] * (edge * 1.35).min(0.95),
            d[1] * (edge * 1.35).min(0.95),
        ]
    } else {
        tail_down(size)
    }
}

/// Presses the balloon against the nearest border of its panel.
pub fn press(page: &mut Page, id: u64) -> bool {
    use crate::geom::{add, dot, len, mul, norm, sub};
    let Some(k) = page.owner(id).and_then(|k| page.panel_mut(k)) else {
        return false;
    };
    let ring = k.outline();
    let sign = if crate::geom::area(&ring) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let Some(o) = k.objects_mut().find(|o| o.id == id) else {
        return false;
    };
    let (at, half) = (o.pos, [o.size[0] / 2.0, o.size[1] / 2.0]);
    let side = |i: usize| (ring[i], ring[(i + 1) % ring.len()]);
    // The room between the balloon's edge and the border counts, not the way to its middle.
    let near = (0..ring.len())
        .map(side)
        .filter(|(a, z)| len(sub(*z, *a)) > 1e-3)
        .map(|(a, z)| {
            let d = norm(sub(z, a));
            let out = mul([d[1], -d[0]], sign);
            let q = add(a, mul(d, dot(sub(at, a), d).clamp(0.0, len(sub(z, a)))));
            (
                len(sub(q, at)) - (out[0] * half[0]).hypot(out[1] * half[1]),
                q,
                out,
            )
        });
    let Some((_, q, out)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else {
        return false;
    };
    let n = norm(o.to_local(add(at, out)));
    let Kind::Bubble(b) = &mut o.kind else {
        return false;
    };
    b.press = Some(n);
    let far = crate::bubble::pressed_at(b, [half[0] * 2.0, half[1] * 2.0], n);
    o.pos = sub(q, mul(out, far));
    true
}

/// Turns the tail towards the nearest border: the speaker stands outside the panel.
pub fn send_away(page: &mut Page, id: u64, index: usize) {
    use crate::geom::{len, sub};
    let Some(k) = page.owner(id).and_then(|k| page.panel_mut(k)) else {
        return;
    };
    let r = k.bbox();
    let Some(o) = k.objects_mut().find(|o| o.id == id) else {
        return;
    };
    let (at, half) = (o.pos, [o.size[0] / 2.0, o.size[1] / 2.0]);
    // Slanted a little, a straight tail looks like a chimney.
    let way = [
        [r.x0, at[1] + half[1] * 0.7],
        [r.x1, at[1] + half[1] * 0.7],
        [at[0] + half[0] * 0.3, r.y1],
        [at[0] + half[0] * 0.3, r.y0],
    ];
    let gap = |p: &P| {
        len(sub(*p, at))
            - if (p[0] - at[0]).abs() > (p[1] - at[1]).abs() {
                half[0]
            } else {
                half[1]
            }
    };
    // A balloon lying at the border cannot send its tail through that border.
    let tip = way
        .iter()
        .filter(|p| gap(p) > 2.0)
        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
        .copied()
        .unwrap_or(way[2]);
    let tip = o.to_local(tip);
    if let Kind::Bubble(b) = &mut o.kind
        && let Some(t) = b.tails.get_mut(index)
    {
        (t.tip, t.to, t.mids, t.root, t.short) = (tip, 0, vec![], 0.0, 0.0);
    }
}

/// Balloons pressed against the border stay at it, and tails of speakers outside end there.
fn hold_border(page: &mut Page) {
    use crate::geom::{add, dot, len, mul, norm, sub};
    for k in &mut page.panels {
        let mine = |o: &Object| matches!(&o.kind, Kind::Bubble(b) if b.press.is_some() || b.tails.iter().any(|t| t.kind == TailKind::Cut));
        if !k.objects().any(mine) {
            continue;
        }
        let ring = k.outline();
        let sign = if crate::geom::area(&ring) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        for o in k.objects_mut().filter(|o| mine(o)) {
            let turn = |o: &Object, n: P| sub(o.to_page(n), o.pos);
            let back = |o: &Object, n: P| o.to_local(add(o.pos, n));
            if let Kind::Bubble(b) = &o.kind
                && let Some(n) = b.press
            {
                let want = turn(o, n);
                // The nearest piece of the border on that side.
                let near = (0..ring.len())
                    .map(|i| (ring[i], ring[(i + 1) % ring.len()]))
                    .filter(|(a, z)| len(sub(*z, *a)) > 1e-3)
                    .filter_map(|(a, z)| {
                        let d = norm(sub(z, a));
                        let out = mul([d[1], -d[0]], sign);
                        let along = dot(sub(o.pos, a), d).clamp(0.0, len(sub(z, a)));
                        (dot(out, want) > 0.8).then(|| {
                            (
                                len(sub(add(a, mul(d, along)), o.pos)),
                                out,
                                dot(sub(a, o.pos), out),
                            )
                        })
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let to = near.map(|(_, out, far)| {
                    let n = norm(back(o, out));
                    (n, out, far - crate::bubble::pressed_at(b, o.size, n))
                });
                // Pulled away by hand it lets go.
                let to = to.filter(|t| t.2.abs() < o.size[0].max(o.size[1]) * 0.45);
                if let Some((_, out, by)) = to.filter(|t| t.2.abs() > 0.01) {
                    o.pos = add(o.pos, mul(out, by));
                }
                if let Kind::Bubble(b) = &mut o.kind {
                    match to {
                        Some((m, ..)) if len(sub(m, n)) < 1e-3 => {}
                        _ => b.press = to.map(|t| t.0),
                    }
                }
            }
            if !crate::geom::contains(&ring, o.pos) {
                continue;
            }
            let seen: Vec<P> = ring.iter().map(|p| o.to_local(*p)).collect();
            if let Kind::Bubble(b) = &mut o.kind {
                for t in b.tails.iter_mut().filter(|t| t.kind == TailKind::Cut) {
                    let from = *t.mids.last().unwrap_or(&[0.0; 2]);
                    let seen: Vec<P> = seen.iter().map(|p| sub(*p, from)).collect();
                    if let Some(p) = crate::bubble::exits(&seen, norm(sub(t.tip, from))).first() {
                        let p = add(*p, from);
                        // A tip already there is left alone, so that nothing changes by rounding.
                        if len(sub(p, t.tip)) > 0.01 {
                            t.tip = p;
                        }
                        t.to = 0;
                        let ends =
                            |i: usize| (add(seen[i], from), add(seen[(i + 1) % seen.len()], from));
                        let side = (0..seen.len())
                            .map(ends)
                            .filter(|(a, z)| len(sub(*z, *a)) > 1e-3)
                            .min_by(|a, b| {
                                crate::geom::dist_to_segment(p, a.0, a.1)
                                    .total_cmp(&crate::geom::dist_to_segment(p, b.0, b.1))
                            });
                        if let Some(d) = side
                            .map(|(a, z)| norm(sub(z, a)))
                            .filter(|d| len(sub(*d, t.edge)) > 1e-3)
                        {
                            t.edge = d;
                        }
                    }
                }
            }
        }
    }
}

/// Tails attached to characters follow them after every change on the page.
pub fn follow(page: &mut Page) {
    hold_border(page);
    let used = |o: &Object| matches!(&o.kind, Kind::Bubble(b) if b.tails.iter().any(|t| t.to != 0));
    if !page.all_objects_mut().any(|o| used(o)) {
        return;
    }
    // A figure in space takes long to measure, so only those who speak are asked.
    let wanted: std::collections::HashSet<u64> = page
        .all_objects()
        .filter_map(|o| match &o.kind {
            Kind::Bubble(b) => Some(b.tails.iter().map(|t| t.to)),
            _ => None,
        })
        .flatten()
        .collect();
    let mouths: HashMap<u64, [f32; 3]> = page
        .all_objects_mut()
        .filter(|o| wanted.contains(&o.id) && speaks(o))
        .map(|o| (o.id, mouth(o)))
        .collect();
    for o in page.all_objects_mut().filter(|o| used(o)) {
        let tips: Vec<Option<P>> = match &o.kind {
            Kind::Bubble(b) => b
                .tails
                .iter()
                .map(|t| mouths.get(&t.to).map(|m| tip(o, *m)))
                .collect(),
            _ => continue,
        };
        if let Kind::Bubble(b) = &mut o.kind {
            for (t, new) in b.tails.iter_mut().zip(tips) {
                if let Some(p) = new {
                    t.tip = p;
                }
            }
        }
    }
}

/// The balloon and its character ended up in different panels: the tail picks someone
/// in the balloon's panel, and when nobody is there it lets go and points down.
pub fn retarget(page: &mut Page, moved: &[u64]) {
    let home: HashMap<u64, Option<u64>> = page
        .all_objects()
        .map(|o| (o.id, page.owner(o.id)))
        .collect();
    let people: Vec<(u64, [f32; 3])> = page
        .all_objects()
        .filter(|o| speaks(o) && o.visible)
        .map(|o| (o.id, mouth(o)))
        .collect();
    let own = |id: &u64| home.get(id).copied().flatten();
    for o in page.all_objects_mut() {
        let (id, pos, size) = (o.id, o.pos, o.size);
        let Kind::Bubble(b) = &mut o.kind else {
            continue;
        };
        for t in b
            .tails
            .iter_mut()
            .filter(|t| t.to != 0 && (moved.contains(&id) || moved.contains(&t.to)))
        {
            if own(&id).is_none() || own(&id) == own(&t.to) {
                continue;
            }
            let far = |m: &[f32; 3]| (m[0] - pos[0]).hypot(m[1] - pos[1]);
            t.to = people
                .iter()
                .filter(|p| own(&p.0) == own(&id))
                .min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)))
                .map_or(0, |p| p.0);
            if t.to == 0 {
                (t.tip, t.mids) = (tail_down(size), vec![]);
            }
        }
    }
}

/// Gives the panel and its objects new numbers. Tails keep pointing at the same
/// characters, and joined balloons form a group of their own.
pub fn renew(k: &mut Panel) {
    k.id = new_id();
    let new: HashMap<u64, u64> = k.objects_mut().map(|o| (o.id, new_id())).collect();
    let mut links: HashMap<u64, u64> = HashMap::new();
    for o in k.objects_mut() {
        o.id = new[&o.id];
        if o.group != 0 {
            o.group = *links.entry(o.group).or_insert_with(new_id);
        }
        if let Kind::Bubble(b) = &mut o.kind {
            for t in &mut b.tails {
                t.to = new.get(&t.to).copied().unwrap_or(0);
            }
            if b.link != 0 {
                b.link = *links.entry(b.link).or_insert_with(new_id);
            }
        }
    }
}

pub fn shift(k: &mut Panel, d: P) {
    if k.cell.is_some() {
        let was = k.clone();
        k.poly.iter_mut().for_each(|p| *p = crate::geom::add(*p, d));
        k.carry(&was, |p| crate::geom::add(p, d));
    } else {
        k.poly.iter_mut().for_each(|p| *p = crate::geom::add(*p, d));
    }
    k.objects_mut()
        .for_each(|o| o.pos = crate::geom::add(o.pos, d));
}

/// Opens up the strip: everything that starts below `y` moves down by `d` mm.
pub fn make_room(page: &mut Page, y: f32, d: f32) {
    page.panels
        .iter_mut()
        .filter(|k| k.bbox().y0 >= y - 0.01)
        .for_each(|k| shift(k, [0.0, d]));
    page.objects
        .iter_mut()
        .filter(|o| o.pos[1] >= y)
        .for_each(|o| o.pos[1] += d);
    page.fades
        .iter_mut()
        .filter(|f| f.y >= y)
        .for_each(|f| f.y += d);
    page.h = (page.h + d).max(10.0);
}

/// Removes panels. On a strip the rest moves up when a whole row became free.
pub fn remove_panels(page: &mut Page, ids: &[u64]) {
    for id in ids {
        let Some(i) = page.panels.iter().position(|k| k.id == *id) else {
            continue;
        };
        let b = page.panels.remove(i).bbox();
        let alone = page
            .panels
            .iter()
            .map(|k| k.bbox())
            .all(|q| q.y0 >= b.y1 - 0.01 || q.y1 <= b.y0 + 0.01);
        if page.kind == PageKind::Webtoon && alone && !page.panels.is_empty() {
            let next = page
                .panels
                .iter()
                .map(|k| k.bbox().y0)
                .filter(|y| *y >= b.y1 - 0.01)
                .fold(f32::MAX, f32::min);
            if next < f32::MAX {
                make_room(page, b.y1, b.y0 - next);
            }
        }
    }
}

/// Changes the gaps between rows of the strip by the same amount, so longer pauses
/// stay longer.
pub fn pace(page: &mut Page, gy: f32) {
    let by = gy - page.gutter_y;
    let rows = crate::convert::rows(&page.panels, false);
    let edge = |page: &Page, r: &[usize]| {
        r.iter()
            .map(|&i| page.panels[i].bbox())
            .fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.y0), a.1.max(b.y1)))
    };
    for w in rows.windows(2) {
        let gap = edge(page, &w[1]).0 - edge(page, &w[0]).1;
        // Panels laid on each other on purpose stay that way.
        if gap >= 0.0 {
            make_room(page, edge(page, &w[1]).0, by.max(-gap));
        }
    }
    page.gutter_y = gy;
}

/// A strip never ends in the middle of a panel.
pub fn fit_strip(page: &mut Page) {
    let end = page.panels.iter().map(|k| k.bbox().y1).fold(0.0, f32::max);
    if page.kind == PageKind::Webtoon && end > page.h {
        page.h = end + 16.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets;

    fn strip() -> Page {
        let mut p = Page::webtoon("w", 260.0);
        for (a, b) in [(10.0, 80.0), (100.0, 150.0), (200.0, 250.0)] {
            p.panels.push(Panel::new(Rect::new(4.0, a, 96.0, b).poly()));
        }
        p
    }

    #[test]
    fn a_tail_beside_the_face_still_points_at_it() {
        let c = assets::cast()[0].1.clone();
        let who = Object::new("", [60.0, 60.0], [50.0, 100.0], Kind::Character(c));
        let m = mouth(&who);
        for d in [[-26.0, 4.0], [24.0, -6.0], [-20.0, 16.0]] {
            let b = Object::new(
                "",
                [m[0] + d[0], m[1] + d[1]],
                [36.0, 22.0],
                Kind::Bubble(BubbleObj::new(BubbleShape::Shout, "Hey")),
            );
            let t = tip(&b, m);
            let (a, l) = (
                t[0] * -d[0] + t[1] * -d[1],
                t[0].hypot(t[1]) * d[0].hypot(d[1]),
            );
            assert!(a / l > 0.99, "{d:?} {t:?}");
        }
    }

    #[test]
    fn shots_show_the_face_the_bust_or_everything() {
        let r = Rect::new(10.0, 20.0, 90.0, 80.0);
        for (_, c) in assets::cast().into_iter().take(3) {
            for s in [Shot::Face, Shot::Bust, Shot::Whole, Shot::Face] {
                let mut o = Object::new("", [0.0, 0.0], [20.0, 40.0], Kind::Character(c.clone()));
                frame(&mut o, s, r);
                let m = mouth(&o);
                assert!(
                    m[0] > r.x0 && m[0] < r.x1 && m[1] > r.y0 && m[1] < r.y1,
                    "{s:?} {m:?}"
                );
                assert_eq!(o.pos[1] + o.size[1] / 2.0 > r.y1, s != Shot::Whole);
            }
        }
    }

    #[test]
    fn spacing_moves_panels_without_cutting_them() {
        let mut p = strip();
        pace(&mut p, 24.0);
        let b: Vec<Rect> = p.panels.iter().map(|k| k.bbox()).collect();
        assert_eq!([b[0].h(), b[1].h(), b[2].h()], [70.0, 50.0, 50.0]);
        assert_eq!(
            (b[1].y0 - b[0].y1, b[2].y0 - b[1].y1, p.h),
            (30.0, 60.0, 280.0)
        );
    }

    #[test]
    fn a_pressed_balloon_sticks_to_the_border_until_pulled_away() {
        for ring in [
            Rect::new(0.0, 0.0, 100.0, 80.0).poly().to_vec(),
            vec![[0.0, 0.0], [120.0, 10.0], [90.0, 80.0], [10.0, 90.0]],
        ] {
            for at in [[22.0, 45.0], [55.0, 14.0], [82.0, 45.0], [50.0, 70.0]] {
                for rot in [0.0, 25.0] {
                    let mut p = Page::print("p", 150.0, 120.0);
                    p.panels = vec![Panel::new(ring.clone())];
                    let k = p.panels[0].id;
                    let mut b = BubbleObj::new(BubbleShape::Oval, "Next to the border");
                    b.tails.push(Tail {
                        width: 4.0,
                        tip: [0.0, 9.0],
                        kind: TailKind::Cut,
                        ..Tail::default()
                    });
                    let mut o = Object::new("", at, crate::bubble::auto_size(&b), Kind::Bubble(b));
                    o.rot = rot;
                    let id = o.id;
                    p.insert(Some(k), L_TEXT, o);
                    assert!(press(&mut p, id));
                    follow(&mut p);
                    let look = |p: &Page| {
                        let o = p.object(id).unwrap().clone();
                        let Kind::Bubble(b) = &o.kind else {
                            unreachable!()
                        };
                        (
                            o.pos,
                            b.press,
                            b.tails[0].tip,
                            crate::bubble::fit_text(b, o.size).is_some(),
                            crate::bubble::outline(b, o.size)
                                .body
                                .iter()
                                .map(|q| o.to_page(*q))
                                .collect::<Vec<_>>(),
                        )
                    };
                    let a = look(&p);
                    assert!(a.1.is_some() && a.3, "{at:?} {rot}");
                    // Nothing sticks out, and a part of the outline lies on the border.
                    let gap = |q: &P| {
                        (0..ring.len())
                            .map(|i| {
                                crate::geom::dist_to_segment(
                                    *q,
                                    ring[i],
                                    ring[(i + 1) % ring.len()],
                                )
                            })
                            .fold(f32::MAX, f32::min)
                    };
                    assert!(
                        a.4.iter()
                            .all(|q| crate::geom::contains(&ring, *q) || gap(q) < 1.6),
                        "{at:?} {rot}"
                    );
                    assert!(
                        a.4.iter().filter(|q| gap(q) < 0.05).count() >= 2,
                        "{at:?} {rot}"
                    );
                    follow(&mut p);
                    assert_eq!(look(&p), a, "a second look must not move anything");
                    p.object_mut(id).unwrap().pos = [55.0, 45.0];
                    follow(&mut p);
                    assert_eq!((look(&p).1, look(&p).0), (None, [55.0, 45.0]));
                }
            }
        }
    }

    #[test]
    fn a_speaker_outside_gets_a_tail_that_ends_at_the_border() {
        let mut p = Page::print("p", 150.0, 120.0);
        p.panels = vec![Panel::new(Rect::new(10.0, 10.0, 110.0, 90.0).poly())];
        let k = p.panels[0].id;
        let mut b = BubbleObj::new(BubbleShape::Oval, "Who is there?");
        b.tails.push(Tail {
            width: 4.0,
            to: 5,
            kind: TailKind::Cut,
            ..Tail::default()
        });
        let o = Object::new("", [35.0, 40.0], [36.0, 16.0], Kind::Bubble(b));
        let id = o.id;
        p.insert(Some(k), L_TEXT, o);
        send_away(&mut p, id, 0);
        follow(&mut p);
        let tip = |p: &Page| {
            let o = p.object(id).unwrap();
            let Kind::Bubble(b) = &o.kind else {
                unreachable!()
            };
            assert_eq!(b.tails[0].to, 0);
            o.to_page(b.tails[0].tip)
        };
        assert!((tip(&p)[0] - 10.0).abs() < 0.05, "{:?}", tip(&p));
        // The balloon moves and the tail still reaches the border.
        p.object_mut(id).unwrap().pos = [60.0, 30.0];
        follow(&mut p);
        // Its end lies flat along the border.
        let o = p.object(id).unwrap();
        let Kind::Bubble(b) = &o.kind else {
            unreachable!()
        };
        assert!(
            crate::bubble::outline(b, o.size)
                .body
                .iter()
                .map(|q| o.to_page(*q))
                .all(|q| q[0] > 9.9)
        );
        assert!((tip(&p)[0] - 10.0).abs() < 0.05, "{:?}", tip(&p));
    }

    #[test]
    fn tail_follows_its_speaker() {
        let mut p = strip();
        let who = Object::new(
            "",
            [70.0, 50.0],
            [20.0, 40.0],
            Kind::Character(assets::cast()[0].1.clone()),
        );
        let mut b = BubbleObj::new(BubbleShape::Oval, "Hey");
        b.tails.push(Tail {
            width: 4.0,
            to: who.id,
            ..Tail::default()
        });
        let o = Object::new("", [25.0, 25.0], [30.0, 14.0], Kind::Bubble(b));
        let (w, b) = (who.id, o.id);
        let k = p.panels[0].id;
        p.insert(Some(k), L_COLOR, who);
        p.insert(Some(k), L_TEXT, o);
        let tip = |p: &Page| match &p.object(b).unwrap().kind {
            Kind::Bubble(b) => b.tails[0].tip,
            _ => unreachable!(),
        };
        follow(&mut p);
        assert!(tip(&p)[0] > 0.0);
        p.object_mut(w).unwrap().pos = [30.0, 75.0];
        follow(&mut p);
        let t = tip(&p);
        assert!(t[1] > 7.0 && t[1] > t[0], "{t:?}");
        // The copied panel has its own character and its own tail.
        let mut c = p.panels[0].clone();
        renew(&mut c);
        let to = c
            .objects()
            .find_map(|o| {
                if let Kind::Bubble(b) = &o.kind {
                    Some(b.tails[0].to)
                } else {
                    None
                }
            })
            .unwrap();
        assert!(to != w && c.objects().any(|o| o.id == to));
    }

    #[test]
    fn narration_returns_inside_a_round_panel_and_new_bubbles_avoid_faces() {
        let r = Rect::new(10.0, 10.0, 110.0, 110.0);
        let mut k = Panel::new(crate::geom::shape("Circle", r));
        let cap = Object::new(
            "n",
            [30.0, 17.0],
            [36.0, 10.0],
            Kind::Bubble(BubbleObj::new(BubbleShape::Caption, "Morning")),
        );
        k.layer_mut(L_TEXT).objects.push(cap);
        pull_in(&mut k);
        let o = k.objects().next().unwrap().clone();
        for d in [[-0.42, -0.42], [0.42, -0.42], [0.42, 0.42], [-0.42, 0.42]] {
            assert!(crate::geom::contains(
                &k.poly,
                [o.pos[0] + d[0] * o.size[0], o.pos[1] + d[1] * o.size[1]]
            ));
        }
        let mut k = Panel::new(r.poly());
        let who = Object::new(
            "p",
            [35.0, 65.0],
            [45.0, 90.0],
            Kind::Character(assets::cast()[0].1.clone()),
        );
        let m = mouth(&who);
        k.layer_mut(L_COLOR).objects.push(who);
        let c = free_spot(&k, [40.0, 16.0], None);
        assert!(
            (c[0] - m[0]).abs() > 20.0 || (c[1] - m[1]).abs() > 8.0 + m[2],
            "{c:?} {m:?}"
        );
    }

    #[test]
    fn a_typed_balloon_never_hides_the_face() {
        for (w, h) in [(40.0, 40.0), (43.0, 60.0), (80.0, 60.0)] {
            let r = Rect::new(4.0, 4.0, 4.0 + w, 4.0 + h);
            let mut k = Panel::new(r.poly());
            let mut who = Object::new(
                "p",
                r.center(),
                [h / 2.0, h],
                Kind::Character(assets::cast()[9].1.clone()),
            );
            frame(&mut who, Shot::Whole, r);
            let to = who.id;
            k.layer_mut(L_COLOR).objects.push(who);
            let mut b = BubbleObj::new(BubbleShape::Oval, "Five minutes of work are left");
            b.tails.push(Tail {
                to,
                ..Tail::default()
            });
            let o = Object::new(
                "b",
                r.center(),
                crate::bubble::size_within(&b, w * 0.92),
                Kind::Bubble(b),
            );
            let id = o.id;
            k.layer_mut(L_TEXT).objects.push(o);
            settle(&mut k, id, Some(to));
            let b = k.objects().find(|o| o.id == id).unwrap();
            let m = mouth(k.objects().find(|o| o.id == to).unwrap());
            assert!(
                hides(m, crate::geom::bbox(&b.corners())) < 0.25 && m[1] < r.y1,
                "{w} {h} {m:?}"
            );
        }
    }

    #[test]
    fn a_person_in_space_speaks_with_the_same_mouth() {
        for i in [0, 2, 5] {
            let c = assets::CharSpec {
                pose: assets::Pose::Stand,
                view: assets::View::Front,
                ..assets::cast()[i].1.clone()
            };
            let (w, h) = assets::frame(&c);
            let mut o = Object::new("", [50.0, 60.0], [60.0 * w / h, 60.0], Kind::Character(c));
            let flat = mouth(&o);
            assert!(o.change_space() && speaks(&o));
            let m = mouth(&o);
            assert!(
                (m[0] - flat[0]).hypot(m[1] - flat[1]) < 3.0,
                "{flat:?} {m:?}"
            );
            assert!((m[2] / flat[2] - 1.0).abs() < 0.3, "{flat:?} {m:?}");
        }
    }
}
