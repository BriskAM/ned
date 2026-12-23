//! The window: title bar, three columns, bottom panel, status bar and search.

mod assets;
mod bottom;
pub mod center;
pub mod files;
pub mod graph;
mod left;
pub mod map;
mod lanes;
mod pickers;
pub mod web;
pub mod popup;
mod scenes;
mod right;

use crate::app::{BottomTab, Ned, ViewMenu};
use crate::theme::Palette;
use crate::{OpenNote, ToggleBottom, ToggleLeft, ToggleRight};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{Icon, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Kind, View};

pub fn icon(name: IconName, color: Hsla) -> Icon {
    Icon::new(name).xsmall().text_color(color)
}

pub fn kind_icon(kind: Kind) -> IconName {
    match kind {
        Kind::Chapter => IconName::BookOpen,
        Kind::Person => IconName::User,
        Kind::Place => IconName::MapPin,
        Kind::Object => IconName::Package,
        Kind::Lore => IconName::ScrollText,
        Kind::Plan => IconName::Waypoints,
        Kind::Event => IconName::Calendar,
        Kind::Map => IconName::Map,
        Kind::Reference => IconName::Table,
        Kind::Note => IconName::FileText,
    }
}

/// The height of every header row, so that they line up across the window.
/// The height of a tab bar or panel head. Like Zed, sizes are Zed's pixels over
/// 16, so they shrink with the 13 px UI font.
pub const HEAD: f32 = 32. / 16.;

/// A text button with a thin border.
pub fn button(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    chip(id, false, p).h(rems(22./16.)).justify_center().border_1().border_color(p.border).text_sm().text_color(p.text)
}

/// One of the equal tabs at the head of a panel. The open one has no line under it.
pub fn panel_tab(id: impl Into<ElementId>, label: &'static str, on: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .h_full()
        .items_center()
        .justify_center()
        .px_6()
        .text_size(rems(1.))
        .border_r_1()
        .border_color(p.border)
        .cursor_pointer()
        .text_color(if on { p.text } else { p.muted })
        .when(on, |d| d.bg(p.editor))
        .when(!on, |d| d.border_b_1().hover(move |s| s.text_color(p.text)))
        .child(label)
}

/// A compact list row, 22 px high.
pub fn row(id: impl Into<ElementId>, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .relative()
        .h(rems(22./14.))
        .px_2()
        .overflow_hidden()
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(p.hover))
}

/// A small heading inside a panel.
pub fn caption(text: impl Into<SharedString>, p: Palette) -> Div {
    div().flex_none().px_2().pt_3().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(text.into())
}

/// One small dot for each tag of a note.
pub fn tag_dots(world: &ned_core::World, id: ned_core::Id, p: Palette) -> Div {
    div().flex().flex_none().items_center().gap_0p5().children(world.note(id).tags.iter().map(|t| div().size(rems(6./14.)).rounded_full().bg(p.named(world.tag_colour(t)))))
}

/// A small square button with one icon.
pub fn icon_button(id: impl Into<ElementId>, name: IconName, on: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rems(22./16.))
        .rounded_sm()
        .cursor_pointer()
        .when(on, |d| d.bg(p.active))
        .hover(move |s| s.bg(p.hover))
        .child(icon(name, if on { p.text } else { p.muted }))
}

/// An icon in the status bar.
fn status_button(id: impl Into<ElementId>, name: IconName, on: bool, p: Palette) -> Stateful<Div> {
    icon_button(id, name, false, p).when(on, |d| d.child(div().absolute().child(icon(name, p.accent)))).relative()
}

/// A floating list of choices. The caller places it.
pub fn menu(p: Palette) -> Div {
    popover(p).absolute().w(rems(200./14.)).p_1().text_sm()
}

/// The raised card under every floating list.
pub fn popover(p: Palette) -> Div {
    let shade = |y: f32, blur: f32, alpha: f32| BoxShadow { color: hsla(0., 0., 0., alpha), offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(0.), inset: false };
    div().flex().flex_col().bg(p.panel).border_1().border_color(p.border).rounded_lg().shadow(vec![shade(2., 3., 0.12), shade(3., 6., 0.08), shade(6., 12., 0.04)]).occlude()
}

/// Gives a button its hint.
pub fn hint(button: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    button.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx))
}

/// A hint that also shows the keys for the same thing, as Zed's do.
pub fn hint_key(button: Stateful<Div>, text: impl Into<SharedString>, action: impl Action) -> Stateful<Div> {
    let text = text.into();
    button.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).action(&action, None).build(window, cx))
}

/// The hint of one tab of the bottom panel.
pub fn bottom_hint(button: Stateful<Div>, tab: BottomTab) -> Stateful<Div> {
    match tab {
        BottomTab::Terminal => hint_key(button, "Terminal", crate::ShowTerminal),
        BottomTab::Timeline => hint_key(button, "Timeline", crate::ShowTimeline),
        BottomTab::GitGraph => hint_key(button, "Git graph", crate::ShowGitGraph),
        BottomTab::Scenes => hint_key(button, "Scenes", crate::ShowScenes),
        BottomTab::Travel => hint_key(button, "Travel times", crate::ShowTravel),
        BottomTab::Assets => hint_key(button, "Assets", crate::ShowAssets),
    }
}

/// One choice in a menu, with a tick when it is on.
pub fn menu_row(id: impl Into<ElementId>, on: bool, p: Palette) -> Stateful<Div> {
    row(id, p).rounded_sm().child(div().flex().flex_none().w(rems(12./14.)).when(on, |d| d.child(icon(IconName::Check, p.text))))
}

/// A toggle in a bar.
pub fn chip(id: impl Into<ElementId>, on: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .h(rems(22./16.))
        .px_3()
        .rounded_sm()
        .cursor_pointer()
        .text_color(if on { p.text } else { p.muted })
        .when(on, |d| d.bg(p.active))
        .hover(move |s| s.bg(p.hover))
}

impl Ned {
    fn title_bar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let world = self.world.root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        TitleBar::new().child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .gap_2()
                .pr_2()
                .text_sm()
                .child(
                    hint_key(chip("title-project", self.view_menu == Some(ViewMenu::Project), p), "Projects and worktrees", crate::PickProject)
                        .text_color(if self.view_menu == Some(ViewMenu::Project) { p.accent } else { p.text })
                        .child(world)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Project, window, cx))),
                )
                .child(
                    hint_key(chip("title-branch", self.view_menu == Some(ViewMenu::Branch), p), "Branches", crate::PickBranch)
                        .when(self.view_menu == Some(ViewMenu::Branch), |d| d.text_color(p.accent))
                        .child(icon(IconName::GitBranch, p.muted))
                        .child(self.git.status.branch.clone())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Branch, window, cx))),
                )
                .child(self.view_switch(p, cx))
                .child(div().flex_1())
                .child(
                    hint_key(icon_button("title-theme", IconName::Palette, self.view_menu == Some(ViewMenu::Theme), p), "Theme", crate::PickTheme)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Theme, window, cx))),
                )
                .child(hint_key(icon_button("title-search", IconName::Search, false, p), "Search", crate::Search).on_click(cx.listener(|this, _, window, cx| this.open_search("", window, cx)))),
        )
    }

    /// The two choices of what to read: the timeline, and how far.
    fn view_switch(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let view = &self.world.view;
        let timeline = view.alternate.clone().unwrap_or_else(|| "Canon".into());
        let as_of = view.as_of.as_ref().map_or("All chapters".into(), |c| format!("As of {c}"));
        let mut row = div().flex().items_center().gap_0p5().text_sm();
        for (menu, label, changed, name) in [
            (ViewMenu::Timeline, timeline, view.alternate.is_some(), IconName::GitFork),
            (ViewMenu::AsOf, as_of, view.as_of.is_some(), IconName::BookOpen),
        ] {
            row = row.child(
                hint(chip(("view", menu as usize), self.view_menu == Some(menu), p), if menu == ViewMenu::Timeline { "Which timeline to read" } else { "Read only up to a chapter" })
                    .when(changed, |d| d.text_color(p.yellow))
                    .child(icon(name, if changed { p.yellow } else { p.muted }))
                    .child(label)
                    .child(icon(IconName::ChevronDown, p.muted))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view_menu = if this.view_menu == Some(menu) { None } else { Some(menu) };
                        cx.notify();
                    })),
            );
        }
        row
    }

    fn view_choices(&self, which: ViewMenu, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        if !matches!(which, ViewMenu::Timeline | ViewMenu::AsOf) {
            return self.picker_view(which, p, cx);
        }
        let view = self.world.view.clone();
        // The chapter list comes from the whole story, not from the view.
        let choices: Vec<(String, View)> = match which {
            ViewMenu::Theme | ViewMenu::Project | ViewMenu::Branch => Vec::new(),
            ViewMenu::Timeline => std::iter::once(None)
                .chain(self.world.alternates.iter().cloned().map(Some))
                .map(|a| (a.clone().unwrap_or_else(|| "Canon".into()), View { alternate: a, as_of: view.as_of.clone() }))
                .collect(),
            ViewMenu::AsOf => std::iter::once(None)
                .chain(self.chapter_titles.iter().cloned().map(Some))
                .map(|c| (c.clone().unwrap_or_else(|| "All chapters".into()), View { alternate: view.alternate.clone(), as_of: c }))
                .collect(),
        };
        let mut list = menu(p).top(rems(34./14.)).left(px((if which == ViewMenu::Timeline { 190. } else { 270. }) * crate::theme::scale())).w(rems(240./14.));
        for (i, (label, next)) in choices.into_iter().enumerate() {
            list = list.child(menu_row(("choice", i), next == view, p).child(label).on_click(cx.listener(move |this, _, _, cx| this.set_view(next.clone(), cx))));
        }
        div()
            .id("view-shade")
            .absolute()
            .inset_0()
            .occlude()
            .on_click(cx.listener(|this, _, _, cx| {
                this.view_menu = None;
                cx.notify();
            }))
            .child(list)
            .into_any_element()
    }


    /// The right click menu of a file in the tree.
    fn row_choices(&self, path: std::path::PathBuf, at: Point<Pixels>, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let choice = |n: usize, label: &'static str| menu_row(("row-choice", n), false, p).child(label);
        let (renamed, deleted, shown) = (path.clone(), path.clone(), path);
        let list = menu(p)
            .left(at.x)
            .top(at.y)
            .child(choice(0, "Rename…").on_click(cx.listener(move |this, _, window, cx| {
                this.row_menu = None;
                this.start_rename(renamed.clone(), window, cx);
            })))
            .child(choice(1, "Move to Trash…").on_click(cx.listener(move |this, _, window, cx| {
                this.row_menu = None;
                this.ask_delete(deleted.clone(), window, cx);
                cx.notify();
            })))
            .child(choice(2, "Show in Finder").on_click(cx.listener(move |this, _, _, cx| {
                this.row_menu = None;
                crate::media::show_in_finder(&shown);
                cx.notify();
            })));
        div()
            .id("row-shade")
            .absolute()
            .inset_0()
            .occlude()
            .on_click(cx.listener(|this, _, _, cx| {
                this.row_menu = None;
                cx.notify();
            }))
            .child(list)
    }

    fn status_bar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let filters = [
            (None, IconName::Folders, "All notes"),
            (Some(Kind::Person), IconName::User, "Characters only"),
            (Some(Kind::Place), IconName::MapPin, "Places only"),
            (Some(Kind::Object), IconName::Package, "Objects only"),
            (Some(Kind::Plan), IconName::Waypoints, "Arcs and plans only"),
            (Some(Kind::Event), IconName::Calendar, "Events only"),
        ];
        let mut bar = div().flex().flex_none().items_center().gap_1().h(rems(HEAD)).px_2().bg(p.bar).border_t_1().border_color(p.border).text_sm();
        for (i, (kind, name, what)) in filters.into_iter().enumerate() {
            let on = self.show_left && !self.show_files && self.filter == kind;
            bar = bar.child(hint(status_button(("filter", i), name, on, p), what).on_click(cx.listener(move |this, _, _, cx| {
                this.show_left = !(this.show_left && this.filter == kind && !this.show_files);
                this.show_files = false;
                this.filter = kind;
                cx.notify();
            })));
        }
        let problems = self.world.checks.len();
        let notice = self.notice.clone().map(|n| div().pl_3().text_color(p.text).child(n));
        bar = bar.children(notice);
        bar = bar.child(div().flex_1()).child(
            hint(chip("problems", false, p), "Show the checks")
                .child(icon(IconName::TriangleAlert, if problems > 0 { p.yellow } else { p.muted }))
                .child(format!("{} notes · {problems} checks", self.world.notes.len()))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_right = true;
                    this.right_mode = crate::app::RightMode::Links;
                    this.scope = crate::app::Scope::Project;
                    cx.notify();
                })),
        );
        for (i, (label, value, on)) in [("UI", self.ui_scale, self.ui_scale != 1.), ("Text", self.text_size / crate::settings::TEXT, self.text_size != crate::settings::TEXT)].into_iter().enumerate() {
            // Only a changed zoom is shown. A click sets it back.
            if on {
                bar = bar.child(chip(("zoom", i), false, p).child(format!("{label} {:.0}%", value * 100.)).on_click(cx.listener(move |this, _, window, cx| {
                    if i == 0 {
                        this.zoom_ui(0., window, cx);
                    } else {
                        this.text_size = crate::settings::TEXT;
                        crate::settings::save(this.ui_scale, this.text_size);
                        cx.notify();
                    }
                })));
            }
        }
        for (tab, name) in [(BottomTab::Terminal, IconName::SquareTerminal), (BottomTab::Timeline, IconName::ChartNoAxesGantt), (BottomTab::GitGraph, IconName::GitGraph), (BottomTab::Scenes, IconName::Grid3x3), (BottomTab::Travel, IconName::Route), (BottomTab::Assets, IconName::Image)] {
            let on = self.show_bottom && self.bottom == tab;
            bar = bar.child(bottom_hint(status_button(("bottom", tab as usize), name, on, p), tab).on_click(cx.listener(move |this, _, window, cx| {
                if this.show_bottom && this.bottom == tab {
                    window.dispatch_action(Box::new(ToggleBottom), cx);
                } else {
                    this.set_bottom(tab, window, cx);
                }
            })));
        }
        bar.child(hint_key(status_button("toggle-left", IconName::PanelLeft, false, p), "Left panel", ToggleLeft).on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleLeft), cx)))
            .child(hint_key(status_button("toggle-right", IconName::PanelRight, false, p), "Right panel", ToggleRight).on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleRight), cx)))
    }

    fn search_overlay(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let results = self.search_results(cx);
        let count = results.len();
        let mut list = div().flex().flex_col().p_1();
        if results.is_empty() {
            list = list.child(div().px_2().py_1().text_color(p.muted).child("No match"));
        }
        // For a hit in the text, show the line that has the words.
        let words: Vec<String> = self.search.read(cx).value().to_lowercase().split_whitespace().filter(|w| !w.starts_with('#') && w.len() > 1).map(String::from).collect();
        let words = words.join(" ");
        for (i, hit) in results.into_iter().enumerate() {
            let id = match hit {
                crate::app::Hit::Note(id) => id,
                crate::app::Hit::File(path) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let folder = path.parent().and_then(|f| f.strip_prefix(&self.world.root).ok()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    list = list.child(
                        row(("result", i), p)
                            .h(rems(HEAD))
                            .when(i == self.selected, |d| d.bg(p.active))
                            .child(icon(IconName::File, p.muted))
                            .child(name)
                            .child(div().flex_1())
                            .child(div().text_sm().text_color(p.muted).child(folder))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.selected = i;
                                this.accept_search(false, window, cx);
                            })),
                    );
                    continue;
                }
            };
            let note = self.world.note(id);
            let named = note.title.to_lowercase().contains(&words) || note.aliases.iter().any(|a| a.to_lowercase().contains(&words));
            let line = (!named).then(|| note.text.lines().find(|l| l.to_lowercase().contains(&words))).flatten();
            let line: Option<String> = line.map(|l| ned_core::md::plain(l.trim_start_matches(['-', '#', '|', ' '])).chars().take(48).collect());
            list = list.child(
                row(("result", i), p)
                    .h(rems(HEAD))
                    .when(i == self.selected, |d| d.bg(p.active))
                    .child(icon(kind_icon(note.kind), p.muted))
                    .child(note.title.clone())
                    .child(tag_dots(&self.world, id, p))
                    .children(line.map(|l| div().min_w_0().overflow_hidden().text_sm().text_color(p.muted).child(l)))
                    .child(div().flex_1())
                    .child(div().text_sm().text_color(p.muted).child(note.kind.title()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected = i;
                        this.accept_search(false, window, cx);
                    })),
            );
        }
        div()
            .id("shade")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(rems(72./14.))
            .occlude()
            .on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx)))
            .child(
                div()
                    .id("search")
                    .w(rems(560./14.))
                    .bg(p.panel)
                    .border_1()
                    .border_color(p.border)
                    .rounded_lg()
                    .shadow_lg()
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        match event.keystroke.key.as_str() {
                            "down" => this.selected = (this.selected + 1).min(count.saturating_sub(1)),
                            "up" => this.selected = this.selected.saturating_sub(1),
                            "escape" => this.close_search(window, cx),
                            _ => return,
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(div().p_1().border_b_1().border_color(p.border).child(Input::new(&self.search).appearance(false)))
                    .child(list),
            )
    }
}

impl Render for Ned {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Shortcuts travel from the focused element, so something must have focus.
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        let p = self.palette(cx);
        self.viewport = window.viewport_size();
        crate::theme::set_body_size(self.text_size);
        self.load_views(window, cx);

        let zoom = self.ui_scale;
        let mut columns = h_resizable("columns");
        columns = columns.child(resizable_panel().size(px(250. * zoom)).size_range(px(180. * zoom)..px(440. * zoom)).visible(self.show_left).child(self.left(p, cx)));
        columns = columns.child(
            resizable_panel().child(
                v_resizable("middle")
                    .child(resizable_panel().child(self.center(p, cx)))
                    .child(resizable_panel().size(px(240. * zoom)).size_range(px(120.)..px(600. * zoom)).visible(self.show_bottom).child(self.bottom_panel(p, cx))),
            ),
        );
        columns = columns.child(resizable_panel().size(px(290. * zoom)).size_range(px(220. * zoom)..px(460. * zoom)).visible(self.show_right).child(self.right(p, cx)));

        let root = div()
            .track_focus(&self.focus)
            .key_context("Ned")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.editor)
            .text_color(p.text)
            .text_sm()
            .on_action(cx.listener(|this, action: &OpenNote, _, cx| {
                if action.id >= this.world.notes.len() {
                    return;
                }
                if action.tab {
                    this.open(action.id, cx);
                } else {
                    this.open_popup(action.id, cx);
                }
            }))
            .on_action(cx.listener(|this, action: &crate::OpenPath, _, cx| this.open_path(action.path.clone(), !action.tab, cx)))
            .on_action(cx.listener(|this, action: &crate::ToggleFold, _, cx| this.toggle_fold(&action.path, &action.key, cx)))
            .child(self.title_bar(p, cx))
            .child(div().flex_1().min_h_0().child(columns))
            .child(self.status_bar(p, cx))
            .when_some(self.view_menu, |d, which| d.child(self.view_choices(which, p, cx)))
            .children(self.popup_views(p, cx))
            .children(self.row_menu.clone().map(|(path, at)| self.row_choices(path, at, p, cx)))
            .when(self.search_open, |d| d.child(self.search_overlay(p, cx)));
        self.actions(root, cx)
    }
}
