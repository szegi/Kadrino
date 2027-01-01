//! Setting the arms, legs and head of a character by pulling its joints on the page.
use super::canvas::{Drag, Map, reach};
use super::widgets::{pick, tick};
use super::*;
use crate::assets::{self, CharSpec};
use crate::pose::{self, Free, Gaze, Hand, Joint, Layer};
use crate::solid::{Reach, Solid};
use egui::{Pos2, Shape, Stroke, Ui};

impl Object {
    /// Whether it has joints: a person or an animal on a human body, flat or in space.
    pub fn has_joints(&self) -> bool {
        match &self.kind {
            Kind::Character(c) => c.pet.as_ref().is_none_or(|p| p.human),
            Kind::Solid(s) => s.has_joints(),
            _ => false,
        }
    }

    /// Units of a model on the page, to the side and down.
    fn scale_of(&self, a: Rect) -> P {
        [
            self.size[0] / a.w().max(1e-4),
            self.size[1] / a.h().max(1e-4),
        ]
    }

    /// Places of the drawing of a figure in space on the page.
    fn space_to_page(&self, a: Rect, q: P) -> P {
        let (c, k) = (a.center(), self.scale_of(a));
        let x = (q[0] - c[0]) * k[0];
        self.to_page([if self.mirrored() { -x } else { x }, (q[1] - c[1]) * k[1]])
    }

    /// Whether it is a character, flat or in space.
    pub(crate) fn is_person(&self) -> bool {
        match &self.kind {
            Kind::Character(_) => true,
            Kind::Solid(s) => s.who.is_some(),
            _ => false,
        }
    }

    /// The character as it looks now, flat or in space.
    pub(crate) fn person(&self) -> Option<CharSpec> {
        match &self.kind {
            Kind::Character(c) => Some(c.clone()),
            Kind::Solid(s) => s.shown(),
            _ => None,
        }
    }

    /// The mouth of a person in space and the radius at which the tail of a balloon stops.
    pub(crate) fn mouth_in_space(&self) -> Option<[f32; 3]> {
        let Kind::Solid(s) = &self.kind else {
            return None;
        };
        s.who.as_ref()?;
        let (a, (q, unit)) = (s.drawing().area, s.mouth());
        let at = self.space_to_page(a, q);
        // The same part of a standing person as on a flat drawing.
        let tall = assets::frame(&CharSpec::default()).1 * unit * self.scale_of(a)[1];
        Some([at[0], at[1], tall * 0.14])
    }

    /// A place of the drawing of a character on the page.
    fn drawing_to_page(&self, c: &CharSpec, q: P) -> P {
        let (w, h) = assets::frame(c);
        let x = q[0] * self.size[0] / w;
        self.to_page([
            if self.mirrored() { -x } else { x },
            q[1] * self.size[1] / h,
        ])
    }

    /// The joints and their places on the page.
    pub fn joints(&self) -> Vec<(Joint, P)> {
        match &self.kind {
            Kind::Character(c) => pose::joints(c)
                .into_iter()
                .map(|(j, q)| (j, self.drawing_to_page(c, q)))
                .collect(),
            Kind::Solid(s) if s.has_joints() => {
                let a = s.drawing().area;
                (s.joints().into_iter())
                    .map(|(j, q)| (j, self.space_to_page(a, q)))
                    .collect()
            }
            _ => vec![],
        }
    }

    /// Lines between the joints.
    fn bones(&self) -> Vec<Vec<P>> {
        match &self.kind {
            Kind::Character(c) => pose::bones(c)
                .into_iter()
                .map(|l| l.into_iter().map(|q| self.drawing_to_page(c, q)).collect())
                .collect(),
            Kind::Solid(s) if s.has_joints() => {
                let a = s.drawing().area;
                (s.bones().into_iter())
                    .map(|l| l.into_iter().map(|q| self.space_to_page(a, q)).collect())
                    .collect()
            }
            _ => vec![],
        }
    }

    /// Pulls a joint to a place on the page; the rest of the figure stays where it was. With Alt
    /// a flat limb gets shorter or longer and one in space points at the viewer, with Shift away.
    pub fn pull(&mut self, j: Joint, at: P, alt: bool, shift: bool) {
        if let Kind::Solid(s) = &self.kind {
            let a = s.drawing().area;
            let (c, k, l) = (a.center(), self.scale_of(a), self.to_local(at));
            let x = if self.mirrored() { -l[0] } else { l[0] };
            let how = match (alt, shift) {
                (true, _) => Reach::Near,
                (_, true) => Reach::Away,
                _ => Reach::Keep,
            };
            let new = s.pull(
                j,
                [x / k[0].max(1e-6) + c[0], l[1] / k[1].max(1e-6) + c[1]],
                how,
            );
            self.reshape(new);
            return;
        }
        if let Kind::Character(c) = &self.kind {
            let (w, h) = assets::frame(c);
            let l = self.to_local(at);
            let x = l[0] * w / self.size[0].max(0.01);
            let to = [
                if self.mirrored() { -x } else { x },
                l[1] * h / self.size[1].max(0.01),
            ];
            let new = pose::pull(c, j, to, alt);
            self.dress(new);
        }
    }
}

impl App {
    /// The figure whose joints are shown.
    pub(super) fn posed(&self) -> Option<&Object> {
        let id = self.posing.filter(|id| {
            self.object == Some(*id)
                && self.more.is_empty()
                && !matches!(self.tab, Tab::Draw | Tab::Panels)
        })?;
        self.page()
            .object(id)
            .filter(|o| o.has_joints() && !self.page().fixed(id))
    }

    /// Shows or hides the joints of a figure.
    pub(super) fn toggle_posing(&mut self, id: u64) {
        if self.posed().is_some_and(|o| o.id == id) {
            self.posing = None;
            return;
        }
        if matches!(self.tab, Tab::Draw | Tab::Panels) {
            self.tab = Tab::People;
        }
        self.look_for = None;
        self.select_object(Some(id));
        self.posing = Some(id);
        self.say("Drag the dots to set the arms, legs and head. Esc ends");
    }

    fn joint_at(&self, m: &Map, s: Pos2) -> Option<(u64, Joint)> {
        let o = self.posed()?;
        o.joints()
            .into_iter()
            .map(|(j, p)| (m.s(p).distance(s), j))
            .filter(|x| x.0 < reach())
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| (o.id, x.1))
    }

    pub(super) fn begin_posing(&mut self, m: &Map, s: Pos2) -> Option<Drag> {
        let (id, joint) = self.joint_at(m, s)?;
        Some(Drag::Joint { id, joint })
    }

    /// A click on a joint is not a click on what lies behind it.
    pub(super) fn click_posing(&self, m: &Map, s: Pos2) -> bool {
        self.joint_at(m, s).is_some()
    }

    pub(super) fn drag_joint(&mut self, id: u64, j: Joint, at: P, alt: bool, shift: bool) {
        if let Some(o) = self.page_mut().object_mut(id) {
            o.pull(j, at, alt, shift);
        }
    }

    pub(super) fn show_joints(&self, m: &Map, p: &egui::Painter) {
        let Some(o) = self.posed() else { return };
        if matches!(o.kind, Kind::Solid(_)) {
            super::canvas::draw_ring(p, super::canvas::spin_ring(m, o, true));
        }
        for l in o.bones() {
            let l: Vec<Pos2> = l.iter().map(|q| m.s(*q)).collect();
            p.add(Shape::line(
                l.clone(),
                Stroke::new(3.5, Color32::from_white_alpha(170)),
            ));
            p.add(Shape::line(l, Stroke::new(1.5, GUIDE)));
        }
        let now = match self.drag {
            Some(Drag::Joint { joint, .. }) => Some(joint),
            _ => None,
        };
        for (j, q) in o.joints() {
            // Ends of the limbs are pulled most often, so they are bigger.
            let r = match j {
                Joint::Hand(_) | Joint::Foot(_) | Joint::Head => 7.0,
                Joint::Toe(_) | Joint::Nose => 4.5,
                _ => 5.5,
            };
            let (a, b) = if now == Some(j) {
                (GUIDE, Color32::WHITE)
            } else {
                (Color32::WHITE, GUIDE)
            };
            p.circle_filled(m.s(q), r, a);
            p.circle_stroke(m.s(q), r, Stroke::new(2.0, b));
        }
    }

    /// The button that shows the joints; true when they are shown.
    fn posing_button(&mut self, ui: &mut Ui, id: u64) -> bool {
        let on = self.posed().is_some_and(|o| o.id == id);
        if ui
            .add(theme::chip(on, tr("Pose by hand").into()))
            .on_hover_text(tr("Shows dots on the arms, legs and head to drag"))
            .clicked()
        {
            self.toggle_posing(id);
        }
        on
    }

    /// The same for a figure in space.
    pub(super) fn posing_space(&mut self, ui: &mut Ui, id: u64, s: &mut Solid) {
        ui.add_space(6.0);
        let on = self.posing_button(ui, id);
        if on {
            ui.label(
                egui::RichText::new(tr(
                    "With Alt a limb points at you, with Shift away from you. The small dot on the face turns the head. The ring next to the figure turns all of it.",
                ))
                .size(12.0)
                .color(theme::muted()),
            );
        }
        if !on && s.joints.is_none() {
            return;
        }
        let was = s.stance();
        let mut j = was.clone();
        if s.who.is_some() {
            for (i, name) in ["Left hand", "Right hand"].into_iter().enumerate() {
                pick(
                    ui,
                    &format!("hand{i}"),
                    tr(name),
                    Hand::ALL,
                    &mut j.hands[i],
                );
            }
            let mut phone = j.phone.is_some();
            if tick(ui, &mut phone, tr("Phone in the hand")).clicked() {
                j.phone = phone.then_some(1);
            }
        }
        super::widgets::slider(ui, "shoulders to the side", &mut j.twist, -80.0..=80.0, "°");
        super::widgets::slider(ui, "head to the side", &mut j.look, -95.0..=95.0, "°");
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Swap sides"))
                .on_hover_text(tr("The left arm and leg do what the right ones did"))
                .clicked()
            {
                j.mirror();
            }
            back = ui
                .button(tr("Ready pose"))
                .on_hover_text(tr("Takes away the changes made by hand"))
                .clicked();
        });
        if back {
            s.joints = (s.who.as_ref()).map(|c| crate::puppet::Joints::of(c).0);
        } else if j != was {
            s.joints = Some(j);
        }
    }

    /// Changes a flat character into one in space or the other way round.
    pub(super) fn change_space(&mut self, id: u64) {
        if self.page().fixed(id) {
            return self.say(super::multi::LOCKED);
        }
        let new = self
            .page()
            .object(id)
            .cloned()
            .and_then(|mut o| o.change_space().then_some(o));
        let Some(new) = new else {
            return self.say("Only characters on two legs have a 3D version");
        };
        let space = matches!(new.kind, Kind::Solid(_));
        if let Some(o) = self.page_mut().object_mut(id) {
            *o = new;
        }
        if space {
            self.say("Drag the ring in the middle of the figure to turn it");
        }
    }

    /// The button that shows the joints, and what cannot be pulled with the mouse.
    pub(super) fn posing_part(&mut self, ui: &mut Ui, id: u64, c: &mut CharSpec) {
        if c.pet.as_ref().is_some_and(|p| !p.human) {
            return;
        }
        ui.add_space(6.0);
        let on = self.posing_button(ui, id);
        if !on && c.free.is_none() {
            return;
        }
        if on {
            ui.label(
                egui::RichText::new(tr(
                    "A hand or a foot takes the whole limb along. With Alt only the dot moves, so the limb gets shorter or longer.",
                ))
                .size(12.0)
                .color(theme::muted()),
            );
        }
        let was = Free::of(c);
        let mut f = was.clone();
        pick(ui, "gaze", tr("Head"), Gaze::ALL, &mut f.gaze);
        for (i, name) in ["Left hand", "Right hand"].into_iter().enumerate() {
            pick(
                ui,
                &format!("hand{i}"),
                tr(name),
                Hand::ALL,
                &mut f.hands[i],
            );
        }
        for (i, name) in ["Left arm", "Right arm"].into_iter().enumerate() {
            pick(
                ui,
                &format!("arm{i}"),
                tr(name),
                Layer::ALL,
                &mut f.layers[i],
            );
        }
        let mut phone = f.phone.is_some();
        if tick(ui, &mut phone, tr("Phone in the hand")).clicked() {
            f.phone = phone.then_some(1);
        }
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Swap sides"))
                .on_hover_text(tr("The left arm and leg do what the right ones did"))
                .clicked()
            {
                f.mirror();
            }
            if ui
                .button(tr("Straighten up"))
                .on_hover_text(tr("The body and head stand upright, arms and legs stay"))
                .clicked()
            {
                (f.lean, f.head) = (0.0, 0.0);
            }
            back = ui
                .add_enabled(c.free.is_some(), egui::Button::new(tr("Ready pose")))
                .on_hover_text(tr("Takes away the changes made by hand"))
                .clicked();
        });
        if back {
            c.free = None;
        } else if f != was {
            c.free = Some(f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{len, sub};

    #[test]
    fn a_joint_goes_where_it_is_pulled_on_a_turned_and_mirrored_object() {
        let mut o = Object::new(
            "",
            [80.0, 90.0],
            [40.0, 80.0],
            Kind::Character(CharSpec::default()),
        );
        (o.rot, o.flip) = (30.0, true);
        let at = |o: &Object, j: Joint| o.joints().iter().find(|x| x.0 == j).unwrap().1;
        for (j, d) in [
            (Joint::Hand(1), [-6.0, -9.0]),
            (Joint::Foot(0), [3.0, -8.0]),
            (Joint::Hand(0), [2.0, -7.0]),
        ] {
            let still = at(&o, Joint::Foot(1));
            let to = crate::geom::add(at(&o, j), d);
            o.pull(j, to, false, false);
            assert!(len(sub(at(&o, j), to)) < 0.05, "{j:?}");
            assert!(len(sub(at(&o, Joint::Foot(1)), still)) < 0.01);
        }
        // A deep lean makes the drawing area wider and nothing else moves.
        let still = at(&o, Joint::Foot(0));
        let hip = o.to_page([0.0, 12.0]);
        o.pull(Joint::Chest, [hip[0] + 30.0, hip[1]], false, false);
        assert!(o.size[0] > 45.0 && (o.size[1] - 80.0).abs() < 0.01);
        assert!(len(sub(at(&o, Joint::Foot(0)), still)) < 0.01);
    }
}
