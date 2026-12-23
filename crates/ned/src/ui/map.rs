//! A map picture with its places on it. A click shows the way there from the
//! start place, drawn over the picture. Pinch or ⌘ scroll to zoom, scroll or
//! drag to move.

use super::bottom::hours;
use super::web::{Dot, Edge, OnDot, Web};
use super::{chip, icon};
use crate::app::Ned;
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, map::Map, travel};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where one map is looked at. `pan` moves the centred picture.
#[derive(Clone, Copy)]
pub struct MapView {
    pub zoom: f32,
    pub pan: (f32, f32),
}

impl Default for MapView {
    fn default() -> MapView {
        MapView { zoom: 1., pan: (0., 0.) }
    }
}

/// The picture is drawn this wide, so that it stays sharp when zoomed.
const DRAWN: f32 = 2400.;

/// The width that the root of an SVG file gives.
fn svg_width(path: &Path) -> Option<f32> {
    use std::io::Read as _;
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(2048).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    let tag = head[head.find("<svg")?..].split('>').next()?;
    let value = tag.split_once(" width=")?.1;
    let quote = value.chars().next()?;
    value[1..].split(quote).next()?.trim_end_matches("px").parse().ok()
}

/// The SVG with a fixed large size on its root.
fn enlarged(svg: &str, ratio: f32) -> Option<String> {
    let start = svg.find("<svg")?;
    let end = start + svg[start..].find('>')?;
    let mut tag = svg[start..end].to_string();
    let mut old = (None, None);
    for (name, slot) in [(" width=", 0), (" height=", 1)] {
        let Some(at) = tag.find(name) else { continue };
        let from = at + name.len() + 1;
        let quote = tag[from - 1..].chars().next()?;
        let to = from + tag[from..].find(quote)?;
        let value = tag[from..to].trim_end_matches("px").parse::<f32>().ok();
        if slot == 0 { old.0 = value } else { old.1 = value }
        tag.replace_range(at..=to, "");
    }
    if !tag.contains("viewBox") {
        tag.push_str(&format!(" viewBox=\"0 0 {} {}\"", old.0?, old.1?));
    }
    tag.push_str(&format!(" width=\"{DRAWN}\" height=\"{}\"", (DRAWN / ratio).round()));
    Some(format!("{}{tag}{}", &svg[..start], &svg[end..]))
}

impl Ned {
    fn map_image(&self, path: &Path, ratio: f32, cx: &mut Context<Self>) -> Option<ImageSource> {
        if crate::media::is_heavy(path) {
            return self.drawable(path, cx).map(ImageSource::from);
        }
        Some(self.light_map(path, ratio))
    }

    fn light_map(&self, path: &Path, ratio: f32) -> ImageSource {
        // A large drawing is sharp as it is, and its own loading copes with
        // pictures inside it.
        if svg_width(path).is_some_and(|w| w >= DRAWN / 2.) {
            return path.to_path_buf().into();
        }
        let mut cache = self.map_images.borrow_mut();
        let found = cache.get(path).cloned().or_else(|| {
            let svg = enlarged(&std::fs::read_to_string(path).ok()?, ratio)?;
            let image = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
            cache.insert(path.to_path_buf(), image.clone());
            Some(image)
        });
        match found {
            Some(image) => image.into(),
            None => path.to_path_buf().into(),
        }
    }

    /// The box of the map, and the size of the picture at no zoom.
    fn map_box(&self, pane: usize, ratio: f32) -> (Bounds<Pixels>, f32) {
        let bounds = self.map_bounds.borrow().get(&pane).copied().unwrap_or(Bounds::new(point(px(0.), px(0.)), size(px(700.), px(500.))));
        let fit = f32::from(bounds.size.width).min(f32::from(bounds.size.height) * ratio) * 0.98;
        (bounds, fit.max(100.))
    }

    /// Zooms by `factor`, and keeps the point under `at` still.
    pub fn zoom_map(&mut self, path: &PathBuf, pane: usize, ratio: f32, factor: f32, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let (bounds, fit) = self.map_box(pane, ratio);
        let view = self.maps.entry(path.clone()).or_default();
        let zoom = (view.zoom * factor).clamp(0.5, 12.);
        let k = zoom / view.zoom;
        let at = at.unwrap_or(bounds.center());
        // From the middle of the box.
        let (x, y) = (f32::from(at.x - bounds.center().x), f32::from(at.y - bounds.center().y));
        debug_assert!(fit > 0.);
        view.pan = (x - (x - view.pan.0) * k, y - (y - view.pan.1) * k);
        view.zoom = zoom;
        cx.notify();
    }

    /// Width divided by height of a picture file, read once.
    pub fn ratio(&self, path: &Path) -> f32 {
        *self.ratios.borrow_mut().entry(path.to_path_buf()).or_insert_with(|| {
            let out = std::process::Command::new("/usr/bin/sips").args(["-g", "pixelWidth", "-g", "pixelHeight"]).arg(path).output();
            let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            let read = |key: &str| text.lines().find_map(|l| l.trim().strip_prefix(key)?.trim().parse::<f32>().ok());
            match (read("pixelWidth:"), read("pixelHeight:")) {
                (Some(w), Some(h)) if h > 0. => w / h,
                _ => 1.5,
            }
        })
    }

    pub(super) fn zoom_bar(&self, mut bar: Div, key: &Path, pane: usize, ratio: f32, p: Palette, cx: &mut Context<Self>) -> Div {
        for (label, factor) in [("−", 1. / 1.4), ("+", 1.4), ("Fit", 0.)] {
            let key = key.to_path_buf();
            bar = bar.child(chip((label, pane), false, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                if factor == 0. {
                    this.maps.remove(&key);
                    cx.notify();
                } else {
                    this.zoom_map(&key, pane, ratio, factor, None, cx);
                }
            })));
        }
        bar
    }

    /// A box in which a picture is zoomed and moved.
    pub(super) fn zoom_area(&self, pane: usize, key: &Path, ratio: f32, picture: Div, cx: &mut Context<Self>) -> Stateful<Div> {
        let key = key.to_path_buf();
        let view = self.maps.get(&key).copied().unwrap_or_default();
        let (bounds, fit) = self.map_box(pane, ratio);
        let width = fit * view.zoom;
        let left = (f32::from(bounds.size.width) - width) / 2. + view.pan.0;
        let top = (f32::from(bounds.size.height) - width / ratio) / 2. + view.pan.1;
        let picture = picture.absolute().left(px(left)).top(px(top)).w(px(width)).h(px(width / ratio));
        let store = self.map_bounds.clone();
        let entity = cx.entity_id();
        let measure = canvas(
            move |bounds, _, cx| {
                // Draw once more when the box is first known or has changed.
                if store.borrow_mut().insert(pane, bounds) != Some(bounds) {
                    cx.notify(entity);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();
        let (pinch_key, wheel_key, move_key) = (key.clone(), key.clone(), key);
        let area = div()
            .id(("map-box", pane))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .on_pinch(cx.listener(move |this, event: &PinchEvent, _, cx| {
                this.zoom_map(&pinch_key, pane, ratio, 1. + event.delta, Some(event.position), cx);
                cx.stop_propagation();
            }))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                if event.modifiers.platform {
                    this.zoom_map(&wheel_key, pane, ratio, (f32::from(delta.y) / 200.).exp(), Some(event.position), cx);
                } else {
                    let view = this.maps.entry(wheel_key.clone()).or_default();
                    view.pan = (view.pan.0 + f32::from(delta.x), view.pan.1 + f32::from(delta.y));
                    cx.notify();
                }
                // The map takes the scroll, so nothing behind it moves.
                cx.stop_propagation();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, _, _| {
                this.map_drag = Some(event.position);
                this.map_moved = false;
            }))
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                let Some(last) = this.map_drag else { return };
                if event.pressed_button != Some(MouseButton::Left) {
                    this.map_drag = None;
                    return;
                }
                let step = event.position - last;
                if !this.map_moved && f32::from(step.x).abs() + f32::from(step.y).abs() < 4. {
                    return;
                }
                this.map_moved = true;
                this.map_drag = Some(event.position);
                let view = this.maps.entry(move_key.clone()).or_default();
                view.pan = (view.pan.0 + f32::from(step.x), view.pan.1 + f32::from(step.y));
                cx.notify();
            }))
            .child(measure)
            .child(picture);
        area
    }

    pub(super) fn map_view(&self, pane: usize, note: Id, map: Map, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let world = &self.world;
        let key = world.note(note).path.clone();
        let view = self.maps.get(&key).copied().unwrap_or_default();
        let on_map = |id: Id| map.pins.iter().find(|pin| pin.0 == id);
        let from = self.origin().map(|id| travel::routed_place(world, &world.routes, id)).filter(|&id| on_map(id).is_some());
        let reach = from.map(|from| travel::reach(world, from, &[], self.month.as_deref()));
        let target = self.travel_to.as_ref().and_then(|path| world.find_path(path)).filter(|&id| on_map(id).is_some() && Some(id) != from);
        let trip = target.and_then(|to| reach.as_ref()?.to(world, to));

        let way: Vec<((f32, f32), (f32, f32))> = trip
            .iter()
            .flat_map(|t| &t.legs)
            .filter_map(|leg| Some((on_map(leg.from)?, on_map(leg.to)?)))
            .map(|(a, b)| ((a.1, a.2), (b.1, b.2)))
            .collect();
        let line = p.accent;
        let ratio = map.ratio;
        let drawn = self.map_image(&map.image, ratio, cx).map(|source| img(source).size_full());
        let waiting = drawn.is_none().then(|| div().size_full().flex().items_center().justify_center().text_color(p.muted).child("Drawing the map…"));
        let mut picture = div().children(drawn).children(waiting).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    for (a, b) in &way {
                        let at = |(x, y): (f32, f32)| point(bounds.origin.x + bounds.size.width * x, bounds.origin.y + bounds.size.height * y);
                        let mut path = PathBuilder::stroke(px(2.5));
                        path.move_to(at(*a));
                        path.line_to(at(*b));
                        if let Ok(path) = path.build() {
                            window.paint_path(path, line);
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        );
        // The same map as a graph: true places, and roads with their lengths.
        let graph = self.map_graph.then(|| {
            let held = world.place_graph(&map);
            let dots = held
                .places
                .iter()
                .map(|&(id, x, y)| {
                    let chosen = Some(id) == from || Some(id) == target;
                    // A place inside another one here, such as an inn in a town.
                    let quiet = world.links_from(id).iter().any(|e| e.label.eq_ignore_ascii_case("Part of") && held.places.iter().any(|p| p.0 == e.to));
                    Dot { id, at: (x, y), label: world.note(id).title.clone(), colour: if chosen { p.accent } else { p.kind(world.note(id).kind) }, big: chosen, quiet }
                })
                .collect();
            let lit = |a: Id, b: Id| trip.iter().flat_map(|t| &t.legs).any(|l| (l.from, l.to) == (a, b) || (l.from, l.to) == (b, a));
            let edges = held.roads.into_iter().map(|(a, b, label)| Edge { a, b, lit: lit(held.places[a].0, held.places[b].0), label: (!label.is_empty()).then_some(label) }).collect();
            Web { key: format!("map-{}", key.display()), dots, edges, ratio: Some(ratio), named: true }
        });
        for (i, &(id, x, y)) in map.pins.iter().enumerate() {
            let chosen = Some(id) == target;
            let start = Some(id) == from;
            let time = reach.as_ref().filter(|_| !start).and_then(|r| r.to(world, id)).map(|t| hours(t.hours));
            let dot = div().size(px(if start || chosen { 13. } else { 9. })).rounded_full().border_2().border_color(white()).bg(if start || chosen { p.accent } else { black() });
            let label = div()
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .rounded_sm()
                .whitespace_nowrap()
                .text_size(rems(11./14.))
                .bg(p.panel)
                .border_1()
                .border_color(if chosen { p.accent } else { p.border })
                .child(world.note(id).title.clone())
                .children(time.map(|t| div().text_color(p.muted).child(t)));
            // A place inside another pinned place, such as an inn in a town,
            // gets a small dot. So do all places of a crowded map until zoomed.
            let inside = world.links_from(id).iter().any(|e| e.label.eq_ignore_ascii_case("Part of") && on_map(e.to).is_some());
            let crowded = map.pins.len() > 24 && view.zoom < 2.;
            let label = (!(inside || crowded) || chosen || start || view.zoom >= 2.).then_some(label);
            let path = world.note(id).path.clone();
            picture = picture.child(
                div()
                    .id(("pin", pane * 100_000 + i))
                    .absolute()
                    .left(relative(x))
                    .top(relative(y))
                    .ml(px(-80.))
                    .mt(px(-7.))
                    .w(rems(160./14.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .cursor_pointer()
                    .child(dot)
                    .children(label)
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        // The end of a drag is not a click.
                        if this.map_moved {
                            return;
                        }
                        if event.modifiers().platform {
                            this.open_popup(id, cx);
                        } else {
                            this.travel_to = Some(path.clone());
                            cx.notify();
                        }
                    })),
            );
        }

        let name = |id: Id| world.note(id).title.clone();
        let mut bar = div().flex().flex_none().w_full().items_center().gap_2().h(rems(super::HEAD)).px_3().text_sm();
        bar = match (from, target) {
            (Some(from), Some(to)) => {
                let summary = trip.as_ref().map_or("no route".to_string(), |t| format!("{}, {} day(s)", hours(t.hours), t.days));
                let start = world.note(to).path.clone();
                bar.child(icon(IconName::Route, p.muted))
                    .child(format!("{} → {}", name(from), name(to)))
                    .child(div().text_color(p.muted).child(summary))
                    .child(div().flex_1())
                    .child(chip(("start-here", pane), false, p).child("Start here").on_click(cx.listener(move |this, _, _, cx| {
                        this.travel_from = Some(start.clone());
                        this.travel_to = None;
                        cx.notify();
                    })))
                    .child(chip(("open-pin", pane), false, p).child("Open").on_click(cx.listener(move |this, _, _, cx| this.open_popup(to, cx))))
            }
            (Some(from), None) => bar.text_color(p.muted).child(format!("Times from {}. Click a place to see the way.", name(from))).child(div().flex_1()),
            _ => bar.text_color(p.muted).child("⌘ click a place to open it.").child(div().flex_1()),
        };
        for (i, (label, on)) in [("Picture", false), ("Graph", true)].into_iter().enumerate() {
            bar = bar.child(chip(("map-as", pane * 10 + i), self.map_graph == on, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.map_graph = on;
                cx.notify();
            })));
        }
        let area = match graph {
            Some(web) => {
                let pick: OnDot = std::rc::Rc::new(|this, id, event, _, cx| {
                    if event.modifiers().platform {
                        this.open_popup(id, cx);
                    } else {
                        this.travel_to = Some(this.world.note(id).path.clone());
                        cx.notify();
                    }
                });
                div().flex_1().min_h_0().child(self.web(web, pick, p, cx)).into_any_element()
            }
            None => {
                bar = self.zoom_bar(bar, &key, pane, ratio, p, cx);
                self.zoom_area(pane, &key, ratio, picture, cx).into_any_element()
            }
        };
        div().id(("map", pane)).size_full().flex().flex_col().child(bar).child(area)
    }
}
