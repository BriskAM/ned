//! Folding the sections of a note in the reading view.

use std::collections::HashSet;

/// The heading lines of a text, with a key that stays the same while the
/// heading does: its text and how many like it came before.
pub fn headings(text: &str) -> Vec<(usize, u8, String)> {
    let mut out: Vec<(usize, u8, String)> = Vec::new();
    let mut fenced = false;
    for (number, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let level = line.bytes().take_while(|b| *b == b'#').count();
        if fenced || !(1..=6).contains(&level) || !line[level..].starts_with(' ') {
            continue;
        }
        let name = plain_name(line[level..].trim());
        let same = out.iter().filter(|h| h.2.rsplit_once('~').is_some_and(|k| k.0 == name)).count();
        out.push((number, level as u8, format!("{name}~{same}")));
    }
    out
}

/// A heading without its link targets, which change when the world is read.
fn plain_name(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(at) = rest.find("](") {
        out.push_str(&rest[..at]);
        rest = rest[at..].find(')').map_or("", |end| &rest[at + end + 1..]);
    }
    out.push_str(rest);
    out.replace('[', "")
}

/// The byte where heading number `n` of a text starts.
pub fn heading_at(text: &str, n: usize) -> Option<usize> {
    let line = headings(text).get(n)?.0;
    Some(text.split_inclusive('\n').take(line).map(str::len).sum())
}

/// The first heading of level 1 is the title, and it does not fold.
pub fn foldable(headings: &[(usize, u8, String)]) -> impl Iterator<Item = &(usize, u8, String)> {
    let title = headings.first().is_some_and(|h| h.1 == 1);
    headings.iter().skip(usize::from(title))
}

/// The text with a fold mark on each heading, and without the folded
/// sections. `mark` makes the mark from the key and whether it is closed.
pub fn apply(text: &str, folded: &HashSet<String>, mark: impl Fn(&str, bool) -> String) -> String {
    let heads = headings(text);
    let mut out = String::with_capacity(text.len());
    let mut next = 0;
    let title = usize::from(heads.first().is_some_and(|h| h.1 == 1));
    let mut hidden: Option<u8> = None;
    for (number, line) in text.split_inclusive('\n').enumerate() {
        let head = heads.get(next).filter(|h| h.0 == number);
        if let Some((_, level, key)) = head {
            next += 1;
            if hidden.is_some_and(|h| *level <= h) {
                hidden = None;
            }
            if hidden.is_none() {
                let closed = folded.contains(key);
                let end = line.trim_end_matches(['\n', '\r']);
                let (hashes, name) = end.split_at(*level as usize);
                if next <= title {
                    out.push_str(line);
                } else {
                    out.push_str(&format!("{hashes} {} {}{}", mark(key, closed), name.trim(), &line[end.len()..]));
                }
                if closed {
                    hidden = Some(*level);
                    out.push('\n');
                }
            }
            continue;
        }
        if hidden.is_none() {
            out.push_str(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_has_a_place() {
        let text = "é\n# A\n```\n# no\n```\n## B\n";
        assert_eq!(heading_at(text, 1).map(|at| &text[at..]), Some("## B\n"));
        assert_eq!(heading_at(text, 2), None);
    }

    #[test]
    fn a_folded_section_hides_its_parts_only() {
        let text = "# A\n\n## B\nb\n### C\nc\n```\n## no\n```\n## D\nd\n## B\nagain\n";
        let folded = HashSet::from(["B~0".to_string()]);
        let out = apply(text, &folded, |_, closed| if closed { ">".into() } else { "v".into() });
        assert_eq!(out, "# A\n\n## > B\n\n## v D\nd\n## v B\nagain\n");
    }
}
