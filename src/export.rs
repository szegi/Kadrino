//! Export: PNG, multi-page PDF with bleed boxes and Webtoon strips.
use crate::model::{Asset, Half, Page, PageKind, Project, Rect};
use crate::render::Store;
use crate::scene::{View, page_svg};
use anyhow::{Context, Result, anyhow, bail};
use pdf_writer::{Content, Finish, Name, Pdf, Ref, TextStr};
use resvg::tiny_skia::Pixmap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MM_PT: f32 = 72.0 / 25.4;

/// Progress of a long save and a request to stop it.
#[derive(Default, Debug)]
pub struct Track {
    pub done: std::sync::atomic::AtomicUsize,
    pub total: std::sync::atomic::AtomicUsize,
    pub stop: std::sync::atomic::AtomicBool,
}

thread_local! {
    static TRACK: std::cell::RefCell<Option<std::sync::Arc<Track>>> = const { std::cell::RefCell::new(None) };
}

/// Saving in this thread will report its progress to `t`.
pub fn follow(t: std::sync::Arc<Track>) {
    TRACK.set(Some(t));
}

/// The next page or file; an error ends a save that was asked to stop.
pub fn tick() -> Result<()> {
    use std::sync::atomic::Ordering::Relaxed;
    TRACK.with_borrow(|t| {
        let Some(t) = t else { return Ok(()) };
        t.done.fetch_add(1, Relaxed);
        if t.stop.load(Relaxed) {
            bail!(crate::i18n::tr("Stopped"))
        } else {
            Ok(())
        }
    })
}

/// Saves a PNG with its resolution written in, so that the printer sees the right
/// size in millimetres.
fn write_png(path: &Path, pm: &Pixmap, dpi: f32) -> Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut e = png::Encoder::new(f, pm.width(), pm.height());
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let ppm = (dpi / 0.0254).round() as u32;
    e.set_pixel_dims(Some(png::PixelDimensions {
        xppu: ppm,
        yppu: ppm,
        unit: png::Unit::Meter,
    }));
    let mut w = e.write_header()?;
    w.write_chunk(
        png::chunk::IDAT,
        &packed(&rgb(pm), pm.width() as usize * 3)?,
    )?;
    w.finish()?;
    Ok(())
}

/// The rows of a picture (RGB, `long` bytes each) as the data of a PNG. Parts of it are packed at
/// the same time, which makes the file larger by a fraction of a percent.
fn packed(rgb: &[u8], long: usize) -> Result<Vec<u8>> {
    use flate2::{Compress, Compression, FlushCompress, Status};
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let rows = rgb.len() / long.max(1);
    let part = rows.div_ceil(cores).max(64);
    let pack = |i: usize| -> Result<(Vec<u8>, u32, usize)> {
        let (from, to) = (i * part, ((i + 1) * part).min(rows));
        let mut raw = Vec::with_capacity((to - from) * (long + 1));
        for y in from..to {
            let row = &rgb[y * long..][..long];
            let above = y.checked_sub(1).map(|y| &rgb[y * long..][..long]);
            filtered(row, above, &mut raw);
        }
        let mut c = Compress::new(Compression::new(6), false);
        let last = to == rows;
        let flush = if last {
            FlushCompress::Finish
        } else {
            // Ends on a whole byte, so that the next part can simply follow.
            FlushCompress::Sync
        };
        let mut out = Vec::with_capacity(raw.len() / 8 + 1024);
        loop {
            let (read, room) = (c.total_in() as usize, out.capacity() - out.len());
            let s = c.compress_vec(&raw[read..], &mut out, flush)?;
            let all = c.total_in() as usize == raw.len();
            if s == Status::StreamEnd || (!last && all && out.len() < out.capacity()) {
                break;
            }
            if room < 1024 || out.len() == out.capacity() {
                out.reserve(out.capacity().max(4096));
            }
        }
        Ok((out, adler(&raw), raw.len()))
    };
    let all: Vec<Result<(Vec<u8>, u32, usize)>> = std::thread::scope(|s| {
        let pack = &pack;
        let jobs: Vec<_> = (0..rows.div_ceil(part))
            .map(|i| s.spawn(move || pack(i)))
            .collect();
        jobs.into_iter()
            .map(|j| j.join().unwrap_or_else(|_| Err(anyhow!("PNG"))))
            .collect()
    });
    let (mut out, mut sum) = (vec![0x78, 0x5e], 1);
    for p in all {
        let (data, one, n) = p?;
        out.extend(data);
        sum = adler_of_both(sum, one, n);
    }
    out.extend(sum.to_be_bytes());
    Ok(out)
}

/// One row written as the difference from its surroundings that promises the smallest file.
fn filtered(row: &[u8], above: Option<&[u8]>, out: &mut Vec<u8>) {
    let weight = |f: &dyn Fn(usize) -> u8| -> u64 {
        (0..row.len())
            .map(|i| (f(i) as i8).unsigned_abs() as u64)
            .sum()
    };
    let side = |i: usize| row[i].wrapping_sub(if i < 3 { 0 } else { row[i - 3] });
    let Some(up) = above else {
        out.push(1);
        out.extend((0..row.len()).map(side));
        return;
    };
    if row == up {
        out.push(2);
        out.resize(out.len() + row.len(), 0);
        return;
    }
    let over = |i: usize| row[i].wrapping_sub(up[i]);
    if weight(&over) <= weight(&side) {
        out.push(2);
        out.extend((0..row.len()).map(over));
    } else {
        out.push(1);
        out.extend((0..row.len()).map(side));
    }
}

const ADLER: u32 = 65521;

fn adler(v: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for c in v.chunks(5552) {
        for x in c {
            a += *x as u32;
            b += a;
        }
        (a, b) = (a % ADLER, b % ADLER);
    }
    b << 16 | a
}

/// The sum of two pieces put together, the second `n` bytes long.
fn adler_of_both(x: u32, y: u32, n: usize) -> u32 {
    let n = (n % ADLER as usize) as u64;
    let m = ADLER as u64;
    let (a1, b1) = ((x & 0xffff) as u64, (x >> 16) as u64);
    let (a2, b2) = ((y & 0xffff) as u64, (y >> 16) as u64);
    let a = (a1 + a2 + m - 1) % m;
    let b = (b1 + b2 + n * (a1 + m - 1)) % m;
    (b as u32) << 16 | a as u32
}

/// Pages are always covered by a background, so the alpha channel can be dropped.
fn rgb(pm: &Pixmap) -> Vec<u8> {
    pm.data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|c| [c[0], c[1], c[2]])
        .collect()
}

pub fn area(page: &Page, bleed: bool) -> Rect {
    let t = page.trim();
    let mid = t.center()[0];
    let r = match page.half {
        Half::Whole => t,
        Half::Left => Rect { x1: mid, ..t },
        Half::Right => Rect { x0: mid, ..t },
    };
    if bleed { r.grow(page.bleed) } else { r }
}

/// A new folder for a series of files, so that the export overwrites nothing.
pub fn fresh_dir(parent: &Path, name: &str) -> Result<PathBuf> {
    for n in 1..1000 {
        let d = parent.join(if n == 1 {
            name.to_string()
        } else {
            format!("{name} {n}")
        });
        if !d.exists() {
            std::fs::create_dir_all(&d)?;
            return Ok(d);
        }
    }
    anyhow::bail!(crate::i18n::tf("Too many folders named {name}", &[&name]))
}

pub fn png(path: &Path, page: &Page, store: &Store, dpi: f32, bleed: bool) -> Result<()> {
    let pm = store.render(page, area(page, bleed), dpi / 25.4, true)?;
    write_png(path, &pm, dpi)
}

/// How images for the printer store their colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Color,
    Gray,
    /// Pure black and white without grey edges: tones give no moiré.
    Mono,
}

/// An image for a black and white printer: 8 bits of grey or 1 bit.
pub fn png_ink(
    path: &Path,
    page: &Page,
    store: &Store,
    dpi: f32,
    bleed: bool,
    ink: Ink,
) -> Result<()> {
    if ink == Ink::Color {
        return png(path, page, store, dpi, bleed);
    }
    let pm = store.render(page, area(page, bleed), dpi / 25.4, true)?;
    let gray: Vec<u8> = pm
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| ((c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114 + 500) / 1000) as u8)
        .collect();
    let mut e = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(path)?),
        pm.width(),
        pm.height(),
    );
    e.set_color(png::ColorType::Grayscale);
    let ppm = (dpi / 0.0254).round() as u32;
    e.set_pixel_dims(Some(png::PixelDimensions {
        xppu: ppm,
        yppu: ppm,
        unit: png::Unit::Meter,
    }));
    let data = if ink == Ink::Gray {
        gray
    } else {
        e.set_depth(png::BitDepth::One);
        gray.chunks(pm.width() as usize)
            .flat_map(|row| {
                row.chunks(8).map(|c| {
                    c.iter()
                        .enumerate()
                        .fold(0u8, |b, (i, v)| b | ((*v >= 128) as u8) << (7 - i))
                })
            })
            .collect()
    };
    let mut w = e.write_header()?;
    w.write_image_data(&data)?;
    w.finish()?;
    Ok(())
}

/// An image to send to friends: no bleed, longer side 2000 px, JPG.
pub fn share(path: &Path, page: &Page, store: &Store) -> Result<()> {
    let r = page.trim();
    // A long strip keeps a width readable on a phone.
    std::fs::write(
        path,
        jpeg_under(&store.render(page, r, share_scale(page), true)?, 10_000_000)?,
    )?;
    Ok(())
}

/// Pixels per millimetre of an image to send.
pub fn share_scale(page: &Page) -> f32 {
    let r = page.trim();
    let web = page.kind == PageKind::Webtoon || (r.w() - WEB_W).abs() < 0.01;
    let k = if web {
        1080.0 / r.w()
    } else {
        2000.0 / r.w().max(r.h())
    };
    k.min(60_000.0 / r.h())
}

/// Width of a page for the web: 1080 pixels at 300 DPI.
pub const WEB_W: f32 = 91.44;

/// A square for the episode thumbnail: the first character's face or the panel's centre.
pub fn thumb_area(k: &crate::model::Panel) -> Rect {
    use crate::model::Kind;
    let b = k.bbox();
    let who = k
        .objects()
        .filter(|o| o.visible && matches!(o.kind, Kind::Character(_)))
        .max_by(|a, b| a.size[1].total_cmp(&b.size[1]));
    let side = b.w().min(b.h());
    let (c, side) = match who {
        Some(o) => {
            let m = crate::aim::mouth(o);
            // In a small picture the head alone reads better than the whole figure.
            ([m[0], m[1]], side.min((o.size[1] * 0.62).max(side * 0.4)))
        }
        None => (b.center(), side),
    };
    let x = (c[0] - side / 2.0).clamp(b.x0, b.x1 - side);
    let y = (c[1] - side / 2.0).clamp(b.y0, b.y1 - side);
    Rect::new(x, y, x + side, y + side)
}

/// Episode thumbnail 300×300 px for WEBTOON and Tapas.
pub fn thumb(path: &Path, page: &Page, k: &crate::model::Panel, store: &Store) -> Result<()> {
    // Without the frame and neighbours only the drawing shows, also with curved panels.
    let mut k = k.clone();
    let r = thumb_area(&k);
    (k.border_w, k.radius) = (0.0, 0.0);
    k.set_shape(k.bbox().poly());
    k.objects_mut()
        .filter(|o| matches!(o.kind, crate::model::Kind::Bubble(_)))
        .for_each(|o| o.visible = false);
    let one = Page {
        panels: vec![k],
        objects: vec![],
        ..page.clone()
    };
    let mut pm = store.render(&one, r, 300.0 / r.w(), true)?;
    if (pm.width(), pm.height()) != (300, 300) {
        let mut q = Pixmap::new(300, 300).context(crate::i18n::tr("thumbnail"))?;
        q.draw_pixmap(
            0,
            0,
            pm.as_ref(),
            &Default::default(),
            resvg::tiny_skia::Transform::from_scale(
                300.0 / pm.width() as f32,
                300.0 / pm.height() as f32,
            ),
            None,
        );
        pm = q;
    }
    std::fs::write(path, jpeg_under(&pm, 500_000)?)?;
    Ok(())
}

/// PDF settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct PdfOpts {
    pub bleed: bool,
    /// Reading from the right: the reader lays spreads out as in manga.
    pub rtl: bool,
    /// Two pages on a landscape A4 sheet, to fold and staple.
    pub booklet: bool,
    pub gray: bool,
}

impl From<bool> for PdfOpts {
    fn from(bleed: bool) -> Self {
        PdfOpts {
            bleed,
            ..Default::default()
        }
    }
}

/// A vector PDF; every page has a TrimBox and a BleedBox.
pub fn pdf(
    path: &Path,
    title: &str,
    pages: &[&Page],
    store: &Store,
    opts: impl Into<PdfOpts>,
) -> Result<()> {
    std::fs::write(path, pdf_bytes(title, pages, store, opts)?)
        .with_context(|| crate::i18n::tf("Could not save {}", &[&path.display()]))
}

/// The same PDF in printing inks, by the ICC profile.
pub fn pdf_cmyk(
    path: &Path,
    title: &str,
    pages: &[&Page],
    store: &Store,
    opts: impl Into<PdfOpts>,
    icc: &Path,
) -> Result<()> {
    let out = crate::cmyk::Press::open(icc)?.convert(&pdf_bytes(title, pages, store, opts)?)?;
    std::fs::write(path, out)
        .with_context(|| crate::i18n::tf("Could not save {}", &[&path.display()]))
}

pub fn pdf_bytes(
    title: &str,
    pages: &[&Page],
    store: &Store,
    opts: impl Into<PdfOpts>,
) -> Result<Vec<u8>> {
    if pages.is_empty() {
        bail!(crate::i18n::tr("No pages to save"));
    }
    let PdfOpts {
        bleed,
        rtl,
        booklet,
        gray,
    } = opts.into();
    let sizes = store.sizes();
    let mut next = Ref::new(1);
    let (catalog, tree_id, info) = (next.bump(), next.bump(), next.bump());
    let mut pdf = Pdf::new();
    let mut kids = vec![];
    let mut parts = vec![];
    for p in pages {
        tick()?;
        let r = area(p, bleed);
        // The scale matches 300 DPI, so that fine tones do not turn into grey.
        let svg = page_svg(
            p,
            &View {
                rect: r,
                scale: 300.0 / 25.4,
                export: true,
                sizes: &sizes,
            },
        );
        let t = store.tree(&svg, true)?;
        let opts = svg2pdf::ConversionOptions {
            raster_scale: 2.0,
            ..Default::default()
        };
        let (chunk, x) = svg2pdf::to_chunk(&t, opts)
            .map_err(|e| anyhow!(crate::i18n::tf("Converting to PDF: {e}", &[&e])))?;
        let mut map: HashMap<Ref, Ref> = HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| next.bump()));
        let x = map[&x];
        if booklet {
            pdf.extend(&chunk);
            parts.push((x, r.w() * MM_PT, r.h() * MM_PT));
            continue;
        }
        let (page_id, content_id) = (next.bump(), next.bump());
        kids.push(page_id);
        let (w, h) = (r.w() * MM_PT, r.h() * MM_PT);
        let media = pdf_writer::Rect::new(0.0, 0.0, w, h);
        let b = if bleed { p.bleed * MM_PT } else { 0.0 };
        let trim = pdf_writer::Rect::new(b, b, w - b, h - b);
        let mut pg = pdf.page(page_id);
        pg.parent(tree_id)
            .media_box(media)
            .bleed_box(media)
            .trim_box(trim)
            .contents(content_id);
        pg.resources().x_objects().pair(Name(b"P"), x);
        pg.finish();
        let mut c = Content::new();
        c.transform([w, 0.0, 0.0, h, 0.0, 0.0]).x_object(Name(b"P"));
        pdf.stream(content_id, &c.finish());
        pdf.extend(&chunk);
    }
    if booklet {
        let (w, h) = (297.0 * MM_PT, 210.0 * MM_PT);
        for side in crate::booklet::sides(parts.len(), rtl) {
            let (page_id, content_id) = (next.bump(), next.bump());
            kids.push(page_id);
            let mut pg = pdf.page(page_id);
            pg.parent(tree_id)
                .media_box(pdf_writer::Rect::new(0.0, 0.0, w, h))
                .contents(content_id);
            let names = [Name(b"L"), Name(b"R")];
            let mut c = Content::new();
            let mut res = pg.resources();
            let mut xs = res.x_objects();
            for (i, (x, pw, ph)) in side
                .iter()
                .enumerate()
                .filter_map(|(i, s)| Some((i, parts[(*s)?])))
            {
                // Pages touch the fold, which joins spreads in the middle of the booklet.
                let k = (w / 2.0 / pw).min(h / ph);
                let left = if i == 0 { w / 2.0 - pw * k } else { w / 2.0 };
                xs.pair(names[i], x);
                c.save_state()
                    .transform([pw * k, 0.0, 0.0, ph * k, left, (h - ph * k) / 2.0])
                    .x_object(names[i])
                    .restore_state();
            }
            xs.finish();
            res.finish();
            pg.finish();
            pdf.stream(content_id, &c.finish());
        }
    }
    let mut cat = pdf.catalog(catalog);
    cat.pages(tree_id);
    // Booklet sheets are viewed one after another, the direction is already in the arrangement.
    if rtl && !booklet {
        cat.viewer_preferences()
            .direction(pdf_writer::types::Direction::R2L);
    }
    cat.finish();
    pdf.pages(tree_id).count(kids.len() as i32).kids(kids);
    pdf.document_info(info)
        .title(TextStr(title))
        .creator(TextStr("Kadrino"));
    let out = pdf.finish();
    if gray {
        crate::cmyk::gray(&out)
    } else {
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slices {
    pub width: u32,
    pub max_height: u32,
    pub max_bytes: usize,
    pub jpeg: bool,
}

/// Platform demands: name, width, height and weight of one file.
pub const PLATFORMS: [(&str, u32, u32, usize); 3] = [
    ("WEBTOON CANVAS: 800×1280, up to 2 MB", 800, 1280, 2_000_000),
    ("Tapas: 940 px wide, up to 10 MB", 940, 4000, 10_000_000),
    ("Own website: 1600×2560, up to 8 MB", 1600, 2560, 8_000_000),
];

/// Episode summary. WEBTOON CANVAS takes up to 100 images and 20 MB in total.
pub fn episode(files: &[PathBuf], canvas: bool) -> String {
    let mb = files
        .iter()
        .filter_map(|f| std::fs::metadata(f).ok())
        .map(|m| m.len())
        .sum::<u64>() as f64
        / 1e6;
    let n = files.len();
    if !canvas {
        return crate::i18n::tf("Files saved: {n}, {mb:.1} MB in total", &[&n, &mb]);
    }
    let s = crate::i18n::tf(
        "Saved {n} of 100 allowed files, {mb:.1} of 20 MB",
        &[&n, &mb],
    );
    if too_much(files) {
        crate::i18n::tf("Too much for one episode, split it. {s}", &[&s])
    } else {
        s
    }
}

/// More than WEBTOON CANVAS takes in one episode.
fn too_much(files: &[PathBuf]) -> bool {
    files.len() > 100
        || files
            .iter()
            .filter_map(|f| std::fs::metadata(f).ok())
            .map(|m| m.len())
            .sum::<u64>()
            > 20_000_000
}

/// Summary of several episodes at once; platform limits apply to each of them.
pub fn all_episodes(parts: &[Vec<PathBuf>], canvas: bool) -> String {
    if let [one] = parts {
        return episode(one, canvas);
    }
    let over: Vec<String> = parts
        .iter()
        .enumerate()
        .filter(|(_, f)| canvas && too_much(f))
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    let s = crate::i18n::tf(
        "Episodes saved: {}, files in total {}",
        &[&parts.len(), &parts.iter().map(Vec::len).sum::<usize>()],
    );
    if over.is_empty() {
        s
    } else {
        crate::i18n::tf("{s}. Too big for WEBTOON: {}", &[&s, &over.join(", ")])
    }
}

/// Places where the strip is cut, in mm. Looks for gaps between panels, and cuts
/// through a panel only when there is no other way.
pub fn cut_points(page: &Page, max_h: f32) -> Vec<(f32, f32)> {
    let mut busy: Vec<(f32, f32)> = vec![];
    for k in &page.panels {
        let mut b = k.bbox().grow(k.border_w);
        for o in k
            .objects()
            .filter(|o| o.pop != crate::model::Pop::None && o.visible)
        {
            b = b.union(&o.bounds());
        }
        busy.push((b.y0, b.y1));
    }
    busy.extend(page.objects.iter().map(|o| (o.bounds().y0, o.bounds().y1)));
    // A panel taller than the limit has to be cut, but not through a balloon and,
    // when possible, not through a character either.
    let inside = |f: &dyn Fn(&crate::model::Kind) -> bool| -> Vec<(f32, f32)> {
        page.panels
            .iter()
            .flat_map(|k| k.objects())
            .chain(&page.objects)
            .filter(|o| o.visible && !o.fills_panel() && f(&o.kind))
            .map(|o| o.bounds().grow(-2.0))
            .map(|b| (b.y0, b.y1))
            .collect()
    };
    use crate::model::Kind;
    let levels = [
        busy,
        inside(&|k| !matches!(k, Kind::Stroke(_))),
        inside(&|k| matches!(k, Kind::Bubble(_) | Kind::Text(_))),
    ];
    let mut out = vec![];
    let mut y: f32 = 0.0;
    while page.h - y > max_h + 0.01 {
        let end = y + max_h;
        // Candidates: lower edges of the taken bands and the limit itself.
        let best = |busy: &Vec<(f32, f32)>| {
            busy.iter()
                .flat_map(|b| [b.1 + 0.2, b.0 - 0.2])
                .chain([end])
                .filter(|c| {
                    *c > y + max_h * 0.3 && *c <= end && !busy.iter().any(|b| b.0 < *c && *c < b.1)
                })
                .max_by(f32::total_cmp)
        };
        let cut = levels.iter().find_map(best).unwrap_or(end);
        out.push((y, cut));
        y = cut;
    }
    out.push((y, page.h));
    out
}

pub fn webtoon(
    dir: &Path,
    stem: &str,
    page: &Page,
    store: &Store,
    s: Slices,
) -> Result<Vec<PathBuf>> {
    let k = s.width as f32 / page.w;
    // Limits rounded to full pixels, so that no seam shows between files.
    let px: Vec<(u32, u32)> = cut_points(page, s.max_height as f32 / k)
        .into_iter()
        .map(|(a, b)| ((a * k).round() as u32, (b * k).round() as u32))
        .filter(|(a, b)| b > a)
        .collect();
    let mut out = vec![];
    for (i, (a, b)) in px.into_iter().enumerate() {
        tick()?;
        let b = b.min(a + s.max_height);
        let pm = store.render(
            page,
            Rect::new(0.0, a as f32 / k, page.w, b as f32 / k),
            k,
            true,
        )?;
        let path = dir.join(format!(
            "{stem}_{:03}.{}",
            i + 1,
            if s.jpeg { "jpg" } else { "png" }
        ));
        if s.jpeg {
            std::fs::write(&path, jpeg_under(&pm, s.max_bytes)?)?;
        } else {
            write_png(&path, &pm, 72.0)?;
            if std::fs::metadata(&path)?.len() as usize > s.max_bytes {
                // The PNG exceeded the platform's limit: this piece is saved as JPG.
                std::fs::remove_file(&path)?;
                let path = path.with_extension("jpg");
                std::fs::write(&path, jpeg_under(&pm, s.max_bytes)?)?;
                out.push(path);
                continue;
            }
        }
        out.push(path);
    }
    Ok(out)
}

fn jpeg_under(pm: &Pixmap, max: usize) -> Result<Vec<u8>> {
    let data = rgb(pm);
    for q in [95, 90, 85, 78, 70, 60, 50] {
        let mut v = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, q).encode(
            &data,
            pm.width(),
            pm.height(),
            image::ExtendedColorType::Rgb8,
        )?;
        if v.len() <= max {
            return Ok(v);
        }
    }
    bail!(crate::i18n::tf(
        "Could not fit a piece within the {} KB limit",
        &[&(max / 1000)]
    ))
}

fn tr_note(s: &str) -> String {
    format!("\n{}\n", crate::i18n::tr(s))
}

/// A list of the files used with their licences: proof of origin for a publisher.
pub fn license_report(project: &Project, store: &Store) -> String {
    let mut s = crate::i18n::tf("Assets used in the project “{}”\n\n", &[&project.name]);
    let mut used: Vec<Asset> = project
        .used_assets()
        .iter()
        .filter_map(|i| store.get(i))
        .collect();
    used.sort_by(|a, b| a.name.cmp(&b.name));
    // A photo and its changed version are one source.
    used.dedup_by(|a, b| (&a.name, &a.source, &a.license) == (&b.name, &b.source, &b.license));
    for a in &used {
        s += &crate::i18n::tf(
            "- {}\n  Licence: {}\n  Source: {}\n",
            &[
                &crate::i18n::tr(&a.name),
                &crate::i18n::tr(&a.license),
                &a.source,
            ],
        );
        if !a.author.is_empty() {
            s += &crate::i18n::tf("  Author: {}\n", &[&a.author]);
        }
    }
    let has = |l: &str| used.iter().any(|a| a.license == l);
    let by = |who: &str| {
        used.iter()
            .any(|a| a.license == "CC BY-SA 4.0" && a.author.starts_with(who))
    };
    if by("Mulberry") {
        s += tr_note("Text to put in the comic: Mulberry Symbols, Copyright Steve Lee. License: CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/). Mention it when you changed the pictures.").as_str();
    }
    if by("OpenMoji") {
        s += tr_note("Text to put in the comic: Emoji by OpenMoji, the open-source emoji and icon project. License: CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/). Mention it when you changed the pictures.").as_str();
    }
    if has("Apache 2.0") {
        s += "\nNoto Emoji: Copyright Google LLC. Licensed under the Apache License, Version 2.0: https://www.apache.org/licenses/LICENSE-2.0\n";
    }
    let mut mit: Vec<&str> = used
        .iter()
        .filter(|a| a.license == "MIT")
        .map(|a| {
            if a.author.is_empty() {
                a.source.as_str()
            } else {
                a.author.as_str()
            }
        })
        .collect();
    mit.sort();
    mit.dedup();
    if !mit.is_empty() {
        s += &format!(
            "\nThe MIT License. Copyright (c) {}\n\n{}\n",
            mit.join(", "),
            include_str!("../assets/licenses/MIT.txt")
        );
    }
    if has("ISC") {
        s += &format!(
            "\nISC License. Copyright (c) Lucide Icons and Contributors\n\n{}\n",
            include_str!("../assets/licenses/ISC.txt")
        );
    }
    if used.is_empty() {
        s += crate::i18n::tr("No embedded images.\n");
    }
    let fonts = crate::storage::used_fonts(project.every_page());
    if fonts.is_empty() {
        return s;
    }
    s += crate::i18n::tr("\nFonts (SIL Open Font License 1.1):\n");
    for f in fonts {
        s += &format!("- {f}\n");
    }
    s
}

/// Notes before publishing: text too small, resolution too low, text outside
/// the safe area.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub page: usize,
    pub object: u64,
    pub text: String,
    /// A small thing that does not hold back publishing.
    pub minor: bool,
}

impl Issue {
    fn new(page: usize, object: u64, text: impl Into<String>) -> Self {
        Issue {
            page,
            object,
            text: crate::i18n::tr(&text.into()).into(),
            minor: false,
        }
    }
    fn minor(self) -> Self {
        Issue {
            minor: true,
            ..self
        }
    }
}

/// What part of the smaller object lies under or over the other one.
fn overlap(a: &crate::model::Object, b: &crate::model::Object) -> f32 {
    let (s, t) = if a.size[0] * a.size[1] < b.size[0] * b.size[1] {
        (a, b)
    } else {
        (b, a)
    };
    let at = |i: usize| (i as f32 + 0.5) / 12.0 - 0.5;
    let pts: Vec<_> = (0..144)
        .map(|k| s.to_page([at(k % 12) * s.size[0], at(k / 12) * s.size[1]]))
        .filter(|p| s.hit(*p))
        .collect();
    pts.iter().filter(|p| t.hit(**p)).count() as f32 / pts.len().max(1) as f32
}

/// Grids that are almost the same beat against each other; identical ones overlap,
/// and turned by about 30 degrees the pattern is too fine to see.
fn moire(a: &crate::model::ToneObj, b: &crate::model::ToneObj) -> bool {
    let turn = (a.angle - b.angle).rem_euclid(90.0);
    let turn = turn.min(90.0 - turn);
    let ratio = a.pitch.max(b.pitch) / a.pitch.min(b.pitch).max(0.01);
    let same = turn < 0.5 && ratio < 1.01;
    !same && turn < 25.0 && ratio < 1.6
}

/// Whether tone areas in one panel overlap; an empty area is the whole panel.
fn tones_meet(a: &crate::model::ToneObj, b: &crate::model::ToneObj) -> bool {
    use crate::geom::contains;
    a.area.is_empty()
        || b.area.is_empty()
        || a.area.iter().any(|p| contains(&b.area, *p))
        || b.area.iter().any(|p| contains(&a.area, *p))
}

/// Screen width of a typical phone in mm.
pub const PHONE_W: f32 = 70.0;

pub fn check(project: &Project, store: &Store) -> Vec<Issue> {
    use crate::model::Kind;
    let mut out = vec![];
    for (pi, p) in project.pages.iter().enumerate() {
        let safe = p.trim().grow(-(p.margin * 0.5).min(5.0));
        let page_area = p.bleed_rect().grow(1.0);
        let blank = !p
            .panels
            .iter()
            .flat_map(|k| k.objects())
            .chain(&p.objects)
            .any(|o| o.visible)
            && p.panels.iter().all(|k| k.fill.is_none_or(|f| f == p.bg));
        if blank {
            out.push(Issue::new(pi, 0, "This page is empty"));
        }
        let words: Vec<_> = p
            .panels
            .iter()
            .flat_map(|k| k.objects())
            .chain(&p.objects)
            .filter(|o| o.visible && matches!(o.kind, Kind::Bubble(_) | Kind::Text(_)))
            .collect();
        for (n, a) in words.iter().enumerate() {
            let joined = |b: &crate::model::Object| matches!((&a.kind, &b.kind), (Kind::Bubble(x), Kind::Bubble(y)) if x.link != 0 && x.link == y.link);
            if words[n + 1..]
                .iter()
                .any(|b| !joined(b) && overlap(a, b) > 0.15)
            {
                out.push(Issue::new(
                    pi,
                    a.id,
                    "A text or balloon is partly covered by another",
                ));
            }
        }
        for k in &p.panels {
            let b = k.bbox();
            if b.x0 < page_area.x0
                || b.y0 < page_area.y0
                || b.x1 > page_area.x1
                || b.y1 > page_area.y1
            {
                out.push(Issue::new(
                    pi,
                    k.id,
                    "The panel sticks out of the page and will be cut off",
                ));
            }
            if !blank && k.fill.is_none_or(|f| f == p.bg) && !k.objects().any(|o| o.visible) {
                out.push(Issue::new(pi, k.id, "The panel is empty"));
            }
            // Printers trim within about 1 mm: an edge must lie past the bleed or clearly inside.
            let (t, e) = (p.trim(), p.bleed_rect());
            let short = [b.x0 - e.x0, b.y0 - e.y0, e.x1 - b.x1, e.y1 - b.y1]
                .iter()
                .zip([b.x0 - t.x0, b.y0 - t.y0, t.x1 - b.x1, t.y1 - b.y1])
                .any(|(to_bleed, to_trim)| *to_bleed > 0.3 && to_trim < 1.0);
            if p.kind == PageKind::Print && p.bleed > 0.0 && short {
                out.push(Issue::new(pi, k.id, "The panel edge lies on the trim line. Drag it past the bleed or pull it back inside the page"));
            }
        }
        for k in p.panels.iter().filter(|_| p.kind == PageKind::Print) {
            let screens: Vec<_> = k
                .objects()
                .filter(|o| o.visible)
                .filter_map(|o| {
                    if let Kind::Tone(t) = &o.kind {
                        t.is_screen().then_some((o, t))
                    } else {
                        None
                    }
                })
                .collect();
            for (o, t) in &screens {
                if t.lpi() > 65.0 {
                    out.push(Issue::new(pi, o.id, crate::i18n::tf("The tone has {:.0} lines per inch and may blur together in print. Up to 60 is safe", &[&t.lpi()])));
                }
            }
            for (n, (a, t)) in screens.iter().enumerate() {
                let clash = screens[n + 1..]
                    .iter()
                    .any(|(_, u)| moire(t, u) && tones_meet(t, u));
                if clash {
                    out.push(Issue::new(pi, a.id, "Two tones on top of each other make moiré, an ugly pattern. Give them the same spacing and angle or keep one"));
                }
            }
        }
        for (panel, o) in p
            .panels
            .iter()
            .flat_map(|k| k.objects().map(move |o| (Some(k), o)))
            .chain(p.objects.iter().map(|o| (None, o)))
        {
            if !o.visible {
                continue;
            }
            let mut add = |text: String| out.push(Issue::new(pi, o.id, text));
            let (txt, size) = match &o.kind {
                Kind::Bubble(b) => {
                    let l = crate::bubble::fit_text(b, o.size);
                    if l.is_none() && !b.text.text.trim().is_empty() {
                        add("The text does not fit in the balloon".into());
                    }
                    (
                        Some(&b.text),
                        l.map_or(b.text.size_pt, |l| l.size_mm / crate::text::PT),
                    )
                }
                Kind::Text(t) if !t.stretch => (
                    Some(&t.text),
                    t.text.size_pt * o.track.as_ref().map_or(1.0, |x| x.squeeze(&t.text, o.size)),
                ),
                Kind::Text(t) => (Some(&t.text), 99.0),
                _ => (None, 99.0),
            };
            if let Some(t) = txt {
                if crate::i18n::is(t.text.trim(), "Type text") {
                    add("The placeholder “Type text” is still there".into());
                }
                let miss = crate::text::missing_glyphs(&t.font, &t.letters());
                if !miss.is_empty() {
                    add(crate::i18n::tf(
                        "The font {} has no characters: {miss}",
                        &[&t.font, &miss],
                    ));
                }
                if p.kind == PageKind::Webtoon {
                    let on_phone = size * PHONE_W / p.w;
                    if on_phone < 6.0 {
                        add(crate::i18n::tf(
                            "The text will be too small on a phone ({on_phone:.1} pt)",
                            &[&on_phone],
                        ));
                    }
                } else if size < 6.0 {
                    add(crate::i18n::tf("Text below 6 pt ({size:.1} pt)", &[&size]));
                }
                let c = crate::geom::bbox(&o.corners());
                if c.x0 < safe.x0 || c.y0 < safe.y0 || c.x1 > safe.x1 || c.y1 > safe.y1 {
                    add("The text leaves the safe area of the page".into());
                }
                let mid = p.w / 2.0;
                if p.spread && c.x0 < mid + crate::spread::FOLD && c.x1 > mid - crate::spread::FOLD
                {
                    add(
                        "The text lies on the fold of the spread and will get lost in the spine"
                            .into(),
                    );
                }
            }
            if let Kind::Image(i) = &o.kind {
                let Some(a) = store.get(&i.asset).filter(|a| a.ext != "svg") else {
                    continue;
                };
                let mm = match (i.tile.or(o.track.as_ref().map(|t| t.item)), i.fill, panel) {
                    (Some(t), ..) => t,
                    (None, true, Some(k)) => crate::scene::cover(
                        crate::scene::tilted(k.bbox(), i.turn),
                        [a.w, a.h],
                        i.focus,
                        i.zoom,
                    )
                    .w(),
                    _ => o.size[0],
                };
                let dpi = a.w / (mm / 25.4);
                if p.kind == PageKind::Print && dpi < 200.0 {
                    add(crate::i18n::tf(
                        "The image has only {dpi:.0} DPI in print",
                        &[&dpi],
                    ));
                }
            }
        }
    }
    for (pi, p) in project.pages.iter().enumerate() {
        for k in &p.panels {
            let open = p.open_part(p.trim());
            for o in k.objects().filter(|o| {
                o.visible
                    && matches!(
                        o.kind,
                        crate::model::Kind::Bubble(_) | crate::model::Kind::Text(_)
                    )
            }) {
                let (b, r) = (crate::geom::bbox(&o.corners()), k.bbox());
                if k.objects().any(|w| {
                    w.visible
                        && crate::aim::speaks(w)
                        && crate::aim::hides(crate::aim::mouth(w), b) > 0.3
                }) {
                    out.push(Issue::new(pi, o.id, "A text or balloon covers a face"));
                }
                if p.is_story() && (b.y0 < open.y0 - 0.5 || b.y1 > open.y1 + 0.5) {
                    out.push(Issue::new(
                        pi,
                        o.id,
                        "The buttons of the phone app will cover this text",
                    ));
                }
                if let crate::model::Kind::Bubble(x) = &o.kind {
                    // Joined balloons share a tail, and a caption may lie in the corner.
                    let near = |a: f32, z: f32| (a - z).abs() < 0.5;
                    if x.shape != crate::model::BubbleShape::Caption
                        && k.is_box()
                        && (near(b.x0, r.x0)
                            || near(b.x1, r.x1)
                            || near(b.y0, r.y0)
                            || near(b.y1, r.y1))
                    {
                        out.push(Issue::new(pi, o.id, "The balloon only touches the panel edge. Move it away or clearly past the edge").minor());
                    }
                    for t in x.tails.iter().filter(|t| t.to != 0) {
                        let Some(m) = k.objects().find(|w| w.id == t.to).map(crate::aim::mouth)
                        else {
                            continue;
                        };
                        let q = o.to_page(t.tip);
                        if (q[0] - m[0]).hypot(q[1] - m[1]) > m[2] * 3.5 {
                            out.push(
                                Issue::new(pi, o.id, "The tail ends far from the one who speaks")
                                    .minor(),
                            );
                        }
                    }
                }
            }
            for l in k
                .layers
                .iter()
                .filter(|l| !l.visible && !l.objects.is_empty())
            {
                out.push(
                    Issue::new(
                        pi,
                        k.id,
                        crate::i18n::tf(
                            "The {} layer is hidden and will not be in the file",
                            &[&l.name],
                        ),
                    )
                    .minor(),
                );
            }
            for o in k
                .objects()
                .filter(|o| o.visible && o.pop == crate::model::Pop::None && !o.fills_panel())
            {
                if !o.bounds().intersects(&k.bbox()) {
                    out.push(Issue::new(
                        pi,
                        o.id,
                        crate::i18n::tf("{} lies outside its panel and cannot be seen", &[&o.name]),
                    ));
                }
            }
        }
        for o in p.all_objects() {
            if matches!(&o.kind, Kind::Image(i) if store.get(&i.asset).is_none()) {
                out.push(Issue::new(
                    pi,
                    o.id,
                    "The image file is missing. Import it again",
                ));
            }
            if matches!(&o.kind, Kind::Bubble(b) if b.text.text.trim().is_empty()) {
                out.push(Issue::new(pi, o.id, "The balloon is empty").minor());
            }
        }
    }
    let shared = |o: &&crate::model::Object| {
        std::iter::once(*o).chain(o.own_parts()).any(|o| matches!(&o.kind, Kind::Image(i) if i.origin.iter().chain([&i.asset]).any(|a| store.get(a).is_some_and(|a| a.license == "CC BY-SA 4.0"))))
    };
    if let Some((i, o)) = project
        .pages
        .iter()
        .enumerate()
        .find_map(|(i, p)| p.all_objects().find(shared).map(|o| (i, o)))
    {
        out.push(Issue::new(i, o.id, "The comic uses OpenMoji or Mulberry pictures. Credit them in the comic (File, Save the licence list has the text) and share changed ones under the same licence, CC BY-SA").minor());
    }
    for i in (0..project.pages.len()).filter(|&i| crate::spread::misplaced(&project.pages, i)) {
        out.push(Issue::new(i, 0, "The spread starts on a right-hand page and will be split in print. Add or remove one page before it"));
    }
    // Printers want one format in the whole booklet.
    let sheet = |p: &Page| [if p.spread { p.w / 2.0 } else { p.w }, p.h, p.bleed];
    let mut paper = project
        .pages
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind == PageKind::Print);
    if let Some((_, first)) = paper.next() {
        let odd = |p: &Page| {
            sheet(p)
                .iter()
                .zip(sheet(first))
                .any(|(a, b)| (a - b).abs() > 0.1)
        };
        out.extend(paper.filter(|(_, p)| odd(p)).map(|(i, _)| {
            Issue::new(
                i,
                0,
                "This page has a different size or bleed than the first",
            )
        }));
    }
    let print = crate::spread::before(&project.pages, project.pages.len());
    if print > 4 && !print.is_multiple_of(4) {
        out.push(Issue::new(project.pages.len() - 1, 0, crate::i18n::tf("A stapled booklet needs a page count divisible by 4, and there are {print}. Ignore this with other bindings", &[&print])).minor());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn a_picture_packed_in_parts_opens_the_same() {
        for (w, h) in [(1, 1), (7, 63), (301, 64), (320, 65), (500, 1700)] {
            let mut pm = Pixmap::new(w, h).unwrap();
            let mut x = 7u32;
            for (i, p) in pm.data_mut().chunks_mut(4).enumerate() {
                // Flat places, slopes and noise.
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                let (col, row) = (i as u32 % w, i as u32 / w);
                let v = match row / 50 % 3 {
                    0 => 200,
                    1 => (col + row) as u8,
                    _ => (x >> 24) as u8,
                };
                p.copy_from_slice(&[v, v / 2, 255 - v, 255]);
            }
            let f =
                std::env::temp_dir().join(format!("kadrino-{}-{w}x{h}.png", std::process::id()));
            write_png(&f, &pm, 300.0).unwrap();
            let same = image::open(&f).unwrap().to_rgb8().into_raw() == rgb(&pm);
            std::fs::remove_file(&f).unwrap();
            assert!(same, "{w}x{h}");
        }
    }

    #[test]
    fn mono_png_has_only_black_and_white() {
        let store = Store::default();
        let pr = crate::starters::STARTERS[3].project(&store);
        let f = std::env::temp_dir().join(format!("kadrino-mono-{}.png", std::process::id()));
        png_ink(&f, &pr.pages[0], &store, 100.0, true, Ink::Mono).unwrap();
        let img = image::open(&f).unwrap().to_luma8();
        std::fs::remove_file(&f).unwrap();
        assert_eq!(img.width(), 740);
        assert!(img.pixels().all(|p| p[0] == 0 || p[0] == 255));
        assert!(img.pixels().any(|p| p[0] == 0));
    }

    #[test]
    fn licences_that_ask_for_a_note_get_it() {
        let store = Store::default();
        let mut p = Project::new("x");
        let put = |p: &mut Project, r: &str, license: &str, who: &str| {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {r} 9'><rect width='5' height='5'/></svg>"
            );
            let a = store
                .import("a", svg.into(), license, "https://x/", who)
                .unwrap();
            let img = ImageObj {
                asset: a.id,
                fill: false,
                focus: [0.5; 2],
                zoom: 1.0,
                tile: None,
                recolor: Default::default(),
                photo: Default::default(),
                origin: None,
                turn: 0.0,
                shift: [0.0; 2],
            };
            p.pages[0]
                .objects
                .push(Object::new("a", [50.0, 50.0], [9.0, 9.0], Kind::Image(img)));
        };
        put(&mut p, "7", "CC0 1.0", "Zed");
        let has = |p: &Project, t: &str| license_report(p, &store).contains(t);
        assert!(!has(&p, "MIT License") && !has(&p, "OpenMoji") && !has(&p, "Apache"));
        let credit = |p: &Project| {
            check(p, &store)
                .iter()
                .filter(|i| i.text.contains("OpenMoji"))
                .count()
        };
        assert_eq!(credit(&p), 0);
        put(&mut p, "8", "MIT", "Ann");
        put(&mut p, "9", "Apache 2.0", "Google");
        put(&mut p, "10", "CC BY-SA 4.0", "OpenMoji");
        assert!(
            has(&p, "The MIT License. Copyright (c) Ann\n")
                && has(&p, "WITHOUT WARRANTY")
                && has(&p, "apache.org/licenses")
                && has(&p, "licenses/by-sa/4.0")
        );
        assert_eq!(credit(&p), 1);
    }

    #[test]
    fn check_finds_empty_panels_edges_on_the_cut_and_page_count() {
        let store = Store::default();
        let mut pr = crate::starters::STARTERS[1].project(&store);
        let says = |pr: &Project, t: &str| check(pr, &store).iter().any(|i| i.text.contains(t));
        assert!(!says(&pr, "empty") && !says(&pr, "trim") && !says(&pr, "divisible"));
        pr.pages[0].panels[0]
            .layers
            .iter_mut()
            .for_each(|l| l.objects.clear());
        let e = pr.pages[0].bleed_rect();
        for q in &mut pr.pages[0].panels[1].poly {
            q[1] = q[1].max(1.0).min(if q[1] < 60.0 { 0.0 } else { 999.0 });
        }
        assert!(says(&pr, "empty") && says(&pr, "trim"));
        for q in &mut pr.pages[0].panels[1].poly {
            q[1] = if q[1] < 60.0 { e.y0 } else { q[1] };
        }
        assert!(!says(&pr, "trim"));
        pr.pages = vec![pr.pages[0].clone(); 6];
        assert!(says(&pr, "divisible"));
    }

    #[test]
    fn tall_panel_is_not_cut_through_a_bubble() {
        let mut p = Page::webtoon("w", 400.0);
        let k = Panel::new(Rect::new(4.0, 4.0, 96.0, 396.0).poly());
        let id = k.id;
        p.panels.push(k);
        p.insert(
            Some(id),
            L_TEXT,
            Object::new(
                "",
                [50.0, 160.0],
                [40.0, 20.0],
                Kind::Bubble(BubbleObj::new(BubbleShape::Oval, "Text")),
            ),
        );
        let c = cut_points(&p, 160.0);
        assert!(c.iter().all(|c| c.1 < 151.0 || c.1 > 169.0), "{c:?}");
        assert!(c.iter().all(|c| c.1 - c.0 < 160.1));
    }

    #[test]
    fn slices_prefer_gaps_and_cover_everything() {
        let mut p = Page::webtoon("w", 500.0);
        for i in 0..6 {
            p.panels.push(Panel::new(
                Rect::new(4.0, 10.0 + i as f32 * 80.0, 96.0, 70.0 + i as f32 * 80.0).poly(),
            ));
        }
        let c = cut_points(&p, 160.0);
        assert_eq!((c[0].0, c.last().unwrap().1), (0.0, 500.0));
        for w in c.windows(2) {
            assert_eq!(w[0].1, w[1].0);
            assert!(
                !p.panels
                    .iter()
                    .any(|k| k.bbox().y0 < w[0].1 && w[0].1 < k.bbox().y1)
            );
        }
        assert!(c.iter().all(|s| s.1 - s.0 <= 160.01));
        // A panel taller than the limit has to be cut.
        p.panels = vec![Panel::new(Rect::new(4.0, 10.0, 96.0, 490.0).poly())];
        assert!(cut_points(&p, 160.0).iter().all(|s| s.1 - s.0 <= 160.01));
    }

    #[test]
    fn pdf_has_every_page_and_boxes() {
        let store = Store::default();
        let p = Page::print("a", 210.0, 297.0);
        let b = pdf_bytes("Żółw", &[&p, &p], &store, true).unwrap();
        let r2l = pdf_bytes(
            "Żółw",
            &[&p],
            &store,
            PdfOpts {
                bleed: true,
                rtl: true,
                ..Default::default()
            },
        )
        .unwrap();
        let has = |b: &[u8]| b.windows(4).any(|w| w == b"/R2L");
        assert!(has(&r2l) && !has(&b));
        let s = String::from_utf8_lossy(&b);
        assert!(
            b.starts_with(b"%PDF")
                && s.contains("/Count 2")
                && s.contains("/TrimBox")
                && s.contains("/BleedBox")
        );
    }

    #[test]
    fn booklet_and_gray_pdf() {
        let store = Store::default();
        let project = crate::demo::project(&store);
        let one = &project.pages[0];
        let pages = [one, one, one, one, one];
        let b = pdf_bytes(
            "t",
            &pages,
            &store,
            PdfOpts {
                booklet: true,
                gray: true,
                ..Default::default()
            },
        )
        .unwrap();
        let doc = lopdf::Document::load_mem(&b).unwrap();
        assert_eq!(doc.get_pages().len(), 4);
        assert_eq!(crate::cmyk::colorful(&b).unwrap(), 0);
        let color = pdf_bytes("t", &[one], &store, false).unwrap();
        assert!(crate::cmyk::colorful(&color).unwrap() > 100);
    }

    #[test]
    fn page_renders_at_300_dpi() {
        let p = Page::print("a", 210.0, 297.0);
        let pm = Store::default()
            .render(&p, p.trim(), 300.0 / 25.4, true)
            .unwrap();
        assert_eq!((pm.width(), pm.height()), (2480, 3508));
    }

    #[test]
    fn check_warns_about_moire_and_text_on_the_fold() {
        let store = Store::default();
        let mut pr = Project::new("t");
        let tone = |pitch: f32, angle: f32| {
            Object::new(
                "r",
                [0.0; 2],
                [1.0; 2],
                Kind::Tone(ToneObj {
                    pitch,
                    angle,
                    ..ToneObj::new(ToneKind::Dots)
                }),
            )
        };
        let says = |pr: &Project, t: &str| check(pr, &store).iter().any(|i| i.text.contains(t));
        for (b, bad) in [
            ((1.2, 45.0), false),
            ((1.3, 45.0), true),
            ((1.2, 50.0), true),
            ((1.2, 75.0), false),
            ((3.0, 45.0), false),
        ] {
            pr.pages[0].panels[0].layer_mut(L_COLOR).objects =
                vec![tone(1.2, 45.0), tone(b.0, b.1)];
            assert_eq!(says(&pr, "moiré"), bad, "{b:?}");
        }
        assert!(!says(&pr, "blur"));
        pr.pages[0].panels[0].layer_mut(L_COLOR).objects = vec![tone(0.35, 45.0)];
        assert!(says(&pr, "blur"));
        let mut s = crate::spread::blank(&pr.pages[0], "r");
        s.objects.push(Object::new(
            "t",
            [s.w / 2.0, 80.0],
            [30.0, 10.0],
            Kind::Text(TextObj::plain("ups")),
        ));
        pr.pages.push(s);
        assert!(says(&pr, "fold") && !says(&pr, "right-hand page"));
        pr.pages.remove(0);
        assert!(says(&pr, "right-hand page"));
    }

    #[test]
    fn episode_thumbnail_is_a_300_px_square() {
        let store = Store::default();
        let pr = crate::demo::project(&store);
        let f = std::env::temp_dir().join(format!("kadrino-mini-{}.jpg", std::process::id()));
        for k in &pr.pages[0].panels {
            thumb(&f, &pr.pages[0], k, &store).unwrap();
            let img = image::open(&f).unwrap();
            assert_eq!((img.width(), img.height()), (300, 300));
        }
        std::fs::remove_file(&f).unwrap();
    }

    #[test]
    fn long_export_counts_pages_and_can_be_stopped() {
        use std::sync::atomic::Ordering::Relaxed;
        std::thread::spawn(|| {
            let (p, store, t) = (
                Page::print("", 40.0, 40.0),
                Store::default(),
                std::sync::Arc::new(Track::default()),
            );
            follow(t.clone());
            assert!(pdf_bytes("", &[&p, &p, &p], &store, false).is_ok());
            assert_eq!(t.done.load(Relaxed), 3);
            t.stop.store(true, Relaxed);
            assert!(pdf_bytes("", &[&p, &p, &p], &store, false).is_err());
            assert_eq!(t.done.load(Relaxed), 4);
        })
        .join()
        .unwrap();
    }
}
