# Notes on the code

The program should always compile. After every change: `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --lib`.

## Where things are

- `src/model.rs`: the document in millimetres; `Project::mend` repairs damaged numbers after loading
- `src/scene.rs`: turns a page into SVG; the preview, PNG and PDF all come from it (`src/render.rs`, `src/export.rs`)
- `src/parts.rs`: longer parts of the preview (a balloon, a character, sixteen people of a crowd) are read once and kept. The page names them by address (`part:`) and `Store` finds them. Their description has to be the same every time, so names inside an object count from its own number. The export has everything written out
- `src/patch.rs`: compares two versions of a page, so that the preview draws only the changed places again. A quarter of a second after the last change the whole page is drawn once more as a safeguard. Anything but objects (a panel, the order, a seamless pattern) means the whole page
- `src/geom.rs`: cutting, shared edges, joining panels (`union`), making room on a strip (`slice`), panel shapes
- `src/fit.rs`: outlines of the panels around one that got a ready shape. Corners of the new outline split it into four sides, and each neighbour follows its side at the gutter distance.
- `src/stamp.rs`, `src/app/stamps.rs`: shapes pressed on the edge of a panel. A stamp is a set of rings one unit wide in `rings`; a new one needs only an entry there and a name in `STAMPS`
- `src/contour.rs`: outlines of the things in a picture, for stamps made from pictures. `contour::icon` closes the gaps of an icon only as much as it takes to get one full shape. `src/drawings.rs` reads the line drawings from `assets/stamps.txt` (the letters are explained there); their outlines come from the same code. `svg` has only lines, for the edge; `full` has a white middle, for a picture (`Cut::full`), and stands in the catalogue of `src/assets.rs` as "Stamps". `Icons` in `src/app/stamps.rs` is the search in Tabler Icons, apart from the one in Pictures
- `src/curve.rs`: panel edges as points and Bézier curves. `Panel::arcs` remembers which pieces of `poly` are curves, so the rest of the program still sees a plain polygon. `follow` bends the neighbours, `clip` cuts curves, `fit` turns a dense outline into a few curves
- `src/bubble.rs`, `src/text.rs`: balloons, tails, shaping and line breaking. `*word*` becomes marks (`STRONG`) and is drawn with the bold face or a slant. `src/words.rs`: `{Font 150%: words}` in the same way. `Layout::bend` puts lines on an arc, `even` balances the lines, `TextObj::fit` sizes meme captions
- `BubbleObj::press` holds a balloon against the border and `TailKind::Cut` ends a tail there; `aim::follow` moves both after every change (`hold_border`). `BubbleObj::wear` puts on a look without touching the words
- `src/track.rs`: `Object::track`, a line along which letters or copies of a picture run; its points are fractions of the object's size, `lay_along` puts a thing on it and `leave_track` gives the old size back
- `src/draw.rs`, `src/app/drawing.rs`: the Draw tab. `rub` and `rub_between` cut lines, `tidy` finds the even shape, `Mirror::images` repeats a line, `pour` and `rings` turn a click into outlines. Poured colour is a `Kind::Stroke` with `area`; `Nib` is drawn in `scene::textured`. `cargo run --example draw_tools` draws a sheet. In robot scripts `hold` is `path` with the pointer held still at the end
- `src/app/nodes.rs`: points of a drawn line. A corrected `StrokeObj` has `knots` (a few points, smoothed when drawn) and `wide` (thickness in each point as a part of `width`)
- `src/app/pattern.rs`: patterns without seams. They live in `Project::patterns` as pages with `wrap`; while one is open `App::page()` returns it, and `scene::tiles` repeats every object. Filling a panel makes a picture of one tile and uses it as a repeated picture
- `src/things.rs`, `src/scenery.rs`, `src/sights.rs`, `src/manga.rs`, `src/masonry.rs`, `src/trails.rs`, `src/app/things.rs`: the brush of things. A `StrokeObj` with a `row` is a wall, a forest, a crowd, a chain or a rope; its `width` is the size of one thing. The layout is counted in `u`, the length of the line measured in the size of the things, and the look of each cell comes only from the seed and the number of the cell: a growing stroke does not change what is already drawn, and `from` and `round` keep the rest in place after rubbing. `scenery` draws separate things (trees, people), `sights` more of them (houses, cars, fire and so on), `manga` the kinds of the group Manga (their people are not characters, see `What::cast`; rows that `sinks` get darker to the back), `masonry` walls, a chain and a rope, `trails` what lies along a line (a road, a river, ivy and so on). A new kind needs a name in `What`, its numbers in the `match`es below it and a drawing in one of these files. While drawing, `App::growing` puts the unfinished row on the page. `cargo run --example things` draws sheets. `Row::area` fills the inside of the line (`across`) instead of standing along it (`beside`); rubbing an area writes the keys of single things to `gone`. `App::heed_all` runs every frame before the changes are counted: it keeps `gaps` (places of the characters, for `shy` rows) and the first `focus` up to date. Places in a row are millimetres from its first point, so they move with it
- `src/own.rs`: one's own brush. `Row::own` holds the objects themselves, so a comic opens without the brush; the brushes of the program are in `brushes.json` of the data folder (`Library::brushes`)
- `src/raster.rs`: the look Screentone. Fills become shared SVG patterns of dots, in the PDF too. Pictures (`asset:`) in a row get their look in the link, after `^`, and `Store::in_mood` paints them
- `src/solid.rs`: three-dimensional figures, `Kind::Solid`. They are turned into flat outlines when drawn, so they stay sharp in PDF. `cargo run --example solids` draws a sheet
- `src/puppet.rs`, `src/trace.rs`: characters in space, a `Solid` with `who`. `puppet::build` makes surfaces of the body, hair and clothes from a `CharSpec`, in the units of the flat drawing; the flat face and details of clothes are laid on them as `Decal`. `trace::Seen` finds what is visible on a grid, and its borders become smooth outlines and lines of ink, so the result is still vector. `Style` picks 3D, a colour drawing or an outline. Drawings are kept in a small cache in `Solid::character`. `Object::change_space` goes to space and back. `cargo run --example space` draws sheets
- `src/pose.rs`, `src/app/posing.rs`: poses set by hand. `CharSpec::free` holds the joints of a flat character, `Solid::joints` of one in space; `Object::pull` moves a joint of either. A ready pose has no `free`
- `src/hero.rs`, `src/app/heroes.rs`: the hero card. `Hero` in the library holds the name, story, powers and outfits; `hero::page` makes an ordinary page of it. `cargo run --example heroes` draws a sheet
- `src/ornament.rs`: `Deco` of letters (bends, frayed edges, 3D blocks, dots, stripes), drawn in `scene::text`; `TextObj::wear` puts on a look without touching the word; `cargo run --example letter_tools` draws a sheet
- `src/aim.rs`: tails that follow a character's mouth, a free place for a balloon (again after typing, `settle`), the shots (close-up, waist up, whole)
- `src/assets.rs`, `src/pets.rs`: people and animals. An animal is a `CharSpec` with `pet`; its head is drawn in the place of a human one. `assets::frame` gives the drawing area, `Object::dress` changes the look and keeps the feet in place. `upright` swaps a background for its tall drawing. `character_at` keeps lines equally thick at every size
- `src/sketch.rs`: the hand-drawn look. It redraws a parsed SVG tree, so people, balloons, pictures and borders share it; photos and tones stay as they are. The look of a picture travels in its address (`Svg::href`), other drawings go through `Svg::by_hand`. `outlines` makes a page of a colouring book from any drawing (`render::LINES`)
- `src/layouts.rs`, `src/letters.rs`, `src/spread.rs`: layout templates, letter-shaped panels, two-page spreads
- `src/convert.rs`: pages to a Webtoon strip and back, episodes
- `src/cmyk.rs`, `src/booklet.rs`: printing inks, greyscale, pages arranged for folding
- `src/photo.rs`: comic looks of photos and removing a background; the original stays in the project (`ImageObj::origin`)
- `src/online.rs`: search of online assets. A new source is an entry in `SOURCES` (with its licence and what it asks for) and a parser; `verified` reads the licence of files whose list does not give it
- `src/i18n.rs` and `assets/lang`: interface languages
- `src/app`: the window. `canvas.rs` has the mouse gestures, `points.rs` the "Points" mode, `multi.rs` work on many objects, `side.rs` the left panel, `inspector.rs` the right one, `dialogs.rs` the menus and windows
- `src/app/paste.rs`: copying and pasting. The program reads the system clipboard itself, because egui knows only words and pictures. A copy from Kadrino is a file in the data folder (`copied.comic`) and its sign in the HTML of the clipboard, so another window finds it. Tests never touch the system clipboard
- `vendor/resvg`: a copy of resvg 0.45.1 with a few changes (among them layers no bigger than the picture, and unpacked photos kept in memory), described in `vendor/resvg/CHANGES.md`

## Licences

- `LICENSE` and `NOTICE` cover the code; `LICENSE-ARTWORK.md` reserves the drawings in `src/assets.rs` and `src/pets.rs`, the ready pages and the icon; `THIRD-PARTY.md` lists the libraries and has to be made again after changing dependencies (`cargo metadata`)
- a new font or picture set needs its licence text in `assets` and a line in `NOTICE`, the README and `save_own_licences`

## Tests

- chaos monkey: `src/app/monkey.rs`, tests `monkey_clicks`, `monkey_files`, `monkey_kill` (marked `ignored`; seed in `MONKEY_SEED`, time in `MONKEY_SECONDS`, data folder in `KADRINO_DATA`)
- sheets to look at: `cargo run --example choice`, `overview`, `balloons`, `animals`, `pets`, `words`, `sketch`, `starters`, `people`
- speed: `cargo run --release --example speed` and `big`
- speed of the window without a window: `cargo test --release --lib speed -- --ignored --nocapture` with `KADRINO_DATA` set to an empty folder; `SPEED=people,crowd` chooses what is measured (`src/app/speed.rs`)

## Still to check

- running on macOS (only compiled so far, without the network module)
- a CMYK PDF at a real printer
- Wikimedia sometimes refuses original SVG files for a while (error 429); the program then shows how to get the file by hand
