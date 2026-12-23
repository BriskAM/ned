//! The icons, colours and tags that you give to things, and the tag guide of a
//! project. Both are Markdown tables in `.ned`, so they travel with the world
//! and can be changed by hand.

use crate::{Id, Kind, World, group, md};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const LOOKS: &str = ".ned/looks.md";
pub const GUIDE: &str = ".ned/tags.md";

/// What a new tag guide holds.
const GUIDE_START: &str = "# Tag guide\n\nThe tags of this project. `Group` puts tags together in filters and in the tag list.\n`For` names the kinds a tag is for, such as `Characters, Places`. Empty means all.\n\n| Tag | Colour | Group | For | Meaning |\n|---|---|---|---|---|\n";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    /// The file name of an icon, such as `crown`.
    pub icon: Option<String>,
    pub colour: Option<String>,
    /// Tags of a file that cannot hold its own, such as a picture.
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagRule {
    pub tag: String,
    pub colour: String,
    pub group: String,
    /// Empty for every kind.
    pub kinds: Vec<Kind>,
    pub meaning: String,
}

impl TagRule {
    pub fn suits(&self, kind: Option<Kind>) -> bool {
        self.kinds.is_empty() || kind.is_some_and(|k| self.kinds.contains(&k))
    }
}

/// The cells of each row of the first table that has the first of these columns.
fn rows<const N: usize>(text: &str, columns: [&str; N]) -> Vec<[String; N]> {
    let parsed = md::parse(text);
    let Some(table) = parsed.tables.iter().find(|t| t.column(columns[0]).is_some()) else { return Vec::new() };
    let at = columns.map(|c| table.column(c));
    table.rows.iter().map(|(_, row)| at.map(|i| i.and_then(|i| row.get(i)).map(|c| c.trim().to_string()).unwrap_or_default())).collect()
}

fn some(text: String) -> Option<String> {
    Some(text).filter(|t| !t.is_empty())
}

pub fn parse_looks(text: &str) -> BTreeMap<String, Look> {
    rows(text, ["Item", "Icon", "Colour", "Tags"])
        .into_iter()
        .filter(|r| !r[0].is_empty())
        .map(|[item, icon, colour, tags]| (item, Look { icon: some(icon), colour: some(colour), tags: group::tags_in(&tags) }))
        .collect()
}

pub fn parse_guide(text: &str) -> Vec<TagRule> {
    rows(text, ["Tag", "Colour", "Group", "For", "Meaning"])
        .into_iter()
        .filter(|r| !r[0].is_empty())
        .map(|[tag, colour, group, kinds, meaning]| {
            let kinds = kinds.split(',').filter_map(|word| kind_of(word.trim())).collect();
            TagRule { tag: tag.to_lowercase(), colour: colour.to_lowercase(), group, kinds, meaning }
        })
        .collect()
}

/// A kind by its heading or its single word.
fn kind_of(word: &str) -> Option<Kind> {
    let all = [Kind::Chapter, Kind::Person, Kind::Place, Kind::Object, Kind::Lore, Kind::Plan, Kind::Event, Kind::Map, Kind::Reference, Kind::Note];
    all.into_iter().find(|k| k.title().eq_ignore_ascii_case(word)).or_else(|| Some(Kind::from_type(word)).filter(|k| *k != Kind::Note))
}

fn looks_text(looks: &BTreeMap<String, Look>) -> String {
    let mut out = "# Looks\n\nThe icons, colours and tags that are set in ned. `Item` is a path in this folder.\n\n| Item | Icon | Colour | Tags |\n|---|---|---|---|\n".to_string();
    for (item, look) in looks {
        let cell = |text: &str| text.replace('|', "\\|");
        out += &format!("| {} | {} | {} | {} |\n", cell(item), look.icon.as_deref().unwrap_or(""), look.colour.as_deref().unwrap_or(""), cell(&look.tags.join(", ")));
    }
    out
}

fn read_looks(root: &Path) -> BTreeMap<String, Look> {
    parse_looks(&std::fs::read_to_string(root.join(LOOKS)).unwrap_or_default())
}

fn write_looks(root: &Path, looks: &BTreeMap<String, Look>) -> std::io::Result<()> {
    std::fs::create_dir_all(root.join(".ned"))?;
    std::fs::write(root.join(LOOKS), looks_text(looks))
}

/// Keeps the look of one item. An empty look takes its row away.
pub fn set(root: &Path, item: &str, look: Look) -> std::io::Result<()> {
    let mut looks = read_looks(root);
    if look == Look::default() {
        looks.remove(item);
    } else {
        looks.insert(item.to_string(), look);
    }
    write_looks(root, &looks)
}

/// Carries the looks along when a file or folder gets a new name.
pub fn moved(root: &Path, from: &str, to: &str) -> std::io::Result<()> {
    let looks = read_looks(root);
    let inside = format!("{from}/");
    if !looks.keys().any(|k| k == from || k.starts_with(&inside)) {
        return Ok(());
    }
    let looks = looks
        .into_iter()
        .map(|(k, v)| match k.strip_prefix(&inside) {
            Some(rest) => (format!("{to}/{rest}"), v),
            None if k == from => (to.to_string(), v),
            None => (k, v),
        })
        .collect();
    write_looks(root, &looks)
}

/// Makes the tag guide if there is none.
pub fn start_guide(root: &Path) -> std::io::Result<()> {
    if root.join(GUIDE).exists() {
        return Ok(());
    }
    std::fs::create_dir_all(root.join(".ned"))?;
    std::fs::write(root.join(GUIDE), GUIDE_START)
}

/// One thing to filter by, and each of its values with the number of notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facet {
    pub name: String,
    pub values: Vec<(String, usize)>,
}

/// Fields that are different for nearly every note, or are no use to filter by.
const NOT_FACETS: [&str; 5] = ["tags", "also known as", "aliases", "alias", "type"];
const LONGEST: usize = 40;

impl World {
    /// The path of a file inside the world, as `.ned` names it.
    pub fn item(&self, path: &Path) -> String {
        path.strip_prefix(&self.root).unwrap_or(path).to_string_lossy().into_owned()
    }

    pub fn look(&self, id: Id) -> Option<&Look> {
        self.looks.get(&self.item(&self.note(id).path))
    }

    /// The values of one facet that a note has.
    pub fn facet_values(&self, id: Id, facet: &str) -> Vec<String> {
        let note = self.note(id);
        if facet == "Colour" {
            return self.look(id).and_then(|l| l.colour.clone()).into_iter().collect();
        }
        if let Some(field) = facet.strip_prefix("field:") {
            return note
                .parsed
                .fields
                .iter()
                .filter(|f| f.key.eq_ignore_ascii_case(field))
                .flat_map(|f| md::plain(&f.value).split(',').map(|v| v.trim().to_string()).collect::<Vec<_>>())
                .filter(|v| !v.is_empty() && v.len() <= LONGEST)
                .collect();
        }
        note.tags.iter().filter(|t| self.tag_group(t) == facet).cloned().collect()
    }

    /// The group of a tag in the guide, or `Tags`.
    pub fn tag_group(&self, tag: &str) -> &str {
        self.guide.iter().find(|r| r.tag == tag).map(|r| r.group.as_str()).filter(|g| !g.is_empty()).unwrap_or("Tags")
    }

    /// What the notes of one kind can be filtered by: their tag groups, then
    /// their fields, then their colours.
    pub fn facets(&self, kind: Kind) -> Vec<Facet> {
        let ids: Vec<Id> = self.notes.iter().filter(|n| n.kind == kind).map(|n| n.id).collect();
        let mut names: BTreeSet<String> = ids.iter().flat_map(|&id| self.note(id).tags.iter().map(|t| self.tag_group(t).to_string())).collect();
        let mut out: Vec<String> = std::mem::take(&mut names).into_iter().collect();
        let mut fields: Vec<(String, usize)> = Vec::new();
        for &id in &ids {
            let mut seen = BTreeSet::new();
            for field in &self.note(id).parsed.fields {
                let lower = field.key.to_lowercase();
                if NOT_FACETS.contains(&lower.as_str()) || !seen.insert(lower) {
                    continue;
                }
                match fields.iter_mut().find(|f| f.0.eq_ignore_ascii_case(&field.key)) {
                    Some(f) => f.1 += 1,
                    None => fields.push((field.key.clone(), 1)),
                }
            }
        }
        // A field that only one note has tells nothing apart.
        out.extend(fields.into_iter().filter(|f| f.1 > 1).map(|f| format!("field:{}", f.0)));
        out.push("Colour".into());
        out.into_iter()
            .filter_map(|name| {
                let mut values: BTreeMap<String, usize> = BTreeMap::new();
                for &id in &ids {
                    for value in self.facet_values(id, &name).into_iter().collect::<BTreeSet<_>>() {
                        *values.entry(value).or_default() += 1;
                    }
                }
                // A field where every note says something else, such as a date
                // of birth, is not worth a filter.
                let apart = name.starts_with("field:") && values.len() > 2 && values.values().all(|&n| n == 1);
                (!values.is_empty() && !apart).then(|| Facet { name, values: values.into_iter().collect() })
            })
            .collect()
    }

    /// Whether a note has one of the chosen values of every chosen facet.
    pub fn passes(&self, id: Id, chosen: &BTreeSet<(String, String)>) -> bool {
        chosen.iter().all(|(facet, _)| {
            let have = self.facet_values(id, facet);
            chosen.iter().any(|(f, v)| f == facet && have.contains(v))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_looks_and_moves_them() {
        let root = std::env::temp_dir().join(format!("ned-looks-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let look = Look { icon: Some("crown".into()), colour: Some("red".into()), tags: vec!["main".into()] };
        set(&root, "people/Ada.md", look.clone()).unwrap();
        moved(&root, "people", "cast").unwrap();
        assert_eq!(read_looks(&root).get("cast/Ada.md"), Some(&look));
        set(&root, "cast/Ada.md", Look::default()).unwrap();
        assert!(read_looks(&root).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_the_tag_guide() {
        let guide = parse_guide("| Tag | Colour | Group | For | Meaning |\n|---|---|---|---|---|\n| Witness | Blue | Role | Characters, place | Saw it |\n");
        assert_eq!(guide[0].tag, "witness");
        assert_eq!(guide[0].kinds, [Kind::Person, Kind::Place]);
        assert!(guide[0].suits(Some(Kind::Place)) && !guide[0].suits(Some(Kind::Object)));
    }
}
