//! Reads the parts of a Markdown note that ned needs. Every position is a byte
//! offset into the original text, which is never changed.

use std::ops::Range;

#[derive(Debug, Clone)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub line: usize,
}

/// A line of the form `- Key: value`, or `Also known as: value`.
#[derive(Debug, Clone)]
pub struct Field {
    pub key: String,
    pub value: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct WikiLink {
    pub target: String,
    pub label: String,
    pub range: Range<usize>,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<(usize, Vec<String>)>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.header.iter().position(|h| h.eq_ignore_ascii_case(name))
    }

    /// The column indexes, or `None` if one of the names is missing.
    pub fn columns<const N: usize>(&self, names: [&str; N]) -> Option<[usize; N]> {
        let mut out = [0; N];
        for (slot, name) in out.iter_mut().zip(names) {
            *slot = self.column(name)?;
        }
        Some(out)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub headings: Vec<Heading>,
    pub fields: Vec<Field>,
    pub links: Vec<WikiLink>,
    pub tables: Vec<Table>,
}

pub fn parse(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut offset = 0;
    let mut fenced = false;
    let mut table: Option<Table> = None;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();

    let mut header = 0;
    if let Some((yaml, at)) = crate::front::split(text) {
        header = at;
        out.fields = crate::front::fields(yaml);
    }

    for (number, raw) in lines.iter().enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
        let start = offset;
        offset += raw.len();
        if start < header {
            wiki_links(line, start, &mut out.links);
            continue;
        }
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            continue;
        }
        wiki_links(line, start, &mut out.links);

        let trimmed = line.trim();
        if trimmed.starts_with('|') {
            let cells = cells(trimmed);
            if let Some((key, value)) = table.as_ref().filter(|t| t.header.iter().all(String::is_empty)).and_then(|_| bold_fact(&cells)) {
                out.fields.push(Field { key, value, line: number + 1 });
            }
            match table.as_mut() {
                Some(t) => {
                    if !is_rule(&cells) {
                        t.rows.push((number + 1, cells));
                    }
                }
                None => {
                    let next = lines.get(number + 1).map(|l| l.trim()).unwrap_or("");
                    if next.starts_with('|') && is_rule(&self::cells(next)) {
                        table = Some(Table { header: cells, rows: Vec::new() });
                    }
                }
            }
            continue;
        }
        if let Some(t) = table.take() {
            out.tables.push(t);
        }

        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            out.headings.push(Heading {
                level: hashes as u8,
                text: line[hashes..].trim().to_string(),
                line: number + 1,
            });
            continue;
        }

        let body = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let listed = body.len() != trimmed.len();
        if let Some((key, value)) = body.split_once(": ") {
            let known = ["Also known as", "Aliases", "Tags"].iter().any(|k| key.eq_ignore_ascii_case(k));
            if (listed || known) && key.len() <= 24 && !key.contains(['[', '.', ',']) {
                out.fields.push(Field {
                    key: key.to_string(),
                    value: value.trim().to_string(),
                    line: number + 1,
                });
            }
        }
    }
    if let Some(t) = table {
        out.tables.push(t);
    }
    out
}

/// A row such as `| **Home** | [[Pell]] |` as a key and a value.
pub(crate) fn bold_fact(cells: &[String]) -> Option<(String, String)> {
    let [key, value] = cells else { return None };
    let key = key.strip_prefix("**")?.strip_suffix("**")?;
    Some((key.to_string(), value.clone()))
}

pub(crate) fn row_cells(line: &str) -> Vec<String> {
    cells(line.trim())
}

fn wiki_links(line: &str, start: usize, out: &mut Vec<WikiLink>) {
    let mut from = 0;
    while let Some(open) = line[from..].find("[[") {
        let open = from + open;
        let Some(close) = line[open + 2..].find("]]") else {
            break;
        };
        let close = open + 2 + close;
        let inner = &line[open + 2..close];
        let (target, label) = match inner.split_once('|') {
            Some((t, l)) => (t.trim_end_matches('\\'), l),
            None => (inner, inner),
        };
        let target = target.split('#').next().unwrap_or(target).trim();
        // `[[#Section]]` is a link inside the same note. Show the section name.
        let label = if target.is_empty() { label.trim_start_matches('#') } else { label };
        out.push(WikiLink {
            target: target.to_string(),
            label: label.trim().to_string(),
            range: start + open..start + close + 2,
        });
        from = close + 2;
    }
}

/// Splits a table row on `|`, but not on a `|` inside `[[ ]]`.
fn cells(row: &str) -> Vec<String> {
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    let mut cells = vec![String::new()];
    let mut depth = 0usize;
    for c in row.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                cells.push(String::new());
                continue;
            }
            _ => {}
        }
        cells.last_mut().expect("never empty").push(c);
    }
    cells.iter().map(|c| c.trim().to_string()).collect()
}

fn is_rule(cells: &[String]) -> bool {
    !cells.is_empty() && cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| matches!(c, '-' | ':' | ' ')))
}

/// The targets of all wiki links in a cell or field value.
pub fn targets(value: &str) -> Vec<String> {
    let mut links = Vec::new();
    wiki_links(value, 0, &mut links);
    links.into_iter().map(|l| l.target).collect()
}

/// How many words a note has, without its header and its marks.
pub fn words(text: &str) -> usize {
    crate::front::body(text).split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

/// The part of a line around a word, for a list of results. `word` is in lower
/// case. The cut ends are marked.
pub fn excerpt(line: &str, word: &str, width: usize) -> String {
    let text = plain(line.trim().trim_start_matches(['-', '#', '|', '>', ' ']).trim_end_matches(['|', ' '])).replace("**", "").replace('|', "·");
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= width {
        return text;
    }
    let low: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let want: Vec<char> = word.chars().collect();
    let at = if want.is_empty() { 0 } else { low.windows(want.len()).position(|w| w == want).unwrap_or(0) };
    // A third of the room goes before the word, and the cut is between words.
    let mut from = at.saturating_sub(width / 3);
    while from > 0 && from < at && !chars[from - 1].is_whitespace() {
        from += 1;
    }
    let to = (from + width).min(chars.len());
    let body: String = chars[from..to].iter().collect();
    format!("{}{}{}", if from > 0 { "…" } else { "" }, body.trim(), if to < chars.len() { "…" } else { "" })
}

/// A cell with its link brackets removed.
pub fn plain(value: &str) -> String {
    let mut links = Vec::new();
    wiki_links(value, 0, &mut links);
    let mut out = String::new();
    let mut at = 0;
    for link in links {
        out.push_str(&value[at..link.range.start]);
        out.push_str(&link.label);
        at = link.range.end;
    }
    out.push_str(&value[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_leave_out_the_header_and_the_marks() {
        assert_eq!(words("---\ntags: [a, b]\n---\n# The end\n\n- one — two\n"), 4);
    }

    #[test]
    fn an_excerpt_shows_the_word_it_is_for() {
        assert_eq!(excerpt("| **Home** | [[Pell|the town]] |", "pell", 40), "Home · the town");
        let line = "- She walked for a long time along the wall before the Lantern went out over the harbour";
        let got = excerpt(line, "lantern", 36);
        assert!(got.starts_with('…') && got.ends_with('…') && got.contains("Lantern"), "{got}");
        assert_eq!(excerpt(line, "zzz", 10), "She walked…");
    }
}
