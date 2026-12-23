//! The bottom panel: terminal, timeline and travel times.

use ned_core::knowledge;
use super::{caption, chip, lanes, row};
use crate::app::{BottomTab, Ned};
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, Kind, travel};

pub(super) fn hours(value: f64) -> String {
    let minutes = (value * 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl Ned {
    /// One of the panel's own tools.
    pub(super) fn tool_view(&self, tool: BottomTab, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        match tool {
            BottomTab::Terminal => match &self.terminal {
                Some(terminal) => div().size_full().pl_2().pt_1().child(terminal.clone()).into_any_element(),
                None => div().p_3().text_color(p.muted).child(self.terminal_error.clone().unwrap_or_else(|| "The terminal is off.".into())).into_any_element(),
            },
            BottomTab::Timeline => self.timeline(p, cx).into_any_element(),
            BottomTab::GitGraph => self.git_graph(p, cx).into_any_element(),
            BottomTab::Travel => self.travel(p, cx).into_any_element(),
            BottomTab::Scenes => self.scene_panel(p, cx).into_any_element(),
            BottomTab::Knowledge => self.knowledge_panel(p, cx).into_any_element(),
            BottomTab::Assets => self.asset_panel(p, cx).into_any_element(),
        }
    }

    fn timeline(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let cal = ned_core::time::Calendar::of(&self.world);
        // With a birth date, each name says the age at that time.
        let names = |people: &[Id], place: Option<Id>, at: &str| {
            let at = cal.parse(at);
            let people: Vec<String> = people
                .iter()
                .map(|&id| {
                    let name = &self.world.note(id).title;
                    match knowledge::born(&self.world, &cal, id).zip(at).and_then(|(born, at)| knowledge::age(born, at)) {
                        Some(age) => format!("{name} ({age})"),
                        None => name.clone(),
                    }
                })
                .collect();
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
        // (sort key, when, what, who, plot, note to open)
        let mut lines: Vec<(i64, String, String, String, Option<Id>, Id)> = Vec::new();
        for scene in &self.world.scenes {
            let Some(chapter) = scene.chapter else { continue };
            if here.is_some_and(|id| chapter != id && scene.place != Some(id) && !scene.people.contains(&id) && !scene.plots.contains(&id)) {
                continue;
            }
            let clock = ned_core::time::clock(&scene.time).unwrap_or(0.0);
            let at = cal.parse(&scene.date).map_or(0, |d| cal.ordinal(d) * 1440 + (clock * 60.0) as i64);
            let when = if self.told { self.world.note(chapter).title.clone() } else { format!("{}  {}", dated(&scene.date), scene.time) };
            let mut who = names(&scene.people, scene.place, &scene.date);
            if self.told {
                who = format!("{}  ·  {who}", scene.date);
            }
            lines.push((at, when, scene.name.clone(), who, scene.plots.first().copied(), chapter));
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
                lines.push((at, dated(&event.date), event.text.clone(), names(&event.who, event.place, &event.date), None, event.note));
            }
            lines.sort_by_key(|l| l.0);
        }

        let mut order = div().flex().flex_none().gap_0p5().px_2().py_1().text_sm();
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
        // Each plot gets a lane that leaves the main line while it runs.
        let drawn = ned_core::lanes::threads(&lines.iter().map(|l| l.4).collect::<Vec<_>>());
        let width = ned_core::lanes::width(&drawn);
        let head = lanes::head(width, &[("Description", None), ("Who and where", Some(340.)), ("When", Some(170.))], p);
        let mut list = div().id("moments").flex_1().min_h_0().flex().flex_col().overflow_y_scroll();
        for (i, ((_, when, what, who, plot, note), lane)) in lines.into_iter().zip(drawn).enumerate() {
            let colour = lanes::colour(lane.lane, p);
            let tag = plot.map(|plot| lanes::tag(self.world.note(plot).title.clone(), colour, p));
            list = list.child(
                lanes::row_of(("moment", i), &lane, width, p)
                    .child(lanes::main_cell(tag.into_iter(), what))
                    .child(lanes::cell(340., who, p))
                    .child(lanes::cell(170., when, p))
                    .on_click(cx.listener(move |this, _, _, cx| this.open(note, cx))),
            );
        }
        div().size_full().flex().flex_col().child(order).child(head).child(list)
    }

    /// Shows the files of a commit in the git graph.
    pub fn pick_commit(&mut self, hash: String, window: &mut Window, cx: &mut Context<Self>) {
        let files = ned_core::git::commit_files(&self.world.root, &hash);
        self.picked_commit = Some((hash, files));
        self.set_bottom(BottomTab::GitGraph, window, cx);
    }

    fn git_graph(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        if self.git.graph.is_empty() {
            return div().p_3().text_color(p.muted).child("No commits");
        }
        let width = ned_core::lanes::width(&self.git.lanes);
        let head = lanes::head(width, &[("Description", None), ("Date", Some(120.)), ("Author", Some(120.)), ("Commit", Some(80.))], p);
        let mut list = div().id("commits").flex_1().min_h_0().flex().flex_col().overflow_y_scroll();
        for (i, (commit, lane)) in self.git.graph.iter().zip(&self.git.lanes).enumerate() {
            let colour = lanes::colour(lane.lane, p);
            let tags = commit.refs.iter().map(|r| lanes::tag(r.clone(), colour, p)).collect::<Vec<_>>();
            let hash = commit.hash.clone();
            let on = self.picked_commit.as_ref().is_some_and(|(picked, _)| *picked == hash);
            list = list.child(
                lanes::row_of(("graph", i), lane, width, p)
                    .when(on, |d| d.bg(p.active))
                    .child(lanes::main_cell(tags.into_iter(), commit.subject.clone()))
                    .child(lanes::cell(120., commit.when.clone(), p))
                    .child(lanes::cell(120., commit.author.clone(), p))
                    .child(lanes::cell(80., commit.hash.clone(), p))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.picked_commit.as_ref().is_some_and(|(picked, _)| *picked == hash) {
                            this.picked_commit = None;
                            cx.notify();
                        } else {
                            this.pick_commit(hash.clone(), window, cx);
                        }
                    })),
            );
        }
        let table = div().flex_1().min_w_0().flex().flex_col().child(head).child(list);
        let mut all = div().size_full().flex().child(table);
        // The files of the chosen commit, on the right.
        if let Some((hash, files)) = &self.picked_commit {
            let mut detail = div().id("commit-files").flex_none().w(rems(20.)).flex().flex_col().overflow_y_scroll().border_l_1().border_color(p.border).px_1();
            detail = detail.child(caption(format!("Changed in {hash}"), p));
            for (i, path) in files.iter().enumerate() {
                // Git gives paths from the top of the repository.
                let found = self.world.notes.iter().find(|n| n.path.ends_with(path)).map(|n| n.path.clone()).or_else(|| Some(self.world.root.join(path)).filter(|p| p.is_file()));
                let rev = hash.clone();
                detail = detail.child(row(("commit-file", i), p).child(div().min_w_0().truncate().child(path.clone())).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(found) = &found {
                        this.open_diff(found.clone(), format!("{rev}~1"), cx);
                    }
                })));
            }
            all = all.child(detail);
        }
        all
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

        let mut head = div().flex().flex_none().flex_wrap().items_center().gap_1().px_2().py_1().text_sm().child(div().text_color(p.muted).child("From"));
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
        let mut header = div().flex().gap_1p5().px_2().text_sm().text_color(p.muted).child(div().flex_none().w(rems(160./14.)).child("To"));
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
                detail = detail.child(caption(format!("To {}: {}, {} {}", self.world.note(to).title, hours(trip.hours), trip.days, if trip.days == 1 { "day" } else { "days" }), p).pt_0());
                for leg in trip.legs {
                    detail = detail.child(
                        div()
                            .flex_none()
                            .px_2()
                            .py_0p5()
                            .child(format!("{} → {}", self.world.note(leg.from).title, self.world.note(leg.to).title))
                            .child(div().text_sm().text_color(p.muted).child(if leg.km > 0. { format!("{} · {} km · {}", leg.mode, leg.km, hours(leg.hours)) } else { format!("{} · {}", leg.mode, hours(leg.hours)) })),
                    );
                }
            }
            None => detail = detail.child(caption("Choose a place to see each part", p).pt_0()),
        }

        div().size_full().flex().flex_col().child(head).child(div().flex_1().min_h_0().flex().child(table).child(detail)).into_any_element()
    }
}
