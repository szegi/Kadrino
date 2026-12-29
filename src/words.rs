//! Words set in another typeface inside one text: `{Bangers: BOOM}` or
//! `{Bangers 150%: BOOM}`. Braces with a name that is not a font stay ordinary letters.
use crate::text::has_font;

/// Ends a piece in another typeface; a piece starts with `FIRST` plus its number.
pub const END: char = '\u{E0FF}';
const FIRST: u32 = 0xE100;
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub font: String,
    /// Size compared with the rest of the text.
    pub scale: f32,
}

/// The number of the piece that a mark starts.
pub fn number(c: char) -> Option<usize> {
    (c as u32)
        .checked_sub(FIRST)
        .map(|n| n as usize)
        .filter(|n| *n < MOST)
}

struct Span {
    /// Places of `{`, of the first letter and of `}`.
    open: usize,
    from: usize,
    close: usize,
    face: Face,
}

fn spans(c: &[char]) -> Vec<Span> {
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() && out.len() < MOST {
        let found = (c[i] == '{').then(|| {
            let len = c[i + 1..].iter().take(400).position(|x| *x == '}')?;
            let body = &c[i + 1..i + 1 + len];
            let colon = body.iter().position(|x| *x == ':')?;
            let head: String = body[..colon].iter().collect();
            let (font, scale) = match head
                .trim()
                .rsplit_once(' ')
                .and_then(|(f, p)| Some((f.trim(), p.strip_suffix('%')?.parse::<f32>().ok()?)))
            {
                Some((f, p)) => (f.to_string(), (p / 100.0).clamp(0.3, 3.0)),
                None => (head.trim().to_string(), 1.0),
            };
            let skip = body[colon + 1..].iter().take_while(|x| **x == ' ').count();
            has_font(&font).then_some(Span {
                open: i,
                from: i + 2 + colon + skip,
                close: i + 1 + len,
                face: Face { font, scale },
            })
        });
        match found.flatten() {
            Some(s) => {
                i = s.close + 1;
                out.push(s);
            }
            None => i += 1,
        }
    }
    out
}

/// The text with marks instead of braces, and the typefaces the marks point to.
pub fn parse(text: &str) -> (String, Vec<Face>) {
    if !text.contains('{') {
        return (text.into(), vec![]);
    }
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut faces, mut last) = (String::new(), vec![], 0);
    for (n, s) in spans(&c).into_iter().enumerate() {
        out.extend(&c[last..s.open]);
        let start = char::from_u32(FIRST + n as u32).unwrap_or(END);
        out.push(start);
        for &x in &c[s.from.min(s.close)..s.close] {
            // Every word has its own pair, because a line may break at a space.
            if x.is_whitespace() {
                out.extend([END, x, start])
            } else {
                out.push(x)
            }
        }
        out.push(END);
        faces.push(s.face);
        last = s.close + 1;
    }
    out.extend(&c[last..]);
    (out, faces)
}

pub fn is_mark(c: char) -> bool {
    c == END || number(c).is_some()
}

/// The typeface at the given letter, if it is other than the main one.
pub fn face_at(text: &str, at: usize) -> Option<Face> {
    let c: Vec<char> = text.chars().collect();
    spans(&c)
        .into_iter()
        .find(|s| (s.open..=s.close).contains(&at))
        .map(|s| s.face)
}

/// Sets the selected letters (or the word at the cursor) in another typeface; None goes back
/// to the main one. Also gives the new selection.
pub fn set(text: &str, from: usize, to: usize, face: Option<Face>) -> (String, usize, usize) {
    let c: Vec<char> = text.chars().collect();
    let all = spans(&c);
    let (mut a, mut b) = (from.min(to).min(c.len()), from.max(to).min(c.len()));
    let stop = |x: char| x.is_whitespace() || x == '{' || x == '}';
    // A cursor on the name of a typeface means the whole piece.
    if let Some(s) = all
        .iter()
        .find(|s| a >= s.open && a < s.from && b <= s.close)
    {
        (a, b) = (s.from, s.close);
    }
    if a == b {
        while a > 0 && !stop(c[a - 1]) {
            a -= 1
        }
        while b < c.len() && !stop(c[b]) {
            b += 1
        }
    }
    // The stars of an emphasized word go with it.
    if a > 0 && c[a - 1] == '*' && c.get(b) == Some(&'*') {
        (a, b) = (a - 1, b + 1);
    }
    struct Letter {
        c: char,
        face: Option<Face>,
        picked: bool,
    }
    let mut v: Vec<Letter> = vec![];
    for (i, &x) in c.iter().enumerate() {
        let s = all.iter().find(|s| (s.open..=s.close).contains(&i));
        if s.is_some_and(|s| i < s.from || i == s.close) {
            continue;
        }
        let picked = (a..b).contains(&i);
        v.push(Letter {
            c: x,
            face: if picked {
                face.clone()
            } else {
                s.map(|s| s.face.clone())
            },
            picked,
        });
    }
    if !v.iter().any(|l| l.picked && !l.c.is_whitespace()) {
        return (text.into(), from, to);
    }
    let mut out: Vec<char> = vec![];
    let (mut lo, mut hi) = (None, 0);
    let mut i = 0;
    while i < v.len() {
        let mut j = i + 1;
        while j < v.len() && v[j].face == v[i].face {
            j += 1
        }
        // Spaces at the edges stay outside the braces.
        let solid = |l: &Letter| !l.c.is_whitespace();
        let run = &v[i..j];
        let (p, q) = match (
            &run[0].face,
            run.iter().position(solid),
            run.iter().rposition(solid),
        ) {
            (Some(_), Some(p), Some(q)) => (p, q + 1),
            _ => (run.len(), run.len()),
        };
        for (k, l) in run.iter().enumerate() {
            if k == p
                && let Some(f) = &l.face
            {
                let size = if (f.scale - 1.0).abs() < 0.005 {
                    String::new()
                } else {
                    format!(" {:.0}%", f.scale * 100.0)
                };
                out.extend(format!("{{{}{size}: ", f.font).chars());
            }
            if l.picked {
                lo.get_or_insert(out.len());
            }
            out.push(l.c);
            if l.picked {
                hi = out.len();
            }
            if q > 0 && k + 1 == q && p < q && run[0].face.is_some() {
                out.push('}');
            }
        }
        i = j;
    }
    (out.into_iter().collect(), lo.unwrap_or(0), hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bangers(scale: f32) -> Option<Face> {
        Some(Face {
            font: "Bangers".into(),
            scale,
        })
    }

    #[test]
    fn braces_with_a_font_become_marks() {
        let (t, f) = parse("Oh {Bangers 150%: big boom}! {note: x} {Nope: y}");
        assert_eq!(
            f,
            vec![Face {
                font: "Bangers".into(),
                scale: 1.5
            }]
        );
        assert_eq!(
            t,
            "Oh \u{E100}big\u{E0FF} \u{E100}boom\u{E0FF}! {note: x} {Nope: y}"
        );
        for s in [
            "{",
            "}",
            "{:",
            "{Bangers:",
            "{Bangers:}",
            "{Bangers: }",
            "{{Bangers: a}}",
            "",
        ] {
            parse(s);
        }
    }

    #[test]
    fn a_word_gets_a_font_and_gives_it_back() {
        let (t, a, b) = set("Oh no my", 4, 4, bangers(1.0));
        assert_eq!(t, "Oh {Bangers: no} my");
        assert_eq!(t.chars().skip(a).take(b - a).collect::<String>(), "no");
        assert_eq!(face_at(&t, a), bangers(1.0));
        let (big, a2, b2) = set(&t, a, b, bangers(1.5));
        assert_eq!(big, "Oh {Bangers 150%: no} my");
        assert_eq!(set(&big, a2, b2, None).0, "Oh no my");
        // From the middle of one piece to the end of the text.
        assert_eq!(
            set("{Kalam: ab cd} ef", 11, 17, bangers(1.0)).0,
            "{Kalam: ab} {Bangers: cd ef}"
        );
        // An emphasized word takes its stars along.
        assert_eq!(set("a *no* b", 3, 5, bangers(1.0)).0, "a {Bangers: *no*} b");
        assert_eq!(set("   ", 1, 1, bangers(1.0)).0, "   ");
    }
}
