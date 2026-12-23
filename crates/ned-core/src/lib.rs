//! The model behind ned. No GUI code lives here, so the app and the `ned`
//! command give the same answers.

pub mod assets;
pub mod dock;
pub mod fold;
pub mod force;
pub mod front;
pub mod git;
pub mod history;
pub mod knowledge;
pub mod looks;
pub mod lanes;
pub mod md;
pub mod names;
pub mod templates;
pub mod time;
pub mod travel;
mod checks;
mod group;
mod export;
pub mod map;
mod rename;
mod view;

pub use checks::Check;
pub use rename::Rename;
pub use view::{Change, Reveal, Rules, View};
pub use group::{COLOURS, GroupBy, Resident, tags_in, with_tags};

use anyhow::{Context as _, Result};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};

pub type Id = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Chapter,
    Person,
    Place,
    Object,
    Lore,
    Plan,
    Event,
    Map,
    Reference,
    Note,
}

impl Kind {
    pub fn from_folder(folder: &str) -> Kind {
        match folder.to_ascii_lowercase().as_str() {
            "characters" | "people" | "cast" => Kind::Person,
            "places" | "locations" => Kind::Place,
            "objects" | "items" | "entities" => Kind::Object,
            "lore" | "history" | "systems" | "societies" => Kind::Lore,
            "plans" | "plots" | "arcs" | "planning" | "threads" => Kind::Plan,
            "continuity" | "rules" => Kind::Reference,
            "events" | "timeline" => Kind::Event,
            "maps" => Kind::Map,
            "reference" => Kind::Reference,
            "manuscript" | "drafts" | "chapters" => Kind::Chapter,
            _ => Kind::Note,
        }
    }

    /// The kind that the `type` of a note header names.
    pub fn from_type(word: &str) -> Kind {
        match word.trim().to_ascii_lowercase().as_str() {
            "person" | "character" => Kind::Person,
            "place" | "location" => Kind::Place,
            "object" | "item" => Kind::Object,
            "lore" => Kind::Lore,
            "plan" | "plot" => Kind::Plan,
            "chapter" => Kind::Chapter,
            "map" => Kind::Map,
            "reference" => Kind::Reference,
            _ => Kind::Note,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Chapter => "Chapters",
            Kind::Person => "Characters",
            Kind::Place => "Places",
            Kind::Object => "Objects",
            Kind::Lore => "Lore",
            Kind::Plan => "Arcs and plans",
            Kind::Event => "Events",
            Kind::Map => "Maps",
            Kind::Reference => "Reference",
            Kind::Note => "Notes",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Note {
    pub id: Id,
    pub path: PathBuf,
    pub title: String,
    pub kind: Kind,
    pub text: String,
    pub parsed: md::Parsed,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
    /// The override file, when an alternate changes this note.
    pub from_alternate: Option<PathBuf>,
    pub companions: Vec<Companion>,
    /// A place that only a travel table names. It has no file.
    pub generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub to: Id,
    /// Why the two notes are joined, such as `Home` or `link`.
    pub label: String,
}

pub use assets::{Asset, Media};

/// A file of side notes, such as `Name — Non-Canon.md`. It is shown with its
/// note and is never part of canon.
#[derive(Debug, Clone)]
pub struct Companion {
    pub path: PathBuf,
    /// The word after the dash, such as `Non-Canon`.
    pub label: String,
    pub text: String,
}

pub struct World {
    /// Pictures, sound and video, each with its note if one is known.
    pub assets: Vec<Asset>,
    /// The folder that was opened.
    pub root: PathBuf,
    pub notes: Vec<Note>,
    by_name: HashMap<String, Id>,
    out: Vec<Vec<Edge>>,
    back: Vec<Vec<Edge>>,
    /// Name mentions in each note.
    pub mentions: Vec<Vec<names::Mention>>,
    // Tables and results that are read once, when the world opens.
    pub routes: Vec<travel::Route>,
    pub modes: Vec<travel::Mode>,
    pub scenes: Vec<travel::Scene>,
    pub events: Vec<travel::Event>,
    pub checks: Vec<Check>,
    /// Facts that change as the story goes.
    pub changes: Vec<Change>,
    /// Tag names and their colour names, from the `Tag | Colour` tables.
    pub tag_colours: Vec<(String, String)>,
    /// The text of each note in small letters, for search.
    pub lower: Vec<String>,
    /// For each chapter, the notes its text names. For each note, the chapters
    /// that name it.
    named: Vec<Vec<Id>>,
    pub rules: Rules,
    /// Icons, colours and tags from `.ned/looks.md`, by path.
    pub looks: BTreeMap<String, looks::Look>,
    /// The tag guide of the project.
    pub guide: Vec<looks::TagRule>,
    /// Which timeline and which point of the story this is.
    pub view: View,
    pub alternates: Vec<String>,
}

impl World {
    /// The full canon.
    pub fn open(root: &Path) -> Result<World> {
        World::open_view(root, &View::default())
    }

    pub fn open_view(root: &Path, view: &View) -> Result<World> {
        let root = root.canonicalize().with_context(|| format!("cannot open {}", root.display()))?;
        let rules = view::Rules::of(&root);
        let mut sources = view::sources(&root, &rules, view.alternate.as_deref())?;
        if let Some(chapter) = &view.as_of {
            let full = World::build(root.clone(), rules.clone(), view.clone(), sources);
            sources = full.reader_sources(chapter)?;
        }
        Ok(World::build(root, rules, view.clone(), sources))
    }

    fn build(root: PathBuf, rules: view::Rules, view: View, sources: Vec<view::Source>) -> World {
        // Side notes join their note. One with no note stays on its own.
        let titles: std::collections::HashSet<String> = sources.iter().map(|s| s.title.to_lowercase()).collect();
        let (side, sources): (Vec<_>, Vec<_>) = sources.into_iter().partition(|s| {
            companion_of(&rules, &s.title).is_some_and(|(base, _)| titles.contains(&base.to_lowercase()))
        });
        let mut notes = Vec::new();
        for view::Source { path, title, kind, text, from_alternate } in sources {
            let parsed = md::parse(&text);
            // A `type` in the header says the kind, wherever the file is.
            let typed = front::split(&text).and_then(|(yaml, _)| front::fields(yaml).into_iter().find(|f| f.key.eq_ignore_ascii_case("type")));
            let kind = typed.map(|f| Kind::from_type(&f.value)).filter(|k| *k != Kind::Note).unwrap_or(kind);
            let aliases = parsed
                .fields
                .iter()
                .filter(|f| ["Also known as", "Aliases", "Alias"].iter().any(|k| f.key.eq_ignore_ascii_case(k)))
                .flat_map(|f| f.value.split(','))
                .map(|a| a.trim().to_string())
                .filter(|a| !a.is_empty())
                .collect();
            let tags = parsed.fields.iter().filter(|f| f.key.eq_ignore_ascii_case("Tags")).flat_map(|f| group::tags_in(&f.value)).collect();
            notes.push(Note { id: notes.len(), path, title, kind, text, parsed, aliases, tags, from_alternate, companions: Vec::new(), generated: false });
        }
        for name in travel::grid_places(&notes) {
            let from = &name.1;
            let text = format!("# {}\n\nA place in the travel table of [[{from}]].\n", name.0);
            let parsed = md::parse(&text);
            let path = root.join(".ned-places").join(format!("{}.md", name.0));
            notes.push(Note { id: notes.len(), path, title: name.0, kind: Kind::Place, text, parsed, aliases: Vec::new(), tags: Vec::new(), from_alternate: None, companions: Vec::new(), generated: true });
        }

        let mut by_name: HashMap<String, Id> = notes.iter().map(|n| (n.title.to_lowercase(), n.id)).collect();
        // The reader view has no side notes, because they are not in the story.
        if view.as_of.is_none() {
            for source in side {
                let Some((base, label)) = companion_of(&rules, &source.title) else { continue };
                let Some(&id) = by_name.get(&base.to_lowercase()) else { continue };
                notes[id].companions.push(Companion { path: source.path, label, text: source.text });
                // A link to the file of side notes goes to the note.
                by_name.insert(source.title.to_lowercase(), id);
            }
        }
        let mut world = World {
            assets: Vec::new(),
            root,
            notes,
            by_name,
            out: Vec::new(),
            back: Vec::new(),
            mentions: Vec::new(),
            routes: Vec::new(),
            modes: Vec::new(),
            scenes: Vec::new(),
            events: Vec::new(),
            checks: Vec::new(),
            changes: Vec::new(),
            tag_colours: Vec::new(),
            looks: Default::default(),
            guide: Vec::new(),
            lower: Vec::new(),
            named: Vec::new(),
            alternates: Vec::new(),
            rules,
            view,
        };
        world.alternates = view::alternates(&world.root, &world.rules);
        world.lower = world.notes.iter().map(|n| n.companions.iter().fold(n.text.to_lowercase(), |all, c| all + &c.text.to_lowercase())).collect();
        world.link();
        world.routes = travel::routes(&world);
        world.modes = travel::modes(&world);
        world.scenes = travel::scenes(&world);
        world.events = travel::events(&world);
        world.changes = view::changes(&world);
        world.tag_colours = group::tag_table(&world);
        world.looks = looks::parse_looks(&std::fs::read_to_string(world.root.join(looks::LOOKS)).unwrap_or_default());
        world.guide = looks::parse_guide(&std::fs::read_to_string(world.root.join(looks::GUIDE)).unwrap_or_default());
        // The guide goes first, so it wins over a tag table in the world.
        let guided: Vec<(String, String)> = world.guide.iter().filter(|r| !r.colour.is_empty()).map(|r| (r.tag.clone(), r.colour.clone())).collect();
        world.tag_colours.splice(0..0, guided);
        world.mentions = names::find_all(&world);
        if world.view.as_of.is_none() {
            world.assets = assets::find(&world);
        }
        world.named = vec![Vec::new(); world.notes.len()];
        for chapter in 0..world.notes.len() {
            if world.notes[chapter].kind != Kind::Chapter {
                continue;
            }
            let mut ids: Vec<Id> = world.mentions[chapter].iter().filter_map(|m| m.candidates.first().copied()).collect();
            ids.sort_unstable();
            ids.dedup();
            for &id in &ids {
                world.named[id].push(chapter);
            }
            world.named[chapter] = ids;
        }
        // The reader view leaves out facts on purpose, so it has no checks.
        if world.view.as_of.is_none() {
            world.checks = world.find_checks();
        }
        world
    }

    fn link(&mut self) {
        let mut out: Vec<Vec<Edge>> = vec![Vec::new(); self.notes.len()];
        for note in &self.notes {
            let fields: HashMap<usize, &str> = note.parsed.fields.iter().map(|f| (f.line, f.key.as_str())).collect();
            for link in &note.parsed.links {
                let Some(to) = self.find(&link.target) else {
                    continue;
                };
                if to == note.id {
                    continue;
                }
                let line = note.text[..link.range.start].matches('\n').count() + 1;
                let label = fields.get(&line).map_or("link", |k| *k).to_string();
                let edges = &mut out[note.id];
                match edges.iter_mut().find(|e| e.to == to) {
                    Some(e) if e.label == "link" => e.label = label,
                    Some(_) => {}
                    None => edges.push(Edge { to, label }),
                }
            }
        }
        let mut back: Vec<Vec<Edge>> = vec![Vec::new(); self.notes.len()];
        for (from, edges) in out.iter().enumerate() {
            for e in edges {
                back[e.to].push(Edge { to: from, label: e.label.clone() });
            }
        }
        self.out = out;
        self.back = back;
    }

    pub fn note(&self, id: Id) -> &Note {
        &self.notes[id]
    }

    /// Finds a note by title, `folder/title`, or another name.
    pub fn find(&self, name: &str) -> Option<Id> {
        let last = name.rsplit('/').next().unwrap_or(name).to_lowercase();
        self.by_name.get(&last).copied().or_else(|| {
            self.notes
                .iter()
                .find(|n| n.aliases.iter().any(|a| a.eq_ignore_ascii_case(name)))
                .map(|n| n.id)
        })
    }

    pub fn find_path(&self, path: &Path) -> Option<Id> {
        self.notes.iter().find(|n| n.path == path).map(|n| n.id)
    }

    pub fn links_from(&self, id: Id) -> &[Edge] {
        &self.out[id]
    }

    pub fn links_to(&self, id: Id) -> &[Edge] {
        &self.back[id]
    }

    /// Every note joined to this one in either direction, once each.
    pub fn neighbors(&self, id: Id) -> Vec<Edge> {
        let mut all = self.out[id].clone();
        // A chapter has no metadata, so the names in its text are its links.
        let label = if self.notes[id].kind == Kind::Chapter { "named" } else { "names it" };
        let mut seen: std::collections::HashSet<Id> = all.iter().map(|e| e.to).collect();
        seen.insert(id);
        all.extend(self.named[id].iter().filter(|to| seen.insert(**to)).map(|&to| Edge { to, label: label.into() }));
        all.extend(self.back[id].iter().filter(|e| seen.insert(e.to)).cloned());
        all.sort_by(|a, b| (self.notes[a.to].kind, &self.notes[a.to].title).cmp(&(self.notes[b.to].kind, &self.notes[b.to].title)));
        all
    }

    pub fn by_kind(&self) -> BTreeMap<Kind, Vec<Id>> {
        let mut map: BTreeMap<Kind, Vec<Id>> = BTreeMap::new();
        for n in &self.notes {
            map.entry(n.kind).or_default().push(n.id);
        }
        map
    }

    /// Chapters whose text names this note.
    pub fn seen_in(&self, id: Id) -> &[Id] {
        if self.notes[id].kind == Kind::Chapter { &[] } else { &self.named[id] }
    }

    /// The note text with wiki links and name mentions turned into `ned:` links.
    /// Any text with its wiki links as `ned:` links, or plain where no note has
    /// the name.
    pub fn linked_text(&self, text: &str) -> String {
        let mut out = String::new();
        let mut at = 0;
        for link in md::parse(text).links {
            out.push_str(&text[at..link.range.start]);
            match self.find(&link.target) {
                Some(to) => out.push_str(&format!("[{}](ned:{to})", link.label)),
                None => out.push_str(&link.label),
            }
            at = link.range.end;
        }
        out.push_str(&text[at..]);
        out
    }

    pub fn linked_markdown(&self, id: Id) -> String {
        let note = &self.notes[id];
        let mut spans: Vec<(Range<usize>, String)> = note
            .parsed
            .links
            .iter()
            .map(|l| {
                let url = match if l.target.is_empty() { Some(id) } else { self.find(&l.target) } {
                    Some(to) => format!("ned:{to}"),
                    None => "ned:missing".to_string(),
                };
                (l.range.clone(), format!("[{}]({url})", l.label))
            })
            .collect();
        for m in &self.mentions[id] {
            let Some(to) = m.candidates.first() else { continue };
            if *to != id {
                spans.push((m.range.clone(), format!("[{}](ned:{to})", &note.text[m.range.clone()])));
            }
        }
        // The reading view shows tags as chips, so their line is left out.
        let mut at = 0;
        for line in note.text.split_inclusive('\n') {
            if line.to_ascii_lowercase().starts_with("- tags:") {
                spans.push((at..at + line.len(), String::new()));
            }
            at += line.len();
        }
        for (range, replacement) in &mut spans {
            let line = note.text[..range.start].rfind('\n').map_or(0, |i| i + 1);
            if note.text[line..range.start].matches('`').count() % 2 == 0 {
                continue;
            }
            // Inside code a link cannot work. Take the ticks away when the
            // link is all they hold, and else leave the plain words.
            if note.text[..range.start].ends_with('`') && note.text[range.end..].starts_with('`') {
                *range = range.start - 1..range.end + 1;
            } else if let Some(words) = replacement.strip_prefix('[').and_then(|r| r.split("](").next()) {
                *replacement = words.to_string();
            }
        }
        spans.sort_by_key(|s| s.0.start);
        let mut out = String::with_capacity(note.text.len() * 2);
        // The header is shown as a table of properties, not as its source.
        let header = front::split(&note.text).map_or(0, |(_, at)| at);
        let mut at = header;
        for (range, replacement) in spans {
            if range.start < at {
                continue;
            }
            out.push_str(&note.text[at..range.start]);
            out.push_str(&replacement);
            at = range.end;
        }
        out.push_str(&note.text[at..]);
        if header > 0 {
            let table = self.properties(&note.text);
            // Under the title, when the note starts with one.
            let start = out.len() - out.trim_start().len();
            let at = if out[start..].starts_with("# ") { out[start..].find('\n').map_or(out.len(), |i| start + i + 1) } else { 0 };
            out.insert_str(at, &table);
        }
        out
    }

    /// The header of a note as a Markdown table with working links.
    pub fn properties(&self, text: &str) -> String {
        let Some((yaml, _)) = front::split(text) else { return String::new() };
        let mut rows = String::new();
        for field in front::fields(yaml) {
            if field.key.eq_ignore_ascii_case("tags") || field.value.is_empty() {
                continue;
            }
            rows.push_str(&format!("| {} | {} |\n", field.key.replace('|', "\\|"), self.linked_text(&field.value.replace('|', "\\|"))));
        }
        if rows.is_empty() { rows } else { format!("\n| Property | Value |\n|---|---|\n{rows}\n") }
    }
}

/// `Ilsabet Dray — Non-Canon` as the note name and the label.
pub(crate) fn companion_of(rules: &view::Rules, title: &str) -> Option<(String, String)> {
    let (base, label) = title.rsplit_once(" — ")?;
    rules.note_suffixes.iter().any(|s| s.eq_ignore_ascii_case(label)).then(|| (base.to_string(), label.to_string()))
}

impl World {
    /// Adds one line to the side notes of a note, and makes the file if needed.
    pub fn add_note(&self, id: Id, line: &str) -> std::io::Result<PathBuf> {
        let note = self.note(id);
        let own = note.companions.iter().find(|c| c.label.eq_ignore_ascii_case("Notes"));
        let path = own.map_or_else(|| self.root.join("notes").join(format!("{} — Notes.md", note.title)), |c| c.path.clone());
        std::fs::create_dir_all(path.parent().unwrap_or(&self.root))?;
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("- {}\n", line.trim()));
        std::fs::write(&path, text)?;
        Ok(path)
    }
}
