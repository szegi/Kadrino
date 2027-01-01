//! Turns the page's SVG into pixels, and the preview thread.
use crate::model::{Asset, P, Page, Rect};
use crate::scene::{View, page_svg};
use anyhow::{Context, Result, anyhow, bail};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, ImageHrefResolver, ImageKind, Options, Tree};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};

/// The preview uses smaller copies of big photos.
const PROXY_PX: u32 = 1400;

struct Stored {
    asset: Asset,
    proxy: Option<Arc<Vec<u8>>>,
}

/// Files embedded in the project, shared by the interface and the preview thread.
#[derive(Default)]
pub struct Store {
    items: RwLock<HashMap<String, Stored>>,
    svg: Mutex<HashMap<String, Tree>>,
    /// Answers of `sketchable`.
    plain: Mutex<HashMap<String, bool>>,
    /// Where images and characters are transparent, on a `GRID`×`GRID` grid.
    masks: Mutex<HashMap<String, Arc<Vec<bool>>>>,
    /// Photos in greys or dots, for the brush of one's own things.
    moods: Mutex<HashMap<String, Arc<Vec<u8>>>>,
}

const GRID: u32 = 48;

/// A key in `ImageObj::recolor` that asks for black outlines instead of colours.
pub const LINES: &str = "lines";

fn fontdb() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

/// Options for foreign SVG files: no access to the disk or network.
fn foreign_options(with_fonts: bool) -> Options<'static> {
    let mut o = Options {
        image_href_resolver: ImageHrefResolver {
            resolve_data: ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    };
    if with_fonts {
        o.fontdb = fontdb();
    }
    o
}

/// True for a JPG in CMYK: its frame says that a pixel has four parts.
fn four_inks(jpg: &[u8]) -> bool {
    let mut i = 2;
    while let Some(&[0xff, mark, a, b]) = jpg.get(i..i + 4) {
        match mark {
            0xff => i += 1,
            0xc0..=0xcf if !matches!(mark, 0xc4 | 0xc8 | 0xcc) => {
                return jpg.get(i + 9) == Some(&4);
            }
            _ => i += 2 + u16::from_be_bytes([a, b]) as usize,
        }
    }
    false
}

/// Groups in groups without end: reading such a drawing would take the whole stack and close
/// the program.
pub fn too_deep(data: &[u8]) -> bool {
    const MOST: i32 = 150;
    let whole;
    let data = if data.starts_with(&[0x1f, 0x8b]) {
        match resvg::usvg::decompress_svgz(data) {
            Ok(d) => {
                whole = d;
                &whole[..]
            }
            Err(_) => return false,
        }
    } else {
        data
    };
    let (mut i, mut deep) = (0, 0i32);
    let find = |from: usize, what: &[u8]| {
        (data[from..].windows(what.len()).position(|w| w == what))
            .map_or(data.len(), |p| from + p + what.len())
    };
    while i < data.len() {
        let rest = &data[i..];
        if rest[0] != b'<' {
            i += 1;
        } else if rest.starts_with(b"<!--") {
            i = find(i + 4, b"-->");
        } else if rest.starts_with(b"<![CDATA[") {
            i = find(i, b"]]>");
        } else if rest.starts_with(b"</") {
            deep -= 1;
            i += 2;
        } else if rest.starts_with(b"<!") || rest.starts_with(b"<?") {
            i += 2;
        } else {
            // The end of a tag inside quotation marks does not count.
            let mut quote = 0;
            i += 1;
            while i < data.len() && (quote != 0 || data[i] != b'>') {
                match data[i] {
                    c @ (b'"' | b'\'') if quote == 0 => quote = c,
                    c if c == quote => quote = 0,
                    _ => {}
                }
                i += 1;
            }
            if i < data.len() && data[i - 1] != b'/' {
                deep += 1;
            }
            if deep > MOST {
                return true;
            }
        }
    }
    false
}

fn parse_svg(data: &[u8]) -> Result<Tree> {
    if too_deep(data) {
        bail!(crate::i18n::tr(
            "This SVG file has too many groups inside one another"
        ));
    }
    let has_text = data.windows(5).any(|w| w == b"<text");
    Tree::from_data(data, &foreign_options(has_text))
        .context(crate::i18n::tr("Could not read the SVG file"))
}

pub const MAX_IMAGE_PX: u64 = 120_000_000;

pub fn decode(data: &[u8]) -> Result<image::DynamicImage> {
    let r = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?;
    let (w, h) = r
        .into_dimensions()
        .context(crate::i18n::tr("Unknown image format"))?;
    if w as u64 * h as u64 > MAX_IMAGE_PX {
        bail!(crate::i18n::tf("The image is too big ({w}×{h})", &[&w, &h]));
    }
    Ok(image::load_from_memory(data)?)
}

impl Store {
    /// Checks the file, measures it and finds the most important point.
    pub fn import(
        &self,
        name: &str,
        data: Vec<u8>,
        license: &str,
        source: &str,
        author: &str,
    ) -> Result<Asset> {
        let id = format!("{:016x}", hash(&data));
        if let Some(a) = self.get(&id) {
            return Ok(a);
        }
        let head = &data[..data.len().min(1024)];
        let is_svg = head.windows(4).any(|w| w == b"<svg")
            || head.starts_with(b"<?xml")
            || head.starts_with(&[0x1f, 0x8b]);
        let (ext, w, h, focus, data) = if is_svg {
            let t = parse_svg(&data)?;
            let s = t.size();
            let k = (256.0 / s.width().max(s.height())).min(4.0);
            let mut pm = Pixmap::new(
                (s.width() * k).ceil().max(1.0) as u32,
                (s.height() * k).ceil().max(1.0) as u32,
            )
            .ok_or_else(|| anyhow!(crate::i18n::tr("Empty SVG drawing")))?;
            resvg::render(&t, Transform::from_scale(k, k), &mut pm.as_mut());
            let f = crate::saliency::focus(&to_image(&pm));
            ("svg".to_string(), s.width(), s.height(), f, data)
        } else {
            let fmt = image::guess_format(&data).context(crate::i18n::tr(
                "Supported files: PNG, JPG, WEBP, GIF, BMP and SVG",
            ))?;
            let mut img = decode(&data)?;
            // A phone saves the photo lying on its side and notes how to turn it.
            let turn = image::ImageReader::new(std::io::Cursor::new(&data))
                .with_guessed_format()
                .ok()
                .and_then(|r| r.into_decoder().ok())
                .and_then(|mut d| image::ImageDecoder::orientation(&mut d).ok());
            // The renderer does not know the colours of print.
            let press = fmt == image::ImageFormat::Jpeg && four_inks(&data);
            let turn = turn.filter(|t| *t != image::metadata::Orientation::NoTransforms);
            if let Some(t) = turn {
                img.apply_orientation(t);
            }
            let f = crate::saliency::focus(&img);
            let (w, h) = (img.width() as f32, img.height() as f32);
            // resvg does not know BMP, so it is changed to PNG.
            let (ext, data) = match fmt {
                image::ImageFormat::Jpeg if turn.is_some() => {
                    let mut out = vec![];
                    img.to_rgb8().write_with_encoder(
                        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95),
                    )?;
                    ("jpg", out)
                }
                _ if turn.is_some() || press => ("png", encode_png(&img)?),
                image::ImageFormat::Jpeg if !press => ("jpg", data),
                image::ImageFormat::Png => ("png", data),
                image::ImageFormat::WebP => ("webp", data),
                image::ImageFormat::Gif => ("gif", data),
                _ => ("png", encode_png(&img)?),
            };
            (ext.to_string(), w, h, f, data)
        };
        let a = Asset {
            id,
            name: name.into(),
            ext,
            license: license.into(),
            source: source.into(),
            author: author.into(),
            w,
            h,
            focus,
            data: Arc::new(data),
        };
        self.put(a.clone());
        Ok(a)
    }

    /// A changed copy of a photo that keeps the information about its source.
    pub fn restyle(&self, id: &str, p: crate::model::Photo) -> Result<Asset> {
        let a = self
            .get(id)
            .context(crate::i18n::tr("The photo is missing from the project"))?;
        let img = crate::photo::apply(&decode(&a.data)?, p);
        let mut new = self.import(&a.name, encode_png(&img)?, &a.license, &a.source, &a.author)?;
        // The crop does not jump after a change of look.
        new.focus = a.focus;
        self.put(new.clone());
        Ok(new)
    }

    pub fn put(&self, asset: Asset) {
        let proxy = (asset.ext != "svg" && asset.w.max(asset.h) > PROXY_PX as f32)
            .then(|| make_proxy(&asset.data))
            .flatten();
        self.items
            .write()
            .unwrap()
            .insert(asset.id.clone(), Stored { asset, proxy });
    }

    pub fn get(&self, id: &str) -> Option<Asset> {
        self.items.read().unwrap().get(id).map(|s| s.asset.clone())
    }

    pub fn all(&self) -> Vec<Asset> {
        self.items
            .read()
            .unwrap()
            .values()
            .map(|s| s.asset.clone())
            .collect()
    }

    pub fn sizes(&self) -> HashMap<String, P> {
        self.items
            .read()
            .unwrap()
            .iter()
            .map(|(k, s)| (k.clone(), [s.asset.w, s.asset.h]))
            .collect()
    }

    fn resolve(&self, href: &str, full: bool) -> Option<ImageKind> {
        if let Some(name) = href.strip_prefix("part:") {
            return crate::parts::find(name).map(ImageKind::SVG);
        }
        let rest = href.strip_prefix("asset:")?;
        // "id?colours~hand-drawn look^look of a row", see `things::note_pictures`.
        if let Some((rest, note)) = rest.split_once('^') {
            return self.in_mood(rest, note, full);
        }
        // "id?colours~hand-drawn look", see `scene::Svg::href`.
        let (plain, hand) = rest.split_once('~').unwrap_or((rest, ""));
        let (id, recolor) = plain.split_once('?').unwrap_or((plain, ""));
        let items = self.items.read().unwrap();
        let s = items.get(id)?;
        let data = if full {
            s.asset.data.clone()
        } else {
            s.proxy.clone().unwrap_or_else(|| s.asset.data.clone())
        };
        Some(match s.asset.ext.as_str() {
            "svg" => {
                let mut cache = self.svg.lock().unwrap();
                if let Some(t) = cache.get(rest) {
                    return Some(ImageKind::SVG(t.clone()));
                }
                let t = if recolor.is_empty() {
                    parse_svg(&data).ok()?
                } else {
                    parse_svg(apply_recolor(&String::from_utf8_lossy(&data), recolor).as_bytes())
                        .ok()?
                };
                let t = if recolor.contains(LINES) {
                    redrawn(&t, crate::sketch::outlines(&t)).unwrap_or(t)
                } else {
                    t
                };
                let t = sketched(&t, hand).unwrap_or(t);
                if cache.len() > 200 {
                    cache.clear();
                }
                cache.insert(rest.into(), t.clone());
                ImageKind::SVG(t)
            }
            _ => match image::guess_format(&data).ok()? {
                image::ImageFormat::Jpeg => ImageKind::JPEG(data),
                image::ImageFormat::WebP => ImageKind::WEBP(data),
                image::ImageFormat::Gif => ImageKind::GIF(data),
                _ => ImageKind::PNG(data),
            },
        })
    }

    /// A picture in the look of the row of things in which it stands.
    fn in_mood(&self, rest: &str, note: &str, full: bool) -> Option<ImageKind> {
        use crate::things::{Look, mood};
        let plain = self.resolve(&format!("asset:{rest}"), full)?;
        let mut v = note.split('.');
        let look = Look::ALL.get(v.next()?.parse::<usize>().ok()?)?.0;
        let ink = u32::from_str_radix(v.next()?, 16).ok()?;
        let ink = [(ink >> 16) as u8, (ink >> 8) as u8, ink as u8];
        let pale = v.next()?.parse::<f32>().ok()? / 100.0;
        let pitch = v.next()?.parse::<f32>().ok()? / 1e5;
        let change = mood(look, ink, pale, false, false);
        let key = format!("{rest}^{note}{full}");
        let data = match plain {
            ImageKind::SVG(t) => {
                // Outlines are made already, by the recolouring.
                if look == Look::Ink {
                    return Some(ImageKind::SVG(t));
                }
                if let Some(t) = self.svg.lock().unwrap().get(&key) {
                    return Some(ImageKind::SVG(t.clone()));
                }
                let s = t.to_string(&usvg::WriteOptions::default());
                let new = parse_svg(crate::things::repaint(&s, change).as_bytes()).unwrap_or(t);
                let new = if look == Look::Dots {
                    let d = crate::raster::toned(&new, pitch * new.size().width(), ink, "d");
                    redrawn(&new, Some(d)).unwrap_or(new)
                } else {
                    new
                };
                self.svg.lock().unwrap().insert(key, new.clone());
                return Some(ImageKind::SVG(new));
            }
            ImageKind::JPEG(d) | ImageKind::PNG(d) | ImageKind::GIF(d) | ImageKind::WEBP(d) => d,
        };
        if let Some(d) = self.moods.lock().unwrap().get(&key) {
            return Some(ImageKind::PNG(d.clone()));
        }
        let img = decode(&data).ok()?;
        let new = if look == Look::Dots {
            crate::raster::toned_picture(&img, pitch * img.width() as f32)
        } else {
            let mut img = img.to_rgba8();
            for p in img.pixels_mut() {
                let c = [p[0], p[1], p[2]];
                let c = if look != Look::Ink {
                    change(c)
                } else if crate::raster::light(c) > 0.42 {
                    crate::model::WHITE
                } else {
                    ink
                };
                (p[0], p[1], p[2]) = (c[0], c[1], c[2]);
            }
            img
        };
        let d = Arc::new(encode_png(&image::DynamicImage::ImageRgba8(new)).ok()?);
        let mut all = self.moods.lock().unwrap();
        if all.len() > 60 {
            all.clear();
        }
        all.insert(key, d.clone());
        Some(ImageKind::PNG(d))
    }

    /// Whether the hand-drawn look can change this file: photos, masks and filters stay as they are.
    pub fn sketchable(&self, id: &str) -> bool {
        if let Some(v) = self.plain.lock().unwrap().get(id) {
            return *v;
        }
        let Some(a) = self.get(id) else { return false };
        let v =
            a.ext == "svg" && parse_svg(&a.data).is_ok_and(|t| !crate::sketch::foreign(t.root()));
        self.plain.lock().unwrap().insert(id.into(), v);
        v
    }

    pub fn tree(&self, svg: &str, full: bool) -> Result<Tree> {
        let opts = Options {
            image_href_resolver: ImageHrefResolver {
                resolve_data: ImageHrefResolver::default_data_resolver(),
                resolve_string: Box::new(move |h, _| self.resolve(h, full)),
            },
            ..Options::default()
        };
        Ok(Tree::from_str(svg, &opts)?)
    }

    /// Whether anything of the object shows at point `p` of the page. Empty corners of an image do not count.
    pub fn solid(&self, o: &crate::model::Object, p: crate::model::P) -> bool {
        use crate::model::Kind;
        // Pictures along a line reach beyond the size of the object, and `hit` follows the line already.
        if o.fills_panel()
            || o.track.is_some()
            || !matches!(o.kind, Kind::Image(_) | Kind::Character(_)) && o.row().is_none()
        {
            return true;
        }
        let key = format!(
            "{}|{:.3}",
            serde_json::to_string(&o.kind).unwrap_or_default(),
            o.size[0] / o.size[1].max(0.01)
        );
        let known = self.masks.lock().unwrap().get(&key).cloned();
        let mask = known.unwrap_or_else(|| {
            let m = Arc::new(
                self.mask(o)
                    .unwrap_or_else(|| vec![true; (GRID * GRID) as usize]),
            );
            let mut all = self.masks.lock().unwrap();
            if all.len() > 400 {
                all.clear();
            }
            all.insert(key, m.clone());
            m
        });
        let l = o.to_local(p);
        let at = |i: usize| {
            ((if i == 0 && o.flip { -l[0] } else { l[i] } / o.size[i] + 0.5) * GRID as f32) as i32
        };
        let (x, y) = (at(0), at(1));
        // Neighbouring cells catch thin strokes.
        (-1..=1).any(|i| {
            (-1..=1).any(|j| {
                (0..GRID as i32).contains(&(x + i))
                    && (0..GRID as i32).contains(&(y + j))
                    && mask[((y + j) * GRID as i32 + x + i) as usize]
            })
        })
    }

    fn mask(&self, o: &crate::model::Object) -> Option<Vec<bool>> {
        let sizes = self.sizes();
        let [w, h] = o.size;
        let v = View {
            rect: Rect::new(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0),
            scale: 1.0,
            export: false,
            sizes: &sizes,
        };
        let tree = self.tree(&crate::scene::object_svg(o, &v), false).ok()?;
        let s = tree.size();
        let mut pm = Pixmap::new(GRID, GRID)?;
        resvg::render(
            &tree,
            Transform::from_scale(GRID as f32 / s.width(), GRID as f32 / s.height()),
            &mut pm.as_mut(),
        );
        Some(pm.pixels().iter().map(|p| p.alpha() > 25).collect())
    }

    pub fn render(&self, page: &Page, rect: Rect, scale: f32, export: bool) -> Result<Pixmap> {
        let (w, h) = (
            (rect.w() * scale).round().max(1.0) as u32,
            (rect.h() * scale).round().max(1.0) as u32,
        );
        if w as u64 * h as u64 > 400_000_000 {
            bail!(crate::i18n::tf(
                "An image of {w}×{h} px is too big",
                &[&w, &h]
            ));
        }
        // The whole last pixel, so that the edge of the file is not half transparent.
        let rect = Rect::new(
            rect.x0,
            rect.y0,
            rect.x0 + w as f32 / scale,
            rect.y0 + h as f32 / scale,
        );
        let mut pm = Pixmap::new(w, h)
            .ok_or_else(|| anyhow!(crate::i18n::tf("Bad image size {w}×{h}", &[&w, &h])))?;
        let all = [0, 0, w, h];
        let parts = if !export {
            cut(page, all)
        } else if crate::scene::never_in_parts(page) || self.many_photos(page) {
            vec![all]
        } else {
            tiles(all, w.div_ceil(400), h.div_ceil(300))
        };
        let done = self.draw_parts(page, rect, scale, export, parts, &mut pm);
        if export {
            resvg::forget_big_pictures();
        }
        done.map(|_| pm)
    }

    /// Whether the photos are too big to be kept unpacked, all at a time. Every part of the page
    /// would unpack them again then.
    fn many_photos(&self, page: &Page) -> bool {
        let used: std::collections::HashSet<&str> = (page.all_objects())
            .filter_map(|o| match &o.kind {
                crate::model::Kind::Image(i) => Some(i.asset.as_str()),
                _ => None,
            })
            .collect();
        let items = self.items.read().unwrap();
        let big: Vec<f32> = (used.iter())
            .filter_map(|id| items.get(*id))
            .filter(|s| s.asset.ext != "svg")
            .map(|s| s.asset.w * s.asset.h)
            .collect();
        big.iter().any(|p| *p > 30e6) || big.iter().sum::<f32>() > 50e6
    }

    /// Draws the changed `places` of a page again on its last picture. Returns `false`, and does
    /// nothing, when that would not be faster than drawing the whole.
    fn patch(
        &self,
        page: &Page,
        rect: Rect,
        scale: f32,
        places: &[Rect],
        pm: &mut Pixmap,
    ) -> Result<bool> {
        let (w, h) = (pm.width(), pm.height());
        let pixel = |v: f32, most: u32| v.clamp(0.0, most as f32) as u32;
        let spots: Vec<[u32; 4]> = places
            .iter()
            .map(|r| {
                let (x0, y0) = (
                    pixel(((r.x0 - rect.x0) * scale).floor(), w),
                    pixel(((r.y0 - rect.y0) * scale).floor(), h),
                );
                let (x1, y1) = (
                    pixel(((r.x1 - rect.x0) * scale).ceil(), w),
                    pixel(((r.y1 - rect.y0) * scale).ceil(), h),
                );
                [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
            })
            .filter(|s| s[2] > 0 && s[3] > 0)
            .collect();
        let size: u64 = spots.iter().map(|s| s[2] as u64 * s[3] as u64).sum();
        if size * 10 > w as u64 * h as u64 * 8 {
            return Ok(false);
        }
        let parts = spots.into_iter().flat_map(|s| cut(page, s)).collect();
        self.draw_parts(page, rect, scale, false, parts, pm)?;
        Ok(true)
    }

    /// Draws parts of the picture (x, y, width, height in pixels), several at a time. Every one
    /// describes only what shows in it.
    fn draw_parts(
        &self,
        page: &Page,
        rect: Rect,
        scale: f32,
        export: bool,
        parts: Vec<[u32; 4]>,
        pm: &mut Pixmap,
    ) -> Result<()> {
        let sizes = self.sizes();
        let (w, h) = (pm.width(), pm.height());
        let one = |[x, y, pw, ph]: [u32; 4]| -> Result<Pixmap> {
            // With one part the exact rectangle stays, without rounding.
            let part = if [x, y, pw, ph] == [0, 0, w, h] {
                rect
            } else {
                let (x0, y0) = (rect.x0 + x as f32 / scale, rect.y0 + y as f32 / scale);
                Rect::new(x0, y0, x0 + pw as f32 / scale, y0 + ph as f32 / scale)
            };
            let svg = page_svg(
                page,
                &View {
                    rect: part,
                    scale,
                    export,
                    sizes: &sizes,
                },
            );
            let mut out =
                Pixmap::new(pw, ph).ok_or_else(|| anyhow!(crate::i18n::tr("Bad image band")))?;
            let tree = self.tree(&svg, export)?;
            resvg::render(&tree, Transform::identity(), &mut out.as_mut());
            Ok(out)
        };
        if let [all] = parts[..]
            && all == [0, 0, w, h]
        {
            *pm = one(all)?;
            return Ok(());
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let target = Mutex::new(pm);
        std::thread::scope(|s| {
            let jobs: Vec<_> = (0..cores().min(parts.len()))
                .map(|_| {
                    s.spawn(|| -> Result<()> {
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(&p) = parts.get(i) else {
                                return Ok(());
                            };
                            let done = one(p)?;
                            let (long, wide) = (w as usize * 4, p[2] as usize * 4);
                            let mut to = target.lock().unwrap();
                            let rows = to.data_mut().chunks_mut(long).skip(p[1] as usize);
                            for (to, from) in rows.zip(done.data().chunks(wide)) {
                                let x = p[0] as usize * 4;
                                to[x..x + wide].copy_from_slice(from);
                            }
                        }
                    })
                })
                .collect();
            jobs.into_iter().try_for_each(|j| {
                j.join()
                    .unwrap_or_else(|_| Err(anyhow!(crate::i18n::tr("Drawing interrupted"))))
            })
        })
    }
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// A part of the picture cut for several cores. Small tiles, because what takes long, such as
/// a crowd, often lies in one corner of the page. What has to be described as a whole in every
/// tile goes in a few bands.
fn cut(page: &Page, part: [u32; 4]) -> Vec<[u32; 4]> {
    let [_, _, w, h] = part;
    if crate::scene::never_in_parts(page) {
        tiles(part, 1, h.div_ceil(64).min(8))
    } else {
        tiles(part, w.div_ceil(96), h.div_ceil(64))
    }
}

fn tiles([x, y, w, h]: [u32; 4], wide: u32, high: u32) -> Vec<[u32; 4]> {
    // Even pieces, without thin strips at the end.
    let even = |long: u32, n: u32| -> Vec<(u32, u32)> {
        let n = n.max(1) as u64;
        let at = |i: u64| (long as u64 * i / n) as u32;
        (0..n).map(|i| (at(i), at(i + 1) - at(i))).collect()
    };
    let wide = even(w, wide);
    even(h, high)
        .into_iter()
        .flat_map(|(b, h)| wide.iter().map(move |(a, w)| [x + a, y + b, *w, h]))
        .collect()
}

/// Hex colours found in an SVG file, the most frequent first.
pub fn svg_colors(data: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(data);
    let b = s.as_bytes();
    let mut n: Vec<(String, usize)> = vec![];
    for (i, _) in s.match_indices('#') {
        let l = b[i + 1..]
            .iter()
            .take(7)
            .take_while(|c| c.is_ascii_hexdigit())
            .count();
        if l != 6 {
            continue;
        }
        let c = s[i..i + 7].to_lowercase();
        match n.iter_mut().find(|x| x.0 == c) {
            Some(x) => x.1 += 1,
            None => n.push((c, 1)),
        }
    }
    n.sort_by_key(|x| std::cmp::Reverse(x.1));
    n.into_iter().map(|x| x.0).collect()
}

/// The picture drawn by hand, from the numbers in its address.
fn sketched(t: &Tree, hand: &str) -> Option<Tree> {
    let mut v = hand.split(',').map(|x| x.parse::<f32>().ok());
    let mut next = || v.next().flatten();
    let how = crate::model::Sketch {
        rough: next()?,
        fill: crate::model::Hatch::ALL.get(next()? as usize)?.0,
        gap: next()?,
        seed: next()? as u32,
        inside: true,
    };
    redrawn(t, crate::sketch::redraw(t, &how, "h"))
}

/// A drawing `d` made from the tree, cut to the same area.
fn redrawn(t: &Tree, d: Option<String>) -> Option<Tree> {
    let d = d?;
    let (w, h) = (t.size().width(), t.size().height());
    Tree::from_str(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><clipPath id="all"><path d="M0 0H{w}V{h}H0Z"/></clipPath><g clip-path="url(#all)">{d}</g></svg>"##), &Options::default()).ok()
}

fn apply_recolor(svg: &str, spec: &str) -> String {
    let map: HashMap<&str, &str> = spec.split(',').filter_map(|p| p.split_once('-')).collect();
    let mut out = String::with_capacity(svg.len());
    let mut last = 0;
    for (i, _) in svg.match_indices('#') {
        let Some(c) = svg.get(i + 1..i + 7) else {
            continue;
        };
        if let Some(n) = map.get(c.to_lowercase().as_str()) {
            out.push_str(&svg[last..=i]);
            out.push_str(n);
            last = i + 7;
        }
    }
    out.push_str(&svg[last..]);
    out
}

fn make_proxy(data: &[u8]) -> Option<Arc<Vec<u8>>> {
    let img = decode(data)
        .ok()?
        .resize(PROXY_PX, PROXY_PX, image::imageops::FilterType::Triangle);
    if img.color().has_alpha() {
        return encode_png(&img).ok().map(Arc::new);
    }
    let mut v = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 88)
        .encode_image(&img.to_rgb8())
        .ok()?;
    Some(Arc::new(v))
}

fn encode_png(img: &image::DynamicImage) -> Result<Vec<u8>> {
    let mut v = std::io::Cursor::new(vec![]);
    img.write_to(&mut v, image::ImageFormat::Png)?;
    Ok(v.into_inner())
}

pub fn to_image(pm: &Pixmap) -> image::DynamicImage {
    let v = pm.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    image::DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(pm.width(), pm.height(), v.collect()).expect("size"),
    )
}

pub fn hash(d: &[u8]) -> u64 {
    // FNV-1a on blocks: stable between versions, unlike DefaultHasher.
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ d.len() as u64;
    for c in d.chunks(8) {
        let mut b = [0; 8];
        b[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(b)).wrapping_mul(0x0000_0100_0000_01b3);
        h ^= h >> 29;
    }
    h
}

/// Draws a standalone SVG (thumbnails of elements).
pub fn thumb(svg: &str, max_px: f32) -> Option<Pixmap> {
    let t = parse_svg(svg.as_bytes()).ok()?;
    let s = t.size();
    let k = max_px / s.width().max(s.height());
    let mut pm = Pixmap::new(
        (s.width() * k).ceil() as u32,
        (s.height() * k).ceil() as u32,
    )?;
    resvg::render(&t, Transform::from_scale(k, k), &mut pm.as_mut());
    Some(pm)
}

/// A small picture of a file from the network, vector or bitmap.
pub fn preview(data: &[u8], max_px: f32) -> Option<image::DynamicImage> {
    let head = &data[..data.len().min(1024)];
    if head.windows(4).any(|w| w == b"<svg") || head.starts_with(b"<?xml") {
        return thumb(std::str::from_utf8(data).ok()?, max_px).map(|p| to_image(&p));
    }
    decode(data).ok()
}

// ------------------------------------------------------ preview thread

#[derive(Clone)]
pub struct Request {
    pub page: Page,
    pub rect: Rect,
    pub scale: f32,
    pub serial: u64,
}

pub struct Frame {
    pub page: u64,
    pub rect: Rect,
    pub serial: u64,
    pub pixmap: Pixmap,
    pub millis: f32,
}

/// How long the page rests before the whole of it is drawn again.
const REST: std::time::Duration = std::time::Duration::from_millis(250);

/// The last picture of the preview and what is on it.
pub(crate) struct Last {
    req: Request,
    pixmap: Pixmap,
    /// Only parts of it were drawn since the whole.
    patched: bool,
}

impl Store {
    /// The picture of a new order, made from the last one when only a part changed.
    pub(crate) fn follow(&self, r: &Request, last: &mut Option<Last>) -> Result<Option<Pixmap>> {
        if let Some(l) = last
            && l.req.rect == r.rect
            && l.req.scale == r.scale
            && let Some(places) = crate::patch::changed(&l.req.page, &r.page)
            // The same page asked for again: a picture or a font came in the meantime.
            && !places.is_empty()
            && self.patch(&r.page, r.rect, r.scale, &places, &mut l.pixmap)?
        {
            (l.req, l.patched) = (r.clone(), true);
            return Ok(Some(l.pixmap.clone()));
        }
        let pixmap = self.render(&r.page, r.rect, r.scale, false)?;
        *last = Some(Last {
            req: r.clone(),
            pixmap: pixmap.clone(),
            patched: false,
        });
        Ok(Some(pixmap))
    }

    fn settle(&self, last: &mut Option<Last>) -> Result<Option<Pixmap>> {
        let Some(l) = last else { return Ok(None) };
        l.patched = false;
        let r = &l.req;
        let whole = self.render(&r.page, r.rect, r.scale, false)?;
        if whole.data() == l.pixmap.data() {
            return Ok(None);
        }
        l.pixmap = whole.clone();
        Ok(Some(whole))
    }
}

type Slot = Arc<(Mutex<Option<Request>>, Condvar)>;

/// Always draws only the newest order, so the interface never waits.
pub struct Worker {
    slot: Slot,
    done: Arc<Mutex<Option<Frame>>>,
}

impl Worker {
    pub fn new(store: Arc<Store>, wake: impl Fn() + Send + 'static) -> Self {
        let slot: Slot = Default::default();
        let done: Arc<Mutex<Option<Frame>>> = Default::default();
        let (s, d) = (slot.clone(), done.clone());
        std::thread::Builder::new()
            .name("preview".into())
            .spawn(move || {
                let mut last: Option<Last> = None;
                loop {
                    let req = {
                        let mut g = s.0.lock().unwrap();
                        loop {
                            if let Some(r) = g.take() {
                                break Some(r);
                            }
                            if last.as_ref().is_some_and(|l| l.patched) {
                                let (next, t) = s.1.wait_timeout(g, REST).unwrap();
                                g = next;
                                if t.timed_out() && g.is_none() {
                                    break None;
                                }
                            } else {
                                g = s.1.wait(g).unwrap();
                            }
                        }
                    };
                    let t = std::time::Instant::now();
                    let pixmap = match &req {
                        Some(r) => store.follow(r, &mut last),
                        // After the last move the whole page is drawn once, so nothing is left behind.
                        None => store.settle(&mut last),
                    };
                    match pixmap {
                        Ok(Some(pixmap)) => {
                            let Some(l) = &last else { continue };
                            let millis = t.elapsed().as_secs_f32() * 1000.0;
                            *d.lock().unwrap() = Some(Frame {
                                page: l.req.page.id,
                                rect: l.req.rect,
                                serial: l.req.serial,
                                pixmap,
                                millis,
                            });
                            wake();
                        }
                        Ok(None) => {}
                        Err(e) => {
                            last = None;
                            eprintln!("Preview: {e:#}");
                        }
                    }
                }
            })
            .expect("preview thread");
        Worker { slot, done }
    }

    pub fn request(&self, r: Request) {
        *self.slot.0.lock().unwrap() = Some(r);
        self.slot.1.notify_one();
    }

    pub fn take(&self) -> Option<Frame> {
        self.done.lock().unwrap().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_without_end_and_colours_of_print() {
        let deep = |n: usize| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><!-- <g> -->{}<rect id="a>b" width="9" height="9"/>{}</svg>"#,
                "<g>".repeat(n),
                "</g>".repeat(n)
            )
        };
        let store = Store::default();
        let add = |s: String| store.import("x", s.into_bytes(), "", "", "");
        assert!(add(deep(100)).is_ok());
        assert!(add(deep(900)).is_err());
        assert!(add(deep(200_000)).is_err());
        let flat = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">{}</svg>"#,
            "<g><rect width='9' height='9'/></g>".repeat(400)
        );
        assert!(add(flat).is_ok());
        let a = store
            .import(
                "x",
                include_bytes!("../tests/files/cmyk.jpg").to_vec(),
                "",
                "",
                "",
            )
            .unwrap();
        assert_eq!((a.ext.as_str(), a.w, a.h), ("png", 24.0, 16.0));
        let c = decode(&a.data).unwrap().to_rgb8().get_pixel(20, 8).0;
        assert!(c[0] > 180 && c[1] < 90 && c[2] < 90, "{c:?}");
    }

    #[test]
    fn recolor_swaps_without_chaining() {
        assert_eq!(
            apply_recolor("#ff0000 #00FF00 #123", "ff0000-00ff00,00ff00-0000ff"),
            "#00ff00 #0000ff #123"
        );
        assert_eq!(
            svg_colors(b"#AABBCC #aabbcc #112233 #fff"),
            ["#aabbcc", "#112233"]
        );
    }

    /// A background with opacity below 100% used to vanish in low preview bands and at high zoom.
    #[test]
    fn faded_backgrounds_reach_every_corner() {
        let store = Store::default();
        let e = crate::assets::catalogue()
            .iter()
            .find(|e| e.id == "bg-sea")
            .unwrap();
        let a = store
            .import(e.name, e.svg.clone().into_bytes(), "", "", "")
            .unwrap();
        for (zoom, turn, band) in [
            (1.0, 0.0, false),
            (1.0, 55.0, false),
            (6.3, 0.0, true),
            (5.0, -50.0, true),
        ] {
            let mut p = Page::print("", 120.0, 160.0);
            let mut k = crate::model::Panel::new(Rect::new(10.0, 10.0, 110.0, 150.0).poly());
            k.border = crate::model::Border::None;
            k.fill = Some([255, 0, 255]);
            let i = crate::model::ImageObj {
                asset: a.id.clone(),
                fill: true,
                focus: [0.5; 2],
                zoom,
                tile: None,
                recolor: Default::default(),
                photo: Default::default(),
                origin: None,
                turn,
                shift: [0.0; 2],
            };
            let mut o = crate::model::Object::new(
                "",
                [60.0, 80.0],
                [50.0, 50.0],
                crate::model::Kind::Image(i),
            );
            o.opacity = 0.83;
            k.layers[0].objects.push(o);
            p.panels = vec![k];
            let pm = store.render(&p, p.trim(), 5.0, band).unwrap();
            let bare = pm
                .pixels()
                .iter()
                .filter(|c| c.red() > 250 && c.green() < 5 && c.blue() > 250)
                .count();
            assert_eq!(bare, 0, "zoom {zoom}, turn {turn}");
        }
    }

    /// A trembling background used to leave white gaps at the border and at the edge of the paper.
    #[test]
    fn hand_drawn_backgrounds_reach_the_border() {
        let store = Store::default();
        let e = crate::assets::catalogue()
            .iter()
            .find(|e| e.id == "bg-city-night")
            .or(crate::assets::catalogue().iter().find(|e| e.id == "bg-sea"))
            .unwrap();
        let a = store
            .import(e.name, e.svg.clone().into_bytes(), "", "", "")
            .unwrap();
        for seed in 1..5 {
            for panels in [true, false] {
                let look = Some(crate::model::Sketch {
                    rough: 2.0,
                    fill: crate::model::Hatch::Solid,
                    seed,
                    ..Default::default()
                });
                let mut p = Page::print("", 120.0, 160.0);
                // Pink is what must not be seen: the panel's own colour, or the paper of a page without panels.
                p.bg = if panels { [0, 90, 0] } else { [255, 0, 255] };
                let i = crate::model::ImageObj {
                    asset: a.id.clone(),
                    fill: panels,
                    focus: [0.5; 2],
                    zoom: 1.0,
                    tile: None,
                    recolor: Default::default(),
                    photo: Default::default(),
                    origin: None,
                    turn: 0.0,
                    shift: [0.0; 2],
                };
                let r = p.bleed_rect();
                let k = (r.w() / a.w).max(r.h() / a.h);
                let mut o = crate::model::Object::new(
                    "",
                    r.center(),
                    [a.w * k, a.h * k],
                    crate::model::Kind::Image(i),
                );
                if panels {
                    let mut k =
                        crate::model::Panel::new(Rect::new(10.0, 10.0, 110.0, 150.0).poly());
                    (k.fill, k.border_w, k.sketch) = (Some([255, 0, 255]), 0.1, look);
                    k.layers[0].objects.push(o);
                    p.panels = vec![k];
                } else {
                    p.panels.clear();
                    o.sketch = look;
                    o.loose = crate::model::L_BG.into();
                    p.objects = vec![o];
                }
                let area = if panels {
                    Rect::new(5.0, 5.0, 115.0, 155.0)
                } else {
                    r
                };
                let pm = store.render(&p, area, 5.0, true).unwrap();
                let holes = pm
                    .pixels()
                    .iter()
                    .filter(|c| c.red() > 250 && c.green() < 5 && c.blue() > 250)
                    .count();
                assert_eq!(holes, 0, "seed {seed}, panels {panels}");
            }
        }
    }

    /// Paper used to show through as thin lines between tiles.
    #[test]
    fn tiles_leave_no_lines_between_them() {
        let store = Store::default();
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            40,
            40,
            image::Rgb([200, 160, 90]),
        ));
        let a = store
            .import("", encode_png(&img).unwrap(), "", "", "")
            .unwrap();
        for (turn, scale, flip) in [
            (0.0, 11.811, false),
            (0.0, 5.3, true),
            (33.0, 11.811, false),
        ] {
            let mut p = Page::print("", 120.0, 160.0);
            let mut k = crate::model::Panel::new(Rect::new(10.0, 10.0, 110.0, 150.0).poly());
            k.border = crate::model::Border::None;
            k.fill = Some([0, 0, 0]);
            let i = crate::model::ImageObj {
                asset: a.id.clone(),
                fill: false,
                focus: [0.5; 2],
                zoom: 1.0,
                tile: Some(17.3),
                recolor: Default::default(),
                photo: Default::default(),
                origin: None,
                turn,
                shift: [3.1, -4.7],
            };
            let mut o = crate::model::Object::new(
                "",
                [60.0, 80.0],
                [50.0, 50.0],
                crate::model::Kind::Image(i),
            );
            o.flip = flip;
            k.layers[0].objects.push(o);
            p.panels = vec![k];
            let pm = store
                .render(&p, Rect::new(12.0, 12.0, 108.0, 148.0), scale, true)
                .unwrap();
            let bad = pm.pixels().iter().filter(|c| c.red() < 190).count();
            assert_eq!(bad, 0, "turn {turn}, scale {scale}");
        }
    }

    #[test]
    fn empty_corners_of_a_picture_do_not_catch_clicks() {
        let store = Store::default();
        let c = crate::model::Kind::Character(crate::assets::cast()[0].1.clone());
        let o = crate::model::Object::new("", [50.0, 50.0], [40.0, 80.0], c);
        assert!(store.solid(&o, [50.0, 50.0]) && !store.solid(&o, [31.5, 11.5]));
    }

    #[test]
    fn bands_match_a_single_pass() {
        let store = Store::default();
        let pr = crate::demo::project(&store);
        let p = &pr.pages[0];
        let (a, b) = (
            store.render(p, p.trim(), 2.0, false).unwrap(),
            store.render(p, p.trim(), 2.0, true).unwrap(),
        );
        let off = a
            .data()
            .iter()
            .zip(b.data())
            .filter(|(x, y)| x.abs_diff(**y) > 24)
            .count();
        assert!(
            off * 1000 < a.data().len(),
            "different bytes: {off} of {}",
            a.data().len()
        );
    }

    #[test]
    fn linked_bubbles_have_no_line_between_them() {
        use crate::model::{BubbleObj, BubbleShape, Kind, L_TEXT, Object, Page, Panel, Pop};
        let ink_between = |link: u64| {
            let mut p = Page::print("", 100.0, 60.0);
            let mut k = Panel::new(p.trim().poly());
            for x in [32.0, 64.0] {
                let mut b = BubbleObj::new(BubbleShape::Oval, "");
                b.link = link;
                let mut o = Object::new("", [x, 30.0], [30.0, 24.0], Kind::Bubble(b));
                o.pop = Pop::Full;
                k.layer_mut(L_TEXT).objects.push(o);
            }
            p.panels = vec![k];
            let pm = Store::default().render(&p, p.trim(), 4.0, false).unwrap();
            // The middle of the connector must be white over the whole width of both balloons.
            (30 * 4 * pm.width() + 80..30 * 4 * pm.width() + 300)
                .filter(|&i| pm.pixels()[i as usize].red() < 128)
                .count()
        };
        assert!(ink_between(0) > 0);
        assert_eq!(ink_between(5), 0);
    }

    #[test]
    fn only_the_chosen_part_leaves_the_frame() {
        use crate::model::{Kind, L_COLOR, Object, Page, Panel, Pop, Rect};
        let c = crate::assets::cast()[8].1.clone();
        let fist = crate::assets::parts(&c)[2].1;
        let outside = |pop, flip| {
            let mut p = Page::print("", 100.0, 100.0);
            let mut k = Panel::new(Rect::new(30.0, 10.0, 70.0, 90.0).poly());
            let mut o = Object::new("", [50.0, 50.0], [80.0, 160.0], Kind::Character(c.clone()));
            (o.pop, o.spots, o.flip) = (pop, vec![fist], flip);
            // Under the cursor the figure is found only where it can be seen.
            assert_eq!(o.sticks_out(o.spot(&fist).0), pop != Pop::None);
            k.layer_mut(L_COLOR).objects.push(o);
            p.panels = vec![k];
            let pm = Store::default().render(&p, p.trim(), 2.0, false).unwrap();
            let ink = |from: u32, to: u32| {
                (0..pm.height())
                    .flat_map(|y| (from..to).map(move |x| (x, y)))
                    .filter(|&(x, y)| pm.pixel(x, y).is_some_and(|p| p.red() < 128))
                    .count()
            };
            (ink(0, 56), ink(144, 200))
        };
        assert_eq!(outside(Pop::None, false), (0, 0));
        let (l, r) = outside(Pop::Part, false);
        assert!(l == 0 && r > 50, "{l} {r}");
        let (l, r) = outside(Pop::Part, true);
        assert!(r == 0 && l > 50, "{l} {r}");
        assert!(outside(Pop::Full, false).1 > r);
    }

    #[test]
    fn every_builtin_element_parses() {
        for e in crate::assets::catalogue() {
            let p = thumb(&e.svg, 64.0).unwrap_or_else(|| panic!("{}", e.id));
            assert!(p.pixels().iter().any(|p| p.alpha() > 0), "{}", e.id);
        }
    }
}
