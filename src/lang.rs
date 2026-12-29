//! Translating the comic in a spreadsheet: saves the texts to a CSV file and reads it back.

const HEAD: [&str; 4] = ["Number", "Page", "Text", "Translation"];

pub struct Row {
    pub id: u64,
    pub page: String,
    pub text: String,
    /// Empty when the translator typed nothing.
    pub new: String,
}

/// A file with semicolons and a UTF-8 mark, so that Excel opens it without questions.
pub fn write(rows: &[Row]) -> String {
    let cell = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = format!("\u{feff}{}\r\n", HEAD.join(";"));
    for r in rows {
        out += &format!(
            "{};{};{};{}\r\n",
            r.id,
            cell(&r.page),
            cell(&r.text),
            cell(&r.new)
        );
    }
    out
}

/// Bytes from a spreadsheet: UTF-8, and if it is not, the Polish Windows encoding.
pub fn decode(b: &[u8]) -> String {
    let (s, _, bad) = encoding_rs::UTF_8.decode(b);
    if bad {
        encoding_rs::WINDOWS_1250.decode(b).0.into_owned()
    } else {
        s.into_owned()
    }
}

fn cells(s: &str, by: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cur, mut quoted) = (vec![], vec![], String::new(), false);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cur.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cur.is_empty() => quoted = true,
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cur));
                rows.push(std::mem::take(&mut row));
            }
            c if c == by && !quoted => row.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        rows.push(row);
    }
    rows
}

/// Rows with a translation typed in. None when the file does not come from this program.
pub fn read(s: &str) -> Option<Vec<Row>> {
    let s = s.trim_start_matches('\u{feff}');
    // The spreadsheet may have changed semicolons to commas or tabs.
    let first = s.lines().next()?;
    let by = [';', ',', '\t']
        .into_iter()
        .max_by_key(|c| first.matches(*c).count())?;
    let mut rows = cells(s, by).into_iter();
    let head = rows.next()?;
    let col = |n: &str| head.iter().position(|h| h.trim() == n);
    let (id, page, text, new) = (col(HEAD[0])?, col(HEAD[1])?, col(HEAD[2])?, col(HEAD[3])?);
    let get =
        |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default().replace("\r\n", "\n");
    Some(
        rows.map(|r| Row {
            id: get(&r, id).trim().parse().unwrap_or(0),
            page: get(&r, page),
            text: get(&r, text),
            new: get(&r, new).trim().to_string(),
        })
        .filter(|r| !r.new.is_empty())
        .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_survives_quotes_new_lines_and_other_separators() {
        let row = |id, t: &str, n: &str| Row {
            id,
            page: "Page; 1".into(),
            text: t.into(),
            new: n.into(),
        };
        let s = write(&[
            row(
                7,
                "Hello, \"mate\"!\nHow is it going?",
                "Hallo, \"du\"!\nWie geht es?",
            ),
            row(9, "Nothing", ""),
        ]);
        let r = read(&s).unwrap();
        assert_eq!((r.len(), r[0].id), (1, 7));
        assert_eq!(r[0].text, "Hello, \"mate\"!\nHow is it going?");
        assert_eq!(r[0].new, "Hallo, \"du\"!\nWie geht es?");
        assert_eq!(
            read("Number,Page,Text,Translation\n3,a,b,\"c,d\"").unwrap()[0].new,
            "c,d"
        );
        assert!(read("anything").is_none() && read("").is_none());
        assert_eq!(
            decode(&encoding_rs::WINDOWS_1250.encode("Translation żółć").0),
            "Translation żółć"
        );
    }
}
