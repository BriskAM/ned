//! The tabs of the panes and of the bottom panel, which look and move alike.

use super::{chip, hint_key, icon, icon_button, kind_icon};
use crate::app::{BottomTab, DOCK_SLOT, Ned, Tab};
use crate::tabs::{Closing, DockTab, DragTab, Ghost};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::dock::Place;

pub fn tool_icon(tab: BottomTab) -> IconName {
    match tab {
        BottomTab::Terminal => IconName::SquareTerminal,
        BottomTab::Timeline => IconName::ChartNoAxesGantt,
        BottomTab::GitGraph => IconName::GitGraph,
        BottomTab::Scenes => IconName::Grid3x3,
        BottomTab::Travel => IconName::Route,
        BottomTab::Assets => IconName::Image,
        BottomTab::Knowledge => IconName::Lightbulb,
    }
}

impl Ned {
    pub(super) fn tab_title(&self, tab: &Tab) -> String {
        match tab {
            Tab::Asset(path) | Tab::File(path) => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Tab::Note(path) | Tab::Diff { path, .. } => self.world.find_path(path).map_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), |id| self.world.note(id).title.clone()),
        }
    }

    pub(super) fn tab_icon(&self, tab: &Tab, colour: Hsla, p: Palette) -> Icon {
        match tab {
            Tab::Diff { .. } => icon(IconName::GitCompare, colour),
            Tab::Asset(path) => self.path_icon(path, IconName::Image, colour, p),
            Tab::File(path) => self.path_icon(path, super::files::file_icon(path), colour, p),
            Tab::Note(path) => {
                let kind = self.world.find_path(path).map_or(ned_core::Kind::Note, |id| self.world.note(id).kind);
                self.path_icon(path, kind_icon(kind), colour, p)
            }
        }
    }

    /// One tab of a row. It can be dragged to another place or row.
    pub(super) fn tab(&self, place: Place, i: usize, tab: &DockTab, on: bool, focused: bool, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let key = i + match place {
            Place::Pane(pane) => pane * 1000,
            Place::Dock => DOCK_SLOT * 1000,
        };
        let colour = if on && focused { p.text } else { p.muted };
        let (title, glyph, dirty) = match tab {
            DockTab::Tool(tool) => (tool.label().to_string(), icon(tool_icon(*tool), colour), false),
            DockTab::Doc(doc) => {
                let dirty = matches!(doc, Tab::Note(path) | Tab::File(path) if self.dirty(path));
                (self.tab_title(doc), self.tab_icon(doc, colour, p), dirty)
            }
        };
        let ghost: SharedString = title.clone().into();
        let (closed, middle, menu, moved) = (tab.clone(), tab.clone(), tab.clone(), DragTab { from: place, tab: tab.clone() });
        div()
            .id(("tab", key))
            .group("tab")
            .flex()
            .flex_none()
            .h_full()
            .items_center()
            .gap_2()
            .pl_4()
            .pr_2()
            .border_r_1()
            .border_color(p.border)
            .cursor_pointer()
            .text_color(if on { p.text } else { p.muted })
            .when(on, |d| d.bg(p.editor))
            .when(!on, |d| d.border_b_1())
            .hover(move |s| s.text_color(p.text))
            .child(glyph)
            .child(div().max_w(rems(220. / 14.)).truncate().child(title))
            .when(dirty, |d| d.child(div().flex_none().size(rems(6. / 14.)).rounded_full().bg(p.yellow)))
            .child(
                chip(("close", key), false, p).size(rems(1.)).px_0().justify_center().when(!on, |d| d.invisible().group_hover("tab", |s| s.visible())).child(icon(IconName::X, p.muted)).on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.ask_close(place, closed.clone(), Closing::This, window, cx);
                })),
            )
            .on_drag(moved, move |_, grab, _, cx| {
                let label = ghost.clone();
                cx.new(|_| Ghost { label, palette: p, grab })
            })
            .drag_over::<DragTab>(move |s, _, _, _| s.bg(p.accent.opacity(0.18)))
            .on_drop(cx.listener(move |this, drag: &DragTab, _, cx| {
                cx.stop_propagation();
                this.move_tab(drag.from, drag.tab.clone(), place, Some(i), cx);
            }))
            .on_mouse_down(MouseButton::Middle, cx.listener(move |this, _, window, cx| this.ask_close(place, middle.clone(), Closing::This, window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.tab_menu = Some((place, menu.clone(), event.position));
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, window, cx| match place {
                Place::Pane(pane) => {
                    this.focused = pane;
                    this.dock_focused = false;
                    this.panes[pane].active = i;
                    this.refresh_git(cx);
                    cx.notify();
                }
                Place::Dock => this.show_dock(i, window, cx),
            }))
    }

    /// The rest of a row of tabs. A tab dropped here goes to the end.
    pub(super) fn tab_rest(&self, place: Place, p: Palette, cx: &mut Context<Self>) -> Div {
        div().flex_1().min_w(rems(2.)).h_full().border_b_1().border_color(p.border).drag_over::<DragTab>(move |s, _, _, _| s.bg(p.accent.opacity(0.18))).on_drop(cx.listener(move |this, drag: &DragTab, _, cx| {
            cx.stop_propagation();
            this.move_tab(drag.from, drag.tab.clone(), place, None, cx);
        }))
    }

    /// The bottom panel with its tabs, and what the open one shows.
    pub(super) fn bottom_panel(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = div().id("dock-tabs").flex().flex_1().min_w_0().h_full().overflow_x_scroll().track_scroll(&self.dock_scroll).text_sm();
        for (i, tab) in self.dock.iter().enumerate() {
            let on = i == self.dock_on;
            let shape = self.tab(Place::Dock, i, tab, on, self.dock_focused, p, cx);
            tabs = tabs.child(match tab {
                DockTab::Tool(tool) => super::bottom_hint(shape, *tool),
                DockTab::Doc(_) => shape,
            });
        }
        let tabs = tabs.child(self.tab_rest(Place::Dock, p, cx));
        let mut bar = div().flex().flex_none().h(rems(super::HEAD)).bg(p.panel).child(tabs);
        if let Some(doc) = self.dock_doc() {
            let source = match doc {
                Tab::Note(path) | Tab::File(path) if path.extension().is_some_and(|e| e == "md") && path.is_file() => Some(self.source_button(DOCK_SLOT, path, p, cx)),
                _ => None,
            };
            bar = bar.child(
                div().flex().flex_none().items_center().gap_0p5().px_1p5().border_b_1().border_color(p.border).children(source).child(
                    hint_key(icon_button("dock-up", IconName::PanelTopOpen, false, p), "Move to the main view", crate::MoveTab).on_click(cx.listener(|this, _, _, cx| {
                        this.dock_focused = true;
                        this.swap_dock(cx);
                    })),
                ),
            );
        }
        let body = match self.dock.get(self.dock_on) {
            Some(DockTab::Tool(tool)) => self.tool_view(*tool, p, cx),
            Some(DockTab::Doc(tab)) => self.tab_body(DOCK_SLOT, &tab.clone(), p, cx),
            None => div().p_3().text_color(p.muted).child("Drop a tab here to keep it open.").into_any_element(),
        };
        let bounds = self.dock_bounds.clone();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(p.editor)
            .border_t_1()
            .border_color(p.border)
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                if !this.dock_focused {
                    this.dock_focused = true;
                    this.refresh_git(cx);
                    cx.notify();
                }
            }))
            .child(canvas(move |at, _, _| bounds.set(at), |_, _, _, _| {}).absolute().inset_0().size_full())
            .child(bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .drag_over::<DragTab>(move |s, _, _, _| s.bg(p.accent.opacity(0.08)))
                    .on_drop(cx.listener(|this, drag: &DragTab, _, cx| this.move_tab(drag.from, drag.tab.clone(), Place::Dock, None, cx)))
                    .child(body),
            )
    }

    /// The right click menu of a tab.
    pub(super) fn tab_choices(&self, place: Place, tab: DockTab, at: Point<Pixels>, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let row = self.row_of(place);
        let index = row.iter().position(|t| *t == tab).unwrap_or(0);
        let mut list = super::Choices::new();
        let close = |which: Closing| {
            let tab = tab.clone();
            move |this: &mut Ned, window: &mut Window, cx: &mut Context<Ned>| this.ask_close(place, tab.clone(), which, window, cx)
        };
        list.add("Close", close(Closing::This));
        if row.len() > 1 {
            list.add("Close Others", close(Closing::Others));
        }
        if index + 1 < row.len() {
            list.add("Close to the Right", close(Closing::Right));
        }
        if let DockTab::Doc(doc) = tab.clone() {
            let main = self.focused;
            let (label, to) = if place == Place::Dock { ("Move to Main View", Place::Pane(main)) } else { ("Move to Bottom Panel", Place::Dock) };
            let moved = tab.clone();
            list.line();
            list.add(label, move |this, _, cx| this.move_tab(place, moved.clone(), to, None, cx));
            let split = doc.clone();
            list.add("Open in Second Pane", move |this, _, cx| this.split_with(split.clone(), cx));
            if let Tab::Note(path) | Tab::File(path) | Tab::Asset(path) = doc {
                if path.is_file() {
                    list.line();
                    let named = path.clone();
                    list.add("Copy Link", move |this, _, cx| this.copy_link_to(&named, cx));
                    list.add("Show in Finder", move |_, _, _| crate::media::show_in_finder(&path));
                }
            }
        }
        self.context_menu(list, at, p, cx)
    }
}
