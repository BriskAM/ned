//! A map picture with its places on it. A click shows the way there from the
//! start place, drawn over the picture.

use super::bottom::hours;
use super::{chip, icon};
use crate::app::Ned;
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, map::Map, travel};

impl Ned {
    pub(super) fn map_view(&self, pane: usize, map: Map, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let world = &self.world;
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
        let mut picture = div().relative().w_full().max_w(px(960.)).aspect_ratio(map.ratio).child(img(map.image.clone()).size_full().rounded_md()).child(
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
                .text_size(px(11.))
                .bg(p.panel)
                .border_1()
                .border_color(if chosen { p.accent } else { p.border })
                .child(world.note(id).title.clone())
                .children(time.map(|t| div().text_color(p.muted).child(t)));
            // A place inside another pinned place, such as an inn in a town,
            // gets a small dot. Its name shows when it is the one chosen.
            let inside = world.links_from(id).iter().any(|e| e.label.eq_ignore_ascii_case("Part of") && on_map(e.to).is_some());
            let label = (!inside || chosen || start).then_some(label);
            let path = world.note(id).path.clone();
            picture = picture.child(
                div()
                    .id(("pin", pane * 100_000 + i))
                    .absolute()
                    .left(relative(x))
                    .top(relative(y))
                    .ml(px(-80.))
                    .mt(px(-7.))
                    .w(px(160.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .cursor_pointer()
                    .child(dot)
                    .children(label)
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.modifiers().platform {
                            this.open(id, cx);
                        } else {
                            this.travel_to = Some(path.clone());
                            cx.notify();
                        }
                    })),
            );
        }

        let name = |id: Id| world.note(id).title.clone();
        let mut bar = div().flex().flex_none().w_full().max_w(px(960.)).items_center().gap_2().h(px(28.)).text_xs();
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
                    .child(chip(("open-pin", pane), false, p).child("Open").on_click(cx.listener(move |this, _, _, cx| this.open(to, cx))))
            }
            (Some(from), None) => bar.text_color(p.muted).child(format!("Times from {}. Click a place to see the way. ⌘ click opens it.", name(from))),
            _ => bar.text_color(p.muted).child("⌘ click a place to open it."),
        };

        div().id(("map", pane)).size_full().overflow_y_scroll().flex().flex_col().items_center().gap_1().px_6().py_3().child(bar).child(picture)
    }
}
