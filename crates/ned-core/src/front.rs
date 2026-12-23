//! The YAML header of a note: the lines between two `---` marks at the top.

use crate::md::Field;
use yaml_rust2::{Yaml, YamlLoader};

/// The YAML text and the byte where the note body starts.
pub fn split(text: &str) -> Option<(&str, usize)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut at = first.len();
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            return Some((&text[first.len()..at], at + line.len()));
        }
        at += line.len();
    }
    None
}

/// The note without its header.
pub fn body(text: &str) -> &str {
    split(text).map_or(text, |(_, at)| &text[at..])
}

fn scalar(value: &Yaml) -> String {
    match value {
        Yaml::String(s) => s.trim().replace('\n', " "),
        Yaml::Integer(n) => n.to_string(),
        Yaml::Real(n) => n.clone(),
        Yaml::Boolean(b) => b.to_string(),
        // `[[Name]]` with no quotes is a list in a list to YAML.
        Yaml::Array(list) => match list.as_slice() {
            [Yaml::Array(inner)] if inner.len() == 1 => format!("[[{}]]", scalar(&inner[0])),
            _ => list.iter().map(scalar).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
        },
        Yaml::Hash(map) => map.iter().map(|(k, v)| format!("{}: {}", scalar(k), scalar(v))).collect::<Vec<_>>().join("; "),
        _ => String::new(),
    }
}

/// The top keys of the header as fields. A header that is not valid YAML has
/// none, and is then only hidden.
pub fn fields(yaml: &str) -> Vec<Field> {
    let Ok(docs) = YamlLoader::load_from_str(yaml) else { return Vec::new() };
    let Some(Yaml::Hash(map)) = docs.first() else { return Vec::new() };
    map.iter()
        .map(|(key, value)| {
            let key = scalar(key);
            // Line 1 is the opening mark.
            let line = yaml.lines().position(|l| l.trim_start_matches(['"', '\'']).starts_with(&key)).map_or(1, |i| i + 2);
            Field { key, value: scalar(value), line }
        })
        .collect()
}

fn key_of(line: &str) -> Option<&str> {
    if line.starts_with([' ', '\t', '-', '#']) {
        return None;
    }
    line.split_once(':').map(|(k, _)| k.trim().trim_matches(['"', '\'']))
}

/// The top entries of a header, each with all its lines.
fn entries(yaml: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in yaml.split_inclusive('\n') {
        match (key_of(line), out.last_mut()) {
            (Some(key), _) => out.push((key.to_lowercase(), line.to_string())),
            (None, Some(last)) => last.1.push_str(line),
            (None, None) => out.push((String::new(), line.to_string())),
        }
    }
    out
}

fn quoted(tag: &str) -> String {
    if tag.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')) {
        tag.to_string()
    } else {
        format!("\"{}\"", tag.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// The note with these tags in its header. `None` when it has no header.
pub fn with_tags(text: &str, tags: &[String]) -> Option<String> {
    let (yaml, at) = split(text)?;
    let mut parts = entries(yaml);
    let line = (!tags.is_empty()).then(|| format!("tags: [{}]\n", tags.iter().map(|t| quoted(t)).collect::<Vec<_>>().join(", ")));
    match (parts.iter().position(|p| p.0 == "tags"), line) {
        (Some(i), Some(line)) => parts[i].1 = line,
        (Some(i), None) => {
            parts.remove(i);
        }
        (None, Some(line)) => parts.push(("tags".into(), line)),
        (None, None) => {}
    }
    let header: String = parts.into_iter().map(|p| p.1).collect();
    let close = &text[4.min(at) + yaml.len()..at];
    let close = if close.trim().is_empty() { "---\n" } else { close.trim_start_matches(['\r', '\n']) };
    Some(format!("---\n{header}{close}{}", &text[at..]))
}

/// One header from a base and an override. A key in the override wins.
pub(crate) fn merge(base: &str, over: &str) -> String {
    let mut parts = entries(base);
    for (key, lines) in entries(over) {
        match parts.iter_mut().find(|p| p.0 == key) {
            Some(part) => part.1 = lines,
            None => parts.push((key, lines)),
        }
    }
    parts.into_iter().map(|p| p.1).collect()
}
