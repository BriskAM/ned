//! One tree of the world. A note opens into its headings and its links.

use super::{caption, icon, kind_icon, row};
use crate::app::{BottomTab, Ned};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::ops::Range;
use ned_core::{Id, Kind};

impl Ned {
    /// The tree as a flat list of rows, so that only visible rows are built.
    pub(super) fn tree_items(&self) -> Vec<Item> {
        let groups = self.world.by_kind();
        let mut kinds: Vec<Kind> = groups.keys().copied().collect();
        if !self.world.events.is_empty() && !kinds.contains(&Kind::Event) {
            kinds.push(Kind::Event);
            kinds.sort();
        }
        let mut items = Vec::new();
        for kind in kinds {
            if self.filter.is_some_and(|f| f != kind) {
                continue;
            }
            let open = self.filter == Some(kind) || !self.closed_groups.contains(&kind);
            let count = groups.get(&kind).map_or(0, Vec::len) + if kind == Kind::Event { self.world.events.len() } else { 0 };
            items.push(Item::Group { kind, open, count });
            if !open {
                continue;
            }
            for &id in groups.get(&kind).into_iter().flatten() {
                items.push(Item::Note(id));
                if !self.expanded.contains(&self.world.note(id).path) {
                    continue;
                }
                items.extend(self.world.note(id).parsed.headings.iter().filter(|h| h.level > 1).map(|h| Item::Heading(id, h.level, h.text.clone().into())));
                let mut last = None;
                for edge in self.world.neighbors(id) {
                    let other = self.world.note(edge.to).kind;
                    if other == Kind::Reference || edge.label == "names it" {
                        continue;
                    }
                    if last != Some(other) {
                        last = Some(other);
                        items.push(Item::Caption(other));
                    }
                    items.push(Item::Link(edge.to, edge.label.into()));
                }
            }
            if kind == Kind::Event {
                items.extend((0..self.world.events.len()).map(Item::Event));
            }
        }
        items
    }

    pub(super) fn left(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.tree_items();
        let list = uniform_list(
            "tree",
            items.len(),
            cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| {
                range.filter_map(|i| items.get(i).map(|item| this.tree_row(i, item, p, cx).w_full())).collect::<Vec<_>>()
            }),
        )
        .size_full();
        div().size_full().p_1().bg(p.panel).child(list)
    }

    fn tree_row(&self, i: usize, item: &Item, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        match item {
            &Item::Group { kind, open, count } => row(("item", i), p)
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
            &Item::Note(id) => self.note_item(i, id, p, cx),
            Item::Heading(id, level, text) => {
                let id = *id;
                row(("item", i), p)
                    .pl(px(22. + f32::from(*level) * 8.))
                    .child(icon(IconName::Hash, p.muted))
                    .child(div().text_color(p.muted).child(text.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.open(id, cx)))
            }
            &Item::Caption(kind) => row(("item", i), p).pl_8().child(caption(kind.title(), p).p_0()),
            Item::Link(to, label) => {
                let to = *to;
                let other = self.world.note(to);
                row(("item", i), p)
                    .pl_10()
                    .child(icon(kind_icon(other.kind), p.kind(other.kind)))
                    .child(other.title.clone())
                    .when(label != "link" && label != "named", |d| d.child(div().text_xs().text_color(p.muted).child(label.clone())))
                    .on_click(cx.listener(move |this, _, _, cx| this.open(to, cx)))
            }
            &Item::Event(n) => {
                let event = &self.world.events[n];
                let note = event.note;
                row(("item", i), p)
                    .pl_7()
                    .child(div().flex_none().text_xs().text_color(p.muted).child(event.date.clone()))
                    .child(event.text.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open(note, cx);
                        this.set_bottom(BottomTab::Timeline, window, cx);
                    }))
            }
        }
    }

    fn note_item(&self, i: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let note = self.world.note(id);
        let expanded = self.expanded.contains(&note.path);
        let path = note.path.clone();
        row(("item", i), p)
            .pl_3()
            .when(self.current() == Some(id), |d| d.bg(p.active))
            .child(
                div()
                    .id(("twist", i))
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
            }))
    }
}

/// One row of the tree.
pub enum Item {
    Group { kind: Kind, open: bool, count: usize },
    Note(Id),
    Heading(Id, u8, SharedString),
    Caption(Kind),
    Link(Id, SharedString),
    Event(usize),
}
