//! Automatic page numbers, added in the preview and the export.
use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// The outer corner: right on odd pages, the other way round in manga.
    Outer,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Numbers {
    pub place: Place,
    pub first: u32,
    /// A cover without a number.
    pub skip_first: bool,
    pub size_pt: f32,
}

impl Default for Numbers {
    fn default() -> Self {
        Numbers {
            place: Place::Outer,
            first: 1,
            skip_first: true,
            size_pt: 9.0,
        }
    }
}

/// A page ready to show: with a number if the project has one.
pub fn shown(pr: &Project, i: usize) -> Page {
    let mut p = pr.pages[i].clone();
    let Some(n) = pr.numbers else { return p };
    // Only printed pages count; a Webtoon strip does not shift them, and a spread takes two.
    let at = crate::spread::before(&pr.pages, i);
    if p.kind != PageKind::Print {
        return p;
    }
    let leaves = crate::spread::leaves(&p);
    let w = p.w / leaves as f32;
    // A white outline is readable also on an image that runs to the bleed.
    let gap = p.margin.clamp(6.0, 20.0);
    let y = p.h - gap * 0.55;
    for k in 0..leaves {
        if n.skip_first && at + k == 0 {
            continue;
        }
        let number = n.first + (at + k) as u32;
        let mut t = TextObj::plain(&number.to_string());
        t.text.size_pt = n.size_pt;
        t.outline_w = 0.5;
        // On a spread the left half has its number on the left and the right one on the right.
        let right_leaf = (k == 1) != pr.rtl;
        let to_right = if p.spread {
            right_leaf
        } else {
            (number % 2 == 1) != pr.rtl
        };
        let x0 = if p.spread && right_leaf { w } else { 0.0 };
        let x = x0
            + match n.place {
                Place::Center => w / 2.0,
                Place::Outer if to_right => w - gap - 5.0,
                Place::Outer => gap + 5.0,
            };
        let mut o = Object::new(
            "Page number",
            [x, y],
            [16.0, n.size_pt * 0.3528 * 1.12],
            Kind::Text(t),
        );
        // A fixed object number, so that the preview does not refresh forever.
        o.id = u64::MAX - k as u64;
        p.objects.push(o);
    }
    p
}

pub fn all(pr: &Project) -> Vec<Page> {
    (0..pr.pages.len()).map(|i| shown(pr, i)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sit_on_the_outer_edge() {
        let mut pr = Project::new("t");
        for _ in 0..3 {
            pr.pages.push(Page::print("", 182.0, 257.0));
        }
        pr.pages.insert(1, Page::webtoon("", 100.0));
        assert_eq!(all(&pr), pr.pages);
        pr.numbers = Some(Numbers::default());
        let got: Vec<Option<(String, bool)>> = all(&pr)
            .iter()
            .map(|p| {
                p.objects.last().map(|o| {
                    if let Kind::Text(t) = &o.kind {
                        (t.text.text.clone(), o.pos[0] > 91.0)
                    } else {
                        unreachable!()
                    }
                })
            })
            .collect();
        assert_eq!(
            got,
            [
                None,
                None,
                Some(("2".into(), false)),
                Some(("3".into(), true)),
                Some(("4".into(), false))
            ]
        );
        pr.rtl = true;
        assert!(shown(&pr, 2).objects[0].pos[0] > 91.0);
    }

    #[test]
    fn a_spread_carries_two_numbers() {
        let mut pr = Project::new("t");
        let one = pr.pages[0].clone();
        pr.pages.push(crate::spread::blank(&one, "r"));
        pr.pages.push(one);
        pr.numbers = Some(Numbers::default());
        let got = |pr: &Project, i: usize| -> Vec<(String, f32)> {
            shown(pr, i)
                .objects
                .iter()
                .map(|o| {
                    if let Kind::Text(t) = &o.kind {
                        (t.text.text.clone(), o.pos[0])
                    } else {
                        unreachable!()
                    }
                })
                .collect()
        };
        assert_eq!(got(&pr, 1), [("2".into(), 15.0), ("3".into(), 405.0)]);
        assert_eq!(got(&pr, 2)[0].0, "4");
        pr.rtl = true;
        assert_eq!(got(&pr, 1), [("2".into(), 405.0), ("3".into(), 15.0)]);
    }
}
