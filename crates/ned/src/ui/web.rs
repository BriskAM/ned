//! A graph you can play with, like Obsidian's. Scroll or pinch to zoom, drag
//! the back to move, drag a dot to pull it and its neighbours. Point at a dot to
//! light up what it joins. A double click on the back sets it straight again.

use crate::app::Ned;
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::Id;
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
        let at: Vec<(f32, f32)> = web
            .dots
            .iter()
            .map(|d| {
                let moved = view.moved.get(&d.id).copied().unwrap_or_default();
                (w / 2. + (d.at.0 + moved.0 - 0.5) * bw * zoom + view.pan.0, h / 2. + (d.at.1 + moved.1 - 0.5) * bh * zoom + view.pan.1)
            })
            .collect();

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

        let (wheel, pinch, moving, down, up) = (web.key.clone(), web.key.clone(), web.key.clone(), web.key.clone(), web.key.clone());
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
                    cx.notify();
                    return;
                }
                // A dot that was pressed has taken the drag already.
                if view.drag.is_none() {
                    view.drag = Some((None, event.position));
                    view.dragged = false;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _, _, _| this.web_view(&up).drag = None));

        let neighbours: HashMap<Id, Vec<Id>> = web.edges.iter().fold(HashMap::new(), |mut map, e| {
            map.entry(web.dots[e.a].id).or_insert_with(Vec::new).push(web.dots[e.b].id);
            map.entry(web.dots[e.b].id).or_insert_with(Vec::new).push(web.dots[e.a].id);
            map
        });
        area = area.on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            let view = this.web_view(&moving);
            let Some((dot, last)) = view.drag else { return };
            if event.pressed_button != Some(MouseButton::Left) {
                view.drag = None;
                return;
            }
            let step = event.position - last;
            let (dx, dy) = (f32::from(step.x), f32::from(step.y));
            if !view.dragged && dx.abs() + dy.abs() < 3. {
                return;
            }
            view.dragged = true;
            view.drag = Some((dot, event.position));
            match dot {
                None => view.pan = (view.pan.0 + dx, view.pan.1 + dy),
                Some(id) => {
                    let (dx, dy) = (dx / (bw * view.zoom), dy / (bh * view.zoom));
                    // Its neighbours follow a part of the way, as on springs.
                    let pulled = neighbours.get(&id).into_iter().flatten().map(|&n| (n, 0.3));
                    for (n, part) in [(id, 1.0)].into_iter().chain(pulled) {
                        let moved = view.moved.entry(n).or_default();
                        *moved = (moved.0 + dx * part, moved.1 + dy * part);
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

        for (i, dot) in web.dots.into_iter().enumerate() {
            let id = dot.id;
            let lit = near.contains(&i);
            let faded = hovered.is_some() && !lit;
            let size = if dot.big || hovered == Some(i) { 12. } else { 8. };
            let name = (web.named && !dot.quiet) || zoom >= 1.6 || lit || dot.big;
            let (press, over, click) = (web.key.clone(), web.key.clone(), web.key.clone());
            let on_dot = on_dot.clone();
            area = area.child(
                div()
                    .absolute()
                    .left(px(at[i].0 - 60.))
                    .top(px(at[i].1 - 7.))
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
                            .size(px(14.))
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
