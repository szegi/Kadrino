//! A sheet with every animal, its poses and faces, and a fist over a panel's border: out/pets.png.
use kadrino::{assets, export, model::*, pets, render::Store};
fn main() {
    let mut p = Page::print("Pets", 400.0, 330.0);
    p.panels.clear();
    p.bg = [222, 232, 240];
    let who = |c: assets::CharSpec, at: P, h: f32| {
        let (a, b) = assets::frame(&c);
        Object::new("", at, [h * a / b, h], Kind::Character(c))
    };
    let base = assets::CharSpec {
        hair: assets::Hair::Bald,
        ..Default::default()
    };
    let all = pets::cast();
    for (i, (_, pet)) in all.iter().enumerate() {
        let x = 26.0 + (i % 8) as f32 * 49.0;
        let y = 28.0 + (i / 8) as f32 * 50.0;
        p.objects.push(who(
            assets::CharSpec {
                pet: Some(pet.clone()),
                ..base.clone()
            },
            [x, y],
            46.0,
        ));
    }
    for (i, (s, _)) in pets::Stance::ALL.iter().enumerate() {
        let c = |n: usize, face| assets::CharSpec {
            face,
            pet: Some(pets::Pet {
                stance: *s,
                ..all[n].1.clone()
            }),
            ..base.clone()
        };
        let x = 26.0 + i as f32 * 49.0;
        p.objects.push(who(
            c([0, 3, 9, 10, 8, 4, 13, 1][i], assets::Face::ALL[i].0),
            [x, 134.0],
            46.0,
        ));
        p.objects.push(who(
            c(
                [3, 13, 0, 5, 0, 2, 4, 0][i],
                assets::Face::ALL[(i + 5) % 13].0,
            ),
            [x, 186.0],
            46.0,
        ));
    }
    for i in 0..9 {
        let pet = Some(pets::Pet {
            human: true,
            extra: pets::Extra::ALL[i % 6].0,
            ..all[[0, 2, 4, 5, 8, 9, 12, 13, 14][i]].1.clone()
        });
        let c = assets::CharSpec {
            pet,
            pose: assets::Pose::ALL[i * 5 % 15].0,
            face: assets::Face::ALL[i].0,
            ..assets::cast()[i].1.clone()
        };
        p.objects.push(who(
            assets::CharSpec {
                hair: assets::Hair::Bald,
                beard: false,
                ..c
            },
            [20.0 + i as f32 * 30.0, 268.0],
            80.0,
        ));
    }
    for (i, opacity) in [1.0, 0.6].into_iter().enumerate() {
        let x = 290.0 + i as f32 * 56.0;
        let mut k = Panel::new(Rect::new(x, 230.0, x + 40.0, 300.0).poly());
        k.fill = Some([255, 236, 170]);
        let mut o = who(assets::cast()[8].1.clone(), [x + 26.0, 270.0], 80.0);
        o.pop = Pop::Part;
        o.opacity = opacity;
        o.spots = vec![assets::parts(&assets::cast()[8].1)[2].1];
        k.layer_mut(L_COLOR).objects.push(o);
        p.panels.push(k);
    }
    let mut q = p.clone();
    for o in q.all_objects_mut() {
        if let Kind::Character(c) = &mut o.kind {
            c.outline = true;
        }
    }
    export::png(
        "out/pets-outline.png".as_ref(),
        &q,
        &Store::default(),
        110.0,
        false,
    )
    .unwrap();
    export::png("out/pets.png".as_ref(), &p, &Store::default(), 110.0, false).unwrap();
}
