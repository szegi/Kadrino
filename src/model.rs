//! The document model. All sizes are in millimetres, and the origin lies in the
//! top left corner of the trimmed page (the bleed has negative coordinates).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub type P = [f32; 2];
pub type Rgb = [u8; 3];

const BIG_ID: u64 = 1 << 60;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn new_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// After loading a project new ids must be greater than the saved ones.
pub fn reserve_ids(max_used: u64) {
    // An absurdly big number comes from a damaged file; `mend` gives it a new one.
    if max_used < BIG_ID {
        NEXT_ID.fetch_max(max_used + 1, Ordering::Relaxed);
    }
}

pub const BLACK: Rgb = [17, 17, 17];
pub const WHITE: Rgb = [255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }
    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    pub fn center(&self) -> P {
        [(self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0]
    }
    pub fn grow(&self, d: f32) -> Self {
        Self::new(self.x0 - d, self.y0 - d, self.x1 + d, self.y1 + d)
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
    pub fn union(&self, o: &Rect) -> Self {
        Self::new(
            self.x0.min(o.x0),
            self.y0.min(o.y0),
            self.x1.max(o.x1),
            self.y1.max(o.y1),
        )
    }
    pub fn poly(&self) -> Vec<P> {
        vec![
            [self.x0, self.y0],
            [self.x1, self.y0],
            [self.x1, self.y1],
            [self.x0, self.y1],
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub pages: Vec<Page>,
    #[serde(default)]
    pub script: String,
    /// Numbers of the script lines that are already on the canvas.
    #[serde(default)]
    pub used_lines: Vec<usize>,
    /// Reading from right to left (manga).
    #[serde(default)]
    pub rtl: bool,
    /// Page numbers; none means there are no numbers.
    #[serde(default)]
    pub numbers: Option<crate::numbers::Numbers>,
    /// Patterns without seams; they are not pages of the comic.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<Pattern>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageKind {
    Print,
    Webtoon,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: u64,
    pub name: String,
    pub kind: PageKind,
    pub w: f32,
    pub h: f32,
    pub bleed: f32,
    pub margin: f32,
    /// Gap between panels lying side by side.
    pub gutter_x: f32,
    /// Gap between panels lying one below the other.
    pub gutter_y: f32,
    pub bg: Rgb,
    pub panels: Vec<Panel>,
    /// Free objects, above all panels.
    pub objects: Vec<Object>,
    /// Two booklet pages on one canvas; `w` covers both.
    #[serde(default)]
    pub spread: bool,
    /// Background colour changes on a Webtoon strip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fades: Vec<Fade>,
    /// Backgrounds and tones of panels that a smaller layout had no room for.
    /// They come back with the next layout that has an empty panel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spare: Vec<Vec<Layer>>,
    /// The page is a tile of a pattern without seams: it repeats in all directions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<Wrap>,
    /// The part of a spread shown in the export; in the project always the whole.
    #[serde(skip)]
    pub half: Half,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrap {
    /// No background behind the pattern.
    #[serde(default)]
    pub clear: bool,
}

/// A pattern drawn by the person, with the picture last made of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub page: Page,
    #[serde(default)]
    pub asset: String,
}

/// From `y` on the background fades to `color` over `len` mm and stays so.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fade {
    pub y: f32,
    pub len: f32,
    pub color: Rgb,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Half {
    #[default]
    Whole,
    Left,
    Right,
}

/// Width of a Webtoon strip in mm (800 px when exported).
pub const WEBTOON_W: f32 = 100.0;

impl Page {
    pub fn print(name: &str, w: f32, h: f32) -> Self {
        let mut p = Page {
            id: new_id(),
            name: name.into(),
            kind: PageKind::Print,
            w,
            h,
            bleed: 3.0,
            margin: 10.0,
            gutter_x: 3.0,
            gutter_y: 5.0,
            bg: WHITE,
            panels: vec![],
            objects: vec![],
            spread: false,
            fades: vec![],
            spare: vec![],
            wrap: None,
            half: Half::Whole,
        };
        p.panels.push(Panel::new(p.safe().poly()));
        p
    }
    pub fn webtoon(name: &str, h: f32) -> Self {
        let mut p = Page::print(name, WEBTOON_W, h);
        p.kind = PageKind::Webtoon;
        p.bleed = 0.0;
        p.margin = 4.0;
        p.gutter_x = 3.0;
        p.gutter_y = 14.0;
        p.panels.clear();
        p
    }
    /// Whether it is a story for the phone, where the app covers the top and the bottom.
    pub fn is_story(&self) -> bool {
        (self.w - crate::export::WEB_W).abs() < 0.01 && self.bleed == 0.0 && self.h > self.w * 1.7
    }
    /// The part of `r` that the buttons of a phone app do not cover.
    pub fn open_part(&self, r: Rect) -> Rect {
        if !self.is_story() {
            return r;
        }
        Rect::new(
            r.x0,
            r.y0.max(self.h * 250.0 / 1920.0),
            r.x1,
            r.y1.min(self.h * (1.0 - 340.0 / 1920.0)),
        )
    }
    pub fn safe(&self) -> Rect {
        let m = self.margin;
        Rect::new(m, m, self.w - m, self.h - m)
    }
    pub fn trim(&self) -> Rect {
        Rect::new(0.0, 0.0, self.w, self.h)
    }
    /// The same place in the first tile of a pattern; on a plain page nothing changes.
    pub fn wrapped(&self, p: P) -> P {
        if self.wrap.is_some() {
            [p[0].rem_euclid(self.w), p[1].rem_euclid(self.h)]
        } else {
            p
        }
    }
    /// Places where something lies that shows at `p`: only `p` on a page, and nine in a pattern,
    /// where a drawing can stick out over any edge of the tile.
    pub fn repeats(&self, p: P) -> Vec<P> {
        if self.wrap.is_none() {
            return vec![p];
        }
        let q = self.wrapped(p);
        (0..9)
            .map(|i| {
                [
                    q[0] + (i % 3 - 1) as f32 * self.w,
                    q[1] + (i / 3 - 1) as f32 * self.h,
                ]
            })
            .collect()
    }
    pub fn bleed_rect(&self) -> Rect {
        self.trim().grow(self.bleed)
    }
    pub fn panel(&self, id: u64) -> Option<&Panel> {
        self.panels.iter().find(|p| p.id == id)
    }
    pub fn panel_mut(&mut self, id: u64) -> Option<&mut Panel> {
        self.panels.iter_mut().find(|p| p.id == id)
    }
    /// The topmost panel under the point.
    pub fn panel_at(&self, p: P) -> Option<u64> {
        self.panels
            .iter()
            .rev()
            .find(|k| crate::geom::contains(&k.poly, p))
            .map(|k| k.id)
    }
    pub fn object(&self, id: u64) -> Option<&Object> {
        self.objects
            .iter()
            .chain(
                self.panels
                    .iter()
                    .flat_map(|p| p.layers.iter().flat_map(|l| &l.objects)),
            )
            .find(|o| o.id == id)
    }
    pub fn all_objects(&self) -> impl Iterator<Item = &Object> {
        self.panels
            .iter()
            .flat_map(|k| k.objects())
            .chain(&self.objects)
    }
    pub fn all_objects_mut(&mut self) -> impl Iterator<Item = &mut Object> {
        self.objects.iter_mut().chain(
            self.panels
                .iter_mut()
                .flat_map(|p| p.layers.iter_mut().flat_map(|l| &mut l.objects)),
        )
    }
    pub fn object_mut(&mut self, id: u64) -> Option<&mut Object> {
        self.all_objects_mut().find(|o| o.id == id)
    }
    /// Whether the object must stay as it is: locked itself, or on a locked or hidden layer.
    pub fn fixed(&self, id: u64) -> bool {
        self.object(id).is_some_and(|o| o.locked)
            || self
                .panels
                .iter()
                .flat_map(|k| &k.layers)
                .any(|l| (l.locked || !l.visible) && l.objects.iter().any(|o| o.id == id))
    }
    /// The panel the object belongs to.
    pub fn owner(&self, id: u64) -> Option<u64> {
        self.panels
            .iter()
            .find(|p| {
                p.layers
                    .iter()
                    .any(|l| l.objects.iter().any(|o| o.id == id))
            })
            .map(|p| p.id)
    }
    /// The list (siblings on the layer) in which the object lies, and its index.
    pub fn siblings_mut(&mut self, id: u64) -> Option<(&mut Vec<Object>, usize)> {
        if let Some(i) = self.objects.iter().position(|o| o.id == id) {
            return Some((&mut self.objects, i));
        }
        for l in self.panels.iter_mut().flat_map(|p| &mut p.layers) {
            if let Some(i) = l.objects.iter().position(|o| o.id == id) {
                return Some((&mut l.objects, i));
            }
        }
        None
    }
    pub fn take_object(&mut self, id: u64) -> Option<Object> {
        let (v, i) = self.siblings_mut(id)?;
        Some(v.remove(i))
    }
    /// Adds the object to the given layer of a panel, or loose on the page.
    pub fn insert(&mut self, panel: Option<u64>, layer: &str, obj: Object) {
        match panel.and_then(|id| self.panel_mut(id)) {
            Some(p) => p.layer_mut(layer).objects.push(obj),
            None => self.objects.push(Object {
                loose: layer.into(),
                ..obj
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Border {
    Solid,
    Dashed,
    Rough,
    Brush,
    Double,
    None,
    Dotted,
    /// A wavy edge outside the panel.
    Wave,
    Zigzag,
    /// Half circles like the edge of a postage stamp.
    Stamp,
    /// Film with holes.
    Film,
    Neon,
    /// A panel casting a shadow to the right and down.
    Shadow,
    Rainbow,
    Hearts,
    Stars,
    Crayon,
    Pixels,
    Rope,
}

impl Border {
    pub const ALL: [(Border, &'static str); 19] = [
        (Border::Solid, "Plain"),
        (Border::Dashed, "Dashed"),
        (Border::Rough, "Ragged"),
        (Border::Brush, "Brush"),
        (Border::Double, "Double"),
        (Border::Dotted, "Dots"),
        (Border::Wave, "Wave"),
        (Border::Zigzag, "Scallops"),
        (Border::Stamp, "Stamp"),
        (Border::Film, "Film strip"),
        (Border::Neon, "Neon"),
        (Border::Shadow, "Shadow"),
        (Border::Rainbow, "Rainbow"),
        (Border::Hearts, "Little hearts"),
        (Border::Stars, "Stars"),
        (Border::Crayon, "Crayon"),
        (Border::Pixels, "Pixels"),
        (Border::Rope, "Rope"),
        (Border::None, "No border"),
    ];
}

/// A ready border to choose from a picture.
pub struct Frame {
    pub name: &'static str,
    pub border: Border,
    pub w: f32,
    pub radius: f32,
    pub color: Rgb,
}

const fn frame(name: &'static str, border: Border, w: f32, radius: f32, color: Rgb) -> Frame {
    Frame {
        name,
        border,
        w,
        radius,
        color,
    }
}

pub const FRAMES: [Frame; 26] = [
    frame("Plain", Border::Solid, 0.5, 0.0, BLACK),
    frame("Thick line", Border::Solid, 1.6, 0.0, BLACK),
    frame("Round corners", Border::Solid, 0.8, 8.0, BLACK),
    frame("Red", Border::Solid, 1.8, 5.0, [220, 50, 47]),
    frame("Blue", Border::Solid, 1.8, 5.0, [38, 110, 214]),
    frame("Double", Border::Double, 0.5, 0.0, BLACK),
    frame("Dashes", Border::Dashed, 0.8, 3.0, BLACK),
    frame("Dots", Border::Dotted, 0.9, 3.0, [233, 84, 148]),
    frame("Ragged", Border::Rough, 1.0, 0.0, BLACK),
    frame("Brush", Border::Brush, 1.4, 0.0, BLACK),
    frame("Wave", Border::Wave, 0.7, 4.0, [38, 150, 200]),
    frame("Scallops", Border::Zigzag, 0.8, 0.0, [230, 90, 30]),
    frame("Stamp", Border::Stamp, 0.7, 0.0, [120, 84, 190]),
    frame("Film strip", Border::Film, 0.5, 0.0, BLACK),
    frame("Pink neon", Border::Neon, 0.6, 4.0, [255, 60, 170]),
    frame("Green neon", Border::Neon, 0.6, 4.0, [40, 210, 90]),
    frame("Shadow", Border::Shadow, 0.6, 0.0, BLACK),
    frame("Yellow shadow", Border::Shadow, 0.8, 4.0, [240, 170, 0]),
    frame("Gold", Border::Double, 0.8, 3.0, [196, 146, 24]),
    frame("Rainbow", Border::Rainbow, 1.6, 4.0, [226, 50, 40]),
    frame("Little hearts", Border::Hearts, 0.7, 0.0, [235, 70, 130]),
    frame("Stars", Border::Stars, 0.7, 0.0, [245, 175, 20]),
    frame("Crayon", Border::Crayon, 0.7, 2.0, [40, 105, 215]),
    frame("Pixels", Border::Pixels, 0.7, 0.0, [70, 175, 75]),
    frame("Rope", Border::Rope, 0.8, 5.0, [214, 170, 104]),
    frame("No border", Border::None, 0.5, 0.0, BLACK),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub id: u64,
    pub poly: Vec<P>,
    /// Places in `poly` where the curves of `curve::STEPS` pieces start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arcs: Vec<usize>,
    pub radius: f32,
    pub border: Border,
    pub border_w: f32,
    pub border_color: Rgb,
    pub fill: Option<Rgb>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<Sketch>,
    /// The place in the layout, when the outline differs from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<Box<crate::fit::Cell>>,
    pub layers: Vec<Layer>,
}

pub const L_BG: &str = "Background";
pub const L_COLOR: &str = "Colour";
pub const L_INK: &str = "Ink";
pub const L_SKETCH: &str = "Sketch";
pub const L_TEXT: &str = "Balloons";

impl Panel {
    /// The panel lost its stamped outline, so the drawings of the stamps go too.
    pub fn drop_stamps(&mut self) {
        self.layers
            .iter_mut()
            .for_each(|l| l.objects.retain(|o| !o.edge));
    }
    pub fn new(poly: Vec<P>) -> Self {
        Panel {
            id: new_id(),
            poly,
            arcs: vec![],
            radius: 0.0,
            border: Border::Solid,
            border_w: 0.7,
            border_color: BLACK,
            fill: Some(WHITE),
            sketch: None,
            cell: None,
            layers: [L_BG, L_COLOR, L_INK, L_SKETCH, L_TEXT]
                .iter()
                .map(|n| Layer {
                    export: *n != L_SKETCH,
                    ..Layer::new(n)
                })
                .collect(),
        }
    }
    /// Whether the outline is an upright rectangle.
    pub fn is_box(&self) -> bool {
        let c = self.corners();
        c.len() == 4
            && (0..4).all(|i| {
                let (a, b) = (c[i], c[(i + 1) % 4]);
                (a[0] - b[0]).abs() < 0.05 || (a[1] - b[1]).abs() < 0.05
            })
    }
    pub fn bbox(&self) -> Rect {
        crate::geom::bbox(&self.poly)
    }
    pub fn layer_mut(&mut self, name: &str) -> &mut Layer {
        let i = match self.layers.iter().position(|l| l.name == name) {
            Some(i) => i,
            None => {
                self.layers.push(Layer::new(name));
                self.layers.len() - 1
            }
        };
        &mut self.layers[i]
    }
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.layers.iter().flat_map(|l| &l.objects)
    }
    pub fn objects_mut(&mut self) -> impl Iterator<Item = &mut Object> {
        self.layers.iter_mut().flat_map(|l| &mut l.objects)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    /// Whether the layer is exported (the sketch is not, by default).
    pub export: bool,
    pub objects: Vec<Object>,
}

impl ImageObj {
    /// The panel changed from `was` to `now`; the tiles stay where they were on the page.
    pub fn keep_tiles(&mut self, was: Rect, now: Rect) {
        let (a, b) = (was.center(), now.center());
        let (s, c) = (-self.turn).to_radians().sin_cos();
        let d = [a[0] - b[0], a[1] - b[1]];
        let d = [d[0] * c - d[1] * s, d[0] * s + d[1] * c];
        self.shift[0] += (was.x0 - a[0]) - (now.x0 - b[0]) + d[0];
        self.shift[1] += (was.y0 - a[1]) - (now.y0 - b[1]) + d[1];
    }
}

impl Layer {
    pub fn new(name: &str) -> Self {
        Layer {
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 1.0,
            export: true,
            objects: vec![],
        }
    }
}

/// How colours are laid in a hand-drawn picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hatch {
    Solid,
    Lines,
    Cross,
}

impl Hatch {
    pub const ALL: [(Hatch, &'static str); 3] = [
        (Hatch::Solid, "Full colour"),
        (Hatch::Lines, "Marker strokes"),
        (Hatch::Cross, "Crossed strokes"),
    ];
}

/// The look of a drawing made by hand, for an object or a panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sketch {
    /// How much the hand trembles; 1 is usual.
    pub rough: f32,
    pub fill: Hatch,
    /// Distance between strokes; 1 is usual.
    pub gap: f32,
    pub seed: u32,
    /// In a panel: also everything inside it, not only the border.
    pub inside: bool,
}

impl Default for Sketch {
    fn default() -> Self {
        Sketch {
            rough: 1.0,
            fill: Hatch::Lines,
            gap: 1.0,
            seed: 1,
            inside: true,
        }
    }
}

impl Sketch {
    /// Carries one change, made on the first of many things, over to `to` and leaves its other settings alone.
    pub fn carry(old: &Option<Sketch>, new: &Option<Sketch>, to: &mut Option<Sketch>) {
        let (Some(a), Some(b), Some(t)) = (old, new, to.as_mut()) else {
            if old.is_some() != new.is_some() {
                *to = new.as_ref().map(|n| to.clone().unwrap_or(n.clone()));
            }
            return;
        };
        if a.rough != b.rough {
            t.rough = b.rough;
        }
        if a.fill != b.fill {
            t.fill = b.fill;
        }
        if a.gap != b.gap {
            t.gap = b.gap;
        }
        if a.inside != b.inside {
            t.inside = b.inside;
        }
        if a.seed != b.seed {
            t.seed = (t.seed * 31 + 17) % 9973;
        }
    }
}

/// Letting an object out of the panel's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pop {
    None,
    Full,
    Top,
    Bottom,
    Left,
    Right,
    /// Only the chosen circles: `Object::spots`.
    Part,
}

impl Pop {
    pub const ALL: [(Pop, &'static str); 7] = [
        (Pop::None, "Clipped to the panel"),
        (Pop::Full, "All above the border"),
        (Pop::Part, "Only a chosen part sticks out"),
        (Pop::Top, "Sticks out at the top only"),
        (Pop::Bottom, "Sticks out at the bottom only"),
        (Pop::Left, "Sticks out on the left only"),
        (Pop::Right, "Sticks out on the right only"),
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: u64,
    pub name: String,
    /// Centre of the object.
    pub pos: P,
    pub size: P,
    /// Rotation in degrees.
    pub rot: f32,
    pub flip: bool,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    pub pop: Pop,
    /// Circles of the picture that stick out with `Pop::Part`: centre in fractions of the size
    /// (measured from the middle, before mirroring) and radius in fractions of the height.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spots: Vec<[f32; 3]>,
    /// Shared number of grouped objects; 0 means no group.
    #[serde(default)]
    pub group: u64,
    /// Layer of an object outside the panels, such as a sketch on the margin.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub loose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch: Option<Sketch>,
    /// The drawing of a stamp: it goes with the outline of the panel when that is stretched.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edge: bool,
    /// A line along which the text or copies of the picture run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<crate::track::Track>,
    pub kind: Kind,
}

impl Object {
    /// Repairs numbers from a damaged file that no drawing survives.
    pub(crate) fn mend(&mut self) {
        let o = self;
        let good = |v: f32| v.is_finite() && v.abs() < 1e5;
        let within = |v: &mut f32, lo: f32, hi: f32, other: f32| {
            *v = if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                other
            }
        };
        if let Kind::Image(i) = &mut o.kind {
            within(&mut i.turn, -360.0, 360.0, 0.0);
        }
        if let Some(t) = &mut o.track {
            t.pts.retain(|p| p.iter().all(|v| good(*v)));
            within(&mut t.item, 0.3, 1000.0, 10.0);
            within(&mut t.gap, -1000.0, 1000.0, 1.5);
            within(&mut t.away, -1000.0, 1000.0, 0.0);
            t.home.iter_mut().for_each(|v| within(v, 0.1, 1e4, 10.0));
        }
        if let Kind::Stroke(s) = &mut o.kind {
            s.pts.retain(|p| p.iter().all(|v| good(*v)));
            s.area
                .iter_mut()
                .for_each(|v| v.retain(|p| p.iter().all(|v| good(*v))));
            within(&mut s.width, 0.0, 200.0, 1.6);
            if let Some(r) = &mut s.row {
                r.mend();
            }
        }
        if let Kind::Character(c) = &mut o.kind
            && let Some(f) = &mut c.free
        {
            f.mend();
        }
        if let Kind::Solid(s) = &mut o.kind {
            s.dims.iter_mut().for_each(|v| within(v, 0.05, 20.0, 1.0));
            s.turn
                .iter_mut()
                .for_each(|v| within(v, -360.0, 360.0, 0.0));
            within(&mut s.depth, 0.0, 1.0, 0.3);
            within(&mut s.line, 0.0, 20.0, 0.5);
            if let Some(j) = &mut s.joints {
                j.mend();
            }
        }
    }

    /// Stretches the drawing of a stamp like the outline around it, from `a` to `b`.
    pub fn follow_edge(&mut self, a: Rect, b: Rect) {
        // A part of the outline that is or becomes straight has no height, and the drawing must not vanish with it.
        let part = |from: f32, to: f32| {
            if from < 0.1 || to < 0.1 {
                1.0
            } else {
                to / from
            }
        };
        let k = [part(a.w(), b.w()), part(a.h(), b.h())];
        let (s, c) = self.rot.to_radians().sin_cos();
        self.pos = [
            b.x0 + (self.pos[0] - a.x0) * k[0],
            b.y0 + (self.pos[1] - a.y0) * k[1],
        ];
        self.size = [
            self.size[0] * (c * k[0]).hypot(s * k[1]),
            self.size[1] * (s * k[0]).hypot(c * k[1]),
        ];
    }
    /// The name for lists. Older comics call every effect after its kind only.
    pub fn title(&self) -> &str {
        match &self.kind {
            Kind::Tone(t) if ToneKind::ALL.iter().any(|k| k.1 == self.name) => t.title(),
            _ => &self.name,
        }
    }
    pub fn new(name: &str, pos: P, size: P, kind: Kind) -> Self {
        Object {
            loose: String::new(),
            sketch: None,
            edge: false,
            track: None,
            id: new_id(),
            name: name.into(),
            pos,
            size,
            rot: 0.0,
            flip: false,
            opacity: 1.0,
            visible: true,
            locked: false,
            pop: Pop::None,
            spots: vec![],
            group: 0,
            kind,
        }
    }
    pub fn to_local(&self, p: P) -> P {
        let (s, c) = self.rot.to_radians().sin_cos();
        let d = [p[0] - self.pos[0], p[1] - self.pos[1]];
        [d[0] * c + d[1] * s, -d[0] * s + d[1] * c]
    }
    pub fn to_page(&self, p: P) -> P {
        let (s, c) = self.rot.to_radians().sin_cos();
        [
            self.pos[0] + p[0] * c - p[1] * s,
            self.pos[1] + p[0] * s + p[1] * c,
        ]
    }
    pub fn corners(&self) -> [P; 4] {
        let (a, b) = (self.size[0] / 2.0, self.size[1] / 2.0);
        [[-a, -b], [a, -b], [a, b], [-a, b]].map(|p| self.to_page(p))
    }
    /// Changes the look of a character. An animal on its own legs has another drawing area than
    /// a figure on two legs, so the size follows it and the feet stay in place.
    pub fn dress(&mut self, new: crate::assets::CharSpec) {
        let Kind::Character(c) = &mut self.kind else {
            return;
        };
        let (a, b) = (crate::assets::frame(c), crate::assets::frame(&new));
        // A circle around a hand goes where the hand goes.
        let (was, now) = (crate::assets::parts(c), crate::assets::parts(&new));
        for s in &mut self.spots {
            if let Some(at) = was
                .iter()
                .find(|p| p.1 == *s)
                .and_then(|p| now.iter().find(|q| q.0 == p.0))
            {
                *s = at.1;
            }
        }
        let small = |c: &crate::assets::CharSpec| c.pet.as_ref().is_some_and(|p| !p.human);
        let swap = small(c) != small(&new);
        *c = new;
        if a != b && !swap {
            // A wider pose takes more room around the same middle.
            let k = [b.0 / a.0, b.1 / a.1];
            self.size = [self.size[0] * k[0], self.size[1] * k[1]];
            for s in &mut self.spots {
                if !now.iter().any(|p| p.1 == *s) {
                    *s = [s[0] / k[0], s[1] / k[1], s[2] / k[1]];
                }
            }
        } else if a != b {
            // An animal is about half as tall as a human.
            let k = if b.1 < a.1 { 0.55 } else { 1.0 / 0.55 };
            let (old, h) = (self.size[1], self.size[1] * k);
            self.pos = self.to_page([0.0, (old - h) / 2.0]);
            self.size = [h * b.0 / b.1, h];
            self.spots.clear();
        }
    }
    /// Whether the picture is drawn mirrored.
    pub fn mirrored(&self) -> bool {
        self.flip
            && self.track.is_none()
            && matches!(
                self.kind,
                Kind::Image(_) | Kind::Character(_) | Kind::Stroke(_) | Kind::Solid(_)
            )
    }
    /// Centre on the page and radius of a circle that sticks out.
    pub fn spot(&self, s: &[f32; 3]) -> (P, f32) {
        let x = if self.mirrored() { -s[0] } else { s[0] };
        (
            self.to_page([x * self.size[0], s[1] * self.size[1]]),
            s[2] * self.size[1],
        )
    }
    /// The place of a point of the page in the measure of `spots`.
    pub fn spot_at(&self, p: P) -> P {
        let l = self.to_local(p);
        let x = l[0] / self.size[0].max(0.1);
        [
            if self.mirrored() { -x } else { x }.clamp(-0.7, 0.7),
            (l[1] / self.size[1].max(0.1)).clamp(-0.7, 0.7),
        ]
    }
    /// Whether the point lies in a part that sticks out of the frame.
    pub fn sticks_out(&self, p: P) -> bool {
        match self.pop {
            Pop::None => false,
            Pop::Part => self
                .spots
                .iter()
                .map(|s| self.spot(s))
                .any(|(c, r)| (p[0] - c[0]).hypot(p[1] - c[1]) <= r),
            _ => true,
        }
    }
    pub fn hit(&self, p: P) -> bool {
        let l = self.to_local(p);
        if let Some(t) = &self.track {
            let (way, r) = (t.way(self.size), self.track_reach());
            let n = (way.total() / (r * 0.4).max(0.3)).ceil().clamp(2.0, 400.0) as usize;
            return (0..=n)
                .map(|i| way.point(way.total() * i as f32 / n as f32))
                .any(|q| (q[0] - l[0]).hypot(q[1] - l[1]) < r);
        }
        let (x, y) = (l[0] / self.size[0] * 2.0, l[1] / self.size[1] * 2.0);
        if matches!(&self.kind, Kind::Stroke(s) if !s.area.is_empty()) {
            return x.abs() <= 1.02 && y.abs() <= 1.02 && crate::draw::within(&self.poured(), p);
        }
        // The corners of a round balloon are empty and do not hide what is below.
        let round = matches!(&self.kind, Kind::Bubble(b) if matches!(b.shape, BubbleShape::Oval | BubbleShape::Whisper | BubbleShape::Cloud));
        x.abs() <= 1.0 && y.abs() <= 1.0 && (!round || x.hypot(y) <= 1.08)
    }
    /// How far from its line the text or the pictures reach.
    fn track_reach(&self) -> f32 {
        let Some(t) = &self.track else { return 0.0 };
        let one = match &self.kind {
            Kind::Text(x) => x.letter(self.size) * 1.5,
            _ => {
                t.item
                    * (0.5 + 0.5 * t.home[1] / t.home[0].max(0.1)).min(6.0)
                    * if t.steps { 1.5 } else { 1.0 }
                    * 0.8
            }
        };
        one * (1.0 + t.grow.abs() * 0.7) + t.away.abs()
    }
    /// Drawing range with tails and outline.
    pub fn bounds(&self) -> Rect {
        let mut pts = self.corners().to_vec();
        if let Kind::Bubble(b) = &self.kind {
            pts.extend(
                b.tails
                    .iter()
                    .flat_map(|t| t.mids.iter().chain([&t.tip]))
                    .map(|p| self.to_page(*p)),
            );
        }
        if matches!(&self.kind, Kind::Character(c) if c.pet.as_ref().is_some_and(|p| p.ears == crate::pets::Ears::Long))
        {
            // Long ears stand higher than any hair.
            pts.extend([-0.5, 0.5].map(|x| self.to_page([x * self.size[0], -0.62 * self.size[1]])));
        }
        let pad = match &self.kind {
            Kind::Bubble(b) if b.aura != Aura::None => 3.0 + b.aura_size * 1.5,
            Kind::Text(t) => {
                let x = &t.deco;
                let depth = if x.depth == Depth::None {
                    0.0
                } else {
                    x.depth_size * 1.5
                };
                let bend = if x.warp == Warp::None {
                    0.0
                } else {
                    x.warp_k.abs() * self.size[1].max(self.size[0] * 0.3) * 0.7
                };
                3.0 + t.outline_w
                    + t.outline2_w
                    + depth
                    + bend
                    + (x.wild + x.rough) * t.letter(self.size) * 0.3
                    + if t.burst { self.size[0] * 0.3 } else { 0.0 }
            }
            Kind::Stroke(s) if s.row.is_some() => 1.0,
            Kind::Stroke(s) => 1.0 + s.width * 0.8 * s.wide.iter().fold(1.0, |a: f32, b| a.max(*b)),
            _ => 3.0,
        };
        let pad = pad + self.track_reach() * 1.6;
        if let Some(t) = &self.track {
            // A smooth line bulges a little beyond its points.
            let way = t.way(self.size);
            pts.extend((0..=60).map(|i| self.to_page(way.point(way.total() * i as f32 / 60.0))));
        }
        crate::geom::bbox(&pts).grow(pad)
    }
    /// Whether the image fills the whole panel and crops itself.
    pub fn fills_panel(&self) -> bool {
        matches!(&self.kind, Kind::Image(i) if i.fill || i.tile.is_some())
            || matches!(self.kind, Kind::Tone(_))
    }
    /// Scales the object along with line widths and text.
    pub fn scale(&mut self, k: f32) {
        self.size = self.size.map(|v| v * k);
        if let Some(t) = &mut self.track {
            t.home = t.home.map(|v| (v * k).clamp(0.1, 1e4));
            for v in [&mut t.item, &mut t.gap, &mut t.away] {
                *v *= k;
            }
        }
        match &mut self.kind {
            Kind::Bubble(b) => {
                b.stroke_w *= k.sqrt();
                b.air *= k;
                b.aura_size *= k;
                b.text.size_pt *= k;
                for t in &mut b.tails {
                    t.tip = t.tip.map(|v| v * k);
                    t.mids.iter_mut().for_each(|p| *p = p.map(|v| v * k));
                    t.width *= k;
                }
            }
            Kind::Text(t) => {
                t.text.size_pt *= k;
                t.outline_w *= k;
                t.outline2_w *= k;
                t.deco.depth_size *= k;
                if let Some(f) = &mut t.fit {
                    (f.most_pt, f.height) = (f.most_pt * k, f.height * k);
                }
            }
            Kind::Stroke(s) => {
                s.width *= k;
                if let Some(r) = &mut s.row {
                    r.focus = r.focus.map(|v| v * k);
                    r.gaps.iter_mut().flatten().for_each(|v| *v *= k);
                }
            }
            Kind::Solid(s) => s.line *= k.sqrt(),
            _ => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Image(ImageObj),
    Character(crate::assets::CharSpec),
    Bubble(BubbleObj),
    Text(TextObj),
    Stroke(StrokeObj),
    Tone(ToneObj),
    /// A three-dimensional figure.
    Solid(crate::solid::Solid),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageObj {
    pub asset: String,
    /// Fills the panel; `focus` (0..1) tells what should stay in the panel's centre.
    pub fill: bool,
    pub focus: P,
    pub zoom: f32,
    /// Tile width in mm when the image should repeat.
    pub tile: Option<f32>,
    /// Colour swaps in an SVG: the old and the new colour.
    #[serde(default)]
    pub recolor: BTreeMap<String, String>,
    #[serde(default)]
    pub photo: Photo,
    /// The photo before the change, when `asset` points at the changed one.
    #[serde(default)]
    pub origin: Option<String>,
    /// Rotation of an image that fills the panel, in degrees.
    #[serde(default, skip_serializing_if = "zero")]
    pub turn: f32,
    /// Shift of the tile grid from the panel's corner, in mm.
    #[serde(default, skip_serializing_if = "still")]
    pub shift: P,
}

fn still(v: &P) -> bool {
    *v == [0.0; 2]
}

fn zero(v: &f32) -> bool {
    *v == 0.0
}

/// Turning a photo into comic style.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub look: PhotoLook,
    /// Removes the background that touches the edge of the photo.
    pub cut: bool,
    /// How different colours still count as background, from 0 to 1.
    pub reach: f32,
}

impl Default for Photo {
    fn default() -> Self {
        Photo {
            look: PhotoLook::Plain,
            cut: false,
            reach: 0.15,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhotoLook {
    Plain,
    Comic,
    Dots,
    Gray,
    Ink,
}

impl PhotoLook {
    pub const ALL: [(PhotoLook, &'static str); 5] = [
        (PhotoLook::Plain, "Steady"),
        (PhotoLook::Comic, "Comic"),
        (PhotoLook::Dots, "Dots"),
        (PhotoLook::Gray, "Greys"),
        (PhotoLook::Ink, "Ink"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub text: String,
    pub font: String,
    pub size_pt: f32,
    pub color: Rgb,
    pub caps: bool,
    pub align: Align,
    pub line_h: f32,
    /// Letters one below another, as on a shop sign.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vertical: bool,
    /// Extra spacing between letters, as a part of the type size.
    #[serde(default, skip_serializing_if = "zero")]
    pub spacing: f32,
    /// Lines bent into an arc, from -1 (a bowl) to 1 (a rainbow).
    #[serde(default, skip_serializing_if = "zero")]
    pub arc: f32,
}

/// Start and end of an emphasized word in a text ready for layout.
pub const STRONG: [char; 2] = ['\u{E000}', '\u{E001}'];

/// Pairs of asterisks that emphasize the text between them. Single asterisks stay letters.
fn pairs(c: &[char]) -> Vec<(usize, usize)> {
    let word = |i: Option<usize>| {
        i.and_then(|i| c.get(i))
            .is_some_and(|c| c.is_alphanumeric())
    };
    let solid = |i: Option<usize>| {
        i.and_then(|i| c.get(i))
            .is_some_and(|c| !c.is_whitespace() && *c != '*')
    };
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if c[i] == '*'
            && solid(Some(i + 1))
            && !word(i.checked_sub(1))
            && let Some(n) = c[i + 1..]
                .iter()
                .take_while(|c| **c != '\n')
                .position(|c| *c == '*')
            && solid(Some(i + n))
            && !word(Some(i + n + 2))
        {
            out.push((i, i + 1 + n));
            i += n + 2;
        } else {
            i += 1;
        }
    }
    out
}

/// Turns `*word*` into emphasis marks.
fn marked(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut last = 0;
    for (a, b) in pairs(&c) {
        out.extend(&c[last..a]);
        out.push(STRONG[0]);
        for &x in &c[a + 1..b] {
            // Every word has its own pair, because a line may break at a space.
            if x.is_whitespace() {
                out.extend([STRONG[1], x, STRONG[0]])
            } else {
                out.push(x)
            }
        }
        out.push(STRONG[1]);
        last = b + 1;
    }
    out.extend(&c[last..]);
    out
}

/// Emphasizes the selection (character numbers) or the word at the cursor, and restores one already emphasized.
/// Also gives the new selection, so the second use undoes the first.
pub fn emphasize(text: &str, from: usize, to: usize) -> (String, usize, usize) {
    let c: Vec<char> = text.chars().collect();
    let (mut a, mut b) = (from.min(to).min(c.len()), from.max(to).min(c.len()));
    if a == b {
        let stop = |x: char| x.is_whitespace() || x == '{' || x == '}';
        while a > 0 && !stop(c[a - 1]) {
            a -= 1
        }
        while b < c.len() && !stop(c[b]) {
            b += 1
        }
    } else {
        // Only whole words can be emphasized.
        while a > 0 && c[a - 1].is_alphanumeric() && c[a].is_alphanumeric() {
            a -= 1
        }
        while b < c.len() && c[b].is_alphanumeric() && c[b - 1].is_alphanumeric() {
            b += 1
        }
    }
    let marks = pairs(&c);
    let mut v: Vec<(char, bool, bool)> = c
        .iter()
        .enumerate()
        .filter(|(i, _)| !marks.iter().any(|m| m.0 == *i || m.1 == *i))
        .map(|(i, x)| {
            (
                *x,
                marks.iter().any(|m| m.0 < i && i < m.1),
                (a..b).contains(&i) && !x.is_whitespace(),
            )
        })
        .collect();
    let on = v.iter().any(|x| x.2 && !x.1);
    if !v.iter().any(|x| x.2) {
        return (text.into(), a, b);
    }
    let picked = |i: usize| v[..i].iter().any(|x| x.2) && v[i..].iter().any(|x| x.2);
    let inner: Vec<bool> = (0..v.len())
        .map(|i| v[i].2 || (v[i].0 != '\n' && v[i].0.is_whitespace() && picked(i)))
        .collect();
    for (x, i) in v.iter_mut().zip(&inner) {
        x.1 = if *i { on } else { x.1 };
    }
    // A space at the edge of the emphasis stays outside the asterisks.
    let strong = |i: usize| {
        v[i].1
            && v[i].0 != '\n'
            && (!v[i].0.is_whitespace() || {
                let near = |mut it: Box<dyn Iterator<Item = usize>>| {
                    it.find(|&j| !v[j].0.is_whitespace() || v[j].0 == '\n')
                        .is_some_and(|j| v[j].1 && v[j].0 != '\n')
                };
                near(Box::new((0..i).rev())) && near(Box::new(i + 1..v.len()))
            })
    };
    let mut out = vec![];
    let (mut lo, mut hi, mut open) = (None, 0, false);
    for (i, &(x, _, pick)) in v.iter().enumerate() {
        let now = strong(i);
        if open && !now {
            out.push('*');
            if v[i - 1].2 {
                hi = out.len()
            }
        }
        let at = out.len();
        if now && !open {
            out.push('*');
        }
        open = now;
        out.push(x);
        if pick {
            lo.get_or_insert(at);
            hi = out.len();
        }
    }
    if open {
        out.push('*');
        if v.last().is_some_and(|x| x.2) {
            hi = out.len()
        }
    }
    (out.into_iter().collect(), lo.unwrap_or(0), hi)
}

impl TextStyle {
    pub fn new(text: &str, font: &str, size_pt: f32) -> Self {
        TextStyle {
            text: text.into(),
            font: font.into(),
            size_pt,
            color: BLACK,
            caps: true,
            align: Align::Center,
            line_h: 1.12,
            vertical: false,
            spacing: 0.0,
            arc: 0.0,
        }
    }
    /// The text with marks of other typefaces, in capitals when asked for.
    pub fn shown(&self) -> String {
        let t = crate::words::parse(&self.text).0;
        if self.caps { t.to_uppercase() } else { t }
    }
    /// All typefaces used in the text.
    pub fn fonts(&self) -> Vec<String> {
        let mut v = vec![self.font.clone()];
        v.extend(
            crate::words::parse(&self.text)
                .1
                .into_iter()
                .map(|f| f.font),
        );
        v
    }
    /// Only the letters to draw, without marks.
    pub fn letters(&self) -> String {
        marked(&self.shown()).replace(|c| STRONG.contains(&c) || crate::words::is_mark(c), "")
    }
    /// Text to lay out in lines; in vertical text every letter has its own, with an empty one between words.
    pub fn flow(&self) -> String {
        let s = marked(&self.shown());
        if !self.vertical {
            return s;
        }
        let s = s.replace(|c| STRONG.contains(&c) || crate::words::is_mark(c), "");
        let words: Vec<String> = s
            .split_whitespace()
            .map(|w| w.chars().map(String::from).collect::<Vec<_>>().join("\n"))
            .collect();
        words.join("\n\n")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BubbleShape {
    Oval,
    Rect,
    Cloud,
    Shout,
    Whisper,
    Radio,
    Shaky,
    Caption,
    /// A flash: a wreath of strokes around a white centre.
    Flash,
    /// An outline drawn by hand.
    Custom,
    Heart,
    Star,
    Slime,
    Ice,
    Fire,
    Robot,
    Ghost,
    /// Notes around the balloon.
    Song,
    /// Letters Z floating over a sleeper.
    Sleep,
    Tears,
    Pixel,
}

/// Line of the balloon's outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Line {
    #[default]
    Solid,
    Dashed,
    Dotted,
    /// Two thin lines.
    Double,
    /// The thickness varies as under pen pressure.
    Pen,
}

impl Line {
    pub const ALL: [(Line, &'static str); 5] = [
        (Line::Solid, "Plain"),
        (Line::Dashed, "Dashed"),
        (Line::Dotted, "Dots"),
        (Line::Double, "Double"),
        (Line::Pen, "Pen"),
    ];
}

/// Settings of a flash balloon.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flash {
    /// Spacing between strokes in mm.
    pub gap: f32,
    /// Length of the strokes, from 0 to 1.
    pub length: f32,
    /// Unevenness of the ends, from 0 to 1.
    pub rough: f32,
}

impl Default for Flash {
    fn default() -> Self {
        Flash {
            gap: 0.6,
            length: 0.85,
            rough: 0.6,
        }
    }
}

impl BubbleShape {
    pub const ALL: [(BubbleShape, &'static str); 20] = [
        (BubbleShape::Oval, "Speech"),
        (BubbleShape::Rect, "Box"),
        (BubbleShape::Cloud, "Thought"),
        (BubbleShape::Shout, "Shout"),
        (BubbleShape::Whisper, "Whisper"),
        (BubbleShape::Radio, "Broadcast"),
        (BubbleShape::Shaky, "Shaky voice"),
        (BubbleShape::Caption, "Caption"),
        (BubbleShape::Flash, "Shine"),
        (BubbleShape::Heart, "Heart"),
        (BubbleShape::Star, "Star"),
        (BubbleShape::Slime, "Slime"),
        (BubbleShape::Ice, "Icicles"),
        (BubbleShape::Fire, "Fire"),
        (BubbleShape::Robot, "Robot"),
        (BubbleShape::Ghost, "Ghost"),
        (BubbleShape::Song, "Song"),
        (BubbleShape::Sleep, "Sleep"),
        (BubbleShape::Tears, "Crying"),
        (BubbleShape::Pixel, "Video game"),
    ];

    pub fn has_tail(self) -> bool {
        !matches!(self, BubbleShape::Caption | BubbleShape::Flash)
    }
}

/// How a tail looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TailKind {
    /// Circles for a thought cloud, a wedge for the rest.
    #[default]
    Auto,
    Wedge,
    /// A lightning: a radio, a robot, a phone.
    Bolt,
    Puffs,
    /// One thin line.
    Line,
    /// A little star at the end: a voice from behind a door or out of a device.
    Star,
    /// Cut off at the panel's border: the speaker stands outside.
    Cut,
    /// A notch into the balloon, as in manga.
    Inward,
}

impl TailKind {
    pub const ALL: [(TailKind, &'static str); 7] = [
        (TailKind::Wedge, "Plain"),
        (TailKind::Bolt, "Lightning"),
        (TailKind::Puffs, "Circles"),
        (TailKind::Line, "Line"),
        (TailKind::Star, "Little star"),
        (TailKind::Cut, "Outside the panel"),
        (TailKind::Inward, "Inward (manga)"),
    ];

    /// The look of a tail that nobody chose.
    pub fn of(self, shape: BubbleShape) -> TailKind {
        match self {
            TailKind::Auto if shape == BubbleShape::Cloud => TailKind::Puffs,
            TailKind::Auto => TailKind::Wedge,
            k => k,
        }
    }
}

/// What lies behind a balloon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aura {
    #[default]
    None,
    /// A flat shadow down to the right.
    Shadow,
    Glow,
}

impl Aura {
    pub const ALL: [(Aura, &'static str); 3] = [
        (Aura::None, "None"),
        (Aura::Shadow, "Shadow"),
        (Aura::Glow, "Glow"),
    ];
}

/// The side of a balloon pressed flat against the panel's border.
pub const PRESSED: f32 = 0.74;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tail {
    /// Tip of the tail relative to the balloon's centre, in its own frame.
    pub tip: P,
    pub width: f32,
    /// Bend from -1 to 1.
    pub bend: f32,
    /// Middle points from the balloon to the tip.
    #[serde(default)]
    pub mids: Vec<P>,
    /// true: the tail breaks at the points; false: it turns smoothly.
    #[serde(default)]
    pub sharp: bool,
    /// The character the tail is attached to; 0 means placed by hand.
    #[serde(default)]
    pub to: u64,
    #[serde(default)]
    pub kind: TailKind,
    /// Where it leaves the balloon: 0 is straight towards the tip, -1 and 1 are the far sides.
    #[serde(default)]
    pub root: f32,
    /// The part of the way to the tip that is left out.
    #[serde(default)]
    pub short: f32,
    /// Direction of the border at which a cut tail ends.
    #[serde(default, skip_serializing_if = "flat")]
    pub edge: P,
}

fn flat(p: &P) -> bool {
    *p == [0.0; 2]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BubbleObj {
    pub shape: BubbleShape,
    pub text: TextStyle,
    pub tails: Vec<Tail>,
    pub fill: Rgb,
    pub stroke: Rgb,
    pub stroke_w: f32,
    /// true: the balloon grows to the text; false: the text shrinks to the balloon.
    pub auto_size: bool,
    pub seed: u32,
    /// Balloons with the same number in one layer melt into a whole; 0 is none.
    #[serde(default)]
    pub link: u64,
    /// Opacity of the fill; 0 leaves only the outline.
    #[serde(default = "full")]
    pub fill_opacity: f32,
    #[serde(default)]
    pub line: Line,
    #[serde(default)]
    pub flash: Flash,
    /// An outline drawn by hand, in fractions of the balloon's size.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom: Vec<P>,
    /// More room around the text in mm.
    #[serde(default)]
    pub air: f32,
    /// The middle of the text, in fractions of the balloon's size.
    #[serde(default)]
    pub text_at: P,
    /// Number of spikes or bumps and their depth, 1 as designed.
    #[serde(default = "even")]
    pub spikes: [f32; 2],
    /// The direction (in the balloon's frame) in which it is pressed against the border.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<P>,
    /// The colour at the bottom when the fill changes from top to bottom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<Rgb>,
    #[serde(default)]
    pub aura: Aura,
    #[serde(default = "dark")]
    pub aura_color: Rgb,
    #[serde(default = "full")]
    pub aura_size: f32,
    /// Width of the connector between joined balloons, 1 as designed, and its bend from -1 to 1.
    #[serde(default = "full")]
    pub neck: f32,
    #[serde(default)]
    pub neck_bend: f32,
}

fn full() -> f32 {
    1.0
}

fn even() -> [f32; 2] {
    [1.0, 1.0]
}

fn dark() -> Rgb {
    BLACK
}

impl BubbleObj {
    pub fn new(shape: BubbleShape, text: &str) -> Self {
        let mut style = TextStyle::new(text, "Comic Neue Bold", 9.0);
        if shape == BubbleShape::Shout {
            style.font = "Bangers".into();
            style.size_pt = 13.0;
        }
        // Cheerful shapes come with their own colours; they can be changed on the right.
        let (fill, stroke) = match shape {
            BubbleShape::Caption => ([255, 243, 196], BLACK),
            BubbleShape::Heart => ([255, 214, 228], [200, 30, 90]),
            BubbleShape::Star => ([255, 236, 130], [190, 110, 0]),
            BubbleShape::Slime => ([190, 240, 130], [40, 110, 20]),
            BubbleShape::Ice => ([218, 243, 255], [30, 110, 180]),
            BubbleShape::Fire => ([255, 214, 120], [205, 50, 10]),
            BubbleShape::Robot => ([214, 226, 234], [40, 60, 84]),
            BubbleShape::Ghost => ([240, 232, 255], [110, 80, 170]),
            BubbleShape::Song => ([255, 240, 250], [190, 40, 140]),
            BubbleShape::Sleep => ([230, 234, 255], [70, 80, 170]),
            BubbleShape::Tears => ([226, 243, 255], [40, 130, 210]),
            BubbleShape::Pixel => (WHITE, [30, 30, 50]),
            _ => (WHITE, BLACK),
        };
        BubbleObj {
            shape,
            text: style,
            tails: vec![],
            fill,
            stroke,
            stroke_w: if shape == BubbleShape::Shout {
                0.8
            } else {
                0.5
            },
            auto_size: true,
            seed: 7,
            link: 0,
            fill_opacity: 1.0,
            line: Line::Solid,
            flash: Flash::default(),
            custom: vec![],
            air: 0.0,
            text_at: [0.0; 2],
            spikes: even(),
            press: None,
            fade: None,
            aura: Aura::None,
            aura_color: BLACK,
            aura_size: 1.0,
            neck: 1.0,
            neck_bend: 0.0,
        }
    }
}

/// Ready colour sets for balloons: name, shape, fill, outline, type, line.
pub const BUBBLE_LOOKS: [(&str, BubbleShape, Rgb, Rgb, Rgb, Line); 18] = [
    (
        "Night",
        BubbleShape::Oval,
        [34, 38, 66],
        [240, 220, 120],
        WHITE,
        Line::Solid,
    ),
    (
        "Candy",
        BubbleShape::Oval,
        [255, 226, 240],
        [226, 60, 140],
        [130, 20, 80],
        Line::Double,
    ),
    (
        "Sky",
        BubbleShape::Oval,
        [222, 242, 255],
        [30, 120, 200],
        [10, 60, 110],
        Line::Solid,
    ),
    (
        "Polka dots",
        BubbleShape::Oval,
        WHITE,
        [230, 90, 30],
        BLACK,
        Line::Dotted,
    ),
    (
        "Anger",
        BubbleShape::Shout,
        [226, 40, 34],
        BLACK,
        WHITE,
        Line::Solid,
    ),
    (
        "Hooray",
        BubbleShape::Shout,
        [255, 226, 60],
        [214, 60, 20],
        [150, 20, 10],
        Line::Solid,
    ),
    (
        "Daydream",
        BubbleShape::Cloud,
        [232, 224, 255],
        [110, 80, 190],
        [70, 40, 140],
        Line::Solid,
    ),
    (
        "Computer",
        BubbleShape::Robot,
        [20, 34, 30],
        [60, 220, 120],
        [120, 255, 160],
        Line::Solid,
    ),
    (
        "Little note",
        BubbleShape::Rect,
        [255, 250, 226],
        [150, 110, 60],
        [90, 60, 30],
        Line::Dashed,
    ),
    (
        "Text message",
        BubbleShape::Rect,
        [52, 132, 246],
        [24, 84, 190],
        WHITE,
        Line::Solid,
    ),
    (
        "Monster",
        BubbleShape::Slime,
        [150, 90, 200],
        [60, 20, 100],
        WHITE,
        Line::Solid,
    ),
    (
        "Lava",
        BubbleShape::Fire,
        [214, 44, 20],
        [90, 10, 0],
        [255, 232, 120],
        Line::Solid,
    ),
    (
        "Magic",
        BubbleShape::Star,
        [104, 70, 190],
        [255, 214, 90],
        WHITE,
        Line::Solid,
    ),
    ("Pen", BubbleShape::Oval, WHITE, BLACK, BLACK, Line::Pen),
    (
        "Narrator",
        BubbleShape::Caption,
        WHITE,
        BLACK,
        BLACK,
        Line::Solid,
    ),
    (
        "Bare words",
        BubbleShape::Caption,
        WHITE,
        BLACK,
        BLACK,
        Line::Solid,
    ),
    (
        "Sunset",
        BubbleShape::Oval,
        [255, 246, 214],
        [214, 90, 90],
        [110, 30, 60],
        Line::Solid,
    ),
    (
        "Telephone",
        BubbleShape::Radio,
        [232, 246, 255],
        [20, 60, 110],
        [10, 40, 80],
        Line::Solid,
    ),
];

impl BubbleObj {
    /// Takes over the look of another balloon. Words, the place of the tail and the bonds stay.
    pub fn wear(&mut self, like: &BubbleObj) {
        let mut b = like.clone();
        (b.text.text, b.text.vertical) = (std::mem::take(&mut self.text.text), self.text.vertical);
        (b.link, b.press, b.text_at, b.auto_size) =
            (self.link, self.press, self.text_at, self.auto_size);
        b.tails = std::mem::take(&mut self.tails);
        if let Some(t) = like.tails.first() {
            b.tails
                .iter_mut()
                .for_each(|x| (x.kind, x.width, x.sharp) = (t.kind, t.width, t.sharp));
        }
        *self = b;
    }

    pub fn look(i: usize, text: &str) -> Self {
        let (name, shape, fill, stroke, ink, line) = BUBBLE_LOOKS[i];
        let mut b = BubbleObj {
            fill,
            stroke,
            line,
            ..BubbleObj::new(shape, text)
        };
        b.text.color = ink;
        b.stroke_w = b.stroke_w.max(0.55);
        match name {
            "Narrator" => (b.aura, b.aura_color, b.aura_size) = (Aura::Shadow, [230, 90, 50], 1.4),
            "Bare words" => (b.fill_opacity, b.stroke_w) = (0.0, 0.0),
            "Sunset" => {
                (b.fade, b.aura, b.aura_color, b.aura_size) =
                    (Some([255, 176, 150]), Aura::Glow, [255, 150, 90], 2.0)
            }
            _ => {}
        }
        b
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextObj {
    pub text: TextStyle,
    pub outline: Rgb,
    pub outline_w: f32,
    pub outline2: Rgb,
    pub outline2_w: f32,
    /// Arc from -1 to 1.
    pub arc: f32,
    /// Letters growing from left to right, from -1 to 1.
    pub grow: f32,
    /// Slant in degrees.
    pub slant: f32,
    pub burst: bool,
    pub burst_color: Rgb,
    /// true: the lettering stretches to the object's size (sound effects);
    /// false: ordinary text wrapped to the width.
    pub stretch: bool,
    /// Letters as big as the room allows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<Fit>,
    #[serde(default, skip_serializing_if = "Deco::none")]
    pub deco: Deco,
}

/// Ornaments of letters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deco {
    pub depth: Depth,
    pub depth_color: Rgb,
    /// In mm.
    pub depth_size: f32,
    /// Direction in degrees: 0 is right, 90 is down.
    pub depth_dir: f32,
    pub fill: Fill,
    /// The second colour of a gradient or pattern.
    pub fill2: Rgb,
    /// Outlines only, so that the picture shows through.
    pub hollow: bool,
    pub warp: Warp,
    /// From -1 to 1.
    pub warp_k: f32,
    /// How unevenly the letters stand, from 0 to 1.
    pub wild: f32,
    /// Frayed edges, from 0 to 1.
    pub rough: f32,
    pub seed: u32,
}

impl Default for Deco {
    fn default() -> Self {
        Deco {
            depth: Depth::None,
            depth_color: BLACK,
            depth_size: 1.0,
            depth_dir: 45.0,
            fill: Fill::Solid,
            fill2: WHITE,
            hollow: false,
            warp: Warp::None,
            warp_k: 0.5,
            wild: 0.0,
            rough: 0.0,
            seed: 1,
        }
    }
}

impl Deco {
    fn none(&self) -> bool {
        *self == Deco::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Depth {
    None,
    Shadow,
    Block,
    Glow,
}

impl Depth {
    pub const ALL: [(Depth, &'static str); 4] = [
        (Depth::None, "None"),
        (Depth::Shadow, "Shadow"),
        (Depth::Block, "3D block"),
        (Depth::Glow, "Glow"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fill {
    Solid,
    Fade,
    Dots,
    Stripes,
}

impl Fill {
    pub const ALL: [(Fill, &'static str); 4] = [
        (Fill::Solid, "One colour"),
        (Fill::Fade, "Gradient"),
        (Fill::Dots, "Print dots"),
        (Fill::Stripes, "Stripes"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Warp {
    None,
    Wave,
    /// Many small waves, as in a song.
    Ripple,
    Bulge,
    Rise,
    Arch,
    Distance,
}

impl Warp {
    pub const ALL: [(Warp, &'static str); 7] = [
        (Warp::None, "None"),
        (Warp::Wave, "Wave"),
        (Warp::Ripple, "Small waves"),
        (Warp::Bulge, "Bulge"),
        (Warp::Rise, "Uphill"),
        (Warp::Arch, "Arch"),
        (Warp::Distance, "Into the distance"),
    ];
}

/// A look of letters: an example of them together with its size, to which all widths belong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Letters {
    pub obj: TextObj,
    pub size: P,
}

/// The room of a caption that chooses the size of its letters by itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    pub most_pt: f32,
    pub height: f32,
    /// What stays in place when the number of lines changes.
    pub hold: Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hold {
    Top,
    Middle,
    Bottom,
}

impl TextObj {
    /// Roughly how high one letter is, in mm.
    pub fn letter(&self, size: P) -> f32 {
        let lines = self.text.text.lines().count().max(1) as f32;
        (if self.stretch {
            size[1] / lines
        } else {
            self.text.size_pt * crate::text::PT * 0.7
        })
        .max(0.1)
    }

    /// Takes over the look of other letters. The words, their size and place stay.
    pub fn wear(&mut self, like: &Letters, size: P) {
        let k = self.letter(size) / like.obj.letter(like.size);
        let mut t = like.obj.clone();
        t.text = TextStyle {
            text: std::mem::take(&mut self.text.text),
            size_pt: self.text.size_pt,
            align: self.text.align,
            vertical: self.text.vertical,
            arc: self.text.arc,
            line_h: self.text.line_h,
            ..t.text
        };
        (t.stretch, t.fit) = (self.stretch, self.fit);
        t.burst &= t.stretch;
        for w in [&mut t.outline_w, &mut t.outline2_w, &mut t.deco.depth_size] {
            *w *= k;
        }
        *self = t;
    }

    pub fn plain(text: &str) -> Self {
        TextObj {
            text: TextStyle {
                caps: false,
                ..TextStyle::new(text, "Comic Neue Bold", 14.0)
            },
            outline: WHITE,
            outline_w: 0.0,
            outline2: BLACK,
            outline2_w: 0.0,
            arc: 0.0,
            grow: 0.0,
            slant: 0.0,
            burst: false,
            burst_color: [255, 214, 0],
            stretch: false,
            fit: None,
            deco: Deco::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StrokeObj {
    /// Points in fractions of the object's size, from -0.5 to 0.5.
    pub pts: Vec<P>,
    pub width: f32,
    pub color: Rgb,
    /// Thin ends as with a brush.
    pub taper: bool,
    #[serde(skip_serializing_if = "Nib::is_pen")]
    pub nib: Nib,
    /// Straight between the points, for shapes with corners.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sharp: bool,
    /// Ends cut by the rubber do not get thin.
    #[serde(skip_serializing_if = "uncut")]
    pub cut: [bool; 2],
    /// Outlines and holes of a poured colour, in fractions of the size. Then there is no line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub area: Vec<Vec<P>>,
    /// Thickness in each point as a part of `width`; empty when it is even.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wide: Vec<f32>,
    /// `pts` are the few points of a corrected line.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub knots: bool,
    /// Things that stand along the line instead of ink: a wall, a forest, a crowd.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<Box<crate::things::Row>>,
}

impl StrokeObj {
    /// The thickness in `n` places spread evenly over the points; empty when it is the same everywhere.
    pub fn widths(&self, n: usize) -> Vec<f32> {
        let m = self.wide.len();
        if m == 0 || n == 0 {
            return vec![];
        }
        (0..n)
            .map(|i| i as f32 / (n - 1).max(1) as f32 * (m - 1) as f32)
            .map(|x| (x as usize, x.fract()))
            .map(|(i, t)| self.wide[i] + (self.wide[(i + 1).min(m - 1)] - self.wide[i]) * t)
            .map(|k| {
                if k.is_finite() {
                    k.clamp(0.0, 20.0)
                } else {
                    1.0
                }
            })
            .collect()
    }
}

impl Default for StrokeObj {
    fn default() -> Self {
        StrokeObj {
            pts: vec![],
            width: 1.6,
            color: BLACK,
            taper: false,
            nib: Nib::Pen,
            sharp: false,
            cut: [false; 2],
            area: vec![],
            wide: vec![],
            knots: false,
            row: None,
        }
    }
}

fn uncut(v: &[bool; 2]) -> bool {
    *v == [false; 2]
}

/// What a line was drawn with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nib {
    #[default]
    Pen,
    Pencil,
    Marker,
    Chalk,
    /// A flat nib: thick and thin depending on the direction.
    Flat,
    Hatch,
    Dots,
    Dashes,
}

impl Nib {
    pub const ALL: [(Nib, &'static str); 8] = [
        (Nib::Pen, "Pen"),
        (Nib::Pencil, "Pencil"),
        (Nib::Marker, "Marker"),
        (Nib::Chalk, "Chalk"),
        (Nib::Flat, "Calligraphy"),
        (Nib::Hatch, "Hatching"),
        (Nib::Dots, "Dotted line"),
        (Nib::Dashes, "Dashed line"),
    ];

    fn is_pen(&self) -> bool {
        *self == Nib::Pen
    }
}

/// Ready brushes: name, nib, thickness in mm, thin ends.
pub const BRUSHES: [(&str, Nib, f32, bool); 10] = [
    ("Fineliner", Nib::Pen, 0.5, false),
    ("Ink", Nib::Pen, 1.6, true),
    ("Brush", Nib::Pen, 4.0, true),
    ("Calligraphy", Nib::Flat, 2.6, false),
    ("Pencil", Nib::Pencil, 1.0, false),
    ("Chalk", Nib::Chalk, 4.0, false),
    ("Marker", Nib::Marker, 6.0, false),
    ("Hatching", Nib::Hatch, 7.0, false),
    ("Dotted line", Nib::Dots, 1.2, false),
    ("Dashed line", Nib::Dashes, 0.8, false),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToneKind {
    Dots,
    Lines,
    Cross,
    Grain,
    Speed,
    Focus,
}

impl ToneKind {
    pub const ALL: [(ToneKind, &'static str); 6] = [
        (ToneKind::Dots, "Dots"),
        (ToneKind::Lines, "Lines only"),
        (ToneKind::Cross, "Crosshatch"),
        (ToneKind::Grain, "Grain"),
        (ToneKind::Speed, "Speed lines"),
        (ToneKind::Focus, "Focus lines"),
    ];
}

/// Where the ray gets thinner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Taper {
    /// A sharp end near the centre.
    #[default]
    Inner,
    Both,
    Outer,
}

impl Taper {
    pub const ALL: [(Taper, &'static str); 3] = [
        (Taper::Inner, "Sharp near the middle"),
        (Taper::Both, "Sharp at both ends"),
        (Taper::Outer, "Sharp outside"),
    ];
}

/// What a ray is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stamp {
    #[default]
    Line,
    Circle,
    Star,
    Heart,
}

impl Stamp {
    pub const ALL: [(Stamp, &'static str); 4] = [
        (Stamp::Line, "Dashes"),
        (Stamp::Circle, "Circles"),
        (Stamp::Star, "Stars"),
        (Stamp::Heart, "Hearts"),
    ];
}

/// Extra settings of the rays around a centre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rays {
    /// Number of strokes in a group; 0 means no gaps.
    pub group: u32,
    /// Width of the gap between groups, in strokes.
    pub gap: u32,
    /// Number and height of the teeth of the empty centre.
    pub jags: u32,
    pub jag: f32,
    /// Unevenness of the starts and thickness.
    pub rough: f32,
    /// Twist of the rays from -1 to 1.
    pub bend: f32,
    /// Length: 1 reaches past the panel's frame.
    pub reach: f32,
    /// Sides of the empty centre; below 3 it is oval.
    pub sides: u32,
    pub taper: Taper,
    pub stamp: Stamp,
    /// Rays made of tone dots.
    pub dots: bool,
    /// Colour of the centre.
    pub ground: Option<Rgb>,
}

impl Default for Rays {
    fn default() -> Self {
        Rays {
            group: 0,
            gap: 3,
            jags: 0,
            jag: 0.3,
            rough: 0.35,
            bend: 0.0,
            reach: 1.0,
            sides: 0,
            taper: Taper::Inner,
            stamp: Stamp::Line,
            dots: false,
            ground: None,
        }
    }
}

/// Special effects ready to insert.
pub fn effects() -> Vec<(&'static str, ToneObj)> {
    let e = |pitch, from, to, color, rays| ToneObj {
        pitch,
        from,
        to,
        color,
        rays,
        ..ToneObj::new(ToneKind::Focus)
    };
    let d = Rays::default;
    vec![
        ("Focus", e(2.0, 0.3, 0.5, BLACK, d())),
        (
            "Scattered",
            e(
                1.6,
                0.25,
                0.4,
                BLACK,
                Rays {
                    group: 6,
                    gap: 5,
                    ..d()
                },
            ),
        ),
        ("Dark", e(2.2, 0.2, 0.95, BLACK, Rays { rough: 0.5, ..d() })),
        (
            "Dense with teeth",
            e(
                1.1,
                0.45,
                0.45,
                BLACK,
                Rays {
                    jags: 14,
                    jag: 0.35,
                    rough: 0.05,
                    ..d()
                },
            ),
        ),
        (
            "Glow",
            e(
                5.0,
                0.05,
                0.35,
                [255, 205, 60],
                Rays {
                    taper: Taper::Both,
                    reach: 0.75,
                    rough: 0.6,
                    ..d()
                },
            ),
        ),
        (
            "Explosion",
            e(
                3.0,
                0.2,
                0.9,
                [226, 60, 20],
                Rays {
                    jags: 12,
                    jag: 0.4,
                    rough: 0.1,
                    ground: Some([255, 226, 70]),
                    ..d()
                },
            ),
        ),
        (
            "Sun",
            e(
                30.0,
                -0.25,
                0.25,
                [255, 200, 50],
                Rays { rough: 0.0, ..d() },
            ),
        ),
        (
            "Whirl",
            e(
                6.0,
                -0.15,
                0.6,
                [90, 70, 200],
                Rays {
                    bend: 0.8,
                    rough: 0.15,
                    ..d()
                },
            ),
        ),
        (
            "Dotted flower",
            e(
                1.6,
                0.2,
                0.95,
                [226, 60, 140],
                Rays {
                    jags: 8,
                    jag: 0.45,
                    rough: 0.05,
                    dots: true,
                    ..d()
                },
            ),
        ),
        (
            "Stars",
            e(
                26.0,
                0.1,
                0.5,
                [255, 190, 30],
                Rays {
                    stamp: Stamp::Star,
                    rough: 0.3,
                    ..d()
                },
            ),
        ),
        (
            "Little hearts",
            e(
                26.0,
                0.1,
                0.5,
                [236, 70, 120],
                Rays {
                    stamp: Stamp::Heart,
                    rough: 0.3,
                    ..d()
                },
            ),
        ),
        (
            "Bubbles",
            e(
                22.0,
                0.05,
                0.5,
                [70, 170, 230],
                Rays {
                    stamp: Stamp::Circle,
                    rough: 0.4,
                    ..d()
                },
            ),
        ),
        (
            "Speed",
            ToneObj {
                from: 0.2,
                to: 0.6,
                ..ToneObj::new(ToneKind::Speed)
            },
        ),
        (
            "Rain",
            ToneObj {
                pitch: 3.0,
                angle: 105.0,
                from: 0.1,
                to: 0.12,
                color: [60, 120, 190],
                ..ToneObj::new(ToneKind::Speed)
            },
        ),
    ]
}

/// A tone that fills the whole panel, computed as vectors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToneObj {
    pub kind: ToneKind,
    pub pitch: f32,
    pub angle: f32,
    /// Opacity 0..1 at the start and end of the gradient.
    pub from: f32,
    pub to: f32,
    /// Direction of the gradient in degrees (90 = top to bottom).
    pub grad_angle: f32,
    pub color: Rgb,
    /// Centre of the focus lines in panel fractions.
    pub center: P,
    pub seed: u32,
    /// Outline of a part of the panel in fractions of its rectangle; empty = the whole panel.
    #[serde(default)]
    pub area: Vec<P>,
    #[serde(default)]
    pub rays: Rays,
}

/// Ready tones of dots and lines.
pub fn tones() -> Vec<(&'static str, ToneObj)> {
    let dots = |k: ToneKind, from: f32, to: f32| ToneObj {
        from,
        to,
        ..ToneObj::new(k)
    };
    vec![
        ("Light dots", dots(ToneKind::Dots, 0.12, 0.12)),
        ("Medium dots", dots(ToneKind::Dots, 0.3, 0.3)),
        ("Dark dots", dots(ToneKind::Dots, 0.55, 0.55)),
        ("Gradient down", dots(ToneKind::Dots, 0.0, 0.7)),
        ("Gradient up", dots(ToneKind::Dots, 0.7, 0.0)),
        ("Hatching", dots(ToneKind::Lines, 0.25, 0.25)),
        ("Line gradient", dots(ToneKind::Lines, 0.05, 0.6)),
        ("Crosshatch", dots(ToneKind::Cross, 0.25, 0.25)),
        (
            "Grain",
            ToneObj {
                pitch: 0.9,
                ..dots(ToneKind::Grain, 0.18, 0.18)
            },
        ),
    ]
}

impl ToneObj {
    /// The name of the ready effect it was made from, or of its kind.
    pub fn title(&self) -> &'static str {
        let bare = |t: &ToneObj| ToneObj {
            seed: 0,
            center: [0.5; 2],
            area: vec![],
            ..t.clone()
        };
        let me = bare(self);
        effects()
            .into_iter()
            .chain(tones())
            .find(|(_, t)| bare(t) == me)
            .map(|x| x.0)
            .or_else(|| ToneKind::ALL.iter().find(|k| k.0 == self.kind).map(|k| k.1))
            .unwrap_or("Screentone")
    }
    /// A printing grid: a tone that may give moiré with another one.
    pub fn is_screen(&self) -> bool {
        matches!(
            self.kind,
            ToneKind::Dots | ToneKind::Lines | ToneKind::Cross
        )
    }
    /// Density in lines per inch, as printers and Clip Studio give it.
    pub fn lpi(&self) -> f32 {
        25.4 / self.pitch.max(0.01)
    }
    /// Outline in page millimetres for a panel with the given rectangle.
    pub fn outline(&self, r: Rect) -> Vec<P> {
        self.area
            .iter()
            .map(|p| [r.x0 + p[0] * r.w(), r.y0 + p[1] * r.h()])
            .collect()
    }
    pub fn set_outline(&mut self, pts: &[P], r: Rect) {
        self.area = pts
            .iter()
            .map(|p| {
                [
                    (p[0] - r.x0) / r.w().max(0.01),
                    (p[1] - r.y0) / r.h().max(0.01),
                ]
            })
            .collect();
    }
    pub fn new(kind: ToneKind) -> Self {
        ToneObj {
            kind,
            pitch: if matches!(kind, ToneKind::Speed | ToneKind::Focus) {
                2.0
            } else {
                1.2
            },
            angle: if kind == ToneKind::Speed { 0.0 } else { 45.0 },
            from: 0.3,
            to: 0.3,
            grad_angle: 90.0,
            color: BLACK,
            center: [0.5, 0.5],
            seed: 3,
            area: vec![],
            rays: Rays::default(),
        }
    }
}

/// A file embedded in the project with its origin and licence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub ext: String,
    pub license: String,
    pub source: String,
    #[serde(default)]
    pub author: String,
    pub w: f32,
    pub h: f32,
    /// The most important point of the image, found automatically (0..1).
    pub focus: P,
    #[serde(skip)]
    pub data: Arc<Vec<u8>>,
}

/// The version of the project file. Version 2 has English names inside.
pub const VERSION: u32 = 2;

impl Project {
    /// Colours chosen most often in the comic, without black and white.
    pub fn colours(&self, most: usize) -> Vec<Rgb> {
        let mut all: Vec<(Rgb, usize)> = vec![];
        let mut add = |c: Rgb| {
            if c == BLACK || c == WHITE {
                return;
            }
            match all.iter_mut().find(|x| x.0 == c) {
                Some(x) => x.1 += 1,
                None => all.push((c, 1)),
            }
        };
        for p in &self.pages {
            add(p.bg);
            p.panels.iter().filter_map(|k| k.fill).for_each(&mut add);
            for o in p.all_objects() {
                match &o.kind {
                    Kind::Character(c) => [c.top, c.bottom, c.hair_color]
                        .into_iter()
                        .for_each(&mut add),
                    Kind::Bubble(b) => [b.fill, b.stroke, b.text.color]
                        .into_iter()
                        .for_each(&mut add),
                    Kind::Text(t) => {
                        [t.text.color, t.outline].into_iter().for_each(&mut add);
                        if t.deco.fill != Fill::Solid {
                            add(t.deco.fill2);
                        }
                        if t.deco.depth != Depth::None {
                            add(t.deco.depth_color);
                        }
                    }
                    Kind::Stroke(s) => add(s.color),
                    _ => {}
                }
            }
        }
        all.sort_by_key(|x| std::cmp::Reverse(x.1));
        all.into_iter().take(most).map(|x| x.0).collect()
    }
    /// Repairs a file damaged or edited by hand: impossible sizes and repeated numbers.
    /// The pages of the comic and then the patterns, which are pages too.
    pub fn every_page(&self) -> impl Iterator<Item = &Page> {
        self.pages
            .iter()
            .chain(self.patterns.iter().map(|p| &p.page))
    }
    pub fn every_page_mut(&mut self) -> impl Iterator<Item = &mut Page> {
        self.pages
            .iter_mut()
            .chain(self.patterns.iter_mut().map(|p| &mut p.page))
    }
    pub fn mend(&mut self) {
        // A page of the comic does not repeat like a tile.
        self.pages.iter_mut().for_each(|p| p.wrap = None);
        // A pattern has no panels; what lies in one comes out, so that it shows.
        for p in self.patterns.iter_mut().map(|p| &mut p.page) {
            for l in std::mem::take(&mut p.panels)
                .into_iter()
                .flat_map(|k| k.layers)
            {
                p.objects.extend(l.objects.into_iter().map(|o| Object {
                    loose: l.name.clone(),
                    ..o
                }));
            }
        }
        let good = |v: f32| v.is_finite() && v.abs() < 1e5;
        let within = |v: &mut f32, lo: f32, hi: f32, other: f32| {
            *v = if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                other
            }
        };
        let mut seen = std::collections::HashSet::new();
        reserve_ids(self.max_id());
        // Projects from before version 2 have Polish names of layers and objects.
        let old = self.version < 2;
        self.version = VERSION;
        let mut own = |id: &mut u64| {
            if *id == 0 || *id >= BIG_ID || !seen.insert(*id) {
                *id = new_id();
                seen.insert(*id);
            }
        };
        for p in self
            .pages
            .iter_mut()
            .chain(self.patterns.iter_mut().map(|p| &mut p.page))
        {
            own(&mut p.id);
            within(&mut p.w, 10.0, 5000.0, 210.0);
            within(&mut p.h, 10.0, 60000.0, 297.0);
            within(&mut p.bleed, 0.0, 50.0, 3.0);
            let most = p.w.min(p.h) / 2.0 - 1.0;
            within(&mut p.margin, 0.0, most, 0.0);
            within(&mut p.gutter_x, 0.0, 500.0, 4.0);
            within(&mut p.gutter_y, 0.0, 500.0, 4.0);
            p.fades.retain(|f| good(f.y) && good(f.len));
            p.panels.retain(|k| {
                k.poly.len() >= 3
                    && k.poly.iter().flatten().all(|v| good(*v))
                    && crate::geom::area(&k.poly).abs() > 0.01
            });
            for k in p.panels.iter_mut().filter(|k| !k.arcs.is_empty()) {
                let (mut from, n) = (0, k.poly.len());
                k.arcs.retain(|a| {
                    let ok =
                        *a >= from && a.checked_add(crate::curve::STEPS).is_some_and(|b| b <= n);
                    from = if ok { a + crate::curve::STEPS } else { from };
                    ok
                });
            }
            for k in &mut p.panels {
                own(&mut k.id);
                within(&mut k.border_w, 0.0, 100.0, 0.8);
                within(&mut k.radius, 0.0, 1000.0, 0.0);
            }
            let fix = |o: &Object| {
                o.pos
                    .iter()
                    .chain(&o.size)
                    .chain([&o.rot, &o.opacity])
                    .all(|v| good(*v))
                    && o.size.iter().all(|v| *v > 0.0)
            };
            p.objects.retain(fix);
            p.panels
                .iter_mut()
                .flat_map(|k| &mut k.layers)
                .chain(p.spare.iter_mut().flatten())
                .for_each(|l| {
                    l.objects.retain(fix);
                    if old && let Some(n) = crate::i18n::english(&l.name) {
                        l.name = n.into();
                    }
                });
            for o in p.all_objects_mut() {
                own(&mut o.id);
                if old && let Some(n) = crate::i18n::english(&o.name) {
                    o.name = n.into();
                }
                o.mend();
            }
        }
    }

    pub fn new(name: &str) -> Self {
        Project {
            version: VERSION,
            name: name.into(),
            pages: vec![Page::print(crate::i18n::tr("Page 1"), 210.0, 297.0)],
            script: String::new(),
            used_lines: vec![],
            rtl: false,
            numbers: None,
            patterns: vec![],
        }
    }
    pub fn max_id(&self) -> u64 {
        let all = self.every_page().flat_map(|p| {
            [p.id]
                .into_iter()
                .chain(p.panels.iter().map(|k| k.id))
                .chain(p.all_objects().map(|o| o.id))
        });
        all.filter(|id| *id < BIG_ID).max().unwrap_or(0)
    }
    pub fn used_assets(&self) -> std::collections::BTreeSet<String> {
        self.every_page()
            .flat_map(|p| {
                p.objects
                    .iter()
                    .chain(p.panels.iter().flat_map(|k| k.objects()))
                    .chain(p.spare.iter().flatten().flat_map(|l| &l.objects))
            })
            .flat_map(|o| std::iter::once(o).chain(o.own_parts()))
            .flat_map(|o| match &o.kind {
                Kind::Image(i) => [Some(i.asset.clone()), i.origin.clone()],
                _ => [None, None],
            })
            .flatten()
            .chain(
                self.patterns
                    .iter()
                    .map(|p| p.asset.clone())
                    .filter(|a| !a.is_empty()),
            )
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_setting_of_the_look_is_carried_alone() {
        let a = Some(Sketch::default());
        let b = Some(Sketch {
            rough: 2.0,
            ..Sketch::default()
        });
        let mut other = Some(Sketch {
            fill: Hatch::Solid,
            seed: 9,
            ..Sketch::default()
        });
        Sketch::carry(&a, &b, &mut other);
        assert_eq!(
            other,
            Some(Sketch {
                rough: 2.0,
                fill: Hatch::Solid,
                seed: 9,
                ..Sketch::default()
            })
        );
        Sketch::carry(&a, &None, &mut other);
        assert!(other.is_none());
        Sketch::carry(&None, &b, &mut other);
        assert_eq!(other, b);
    }

    #[test]
    fn a_circle_follows_the_hand_into_a_new_pose() {
        use crate::assets::{CharSpec, Pose, parts};
        let mut c = CharSpec {
            pose: Pose::Run,
            ..CharSpec::default()
        };
        let hand = |c: &CharSpec| parts(c).iter().find(|p| p.0 == "Right hand").unwrap().1;
        let mut o = Object::new("x", [50.0; 2], [40.0, 80.0], Kind::Character(c.clone()));
        o.spots = vec![hand(&c), [0.1, 0.2, 0.3]];
        c.pose = Pose::Punch;
        o.dress(c.clone());
        assert_eq!(o.spots, [hand(&c), [0.1, 0.2, 0.3]]);
    }

    #[test]
    fn turning_into_an_animal_keeps_the_feet_and_comes_back() {
        let person = crate::assets::cast()[1].1.clone();
        let cat = crate::assets::CharSpec {
            pet: Some(crate::pets::cast()[0].1.clone()),
            ..person.clone()
        };
        let mut o = Object::new(
            "",
            [50.0, 60.0],
            [40.0, 80.0],
            Kind::Character(person.clone()),
        );
        o.rot = 30.0;
        let feet = o.to_page([0.0, 40.0]);
        o.dress(cat);
        let f = o.to_page([0.0, o.size[1] / 2.0]);
        assert!((f[0] - feet[0]).hypot(f[1] - feet[1]) < 1e-3 && o.size[1] < 50.0);
        assert!((o.size[0] / o.size[1] - crate::pets::FRAME.0 / crate::pets::FRAME.1).abs() < 1e-3);
        o.dress(person);
        assert!((o.pos[0] - 50.0).abs() < 1e-3 && (o.size[1] - 80.0).abs() < 1e-2);
    }

    #[test]
    fn old_polish_projects_get_english_names() {
        let mut p = Project {
            version: 1,
            ..Project::new("x")
        };
        let k = &mut p.pages[0].panels[0];
        k.layers[0].name = "Tło".into();
        let mut o = Object::new(
            "Dymek",
            [1.0, 1.0],
            [30.0, 20.0],
            Kind::Character(crate::assets::cast()[0].1.clone()),
        );
        o.id = new_id();
        k.layers[0].objects.push(o);
        p.mend();
        let k = &p.pages[0].panels[0];
        assert_eq!(
            (
                k.layers[0].name.as_str(),
                k.layers[0].objects[0].name.as_str()
            ),
            ("Background", "Balloon")
        );
    }

    #[test]
    fn a_stamp_does_not_vanish_when_its_edge_becomes_straight() {
        let mut o = Object::new(
            "stamp",
            [20.0, 4.0],
            [10.0, 8.0],
            Kind::Stroke(StrokeObj::default()),
        );
        o.follow_edge(
            Rect::new(10.0, 0.0, 30.0, 8.0),
            Rect::new(10.0, 0.0, 50.0, 0.0),
        );
        assert_eq!((o.pos, o.size), ([30.0, 4.0], [20.0, 8.0]));
    }

    #[test]
    fn effects_keep_their_own_names() {
        let mut names = std::collections::HashSet::new();
        for (name, t) in effects().into_iter().chain(tones()) {
            let moved = ToneObj {
                center: [0.2, 0.7],
                seed: 9,
                ..t
            };
            assert_eq!(moved.title(), name);
            // An older comic, in which the effect has only the name of its kind.
            let kind = ToneKind::ALL.iter().find(|k| k.0 == moved.kind).unwrap().1;
            assert_eq!(
                Object::new(kind, [0.0; 2], [1.0; 2], Kind::Tone(moved)).title(),
                name
            );
            assert!(names.insert(name), "{name}");
        }
    }
}
