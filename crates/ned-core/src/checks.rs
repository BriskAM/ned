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

        for note in &self.notes {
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

        // The hour of each scene since the start of year 0.
        let mut stops: Vec<(Id, f64, Id, String)> = Vec::new();
        for scene in &self.scenes {
            let (Some(date), Some(clock), Some(place)) = (cal.parse(&scene.date), time::clock(&scene.time), scene.place) else {
                continue;
            };
            let hour = cal.ordinal(date) as f64 * 24.0 + clock;
            for person in &scene.people {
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
        out
    }
}
