//! Finds the names of notes in plain prose.

use crate::{Id, Kind, World};
use aho_corasick::{AhoCorasick, MatchKind};
use std::collections::HashMap;
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct Mention {
    pub range: Range<usize>,
    /// The best candidate is first.
    pub candidates: Vec<Id>,
    /// Why the first candidate won, when there was more than one.
    pub reason: Option<&'static str>,
}

/// Kinds whose names are worth finding in prose.
fn has_names(kind: Kind) -> bool {
    matches!(kind, Kind::Person | Kind::Place | Kind::Object | Kind::Lore | Kind::Event)
}

pub fn find_all(world: &World) -> Vec<Vec<Mention>> {
    let mut names: HashMap<String, Vec<Id>> = HashMap::new();
    let mut add = |name: &str, id: Id| {
        if name.chars().count() < 3 {
            return;
        }
        // A leading "the" can be small or capital. All other capitals count.
        let forms = match name.strip_prefix("The ").or_else(|| name.strip_prefix("the ")) {
            Some(rest) => vec![format!("The {rest}"), format!("the {rest}")],
            None => vec![name.to_string()],
        };
        for form in forms {
            let ids = names.entry(form).or_default();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    };
    for note in world.notes.iter().filter(|n| has_names(n.kind)) {
        add(&note.title, note.id);
        for alias in &note.aliases {
            add(alias, note.id);
        }
        // A person is also known by each part of the name.
        if note.kind == Kind::Person && note.title.contains(' ') {
            for part in note.title.split(' ').filter(|p| p.starts_with(char::is_uppercase)) {
                add(part, note.id);
            }
        }
    }

    let patterns: Vec<&String> = names.keys().collect();
    let Ok(matcher) = AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(&patterns) else {
        return vec![Vec::new(); world.notes.len()];
    };

    world
        .notes
        .iter()
        .map(|note| {
            let text = &note.text;
            let title_end = if text.starts_with("# ") { text.find('\n').unwrap_or(0) } else { 0 };
            let mut found: Vec<Mention> = matcher
                .find_iter(text)
                .filter(|m| m.start() >= title_end)
                .filter(|m| {
                    let before = text[..m.start()].chars().next_back();
                    let after = text[m.end()..].chars().next();
                    !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
                })
                .filter(|m| !note.parsed.links.iter().any(|l| m.start() < l.range.end && l.range.start < m.end()))
                .filter(|m| !is_field_key(text, m.range()))
                .map(|m| Mention {
                    range: m.range(),
                    candidates: names[patterns[m.pattern().as_usize()]].clone(),
                    reason: None,
                })
                .collect();
            settle(world, note.id, &mut found);
            found
        })
        .collect()
}

/// The label of a fact, as in `| **Home** |` or `- Home:`, is not a name.
fn is_field_key(text: &str, range: Range<usize>) -> bool {
    let start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let before = text[start..range.start].trim_start();
    let after = &text[range.end..];
    match before {
        "| **" | "- **" => after.starts_with("**") || after.starts_with(":**"),
        "- " => after.starts_with(':'),
        _ => false,
    }
}

/// Orders the candidates of an ambiguous name, and records why.
fn settle(world: &World, id: Id, mentions: &mut [Mention]) {
    let note = world.note(id);
    if note.kind != Kind::Chapter {
        return;
    }
    // People listed by the scene table for each scene of this chapter.
    let rows: Vec<&crate::travel::Scene> = world.scenes.iter().filter(|s| s.chapter == Some(id)).collect();
    let breaks: Vec<usize> = note.text.match_indices("\n---").map(|(i, _)| i).collect();

    for i in 0..mentions.len() {
        if mentions[i].candidates.len() < 2 {
            continue;
        }
        let scene = breaks.iter().filter(|b| **b < mentions[i].range.start).count();
        let listed: Vec<Id> = rows
            .get(scene)
            .map(|row| mentions[i].candidates.iter().copied().filter(|c| row.people.contains(c)).collect())
            .unwrap_or_default();
        let winner = if listed.len() == 1 {
            Some((listed[0], "the scene plan lists only this one"))
        } else {
            let scene_start = if scene == 0 { 0 } else { breaks[scene - 1] };
            let earlier: Vec<Id> = mentions[..i]
                .iter()
                .filter(|m| m.range.start >= scene_start && m.candidates.len() == 1)
                .map(|m| m.candidates[0])
                .filter(|c| mentions[i].candidates.contains(c))
                .collect();
            earlier.last().map(|c| (*c, "named in full earlier in this scene"))
        };
        if let Some((winner, reason)) = winner {
            mentions[i].candidates.sort_by_key(|c| *c != winner);
            mentions[i].reason = Some(reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fact_labels_are_not_names() {
        for (text, key) in [("| **Home** | here |", true), ("- **Home:** here", true), ("- Home: here", true), ("They went Home.", false), ("| Home | x |", false)] {
            let at = text.find("Home").unwrap();
            assert_eq!(is_field_key(text, at..at + 4), key, "{text}");
        }
    }
}
