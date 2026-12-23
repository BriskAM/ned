//! The bottom panel: terminal, timeline and travel times.

use super::{caption, chip, icon, row};
use crate::app::{BottomTab, Ned};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, Kind, travel};

/// A card on a timeline line.
fn mark(id: impl Into<ElementId>, when: String, what: String, color: Hsla, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .flex_col()
        .w(px(150.))
        .px_2()
        .py_1()
        .border_l_2()
        .border_color(color)
        .bg(p.panel)
        .rounded_sm()
        .cursor_pointer()
        .hover(move |s| s.bg(p.hover))
        .child(div().text_xs().text_color(p.muted).whitespace_nowrap().child(when))
        .child(div().whitespace_nowrap().overflow_hidden().text_ellipsis().child(what))
}

fn hours(value: f64) -> String {
    let minutes = (value * 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl Ned {
    pub(super) fn bottom_panel(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = div().flex().flex_none().items_center().gap_0p5().h(px(30.)).px_1p5().bg(p.panel).border_b_1().border_color(p.border).text_xs();
        for (tab, label, name) in [
            (BottomTab::Terminal, "Terminal", IconName::SquareTerminal),
            (BottomTab::Timeline, "Timeline", IconName::ChartNoAxesGantt),
            (BottomTab::Travel, "Travel", IconName::Route),
        ] {
            tabs = tabs.child(chip(label, self.bottom == tab, p).child(icon(name, p.muted)).child(label).on_click(cx.listener(move |this, _, window, cx| this.set_bottom(tab, window, cx))));
        }
        let body = match self.bottom {
            BottomTab::Terminal => match &self.terminal {
                Some(terminal) => div().size_full().pl_2().pt_1().child(terminal.clone()).into_any_element(),
                None => div().p_3().text_color(p.muted).child(self.terminal_error.clone().unwrap_or_else(|| "The terminal is off.".into())).into_any_element(),
            },
            BottomTab::Timeline => self.timeline(p, cx).into_any_element(),
            BottomTab::Travel => self.travel(p, cx).into_any_element(),
        };
        div().size_full().flex().flex_col().bg(p.editor).border_t_1().border_color(p.border).child(tabs).child(div().flex_1().min_h_0().child(body))
    }

    fn timeline(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let cal = ned_core::time::Calendar::of(&self.world);
        let scenes = travel::scenes(&self.world);

        // World time: when it happened.
        let mut happened: Vec<(i64, String, String, Id, Hsla)> = Vec::new();
        for event in travel::events(&self.world) {
            let at = cal.parse(&event.date).map_or(0, |d| cal.ordinal(d) * 1440);
            happened.push((at, event.date, event.text, event.note, p.red));
        }
        for scene in &scenes {
            let Some(chapter) = scene.chapter else { continue };
            let clock = ned_core::time::clock(&scene.time).unwrap_or(0.0);
            let at = cal.parse(&scene.date).map_or(0, |d| cal.ordinal(d) * 1440 + (clock * 60.0) as i64);
            happened.push((at, format!("{} {}", scene.date, scene.time), scene.name.clone(), chapter, p.accent));
        }
        happened.sort_by_key(|h| h.0);

        let line = |id: &'static str, title: &'static str| {
            div().flex().items_stretch().gap_2().child(div().flex_none().w(px(96.)).py_2().text_xs().text_color(p.muted).child(title)).child(div().id(id).flex().flex_1().gap_2().overflow_x_scroll())
        };
        let mut world_line = div().id("world-time").flex().flex_1().min_w_0().gap_2().overflow_x_scroll();
        for (i, (_, when, what, note, color)) in happened.into_iter().enumerate() {
            world_line = world_line.child(mark(("happened", i), when, what, color, p).on_click(cx.listener(move |this, _, _, cx| this.open(note, cx))));
        }
        let mut reading = div().id("reading-order").flex().flex_1().min_w_0().gap_2().overflow_x_scroll();
        // Chapters are in file order, and scenes in the order of their table.
        let mut ordered: Vec<_> = scenes.iter().filter_map(|s| s.chapter.map(|c| (c, s))).collect();
        ordered.sort_by_key(|(c, _)| self.world.note(*c).path.clone());
        for (i, (chapter, scene)) in ordered.into_iter().enumerate() {
            let title = self.world.note(chapter).title.clone();
            reading = reading.child(mark(("told", i), title, scene.name.clone(), p.green, p).on_click(cx.listener(move |this, _, _, cx| this.open(chapter, cx))));
        }
        let _ = line;
        let labelled = |title: &'static str, marks: Stateful<Div>| {
            div().flex().flex_none().items_center().gap_2().child(div().flex_none().w(px(96.)).text_xs().text_color(p.muted).child(title)).child(marks)
        };
        div()
            .id("timeline")
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .overflow_y_scroll()
            .child(labelled("World time", world_line))
            .child(labelled("Reading order", reading))
    }

    /// The place that travel starts from: the chosen one, or the open note.
    fn origin(&self) -> Option<Id> {
        let chosen = self.travel_from.as_ref().and_then(|p| self.world.find_path(p));
        let open = self.current().filter(|id| self.world.note(*id).kind == Kind::Place);
        chosen.or(open).or_else(|| self.world.notes.iter().find(|n| n.kind == Kind::Place && !travel::routes(&self.world).is_empty()).map(|n| n.id))
    }

    fn travel(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let routes = travel::routes(&self.world);
        let modes = travel::modes(&self.world);
        let Some(from) = self.origin().filter(|_| !routes.is_empty()) else {
            return div().p_3().text_color(p.muted).child("No routes table in this world.").into_any_element();
        };
        let places: Vec<Id> = self.world.notes.iter().filter(|n| n.kind == Kind::Place && routes.iter().any(|r| r.from == n.id || r.to == n.id)).map(|n| n.id).collect();

        let mut head = div().flex().flex_none().flex_wrap().items_center().gap_1().px_2().py_1().text_xs().child(div().text_color(p.muted).child("From"));
        for (i, &place) in places.iter().enumerate() {
            let path = self.world.note(place).path.clone();
            head = head.child(chip(("from", i), place == travel::routed_place(&self.world, &routes, from), p).child(self.world.note(place).title.clone()).on_click(cx.listener(move |this, _, _, cx| {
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

        let cell = || div().flex_none().w(px(110.));
        let mut table = div().id("travel-table").flex_1().min_w_0().flex().flex_col().overflow_y_scroll().px_1();
        let mut header = div().flex().gap_1p5().px_2().text_xs().text_color(p.muted).child(div().flex_none().w(px(160.)).child("To"));
        for mode in &modes {
            header = header.child(cell().child(mode.name.clone()));
        }
        table = table.child(header.child(cell().child("Fastest")));

        let target = self.travel_to.as_ref().and_then(|p| self.world.find_path(p));
        for (i, &to) in places.iter().enumerate() {
            if to == travel::routed_place(&self.world, &routes, from) {
                continue;
            }
            let path = self.world.note(to).path.clone();
            let mut line = row(("to", i), p).when(target == Some(to), |d| d.bg(p.active)).child(div().flex_none().w(px(160.)).child(self.world.note(to).title.clone()));
            for mode in &modes {
                let only = [mode.name.clone()];
                let text = travel::fastest(&self.world, from, to, &only, self.month.as_deref()).map_or("·".to_string(), |t| hours(t.hours));
                line = line.child(cell().text_color(p.muted).child(text));
            }
            let best = travel::fastest(&self.world, from, to, &[], self.month.as_deref()).map_or("no route".to_string(), |t| hours(t.hours));
            table = table.child(line.child(cell().child(best)).on_click(cx.listener(move |this, _, _, cx| {
                this.travel_to = Some(path.clone());
                cx.notify();
            })));
        }

        let mut detail = div().id("travel-legs").flex_none().w(px(270.)).flex().flex_col().overflow_y_scroll().border_l_1().border_color(p.border).px_1();
        match target.and_then(|to| travel::fastest(&self.world, from, to, &[], self.month.as_deref()).map(|t| (to, t))) {
            Some((to, trip)) => {
                detail = detail.child(caption(format!("To {}: {}, {} day(s)", self.world.note(to).title, hours(trip.hours), trip.days), p));
                for leg in trip.legs {
                    detail = detail.child(
                        div()
                            .flex_none()
                            .px_2()
                            .py_0p5()
                            .child(format!("{} → {}", self.world.note(leg.from).title, self.world.note(leg.to).title))
                            .child(div().text_xs().text_color(p.muted).child(format!("{} · {} km · {}", leg.mode, leg.km, hours(leg.hours)))),
                    );
                }
            }
            None => detail = detail.child(caption("Choose a place to see each part", p)),
        }

        div().size_full().flex().flex_col().child(head).child(div().flex_1().min_h_0().flex().child(table).child(detail)).into_any_element()
    }
}
