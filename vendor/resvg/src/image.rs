// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

pub fn render(
    image: &usvg::Image,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) {
    if !image.is_visible() {
        return;
    }

    render_inner(image.kind(), transform, image.rendering_mode(), pixmap);
}

pub fn render_inner(
    image_kind: &usvg::ImageKind,
    transform: tiny_skia::Transform,
    #[allow(unused_variables)] rendering_mode: usvg::ImageRendering,
    pixmap: &mut tiny_skia::PixmapMut,
) {
    match image_kind {
        usvg::ImageKind::SVG(ref tree) => {
            render_vector(tree, transform, pixmap);
        }
        #[cfg(feature = "raster-images")]
        _ => {
            raster_images::render_raster(image_kind, transform, rendering_mode, pixmap);
        }
        #[cfg(not(feature = "raster-images"))]
        _ => {
            log::warn!("Images decoding was disabled by a build feature.");
        }
    }
}

fn render_vector(
    tree: &usvg::Tree,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    // Kadrino: only as much as the drawing takes, and nothing when it lies outside.
    let b = tree.root().abs_layer_bounding_box().transform(transform)?;
    let canvas = tiny_skia::IntRect::from_xywh(0, 0, pixmap.width(), pixmap.height())?;
    let b = tiny_skia::IntRect::from_ltrb(
        b.left().floor().max(-9.0) as i32 - 2,
        b.top().floor().max(-9.0) as i32 - 2,
        b.right().ceil().min(1e8) as i32 + 2,
        b.bottom().ceil().min(1e8) as i32 + 2,
    )?;
    let b = crate::geom::fit_to_rect(b, canvas)?;
    let mut sub_pixmap = tiny_skia::Pixmap::new(b.width(), b.height())?;
    let transform = transform.post_translate(-b.x() as f32, -b.y() as f32);
    crate::render(tree, transform, &mut sub_pixmap.as_mut());
    pixmap.draw_pixmap(
        b.x(),
        b.y(),
        sub_pixmap.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        tiny_skia::Transform::default(),
        None,
    );

    Some(())
}

#[cfg(feature = "raster-images")]
pub(crate) mod raster_images {
    use crate::OptionLog;
    use std::sync::{Arc, Mutex, OnceLock, Weak};
    use usvg::ImageRendering;

    type Shared = Arc<OnceLock<Option<Arc<tiny_skia::Pixmap>>>>;

    /// Kadrino: pictures unpacked lately, the newest at the end. They go by the address of their
    /// data, which cannot be given to other data as long as the `Weak` is here.
    static KNOWN: Mutex<Vec<(Weak<Vec<u8>>, Shared)>> = Mutex::new(Vec::new());

    /// The most pixels of one picture that is kept, and of all of them.
    const ONE: usize = 30_000_000;
    const ALL: usize = 60_000_000;

    /// Kadrino: lets go of the pictures bigger than a preview needs.
    pub(crate) fn forget_big() {
        let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(_, c)| match c.get() {
            Some(Some(p)) => p.width() as usize * p.height() as usize <= 4_000_000,
            _ => true,
        });
    }

    /// Kadrino: a page is drawn in many tiles, and each would unpack the same photo again.
    fn known_raster(image: &usvg::ImageKind) -> Option<Arc<tiny_skia::Pixmap>> {
        let data = match image {
            usvg::ImageKind::SVG(_) => return None,
            usvg::ImageKind::JPEG(d)
            | usvg::ImageKind::PNG(d)
            | usvg::ImageKind::GIF(d)
            | usvg::ImageKind::WEBP(d) => d,
        };
        let key = Arc::downgrade(data);
        let cell = {
            let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
            all.retain(|(k, _)| k.strong_count() > 0);
            let old = all.iter().position(|(k, _)| k.ptr_eq(&key));
            let entry = match old {
                Some(i) => all.remove(i),
                None => (key.clone(), Shared::default()),
            };
            let cell = entry.1.clone();
            all.push(entry);
            cell
        };
        // Whoever asks for a picture being unpacked waits for it instead of repeating the work.
        let raster = cell
            .get_or_init(|| decode_raster(image).map(Arc::new))
            .clone();
        let size = |c: &Shared| match c.get() {
            Some(Some(p)) => p.width() as usize * p.height() as usize,
            _ => 0,
        };
        let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if size(&cell) > ONE {
            all.retain(|(k, _)| !k.ptr_eq(&key));
        }
        let mut sum: usize = all.iter().map(|(_, c)| size(c)).sum();
        while sum > ALL {
            sum -= size(&all.remove(0).1);
        }
        raster
    }

    fn decode_raster(image: &usvg::ImageKind) -> Option<tiny_skia::Pixmap> {
        match image {
            usvg::ImageKind::SVG(_) => None,
            usvg::ImageKind::JPEG(ref data) => {
                decode_jpeg(data).log_none(|| log::warn!("Failed to decode a JPEG image."))
            }
            usvg::ImageKind::PNG(ref data) => {
                decode_png(data).log_none(|| log::warn!("Failed to decode a PNG image."))
            }
            usvg::ImageKind::GIF(ref data) => {
                decode_gif(data).log_none(|| log::warn!("Failed to decode a GIF image."))
            }
            usvg::ImageKind::WEBP(ref data) => {
                decode_webp(data).log_none(|| log::warn!("Failed to decode a WebP image."))
            }
        }
    }

    fn decode_png(data: &[u8]) -> Option<tiny_skia::Pixmap> {
        tiny_skia::Pixmap::decode_png(data).ok()
    }

    fn decode_jpeg(data: &[u8]) -> Option<tiny_skia::Pixmap> {
        use zune_jpeg::zune_core::colorspace::ColorSpace;
        use zune_jpeg::zune_core::options::DecoderOptions;

        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(data, options);
        decoder.decode_headers().ok()?;
        let output_cs = decoder.get_output_colorspace()?;

        let img_data = {
            let data = decoder.decode().ok()?;
            match output_cs {
                ColorSpace::RGBA => data,
                // `set_output_color_space` is not guaranteed to actually always set the output space
                // to RGBA (its docs say "we do not guarantee the decoder can convert to all colorspaces").
                // In particular, it seems like it doesn't work for luma JPEGs,
                // so we convert them manually.
                ColorSpace::Luma => data
                    .into_iter()
                    .flat_map(|p| [p, p, p, 255])
                    .collect::<Vec<_>>(),
                _ => return None,
            }
        };

        let info = decoder.info()?;

        // A CMYK file gives three bytes a pixel, whatever was asked for.
        let img_data = if img_data.len() == info.width as usize * info.height as usize * 3 {
            (img_data.chunks_exact(3))
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect()
        } else {
            img_data
        };
        let size = tiny_skia::IntSize::from_wh(info.width as u32, info.height as u32)?;
        tiny_skia::Pixmap::from_vec(img_data, size)
    }

    fn decode_gif(data: &[u8]) -> Option<tiny_skia::Pixmap> {
        let mut decoder = gif::DecodeOptions::new();
        decoder.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = decoder.read_info(data).ok()?;
        let first_frame = decoder.read_next_frame().ok()??;

        let size = tiny_skia::IntSize::from_wh(
            u32::from(first_frame.width),
            u32::from(first_frame.height),
        )?;

        let (w, h) = size.dimensions();
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        rgba_to_pixmap(&first_frame.buffer, &mut pixmap);
        Some(pixmap)
    }

    fn decode_webp(data: &[u8]) -> Option<tiny_skia::Pixmap> {
        let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(data)).ok()?;
        let mut first_frame = vec![0; decoder.output_buffer_size()?];
        decoder.read_image(&mut first_frame).ok()?;

        let (w, h) = decoder.dimensions();
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;

        if decoder.has_alpha() {
            rgba_to_pixmap(&first_frame, &mut pixmap);
        } else {
            rgb_to_pixmap(&first_frame, &mut pixmap);
        }

        Some(pixmap)
    }

    fn rgb_to_pixmap(data: &[u8], pixmap: &mut tiny_skia::Pixmap) {
        use rgb::FromSlice;

        let mut i = 0;
        let dst = pixmap.data_mut();
        for p in data.as_rgb() {
            dst[i + 0] = p.r;
            dst[i + 1] = p.g;
            dst[i + 2] = p.b;
            dst[i + 3] = 255;

            i += tiny_skia::BYTES_PER_PIXEL;
        }
    }

    fn rgba_to_pixmap(data: &[u8], pixmap: &mut tiny_skia::Pixmap) {
        use rgb::FromSlice;

        let mut i = 0;
        let dst = pixmap.data_mut();
        for p in data.as_rgba() {
            let a = p.a as f64 / 255.0;
            dst[i + 0] = (p.r as f64 * a + 0.5) as u8;
            dst[i + 1] = (p.g as f64 * a + 0.5) as u8;
            dst[i + 2] = (p.b as f64 * a + 0.5) as u8;
            dst[i + 3] = p.a;

            i += tiny_skia::BYTES_PER_PIXEL;
        }
    }

    pub(crate) fn render_raster(
        image: &usvg::ImageKind,
        transform: tiny_skia::Transform,
        rendering_mode: usvg::ImageRendering,
        pixmap: &mut tiny_skia::PixmapMut,
    ) -> Option<()> {
        let raster = known_raster(image)?;

        let rect = tiny_skia::Size::from_wh(raster.width() as f32, raster.height() as f32)?
            .to_rect(0.0, 0.0)?;

        let quality = match rendering_mode {
            ImageRendering::OptimizeQuality => tiny_skia::FilterQuality::Bicubic,
            ImageRendering::OptimizeSpeed => tiny_skia::FilterQuality::Nearest,
            ImageRendering::Smooth => tiny_skia::FilterQuality::Bilinear,
            ImageRendering::HighQuality => tiny_skia::FilterQuality::Bicubic,
            ImageRendering::CrispEdges => tiny_skia::FilterQuality::Nearest,
            ImageRendering::Pixelated => tiny_skia::FilterQuality::Nearest,
        };

        let pattern = tiny_skia::Pattern::new(
            (*raster).as_ref(),
            tiny_skia::SpreadMode::Pad,
            quality,
            1.0,
            tiny_skia::Transform::default(),
        );
        let mut paint = tiny_skia::Paint::default();
        paint.shader = pattern;

        pixmap.fill_rect(rect, &paint, transform, None);

        Some(())
    }
}
