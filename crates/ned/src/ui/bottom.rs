//! The bottom panel: terminal, timeline and travel times.

use super::{caption, chip, row};
use crate::app::{BottomTab, Ned};
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, Kind, travel};

/// One line of the timeline: when, a dot on the rail, what, and who.
fn moment(id: impl Into<ElementId>, when: String, what: String, who: String, scene: bool, p: Palette) -> Stateful<Div> {
    let dot = div().size(rems(7./14.)).rounded_full().border_1().border_color(if scene { p.accent } else { p.muted }).bg(if scene { p.editor } else { p.muted });
    row(id, p)
        .gap_3()
        .child(div().flex_none().w(rems(150./14.)).flex().justify_end().text_xs().text_color(p.muted).child(when))
        .child(
            div()
                .relative()
                .flex()
                .flex_none()
                .w(rems(9./14.))
                .h_full()
                .items_center()
                .justify_center()
                .child(div().absolute().top_0().bottom_0().left(rems(4./14.)).w(px(1.)).bg(p.border))
                .child(div().relative().child(dot)),
        )
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(what))
        .child(div().min_w_0().overflow_hidden().text_ellipsis().text_xs().text_color(p.muted).child(who))
}

pub(super) fn hours(value: f64) -> String {
    let minutes = (value * 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl Ned {
    pub(super) fn bottom_panel(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = div().flex().flex_none().h(rems(super::HEAD)).text_xs();
        for (tab, label) in [(BottomTab::Terminal, "Terminal"), (BottomTab::Timeline, "Timeline"), (BottomTab::Scenes, "Scenes"), (BottomTab::Travel, "Travel"), (BottomTab::Assets, "Assets")] {
            tabs = tabs.child(super::panel_tab(label, label, self.bottom == tab, p).on_click(cx.listener(move |this, _, window, cx| this.set_bottom(tab, window, cx))));
        }
        let tabs = tabs.bg(p.panel).child(div().flex_1().h_full().border_b_1().border_color(p.border));
        let body = match self.bottom {
            BottomTab::Terminal => match &self.terminal {
                Some(terminal) => div().size_full().pl_2().pt_1().child(terminal.clone()).into_any_element(),
                None => div().p_3().text_color(p.muted).child(self.terminal_error.clone().unwrap_or_else(|| "The terminal is off.".into())).into_any_element(),
            },
            BottomTab::Timeline => self.timeline(p, cx).into_any_element(),
            BottomTab::Travel => self.travel(p, cx).into_any_element(),
            BottomTab::Scenes => self.scene_panel(p, cx).into_any_element(),
            BottomTab::Assets => self.asset_panel(p, cx).into_any_element(),
        };
        div().size_full().flex().flex_col().bg(p.editor).border_t_1().border_color(p.border).child(tabs).child(div().flex_1().min_h_0().child(body))
    }

    fn timeline(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let cal = ned_core::time::Calendar::of(&self.world);
        let names = |people: &[Id], place: Option<Id>| {
            let people: Vec<_> = people.iter().map(|&id| self.world.note(id).title.as_str()).collect();
            let mut text = people.join(", ");
            if let Some(place) = place {
                if !text.is_empty() {
                    text.push_str("  ·  ");
                }
                text.push_str(&self.world.note(place).title);
            }
            text
        };

        let here = self.current().filter(|_| self.timeline_here);
        // With a week in the calendar, a full date says its day.
        let dated = |text: &str| match cal.parse(text).and_then(|d| cal.weekday(d)) {
            Some(day) if !text.contains(day) => format!("{day}, {text}"),
            _ => text.to_string(),
        };
        // (sort key, when, what, who, is a scene, note to open)
        let mut lines: Vec<(i64, String, String, String, bool, Id)> = Vec::new();
        for scene in &self.world.scenes {
            let Some(chapter) = scene.chapter else { continue };
            if here.is_some_and(|id| chapter != id && scene.place != Some(id) && !scene.people.contains(&id) && !scene.plots.contains(&id)) {
                continue;
            }
            let clock = ned_core::time::clock(&scene.time).unwrap_or(0.0);
            let at = cal.parse(&scene.date).map_or(0, |d| cal.ordinal(d) * 1440 + (clock * 60.0) as i64);
            let when = if self.told { self.world.note(chapter).title.clone() } else { format!("{}  {}", dated(&scene.date), scene.time) };
            let mut who = names(&scene.people, scene.place);
            if self.told {
                who = format!("{}  ·  {who}", scene.date);
            }
            lines.push((at, when, scene.name.clone(), who, true, chapter));
        }
        if self.told {
            // Chapters are in file order, and scenes in the order of their table.
            lines.sort_by_key(|l| self.world.note(l.5).path.clone());
        } else {
            for event in &self.world.events {
                if here.is_some_and(|id| event.note != id && event.place != Some(id) && !event.who.contains(&id)) {
                    continue;
                }
                let at = cal.order(&event.date).saturating_mul(1440);
                lines.push((at, dated(&event.date), event.text.clone(), names(&event.who, event.place), false, event.note));
            }
            lines.sort_by_key(|l| l.0);
        }

        let mut order = div().flex().flex_none().gap_0p5().px_2().py_1().text_xs();
        for (told, label) in [(false, "World time"), (true, "Reading order")] {
            order = order.child(chip(label, self.told == told, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.told = told;
                cx.notify();
            })));
        }
        order = order.child(div().w_4()).child(chip("timeline-here", self.timeline_here, p).child("This note only").on_click(cx.listener(|this, _, _, cx| {
            this.timeline_here = !this.timeline_here;
            cx.notify();
        })));
        let mut list = div().id("moments").flex_1().min_h_0().flex().flex_col().overflow_y_scroll().px_2().pb_2();
        for (i, (_, when, what, who, scene, note)) in lines.into_iter().enumerate() {
            list = list.child(moment(("moment", i), when, what, who, scene, p).on_click(cx.listener(move |this, _, _, cx| this.open(note, cx))));
        }
        div().size_full().flex().flex_col().child(order).child(list)
    }

    /// The place that travel starts from: the chosen one, or the open note.
    pub(super) fn origin(&self) -> Option<Id> {
        let chosen = self.travel_from.as_ref().and_then(|p| self.world.find_path(p));
        let routes = &self.world.routes;
        let open = self.current().filter(|&id| {
            let id = travel::routed_place(&self.world, routes, id);
            routes.iter().any(|r| r.from == id || r.to == id)
        });
        chosen.or(open).or_else(|| self.world.routes.first().map(|r| r.from))
    }

    fn travel(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let routes = &self.world.routes;
        let modes = &self.world.modes;
        let Some(from) = self.origin().filter(|_| !routes.is_empty()) else {
            return div().p_3().text_color(p.muted).child("No routes table in this world.").into_any_element();
        };
        let start = travel::routed_place(&self.world, routes, from);
        let places: Vec<Id> = self.world.notes.iter().filter(|n| n.kind == Kind::Place && routes.iter().any(|r| r.from == n.id || r.to == n.id)).map(|n| n.id).collect();

        let mut head = div().flex().flex_none().flex_wrap().items_center().gap_1().px_2().py_1().text_xs().child(div().text_color(p.muted).child("From"));
        for (i, &place) in places.iter().take(40).enumerate() {
            let path = self.world.note(place).path.clone();
            head = head.child(chip(("from", i), place == start, p).child(self.world.note(place).title.clone()).on_click(cx.listener(move |this, _, _, cx| {
                this.travel_from = Some(path.clone());
                this.travel_to = None;
                cx.notify();
            })));
        }
        let mut seasons: Vec<String> = routes.iter().flat_map(|r| r.closed.clone()).collect();
        seasons.sort();
        seasons.dedup();
        head = head.child(div().w_4()).child(div().text_color(p.muted).child("Month"));
        for (i, month) in std::iter::once(None).chain(seasons.into_iter().map(Some)).enumerate() {
            let label = month.clone().unwrap_or_else(|| "Any".into());
            head = head.child(chip(("month", i), self.month == month, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.month = month.clone();
                cx.notify();
            })));
        }

        let cell = || div().flex_none().w(rems(110./14.));
        let mut table = div().id("travel-table").flex_1().min_w_0().flex().flex_col().overflow_y_scroll().px_1();
        let mut header = div().flex().gap_1p5().px_2().text_xs().text_color(p.muted).child(div().flex_none().w(rems(160./14.)).child("To"));
        for mode in modes {
            header = header.child(cell().child(mode.name.clone()));
        }
        table = table.child(header.child(cell().child("Fastest")));

        let target = self.travel_to.as_ref().and_then(|p| self.world.find_path(p));
        // One search per mode, then the nearest places first.
        let month = self.month.as_deref();
        let by_mode: Vec<travel::Reach> = modes.iter().map(|m| travel::reach(&self.world, from, std::slice::from_ref(&m.name), month)).collect();
        let any = travel::reach(&self.world, from, &[], month);
        let mut to_each: Vec<(Option<f64>, Id)> = places.iter().filter(|&&to| to != start).map(|&to| (any.to(&self.world, to).map(|t| t.hours), to)).collect();
        to_each.sort_by(|a, b| a.0.unwrap_or(f64::MAX).total_cmp(&b.0.unwrap_or(f64::MAX)));
        for (i, (best, to)) in to_each.into_iter().take(60).enumerate() {
            let path = self.world.note(to).path.clone();
            let mut line = row(("to", i), p).when(target == Some(to), |d| d.bg(p.active)).child(div().flex_none().w(rems(160./14.)).child(self.world.note(to).title.clone()));
            for reach in &by_mode {
                let text = reach.to(&self.world, to).map_or("·".to_string(), |t| hours(t.hours));
                line = line.child(cell().text_color(p.muted).child(text));
            }
            table = table.child(line.child(cell().child(best.map_or("no route".to_string(), hours))).on_click(cx.listener(move |this, _, _, cx| {
                this.travel_to = Some(path.clone());
                cx.notify();
            })));
        }

        let mut detail = div().id("travel-legs").flex_none().w(rems(270./14.)).flex().flex_col().overflow_y_scroll().border_l_1().border_color(p.border).px_1();
        match target.and_then(|to| any.to(&self.world, to).map(|t| (to, t))) {
            Some((to, trip)) => {
                detail = detail.child(caption(format!("To {}: {}, {} day(s)", self.world.note(to).title, hours(trip.hours), trip.days), p));
                for leg in trip.legs {
                    detail = detail.child(
                        div()
                            .flex_none()
                            .px_2()
                            .py_0p5()
                            .child(format!("{} → {}", self.world.note(leg.from).title, self.world.note(leg.to).title))
                            .child(div().text_xs().text_color(p.muted).child(if leg.km > 0. { format!("{} · {} km · {}", leg.mode, leg.km, hours(leg.hours)) } else { format!("{} · {}", leg.mode, hours(leg.hours)) })),
                    );
                }
            }
            None => detail = detail.child(caption("Choose a place to see each part", p)),
        }

        div().size_full().flex().flex_col().child(head).child(div().flex_1().min_h_0().flex().child(table).child(detail)).into_any_element()
    }
}
