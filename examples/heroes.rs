//! Sheets with poses set by hand and a hero card: out/poses-free.png, out/hero.png.
use kadrino::assets::{self, *};
use kadrino::hero::{Hero, Power};
use kadrino::pose::{Free, Gaze, Hand as Fist, Joint, pull};
use kadrino::{export, model::*, render::Store};

/// A character with joints pulled one after another.
fn posed(c: &CharSpec, moves: &[(Joint, P)], f: impl Fn(&mut Free)) -> CharSpec {
    let mut c = moves
        .iter()
        .fold(c.clone(), |c, (j, at)| pull(&c, *j, *at, false));
    let mut free = Free::of(&c);
    f(&mut free);
    c.free = Some(free);
    c
}

fn main() {
    use Joint::*;
    let cast = assets::cast();
    let base = |i: usize| CharSpec {
        pose: Pose::Stand,
        ..cast[i].1.clone()
    };
    let all = [
        // A dance, a kick, a deep bow, a thinker, a hug, a sneak in profile, a cartwheel.
        posed(
            &base(1),
            &[
                (Hand(0), [-70.0, -120.0]),
                (Hand(1), [80.0, 20.0]),
                (Foot(1), [70.0, 120.0]),
                (Chest, [-14.0, -16.0]),
                (Head, [20.0, -180.0]),
            ],
            |f| f.hands = [Fist::Spread; 2],
        ),
        posed(
            &base(0),
            &[
                (Chest, [-40.0, -5.0]),
                (Foot(1), [120.0, -10.0]),
                (Hand(1), [40.0, -40.0]),
                (Hand(0), [-90.0, -60.0]),
            ],
            |f| f.gaze = Gaze::FarRight,
        ),
        posed(
            &base(2),
            &[
                (Chest, [70.0, 40.0]),
                (Hand(0), [20.0, 110.0]),
                (Hand(1), [110.0, 120.0]),
            ],
            |_| {},
        ),
        posed(
            &base(3),
            &[
                (Hand(1), [12.0, -78.0]),
                (Hand(0), [10.0, 5.0]),
                (Head, [18.0, -180.0]),
            ],
            |f| f.gaze = Gaze::Left,
        ),
        posed(
            &base(4),
            &[
                (Hand(0), [-90.0, -40.0]),
                (Hand(1), [90.0, -40.0]),
                (Foot(0), [-60.0, 160.0]),
                (Foot(1), [60.0, 160.0]),
            ],
            |f| f.hands = [Fist::Spread; 2],
        ),
        posed(
            &CharSpec {
                view: View::Side,
                ..base(5)
            },
            &[
                (Chest, [30.0, -5.0]),
                (Foot(0), [-50.0, 150.0]),
                (Foot(1), [50.0, 160.0]),
                (Hand(1), [80.0, -20.0]),
                (Hand(0), [70.0, 10.0]),
            ],
            |_| {},
        ),
        posed(
            &base(7),
            &[
                (Chest, [74.0, 80.0]),
                (Foot(0), [-90.0, 20.0]),
                (Foot(1), [-50.0, -40.0]),
            ],
            |f| f.hands = [Fist::Spread; 2],
        ),
        posed(
            &base(8),
            &[
                (Hand(0), [-45.0, 10.0]),
                (Hand(1), [80.0, -90.0]),
                (Knee(0), [-60.0, 80.0]),
            ],
            |f| f.hands[1] = Fist::Thumb,
        ),
    ];
    let mut p = Page::print("Poses", 240.0, 150.0);
    p.panels.clear();
    for (i, c) in all.iter().enumerate() {
        let (w, h) = assets::frame(c);
        let k = (0.16f32).min(58.0 / w);
        p.objects.push(Object::new(
            "",
            [30.0 + (i % 4) as f32 * 60.0, 38.0 + (i / 4) as f32 * 74.0],
            [w * k, h * k],
            Kind::Character(c.clone()),
        ));
    }
    let store = Store::default();
    export::png("out/poses-free.png".as_ref(), &p, &store, 150.0, false).unwrap();
    let hero = Hero {
        motto: "Never late for tea".into(),
        about: "Found a key in the park and opened a door that was not there. Since then nothing in town stays closed. Afraid only of pigeons.".into(),
        look: all[0].clone(),
        outfits: vec![("Winter".into(), CharSpec { outfit: Outfit::Coat, top: [60, 90, 150], ..base(1) }), ("Party".into(), CharSpec { outfit: Outfit::Dress, top: [200, 60, 120], ..base(1) })],
        powers: [("Opens any door", 5), ("Talks to cats", 3), ("Flying", 1)].map(|(n, level)| Power { name: n.into(), level }).to_vec(),
        ..Hero::new("Captain Marmalade", base(1))
    };
    export::png("out/hero.png".as_ref(), &hero.page(), &store, 150.0, false).unwrap();
}
