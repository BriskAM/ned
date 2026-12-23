//! A graph you can play with, like Obsidian's. Scroll or pinch to zoom, drag
//! the back to move, drag a dot to pull it about. Point at a dot to light up what
//! it joins. A double click on the back sets it straight again. Link graphs move
//! by their own forces. A graph with true places, such as a map, stays put.

use crate::app::Ned;
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::Id;
use ned_core::force::{Force, radius};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How one graph is looked at.
#[derive(Clone, Default)]
pub struct WebView {
    pub zoom: f32,
    pub pan: (f32, f32),
    /// Dots that were dragged, and how far, in parts of the picture.
    moved: HashMap<Id, (f32, f32)>,
    hover: Option<Id>,
    /// The dot that is held, or `None` for the back, and where the pointer was.
    drag: Option<(Option<Id>, Point<Pixels>)>,
    dragged: bool,
}

/// The moving state of one link graph.
pub struct Sim {
    force: Force,
    ids: Vec<Id>,
    edges: Vec<(usize, usize)>,
    /// How much it was shrunk or grown to fit its box, across and down. Set
    /// again when the box changes size.
    fit: (f32, f32),
    fitted: (f32, f32),
    held: Option<Id>,
}

/// Steps run before a new graph is first seen, so it opens nearly at rest.
const HEAD_START: usize = 120;

pub struct Dot {
    pub id: Id,
    /// From 0 to 1 in each direction.
    pub at: (f32, f32),
    pub label: String,
    pub colour: Hsla,
    pub big: bool,
    /// Its name waits for the pointer or a zoom, so as not to cover another.
    pub quiet: bool,
}

pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub label: Option<String>,
    /// On the way that was asked for.
    pub lit: bool,
}

pub struct Web {
    pub key: String,
    pub dots: Vec<Dot>,
    pub edges: Vec<Edge>,
    /// Width divided by height, when the places of the dots are true to life.
    pub ratio: Option<f32>,
    /// All names show, and not only those near the pointer.
    pub named: bool,
}

pub type OnDot = Rc<dyn Fn(&mut Ned, Id, &ClickEvent, &mut Window, &mut Context<Ned>)>;

impl Ned {
    fn web_view(&mut self, key: &str) -> &mut WebView {
        self.webs.entry(key.to_string()).or_insert_with(|| WebView { zoom: 1., ..Default::default() })
    }

    pub(super) fn web(&self, web: Web, on_dot: OnDot, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let view = self.webs.get(&web.key).cloned().unwrap_or(WebView { zoom: 1., ..Default::default() });
        let held = self.web_bounds.borrow().get(&web.key).copied();
        let (w, h) = held.map_or((300., 300.), |b| (f32::from(b.size.width), f32::from(b.size.height)));
        // The box that the parts 0 to 1 stand for, centred, with room for names.
        let (bw, bh) = match web.ratio {
            Some(ratio) => {
                let width = w.min(h * ratio) * 0.92;
                (width, width / ratio)
            }
            None => (w * 0.9, h * 0.9),
        };
        let zoom = view.zoom;
        let mut moving = false;
        let at: Vec<(f32, f32)> = if web.ratio.is_some() {
            web.dots
                .iter()
                .map(|d| {
                    let moved = view.moved.get(&d.id).copied().unwrap_or_default();
                    (w / 2. + (d.at.0 + moved.0 - 0.5) * bw * zoom + view.pan.0, h / 2. + (d.at.1 + moved.1 - 0.5) * bh * zoom + view.pan.1)
                })
                .collect()
        } else {
            let mut sims = self.sims.borrow_mut();
            let ids: Vec<Id> = web.dots.iter().map(|d| d.id).collect();
            let edges: Vec<(usize, usize)> = web.edges.iter().map(|e| (e.a, e.b)).collect();
            let stale = sims.get(&web.key).is_none_or(|sim| sim.ids != ids || sim.edges != edges);
            if stale {
                // Dots that were there already start where they were.
                let old: HashMap<Id, (f32, f32)> = sims.get(&web.key).map(|s| s.ids.iter().copied().zip(s.force.at.iter().copied()).collect()).unwrap_or_default();
                let start = web.dots.iter().map(|d| old.get(&d.id).copied().unwrap_or(((d.at.0 - 0.5) * 320., (d.at.1 - 0.5) * 320.))).collect();
                let mut force = Force::new(start, edges.clone());
                for _ in 0..HEAD_START {
                    force.step(None);
                }
                sims.insert(web.key.clone(), Sim { force, ids, edges, fit: (0., 0.), fitted: (0., 0.), held: None });
            }
            let sim = sims.get_mut(&web.key).expect("it was just put there");
            if sim.force.moving() {
                let held = sim.held.and_then(|id| sim.ids.iter().position(|&x| x == id));
                sim.force.step(held);
                moving = true;
            }
            // Shrunk to fit once the box is known, and then left alone, so
            // that the picture does not breathe as the dots move.
            if held.is_some() && sim.fitted != (w, h) {
                sim.fitted = (w, h);
                let wide = sim.force.at.iter().map(|p| p.0.abs()).fold(1., f32::max);
                let tall = sim.force.at.iter().map(|p| p.1.abs()).fold(1., f32::max);
                let (across, down) = ((w / 2. - 44.) / wide, (h / 2. - 28.) / tall);
                // A tall or wide box may stretch the picture a little to fill it.
                let both = across.min(down);
                sim.fit = (across.min(both * 1.6).clamp(0.25, 1.4), down.min(both * 1.6).clamp(0.25, 1.4));
            }
            let (across, down) = if sim.fit.0 == 0. { (zoom, zoom) } else { (sim.fit.0 * zoom, sim.fit.1 * zoom) };
            sim.force.at.iter().map(|p| (w / 2. + p.0 * across + view.pan.0, h / 2. + p.1 * down + view.pan.1)).collect()
        };

        let hovered = view.hover.and_then(|id| web.dots.iter().position(|d| d.id == id));
        let near: HashSet<usize> = hovered.into_iter().flat_map(|i| web.edges.iter().filter_map(move |e| (e.a == i).then_some(e.b).or((e.b == i).then_some(e.a))).chain([i])).collect();
        let lines: Vec<((f32, f32), (f32, f32), Hsla, f32)> = web
            .edges
            .iter()
            .map(|e| {
                let on = e.lit || hovered.is_some_and(|i| e.a == i || e.b == i);
                let colour = if on { p.accent } else if hovered.is_some() { p.border.opacity(0.35) } else { p.muted.opacity(0.35) };
                (at[e.a], at[e.b], colour, if on { 1.5 } else { 1. })
            })
            .collect();

        let store = self.web_bounds.clone();
        let entity = cx.entity_id();
        let name = web.key.clone();
        let drawing = canvas(
            move |bounds, _, cx| {
                // Draw once more when the box is first known or has changed.
                if store.borrow_mut().insert(name.clone(), bounds) != Some(bounds) {
                    cx.notify(entity);
                }
            },
            move |bounds, _, window, _| {
                if moving {
                    window.request_animation_frame();
                }
                let to = |(x, y): (f32, f32)| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
                for (a, b, colour, width) in &lines {
                    let mut path = PathBuilder::stroke(px(*width));
                    path.move_to(to(*a));
                    path.line_to(to(*b));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, *colour);
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let (wheel, pinch, dragging, down, up, out) = (web.key.clone(), web.key.clone(), web.key.clone(), web.key.clone(), web.key.clone(), web.key.clone());
        let mut area = div()
            .id(SharedString::from(format!("web-{}", web.key)))
            .relative()
            .size_full()
            .overflow_hidden()
            .cursor_grab()
            .child(drawing)
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                this.zoom_web(&wheel, (f32::from(delta.y) / 250.).exp(), event.position, cx);
                cx.stop_propagation();
            }))
            .on_pinch(cx.listener(move |this, event: &PinchEvent, _, cx| {
                this.zoom_web(&pinch, 1. + event.delta, event.position, cx);
                cx.stop_propagation();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                let view = this.web_view(&down);
                if event.click_count == 2 && view.drag.is_none() {
                    *view = WebView { zoom: 1., ..Default::default() };
                    this.sims.borrow_mut().remove(&down);
                    cx.notify();
                    return;
                }
                // A dot that was pressed has taken the drag already.
                if view.drag.is_none() {
                    view.drag = Some((None, event.position));
                    view.dragged = false;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _, _, _| this.drop_dot(&up)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _, _, _| this.drop_dot(&out)));

        let neighbours: HashMap<Id, Vec<Id>> = web.edges.iter().fold(HashMap::new(), |mut map, e| {
            map.entry(web.dots[e.a].id).or_insert_with(Vec::new).push(web.dots[e.b].id);
            map.entry(web.dots[e.b].id).or_insert_with(Vec::new).push(web.dots[e.a].id);
            map
        });
        area = area.on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            let view = this.web_view(&dragging);
            let Some((dot, last)) = view.drag else { return };
            if event.pressed_button != Some(MouseButton::Left) {
                this.drop_dot(&dragging);
                return;
            }
            let step = event.position - last;
            let (dx, dy) = (f32::from(step.x), f32::from(step.y));
            if !view.dragged && dx.abs() + dy.abs() < 3. {
                return;
            }
            view.dragged = true;
            view.drag = Some((dot, event.position));
            let zoom = view.zoom;
            match dot {
                None => view.pan = (view.pan.0 + dx, view.pan.1 + dy),
                Some(id) => {
                    let mut sims = this.sims.borrow_mut();
                    if let Some(sim) = sims.get_mut(&dragging) {
                        // The rest follow by their own springs.
                        sim.held = Some(id);
                        sim.force.warm();
                        let (across, down) = if sim.fit.0 == 0. { (zoom, zoom) } else { (sim.fit.0 * zoom, sim.fit.1 * zoom) };
                        if let Some(i) = sim.ids.iter().position(|&x| x == id) {
                            sim.force.at[i].0 += dx / across;
                            sim.force.at[i].1 += dy / down;
                        }
                    } else {
                        drop(sims);
                        // A map: only this place moves.
                        let moved = this.web_view(&dragging).moved.entry(id).or_default();
                        *moved = (moved.0 + dx / (bw * zoom), moved.1 + dy / (bh * zoom));
                    }
                }
            }
            cx.notify();
        }));

        // Names on the lines, such as distances.
        for edge in &web.edges {
            let Some(label) = &edge.label else { continue };
            let on = edge.lit || hovered.is_some_and(|i| edge.a == i || edge.b == i);
            if !(on || (web.named && hovered.is_none())) {
                continue;
            }
            let (a, b) = (at[edge.a], at[edge.b]);
            area = area.child(
                div()
                    .absolute()
                    .left(px((a.0 + b.0) / 2. - 40.))
                    .top(px((a.1 + b.1) / 2. - 7.))
                    .w(px(80.))
                    .flex()
                    .justify_center()
                    .text_size(rems(10. / 14.))
                    .child(div().px_1().rounded_sm().bg(p.panel).text_color(if on { p.text } else { p.muted }).child(label.clone())),
            );
        }

        let mut links = vec![0usize; web.dots.len()];
        for edge in &web.edges {
            links[edge.a] += 1;
            links[edge.b] += 1;
        }
        // A name shows only where it covers no other. The pointed one comes
        // first, then its neighbours, then the busiest.
        let mut order: Vec<usize> = (0..web.dots.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse((hovered == Some(i), near.contains(&i), web.dots[i].big, links[i])));
        let mut taken: Vec<(f32, f32, f32)> = Vec::new();
        let mut named = vec![false; web.dots.len()];
        for i in order {
            let dot = &web.dots[i];
            let lit = near.contains(&i);
            let wanted = lit || dot.big || ((web.named || zoom >= 1.2 || links[i] >= 4) && !dot.quiet) || zoom >= 1.6;
            if !wanted || (hovered.is_some() && !lit) {
                continue;
            }
            let (x, y, half) = (at[i].0, at[i].1 + 14., dot.label.chars().count() as f32 * 2.8 + 2.);
            let covers = taken.iter().any(|&(ox, oy, other)| (x - ox).abs() < half + other && (y - oy).abs() < 12.) || at.iter().enumerate().any(|(j, &(ox, oy))| j != i && (x - ox).abs() < half + 4. && (y - oy).abs() < 8.);
            if covers && hovered != Some(i) && !dot.big {
                continue;
            }
            taken.push((x, y, half));
            named[i] = true;
        }

        for (i, dot) in web.dots.into_iter().enumerate() {
            let id = dot.id;
            let lit = near.contains(&i);
            let faded = hovered.is_some() && !lit;
            // More links, a larger dot.
            let size = 2. * radius(links[i]) * zoom.sqrt().clamp(0.8, 1.8) + if dot.big || hovered == Some(i) { 3. } else { 0. };
            let name = named[i];
            let (press, over, click) = (web.key.clone(), web.key.clone(), web.key.clone());
            let on_dot = on_dot.clone();
            area = area.child(
                div()
                    .absolute()
                    .left(px(at[i].0 - 60.))
                    .top(px(at[i].1 - size.max(14.) / 2.))
                    .w(px(120.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .when(faded, |d| d.opacity(0.25))
                    .child(
                        div()
                            .id(("dot", id))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(size.max(14.)))
                            .cursor_pointer()
                            .child(div().size(px(size)).rounded_full().bg(dot.colour))
                            .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                                let view = this.web_view(&over);
                                // A held dot stays lit while the pointer runs ahead.
                                if view.drag.is_none() {
                                    view.hover = inside.then_some(id);
                                    cx.notify();
                                }
                            }))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _, _| {
                                let view = this.web_view(&press);
                                view.drag = Some((Some(id), event.position));
                                view.dragged = false;
                            }))
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                // The end of a drag is not a click.
                                if !this.web_view(&click).dragged {
                                    on_dot(this, id, event, window, cx);
                                }
                            })),
                    )
                    .when(name, |d| d.child(div().text_size(rems(10. / 14.)).whitespace_nowrap().text_color(if lit || dot.big { p.text } else { p.muted }).child(dot.label.clone()))),
            );
        }
        area
    }

    /// Lets go of a held dot.
    fn drop_dot(&mut self, key: &str) {
        self.web_view(key).drag = None;
        if let Some(sim) = self.sims.borrow_mut().get_mut(key) {
            sim.held = None;
        }
    }

    /// Zooms by `factor`, and keeps the point under `at` still.
    fn zoom_web(&mut self, key: &str, factor: f32, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(bounds) = self.web_bounds.borrow().get(key).copied() else { return };
        let view = self.web_view(key);
        let zoom = (view.zoom * factor).clamp(0.4, 8.);
        let k = zoom / view.zoom;
        let (x, y) = (f32::from(at.x - bounds.center().x), f32::from(at.y - bounds.center().y));
        view.pan = (x - (x - view.pan.0) * k, y - (y - view.pan.1) * k);
        view.zoom = zoom;
        cx.notify();
    }
}
