//! The scenes of the story: as stages of work, or as a grid of who is where.

use super::{chip, row};
use crate::app::Ned;
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, Kind, travel::Scene};

/// The usual stages, in order. Other words in the table follow them.
const STAGES: [&str; 5] = ["idea", "planned", "drafted", "revised", "done"];

/// How a note takes part in a scene.
#[derive(Clone, Copy)]
enum Part {
    None,
    Named,
    /// There, though the chapter never names it.
    Unnamed,
    /// There, and the reader does not know.
    Unseen,
}

impl Ned {
    /// The scenes in reading order.
    fn ordered_scenes(&self) -> Vec<&Scene> {
        let order = self.world.chapters();
        let mut scenes: Vec<&Scene> = self.world.scenes.iter().collect();
        scenes.sort_by_key(|s| order.iter().position(|&c| Some(c) == s.chapter));
        scenes
    }

    pub(super) fn scene_panel(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut head = div().flex().flex_none().items_center().gap_0p5().px_2().py_1().text_sm();
        for (grid, label) in [(false, "Stages"), (true, "Grid")] {
            head = head.child(chip(label, self.grid == grid, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.grid = grid;
                cx.notify();
            })));
        }
        if self.grid {
            head = head.child(div().flex_1()).child(div().text_color(p.muted).child("● named   ○ there, not named   ◆ reader does not know"));
        }
        let body = if self.world.scenes.is_empty() {
            div().p_3().text_color(p.muted).child("No scene plan in this view.").into_any_element()
        } else if self.grid {
            self.scene_grid(p, cx).into_any_element()
        } else {
            self.scene_stages(p, cx).into_any_element()
        };
        div().size_full().flex().flex_col().child(head).child(div().flex_1().min_h_0().child(body))
    }

    fn scene_stages(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let scenes = self.ordered_scenes();
        let mut stages: Vec<String> = STAGES.iter().map(|s| s.to_string()).collect();
        for scene in &scenes {
            if !stages.contains(&scene.stage) {
                stages.push(scene.stage.clone());
            }
        }
        let mut columns = div().id("stages").size_full().flex().gap_2().px_2().overflow_x_scroll();
        for (i, stage) in stages.into_iter().enumerate() {
            let here: Vec<&&Scene> = scenes.iter().filter(|s| s.stage == stage).collect();
            if here.is_empty() && !STAGES.contains(&stage.as_str()) {
                continue;
            }
            let title = if stage.is_empty() { "no stage".to_string() } else { stage };
            let mut column = div().id(("stage", i)).flex().flex_none().flex_col().w(rems(190./14.)).overflow_y_scroll().child(
                div().flex_none().px_2().pb_1().text_sm().text_color(p.muted).border_b_1().border_color(p.border).child(format!("{title}  {}", here.len())),
            );
            for (j, scene) in here.into_iter().enumerate() {
                let Some(chapter) = scene.chapter else { continue };
                let plots: Vec<_> = scene.plots.iter().map(|&id| self.world.note(id).title.as_str()).collect();
                column = column.child(
                    div()
                        .id(("staged", i * 1000 + j))
                        .flex()
                        .flex_none()
                        .flex_col()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover))
                        .child(div().overflow_hidden().whitespace_nowrap().child(scene.name.clone()))
                        .child(div().overflow_hidden().whitespace_nowrap().text_sm().text_color(p.muted).child(self.world.note(chapter).title.clone()))
                        .children((!plots.is_empty()).then(|| div().overflow_hidden().whitespace_nowrap().text_sm().text_color(p.muted).child(plots.join(", "))))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(chapter, cx))),
                );
            }
            columns = columns.child(column);
        }
        columns
    }

    fn part(&self, scene: &Scene, id: Id) -> Part {
        if scene.unseen.contains(&id) {
            return Part::Unseen;
        }
        if scene.plots.contains(&id) {
            return Part::Named;
        }
        if !scene.people.contains(&id) && scene.place != Some(id) {
            return Part::None;
        }
        let named = scene.chapter.is_some_and(|c| self.world.seen_in(id).contains(&c));
        if named { Part::Named } else { Part::Unnamed }
    }

    fn scene_grid(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let scenes = self.ordered_scenes();
        let mut ids: Vec<Id> = scenes.iter().flat_map(|s| s.plots.iter().chain(&s.people).chain(&s.unseen).copied().chain(s.place)).collect();
        // Plots first, then people, then places.
        let rank = |id: Id| match self.world.note(id).kind {
            Kind::Plan => 0,
            Kind::Person => 1,
            _ => 2,
        };
        ids.sort_by_key(|&id| (rank(id), self.world.note(id).title.clone()));
        ids.dedup();

        let name_cell = || div().flex_none().w(rems(170./14.)).overflow_hidden().whitespace_nowrap();
        let cell = || div().flex_none().w(rems(96./14.)).flex().justify_center();
        let mut head = div().flex().flex_none().gap_1p5().px_2().text_sm().text_color(p.muted).child(name_cell());
        for scene in &scenes {
            head = head.child(cell().overflow_hidden().whitespace_nowrap().child(scene.name.clone()));
        }
        let mut rows = div().id("grid-rows").flex_1().min_h_0().flex().flex_col().overflow_y_scroll();
        let mut last = None;
        for (i, id) in ids.into_iter().enumerate() {
            let kind = self.world.note(id).kind;
            // A line between plots, people and places.
            let new_group = last.replace(rank(id)).is_some_and(|before| before != rank(id));
            let mut line = row(("grid", i), p).when(new_group, |d| d.border_t_1().border_color(p.border)).child(name_cell().text_color(p.kind(kind)).child(self.world.note(id).title.clone()));
            for scene in &scenes {
                let (mark, colour) = match self.part(scene, id) {
                    Part::None => ("", p.muted),
                    Part::Named => ("●", p.text),
                    Part::Unnamed => ("○", p.text),
                    Part::Unseen => ("◆", p.red),
                };
                line = line.child(cell().text_color(colour).child(mark));
            }
            rows = rows.child(line.on_click(cx.listener(move |this, _, _, cx| this.open(id, cx))));
        }
        div().id("grid").size_full().overflow_x_scroll().child(div().h_full().flex().flex_col().child(head).child(rows))
    }
}
