//! Renames a note and repairs every link to it. Plain names in prose are not
//! changed, because the words may be meant as they are.

use crate::{Id, World, md};
use anyhow::{Context as _, Result, bail};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Rename {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Files to write, with their new text. The renamed note is under `from`.
    pub writes: Vec<(PathBuf, String)>,
    /// Places that name the note in plain words, to check by hand.
    pub plain: Vec<(PathBuf, usize)>,
    /// Files of side notes that get the new name too.
    pub moves: Vec<(PathBuf, PathBuf)>,
}

impl World {
    /// Works out a rename. Nothing changes until `apply`.
    pub fn plan_rename(&self, id: Id, name: &str) -> Result<Rename> {
        let name = name.trim();
        let old = self.note(id);
        if !self.view.is_full_canon() {
            bail!("rename needs the full canon view");
        }
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '[', ']', '|', '#']) {
            bail!("{name:?} cannot be a file name and a link");
        }
        if self.find(name).is_some_and(|other| other != id) {
            bail!("{name} is already a note or another name of one");
        }
        if old.generated {
            bail!("{} has no file. It comes from a table", old.title);
        }
        let to = old.path.with_file_name(format!("{name}.md"));
        // A change of capitals only finds the same file.
        if to.exists() && !name.eq_ignore_ascii_case(&old.title) {
            bail!("{} is there already", to.display());
        }

        let mut writes = Vec::new();
        let mut plain = Vec::new();
        let side = self.notes.iter().flat_map(|n| n.companions.iter().map(|c| &c.path));
        for path in self.notes.iter().filter(|n| !n.generated).map(|n| &n.path).chain(side) {
            let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
            let mut new = text.clone();
            // From the end, so that earlier positions stay right.
            for link in md::parse(&text).links.iter().rev() {
                let mut last = link.target.rsplit('/').next().unwrap_or(&link.target);
                // A link to a file of side notes keeps its label.
                if let Some((base, _)) = last.rsplit_once(" — ") {
                    last = base;
                }
                if !last.eq_ignore_ascii_case(&old.title) {
                    continue;
                }
                let raw = &text[link.range.clone()];
                if let Some(at) = raw.find(&link.target) {
                    let start = link.range.start + at + link.target.rfind(last).unwrap_or(0);
                    new.replace_range(start..start + last.len(), name);
                }
            }
            if *path == old.path {
                let heading = format!("# {}", old.title);
                if new.lines().next() == Some(heading.as_str()) {
                    new.replace_range(..heading.len(), &format!("# {name}"));
                }
            }
            if new != text {
                writes.push((path.clone(), new));
            }
        }
        for note in &self.notes {
            for m in &self.mentions[note.id] {
                if m.candidates.first() == Some(&id) && note.id != id && note.text[m.range.clone()].eq_ignore_ascii_case(&old.title) {
                    plain.push((note.path.clone(), note.text[..m.range.start].matches('\n').count() + 1));
                }
            }
        }
        // A map draws a place with an id that is the note name.
        for svg in svg_files(&self.root) {
            let Ok(text) = std::fs::read_to_string(&svg) else { continue };
            // The id is the name of the note, or the name in small letters with hyphens.
            let new = text
                .replace(&format!("id=\"{}\"", old.title), &format!("id=\"{name}\""))
                .replace(&format!("id=\"{}\"", crate::map::slug(&old.title)), &format!("id=\"{}\"", crate::map::slug(name)));
            if new != text {
                writes.push((svg, new));
            }
        }
        let mut moves: Vec<(PathBuf, PathBuf)> = old
            .companions
            .iter()
            .map(|c| (c.path.clone(), c.path.with_file_name(format!("{name} — {}.md", c.label))))
            .collect();
        let mut folders: Vec<PathBuf> = self
            .assets
            .iter()
            .filter(|a| a.note == Some(id))
            .flat_map(|a| a.path.ancestors().skip(1))
            .filter(|f| f.starts_with(&self.root) && f.file_name().is_some_and(|n| n.eq_ignore_ascii_case(old.title.as_str())))
            .map(PathBuf::from)
            .collect();
        folders.sort();
        folders.dedup();
        moves.extend(folders.into_iter().map(|f| {
            let to = f.with_file_name(name);
            (f, to)
        }));
        Ok(Rename { from: old.path.clone(), to, writes, plain, moves })
    }
}

impl Rename {
    pub fn apply(&self) -> Result<()> {
        for (path, text) in &self.writes {
            std::fs::write(path, text).with_context(|| path.display().to_string())?;
        }
        for (from, to) in &self.moves {
            std::fs::rename(from, to).with_context(|| to.display().to_string())?;
        }
        std::fs::rename(&self.from, &self.to).with_context(|| self.to.display().to_string())
    }
}

fn svg_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && !name.starts_with('.') && name != "target" {
            out.extend(svg_files(&entry.path()));
        } else if kind.is_file() && name.ends_with(".svg") {
            out.push(entry.path());
        }
    }
    out
}
