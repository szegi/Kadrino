//! Turns a finished RGB PDF into CMYK through the printer's ICC profile.
//! Vectors stay vectors, and greys and outlines use black ink only, which keeps
//! letters sharp even when the colours are not aligned perfectly.
use anyhow::{Context, Result, anyhow, bail};
use lopdf::{
    Dictionary, Document, Object, ObjectId, Stream, content::Content, content::Operation,
    dictionary,
};
use moxcms::{
    ColorProfile, DataColorSpace, Layout, RenderingIntent, Transform8BitExecutor, TransformOptions,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Press {
    icc: Vec<u8>,
    name: String,
    to: Arc<Transform8BitExecutor>,
    /// Amount of black ink for every grey.
    black: [u8; 256],
}

/// Whether the file is a CMYK print profile. Reads only the header.
fn is_cmyk(path: &Path) -> bool {
    use std::io::Read;
    let mut h = [0u8; 40];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut h))
        .is_ok()
        && &h[12..20] == b"prtrCMYK"
        && &h[36..40] == b"acsp"
}

fn label(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// CMYK profiles installed in the system: name and file.
pub fn installed() -> Vec<(String, PathBuf)> {
    let mut dirs: Vec<PathBuf> = [
        "/Library/ColorSync/Profiles",
        "/System/Library/ColorSync/Profiles",
        "/usr/share/color/icc",
        "/usr/local/share/color/icc",
    ]
    .map(PathBuf::from)
    .to_vec();
    if let Some(w) = std::env::var_os("SystemRoot") {
        dirs.push(PathBuf::from(w).join("System32/spool/drivers/color"));
    }
    if let Some(b) = directories::BaseDirs::new() {
        dirs.push(b.home_dir().join("Library/ColorSync/Profiles"));
        dirs.push(b.data_dir().join("icc"));
    }
    let mut out = vec![];
    // Two levels of subfolders are enough for the known systems.
    for depth in 0..3 {
        for d in std::mem::take(&mut dirs) {
            for p in std::fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
            {
                if p.is_dir() {
                    if depth < 2 {
                        dirs.push(p);
                    }
                } else if is_cmyk(&p) {
                    out.push((label(&p), p));
                }
            }
        }
    }
    out.sort();
    out
}

impl Press {
    pub fn open(path: &Path) -> Result<Press> {
        let icc = std::fs::read(path)
            .with_context(|| crate::i18n::tf("Could not open {}", &[&path.display()]))?;
        let bad = |e| {
            anyhow!(crate::i18n::tf(
                "Profile {} is unreadable: {e:?}",
                &[&label(path), &format!("{:?}", e)]
            ))
        };
        let cmyk = ColorProfile::new_from_slice(&icc).map_err(bad)?;
        if cmyk.color_space != DataColorSpace::Cmyk {
            bail!(crate::i18n::tf("{} is not a CMYK profile", &[&label(path)]));
        }
        let srgb = ColorProfile::new_srgb();
        let opt = TransformOptions {
            rendering_intent: RenderingIntent::Perceptual,
            ..Default::default()
        };
        let to = srgb
            .create_transform_8bit(Layout::Rgb, &cmyk, Layout::Rgba, opt)
            .map_err(bad)?;
        let back = TransformOptions {
            rendering_intent: RenderingIntent::RelativeColorimetric,
            ..Default::default()
        };
        let from = cmyk
            .create_transform_8bit(Layout::Rgba, &srgb, Layout::Rgb, back)
            .map_err(bad)?;
        let ramp: Vec<u8> = (0..=255u8).flat_map(|k| [0, 0, 0, k]).collect();
        let mut seen = vec![0u8; 256 * 3];
        from.transform(&ramp, &mut seen).map_err(bad)?;
        let black = std::array::from_fn(|v| {
            if v == 255 {
                0
            } else {
                (0..256)
                    .find(|k| seen[k * 3 + 1] as usize <= v)
                    .unwrap_or(255) as u8
            }
        });
        Ok(Press {
            icc,
            name: label(path),
            to,
            black,
        })
    }

    /// A flat colour: greys and dark outlines get black ink only.
    pub fn flat(&self, c: [u8; 3]) -> [u8; 4] {
        let (lo, hi) = (*c.iter().min().unwrap(), *c.iter().max().unwrap());
        if hi - lo <= 4 || (hi <= 24 && hi - lo <= 10) {
            return [0, 0, 0, self.black[c[1] as usize]];
        }
        let mut o = [0; 4];
        // Buffer sizes are fixed, so the transform cannot fail.
        let _ = self.to.transform(&c, &mut o);
        o
    }

    fn flat_f(&self, c: [f32; 3]) -> [f32; 4] {
        self.flat(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
            .map(|v| v as f32 / 255.0)
    }

    pub fn convert(&self, pdf: &[u8]) -> Result<Vec<u8>> {
        let mut doc = Document::load_mem(pdf)?;
        // Masks are computed from RGB brightness, so their contents are left alone.
        let keep = mask_objects(&doc);
        let ids: Vec<ObjectId> = doc
            .objects
            .keys()
            .copied()
            .filter(|id| !keep.contains(id))
            .collect();
        let contents: HashSet<ObjectId> = doc
            .get_pages()
            .values()
            .flat_map(|p| doc.get_page_contents(*p))
            .collect();
        let rgb: HashSet<ObjectId> = doc
            .objects
            .iter()
            .filter(|(_, o)| {
                o.as_stream().is_ok_and(|s| {
                    s.dict
                        .get(b"N")
                        .and_then(Object::as_i64)
                        .is_ok_and(|n| n == 3)
                        && !s.dict.has(b"Type")
                })
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            let Some(o) = doc.objects.get_mut(&id) else {
                continue;
            };
            match o {
                Object::Stream(s) => {
                    let sub = s
                        .dict
                        .get(b"Subtype")
                        .and_then(Object::as_name)
                        .unwrap_or(b"")
                        .to_vec();
                    if sub == b"Image" {
                        self.image(s)?;
                    } else if sub == b"Form" || s.dict.has(b"PatternType") || contents.contains(&id)
                    {
                        self.operators(s)?;
                    }
                    self.dict(&mut s.dict, &rgb);
                }
                Object::Dictionary(d) => self.dict(d, &rgb),
                _ => {}
            }
        }
        for p in doc.get_pages().into_values().collect::<Vec<_>>() {
            // Transparency should blend in the same space as the inks.
            doc.get_dictionary_mut(p)?.set(
                "Group",
                dictionary! { "Type" => "Group", "S" => "Transparency", "CS" => "DeviceCMYK" },
            );
        }
        let mut icc = Stream::new(
            dictionary! { "N" => 4, "Alternate" => "DeviceCMYK" },
            self.icc.clone(),
        );
        icc.compress()?;
        let icc = doc.add_object(icc);
        let intent = dictionary! {
            "Type" => "OutputIntent", "S" => "GTS_PDFX", "OutputConditionIdentifier" => Object::string_literal("Custom"),
            "Info" => Object::string_literal(self.name.chars().filter(char::is_ascii).collect::<String>()), "DestOutputProfile" => icc
        };
        doc.catalog_mut()?
            .set("OutputIntents", vec![Object::Dictionary(intent)]);
        doc.prune_objects();
        let mut out = vec![];
        doc.save_to(&mut out)?;
        Ok(out)
    }

    /// Colours of transparency groups, gradients and functions.
    fn dict(&self, d: &mut Dictionary, rgb: &HashSet<ObjectId>) {
        let is_rgb = |o: &Object| match o {
            Object::Name(n) => n == b"DeviceRGB",
            Object::Array(a) => a.len() == 2 && a[1].as_reference().is_ok_and(|r| rgb.contains(&r)),
            _ => false,
        };
        if let Ok(Object::Dictionary(g)) = d.get_mut(b"Group")
            && g.get(b"CS").is_ok_and(is_rgb)
        {
            g.set("CS", "DeviceCMYK");
        }
        if d.has(b"ShadingType") && d.get(b"ColorSpace").is_ok_and(is_rgb) {
            d.set("ColorSpace", "DeviceCMYK");
        }
        if let Ok(Object::Dictionary(r)) = d.get_mut(b"Resources") {
            r.remove(b"ColorSpace");
        }
        if d.has(b"FunctionType") {
            for k in [&b"C0"[..], b"C1"] {
                if let Some(c) = d
                    .get(k)
                    .ok()
                    .and_then(|a| a.as_array().ok())
                    .and_then(|a| triple(a))
                {
                    d.set(k, reals(self.flat_f(c)));
                }
            }
            if d.get(b"Range")
                .and_then(Object::as_array)
                .is_ok_and(|r| r.len() == 6)
            {
                d.set(
                    "Range",
                    [0, 1]
                        .repeat(4)
                        .into_iter()
                        .map(Object::Integer)
                        .collect::<Vec<_>>(),
                );
            }
        }
    }

    fn operators(&self, s: &mut Stream) -> Result<()> {
        let raw = if s.dict.has(b"Filter") {
            s.decompressed_content()?
        } else {
            s.content.clone()
        };
        let mut c = Content::decode(&raw)?;
        c.operations.retain_mut(|op| {
            let new = match op.operator.as_str() {
                // A named space is always sRGB; "k" sets a new one anyway.
                "cs" | "CS" => {
                    return op.operands.first().and_then(|o| o.as_name().ok()) == Some(b"Pattern");
                }
                "sc" | "scn" | "rg" => "k",
                "SC" | "SCN" | "RG" => "K",
                _ => return true,
            };
            if let Some(v) = triple(&op.operands) {
                *op = Operation::new(new, reals(self.flat_f(v)));
            }
            true
        });
        s.dict.remove(b"Filter");
        s.set_content(c.encode()?);
        s.compress()?;
        Ok(())
    }

    fn image(&self, s: &mut Stream) -> Result<()> {
        let Some(rgb) = pixels(s)? else { return Ok(()) };
        let mut out = vec![0u8; rgb.len() / 3 * 4];
        self.to
            .transform(&rgb[..out.len() / 4 * 3], &mut out)
            .map_err(|e| {
                anyhow!(crate::i18n::tf(
                    "Converting image colours: {e:?}",
                    &[&format!("{:?}", e)]
                ))
            })?;
        s.dict.remove(b"Filter");
        s.dict.set("ColorSpace", "DeviceCMYK");
        s.dict.set("BitsPerComponent", 8);
        s.set_content(out);
        s.compress()?;
        Ok(())
    }
}

fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// The same PDF in shades of grey. Vectors stay vectors.
pub fn gray(pdf: &[u8]) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(pdf)?;
    let keep = mask_objects(&doc);
    let even = |c: [f32; 3]| vec![Object::Real(luma(c) as _); 3];
    let contents: HashSet<ObjectId> = doc
        .get_pages()
        .values()
        .flat_map(|p| doc.get_page_contents(*p))
        .collect();
    for (id, o) in doc.objects.iter_mut().filter(|(id, _)| !keep.contains(id)) {
        if let Object::Stream(s) = o {
            let sub = s
                .dict
                .get(b"Subtype")
                .and_then(Object::as_name)
                .unwrap_or(b"")
                .to_vec();
            if sub == b"Image" {
                if let Some(rgb) = pixels(s)? {
                    let px: Vec<u8> = rgb
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|c| luma(c.map(f32::from)).round() as u8)
                        .collect();
                    s.dict.remove(b"Filter");
                    s.dict.set("ColorSpace", "DeviceGray");
                    s.dict.set("BitsPerComponent", 8);
                    s.set_content(px);
                    s.compress()?;
                }
            } else if sub == b"Form" || s.dict.has(b"PatternType") || contents.contains(id) {
                let raw = if s.dict.has(b"Filter") {
                    s.decompressed_content()?
                } else {
                    s.content.clone()
                };
                let mut c = Content::decode(&raw)?;
                for op in c.operations.iter_mut().filter(|op| {
                    matches!(
                        op.operator.as_str(),
                        "sc" | "scn" | "rg" | "SC" | "SCN" | "RG"
                    )
                }) {
                    if let Some(v) = triple(&op.operands) {
                        op.operands = even(v);
                    }
                }
                s.dict.remove(b"Filter");
                s.set_content(c.encode()?);
                s.compress()?;
            }
        } else if let Object::Dictionary(d) = o
            && d.has(b"FunctionType")
        {
            for k in [&b"C0"[..], b"C1"] {
                if let Some(c) = d
                    .get(k)
                    .ok()
                    .and_then(|a| a.as_array().ok())
                    .and_then(|a| triple(a))
                {
                    d.set(k, even(c));
                }
            }
        }
    }
    let mut out = vec![];
    doc.save_to(&mut out)?;
    Ok(out)
}

/// How many places outside masks have a colour other than grey.
pub fn colorful(pdf: &[u8]) -> Result<usize> {
    let doc = Document::load_mem(pdf)?;
    let keep = mask_objects(&doc);
    let vivid = |c: [f32; 3]| c.iter().any(|v| (v - c[0]).abs() > 0.01);
    let mut n = 0;
    for (_, o) in doc.objects.iter().filter(|(id, _)| !keep.contains(id)) {
        let Ok(d) = o.as_dict().or_else(|_| o.as_stream().map(|s| &s.dict)) else {
            continue;
        };
        n += [&b"C0"[..], b"C1"]
            .iter()
            .filter(|k| {
                d.get(k)
                    .ok()
                    .and_then(|a| a.as_array().ok())
                    .and_then(|a| triple(a))
                    .is_some_and(vivid)
            })
            .count();
        let Ok(s) = o.as_stream() else { continue };
        if d.get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|c| c == b"Image")
        {
            n += pixels(s)?.is_some_and(|p| {
                p.as_chunks::<3>()
                    .0
                    .iter()
                    .any(|c| c[0].abs_diff(c[1]) > 3 || c[1].abs_diff(c[2]) > 3)
            }) as usize;
        } else if d
            .get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|c| c == b"Form")
            || d.has(b"PatternType")
        {
            n += Content::decode(&s.decompressed_content()?)?
                .operations
                .iter()
                .filter(|op| {
                    matches!(
                        op.operator.as_str(),
                        "sc" | "scn" | "rg" | "SC" | "SCN" | "RG"
                    ) && triple(&op.operands).is_some_and(vivid)
                })
                .count();
        }
    }
    Ok(n)
}

/// Pixels of an RGB image, or `None` when the image has another colour space.
fn pixels(s: &Stream) -> Result<Option<Vec<u8>>> {
    if !s
        .dict
        .get(b"ColorSpace")
        .and_then(Object::as_name)
        .is_ok_and(|n| n == b"DeviceRGB")
    {
        return Ok(None);
    }
    if s.dict
        .get(b"Filter")
        .and_then(Object::as_name)
        .is_ok_and(|n| n == b"DCTDecode")
    {
        return Ok(Some(
            image::load_from_memory(&s.content)?.to_rgb8().into_raw(),
        ));
    }
    let raw = s.decompressed_content()?;
    Ok(Some(if s.dict.get(b"BitsPerComponent")?.as_i64()? == 16 {
        raw.as_chunks::<2>().0.iter().map(|c| c[0]).collect()
    } else {
        raw
    }))
}

fn triple(a: &[Object]) -> Option<[f32; 3]> {
    let v: Vec<f32> = a.iter().map(|o| o.as_float().ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}

fn reals(v: [f32; 4]) -> Vec<Object> {
    v.map(|x| Object::Real(x as _)).to_vec()
}

/// Everything that brightness masks lead to.
fn mask_objects(doc: &Document) -> HashSet<ObjectId> {
    let mut todo: Vec<ObjectId> = vec![];
    for o in doc.objects.values() {
        if let Ok(Object::Dictionary(m)) = o.as_dict().and_then(|d| d.get(b"SMask"))
            && let Ok(g) = m.get(b"G").and_then(Object::as_reference)
        {
            todo.push(g);
        }
    }
    let mut seen = HashSet::new();
    while let Some(id) = todo.pop() {
        if seen.insert(id)
            && let Ok(o) = doc.get_object(id)
        {
            refs(o, &mut todo);
        }
    }
    seen
}

fn refs(o: &Object, out: &mut Vec<ObjectId>) {
    match o {
        Object::Reference(r) => out.push(*r),
        Object::Array(a) => a.iter().for_each(|o| refs(o, out)),
        Object::Dictionary(d) => d.iter().for_each(|(_, o)| refs(o, out)),
        Object::Stream(s) => s.dict.iter().for_each(|(_, o)| refs(o, out)),
        _ => {}
    }
}

/// Colours used outside masks, to check that no RGB is left.
pub fn leftovers(pdf: &[u8]) -> Result<HashMap<String, usize>> {
    let doc = Document::load_mem(pdf)?;
    let keep = mask_objects(&doc);
    let mut n = HashMap::new();
    for (id, o) in doc.objects.iter().filter(|(id, _)| !keep.contains(id)) {
        let Ok(d) = o.as_dict().or_else(|_| o.as_stream().map(|s| &s.dict)) else {
            continue;
        };
        if d.get(b"ColorSpace")
            .and_then(Object::as_name)
            .is_ok_and(|c| c == b"DeviceRGB")
        {
            *n.entry("DeviceRGB".into()).or_default() += 1;
        }
        if let Ok(s) = o.as_stream()
            && (d
                .get(b"Subtype")
                .and_then(Object::as_name)
                .is_ok_and(|c| c == b"Form")
                || d.has(b"PatternType"))
        {
            for op in Content::decode(&s.decompressed_content()?)
                .with_context(|| format!("{id:?}"))?
                .operations
            {
                if matches!(
                    op.operator.as_str(),
                    "k" | "K" | "rg" | "RG" | "sc" | "SC" | "scn" | "SCN"
                ) && op.operands.last().is_some_and(|o| o.as_name().is_err())
                {
                    *n.entry(op.operator.to_lowercase()).or_default() += 1;
                }
            }
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo, export, render::Store};

    /// Needs a CMYK profile in the system; Windows and macOS always have one.
    #[test]
    fn whole_comic_becomes_cmyk() {
        let Some((name, path)) = installed().into_iter().next() else {
            if cfg!(windows) {
                panic!("Windows should have a CMYK profile");
            }
            return eprintln!("No CMYK profile, test skipped");
        };
        println!("profile {name}");
        let press = Press::open(&path).unwrap();
        assert_eq!(press.flat([0, 0, 0]), [0, 0, 0, 255]);
        assert_eq!(press.flat([255; 3]), [0; 4]);
        let mid = press.flat([128; 3]);
        assert!(mid[..3] == [0; 3] && (90..200).contains(&mid[3]), "{mid:?}");
        let red = press.flat([229, 50, 45]);
        assert!(red[1] > 180 && red[2] > 150 && red[0] < 60, "{red:?}");

        let store = Store::default();
        let p = demo::project(&store);
        let pages: Vec<_> = p.pages.iter().collect();
        let rgb = export::pdf_bytes("t", &pages, &store, true).unwrap();
        let out = press.convert(&rgb).unwrap();
        let n = leftovers(&out).unwrap();
        assert!(n["k"] > 100 && n.len() == 1, "{n:?}");
        assert_eq!(
            Document::load_mem(&out).unwrap().get_pages().len(),
            pages.len()
        );
    }

    /// A photo and a gradient change inks, while the brightness mask stays in RGB.
    #[test]
    fn photos_gradients_and_masks() {
        let Some((_, path)) = installed().into_iter().next() else {
            return eprintln!("No CMYK profile, test skipped");
        };
        let mut jpg = std::io::Cursor::new(vec![]);
        image::RgbImage::from_pixel(16, 16, image::Rgb([220, 40, 40]))
            .write_to(&mut jpg, image::ImageFormat::Jpeg)
            .unwrap();
        let hex: String = jpg.get_ref().iter().map(|b| format!("%{b:02X}")).collect();
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="90" height="30"><linearGradient id="g"><stop offset="0" stop-color="#f00"/><stop offset=".5" stop-color="#0a0"/><stop offset="1" stop-color="#00f"/></linearGradient>
            <mask id="m"><rect width="30" height="30" fill="#808080"/></mask><image href="data:image/jpeg,{hex}" width="30" height="30"/><rect x="30" width="30" height="30" fill="url(#g)"/><rect width="30" height="15" fill="#0000ff" mask="url(#m)"/></svg>"##
        );
        let tree = Store::default().tree(&svg, true).unwrap();
        let pdf = svg2pdf::to_pdf(&tree, Default::default(), Default::default()).unwrap();
        let out = Press::open(&path).unwrap().convert(&pdf).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let (mut photos, mut stops) = (0, 0);
        for o in doc.objects.values() {
            if let Ok(s) = o.as_stream()
                && s.dict
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|n| n == b"Image")
            {
                assert_eq!(
                    s.dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
                    b"DeviceCMYK"
                );
                let d = s.decompressed_content().unwrap();
                assert!(
                    d.len() == 16 * 16 * 4 && d[1] > 180 && d[0] < 80,
                    "{:?}",
                    &d[..4]
                );
                photos += 1;
            }
            if let Ok(d) = o.as_dict()
                && let Ok(c) = d.get(b"C0").and_then(Object::as_array)
            {
                assert_eq!(c.len(), 4);
                stops += 1;
            }
        }
        assert_eq!((photos, stops), (1, 2));
        // The grey of the mask was not turned into ink.
        let masks = mask_objects(&doc);
        let kept = masks
            .iter()
            .filter_map(|id| doc.get_object(*id).ok()?.as_stream().ok())
            .filter_map(|s| s.decompressed_content().ok())
            .any(|c| String::from_utf8_lossy(&c).contains("scn"));
        assert!(kept, "the mask lost its colours");
        assert!(!leftovers(&out).unwrap().contains_key("scn"));
    }
}
