//! Tags, family names, who lives where, and grouping by any of them.

use crate::{Id, Kind, World, md};
use std::collections::BTreeMap;

/// The colour names a tag can have.
pub const COLOURS: [&str; 9] = ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink", "grey"];

/// Fields that say a person is at a place for more than a visit.
const HOMES: [&str; 6] = ["home", "lives", "lives at", "lodges", "lodges at", "works at"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resident {
    pub person: Id,
    /// The field that says so, such as `Home`.
    pub how: String,
    /// The place in the field. It can be a part of the place asked about.
    pub at: Id,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupBy {
    Kind,
    Tag,
    Family,
    /// Any field, such as `Home`.
    Field(String),
}

impl GroupBy {
    pub fn parse(text: &str) -> GroupBy {
        match text.to_ascii_lowercase().as_str() {
            "kind" => GroupBy::Kind,
            "tag" | "tags" => GroupBy::Tag,
            "family" | "lastname" | "surname" => GroupBy::Family,
            _ => GroupBy::Field(text.to_string()),
        }
    }
}

/// Reads the `Tag | Colour` tables.
pub(crate) fn tag_table(world: &World) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some(tag) = table.column("Tag") else { continue };
            let Some(colour) = table.column("Colour").or_else(|| table.column("Color")) else { continue };
            for (_, row) in &table.rows {
                if let (Some(tag), Some(colour)) = (row.get(tag), row.get(colour)) {
                    out.push((tag.to_lowercase(), colour.to_lowercase()));
                }
            }
        }
    }
    out
}

/// The tags in a `Tags:` value: small letters, no `#`, once each.
pub fn tags_in(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in md::plain(value).split(',') {
        let tag = tag.trim().trim_start_matches('#').to_lowercase();
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

/// The text of a note with these tags. Only the `Tags:` line changes.
pub fn with_tags(text: &str, tags: &[String]) -> String {
    let listed_line = crate::front::body(text).lines().any(|l| l.to_ascii_lowercase().starts_with("- tags:"));
    if !listed_line {
        if let Some(out) = crate::front::with_tags(text, tags) {
            return out;
        }
    }
    let fields = md::parse(text).fields;
    // An empty `- Tags:` line from a template counts too.
    let old = text.split_inclusive('\n').position(|l| l.to_ascii_lowercase().starts_with("- tags:"));
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let line = format!("- Tags: {}\n", tags.join(", "));
    if let Some(old) = old {
        if tags.is_empty() {
            lines.remove(old);
        } else {
            lines[old] = line;
        }
        return lines.concat();
    }
    if tags.is_empty() {
        return text.to_string();
    }
    // After the first block of facts, or else under the title.
    let listed = |n: usize| lines.get(n).is_some_and(|l| l.starts_with("- "));
    let first = fields.iter().map(|f| f.line - 1).find(|&n| listed(n));
    let (mut at, gap) = match first {
        Some(mut n) => {
            while listed(n) {
                n += 1;
            }
            (n, false)
        }
        None => (usize::from(lines.first().is_some_and(|l| l.starts_with("# "))), true),
    };
    if gap && at > 0 {
        while lines.get(at).is_some_and(|l| l.trim().is_empty() || l.starts_with("Also known")) {
            at += 1;
        }
    }
    if let Some(before) = at.checked_sub(1).and_then(|n| lines.get_mut(n)) {
        if !before.ends_with('\n') {
            before.push('\n');
        }
    }
    let after_blank = gap && lines.get(at).is_some_and(|l| !l.trim().is_empty());
    lines.insert(at, if after_blank { format!("{line}\n") } else { line });
    lines.concat()
}

impl World {
    /// The colour name of a tag. A tag named after a colour has that colour.
    pub fn tag_colour(&self, tag: &str) -> &str {
        let set = self.tag_colours.iter().find(|t| t.0.eq_ignore_ascii_case(tag)).map(|t| t.1.as_str());
        set.or_else(|| COLOURS.iter().find(|c| c.eq_ignore_ascii_case(tag)).copied()).unwrap_or("grey")
    }

    /// Every tag in use, with the number of notes.
    pub fn all_tags(&self) -> Vec<(String, usize)> {
        let mut out: BTreeMap<&str, usize> = BTreeMap::new();
        for note in &self.notes {
            for tag in &note.tags {
                *out.entry(tag).or_default() += 1;
            }
        }
        out.into_iter().map(|(t, n)| (t.to_string(), n)).collect()
    }

    /// Writes the tags of a note to its file. Open the world again to see them.
    pub fn set_tags(&self, id: Id, tags: &[String]) -> std::io::Result<()> {
        if self.note(id).generated {
            return Err(std::io::Error::other("this place has no file"));
        }
        if !self.view.is_full_canon() {
            return Err(std::io::Error::other("Switch to full canon to change a note."));
        }
        let path = &self.note(id).path;
        let text = std::fs::read_to_string(path)?;
        std::fs::write(path, with_tags(&text, tags))
    }

    /// The `Family` field of a person, or else the last word of the name.
    pub fn family(&self, id: Id) -> Option<String> {
        let note = self.note(id);
        if note.kind != Kind::Person {
            return None;
        }
        if let Some(f) = note.parsed.fields.iter().find(|f| f.key.eq_ignore_ascii_case("Family")) {
            return Some(md::plain(&f.value));
        }
        note.title.rsplit_once(' ').map(|(_, last)| last.to_string())
    }

    fn parent_place(&self, place: Id) -> Option<Id> {
        self.links_from(place).iter().find(|e| e.label.eq_ignore_ascii_case("Part of")).map(|e| e.to)
    }

    fn is_within(&self, mut place: Id, outer: Id) -> bool {
        for _ in 0..8 {
            if place == outer {
                return true;
            }
            match self.parent_place(place) {
                Some(next) => place = next,
                None => break,
            }
        }
        false
    }

    /// The people who live, lodge or work at a place or in a part of it.
    pub fn residents(&self, place: Id) -> Vec<Resident> {
        if self.note(place).kind != Kind::Place {
            return Vec::new();
        }
        let mut out = Vec::new();
        for person in &self.notes {
            if person.kind != Kind::Person {
                continue;
            }
            for e in self.links_from(person.id) {
                if HOMES.iter().any(|h| e.label.eq_ignore_ascii_case(h)) && self.is_within(e.to, place) {
                    out.push(Resident { person: person.id, how: e.label.clone(), at: e.to });
                }
            }
        }
        // One row for each person, and their home before other places.
        let rank = |how: &str| HOMES.iter().position(|h| how.eq_ignore_ascii_case(h));
        out.sort_by(|a, b| (&self.note(a.person).title, rank(&a.how)).cmp(&(&self.note(b.person).title, rank(&b.how))));
        out.dedup_by_key(|r| r.person);
        out
    }

    /// Sorts notes into named groups. A note with two tags is in two groups.
    /// Notes with no value go last.
    pub fn group(&self, ids: &[Id], by: &GroupBy) -> Vec<(String, Vec<Id>)> {
        let mut groups: BTreeMap<(bool, String), Vec<Id>> = BTreeMap::new();
        for &id in ids {
            let note = self.note(id);
            let mut names = match by {
                GroupBy::Kind => vec![note.kind.title().to_string()],
                GroupBy::Tag => note.tags.clone(),
                GroupBy::Family => self.family(id).into_iter().collect(),
                GroupBy::Field(key) => note
                    .parsed
                    .fields
                    .iter()
                    .filter(|f| f.key.eq_ignore_ascii_case(key))
                    .map(|f| md::plain(&f.value))
                    .collect(),
            };
            let none = names.is_empty();
            if none {
                names.push(match by {
                    GroupBy::Tag => "No tag".into(),
                    GroupBy::Family => "No family name".into(),
                    GroupBy::Field(key) => format!("No {key}"),
                    GroupBy::Kind => unreachable!("every note has a kind"),
                });
            }
            for name in names {
                groups.entry((none, name)).or_default().push(id);
            }
        }
        for ids in groups.values_mut() {
            ids.sort_by(|a, b| self.note(*a).title.cmp(&self.note(*b).title));
        }
        groups.into_iter().map(|((_, name), ids)| (name, ids)).collect()
    }
}
