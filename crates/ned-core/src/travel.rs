//! Travel times over the routes of the world, plus the scene and event tables.

use crate::{Id, World, md, time};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone)]
pub struct Route {
    pub from: Id,
    pub to: Id,
    pub km: f64,
    pub way: String,
    pub closed: Vec<String>,
    /// A time from a grid. It does not come from a distance and a speed.
    pub minutes: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Mode {
    pub name: String,
    pub speed: f64,
    pub hours_per_day: f64,
    pub ways: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub name: String,
    pub chapter: Option<Id>,
    pub date: String,
    pub time: String,
    pub place: Option<Id>,
    /// People who are there and the reader knows it, named in the prose or not.
    pub people: Vec<Id>,
    /// People who are there without the reader knowing.
    pub unseen: Vec<Id>,
    pub plots: Vec<Id>,
    /// How far the scene is, such as `planned` or `drafted`.
    pub stage: String,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub date: String,
    pub text: String,
    pub who: Vec<Id>,
    pub place: Option<Id>,
    pub note: Id,
}

#[derive(Debug, Clone)]
pub struct Leg {
    pub from: Id,
    pub to: Id,
    pub mode: String,
    pub km: f64,
    pub hours: f64,
}

#[derive(Debug, Clone)]
pub struct Trip {
    pub legs: Vec<Leg>,
    pub hours: f64,
    pub days: u32,
}

fn list(cell: &str) -> Vec<String> {
    cell.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn ids(world: &World, cell: &str) -> Vec<Id> {
    md::targets(cell).iter().filter_map(|t| world.find(t)).collect()
}

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map_or("", String::as_str)
}

pub fn routes(world: &World) -> Vec<Route> {
    let mut out = Vec::new();
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([from, to, distance, way]) = table.columns(["From", "To", "Distance", "Way"]) else {
                continue;
            };
            let closed = table.column("Closed");
            for (_, row) in &table.rows {
                let (Some(&a), Some(&b), Ok(km)) = (
                    ids(world, cell(row, from)).first(),
                    ids(world, cell(row, to)).first(),
                    cell(row, distance).parse(),
                ) else {
                    continue;
                };
                out.push(Route {
                    from: a,
                    to: b,
                    km,
                    way: cell(row, way).to_lowercase(),
                    closed: closed.map(|c| list(cell(row, c))).unwrap_or_default(),
                    minutes: None,
                });
            }
        }
        for table in &note.parsed.tables {
            let Some(names) = grid(table) else { continue };
            for (_, row) in &table.rows {
                let Some(from) = world.find(&md::plain(cell(row, 0)).replace('*', "")) else { continue };
                for (i, name) in names.iter().enumerate() {
                    let (Some(to), Ok(minutes)) = (world.find(name), cell(row, i + 1).replace('*', "").parse::<f64>()) else { continue };
                    // Each pair is in the grid two times. One route is enough.
                    if from < to {
                        out.push(Route { from, to, km: 0.0, way: String::new(), closed: Vec::new(), minutes: Some(minutes) });
                    }
                }
            }
        }
    }
    out
}

/// The names across a `From \\ To` table of minutes.
fn grid(table: &md::Table) -> Option<Vec<String>> {
    let first = table.header.first()?;
    (first.starts_with("From") && first.ends_with("To") && table.header.len() > 2)
        .then(|| table.header[1..].iter().map(|h| md::plain(h).replace('*', "")).collect())
}

/// The places of a grid that have no note, each with the note of the grid.
pub(crate) fn grid_places(notes: &[crate::Note]) -> Vec<(String, String)> {
    let mut known: std::collections::HashSet<String> = notes.iter().flat_map(|n| n.aliases.iter().chain([&n.title])).map(|n| n.to_lowercase()).collect();
    let mut out = Vec::new();
    for note in notes {
        for name in note.parsed.tables.iter().filter_map(grid).flatten() {
            if !name.is_empty() && known.insert(name.to_lowercase()) {
                out.push((name, note.title.clone()));
            }
        }
    }
    out
}

/// The mode of the times in a grid.
pub const GRID_MODE: &str = "Public transport";

pub fn modes(world: &World) -> Vec<Mode> {
    let mut out = Vec::new();
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([mode, speed, hours, ways]) = table.columns(["Mode", "Speed (km/h)", "Hours per day", "Ways"]) else {
                continue;
            };
            for (_, row) in &table.rows {
                if let (Ok(speed), Ok(hours_per_day)) = (cell(row, speed).parse::<f64>(), cell(row, hours).parse::<f64>()) {
                    if speed > 0.0 && hours_per_day > 0.0 {
                        out.push(Mode {
                            name: cell(row, mode).to_string(),
                            speed,
                            hours_per_day,
                            ways: list(&cell(row, ways).to_lowercase()),
                        });
                    }
                }
            }
        }
    }
    let gridded = world.notes.iter().any(|n| n.parsed.tables.iter().any(|t| grid(t).is_some()));
    if gridded {
        out.push(Mode { name: GRID_MODE.into(), speed: 1.0, hours_per_day: 24.0, ways: Vec::new() });
    }
    out
}

pub fn scenes(world: &World) -> Vec<Scene> {
    let mut out = Vec::new();
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([scene, chapter, date, at, place, people]) =
                table.columns(["Scene", "Chapter", "Date", "Time", "Place", "People"])
            else {
                continue;
            };
            // These three columns are optional.
            let [unseen, plots, stage] = ["Unseen", "Plots", "Stage"].map(|name| table.column(name));
            for (_, row) in &table.rows {
                let optional = |i: Option<usize>| i.map_or("", |i| cell(row, i));
                out.push(Scene {
                    unseen: ids(world, optional(unseen)),
                    plots: ids(world, optional(plots)),
                    stage: md::plain(optional(stage)).to_lowercase(),
                    name: cell(row, scene).to_string(),
                    chapter: ids(world, cell(row, chapter)).first().copied(),
                    date: cell(row, date).to_string(),
                    time: cell(row, at).to_string(),
                    place: ids(world, cell(row, place)).first().copied(),
                    people: ids(world, cell(row, people)),
                });
            }
        }
    }
    out
}

pub fn events(world: &World) -> Vec<Event> {
    let cal = time::Calendar::of(world);
    let mut out = Vec::new();
    for note in &world.notes {
        for table in &note.parsed.tables {
            let Some([date, event, who, place]) = table.columns(["Date", "Event", "Who", "Where"]) else {
                continue;
            };
            for (_, row) in &table.rows {
                out.push(Event {
                    date: cell(row, date).to_string(),
                    text: md::plain(cell(row, event)),
                    who: ids(world, cell(row, who)),
                    place: ids(world, cell(row, place)).first().copied(),
                    note: note.id,
                });
            }
        }
    }
    for note in &world.notes {
        history(world, &cal, note, &mut out);
    }
    out.sort_by_key(|e| cal.order(&e.date));
    out
}

/// History tables, such as `When | What happened`. A row counts when its date
/// can be read. In the note of a person, `Age 14` counts from their birth year.
fn history(world: &World, cal: &time::Calendar, note: &crate::Note, out: &mut Vec<Event>) {
    let born = note
        .parsed
        .fields
        .iter()
        .find(|f| f.key.eq_ignore_ascii_case("Age") || f.key.eq_ignore_ascii_case("Born"))
        .and_then(|f| f.value.split_once("born").map(|(_, rest)| rest.to_string()).or_else(|| f.key.eq_ignore_ascii_case("Born").then(|| f.value.clone())))
        .and_then(|text| cal.parse(&md::plain(text.split(['(', ')']).next().unwrap_or(&text))))
        .map(|d| d.year)
        .filter(|&y| y != 0);
    for table in &note.parsed.tables {
        let Some(when) = table.column("When").or_else(|| table.column("Date")) else { continue };
        if table.column("Who").is_some() && table.column("Where").is_some() && table.column("Event").is_some() && table.column("Date").is_some() {
            continue; // Read already.
        }
        let Some(what) = ["What happened", "Event", "What happens", "What"].iter().find_map(|h| table.column(h)) else { continue };
        let place = table.column("Where");
        for (_, row) in &table.rows {
            let raw = md::plain(cell(row, when)).replace(['*', '`'], "");
            let age = raw.strip_prefix("Age ").and_then(|a| a.split([' ', '–', '-']).next()?.parse::<i64>().ok());
            let date = match (age, born) {
                (Some(age), Some(born)) => format!("{}", born + age),
                _ if cal.parse(&raw).is_some() => raw.trim().to_string(),
                _ => continue,
            };
            let mut who = ids(world, cell(row, what));
            if note.kind == crate::Kind::Person {
                who.insert(0, note.id);
            }
            who.retain(|&id| world.note(id).kind == crate::Kind::Person);
            who.dedup();
            out.push(Event {
                date,
                text: md::plain(cell(row, what)).replace(['*', '`'], ""),
                who,
                place: place.and_then(|i| ids(world, cell(row, i)).first().copied()),
                note: note.id,
            });
        }
    }
}

/// A place with no route of its own uses the place that it is part of.
pub fn routed_place(world: &World, routes: &[Route], mut place: Id) -> Id {
    for _ in 0..8 {
        if routes.iter().any(|r| r.from == place || r.to == place) {
            break;
        }
        let parent = world.links_from(place).iter().find(|e| e.label.eq_ignore_ascii_case("Part of"));
        match parent {
            Some(e) => place = e.to,
            None => break,
        }
    }
    place
}

/// Every fastest trip from one place. Build it once, then ask for each place.
pub struct Reach {
    from: Id,
    best: Vec<f64>,
    via: Vec<Option<(Leg, f64)>>,
}

impl Reach {
    pub fn to(&self, world: &World, to: Id) -> Option<Trip> {
        let to = routed_place(world, &world.routes, to);
        if !self.best[to].is_finite() {
            return None;
        }
        let mut legs = Vec::new();
        let mut at = to;
        let mut days = 0.0;
        while at != self.from {
            let (leg, share) = self.via[at].clone()?;
            at = leg.from;
            days += share;
            legs.push(leg);
        }
        legs.reverse();
        Some(Trip { hours: self.best[to], days: (days - 1e-9_f64).ceil().max(0.0) as u32, legs })
    }
}

/// `only` limits the modes (empty means all). `month` drops routes that are
/// closed then.
pub fn reach(world: &World, from: Id, only: &[String], month: Option<&str>) -> Reach {
    let modes: Vec<&Mode> = world
        .modes
        .iter()
        .filter(|m| only.is_empty() || only.iter().any(|o| o.eq_ignore_ascii_case(&m.name)))
        .collect();
    let from = routed_place(world, &world.routes, from);

    let n = world.notes.len();
    let mut next_to: Vec<Vec<(Id, &Route)>> = vec![Vec::new(); n];
    for r in &world.routes {
        if month.is_some_and(|m| r.closed.iter().any(|c| c.eq_ignore_ascii_case(m))) {
            continue;
        }
        next_to[r.from].push((r.to, r));
        next_to[r.to].push((r.from, r));
    }
    let direct: std::collections::HashSet<Id> = next_to[from].iter().filter(|(_, r)| r.minutes.is_some()).map(|&(to, _)| to).collect();
    let mut best = vec![f64::INFINITY; n];
    let mut via: Vec<Option<(Leg, f64)>> = vec![None; n];
    best[from] = 0.0;
    // Times are kept in whole milliseconds in the queue, so they sort.
    let key = |hours: f64| Reverse((hours * 3_600_000.0).round() as u64);
    let mut queue = BinaryHeap::from([(key(0.0), from)]);
    while let Some((when, at)) = queue.pop() {
        if when != key(best[at]) {
            continue;
        }
        for &(next, r) in &next_to[at] {
            // A time straight from the grid is not beaten by a chain of other times.
            if at != from && direct.contains(&next) {
                continue;
            }
            let usable = |m: &&&Mode| match r.minutes {
                Some(_) => m.name == GRID_MODE,
                None => m.ways.contains(&r.way),
            };
            for mode in modes.iter().filter(usable) {
                let hours = r.minutes.map_or(r.km / mode.speed, |minutes| minutes / 60.0);
                if best[at] + hours < best[next] {
                    best[next] = best[at] + hours;
                    let leg = Leg { from: at, to: next, mode: mode.name.clone(), km: r.km, hours };
                    via[next] = Some((leg, hours / mode.hours_per_day));
                    queue.push((key(best[next]), next));
                }
            }
        }
    }
    Reach { from, best, via }
}

/// The fastest trip between two places.
pub fn fastest(world: &World, from: Id, to: Id, only: &[String], month: Option<&str>) -> Option<Trip> {
    reach(world, from, only, month).to(world, to)
}
