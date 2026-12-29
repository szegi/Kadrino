//! Every way of changing a panel, one after another: the panels around always keep the gutter.
use super::super::*;
use crate::curve;
use crate::fit::tests::{grid, worst};

fn app(p: &Page) -> App {
    let mut a = App::new(&Context::default(), None);
    a.follow = true;
    *a.page_mut() = p.clone();
    a
}

/// The longest edge of a panel that looks to the given side.
fn facing(k: &Panel, side: P) -> Option<usize> {
    let v = k.corners();
    let long = |i: usize| geom::len(sub(v[(i + 1) % v.len()], v[i]));
    (0..v.len())
        .filter(|&i| geom::movable(&v, i) && geom::dot(geom::edge_normal(&v, i), side) > 0.8)
        .max_by(|a, b| long(*a).total_cmp(&long(*b)))
}

impl App {
    fn drag_edge(&mut self, i: usize, side: P, d: f32) {
        let orig = self.page().panels.clone();
        let Some(e) = facing(&orig[i], side) else {
            return;
        };
        let (group, places) = self.edge_group((i, e));
        self.push_edge(&orig, places.as_deref(), &group, d, true);
    }
    fn bend_edge(&mut self, i: usize, side: P, d: f32) {
        let orig = self.page().panels.clone();
        let old = orig[i].edit_nodes();
        let mut k = orig[i].clone();
        k.set_nodes(&old);
        let Some(e) = facing(&k, side) else { return };
        let new = curve::bend(&old, e, 0.5, geom::mul(side, d), 0.0);
        self.reshape(orig[i].id, &orig, &old, &new, true);
    }
    fn drag_corner(&mut self, i: usize, d: P) {
        let orig = self.page().panels.clone();
        let old = orig[i].edit_nodes();
        let mut to: Vec<P> = old.iter().map(|n| n.p).collect();
        to[0] = add(to[0], d);
        self.reshape(orig[i].id, &orig, &old, &curve::slide(&old, &to), true);
    }
}

#[test]
fn neighbours_follow_every_change() {
    let sides = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
    let mut p = grid(2, 2);
    // One panel over two others.
    let mut t = p.clone();
    let wide = geom::bbox(&t.panels[0].poly).union(&t.panels[1].bbox());
    t.panels[0].set_corners(wide.poly());
    t.panels.remove(1);
    p.panels[0].fill = Some([255, 255, 255]);
    for (page, name) in [(&p, "2x2"), (&t, "1 over 2")] {
        for (n, s) in geom::SHAPES.iter().enumerate() {
            let i = n % page.panels.len();
            let j = (i + 1) % page.panels.len();
            let side = sides[n % 4];
            let mut a = app(page);
            let id = |a: &App, i: usize| a.page().panels[i].id;
            let check = |a: &App, what: &str| {
                assert!(
                    worst(a.page()).0 > 0.6,
                    "{name} {s}, panel {i} {side:?}, {what}: {:?}",
                    worst(a.page())
                )
            };
            let k = id(&a, i);
            a.give_shape(&[k], s);
            check(&a, "shape");
            a.drag_edge(j, side, 8.0);
            check(&a, "edge of the neighbour");
            a.drag_edge(i, side, -6.0);
            check(&a, "its own edge");
            a.bend_edge(j, side, -7.0);
            check(&a, "bend");
            a.drag_corner(j, [6.0, 4.0]);
            check(&a, "corner");
            let orig = a.page().panels.clone();
            a.scale_panel(&orig, k, 2, [7.0, -9.0]);
            check(&a, "size");
            let k = id(&a, j);
            a.give_shape(&[k], geom::SHAPES[(n * 5 + 3) % 17]);
            check(&a, "shape of the neighbour");
            geom::set_gutters(a.page_mut(), 8.0, 7.0);
            check(&a, "gutters");
        }
    }
}
