//! Small, exact answers for agents, so that they need not read whole files.
//!
//! An address is `Name`, `Name#Section` or `Name.Field`.

use crate::{Id, Kind, World, md, view::sections};
use anyhow::{Result, bail};
use std::collections::VecDeque;

impl World {
    /// The note, section or fact at an address.
    pub fn get(&self, address: &str) -> Result<String> {
        if let Some((name, section)) = address.split_once('#') {
            let id = self.named_note(name)?;
            let wanted = section.trim().to_lowercase();
            let (top, parts) = sections(&self.note(id).text);
            if wanted.is_empty() {
                return Ok(top.trim_end().to_string());
            }
            return match parts.iter().find(|p| p.0.to_lowercase() == wanted) {
                Some(part) => Ok(part.1.trim_end().to_string()),
                None => bail!("{name} has no section {section}. It has: {}", parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", ")),
            };
        }
        if let Some(id) = self.find(address) {
            return Ok(self.note(id).text.trim_end().to_string());
        }
        if let Some((name, key)) = address.rsplit_once('.') {
            let note = self.note(self.named_note(name)?);
            let values: Vec<String> = note.parsed.fields.iter().filter(|f| f.key.eq_ignore_ascii_case(key.trim())).map(|f| md::plain(&f.value)).collect();
            if values.is_empty() {
                bail!("{name} has no fact {key}. It has: {}", note.parsed.fields.iter().map(|f| f.key.as_str()).collect::<Vec<_>>().join(", "));
            }
            return Ok(values.join("\n"));
        }
        bail!("no note named {address}")
    }

    fn named_note(&self, name: &str) -> Result<Id> {
        match self.find(name.trim()) {
            Some(id) => Ok(id),
            None => bail!("no note named {name}"),
        }
    }

    /// Everything needed to know a note, in a few lines.
    pub fn brief(&self, id: Id) -> String {
        let note = self.note(id);
        let title = |id: Id| self.note(id).title.as_str();
        let path = note.path.strip_prefix(&self.root).unwrap_or(&note.path);
        let mut out = format!("{} [{}] {}\n", note.title, note.kind.title(), path.display());
        if !note.aliases.is_empty() {
            out.push_str(&format!("aka: {}\n", note.aliases.join(", ")));
        }
        for f in &note.parsed.fields {
            if !f.key.eq_ignore_ascii_case("Also known as") && !f.key.eq_ignore_ascii_case("Aliases") {
                let value: String = md::plain(&f.value).replace('*', "").chars().take(160).collect();
                out.push_str(&format!("{}: {value}\n", f.key));
            }
        }
        // Section names with their size in words, so the reader can choose.
        let parts = sections(&note.text).1;
        if !parts.is_empty() {
            let list: Vec<_> = parts.iter().map(|p| format!("{} ({})", p.0, p.1.split_whitespace().count())).collect();
            out.push_str(&format!("sections: {}\n", list.join(", ")));
        }
        let residents = self.residents(id);
        if !residents.is_empty() {
            out.push_str(&format!("people here: {}\n", residents.iter().map(|r| title(r.person)).collect::<Vec<_>>().join(", ")));
        }
        let links: Vec<_> = self
            .neighbors(id)
            .into_iter()
            .filter(|e| !matches!(self.note(e.to).kind, Kind::Reference | Kind::Chapter))
            .filter(|e| !residents.iter().any(|r| r.person == e.to))
            .map(|e| if matches!(e.label.as_str(), "link" | "named" | "names it") { title(e.to).to_string() } else { format!("{} ({})", title(e.to), e.label) })
            .collect();
        if !links.is_empty() {
            let more = links.len().saturating_sub(24);
            out.push_str(&format!("links: {}{}\n", links[..links.len() - more].join(", "), if more > 0 { format!(", +{more}") } else { String::new() }));
        }
        let seen = self.seen_in(id);
        if !seen.is_empty() {
            out.push_str(&format!("seen in: {}\n", seen.iter().map(|&c| title(c)).collect::<Vec<_>>().join(", ")));
        }
        for c in self.checks.iter().filter(|c| c.note == id) {
            out.push_str(&format!("check: {}\n", c.detail));
        }
        out
    }

    /// Lines that have the text, each with its address. Also says how many
    /// lines there are in all.
    pub fn grep(&self, text: &str, most: usize) -> (Vec<String>, usize) {
        let want = text.to_lowercase();
        let mut out = Vec::new();
        let mut total = 0;
        for note in &self.notes {
            if !self.lower[note.id].contains(&want) {
                continue;
            }
            let mut section = String::new();
            for line in note.text.lines() {
                if let Some(heading) = line.strip_prefix("## ") {
                    section = format!("#{}", heading.trim());
                }
                if !line.to_lowercase().contains(&want) {
                    continue;
                }
                total += 1;
                if out.len() < most {
                    let line: String = md::plain(line.trim_start_matches(['-', '#', '|', ' '])).chars().take(140).collect();
                    out.push(format!("{}{section}: {line}", note.title));
                }
            }
        }
        (out, total)
    }

    /// The shortest chain of links between two notes, with why each step holds.
    pub fn connection(&self, from: Id, to: Id) -> Option<Vec<(Id, String)>> {
        let mut came: Vec<Option<(Id, String)>> = vec![None; self.notes.len()];
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if at == to {
                let mut chain = Vec::new();
                let mut now = to;
                while now != from {
                    let (before, why) = came[now].clone()?;
                    chain.push((now, why));
                    now = before;
                }
                chain.reverse();
                return Some(chain);
            }
            for edge in self.neighbors(at) {
                let kind = self.note(edge.to).kind;
                // Tables and chapters name everything, so a path through them says little.
                if edge.to != to && matches!(kind, Kind::Reference | Kind::Chapter) {
                    continue;
                }
                if edge.to != from && came[edge.to].is_none() {
                    came[edge.to] = Some((at, edge.label));
                    queue.push_back(edge.to);
                }
            }
        }
        None
    }

    /// A short brief of each note that a chapter or a plan touches.
    pub fn pack(&self, id: Id) -> String {
        let mut ids: Vec<Id> = self.mentions[id].iter().filter_map(|m| m.candidates.first().copied()).collect();
        ids.extend(self.links_from(id).iter().map(|e| e.to));
        for scene in self.scenes.iter().filter(|s| s.chapter == Some(id)) {
            ids.extend(scene.people.iter().copied().chain(scene.place));
        }
        ids.sort_by_key(|&i| (self.note(i).kind, self.note(i).title.clone()));
        ids.dedup();
        ids.retain(|&i| i != id && !matches!(self.note(i).kind, Kind::Reference | Kind::Chapter));
        ids.iter()
            .map(|&i| self.brief(i).lines().filter(|l| !["sections:", "links:", "seen in:"].iter().any(|p| l.starts_with(p))).map(|l| format!("{l}\n")).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
