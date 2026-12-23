//! What you searched for and opened in one world. The app keeps it outside the
//! world folder, and uses it to put likely notes first.

use crate::{Id, World};
use std::collections::HashSet;

const QUERIES: usize = 12;
const OPENS: usize = 300;
const DAY: u64 = 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// The path inside the world.
    pub path: String,
    pub count: u32,
    /// Seconds since 1970.
    pub last: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct History {
    /// Newest first.
    pub queries: Vec<String>,
    /// Newest first.
    pub opens: Vec<Open>,
}

impl History {
    pub fn parse(text: &str) -> History {
        let mut out = History::default();
        for line in text.lines() {
            let mut parts = line.split('\t');
            match (parts.next(), parts.next(), parts.next(), parts.next()) {
                (Some("q"), Some(query), ..) => out.queries.push(query.into()),
                (Some("o"), Some(path), Some(count), Some(last)) => {
                    if let (Ok(count), Ok(last)) = (count.parse(), last.parse()) {
                        out.opens.push(Open { path: path.into(), count, last });
                    }
                }
                _ => {}
            }
        }
        out
    }

    pub fn text(&self) -> String {
        let queries = self.queries.iter().map(|q| format!("q\t{q}\n"));
        let opens = self.opens.iter().map(|o| format!("o\t{}\t{}\t{}\n", o.path, o.count, o.last));
        queries.chain(opens).collect()
    }

    pub fn searched(&mut self, query: &str) {
        let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
        if query.len() < 2 {
            return;
        }
        // A longer search replaces the start of it that was kept before.
        self.queries.retain(|q| !query.starts_with(q.as_str()));
        self.queries.insert(0, query);
        self.queries.truncate(QUERIES);
    }

    pub fn opened(&mut self, path: &str, now: u64) {
        let count = match self.opens.iter().position(|o| o.path == path) {
            Some(i) => self.opens.remove(i).count.saturating_add(1),
            None => 1,
        };
        self.opens.insert(0, Open { path: path.into(), count, last: now });
        self.opens.truncate(OPENS);
    }

    /// Higher for what is opened often and lately.
    pub fn score(&self, path: &str, now: u64) -> u32 {
        let Some(open) = self.opens.iter().find(|o| o.path == path) else { return 0 };
        let weight = match now.saturating_sub(open.last) / DAY {
            0 => 8,
            1..7 => 4,
            7..30 => 2,
            _ => 1,
        };
        open.count.min(10) * weight
    }
}

/// The notes joined to this one, closest first: those that share the most
/// links with it, then those you open most.
pub fn related(world: &World, id: Id, history: &History, now: u64) -> Vec<Id> {
    let near: HashSet<Id> = world.neighbors(id).iter().map(|e| e.to).filter(|&to| to != id).collect();
    let mut out: Vec<(usize, u32, &str, Id)> = near
        .iter()
        .map(|&other| {
            let shared = world.neighbors(other).iter().map(|e| e.to).collect::<HashSet<_>>().intersection(&near).count();
            let note = world.note(other);
            let path = note.path.strip_prefix(&world.root).unwrap_or(&note.path).to_string_lossy();
            (shared, history.score(&path, now), note.title.as_str(), other)
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(b.2)));
    out.into_iter().map(|o| o.3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_searches_and_opens() {
        let mut h = History::default();
        h.searched("ta");
        h.searched("  tarn   abbey ");
        h.searched("x");
        assert_eq!(h.queries, ["tarn abbey"]);
        h.opened("a.md", 100);
        h.opened("b.md", 100);
        h.opened("a.md", 200);
        assert_eq!(h.opens[0].path, "a.md");
        assert!(h.score("a.md", 200) > h.score("b.md", 200));
        assert!(h.score("a.md", 200) > h.score("a.md", 200 + 60 * DAY));
        assert_eq!(h.score("c.md", 200), 0);
        assert_eq!(History::parse(&h.text()), h);
    }
}
