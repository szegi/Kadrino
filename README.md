<p align="center"><img src="package/icon.png" width="128" alt="Kadrino icon"></p>

# Kadrino

A native editor for putting comics together from ready elements, written in Rust. It runs on Windows and Linux; the code compiles for macOS but has not been run there yet.

The interface is in English and Polish. Change the language in the View menu; the window can be light, dark or the same as the system.

## A short tour

Every recording shows the real program.

### Start from a ready page

An empty page, a Webtoon strip, a post in pixels or one of seventeen ready pages, comics and memes, and everything on them can be changed.

![Start from a ready page](docs/gif/01-start.gif)

### Lay out and cut panels

88 layouts sorted by mood. The knife cuts panels at any angle and keeps the gaps even.

![Lay out and cut panels](docs/gif/02-panels.gif)

### Stamps that shape a panel

Press a stamp on an edge and the panel takes its shape, with the drawing on it. The neighbours make room. Or lay it anywhere as a picture and change its colours. 149 drawings in 13 groups, Tabler Icons and your own.

![Stamps that shape a panel](docs/gif/15-stamps.gif)

### Bend any edge

Drag an edge into an arc or a Bézier curve. The neighbouring panel bends with it and the pictures stay in place.

![Bend any edge](docs/gif/03-bend.gif)

### Build a scene with a few clicks

A background, a character and a balloon that finds its own place and points at the speaker.

![Build a scene with a few clicks](docs/gif/04-scene.gif)

### Faces, poses and shots

Change the face and pose with pictures or arrow keys; close-up, waist up or whole with one key.

![Faces, poses and shots](docs/gif/05-faces.gif)

### Special effects

Focus lines, sun rays, explosions, rain and screentones, all vector and sharp in print.

![Special effects](docs/gif/06-effects.gif)

### Hand-drawn look and outlines

Trembling lines and marker strokes, or black outlines only, as in a colouring book.

![Hand-drawn look and outlines](docs/gif/07-by-hand.gif)

### A script turned into balloons

Paste the dialogue. Notes such as (whispers) or (thinks) choose the shape of the balloon.

![A script turned into balloons](docs/gif/08-script.gif)

### Work right on the page

The most used actions wait beside the selected object, and anything deleted comes back with one click.

![Work right on the page](docs/gif/09-action-bar.gif)

### Pages to a Webtoon strip

Turn A4 pages into a strip, set the pace with gaps and read it on a phone preview.

![Pages to a Webtoon strip](docs/gif/10-webtoon.gif)

### Find any command, light or dark

Ctrl+K opens one field that finds every command. The export window shows the page before it is saved.

![Find any command, light or dark](docs/gif/11-find.gif)

### Try a face before you choose it

Point at a face or a pose and the page shows it at once. A click keeps it.

![Try a face before you choose it](docs/gif/12-try-on.gif)

### Layers you can read

Every panel and object has its picture and name. Hide or lock a layer, or drag a row to change the order.

![Layers you can read](docs/gif/13-layers.gif)

### Pictures in one place

Built-in pictures, the stamps, the internet and your own files behind one search field. A new background takes the place of the old one.

![Pictures in one place](docs/gif/14-pictures.gif)

### Balloons with a look of their own

20 shapes with one click, tails of 7 kinds, shadow, glow and gradient. The words stay when the shape changes, and a look can be saved.

![Balloons with a look of their own](docs/gif/16-balloons.gif)

### Letters along a line

Ten looks of decorative letters. Lay them on an arch, a wave, a circle or a line drawn by hand; pictures can go along a line too.

![Letters along a line](docs/gif/17-letters.gif)

### A brush of things

One stroke draws a wall, a street of houses, a road, a river, a forest, a fire, a crowd, a chain or fairy lights, every time a little different. There are 48 kinds, also a dark grey crowd without faces, as in manga. Walls bend without gaps, trees and people stand one behind another. The row can be bent, rubbed out or split into single people afterwards.

![A brush of things](docs/gif/22-things.gif)

Draw around a place, and it fills up. Make a brush of your own characters, pictures or drawings. People step aside for a hero standing among them, look at a point you drag, or run from it. Screentone turns it all into black dots, as in printed manga.

![Crowds that make room for a hero](docs/gif/23-crowds.gif)

### Drawing with symmetry

A stroke repeats on two or four sides, around a point or like a snowflake, with an axis at any angle. The bucket pours colour under the ink and closes small breaks.

![Drawing with symmetry](docs/gif/18-drawing.gif)

### Correct a line with points

Every drawn line can show a few points. Drag them to change the shape, and change the thickness in each.

![Correct a line with points](docs/gif/19-points.gif)

### Patterns without seams

Draw one tile and it repeats in all directions. Then fill a panel with it; when the pattern changes, the panel follows.

![Patterns without seams](docs/gif/20-patterns.gif)

### Poses set by hand

Select a character and choose *Pose by hand*. Drag the dots to move the arms, legs, body and head.

![Poses set by hand](docs/gif/24-poses.gif)

### Hero cards

A saved character can have a story, powers and several outfits. The card can be put into the comic as a page or saved as a picture, and the character goes into any comic with one click.

![Hero cards](docs/gif/25-hero.gif)

### Characters in 3D

The *3D* button changes a character on two legs into a figure with the same face, hair and clothes. Turn it any way, pose it by hand, and then show it as a colour drawing or as a black outline.

![Characters in 3D](docs/gif/26-space.gif)

### Figures to turn and draw over

A mannequin in 12 poses and simple solids, seen from any side. One click turns the figure into a faint sketch that is not exported.

![Figures to turn and draw over](docs/gif/21-figures.gif)

## Running

- From source: `cargo run --release`
- A finished Windows program after building: `target\release\kadrino.exe`
- Linux needs the packages `libgl1` and `libxkbcommon0` and the XDG Desktop Portal service (file windows)

The program opens with a window that offers an empty page, a sample comic and seventeen ready pages to change, eight of them memes. Below them wait the projects opened lately, with pictures of their first pages.

## What it can do

| Area | Features |
|---|---|
| Panels | stamps pressed on an edge that bend it in that place, outwards or into the panel, one by one, in a row or all around: 14 shapes, 149 line drawings in 13 groups (animals, dinosaurs, mythical animals, original characters, fruit, vegetables, toys, board games, nature, city, vehicles, things, fantasy), any icon found in Tabler Icons without leaving the panel, and your own, cut out of any picture on a plain background, also a sheet with many drawings; every stamp can also be put on the page as a picture with colours to change; edges that split in half and bend into Bézier curves together with the neighbouring panel; a knife with steady gaps that leaves the background in place and cuts straight, as a bolt, a wave or a tear; 26 borders and 17 shapes shown as pictures; shared edges; neighbours that take the room left by a new shape, a moved edge, a corner or a new size and keep the gutter, with a switch to turn this off; a list of the effects in a panel; panels shaped like the letters of a typed word; 88 layouts by mood and number of panels, two-page spreads with a fold, your own layouts, irregular shapes, pages without panels, bleed and safe margin |
| Objects | panel mask, stepping out of the frame as a whole or with a chosen part (a fist, a head), smart cropping and rotation of photos inside a panel, separate layers in every panel with pictures and rows to drag, selecting many objects, aligning and groups |
| Work | one field that finds every command (Ctrl+K), a light and a dark window, settings of the selected thing on the right, or of the page when nothing is selected (they can be closed), recent commands and those for the selected thing first in that field, buttons in an empty panel for a background, a character and a balloon, a bar with the most used actions beside the selected object, "Deleted" with an Undo button, scaling and lining up many objects, one key for every tab, Tab and Enter walk over objects and texts, repeating the last export with Ctrl+Shift+E, searching with or without Polish marks, clear outlines for stronger contrast; all keys are in Help |
| Text | emphasis on single words (Ctrl+B or `*word*`), several fonts and sizes in one balloon (`{Bangers 150%: boom}`), text on an arc, letter spacing, 20 balloon shapes with spikes to adjust, 18 ready looks, looks of your own and a hand-drawn balloon, tails attached to characters and with bends, 7 kinds of tails (lightning, circles, a line, a speaker outside the panel, inward as in manga and more), balloons pressed flat against the border of a panel, room around the text, shadow, glow and gradient, 5 kinds of lines, joined balloons (also all of one character with one click), line breaking and fitting, more than 60 sound effects grouped by what happens, 10 looks of decorative letters and looks of your own, 3D blocks, shadow, glow, gradient, print dots, bends, uneven, frayed and see-through letters, text along a drawn line, copies of a picture along a line (footprints, a row of flowers), ready inscriptions (title, authors, place and time, to be continued, the end), one-colour emoji in every font, meme text that chooses its own size, labels for people and things, a script turned into balloons, all texts in one list with find and replace, translating a whole comic through a CSV sheet |
| Drawing | 10 ready brushes with a preview (fineliner, ink, brush, calligraphy, pencil, chalk, marker, hatching, dotted and dashed lines), a brush of 48 things (walls, a fence, houses, cars, a road, a railway, forests, palms, cacti, mushrooms, rocks, grass, a river, fire, clouds, birds, seven crowds, a chain, a rope, barbed wire, ivy, bunting, fairy lights, footprints, graves, and things known from manga: a dark grey crowd without faces, shadows with staring eyes, heads from behind, an army, reaching hands, eyes in the dark, a dark aura, cherry petals, sparkles, dust, lightning, cracked ground and power lines) in colour, as black and white outlines, as silhouettes, in dark greys or in printed screentone, brushes of your own made from characters, pictures and drawings, filling of an outlined place, room left for the characters, a crowd that looks at a point or runs from it, with its own size, density, depth and variety, also getting smaller in the distance, lines, rectangles, ovals and triangles, a wobbly shape that becomes even when you hold the pointer still, a bucket that closes breaks in the lines and pours colour under the ink, an eraser for a part of a line, up to a crossing or for whole lines, symmetry on two or four sides, around a point or like a snowflake, with an axis at any angle, lines that keep to the perspective grid, points on a drawn line that change its shape and its thickness, patterns without seams drawn on a repeating tile and ready to fill a panel |
| Pictures | a builder for your own characters (from the front, turned aside, in profile or from behind, 21 poses, poses set by hand and 18 faces, hero cards with powers and outfits, a 3D version to turn and pose that can become a drawing or an outline, a white rim for dark scenes, big manga eyes, blush, sweat, line thickness; close-up, waist up or whole with one click), pasting pictures, copied files, SVG code and text from other programs (also at the cursor or in place of the selected thing), copying objects and whole panels between pages and windows, 15 animals with faces, 8 poses and their own fur, markings, ears, tails and collars, animal heads on human bodies with clothes, all of them also as black outlines to colour in, a hand-drawn look (trembling lines, marker strokes) for any object or panel, faces and poses chosen from pictures and shown on the page before the click, three-dimensional figures to turn and scale (a mannequin with 12 poses and 4 builds, a cuboid, sphere, cylinder, cone, pyramid, stairs and a house), also as a guide to draw over, 149 line drawings whose lines and filling take any colour, backgrounds (tall panels get upright ones), colours taken from the page, effects, props, 14 special effects (focus lines, glow, explosion, whirl, rain…), vector screentones on a whole panel or an outlined part, photos turned into comic style (colours, dots, greys, ink) and removing a plain background |
| Online assets | Wikimedia Commons (CC0), Cleveland Museum of Art (CC0), Openclipart (CC0), PublicDomainVectors (CC0), SVG Repo (only CC0, public domain and MIT files), Open Doodles and Humaaans (CC0), Tabler and Phosphor (MIT), Lucide (ISC), Noto Emoji (Apache 2.0), OpenMoji and Mulberry Symbols (CC BY-SA 4.0), Fontsource (OFL); a list of sources with their licences, each with its own switch |
| Webtoon | A4 pages to a strip and back, a new panel with one click, adjustable gaps, visible cut places, phone preview, episode summary, splitting a long strip into episodes |
| Export | a preview of the page in the export window and four goals to choose from: to send, to print, pictures, Webtoon; vector PDF with bleed, a booklet to fold and staple (two pages on an A4 sheet), greyscale, JPG to send, PNG up to 1200 DPI (colour, grey, black and white), the page copied to the clipboard as a picture, post and story formats in pixels, a preview in shades of grey, JPG/PNG for Webtoon, page numbers, manga reading direction in PDF, a check before publishing (covered faces, text under the buttons of a phone app, tails far from the speaker and more), a list of licences, progress and stopping; a worksheet with empty balloons and room for a student's name |

PDF files are saved in RGB or CMYK. CMYK needs an ICC profile: the program finds the ones in the system, but the best choice is the file from your printer.

## For developers

- `cargo test --lib` runs the tests, `cargo test --lib -- --ignored` also checks the online sources
- `cargo fmt` and `cargo clippy --all-targets --all-features -- -D warnings` keep the style; GitHub checks both
- `cargo run --example icon` makes the icon files again from `assets/icon.svg`
- the `ui-test` feature plays gestures from a file (`src/app/robot.rs`)
- `.github/workflows/build.yml` builds the program on three systems after every push to main; a tag such as `v0.1.0` also makes a release from `docs/release-notes.md`
- translations: English texts stand in the code, `assets/lang/pl.txt` has the Polish ones; a test finds texts without a translation
- [NOTES.md](NOTES.md) describes how the code is laid out
- the recordings above: `docs/recordings` has the gestures; `KADRINO_ROBOT=docs/recordings/01-start.txt` with the `ui-test` feature saves the frames to `target/film`, and ffmpeg joins them into a GIF

## Licence

The code of Kadrino is under the [Apache License 2.0](LICENSE). Copyright 2026 szegi.

The built-in artwork and the icon are reserved, under [their own terms](LICENSE-ARTWORK.md).

You may use, change and sell the code, also in a closed program, as long as you keep the licence text and the [NOTICE](NOTICE) file and mark the files you changed. The licence gives no right to the name Kadrino or its icon.

Artwork, fonts and libraries have their own licences:

| What | Licence | Text |
|---|---|---|
| Built-in artwork, ready pages, icon, recordings | all rights reserved, free to use in your own comics | [LICENSE-ARTWORK.md](LICENSE-ARTWORK.md) |
| Fonts for comics (`assets/fonts`) | SIL Open Font License 1.1 | beside each font |
| Inter, the letters of the window (`assets/ui`) | SIL Open Font License 1.1 | [Inter-OFL.txt](assets/ui/Inter-OFL.txt) |
| Noto Emoji | SIL Open Font License 1.1 | [NotoEmoji-OFL.txt](assets/licenses/NotoEmoji-OFL.txt) |
| resvg, a changed copy (`vendor/resvg`) | Apache 2.0 or MIT | [CHANGES.md](vendor/resvg/CHANGES.md) |
| Rust libraries | mostly MIT or Apache 2.0 | [THIRD-PARTY.md](THIRD-PARTY.md) |

The program shows the same texts: Help, "Save the full licence texts…".

### Pictures and fonts in your comics

- The built-in artwork was made for this program and is **not** under the Apache License: all rights reserved, see [LICENSE-ARTWORK.md](LICENSE-ARTWORK.md). You may publish and sell the comics you make with it, without a fee or credit. You may not pass the pictures on as clip art or put them into another program.
- The search shows only files for which the source gives CC0 (optionally public domain), OFL, MIT, ISC or Apache 2.0. OpenMoji and Mulberry Symbols (CC BY-SA 4.0) are separate, marked sources: they need credit, and changed pictures keep the same licence. The licence and address of every file are saved in the project, and the list of licences made at export contains the required credits.
- Left out on purpose: Pixabay (its own licence, no sharing of the files themselves), ARASAAC (no commercial use), Texturelabs (rights reserved, no use in design tools), Luckiest Guy (Apache 2.0, not OFL).
