//! Splits a script into lines ready to be dragged onto the canvas.
use crate::i18n::script_words;
use crate::model::BubbleShape;

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// Heading of a page or panel.
    Heading(String),
    /// A scene description; it does not go into a balloon.
    Note(String),
    Line {
        who: String,
        text: String,
        shape: BubbleShape,
    },
    Sfx(String),
}

/// Words that go onto the canvas.
pub fn words(it: &Item) -> Option<&str> {
    match it {
        Item::Line { text, .. } => Some(text),
        Item::Sfx(t) => Some(t),
        _ => None,
    }
}

pub fn parse(src: &str) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    let mut pending: Option<(String, Option<BubbleShape>)> = None;
    for raw in src.lines() {
        let l = raw.trim();
        if l.is_empty() {
            pending = None;
            continue;
        }
        let up = l.to_uppercase();
        let first = up
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or("");
        if l.starts_with('#')
            || ((matches!(first, "PAGE" | "PANEL" | "SCENE")
                || script_words("heading").contains(&first))
                && !is_speech(l))
        {
            out.push(Item::Heading(l.trim_start_matches('#').trim().into()));
            pending = None;
            continue;
        }
        // The form "CHARACTER: line", also "CHARACTER (whispers): line".
        if let Some((who, text)) = l.split_once(':').filter(|(w, _)| is_name(w)) {
            let (who, mood) = split_mood(who);
            let text = text.trim();
            if text.is_empty() {
                pending = Some((who, mood));
            } else {
                push_line(&mut out, who, text, mood);
                pending = None;
            }
            continue;
        }
        // Film style: the name in capitals on its own line, the words below it.
        if let Some((who, mood)) = &mut pending {
            if l.starts_with('(') && l.ends_with(')') {
                *mood = mood_of(l).or(*mood);
            } else {
                push_line(&mut out, who.clone(), l, *mood);
                pending = None;
            }
            continue;
        }
        if is_caps_name(l) {
            let (who, mood) = split_mood(l);
            pending = Some((who, mood));
            continue;
        }
        out.push(Item::Note(l.into()));
    }
    out
}

fn is_name(w: &str) -> bool {
    let w = w.trim();
    let base = w.split('(').next().unwrap_or("").trim();
    !base.is_empty()
        && base.chars().count() <= 28
        && base.split_whitespace().count() <= 4
        && base.chars().next().is_some_and(|c| c.is_uppercase())
}

fn is_speech(l: &str) -> bool {
    l.split_once(':')
        .is_some_and(|(w, t)| !t.trim().is_empty() && !w.chars().any(|c| c.is_ascii_digit()))
}

fn is_caps_name(l: &str) -> bool {
    let base = l.split('(').next().unwrap_or("").trim();
    is_name(l)
        && base.chars().any(|c| c.is_alphabetic())
        && !base.chars().any(|c| c.is_lowercase())
        && !base.ends_with(['!', '?', '.', '…'])
}

fn split_mood(w: &str) -> (String, Option<BubbleShape>) {
    match w.split_once('(') {
        Some((n, m)) => (n.trim().into(), mood_of(m)),
        None => (w.trim().into(), None),
    }
}

fn mood_of(s: &str) -> Option<BubbleShape> {
    let s = s.to_lowercase();
    let has = |group: &str, k: &[&str]| k.iter().chain(script_words(group)).any(|x| s.contains(x));
    if has("whisper", &["whisper", "quiet"]) {
        Some(BubbleShape::Whisper)
    } else if has("shout", &["shout", "yell", "scream", "loud"]) {
        Some(BubbleShape::Shout)
    } else if has("think", &["think", "thought"]) {
        Some(BubbleShape::Cloud)
    } else if has("radio", &["radio", "phone", "robot", "screen"]) {
        Some(BubbleShape::Radio)
    } else if has("shaky", &["trembl", "shak", "weak", "afraid", "crying"]) {
        Some(BubbleShape::Shaky)
    } else {
        None
    }
}

fn push_line(out: &mut Vec<Item>, who: String, text: &str, mood: Option<BubbleShape>) {
    // A stage direction at the start of a line: "(whispers) Come here".
    let (mood, text) = match text.strip_prefix('(').and_then(|t| t.split_once(')')) {
        Some((m, rest)) if !rest.trim().is_empty() => (mood_of(m).or(mood), rest.trim()),
        _ => (mood, text),
    };
    let up = who.to_uppercase();
    if matches!(up.as_str(), "SFX" | "FX" | "SOUND") || script_words("sound").contains(&up.as_str())
    {
        return out.push(Item::Sfx(text.into()));
    }
    let shape = if matches!(up.as_str(), "NARRATOR" | "CAPTION" | "NARRATION")
        || script_words("caption").contains(&up.as_str())
    {
        BubbleShape::Caption
    } else {
        let caps = text.chars().filter(|c| c.is_alphabetic()).count() > 3
            && !text.chars().any(|c| c.is_lowercase());
        mood.unwrap_or(if caps && text.ends_with('!') {
            BubbleShape::Shout
        } else {
            BubbleShape::Oval
        })
    };
    out.push(Item::Line {
        who,
        text: text.trim_matches(['„', '”', '"']).into(),
        shape,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_common_scripts() {
        let s = "PAGE 1\nPanel 1: A dark street in the rain.\nNARRATOR: The city never sleeps.\nANNA (whispers): Do you hear that?\nMark: (shouts) Run!\nSFX: BOOM!\n\nANNA\n(thinks)\nThis is the end.\n\nThe rain stops.\nMARK: NO!!! STOP!";
        let line = |w: &str, t: &str, shape| Item::Line {
            who: w.into(),
            text: t.into(),
            shape,
        };
        let want = vec![
            Item::Heading("PAGE 1".into()),
            Item::Heading("Panel 1: A dark street in the rain.".into()),
            line("NARRATOR", "The city never sleeps.", BubbleShape::Caption),
            line("ANNA", "Do you hear that?", BubbleShape::Whisper),
            line("Mark", "Run!", BubbleShape::Shout),
            Item::Sfx("BOOM!".into()),
            line("ANNA", "This is the end.", BubbleShape::Cloud),
            Item::Note("The rain stops.".into()),
            line("MARK", "NO!!! STOP!", BubbleShape::Shout),
        ];
        assert_eq!(parse(s), want);
        // The same script in Polish gives the same kinds of lines.
        let kinds = |v: Vec<Item>| -> Vec<_> {
            v.iter()
                .map(|i| {
                    (
                        std::mem::discriminant(i),
                        if let Item::Line { shape, .. } = i {
                            Some(*shape)
                        } else {
                            None
                        },
                    )
                })
                .collect()
        };
        assert_eq!(
            kinds(parse(include_str!("../assets/lang/pl-script-sample.txt"))),
            kinds(want)
        );
    }
}
