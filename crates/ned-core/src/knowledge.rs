//! Who knows what, and who says and believes what, as the story goes on. All of
//! it comes from the world: `## Knows` lists, and two kinds of table.
//!
//! | Table | Meaning |
//! |---|---|
//! | `Chapter, Who, Knows`, then optional `How` | A person learns something |
//! | `Claim, Truth, Said by, Believed by`, then optional `Chapter` | Something said, and whether it is so |

use crate::time::{Calendar, Date};
use crate::{Id, Kind, World, md, view};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub who: Id,
    pub text: String,
    /// `None` is what the person knows from the start.
    pub chapter: Option<Id>,
    pub how: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    True,
    False,
    Open,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub text: String,
    pub truth: Truth,
    pub said: Vec<Id>,
    pub believed: Vec<Id>,
    pub chapter: Option<Id>,
    /// The note that holds the table.
    pub from: Id,
}

impl Truth {
    fn parse(text: &str) -> Truth {
        match text.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" => Truth::True,
            "false" | "no" | "lie" => Truth::False,
            _ => Truth::Open,
        }
    }
}

fn people(world: &World, cell: &str) -> Vec<Id> {
    md::targets(cell).iter().filter_map(|t| world.find(t)).collect()
}

fn chapter(world: &World, cell: &str) -> Option<Id> {
    md::targets(cell).first().and_then(|t| world.find(t)).or_else(|| world.find(cell.trim()))
}

/// Whether something from this chapter is known by the end of `upto`.
pub fn known_by(world: &World, from: Option<Id>, upto: Option<Id>) -> bool {
    let (Some(from), Some(upto)) = (from, upto) else { return true };
    let order = world.chapters();
    let place = |id| order.iter().position(|&c| c == id);
    place(from) <= place(upto)
}

/// Every fact that a person knows: first from the start, then by chapter.
pub fn facts(world: &World) -> Vec<Fact> {
    let mut out = Vec::new();
    for note in &world.notes {
        if note.kind == Kind::Person {
            for (heading, body) in view::sections(&note.text).1 {
                if !heading.eq_ignore_ascii_case("Knows") {
                    continue;
                }
                for line in body.lines().filter_map(|l| l.strip_prefix("- ")) {
                    out.push(Fact { who: note.id, text: md::plain(line), chapter: None, how: String::new() });
                }
            }
        }
        for table in &note.parsed.tables {
            let Some([when, who, knows]) = table.columns(["Chapter", "Who", "Knows"]) else { continue };
            let how = table.column("How");
            for (_, row) in &table.rows {
                let cell = |i: usize| row.get(i).map_or("", String::as_str);
                // A row with no chapter is known from the start.
                let chapter = chapter(world, cell(when));
                for who in people(world, cell(who)) {
                    out.push(Fact { who, text: md::plain(cell(knows)), chapter, how: how.map_or_else(String::new, |i| md::plain(cell(i))) });
                }
            }
        }
    }
    let order = world.chapters();
    out.sort_by_key(|f| (world.note(f.who).title.clone(), f.chapter.and_then(|c| order.iter().position(|&o| o == c).map(|n| n + 1)).unwrap_or(0)));
    out
}

pub fn claims(world: &World) -> Vec<Claim> {
    let mut out = Vec::new();
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([claim, truth, said, believed]) = table.columns(["Claim", "Truth", "Said by", "Believed by"]) else { continue };
            let when = table.column("Chapter");
            for (_, row) in &table.rows {
                let cell = |i: usize| row.get(i).map_or("", String::as_str);
                out.push(Claim {
                    text: md::plain(cell(claim)),
                    truth: Truth::parse(&md::plain(cell(truth))),
                    said: people(world, cell(said)),
                    believed: people(world, cell(believed)),
                    chapter: when.and_then(|i| chapter(world, cell(i))),
                    from: note.id,
                });
            }
        }
    }
    out
}

/// The birth date of a person, from the `Born` field.
pub fn born(world: &World, cal: &Calendar, id: Id) -> Option<Date> {
    let note = world.note(id);
    if note.kind != Kind::Person {
        return None;
    }
    let field = note.parsed.fields.iter().find(|f| f.key.eq_ignore_ascii_case("Born"))?;
    cal.parse(&md::plain(&field.value)).filter(|d| d.year != 0)
}

/// Full years from a birth to a date. `None` before the birth, or for a day
/// that has no year.
pub fn age(born: Date, at: Date) -> Option<i64> {
    if at.year == 0 {
        return None;
    }
    // A date with no month or day counts as after the birthday.
    let early = match (at.month, born.month) {
        (Some(a), Some(b)) => a < b || (a == b && at.day.zip(born.day).is_some_and(|(a, b)| a < b)),
        _ => false,
    };
    Some(at.year - born.year - i64::from(early)).filter(|&n| n >= 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_ages() {
        let date = |year, month, day| Date { year, month, day };
        let born = date(180, Some(3), Some(17));
        assert_eq!(age(born, date(212, Some(3), Some(16))), Some(31));
        assert_eq!(age(born, date(212, Some(3), Some(17))), Some(32));
        assert_eq!(age(born, date(212, None, None)), Some(32));
        assert_eq!(age(born, date(100, None, None)), None);
        assert_eq!(age(born, date(0, Some(1), Some(1))), None);
        assert_eq!(Truth::parse(" False "), Truth::False);
        assert_eq!(Truth::parse("maybe"), Truth::Open);
    }
}
