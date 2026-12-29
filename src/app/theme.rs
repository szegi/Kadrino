//! Colours, letters and shapes of the window in the light and the dark theme.
use egui::theme::{DefaultStyle, StyleProvider};
use egui::widget_style::{ButtonStyle, StyleArgs, TextEditStyle, WidgetState};
use egui::{Button, Color32, Context, DragValue, Stroke, Theme, vec2};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The page is white in both themes, so the marks on it never change.
pub const INK: Color32 = Color32::from_rgb(35, 31, 32);
pub const SELECT: Color32 = Color32::from_rgb(37, 99, 235);
pub const GUIDE: Color32 = Color32::from_rgb(0, 140, 170);
/// The ground under a picture on a card. Black outlines need it light in both themes.
pub const PAPER: Color32 = Color32::from_rgb(241, 239, 237);
/// Panels of a small drawing of a layout.
pub const PANEL_FILL: Color32 = Color32::from_rgb(251, 230, 224);

/// The class of a filter.
const CHIP: &str = "kadrino::chip";
/// The class of something to write in or choose from.
pub const FIELD: &str = "kadrino::field";

static DARK: AtomicBool = AtomicBool::new(false);
static EDGES: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Light,
    Dark,
    System,
}

impl Look {
    pub const ALL: [(Look, &'static str, &'static str); 3] = [
        (Look::Light, "Light", "light"),
        (Look::Dark, "Dark", "dark"),
        (Look::System, "As the system", "system"),
    ];
}

fn of(dark: bool, light: u32, night: u32) -> Color32 {
    let c = if dark { night } else { light };
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

macro_rules! colours {
    ($($(#[$doc:meta])* $name:ident $light:literal $dark:literal;)*) => {
        $($(#[$doc])* pub fn $name() -> Color32 { of(DARK.load(Relaxed), $light, $dark) })*
    };
}

colours! {
    panel 0xFFFFFF 0x232021;
    /// Around the page.
    desk 0xECEAE8 0x171516;
    /// Buttons and filters at rest.
    card 0xF1EFED 0x312D2E;
    hover 0xE3DFDC 0x413C3D;
    line 0xE2DDD9 0x3B3637;
    /// An outline that carries a meaning, at least 3:1 on a panel.
    edge 0x8A837E 0x857D7A;
    ink 0x231F20 0xF3F0EE;
    muted 0x625B58 0xB5ADA9;
    accent 0xC63D24 0xF0765A;
    on_accent 0xFFFFFF 0x231F20;
    /// The accent as text.
    accent_text 0xAD321C 0xF58C73;
    accent_soft 0xFBE6E0 0x4A2B24;
    /// Deleting, as text. Redder than the accent, which marks a choice.
    danger 0xB0124B 0xFF8FB0;
    /// The ground of a switch.
    track 0xEFECEA 0x171516;
    /// The keyboard is here.
    focus 0x2563EB 0x7CA6FF;
}

/// How bright a card is: in the dark theme it rests a little and lights up under the mouse.
pub fn tint(up: f32) -> Color32 {
    let v = if DARK.load(Relaxed) {
        196.0 + 59.0 * up
    } else {
        255.0
    };
    Color32::from_gray(v as u8)
}

/// Reads which theme is on now; the system can change it at any time.
pub fn follow(ctx: &Context) {
    // Movement stops when the system asks for less of it.
    let time = if CALM.load(Relaxed) { 0.0 } else { 0.18 };
    if ctx.style_of(ctx.theme()).animation_time != time {
        ctx.all_styles_mut(|s| s.animation_time = time);
    }
    DARK.store(ctx.theme() == Theme::Dark, Relaxed);
}

pub fn set(ctx: &Context, look: Look, edges: bool) {
    EDGES.store(edges, Relaxed);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    for (theme, dark) in [(Theme::Light, false), (Theme::Dark, true)] {
        ctx.style_mut_of(theme, |s| style(s, dark));
    }
    ctx.replace_widget_theme::<ButtonStyle>(Buttons);
    ctx.replace_widget_theme::<TextEditStyle>(Fields);
    ctx.set_theme(match look {
        Look::Light => egui::ThemePreference::Light,
        Look::Dark => egui::ThemePreference::Dark,
        Look::System => egui::ThemePreference::System,
    });
}

static CALM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Asks the system once whether windows should move less. A test window never asks.
pub fn ask_about_motion() {
    std::thread::spawn(|| CALM.store(calm().unwrap_or(false), Relaxed));
}

#[cfg(windows)]
fn calm() -> Option<bool> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
    }
    const GET_CLIENT_AREA_ANIMATION: u32 = 0x1042;
    let mut on = 1;
    // SAFETY: this question writes one 32-bit yes or no to the place given, which lives through the call.
    let ok = unsafe { SystemParametersInfoW(GET_CLIENT_AREA_ANIMATION, 0, &mut on, 0) };
    (ok != 0).then_some(on == 0)
}

#[cfg(not(windows))]
fn calm() -> Option<bool> {
    let (cmd, args, yes): (_, &[&str], _) = if cfg!(target_os = "macos") {
        (
            "defaults",
            &["read", "com.apple.universalaccess", "reduceMotion"],
            "1",
        )
    } else {
        (
            "gsettings",
            &["get", "org.gnome.desktop.interface", "enable-animations"],
            "false",
        )
    };
    let out = std::process::Command::new(cmd)
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim() == yes)
}

fn style(s: &mut egui::Style, dark: bool) {
    let was = DARK.swap(dark, Relaxed);
    let v = &mut s.visuals;
    v.panel_fill = panel();
    v.window_fill = panel();
    v.override_text_color = Some(ink());
    v.window_corner_radius = 12.into();
    v.menu_corner_radius = 8.into();
    v.window_stroke = Stroke::new(1.0, line());
    // Shadows fall straight down.
    let deep = if dark { 110 } else { 36 };
    v.window_shadow = egui::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(deep),
    };
    v.popup_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(deep),
    };
    v.selection.bg_fill = accent_soft();
    // The frame of a field being typed in.
    v.selection.stroke = Stroke::new(2.0, focus());
    v.hyperlink_color = accent_text();
    v.handle_shape = egui::style::HandleShape::Circle;
    v.text_edit_bg_color = Some(panel());
    let w = &mut v.widgets;
    for w in [
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
        &mut w.noninteractive,
    ] {
        w.corner_radius = 6.into();
        w.expansion = 0.0;
        w.fg_stroke = Stroke::new(1.5, muted());
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, line());
    // This is also the bar with the title of a window.
    (w.open.weak_bg_fill, w.open.bg_fill) = (card(), hover());
    w.open.bg_stroke = Stroke::new(1.0, edge());
    // These outlines stay only on fields; buttons lose them below.
    w.inactive.bg_stroke = Stroke::new(1.0, edge());
    w.hovered.bg_stroke = Stroke::new(1.0, ink());
    // The focus of the keyboard has this ring.
    w.active.bg_stroke = Stroke::new(2.0, focus());
    w.inactive.weak_bg_fill = card();
    w.hovered.weak_bg_fill = hover();
    w.active.weak_bg_fill = hover();
    // Slider tracks and scroll bars.
    w.inactive.bg_fill = if dark {
        of(true, 0, 0x5A5253)
    } else {
        of(false, 0xD0CAC6, 0)
    };
    w.hovered.bg_fill = edge();
    w.active.bg_fill = edge();
    s.spacing.window_margin = 16.into();
    s.spacing.menu_margin = 8.into();
    s.spacing.item_spacing = vec2(8.0, 8.0);
    s.spacing.button_padding = vec2(10.0, 5.0);
    s.spacing.interact_size.y = 32.0;
    s.spacing.icon_width = 18.0;
    s.spacing.icon_width_inner = 9.0;
    s.spacing.slider_width = 130.0;
    s.spacing.slider_rail_height = 4.0;
    use egui::TextStyle::*;
    for (t, size) in [
        (Small, 12.0),
        (Body, 14.0),
        (Button, 14.0),
        (Heading, 22.0),
        (Monospace, 14.0),
    ] {
        if let Some(f) = s.text_styles.get_mut(&t) {
            f.size = size;
        }
    }
    DARK.store(was, Relaxed);
}

/// A filter: a pill, filled when chosen.
pub fn chip(on: bool, text: egui::WidgetText) -> Button<'static> {
    use egui::class::HasClasses;
    // A colour given to the whole window would win over the one of the style.
    let text: egui::WidgetText = if on {
        egui::RichText::new(text.text()).color(panel()).into()
    } else {
        text
    };
    Button::selectable(on, text)
        .frame_when_inactive(true)
        .with_class(CHIP)
}

/// A thin arrow: to the right when `open` is 0, down when it is 1.
pub fn chevron(p: &egui::Painter, c: egui::Pos2, open: f32, col: Color32) {
    let turn = egui::emath::Rot2::from_angle(open * std::f32::consts::FRAC_PI_2);
    let pts = [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)].map(|v| c + turn * v);
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.6, col)));
}

/// The arrow of a part that folds away.
pub fn fold_icon(ui: &mut egui::Ui, open: f32, r: &egui::Response) {
    chevron(
        ui.painter(),
        r.rect.center(),
        open,
        ui.style().interact(r).fg_stroke.color,
    );
}

/// A list to choose from; it looks like a field.
pub fn combo(id: impl std::hash::Hash + std::fmt::Debug) -> egui::ComboBox<'static> {
    use egui::class::HasClasses;
    egui::ComboBox::from_id_salt(id)
        .with_class(FIELD)
        .icon(|ui, r, v, _| chevron(ui.painter(), r.center(), 1.0, v.fg_stroke.color))
}

/// One line of text stands in the middle of its field.
struct Fields;

impl StyleProvider<TextEditStyle> for Fields {
    fn style(&mut self, a: &StyleArgs<'_>) -> TextEditStyle {
        let mut s: TextEditStyle = DefaultStyle.style(a);
        s.atom_layout.align2 = Some(egui::Align2::LEFT_CENTER);
        s
    }
}

/// Buttons have no outline, fields do, and filters are pills.
struct Buttons;

impl StyleProvider<ButtonStyle> for Buttons {
    fn style(&mut self, a: &StyleArgs<'_>) -> ButtonStyle {
        let mut s: ButtonStyle = DefaultStyle.style(a);
        let on = a.has_class(&Button::CLASS_SELECTED);
        let l = &mut s.atom_layout;
        if a.has_class(CHIP) {
            l.frame.corner_radius = 14.into();
            l.min_size.y = 28.0;
            l.frame.inner_margin.top = 3;
            l.frame.inner_margin.bottom = 3;
            if on {
                l.frame.fill = ink();
            }
        } else if a.has_class(FIELD) || a.has_class(&DragValue::CLASS) {
            l.frame.fill = a.style.visuals.panel_fill;
            return s;
        } else {
            l.frame.corner_radius = 8.into();
            if on {
                l.text_style.color = accent_text();
            }
        }
        if a.state != WidgetState::Active && !EDGES.load(Relaxed) {
            l.frame.stroke.color = Color32::TRANSPARENT;
        }
        s
    }
}
