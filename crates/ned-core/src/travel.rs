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
                });
            }
        }
    }
    out
}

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
    out.sort_by_key(|e| cal.parse(&e.date).map(|d| cal.ordinal(d)));
    out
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
            for mode in modes.iter().filter(|m| m.ways.contains(&r.way)) {
                let hours = r.km / mode.speed;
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
