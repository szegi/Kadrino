//! The canvas: page preview, handles and all mouse gestures.
use super::*;
use crate::curve::{self, Node};
use crate::geom::{EdgeRef, dot, len, lerp};
use egui::{Align2, CursorIcon, FontId, Pos2, Sense, Shape, Stroke, StrokeKind, Ui, pos2};

type R = crate::model::Rect;

pub enum Drag {
    Pan,
    /// `places` are the panels in their places in the layout, when some have shapes of their own.
    Edge {
        group: Vec<(EdgeRef, bool)>,
        orig: Vec<Panel>,
        places: Option<Vec<Panel>>,
        start: P,
        normal: P,
    },
    Vertex {
        panel: u64,
        index: usize,
        orig: Vec<Panel>,
    },
    /// The outline in "Points" mode.
    Shape(Box<super::points::Reshape>),
    /// Stretching a panel by a corner of the frame around it.
    Size {
        id: u64,
        orig: Vec<Panel>,
        corner: usize,
    },
    MovePanel {
        ids: Vec<u64>,
        orig: Vec<Panel>,
        start: P,
    },
    Knife {
        start: P,
    },
    NewPanel {
        start: P,
    },
    Stamp(Box<super::stamps::Row>),
    /// The main object and the starting positions of the other selected ones.
    Move {
        orig: Object,
        rest: Vec<(u64, P)>,
        start: P,
    },
    /// Selecting with a rectangle.
    Marquee {
        start: P,
        keep: bool,
    },
    Resize {
        orig: Object,
        corner: usize,
    },
    /// Scaling several objects by a corner of the frame around them.
    ResizeMany {
        orig: Vec<Object>,
        frame: R,
        corner: usize,
    },
    Rotate {
        id: u64,
    },
    /// Tip of the tail or one of its middle points.
    Tail {
        id: u64,
        index: usize,
        mid: Option<usize>,
    },
    /// A circle that sticks out of the frame: its centre or its size.
    Spot {
        id: u64,
        index: usize,
        size: bool,
    },
    /// Freehand outline of a new balloon.
    DrawBubble {
        pts: Vec<P>,
    },
    DrawTone {
        pts: Vec<P>,
    },
    /// A line for a text or pictures.
    DrawLine {
        pts: Vec<P>,
    },
    /// A point of such a line.
    Track {
        id: u64,
        index: usize,
    },
    /// Centre of the effect's rays.
    RayCenter {
        id: u64,
    },
    /// What a crowd looks at or runs from.
    Gaze {
        id: u64,
    },
    /// Moving the picture inside its panel.
    Focus {
        id: u64,
        start: P,
        from: P,
        size: P,
        half: P,
    },
    /// Moving the grid of tiles.
    Tiles {
        id: u64,
        start: P,
        from: P,
    },
    /// Moving a point of a drawn line, and changing the thickness in it.
    Node {
        id: u64,
        index: usize,
    },
    Wide {
        id: u64,
        index: usize,
    },
    /// Pulling a joint of a character.
    Joint {
        id: u64,
        joint: crate::pose::Joint,
    },
    /// Turning a three-dimensional figure: the start and its look then.
    Spin {
        id: u64,
        start: P,
        orig: Box<Object>,
    },
    /// `still` is when the pointer last moved; `even` is the shape made after holding it.
    Draw {
        pts: Vec<P>,
        still: std::time::Instant,
        even: Option<bool>,
    },
    Form {
        from: P,
        pts: Vec<P>,
        sharp: bool,
    },
    Erase {
        last: P,
    },
    Pour,
    /// The middle of the symmetry.
    Axis,
    /// Leaning the axis of the symmetry.
    Lean,
}

/// How far from the middle of a handle a click still takes it: a target of 24 points, 32 for a finger or a pen.
pub(super) fn reach() -> f32 {
    if TOUCH.load(std::sync::atomic::Ordering::Relaxed) {
        16.0
    } else {
        12.0
    }
}

/// A finger or a pen makes the targets bigger until the mouse moves again.
pub fn note_touch(ctx: &Context) {
    let now = ctx.input(|i| {
        let touch = i
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::Touch { .. }));
        let mouse = i
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::PointerMoved(_)));
        if touch {
            Some(true)
        } else {
            mouse.then_some(false)
        }
    });
    if let Some(t) = now {
        TOUCH.store(t, std::sync::atomic::Ordering::Relaxed);
    }
}

static TOUCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) struct Map {
    pub(super) rect: egui::Rect,
    pub(super) center: P,
    pub zoom: f32,
}

impl Map {
    pub fn s(&self, p: P) -> Pos2 {
        let c = self.rect.center();
        pos2(
            c.x + (p[0] - self.center[0]) * self.zoom,
            c.y + (p[1] - self.center[1]) * self.zoom,
        )
    }
    pub fn p(&self, s: Pos2) -> P {
        let c = self.rect.center();
        [
            self.center[0] + (s.x - c.x) / self.zoom,
            self.center[1] + (s.y - c.y) / self.zoom,
        ]
    }
    pub(super) fn rect(&self, r: R) -> egui::Rect {
        egui::Rect::from_min_max(self.s([r.x0, r.y0]), self.s([r.x1, r.y1]))
    }
}

/// A panel with a new shape; the objects keep their relative places.
pub(super) fn reflow(orig: &Panel, shape: &[Node]) -> Panel {
    let mut k = orig.clone();
    k.cell = None;
    k.set_nodes(shape);
    let (a, b) = (orig.bbox(), k.bbox());
    for o in k.objects_mut() {
        if o.fills_panel() {
            // A tiled pattern stays where it is and the panel only uncovers it.
            if let Kind::Image(i) = &mut o.kind
                && i.tile.is_some()
            {
                i.keep_tiles(a, b);
            }
            continue;
        }
        o.pos = [
            b.x0 + (o.pos[0] - a.x0) / a.w() * b.w(),
            b.y0 + (o.pos[1] - a.y0) / a.h() * b.h(),
        ];
    }
    k.hold_stamps(orig);
    k
}

fn stretched(orig: &Panel, fixed: P, k: P) -> Panel {
    let scale = |p: P| [0, 1].map(|i| fixed[i] + (p[i] - fixed[i]) * k[i]);
    let v: Vec<Node> = orig
        .nodes()
        .iter()
        .map(|n| Node {
            p: scale(n.p),
            out: n.out.map(|o| o.map(scale)),
        })
        .collect();
    let mut q = reflow(orig, &v);
    q.carry(orig, scale);
    let (a, b) = (orig.bbox(), q.bbox());
    let was: Vec<Object> = orig.objects().filter(|o| o.edge).cloned().collect();
    for (o, w) in q.objects_mut().filter(|o| o.edge).zip(was) {
        *o = w;
        o.follow_edge(a, b);
    }
    q
}

/// Moves a group of edges; when the full way would turn a panel inside out, as far as possible.
pub(super) fn push_edges(
    orig: &[Panel],
    group: &[(EdgeRef, bool)],
    d: f32,
) -> Vec<(usize, Vec<P>)> {
    let moved = geom::move_edges(orig, group, d).or_else(|| {
        let (mut lo, mut hi) = (0.0, 1.0);
        let mut best = None;
        for _ in 0..12 {
            let mid = (lo + hi) / 2.0;
            match geom::move_edges(orig, group, d * mid) {
                Some(v) => (lo, best) = (mid, Some(v)),
                None => hi = mid,
            }
        }
        best
    });
    moved.unwrap_or_default()
}

fn shift_panel(orig: &Panel, d: P) -> Panel {
    let mut k = orig.clone();
    k.poly.iter_mut().for_each(|p| *p = add(*p, d));
    k.objects_mut().for_each(|o| o.pos = add(o.pos, d));
    k.carry(orig, |p| add(p, d));
    k
}

/// Width of the bar with the tools for panels.
const MODES: f32 = 74.0;

impl App {
    /// After a click the right panel slides in; the thing clicked must not end up under it.
    fn show_picked(&mut self, rect: egui::Rect) {
        let now = self.object.or(self.panels.first().copied());
        if now == self.was_picked || self.drag.is_some() {
            return;
        }
        // With nothing selected a page moved aside comes back to the middle, once the panel is gone.
        if now.is_none() && !self.page_shown() {
            if self.view.full.max.x - rect.max.x < 1.0 {
                self.was_picked = None;
                self.view.fit |= self.view.fitted;
            }
            return;
        }
        // The panel has to stand still first.
        if now.is_some()
            && (rect.max.x - (self.view.full.max.x - super::inspector::WIDTH)).abs() > 1.0
            && !self.roomy
        {
            return;
        }
        self.was_picked = now;
        let m = Map {
            rect,
            center: self.view.center,
            zoom: self.view.zoom,
        };
        let part = self
            .object
            .and_then(|id| self.page().object(id))
            .map(|o| geom::bbox(&o.corners()))
            .or_else(|| {
                self.panels
                    .first()
                    .and_then(|id| self.page().panel(*id))
                    .map(|k| k.bbox())
            });
        if let Some(b) = part.map(|b| m.rect(b)) {
            let over = b.max.x + 12.0 - rect.max.x;
            if over > 0.0 && b.width() < rect.width() {
                self.view.center[0] += over / self.view.zoom;
            }
        }
    }

    /// The tools for panels, right beside the page.
    fn mode_bar(&mut self, ui: &Ui, rect: egui::Rect) {
        use super::widgets::{Glyph, mode_icon};
        const TOOLS: [(PanelTool, Glyph, &str, &str); 5] = [
            (
                PanelTool::Edit,
                Glyph::Layout,
                "Layout",
                "Choose panels and move their edges",
            ),
            (
                PanelTool::Points,
                Glyph::Points,
                "Points",
                "Drag an edge to bend it. The plus adds a point.",
            ),
            (
                PanelTool::Knife,
                Glyph::Knife,
                "Knife",
                "Drag a line across a panel to cut it. Key N",
            ),
            (
                PanelTool::Stamp,
                Glyph::Stamp,
                "Stamps",
                "Choose a stamp on the left and press it on the edge of a panel, or put it in the panel as a picture.",
            ),
            (
                PanelTool::Add,
                Glyph::Add,
                "New panel",
                "Choose a shape on the left and draw the place for the panel.",
            ),
        ];
        let mut pick = None;
        let mut around = false;
        egui::Area::new(egui::Id::unique("mode-bar")).order(egui::Order::Middle).pivot(Align2::LEFT_CENTER).fixed_pos(pos2(rect.min.x + 8.0, rect.center().y)).constrain_to(rect).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(4.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.set_width(MODES - 8.0);
                let one = |ui: &mut Ui, g: Glyph, name: &str, on: bool, soft: bool| {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(MODES - 8.0, 50.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    let fill = if on && !soft { theme::accent_soft() } else if resp.hovered() { theme::hover() } else { Color32::TRANSPARENT };
                    ui.painter().rect_filled(r, 8, fill);
                    if resp.has_focus() {
                        ui.painter().rect_stroke(r, 8, Stroke::new(2.0, theme::focus()), StrokeKind::Inside);
                    }
                    let col = if !on { theme::muted() } else if soft { theme::ink() } else { theme::accent_text() };
                    mode_icon(ui.painter(), pos2(r.center().x, r.min.y + 18.0), g, col);
                    super::widgets::elided_in(ui, pos2(r.center().x, r.max.y - 11.0), name, r.width() - 2.0, 12.0, if on { col } else { theme::ink() });
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tr(name)));
                    resp
                };
                for (t, g, name, about) in TOOLS {
                    if one(ui, g, name, self.tool == t, false).on_hover_text(tr(about)).clicked() {
                        pick = Some(t);
                    }
                }
                ui.separator();
                let g = if self.follow { Glyph::Around } else { Glyph::Apart };
                around = one(ui, g, "Neighbours", self.follow, true).on_hover_text(tr("When you move an edge, bend it or choose a shape, the panels around fill the room and keep the gutter. Shift turns this off for one move.")).clicked();
            });
        });
        if let Some(t) = pick {
            self.tool = t;
        }
        if around {
            self.follow = !self.follow;
            self.say(if self.follow {
                "Neighbouring panels adapt"
            } else {
                "Neighbouring panels stay in place"
            });
            if let Err(e) = crate::storage::write_follow(self.follow) {
                self.fail(format!("{e:#}"));
            }
        }
        if self.tool != self.was_tool {
            self.was_tool = self.tool;
            self.tip = TOOLS
                .iter()
                .find(|t| {
                    t.0 == self.tool
                        && t.0 != PanelTool::Edit
                        && super::widgets::first_time(ui, &format!("tool {}", t.2))
                })
                .map(|t| (t.3, ui.input(|i| i.time) + 9.0));
        }
    }

    /// One sentence about a tool, the first time it is used.
    fn tip_bar(&mut self, ui: &Ui, rect: egui::Rect) {
        let Some((text, until)) = self.tip else {
            return;
        };
        if ui.input(|i| i.time) > until || !self.layout_mode() {
            self.tip = None;
            return;
        }
        ui.ctx().request_repaint_after_secs(0.5);
        let p = ui.painter_at(rect);
        let g = p.layout(
            tr(text).into(),
            FontId::proportional(14.0),
            theme::panel(),
            rect.width() - 80.0,
        );
        let r = egui::Rect::from_center_size(
            pos2(rect.center().x, rect.min.y + 16.0 + g.size().y / 2.0),
            g.size() + egui::vec2(24.0, 14.0),
        );
        p.rect_filled(r, 8, theme::ink());
        p.galley(r.center() - g.size() / 2.0, g, theme::panel());
    }

    /// An empty panel offers the first things to put in it.
    fn empty_panel(&mut self, ui: &Ui, m: &Map, resp: &egui::Response) {
        if self.drag.is_some()
            || self.tab == Tab::Draw
            || self.bubble_pen
            || self.tone_pen
            || self.line_pen.is_some()
            || self.tool != PanelTool::Edit
            || self.start
            || self.export.open
            || self.palette.is_some()
            || resp.dnd_hover_payload::<Drop>().is_some()
        {
            return;
        }
        let empty = |k: &&Panel| k.layers.iter().all(|l| l.objects.is_empty());
        let page = self.page();
        let Some(k) = (match self.panels[..] {
            [id] => page.panel(id),
            _ => None,
        })
        .filter(empty) else {
            return;
        };
        // A picture lying over the panel means it is not empty to the eye.
        let b = k.bbox();
        if page
            .objects
            .iter()
            .any(|o| geom::bbox(&o.corners()).intersects(&b))
        {
            return;
        }
        let (id, r) = (k.id, m.rect(b));
        let wide = r.width() > 300.0;
        if r.width() < 116.0
            || r.height() < if wide { 60.0 } else { 140.0 }
            || !m.rect.contains(r.center())
        {
            return;
        }
        let mut go = None;
        egui::Area::new(egui::Id::unique("empty-panel"))
            .order(egui::Order::Middle)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(r.center())
            .constrain_to(m.rect)
            .show(ui.ctx(), |ui| {
                let mut add = |ui: &mut Ui| {
                    for (name, t) in [
                        ("+ Background", Tab::Elements),
                        ("+ Character", Tab::People),
                        ("+ Balloon", Tab::Bubbles),
                    ] {
                        if ui
                            .add(egui::Button::new(tr(name)).min_size(egui::vec2(100.0, 32.0)))
                            .clicked()
                        {
                            go = Some(t);
                        }
                    }
                };
                if wide {
                    ui.horizontal(add);
                } else {
                    ui.vertical(|ui| add(ui));
                }
            });
        if let Some(t) = go {
            if t == Tab::Elements {
                self.cat = 0;
            }
            self.open_tab(t);
            self.panels = vec![id];
        }
    }

    fn layout_mode(&self) -> bool {
        self.tab == Tab::Panels
    }

    pub fn canvas(&mut self, ui: &mut Ui) {
        egui::CentralPanel::no_frame()
            .frame(egui::Frame::new().fill(theme::desk()))
            .show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                let resp = ui.allocate_rect(rect, Sense::click_and_drag());
                let ctx = ui.ctx().clone();
                // The right panel lies over the edge of the canvas: the page keeps its place under it.
                let full =
                    egui::Rect::from_min_max(rect.min, pos2(ctx.content_rect().max.x, rect.max.y));
                if self.view.fitted && self.view.full.size() != full.size() && self.drag.is_none() {
                    self.view.fit = true;
                } else if self.view.rect != rect && !self.view.fit && self.view.rect.is_positive() {
                    let d = rect.center() - self.view.rect.center();
                    self.view.center = add(
                        self.view.center,
                        [d.x / self.view.zoom, d.y / self.view.zoom],
                    );
                }
                (self.view.rect, self.view.full) = (rect, full);
                self.navigate(&ctx, &resp, rect);
                let m = Map {
                    rect,
                    center: self.view.center,
                    zoom: self.view.zoom,
                };
                let painter = ui.painter_at(rect);

                // The page: shadow, last texture, guides.
                let page_rect = m.rect(self.sheet());
                painter.rect_filled(
                    page_rect.translate(egui::vec2(0.0, 3.0)).expand(2.0),
                    2,
                    Color32::from_black_alpha(36),
                );
                let bg = self.page().bg;
                painter.rect_filled(page_rect, 0, Color32::from_rgb(bg[0], bg[1], bg[2]));
                let (a, b) = (m.p(rect.min), m.p(rect.max));
                let br = self.sheet();
                let vis = R::new(
                    a[0].max(br.x0),
                    a[1].max(br.y0),
                    b[0].min(br.x1),
                    b[1].min(br.y1),
                );
                self.refresh_preview(&ctx, vis, m.zoom * ctx.pixels_per_point());
                if let Some((t, r, id)) = &self.tex
                    && *id == self.page().id
                {
                    painter.image(
                        t.id(),
                        m.rect(*r),
                        egui::Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                if self.tab == Tab::Draw {
                    self.show_axis(&painter, &m);
                }
                if self.perspective && self.tab == Tab::Draw {
                    self.draw_perspective(&painter, &m);
                }
                if self.page().wrap.is_some() {
                    let c = m.rect(self.page().trim());
                    let line = [
                        c.left_top(),
                        c.right_top(),
                        c.right_bottom(),
                        c.left_bottom(),
                        c.left_top(),
                    ];
                    painter.add(Shape::line(
                        line.to_vec(),
                        Stroke::new(3.0, Color32::from_white_alpha(170)),
                    ));
                    painter.extend(Shape::dashed_line(&line, Stroke::new(1.5, GUIDE), 7.0, 5.0));
                }
                if self.guides {
                    self.draw_guides(&painter, &m);
                }
                self.gestures(&ctx, &resp, &m);
                self.draw_handles(&painter, &m, &ctx, &resp);
                self.drops(&ctx, &resp, &m, &painter);
                self.inline_editor(ui, &m);
                self.show_picked(rect);
                if self.layout_mode() {
                    self.mode_bar(ui, rect);
                }
                self.empty_panel(ui, &m, &resp);
                self.tip_bar(ui, rect);
                if super::widgets::Dropper::waiting(&ctx).is_none() {
                    self.quick_bar(ui, &m);
                } else {
                    let at = pos2(rect.center().x, rect.min.y + 22.0);
                    let text = painter.layout_no_wrap(
                        tr("Click a colour on the page. Escape cancels").into(),
                        FontId::proportional(14.0),
                        Color32::WHITE,
                    );
                    let r = egui::Rect::from_center_size(at, text.size() + egui::vec2(24.0, 12.0));
                    painter.rect_filled(r, 6, INK);
                    painter.galley(r.center() - text.size() / 2.0, text, Color32::WHITE);
                }
                self.toast_bar(ui, rect);
            });
    }

    /// What the canvas shows: the page with its bleed, or a pattern with its neighbours.
    fn sheet(&self) -> R {
        let p = self.page();
        if p.wrap.is_some() {
            R::new(-p.w, -p.h, p.w * 2.0, p.h * 2.0)
        } else {
            p.bleed_rect()
        }
    }

    fn navigate(&mut self, ctx: &Context, resp: &egui::Response, rect: egui::Rect) {
        if self.view.fit {
            let b = self.sheet();
            let webtoon = self.page().kind == PageKind::Webtoon;
            // The page stands where neither the tools nor the right panel will cover it, the same in every tab.
            let left = rect.min.x + MODES;
            let bare = self.object.is_none() && self.panels.is_empty();
            // A panel still sliding away counts as gone already.
            let edge = if self.roomy || bare && !self.page_shown() {
                self.view.full.max.x
            } else {
                rect.max.x
            };
            let right = if self.roomy || bare && !self.page_open {
                edge
            } else {
                self.view.full.max.x - super::inspector::WIDTH
            };
            // In a small window that would leave a tiny page: it takes the whole place and moves when needed.
            let right = if right - left < 420.0 { edge } else { right };
            let kx = ((right - left).max(200.0) - 40.0) / b.w();
            let ky = (rect.height() - 40.0) / b.h();
            if webtoon && ky < kx * 0.6 {
                self.view.zoom = (kx * 0.6).min(6.0);
                self.view.center = [
                    b.center()[0],
                    b.y0 + rect.height() / 2.0 / self.view.zoom - 6.0,
                ];
            } else {
                self.view.zoom = kx.min(ky).max(0.05);
                self.view.center = b.center();
                self.view.center[0] += (rect.center().x - (left + right) / 2.0) / self.view.zoom;
            }
            self.view.fit = false;
            self.view.fitted = true;
        }
        if !resp.hovered() {
            return;
        }
        let (scroll, zoom, ptr) = ctx.input(|i| {
            (
                i.smooth_scroll_delta(),
                i.zoom_delta(),
                i.pointer.hover_pos(),
            )
        });
        self.view.fitted &= zoom == 1.0 && scroll == egui::Vec2::ZERO;
        if zoom != 1.0 {
            let m = Map {
                rect,
                center: self.view.center,
                zoom: self.view.zoom,
            };
            let at = ptr.unwrap_or(rect.center());
            let before = m.p(at);
            self.view.zoom = (self.view.zoom * zoom).clamp(0.05, 60.0);
            let m = Map {
                zoom: self.view.zoom,
                ..m
            };
            self.view.center = add(self.view.center, sub(before, m.p(at)));
        } else if scroll != egui::Vec2::ZERO {
            self.view.center = sub(
                self.view.center,
                [scroll.x / self.view.zoom, scroll.y / self.view.zoom],
            );
            // The page cannot escape from the window.
            let b = self.sheet();
            self.view.center = [
                self.view.center[0].clamp(b.x0, b.x1),
                self.view.center[1].clamp(b.y0, b.y1),
            ];
        }
    }

    pub fn zoom_by(&mut self, k: f32) {
        self.view.zoom = (self.view.zoom * k).clamp(0.05, 60.0);
        self.view.fitted = false;
    }

    /// Rays from the vanishing point and the horizon line. They are never exported.
    fn draw_perspective(&self, p: &egui::Painter, m: &Map) {
        let page = self.page();
        let sheet = m.rect(page.trim());
        let p = p.with_clip_rect(sheet.intersect(p.clip_rect()));
        let c = m.s([page.w * self.vanish[0], page.h * self.vanish[1]]);
        let far = sheet.width() + sheet.height();
        let line = Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 120, 200, 90));
        for i in 0..36 {
            let (s, k) = (i as f32 * std::f32::consts::TAU / 36.0).sin_cos();
            p.line_segment([c, c + egui::vec2(k, s) * far], line);
        }
        p.hline(
            sheet.x_range(),
            c.y,
            Stroke::new(1.6, Color32::from_rgba_unmultiplied(0, 120, 200, 200)),
        );
        p.circle_filled(c, 5.0, Color32::from_rgb(0, 120, 200));
    }

    fn draw_guides(&self, p: &egui::Painter, m: &Map) {
        let page = self.page();
        if page.kind == PageKind::Print {
            if page.bleed > 0.0 {
                p.rect_stroke(
                    m.rect(page.trim()),
                    0,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(204, 62, 38, 170)),
                    StrokeKind::Middle,
                );
            }
            if page.spread {
                let t = m.rect(page.trim());
                let x = t.center().x;
                p.rect_filled(
                    egui::Rect::from_x_y_ranges(
                        x - crate::spread::FOLD * m.zoom..=x + crate::spread::FOLD * m.zoom,
                        t.y_range(),
                    ),
                    0,
                    Color32::from_rgba_unmultiplied(0, 140, 170, 14),
                );
                p.extend(Shape::dashed_line(
                    &[pos2(x, t.min.y - 10.0), pos2(x, t.max.y + 10.0)],
                    Stroke::new(1.2, Color32::from_rgba_unmultiplied(0, 120, 150, 190)),
                    8.0,
                    5.0,
                ));
                p.text(
                    pos2(x, t.min.y - 12.0),
                    egui::Align2::CENTER_BOTTOM,
                    "fold",
                    egui::FontId::proportional(12.0),
                    GUIDE,
                );
            }
            if page.is_story() {
                // The name of the account and the field for an answer lie there.
                let (all, open) = (m.rect(page.trim()), m.rect(page.open_part(page.trim())));
                let veil = Color32::from_rgba_unmultiplied(0, 140, 170, 22);
                p.rect_filled(
                    egui::Rect::from_min_max(all.min, pos2(all.max.x, open.min.y)),
                    0,
                    veil,
                );
                p.rect_filled(
                    egui::Rect::from_min_max(pos2(all.min.x, open.max.y), all.max),
                    0,
                    veil,
                );
            }
            let r = m.rect(page.safe());
            let c = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            p.extend(Shape::dashed_line(
                &c,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 140, 170, 130)),
                5.0,
                4.0,
            ));
        } else {
            // Places where the export will cut the strip into files.
            let plat = crate::export::PLATFORMS[self.export.platform];
            let cuts = crate::export::cut_points(page, plat.2 as f32 * page.w / plat.1 as f32);
            for (i, c) in cuts.iter().enumerate().take(cuts.len().saturating_sub(1)) {
                let (a, b) = (m.s([0.0, c.1]), m.s([page.w, c.1]));
                let line = [a - egui::vec2(26.0, 0.0), b + egui::vec2(8.0, 0.0)];
                p.extend(Shape::dashed_line(
                    &line,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 140, 170, 170)),
                    6.0,
                    4.0,
                ));
                p.text(
                    line[0] - egui::vec2(4.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    tf("file {}", &[&(i + 2)]),
                    egui::FontId::proportional(12.0),
                    GUIDE,
                );
            }
        }
    }

    // ------------------------------------------------------------------- hits

    fn hit_vertex(&self, m: &Map, s: Pos2) -> Option<(u64, usize)> {
        let k = self.panels.first().and_then(|id| self.page().panel(*id))?;
        let v = k.corners();
        if self.panels.len() != 1 || v.len() > curve::MANY {
            return None;
        }
        (0..v.len())
            .find(|&i| m.s(v[i]).distance(s) < reach() - 4.0)
            .map(|i| (k.id, i))
    }

    /// A panel with a dense outline shows no vertices, only the corners of the frame around it.
    fn framed(&self) -> Option<&Panel> {
        let [id] = self.panels[..] else { return None };
        self.page()
            .panel(id)
            .filter(|k| k.corners().len() > curve::MANY)
    }

    fn hit_frame(&self, m: &Map, s: Pos2) -> Option<(Panel, usize)> {
        let k = self.framed()?;
        k.bbox()
            .poly()
            .iter()
            .position(|c| m.s(*c).distance(s) < reach())
            .map(|i| (k.clone(), i))
    }

    fn hit_edge(&self, m: &Map, s: Pos2) -> Option<EdgeRef> {
        let p = m.p(s);
        let mut best = ((reach() - 4.0) / m.zoom, None);
        for (pi, k) in self.page().panels.iter().enumerate().rev() {
            let v = k.nodes();
            let c = k.corners();
            // The pieces of an edge left beside a stamp still stand for the whole edge.
            let home = k
                .cell()
                .filter(|c| c.own.is_some())
                .map(|_| crate::fit::homes(std::slice::from_ref(k))[0].corners());
            let piece = |i: usize| {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                v[i].out.is_none()
                    && geom::len(geom::sub(b, a)) > 1.0
                    && home.as_ref().is_some_and(|h| {
                        (0..h.len()).any(|j| {
                            geom::movable(h, j)
                                && dot(geom::edge_normal(h, j), geom::edge_normal(&c, i)) > 0.999
                                && dot(geom::sub(h[j], a), geom::edge_normal(h, j)).abs() < 0.1
                        })
                    })
            };
            for ei in (0..v.len()).filter(|i| geom::movable(&c, *i) || piece(*i)) {
                let d = curve::nearest(&v, ei, p).0;
                if d < best.0 {
                    best = (d, Some((pi, ei)));
                }
            }
        }
        best.1
    }

    /// The edges that move together with this one. When some panels have shapes of their own,
    /// the lines of the layout move, and the outlines are worked out from them.
    fn edge_group(&self, e: EdgeRef) -> (Vec<(EdgeRef, bool)>, Option<Vec<Panel>>) {
        let page = self.page();
        if !crate::fit::shaped(&page.panels) {
            return (geom::linked_edges(page, e), None);
        }
        let mut plain = page.clone();
        plain.panels = crate::fit::homes(&page.panels);
        let (now, home) = (page.panels[e.0].corners(), plain.panels[e.0].corners());
        let n = geom::edge_normal(&now, e.1);
        let mid = lerp(now[e.1], now[(e.1 + 1) % now.len()], 0.5);
        let off = |i: usize| dot(geom::sub(home[i], mid), n).abs();
        let same = (0..home.len())
            .filter(|i| geom::movable(&home, *i) && dot(geom::edge_normal(&home, *i), n) > 0.95)
            .min_by(|a, b| off(*a).total_cmp(&off(*b)));
        match same {
            Some(i) => (geom::linked_edges(&plain, (e.0, i)), Some(plain.panels)),
            None => (vec![(e, true)], None),
        }
    }

    /// Moves a group of edges by `d` along their normal.
    fn push_edge(
        &mut self,
        orig: &[Panel],
        places: Option<&[Panel]>,
        group: &[(EdgeRef, bool)],
        d: f32,
        linked: bool,
    ) {
        let v = push_edges(places.unwrap_or(orig), group, d);
        if let Some(places) = places {
            let mut next = places.to_vec();
            v.into_iter().for_each(|(i, to)| next[i].set_corners(to));
            let edits: Vec<_> = next
                .iter()
                .map(|k| (k.id, crate::fit::Edit::Home(k.nodes())))
                .collect();
            return self.refit(orig, &edits, false);
        }
        if !linked
            && let [((i, e), _)] = group
            && orig[*i].cell().is_some_and(|c| c.own.is_some())
        {
            let home = &crate::fit::homes(&orig[*i..=*i])[0];
            let n = geom::edge_normal(&orig[*i].corners(), *e);
            if home.is_box() && n[0].abs().max(n[1].abs()) > 0.999 {
                // The shape goes with its place, stretched away from the opposite side.
                let b = home.bbox();
                let fixed = [
                    if n[0] > 0.0 { b.x0 } else { b.x1 },
                    if n[1] > 0.0 { b.y0 } else { b.y1 },
                ];
                let size = [b.w(), b.h()];
                let k = [0, 1].map(|a| {
                    if n[a].abs() > 0.5 {
                        ((size[a] + d) / size[a]).max(8.0 / size[a])
                    } else {
                        1.0
                    }
                });
                self.page_mut().panels[*i] = stretched(&orig[*i], fixed, k);
                return;
            }
        }
        for (i, to) in v {
            let new = curve::slide(&orig[i].nodes(), &to);
            if linked && crate::fit::shaped(orig) {
                // An edge that only this panel has, such as a slanted side.
                self.refit(orig, &[(orig[i].id, crate::fit::Edit::Own(new))], false);
            } else {
                self.page_mut().panels[i] = reflow(&orig[i], &new);
            }
        }
    }

    /// A panel stretched by a corner of its frame; `d` is the way of that corner.
    pub(super) fn scale_panel(&mut self, orig: &[Panel], id: u64, corner: usize, d: P) {
        let Some(i) = orig.iter().position(|k| k.id == id) else {
            return;
        };
        if self.follow && crate::fit::homes(&orig[i..=i])[0].is_box() {
            return self.stretch_panel(orig, id, corner, d);
        }
        let b = orig[i].bbox();
        let c = b.poly();
        let (from, fixed) = (c[corner], c[(corner + 2) % 4]);
        let k = stretched(
            &orig[i],
            fixed,
            [0, 1].map(|a| 1.0 + d[a] / (from[a] - fixed[a])),
        );
        if self.follow {
            return self.refit(orig, &[(id, crate::fit::Edit::Own(k.nodes()))], false);
        }
        self.page_mut().panels[i] = k;
    }

    /// The topmost visible and unlocked object under the cursor.
    pub(super) fn hit_object(&self, p: P) -> Option<u64> {
        // A locked character hides what is below it. A locked background lets clicks through.
        // First what is really visible under the cursor, only then empty corners of boxes.
        let hit = self
            .hit_by(p, true, &|o, p| o.hit(p) && self.store.solid(o, p))
            .or_else(|| self.hit_with(p, true));
        hit.filter(|id| self.page().object(*id).is_some() && !self.page().fixed(*id))
    }

    fn hit_with(&self, p: P, shut: bool) -> Option<u64> {
        self.hit_by(p, shut, &|o, p| o.hit(p))
    }

    fn hit_by(&self, p: P, shut: bool, touch: &dyn Fn(&Object, P) -> bool) -> Option<u64> {
        let page = self.page();
        let ok =
            |o: &&Object| o.visible && (!o.locked || (shut && !o.fills_panel())) && touch(o, p);
        if page.wrap.is_some() {
            // In a pattern every repetition can be grabbed.
            let spots = page.repeats(p);
            return page
                .objects
                .iter()
                .rev()
                .find(|o| o.visible && (!o.locked || shut) && spots.iter().any(|q| touch(o, *q)))
                .map(|o| o.id);
        }
        if let Some(o) = page.objects.iter().rev().find(ok) {
            return Some(o.id);
        }
        let open = |l: &&Layer| l.visible && !l.locked;
        for k in page.panels.iter().rev() {
            for l in k.layers.iter().rev().filter(open) {
                if let Some(o) = l
                    .objects
                    .iter()
                    .rev()
                    .filter(|o| o.sticks_out(p) && !o.fills_panel())
                    .find(ok)
                {
                    return Some(o.id);
                }
            }
        }
        let k = page.panel(page.panel_at(p)?)?;
        for l in k.layers.iter().rev().filter(open) {
            for o in l.objects.iter().rev().filter(ok) {
                // Tones lie on top of images, so they can only be grabbed in their own tab.
                let skip = matches!(o.kind, Kind::Tone(_)) && self.tab != Tab::Tones;
                let off = matches!(&o.kind, Kind::Tone(t) if t.area.len() > 2 && !geom::contains(&t.outline(k.bbox()), p));
                if matches!(o.pop, Pop::None | Pop::Part) && !skip && !off {
                    return Some(o.id);
                }
            }
        }
        None
    }

    // -------------------------------------------------------------- gestures

    fn gestures(&mut self, ctx: &Context, resp: &egui::Response, m: &Map) {
        // The keyboard question must come before `input`: asked inside, it waits for itself and hangs the program.
        let typing = ctx.egui_wants_keyboard_input();
        // A gesture begun on another page must not carry its panels over to this one.
        if self
            .before_drag
            .as_ref()
            .is_some_and(|p| p.id != self.page().id)
        {
            let was = self.before_drag.take().map(|p| p.id);
            if let Some(Drag::Stamp(row)) = self.drag.take()
                && let Some(i) = self.project.pages.iter().position(|p| Some(p.id) == was)
            {
                // The row stays, so its neighbours still have to make room.
                let now = std::mem::replace(&mut self.page, i);
                self.finish_stamps(&row);
                self.page = now;
                self.panels.clear();
            }
        }
        let copy = ctx.input(|i| i.modifiers.command);
        let (space, middle, shift, alt) = ctx.input(|i| {
            (
                i.key_down(Key::Space) && !typing,
                i.pointer.middle_down(),
                i.modifiers.shift,
                i.modifiers.alt,
            )
        });
        let Some(ptr) = resp.interact_pointer_pos().or(resp.hover_pos()) else {
            if !ctx.input(|i| i.pointer.any_down()) {
                self.finish_drag(None, shift, alt);
            }
            // The mouse is over an open menu, and the menu has to be drawn every frame.
            if self.menu {
                resp.context_menu(|ui| self.menu_items(ui));
            }
            return;
        };
        let at = m.p(ptr);
        if let Some(d) = super::widgets::Dropper::waiting(ctx) {
            // The next click only takes a colour and changes nothing on the page.
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            if resp.clicked()
                && let Some(c) = self.color_at(at)
            {
                d.give(ctx, c);
            }
            return;
        }
        if resp.drag_started() {
            self.editing = None;
            // Someone who moves things on the page has chosen the face already.
            self.look_for = None;
            let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(ptr);
            self.before_drag = Some(self.page().clone());
            self.drag = if space || middle {
                Some(Drag::Pan)
            } else {
                self.begin(m, from, shift, copy)
            };
        }
        if resp.dragged() {
            let delta = resp.drag_delta();
            self.continue_drag(m, at, [delta.x / m.zoom, delta.y / m.zoom], shift, alt);
        }
        if resp.drag_stopped() {
            self.finish_drag(Some(at), shift, alt);
        }
        if resp.clicked()
            && self.tab != Tab::Draw
            && !(resp.triple_clicked() && self.editing.is_some())
        {
            self.click(m, ptr, shift);
        }
        if resp.clicked() && self.tab == Tab::Draw && alt {
            if let Some(c) = self.color_at(at) {
                self.brush.color = c;
            }
        } else if resp.clicked() && self.tab == Tab::Draw && self.line_pen.is_none() {
            if self.brush.tool != Tool::Points {
                self.click_drawing(m, at);
            } else if !self.click_nodes(m, ptr) {
                self.take_line(m, ptr);
            }
        }
        if resp.double_clicked() && self.tab == Tab::Draw {
            // Quick dots with a brush are not a wish to select something.
            if self.brush.tool == Tool::Points {
                self.double_click_nodes(m, ptr);
            }
        } else if resp.double_clicked() {
            self.double_click(m, ptr);
        }
        if resp.secondary_clicked() {
            let p = m.p(ptr);
            self.menu_at = p;
            self.menu = !(self.layout_mode() && self.hit_vertex(m, ptr).is_some())
                && self.tab != Tab::Draw
                && !self.points_mode();
            // The menu is about what is under the cursor unless that is already selected.
            if self.menu && self.layout_mode() {
                self.select_object(None);
                if let Some(id) = self
                    .page()
                    .panel_at(p)
                    .filter(|id| !self.panels.contains(id))
                {
                    self.panels = vec![id];
                }
            } else if self.menu
                && !self
                    .hit_with(p, true)
                    .is_some_and(|id| self.picked().contains(&id))
            {
                self.click(m, ptr, false);
            }
        }
        if self.menu {
            resp.context_menu(|ui| self.menu_items(ui));
        }
        if resp.secondary_clicked() && self.points_mode() {
            self.right_click_points(m, ptr);
        } else if resp.secondary_clicked() && self.layout_mode() {
            // The right button removes a vertex of an irregular panel.
            if let Some((id, i)) = self.hit_vertex(m, ptr)
                && let Some(k) = self.page_mut().panel_mut(id)
            {
                let mut v = k.nodes();
                if curve::remove(&mut v, i) {
                    k.set_nodes(&v);
                }
            }
        }
        if resp.hovered() {
            let icon = if space || matches!(self.drag, Some(Drag::Pan)) {
                CursorIcon::Grabbing
            } else if self.points_mode() {
                if self.drag.is_some() {
                    CursorIcon::Grabbing
                } else {
                    self.points_cursor(m, ptr)
                }
            } else if self.tab == Tab::Draw || (self.layout_mode() && self.tool != PanelTool::Edit)
            {
                CursorIcon::Crosshair
            } else if self.layout_mode() {
                if self.hit_vertex(m, ptr).is_some() {
                    CursorIcon::Move
                } else if let Some((_, i)) = self.hit_frame(m, ptr) {
                    if i % 2 == 0 {
                        CursorIcon::ResizeNwSe
                    } else {
                        CursorIcon::ResizeNeSw
                    }
                } else if let Some((pi, ei)) = self.hit_edge(m, ptr) {
                    let n = geom::edge_normal(&self.page().panels[pi].corners(), ei);
                    if n[0].abs() > n[1].abs() {
                        CursorIcon::ResizeHorizontal
                    } else {
                        CursorIcon::ResizeVertical
                    }
                } else {
                    CursorIcon::Default
                }
            } else {
                self.object_cursor(m, ptr)
            };
            ctx.set_cursor_icon(icon);
        }
    }

    /// The cursor tells what a press will do.
    fn object_cursor(&self, m: &Map, s: Pos2) -> CursorIcon {
        if self.bubble_pen || self.tone_pen || self.line_pen.is_some() {
            return CursorIcon::Crosshair;
        }
        if self.drag.is_some() {
            return if matches!(self.drag, Some(Drag::Marquee { .. })) {
                CursorIcon::Default
            } else {
                CursorIcon::Grabbing
            };
        }
        let near = |p: P| m.s(p).distance(s) < reach();
        if let Some(o) = self
            .object
            .and_then(|id| self.page().object(id))
            .filter(|o| !self.page().fixed(o.id) && !o.fills_panel() && self.more.is_empty())
        {
            if near(rot_handle(o, m.zoom)) {
                return CursorIcon::Alias;
            }
            if let Some(i) = o.corners().iter().position(|c| near(*c)) {
                return if i % 2 == 0 {
                    CursorIcon::ResizeNwSe
                } else {
                    CursorIcon::ResizeNeSw
                };
            }
            if matches!(&o.kind, Kind::Bubble(b) if b.shape.has_tail() && b.tails.iter().any(|t| near(o.to_page(t.tip))))
            {
                return CursorIcon::Move;
            }
        }
        match self
            .hit_object(m.p(s))
            .and_then(|id| self.page().object(id))
        {
            Some(o) if !o.fills_panel() || self.object == Some(o.id) => CursorIcon::Grab,
            _ => CursorIcon::Default,
        }
    }

    fn click(&mut self, m: &Map, s: Pos2, shift: bool) {
        let p = m.p(s);
        if self.points_mode() {
            return self.click_points(m, s);
        }
        if self.layout_mode()
            && self.tool == PanelTool::Stamp
            && if self.stamp_picture {
                self.picture_at(m, s, shift)
            } else {
                self.stamp_at(m, p, shift)
            }
        {
            return;
        }
        if self.layout_mode() {
            self.select_object(None);
            match self.page().panel_at(p) {
                Some(id) if shift => {
                    if self.panels.contains(&id) {
                        self.panels.retain(|x| *x != id);
                    } else {
                        self.panels.push(id);
                    }
                }
                Some(id) => self.panels = vec![id],
                None => self.panels.clear(),
            }
            return;
        }
        if self.click_nodes(m, s) || self.click_posing(m, s) {
            return;
        }
        match self.hit_object(p) {
            Some(id) if shift => self.toggle_pick(id),
            Some(id) => self.pick_many(vec![id]),
            None if shift => {
                // Panels can be collected in every tab, for example for one background.
                if let Some(id) = self.page().panel_at(p).filter(|_| self.object.is_none()) {
                    if self.panels.contains(&id) {
                        self.panels.retain(|x| *x != id);
                    } else {
                        self.panels.push(id);
                    }
                }
            }
            None => {
                if let Some(id) = self.hit_with(p, true) {
                    self.select_object(Some(id));
                    return self
                        .say("This object is locked. Untick “Locked” on the right to change it");
                }
                self.select_object(None);
                self.panels = self.page().panel_at(p).into_iter().collect();
            }
        }
    }

    /// The brush gets the colour of the page under the cursor.
    /// The colour seen on the page at a point.
    fn color_at(&self, at: P) -> Option<crate::model::Rgb> {
        let page = self.shown_page();
        let p = self
            .store
            .render(
                &page,
                R::new(at[0] - 0.1, at[1] - 0.1, at[0] + 0.1, at[1] + 0.1),
                10.0,
                false,
            )
            .ok()?;
        p.pixels().first().map(|c| [c.red(), c.green(), c.blue()])
    }

    fn double_click(&mut self, m: &Map, s: Pos2) {
        let p = m.p(s);
        if self.points_mode() {
            return self.double_click_points(m, s);
        }
        if self.layout_mode() {
            // A double click on an edge adds a vertex.
            if self.hit_vertex(m, s).is_none()
                && let Some((pi, ei)) = self.hit_edge(m, s)
            {
                let k = &mut self.page_mut().panels[pi];
                let mut v = k.nodes();
                let t = curve::nearest(&v, ei, p).1;
                curve::split(&mut v, ei, t);
                k.set_nodes(&v);
                self.panels = vec![self.page().panels[pi].id];
            }
            return;
        }
        if self.double_click_nodes(m, s) {
            return;
        }
        if let Some(id) = self.hit_object(p) {
            self.select_object(Some(id));
            if self.page().object(id).is_some_and(|o| o.is_line()) {
                return self.toggle_nodes(id);
            }
            if self
                .page()
                .object(id)
                .is_some_and(|o| matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
            {
                self.editing = Some(id);
            }
            if self.page().object(id).is_some_and(Object::is_person) {
                self.look_for = Some(id);
            }
        }
    }

    fn begin(&mut self, m: &Map, s: Pos2, shift: bool, copy: bool) -> Option<Drag> {
        let p = m.p(s);
        if self.line_pen.is_some() {
            return Some(Drag::DrawLine { pts: vec![p] });
        }
        if self.tab == Tab::Draw {
            if self.brush.tool == Tool::Points {
                return self.begin_nodes(m, s).or_else(|| {
                    if self.take_line(m, s) {
                        self.begin_nodes(m, s)
                    } else {
                        None
                    }
                });
            }
            return Some(self.begin_drawing(m, s));
        }
        if self.layout_mode() && !(self.stamping_pictures() && self.grab_picture(m, s)) {
            match self.tool {
                PanelTool::Knife => return Some(Drag::Knife { start: p }),
                PanelTool::Add => return Some(Drag::NewPanel { start: p }),
                PanelTool::Stamp => return self.begin_stamps(m, p, shift),
                PanelTool::Points => return self.begin_points(m, s),
                PanelTool::Edit => {}
            }
            // Delete should remove what is shown as selected.
            self.select_object(None);
            if let Some((id, index)) = self.hit_vertex(m, s) {
                return Some(Drag::Vertex {
                    panel: id,
                    index,
                    orig: self.page().panels.clone(),
                });
            }
            if let Some((orig, corner)) = self.hit_frame(m, s) {
                return Some(Drag::Size {
                    id: orig.id,
                    orig: self.page().panels.clone(),
                    corner,
                });
            }
            if let Some(e) = self.hit_edge(m, s) {
                let page = self.page();
                let normal = geom::edge_normal(&page.panels[e.0].corners(), e.1);
                let (group, places) = if shift || !self.follow {
                    (vec![(e, true)], None)
                } else {
                    self.edge_group(e)
                };
                let d = Drag::Edge {
                    group,
                    orig: page.panels.clone(),
                    places,
                    start: p,
                    normal,
                };
                self.panels = vec![self.page().panels[e.0].id];
                return Some(d);
            }
            let id = self.page().panel_at(p)?;
            if !self.panels.contains(&id) {
                self.panels = vec![id];
            }
            let ids = self.panels.clone();
            return Some(Drag::MovePanel {
                ids,
                orig: self.page().panels.clone(),
                start: p,
            });
        }
        if self.bubble_pen && self.tab == Tab::Bubbles {
            return Some(Drag::DrawBubble { pts: vec![p] });
        }
        if self.tone_pen && self.tab == Tab::Tones {
            return Some(Drag::DrawTone { pts: vec![p] });
        }
        if let Some((id, c)) = self.ray_center()
            && m.s(c).distance(s) < reach()
        {
            return Some(Drag::RayCenter { id });
        }
        if let Some((id, c)) = self.gaze_point()
            && m.s(c).distance(s) < reach()
        {
            return Some(Drag::Gaze { id });
        }
        if let Some(d) = self.begin_nodes(m, s) {
            return Some(d);
        }
        if let Some(d) = self.begin_posing(m, s) {
            return Some(d);
        }
        // While posing, a figure in space is turned with a ring under its feet.
        if let Some(o) = self.posed()
            && matches!(o.kind, Kind::Solid(_))
            && spin_ring(m, o, true).distance(s) < 17.0
        {
            return Some(Drag::Spin {
                id: o.id,
                start: p,
                orig: Box::new(o.clone()),
            });
        }
        // Handles of the selected object come first.
        if let Some(o) = self
            .object
            .and_then(|id| self.page().object(id))
            .filter(|o| !self.page().fixed(o.id))
            .cloned()
            && !o.fills_panel()
            && self.more.is_empty()
            && self.posed().is_none()
        {
            if matches!(o.kind, Kind::Solid(_)) && m.s(o.pos).distance(s) < 17.0 {
                return Some(Drag::Spin {
                    id: o.id,
                    start: p,
                    orig: Box::new(o),
                });
            }
            if let Some(index) = o
                .track_points()
                .iter()
                .position(|p| m.s(*p).distance(s) < reach())
            {
                return Some(Drag::Track { id: o.id, index });
            }
            if let Kind::Bubble(b) = &o.kind
                && b.shape.has_tail()
            {
                let near = |p: P| m.s(o.to_page(p)).distance(s) < reach();
                for (index, t) in b.tails.iter().enumerate() {
                    if near(t.tip) {
                        return Some(Drag::Tail {
                            id: o.id,
                            index,
                            mid: None,
                        });
                    }
                    if let Some(k) = t.mids.iter().position(|p| near(*p)) {
                        return Some(Drag::Tail {
                            id: o.id,
                            index,
                            mid: Some(k),
                        });
                    }
                }
            }
            if o.pop == Pop::Part {
                for (index, (c, r)) in o.spots.iter().map(|v| o.spot(v)).enumerate() {
                    for (at, size) in [(add(c, [r, 0.0]), true), (c, false)] {
                        if m.s(at).distance(s) < reach() {
                            return Some(Drag::Spot {
                                id: o.id,
                                index,
                                size,
                            });
                        }
                    }
                }
            }
            if m.s(rot_handle(&o, m.zoom)).distance(s) < reach() {
                return Some(Drag::Rotate { id: o.id });
            }
            if let Some(corner) = o
                .corners()
                .iter()
                .position(|c| m.s(*c).distance(s) < reach())
            {
                return Some(Drag::Resize { orig: o, corner });
            }
        }
        if let Some(frame) = self.common_frame()
            && let Some(corner) = frame
                .poly()
                .iter()
                .position(|c| m.s(*c).distance(s) < reach())
        {
            return Some(Drag::ResizeMany {
                orig: self.picked_objects(),
                frame,
                corner,
            });
        }
        // What is visible under the cursor moves. An object picked in the layer list may lie lower.
        let free =
            |id: &u64| self.page().object(*id).is_some_and(|o| o.hit(p)) && !self.page().fixed(*id);
        let top = self.hit_object(p);
        let id = self
            .object
            .filter(|id| self.held == Some(*id) && free(id))
            .or(top)
            .or(self.object.filter(free));
        // With Shift, on an empty place or an unselected background, dragging selects with a rectangle.
        let Some(id) = id.filter(|id| {
            !shift
                && (self.object == Some(*id)
                    || !self.page().object(*id).is_some_and(|o| o.fills_panel()))
        }) else {
            return Some(Drag::Marquee {
                start: p,
                keep: shift,
            });
        };
        if !self.picked().contains(&id) {
            self.pick_many(vec![id]);
        }
        let mut o = self.page().object(id)?.clone();
        if copy && !o.fills_panel() {
            // The copy follows the cursor, the original stays in place.
            let mut list = self.picked_objects();
            list.retain(|x| !x.fills_panel());
            let at = list.iter().position(|x| x.id == id)?;
            list.swap(0, at);
            self.duplicate_all(&list, 0.0);
            o = self.page().object(self.object?)?.clone();
        }
        let id = o.id;
        if let Kind::Image(i) = &o.kind {
            if i.tile.is_some() {
                return Some(Drag::Tiles {
                    id,
                    start: p,
                    from: i.shift,
                });
            }
            if i.fill {
                let a = self.store.get(&i.asset)?;
                let k = self.page().panel(self.page().owner(id)?)?;
                let area = crate::scene::tilted(k.bbox(), i.turn);
                let r = crate::scene::cover(area, [a.w, a.h], i.focus, i.zoom);
                // Beyond this range the picture already touches the edge, so the move starts from there.
                let half = [
                    (area.w() / 2.0 / r.w()).min(0.5),
                    (area.h() / 2.0 / r.h()).min(0.5),
                ];
                let from = [0, 1].map(|n| i.focus[n].clamp(half[n], 1.0 - half[n]));
                return Some(Drag::Focus {
                    id,
                    start: p,
                    from,
                    half,
                    size: [r.w() * if o.flip { -1.0 } else { 1.0 }, r.h()],
                });
            }
        }
        let rest = self
            .picked_objects()
            .iter()
            .filter(|x| x.id != id && !self.page().fixed(x.id) && !x.fills_panel())
            .map(|x| (x.id, x.pos))
            .collect();
        (!o.fills_panel()).then_some(Drag::Move {
            orig: o,
            rest,
            start: p,
        })
    }

    pub(super) fn continue_drag(&mut self, m: &Map, at: P, delta: P, shift: bool, alt: bool) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let snap = self.snap && !alt;
        let near = 7.0 / m.zoom;
        match &mut drag {
            Drag::Pan => {
                self.view.center = sub(self.view.center, delta);
                self.view.fitted = false;
            }
            Drag::Edge {
                group,
                orig,
                places,
                start,
                normal,
            } => {
                let mut d = dot(sub(at, *start), *normal);
                if snap {
                    d = self.snap_edge(
                        places.as_ref().unwrap_or(orig),
                        group[0].0,
                        *normal,
                        d,
                        near,
                    );
                }
                self.push_edge(orig, places.as_deref(), group, d, self.follow && !shift);
            }
            Drag::Vertex { panel, index, orig } => {
                let Some(k) = orig.iter().find(|k| k.id == *panel) else {
                    return;
                };
                let mut to = k.corners();
                to[*index] = if snap {
                    self.snap_point(at, *panel, &to, near)
                } else {
                    at
                };
                let old = k.nodes();
                // A corner dragged across the opposite side would twist the panel; then nothing changes.
                self.reshape(*panel, orig, &old, &curve::slide(&old, &to), !shift);
            }
            Drag::Shape(r) => self.drag_points(r, at, near, snap, shift, alt),
            Drag::Size { id, orig, corner } => {
                let Some(one) = orig.iter().find(|k| k.id == *id) else {
                    return;
                };
                let b = one.bbox();
                let c = b.poly();
                let (from, fixed) = (c[*corner], c[(*corner + 2) % 4]);
                let mut k = [0, 1].map(|i| (at[i] - fixed[i]) / (from[i] - fixed[i]));
                if !shift {
                    k = [k[0].max(k[1]); 2];
                }
                let k = [k[0].max(10.0 / b.w()), k[1].max(10.0 / b.h())];
                let d = [0, 1].map(|i| (k[i] - 1.0) * (from[i] - fixed[i]));
                self.scale_panel(orig, *id, *corner, d);
            }
            Drag::MovePanel { ids, orig, start } => {
                let mut d = sub(at, *start);
                if shift {
                    if d[0].abs() > d[1].abs() {
                        d[1] = 0.0
                    } else {
                        d[0] = 0.0
                    }
                }
                for id in ids.iter() {
                    if let (Some(o), Some(k)) = (
                        orig.iter().find(|k| k.id == *id),
                        self.page_mut().panel_mut(*id),
                    ) {
                        *k = shift_panel(o, d);
                    }
                }
            }
            Drag::Move { orig, rest, start } => {
                let mut d = sub(at, *start);
                if shift {
                    if d[0].abs() > d[1].abs() {
                        d[1] = 0.0
                    } else {
                        d[0] = 0.0
                    }
                }
                let mut pos = add(orig.pos, d);
                if snap {
                    pos = self.snap_object(orig, pos, near * 0.7);
                }
                if let Some(o) = self.page_mut().object_mut(orig.id) {
                    o.pos = pos;
                }
                let d = sub(pos, orig.pos);
                for (id, from) in rest.iter() {
                    if let Some(o) = self.page_mut().object_mut(*id) {
                        o.pos = add(*from, d);
                    }
                }
            }
            Drag::ResizeMany {
                orig,
                frame,
                corner,
            } => {
                let c = frame.poly();
                let (far, near) = (c[(*corner + 2) % 4], c[*corner]);
                let d = sub(near, far);
                let k = (dot(sub(at, far), d) / dot(d, d)).clamp(0.05, 20.0);
                for o in orig.iter() {
                    let mut n = o.clone();
                    n.scale(k);
                    n.pos = add(far, [(o.pos[0] - far[0]) * k, (o.pos[1] - far[1]) * k]);
                    if let Some(x) = self.page_mut().object_mut(o.id) {
                        *x = n;
                    }
                }
            }
            Drag::Resize { orig, corner } => {
                let l = orig.to_local(at);
                let sx = if matches!(corner, 0 | 3) { -1.0 } else { 1.0 };
                let sy = if matches!(corner, 0 | 1) { -1.0 } else { 1.0 };
                let (w, h) = (orig.size[0], orig.size[1]);
                let mut n = [
                    (l[0] * sx + w / 2.0).max(3.0),
                    (l[1] * sy + h / 2.0).max(3.0),
                ];
                // The thin side of a straight line says nothing about the size: a hair more
                // of it would be many times more.
                let thin = |a: f32, b: f32| {
                    matches!(orig.kind, Kind::Stroke(_)) && a < (b * 0.12).max(1.0) && a < b
                };
                let (flat, tall) = (thin(h, w), thin(w, h));
                let keep = matches!(
                    orig.kind,
                    Kind::Image(_)
                        | Kind::Character(_)
                        | Kind::Solid(_)
                        | Kind::Stroke(_)
                        | Kind::Bubble(_)
                ) != shift;
                if keep {
                    let k = match (flat, tall) {
                        (true, _) => n[0] / w,
                        (_, true) => n[1] / h,
                        _ => (n[0] / w).max(n[1] / h),
                    };
                    n = [w * k, h * k];
                } else if flat {
                    n[1] = h;
                } else if tall {
                    n[0] = w;
                }
                // The opposite corner stays in place.
                let c = orig.to_page([(n[0] - w) / 2.0 * sx, (n[1] - h) / 2.0 * sy]);
                if let Some(o) = self.page_mut().object_mut(orig.id) {
                    let old = orig.size;
                    o.size = n;
                    o.pos = c;
                    match &mut o.kind {
                        Kind::Bubble(b) => {
                            if let Kind::Bubble(ob) = &orig.kind {
                                // Letters grow with the balloon; with Shift or in an empty balloon only the shape changes.
                                if keep && !b.text.text.trim().is_empty() {
                                    b.text.size_pt =
                                        (ob.text.size_pt * n[0] / old[0]).clamp(4.0, 96.0);
                                } else {
                                    b.auto_size = false;
                                }
                                for (t, ot) in b.tails.iter_mut().zip(&ob.tails) {
                                    // The tip of the tail stays where it was pointing.
                                    let by =
                                        [(n[0] - old[0]) / 2.0 * sx, (n[1] - old[1]) / 2.0 * sy];
                                    t.tip = sub(ot.tip, by);
                                    // A tip covered by the growing balloon comes out from under it.
                                    if t.to == 0
                                        && (t.tip[0] / (n[0] / 2.0)).hypot(t.tip[1] / (n[1] / 2.0))
                                            < 1.25
                                    {
                                        t.tip = aim::tail_down(n);
                                    }
                                    t.mids = ot.mids.iter().map(|p| sub(*p, by)).collect();
                                }
                            }
                        }
                        Kind::Text(t) if !t.stretch => refit(o),
                        Kind::Stroke(s) => {
                            if let Kind::Stroke(os) = &orig.kind {
                                s.width =
                                    os.width * if tall { n[1] / old[1] } else { n[0] / old[0] };
                            }
                            if !keep {
                                o.fit_row();
                            }
                        }
                        _ => {}
                    }
                }
            }
            Drag::Rotate { id } => {
                if let Some(o) = self.page_mut().object_mut(*id) {
                    let d = sub(at, o.pos);
                    let a = d[1].atan2(d[0]).to_degrees() + 90.0;
                    let step = if shift { 15.0 } else { 45.0 };
                    let near45 = (a / step).round() * step;
                    o.rot = if shift || (!alt && (a - near45).abs() < 2.5) {
                        near45
                    } else {
                        a
                    };
                    o.rot = (o.rot + 180.0).rem_euclid(360.0) - 180.0;
                }
            }
            Drag::Tail { id, index, mid } => {
                if let Some(o) = self.page_mut().object_mut(*id) {
                    let l = o.to_local(at);
                    if let Kind::Bubble(b) = &mut o.kind
                        && let Some(t) = b.tails.get_mut(*index)
                    {
                        match mid.and_then(|k| t.mids.get_mut(k)) {
                            Some(p) => *p = l,
                            // A tip placed by hand lets go of the character.
                            None => (t.tip, t.to) = (l, 0),
                        }
                    }
                }
            }
            Drag::Node { id, index } => self.drag_node(m, *id, *index, at, false),
            Drag::Wide { id, index } => self.drag_node(m, *id, *index, at, true),
            Drag::Joint { id, joint } => self.drag_joint(*id, *joint, at, alt, shift),
            Drag::Spin { id, start, orig } => {
                let d = [(at[0] - start[0]) * m.zoom, (at[1] - start[1]) * m.zoom];
                if let Kind::Solid(s) = &orig.kind {
                    let mut turn = s.turn;
                    let round = |v: f32| (v + 180.0).rem_euclid(360.0) - 180.0;
                    if shift {
                        // With Shift the figure leans to the side.
                        turn[2] = round(turn[2] + d[0] * 0.5);
                    } else {
                        turn[0] = round(turn[0] + d[0] * 0.6 * if orig.flip { -1.0 } else { 1.0 });
                        turn[1] = round(turn[1] + d[1] * 0.6);
                    }
                    let new = crate::solid::Solid { turn, ..s.clone() };
                    let mut o = (**orig).clone();
                    o.reshape(new);
                    if let Some(x) = self.page_mut().object_mut(*id) {
                        *x = o;
                    }
                }
            }
            Drag::Track { id, index } => {
                if let Some(o) = self.page_mut().object_mut(*id) {
                    let closed = o.track.as_ref().is_some_and(|t| t.closed());
                    let mut pts = o.track_points();
                    if let Some(p) = pts.get_mut(*index) {
                        *p = at;
                    }
                    if closed && *index == 0 {
                        *pts.last_mut().unwrap() = at;
                    }
                    o.set_track_points(&pts);
                }
            }
            Drag::Spot { id, index, size } => {
                if let Some(o) = self.page_mut().object_mut(*id)
                    && let Some(old) = o.spots.get(*index).copied()
                {
                    let new = if *size {
                        [
                            old[0],
                            old[1],
                            (len(sub(at, o.spot(&old).0)) / o.size[1].max(0.1)).clamp(0.02, 1.0),
                        ]
                    } else {
                        let q = o.spot_at(at);
                        [q[0], q[1], old[2]]
                    };
                    o.spots[*index] = new;
                }
            }
            Drag::Tiles { id, start, from } => {
                let d = sub(at, *start);
                if let Some(Kind::Image(i)) = self.page_mut().object_mut(*id).map(|o| &mut o.kind) {
                    // The grid may be turned, the hand is not.
                    let (s, c) = (-i.turn).to_radians().sin_cos();
                    i.shift = add(*from, [d[0] * c - d[1] * s, d[0] * s + d[1] * c]);
                }
            }
            Drag::Focus {
                id,
                start,
                from,
                size,
                half,
            } => {
                let d = sub(at, *start);
                if let Some(Kind::Image(i)) = self.page_mut().object_mut(*id).map(|o| &mut o.kind) {
                    let (s, c) = (-i.turn).to_radians().sin_cos();
                    let d = [d[0] * c - d[1] * s, d[0] * s + d[1] * c];
                    i.focus = [
                        (from[0] - d[0] / size[0]).clamp(half[0], 1.0 - half[0]),
                        (from[1] - d[1] / size[1]).clamp(half[1], 1.0 - half[1]),
                    ];
                }
            }
            Drag::DrawBubble { pts } | Drag::DrawTone { pts } | Drag::DrawLine { pts } => {
                if pts
                    .last()
                    .is_none_or(|l| len(sub(*l, at)) > 1.2 / m.zoom.max(1.0))
                {
                    pts.push(at);
                }
            }
            Drag::Gaze { id } => {
                if let Some(o) = self.page_mut().object_mut(*id) {
                    o.set_row_focus(at);
                }
            }
            Drag::RayCenter { id } => {
                let r = self.tone_rect(*id);
                if let (Some(r), Some(Kind::Tone(t))) =
                    (r, self.page_mut().object_mut(*id).map(|o| &mut o.kind))
                {
                    t.center = [
                        ((at[0] - r.x0) / r.w()).clamp(-0.3, 1.3),
                        ((at[1] - r.y0) / r.h()).clamp(-0.3, 1.3),
                    ];
                }
            }
            Drag::Draw { pts, still, even } => self.draw_on(m, pts, still, even, at),
            Drag::Form { from, pts, sharp } => (*pts, *sharp) = self.form_to(*from, at, shift),
            Drag::Erase { last } => {
                let n = (len(sub(at, *last)) / (self.brush.width / 2.0).max(1.0 / m.zoom))
                    .ceil()
                    .clamp(1.0, 200.0);
                for i in 1..=n as usize {
                    self.erase(m, lerp(*last, at, i as f32 / n));
                }
                *last = at;
            }
            Drag::Axis => self.brush.axis = at,
            Drag::Lean => self.lean_axis(at, shift),
            Drag::Pour => {}
            Drag::Stamp(row) => self.drag_stamps(row, at),
            Drag::Knife { .. } | Drag::NewPanel { .. } | Drag::Marquee { .. } => {}
        }
        self.drag = Some(drag);
    }

    fn finish_drag(&mut self, at: Option<P>, shift: bool, alt: bool) {
        let Some(drag) = self.drag.take() else { return };
        self.before_drag = None;
        match (drag, at) {
            (Drag::Knife { start }, Some(p)) => {
                let end = if alt {
                    p
                } else {
                    geom::straighten(start, p, if shift { 45.0 } else { 5.0 })
                };
                let sizes = self.store.sizes();
                let n = {
                    let cut = self.cut;
                    geom::slice(self.page_mut(), start, end, cut, &|a| sizes.get(a).copied())
                };
                if n == 0 && geom::crosses(self.page(), start, end) {
                    self.say("This would make a panel that is too narrow. Cut a little further from the edge");
                } else if n == 0 {
                    self.say("Drag the knife across a panel, from edge to edge");
                }
                self.panels.clear();
            }
            (Drag::NewPanel { start }, Some(p)) => {
                let r = R::new(
                    start[0].min(p[0]),
                    start[1].min(p[1]),
                    start[0].max(p[0]),
                    start[1].max(p[1]),
                );
                if r.w() > 5.0 && r.h() > 5.0 {
                    let k = Panel::new(geom::shape(self.new_shape, r));
                    self.select_object(None);
                    self.panels = vec![k.id];
                    self.page_mut().panels.push(k);
                    self.tool = PanelTool::Edit;
                }
            }
            (Drag::Stamp(row), _) => self.finish_stamps(&row),
            (Drag::Draw { pts, even, .. }, _) => self.commit_stroke(&pts, even.unwrap_or(false)),
            (Drag::Form { pts, sharp, .. }, _) => self.commit_stroke(&pts, sharp),
            (Drag::Pour, Some(p)) => self.pour_at(p),
            (Drag::DrawTone { pts }, _) => self.tone_on(pts),
            (Drag::DrawLine { pts }, _) => self.use_line(&pts),
            (Drag::DrawBubble { pts }, _) => match bubble::from_drawing(&pts) {
                Some((custom, c, size)) => self.add_drawn_bubble(custom, c, size),
                None => self.say("Outline the balloon in one stroke, for example a circle"),
            },
            (Drag::Move { orig, rest, .. }, _) => {
                let ids: Vec<u64> = std::iter::once(orig.id)
                    .chain(rest.iter().map(|r| r.0))
                    .collect();
                self.settle(&ids);
            }
            (Drag::MovePanel { ids, orig, .. }, Some(p)) if ids.len() == 1 && !alt => {
                self.swap_panels(ids[0], &orig, p)
            }
            (Drag::Marquee { start, keep }, Some(p)) => self.pick_in(
                R::new(
                    start[0].min(p[0]),
                    start[1].min(p[1]),
                    start[0].max(p[0]),
                    start[1].max(p[1]),
                ),
                keep,
            ),
            (Drag::Track { id, .. }, _) => self.line_home(id),
            (
                Drag::Tail {
                    id,
                    index,
                    mid: None,
                },
                Some(p),
            ) => self.pin_tail(id, index, p),
            _ => {}
        }
        aim::fit_strip(self.page_mut());
    }

    /// The rectangle a tone is measured in: the panel or its outlined part.
    fn tone_rect(&self, id: u64) -> Option<R> {
        let k = self.page().panel(self.page().owner(id)?)?;
        match &self.page().object(id)?.kind {
            Kind::Tone(t) if t.area.len() > 2 => Some(geom::bbox(&t.outline(k.bbox()))),
            Kind::Tone(_) => Some(k.bbox()),
            _ => None,
        }
    }

    /// The selected ray effect and its centre on the page.
    /// What the selected crowd looks at or runs from.
    fn gaze_point(&self) -> Option<(u64, P)> {
        let id = (self.object).filter(|_| self.more.is_empty() && self.tab != Tab::Draw)?;
        let o = (self.page().object(id)).filter(|o| !self.page().fixed(o.id))?;
        Some((id, o.row_focus()?))
    }

    fn ray_center(&self) -> Option<(u64, P)> {
        let id = self.object.filter(|_| self.more.is_empty())?;
        let o = self
            .page()
            .object(id)
            .filter(|o| !self.page().fixed(o.id))?;
        let Kind::Tone(t) = &o.kind else { return None };
        let r = self.tone_rect(id).filter(|_| t.kind == ToneKind::Focus)?;
        Some((id, [r.x0 + r.w() * t.center[0], r.y0 + r.h() * t.center[1]]))
    }

    /// A tip dropped on a character attaches to it.
    fn pin_tail(&mut self, id: u64, index: usize, at: P) {
        let who = self
            .page()
            .panels
            .iter()
            .flat_map(|k| k.objects())
            .filter(|o| aim::speaks(o) && o.visible && o.hit(at))
            .last()
            .map(|o| o.id);
        if let (Some(w), Some(Kind::Bubble(b))) =
            (who, self.page_mut().object_mut(id).map(|o| &mut o.kind))
            && let Some(t) = b.tails.get_mut(index)
        {
            t.to = w;
            self.say("Tail pinned to the character");
        }
    }

    /// Something dropped where it cannot be seen stops at the edge of the panel or page.
    pub(super) fn fetch_back(&mut self, id: u64) {
        let page = self.page();
        let Some(o) = page.object(id) else { return };
        let home = page.owner(id).and_then(|k| page.panel(k)).map(|k| k.bbox());
        let r = home
            .filter(|_| o.pop == Pop::None)
            .unwrap_or(page.bleed_rect());
        let b = geom::bbox(&o.corners());
        // At least a quarter stays in view.
        let push = |lo: f32, hi: f32, a: f32, z: f32| {
            let see = ((hi - lo) * 0.25).min((z - a) * 0.5);
            (a + see - hi).max(0.0) + (z - see - lo).min(0.0)
        };
        let d = [push(b.x0, b.x1, r.x0, r.x1), push(b.y0, b.y1, r.y0, r.y1)];
        if d != [0.0, 0.0] {
            if let Some(o) = self.page_mut().object_mut(id) {
                o.pos = add(o.pos, d);
            }
            self.say("It would be invisible outside the panel, so it stopped at the edge");
        }
    }

    /// A panel dropped on another swaps contents with it, and the page layout stays.
    fn swap_panels(&mut self, id: u64, orig: &[Panel], at: P) {
        let Some(a) = orig.iter().position(|k| k.id == id) else {
            return;
        };
        let Some(now) = self.page().panel(id).map(|k| k.bbox()) else {
            return;
        };
        let Some(b) = orig
            .iter()
            .rposition(|k| k.id != id && geom::contains(&k.poly, at))
        else {
            return;
        };
        let (x, y) = (orig[a].bbox(), orig[b].bbox());
        let cover = (now.x1.min(y.x1) - now.x0.max(y.x0)).max(0.0)
            * (now.y1.min(y.y1) - now.y0.max(y.y0)).max(0.0);
        // A small panel laid on a big one is an inset, not a swap.
        if cover < 0.4 * (x.w() * x.h()).max(y.w() * y.h()) || x.intersects(&y) {
            return;
        }
        let mut new = orig.to_vec();
        let (mut p, mut q) = (orig[b].layers.clone(), orig[a].layers.clone());
        p.iter_mut()
            .flat_map(|l| &mut l.objects)
            .for_each(|o| crate::convert::remap(o, y, x));
        q.iter_mut()
            .flat_map(|l| &mut l.objects)
            .for_each(|o| crate::convert::remap(o, x, y));
        (new[a].layers, new[b].layers) = (p, q);
        // The frames stay, and so do the drawings of the stamps on them.
        for i in [a, b] {
            new[i].drop_stamps();
            for l in &orig[i].layers {
                let own = l.objects.iter().filter(|o| o.edge).cloned();
                new[i].layer_mut(&l.name).objects.extend(own);
            }
        }
        (new[a].fill, new[b].fill) = (orig[b].fill, orig[a].fill);
        self.panels = vec![new[b].id];
        self.page_mut().panels = new;
        self.say("The panels swapped their contents. Hold Alt to leave a panel where you drop it");
    }

    /// An object dropped in another panel changes its owner.
    pub(super) fn rehome(&mut self, id: u64) {
        let page = self.page();
        let Some(o) = page.object(id) else { return };
        let (from, to) = (page.owner(id), page.panel_at(o.pos));
        if from == to || to.is_none() {
            return;
        }
        let layer = from
            .and_then(|f| page.panel(f))
            .and_then(|k| {
                k.layers
                    .iter()
                    .find(|l| l.objects.iter().any(|x| x.id == id))
            })
            .map_or_else(
                || {
                    if matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)) {
                        L_TEXT.into()
                    } else {
                        L_COLOR.into()
                    }
                },
                |l| l.name.clone(),
            );
        if let Some(o) = self.page_mut().take_object(id) {
            self.page_mut().insert(to, &layer, o);
        }
    }

    fn snap_edge(&self, orig: &[Panel], e: EdgeRef, n: P, d: f32, near: f32) -> f32 {
        let k = &orig[e.0].corners();
        let m = lerp(k[e.1], k[(e.1 + 1) % k.len()], 0.5);
        let axis = if n[0].abs() > 0.99 {
            0
        } else if n[1].abs() > 0.99 {
            1
        } else {
            return d;
        };
        let page = self.page();
        let (s, b, t) = (page.safe(), page.bleed_rect(), page.trim().center());
        let mut lines = if axis == 0 {
            vec![s.x0, s.x1, b.x0, b.x1, t[0]]
        } else {
            vec![s.y0, s.y1, b.y0, b.y1, t[1]]
        };
        // Snapping to parallel edges of other panels.
        for (i, q) in orig.iter().enumerate() {
            let q = q.corners();
            for j in (0..q.len()).filter(|j| geom::movable(&q, *j)) {
                let (u, v) = (q[j], q[(j + 1) % q.len()]);
                if (i, j) != e && (u[axis] - v[axis]).abs() < 0.01 {
                    lines.push(u[axis]);
                }
            }
        }
        let want = m[axis] + d * n[axis];
        lines
            .into_iter()
            .filter(|l| (l - want).abs() < near)
            .min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs()))
            .map_or(d, |l| (l - m[axis]) * n[axis])
    }

    fn snap_object(&self, o: &Object, pos: P, near: f32) -> P {
        let page = self.page();
        let mut pos = pos;
        let half = if o.rot.abs() < 0.1 {
            [o.size[0] / 2.0, o.size[1] / 2.0]
        } else {
            [0.0, 0.0]
        };
        let frame = page
            .panel_at(pos)
            .and_then(|id| page.panel(id))
            .map_or(page.safe(), |k| k.bbox());
        let c = frame.center();
        for (i, (lo, mid, hi)) in [(frame.x0, c[0], frame.x1), (frame.y0, c[1], frame.y1)]
            .into_iter()
            .enumerate()
        {
            let best = [mid, lo + half[i], hi - half[i]]
                .into_iter()
                .filter(|v| (v - pos[i]).abs() < near)
                .min_by(|a, b| (a - pos[i]).abs().total_cmp(&(b - pos[i]).abs()));
            if let Some(v) = best {
                pos[i] = v;
            }
        }
        pos
    }

    // --------------------------------------------------------------- handles

    fn draw_handles(&self, p: &egui::Painter, m: &Map, ctx: &Context, resp: &egui::Response) {
        let acc = Stroke::new(2.0, SELECT);
        let knob = |s: Pos2| {
            // A white ring keeps the knob visible on any picture.
            p.circle_filled(s, 7.0, Color32::WHITE);
            p.circle_stroke(s, 5.0, Stroke::new(2.0, SELECT));
        };
        let poly = |k: &Panel| -> Vec<Pos2> { k.outline().iter().map(|v| m.s(*v)).collect() };
        for id in &self.panels {
            if let Some(k) = self.page().panel(*id) {
                p.add(Shape::closed_line(
                    poly(k),
                    Stroke::new(4.0, Color32::WHITE),
                ));
                p.add(Shape::closed_line(poly(k), acc));
                if self.layout_mode()
                    && self.panels.len() == 1
                    && !matches!(self.tool, PanelTool::Points | PanelTool::Stamp)
                {
                    if self.framed().is_some() {
                        let c: Vec<Pos2> = k.bbox().poly().iter().map(|v| m.s(*v)).collect();
                        p.add(Shape::closed_line(
                            c.clone(),
                            Stroke::new(1.0, SELECT.gamma_multiply(0.6)),
                        ));
                        c.into_iter().for_each(knob);
                    } else {
                        k.corners().iter().for_each(|v| knob(m.s(*v)));
                    }
                }
            }
        }
        if self.points_mode() {
            self.draw_points(p, m, resp);
        }
        // Highlights the edges that will move together.
        if self.layout_mode() && self.tool == PanelTool::Edit {
            let group = match (&self.drag, resp.hover_pos()) {
                (
                    Some(Drag::Edge {
                        group,
                        places: None,
                        ..
                    }),
                    _,
                ) => group.clone(),
                (None, Some(s)) if self.hit_vertex(m, s).is_none() => {
                    self.hit_edge(m, s)
                        .map_or(vec![], |e| match self.edge_group(e) {
                            (group, None) if self.follow => group,
                            _ => vec![(e, true)],
                        })
                }
                _ => vec![],
            };
            for ((pi, ei), _) in group {
                let v = self.page().panels[pi].nodes();
                let line = (0..=curve::STEPS)
                    .map(|i| m.s(curve::point(&v, ei, i as f32 / curve::STEPS as f32)))
                    .collect();
                p.add(Shape::line(line, Stroke::new(4.0, SELECT)));
            }
        }
        // A thin outline announces what a click will grab.
        if !self.layout_mode()
            && self.tab != Tab::Draw
            && self.drag.is_none()
            && !self.bubble_pen
            && !self.tone_pen
            && self.line_pen.is_none()
            && let Some(o) = resp
                .hover_pos()
                .filter(|_| resp.hovered())
                .and_then(|s| self.hit_object(m.p(s)))
                .filter(|id| !self.picked().contains(id))
                .and_then(|id| self.page().object(id))
        {
            p.add(Shape::closed_line(
                o.corners().iter().map(|v| m.s(*v)).collect(),
                Stroke::new(1.2, GUIDE),
            ));
        }
        self.show_nodes(m, p);
        if let Some(o) = self
            .object
            .and_then(|id| self.page().object(id))
            .filter(|_| self.noded().is_none())
        {
            let part = match (
                &o.kind,
                self.page().owner(o.id).and_then(|k| self.page().panel(k)),
            ) {
                (Kind::Tone(t), Some(k)) if t.area.len() > 2 => t.outline(k.bbox()),
                _ => o.corners().to_vec(),
            };
            let c: Vec<Pos2> = part.iter().map(|v| m.s(*v)).collect();
            let mark = |c: Vec<Pos2>| {
                p.add(Shape::closed_line(
                    c.clone(),
                    Stroke::new(4.0, Color32::WHITE),
                ));
                p.add(Shape::closed_line(c, Stroke::new(1.6, SELECT)));
            };
            mark(c.clone());
            for x in self.more.iter().filter_map(|id| self.page().object(*id)) {
                mark(x.corners().iter().map(|v| m.s(*v)).collect());
            }
            if let Some(f) = self.common_frame() {
                let c: Vec<Pos2> = f.poly().iter().map(|v| m.s(*v)).collect();
                p.add(Shape::closed_line(
                    c.clone(),
                    Stroke::new(1.0, SELECT.gamma_multiply(0.6)),
                ));
                c.into_iter().for_each(knob);
            }
            if let Some((_, c)) = self.gaze_point() {
                let c = m.s(c);
                p.circle_stroke(c, 11.0, Stroke::new(4.0, Color32::WHITE));
                p.circle_stroke(c, 11.0, Stroke::new(2.0, GUIDE));
                p.circle_filled(c, 5.0, GUIDE);
            }
            if let Some((_, c)) = self.ray_center() {
                p.circle_filled(m.s(c), 7.0, GUIDE);
                p.circle_stroke(m.s(c), 7.0, Stroke::new(2.0, Color32::WHITE));
            }
            if !o.fills_panel()
                && !self.page().fixed(o.id)
                && self.tab != Tab::Draw
                && self.more.is_empty()
                && self.posed().is_none()
            {
                if let Kind::Bubble(b) = &o.kind {
                    for t in b.tails.iter().filter(|_| b.shape.has_tail()) {
                        for q in &t.mids {
                            let s = m.s(o.to_page(*q));
                            p.circle_filled(s, 5.0, Color32::WHITE);
                            p.circle_stroke(s, 5.0, Stroke::new(2.0, GUIDE));
                        }
                        let s = m.s(o.to_page(t.tip));
                        p.circle_filled(s, 6.0, GUIDE);
                        p.circle_stroke(s, 6.0, Stroke::new(2.0, Color32::WHITE));
                    }
                }
                if let Some(t) = &o.track {
                    let way = t.way(o.size);
                    let line: Vec<Pos2> = (0..=160)
                        .map(|i| m.s(o.to_page(way.point(way.total() * i as f32 / 160.001))))
                        .collect();
                    p.extend(Shape::dashed_line(&line, Stroke::new(1.5, GUIDE), 5.0, 4.0));
                    for q in o.track_points() {
                        p.circle_filled(m.s(q), 5.0, Color32::WHITE);
                        p.circle_stroke(m.s(q), 5.0, Stroke::new(2.0, GUIDE));
                    }
                }
                if matches!(o.kind, Kind::Solid(_)) {
                    draw_ring(p, spin_ring(m, o, false));
                }
                if o.pop == Pop::Part {
                    for (c, r) in o.spots.iter().map(|v| o.spot(v)) {
                        p.circle_stroke(m.s(c), r * m.zoom, Stroke::new(1.6, GUIDE));
                        p.circle_filled(m.s(c), 6.0, GUIDE);
                        p.circle_stroke(m.s(c), 6.0, Stroke::new(2.0, Color32::WHITE));
                        let edge = m.s(add(c, [r, 0.0]));
                        p.circle_filled(edge, 5.0, Color32::WHITE);
                        p.circle_stroke(edge, 5.0, Stroke::new(2.0, GUIDE));
                    }
                }
                let r = m.s(rot_handle(o, m.zoom));
                p.line_segment(
                    [m.s(o.to_page([0.0, -o.size[1] / 2.0])), r],
                    Stroke::new(1.4, SELECT),
                );
                knob(r);
                c.iter().for_each(|s| knob(*s));
            }
        }
        self.show_joints(m, p);
        let Some(ptr) = resp.interact_pointer_pos().or(resp.hover_pos()) else {
            return;
        };
        let at = m.p(ptr);
        match &self.drag {
            Some(Drag::Knife { start }) => {
                let (shift, alt) = ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
                let end = if alt {
                    at
                } else {
                    geom::straighten(*start, at, if shift { 45.0 } else { 5.0 })
                };
                p.line_segment([m.s(*start), m.s(end)], Stroke::new(2.5, SELECT));
                // Gutter preview: this is how the panels will look after the cut.
                let mut q = self.page().clone();
                if geom::slice(&mut q, *start, end, self.cut, &|_| None) > 0 {
                    for k in &q.panels {
                        p.add(Shape::closed_line(poly(k), Stroke::new(1.5, GUIDE)));
                    }
                }
            }
            Some(Drag::Marquee { start, .. }) => {
                p.rect(
                    egui::Rect::from_two_pos(m.s(*start), ptr),
                    0,
                    Color32::from_rgba_unmultiplied(0, 140, 170, 26),
                    Stroke::new(1.2, GUIDE),
                    StrokeKind::Middle,
                );
            }
            Some(Drag::NewPanel { start }) => {
                let r = egui::Rect::from_two_pos(m.s(*start), ptr);
                p.rect(
                    r,
                    0,
                    SELECT.gamma_multiply(0.12),
                    Stroke::NONE,
                    StrokeKind::Middle,
                );
                let ring = geom::shape(self.new_shape, R::new(r.min.x, r.min.y, r.max.x, r.max.y));
                p.add(Shape::closed_line(
                    ring.iter().map(|q| pos2(q[0], q[1])).collect(),
                    acc,
                ));
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("{:.0} × {:.0} mm", r.width() / m.zoom, r.height() / m.zoom),
                    FontId::proportional(14.0),
                    INK,
                );
            }
            Some(Drag::Draw { pts, .. } | Drag::Form { pts, .. }) => self.show_drawing(m, p, pts),
            Some(Drag::DrawBubble { pts } | Drag::DrawTone { pts }) => {
                let line: Vec<Pos2> = pts.iter().map(|q| m.s(*q)).collect();
                // A dashed line announces how the outline will close.
                p.extend(Shape::dashed_line(
                    &[*line.last().unwrap_or(&ptr), line[0]],
                    Stroke::new(1.5, GUIDE),
                    5.0,
                    4.0,
                ));
                p.add(Shape::line(line, Stroke::new(2.5, INK)));
            }
            Some(Drag::DrawLine { pts }) => {
                p.add(Shape::line(
                    pts.iter().map(|q| m.s(*q)).collect(),
                    Stroke::new(2.5, GUIDE),
                ));
            }
            _ if self.layout_mode() && self.tool == PanelTool::Stamp && resp.hovered() => {
                self.show_stamp(m, p, at)
            }
            _ if self.tab == Tab::Draw && resp.hovered() => {
                if self.thing().is_some() {
                    self.show_thing_size(p, m, ptr);
                } else if matches!(self.brush.tool, Tool::Pen | Tool::Eraser) {
                    p.circle_stroke(
                        ptr,
                        (self.brush.width * m.zoom / 2.0).max(2.0),
                        Stroke::new(1.0, theme::muted()),
                    );
                }
            }
            _ => {}
        }
    }

    // --------------------------------------------------------------- dropping

    fn drops(&mut self, ctx: &Context, resp: &egui::Response, m: &Map, p: &egui::Painter) {
        if resp.dnd_hover_payload::<Drop>().is_some()
            && let Some(s) = ctx.input(|i| i.pointer.hover_pos())
        {
            match self
                .page()
                .panel_at(m.p(s))
                .and_then(|id| self.page().panel(id))
            {
                Some(k) => {
                    let v = k.poly.iter().map(|q| m.s(*q)).collect();
                    p.add(Shape::closed_line(v, Stroke::new(3.0, GUIDE)));
                }
                None => {
                    p.rect_stroke(
                        m.rect(self.page().trim()),
                        0,
                        Stroke::new(3.0, GUIDE),
                        StrokeKind::Outside,
                    );
                }
            }
            p.circle_filled(s, 9.0, SELECT.gamma_multiply(0.5));
        }
        if let Some(d) = resp.dnd_release_payload::<Drop>() {
            let at = ctx.input(|i| i.pointer.interact_pos()).map(|s| m.p(s));
            if let Drop::Stamp(c) = &*d {
                self.stamp_picture = true;
                self.take_stamp(c.clone());
            } else if self.layout_mode() && !matches!(*d, Drop::Layout(_) | Drop::MyLayout(_)) {
                self.tab = Tab::Elements;
            }
            self.accept_drop((*d).clone(), at);
        }
        let files: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !files.is_empty() {
            let at = ctx
                .input(|i| i.pointer.hover_pos())
                .filter(|s| m.rect.contains(*s))
                .map(|s| m.p(s));
            self.import_files(files, at);
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            p.rect_filled(m.rect, 0, Color32::from_rgba_unmultiplied(0, 140, 170, 40));
            p.text(
                m.rect.center(),
                Align2::CENTER_CENTER,
                tr("Drop an image, SVG, font or project"),
                FontId::proportional(22.0),
                INK,
            );
        }
    }

    /// The frame around several selected objects, when all of them may be scaled.
    fn common_frame(&self) -> Option<R> {
        let all = self.picked_objects();
        if all.len() < 2
            || self.tab == Tab::Draw
            || self.layout_mode()
            || all
                .iter()
                .any(|o| self.page().fixed(o.id) || o.fills_panel())
        {
            return None;
        }
        all.iter()
            .map(|o| geom::bbox(&o.corners()))
            .reduce(|a, b| a.union(&b))
    }

    /// The actions used most often, right above the selected thing.
    fn quick_bar(&mut self, ui: &Ui, m: &Map) {
        if self.drag.is_some()
            || self.editing.is_some()
            || self.tab == Tab::Draw
            || self.bubble_pen
            || self.tone_pen
            || self.line_pen.is_some()
            || self.look_for.is_some()
            || self.start
            || self.export.open
            || self.show_webtoon
            || self.show_help
            || self.card.is_some()
        {
            return;
        }
        let all = self.picked_objects();
        if all.is_empty() || self.layout_mode() {
            return self.panel_bar(ui, m);
        }
        let Some(r) = all
            .iter()
            .map(|o| geom::bbox(&o.corners()))
            .reduce(|a, b| a.union(&b))
            .map(|b| m.rect(b))
        else {
            return;
        };
        if !r.intersects(m.rect) {
            return;
        }
        // Over the rotation handle or under the object, unless a face, a balloon or another thing
        // would vanish there; then at the edge of the window.
        let id = egui::Id::unique("quick-bar");
        let size = ui
            .ctx()
            .memory(|k| k.area_rect(id))
            .map_or(egui::vec2(360.0, 38.0), |r| r.size());
        let inside = m.rect.shrink(4.0);
        let x = r.center().x.clamp(
            inside.min.x + size.x / 2.0,
            (inside.max.x - size.x / 2.0).max(inside.min.x + size.x / 2.0),
        );
        let spots = [
            r.min.y - 42.0 - size.y,
            r.max.y + 24.0,
            inside.min.y,
            inside.max.y - size.y,
        ]
        .map(|y| egui::Rect::from_min_size(pos2(x - size.x / 2.0, y), size));
        let best = self.clear_spot(m, &spots, r, inside, |id| all.iter().any(|a| a.id == id));
        let area = egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(spots[best].min)
            .constrain_to(inside);
        let one = if all.len() == 1 {
            Some(all[0].clone())
        } else {
            None
        };
        area.show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(3.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let bare = &mut ui.visuals_mut().widgets.inactive;
                        (bare.weak_bg_fill, bare.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
                        ui.spacing_mut().interact_size.y = 28.0;
                        let free = all.iter().any(|o| !self.page().fixed(o.id));
                        if let Some(o) = &one {
                            self.quick_one(ui, o, inside.width() < 345.0);
                        } else {
                            ui.menu_button(tr("Align"), |ui| {
                                ui.horizontal(|ui| self.align_buttons(ui))
                            });
                            let grouped =
                                all[0].group != 0 && all.iter().all(|o| o.group == all[0].group);
                            if ui
                                .button(if grouped { tr("Ungroup") } else { tr("Group") })
                                .on_hover_text("Ctrl+G")
                                .clicked()
                            {
                                self.regroup();
                            }
                        }
                        // In a narrow place it stays under More.
                        if inside.width() > 470.0
                            && ui.button(tr("Duplicate")).on_hover_text("Ctrl+D").clicked()
                        {
                            self.duplicate_all(&all, 5.0);
                        }
                        ui.menu_button(tr("More"), |ui| self.menu_items(ui))
                            .response
                            .on_hover_text(tr("The same menu as under the right mouse button"));
                        ui.separator();
                        if ui
                            .add_enabled(free, super::widgets::delete_button())
                            .on_hover_text("Delete")
                            .clicked()
                        {
                            self.delete_selection();
                        }
                    });
                });
        });
    }

    /// The first of the places for a bar that covers no face, balloon or other thing worth seeing.
    fn clear_spot(
        &self,
        m: &Map,
        spots: &[egui::Rect],
        r: egui::Rect,
        inside: egui::Rect,
        own: impl Fn(u64) -> bool,
    ) -> usize {
        let mut busy = vec![(r.expand(8.0), 0.3)];
        for o in self
            .page()
            .all_objects()
            .filter(|o| o.visible && !o.fills_panel() && !own(o.id))
        {
            let b = geom::bbox(&o.corners());
            if aim::speaks(o) {
                let f = aim::mouth(o);
                busy.push((
                    m.rect(R::new(
                        f[0] - f[2],
                        f[1] - f[2] * 1.4,
                        f[0] + f[2],
                        f[1] + f[2] * 0.7,
                    )),
                    1.0,
                ));
                busy.push((m.rect(b), 0.15));
            } else {
                busy.push((
                    m.rect(b),
                    if matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)) {
                        1.0
                    } else {
                        0.4
                    },
                ));
            }
        }
        let cost = |i: usize| {
            let s = spots[i];
            let out = if inside.expand(1.0).contains_rect(s) {
                0.0
            } else {
                1e6
            };
            // The usual place wins unless it really covers something.
            let hid: f32 = busy
                .iter()
                .map(|(b, w)| {
                    let c = b.intersect(s);
                    if c.is_positive() { c.area() * w } else { 0.0 }
                })
                .sum();
            out + (hid - s.area() * 0.05).max(0.0)
                + i as f32 * 60.0
                + 8.0 * (r.min.y - s.max.y).max(s.min.y - r.max.y).max(0.0)
        };
        (0..spots.len())
            .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
            .unwrap_or(0)
    }

    /// The same bar for panels.
    fn panel_bar(&mut self, ui: &Ui, m: &Map) {
        if self.panels.is_empty() || self.tool != PanelTool::Edit && self.layout_mode() {
            return;
        }
        let Some(b) = self
            .panels
            .iter()
            .filter_map(|id| self.page().panel(*id))
            .map(|k| k.bbox())
            .reduce(|a, b| a.union(&b))
        else {
            return;
        };
        let r = m.rect(b);
        if !r.intersects(m.rect) {
            return;
        }
        let id = egui::Id::unique("panel-bar");
        let size = ui
            .ctx()
            .memory(|k| k.area_rect(id))
            .map_or(egui::vec2(360.0, 38.0), |r| r.size());
        let inside = m.rect.shrink(4.0);
        let left = inside.min.x
            + if self.layout_mode() {
                MODES + 12.0
            } else {
                0.0
            };
        let x = (r.center().x - size.x / 2.0)
            .min(inside.max.x - size.x)
            .max(left);
        // Above the panel, below it, at the edges of the window, and at last inside the panel.
        let spots = [
            r.min.y - size.y - 14.0,
            r.max.y + 14.0,
            inside.min.y,
            inside.max.y - size.y,
            r.min.y.max(inside.min.y) + 14.0,
        ]
        .map(|y| egui::Rect::from_min_size(pos2(x, y), size));
        let y = spots[self.clear_spot(m, &spots, r, inside, |_| false)]
            .min
            .y;
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(pos2(x, y))
            .constrain_to(inside)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(3.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let bare = &mut ui.visuals_mut().widgets.inactive;
                            (bare.weak_bg_fill, bare.bg_stroke) =
                                (Color32::TRANSPARENT, Stroke::NONE);
                            self.panel_actions(ui);
                        });
                    });
            });
    }

    fn quick_one(&mut self, ui: &mut Ui, o: &Object, tight: bool) {
        match &o.kind {
            Kind::Bubble(_) | Kind::Text(_) => {
                if ui.button(tr("Edit text")).on_hover_text("Enter").clicked() {
                    self.editing = Some(o.id);
                }
                for (n, k) in [("A−", 1.0 / 1.15), ("A+", 1.15)]
                    .into_iter()
                    .filter(|_| !tight)
                {
                    if ui
                        .button(n)
                        .on_hover_text(tr("Smaller or larger letters"))
                        .clicked()
                    {
                        let mut o = o.clone();
                        if let Kind::Bubble(BubbleObj { text, .. })
                        | Kind::Text(TextObj { text, .. }) = &mut o.kind
                        {
                            text.size_pt = (text.size_pt * k).clamp(4.0, 96.0);
                        }
                        self.retext(o);
                    }
                }
            }
            Kind::Character(_) | Kind::Solid(_) if o.is_person() => {
                if ui
                    .button(tr("Face and pose"))
                    .on_hover_text("Enter")
                    .clicked()
                {
                    self.look_for = Some(o.id);
                }
                self.space_buttons(ui, o);
                ui.menu_button(tr("Shot"), |ui| {
                    for (n, s, k) in [
                        (tr("Close-up"), aim::Shot::Face, "1"),
                        (tr("Waist up"), aim::Shot::Bust, "2"),
                        (tr("Whole"), aim::Shot::Whole, "3"),
                    ] {
                        if ui.add(egui::Button::new(n).shortcut_text(k)).clicked() {
                            self.shoot(s);
                            ui.close();
                        }
                    }
                });
            }
            Kind::Solid(_) => self.space_buttons(ui, o),
            Kind::Image(_)
                if ui
                    .button(tr("Replace…"))
                    .on_hover_text(tr("Choose another picture in the left panel"))
                    .clicked() =>
            {
                self.open_tab(Tab::Elements);
                self.swap = true;
            }
            _ => {}
        }
        if !tight
            && matches!(o.kind, Kind::Character(_) | Kind::Image(_) | Kind::Solid(_))
            && ui.button(tr("Mirror")).on_hover_text("H").clicked()
        {
            self.mirror();
        }
    }

    /// Buttons of a figure with joints: posing and the change between flat and 3D.
    fn space_buttons(&mut self, ui: &mut Ui, o: &Object) {
        if !o.has_joints() {
            return;
        }
        let on = self.posed().is_some();
        if ui
            .add(theme::chip(on, tr("Pose by hand").into()))
            .on_hover_text(tr("Shows dots on the arms, legs and head to drag"))
            .clicked()
        {
            self.toggle_posing(o.id);
        }
        match &o.kind {
            Kind::Character(_) => {
                if ui
                    .button("3D")
                    .on_hover_text(tr("The same character as a figure that can be turned"))
                    .clicked()
                {
                    self.change_space(o.id);
                }
            }
            Kind::Solid(s) if s.who.is_some() => {
                // One menu, as the bar has to fit in the narrowest view.
                ui.menu_button(tr("Kind of drawing"), |ui| {
                    for (style, name) in crate::solid::Style::ALL {
                        if ui.selectable_label(s.style == *style, tr(name)).clicked() {
                            let mut new = o.clone();
                            if let Kind::Solid(s) = &mut new.kind {
                                s.style = *style;
                            }
                            self.retext(new);
                            ui.close();
                        }
                    }
                });
            }
            _ => {}
        }
    }

    /// "Deleted", with a button that brings the thing back.
    fn toast_bar(&mut self, ui: &Ui, rect: egui::Rect) {
        let now = ui.input(|i| i.time);
        let Some((text, until, steps)) = &mut self.toast else {
            return;
        };
        if *until < 0.0 {
            *until = now + 7.0;
        }
        // Another change came after it, so the button would undo that one.
        if now > *until || self.undo.len() > *steps + 1 {
            self.toast = None;
            return;
        }
        let text = text.clone();
        ui.ctx().request_repaint_after_secs(0.5);
        let mut back = false;
        egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(rect.center().x, rect.max.y - 14.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(theme::ink())
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(text).color(theme::panel()));
                            back = ui.button(tr("Undo")).on_hover_text("Ctrl+Z").clicked();
                        });
                    });
            });
        if back {
            self.step_history(true);
        }
    }

    /// Editing the text right on the balloon.
    fn inline_editor(&mut self, ui: &Ui, m: &Map) {
        let Some(id) = self.editing else {
            if self.drag.is_none() {
                self.settle_balloon();
            }
            return;
        };
        let Some(o) = self.page().object(id).cloned() else {
            self.editing = None;
            return;
        };
        let r = m.rect(geom::bbox(&o.corners()));
        let mut obj = o;
        let (Kind::Bubble(BubbleObj { text, .. }) | Kind::Text(TextObj { text, .. })) =
            &mut obj.kind
        else {
            self.editing = None;
            return;
        };
        let w = r.width().clamp(300.0, 420.0);
        // The field stands next to the balloon, so the lettering stays visible.
        let y = if r.max.y + 116.0 < m.rect.max.y {
            r.max.y + 10.0
        } else {
            (r.min.y - 112.0).max(m.rect.min.y + 4.0)
        };
        let area = egui::Area::new(egui::Id::unique("edit-on-page"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(r.center().x - w / 2.0, y))
            .constrain_to(m.rect);
        let mut changed = false;
        let mut done = false;
        area.show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let e = ui.add(
                    egui::TextEdit::multiline(&mut text.text)
                        .id_salt(("edit-on-page", id))
                        .align(Align2::LEFT_TOP)
                        .desired_width(w)
                        .desired_rows(2)
                        .font(FontId::proportional(16.0)),
                );
                if !e.has_focus() && !e.lost_focus() {
                    e.request_focus();
                    // Undo in the field goes back only over what is typed now.
                    if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), e.id) {
                        s.clear_undoer();
                        s.store(ui.ctx(), e.id);
                    }
                    self.text_before = text.text.clone();
                    if std::mem::take(&mut self.fresh_text) || i18n::is(&text.text, "Type text") {
                        select_all(ui.ctx(), e.id, &text.text);
                    }
                }
                changed = e.changed();
                ui.horizontal(|ui| {
                    changed |= super::widgets::word_tools(ui, e.id, text);
                    ui.label(
                        egui::RichText::new(tr("Ctrl+Enter ends, Tab goes to the next text"))
                            .size(12.0)
                            .color(theme::muted()),
                    );
                });
                // Clicking a button below the field does not end typing.
                let inside = ui.input(|i| {
                    !i.key_pressed(egui::Key::Escape)
                        && i.pointer
                            .latest_pos()
                            .is_some_and(|p| ui.min_rect().expand(8.0).contains(p))
                });
                // A balloon added this very moment took the focus from the previous one.
                done = e.lost_focus() && !inside && !self.fresh_text;
            });
        });
        if changed {
            self.retext(obj);
        }
        if done {
            self.editing = None;
        }
    }
}

/// Selects the whole field so that the first letter replaces it.
pub fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut s = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let end = egui::text::CCursor::new(text.chars().count());
    s.cursor.set_char_range(Some(egui::text::CCursorRange::two(
        egui::text::CCursor::new(0),
        end,
    )));
    s.store(ctx, id);
}

/// The rotation handle at a fixed screen distance above the object.
/// Whether the cursor is on a corner of the object or on the handle that turns it.
pub(super) fn on_handle(o: &Object, m: &Map, s: Pos2) -> bool {
    o.corners()
        .into_iter()
        .chain([rot_handle(o, m.zoom)])
        .any(|c| m.s(c).distance(s) < reach())
}

/// Where the ring that turns a figure in space lies: in its middle, or while posing under it,
/// beside it when there is no room below.
pub(super) fn spin_ring(m: &Map, o: &Object, posing: bool) -> Pos2 {
    if posing {
        let low = o
            .corners()
            .map(|c| m.s(c).y)
            .into_iter()
            .fold(f32::MIN, f32::max);
        // Never under the bar with buttons or outside the view.
        let room = m.rect.bottom() - 84.0;
        let c = m.s(o.pos);
        if low + 26.0 < room {
            pos2(c.x, low + 26.0)
        } else {
            let right = o
                .corners()
                .map(|c| m.s(c).x)
                .into_iter()
                .fold(f32::MIN, f32::max);
            pos2(
                (right + 26.0).min(m.rect.right() - 20.0),
                c.y.clamp(m.rect.top() + 20.0, room),
            )
        }
    } else {
        m.s(o.pos)
    }
}

pub(super) fn draw_ring(p: &egui::Painter, c: Pos2) {
    p.circle_filled(c, 15.0, Color32::from_white_alpha(200));
    p.circle_stroke(c, 15.0, Stroke::new(2.0, GUIDE));
    for (a, b) in [(1.0, 0.36), (0.36, 1.0)] {
        let ring = (0..=32)
            .map(|i| (i as f32 / 32.0 * std::f32::consts::TAU).sin_cos())
            .map(|(s, k)| c + egui::vec2(k * 13.0 * a, s * 13.0 * b))
            .collect();
        p.add(Shape::line(ring, Stroke::new(1.5, GUIDE)));
    }
}

fn rot_handle(o: &Object, zoom: f32) -> P {
    o.to_page([0.0, -o.size[1] / 2.0 - 24.0 / zoom])
}

#[cfg(test)]
#[path = "canvas_adapt.rs"]
mod adapt;
