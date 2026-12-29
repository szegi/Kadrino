//! Search for free assets. Shows only files for which the source itself
//! gives a free licence: CC0 (optionally public domain), OFL, MIT, Apache 2.0
//! or, in the separate OpenMoji source, CC BY-SA 4.0.
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Commons,
    Cleveland,
    Openclipart,
    PublicDomainVectors,
    SvgRepo,
    Doodles,
    Humaaans,
    Tabler,
    Lucide,
    Phosphor,
    Noto,
    OpenMoji,
    Mulberry,
    Fonts,
}

/// What the program says about a source: also in the settings, where it can be turned off.
pub struct About {
    pub source: Source,
    /// The name in the settings file.
    pub key: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub license: &'static str,
    pub home: &'static str,
    /// What the licence asks of the author of a comic; empty when it asks for nothing.
    pub duty: &'static str,
}

const fn about(
    source: Source,
    key: &'static str,
    name: &'static str,
    hint: &'static str,
    license: &'static str,
    home: &'static str,
    duty: &'static str,
) -> About {
    About {
        source,
        key,
        name,
        hint,
        license,
        home,
        duty,
    }
}

pub const SOURCES: [About; 14] = [
    about(
        Source::Commons,
        "commons",
        "Wikimedia Commons",
        "Drawings, vectors and photos",
        "CC0",
        "https://commons.wikimedia.org/",
        "",
    ),
    about(
        Source::Cleveland,
        "cleveland",
        "Cleveland Museum of Art",
        "Paintings, engravings and prints, all CC0",
        "CC0",
        "https://www.clevelandart.org/open-access",
        "",
    ),
    about(
        Source::Openclipart,
        "openclipart",
        "Openclipart",
        "Drawings by volunteers",
        "CC0",
        "https://openclipart.org/",
        "",
    ),
    about(
        Source::PublicDomainVectors,
        "publicdomainvectors",
        "PublicDomainVectors",
        "Drawings and silhouettes as SVG",
        "CC0",
        "https://publicdomainvectors.org/",
        "",
    ),
    about(
        Source::SvgRepo,
        "svgrepo",
        "SVG Repo",
        "Icons and simple drawings",
        "CC0, MIT",
        "https://www.svgrepo.com/",
        "MIT asks for a note with the author’s name. The licence list saves it for you.",
    ),
    about(
        Source::Doodles,
        "open-doodles",
        "Open Doodles",
        "People drawn by hand with a brush, 29 scenes",
        "CC0",
        "https://www.opendoodles.com/about",
        "",
    ),
    about(
        Source::Humaaans,
        "humaaans",
        "Humaaans",
        "Flat people, 5 ready scenes",
        "CC0",
        "https://www.humaaans.com/",
        "",
    ),
    about(
        Source::Tabler,
        "tabler",
        "Tabler Icons",
        "Simple things in one line: houses, clouds, trees",
        "MIT",
        "https://tabler.io/icons",
        "MIT asks for a note with the author’s name. The licence list saves it for you.",
    ),
    about(
        Source::Lucide,
        "lucide",
        "Lucide",
        "Simple things with a round outline",
        "ISC",
        "https://lucide.dev/",
        "ISC asks for a note about the licence. The licence list saves it for you.",
    ),
    about(
        Source::Phosphor,
        "phosphor",
        "Phosphor",
        "Simple things: outline, filled or in two tones",
        "MIT",
        "https://phosphoricons.com/",
        "MIT asks for a note with the author’s name. The licence list saves it for you.",
    ),
    about(
        Source::Noto,
        "noto-emoji",
        "Noto Emoji (Google)",
        "Colour emoji",
        "Apache 2.0",
        "https://github.com/googlefonts/noto-emoji",
        "Apache 2.0 asks for a note about the licence. The licence list saves it for you.",
    ),
    about(
        Source::OpenMoji,
        "openmoji",
        "OpenMoji",
        "Emoji in colour or as a black outline",
        "CC BY-SA 4.0",
        "https://openmoji.org/",
        "Credit OpenMoji in the comic. A changed picture has to be shared under the same licence, and that can also cover a comic built around it.",
    ),
    about(
        Source::Mulberry,
        "mulberry",
        "Mulberry Symbols",
        "Clear pictures for children: animals, food, school, actions",
        "CC BY-SA 4.0",
        "https://mulberrysymbols.org/",
        "Credit Mulberry Symbols in the comic. A changed picture has to be shared under the same licence, and that can also cover a comic built around it.",
    ),
    about(
        Source::Fonts,
        "fontsource",
        "OFL fonts (Fontsource)",
        "Typefaces with Polish characters",
        "OFL 1.1",
        "https://fontsource.org/",
        "",
    ),
];

impl About {
    /// The licence asks to share the work under the same terms, so the source is marked.
    pub fn shares(&self) -> bool {
        self.license.contains("BY-SA")
    }
}

impl Source {
    /// Sets so small that everything is shown at once, without a phrase.
    pub fn browsable(self) -> bool {
        matches!(self, Source::Fonts | Source::Doodles | Source::Humaaans)
    }
    pub fn about(self) -> &'static About {
        SOURCES
            .iter()
            .find(|a| a.source == self)
            .expect("every source is described")
    }
    /// The kinds of drawings to choose from; the first one is the default.
    pub fn looks(self) -> &'static [(Look, &'static str)] {
        match self {
            Source::SvgRepo => &[
                (Look::Mono, "One colour"),
                (Look::Outline, "Outline"),
                (Look::Colour, "In colour"),
                (Look::Any, "Everything"),
            ],
            Source::OpenMoji => &[
                (Look::Colour, "In colour"),
                (Look::Outline, "Black outline"),
            ],
            Source::Tabler => &[(Look::Outline, "Outline"), (Look::Mono, "Filled")],
            Source::Phosphor => &[
                (Look::Outline, "Outline"),
                (Look::Mono, "Filled"),
                (Look::Colour, "Two tones"),
            ],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Any,
    Mono,
    Outline,
    Colour,
}

/// The licence of an SVG Repo file is known only from the file's own page.
pub const UNCHECKED: &str = "licence checked when adding";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Any,
    Vector,
    Bitmap,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub text: String,
    pub source: Source,
    pub media: Media,
    pub look: Look,
    /// Also allows public domain, which sometimes depends on the country.
    pub public_domain: bool,
    pub page: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub title: String,
    pub author: String,
    pub license: String,
    pub page_url: String,
    pub thumb: String,
    pub file: String,
    /// The source's note, for example about a trademark or a likeness.
    pub warning: String,
}

pub struct Results {
    pub hits: Vec<Hit>,
    /// The query after translating it into English.
    pub searched: String,
    pub more: bool,
}

pub type Job<T> = Receiver<Result<T, String>>;

/// Runs a network task in the background.
pub fn spawn<T: Send + 'static>(
    wake: impl Fn() + Send + 'static,
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Job<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(f().map_err(|e| format!("{e:#}")));
        wake();
    });
    rx
}

/// Both services are described mostly in English, so known words are translated.
pub fn translate(q: &str) -> String {
    crate::i18n::search_words(q)
}

#[cfg(not(feature = "online"))]
mod net {
    use super::*;
    pub fn search(_: &Query) -> anyhow::Result<Results> {
        anyhow::bail!(crate::i18n::tr(
            "This version of the program has no internet access"
        ))
    }
    pub fn fetch(_: &str) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!(crate::i18n::tr(
            "This version of the program has no internet access"
        ))
    }
    pub fn verified(h: &Hit) -> anyhow::Result<Hit> {
        Ok(h.clone())
    }
    pub fn font(_: &str) -> anyhow::Result<Vec<Vec<u8>>> {
        anyhow::bail!(crate::i18n::tr(
            "This version of the program has no internet access"
        ))
    }
}

pub use net::{fetch, font, search, verified};

#[cfg(feature = "online")]
mod net {
    use super::*;
    use anyhow::{Context, Result, bail};
    use serde_json::Value;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    const MAX_FILE: u64 = 80 * 1024 * 1024;

    fn agent() -> &'static ureq::Agent {
        static A: OnceLock<ureq::Agent> = OnceLock::new();
        A.get_or_init(|| {
            ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(60)))
                .timeout_connect(Some(Duration::from_secs(10)))
                .user_agent(concat!(
                    "Kadrino/",
                    env!("CARGO_PKG_VERSION"),
                    " (desktop comic editor)"
                ))
                .https_only(true)
                .http_status_as_error(false)
                .build()
                .into()
        })
    }

    fn enc(s: &str) -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }

    /// Services ask programs not to hurry: SVG Repo for one request a second.
    fn queue(url: &str) {
        static NEXT: Mutex<Vec<(String, Instant)>> = Mutex::new(vec![]);
        let host = url.split('/').nth(2).unwrap_or("").to_string();
        let gap = Duration::from_millis(match host.as_str() {
            "www.svgrepo.com" => 1000,
            "openclipart.org" | "publicdomainvectors.org" => 250,
            _ => return,
        });
        let wait = {
            let mut v = NEXT.lock().unwrap();
            let now = Instant::now();
            let i = v.iter().position(|h| h.0 == host).unwrap_or_else(|| {
                v.push((host, now));
                v.len() - 1
            });
            let at = v[i].1.max(now);
            v[i].1 = at + gap;
            at - now
        };
        std::thread::sleep(wait);
    }

    pub fn fetch(url: &str) -> Result<Vec<u8>> {
        queue(url);
        let mut left = 2;
        loop {
            let mut r = agent().get(url).call().map_err(|e| {
                anyhow::anyhow!(crate::i18n::tf("No connection to the service ({e})", &[&e]))
            })?;
            let code = r.status().as_u16();
            match code {
                200..=299 => {
                    return r
                        .body_mut()
                        .with_config()
                        .limit(MAX_FILE)
                        .read_to_vec()
                        .context(crate::i18n::tr("Download interrupted"));
                }
                // The service says how long to wait. A longer pause is not forced on the person.
                429 | 503 => {
                    let wait = r
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(5u64);
                    if left == 0 || wait > 30 {
                        bail!(crate::i18n::tr(
                            "The service asks for a break: too many requests. Try again in a minute"
                        ));
                    }
                    left -= 1;
                    std::thread::sleep(Duration::from_secs(wait + 1));
                }
                _ => bail!(crate::i18n::tf(
                    "The service answered with error {code}",
                    &[&code]
                )),
            }
        }
    }

    fn json(url: &str) -> Result<Value> {
        Ok(serde_json::from_slice(&fetch(url)?)?)
    }

    pub fn search(q: &Query) -> Result<Results> {
        match q.source {
            Source::Commons => commons(q),
            Source::Cleveland => cleveland(q),
            Source::Openclipart => openclipart(q),
            Source::PublicDomainVectors => public_domain_vectors(q),
            Source::SvgRepo => svg_repo(q),
            Source::OpenMoji | Source::Noto => emoji(q),
            Source::Doodles
            | Source::Humaaans
            | Source::Tabler
            | Source::Lucide
            | Source::Phosphor
            | Source::Mulberry => listed(q),
            Source::Fonts => fonts(q),
        }
    }

    /// Removes HTML tags from Wikimedia descriptions.
    fn plain(s: &str) -> String {
        let mut out = String::new();
        let mut tag = false;
        for c in s.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                c if !tag => out.push(c),
                _ => {}
            }
        }
        out.replace("&amp;", "&")
            .replace("&quot;", "\"")
            .replace("&#039;", "'")
            .replace("&#39;", "'")
            .replace("&#x27;", "'")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// An address without statistical additions.
    fn bare(url: &str) -> String {
        url.split('?').next().unwrap_or(url).into()
    }

    fn commons(q: &Query) -> Result<Results> {
        let searched = translate(&q.text);
        let license = if q.public_domain {
            "haswbstatement:P275=Q6938433|P6216=Q19652"
        } else {
            "haswbstatement:P275=Q6938433"
        };
        let media = match q.media {
            Media::Any => "filetype:bitmap|drawing",
            Media::Vector => "filetype:drawing",
            Media::Bitmap => "filetype:bitmap",
        };
        let per = 24;
        let url = format!(
            "https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search&gsrnamespace=6&gsrlimit={per}&gsroffset={}&gsrsearch={}&prop=imageinfo&iiprop=url%7Cextmetadata%7Csize%7Cmime&iiurlwidth=250&iiextmetadatafilter=LicenseShortName%7CLicense%7CArtist%7CAttributionRequired%7CRestrictions",
            q.page * per,
            enc(&format!("{searched} {media} {license}"))
        );
        let mut v = Value::Null;
        for attempt in 0..4 {
            v = json(&url)?;
            if v["error"]["code"] != "cirrussearch-too-busy-error" {
                break;
            }
            std::thread::sleep(Duration::from_millis(1200 * (attempt + 1)));
        }
        if let Some(e) = v["error"]["code"].as_str() {
            if e == "cirrussearch-too-busy-error" {
                bail!(crate::i18n::tr(
                    "Wikimedia search is overloaded right now. Try again in a moment"
                ));
            }
            bail!("Wikimedia: {e}");
        }
        Ok(Results {
            hits: parse_commons(&v, q.public_domain),
            searched,
            more: v.get("continue").is_some(),
        })
    }

    pub(super) fn parse_commons(v: &Value, public_domain: bool) -> Vec<Hit> {
        let mut pages: Vec<&Value> = v["query"]["pages"]
            .as_object()
            .map(|o| o.values().collect())
            .unwrap_or_default();
        pages.sort_by_key(|p| p["index"].as_i64().unwrap_or(0));
        pages
            .into_iter()
            .filter_map(|p| {
                let i = &p["imageinfo"][0];
                let m = |k: &str| {
                    i["extmetadata"][k]["value"]
                        .as_str()
                        .unwrap_or("")
                        .to_string()
                };
                // A search result is not enough: the licence of the file itself is checked.
                let code = m("License").to_lowercase();
                let ok = code == "cc0"
                    || code == "cc-zero"
                    || (public_domain && (code == "pd" || code.starts_with("pd-")));
                if !ok || m("AttributionRequired") == "true" {
                    return None;
                }
                let mime = i["mime"].as_str()?;
                if !matches!(
                    mime,
                    "image/svg+xml" | "image/png" | "image/jpeg" | "image/webp" | "image/gif"
                ) {
                    return None;
                }
                let r = m("Restrictions");
                let warning = [
                    ("trademark", "trademarked"),
                    ("personality", "shows a person’s likeness"),
                    ("insignia", "protected insignia"),
                    ("currency", "shows money"),
                ]
                .iter()
                .filter(|w| r.contains(w.0))
                .map(|w| w.1)
                .collect::<Vec<_>>()
                .join(", ");
                let title = p["title"].as_str()?.trim_start_matches("File:");
                // Wikimedia asks to fetch standard sizes instead of originals.
                // Vectors and small images stay original.
                let width = i["width"].as_u64().unwrap_or(0);
                let size = STANDARD
                    .iter()
                    .copied()
                    .filter(|s| mime != "image/svg+xml" && *s < width)
                    .max();
                Some(Hit {
                    title: title.rsplit_once('.').map_or(title, |t| t.0).into(),
                    author: plain(&m("Artist")),
                    license: if code.starts_with("pd") {
                        "Public domain".into()
                    } else {
                        "CC0 1.0".into()
                    },
                    page_url: i["descriptionurl"].as_str()?.into(),
                    thumb: bare(i["thumburl"].as_str()?),
                    file: match size {
                        Some(s) => format!("commons:{s}:{}", p["title"].as_str()?),
                        None => bare(i["url"].as_str()?),
                    },
                    warning,
                })
            })
            .collect()
    }

    /// Sizes that Wikimedia keeps ready; 3840 px is enough for A4 at 300 DPI.
    const STANDARD: [u64; 4] = [960, 1280, 1920, 3840];

    /// Address of the file to download; for photos it asks for a standard size.
    pub(super) fn resolve(file: &str) -> Result<String> {
        let Some((size, title)) = file
            .strip_prefix("commons:")
            .and_then(|f| f.split_once(':'))
        else {
            return Ok(file.into());
        };
        let v = json(&format!(
            "https://commons.wikimedia.org/w/api.php?action=query&format=json&prop=imageinfo&iiprop=url&iiurlwidth={size}&titles={}",
            enc(title)
        ))?;
        v["query"]["pages"]
            .as_object()
            .and_then(|o| o.values().next())
            .and_then(|p| p["imageinfo"][0]["thumburl"].as_str())
            .map(bare)
            .context(crate::i18n::tr("Wikimedia gave no file address"))
    }

    fn cleveland(q: &Query) -> Result<Results> {
        let searched = translate(&q.text);
        let per = 24;
        let v = json(&format!(
            "https://openaccess-api.clevelandart.org/api/artworks/?q={}&cc0=1&has_image=1&limit={per}&skip={}&fields=title,share_license_status,images,url,creators",
            enc(&searched),
            q.page * per
        ))?;
        let hits = v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["share_license_status"] == "CC0")
            .filter_map(|a| {
                let im = &a["images"];
                Some(Hit {
                    title: a["title"].as_str()?.into(),
                    author: a["creators"][0]["description"]
                        .as_str()
                        .unwrap_or("")
                        .into(),
                    license: "CC0 1.0".into(),
                    page_url: a["url"].as_str()?.into(),
                    thumb: im["web"]["url"].as_str()?.into(),
                    file: im["print"]["url"]
                        .as_str()
                        .or(im["web"]["url"].as_str())?
                        .into(),
                    warning: String::new(),
                })
            })
            .collect();
        let total = v["info"]["total"].as_u64().unwrap_or(0);
        Ok(Results {
            hits,
            searched,
            more: total > ((q.page + 1) * per) as u64,
        })
    }

    fn page(url: &str) -> Result<String> {
        Ok(String::from_utf8_lossy(&fetch(url)?).into_owned())
    }

    /// The text between two marks.
    fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
        let s = &s[s.find(a)? + a.len()..];
        Some(&s[..s.find(b)?])
    }

    fn openclipart(q: &Query) -> Result<Results> {
        let searched = translate(&q.text);
        let get = |n: u32| {
            Ok::<_, anyhow::Error>(parse_openclipart(&page(&format!(
                "https://openclipart.org/search/?query={}&p={n}",
                enc(&searched)
            ))?))
        };
        let mut hits = get(q.page + 1)?;
        // The first page of answers is sometimes very short.
        if (1..8).contains(&hits.len()) && q.page == 0 {
            hits.extend(get(2)?);
        }
        Ok(Results {
            more: !hits.is_empty(),
            hits,
            searched,
        })
    }

    pub(super) fn parse_openclipart(html: &str) -> Vec<Hit> {
        html.split("class=\"artwork\"")
            .skip(1)
            .filter_map(|b| {
                let id = between(b, "data-ocal-clip-id=\"", "\"")?;
                if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                // The program is used by children too.
                if ["nsfw", "nude", "pinup"]
                    .iter()
                    .any(|t| b.to_lowercase().contains(&format!("query={t}\"")))
                {
                    return None;
                }
                let name = between(b, "data-ocal-clip-link=\"", "\"").unwrap_or("");
                Some(Hit {
                    title: plain(between(b, " alt=\"", "\"")?),
                    author: plain(between(b, "href=\"/artist/", "\"").unwrap_or("")),
                    license: "CC0 1.0".into(),
                    page_url: format!("https://openclipart.org/detail/{id}/{name}"),
                    thumb: format!("https://openclipart.org/image/200px/{id}"),
                    file: format!("https://openclipart.org/download/{id}"),
                    warning: String::new(),
                })
            })
            .collect()
    }

    fn public_domain_vectors(q: &Query) -> Result<Results> {
        let searched = translate(&q.text);
        let html = page(&format!(
            "https://publicdomainvectors.org/search?lang=en&q={}&page={}",
            enc(&searched),
            q.page + 1
        ))?;
        let more = html.contains(&format!("page={}\"", q.page + 2));
        Ok(Results {
            hits: parse_pdv(&html),
            more,
            searched,
        })
    }

    /// Only drawings that can be downloaded as SVG.
    pub(super) fn parse_pdv(html: &str) -> Vec<Hit> {
        const ITEM: &str = "<a href=\"https://publicdomainvectors.org/en/free-clipart/";
        html.split(ITEM)
            .skip(1)
            .filter_map(|b| {
                let b = &b[..b.find("</a>")?];
                let path = &b[..b.find('"')?];
                let id = path.strip_suffix(".html")?.rsplit('/').next()?;
                if !id.bytes().all(|c| c.is_ascii_digit())
                    || !b.rsplit("<p ").next()?.contains("SVG")
                {
                    return None;
                }
                Some(Hit {
                    title: plain(between(b, " alt=\"", "\"")?),
                    author: String::new(),
                    license: "CC0 1.0".into(),
                    page_url: format!("https://publicdomainvectors.org/en/free-clipart/{path}"),
                    thumb: between(b, "<img src=\"", "\"")
                        .filter(|u| u.starts_with("https://publicdomainvectors.org/"))
                        .unwrap_or("")
                        .replace(' ', "%20"),
                    file: format!("https://publicdomainvectors.org/download/{id}"),
                    warning: String::new(),
                })
            })
            .collect()
    }

    fn svg_repo(q: &Query) -> Result<Results> {
        let searched = translate(&q.text);
        // Their guide for programs: lower case, hyphens instead of spaces, one path segment.
        let term = enc(&searched
            .trim()
            .to_lowercase()
            .split(|c: char| c.is_whitespace() || c == '/')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("-"));
        let look = match q.look {
            Look::Mono => "monocolor/",
            Look::Outline => "outlined/",
            Look::Colour => "multicolor/",
            Look::Any => "",
        };
        let number = if q.page > 0 {
            format!("{}/", q.page + 1)
        } else {
            String::new()
        };
        let html = page(&format!(
            "https://www.svgrepo.com/vectors/{term}/{look}{number}"
        ))?;
        let more = html.contains(&format!("href=\"/vectors/{term}/{look}{}", q.page + 2));
        Ok(Results {
            hits: parse_svg_repo(&html),
            more,
            searched,
        })
    }

    pub(super) fn parse_svg_repo(html: &str) -> Vec<Hit> {
        html.split("<a title=\"Show ")
            .skip(1)
            .filter_map(|b| {
                let path = between(b, "href=\"/svg/", "\"")?.trim_end_matches('/');
                let (id, name) = path.split_once('/')?;
                if !id.bytes().all(|c| c.is_ascii_digit()) || name.contains('/') {
                    return None;
                }
                Some(Hit {
                    title: plain(b[..b.find('"')?].trim_end_matches(" SVG File")),
                    author: String::new(),
                    license: UNCHECKED.into(),
                    page_url: format!("https://www.svgrepo.com/svg/{path}"),
                    thumb: format!("https://www.svgrepo.com/show/{path}.svg"),
                    file: format!("https://www.svgrepo.com/download/{path}.svg"),
                    warning: String::new(),
                })
            })
            .collect()
    }

    /// The licence and the author from the file's page. Only CC0 and MIT are let through.
    pub(super) fn license_svg_repo(html: &str) -> Result<(String, String)> {
        let code = between(
            html,
            "rel=\"license\" href=\"https://www.svgrepo.com/page/licensing/#",
            "\"",
        )
        .unwrap_or("");
        let author =
            plain(between(html, "itemProp=\"copyrightNotice\" content=\"", "\"").unwrap_or(""));
        match code {
            "PD" | "CC0" => Ok(("CC0 1.0".into(), author)),
            "MIT" => Ok(("MIT".into(), author)),
            "" => bail!(crate::i18n::tr(
                "The page of this picture does not give its licence. Choose another one"
            )),
            c => bail!(crate::i18n::tf(
                "This picture is under the licence “{c}”, and only CC0 and MIT are allowed here. Choose another one",
                &[&c]
            )),
        }
    }

    /// Checks the licence of a file when the search result did not give it.
    pub fn verified(h: &Hit) -> Result<Hit> {
        if h.license != UNCHECKED {
            return Ok(h.clone());
        }
        let (license, author) = license_svg_repo(&page(&h.page_url)?)?;
        Ok(Hit {
            license,
            author,
            ..h.clone()
        })
    }

    const NOTO: &str =
        "https://raw.githubusercontent.com/googlefonts/noto-emoji/v2026-09-24-unicode18_0/2D/svg/";
    const OPENMOJI: &str = "https://raw.githubusercontent.com/hfg-gmuend/openmoji/17.0.0/";

    /// Emoji are searched in a list that is fetched once.
    fn emoji(q: &Query) -> Result<Results> {
        static LISTS: Mutex<[Option<Value>; 2]> = Mutex::new([None, None]);
        let open = q.source == Source::OpenMoji;
        let mut g = LISTS.lock().unwrap();
        let list = &mut g[open as usize];
        if list.is_none() {
            *list = Some(json(&if open {
                format!("{OPENMOJI}data/openmoji.json")
            } else {
                "https://raw.githubusercontent.com/googlefonts/emoji-metadata/main/emoji_17_0_ordering.json".into()
            })?);
        }
        let v = list.as_ref().unwrap();
        let searched = translate(&q.text).to_lowercase();
        let all = if open {
            parse_openmoji(v, &searched, q.look)
        } else {
            parse_noto(v, &searched)
        };
        let start = (q.page * 24) as usize;
        Ok(Results {
            more: all.len() > start + 24,
            hits: all.into_iter().skip(start).take(24).collect(),
            searched,
        })
    }

    // Fixed versions: a picture found once stays under the same address.
    const TABLER: &str = "https://cdn.jsdelivr.net/npm/@tabler/icons@3.62.0/";
    const LUCIDE: &str = "https://cdn.jsdelivr.net/npm/lucide-static@1.96.0/";
    const PHOSPHOR: &str = "https://cdn.jsdelivr.net/npm/@phosphor-icons/core@2.1.1/";
    const MULBERRY: &str = "https://cdn.jsdelivr.net/gh/mulberrysymbols/mulberry-symbols@3.6.1/";

    /// One picture from a list: its file name, title, words to search by, and whether it has a filled version.
    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Item {
        pub file: String,
        pub title: String,
        pub tags: String,
        pub filled: bool,
    }

    /// Sources that publish a list of everything they have. The list is fetched once.
    fn listed(q: &Query) -> Result<Results> {
        static LISTS: Mutex<Vec<(Source, Vec<Item>)>> = Mutex::new(vec![]);
        let mut g = LISTS.lock().unwrap();
        if !g.iter().any(|l| l.0 == q.source) {
            let text = |u: String| page(&u);
            let items = match q.source {
                Source::Tabler => parse_tabler(&serde_json::from_str(&text(format!(
                    "{TABLER}icons.json"
                ))?)?),
                Source::Lucide => {
                    parse_lucide(&serde_json::from_str(&text(format!("{LUCIDE}tags.json"))?)?)
                }
                Source::Phosphor => parse_phosphor(&text(format!("{PHOSPHOR}dist/index.mjs"))?),
                Source::Mulberry => {
                    parse_mulberry(&text(format!("{MULBERRY}scripts/data/symbol-info-en.csv"))?)
                }
                Source::Doodles => own_list(include_str!("../assets/doodles.txt")),
                _ => own_list(include_str!("../assets/humaaans.txt")),
            };
            g.push((q.source, items));
        }
        let items = g
            .iter()
            .find(|l| l.0 == q.source)
            .map_or(&[][..], |l| &l.1[..]);
        let searched = translate(&q.text).to_lowercase();
        let all = pick_listed(items, q, &searched);
        let start = (q.page * 24) as usize;
        Ok(Results {
            more: all.len() > start + 24,
            hits: all.into_iter().skip(start).take(24).collect(),
            searched,
        })
    }

    pub(super) fn pick_listed(items: &[Item], q: &Query, words: &str) -> Vec<Hit> {
        let mut found: Vec<(u8, &Item)> = items
            .iter()
            .filter(|i| i.filled || !(q.source == Source::Tabler && q.look == Look::Mono))
            // Small sets show everything, only in a better order.
            .filter_map(|i| {
                rank(&i.title, &i.tags, words)
                    .or(q.source.browsable().then_some(9))
                    .map(|r| (r, i))
            })
            .collect();
        found.sort_by_key(|f| f.0);
        found.into_iter().map(|(_, i)| hit(i, q)).collect()
    }

    fn hit(i: &Item, q: &Query) -> Hit {
        let f = &i.file;
        let (file, page_url, author) = match q.source {
            Source::Tabler => (
                format!(
                    "{TABLER}icons/{}/{f}.svg",
                    if q.look == Look::Mono {
                        "filled"
                    } else {
                        "outline"
                    }
                ),
                format!("https://tabler.io/icons/icon/{f}"),
                "Paweł Kuna",
            ),
            Source::Lucide => (
                format!("{LUCIDE}icons/{f}.svg"),
                format!("https://lucide.dev/icons/{f}"),
                "Lucide Icons and Contributors",
            ),
            Source::Phosphor => {
                let name = match q.look {
                    Look::Mono => format!("fill/{f}-fill"),
                    Look::Colour => format!("duotone/{f}-duotone"),
                    _ => format!("regular/{f}"),
                };
                (
                    format!("{PHOSPHOR}assets/{name}.svg"),
                    format!("https://github.com/phosphor-icons/core/blob/main/assets/{name}.svg"),
                    "Phosphor Icons",
                )
            }
            Source::Mulberry => (
                format!("{MULBERRY}EN/{}.svg", enc(f)),
                format!(
                    "https://github.com/mulberrysymbols/mulberry-symbols/blob/master/EN/{}.svg",
                    enc(f)
                ),
                "Mulberry Symbols, Steve Lee",
            ),
            s => (
                format!("https://cdn.prod.website-files.com/{f}"),
                s.about().home.into(),
                "Pablo Stanley",
            ),
        };
        let license = match q.source.about().license {
            "CC0" => "CC0 1.0",
            l => l,
        };
        Hit {
            title: i.title.clone(),
            author: author.into(),
            license: license.into(),
            page_url,
            thumb: file.clone(),
            file,
            warning: String::new(),
        }
    }

    /// Names go into addresses, so only plain ones pass.
    fn tidy(name: &str) -> bool {
        !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
    }

    fn words(v: &Value) -> String {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Company logos stay out: they are trademarks.
    pub(super) fn parse_tabler(v: &Value) -> Vec<Item> {
        let all = v.as_object().into_iter().flatten().filter(|(n, e)| {
            tidy(n) && e["category"] != "Brand" && !e["styles"]["outline"].is_null()
        });
        all.map(|(n, e)| Item {
            file: n.clone(),
            title: n.replace('-', " "),
            tags: words(&e["tags"]),
            filled: !e["styles"]["filled"].is_null(),
        })
        .collect()
    }

    pub(super) fn parse_lucide(v: &Value) -> Vec<Item> {
        v.as_object()
            .into_iter()
            .flatten()
            .filter(|(n, _)| tidy(n))
            .map(|(n, t)| Item {
                file: n.clone(),
                title: n.replace('-', " "),
                tags: words(t),
                filled: false,
            })
            .collect()
    }

    pub(super) fn parse_phosphor(js: &str) -> Vec<Item> {
        js.split("\n    name: \"")
            .skip(1)
            .filter_map(|b| {
                let name = &b[..b.find('"')?];
                let brand = between(b, "categories: [", "]").is_some_and(|c| c.contains("BRAND"));
                let tags = between(b, "tags: [", "]")
                    .unwrap_or("")
                    .replace(['"', '\n', ','], " ");
                (tidy(name) && !brand).then(|| Item {
                    file: name.into(),
                    title: name.replace('-', " "),
                    tags,
                    filled: true,
                })
            })
            .collect()
    }

    /// A CSV line; some names hold a comma and stand in quotes.
    fn cells(line: &str) -> Vec<String> {
        let (mut out, mut quoted) = (vec![String::new()], false);
        for c in line.chars() {
            match c {
                '"' => quoted = !quoted,
                ',' if !quoted => out.push(String::new()),
                c => out.last_mut().expect("never empty").push(c),
            }
        }
        out
    }

    pub(super) fn parse_mulberry(csv: &str) -> Vec<Item> {
        csv.lines()
            .skip(1)
            .map(cells)
            // The sixth column marks pictures for adults.
            .filter(|c| {
                c.len() >= 7
                    && c[5] == "0"
                    && !c[1].is_empty()
                    && !c[1].contains(['/', '\\'])
                    && !c[1].starts_with('.')
            })
            .map(|c| {
                // "shake_,_to" is the verb, "florist_2a" the second picture of a florist.
                let name = c[1].replace("_,_to", "").replace('_', " ");
                let title = name.trim_end_matches(|x: char| x.is_ascii_digit()).trim();
                let title = if title.is_empty() { name.trim() } else { title };
                Item {
                    title: title.into(),
                    tags: format!("{} {}", c[4], c[6]),
                    file: c[1].clone(),
                    filled: true,
                }
            })
            .collect()
    }

    pub(super) fn own_list(s: &str) -> Vec<Item> {
        s.lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut p = l.split('|').map(str::to_string);
                Some(Item {
                    file: p.next()?,
                    title: p.next()?,
                    tags: p.next()?,
                    filled: true,
                })
            })
            .collect()
    }

    /// How well the words match: 0 is the name itself, None is no match.
    fn rank(name: &str, tags: &str, words: &str) -> Option<u8> {
        let split = |s: &str| {
            s.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        };
        let (n, t) = (split(name), split(tags));
        let words = split(words);
        if words.is_empty() {
            return None;
        }
        // "cats" should find "cat", but "car" should not find "carrot".
        let same = |w: &String, q: &String| {
            w == q || w.strip_suffix('s') == Some(q) || q.strip_suffix('s') == Some(w)
        };
        let has = |v: &[String]| words.iter().all(|q| v.iter().any(|w| same(w, q)));
        if n == words {
            Some(0)
        } else if has(&n) {
            Some(1)
        } else {
            has(&[n, t].concat()).then_some(2)
        }
    }

    pub(super) fn parse_openmoji(v: &Value, words: &str, look: Look) -> Vec<Hit> {
        let kind = if look == Look::Outline {
            "black"
        } else {
            "color"
        };
        let mut out: Vec<(u8, Hit)> = v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let s = |k: &str| e[k].as_str().unwrap_or("");
                let code = s("hexcode");
                if !s("skintone").is_empty()
                    || code.is_empty()
                    || !code.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
                {
                    return None;
                }
                let r = rank(
                    s("annotation"),
                    &format!("{} {} {}", s("tags"), s("openmoji_tags"), s("subgroups")),
                    words,
                )?;
                let file = format!("{OPENMOJI}{kind}/svg/{code}.svg");
                Some((
                    r,
                    Hit {
                        title: s("annotation").into(),
                        author: format!("OpenMoji, {}", s("openmoji_author"))
                            .trim_end_matches(", ")
                            .into(),
                        license: "CC BY-SA 4.0".into(),
                        page_url: format!("https://openmoji.org/library/emoji-{code}/"),
                        thumb: file.clone(),
                        file,
                        warning: String::new(),
                    },
                ))
            })
            .collect();
        out.sort_by_key(|h| h.0);
        out.into_iter().map(|h| h.1).collect()
    }

    pub(super) fn parse_noto(v: &Value, words: &str) -> Vec<Hit> {
        let mut out: Vec<(u8, Hit)> = vec![];
        // Flags have their own terms, so they stay out.
        for g in v
            .as_array()
            .into_iter()
            .flatten()
            .filter(|g| g["group"] != "Flags")
        {
            for e in g["emoji"].as_array().into_iter().flatten() {
                let codes: Vec<String> = e["base"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_u64())
                    .filter(|c| *c != 0xfe0f)
                    .map(|c| format!("{c:04x}"))
                    .collect();
                let names: Vec<String> = e["shortcodes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| s.as_str())
                    .map(|s| s.trim_matches(':').replace(['-', '_'], " "))
                    .collect();
                let Some(name) = names.first().filter(|_| !codes.is_empty()) else {
                    continue;
                };
                let Some(r) = rank(name, &names.join(" "), words) else {
                    continue;
                };
                let file = format!("{NOTO}emoji_u{}.svg", codes.join("_"));
                out.push((
                    r,
                    Hit {
                        title: name.clone(),
                        author: "Google".into(),
                        license: "Apache 2.0".into(),
                        page_url: file.replace(
                            "raw.githubusercontent.com/googlefonts/noto-emoji/",
                            "github.com/googlefonts/noto-emoji/blob/",
                        ),
                        thumb: file.clone(),
                        file,
                        warning: String::new(),
                    },
                ));
            }
        }
        out.sort_by_key(|h| h.0);
        out.into_iter().map(|h| h.1).collect()
    }

    fn fonts(q: &Query) -> Result<Results> {
        static LIST: Mutex<Option<Value>> = Mutex::new(None);
        let mut g = LIST.lock().unwrap();
        if g.is_none() {
            *g = Some(json(
                "https://api.fontsource.org/v1/fonts?subsets=latin-ext",
            )?);
        }
        let t = q.text.trim().to_lowercase();
        let all: Vec<Hit> = g
            .as_ref()
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter(|f| f["license"] == "OFL-1.1")
            .filter(|f| {
                let cat = f["category"].as_str().unwrap_or("");
                let name = f["family"].as_str().unwrap_or("").to_lowercase();
                // Without a query, handwritten and display typefaces are shown, typical for comics.
                if t.is_empty() {
                    matches!(cat, "handwriting" | "display")
                } else {
                    name.contains(&t) || cat.contains(&t)
                }
            })
            .filter_map(|f| {
                let id = f["id"].as_str()?;
                Some(Hit {
                    title: f["family"].as_str()?.into(),
                    author: f["category"].as_str().unwrap_or("").into(),
                    license: "OFL 1.1".into(),
                    page_url: format!("https://fontsource.org/fonts/{id}"),
                    thumb: String::new(),
                    file: id.into(),
                    warning: String::new(),
                })
            })
            .collect();
        let start = (q.page * 40) as usize;
        Ok(Results {
            more: all.len() > start + 40,
            hits: all.into_iter().skip(start).take(40).collect(),
            searched: t,
        })
    }

    /// Downloads a typeface: the Latin subset and the extended one, which has the Polish letters.
    pub fn font(id: &str) -> Result<Vec<Vec<u8>>> {
        if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            bail!(crate::i18n::tr("Bad font identifier"));
        }
        let v = json(&format!("https://api.fontsource.org/v1/fonts/{id}"))?;
        if v["license"] != "OFL-1.1" {
            bail!(crate::i18n::tr("This font is not under the OFL licence"));
        }
        let weights = v["variants"]
            .as_object()
            .context(crate::i18n::tr("The font has no files"))?;
        let w = weights
            .get("400")
            .or_else(|| weights.values().next())
            .context(crate::i18n::tr("The font has no files"))?;
        let style = w
            .get("normal")
            .or_else(|| w.as_object()?.values().next())
            .context(crate::i18n::tr("The font has no files"))?;
        ["latin", "latin-ext"]
            .iter()
            .filter_map(|s| style[s]["url"]["ttf"].as_str())
            .map(fetch)
            .collect()
    }
}

/// Downloads the file a search result points to, together with its checked licence.
pub fn download(hit: &Hit) -> anyhow::Result<(Vec<u8>, Hit)> {
    let hit = net::verified(hit)?;
    #[cfg(feature = "online")]
    let url = net::resolve(&hit.file)?;
    #[cfg(not(feature = "online"))]
    let url = hit.file.clone();
    let mut data = fetch(&url)?;
    // Icons take the colour of the text around them. Here they get their own, which can be changed.
    if data.windows(12).any(|w| w == b"currentColor") {
        data = String::from_utf8_lossy(&data)
            .replace("currentColor", "#000000")
            .into_bytes();
    }
    Ok((data, hit))
}

#[cfg(all(test, feature = "online"))]
mod tests {
    use super::*;

    #[test]
    fn only_verified_free_files_pass() {
        let item = |lic: &str, attr: &str| {
            serde_json::json!({"title": "File:A.svg", "index": 1, "imageinfo": [{"mime": "image/svg+xml", "url": "https://x/a.svg", "thumburl": "https://x/t.png", "descriptionurl": "https://x/", "width": 10,
                "extmetadata": {"License": {"value": lic}, "AttributionRequired": {"value": attr}, "Artist": {"value": "<a href='x'>Jan &amp; Ewa</a>"}}}]})
        };
        let v = serde_json::json!({"query": {"pages": {"1": item("cc0", "false"), "2": item("cc-by-sa-4.0", "true"), "3": item("pd", "false"), "4": item("", "")}}});
        let strict = net::parse_commons(&v, false);
        assert_eq!(strict.len(), 1);
        assert_eq!(strict[0].author, "Jan & Ewa");
        assert_eq!(net::parse_commons(&v, true).len(), 2);
        assert_eq!(strict[0].file, "https://x/a.svg");
        // A photo comes in the largest standard size smaller than the original.
        let mut photo = item("cc0", "false");
        photo["imageinfo"][0]["mime"] = "image/jpeg".into();
        for (w, want) in [
            (800, "https://x/a.svg"),
            (1500, "commons:1280:File:A.svg"),
            (6000, "commons:3840:File:A.svg"),
        ] {
            photo["imageinfo"][0]["width"] = w.into();
            assert_eq!(
                net::parse_commons(
                    &serde_json::json!({"query": {"pages": {"1": photo.clone()}}}),
                    false
                )[0]
                .file,
                want
            );
        }
    }

    #[test]
    fn pages_of_the_drawing_sites_are_read() {
        let h = net::parse_openclipart(
            r#"<div class="artwork" data-ocal-clip-id="12" data-ocal-clip-link="red-cat" ><img src="/image/200px/12" alt="Red &amp; Cat" /><a href="/artist/ann">x</a><a href="/search/?query=cat">
            <div class="artwork" data-ocal-clip-id="13" data-ocal-clip-link="b"><img alt="B"><a href="/search/?query=NSFW" x>"#,
        );
        assert_eq!(h.len(), 1);
        assert_eq!(
            (
                h[0].title.as_str(),
                h[0].author.as_str(),
                h[0].file.as_str()
            ),
            ("Red & Cat", "ann", "https://openclipart.org/download/12")
        );

        let item = |id: u32, kind: &str| {
            format!(
                r#"<a href="https://publicdomainvectors.org/en/free-clipart/A-cat/{id}.html" class="b"><img src="https://publicdomainvectors.org/tn_img/a cat.webp" alt="A cat"><p class="x">A cat</p><p class="y">{kind}</p></a>"#
            )
        };
        let h =
            net::parse_pdv(&(item(5, "19KB  SVG") + &item(6, "824KB  AI,EPS") + &item(7, "PNG")));
        assert_eq!(h.len(), 1);
        assert_eq!(
            (h[0].file.as_str(), h[0].thumb.as_str()),
            (
                "https://publicdomainvectors.org/download/5",
                "https://publicdomainvectors.org/tn_img/a%20cat.webp"
            )
        );

        let h = net::parse_svg_repo(
            r#"<a title="Show Cat Face SVG File" href="/svg/77/cat-face"><img src="/show/77/cat-face.svg"></a><a title="Show X SVG File" href="/svg/../x">"#,
        );
        assert_eq!(h.len(), 1);
        assert_eq!(
            (h[0].title.as_str(), h[0].license.as_str()),
            ("Cat Face", UNCHECKED)
        );
    }

    #[test]
    fn svg_repo_lets_through_only_cc0_and_mit() {
        let page = |c: &str| {
            format!(
                r#"<a target="_blank" rel="license" href="https://www.svgrepo.com/page/licensing/#{c}">x</a><meta itemProp="copyrightNotice" content="Ann"/>"#
            )
        };
        assert_eq!(
            net::license_svg_repo(&page("PD")).unwrap(),
            ("CC0 1.0".into(), "Ann".into())
        );
        assert_eq!(net::license_svg_repo(&page("MIT")).unwrap().0, "MIT");
        for c in ["CC%20Attribution", "GPL", "Logo", ""] {
            assert!(net::license_svg_repo(&page(c)).is_err(), "{c}");
        }
        assert!(net::license_svg_repo("").is_err());
    }

    #[test]
    fn emoji_are_found_by_name_first() {
        let v = serde_json::json!([
            {"hexcode": "1F63A", "annotation": "grinning cat", "tags": "face", "skintone": "", "openmoji_author": "Ann"},
            {"hexcode": "1F408", "annotation": "cat", "tags": "pet", "skintone": ""},
            {"hexcode": "1F955", "annotation": "carrot", "tags": "food", "skintone": ""},
            {"hexcode": "1F44D-1F3FB", "annotation": "cat", "tags": "", "skintone": "1"}]);
        let h = net::parse_openmoji(&v, "cat", Look::Outline);
        assert_eq!(
            h.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(),
            ["cat", "grinning cat"]
        );
        assert!(h[0].file.ends_with("/black/svg/1F408.svg") && h[0].license == "CC BY-SA 4.0");
        assert!(net::parse_openmoji(&v, "car", Look::Colour).is_empty());
        let v = serde_json::json!([{"group": "Animals", "emoji": [{"base": [128008, 8205, 11035, 65039], "shortcodes": [":black-cat:"]}, {"base": [169], "shortcodes": [":copyright:"]}]}, {"group": "Flags", "emoji": [{"base": [1], "shortcodes": [":cat:"]}]}]);
        let h = net::parse_noto(&v, "cats");
        assert_eq!(h.len(), 1);
        assert!(
            h[0].file.ends_with("/emoji_u1f408_200d_2b1b.svg"),
            "{}",
            h[0].file
        );
        assert!(
            net::parse_noto(&v, "copyright")[0]
                .file
                .ends_with("/emoji_u00a9.svg")
        );
    }

    #[test]
    fn lists_of_pictures_are_read() {
        let q = |source, look| Query {
            text: String::new(),
            source,
            media: Media::Any,
            look,
            public_domain: false,
            page: 0,
        };
        let v = serde_json::json!({
            "cat": {"category": "Animals", "tags": ["pet"], "styles": {"outline": {}}},
            "pet-bed": {"category": "Animals", "tags": [], "styles": {"outline": {}, "filled": {}}},
            "brand-cat": {"category": "Brand", "tags": ["pet"], "styles": {"outline": {}}},
            "../pet": {"category": "Animals", "tags": ["pet"], "styles": {"outline": {}}}});
        let l = net::parse_tabler(&v);
        let h = net::pick_listed(&l, &q(Source::Tabler, Look::Outline), "pet");
        assert_eq!(
            h.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(),
            ["pet bed", "cat"]
        );
        assert!(h[1].file.ends_with("/icons/outline/cat.svg") && h[1].license == "MIT");
        assert_eq!(
            net::pick_listed(&l, &q(Source::Tabler, Look::Mono), "pet").len(),
            1
        );

        let l = net::parse_phosphor(
            "[\n  {\n    name: \"cat\",\n    pascal_name: \"Cat\",\n    categories: [e.NATURE],\n    tags: [\"pets\",\n \"kitten\"],\n  },\n  {\n    name: \"cat-logo\",\n    categories: [\n      e.BRAND],\n    tags: []",
        );
        let h = net::pick_listed(&l, &q(Source::Phosphor, Look::Colour), "kitten");
        assert_eq!(h.len(), 1);
        assert!(h[0].file.ends_with("/duotone/cat-duotone.svg"));

        let l = net::parse_mulberry(
            "symbol-id,symbol,grammar,category-id,category,rated,tags\n1,\"shake_,_to\",Verb,1,Actions,0,hand\n2,florist_2a,Noun,1,Jobs,0,\n3,gun,Noun,1,X,1,\n4,dog_1,Noun,1,Animal,0,pet\n",
        );
        assert_eq!(
            l.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(),
            ["shake", "florist 2a", "dog"]
        );
        let h = net::pick_listed(&l, &q(Source::Mulberry, Look::Any), "hand");
        assert!(
            h.len() == 1
                && h[0].file.ends_with("/EN/shake_%2C_to.svg")
                && h[0].license == "CC BY-SA 4.0"
        );

        for (s, n) in [(Source::Doodles, 29), (Source::Humaaans, 5)] {
            let r = search(&q(s, Look::Any)).unwrap();
            assert_eq!(r.hits.len() + if r.more { 5 } else { 0 }, n);
            assert!(r.hits.iter().all(|h| h.license == "CC0 1.0"
                && h.file.starts_with("https://")
                && h.file.ends_with(".svg")));
        }
        // The best match comes first, the rest stays visible.
        assert_eq!(
            search(&Query {
                text: "zombie".into(),
                ..q(Source::Doodles, Look::Any)
            })
            .unwrap()
            .hits[0]
                .title,
            "zombieing"
        );
    }

    /// Needs the network: `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs the network"]
    fn live_sources_answer() {
        for source in SOURCES.iter().map(|s| s.source) {
            let text = match source {
                Source::Fonts => "",
                Source::Tabler | Source::Lucide | Source::Phosphor | Source::Mulberry => "kot",
                _ => "smok",
            };
            let r = search(&Query {
                text: text.into(),
                source,
                media: Media::Any,
                look: source.looks().first().map_or(Look::Any, |l| l.0),
                public_domain: false,
                page: 0,
            })
            .unwrap();
            assert!(r.hits.len() > 1, "{source:?}: {}", r.hits.len());
            println!("{source:?}: {} results, e.g. {:?}", r.hits.len(), r.hits[0]);
            if source == Source::Fonts {
                let f = font("bangers").unwrap();
                assert!(crate::text::add_font("Test Bangers", f));
                assert_eq!(
                    crate::text::missing_glyphs("Test Bangers", crate::text::POLISH),
                    ""
                );
            } else {
                // SVG Repo may refuse one because of its licence.
                let d = r
                    .hits
                    .iter()
                    .take(4)
                    .find_map(|h| download(h).map_err(|e| println!("{e:#}")).ok())
                    .unwrap();
                println!("  {} {}", d.1.license, d.1.author);
                crate::render::Store::default()
                    .import("t", d.0, "", "", "")
                    .unwrap();
            }
        }
    }
}
