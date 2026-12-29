//! Interface languages. The English texts stand in the code; `assets/lang/pl.txt`
//! holds their Polish versions, one per line. A text without a translation stays English.
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    English,
    Polish,
}

impl Lang {
    /// Code for the settings file and the language's own name.
    pub const ALL: [(Lang, &'static str, &'static str); 2] = [
        (Lang::English, "en", "English"),
        (Lang::Polish, "pl", "Polski"),
    ];
}

static NOW: AtomicU8 = AtomicU8::new(0);

pub fn set(l: Lang) {
    NOW.store(l as u8, Relaxed);
}

pub fn now() -> Lang {
    if NOW.load(Relaxed) == 1 {
        Lang::Polish
    } else {
        Lang::English
    }
}

type Map = HashMap<&'static str, &'static str>;

fn pairs(src: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let real = |s: &'static str| {
        if s.contains("\\n") {
            &*Box::leak(s.replace("\\n", "\n").into_boxed_str())
        } else {
            s
        }
    };
    src.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(" = "))
        .map(move |(a, b)| (real(a), real(b)))
}

const PL: &str = include_str!("../assets/lang/pl.txt");

/// The Polish version of an English text, whatever the current language.
pub fn polish(s: &str) -> Option<&'static str> {
    static M: OnceLock<Map> = OnceLock::new();
    M.get_or_init(|| pairs(PL).collect()).get(s).copied()
}

/// The English version of a Polish text. Older projects have Polish layer and object names.
pub fn english(s: &str) -> Option<&'static str> {
    static M: OnceLock<Map> = OnceLock::new();
    M.get_or_init(|| pairs(PL).map(|(a, b)| (b, a)).collect())
        .get(s)
        .copied()
}

/// The text in the current language.
pub fn tr(s: &str) -> &str {
    if now() == Lang::Polish {
        polish(s).unwrap_or(s)
    } else {
        s
    }
}

/// Whether `s` is this text in any of the languages.
pub fn is(s: &str, text: &str) -> bool {
    s == text || polish(text) == Some(s)
}

/// A text with places to fill, like `format!`: `tf("Pages added: {n}", &[&n])`.
/// The values come in the order of the English text; a translation may reorder them.
pub fn tf(s: &str, vals: &[&dyn Display]) -> String {
    fill(s, tr(s), vals)
}

/// Byte ranges of the `{…}` places.
fn holes(s: &str) -> Vec<(usize, usize)> {
    s.match_indices('{')
        .filter_map(|(a, _)| Some((a, a + s[a..].find('}')? + 1)))
        .collect()
}

fn fill(source: &str, to: &str, vals: &[&dyn Display]) -> String {
    let names: Vec<&str> = holes(source).iter().map(|h| &source[h.0..h.1]).collect();
    let mut used = vec![false; names.len()];
    let (mut out, mut at) = (String::new(), 0);
    for (a, b) in holes(to) {
        out += &to[at..a];
        at = b;
        let hole = &to[a..b];
        let Some(i) = (0..names.len()).find(|&i| !used[i] && names[i] == hole) else {
            continue;
        };
        used[i] = true;
        let Some(v) = vals.get(i) else { continue };
        let digits = hole
            .split_once(":.")
            .and_then(|(_, n)| n.trim_end_matches('}').parse::<usize>().ok());
        let text = digits.map_or_else(|| v.to_string(), |d| format!("{v:.d$}"));
        // Polish writes fractions with a comma.
        out += &if digits.is_some() && now() == Lang::Polish {
            text.replace('.', ",")
        } else {
            text
        };
    }
    out + &to[at..]
}

/// Small letters without Polish marks, so that "pokoj" finds "pokój".
pub fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'ą' => 'a',
            'ć' => 'c',
            'ę' => 'e',
            'ł' => 'l',
            'ń' => 'n',
            'ó' => 'o',
            'ś' => 's',
            'ź' | 'ż' => 'z',
            c => c,
        })
        .collect()
}

/// English words for a search typed in Polish.
pub fn search_words(q: &str) -> String {
    static M: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    let m = M.get_or_init(|| {
        pairs(include_str!("../assets/lang/pl-search.txt"))
            .map(|(a, b)| (plain(a), b))
            .collect()
    });
    let one = |w: &str| m.get(&plain(w)).map_or(w.to_lowercase(), |e| e.to_string());
    q.split_whitespace().map(one).collect::<Vec<_>>().join(" ")
}

/// Polish words that mean something in a script: headings, moods and roles.
pub fn script_words(group: &str) -> &'static [&'static str] {
    static M: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    M.get_or_init(|| {
        pairs(include_str!("../assets/lang/pl-script.txt"))
            .map(|(a, b)| (a, b.split(' ').collect()))
            .collect()
    })
    .get(group)
    .map_or(&[], |v| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translation_has_the_same_places_to_fill() {
        let mut seen = std::collections::HashSet::new();
        for (en, pl) in pairs(PL) {
            let names = |s: &'static str| {
                let mut v: Vec<&str> = holes(s).iter().map(|h| &s[h.0..h.1]).collect();
                v.sort();
                v
            };
            assert_eq!(names(en), names(pl), "{en}");
            assert!(seen.insert(en), "twice: {en}");
            // A text translated twice must not change again.
            assert!(polish(pl).is_none_or(|p| p == pl), "{pl}");
        }
    }

    #[test]
    fn values_follow_their_names() {
        assert_eq!(fill("{a} of {b}", "{b}: {a}", &[&1, &2]), "2: 1");
        assert_eq!(
            fill("{} MB, {:.1}", "{} MB i {:.1}", &[&"x", &1.26]),
            "x MB i 1.3"
        );
        assert_eq!(fill("{}{}", "{}{}", &[&1, &2]), "12");
        assert_eq!(tf("No {such} text", &[&"known"]), "No known text");
    }

    /// Every text wrapped in `tr("…")` or `tf("…")` anywhere in the code has a Polish version.
    #[test]
    fn nothing_is_left_untranslated() {
        fn files(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                if e.path().is_dir() {
                    files(&e.path(), out)
                } else {
                    out.push(e.path())
                }
            }
        }
        let mut all = vec![];
        files(
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
            &mut all,
        );
        // The same in both languages.
        let same = |s: &str| {
            !s.chars().any(|c| c.is_alphabetic())
                || [
                    "Webtoon",
                    "Radio",
                    "Format",
                    "Internet",
                    "Manga",
                    "Robot",
                    "Panda",
                    "Pizza",
                    "Post",
                    "Ctrl + plus, Ctrl + minus",
                ]
                .contains(&s)
        };
        let (mut bad, mut seen) = (vec![], 0);
        for f in all.iter().filter(|f| !f.ends_with("i18n.rs")) {
            // An argument moved to a line of its own is found too.
            let src = std::fs::read_to_string(f).unwrap();
            let src = src.lines().map(str::trim).fold(String::new(), |all, l| {
                if all.ends_with('(') {
                    all + l
                } else {
                    all + " " + l
                }
            });
            for start in [
                "tr(\"",
                "tf(\"",
                "say(\"",
                "fail(\"",
                "title(ui, \"",
                "section(ui, \"",
                "slider(ui, \"",
                "field(ui, \"",
                "main_button(\"",
            ] {
                for (at, _) in src.match_indices(start) {
                    if src[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    seen += 1;
                    let rest = &src[at + start.len()..];
                    let end = rest
                        .match_indices('"')
                        .find(|(i, _)| !rest[..*i].ends_with('\\'))
                        .unwrap()
                        .0;
                    let s = rest[..end].replace("\\n", "\n").replace("\\\"", "\"");
                    if polish(&s).is_none() && !same(&s) {
                        bad.push(s);
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        assert!(seen > 1200, "{seen}");
    }

    #[test]
    fn polish_letters_stay_out_of_the_code_and_english_texts() {
        let odd = |s: &str| s.chars().any(|c| crate::text::POLISH.contains(c));
        assert!(!pairs(PL).any(|(en, _)| odd(en)));
    }
}
