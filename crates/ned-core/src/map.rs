//! Where places sit on a map picture. A shape in the SVG whose `id` is the
//! name of a note, or its slug, is a pin. A `Place | X % | Y %` table adds more.
//! Transforms on a shape or its group are not read.

use crate::{Id, World, md};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Map {
    pub image: PathBuf,
    /// Width divided by height.
    pub ratio: f32,
    /// A note and its place on the picture, each from 0 to 1.
    pub pins: Vec<(Id, f32, f32)>,
}

/// `Stonecap Mill` as `stonecap-mill`.
pub fn slug(name: &str) -> String {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(at) = tag[from..].find(name) {
        let at = from + at;
        let rest = &tag[at + name.len()..];
        // A whole attribute name, so `id` does not match `grid`.
        if tag[..at].ends_with(char::is_whitespace) {
            if let Some(value) = rest.trim_start().strip_prefix('=').map(str::trim_start) {
                let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
                return value[1..].split(quote).next();
            }
        }
        from = at + name.len();
    }
    None
}

impl World {
    /// The picture and pins of a note that shows an SVG map.
    pub fn map(&self, id: Id) -> Option<Map> {
        let note = self.note(id);
        let file = note.text.lines().find_map(|l| l.trim().strip_prefix("![")?.split_once("](")?.1.strip_suffix(')'))?;
        if !file.ends_with(".svg") {
            return None;
        }
        let image = note.path.parent()?.join(file);
        let svg = std::fs::read_to_string(&image).ok()?;
        let tags: Vec<&str> = svg.split('<').skip(1).map(|t| t.split('>').next().unwrap_or(t)).collect();

        let root = tags.iter().find(|t| t.starts_with("svg"))?;
        let number = |tag: &str, name: &str| attribute(tag, name).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok());
        let view: Vec<f32> = attribute(root, "viewBox").map(|v| v.split_whitespace().filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
        let (x0, y0, width, height) = match view[..] {
            [a, b, c, d] => (a, b, c, d),
            _ => (0.0, 0.0, number(root, "width")?, number(root, "height")?),
        };
        if width <= 0.0 || height <= 0.0 {
            return None;
        }

        let mut pins: Vec<(Id, f32, f32)> = Vec::new();
        let slugs: Vec<(String, Id)> = self.notes.iter().map(|n| (slug(&n.title), n.id)).collect();
        for tag in &tags {
            let Some(name) = attribute(tag, "id") else { continue };
            let wanted = slug(name);
            let Some(&(_, to)) = slugs.iter().find(|s| s.0 == wanted) else { continue };
            let middle = |centre: &str, edge: &str, size: &str| number(tag, centre).or_else(|| Some(number(tag, edge)? + number(tag, size).unwrap_or(0.0) / 2.0));
            if let (Some(x), Some(y)) = (middle("cx", "x", "width"), middle("cy", "y", "height")) {
                pins.push((to, (x - x0) / width, (y - y0) / height));
            }
        }
        // Drawn maps often have only text labels. Many labels in one column are
        // a legend, not places on the ground.
        let mut columns: std::collections::HashMap<&str, usize> = Default::default();
        for part in svg.split("<text").skip(1) {
            if let Some(x) = part.split_once('>').and_then(|(tag, _)| tag.split_once(" x=")).and_then(|(_, rest)| rest.get(1..)?.split(['"', '\'']).next()) {
                *columns.entry(x).or_default() += 1;
            }
        }
        for part in svg.split("<text").skip(1) {
            let Some((tag, rest)) = part.split_once('>') else { continue };
            let label = rest.split('<').next().unwrap_or("").trim().replace("&#39;", "'").replace("&apos;", "'").replace("&amp;", "&");
            if tag.split_once(" x=").and_then(|(_, rest)| rest.get(1..)?.split(['"', '\'']).next()).is_some_and(|x| columns.get(x).is_some_and(|&n| n >= 5)) {
                continue;
            }
            let tag = format!("text{tag}");
            let (Some(x), Some(y)) = (number(&tag, "x"), number(&tag, "y")) else { continue };
            let found = self.find(&label).or_else(|| self.find(&format!("The {label}")));
            // The title of a map is not a pin on it.
            let Some(to) = found.filter(|&to| to != id && self.note(to).kind == crate::Kind::Place) else { continue };
            if !pins.iter().any(|p| p.0 == to) {
                pins.push((to, (x - x0) / width, (y - y0) / height));
            }
        }
        for table in &note.parsed.tables {
            let Some([place, x, y]) = table.columns(["Place", "X %", "Y %"]) else { continue };
            for (_, row) in &table.rows {
                let to = row.get(place).and_then(|c| md::targets(c).first().and_then(|t| self.find(t)));
                let at = |i: usize| row.get(i).and_then(|c| c.parse::<f32>().ok()).map(|v| v / 100.0);
                if let (Some(to), Some(x), Some(y)) = (to, at(x), at(y)) {
                    pins.push((to, x, y));
                }
            }
        }
        Some(Map { image, ratio: width / height, pins })
    }
}

/// The places of a map and the routes between them, for drawing as a graph.
#[derive(Debug, Clone)]
pub struct PlaceGraph {
    /// A place, and where it is on the picture from 0 to 1. North is up.
    pub places: Vec<(Id, f32, f32)>,
    /// Two places, by their number in `places`, and how far apart they are.
    pub roads: Vec<(usize, usize, String)>,
}

impl World {
    /// Places keep their position on the map. A place that routes name but the
    /// map does not show is put where its distances best allow.
    pub fn place_graph(&self, map: &Map) -> PlaceGraph {
        let mut places: Vec<(Id, f32, f32)> = Vec::new();
        for &(id, x, y) in &map.pins {
            if !places.iter().any(|p| p.0 == id) {
                places.push((id, x, y));
            }
        }
        let pinned = places.len();
        // How much of the picture one kilometre takes, across its width.
        let apart = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + ((a.1 - b.1) / map.ratio).powi(2)).sqrt();
        let find = |places: &[(Id, f32, f32)], id: Id| places.iter().position(|p| p.0 == id);
        let mut scales: Vec<f32> = self
            .routes
            .iter()
            .filter(|r| r.km > 0.)
            .filter_map(|r| {
                let (a, b) = (places[find(&places, r.from)?], places[find(&places, r.to)?]);
                Some(apart((a.1, a.2), (b.1, b.2)) / r.km as f32)
            })
            .collect();
        scales.sort_by(f32::total_cmp);
        let scale = scales.get(scales.len() / 2).copied().unwrap_or(0.02);

        // Places off the picture that a route joins to a place on it.
        loop {
            let next = self.routes.iter().find_map(|r| match (find(&places, r.from), find(&places, r.to)) {
                (Some(a), None) => Some((a, r.to, r.km as f32)),
                (None, Some(b)) => Some((b, r.from, r.km as f32)),
                _ => None,
            });
            let Some((from, id, km)) = next else { break };
            // Away from the middle of the map, each at its own angle.
            let angle = (places[from].2 - 0.5).atan2(places[from].1 - 0.5) + 0.5 * (places.len() - pinned) as f32;
            let far = if km > 0. { km * scale } else { 0.12 };
            places.push((id, places[from].1 + far * angle.cos(), places[from].2 + far * angle.sin() * map.ratio));
        }
        // Then move only those, until their distances come out about right.
        for _ in 0..120 {
            for r in self.routes.iter().filter(|r| r.km > 0.) {
                let (Some(a), Some(b)) = (find(&places, r.from), find(&places, r.to)) else { continue };
                for (this, other) in [(a, b), (b, a)] {
                    if this < pinned {
                        continue;
                    }
                    let (t, o) = (places[this], places[other]);
                    let now = apart((t.1, t.2), (o.1, o.2)).max(1e-4);
                    let part = 0.1 * (r.km as f32 * scale - now) / now;
                    places[this].1 += (t.1 - o.1) * part;
                    places[this].2 += (t.2 - o.2) * part;
                }
            }
        }

        let mut roads: Vec<(usize, usize, String)> = Vec::new();
        for r in &self.routes {
            let (Some(a), Some(b)) = (find(&places, r.from), find(&places, r.to)) else { continue };
            if a == b || roads.iter().any(|x| (x.0, x.1) == (a, b) || (x.0, x.1) == (b, a)) {
                continue;
            }
            let label = match r.minutes {
                _ if r.km > 0. => format!("{} km", (r.km * 10.).round() / 10.),
                Some(minutes) => format!("{} min", minutes.round()),
                None => String::new(),
            };
            roads.push((a, b, label));
        }
        PlaceGraph { places, roads }
    }
}
