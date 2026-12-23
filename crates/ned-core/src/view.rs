//! Which files make up a world, and which version of it is shown.
//!
//! - `.ned/rules.md` holds the rules. It is hidden, so that the world reads
//!   as plain files to every other program.
//! - An alternate timeline is a folder of overrides, `alts/<name>/`. A note
//!   there changes the facts and sections it has, and keeps the rest.
//! - "As of a chapter" shows only what the reader has seen by then.

use crate::{Id, Kind, World, md};
use anyhow::{Context as _, Result, bail};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// An alternate timeline. `None` is canon.
    pub alternate: Option<String>,
    /// Show only what the reader has seen by the end of this chapter.
    pub as_of: Option<String>,
}

impl View {
    /// Only the full canon view can be changed by ned.
    pub fn is_full_canon(&self) -> bool {
        self.alternate.is_none() && self.as_of.is_none()
    }
}

#[derive(Debug, Clone)]
pub struct Rules {
    pub never_open: Vec<String>,
    pub alternates: String,
    pub checks_off: Vec<String>,
    /// `Name — <suffix>.md` holds side notes of `Name`.
    pub note_suffixes: Vec<String>,
    /// A note enters the reader view only when a scene has it, not on a name.
    pub needs_scene: bool,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules { never_open: vec!["archive".into(), "tools".into(), "templates".into(), "guide".into()], alternates: "alts".into(), checks_off: Vec::new(), note_suffixes: vec!["Non-Canon".into(), "Notes".into()], needs_scene: false }
    }
}

impl Rules {
    /// Reads the `Rule | Value` table of `.ned/rules.md`.
    pub fn of(root: &Path) -> Rules {
        let mut rules = Rules::default();
        let Ok(text) = std::fs::read_to_string(root.join(".ned/rules.md")) else { return rules };
        let list = |v: &str| v.split(',').map(|s| s.trim().trim_matches('`').trim_end_matches('/').to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>();
        for table in md::parse(&text).tables {
            let Some([rule, value]) = table.columns(["Rule", "Value"]) else { continue };
            for (_, row) in &table.rows {
                let (Some(rule), Some(value)) = (row.get(rule), row.get(value)) else { continue };
                match rule.to_lowercase().as_str() {
                    "never open" => rules.never_open.extend(list(value)),
                    "alternates folder" => rules.alternates = list(value).into_iter().next().unwrap_or(rules.alternates),
                    "checks off" => rules.checks_off = list(value),
                    "note suffixes" => rules.note_suffixes = list(value),
                    "a note enters the reader view when" => rules.needs_scene = value.to_lowercase().contains("scene"),
                    _ => {}
                }
            }
        }
        rules
    }
}

/// The text of one note before it is read.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub path: PathBuf,
    pub title: String,
    pub kind: Kind,
    pub text: String,
    /// The override file, when an alternate changes this note.
    pub from_alternate: Option<PathBuf>,
}

fn kind_of(root: &Path, path: &Path) -> Kind {
    // The nearest folder that says what kind of note this is.
    path.strip_prefix(root)
        .ok()
        .and_then(Path::parent)
        .into_iter()
        .flat_map(|p| p.components().rev())
        .map(|c| Kind::from_folder(&c.as_os_str().to_string_lossy()))
        .find(|k| *k != Kind::Note)
        .unwrap_or(Kind::Note)
}

fn collect(root: &Path, dir: &Path, rules: &Rules, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        let relative = path.strip_prefix(root).unwrap_or(&path);
        if rules.never_open.iter().any(|n| relative == Path::new(n)) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if relative != Path::new(&rules.alternates) {
                collect(root, &path, rules, out)?;
            }
        } else if kind.is_file() && name.ends_with(".md") {
            out.push(path);
        }
    }
    Ok(())
}

fn read(root: &Path, files: Vec<PathBuf>) -> Vec<Source> {
    let mut out = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if matches!(title.as_str(), "README" | "AGENTS" | "CLAUDE") {
            continue;
        }
        let kind = kind_of(root, &path);
        out.push(Source { path, title, kind, text, from_alternate: None });
    }
    out
}

/// The names of the alternate timelines.
pub fn alternates(root: &Path, rules: &Rules) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root.join(&rules.alternates))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.') && has_override(&root.join(&rules.alternates).join(n), &format!(" — {n}.md")))
        .collect();
    out.sort();
    out
}

fn has_override(dir: &Path, ending: &str) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let path = e.path();
        if path.is_dir() { has_override(&path, ending) } else { e.file_name().to_string_lossy().ends_with(ending) }
    })
}

/// The canon files, with the overrides of an alternate laid over them.
pub(crate) fn sources(root: &Path, rules: &Rules, alternate: Option<&str>) -> Result<Vec<Source>> {
    let mut files = Vec::new();
    collect(root, root, rules, &mut files)?;
    files.sort();
    let mut out = read(root, files);
    let Some(name) = alternate else { return Ok(out) };
    if !alternates(root, rules).iter().any(|a| a == name) {
        bail!("no alternate named {name}");
    }
    let folder = root.join(&rules.alternates).join(name);
    let mut files = Vec::new();
    collect(&folder, &folder, rules, &mut files).with_context(|| folder.display().to_string())?;
    files.sort();
    for over in read(&folder, files) {
        // `Name — Alternate.md` overrides `Name.md`, so that file names stay unique.
        let title = over.title.split(" — ").next().unwrap_or(&over.title).to_string();
        match out.iter_mut().find(|s| s.title.eq_ignore_ascii_case(&title)) {
            Some(base) => {
                base.text = if base.kind == Kind::Chapter { over.text } else { merge(&base.text, &over.text) };
                base.from_alternate = Some(over.path);
            }
            None => out.push(Source { title, from_alternate: Some(over.path.clone()), ..over }),
        }
    }
    Ok(out)
}

/// The text before the first `##`, then each `##` section with its heading.
pub(crate) fn sections(text: &str) -> (String, Vec<(String, String)>) {
    let mut top = String::new();
    let mut parts: Vec<(String, String)> = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(heading) = line.strip_prefix("## ") {
            parts.push((heading.trim().to_string(), String::new()));
        }
        match parts.last_mut() {
            Some(part) => part.1.push_str(line),
            None => top.push_str(line),
        }
    }
    (top, parts)
}

fn fact_key(line: &str) -> Option<String> {
    Some(line.strip_prefix("- ")?.split_once(':')?.0.to_lowercase())
}

/// A fact as a list line, from a list or from a fact table.
fn fact_line(line: &str) -> Option<(String, String)> {
    if let Some(key) = fact_key(line) {
        return Some((key, line.to_string()));
    }
    let (key, value) = md::bold_fact(&md::row_cells(line))?;
    Some((key.to_lowercase(), format!("- {key}: {value}")))
}

/// A note with the facts and sections of an override.
pub(crate) fn merge(base: &str, over: &str) -> String {
    let header = |t: &str| crate::front::split(t).map_or("", |h| h.0).to_string();
    let joined = crate::front::merge(&header(base), &header(over));
    if !joined.is_empty() {
        let out = merge(crate::front::body(base), crate::front::body(over));
        return format!("---\n{joined}---\n{out}");
    }
    let (mut top, mut parts) = sections(base);
    let (over_top, over_parts) = sections(over);
    let mut lines: Vec<String> = top.lines().map(str::to_string).collect();
    let mut prose: Vec<&str> = Vec::new();
    for line in over_top.lines().filter(|l| !l.starts_with("# ")) {
        match fact_key(line) {
            Some(key) => match lines.iter().position(|l| fact_key(l).as_ref() == Some(&key)) {
                Some(at) => lines[at] = line.to_string(),
                None => {
                    let at = lines.iter().rposition(|l| fact_key(l).is_some()).map_or(lines.len(), |i| i + 1);
                    lines.insert(at, line.to_string());
                }
            },
            None => prose.push(line),
        }
    }
    // Other text at the top replaces the other text of the base.
    if prose.iter().any(|l| !l.trim().is_empty()) {
        lines.retain(|l| l.starts_with("# ") || fact_key(l).is_some() || l.trim().is_empty());
        lines.push(String::new());
        lines.extend(prose.iter().map(|l| l.to_string()));
    }
    top = lines.join("\n").trim_end().to_string() + "\n\n";
    for (heading, body) in over_parts {
        match parts.iter_mut().find(|p| p.0.eq_ignore_ascii_case(&heading)) {
            Some(part) => part.1 = body.trim_end().to_string() + "\n\n",
            None => parts.push((heading, body)),
        }
    }
    let mut out = top;
    for (_, body) in parts {
        out.push_str(body.trim_end());
        out.push_str("\n\n");
    }
    out.trim_end().to_string() + "\n"
}

/// A row of a `Chapter | Note | Section | What the reader learns` table.
#[derive(Debug, Clone)]
pub struct Reveal {
    pub chapter: String,
    pub note: String,
    pub section: String,
    pub learns: String,
    /// The note that holds the table.
    pub from: Id,
}

/// A row of a `Chapter | Note | Fact | Now` table: a fact that changes in the
/// story. The note itself holds the value at the start.
#[derive(Debug, Clone)]
pub struct Change {
    pub chapter: String,
    pub note: String,
    pub fact: String,
    pub now: String,
    pub from: Id,
}

pub(crate) fn changes(world: &World) -> Vec<Change> {
    let mut out = Vec::new();
    let first = |cell: &str| md::targets(cell).into_iter().next().unwrap_or_else(|| cell.trim().to_string());
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([chapter, name, fact, now]) = table.columns(["Chapter", "Note", "Fact", "Now"]) else { continue };
            for (_, row) in &table.rows {
                let cell = |i: usize| row.get(i).map_or("", String::as_str);
                out.push(Change { chapter: first(cell(chapter)), note: first(cell(name)), fact: md::plain(cell(fact)), now: cell(now).to_string(), from: note.id });
            }
        }
    }
    out
}

pub(crate) fn reveals(world: &World) -> Vec<Reveal> {
    let mut out = Vec::new();
    let first = |cell: &str| md::targets(cell).into_iter().next().unwrap_or_else(|| cell.trim().to_string());
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([chapter, name, section, learns]) = table.columns(["Chapter", "Note", "Section", "What the reader learns"]) else { continue };
            for (_, row) in &table.rows {
                let cell = |i: usize| row.get(i).map_or("", String::as_str);
                out.push(Reveal { chapter: first(cell(chapter)), note: first(cell(name)), section: md::plain(cell(section)), learns: cell(learns).to_string(), from: note.id });
            }
        }
    }
    out
}

impl World {
    /// The chapters in reading order.
    pub fn chapters(&self) -> Vec<Id> {
        let mut out: Vec<Id> = self.notes.iter().filter(|n| n.kind == Kind::Chapter).map(|n| n.id).collect();
        out.sort_by(|a, b| self.note(*a).title.cmp(&self.note(*b).title));
        out
    }

    /// The changes of a note in reading order, each with its chapter.
    pub fn changes_of(&self, id: Id) -> Vec<(Id, &Change)> {
        let order = self.chapters();
        let mut out: Vec<(Id, &Change)> = self.changes.iter().filter(|c| self.find(&c.note) == Some(id)).filter_map(|c| Some((self.find(&c.chapter)?, c))).collect();
        out.sort_by_key(|c| order.iter().position(|&o| o == c.0));
        out
    }

    /// The first chapter that names a note, and the first with a scene for it.
    pub fn first_seen(&self, id: Id) -> (Option<Id>, Option<Id>) {
        let chapters = self.chapters();
        let named = chapters.iter().copied().find(|c| self.seen_in(id).contains(c));
        let scene = chapters.iter().copied().find(|&c| self.scenes.iter().any(|s| s.chapter == Some(c) && (s.place == Some(id) || s.people.contains(&id))));
        (named, scene)
    }

    /// The sources of the reader view: the chapters so far, and for every other
    /// note only what a chapter or a reveal row has shown.
    pub(crate) fn reader_sources(&self, upto: &str) -> Result<Vec<Source>> {
        let chapters = self.chapters();
        let want = upto.to_lowercase();
        let last = chapters
            .iter()
            .position(|&c| self.note(c).title.to_lowercase() == want)
            .or_else(|| chapters.iter().position(|&c| self.note(c).title.to_lowercase().starts_with(&want)))
            .with_context(|| format!("no chapter named {upto}"))?;
        let read: HashSet<Id> = chapters[..=last].iter().copied().collect();
        let reveals = reveals(self);
        let mut shown: HashMap<Id, Vec<&Reveal>> = HashMap::new();
        for r in &reveals {
            if let (Some(chapter), Some(note)) = (self.find(&r.chapter), self.find(&r.note)) {
                if read.contains(&chapter) {
                    shown.entry(note).or_default().push(r);
                }
            }
        }

        let mut visible: HashSet<Id> = read.clone();
        let mut since: HashMap<Id, (Option<Id>, Option<Id>)> = HashMap::new();
        for note in &self.notes {
            if matches!(note.kind, Kind::Chapter | Kind::Reference) {
                continue;
            }
            let (named, scene) = self.first_seen(note.id);
            let (named, scene) = (named.filter(|c| read.contains(c)), scene.filter(|c| read.contains(c)));
            let entered = if self.rules.needs_scene { scene.is_some() } else { named.is_some() || scene.is_some() };
            if entered || shown.contains_key(&note.id) {
                visible.insert(note.id);
                since.insert(note.id, (named, scene));
            }
        }
        // A link to a note that the reader has not met becomes plain words.
        let hide = |text: &str| {
            let mut out = text.to_string();
            for link in md::parse(text).links.iter().rev() {
                if self.find(&link.target).is_some_and(|to| !visible.contains(&to)) {
                    out.replace_range(link.range.clone(), &link.label);
                }
            }
            out
        };

        let mut sources = Vec::new();
        for note in &self.notes {
            let text = if note.kind == Kind::Chapter {
                if !read.contains(&note.id) {
                    continue;
                }
                note.text.clone()
            } else if note.kind == Kind::Reference || note.parsed.tables.iter().any(|t| t.column("Scene").is_some() && t.column("Chapter").is_some()) {
                // The scene plan sits with the plans, but its rows are needed.
                reader_tables(self, note.id, &read, &visible)
            } else if visible.contains(&note.id) {
                let mut text = format!("# {}\n\n", note.title);
                let (named, scene) = since.get(&note.id).copied().unwrap_or_default();
                for (label, chapter) in [("First named", named), ("First appears", scene)] {
                    if let Some(c) = chapter {
                        text.push_str(&format!("- {label}: {}\n", self.note(c).title));
                    }
                }
                let parts = sections(&note.text).1;
                let rows = shown.get(&note.id).map(Vec::as_slice).unwrap_or_default();
                // A row can show a fact line, or a whole section.
                let header = crate::front::split(&note.text).map(|h| crate::front::fields(h.0)).unwrap_or_default();
                let header = header.into_iter().map(|f| (f.key.to_lowercase(), format!("- {}: {}", f.key, f.value)));
                for (key, mut line) in header.chain(crate::front::body(&note.text).lines().filter_map(fact_line)) {
                    if rows.iter().any(|r| r.section.to_lowercase() == key) {
                        // A shown fact has the value it has by this chapter.
                        if let Some(change) = self.changes_of(note.id).into_iter().rfind(|c| read.contains(&c.0) && c.1.fact.to_lowercase() == key) {
                            line = format!("- {}: {}", change.1.fact, change.1.now);
                        }
                        text.push_str(&hide(&line));
                        text.push('\n');
                    }
                }
                let learned: Vec<String> = rows.iter().filter(|r| !r.learns.is_empty()).map(|r| format!("- {} ({})", hide(&r.learns), r.chapter)).collect();
                if !learned.is_empty() {
                    text.push_str(&format!("\n## What the reader knows\n\n{}\n", learned.join("\n")));
                }
                for (heading, body) in &parts {
                    if rows.iter().any(|r| r.section.eq_ignore_ascii_case(heading)) {
                        text.push('\n');
                        text.push_str(&hide(body));
                    }
                }
                text
            } else {
                continue;
            };
            sources.push(Source { path: note.path.clone(), title: note.title.clone(), kind: note.kind, text, from_alternate: None });
        }
        Ok(sources)
    }
}

/// The calendar, travel and tag tables stay. The scene plan keeps the scenes
/// read so far. Other tables, such as the history, are the author's.
fn reader_tables(world: &World, id: Id, read: &HashSet<Id>, visible: &HashSet<Id>) -> String {
    let note = world.note(id);
    let mut out = format!("# {}\n", note.title);
    let known = |cell: &str| md::targets(cell).iter().all(|t| world.find(t).is_none_or(|to| visible.contains(&to)));
    for table in &note.parsed.tables {
        let scenes = table.column("Scene").is_some() && table.column("Chapter").is_some();
        let rules = [["Month", "Days"], ["From", "To"], ["Mode", "Ways"], ["Tag", "Colour"]].iter().any(|c| table.columns(*c).is_some());
        if !scenes && !rules {
            continue;
        }
        let secret: Vec<usize> = ["Unseen", "Plots"].iter().filter(|_| scenes).filter_map(|c| table.column(c)).collect();
        let row_line = |cells: &[String]| format!("| {} |\n", cells.iter().enumerate().filter(|(i, _)| !secret.contains(i)).map(|(_, c)| c.as_str()).collect::<Vec<_>>().join(" | "));
        out.push('\n');
        out.push_str(&row_line(&table.header));
        out.push_str(&format!("|{}\n", "---|".repeat(table.header.len() - secret.len())));
        for (_, row) in &table.rows {
            let ok = if scenes {
                let chapter = table.column("Chapter").and_then(|i| row.get(i));
                chapter.and_then(|c| md::targets(c).first().and_then(|t| world.find(t))).is_some_and(|c| read.contains(&c))
            } else {
                row.iter().all(|c| known(c))
            };
            if ok {
                out.push_str(&row_line(row));
            }
        }
    }
    out
}
