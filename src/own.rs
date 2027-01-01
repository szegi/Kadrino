//! A brush made of one's own things: characters and drawings picked on the page stand along
//! the line instead of the ready ones.
use crate::assets::{Face, Pose, View};
use crate::geom::{add, mul, sub};
use crate::model::*;
use crate::scenery::{FEET, TALL};
use crate::things::{Gaze, Look};
use serde::{Deserialize, Serialize};

/// The most things in one brush.
pub const MOST: usize = 40;

/// One of the things: objects around the point of the ground on which they stand, in mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub parts: Vec<Object>,
    pub wide: f32,
    pub tall: f32,
}

/// Whether a brush can be made of it.
pub fn fits(o: &Object) -> bool {
    let kind = match &o.kind {
        Kind::Image(i) => !i.fill && i.tile.is_none(),
        Kind::Stroke(s) => s.row.as_ref().is_none_or(|r| r.own.is_empty()),
        Kind::Character(_) | Kind::Solid(_) | Kind::Text(_) => true,
        Kind::Bubble(_) | Kind::Tone(_) => false,
    };
    kind && !o.fills_panel()
}

/// Where the body of a character or a drawing is. Frames of characters have room for the arms.
pub fn body(o: &Object) -> Rect {
    if let Kind::Character(c) = &o.kind
        && c.pet.as_ref().is_none_or(|p| p.human)
        && o.rot == 0.0
    {
        let k = o.size[1] / crate::assets::frame(c).1.max(1.0);
        let (foot, tall) = (o.pos[1] + FEET * k, TALL * k);
        let half = tall * 0.17;
        return Rect::new(o.pos[0] - half, foot - tall, o.pos[0] + half, foot);
    }
    o.bounds()
}

impl Model {
    fn of(parts: &[&Object]) -> Option<Model> {
        let b = crate::geom::bbox(
            &parts
                .iter()
                .flat_map(|o| body(o).poly())
                .collect::<Vec<P>>(),
        );
        if b.w() < 0.05 || b.h() < 0.05 {
            return None;
        }
        let foot = [b.center()[0], b.y1];
        Some(Model {
            parts: parts
                .iter()
                .map(|o| Object {
                    id: 0,
                    pos: sub(o.pos, foot),
                    pop: Pop::None,
                    spots: vec![],
                    group: 0,
                    loose: String::new(),
                    locked: false,
                    edge: false,
                    ..(*o).clone()
                })
                .collect(),
            wide: b.w(),
            tall: b.h(),
        })
    }

    /// The things that can be looked at from both sides.
    fn turns(&self) -> bool {
        !self.parts.iter().any(|o| matches!(o.kind, Kind::Text(_)))
    }

    /// Its objects in a place on the page, `k` times bigger.
    pub fn stand(&self, at: P, k: f32, angle: f32, flip: bool) -> Vec<Object> {
        let flip = flip && self.turns();
        self.parts
            .iter()
            .map(|p| {
                let mut o = p.clone();
                o.scale(k);
                let mut q = mul(p.pos, k);
                if flip {
                    q[0] = -q[0];
                    o.flip = !o.flip;
                    o.rot = -o.rot;
                }
                o.pos = add(at, crate::pose::around(q, [0.0; 2], angle));
                o.rot += angle;
                o
            })
            .collect()
    }

    pub fn flips(&self, flip: bool) -> bool {
        flip && self.turns()
    }
}

/// Objects of one group are one thing, and so are the lines of a drawing that touch each other.
pub fn models(all: &[Object]) -> Vec<Model> {
    let v: Vec<&Object> = all.iter().filter(|o| fits(o) && o.visible).collect();
    let mut of: Vec<usize> = (0..v.len()).collect();
    let alone = |o: &Object| matches!(o.kind, Kind::Character(_) | Kind::Image(_));
    let boxes: Vec<Rect> = v.iter().map(|o| o.bounds().grow(0.3)).collect();
    for i in 0..v.len() {
        for j in 0..i {
            let mates = v[i].group != 0 && v[i].group == v[j].group;
            let drawn = !alone(v[i])
                && !alone(v[j])
                && v[i].group == v[j].group
                && boxes[i].intersects(&boxes[j]);
            if (mates || drawn) && of[i] != of[j] {
                let (a, b) = (of[i], of[j]);
                of.iter_mut().filter(|x| **x == a).for_each(|x| *x = b);
            }
        }
    }
    let mut seen = vec![];
    for &k in &of {
        if !seen.contains(&k) {
            seen.push(k);
        }
    }
    seen.iter()
        .filter_map(|k| {
            let parts: Vec<&Object> = (v.iter().zip(&of))
                .filter(|x| x.1 == k)
                .map(|x| *x.0)
                .collect();
            Model::of(&parts)
        })
        .take(MOST)
        .collect()
}

/// Every character of the comic once, all equally tall.
pub fn cast(p: &Project) -> Vec<Model> {
    let plain = |c: &crate::assets::CharSpec| crate::assets::CharSpec {
        pose: Pose::Stand,
        face: Face::Calm,
        view: View::Front,
        free: None,
        sweat: false,
        blush: false,
        ..c.clone()
    };
    let mut known = vec![];
    let mut out = vec![];
    for o in p.pages.iter().flat_map(|p| p.all_objects()) {
        let Kind::Character(c) = &o.kind else {
            continue;
        };
        let who = plain(c);
        if known.contains(&who) || out.len() >= MOST {
            continue;
        }
        known.push(who);
        let mut o = Object {
            rot: 0.0,
            opacity: 1.0,
            sketch: None,
            visible: true,
            ..o.clone()
        };
        o.scale(50.0 / body(&o).h().max(0.1));
        out.extend(Model::of(&[&o]));
    }
    out
}

/// A part of a thing in the look of the whole row; people turn to what they look at.
pub(crate) fn dress(o: &mut Object, look: Look, ink: Rgb, gaze: Option<Gaze>) {
    match &mut o.kind {
        Kind::Character(c) => {
            let mut c = c.clone();
            if look == Look::Ink {
                (c.outline, c.ink) = (true, false);
            }
            if let Some(g) = gaze {
                c.view = g.view();
                if g.flee {
                    (c.pose, c.face, c.free) = (Pose::Run, Face::Scared, None);
                }
            }
            // The body keeps its size when the pose needs another frame.
            let k = o.size[1] / o.character_frame().1.max(1.0);
            o.kind = Kind::Character(c);
            let f = o.character_frame();
            o.size = [f.0 * k, f.1 * k];
        }
        Kind::Image(i) if look == Look::Ink => {
            i.recolor = [(crate::render::LINES.to_string(), "1".to_string())].into();
        }
        Kind::Stroke(s) if look == Look::Ink => {
            s.color = if s.area.is_empty() { ink } else { WHITE };
        }
        _ => {}
    }
}

impl Object {
    fn character_frame(&self) -> (f32, f32) {
        match &self.kind {
            Kind::Character(c) => crate::assets::frame(c),
            _ => (1.0, 1.0),
        }
    }

    /// The objects hidden in a brush of one's own things.
    pub fn own_parts(&self) -> impl Iterator<Item = &Object> {
        self.row()
            .into_iter()
            .flat_map(|r| &r.own)
            .flat_map(|m| &m.parts)
    }
}
