//! The editor's interface.
mod canvas;
mod dialogs;
mod drawing;
mod heroes;
mod inspector;
#[cfg(test)]
mod monkey;
mod multi;
mod nodes;
mod palette;
mod paste;
mod pattern;
mod points;
mod posing;
#[cfg(feature = "ui-test")]
mod robot;
mod side;
#[cfg(test)]
mod speed;
mod stamps;
mod strip;
mod texts;
pub mod theme;
mod things;
mod widgets;

use crate::aim::{self, tail_down};
use crate::assets::{self, CharSpec};
use crate::bubble;
use crate::draw::{Form, Mirror};
use crate::fit;
use crate::geom::{self, add, sub};
use crate::i18n::{self, Lang, tf, tr};
use crate::layouts;
use crate::library::Library;
use crate::model::*;
use crate::online::{self, Hit};
use crate::render::{Request, Store, Worker};
use crate::storage;
use egui::{Color32, Context, Key, TextureHandle};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub use theme::{GUIDE, INK, Look, PANEL_FILL, PAPER, SELECT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Panels,
    Bubbles,
    Text,
    People,
    Elements,
    Tones,
    Online,
    Draw,
    Script,
    Layers,
}

impl Tab {
    /// The key that opens the tab.
    pub fn key(self) -> Key {
        match self {
            Tab::Panels => Key::K,
            Tab::Bubbles => Key::B,
            Tab::Text => Key::T,
            Tab::People => Key::C,
            Tab::Elements => Key::I,
            Tab::Tones => Key::X,
            Tab::Online => Key::W,
            Tab::Draw => Key::R,
            Tab::Script => Key::S,
            Tab::Layers => Key::L,
        }
    }

    /// Tabs for making things stand at the top of the rail, views of the project at the bottom.
    pub const TOP: [Tab; 7] = [
        Tab::Panels,
        Tab::Bubbles,
        Tab::Text,
        Tab::People,
        Tab::Elements,
        Tab::Tones,
        Tab::Draw,
    ];
    pub const BOTTOM: [Tab; 2] = [Tab::Layers, Tab::Script];

    /// Pictures from the program, from the internet and one's own share a button.
    pub fn button(self) -> Tab {
        if self == Tab::Online {
            Tab::Elements
        } else {
            self
        }
    }

    pub const ALL: [(Tab, &'static str); 10] = [
        (Tab::Panels, "Panels"),
        (Tab::Bubbles, "Balloons"),
        (Tab::Text, "Text"),
        (Tab::People, "Characters"),
        (Tab::Elements, "Pictures"),
        (Tab::Tones, "Effects"),
        (Tab::Online, "Internet"),
        (Tab::Draw, "Draw"),
        (Tab::Script, "Script"),
        (Tab::Layers, "Layers"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTool {
    Edit,
    /// Points and curves on the edges.
    Points,
    Knife,
    /// Shapes pressed on the edges.
    Stamp,
    Add,
}

/// Computing a photo look in the background.
struct PhotoJob {
    id: u64,
    /// The photo before the look was applied.
    from: String,
    want: Photo,
    job: online::Job<Asset>,
}

/// The open pattern or the page.
fn page_of(p: &mut Project, pattern: Option<u64>, page: usize) -> &mut Page {
    match pattern.and_then(|id| p.patterns.iter().position(|x| x.page.id == id)) {
        Some(i) => &mut p.patterns[i].page,
        None => &mut p.pages[page],
    }
}

/// What the cursor carries while dragging from the panel to the canvas.
#[derive(Clone, Debug)]
pub enum Drop {
    Bubble(BubbleShape),
    /// A ready colour set from `BUBBLE_LOOKS`.
    BubbleLook(usize),
    /// A look saved by the person.
    Style(Box<BubbleObj>),
    /// A balloon with tails to two people.
    Duo,
    Text,
    Sfx(usize),
    /// A sound effect style with one's own word.
    OwnSfx(usize, String),
    /// Letters in a ready look or in one of one's own.
    Letters(Box<Letters>),
    /// A ready inscription: a title, a place, the end.
    Inscription(usize),
    Person(CharSpec),
    Elem(usize),
    Solid(Box<crate::solid::Solid>),
    Tone(ToneObj),
    Layout(usize),
    MyLayout(usize),
    Script(usize),
    Library(String),
    Online(Hit),
    /// A stamp put on the page as a picture.
    Stamp(Arc<crate::stamp::Cut>),
}

/// What the line drawn next on the page is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinePen {
    NewText,
    For(u64),
}

pub struct Brush {
    pub width: f32,
    pub color: Rgb,
    pub taper: bool,
    pub nib: Nib,
    pub tool: Tool,
    pub layer: String,
    pub form: Form,
    pub rub: Rub,
    /// The widest break in a line that keeps poured colour in, in mm.
    pub gap: f32,
    pub mirror: Mirror,
    /// The middle of the symmetry on the page and the number of repetitions around it.
    pub axis: P,
    pub times: usize,
    /// How the axis leans, in degrees.
    pub turn: f32,
    /// Lines keep to the perspective grid.
    pub deep: bool,
    /// Drawing with things instead of ink: which ones, how each kind is set and how big it is.
    pub things: bool,
    pub thing: usize,
    pub rows: Vec<(crate::things::Row, f32)>,
    /// The own ones as they are saved.
    pub kept: Vec<(crate::things::Row, f32)>,
    /// Things get smaller towards the top of the page.
    pub far: bool,
    /// The next stroke differs from the last one.
    pub seed: u32,
}

/// Tools of the Draw tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Form,
    Bucket,
    Eraser,
    /// Correcting a drawn line with points.
    Points,
}

/// A file being downloaded, the place it should go to and the work that brings its bytes.
type Download = (Hit, Option<P>, online::Job<(Vec<Vec<u8>>, Hit)>);

/// How much the rubber takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rub {
    Part,
    Crossing,
    Whole,
}

pub struct View {
    /// The page point in the middle of the screen and screen points per millimetre.
    pub center: P,
    pub zoom: f32,
    pub fit: bool,
    /// Where the canvas stands in the window.
    pub rect: egui::Rect,
    /// The same with the place that the right panel takes when something is selected.
    pub full: egui::Rect,
    /// The whole page was shown and nobody has moved the view since.
    pub fitted: bool,
}

/// The three parts of the Internet tab.
#[derive(Clone, Copy, PartialEq)]
pub enum OnlineView {
    Search,
    Library,
    Sources,
}

pub struct OnlineState {
    pub query: online::Query,
    pub results: Vec<Hit>,
    pub searched: String,
    pub more: bool,
    pub job: Option<online::Job<online::Results>>,
    pub error: Option<String>,
    /// Files being downloaded and the place they should go to.
    pub downloads: Vec<Download>,
    /// A failed download that can be tried again.
    pub retry: Option<(Hit, Option<P>)>,
    pub thumbs: Vec<(String, online::Job<Vec<u8>>)>,
    pub failed: std::collections::HashSet<String>,
    /// Licences being read from the pages of pictures: the page and the answer.
    pub checks: Vec<(String, online::Job<Hit>)>,
    pub shown: OnlineView,
    /// Sources turned off by the person.
    pub off: Vec<online::Source>,
    pub filter: String,
}

pub struct ExportState {
    pub open: bool,
    /// Enter in the window means saving.
    pub go: bool,
    /// The place saved to last, for doing it again with one key.
    pub last: Option<PathBuf>,
    pub last_format: usize,
    pub format: usize,
    pub dpi: f32,
    pub bleed: bool,
    /// Spreads printed as two separate pages.
    pub split: bool,
    pub all: bool,
    pub platform: usize,
    pub jpeg: bool,
    pub job: Option<online::Job<(String, PathBuf)>>,
    pub track: Arc<crate::export::Track>,
    pub ink: crate::export::Ink,
    /// The last saved place, to open with one click.
    pub saved: Option<PathBuf>,
    pub cmyk: bool,
    /// Two pages on a sheet, to fold and staple.
    pub booklet: bool,
    pub gray: bool,
    /// A note for the confirmation: what is missing from the saved files.
    pub left: String,
    /// The page shown in the window and its picture with what it was made from.
    pub look: usize,
    pub picture: Option<(Page, crate::export::Ink, TextureHandle)>,
    /// What was just saved, shown in the window until it closes.
    pub done: Option<String>,
    /// How many important notes the check has when the window opens.
    pub notes: usize,
    /// Print profiles: from the system and picked by the person.
    pub profiles: Option<Vec<(String, PathBuf)>>,
    pub profile: usize,
}

pub struct Phone {
    pub open: bool,
    pub scroll: f32,
    pub device: usize,
    pub real_size: bool,
    pub ppi: f32,
    pub calibrate: bool,
    pub worker: Worker,
    pub tex: Option<(TextureHandle, crate::model::Rect, u64)>,
    pub asked: Option<(u64, [i32; 4])>,
}

pub enum AfterSave {
    Nothing,
    /// A choice from the "How do you want to start?" window.
    Start(usize),
    Open,
    /// A project dropped on the window.
    OpenPath(PathBuf),
    Quit,
}

pub struct App {
    pub project: Project,
    /// The last state kept in history; a difference makes a new undo step.
    committed: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    last_change: f64,
    pub store: Arc<Store>,
    pub library: Library,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    autosaved: f64,
    autosave_due: bool,
    recovery: Option<PathBuf>,
    /// A file given at the start that waits for the answer about the recovery copy.
    waiting: Option<PathBuf>,
    /// The copy being written right now.
    copying: Option<std::thread::JoinHandle<()>>,
    ask_save: Option<AfterSave>,
    /// The project's file as this window last saw it.
    seen: Option<(std::time::SystemTime, u64)>,
    /// Somebody else has changed the file that is to be saved.
    ask_over: bool,
    /// The window closes as soon as the running export ends.
    close_later: bool,
    quitting: bool,

    pub page: usize,
    pub tab: Tab,
    pub tool: PanelTool,
    /// The selected point or edge in "Points" mode.
    grip: Option<(u64, points::Grip)>,
    fresh: Option<std::time::Instant>,
    /// A new background goes on top of the old one instead of replacing it.
    stack_bg: bool,
    /// When the arrow keys were last used; a series of presses is one undo step.
    nudged: f64,
    /// The page before trying layouts and right after the last one.
    tried: Option<(Page, Page)>,
    /// Outlines of the panels before the first of the shapes tried in a row, and after the last one.
    /// Neighbouring panels adapt when one changes.
    pub follow: bool,
    /// The shape of the knife and of a new panel.
    pub cut: geom::Cut,
    pub new_shape: &'static str,
    /// The chosen stamp and how it is laid; the size is its width in millimetres.
    stamp: Arc<crate::stamp::Cut>,
    stamp_way: crate::stamp::Way,
    /// Whether the picture of the stamp goes on the page too.
    stamp_drawn: bool,
    /// The stamp goes anywhere on the page as a picture; the edges stay as they are.
    stamp_picture: bool,
    /// The group shown among the stamps in Pictures, or all of them.
    stamp_group: Option<&'static str>,
    stamp_list: stamps::List,
    icons: stamps::Icons,
    stamp_cuts: HashMap<String, Option<Arc<crate::stamp::Cut>>>,
    /// The last drawing laid on paper: the one it was made of, the colour and the result.
    stamp_paper: Option<(String, crate::model::Rgb, Asset)>,
    pub view: View,
    pub panels: Vec<u64>,
    pub object: Option<u64>,
    pub layer: String,
    clipboard: Option<Box<paste::Clip>>,
    system: paste::System,
    /// The keys for pasting were pressed.
    paste_asked: bool,
    /// Where the answer of the window library goes, and for how many frames to wait for it.
    paste_wait: Option<(paste::Place, u32)>,
    /// Where the right button was pressed.
    menu_at: P,
    /// What went into the system clipboard with the copied objects, to tell them from newer content.
    copied: String,
    /// The preview shows shades of grey.
    grey: bool,
    /// Further selected objects; the main one is in `object`.
    pub more: Vec<u64>,
    drag: Option<canvas::Drag>,
    /// The page from before the drag; Escape goes back to it.
    before_drag: Option<Page>,
    /// An object picked in the layer list. It can be moved even when another hides it.
    held: Option<u64>,
    /// The right button hit a place where it opens a menu.
    pub menu: bool,
    /// Whether the cursor stood in a text field in the previous frame.
    typing: bool,
    /// A change of a character's look covers the same characters in the whole comic.
    pub alike: bool,
    /// The balloon lettering chosen last: font, size, capitals, spacing.
    pub last_text: Option<(String, f32, bool, f32)>,
    /// A clicked character replaces the selected one instead of standing next to it.
    pub swap: bool,
    /// Animals in the Characters tab are shown on human bodies.
    pub dressed: bool,
    /// People and animals in the Characters tab are shown and added as black outlines.
    pub bare: bool,
    photo_jobs: Vec<PhotoJob>,
    pub editing: Option<u64>,
    pub focus_text: bool,
    /// The tab from before drawing; Escape goes back to it.
    pub back_tab: Tab,
    /// "Clear outlines" from the View menu.
    pub edges: bool,
    /// The light or the dark window.
    pub look: Look,
    /// Writing on the page starts with all letters selected.
    pub fresh_text: bool,
    /// The text just added; until its writing ends it is one step of the history.
    new_text: Option<u64>,
    /// What the field on the page held when it opened.
    text_before: String,
    typed: f64,
    /// What was just deleted, until when to say it and the length of the history then.
    pub toast: Option<(String, f64, usize)>,
    /// A balloon that chose its place by itself and waits for the end of typing.
    pub settle: Option<(u64, P)>,
    /// Small pictures of objects for the list of layers, with the look they were made from.
    minis: HashMap<u64, (Object, TextureHandle)>,
    panel_minis: HashMap<u64, (Panel, TextureHandle)>,
    /// Panels unfolded in the list of layers.
    opened: std::collections::HashSet<u64>,
    /// Which ready pages the start window shows.
    pub ready: crate::starters::Sort,
    /// The search field of the tab takes the cursor.
    pub find: bool,
    /// The balloon added last, for adding another one like it.
    pub last_bubble: Option<Drop>,
    /// The name typed for a look of a balloon.
    pub look_name: String,
    /// The chosen group of sounds, counted from 1; 0 is all of them.
    pub sounds: usize,
    /// The open part of the Text tab: sounds, letters or inscriptions.
    pub text_part: u8,
    /// The window with faces was open in the previous frame.
    pub look_open: bool,
    /// The character whose window with faces and poses is open.
    pub look_for: Option<u64>,
    pub snap: bool,
    pub guides: bool,
    /// Perspective grid: the vanishing point in page fractions. Only a help on screen.
    pub perspective: bool,
    pub vanish: P,
    pub brush: Brush,

    worker: Worker,
    tex: Option<(TextureHandle, crate::model::Rect, u64)>,
    drawn: Option<Page>,
    asked: Option<[i32; 5]>,
    serial: u64,
    pub render_ms: f32,
    thumbs: HashMap<String, TextureHandle>,
    thumb_budget: u32,

    pub search: String,
    pub mood: Option<&'static str>,
    /// The wanted number of panels in a layout; 0 means any.
    pub how_many: usize,
    /// The word that letter-shaped panels are made from.
    pub word: String,
    /// The field for that word is open and waits for the cursor.
    pub letters: bool,
    pub word_find: bool,
    pub grid: (usize, usize),
    pub person: CharSpec,
    pub person_name: String,
    /// The same for the character on the page.
    pub placed_name: String,
    /// The window with ready pages.
    pub start: bool,
    /// Projects opened lately that still exist; read when the start window opens.
    pub recent: Option<Vec<PathBuf>>,
    pub cat: usize,
    pub script_edit: bool,
    pub pacing: crate::convert::Pacing,
    pub online: OnlineState,
    pub export: ExportState,
    pub phone: Phone,
    pub issues: Option<Vec<crate::export::Issue>>,
    pub show_help: bool,
    /// The next drag on the canvas draws a balloon outline.
    pub texts: texts::Texts,
    pub bubble_pen: bool,
    pub line_pen: Option<LinePen>,
    /// The line corrected with points.
    pub nodes: Option<nodes::Nodes>,
    /// The character whose joints are shown on the page.
    pub posing: Option<u64>,
    /// The hero card being filled in.
    pub card: Option<heroes::Card>,
    /// The pattern without seams shown instead of the page, and the panel to come back to.
    pub pattern: Option<u64>,
    pub pattern_for: Option<u64>,
    /// The axis of symmetry in the comic while a pattern is open.
    axis_before: Option<(P, f32)>,
    /// Thumbnails of the patterns with the look they were made of.
    pattern_pictures: HashMap<u64, (Page, TextureHandle)>,
    /// The picture of a pattern being drawn in the background.
    pattern_work: Option<PatternWork>,
    /// The next outline in the Tones tab marks where the tone goes.
    pub tone_pen: bool,
    /// The name typed when saving one's own layout.
    pub layout_name: String,
    pub strip: strip::Strip,
    pub show_webtoon: bool,
    /// Panels are hidden so that the canvas gets the whole window.
    pub roomy: bool,
    /// Only the left panel is folded; a click on its tab brings it back.
    pub folded: bool,
    /// The settings of the page show when nothing is selected.
    pub page_open: bool,
    /// Asked for now, also in a window too small to show it by itself.
    pub page_asked: bool,
    /// A face or a pose under the mouse: what the character wears and what the page shows for a moment.
    pub try_on: Option<(CharSpec, CharSpec)>,
    /// Commands chosen lately in the palette, the last one first.
    pub lately: Vec<&'static str>,
    /// The tool from the previous frame and a sentence about a new one, with the time it ends.
    was_tool: PanelTool,
    /// What was selected when the canvas last made room for it.
    was_picked: Option<u64>,
    /// The words typed in the window with all commands.
    pub palette: Option<palette::Palette>,
    tip: Option<(&'static str, f64)>,
    /// Number of panels per episode when splitting a strip.
    pub per_episode: usize,
    /// The interface size saved last.
    ui_size: f32,
    ui_shown: f32,
    status: (String, f64, bool),
    /// The message is about something already finished, so the next action clears it.
    status_old: bool,
    #[cfg(feature = "ui-test")]
    robot: Option<robot::Robot>,
}

impl App {
    pub fn new(ctx: &Context, open: Option<PathBuf>) -> Self {
        let edges = storage::data_dir().is_some_and(|d| d.join("outlines.txt").exists());
        let look = storage::read_look();
        theme::set(ctx, look, edges);
        letters_of_window(ctx);
        let ui_size = storage::data_dir()
            .and_then(|d| std::fs::read_to_string(d.join("ui-scale.txt")).ok())
            .and_then(|s| s.trim().parse().ok())
            .filter(|z| (0.7..=2.0).contains(z))
            .unwrap_or(1.0);
        ctx.set_zoom_factor(ui_size);
        let store = Arc::new(Store::default());
        storage::rename_old_files();
        let mut library = Library::open();
        let own_brushes = library.brushes(&store);
        let wake = |c: Context| move || c.request_repaint();
        i18n::set(storage::read_lang().unwrap_or(Lang::English));
        let project = Project::new(tr("My comic"));
        let mut a = App {
            committed: project.clone(),
            project,
            undo: vec![],
            redo: vec![],
            last_change: 0.0,
            library,
            path: None,
            dirty: false,
            autosaved: 0.0,
            autosave_due: false,
            recovery: storage::autosave_path().filter(|p| p.exists()),
            waiting: None,
            copying: None,
            ask_save: None,
            seen: None,
            ask_over: false,
            close_later: false,
            quitting: false,
            page: 0,
            tab: Tab::Panels,
            tool: PanelTool::Edit,
            grip: None,
            fresh: None,
            stack_bg: false,
            nudged: -9.0,
            tried: None,
            follow: storage::read_follow(),
            cut: geom::Cut::Straight,
            new_shape: geom::SHAPES[0],
            stamp: Arc::new(crate::stamp::Cut::built_in(crate::stamp::STAMPS[0])),
            stamp_way: crate::stamp::Way::plain(16.0, false),
            stamp_drawn: true,
            stamp_picture: false,
            stamp_group: None,
            stamp_list: stamps::List::Shapes,
            icons: Default::default(),
            stamp_cuts: HashMap::new(),
            stamp_paper: None,
            view: View {
                center: [105.0, 148.0],
                zoom: 2.0,
                fit: true,
                rect: egui::Rect::ZERO,
                full: egui::Rect::ZERO,
                fitted: true,
            },
            panels: vec![],
            object: None,
            layer: L_INK.into(),
            clipboard: None,
            system: Default::default(),
            paste_asked: false,
            paste_wait: None,
            menu_at: [0.0; 2],
            copied: String::new(),
            grey: false,
            more: vec![],
            drag: None,
            before_drag: None,
            held: None,
            swap: false,
            dressed: false,
            bare: false,
            typing: false,
            menu: false,
            alike: false,
            last_text: None,
            photo_jobs: vec![],
            editing: None,
            focus_text: false,
            back_tab: Tab::Elements,
            edges,
            look,
            fresh_text: false,
            new_text: None,
            text_before: String::new(),
            typed: 0.0,
            toast: None,
            settle: None,
            minis: HashMap::new(),
            panel_minis: HashMap::new(),
            opened: Default::default(),
            ready: crate::starters::Sort::Comic,
            find: false,
            last_bubble: None,
            look_name: String::new(),
            sounds: 0,
            text_part: 0,
            look_open: false,
            look_for: None,
            snap: true,
            guides: true,
            perspective: false,
            vanish: [0.5, 0.35],
            brush: Brush {
                width: 1.6,
                color: BLACK,
                taper: true,
                nib: Nib::Pen,
                tool: Tool::Pen,
                layer: L_INK.into(),
                form: Form::Line,
                rub: Rub::Part,
                gap: 2.0,
                mirror: Mirror::None,
                axis: [0.0; 2],
                times: 6,
                turn: 0.0,
                deep: true,
                things: false,
                thing: 0,
                rows: crate::things::What::ALL
                    .iter()
                    .map(|w| (crate::things::Row::new(w.0), w.0.size()))
                    .chain(own_brushes.iter().cloned())
                    .collect(),
                kept: own_brushes,
                far: false,
                seed: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |t| t.subsec_nanos()),
            },
            worker: Worker::new(store.clone(), wake(ctx.clone())),
            tex: None,
            drawn: None,
            asked: None,
            serial: 0,
            render_ms: 0.0,
            thumbs: HashMap::new(),
            thumb_budget: 0,
            search: String::new(),
            mood: None,
            how_many: 0,
            word: String::new(),
            letters: false,
            word_find: false,
            grid: (3, 2),
            person: assets::cast()[0].1.clone(),
            person_name: String::new(),
            placed_name: String::new(),
            start: open.is_none(),
            recent: None,
            cat: 0,
            script_edit: true,
            pacing: Default::default(),
            online: OnlineState {
                retry: None,
                query: online::Query {
                    text: String::new(),
                    source: online::Source::Commons,
                    media: online::Media::Any,
                    look: online::Look::Any,
                    public_domain: false,
                    page: 0,
                },
                results: vec![],
                searched: String::new(),
                more: false,
                job: None,
                error: None,
                downloads: vec![],
                thumbs: vec![],
                checks: vec![],
                failed: Default::default(),
                shown: OnlineView::Search,
                off: storage::read_sources_off(),
                filter: String::new(),
            },
            export: ExportState {
                look: 0,
                picture: None,
                done: None,
                open: false,
                go: false,
                last: None,
                last_format: 3,
                format: 3,
                ink: crate::export::Ink::Color,
                dpi: 300.0,
                notes: 0,
                left: String::new(),
                bleed: false,
                split: true,
                all: true,
                platform: 0,
                jpeg: true,
                job: None,
                track: Default::default(),
                saved: None,
                cmyk: false,
                booklet: false,
                gray: false,
                profiles: None,
                profile: 0,
            },
            phone: Phone {
                open: false,
                scroll: 0.0,
                device: 0,
                real_size: false,
                ppi: 0.0,
                calibrate: false,
                worker: Worker::new(store.clone(), wake(ctx.clone())),
                tex: None,
                asked: None,
            },
            issues: None,
            show_help: false,
            texts: Default::default(),
            bubble_pen: false,
            line_pen: None,
            nodes: None,
            posing: None,
            card: None,
            pattern: None,
            pattern_for: None,
            axis_before: None,
            pattern_pictures: HashMap::new(),
            pattern_work: None,
            tone_pen: false,
            layout_name: String::new(),
            roomy: false,
            folded: false,
            page_open: !storage::read_more().contains(inspector::NO_PAGE_PANEL),
            page_asked: false,
            try_on: None,
            lately: vec![],
            was_tool: PanelTool::Edit,
            was_picked: None,
            palette: None,
            tip: None,
            per_episode: 20,
            ui_size,
            ui_shown: ui_size,
            strip: strip::Strip::new(Worker::new(store.clone(), wake(ctx.clone()))),
            show_webtoon: false,
            status: (String::new(), 0.0, false),
            status_old: true,
            store,
            #[cfg(feature = "ui-test")]
            robot: robot::Robot::from_env(),
        };
        storage::read_export(&mut a.export);
        #[cfg(feature = "ui-test")]
        if a.robot.is_some() {
            a.start = false;
        }
        if let Some(p) = a.library.damaged.first() {
            let p = p.display().to_string();
            a.fail(tf(
                "A part of your library could not be read. The rest works, and a copy of the damaged file is here: {}",
                &[&p],
            ));
        }
        if let Some(e) = a.library.held.take() {
            a.fail(e);
        }
        match open {
            // Opening a file would throw away the copy left by a crash, so the question about it comes first.
            Some(p) if a.recovery.is_some() => a.waiting = Some(p),
            Some(p) => a.open_path(p),
            None => {}
        }
        a
    }

    pub fn page(&self) -> &Page {
        self.pattern_page()
            .unwrap_or(&self.project.pages[self.page])
    }
    pub fn page_mut(&mut self) -> &mut Page {
        page_of(&mut self.project, self.pattern, self.page)
    }
    /// The page as it is drawn: with its number, or the open pattern.
    pub(crate) fn shown_page(&self) -> Page {
        self.pattern_page()
            .cloned()
            .unwrap_or_else(|| crate::numbers::shown(&self.project, self.page))
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.status = (tr(&s.into()).into(), 5.0, false);
        self.status_old = false;
    }
    pub fn fail(&mut self, s: impl Into<String>) {
        self.status = (tr(&s.into()).into(), 9.0, true);
        self.status_old = false;
    }

    pub fn select_object(&mut self, id: Option<u64>) {
        if self.object != id {
            self.editing = None;
        }
        self.object = id;
        self.more.clear();
        if id.is_some() {
            self.panels.clear();
        }
    }

    pub fn go_to(&mut self, page: usize) {
        self.leave_pattern();
        self.page = page.min(self.project.pages.len() - 1);
        self.panels.clear();
        self.select_object(None);
        self.view.fit = true;
        self.phone.scroll = 0.0;
    }

    // ---------------------------------------------------- project and files

    fn reset(&mut self, mut p: Project, path: Option<PathBuf>) {
        p.pages.iter_mut().for_each(sync_fills);
        self.committed = p.clone();
        self.project = p;
        self.seen = path.as_deref().and_then(storage::stamp);
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        // The next project must not be exported over the files of this one.
        self.export.last = None;
        self.dirty = false;
        self.script_edit = self.project.script.trim().is_empty();
        self.issues = None;
        // In a finished comic the first click should select a character, not a panel.
        let used = self.project.pages.iter().any(|p| {
            !p.objects.is_empty() || p.panels.iter().any(|k| k.objects().next().is_some())
        });
        self.tab = if used { Tab::Bubbles } else { Tab::Panels };
        self.go_to(0);
    }

    pub fn open_path(&mut self, p: PathBuf) {
        match storage::load(&p, &self.store) {
            Ok(q) => {
                self.drop_autosave();
                let lost = q
                    .used_assets()
                    .iter()
                    .filter(|id| self.store.get(id).is_none())
                    .count();
                self.say(tf("Opened {}", &[&p.display()]));
                self.note_recent(&p, &q);
                self.reset(q, Some(p));
                if lost > 0 {
                    self.fail(tf(
                        "Images missing from the project: {lost}. Everything else is intact",
                        &[&lost],
                    ));
                }
            }
            Err(e) => {
                self.recent = None;
                self.fail(tf(
                    "Could not open the project: {e:#}",
                    &[&format!("{:#}", e)],
                ));
            }
        }
    }

    /// Puts a project on the list in the start window, with a small picture of its first page.
    fn note_recent(&mut self, path: &std::path::Path, p: &Project) {
        let small = p.pages.first().and_then(|q| {
            let r = q.trim();
            let r = crate::model::Rect::new(r.x0, r.y0, r.x1, r.y1.min(r.x0 + r.w() * 1.5));
            self.store
                .render(q, r, 360.0 / r.w().max(r.h()), false)
                .ok()
        });
        // The list is only a help, so an error on the way must not disturb saving.
        let _ = storage::note_recent(
            path,
            small.as_ref().and_then(|s| s.encode_png().ok()).as_deref(),
        );
        self.recent = None;
        self.thumbs.retain(|k, _| !k.starts_with("recent "));
    }

    pub fn recent_thumb(&mut self, ctx: &Context, path: &std::path::Path) -> Option<TextureHandle> {
        let key = format!("recent {}", path.display());
        if let Some(t) = self.thumbs.get(&key) {
            return Some(t.clone());
        }
        let im = image::load_from_memory(&std::fs::read(storage::recent_picture(path)?).ok()?)
            .ok()?
            .to_rgba8();
        let c = egui::ColorImage::from_rgba_unmultiplied(
            [im.width() as usize, im.height() as usize],
            &im,
        );
        let t = ctx.load_texture(&key, c, Default::default());
        self.thumbs.insert(key, t.clone());
        Some(t)
    }

    /// The interface size stays for the next run.
    fn keep_ui_size(&mut self, ctx: &Context) {
        let z = ctx.zoom_factor();
        // Larger than this, the buttons at the edges would leave the window.
        let window = ctx.content_rect().size() * z;
        let most = ((window.x / 1090.0).min(window.y / 640.0) * 20.0).floor() / 20.0;
        let most = most.clamp(1.0, 2.0);
        let chosen = if z == self.ui_shown {
            self.ui_size
        } else {
            z.clamp(0.7, most)
        };
        if z > most && z > self.ui_shown {
            self.say("This is the largest size that fits in this window");
        }
        // A window made smaller for a moment does not forget the chosen size.
        let ok = chosen.min(most);
        if ok != z {
            ctx.set_zoom_factor(ok);
        }
        if ok != self.ui_shown {
            self.view.fit |= self.view.fitted;
            self.ui_shown = ok;
        }
        let ok = chosen;
        if ok != self.ui_size {
            self.ui_size = ok;
            if let Some(d) = storage::data_dir() {
                let _ = std::fs::create_dir_all(&d)
                    .and_then(|_| std::fs::write(d.join("ui-scale.txt"), ok.to_string()));
            }
        }
    }

    /// Outlines around every control, for those who need stronger contrast.
    pub fn set_edges(&mut self, ctx: &Context, on: bool) {
        self.edges = on;
        theme::set(ctx, self.look, on);
        if let Some(d) = storage::data_dir() {
            let f = d.join("outlines.txt");
            let _ = if on {
                std::fs::create_dir_all(&d).and_then(|_| std::fs::write(f, "on"))
            } else {
                std::fs::remove_file(f)
            };
        }
    }

    pub fn set_look(&mut self, ctx: &Context, look: Look) {
        self.look = look;
        theme::set(ctx, look, self.edges);
        if let Err(e) = storage::write_look(look) {
            self.fail(format!("{e:#}"));
        }
    }

    fn pick_open(&mut self) {
        if let Some(p) = ask(|| {
            rfd::FileDialog::new()
                .add_filter(tr("Kadrino project"), &["comic"])
                .pick_file()
        }) {
            self.open_path(p);
        }
    }

    pub fn save(&mut self, ask_path: bool) -> bool {
        let path = match (&self.path, ask_path) {
            (Some(p), false) => p.clone(),
            _ => {
                let name = format!("{}.comic", file_name(&self.project.name));
                let Some(p) = ask(|| {
                    rfd::FileDialog::new()
                        .add_filter(tr("Kadrino project"), &["comic"])
                        .set_file_name(name)
                        .save_file()
                }) else {
                    return false;
                };
                if p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("comic"))
                {
                    p
                } else {
                    // The system window asked about another name, so nothing is overwritten silently.
                    let mut q = p.into_os_string();
                    q.push(".comic");
                    if std::path::Path::new(&q).exists() {
                        self.fail(tf(
                            "The file {} already exists. Choose another name",
                            &[&q.to_string_lossy()],
                        ));
                        return false;
                    }
                    q.into()
                }
            }
        };
        if !ask_path
            && self.path.as_ref() == Some(&path)
            && let Some(now) = storage::stamp(&path)
            && self.seen != Some(now)
        {
            self.ask_over = true;
            return false;
        }
        // A project that nobody has named takes the name of its file, also a new file later.
        let old = self.project.name.clone();
        if (["My comic", "My webtoon"]
            .iter()
            .any(|n| crate::i18n::is(&old, n))
            || self
                .path
                .as_ref()
                .and_then(|p| p.file_stem())
                .is_some_and(|n| n.to_string_lossy() == old))
            && let Some(name) = path.file_stem().map(|n| n.to_string_lossy().into_owned())
        {
            let clean = self.project == self.committed;
            // Undo must not bring the old name back.
            for p in self
                .undo
                .iter_mut()
                .chain(&mut self.redo)
                .filter(|p| p.name == old)
            {
                p.name = name.clone();
            }
            self.project.name = name;
            if clean {
                self.committed.name = self.project.name.clone();
            }
        }
        self.refresh_pattern();
        // What was typed a moment ago is saved too, so it is a finished step.
        if self.project != self.committed {
            self.commit();
        }
        match storage::save(&path, &self.project, &self.store) {
            Ok(()) => {
                self.say(tf("Saved {}", &[&path.display()]));
                self.note_recent(&path, &self.project.clone());
                self.seen = storage::stamp(&path);
                self.path = Some(path);
                self.dirty = false;
                self.drop_autosave();
                true
            }
            Err(e) => {
                self.fail(format!("{e:#}"));
                false
            }
        }
    }

    fn drop_autosave(&mut self) {
        self.autosave_due = false;
        // A copy still being written would come back after deleting it.
        if let Some(t) = self.copying.take() {
            let _ = t.join();
        }
        if let Some(p) = storage::autosave_path() {
            let _ = std::fs::remove_file(p);
        }
    }

    /// Also a change so fresh that it is not a step of the history yet.
    pub fn unsaved(&self) -> bool {
        self.dirty || self.project != self.committed
    }

    /// Does the action, but asks first when there are unsaved changes.
    pub fn leave(&mut self, then: AfterSave) {
        self.keep_open_card();
        if self.unsaved() {
            self.ask_save = Some(then);
        } else {
            self.finish_leave(then);
        }
    }

    fn finish_leave(&mut self, then: AfterSave) {
        // The backup goes away only when the work is really being abandoned.
        match then {
            AfterSave::Nothing => {}
            AfterSave::Start(n) => self.begin_with(n),
            AfterSave::Open => self.pick_open(),
            AfterSave::OpenPath(p) => self.open_path(p),
            AfterSave::Quit => {
                self.drop_autosave();
                self.dirty = false;
                self.committed = self.project.clone();
                self.quitting = true;
            }
        }
    }

    // -------------------------------------------------------------- history

    fn track_changes(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if self.project == self.committed {
            self.last_change = now;
            self.status_old = true;
            return;
        }
        let busy = ctx.input(|i| i.pointer.any_down()) || self.drag.is_some();
        if self.editing.is_some() && self.editing == self.new_text {
            // Adding a text and writing it is one step, however long the writing takes.
            (self.dirty, self.autosave_due) = (true, true);
            return;
        }
        // Typing is merged into one undo step, until a longer rest.
        if ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
                )
            })
        }) {
            self.typed = now;
        }
        let typing = (ctx.egui_wants_keyboard_input()
            && now - self.last_change.max(self.typed) < 1.2)
            || now - self.nudged < 0.6;
        if busy || typing {
            ctx.request_repaint_after_secs(0.3);
            return;
        }
        self.commit();
        self.last_change = now;
    }

    /// Closes the changes made so far into one step of the history.
    fn commit(&mut self) {
        let old = std::mem::replace(&mut self.committed, self.project.clone());
        self.undo.push(old);
        if std::mem::replace(&mut self.status_old, true) {
            self.status.0.clear();
        }
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.autosave_due = true;
    }

    pub fn step_history(&mut self, back: bool) {
        if back && !self.photo_jobs.is_empty() {
            self.photo_jobs.clear();
            return self.say("Photo change cancelled");
        }
        // A change not committed yet must be undoable too.
        if self.project != self.committed {
            self.undo
                .push(std::mem::replace(&mut self.committed, self.project.clone()));
            self.redo.clear();
        }
        let was = (self.page().id, self.page().w, self.page().h);
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(p) = from.pop() else { return };
        // A change on another page: go there so that it can be seen.
        let same = |i: usize| p.pages.get(i) == self.project.pages.get(i);
        let place = if same(self.page) {
            (0..p.pages.len().max(self.project.pages.len())).find(|&i| !same(i))
        } else {
            None
        };
        // Pictures of patterns are not steps of their own, so they are made again for the drawing that came back.
        let drawn: Vec<u64> = p
            .patterns
            .iter()
            .filter(|x| self.pattern == Some(x.page.id) || !self.project.patterns.contains(x))
            .map(|x| x.page.id)
            .collect();
        // A pattern changed while the comic is shown: without a word it would change out of sight.
        let hidden = self.pattern.is_none() && place.is_none() && same(self.page);
        let hidden = p
            .patterns
            .iter()
            .chain(&self.project.patterns)
            .filter(|_| hidden)
            .find(|x| !p.patterns.contains(x) || !self.project.patterns.contains(x))
            .map(|x| x.page.name.clone());
        to.push(std::mem::replace(&mut self.project, p.clone()));
        self.committed = p;
        self.dirty = true;
        self.autosave_due = true;
        self.drag = None;
        self.editing = None;
        self.settle = None;
        // The held point may be gone now, and its number would mean another one.
        self.grip = None;
        self.toast = None;
        // A message about the change just undone would no longer be true.
        self.status.0.clear();
        self.page = self.page.min(self.project.pages.len() - 1);
        if place.is_some() {
            self.shut_pattern();
        }
        if self.pattern.is_none() {
            self.redraw_patterns(&drawn);
        }
        if let Some(i) = place {
            self.go_to(i);
            self.say(tf(
                "{} a change on page {}",
                &[
                    &(if back { tr("Undid") } else { tr("Redid") }),
                    &(self.page + 1),
                ],
            ));
        }
        if let Some(name) = hidden {
            self.say(tf(
                "{} a change in the pattern {}",
                &[&(if back { tr("Undid") } else { tr("Redid") }), &name],
            ));
        }
        self.view.fit |= was != (self.page().id, self.page().w, self.page().h);
        if self.pattern.is_some() {
            self.pattern = self.pattern_page().map(|p| p.id);
            self.nodes = None;
            return self.select_object(None);
        }
        // What came back is selected, so that it can be moved or deleted again at once.
        let page = &self.project.pages[self.page];
        let old = if back {
            self.redo.last()
        } else {
            self.undo.last()
        }
        .and_then(|p| p.pages.iter().find(|p| p.id == page.id));
        let panels: Vec<u64> = old.map_or(vec![], |old| {
            page.panels
                .iter()
                .map(|k| k.id)
                .filter(|id| old.panel(*id).is_none())
                .collect()
        });
        if !panels.is_empty() && old.is_some_and(|old| page.panels.len() > old.panels.len()) {
            self.select_object(None);
            self.panels = panels;
            return;
        }
        let new: Vec<u64> = old.map_or(vec![], |old| {
            page.all_objects()
                .filter(|o| !o.fills_panel() && old.object(o.id).is_none())
                .map(|o| o.id)
                .collect()
        });
        if (1..=20).contains(&new.len()) {
            return self.pick_many(new);
        }
        self.panels.retain(|id| page.panel(*id).is_some());
        self.more.retain(|id| page.object(*id).is_some());
        self.object = self
            .object
            .filter(|id| page.object(*id).is_some())
            .or_else(|| self.more.pop());
    }

    fn autosave(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let left = 15.0 - (now - self.autosaved);
        if self.autosave_due && left > 0.0 {
            // An idle window is not drawn, so it has to wake up for the copy.
            ctx.request_repaint_after_secs(left as f32 + 0.1);
        } else if self.autosave_due
            && self.drag.is_none()
            && self.copying.as_ref().is_none_or(|t| t.is_finished())
        {
            self.autosaved = now;
            self.autosave_due = false;
            if let Some(p) = storage::autosave_path() {
                let (project, store) = (self.project.clone(), self.store.clone());
                self.copying = Some(std::thread::spawn(move || {
                    if let Err(e) = storage::save(&p, &project, &store) {
                        eprintln!("Autosave: {e:#}");
                    }
                }));
            }
        }
    }

    // ------------------------------------------------------- adding content

    /// The panel a new element goes to.
    pub fn target(&self, at: Option<P>) -> Option<u64> {
        let p = self.page();
        match at {
            Some(x) => p.panel_at(x),
            None => self
                .panels
                .first()
                .copied()
                .filter(|id| p.panel(*id).is_some())
                .or_else(|| self.object.and_then(|o| p.owner(o)))
                .or_else(|| p.panel_at(self.view.center))
                .or_else(|| p.panels.first().map(|k| k.id)),
        }
    }

    fn spot(&self, panel: Option<u64>, at: Option<P>) -> P {
        at.unwrap_or_else(|| match panel.and_then(|id| self.page().panel(id)) {
            Some(k) => {
                let c = geom::centroid(&k.poly);
                // On a spread the middle of a panel falls into the spine, so new things land beside the fold.
                let on_fold = self.page().spread && (c[0] - self.page().w / 2.0).abs() < 15.0;
                if on_fold {
                    [c[0] - k.bbox().w() / 4.0, c[1]]
                } else {
                    c
                }
            }
            None => self.view.center,
        })
    }

    fn room(&self, panel: Option<u64>) -> P {
        let r = panel
            .and_then(|id| self.page().panel(id))
            .map_or(self.page().safe(), |k| k.bbox());
        [r.w(), r.h()]
    }

    /// Puts the object back after a text change. A growing balloon stays inside the panel and page if it was inside before.
    pub fn retext(&mut self, mut new: Object) {
        let Some(old) = self.page().object(new.id).cloned() else {
            return;
        };
        if let (Kind::Text(a), Kind::Text(b)) = (&old.kind, &new.kind)
            && new.track.is_none()
            && b.stretch
            && a.stretch
            && a.text.text != b.text.text
            && !b.text.text.trim().is_empty()
            && !a.text.text.trim().is_empty()
        {
            new.size[0] = (new.size[0] * wide(&a.text, &b.text.text)).clamp(3.0, 2000.0);
        }
        if let (Kind::Text(a), Kind::Text(b)) = (&old.kind, &mut new.kind)
            && let Some(f) = &mut b.fit
            && (a.text.size_pt - b.text.size_pt).abs() > 0.01
        {
            // A size chosen by hand wins over the room.
            (f.most_pt, f.height) = (b.text.size_pt, 1e4);
        }
        refit(&mut new);
        let id = new.id;
        // A balloon that fitted in its panel grows down, not over the neighbours.
        if let (Kind::Bubble(b), Some(k)) = (
            &new.kind,
            self.page().owner(id).and_then(|k| self.page().panel(k)),
        ) && b.auto_size
            && b.shape != BubbleShape::Custom
            && !b.text.text.trim().is_empty()
        {
            let most = k.bbox().w() * 0.95;
            if new.size[0] > most && old.size[0] <= most + 0.1 {
                new.size = bubble::size_within(b, most);
            }
        }
        if let Some(x) = self.page_mut().object_mut(id) {
            *x = new;
        }
        aim::keep_in(self.page_mut(), id, geom::bbox(&old.corners()));
    }

    pub fn put(&mut self, panel: Option<u64>, layer: &str, o: Object) -> u64 {
        let id = o.id;
        self.page_mut().insert(panel, layer, o);
        self.uncover(panel, layer);
        self.select_object(Some(id));
        id
    }

    /// A new thing on a hidden or locked layer would look lost.
    fn uncover(&mut self, panel: Option<u64>, layer: &str) {
        if let Some(l) = panel
            .and_then(|k| self.page_mut().panel_mut(k))
            .map(|k| k.layer_mut(layer))
            && (!l.visible || l.locked)
        {
            (l.visible, l.locked) = (true, false);
            self.say(tf(
                "The {layer} layer was hidden or locked. It is on again",
                &[&layer],
            ));
        }
    }

    /// A balloon from a freehand outline: the text adapts to the shape.
    pub fn add_drawn_bubble(&mut self, custom: Vec<P>, c: P, size: P) {
        let mut b = BubbleObj {
            custom,
            auto_size: false,
            ..BubbleObj::new(BubbleShape::Custom, tr("Type text"))
        };
        b.tails.push(Tail {
            tip: tail_down(size),
            width: (size[0] * 0.14).clamp(2.5, 7.0),
            bend: 0.15,
            ..Tail::default()
        });
        let mut o = Object::new("Own balloon", c, size, Kind::Bubble(b));
        o.pop = Pop::Full;
        let id = self.put(self.page().panel_at(c), L_TEXT, o);
        self.aim_tail(id, None);
        self.bubble_pen = false;
        self.write_here();
    }

    /// The next line drawn on the page will lead a text or a picture.
    pub fn take_line_pen(&mut self, what: LinePen) {
        (self.bubble_pen, self.tone_pen) = (false, false);
        self.editing = None;
        self.line_pen = Some(what);
        self.say("Draw a line on the page. Escape cancels");
    }

    /// A line drawn on the page gets its text or picture.
    pub fn use_line(&mut self, drawn: &[P]) {
        let Some(pen) = self.line_pen else { return };
        let pts = crate::track::few(drawn);
        if pts
            .windows(2)
            .map(|w| geom::len(sub(w[1], w[0])))
            .sum::<f32>()
            < 5.0
        {
            return self.say("This line is too short. Draw a longer one");
        }
        self.line_pen = None;
        match pen {
            LinePen::NewText => {
                let mut o = Object::new(
                    "Text",
                    pts[0],
                    [60.0, 8.0],
                    Kind::Text(TextObj::plain(tr("Type text"))),
                );
                o.lay_along(&pts);
                if let Kind::Text(t) = &mut o.kind {
                    // Readable on any background, and smaller when the line is short.
                    (t.text.size_pt, t.outline_w) = (20.0, 0.8);
                }
                o.pop = Pop::Full;
                self.put(self.page().panel_at(pts[pts.len() / 2]), L_TEXT, o);
                self.write_here();
            }
            LinePen::For(id) => {
                if let Some(o) = self.page_mut().object_mut(id) {
                    o.lay_along(&pts);
                }
                self.line_home(id);
            }
        }
    }

    /// A thing goes to the panel of its line, and a line through several panels runs above their borders.
    pub fn line_home(&mut self, id: u64) {
        let Some(o) = self.page().object(id) else {
            return;
        };
        let mut under: Vec<Option<u64>> = o
            .track_points()
            .iter()
            .map(|p| self.page().panel_at(*p))
            .collect();
        under.dedup();
        if under.len() > 1
            && let Some(o) = self.page_mut().object_mut(id)
            && o.pop == Pop::None
        {
            o.pop = Pop::Full;
        }
        self.settle(&[id]);
    }

    /// Lays an object along one of the ready lines, where it stands now.
    pub fn ready_line(&mut self, id: u64, kind: usize) {
        let Some(o) = self.page().object(id) else {
            return;
        };
        let area = self
            .page()
            .owner(id)
            .and_then(|k| self.page().panel(k))
            .map_or(self.page().trim(), |k| k.bbox());
        let r = area.grow(-area.w().min(area.h()) * 0.12);
        let w = if o.track.is_some() && !o.fills_panel() {
            o.size[0].max(o.size[1])
        } else {
            r.w() * if kind > 2 { 0.6 } else { 0.8 }
        };
        let w = w
            .min(if kind > 2 { r.w().min(r.h()) } else { r.w() })
            .max(8.0);
        let at = if o.fills_panel() { r.center() } else { o.pos };
        let at = [
            at[0].clamp(r.x0 + w / 2.0, (r.x1 - w / 2.0).max(r.x0 + w / 2.0)),
            at[1].clamp(r.y0, r.y1),
        ];
        if let Some(o) = self.page_mut().object_mut(id) {
            o.lay_along(&crate::track::ready(kind, at, w));
        }
    }

    /// Copies the lettering and line of the selected balloon to all balloons of the project.
    pub fn restyle_bubbles(&mut self, like: &BubbleObj, all: bool) -> usize {
        let loud = |b: &BubbleObj| matches!(b.shape, BubbleShape::Shout | BubbleShape::Flash);
        let (mut n, now) = (0, self.page().id);
        for p in self.project.every_page_mut().filter(|p| all || p.id == now) {
            let mut ids = vec![];
            for o in p.all_objects_mut() {
                let Kind::Bubble(b) = &mut o.kind else {
                    continue;
                };
                // A shout has its own lettering and changes only along with other shouts.
                if loud(b) != loud(like) {
                    continue;
                }
                let was = geom::bbox(&o.corners());
                let Kind::Bubble(b) = &mut o.kind else {
                    continue;
                };
                b.text = TextStyle {
                    text: std::mem::take(&mut b.text.text),
                    vertical: b.text.vertical,
                    ..like.text.clone()
                };
                (b.stroke, b.stroke_w, b.line) = (like.stroke, like.stroke_w, like.line);
                refit(o);
                ids.push((o.id, was));
                n += 1;
            }
            ids.into_iter()
                .for_each(|(id, was)| aim::keep_in(p, id, was));
        }
        n
    }

    pub fn add_bubble(&mut self, b: BubbleObj, at: Option<P>) -> u64 {
        let panel = self.target(at);
        // The selected character is the one who speaks.
        let who = self.object;
        let mut pos = self.spot(panel, at);
        let mut b = b;
        let calm = !matches!(b.shape, BubbleShape::Shout | BubbleShape::Flash);
        if let Some((font, pt, caps, line)) = self.last_text.clone().filter(|_| calm) {
            // The next balloon looks like the one that just got new lettering.
            (b.text.font, b.text.size_pt, b.text.caps, b.text.line_h) = (font, pt, caps, line);
        } else if self.page().kind == PageKind::Webtoon {
            b.text.size_pt = b.text.size_pt.max(11.0);
        } else if let Some(pt) = self.usual_letters() {
            // One size in the whole comic; only the first balloon looks at its panel.
            b.text.size_pt = pt;
        } else {
            // One size for the whole format, no matter which panel comes first.
            b.text.size_pt = 9.0 * (self.page().w / 172.0).clamp(1.15, 1.25);
        }
        if !calm && self.page().kind == PageKind::Print {
            b.text.size_pt = self
                .usual_letters()
                .unwrap_or(9.0 * (self.page().w / 172.0).clamp(1.15, 1.25))
                * 1.4;
        }
        // A balloon wider than the panel grows down instead.
        let size = bubble::size_within(&b, self.room(panel)[0] * 0.92);
        if b.shape.has_tail() && b.tails.is_empty() {
            b.tails.push(Tail {
                tip: tail_down(size),
                width: (size[0] * 0.14).clamp(2.5, 7.0),
                bend: 0.15,
                kind: if electric(b.shape) {
                    TailKind::Bolt
                } else {
                    TailKind::Auto
                },
                ..Tail::default()
            });
        }
        let name = BubbleShape::ALL
            .iter()
            .find(|s| s.0 == b.shape)
            .map_or("Balloon", |s| s.1);
        if at.is_none()
            && let Some(k) = panel.and_then(|id| self.page().panel(id))
        {
            pos = aim::free_spot(k, size, who);
        }
        // On a page without panels it goes over the head of the one who speaks.
        if at.is_none()
            && panel.is_none()
            && let Some(o) = who
                .and_then(|w| self.page().object(w))
                .filter(|o| matches!(o.kind, Kind::Character(_) | Kind::Solid(_)))
        {
            let (m, r) = (aim::mouth(o), self.page().trim());
            pos = [
                m[0],
                (m[1] - m[2] * 1.7 - size[1] * 0.8).max(r.y0 + size[1] / 2.0 + 3.0),
            ];
        }
        let mut o = Object::new(name, pos, size, Kind::Bubble(b));
        o.pop = Pop::Full;
        let id = self.put(panel, L_TEXT, o);
        self.aim_tail(id, who);
        self.settle = at.is_none().then_some((id, pos));
        id
    }

    /// After typing a balloon that nobody moved looks for its place again, now with its real
    /// size. When there is no room beside the face, the character steps down.
    pub fn settle_balloon(&mut self) {
        if self.settle.is_none() {
            return;
        }
        // The place found for the balloon belongs to the step that added it, so one undo takes back both.
        let clean = self.project == self.committed;
        self.find_place();
        if clean && self.project != self.committed {
            self.committed = self.project.clone();
            self.dirty = true;
        }
    }

    fn find_place(&mut self) {
        let Some((id, at)) = self.settle.take() else {
            return;
        };
        let page = self.page_mut();
        let Some(o) = page.object(id).cloned() else {
            return;
        };
        let Some(k) = page.owner(id).and_then(|k| page.panel_mut(k)) else {
            return;
        };
        let Kind::Bubble(b) = &o.kind else { return };
        // keep_in may push a growing balloon a little; a hand moves it further.
        if (o.pos[0] - at[0]).hypot(o.pos[1] - at[1]) > o.size[0].max(o.size[1]) * 0.6
            || b.text.text.trim().is_empty()
        {
            return;
        }
        let who = b.tails.first().map(|t| t.to).filter(|t| *t != 0);
        aim::settle(k, id, who);
        aim::follow(page);
    }

    /// The size of letters used most often in the balloons of this comic.
    fn usual_letters(&self) -> Option<f32> {
        let mut all: Vec<(f32, usize)> = vec![];
        for o in self.project.pages.iter().flat_map(|p| p.all_objects()) {
            if let Kind::Bubble(b) = &o.kind
                && !matches!(b.shape, BubbleShape::Shout | BubbleShape::Flash)
            {
                match all.iter_mut().find(|x| (x.0 - b.text.size_pt).abs() < 0.05) {
                    Some(x) => x.1 += 1,
                    None => all.push((b.text.size_pt, 1)),
                }
            }
        }
        all.into_iter().max_by_key(|x| x.1).map(|x| x.0)
    }

    /// Attaches the first tail to the given or nearest character in the panel.
    fn aim_tail(&mut self, id: u64, who: Option<u64>) {
        let page = self.page_mut();
        let Some(panel) = page.owner(id).and_then(|k| page.panel(k)) else {
            return;
        };
        let Some(at) = page.object(id).map(|o| o.pos) else {
            return;
        };
        let far = |o: &Object| {
            let m = aim::mouth(o);
            (m[0] - at[0]).hypot(m[1] - at[1])
        };
        let near = panel
            .objects()
            .filter(|o| o.visible && aim::speaks(o))
            .min_by(|a, b| {
                (Some(b.id) == who)
                    .cmp(&(Some(a.id) == who))
                    .then(far(a).total_cmp(&far(b)))
            })
            .map(|o| o.id);
        if let Some(Kind::Bubble(b)) = page.object_mut(id).map(|o| &mut o.kind)
            && let Some(t) = b.tails.first_mut()
        {
            t.to = near.unwrap_or(0);
        }
        aim::follow(page);
    }

    /// Presses the selected balloon against the nearest border, or lets it go.
    pub fn press_balloon(&mut self) {
        let Some(id) = self.object else { return };
        if let Some(Kind::Bubble(b)) = self.page_mut().object_mut(id).map(|o| &mut o.kind)
            && b.press.take().is_some()
        {
            return;
        }
        if aim::press(self.page_mut(), id) {
            aim::follow(self.page_mut());
        } else {
            self.say("The balloon is not in a panel");
        }
    }

    /// The first tail of the selected balloon goes to the border: nobody in the panel says it.
    pub fn speaker_away(&mut self) {
        let Some(id) = self.object else { return };
        if let Some(Kind::Bubble(b)) = self.page_mut().object_mut(id).map(|o| &mut o.kind) {
            if b.tails.is_empty() {
                b.tails.push(Tail {
                    width: 4.0,
                    ..Tail::default()
                });
            }
            b.tails[0].kind = TailKind::Cut;
        }
        aim::send_away(self.page_mut(), id, 0);
        aim::follow(self.page_mut());
    }

    /// Attaches tails that nobody placed by hand to the nearest characters.
    pub fn aim_all(&mut self) {
        let ids: Vec<u64> = self.page().panels.iter().flat_map(|k| k.objects()).filter(|o| matches!(&o.kind, Kind::Bubble(b) if b.shape.has_tail() && b.tails.first().is_some_and(|t| t.to == 0))).map(|o| o.id).collect();
        if !self.page().all_objects().any(aim::speaks) {
            return self
                .say("There are no characters or animals on this page for the tails to point at");
        }
        ids.iter().for_each(|id| self.aim_tail(*id, None));
        self.say(tf("Tails aimed: {}", &[&ids.len()]));
    }

    pub fn add_sfx(&mut self, i: usize, text: Option<&str>, at: Option<P>) {
        let s = &assets::sfx()[i];
        self.add_letters(&s.letters(), s.rot, text, at);
    }

    /// Puts letters of a given look on the page, by default with the word of the look.
    pub fn add_letters(&mut self, s: &Letters, rot: f32, text: Option<&str>, at: Option<P>) {
        let panel = self.target(at);
        // Ordinary text keeps the size of its letters.
        let k = if s.obj.stretch {
            (self.room(panel)[0] * 0.6 / s.size[0]).min(1.4)
        } else {
            1.0
        };
        let mut t = s.obj.clone();
        let mut size = [s.size[0] * k, s.size[1] * k];
        if let Some(x) = text {
            // A longer word gets a wider lettering and the letters keep their proportions.
            size[0] = (size[0] * wide(&t.text, x)).max(8.0);
            t.text.text = x.into();
            let k = (self.room(panel)[0] * 0.85 / size[0]).min(1.0);
            size = [size[0] * k, size[1] * k];
        }
        // A sound lands beside faces and balloons.
        let place = match panel.and_then(|id| self.page().panel(id)) {
            Some(k) if at.is_none() => aim::free_spot(k, size, None),
            _ => self.spot(panel, at),
        };
        let name = t.text.text.clone();
        let mut o = Object::new(&name, place, size, Kind::Text(t));
        o.rot = rot;
        o.pop = Pop::Full;
        refit(&mut o);
        self.put(panel, L_TEXT, o);
        self.write_here();
    }

    /// A title, a place, "to be continued": each has its usual place in the panel.
    pub fn add_inscription(&mut self, i: usize, at: Option<P>) {
        let panel = self.target(at);
        let r = panel
            .and_then(|id| self.page().panel(id))
            .map_or(self.page().trim(), |k| k.bbox());
        let r = self.page().open_part(r);
        let pt = self.usual_letters().unwrap_or(11.0);
        let mut o = crate::starters::inscription(i, r, pt);
        if let Some(p) = at {
            o.pos = p;
        } else if let Some(k) = panel.and_then(|id| self.page().panel(id)) {
            // It steps aside for words that already stand there.
            let up = o.pos[1] > r.center()[1];
            let taken: Vec<Rect> = k
                .objects()
                .filter(|x| x.visible && matches!(x.kind, Kind::Bubble(_) | Kind::Text(_)))
                .map(|x| geom::bbox(&x.corners()))
                .collect();
            let start = o.pos;
            for _ in 0..12 {
                let me = geom::bbox(&o.corners());
                let Some(b) = taken.iter().find(|b| b.intersects(&me)) else {
                    break;
                };
                o.pos[1] = if up {
                    b.y0 - o.size[1] / 2.0 - 1.0
                } else {
                    b.y1 + o.size[1] / 2.0 + 1.0
                };
            }
            if o.pos[1] - o.size[1] / 2.0 < r.y0 || o.pos[1] + o.size[1] / 2.0 > r.y1 {
                o.pos = start;
            }
        }
        self.put(panel, L_TEXT, o);
        self.write_here();
    }

    /// Two lines of a meme on the panel or the whole page. The upper one waits for words.
    pub fn add_meme_text(&mut self) {
        let panel = self.target(None);
        let r = panel
            .and_then(|id| self.page().panel(id))
            .map_or(self.page().trim(), |k| k.bbox());
        let r = self.page().open_part(r);
        self.put(
            panel,
            L_TEXT,
            crate::starters::meme_text(tr("BOTTOM TEXT"), r, false),
        );
        self.put(
            panel,
            L_TEXT,
            crate::starters::meme_text(tr("TOP TEXT"), r, true),
        );
        self.write_here();
    }

    /// A short caption that names a person or a thing, as in memes.
    pub fn add_label(&mut self) {
        let who = self
            .object
            .and_then(|id| self.page().object(id))
            .filter(|o| !o.fills_panel())
            .map(|o| {
                (
                    o.id,
                    if aim::speaks(o) {
                        aim::mouth(o)
                    } else {
                        [o.pos[0], o.pos[1] - o.size[1] / 2.0, 0.0]
                    },
                )
            });
        let panel = self.target(None);
        let r = panel
            .and_then(|id| self.page().panel(id))
            .map_or(self.page().trim(), |k| k.bbox());
        self.put(
            panel,
            L_TEXT,
            crate::starters::label(tr("Label"), r, who.map(|w| w.1)),
        );
        self.write_here();
    }

    /// The current page as a picture in the system clipboard, ready for a chat.
    pub fn copy_page(&mut self, ctx: &Context) {
        let page = crate::numbers::shown(&self.project, self.page);
        match self.store.render(
            &page,
            page.trim(),
            crate::export::share_scale(&page).min(4000.0 / page.h),
            true,
        ) {
            Ok(pm) => {
                ctx.copy_image(egui::ColorImage::from_rgba_premultiplied(
                    [pm.width() as usize, pm.height() as usize],
                    pm.data(),
                ));
                self.say("The page is in the clipboard. Paste it into a chat or a post");
            }
            Err(e) => self.fail(format!("{e:#}")),
        }
    }

    pub fn add_person(&mut self, c: CharSpec, at: Option<P>) {
        let panel = self.target(at);
        let room = self.room(panel);
        let (fw, fh) = assets::frame(&c);
        let small = fh < assets::CHAR_H;
        let h = if small {
            (room[1] * 0.5).min(room[0] * 0.7)
        } else {
            (room[1] * 0.8).min(room[0] * 1.5)
        };
        let mut pos = self.spot(panel, at);
        let who: Vec<&Object> = panel
            .and_then(|id| self.page().panel(id))
            .into_iter()
            .flat_map(|k| k.objects())
            .filter(|o| o.is_person())
            .collect();
        if at.is_none() {
            pos[1] += room[1] * if small { 0.2 } else { 0.08 };
            // The next person stands beside the others, in the loosest place of the panel.
            if let Some(b) = panel
                .and_then(|id| self.page().panel(id))
                .map(|k| k.bbox())
                .filter(|_| !who.is_empty())
            {
                let alone = |x: f32| {
                    who.iter()
                        .map(|o| (o.pos[0] - x).abs())
                        .fold(f32::MAX, f32::min)
                };
                pos[0] = [0.5, 0.25, 0.75, 0.12, 0.88]
                    .map(|k| b.x0 + b.w() * k)
                    .into_iter()
                    .fold(pos[0], |a, x| if alone(x) > alone(a) + 1.0 { x } else { a });
            }
        }
        // A character sticking out of the frame would hide the new one, so the new one sticks out too.
        let pop = who
            .iter()
            .map(|o| o.pop)
            .find(|p| *p != Pop::None)
            .unwrap_or(Pop::None);
        let mut o = Object::new(
            if small { "Animal" } else { "Character" },
            pos,
            [h * fw / fh, h],
            Kind::Character(c),
        );
        o.pop = pop;
        self.put(panel, L_COLOR, o);
    }

    pub fn add_elem(&mut self, i: usize, at: Option<P>) {
        let e = &assets::catalogue()[i];
        // A tall panel gets the upright drawing of the same place.
        let e = if e.cat == "Backgrounds" {
            assets::upright(e, self.room(self.target(at)))
        } else {
            e
        };
        let back = e.cat == assets::TALL || e.cat == "Backgrounds";
        match self.store.import(
            e.name,
            e.svg.clone().into_bytes(),
            tr("Artwork built into Kadrino"),
            "Kadrino",
            "",
        ) {
            Ok(a) => {
                let who = self.object.filter(|_| e.cat == "Emotions" && at.is_none());
                self.add_asset(&a, back, (e.cat == "Paper").then_some(60.0), at);
                self.beside_head(who);
            }
            Err(e) => self.fail(format!("{e:#}")),
        }
    }

    /// A sticker with an emotion lands at the temple of the selected character.
    fn beside_head(&mut self, who: Option<u64>) {
        let (Some(who), Some(id)) = (who, self.object) else {
            return;
        };
        let page = self.page_mut();
        let Some(m) = page.object(who).filter(|o| aim::speaks(o)).map(aim::mouth) else {
            return;
        };
        let room = page
            .owner(id)
            .and_then(|k| page.panel(k))
            .map_or(page.trim(), |k| k.bbox());
        if let Some(o) = page.object_mut(id).filter(|_| who != id) {
            o.scale(m[2] * 1.1 / o.size[0].max(o.size[1]).max(0.1));
            let side = if m[0] + m[2] * 1.9 < room.x1 {
                1.0
            } else {
                -1.0
            };
            o.pos = [
                m[0] + side * m[2] * 1.35,
                (m[1] - m[2] * 1.45).max(room.y0 + o.size[1] / 2.0),
            ];
        }
    }

    /// Puts a three-dimensional figure on the page.
    pub fn add_solid(&mut self, s: crate::solid::Solid, at: Option<P>) {
        let panel = self.target(at);
        let room = self.room(panel);
        let a = s.drawing().area;
        let h = (room[1] * 0.6).min(room[0] * 0.6 * a.h() / a.w().max(0.01));
        let o = Object::figure("3D figure", s, self.spot(panel, at), h.max(2.0));
        self.put(panel, L_INK, o);
        self.say("Drag the ring in the middle of the figure to turn it");
    }

    pub fn add_asset(&mut self, a: &Asset, fill: bool, tile: Option<f32>, at: Option<P>) {
        let panel = self.target(at);
        if fill && self.page().panels.is_empty() && self.page().kind == PageKind::Print {
            return self.page_background(a);
        }
        let room = self.room(panel);
        let fill = fill && panel.is_some();
        let k = (room[0] * 0.5 / a.w).min(room[1] * 0.5 / a.h);
        let img = ImageObj {
            asset: a.id.clone(),
            fill,
            focus: a.focus,
            zoom: 1.0,
            tile,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        };
        let mut spot = self.spot(panel, at);
        // Pictures added one after another do not hide each other.
        let taken = |s: P| {
            self.page()
                .all_objects()
                .any(|o| !o.fills_panel() && (o.pos[0] - s[0]).hypot(o.pos[1] - s[1]) < 3.0)
        };
        for _ in 0..12 {
            if at.is_none() && !fill && taken(spot) {
                spot = add(spot, [room[0] * 0.07, room[1] * 0.04]);
            }
        }
        let mut o = Object::new(&a.name, spot, [a.w * k, a.h * k], Kind::Image(img));
        let keep = self.stack_bg;
        let below = |l: &Layer| {
            l.objects
                .iter()
                .any(|x| matches!(&x.kind, Kind::Image(i) if i.fill))
        };
        if fill
            && keep
            && panel
                .and_then(|id| self.page().panel(id))
                .is_some_and(|k| k.layers.iter().any(|l| l.name == L_BG && below(l)))
        {
            // Half see-through, so both pictures show.
            o.opacity = 0.5;
            self.say("The second background lies on the first. Change its opacity on the right");
        }
        if fill
            && let Some(l) = panel
                .and_then(|id| self.page_mut().panel_mut(id))
                .map(|k| k.layer_mut(L_BG))
        {
            // The previous background would be invisible anyway.
            let n = l.objects.len();
            if !keep {
                l.objects.retain(|x| {
                    x.locked || !matches!(&x.kind, Kind::Image(i) if i.fill && i.tile.is_none())
                });
            }
            let mut gone = l.objects.len() < n;
            // Somebody's own picture takes the place of the whole sample scene.
            if a.ext != "svg"
                && let Some(k) = panel.and_then(|id| self.page_mut().panel_mut(id))
            {
                for l in &mut k.layers {
                    let n = l.objects.len();
                    l.objects.retain(|x| x.name != crate::starters::SAMPLE);
                    gone |= l.objects.len() < n;
                }
            }
            if gone {
                self.say("The new background replaced the old one");
            }
        }
        self.put(
            panel,
            if fill || tile.is_some() {
                L_BG
            } else {
                L_COLOR
            },
            o,
        );
    }

    /// On a page without panels a background covers the whole page and lies under everything else.
    fn page_background(&mut self, a: &Asset) {
        let r = self.page().bleed_rect();
        let k = (r.w() / a.w).max(r.h() / a.h);
        let img = ImageObj {
            asset: a.id.clone(),
            fill: false,
            focus: a.focus,
            zoom: 1.0,
            tile: None,
            recolor: Default::default(),
            photo: Default::default(),
            origin: None,
            turn: 0.0,
            shift: [0.0; 2],
        };
        let mut o = Object::new(&a.name, r.center(), [a.w * k, a.h * k], Kind::Image(img));
        o.loose = L_BG.into();
        let keep = self.stack_bg;
        let id = o.id;
        let all = &mut self.page_mut().objects;
        if !keep {
            all.retain(|x| x.locked || x.loose != L_BG);
        }
        let at = all
            .iter()
            .rposition(|x| x.loose == L_BG)
            .map_or(0, |i| i + 1);
        if at > 0 {
            // Half see-through, so both pictures show.
            o.opacity = 0.5;
        }
        all.insert(at, o);
        self.select_object(Some(id));
    }

    pub fn add_tone(&mut self, t: ToneObj, at: Option<P>) {
        let panel = self.target(at);
        let name = t.title();
        if panel.is_none() && self.page().panels.is_empty() {
            // Without panels the effect covers the page, right above the background.
            let r = self.page().bleed_rect();
            let mut o = Object::new(name, r.center(), [r.w(), r.h()], Kind::Tone(t));
            o.loose = L_COLOR.into();
            let id = o.id;
            let all = &mut self.page_mut().objects;
            let at = all
                .iter()
                .rposition(|x| x.loose == L_BG)
                .map_or(0, |i| i + 1);
            all.insert(at, o);
            return self.select_object(Some(id));
        }
        let Some(panel) = panel else {
            return self.fail(
                "An effect needs a panel. Drop it on one or choose a layout in the Panels tab",
            );
        };
        let o = Object::new(name, [0.0; 2], [1.0; 2], Kind::Tone(t));
        let id = o.id;
        // A tone goes under the characters, to the very bottom of the layer.
        if let Some(k) = self.page_mut().panel_mut(panel) {
            k.layer_mut(L_COLOR).objects.insert(0, o);
        }
        self.select_object(Some(id));
        self.sync_fills();
    }

    /// The outlined part of the panel gets a tone: the selected one or a new one.
    pub fn tone_on(&mut self, pts: Vec<P>) {
        let r = crate::geom::bbox(&pts);
        let Some(panel) = self
            .page()
            .panel_at(r.center())
            .filter(|_| r.w() > 2.0 && r.h() > 2.0)
        else {
            return self.fail("Outline a place inside a panel in one stroke");
        };
        let old = self.object.filter(|id| {
            self.page().owner(*id) == Some(panel)
                && self
                    .page()
                    .object(*id)
                    .is_some_and(|o| matches!(o.kind, Kind::Tone(_)))
        });
        let Some(k) = self.page_mut().panel_mut(panel) else {
            return;
        };
        let b = k.bbox();
        let id = old.unwrap_or_else(|| {
            let o = Object::new(
                "Tone on a part",
                b.center(),
                [b.w(), b.h()],
                Kind::Tone(ToneObj::new(ToneKind::Dots)),
            );
            let id = o.id;
            // Shade or hair lies on the character, so the tone goes on top of the colour.
            k.layer_mut(L_COLOR).objects.push(o);
            id
        });
        if let Some(Kind::Tone(t)) = self.page_mut().object_mut(id).map(|o| &mut o.kind) {
            t.set_outline(&pts, b);
        }
        self.select_object(Some(id));
        self.tone_pen = false;
    }

    pub fn use_layout(&mut self, panels: Vec<Panel>) {
        // The next layout is tried on the page from before the first try, so nothing gets lost on the way.
        let base = match self.tried.take() {
            Some((base, last)) if last == *self.page() => base,
            _ => self.page().clone(),
        };
        *self.page_mut() = base.clone();
        let rtl = self.project.rtl;
        let fills = |p: &Page| p.all_objects().filter(|o| o.fills_panel()).count();
        let before = fills(self.page());
        layouts::apply(self.page_mut(), panels, rtl);
        let lost = before.saturating_sub(fills(self.page()));
        if lost > 0 {
            self.say(tf("Backgrounds and tones without room: {lost}. They return when a layout has more panels", &[&lost]));
        }
        self.select_object(None);
        // The first panel already waits for a background and characters.
        self.panels = crate::convert::reading_order(&self.page().panels, rtl)
            .first()
            .map(|&i| self.page().panels[i].id)
            .into_iter()
            .collect();
        self.tried = Some((base, self.page().clone()));
    }

    /// A ready shape for the panels; the neighbours take the room that is left.
    pub fn give_shape(&mut self, ids: &[u64], name: &str) {
        // The shape is measured by the place in the layout, so trying many of them changes nothing around.
        let page = self.page();
        let new = |id: &u64| {
            page.panel(*id)
                .map(|k| {
                    crate::geom::shape(name, crate::geom::bbox(&crate::curve::flat(&k.home()).0))
                })
                .map(|v| (*id, fit::Edit::Own(crate::curve::plain(&v))))
        };
        let edits: Vec<_> = ids.iter().filter_map(new).collect();
        let mut orig = page.panels.clone();
        orig.iter_mut()
            .filter(|k| ids.contains(&k.id))
            .for_each(Panel::drop_stamps);
        if self.follow {
            return self.refit(&orig, &edits, true);
        }
        for (id, e) in edits {
            if let (Some(k), fit::Edit::Own(v)) = (self.page_mut().panel_mut(id), e) {
                k.drop_stamps();
                k.set_nodes(&v);
                k.cell = None;
                aim::pull_in(k);
            }
        }
    }

    /// Changes panels counted from the starting ones, together with all that lie around.
    fn refit(&mut self, orig: &[Panel], edits: &[(u64, fit::Edit)], pull: bool) {
        self.page_mut().panels = orig.to_vec();
        for (id, v, cell) in fit::resolve(self.page(), edits) {
            let Some(k) = self.page_mut().panel_mut(id) else {
                continue;
            };
            // The chosen shape is cut out of the panel; around it the contents go with the panel.
            if pull && edits.iter().any(|e| e.0 == id) {
                k.set_nodes(&v);
            } else {
                *k = canvas::reflow(k, &v);
            }
            k.cell = cell;
            if let Some(old) = orig.iter().find(|q| q.id == id) {
                k.hold_stamps(old);
            }
            if pull {
                aim::pull_in(k);
            }
        }
    }

    /// A panel gets a new frame: `d` is the way of its corner. Lines shared with other panels move along.
    fn stretch_panel(&mut self, orig: &[Panel], id: u64, corner: usize, d: P) {
        let mut plain = self.page().clone();
        plain.panels = fit::homes(orig);
        let Some(i) = plain.panels.iter().position(|k| k.id == id) else {
            return;
        };
        if !plain.panels[i].is_box() {
            return;
        }
        for (axis, sign) in [
            (
                0,
                if corner == 1 || corner == 2 {
                    1.0
                } else {
                    -1.0
                },
            ),
            (1, if corner >= 2 { 1.0 } else { -1.0 }),
        ] {
            let c = plain.panels[i].corners();
            let Some(e) =
                (0..c.len()).find(|&e| crate::geom::edge_normal(&c, e)[axis] * sign > 0.9)
            else {
                continue;
            };
            let group = crate::geom::linked_edges(&plain, (i, e));
            let from = plain.panels.clone();
            for (j, v) in canvas::push_edges(&from, &group, d[axis] * sign) {
                plain.panels[j].set_corners(v);
            }
        }
        let edits: Vec<_> = plain
            .panels
            .iter()
            .map(|k| (k.id, fit::Edit::Home(k.nodes())))
            .collect();
        self.refit(orig, &edits, false);
    }

    pub fn add_script(&mut self, i: usize, at: Option<P>) {
        use crate::script::Item;
        match crate::script::parse(&self.project.script).get(i).cloned() {
            Some(Item::Line { text, shape, .. }) => {
                self.add_bubble(BubbleObj::new(shape, &text), at);
            }
            Some(Item::Sfx(t)) => {
                let known = assets::sfx().iter().position(|s| {
                    s.text
                        .trim_matches('!')
                        .eq_ignore_ascii_case(t.trim_matches('!'))
                });
                self.add_sfx(known.unwrap_or(0), Some(&t), at);
            }
            _ => return,
        }
        if !self.project.used_lines.contains(&i) {
            self.project.used_lines.push(i);
        }
    }

    /// Lays the unused lines out over the next panels of the page.
    pub fn spread_script(&mut self) {
        use crate::script::Item;
        let items = crate::script::parse(&self.project.script);
        let order = crate::convert::reading_order(&self.page().panels, self.project.rtl);
        let ids: Vec<u64> = order.iter().map(|&i| self.page().panels[i].id).collect();
        if ids.is_empty() {
            return self
                .fail("There are no panels on this page. Choose a layout in the Panels tab");
        }
        // A "Panel" heading moves on to the next panel; without headings
        // the lines are shared out evenly.
        let has_heads = items
            .iter()
            .any(|i| matches!(i, Item::Heading(h) if h.to_lowercase().starts_with("panel")));
        let mut groups: Vec<Vec<usize>> = vec![vec![]];
        let mut first_page = true;
        let mut seen = false;
        for (i, it) in items.iter().enumerate() {
            match it {
                Item::Heading(h) if h.to_lowercase().starts_with("panel") => {
                    // An empty panel in the script takes a place on the page too.
                    if seen || !groups[0].is_empty() {
                        groups.push(vec![]);
                    }
                    seen = true;
                }
                Item::Heading(_) => {
                    // The next script page is a different page.
                    if !first_page && groups.iter().any(|g| !g.is_empty()) {
                        break;
                    }
                    first_page = false;
                }
                Item::Line { .. } | Item::Sfx(_) if !self.project.used_lines.contains(&i) => {
                    groups.last_mut().unwrap().push(i)
                }
                _ => {}
            }
        }
        if !has_heads {
            let all: Vec<usize> = groups.concat();
            let per = all.len().div_ceil(ids.len()).max(1);
            groups = all.chunks(per).map(|c| c.to_vec()).collect();
        }
        let mut n = 0;
        let before: Vec<u64> = self
            .page()
            .all_objects()
            .filter(|o| o.visible && matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
            .map(|o| o.id)
            .collect();
        for (g, id_of) in groups.iter().zip(&ids) {
            let b = self.page().panel(*id_of).unwrap().bbox();
            let mut y = b.y0 + 3.0;
            for (k, &line) in g.iter().enumerate() {
                let left = (k % 2 == 0) != self.project.rtl;
                self.add_script(line, Some(b.center()));
                let Some(o) = self.object.and_then(|o| self.page_mut().object_mut(o)) else {
                    continue;
                };
                let x = if left {
                    b.x0 + 3.0 + o.size[0] / 2.0
                } else {
                    b.x1 - 3.0 - o.size[0] / 2.0
                };
                // Slanted lettering takes more room than straight one.
                let h = geom::bbox(&o.corners()).h();
                o.pos = [x, (y + h / 2.0).min(b.y1 - h / 2.0).max(b.y0 + h / 2.0)];
                y += h * 0.85 + 2.0;
                n += 1;
                let (id, size, me) = (o.id, o.size, o.pos);
                // A balloon on a face or on an older balloon looks for free room nearby.
                let mut k = self.page().panel(*id_of).unwrap().clone();
                k.layers
                    .iter_mut()
                    .for_each(|l| l.objects.retain(|x| x.id != id));
                let hides = k
                    .objects()
                    .filter(|x| x.visible && aim::speaks(x))
                    .map(aim::mouth)
                    .any(|m| {
                        (m[0] - me[0]).abs() < size[0] / 2.0 + m[2]
                            && (m[1] - me[1]).abs() < size[1] / 2.0 + m[2]
                    });
                let covers = k
                    .objects()
                    .filter(|x| before.contains(&x.id))
                    .map(|x| geom::bbox(&x.corners()))
                    .any(|b| {
                        b.x0 < me[0] + size[0] / 2.0
                            && b.x1 > me[0] - size[0] / 2.0
                            && b.y0 < me[1] + size[1] / 2.0
                            && b.y1 > me[1] - size[1] / 2.0
                    });
                // Lines placed in a row may touch, but not cover each other's words.
                // The rays around a sound count too.
                let own = self.page().object(id).map_or(b, |o| o.bounds());
                let heavy = k
                    .objects()
                    .filter(|x| x.visible && matches!(x.kind, Kind::Bubble(_) | Kind::Text(_)))
                    .map(|x| geom::bbox(&x.corners()))
                    .any(|b| {
                        let (w, t) = (
                            b.x1.min(own.x1) - b.x0.max(own.x0),
                            b.y1.min(own.y1) - b.y0.max(own.y0),
                        );
                        w > 0.0 && t > 0.0 && w * t > 0.2 * (b.w() * b.h()).min(own.w() * own.h())
                    });
                if hides || covers || heavy {
                    // A sound is too big for the free room among the words; it stands at the bottom.
                    let new = if matches!(items[line], Item::Sfx(_)) {
                        [b.center()[0], b.y1 - own.h() / 2.0 - 1.0]
                    } else {
                        aim::free_spot(&k, size, None)
                    };
                    if let Some(o) = self.page_mut().object_mut(id) {
                        o.pos = new;
                    }
                }
                self.aim_tail(id, None);
            }
        }
        self.say(if n == 0 {
            tr("All the lines are already on the pages").into()
        } else {
            tf("Lines placed: {n}", &[&n])
        });
    }

    pub fn accept_drop(&mut self, d: Drop, at: Option<P>) {
        // The text written until now is ready: it finds its place and becomes a step of its own.
        if self.editing.take().is_some() {
            self.settle_balloon();
            if self.project != self.committed {
                self.commit();
            }
        }
        // A background or an effect goes to every selected panel.
        let many = at.is_none() && self.object.is_none() && self.panels.len() > 1;
        if many
            && (matches!(d, Drop::Tone(_))
                || matches!(d, Drop::Elem(i) if assets::catalogue()[i].cat == "Backgrounds"))
        {
            let all = std::mem::take(&mut self.panels);
            for id in &all {
                self.select_object(None);
                self.panels = vec![*id];
                self.accept_drop(d.clone(), None);
            }
            self.select_object(None);
            self.panels = all;
            return self.say(tf("Added to panels: {}", &[&self.panels.len()]));
        }
        if matches!(
            d,
            Drop::Bubble(_) | Drop::BubbleLook(_) | Drop::Style(_) | Drop::Duo
        ) {
            self.last_bubble = Some(d.clone());
        }
        match d {
            Drop::Bubble(s) => {
                self.add_bubble(BubbleObj::new(s, tr("Type text")), at);
                self.write_here();
            }
            Drop::Duo => {
                let id = self.add_bubble(BubbleObj::new(BubbleShape::Oval, tr("Type text")), at);
                let page = self.page_mut();
                let first = page.object(id).and_then(|o| {
                    if let Kind::Bubble(b) = &o.kind {
                        b.tails.first().cloned()
                    } else {
                        None
                    }
                });
                let at = page.object(id).map_or([0.0; 2], |o| o.pos);
                let far = |o: &Object| (o.pos[0] - at[0]).hypot(o.pos[1] - at[1]);
                let other = page
                    .owner(id)
                    .and_then(|k| page.panel(k))
                    .and_then(|k| {
                        k.objects()
                            .filter(|o| {
                                o.visible
                                    && aim::speaks(o)
                                    && first.as_ref().is_some_and(|t| t.to != o.id)
                            })
                            .min_by(|a, b| far(a).total_cmp(&far(b)))
                    })
                    .map(|o| o.id);
                if let (Some(t), Some(Kind::Bubble(b))) =
                    (first, page.object_mut(id).map(|o| &mut o.kind))
                {
                    b.tails.push(Tail {
                        tip: [-t.tip[0], t.tip[1]],
                        bend: -t.bend,
                        to: other.unwrap_or(0),
                        ..t
                    });
                }
                aim::follow(page);
                self.write_here();
            }
            Drop::BubbleLook(i) => {
                self.add_bubble(BubbleObj::look(i, tr("Type text")), at);
                self.write_here();
            }
            Drop::Style(like) => {
                let mut b = BubbleObj::new(like.shape, tr("Type text"));
                b.wear(&like);
                let id = self.add_bubble(b, at);
                // The lettering of the look wins over the one used last.
                if let Some(mut o) = self.page().object(id).cloned() {
                    if let Kind::Bubble(b) = &mut o.kind {
                        b.wear(&like);
                    }
                    self.retext(o);
                    aim::follow(self.page_mut());
                }
                self.write_here();
            }
            Drop::Text => {
                let panel = self.target(at);
                let mut o = Object::new(
                    "Text",
                    self.spot(panel, at),
                    [60.0, 8.0],
                    Kind::Text(TextObj::plain(tr("Type text"))),
                );
                o.pop = Pop::Full;
                refit(&mut o);
                self.put(panel, L_TEXT, o);
                self.write_here();
            }
            Drop::Sfx(i) => self.add_sfx(i, None, at),
            Drop::OwnSfx(i, t) => self.add_sfx(i, Some(&t), at),
            Drop::Letters(l) => self.add_letters(&l, 0.0, None, at),
            Drop::Inscription(i) => self.add_inscription(i, at),
            Drop::Person(c) => self.add_person(c, at),
            Drop::Elem(i) => self.add_elem(i, at),
            Drop::Solid(s) => self.add_solid(*s, at),
            Drop::Tone(t) => self.add_tone(t, at),
            Drop::Layout(i) => {
                let k = layouts::TEMPLATES[i].panels(self.page());
                self.use_layout(k);
            }
            Drop::MyLayout(i) => {
                if let Some(l) = self.library.layouts.get(i) {
                    let k = l.panels(self.page());
                    self.use_layout(k);
                }
            }
            Drop::Script(i) => self.add_script(i, at),
            Drop::Stamp(c) => {
                let at = self.spot(self.target(at), at);
                self.lay_picture(&c, at);
            }
            Drop::Library(id) => match self.library.read(&id) {
                Ok(a) => {
                    self.store.put(a.clone());
                    let photo = a.ext != "svg";
                    self.add_asset(&a, photo, None, at);
                }
                Err(e) => self.fail(format!("{e:#}")),
            },
            Drop::Online(h) => self.download(h, at),
        }
    }

    /// Puts the clicked card in the place of the selected object. False when they do not match.
    pub fn replace_with(&mut self, d: &Drop) -> bool {
        let Some(mut o) = self
            .object
            .filter(|_| self.more.is_empty())
            .and_then(|id| self.page().object(id))
            .filter(|o| !o.locked)
            .cloned()
        else {
            return false;
        };
        let asset = match (&mut o.kind, d) {
            (Kind::Character(x), Drop::Person(c)) => {
                let c = x.posed_as(c);
                o.dress(c);
                None
            }
            (Kind::Bubble(b), Drop::Bubble(s)) => {
                b.shape = *s;
                self.retext(o);
                return true;
            }
            (Kind::Bubble(b), Drop::BubbleLook(_) | Drop::Style(_)) => {
                let like = match d {
                    Drop::BubbleLook(i) => {
                        // A ready set has colours and a line; the lettering stays.
                        let mut l = BubbleObj::look(*i, "");
                        let ink = l.text.color;
                        l.text = TextStyle {
                            color: ink,
                            ..b.text.clone()
                        };
                        l
                    }
                    Drop::Style(l) => (**l).clone(),
                    _ => return false,
                };
                b.wear(&like);
                let old = self.page().object(o.id).cloned();
                self.retext(o.clone());
                if let (Some(old), Some(new)) = (old, self.page().object(o.id).cloned()) {
                    self.share_look(&old, &new);
                }
                return true;
            }
            (Kind::Text(t), Drop::Sfx(_) | Drop::OwnSfx(..) | Drop::Letters(_)) => {
                let like = match d {
                    Drop::Sfx(i) | Drop::OwnSfx(i, _) => assets::sfx()[*i].letters(),
                    Drop::Letters(l) => (**l).clone(),
                    _ => return false,
                };
                t.wear(&like, o.size);
                self.retext(o);
                return true;
            }
            (Kind::Image(_), Drop::Elem(i)) => {
                let e = &assets::catalogue()[*i];
                self.store
                    .import(
                        e.name,
                        e.svg.clone().into_bytes(),
                        tr("Artwork built into Kadrino"),
                        "Kadrino",
                        "",
                    )
                    .ok()
            }
            (Kind::Image(_), Drop::Library(id)) => self
                .library
                .read(id)
                .ok()
                .inspect(|a| self.store.put(a.clone())),
            _ => return false,
        };
        if let (Kind::Image(_), Some(a)) = (&o.kind, asset) {
            self.swap_for_picture(o, &a);
            return true;
        }
        if let Some(x) = self.page_mut().object_mut(o.id) {
            *x = o;
        }
        true
    }

    pub fn import_files(&mut self, files: Vec<PathBuf>, at: Option<P>) {
        for f in files {
            let name = f
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let ext = f
                .extension()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if ext == "comic" {
                self.leave(AfterSave::OpenPath(f));
                return;
            }
            let data = match std::fs::read(&f) {
                Ok(d) => d,
                Err(e) => {
                    self.fail(format!("{}: {e}", f.display()));
                    continue;
                }
            };
            if matches!(ext.as_str(), "ttf" | "otf") {
                if crate::text::add_font(&name, vec![data.clone()]) {
                    let _ = self.library.add_font(&name, &[data]);
                    self.say(tf(
                        "Font {name} added. Check that its licence allows commercial use",
                        &[&name],
                    ));
                } else {
                    self.fail(tf("Could not read the font {name}", &[&name]));
                }
                continue;
            }
            match self.store.import(
                &name,
                data,
                tr("Own file"),
                &tf(
                    "file {}",
                    &[&f.file_name().unwrap_or_default().to_string_lossy()],
                ),
                "",
            ) {
                Ok(a) => {
                    let _ = self.library.add(&a);
                    self.add_asset(&a, a.ext != "svg", None, at);
                }
                Err(e) => self.fail(format!("{name}: {e:#}")),
            }
        }
    }

    // ---------------------------------------------------------- operations

    pub fn delete_selection(&mut self) {
        if self.points_mode() && self.object.is_none() {
            return self.delete_grip();
        }
        if self.object.is_some() {
            let (shut, free): (Vec<Object>, Vec<Object>) = self
                .picked_objects()
                .into_iter()
                .partition(|o| self.page().fixed(o.id));
            if free.is_empty() && shut.iter().any(|o| !o.locked) {
                return self.say(
                    "The layer is locked or hidden. Change that in Layers to delete the object",
                );
            }
            if free.is_empty() && !shut.is_empty() {
                return self.say("The object is locked. Untick “Locked” to delete it");
            }
            let n = free.len();
            for o in free {
                self.page_mut().take_object(o.id);
                self.free_line(&o);
            }
            self.select_object(None);
            self.deleted(if n == 1 {
                tr("The object is deleted").into()
            } else {
                tf("Objects deleted: {n}", &[&n])
            });
        } else if !self.panels.is_empty() {
            let ids = std::mem::take(&mut self.panels);
            let full = ids
                .iter()
                .filter_map(|id| self.page().panel(*id))
                .any(|k| k.objects().next().is_some());
            self.deleted(tf(
                if full {
                    "Panels deleted with their contents: {n}"
                } else {
                    "Panels deleted: {n}"
                },
                &[&ids.len()],
            ));
            aim::remove_panels(self.page_mut(), &ids);
        }
    }

    /// Removes the panel and lets its neighbours grow into the free place.
    pub fn give_place(&mut self, id: u64) {
        let was: Vec<Panel> = self.page().panels.clone();
        if fit::shaped(&was) {
            // The places in the layout grow, and the shapes stay on them.
            let mut plain = self.page().clone();
            plain.panels = fit::homes(&was);
            if !crate::geom::give_place(&mut plain, id) {
                return self.fail("No neighbouring panel fits this space");
            }
            let orig: Vec<Panel> = was.into_iter().filter(|k| k.id != id).collect();
            let edits: Vec<_> = plain
                .panels
                .iter()
                .map(|k| (k.id, fit::Edit::Home(k.nodes())))
                .collect();
            self.refit(&orig, &edits, false);
            self.panels.clear();
            return self.select_object(None);
        }
        if !crate::geom::give_place(self.page_mut(), id) {
            return self.fail("No neighbouring panel fits this space");
        }
        for k in &mut self.page_mut().panels {
            if let Some(old) = was.iter().find(|o| o.id == k.id && o.poly != k.poly) {
                *k = canvas::reflow(old, &k.nodes());
            }
        }
        self.panels.clear();
        self.select_object(None);
    }

    /// A line whose balloon disappears from the page goes back to the list.
    fn free_line(&mut self, o: &Object) {
        let (Kind::Bubble(BubbleObj { text, .. }) | Kind::Text(TextObj { text, .. })) = &o.kind
        else {
            return;
        };
        let items = crate::script::parse(&self.project.script);
        if let Some(k) = self.project.used_lines.iter().position(|i| {
            items
                .get(*i)
                .is_some_and(|it| crate::script::words(it) == Some(text.text.as_str()))
        }) {
            self.project.used_lines.remove(k);
        }
    }

    /// After edits in the script, lines already placed stay marked.
    pub fn script_changed(&mut self, old: &str) {
        let (a, b) = (
            crate::script::parse(old),
            crate::script::parse(&self.project.script),
        );
        let used = std::mem::take(&mut self.project.used_lines);
        if a.len() == b.len() {
            self.project.used_lines = used;
            return;
        }
        let mut left: Vec<Option<&str>> = used
            .iter()
            .filter_map(|i| a.get(*i))
            .map(crate::script::words)
            .collect();
        for (i, it) in b.iter().enumerate() {
            if let Some(k) =
                crate::script::words(it).and_then(|w| left.iter().position(|l| *l == Some(w)))
            {
                left.remove(k);
                self.project.used_lines.push(i);
            }
        }
    }

    pub fn duplicate(&mut self, o: &Object, shift: f32) {
        self.duplicate_all(std::slice::from_ref(o), shift);
    }

    /// Only one window covers the page at a time.
    pub fn close_windows(&mut self) {
        (
            self.start,
            self.export.open,
            self.show_webtoon,
            self.show_help,
        ) = (false, false, false, false);
    }

    /// A page with no panel, for a cover or one big picture.
    pub fn add_bare_page(&mut self) {
        self.add_page();
        self.page_mut().panels.clear();
    }

    pub fn add_strip(&mut self) {
        let mut p = Page::webtoon("Webtoon", 400.0);
        p.panels.push(Panel::new(
            crate::model::Rect::new(4.0, 12.0, 96.0, 90.0).poly(),
        ));
        self.project.pages.push(p);
        self.go_to(self.project.pages.len() - 1);
    }

    pub fn shift_page(&mut self, later: bool) {
        self.leave_pattern();
        let to = if later {
            self.page + 1
        } else {
            self.page.wrapping_sub(1)
        };
        if to < self.project.pages.len() {
            self.project.pages.swap(self.page, to);
            self.page = to;
        }
    }

    pub fn delete_page(&mut self) {
        self.leave_pattern();
        if self.project.pages.len() < 2 {
            return self.say("The only page stays");
        }
        let gone = self.project.pages.remove(self.page);
        self.deleted(tf("Page deleted: {}", &[&gone.name]));
        self.go_to(self.page.min(self.project.pages.len() - 1));
    }

    fn shortcuts(&mut self, ctx: &Context) {
        let asked = self.paste_wanted(ctx);
        if self.ask_save.is_some() || self.recovery.is_some() {
            return;
        }
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let hit = |k: Key| ctx.input(|i| i.key_pressed(k));
        if cmd && hit(Key::S) {
            self.save(shift);
        }
        // A hero card takes every other key. Escape closes it by itself.
        if self.card.is_some() {
            return;
        }
        if cmd && hit(Key::O) {
            self.leave(AfterSave::Open);
        }
        if cmd && hit(Key::E) {
            self.close_windows();
            if shift && self.export.last.is_some() {
                self.run_export(ctx, true);
            } else {
                self.open_export();
            }
        }
        if cmd && !shift && hit(Key::K) {
            self.palette = if self.palette.is_some() {
                None
            } else {
                Some(Default::default())
            };
            return;
        }
        // The window with commands takes every other key.
        if self.palette.is_some() {
            return;
        }
        if cmd && hit(Key::N) {
            self.close_windows();
            self.start = true;
        }
        // Zooms the page; the size of the program's own text is in the View menu.
        if cmd && (hit(Key::Plus) || hit(Key::Equals)) {
            self.zoom_by(1.25);
        }
        if cmd && hit(Key::Minus) {
            self.zoom_by(0.8);
        }
        if cmd && hit(Key::Num0) {
            self.view.fit = true;
        }
        if cmd && hit(Key::F) {
            if !matches!(self.tab, Tab::Panels | Tab::Text | Tab::Elements) {
                self.open_tab(Tab::Elements);
            }
            self.roomy = false;
            self.folded = false;
            self.find = true;
            return;
        }
        let typing = std::mem::replace(&mut self.typing, ctx.egui_wants_keyboard_input());
        if hit(Key::Escape) {
            if widgets::Dropper::waiting(ctx).is_some() {
                widgets::Dropper::stop(ctx);
                return;
            }
            // The first Escape only ends typing and the selection stays.
            if typing {
                self.editing = None;
                return;
            }
            // An open list or palette closes by itself.
            if egui::Popup::is_any_open(ctx) {
                return;
            }
            // Closes the small window first, only then stops the work on the canvas.
            if self.issues.take().is_some() {
                return;
            }
            if self.look_for.take().is_some() {
                return;
            }
            for w in [
                &mut self.export.open,
                &mut self.show_webtoon,
                &mut self.show_help,
                &mut self.phone.open,
            ] {
                if std::mem::take(w) {
                    return;
                }
            }
            if self.drag.is_none() && self.noded().is_some() {
                self.nodes = None;
                return;
            }
            if self.drag.is_none() && self.posed().is_some() {
                self.posing = None;
                return;
            }
            // With nothing to interrupt, Escape clears the selection.
            if self.editing.is_none()
                && self.drag.is_none()
                && self.tool == PanelTool::Edit
                && !self.bubble_pen
                && !self.tone_pen
                && self.line_pen.is_none()
            {
                if self.object.is_none() && self.panels.is_empty() {
                    self.page_asked = false;
                }
                self.select_object(None);
                self.panels.clear();
            }
            self.editing = None;
            let dragged = self.drag.take().is_some();
            if let Some(p) = (self.before_drag.take()).filter(|p| dragged && p.id == self.page().id)
            {
                *self.page_mut() = p;
            }
            if self.tab == Tab::Draw && !dragged {
                self.tab = self.back_tab;
            }
            self.bubble_pen = false;
            self.line_pen = None;
            self.tone_pen = false;
            self.tool = PanelTool::Edit;
        }
        // An open window takes the keys for itself: nothing on the page behind it may change.
        if self.export.open || self.start || self.show_webtoon || self.show_help {
            if self.export.open && !ctx.egui_wants_keyboard_input() && hit(Key::Enter) {
                self.export.go = true;
            }
            return;
        }
        // The same keys end writing as in other programs.
        if cmd && hit(Key::Enter) && ctx.text_edit_focused() {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f)
                }
            });
            self.editing = None;
            return;
        }
        // A button reached with the keyboard takes only the keys that press or move it.
        let button = ctx.egui_wants_keyboard_input() && !ctx.text_edit_focused();
        if button
            && [
                Key::Enter,
                Key::Space,
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
            ]
            .into_iter()
            .any(hit)
        {
            return;
        }
        if ctx.text_edit_focused() {
            // Undo right after adding a balloon removes the balloon, not letters.
            let fresh = self.object.and_then(|id| self.page().object(id)).is_some_and(|o| matches!(&o.kind, Kind::Bubble(BubbleObj { text, .. }) | Kind::Text(TextObj { text, .. }) if i18n::is(&text.text, "Type text") || (self.editing == Some(o.id) && text.text == self.text_before)));
            if fresh && cmd && !shift && hit(Key::Z) {
                ctx.memory_mut(|m| {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f)
                    }
                });
                self.step_history(true);
            }
            // A picture has no place in a text field, so it goes on the page.
            if asked {
                self.paste_from(ctx, paste::Place::Auto);
            }
            return;
        }
        if cmd && (hit(Key::Y) || (shift && hit(Key::Z))) {
            self.step_history(false);
        } else if cmd && hit(Key::Z) {
            self.step_history(true);
        }
        let (mut copy, cut, paste) = ctx.input(|i| {
            let has = |f: &dyn Fn(&egui::Event) -> bool| i.events.iter().any(f);
            let paste = i.events.iter().find_map(|e| match e {
                egui::Event::Paste(s) => Some((None, Some(s.clone()))),
                egui::Event::PasteImage(p) => Some((Some(p.clone()), None)),
                _ => None,
            });
            (
                has(&|e| matches!(e, egui::Event::Copy)),
                has(&|e| matches!(e, egui::Event::Cut)) && self.drag.is_none(),
                paste.or((i.modifiers.command && i.key_pressed(Key::V)).then_some((None, None))),
            )
        });
        if copy && shift {
            copy = false;
            self.copy_page(ctx);
        }
        let done = self.object.is_some();
        if let Some(o) = self.object.and_then(|id| self.page().object(id)).cloned() {
            if copy || cut {
                self.copy_picked(ctx);
            }
            if cut {
                self.delete_selection();
            }
            if cmd && hit(Key::D) {
                self.duplicate_all(&self.picked_objects(), 5.0);
            }
            if cmd && hit(Key::G) {
                self.regroup();
            }
            let step = if shift { 5.0 } else { 0.5 };
            let d = ctx.input(|i| {
                let k = |k| i.key_pressed(k) as i32 as f32;
                [
                    (k(Key::ArrowRight) - k(Key::ArrowLeft)) * step,
                    (k(Key::ArrowDown) - k(Key::ArrowUp)) * step,
                ]
            });
            if d != [0.0, 0.0] && self.look_for.is_some() {
                // With the faces open the arrows walk over them; with Shift over the poses.
                self.next_look(
                    (d[0].signum() * (d[0] != 0.0) as i32 as f32
                        + d[1].signum() * (d[1] != 0.0) as i32 as f32 * 5.0)
                        as i32,
                    !shift,
                );
            } else if d != [0.0, 0.0] {
                self.nudge(d);
                self.nudged = ctx.input(|i| i.time);
            }
            if hit(Key::Enter) && matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)) {
                self.editing = Some(o.id);
            }
            if hit(Key::Enter) && o.is_person() {
                self.look_for = if self.look_for.is_some() {
                    None
                } else {
                    Some(o.id)
                };
            }
            for (k, top) in [(Key::CloseBracket, true), (Key::OpenBracket, false)] {
                if cmd && hit(k) {
                    self.raise(&self.picked(), top);
                }
            }
            if !cmd && hit(Key::H) {
                self.mirror();
            }
            for (k, s) in [
                (Key::Num1, aim::Shot::Face),
                (Key::Num2, aim::Shot::Bust),
                (Key::Num3, aim::Shot::Whole),
            ] {
                if !cmd && hit(k) {
                    self.shoot(s);
                }
            }
        }
        if self.object.is_none() && !self.panels.is_empty() && (copy || cut) && !done {
            if cut && self.tab != Tab::Panels {
                self.say("A whole panel is selected. The key deletes it in the Panels tab");
            } else {
                self.copy_picked(ctx);
                if cut {
                    self.delete_selection();
                }
            }
        }
        if let Some((img, words)) = paste {
            self.paste(img, words);
        } else if asked {
            self.paste_from(ctx, paste::Place::Auto);
        } else if cmd && shift && hit(Key::R) {
            self.paste_from(ctx, paste::Place::Swap);
        } else {
            self.paste_tick(ctx);
        }
        if cmd && self.object.is_none() && self.panels.is_empty() && hit(Key::D) {
            self.duplicate_page();
        }
        if ctx.input(|i| i.modifiers.alt) {
            for (k, axis, at) in [
                (Key::A, 0, 0.0),
                (Key::H, 0, 0.5),
                (Key::D, 0, 1.0),
                (Key::W, 1, 0.0),
                (Key::V, 1, 0.5),
                (Key::S, 1, 1.0),
            ] {
                if hit(k) {
                    self.align(axis, at);
                }
            }
            return;
        }
        if cmd && hit(Key::A) && self.tab != Tab::Panels {
            self.pick_all();
        }
        if self.drag.is_none() && (hit(Key::Delete) || hit(Key::Backspace)) {
            if self.delete_node() {
                // Only a point of the line goes.
            } else if self.object.is_none() && !self.panels.is_empty() && self.tab != Tab::Panels {
                self.say("A whole panel is selected. The key deletes it in the Panels tab");
            } else {
                self.delete_selection();
            }
        }
        if cmd {
            return;
        }
        if self.tab == Tab::Draw {
            let things = self.thing().is_some();
            let b = &mut self.brush;
            let (w, least, most) = if things {
                (&mut b.rows[b.thing].1, 2.0, 120.0)
            } else {
                (&mut b.width, 0.1, 12.0)
            };
            if hit(Key::OpenBracket) {
                *w = (*w / 1.25).max(least);
            }
            if hit(Key::CloseBracket) {
                *w = (*w * 1.25).min(most);
            }
            if hit(Key::E) {
                self.brush.tool = if self.brush.tool == Tool::Eraser {
                    Tool::Pen
                } else {
                    Tool::Eraser
                };
            }
            if hit(Key::V) {
                self.tab = self.back_tab;
            }
        }
        if shift && hit(Key::B) {
            let d = self
                .last_bubble
                .clone()
                .unwrap_or(Drop::Bubble(BubbleShape::Oval));
            if self.tab == Tab::Draw || self.tab == Tab::Panels {
                self.open_tab(Tab::Bubbles);
            }
            return self.accept_drop(d, None);
        }
        for (t, _) in Tab::ALL {
            if !shift && hit(t.key()) {
                self.open_tab(t);
            }
        }
        if hit(Key::N) {
            self.open_tab(Tab::Panels);
            self.tool = PanelTool::Knife;
        }
        if hit(Key::G) {
            self.grey = !self.grey;
            self.drawn = None;
        }
        if hit(Key::P) {
            self.roomy = !self.roomy;
            self.view.fit = true;
        }
        if hit(Key::F) {
            self.view.fit = true;
        }
        if hit(Key::PageDown) && self.page + 1 < self.project.pages.len() {
            self.go_to(self.page + 1);
        }
        if hit(Key::PageUp) && self.page > 0 {
            self.go_to(self.page - 1);
        }
    }

    /// Starts writing in the text just added, right beside it on the page.
    pub fn write_here(&mut self) {
        self.editing = self.object;
        self.fresh_text = true;
        self.new_text = self.object;
    }

    /// Says what was deleted, with a button that brings it back.
    pub fn deleted(&mut self, what: String) {
        self.toast = Some((what, -1.0, self.undo.len()));
    }

    /// Opens a tab of the left panel, also when the panels are hidden.
    pub fn open_tab(&mut self, t: Tab) {
        if self.tab != t {
            // Every tab searches for something else.
            self.search.clear();
            if self.tab != Tab::Draw {
                self.back_tab = self.tab;
            }
        }
        self.tab = t;
        if self.roomy || self.folded {
            (self.roomy, self.folded) = (false, false);
            self.view.fit |= self.view.fitted;
        }
        self.editing = None;
    }

    /// Objects of the page in reading order: panel by panel, from the top.
    fn tour(&self, words: bool) -> Vec<u64> {
        let p = self.page();
        let ok = |o: &&Object| {
            o.visible
                && !o.locked
                && !o.fills_panel()
                && (!words || matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
        };
        let mut all = vec![];
        let mut add = |mut v: Vec<&Object>| {
            v.sort_by(|a, b| {
                a.pos[1]
                    .total_cmp(&b.pos[1])
                    .then(a.pos[0].total_cmp(&b.pos[0]))
            });
            all.extend(v.iter().map(|o| o.id));
        };
        for i in crate::convert::reading_order(&p.panels, self.project.rtl) {
            add(p.panels[i].objects().filter(ok).collect());
        }
        add(p
            .all_objects()
            .filter(ok)
            .filter(|o| p.owner(o.id).is_none())
            .collect());
        all
    }

    /// Tab on the page: the next object, and while writing the next text.
    fn step_object(&mut self, back: bool, words: bool) {
        let all = self.tour(words);
        let n = all.len();
        if n == 0 {
            return;
        }
        let now = self.object.and_then(|id| all.iter().position(|x| *x == id));
        let i = match now {
            Some(i) => (i + if back { n - 1 } else { 1 }) % n,
            // From a selected panel the walk starts inside it.
            None => self
                .panels
                .first()
                .and_then(|k| all.iter().position(|id| self.page().owner(*id) == Some(*k)))
                .unwrap_or(if back { n - 1 } else { 0 }),
        };
        if self.tab == Tab::Panels || self.tab == Tab::Draw {
            self.open_tab(Tab::Layers);
        }
        let editing = self.editing;
        self.panels.clear();
        self.select_object(Some(all[i]));
        self.editing = editing;
        if words {
            // Writing goes on where it was: on the page or in the right panel.
            self.focus_text = self.editing.is_none();
            self.editing = self.editing.map(|_| all[i]);
        }
        // An object outside the window comes into view.
        let (half, c) = (
            self.view.rect.size() / 2.0 / self.view.zoom,
            self.view.center,
        );
        if let Some(o) = self.page().object(all[i]).map(|o| o.pos)
            && ((o[0] - c[0]).abs() > half.x || (o[1] - c[1]).abs() > half.y)
        {
            self.view.center = o;
        }
    }

    /// Takes the Tab key before the interface does, when it means the page.
    fn catch_tab(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        let window = self.start
            || self.show_help
            || self.show_webtoon
            || self.export.open
            || self.card.is_some()
            || self.phone.open
            || self.issues.is_some()
            || self.ask_save.is_some()
            || self.recovery.is_some();
        let writing = self.editing.is_some()
            || (ctx.text_edit_focused()
                && ctx
                    .data(|d| d.get_temp(egui::Id::unique("writing")))
                    .unwrap_or(false));
        let free = writing
            || !(window || ctx.egui_wants_keyboard_input() || egui::Popup::is_any_open(ctx));
        let any = free && !self.tour(writing).is_empty();
        let mut steps = vec![];
        raw.events.retain_mut(|e| {
            let egui::Event::Key {
                key: Key::Tab,
                pressed,
                modifiers,
                ..
            } = e
            else {
                return true;
            };
            if modifiers.command {
                // Ctrl+Tab walks over the buttons.
                *modifiers = if modifiers.shift {
                    egui::Modifiers::SHIFT
                } else {
                    egui::Modifiers::NONE
                };
                return true;
            }
            if any && *pressed {
                steps.push(modifiers.shift);
            }
            !any
        });
        steps.into_iter().for_each(|b| self.step_object(b, writing));
    }

    /// Mirrors what is selected, apart from texts.
    pub fn mirror(&mut self) {
        for id in self.picked_free() {
            if let Some(o) = self
                .page_mut()
                .object_mut(id)
                .filter(|o| !matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
            {
                o.flip = !o.flip;
            }
        }
    }

    /// Close-up, bust or whole figure for the selected characters.
    pub fn shoot(&mut self, s: aim::Shot) {
        for id in self.picked_free() {
            let home = self
                .page()
                .owner(id)
                .and_then(|k| self.page().panel(k))
                .map_or(self.page().safe(), |k| k.bbox());
            if let Some(o) = self.page_mut().object_mut(id).filter(|o| o.is_person()) {
                aim::frame(o, s, home);
            }
        }
    }

    /// Gives every selected character the change made on one of them.
    pub fn change_looks(&mut self, old: &CharSpec, new: &CharSpec) {
        for id in self.picked_free() {
            if let Some(o) = self.page_mut().object_mut(id)
                && let Kind::Character(c) = &o.kind
            {
                let mut c = assets::with_change(c, old, new);
                if old.pose != new.pose {
                    // A ready pose replaces the one set by hand.
                    c.free = new.free.clone();
                }
                o.dress(c);
            } else if let Some(o) = self.page_mut().object_mut(id)
                && let Kind::Solid(s) = &o.kind
                && let Some(shown) = s.shown()
            {
                let mut c = assets::with_change(&shown, old, new);
                if old.pose != new.pose {
                    c.free = None;
                }
                let mut s = s.clone();
                s.choose(&shown, c);
                o.reshape(s);
            }
        }
    }

    /// The next face or pose of the selected characters.
    fn next_look(&mut self, by: i32, face: bool) {
        let one = self.object.and_then(|id| self.page().object(id));
        let Some(c) = one.and_then(Object::person) else {
            return;
        };
        let mut new = c.clone();
        fn turn<T: Copy + PartialEq>(all: &[(T, &str)], v: &mut T, by: i32) {
            let i = all.iter().position(|x| x.0 == *v).unwrap_or(0) as i32;
            *v = all[(i + by).rem_euclid(all.len() as i32) as usize].0;
        }
        match new.pet.as_mut().filter(|p| !p.human && !face) {
            Some(p) => turn(crate::pets::Stance::ALL, &mut p.stance, by),
            None if face => turn(assets::Face::ALL, &mut new.face, by),
            None => {
                turn(assets::Pose::ALL, &mut new.pose, by);
                new.free = None;
            }
        }
        self.change_looks(&c, &new);
    }

    fn sync_fills(&mut self) {
        let p = self.page_mut();
        sync_fills(p);
        aim::follow(p);
    }

    /// Orders a drawing of the visible part when the page or the view changed.
    fn refresh_preview(&mut self, ctx: &Context, visible: crate::model::Rect, scale: f32) {
        let mut page = self.shown_page();
        if let Some((from, to)) = self.try_on.take()
            && let Some(o) = self.object.and_then(|id| page.object_mut(id))
            && o.person().as_ref() == Some(&from)
        {
            if let Kind::Solid(s) = &o.kind {
                let mut s = s.clone();
                s.choose(&from, to);
                o.reshape(s);
            } else {
                o.dress(to);
            }
        }
        // Things show as they will be already while the line is being drawn.
        for (panel, layer, o) in self.growing() {
            page.insert(panel, &layer, o);
        }
        if self.drawn.as_ref() != Some(&page) {
            self.drawn = Some(page.clone());
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::unique("comic-colours"), self.project.colours(8))
            });
            self.serial += 1;
            self.asked = None;
        }
        // A graphics card takes pictures only up to some size; a wider window gets a slightly softer preview.
        let most = ctx.input(|i| i.max_texture_side) as f32 - 2.0;
        let scale = scale.min(most / visible.w().max(visible.h()).max(0.1));
        let q = |v: f32| (v * scale).round() as i32;
        let key = [
            q(visible.x0),
            q(visible.y0),
            q(visible.x1),
            q(visible.y1),
            (scale * 1000.0) as i32,
        ];
        if self.asked != Some(key) && visible.w() > 0.1 && visible.h() > 0.1 {
            self.asked = Some(key);
            self.worker.request(Request {
                page,
                rect: visible,
                scale,
                serial: self.serial,
            });
        }
        if let Some(f) = self.worker.take() {
            self.render_ms = f.millis;
            let mut f = f;
            if self.grey {
                for p in f.pixmap.data_mut().as_chunks_mut::<4>().0 {
                    let y = ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114 + 500)
                        / 1000) as u8;
                    *p = [y, y, y, p[3]];
                }
            }
            let img = egui::ColorImage::from_rgba_premultiplied(
                [f.pixmap.width() as usize, f.pixmap.height() as usize],
                f.pixmap.data(),
            );
            let t = ctx.load_texture("canvas", img, egui::TextureOptions::LINEAR);
            self.tex = Some((t, f.rect, f.page));
        }
    }

    // ------------------------------------------------------------- network

    pub fn start_search(&mut self, ctx: &Context, page: u32) {
        if self.online.off.contains(&self.online.query.source) {
            return;
        }
        self.online.query.page = page;
        if page == 0 {
            self.online.results.clear();
            self.online.thumbs.clear();
            self.online.checks.clear();
        }
        self.online.error = None;
        self.online.retry = None;
        let (q, c) = (self.online.query.clone(), ctx.clone());
        self.online.job = Some(online::spawn(
            move || c.request_repaint(),
            move || online::search(&q),
        ));
    }

    pub fn download(&mut self, h: Hit, at: Option<P>) {
        if self.online.downloads.iter().any(|d| d.0 == h) {
            return;
        }
        self.online.error = None;
        self.online.retry = None;
        self.say(tf("Downloading: {}", &[&h.title]));
        let hit = h.clone();
        let is_font = h.license.starts_with("OFL");
        let job = online::spawn(
            || {},
            move || {
                if is_font {
                    Ok((online::font(&hit.file)?, hit))
                } else {
                    online::download(&hit).map(|(d, h)| (vec![d], h))
                }
            },
        );
        self.online.downloads.push((h, at, job));
    }

    /// The finished photo goes to its object if that still exists.
    fn poll_photo(&mut self) {
        for n in (0..self.photo_jobs.len()).rev() {
            let Ok(r) = self.photo_jobs[n].job.try_recv() else {
                continue;
            };
            let PhotoJob { id, from, want, .. } = self.photo_jobs.remove(n);
            match r {
                Ok(new) => {
                    let o = self.project.every_page_mut().find_map(|p| p.object_mut(id));
                    // A photo swapped in the meantime is left alone.
                    if let Some(Kind::Image(i)) = o.map(|o| &mut o.kind).filter(|k| matches!(k, Kind::Image(i) if *i.origin.as_ref().unwrap_or(&i.asset) == from)) {
                        (i.asset, i.origin, i.photo) = (new.id, Some(from), want);
                    }
                }
                Err(e) => self.fail(e),
            }
        }
    }

    fn poll_network(&mut self, ctx: &Context) {
        self.poll_photo();
        self.poll_icons(ctx);
        if let Some(r) = self.online.job.as_ref().and_then(|j| j.try_recv().ok()) {
            self.online.job = None;
            match r {
                Ok(r) => {
                    // Pages of answers can overlap.
                    for h in r.hits {
                        if !self.online.results.iter().any(|o| o.file == h.file) {
                            self.online.results.push(h);
                        }
                    }
                    self.online.searched = r.searched;
                    self.online.more = r.more;
                }
                Err(e) => self.online.error = Some(e),
            }
        }
        for i in (0..self.online.downloads.len()).rev() {
            let Ok(r) = self.online.downloads[i].2.try_recv() else {
                continue;
            };
            let (h, at, _) = self.online.downloads.remove(i);
            match r {
                Ok((files, _)) if h.license.starts_with("OFL") => {
                    if crate::text::add_font(&h.title, files.clone()) {
                        let _ = self.library.add_font(&h.title, &files);
                        let miss = crate::text::missing_glyphs(&h.title, crate::text::POLISH);
                        if miss.is_empty() {
                            self.say(tf("The font {} is ready to use", &[&h.title]));
                        } else {
                            self.fail(tf(
                                "Font {} added, but it lacks these letters: {miss}",
                                &[&h.title, &miss],
                            ));
                        }
                    } else {
                        self.fail(tf("Could not read the font {}", &[&h.title]));
                    }
                }
                Ok((mut files, h)) => match self.store.import(
                    &h.title,
                    files.remove(0),
                    &h.license,
                    &h.page_url,
                    &h.author,
                ) {
                    Ok(a) => {
                        if let Err(e) = self.library.add(&a) {
                            self.fail(tf("Library: {e:#}", &[&format!("{:#}", e)]));
                        }
                        self.add_asset(&a, a.ext != "svg", None, at);
                        self.say(tf("Added: {}", &[&h.title]));
                    }
                    Err(e) => self.fail(format!("{}: {e:#}", h.title)),
                },
                Err(e) => {
                    // It stays in the panel too, because the status bar fades after a while.
                    let msg = format!("{}: {e}", h.title);
                    self.online.error = Some(tf(
                        "{msg}. You can also open the file’s page (the licence link under the thumbnail), save it and drop it on the window.",
                        &[&msg],
                    ));
                    self.online.retry = Some((h, at));
                    self.fail(msg);
                }
            }
        }
        for i in (0..self.online.checks.len()).rev() {
            let Ok(r) = self.online.checks[i].1.try_recv() else {
                continue;
            };
            let (url, _) = self.online.checks.remove(i);
            match r {
                Ok(h) => self
                    .online
                    .results
                    .iter_mut()
                    .filter(|o| o.page_url == url)
                    .for_each(|o| *o = h.clone()),
                // Another licence or no answer: the picture is not offered.
                Err(_) => self.online.results.retain(|o| o.page_url != url),
            }
        }
        for i in (0..self.online.thumbs.len()).rev() {
            let Ok(r) = self.online.thumbs[i].1.try_recv() else {
                continue;
            };
            let (url, _) = self.online.thumbs.remove(i);
            match r.ok().and_then(|d| crate::render::preview(&d, 260.0)) {
                Some(im) => {
                    let im = im.thumbnail(260, 260).to_rgba8();
                    let c = egui::ColorImage::from_rgba_unmultiplied(
                        [im.width() as usize, im.height() as usize],
                        &im,
                    );
                    self.thumbs
                        .insert(url.clone(), ctx.load_texture(url, c, Default::default()));
                }
                None => {
                    self.online.failed.insert(url);
                }
            }
        }
        if !self.online.downloads.is_empty()
            || self.online.job.is_some()
            || !self.online.thumbs.is_empty()
            || !self.online.checks.is_empty()
        {
            ctx.request_repaint_after_secs(0.15);
        }
    }

    /// Reads the licence of a picture before it is shown.
    pub fn check_license(&mut self, ctx: &Context, h: &Hit) {
        if self.online.checks.len() < 2 && !self.online.checks.iter().any(|c| c.0 == h.page_url) {
            let (h, c) = (h.clone(), ctx.clone());
            self.online.checks.push((
                h.page_url.clone(),
                online::spawn(move || c.request_repaint(), move || online::verified(&h)),
            ));
        }
    }

    /// A thumbnail from the network; at most four are fetched at once.
    pub fn web_thumb(&mut self, ctx: &Context, url: &str) -> Option<TextureHandle> {
        if let Some(t) = self.thumbs.get(url) {
            return Some(t.clone());
        }
        let known =
            self.online.failed.contains(url) || self.online.thumbs.iter().any(|t| t.0 == url);
        if !url.is_empty() && !known && self.online.thumbs.len() < 4 {
            let (u, c) = (url.to_string(), ctx.clone());
            self.online.thumbs.push((
                url.into(),
                online::spawn(move || c.request_repaint(), move || online::fetch(&u)),
            ));
        }
        None
    }

    /// A thumbnail of the whole page; for a strip only its beginning.
    pub fn page_thumb(
        &mut self,
        ctx: &Context,
        key: &str,
        make: impl FnOnce(&Store) -> Page,
    ) -> Option<TextureHandle> {
        if let Some(t) = self.thumbs.get(key) {
            return Some(t.clone());
        }
        if self.thumb_budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.thumb_budget = 0;
        let p = make(&self.store);
        let r = p.trim();
        let r = crate::model::Rect::new(r.x0, r.y0, r.x1, r.y1.min(r.x0 + r.w() * 1.5));
        let pm = self
            .store
            .render(&p, r, 360.0 / r.w().max(r.h()), false)
            .ok()?;
        let img = egui::ColorImage::from_rgba_premultiplied(
            [pm.width() as usize, pm.height() as usize],
            pm.data(),
        );
        let t = ctx.load_texture(key, img, Default::default());
        self.thumbs.insert(key.into(), t.clone());
        Some(t)
    }

    /// A thumbnail of an object drawn by the same code as the canvas.
    pub fn thumb(
        &mut self,
        ctx: &Context,
        key: &str,
        make: impl FnOnce() -> (Vec<Object>, P),
    ) -> Option<TextureHandle> {
        self.thumb_panel(ctx, key, || {
            let (objs, size) = make();
            let mut k = Panel::new(Rect::new(0.0, 0.0, size[0], size[1]).poly());
            k.border = Border::None;
            k.fill = None;
            for o in objs {
                if o.fills_panel() {
                    k.layer_mut(L_BG).objects.push(o);
                } else {
                    k.layer_mut(L_TEXT).objects.push(o);
                }
            }
            (k, size)
        })
    }

    /// A thumbnail of one panel on a sheet of the given size.
    pub fn thumb_panel(
        &mut self,
        ctx: &Context,
        key: &str,
        make: impl FnOnce() -> (Panel, P),
    ) -> Option<TextureHandle> {
        if let Some(t) = self.thumbs.get(key) {
            return Some(t.clone());
        }
        if self.thumb_budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.thumb_budget -= 1;
        let (k, size) = make();
        let mut p = Page::print("", size[0], size[1]);
        p.bleed = 0.0;
        p.bg = [PAPER.r(), PAPER.g(), PAPER.b()];
        p.panels = vec![k];
        self.draw_thumb(ctx, key, &p)
    }

    /// A thumbnail of a pattern, two tiles wide. It is made again only when the pattern changes.
    pub fn pattern_thumb(&mut self, ctx: &Context, id: u64) -> Option<TextureHandle> {
        let page = &self.project.patterns.iter().find(|p| p.page.id == id)?.page;
        if let Some((_, t)) = self.pattern_pictures.get(&id).filter(|x| x.0 == *page) {
            return Some(t.clone());
        }
        // Without a wrap the frame of the thumbnail would end at one tile.
        let mut p = page.clone();
        p.bg = if page.wrap.is_some_and(|w| w.clear) {
            [PAPER.r(), PAPER.g(), PAPER.b()]
        } else {
            page.bg
        };
        p.wrap = Some(Wrap::default());
        let seen = page.clone();
        let side = page.w.max(page.h) * 2.0;
        if p.objects.iter().any(|o| o.row().is_some()) {
            // Hundreds of trees or people take a while, so the window does not wait for them.
            if self
                .pattern_work
                .as_ref()
                .is_some_and(|w| w.2.is_finished())
                && let Some((id, page, work)) = self.pattern_work.take()
            {
                let img = work.join().ok().flatten().unwrap_or_default();
                let t = ctx.load_texture("pattern", img, Default::default());
                self.pattern_pictures.insert(id, (page, t));
                ctx.request_repaint();
            } else if self.pattern_work.is_none() {
                let store = self.store.clone();
                let work = std::thread::spawn(move || tile_picture(&store, &p));
                self.pattern_work = Some((id, seen, work));
            }
            ctx.request_repaint_after_secs(0.1);
            return self.pattern_pictures.get(&id).map(|x| x.1.clone());
        }
        let t = self.picture(
            ctx,
            "pattern",
            &p,
            crate::model::Rect::new(0.0, 0.0, side, side),
        )?;
        self.pattern_pictures.insert(id, (seen, t.clone()));
        Some(t)
    }

    fn draw_thumb(&mut self, ctx: &Context, key: &str, p: &Page) -> Option<TextureHandle> {
        let t = self.picture(ctx, key, p, p.trim())?;
        self.thumbs.insert(key.into(), t.clone());
        Some(t)
    }

    fn picture(
        &self,
        ctx: &Context,
        key: &str,
        p: &Page,
        r: crate::model::Rect,
    ) -> Option<TextureHandle> {
        let size = [r.w(), r.h()];
        // A much bigger picture would look ragged in a list.
        let scale = if key.starts_with("mini") { 60.0 } else { 190.0 } / size[0].max(size[1]);
        let pm = self.store.render(p, r, scale, false).ok()?;
        let img = egui::ColorImage::from_rgba_premultiplied(
            [pm.width() as usize, pm.height() as usize],
            pm.data(),
        );
        Some(ctx.load_texture(key, img, Default::default()))
    }

    /// A small picture of an object for the list of layers.
    /// A small picture of a whole panel for the list of layers.
    pub fn panel_mini(&mut self, ctx: &Context, k: &Panel) -> Option<TextureHandle> {
        let old = self.panel_minis.get(&k.id);
        if let Some((_, t)) = old.filter(|m| m.0 == *k) {
            return Some(t.clone());
        }
        let old = old.map(|m| m.1.clone());
        if self.thumb_budget == 0 || self.drag.is_some() {
            ctx.request_repaint();
            return old;
        }
        let key = format!("panel{}", k.id);
        self.forget_thumb(&key);
        let b = k.bbox();
        let t = self.thumb_panel(ctx, &key, || {
            let mut k = k.clone();
            aim::shift(&mut k, [-b.x0, -b.y0]);
            (k, [b.w().max(1.0), b.h().max(1.0)])
        })?;
        if self.panel_minis.len() > 200 {
            self.panel_minis.clear();
        }
        self.panel_minis.insert(k.id, (k.clone(), t.clone()));
        Some(t)
    }

    pub fn mini(&mut self, ctx: &Context, o: &Object) -> Option<TextureHandle> {
        let mut o = Object {
            pos: [o.size[0] / 2.0, o.size[1] / 2.0],
            rot: 0.0,
            visible: true,
            locked: false,
            pop: Pop::None,
            group: 0,
            ..o.clone()
        };
        let old = self.minis.get(&o.id);
        if let Some((_, t)) = old.filter(|m| m.0 == o) {
            return Some(t.clone());
        }
        let old = old.map(|m| m.1.clone());
        if self.thumb_budget == 0 || self.drag.is_some() {
            ctx.request_repaint();
            return old;
        }
        let key = format!("mini{}", o.id);
        self.forget_thumb(&key);
        let whole = o.clone();
        if let Kind::Bubble(b) = &mut o.kind {
            // Without the tail, which would stick out of the picture.
            b.tails.clear();
        }
        let size = [o.size[0].max(1.0), o.size[1].max(1.0)];
        let t = self.thumb_panel(ctx, &key, || {
            let mut k = Panel::new(Rect::new(0.0, 0.0, size[0], size[1]).poly());
            (k.border, k.fill) = (Border::None, None);
            k.layer_mut(L_TEXT).objects.push(o);
            (k, size)
        })?;
        if self.minis.len() > 600 {
            self.minis.clear();
        }
        self.minis.insert(whole.id, (whole, t.clone()));
        Some(t)
    }

    pub fn forget_thumb(&mut self, key: &str) {
        self.thumbs.remove(key);
    }
}

/// Asks for a file with the system window. The test robot gives the paths itself.
pub fn ask(dialog: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    if cfg!(test) {
        #[cfg(test)]
        return monkey::answer();
    }
    #[cfg(feature = "ui-test")]
    if let Some(p) = robot::next_path() {
        return Some(p);
    }
    dialog()
}

/// Voices out of a device speak with a lightning.
pub fn electric(s: BubbleShape) -> bool {
    matches!(s, BubbleShape::Radio | BubbleShape::Robot)
}

/// The project name without characters forbidden in file names.
pub fn file_name(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Windows keeps a few names for devices, and a path has a limited length.
    let s = s.chars().take(80).collect::<String>().trim().to_string();
    let up = s.to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&&*up)
        || (up.len() == 4
            && (up.starts_with("COM") || up.starts_with("LPT"))
            && up.ends_with(|c: char| c.is_ascii_digit()));
    match s {
        s if s.is_empty() => "comic".into(),
        s if device => format!("{s}_"),
        s => s,
    }
}

/// Objects that fill the panel take its place and size.
fn sync_fills(p: &mut Page) {
    for k in &mut p.panels {
        let b = k.bbox();
        for o in k.objects_mut().filter(|o| o.fills_panel()) {
            (o.pos, o.size) = (b.center(), [b.w(), b.h()]);
        }
    }
}

/// How many times wider the lettering will be with the new word.
fn wide(t: &TextStyle, new: &str) -> f32 {
    let w = |s: &str| {
        let t = TextStyle {
            text: s.into(),
            ..t.clone()
        };
        crate::text::layout(&t, 10.0, &|_, _| 1e6).map_or(0.0, |l| l.width())
    };
    (w(new) / w(&t.text).max(0.1)).clamp(0.05, 40.0)
}

/// Fits the object's size to the text after it changed.
pub fn refit(o: &mut Object) {
    // The size of a text on a line is the size of the line.
    if o.track.is_some() {
        return;
    }
    match &mut o.kind {
        // An empty balloon stays as it was: it waits for words, for example in a worksheet.
        Kind::Bubble(b) if b.text.text.trim().is_empty() => {}
        Kind::Bubble(b) if b.auto_size && b.shape != BubbleShape::Custom => {
            let new = bubble::auto_size(b);
            // The tail keeps its distance from the balloon's edge.
            for t in b.tails.iter_mut().filter(|t| t.mids.is_empty()) {
                for i in 0..2 {
                    t.tip[i] += t.tip[i].signum() * (new[i] - o.size[i]) / 2.0;
                }
            }
            o.size = new;
        }
        Kind::Text(t) if !t.stretch => {
            let w = o.size[0];
            let mut hold = -0.5;
            if let Some(f) = t.fit {
                hold = match f.hold {
                    Hold::Top => -0.5,
                    Hold::Middle => 0.0,
                    Hold::Bottom => 0.5,
                };
                let was = t.text.size_pt;
                t.text.size_pt = crate::text::biggest(&t.text, f.most_pt, w, f.height);
                t.outline_w *= t.text.size_pt / was.max(0.1);
            }
            if let Some(l) = crate::text::layout_in(&t.text, t.text.size_pt, w) {
                let h = l.tall().max(2.0);
                // The top edge stays in place, in a lower caption the bottom one.
                let top = o.to_page([0.0, o.size[1] * hold]);
                o.size[1] = h;
                let moved = o.to_page([0.0, h * hold]);
                o.pos = add(o.pos, sub(top, moved));
            }
        }
        _ => {}
    }
}

/// Letters of the window: Inter, one file with every weight.
fn letters_of_window(ctx: &Context) {
    const INTER: &[u8] = include_bytes!("../../assets/ui/InterVariable.ttf");
    let mut f = egui::FontDefinitions::default();
    // The built-in letters follow as a source of rare signs.
    let rest = f
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (name, weight, family) in [
        ("window", 400.0, egui::FontFamily::Proportional),
        ("window-bold", 600.0, egui::FontFamily::Name("bold".into())),
    ] {
        let tweak = egui::FontTweak {
            scale: 0.95,
            coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]),
            ..Default::default()
        };
        f.font_data.insert(
            name.into(),
            std::sync::Arc::new(egui::FontData::from_static(INTER).tweak(tweak)),
        );
        f.families.insert(
            family,
            std::iter::once(name.to_string())
                .chain(rest.iter().cloned())
                .collect(),
        );
    }
    // The typefaces for comics too, so that the list shows each of them in its own letters.
    for (name, data) in crate::text::BUNDLED.iter().copied() {
        f.font_data.insert(
            name.into(),
            std::sync::Arc::new(egui::FontData::from_static(data)),
        );
        f.families.insert(
            egui::FontFamily::Name(name.into()),
            std::iter::once(name.to_string())
                .chain(rest.iter().cloned())
                .collect(),
        );
    }
    ctx.set_fonts(f);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("real-bold"), true));
}

/// Which pattern, how it looks and the thread that draws it.
type PatternWork = (u64, Page, std::thread::JoinHandle<Option<egui::ColorImage>>);

/// A thumbnail of a pattern, two tiles wide: one tile is drawn and its pixels are repeated.
fn tile_picture(store: &Store, p: &Page) -> Option<egui::ColorImage> {
    const SIZE: usize = 190;
    let side = p.w.max(p.h) * 2.0;
    let tile = crate::model::Rect::new(0.0, 0.0, p.w, p.h);
    let pm = store.render(p, tile, SIZE as f32 / side, false).ok()?;
    let at = |i: usize, long: f32, n: u32| {
        ((i as f32 * side / SIZE as f32 / long).fract() * n as f32) as u32 % n
    };
    let mut img = egui::ColorImage::filled([SIZE; 2], Color32::TRANSPARENT);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let c = pm.pixel(at(x, p.w, pm.width()), at(y, p.h, pm.height()))?;
            img[(x, y)] = Color32::from_rgba_premultiplied(c.red(), c.green(), c.blue(), c.alpha());
        }
    }
    Some(img)
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        #[cfg(feature = "ui-test")]
        if let Some(r) = &mut self.robot {
            r.step(ctx, raw);
        }
        self.catch_clipboard(raw);
        self.catch_tab(ctx, raw);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        theme::follow(&ctx);
        canvas::note_touch(&ctx);
        // At 125% scale a one-pixel gap stays between panels. The background must not be black there.
        ui.painter().rect_filled(ui.max_rect(), 0, theme::desk());
        self.thumb_budget = 4;
        self.poll_network(&ctx);
        self.shortcuts(&ctx);
        // A pattern has no panels and no script.
        if self.pattern.is_some() && matches!(self.tab, Tab::Panels | Tab::Script)
            || self.pattern.is_some() && self.pattern_page().is_none()
        {
            self.leave_pattern();
        }
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            self.keep_open_card();
        }
        if self.close_later && self.export.job.is_none() {
            self.close_later = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if closing && self.export.job.is_some() {
            // Leaving now would cut the files in the middle. A second try ends the export early.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.close_later {
                let stop = &self.export.track.stop;
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            self.close_later = true;
            self.say("The export is still running. The program will close when it ends. Close it again to stop the export");
            self.status.1 = 600.0;
        } else if closing && self.unsaved() && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.ask_save = Some(AfterSave::Quit);
        }
        if self.quitting && !closing && self.export.job.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let title = format!(
            "{}{} – Kadrino",
            if self.dirty { "• " } else { "" },
            self.project.name
        );
        if ctx.input(|i| i.viewport().title.as_deref() != Some(&title)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        let subject = self
            .object
            .or(self.panels.first().copied())
            .unwrap_or(self.page().id);
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("subject"), subject));
        self.sync_fills();
        self.top_bar(ui);
        self.bottom_bar(ui);
        self.page_strip(ui);
        self.rail(ui);
        self.side_panel(ui);
        self.inspector_panel(ui);
        self.keep_ui_size(&ctx);
        self.canvas(ui);
        self.dialogs(&ctx);
        // On a narrow page the margin must not take the whole width.
        for p in &mut self.project.pages {
            p.margin = p.margin.min(p.w.min(p.h) / 2.0 - 1.0).max(0.0);
        }
        self.sync_fills();
        if self.heed_all() {
            ctx.request_repaint();
        }
        self.track_changes(&ctx);
        self.autosave(&ctx);
        if self.status.1 > 0.0 {
            self.status.1 -= ctx.input(|i| i.stable_dt).min(0.1) as f64;
            ctx.request_repaint_after_secs(0.1);
        }
        #[cfg(feature = "ui-test")]
        if let Some(r) = &self.robot {
            r.draw(&ctx);
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(t) = self.copying.take() {
            let _ = t.join();
        }
        if self.unsaved() && !self.quitting {
            // Closed from outside (such as a logout): the copy is left behind.
            if let Some(p) = storage::autosave_path() {
                let _ = storage::save(&p, &self.project, &self.store);
            }
        }
    }
}
