# Change from resvg 0.45.1

File `src/render.rs`, function `render_group`. A helper layer is limited to a few times
the size of the canvas, but the original counts that from the corner of the parent layer
instead of the canvas. With several nested layers, such as a half-transparent background
in a clipped panel, a part of the drawing got lost. Now the limit moves along with the layer.
The command line program (`main.rs`) is removed too.

When a newer resvg fixes this and matches svg2pdf, this folder can be removed together
with the `[patch.crates-io]` entry in `Cargo.toml`.
