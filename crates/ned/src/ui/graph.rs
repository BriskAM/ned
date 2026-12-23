//! The link graphs. The same world always gives the same picture.

use super::web::{Dot, Edge, Web};
use crate::theme::Palette;
use ned_core::{Id, Kind, World};

fn dot(world: &World, id: Id, at: (f32, f32), big: bool, p: Palette) -> Dot {
    let note = world.note(id);
    Dot { id, at, label: note.title.clone(), colour: p.kind(note.kind), big, quiet: false }
}

fn edge(a: usize, b: usize) -> Edge {
    Edge { a, b, label: None, lit: false }
}

/// One note in the middle, its neighbours around it. `None` when it has none.
pub fn local(world: &World, centre: Id, p: Palette) -> Option<Web> {
    let around: Vec<Id> = world.neighbors(centre).into_iter().map(|e| e.to).filter(|id| !matches!(world.note(*id).kind, Kind::Reference | Kind::Chapter)).take(10).collect();
    if around.is_empty() {
        return None;
    }
    let n = around.len() as f32;
    let mut dots = vec![dot(world, centre, (0.5, 0.48), true, p)];
    let mut edges = Vec::new();
    for (i, id) in around.iter().enumerate() {
        let angle = std::f32::consts::TAU * i as f32 / n - std::f32::consts::FRAC_PI_2 + 0.3;
        // Every second node sits a little closer, so labels collide less.
        let r = if i % 2 == 0 { 1.0 } else { 0.78 };
        dots.push(dot(world, *id, (0.5 + 0.34 * r * angle.cos(), 0.48 + 0.40 * r * angle.sin()), false, p));
        edges.push(edge(0, i + 1));
    }
    for a in 1..dots.len() {
        for b in a + 1..dots.len() {
            let joined = |x: Id, y: Id| world.links_from(x).iter().any(|e| e.to == y);
            if joined(dots[a].id, dots[b].id) || joined(dots[b].id, dots[a].id) {
                edges.push(edge(a, b));
            }
        }
    }
    Some(Web { key: format!("note-{}", world.note(centre).path.display()), dots, edges, ratio: None, named: true })
}

/// The most linked entries of the world, and where each one sits.
pub struct Layout {
    ids: Vec<Id>,
    at: Vec<(f32, f32)>,
    edges: Vec<(usize, usize)>,
}

/// Above this many entries the picture stops being readable, and slow.
const MOST: usize = 140;

/// A simple force layout. It is computed once for each version of the world.
pub fn layout(world: &World) -> Layout {
    let mut ids: Vec<Id> = world.notes.iter().filter(|n| !matches!(n.kind, Kind::Reference | Kind::Chapter)).map(|n| n.id).collect();
    if ids.len() > MOST {
        ids.sort_by_key(|&id| std::cmp::Reverse(world.links_from(id).len() + world.links_to(id).len()));
        ids.truncate(MOST);
    }
    let mut edges = Vec::new();
    for (a, &id) in ids.iter().enumerate() {
        for edge in world.links_from(id) {
            if let Some(b) = ids.iter().position(|&x| x == edge.to) {
                edges.push((a, b));
            }
        }
    }
    let n = ids.len().max(1) as f32;
    let mut at: Vec<(f32, f32)> = (0..ids.len())
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / n;
            (angle.cos(), angle.sin())
        })
        .collect();
    let k = (4.0 / n).sqrt();
    for step in 0..160 {
        let mut push = vec![(0.0f32, 0.0f32); at.len()];
        for a in 0..at.len() {
            for b in 0..at.len() {
                if a != b {
                    let (dx, dy) = (at[a].0 - at[b].0, at[a].1 - at[b].1);
                    let d2 = (dx * dx + dy * dy).max(0.01);
                    push[a].0 += dx * k * k / d2;
                    push[a].1 += dy * k * k / d2;
                }
            }
            // A weak pull to the middle keeps loose notes on the picture.
            push[a].0 -= at[a].0 * 0.3;
            push[a].1 -= at[a].1 * 0.3;
        }
        for &(a, b) in &edges {
            let (dx, dy) = (at[a].0 - at[b].0, at[a].1 - at[b].1);
            let d = (dx * dx + dy * dy).sqrt();
            push[a].0 -= dx * d / k * 0.5;
            push[a].1 -= dy * d / k * 0.5;
            push[b].0 += dx * d / k * 0.5;
            push[b].1 += dy * d / k * 0.5;
        }
        let limit = 0.1 * (1.0 - step as f32 / 160.0);
        for (node, p) in at.iter_mut().zip(push) {
            let len = (p.0 * p.0 + p.1 * p.1).sqrt().max(1e-6);
            node.0 += p.0 / len * len.min(limit);
            node.1 += p.1 / len * len.min(limit);
        }
    }
    let fit = |values: Vec<f32>| -> Vec<f32> {
        let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        values.iter().map(|v| 0.1 + 0.8 * (v - lo) / (hi - lo).max(1e-6)).collect()
    };
    let xs = fit(at.iter().map(|a| a.0).collect());
    let ys = fit(at.iter().map(|a| a.1).collect());
    Layout { at: xs.into_iter().zip(ys).collect(), ids, edges }
}

pub fn whole(world: &World, layout: &Layout, current: Option<Id>, p: Palette) -> Web {
    let dots = layout.ids.iter().zip(&layout.at).map(|(&id, &at)| dot(world, id, at, current == Some(id), p)).collect();
    let edges = layout.edges.iter().map(|&(a, b)| edge(a, b)).collect();
    Web { key: "project".into(), dots, edges, ratio: None, named: layout.ids.len() <= 14 }
}
