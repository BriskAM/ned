//! Notices about the world. They never change anything.

use crate::{Id, Kind, World, time, travel};

#[derive(Debug, Clone)]
pub struct Check {
    pub title: &'static str,
    pub detail: String,
    /// The note to open for this notice.
    pub note: Id,
}

const FAMILY: [&str; 6] = ["brother", "sister", "sibling", "twin", "cousin", "spouse"];
const MUTUAL: [&str; 3] = ["friend", "rival", "ally"];

impl World {
    pub(crate) fn find_checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let name = |id: Id| self.note(id).title.as_str();

        for note in self.notes.iter().filter(|n| !n.generated) {
            for link in &note.parsed.links {
                if !link.target.is_empty() && self.find(&link.target).is_none() {
                    out.push(Check {
                        title: "Broken link",
                        detail: format!("{} links to {}, which does not exist.", note.title, link.target),
                        note: note.id,
                    });
                }
            }
            // A table of rules, such as the tag colours, needs no links.
            if !matches!(note.kind, Kind::Chapter | Kind::Reference) && self.links_from(note.id).is_empty() && self.links_to(note.id).is_empty() {
                out.push(Check { title: "No links", detail: format!("{} has no links in or out.", note.title), note: note.id });
            }
            for edge in self.links_from(note.id) {
                let label = edge.label.to_lowercase();
                let group: &[&str] = if FAMILY.contains(&label.as_str()) {
                    &FAMILY
                } else if let Some(i) = MUTUAL.iter().position(|m| *m == label) {
                    &MUTUAL[i..=i]
                } else {
                    continue;
                };
                if !self.links_from(edge.to).iter().any(|e| e.to == note.id && group.contains(&e.label.to_lowercase().as_str())) {
                    out.push(Check {
                        title: "One-way relation",
                        detail: format!("{} names {} as {label}. {} does not say so.", note.title, name(edge.to), name(edge.to)),
                        note: note.id,
                    });
                }
            }
        }

        let cal = time::Calendar::of(self);
        for event in &self.events {
            let Some(when) = cal.parse(&event.date) else { continue };
            for person in &event.who {
                let born = self.note(*person).parsed.fields.iter().find(|f| f.key.eq_ignore_ascii_case("Born"));
                if let Some(born) = born.and_then(|f| cal.parse(&f.value)) {
                    if cal.last_ordinal(when) < cal.ordinal(born) {
                        out.push(Check {
                            title: "Date conflict",
                            detail: format!("{} is in an event of {}, before birth in {}.", name(*person), event.date, born.year),
                            note: *person,
                        });
                    }
                }
            }
        }

        for scene in &self.scenes {
            let Some(when) = cal.parse(&scene.date) else { continue };
            for person in scene.people.iter().chain(&scene.unseen) {
                let born = self.note(*person).parsed.fields.iter().find(|f| f.key.eq_ignore_ascii_case("Born"));
                if born.and_then(|f| cal.parse(&f.value)).is_some_and(|born| cal.last_ordinal(when) < cal.ordinal(born)) {
                    out.push(Check {
                        title: "Date conflict",
                        detail: format!("{} is in the scene {} of {}, before birth.", name(*person), scene.name, scene.date),
                        note: *person,
                    });
                }
            }
        }

        // The hour of each scene since the start of year 0.
        let mut stops: Vec<(Id, f64, Id, String)> = Vec::new();
        for scene in &self.scenes {
            let (Some(date), Some(clock), Some(place)) = (cal.parse(&scene.date), time::clock(&scene.time), scene.place) else {
                continue;
            };
            let hour = cal.ordinal(date) as f64 * 24.0 + clock;
            for person in scene.people.iter().chain(&scene.unseen) {
                stops.push((*person, hour, place, format!("{} {}", scene.time, scene.date)));
            }
        }
        stops.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for pair in stops.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if a.0 != b.0 {
                continue;
            }
            let have = b.1 - a.1;
            if let Some(trip) = travel::fastest(self, a.2, b.2, &[], None) {
                if trip.hours > have + 1e-9 {
                    out.push(Check {
                        title: "Impossible travel",
                        detail: format!(
                            "{} is at {} at {} and at {} at {}. That is {have} h. The fastest trip needs {:.2} h.",
                            name(a.0),
                            name(a.2),
                            a.3,
                            name(b.2),
                            b.3,
                            (trip.hours * 100.0).round() / 100.0
                        ),
                        note: a.0,
                    });
                }
            }
        }
        self.check_reveals(&mut out);
        self.check_changes(&mut out);
        self.check_overrides(&mut out);
        out.retain(|c| !self.rules.checks_off.iter().any(|off| off.eq_ignore_ascii_case(c.title)));
        out
    }

    /// Every reveal row names a real chapter, note and part.
    fn check_reveals(&self, out: &mut Vec<Check>) {
        for r in crate::view::reveals(self) {
            let mut bad = |detail: String| out.push(Check { title: "Broken reveal", detail, note: r.from });
            if self.find(&r.chapter).is_none_or(|c| self.note(c).kind != Kind::Chapter) {
                bad(format!("A reveal row names the chapter {}, which does not exist.", r.chapter));
            }
            let Some(note) = self.find(&r.note) else {
                bad(format!("A reveal row names {}, which does not exist.", r.note));
                continue;
            };
            let parsed = &self.note(note).parsed;
            let part = r.section.to_lowercase();
            if !part.is_empty() && !parsed.fields.iter().any(|f| f.key.to_lowercase() == part) && !parsed.headings.iter().any(|h| h.text.to_lowercase() == part) {
                bad(format!("A reveal row shows {} of {}, which has no such fact or section.", r.section, r.note));
            }
        }
    }

    fn check_changes(&self, out: &mut Vec<Check>) {
        for c in &self.changes {
            let mut bad = |detail: String| out.push(Check { title: "Broken change", detail, note: c.from });
            if self.find(&c.chapter).is_none_or(|id| self.note(id).kind != Kind::Chapter) {
                bad(format!("A change row names the chapter {}, which does not exist.", c.chapter));
            }
            if self.find(&c.note).is_none() {
                bad(format!("A change row names {}, which does not exist.", c.note));
            }
        }
    }

    /// An override that says what canon says will drift when canon changes.
    fn check_overrides(&self, out: &mut Vec<Check>) {
        if self.view.alternate.is_none() {
            return;
        }
        for note in self.notes.iter().filter(|n| !n.generated) {
            let Some(over) = &note.from_alternate else { continue };
            if *over == note.path {
                continue;
            }
            let (Ok(base), Ok(over)) = (std::fs::read_to_string(&note.path), std::fs::read_to_string(over)) else { continue };
            let canon: std::collections::HashSet<&str> = base.lines().filter(|l| l.starts_with("- ")).collect();
            for line in over.lines().filter(|l| canon.contains(l)) {
                out.push(Check {
                    title: "Override changes nothing",
                    detail: format!("{} repeats a canon line: {}", note.title, line.trim_start_matches("- ")),
                    note: note.id,
                });
            }
        }
    }
}
