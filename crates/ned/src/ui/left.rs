//! One tree of the world. A note opens into its headings and its links.

use super::{caption, chip, icon, icon_button, kind_icon, menu, menu_row, row, tag_dots};
use crate::app::{BottomTab, Ned, ViewMenu};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::ops::Range;
use ned_core::{GroupBy, Id, Kind};

/// The ways to group the tree: the menu words and the core name.
const WAYS: [(&str, &str); 4] = [("Kind", "kind"), ("Tag", "tag"), ("Family name", "family"), ("Home", "home")];

impl Ned {
    /// Whether the tag filter keeps a note.
    fn tagged(&self, id: Id) -> bool {
        let note = self.world.note(id);
        self.tag_filter.as_ref().is_none_or(|t| note.tags.contains(t)) && self.facets.get(&note.kind).is_none_or(|chosen| self.world.passes(id, chosen))
    }

    /// The row of a note, and what is under it when it is open.
    fn push_note(&self, items: &mut Vec<Item>, id: Id) {
        items.push(Item::Note(id));
        let note = self.world.note(id);
        if !self.expanded.contains(&note.path) {
            return;
        }
        items.extend(note.parsed.headings.iter().enumerate().filter(|(_, h)| h.level > 1).map(|(n, h)| Item::Heading(id, n, h.level, ned_core::md::plain(&h.text).into())));
        let residents = self.world.residents(id);
        if !residents.is_empty() {
            items.push(Item::Caption("People here".into()));
            items.extend(residents.iter().map(|r| Item::Link(r.person, r.how.clone().into())));
        }
        let mut last = None;
        for edge in self.world.neighbors(id) {
            let other = self.world.note(edge.to).kind;
            if other == Kind::Reference || edge.label == "names it" || residents.iter().any(|r| r.person == edge.to) {
                continue;
            }
            if last != Some(other) {
                last = Some(other);
                items.push(Item::Caption(other.title().into()));
            }
            items.push(Item::Link(edge.to, edge.label.into()));
        }
    }

    /// The tree as a flat list of rows, so that only visible rows are built.
    pub(super) fn tree_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        if self.group_by != GroupBy::Kind {
            // Only people have a family name or a home.
            let people = self.group_by != GroupBy::Tag;
            let ids: Vec<Id> = self
                .world
                .notes
                .iter()
                .filter(|n| if people { n.kind == Kind::Person } else { self.filter.is_none_or(|f| f == n.kind) })
                .map(|n| n.id)
                .filter(|&id| self.tagged(id))
                .collect();
            for (name, ids) in self.world.group(&ids, &self.group_by) {
                let open = !self.closed_sections.contains(&name);
                let colour = (self.group_by == GroupBy::Tag && !ids.is_empty() && name != "No tag").then(|| self.world.tag_colour(&name).to_string());
                items.push(Item::Section { name: name.into(), open, count: ids.len(), colour });
                if open {
                    for id in ids {
                        self.push_note(&mut items, id);
                    }
                }
            }
            return items;
        }

        let groups = self.world.by_kind();
        let mut kinds: Vec<Kind> = groups.keys().copied().collect();
        if !self.world.events.is_empty() && !kinds.contains(&Kind::Event) {
            kinds.push(Kind::Event);
            kinds.sort();
        }
        for kind in kinds {
            if self.filter.is_some_and(|f| f != kind) {
                continue;
            }
            let ids: Vec<Id> = groups.get(&kind).into_iter().flatten().copied().filter(|&id| self.tagged(id)).collect();
            // Timeline rows have no tags.
            let events = if kind == Kind::Event && self.tag_filter.is_none() { self.world.events.len() } else { 0 };
            // A kind with filters keeps its line, so they can be taken away.
            let filtered = self.facets.get(&kind).is_some_and(|c| !c.is_empty());
            if ids.len() + events == 0 && !filtered {
                continue;
            }
            let open = self.filter == Some(kind) || self.tag_filter.is_some() || !self.closed_groups.contains(&kind);
            items.push(Item::Group { kind, open, count: ids.len() + events });
            if !open {
                continue;
            }
            for id in ids {
                self.push_note(&mut items, id);
            }
            items.extend((0..events).map(Item::Event));
        }
        items
    }

    /// One quiet line: what the tree shows, and the button that changes it.
    fn tree_head(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let by = WAYS.iter().find(|w| GroupBy::parse(w.1) == self.group_by).map_or("kind", |w| w.1);
        let mut head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1p5()
            .h(rems(super::HEAD))
            .pl_1p5()
            .pr_1p5()
            .text_sm()
            .text_color(p.muted)
            .border_b_1()
            .border_color(p.border)
            .children([("World", false), ("Files", true)].into_iter().map(|(label, files)| {
                let tab = chip(label, self.show_files == files, p).child(label);
                let tab = if files { super::hint_key(tab, "Every file", crate::ShowFiles) } else { super::hint_key(tab, "Notes by kind", crate::ShowWorld) };
                tab.on_click(cx.listener(move |this, _, _, cx| {
                    this.show_files = files;
                    this.filter_menu = false;
                    cx.notify();
                }))
            }))
            .when(!self.show_files && self.group_by != GroupBy::Kind, |d| d.child(format!("by {by}")));
        if self.show_files {
            return head;
        }
        if let Some(tag) = self.tag_filter.clone() {
            let colour = p.named(self.world.tag_colour(&tag));
            head = head.child(
                chip("tag-on", false, p)
                    .text_color(p.text)
                    .child(div().size(rems(6./14.)).rounded_full().bg(colour))
                    .child(tag.clone())
                    .child(icon(IconName::X, p.muted))
                    .on_click(cx.listener(move |this, _, _, cx| this.filter_tag(&tag, cx))),
            );
        }
        head.child(div().flex_1()).child(super::hint_key(icon_button("new-menu", IconName::Plus, self.new_menu, p), "New from template", crate::NewNote).on_click(cx.listener(|this, _, _, cx| {
            this.new_menu = !this.new_menu;
            this.filter_menu = false;
            cx.notify();
        }))).child(super::hint(icon_button("filter-menu", IconName::ListFilter, self.filter_menu, p), "Group and filter").on_click(cx.listener(|this, _, _, cx| {
            this.filter_menu = !this.filter_menu;
            cx.notify();
        })))
    }

    fn filter_menu(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let mut list = menu(p).top(rems(30./14.)).right(rems(4./14.)).child(caption("Group by", p).pt_1());
        for (i, (label, name)) in WAYS.iter().enumerate() {
            let by = GroupBy::parse(name);
            list = list.child(menu_row(("group-by", i), self.group_by == by, p).child(*label).on_click(cx.listener(move |this, _, _, cx| {
                this.group_by = by.clone();
                this.filter_menu = false;
                cx.notify();
            })));
        }
        let tags = self.world.all_tags();
        if !tags.is_empty() {
            list = list.child(caption("Show only tag", p));
        }
        for (i, (tag, count)) in tags.into_iter().enumerate() {
            let on = self.tag_filter.as_ref() == Some(&tag);
            let colour = p.named(self.world.tag_colour(&tag));
            list = list.child(
                menu_row(("tag", i), on, p)
                    .child(div().size(rems(6./14.)).rounded_full().bg(colour))
                    .child(tag.clone())
                    .child(div().flex_1())
                    .child(div().text_color(p.muted).child(count.to_string()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter_menu = false;
                        this.filter_tag(&tag, cx);
                    })),
            );
        }
        list.on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
            // The button closes the menu itself.
            if event.position.y > px(70. * crate::theme::scale()) || event.position.x > px(440. * crate::theme::scale()) {
                this.filter_menu = false;
                cx.notify();
            }
        }))
    }

    fn file_tree(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut items = Vec::new();
        items.push((self.world.root.clone(), true, 0));
        self.file_items(&self.world.root, 1, &mut items);
        uniform_list("files", items.len(), cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| range.filter_map(|i| items.get(i).map(|item| this.file_row(i, item, p, cx).w_full())).collect::<Vec<_>>()))
            .size_full()
            .into_any_element()
    }

    /// The templates to make a new note from.
    fn new_menu(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut list = menu(p).id("templates").top(rems(30. / 14.)).right(rems(4. / 14.)).max_h(rems(420. / 14.)).overflow_y_scroll().child(caption("New from template", p).pt_1());
        for (i, name) in ned_core::templates::names(&self.world.root).into_iter().enumerate() {
            list = list.child(menu_row(("template", i), false, p).child(name.clone()).on_click(cx.listener(move |this, _, window, cx| {
                this.new_menu = false;
                this.naming = Some(crate::files_ops::Naming::New(name.clone()));
                this.name_input.update(cx, |input, cx| input.set_value("", window, cx));
                this.name_input.update(cx, |input, cx| input.focus(window, cx));
                cx.notify();
            })));
        }
        list.on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
            if event.position.y > px(70. * crate::theme::scale()) || event.position.x > px(440. * crate::theme::scale()) {
                this.new_menu = false;
                cx.notify();
            }
        }))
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
        let list = if self.show_files { self.file_tree(p, cx) } else { list.into_any_element() };
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(p.panel)
            .text_size(rems(13./14.))
            .child(self.tree_head(p, cx))
            .children(self.naming.as_ref().map(|template| {
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(p.border)
                    .child(div().text_sm().text_color(p.muted).child(match template {
                        crate::files_ops::Naming::New(t) => format!("New {}. Enter makes it.", t.to_lowercase()),
                        crate::files_ops::Naming::Rename(_) => "New name. Enter saves it.".to_string(),
                        crate::files_ops::Naming::File(folder) => format!("New file in {}. Enter makes it.", folder.file_name().unwrap_or_default().to_string_lossy()),
                        crate::files_ops::Naming::Folder(folder) => format!("New folder in {}. Enter makes it.", folder.file_name().unwrap_or_default().to_string_lossy()),
                    }))
                    .child(Input::new(&self.name_input).appearance(false))
            }))
            .child(div().flex_1().min_h_0().py_1().child(list))
            .when(self.filter_menu, |d| d.child(self.filter_menu(p, cx)))
            .when(self.new_menu, |d| d.child(self.new_menu(p, cx)))
    }

    fn tree_row(&self, i: usize, item: &Item, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        match item {
            &Item::Group { kind, open, count } => row(("item", i), p)
                .group("row")
                .child(icon(if open { IconName::ChevronDown } else { IconName::ChevronRight }, p.muted))
                .child(icon(kind_icon(kind), p.muted))
                .child(div().child(kind.title()))
                .child(div().flex_1())
                .when(kind != Kind::Event, |d| {
                    let chosen = self.facets.get(&kind).map_or(0, |c| c.len());
                    let button = icon_button(("facets", i), IconName::ListFilter, chosen > 0, p)
                        .when(chosen == 0, |d| d.invisible().group_hover("row", |s| s.visible()))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.pick(ViewMenu::Facets(kind), window, cx);
                            this.menu_at = event.position().y;
                        }));
                    d.child(super::hint(button, format!("Filter {}", kind.title().to_lowercase())))
                })
                .child(div().text_sm().text_color(p.muted).child(count.to_string()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.closed_groups.remove(&kind) {
                        this.closed_groups.insert(kind);
                    }
                    cx.notify();
                })),
            &Item::Note(id) => self.note_item(i, id, p, cx),
            Item::Heading(id, n, level, text) => {
                let (id, n) = (*id, *n);
                Self::level(i, 1 + usize::from(*level).max(1), p)
                    .child(icon(IconName::Hash, p.muted))
                    .child(div().min_w_0().truncate().text_color(p.muted).child(text.clone()))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.open_heading(id, n, event.modifiers().platform, cx)))
            }
            Item::Caption(text) => Self::level(i, 2, p).child(caption(text.clone(), p).p_0()),
            Item::Section { name, open, count, colour } => {
                let key = name.to_string();
                row(("item", i), p)
                    .child(icon(if *open { IconName::ChevronDown } else { IconName::ChevronRight }, p.muted))
                    .when_some(colour.as_ref(), |d, c| d.child(div().flex_none().size(rems(8./14.)).rounded_full().bg(p.named(c))))
                    .child(div().min_w_0().truncate().child(name.clone()))
                    .child(div().flex_1())
                    .child(div().text_sm().text_color(p.muted).child(count.to_string()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.closed_sections.remove(&key) {
                            this.closed_sections.insert(key.clone());
                        }
                        cx.notify();
                    }))
            }
            Item::Link(to, label) => {
                let to = *to;
                let other = self.world.note(to);
                Self::level(i, 2, p)
                    .child(self.note_icon(to, p.muted, p))
                    .child(div().min_w_0().truncate().child(other.title.clone()))
                    .when(label != "link" && label != "named", |d| d.child(div().flex_none().text_sm().text_color(p.muted).child(label.clone())))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.modifiers().platform { this.open_popup(to, cx) } else { this.open(to, cx) }
                    }))
            }
            &Item::Event(n) => {
                let event = &self.world.events[n];
                let note = event.note;
                Self::level(i, 1, p)
                    .child(div().flex_none().text_sm().text_color(p.muted).child(event.date.clone()))
                    .child(div().min_w_0().truncate().child(event.text.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open(note, cx);
                        this.set_bottom(BottomTab::Timeline, window, cx);
                    }))
            }
        }
    }

    /// A row at this depth in the tree, with a guide line for each level above.
    /// The first level starts where the icon of its group is, and each line runs
    /// down from the middle of the mark above it.
    fn level(i: usize, depth: usize, p: Palette) -> Stateful<Div> {
        let start = |depth: usize| if depth == 0 { 0.5 } else { 1.625 + (depth - 1) as f32 * 0.875 };
        row(("item", i), p)
            .pl(rems(start(depth)))
            .children((0..depth).map(|d| div().absolute().top_0().bottom_0().left(rems(start(d) + 0.375)).w(px(1.)).bg(p.border)))
    }

    fn note_item(&self, i: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let note = self.world.note(id);
        let expanded = self.expanded.contains(&note.path);
        let path = note.path.clone();
        let menu_for = (!note.generated && self.world.view.is_full_canon()).then(|| note.path.clone());
        Self::level(i, 1, p)
            .group("row")
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.row_menu = menu_for.clone().map(|path| (path, event.position));
                cx.notify();
            }))
            .when(self.current() == Some(id), |d| d.bg(p.active))
            .child(
                div()
                    .id(("twist", i))
                    // At the far left, and only when it can be of use.
                    .absolute()
                    .left(rems(1./14.))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .when(!expanded, |d| d.invisible().group_hover("row", |s| s.visible()))
                    .child(icon(if expanded { IconName::ChevronDown } else { IconName::ChevronRight }, p.muted.opacity(0.6)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !this.expanded.remove(&path) {
                            this.expanded.insert(path.clone());
                        }
                        cx.notify();
                    })),
            )
            .child(self.note_icon(id, p.muted, p))
            .child(div().min_w_0().truncate().child(note.title.clone()))
            .child(tag_dots(&self.world, id, p))
            .when(self.world.view.alternate.is_some() && note.from_alternate.is_some(), |d| d.child(icon(IconName::GitFork, p.yellow)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                // ⌘ click looks at it in a popup and leaves the tree as it is.
                if event.modifiers().platform {
                    this.open_popup(id, cx);
                    return;
                }
                let path = this.world.note(id).path.clone();
                if this.current() == Some(id) {
                    if !this.expanded.remove(&path) {
                        this.expanded.insert(path);
                    }
                } else {
                    this.expanded.insert(path);
                }
                this.open(id, cx);
            }))
    }
}

/// One row of the tree.
pub enum Item {
    Group { kind: Kind, open: bool, count: usize },
    Note(Id),
    Heading(Id, usize, u8, SharedString),
    Caption(SharedString),
    Section { name: SharedString, open: bool, count: usize, colour: Option<String> },
    Link(Id, SharedString),
    Event(usize),
}
