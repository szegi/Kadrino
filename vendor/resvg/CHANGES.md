# Changes from resvg 0.45.1

File `src/render.rs`, function `render_group`. A helper layer is limited to a few times
the size of the canvas, but the original counts that from the corner of the parent layer
instead of the canvas. With several nested layers, such as a half-transparent background
in a clipped panel, a part of the drawing got lost. Now the limit moves along with the layer.
A layer without filters is no bigger than the canvas it is laid on. The original makes it up to
25 times bigger, and a small tile of a page took as long as a whole page. Groups that lie outside
of the canvas are skipped.

File `src/image.rs`, function `known_raster`. Unpacked pictures are kept for a while (up to about
240 MB, the big ones until `forget_big_pictures`), because every tile of a page would unpack the same photo again.

File `src/image.rs`, function `render_vector`. The layer for a picture that is itself an SVG is only as big
as its drawing on the canvas, and a drawing that lies outside is skipped.

File `src/image.rs`, function `decode_jpeg`. A CMYK JPG comes out of the decoder with three bytes
a pixel although four were asked for, and the picture was garbage. Now the fourth is added.

The command line program (`main.rs`) is removed too.

When a newer resvg does the same and matches svg2pdf, this folder can be removed together
with the `[patch.crates-io]` entry in `Cargo.toml`.
