//! One tree of the world. A note opens into its headings and its links.

use super::{caption, icon, kind_icon, row};
use crate::app::{BottomTab, Ned};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, Kind, travel};

impl Ned {
    pub(super) fn left(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tree = div().id("tree").size_full().flex().flex_col().overflow_y_scroll().p_1().bg(p.panel);
        let current = self.current();
        let groups = self.world.by_kind();
        let events = travel::events(&self.world);
        let mut kinds: Vec<Kind> = groups.keys().copied().collect();
        if !events.is_empty() && !kinds.contains(&Kind::Event) {
            kinds.push(Kind::Event);
            kinds.sort();
        }

        for kind in kinds {
            if self.filter.is_some_and(|f| f != kind) {
                continue;
            }
            let open = self.filter == Some(kind) || !self.closed_groups.contains(&kind);
            let count = groups.get(&kind).map_or(0, Vec::len) + if kind == Kind::Event { events.len() } else { 0 };
            tree = tree.child(
                row(("group", kind as usize), p)
                    .child(icon(if open { IconName::ChevronDown } else { IconName::ChevronRight }, p.muted))
                    .child(icon(kind_icon(kind), p.kind(kind)))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(kind.title()))
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(p.muted).child(count.to_string()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.closed_groups.remove(&kind) {
                            this.closed_groups.insert(kind);
                        }
                        cx.notify();
                    })),
            );
            if !open {
                continue;
            }
            for &id in groups.get(&kind).into_iter().flatten() {
                tree = self.tree_note(tree, id, current, p, cx);
            }
            if kind == Kind::Event {
                for (i, event) in events.iter().enumerate() {
                    let note = event.note;
                    tree = tree.child(
                        row(("event", i), p)
                            .pl_7()
                            .child(div().flex_none().text_xs().text_color(p.muted).child(event.date.clone()))
                            .child(event.text.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open(note, cx);
                                this.set_bottom(BottomTab::Timeline, window, cx);
                            })),
                    );
                }
            }
        }
        tree
    }

    fn tree_note(&self, mut tree: Stateful<Div>, id: Id, current: Option<Id>, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let note = self.world.note(id);
        let expanded = self.expanded.contains(&note.path);
        let path = note.path.clone();
        tree = tree.child(
            row(("note", id), p)
                .pl_3()
                .when(current == Some(id), |d| d.bg(p.active))
                .child(
                    div()
                        .id(("twist", id))
                        .flex_none()
                        .child(icon(if expanded { IconName::ChevronDown } else { IconName::ChevronRight }, p.muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if !this.expanded.remove(&path) {
                                this.expanded.insert(path.clone());
                            }
                            cx.notify();
                        })),
                )
                .child(note.title.clone())
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    let path = this.world.note(id).path.clone();
                    if this.current() == Some(id) {
                        if !this.expanded.remove(&path) {
                            this.expanded.insert(path);
                        }
                    } else {
                        this.expanded.insert(path);
                    }
                    if event.modifiers().platform {
                        this.split(false, cx);
                        this.focused = 1;
                    }
                    this.open(id, cx);
                })),
        );
        if !expanded {
            return tree;
        }
        for (i, heading) in note.parsed.headings.iter().enumerate().filter(|(_, h)| h.level > 1) {
            tree = tree.child(
                row(("heading", id * 1000 + i), p)
                    .pl(px(22. + f32::from(heading.level) * 8.))
                    .child(icon(IconName::Hash, p.muted))
                    .child(div().text_color(p.muted).child(heading.text.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.open(id, cx))),
            );
        }
        let links = self.world.neighbors(id);
        let mut last = None;
        for (i, edge) in links.iter().enumerate() {
            let other = self.world.note(edge.to);
            if other.kind == Kind::Reference || edge.label == "names it" {
                continue;
            }
            if last != Some(other.kind) {
                last = Some(other.kind);
                tree = tree.child(caption(other.kind.title(), p).pl_8().pt_1().pb_0());
            }
            let to = edge.to;
            tree = tree.child(
                row(("link", id * 1000 + i), p)
                    .pl_10()
                    .child(icon(kind_icon(other.kind), p.kind(other.kind)))
                    .child(other.title.clone())
                    .when(edge.label != "link" && edge.label != "named", |d| d.child(div().text_xs().text_color(p.muted).child(edge.label.clone())))
                    .on_click(cx.listener(move |this, _, _, cx| this.open(to, cx))),
            );
        }
        tree
    }
}
