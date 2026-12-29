//! Layout templates described as a series of knife cuts, sorted by
//! the mood of the scene and not by geometry alone.
use crate::geom::{self, SHAPES};
use crate::model::{Page, Panel, Rect};

pub const MOODS: [&str; 11] = [
    "Fun",
    "Talk",
    "Action",
    "Tension",
    "Big moment",
    "Memory",
    "Calm",
    "Manga",
    "Strips of 4",
    "Spread",
    "Classic",
];

/// Other words people look for a mood with.
fn also(mood: &str) -> &'static str {
    match mood {
        "Action" => "fight chase run",
        "Talk" => "dialogue conversation",
        "Tension" => "fear scared mystery suspense",
        "Big moment" => "surprise ending",
        "Fun" => "joke laugh",
        "Memory" => "dream sleeping flashback",
        "Calm" => "silence quiet",
        "Spread" => "wide panorama",
        _ => "",
    }
}

/// A cut in fractions of the page area: x0, y0, x1, y1.
type Cut = (f32, f32, f32, f32);

pub struct Template {
    pub name: &'static str,
    pub moods: &'static [&'static str],
    pub hint: &'static str,
    pub cuts: &'static [Cut],
    /// Panels laid on top: x0, y0, x1, y1, shape number from `SHAPES`.
    pub insets: &'static [(f32, f32, f32, f32, usize)],
}

const fn h(y: f32) -> Cut {
    (0.0, y, 1.0, y)
}
const fn v(x: f32, y0: f32, y1: f32) -> Cut {
    (x, y0, x, y1)
}
/// A level split covering only a part of the width.
const fn hp(y: f32, x0: f32, x1: f32) -> Cut {
    (x0, y, x1, y)
}

macro_rules! t {
    ($n:literal, [$($m:literal),*], $hint:literal, [$($c:expr),* $(,)?] $(, [$($i:expr),*])?) => {
        Template { name: $n, moods: &[$($m),*], hint: $hint, cuts: &[$($c),*], insets: &[$($($i),*)?] }
    };
}

const T: f32 = 1.0 / 3.0;
const TT: f32 = 2.0 / 3.0;

pub static TEMPLATES: &[Template] = &[
    t!(
        "X marks the spot",
        ["Fun", "Action"],
        "Four triangles meet in the middle",
        [(0.0, 0.0, 1.0, 1.0), (1.0, 0.0, 0.0, 1.0)]
    ),
    t!(
        "Hand fan",
        ["Fun", "Action"],
        "Three panels spread like rays",
        [h(0.7), (0.42, 0.7, 0.2, 0.0), (0.58, 0.7, 0.8, 0.0)]
    ),
    t!(
        "Slanted bands",
        ["Fun", "Action"],
        "Everything rushes uphill",
        [
            (0.0, 0.36, 1.0, 0.12),
            (0.0, 0.62, 1.0, 0.38),
            (0.0, 0.88, 1.0, 0.64)
        ]
    ),
    t!(
        "Zigzag",
        ["Fun", "Action"],
        "The panels sway left and right",
        [
            (0.0, 0.2, 1.0, 0.3),
            (0.0, 0.55, 1.0, 0.45),
            (0.0, 0.7, 1.0, 0.8),
            (0.55, 0.2, 0.45, 0.55),
            (0.45, 0.45, 0.55, 0.8)
        ]
    ),
    t!(
        "Heart in the middle",
        ["Fun", "Big moment"],
        "The key moment inside a heart",
        [h(0.5)],
        [(0.2, 0.3, 0.8, 0.7, 8)]
    ),
    t!(
        "Star",
        ["Fun", "Big moment"],
        "A hero in a star between four panels",
        [h(0.5), v(0.5, 0.0, 0.5), v(0.5, 0.5, 1.0)],
        [(0.16, 0.26, 0.84, 0.74, 9)]
    ),
    t!(
        "Dream in a cloud",
        ["Fun", "Memory"],
        "A dream above the sleeping hero",
        [],
        [(0.3, 0.03, 0.98, 0.36, 10)]
    ),
    t!(
        "Bubbles",
        ["Fun", "Calm"],
        "Three circles on one big picture",
        [],
        [
            (0.04, 0.04, 0.46, 0.34, 1),
            (0.56, 0.3, 0.96, 0.58, 1),
            (0.06, 0.62, 0.5, 0.94, 1)
        ]
    ),
    t!(
        "Bolt",
        ["Fun", "Action"],
        "A lightning bolt splits two worlds",
        [v(0.5, 0.0, 1.0)],
        [(0.24, 0.12, 0.76, 0.88, 11)]
    ),
    t!(
        "Gates",
        ["Fun"],
        "Four gates, something different behind each",
        [],
        [
            (0.02, 0.06, 0.47, 0.49, 13),
            (0.53, 0.06, 0.98, 0.49, 13),
            (0.02, 0.54, 0.47, 0.97, 13),
            (0.53, 0.54, 0.98, 0.97, 13)
        ]
    ),
    t!(
        "Arrows",
        ["Fun", "Classic"],
        "Arrows show what to read next",
        [h(T), h(TT)],
        [
            (0.04, 0.03, 0.62, 0.28, 15),
            (0.04, 0.37, 0.62, 0.62, 15),
            (0.04, 0.71, 0.62, 0.96, 15)
        ]
    ),
    t!(
        "Honeycomb",
        ["Fun"],
        "Five hexagons as in a hive",
        [],
        [
            (0.0, 0.0, 0.53, 0.32, 5),
            (0.47, 0.17, 1.0, 0.49, 5),
            (0.0, 0.34, 0.53, 0.66, 5),
            (0.47, 0.51, 1.0, 0.83, 5),
            (0.0, 0.68, 0.53, 1.0, 5)
        ]
    ),
    t!(
        "Paw",
        ["Fun"],
        "A big panel and four small ones like a dog’s paw print",
        [],
        [
            (0.18, 0.42, 0.82, 0.96, 1),
            (0.02, 0.25, 0.27, 0.45, 1),
            (0.24, 0.05, 0.49, 0.26, 1),
            (0.51, 0.05, 0.76, 0.26, 1),
            (0.73, 0.25, 0.98, 0.45, 1)
        ]
    ),
    t!(
        "Staircase",
        ["Fun", "Action"],
        "The action goes down step by step",
        [],
        [
            (0.02, 0.02, 0.5, 0.25, 0),
            (0.18, 0.27, 0.66, 0.49, 0),
            (0.34, 0.51, 0.82, 0.73, 0),
            (0.5, 0.75, 0.98, 0.98, 0)
        ]
    ),
    t!(
        "Little house",
        ["Fun", "Talk"],
        "What happens in every window",
        [],
        [
            (0.02, 0.02, 0.98, 0.32, 6),
            (0.08, 0.36, 0.48, 0.64, 0),
            (0.52, 0.36, 0.92, 0.64, 0),
            (0.08, 0.68, 0.48, 0.96, 0),
            (0.52, 0.68, 0.92, 0.96, 13)
        ]
    ),
    t!(
        "Duel",
        ["Fun", "Action"],
        "Two rivals and a clash in the middle",
        [(0.66, 0.0, 0.34, 1.0)],
        [(0.24, 0.36, 0.76, 0.64, 2)]
    ),
    t!(
        "Jigsaw",
        ["Fun"],
        "Six puzzle pieces",
        [],
        [
            (0.0, 0.0, 0.5319, 0.3623, 16),
            (0.4681, 0.0, 1.0, 0.3623, 16),
            (0.0, 0.3188, 0.5319, 0.6811, 16),
            (0.4681, 0.3188, 1.0, 0.6811, 16),
            (0.0, 0.6377, 0.5319, 1.0, 16),
            (0.4681, 0.6377, 1.0, 1.0, 16)
        ]
    ),
    t!(
        "Snail",
        ["Fun", "Tension"],
        "Panels curl up and shrink towards the middle",
        [
            v(0.55, 0.0, 1.0),
            hp(0.46, 0.55, 1.0),
            v(0.8, 0.46, 1.0),
            hp(0.74, 0.55, 0.8)
        ]
    ),
    t!(
        "Whole page",
        ["Big moment", "Classic"],
        "One panel: an opening or a climax",
        []
    ),
    t!(
        "Two bands",
        ["Calm", "Classic"],
        "Two wide views of a place",
        [h(0.5)]
    ),
    t!(
        "Three bands",
        ["Calm", "Memory", "Classic"],
        "A slow, cinematic pace",
        [h(T), h(TT)]
    ),
    t!(
        "Grid 2×2",
        ["Talk", "Classic"],
        "An even pace of talk",
        [h(0.5), v(0.5, 0.0, 0.5), v(0.5, 0.5, 1.0)]
    ),
    t!(
        "Grid 2×3",
        ["Talk", "Classic"],
        "A standard dialogue page",
        [h(T), h(TT), v(0.5, 0.0, T), v(0.5, T, TT), v(0.5, TT, 1.0)]
    ),
    t!(
        "Grid 3×3",
        ["Talk", "Tension", "Classic"],
        "Nine panels: dense, rhythmic storytelling",
        [
            h(T),
            h(TT),
            v(T, 0.0, T),
            v(TT, 0.0, T),
            v(T, T, TT),
            v(TT, T, TT),
            v(T, TT, 1.0),
            v(TT, TT, 1.0)
        ]
    ),
    t!(
        "Rows 2-1-2",
        ["Talk", "Classic"],
        "A wide panel in the middle gives a breather",
        [h(T), h(TT), v(0.5, 0.0, T), v(0.42, TT, 1.0)]
    ),
    t!(
        "Rows 1-2-1",
        ["Calm", "Classic"],
        "Place, talk, punchline",
        [h(0.36), h(0.66), v(0.5, 0.36, 0.66)]
    ),
    t!(
        "Rows 1-3",
        ["Talk"],
        "An opening shot and three reactions",
        [h(0.6), v(T, 0.6, 1.0), v(TT, 0.6, 1.0)]
    ),
    t!(
        "Rows 3-1",
        ["Tension", "Big moment"],
        "Three short panels and a strong hit",
        [h(0.32), v(T, 0.0, 0.32), v(TT, 0.0, 0.32)]
    ),
    t!(
        "Ping-pong",
        ["Talk"],
        "Alternating shots of two speakers",
        [
            h(0.25),
            h(0.5),
            h(0.75),
            v(0.62, 0.0, 0.25),
            v(0.38, 0.25, 0.5),
            v(0.62, 0.5, 0.75),
            v(0.38, 0.75, 1.0)
        ]
    ),
    t!(
        "Talk with a reaction",
        ["Talk"],
        "A small reaction panel next to a big shot",
        [
            h(0.5),
            v(0.68, 0.0, 0.5),
            hp(0.25, 0.68, 1.0),
            v(0.32, 0.5, 1.0),
            hp(0.75, 0.0, 0.32)
        ]
    ),
    t!(
        "Slanted duel",
        ["Action"],
        "Two slanted clash panels and the outcome",
        [h(0.62), (0.62, 0.0, 0.38, 0.62)]
    ),
    t!(
        "Flurry of blows",
        ["Action", "Manga"],
        "Slanted cuts speed up the action",
        [
            (0.0, 0.3, 1.0, 0.22),
            (0.0, 0.62, 1.0, 0.7),
            (0.58, 0.0, 0.46, 0.3),
            (0.36, 0.22, 0.52, 0.7),
            (0.6, 0.6, 0.48, 1.0)
        ]
    ),
    t!(
        "Lightning",
        ["Action"],
        "A zigzag leads the eye down the page",
        [(0.0, 0.36, 1.0, 0.24), (0.0, 0.6, 1.0, 0.74)]
    ),
    t!(
        "Chase",
        ["Action"],
        "Narrow bands give a sense of speed",
        [
            (0.0, 0.2, 1.0, 0.16),
            (0.0, 0.4, 1.0, 0.36),
            (0.0, 0.6, 1.0, 0.56),
            (0.0, 0.8, 1.0, 0.76)
        ]
    ),
    t!(
        "Explosion in the centre",
        ["Action", "Big moment"],
        "A panel bursting over the rest",
        [h(0.5), v(0.5, 0.0, 0.5), v(0.5, 0.5, 1.0)],
        [(0.2, 0.28, 0.8, 0.72, 2)]
    ),
    t!(
        "Shattered page",
        ["Action", "Big moment"],
        "Irregular shards",
        [
            (0.0, 0.42, 1.0, 0.56),
            (0.44, 0.0, 0.62, 0.5),
            (0.3, 0.45, 0.18, 1.0),
            (0.72, 0.5, 0.56, 1.0)
        ]
    ),
    t!(
        "Closing in",
        ["Tension"],
        "Panels shrink, the pulse quickens",
        [
            h(0.4),
            h(0.66),
            h(0.84),
            v(0.5, 0.66, 0.84),
            v(T, 0.84, 1.0),
            v(TT, 0.84, 1.0)
        ]
    ),
    t!(
        "Slow push-in",
        ["Tension"],
        "Four equal bands: a step-by-step close-up",
        [h(0.25), h(0.5), h(0.75)]
    ),
    t!(
        "Narrow slits",
        ["Tension", "Manga"],
        "Upright strips like a held breath",
        [
            h(0.55),
            v(0.25, 0.0, 0.55),
            v(0.5, 0.0, 0.55),
            v(0.75, 0.0, 0.55)
        ]
    ),
    t!(
        "Eye in the gap",
        ["Tension"],
        "A narrow level detail between big panels",
        [h(0.42), h(0.56)]
    ),
    t!(
        "The reveal",
        ["Big moment"],
        "A small teaser panel and a grand reveal",
        [h(0.24), v(0.6, 0.0, 0.24)]
    ),
    t!(
        "Panel in a panel",
        ["Big moment", "Calm"],
        "A close-up laid over a full page",
        [],
        [(0.62, 0.05, 0.95, 0.27, 0)]
    ),
    t!(
        "Big with a column",
        ["Big moment", "Talk"],
        "A full-height hero and three details",
        [v(0.64, 0.0, 1.0), hp(T, 0.64, 1.0), hp(TT, 0.64, 1.0)]
    ),
    t!(
        "Close-up in a circle",
        ["Big moment", "Memory"],
        "A round panel over two bands",
        [h(0.5)],
        [(0.3, 0.36, 0.7, 0.64, 1)]
    ),
    t!(
        "Photo album",
        ["Memory"],
        "Loose panels like photos in an album",
        [
            h(0.36),
            h(0.7),
            v(0.42, 0.0, 0.36),
            v(0.6, 0.36, 0.7),
            v(0.36, 0.7, 1.0)
        ]
    ),
    t!(
        "Torn memory",
        ["Memory"],
        "A ragged panel of the past in the middle",
        [h(0.3), h(0.7)],
        [(0.0, 0.3, 1.0, 0.7, 7)]
    ),
    t!(
        "Landscape and details",
        ["Calm"],
        "A wide shot, then three small things",
        [h(0.46), h(0.72), v(0.5, 0.46, 0.72)]
    ),
    t!(
        "Manga: 3 rows",
        ["Manga"],
        "Two, one, three: a typical manga rhythm",
        [
            h(0.3),
            h(0.64),
            v(0.55, 0.0, 0.3),
            v(0.3, 0.64, 1.0),
            v(0.66, 0.64, 1.0)
        ]
    ),
    t!(
        "Manga: slant",
        ["Manga", "Action"],
        "A slanted middle between calm rows",
        [
            h(0.28),
            h(0.7),
            v(0.6, 0.0, 0.28),
            (0.62, 0.28, 0.38, 0.7),
            v(0.4, 0.7, 1.0)
        ]
    ),
    t!(
        "Manga: tower",
        ["Manga"],
        "A tall character panel next to three small ones",
        [
            v(0.42, 0.0, 1.0),
            hp(0.3, 0.42, 1.0),
            hp(0.66, 0.42, 1.0),
            v(0.7, 0.3, 0.66)
        ]
    ),
    t!(
        "Steps",
        ["Classic", "Manga"],
        "Shifted row splits",
        [
            h(T),
            h(TT),
            v(0.62, 0.0, T),
            v(0.36, T, TT),
            v(0.55, TT, 1.0)
        ]
    ),
    t!(
        "Strip of 3 panels",
        ["Classic", "Talk"],
        "A gag in three beats",
        [v(T, 0.0, 1.0), v(TT, 0.0, 1.0)]
    ),
    t!(
        "Strip of 4 panels",
        ["Classic", "Talk"],
        "The classic newspaper strip",
        [v(0.25, 0.0, 1.0), v(0.5, 0.0, 1.0), v(0.75, 0.0, 1.0)]
    ),
    // Layouts for two pages side by side; upright cuts avoid the fold or lie exactly on it.
    t!(
        "Panorama and four",
        ["Spread"],
        "A grand view across both pages and four panels below",
        [
            h(0.6),
            v(0.5, 0.6, 1.0),
            v(0.25, 0.6, 1.0),
            v(0.75, 0.6, 1.0)
        ]
    ),
    t!(
        "Band across the middle",
        ["Spread"],
        "The action runs across both pages",
        [
            h(0.3),
            h(0.7),
            v(0.5, 0.0, 0.3),
            v(0.25, 0.0, 0.3),
            v(0.75, 0.0, 0.3),
            v(0.5, 0.7, 1.0)
        ]
    ),
    t!(
        "Slanted battle",
        ["Spread", "Action"],
        "A slanted clash on two pages",
        [
            (0.0, 0.66, 1.0, 0.34),
            (0.3, 0.0, 0.24, 0.6),
            (0.76, 0.4, 0.7, 1.0)
        ]
    ),
    t!(
        "Page and scene",
        ["Spread"],
        "A rhythm of small panels on the left, a grand scene on the right",
        [
            v(0.5, 0.0, 1.0),
            hp(T, 0.0, 0.5),
            hp(TT, 0.0, 0.5),
            v(0.25, T, TT)
        ]
    ),
    t!(
        "Two pages together",
        ["Spread"],
        "Ordinary pages with one shared bottom",
        [h(TT), v(0.5, 0.0, TT), hp(T, 0.0, 0.5), hp(T, 0.5, 1.0)]
    ),
    // Classic page splits by rows.
    t!(
        "Rows 1-2",
        ["Classic", "Calm"],
        "A wide shot and two reactions",
        [h(0.5), v(0.5, 0.5, 1.0)]
    ),
    t!(
        "Rows 2-1",
        ["Classic", "Big moment"],
        "Two panels and a strong ending",
        [h(0.4), v(0.5, 0.0, 0.4)]
    ),
    t!(
        "Rows 1-2, slanted",
        ["Classic", "Action"],
        "A wide shot above a slanted cut",
        [(0.0, 0.62, 1.0, 0.5), v(0.56, 0.5, 1.0)]
    ),
    t!(
        "Rows 2-1, slanted",
        ["Classic", "Action"],
        "Two tall panels with a leaning border",
        [h(0.74), (0.26, 0.0, 0.4, 0.74)]
    ),
    t!(
        "Low and tall",
        ["Classic", "Tension"],
        "A short intro and a big scene",
        [h(0.3)]
    ),
    t!(
        "Tall and low",
        ["Classic", "Calm"],
        "A big scene and a short punchline",
        [h(0.72)]
    ),
    t!(
        "Rows 2-2, shifted",
        ["Classic", "Talk"],
        "The splits miss each other between rows",
        [h(0.5), v(0.36, 0.0, 0.5), v(0.62, 0.5, 1.0)]
    ),
    t!(
        "Rows 1-1-2",
        ["Classic", "Talk"],
        "Two views of a place and an exchange",
        [h(0.3), h(0.62), v(0.45, 0.62, 1.0)]
    ),
    t!(
        "Rows 2-1-1",
        ["Classic"],
        "A talk that slows down",
        [h(0.36), h(0.68), v(0.55, 0.0, 0.36)]
    ),
    t!(
        "Tall on the right",
        ["Classic", "Talk"],
        "Two small panels beside a tall one, a band below",
        [h(0.62), v(0.5, 0.0, 0.62), hp(0.31, 0.0, 0.5)]
    ),
    t!(
        "Tall at the bottom",
        ["Classic"],
        "A band on top, below it two small panels and a tall one",
        [h(0.34), v(0.45, 0.34, 1.0), hp(0.67, 0.0, 0.45)]
    ),
    t!(
        "Two slants",
        ["Classic", "Action"],
        "A slanted middle between straight panels",
        [
            (0.0, 0.28, 1.0, 0.2),
            (0.0, 0.46, 1.0, 0.56),
            v(0.62, 0.46, 1.0)
        ]
    ),
    t!(
        "Rows 2-2-1",
        ["Classic", "Talk"],
        "Four panels of talk and a punchline",
        [h(0.32), h(0.64), v(0.42, 0.0, 0.32), v(0.62, 0.32, 0.64)]
    ),
    t!(
        "Rows 1-2-2",
        ["Classic", "Talk"],
        "A scene opener and four panels of talk",
        [h(0.36), h(0.68), v(0.4, 0.36, 0.68), v(0.6, 0.68, 1.0)]
    ),
    t!(
        "Rows 2-1-2, slanted",
        ["Classic", "Action"],
        "Leaning rows add movement",
        [
            (0.0, 0.42, 1.0, 0.32),
            h(0.7),
            v(0.4, 0.0, 0.42),
            v(0.62, 0.7, 1.0)
        ]
    ),
    t!(
        "Rows 2-1-3",
        ["Classic", "Manga"],
        "Talk, a pause and three quick panels",
        [
            h(0.34),
            h(0.62),
            v(0.36, 0.0, 0.34),
            v(T, 0.62, 1.0),
            v(TT, 0.62, 1.0)
        ]
    ),
    t!(
        "Rows 2-3",
        ["Classic", "Action"],
        "Two tall slanted panels and three small ones",
        [
            h(0.62),
            (0.44, 0.0, 0.54, 0.62),
            v(T, 0.62, 1.0),
            v(TT, 0.62, 1.0)
        ]
    ),
    t!(
        "Rows 2-1-2-1",
        ["Classic", "Talk"],
        "Four rows, busy and calm in turn",
        [
            h(0.27),
            h(0.5),
            h(0.76),
            v(0.42, 0.0, 0.27),
            v(0.58, 0.5, 0.76)
        ]
    ),
    t!(
        "Ladder and tall",
        ["Classic", "Tension"],
        "Three small panels by a tall one, two below",
        [
            h(0.62),
            v(0.46, 0.0, 0.62),
            hp(0.2, 0.0, 0.46),
            hp(0.41, 0.0, 0.46),
            v(0.6, 0.62, 1.0)
        ]
    ),
    // Strips of four panels, read down the column.
    t!(
        "Two strips of 4",
        ["Strips of 4"],
        "Two jokes side by side, four panels each",
        [v(0.5, 0.0, 1.0), h(0.25), h(0.5), h(0.75)]
    ),
    t!(
        "Two strips of 4 with titles",
        ["Strips of 4"],
        "Each strip has room for a title on top",
        [v(0.5, 0.0, 1.0), h(0.08), h(0.31), h(0.54), h(0.77)]
    ),
    t!(
        "Two strips under a title",
        ["Strips of 4"],
        "A shared title above eight panels",
        [h(0.08), v(0.5, 0.08, 1.0), h(0.31), h(0.54), h(0.77)]
    ),
    t!(
        "Strip of 4 on the left",
        ["Strips of 4"],
        "Four panels and a tall picture beside them",
        [
            v(0.45, 0.0, 1.0),
            hp(0.25, 0.0, 0.45),
            hp(0.5, 0.0, 0.45),
            hp(0.75, 0.0, 0.45)
        ]
    ),
    t!(
        "Strip of 4 on the right",
        ["Strips of 4"],
        "A tall picture and four panels beside it",
        [
            v(0.55, 0.0, 1.0),
            hp(0.25, 0.55, 1.0),
            hp(0.5, 0.55, 1.0),
            hp(0.75, 0.55, 1.0)
        ]
    ),
    t!(
        "Titled strip of 4 on the left",
        ["Strips of 4"],
        "A title and four panels by a tall picture",
        [
            v(0.45, 0.0, 1.0),
            hp(0.08, 0.0, 0.45),
            hp(0.31, 0.0, 0.45),
            hp(0.54, 0.0, 0.45),
            hp(0.77, 0.0, 0.45)
        ]
    ),
    t!(
        "Titled strip of 4 on the right",
        ["Strips of 4"],
        "A tall picture, beside it a title and four panels",
        [
            v(0.55, 0.0, 1.0),
            hp(0.08, 0.55, 1.0),
            hp(0.31, 0.55, 1.0),
            hp(0.54, 0.55, 1.0),
            hp(0.77, 0.55, 1.0)
        ]
    ),
    t!(
        "4 panels on top",
        ["Strips of 4", "Classic"],
        "Four small panels above a big scene",
        [h(0.5), h(0.25), v(0.5, 0.0, 0.25), v(0.5, 0.25, 0.5)]
    ),
    t!(
        "4 panels at the bottom",
        ["Strips of 4", "Classic"],
        "A big scene and four small panels below",
        [h(0.5), h(0.75), v(0.5, 0.5, 0.75), v(0.5, 0.75, 1.0)]
    ),
    t!(
        "Title and 4 panels on top",
        ["Strips of 4"],
        "A title, four small panels and a big scene",
        [
            h(0.08),
            h(0.31),
            h(0.54),
            v(0.5, 0.08, 0.31),
            v(0.5, 0.31, 0.54)
        ]
    ),
    t!(
        "Title and 4 panels at the bottom",
        ["Strips of 4"],
        "A big scene, below it a title and four panels",
        [
            h(0.46),
            h(0.54),
            h(0.77),
            v(0.5, 0.54, 0.77),
            v(0.5, 0.77, 1.0)
        ]
    ),
];

/// How many panels each template has.
pub fn counts() -> &'static [usize] {
    static N: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        let page = Page::print("", 210.0, 297.0);
        TEMPLATES.iter().map(|t| t.panels(&page).len()).collect()
    })
}

impl Template {
    /// A plain grid: straight cuts and nothing on top.
    pub fn plain(&self) -> bool {
        self.insets.is_empty()
            && self.cuts.len() < 6
            && self.cuts.iter().all(|c| c.0 == c.2 || c.1 == c.3)
            && !self.moods.contains(&"Spread")
    }

    pub fn matches(&self, mood: Option<&str>, query: &str) -> bool {
        let q = query.trim();
        let hit = |t: &str| crate::assets::found(q, t);
        let other = crate::i18n::search_words(q);
        mood.is_none_or(|m| self.moods.contains(&m))
            && (q.is_empty()
                || hit(self.name)
                || hit(self.hint)
                || self
                    .moods
                    .iter()
                    .any(|m| hit(m) || also(m).split(' ').any(|w| crate::assets::found(&other, w))))
    }

    /// Builds the template's panels on a page with the given size and gutters.
    pub fn panels(&self, page: &Page) -> Vec<Panel> {
        let r = page.safe();
        let mut p = Page {
            panels: vec![Panel::new(r.poly())],
            objects: vec![],
            ..page.clone()
        };
        let at = |x: f32, y: f32| [r.x0 + r.w() * x, r.y0 + r.h() * y];
        // A cut takes half a gap from both sides, so the places are computed to make the rows come out even.
        let (gx, gy) = (page.gutter_x, page.gutter_y);
        let mid = |x: f32, y: f32| {
            [
                r.x0 - gx / 2.0 + (r.w() + gx) * x,
                r.y0 - gy / 2.0 + (r.h() + gy) * y,
            ]
        };
        for &(x0, y0, x1, y1) in self.cuts {
            geom::knife(&mut p, mid(x0, y0), mid(x1, y1));
        }
        for &(x0, y0, x1, y1, s) in self.insets {
            let (a, b) = (at(x0, y0), at(x1, y1));
            let mut k = Panel::new(geom::shape(SHAPES[s], Rect::new(a[0], a[1], b[0], b[1])));
            k.border_w = 0.9;
            p.panels.push(k);
        }
        if self.moods.contains(&"Memory") {
            for k in &mut p.panels {
                k.radius = 4.0;
            }
        }
        p.panels
    }
}

pub fn grid(page: &Page, rows: usize, cols: usize) -> Vec<Panel> {
    let r = page.safe();
    let (rows, cols) = (rows.max(1), cols.max(1));
    let w = (r.w() - page.gutter_x * (cols - 1) as f32) / cols as f32;
    let h = (r.h() - page.gutter_y * (rows - 1) as f32) / rows as f32;
    (0..rows * cols)
        .map(|i| {
            let (x, y) = (
                r.x0 + (i % cols) as f32 * (w + page.gutter_x),
                r.y0 + (i / cols) as f32 * (h + page.gutter_y),
            );
            Panel::new(Rect::new(x, y, x + w, y + h).poly())
        })
        .collect()
}

/// Puts on a new layout, moving the contents of the old panels in reading
/// order. What is left over goes to the last panel.
pub fn apply(page: &mut Page, mut fresh: Vec<Panel>, rtl: bool) {
    if fresh.is_empty() {
        return;
    }
    let old = crate::convert::reading_order(&page.panels, rtl);
    let order = crate::convert::reading_order(&fresh, rtl);
    let mut spare = std::mem::take(&mut page.spare);
    for (i, &src) in old.iter().enumerate() {
        let dst = order[i.min(order.len() - 1)];
        let from = &page.panels[src];
        let (a, b) = (from.bbox(), fresh[dst].bbox());
        let overflow = i >= order.len();
        if overflow {
            let mut kept = from.layers.clone();
            kept.iter_mut()
                .for_each(|l| l.objects.retain(|o| o.fills_panel()));
            kept.retain(|l| !l.objects.is_empty());
            if !kept.is_empty() {
                spare.push(kept);
            }
        }
        for l in &from.layers {
            let same = fresh[dst].layer_mut(&l.name);
            if !overflow {
                (same.visible, same.locked, same.opacity, same.export) =
                    (l.visible, l.locked, l.opacity, l.export);
            }
            for o in &l.objects {
                if o.edge || overflow && o.fills_panel() {
                    continue;
                }
                let mut o = o.clone();
                let w = o.size[0];
                crate::convert::remap(&mut o, a, b);
                if matches!(o.kind, crate::model::Kind::Bubble(_)) {
                    // Balloons change half as much, so that they stay readable.
                    o.scale((w / o.size[0]).sqrt());
                }
                same.objects.push(o);
            }
        }
        if !overflow {
            fresh[dst].fill = from.fill;
            // A border chosen by the person travels with the contents; a plain one gives way
            // to the border from the layout.
            let plain = Panel::new(vec![]);
            // A single picture to the edges had no frame because it needed none.
            let bare =
                old.len() == 1 && order.len() > 1 && from.border == crate::model::Border::None;
            if !bare && (from.border, from.border_color) != (plain.border, plain.border_color)
                || !(from.border_w == plain.border_w || from.border_w == 0.9)
            {
                (
                    fresh[dst].border,
                    fresh[dst].border_w,
                    fresh[dst].border_color,
                    fresh[dst].radius,
                ) = (from.border, from.border_w, from.border_color, from.radius);
            }
        }
    }
    // Panels left empty take the backgrounds that earlier had no room.
    for &dst in &order {
        if spare.is_empty() {
            break;
        }
        if fresh[dst].objects().next().is_none() {
            for l in spare.remove(0) {
                for mut o in l.objects {
                    o.id = crate::model::new_id();
                    fresh[dst].layer_mut(&l.name).objects.push(o);
                }
            }
        }
    }
    page.spare = spare;
    page.panels = fresh;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Polish words with or without their marks find what the English ones do.
    #[test]
    fn layouts_are_found_in_both_languages() {
        for (a, b) in [
            ("fight", "walka"),
            ("talk", "rozmowa"),
            ("mystery", "tajemnica"),
        ] {
            let n = |w: &str| TEMPLATES.iter().filter(|t| t.matches(None, w)).count();
            assert!(n(a) > 0 && n(b) > 0, "{a} {}, {b} {}", n(a), n(b));
        }
    }

    #[test]
    fn backgrounds_without_room_come_back() {
        let mut p = Page::print("t", 210.0, 297.0);
        p.panels = grid(&p, 3, 1);
        for k in &mut p.panels {
            k.layers[0].objects.push(crate::model::Object::new(
                "",
                [0.0; 2],
                [1.0; 2],
                crate::model::Kind::Tone(crate::model::ToneObj::new(crate::model::ToneKind::Dots)),
            ));
        }
        let count = |p: &Page| p.all_objects().count();
        let one = grid(&p, 1, 1);
        apply(&mut p, one, false);
        assert_eq!((count(&p), p.spare.len()), (1, 2));
        let four = grid(&p, 2, 2);
        apply(&mut p, four, false);
        assert_eq!((count(&p), p.spare.len()), (3, 0));
    }

    #[test]
    fn every_template_makes_the_expected_panels() {
        let page = Page::print("t", 210.0, 297.0);
        for t in TEMPLATES {
            let k = t.panels(&page);
            assert!(
                k.len() > t.insets.len() && k.len() >= 1 + t.insets.len() + t.cuts.len().min(1),
                "{}",
                t.name
            );
            // Every cut must hit a panel, and panels must not leave the margins.
            assert!(
                k.len() >= 1 + t.cuts.len() + t.insets.len(),
                "{}: {} panels",
                t.name,
                k.len()
            );
            for p in &k {
                assert!(p.bbox().x0 > 9.9 && p.bbox().y1 < 287.1, "{}", t.name);
            }
        }
        for m in MOODS {
            assert!(
                TEMPLATES.iter().filter(|t| t.moods.contains(&m)).count() >= 3,
                "{m}"
            );
        }
    }

    #[test]
    fn switching_layouts_back_restores_sizes_and_frames() {
        use crate::model::*;
        let mut p = Page::print("t", 210.0, 297.0);
        let six = |p: &Page| {
            TEMPLATES
                .iter()
                .find(|t| t.name == "Grid 2×3")
                .unwrap()
                .panels(p)
        };
        let row = |p: &Page| grid(p, 6, 1);
        p.panels = six(&p);
        for k in &mut p.panels {
            let r = k.bbox();
            k.border = Border::Brush;
            let h = r.h() * 0.9;
            k.layer_mut(L_COLOR).objects.push(Object::new(
                "p",
                r.center(),
                [h / 2.0, h],
                Kind::Character(crate::assets::cast()[0].1.clone()),
            ));
            k.layer_mut(L_TEXT).objects.push(Object::new(
                "d",
                r.center(),
                [40.0, 15.0],
                Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "Hey")),
            ));
        }
        let sizes = |p: &Page| -> Vec<f32> { p.all_objects().map(|o| o.size[1]).collect() };
        let before = sizes(&p);
        for _ in 0..3 {
            let k = row(&p);
            apply(&mut p, k, false);
            let k = six(&p);
            apply(&mut p, k, false);
        }
        assert!(
            before
                .iter()
                .zip(sizes(&p))
                .all(|(a, b)| (a - b).abs() < 0.05),
            "{before:?} {:?}",
            sizes(&p)
        );
        assert!(p.panels.iter().all(|k| k.border == Border::Brush));
    }

    #[test]
    fn template_names_are_unique_and_row_names_tell_the_truth() {
        let names: std::collections::HashSet<_> = TEMPLATES.iter().map(|t| t.name).collect();
        assert_eq!(names.len(), TEMPLATES.len());
        for (t, n) in TEMPLATES.iter().zip(counts()) {
            // "Rows 2-1-3" means two, one and three panels.
            if let Some(rows) = t.name.strip_prefix("Rows ") {
                let sum: usize = rows
                    .chars()
                    .filter_map(|c| c.to_digit(10))
                    .map(|d| d as usize)
                    .sum();
                assert_eq!(sum, *n, "{}", t.name);
            }
        }
        let of = |name: &str| counts()[TEMPLATES.iter().position(|t| t.name == name).unwrap()];
        for (name, n) in [
            ("Two strips of 4", 8),
            ("Two strips of 4 with titles", 10),
            ("Two strips under a title", 9),
            ("Titled strip of 4 on the left", 6),
            ("Ladder and tall", 6),
            ("Two slants", 4),
            ("4 panels at the bottom", 5),
            ("Title and 4 panels at the bottom", 6),
        ] {
            assert_eq!(of(name), n, "{name}");
        }
    }

    #[test]
    fn grid_rows_and_columns_are_equal() {
        let page = Page::print("t", 210.0, 297.0);
        for name in ["Grid 2×2", "Grid 2×3", "Three bands"] {
            let k = TEMPLATES
                .iter()
                .find(|t| t.name == name)
                .unwrap()
                .panels(&page);
            let b = k[0].bbox();
            assert!(
                k.iter()
                    .all(|p| (p.bbox().h() - b.h()).abs() < 0.05
                        && (p.bbox().w() - b.w()).abs() < 0.05),
                "{name}"
            );
        }
    }
}
