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
mod search;
mod looks;
mod tab_bar;
pub use looks::look_matches;
pub use search::COMMANDS;
mod right;

use crate::app::{BottomTab, Ned, ViewMenu};
use crate::theme::Palette;
use crate::{OpenNote, ToggleBottom, ToggleLeft, ToggleRight};
use gpui_kit::assets::IconName;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{Icon, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::Kind;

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
        .min_w_0()
        .px_2()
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

thread_local! {
    /// Whether a list or a panel is open. A hint would lie over it.
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Gives a button its hint.
pub fn hint(button: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    if QUIET.get() {
        return button;
    }
    let text = text.into();
    button.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx))
}

/// A hint that also shows the keys for the same thing, as Zed's do.
pub fn hint_key(button: Stateful<Div>, text: impl Into<SharedString>, action: impl Action) -> Stateful<Div> {
    if QUIET.get() {
        return button;
    }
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

type Choice = (SharedString, Box<dyn Fn(&mut Ned, &mut Window, &mut Context<Ned>)>);

/// The lines of a right click menu. `None` is a rule between two groups.
pub struct Choices(Vec<Option<Choice>>);

impl Choices {
    pub fn new() -> Choices {
        Choices(Vec::new())
    }

    pub fn add(&mut self, label: impl Into<SharedString>, act: impl Fn(&mut Ned, &mut Window, &mut Context<Ned>) + 'static) {
        self.0.push(Some((label.into(), Box::new(act))));
    }

    pub fn line(&mut self) {
        self.0.push(None);
    }
}

/// Where a menu of `rows` lines opens for a click at `at`: up from it, or to its
/// left, when it would leave the window.
pub fn menu_place(at: Point<Pixels>, rows: usize, window: Size<Pixels>) -> Point<Pixels> {
    let scale = crate::theme::scale();
    // A row, and room for the edges and two rules.
    let (wide, tall) = (px(190. * scale), px((rows as f32 * 20.5 + 32.) * scale));
    let x = if at.x + wide > window.width { at.x - wide } else { at.x };
    let y = if at.y + tall > window.height { at.y - tall } else { at.y };
    point(x.max(px(4.)), y.max(px(4.)))
}

/// A number with a comma between each three digits.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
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
                        .relative()
                        .child(self.anchor(ViewMenu::Project))
                        .child(div().max_w(rems(240. / 13.)).truncate().child(world))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Project, window, cx))),
                )
                .child(
                    hint_key(chip("title-branch", self.view_menu == Some(ViewMenu::Branch), p), "Branches", crate::PickBranch)
                        .when(self.view_menu == Some(ViewMenu::Branch), |d| d.text_color(p.accent))
                        .child(icon(IconName::GitBranch, p.muted))
                        .relative()
                        .child(self.anchor(ViewMenu::Branch))
                        .child(div().max_w(rems(240. / 13.)).truncate().child(if self.git.status.branch.is_empty() { "No git".to_string() } else { self.git.status.branch.clone() }))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Branch, window, cx))),
                )
                .child(self.view_switch(p, cx))
                .child(div().flex_1())
                .child(
                    hint_key(icon_button("title-theme", IconName::Palette, self.view_menu == Some(ViewMenu::Theme), p), "Theme", crate::PickTheme)
                        .relative()
                        .child(self.anchor(ViewMenu::Theme))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Theme, window, cx))),
                )
                .child(hint_key(icon_button("title-settings", IconName::Settings, self.settings_open, p), "Settings", crate::OpenSettings).on_click(|_, window, cx| window.dispatch_action(Box::new(crate::OpenSettings), cx)))
                .child(hint_key(icon_button("title-search", IconName::Search, false, p), "Search", crate::Search).on_click(cx.listener(|this, _, window, cx| this.open_search("", window, cx)))),
        )
    }

    /// Keeps the place of a title bar button for the list that drops from it.
    fn anchor(&self, which: ViewMenu) -> impl IntoElement + use<> {
        let anchors = self.anchors.clone();
        canvas(
            move |at, _, _| {
                let mut anchors = anchors.borrow_mut();
                anchors.retain(|a| a.0 != which);
                anchors.push((which, at));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full()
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
                match menu {
                    ViewMenu::Timeline => hint_key(chip("view-timeline", self.view_menu == Some(menu), p), "Which timeline to read", crate::PickTimeline),
                    _ => hint_key(chip("view-chapter", self.view_menu == Some(menu), p), "Read only up to a chapter", crate::PickChapter),
                }
                    .relative()
                    .child(self.anchor(menu))
                    .when(changed, |d| d.text_color(p.yellow))
                    .child(icon(name, if changed { p.yellow } else { p.muted }))
                    .child(div().max_w(rems(280. / 13.)).truncate().child(label))
                    .child(icon(IconName::ChevronDown, p.muted))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| this.pick(menu, window, cx))),
            );
        }
        row
    }

    /// The right click menu of a file in the tree.
    fn row_choices(&self, path: std::path::PathBuf, at: Point<Pixels>, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut list = Choices::new();
        if path.is_file() {
            let (opened, below) = (path.clone(), path.clone());
            list.add("Open in Second Pane", move |this, _, cx| this.split_with(this.tab_of(opened.clone()), cx));
            list.add("Open in Bottom Panel", move |this, window, cx| this.dock_open(below.clone(), window, cx));
            list.line();
        }
        let named = path.clone();
        list.add("Copy Link", move |this, _, cx| this.copy_link_to(&named, cx));
        let styled = path.clone();
        list.add("Icon and Colour…", move |this, window, cx| this.pick_look(styled.clone(), window, cx));
        if path.is_file() {
            let tagged = path.clone();
            list.add("Tags…", move |this, window, cx| this.pick_tags(tagged.clone(), window, cx));
        }
        let shown = path.clone();
        list.add("Show in Finder", move |_, _, _| crate::media::show_in_finder(&shown));
        // The folder of the world stays where it is.
        if path != self.world.root {
            list.line();
            let renamed = path.clone();
            list.add("Rename…", move |this, window, cx| this.start_rename(renamed.clone(), window, cx));
            list.add("Move to Trash…", move |this, window, cx| this.ask_delete(path.clone(), window, cx));
        }
        self.context_menu(list, at, p, cx)
    }

    /// A right click menu. A click anywhere closes it.
    fn context_menu(&self, list: Choices, at: Point<Pixels>, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let at = menu_place(at, list.0.iter().flatten().count(), self.viewport);
        let mut card = menu(p).left(at.x).top(at.y);
        for (i, choice) in list.0.into_iter().enumerate() {
            card = match choice {
                None => card.child(div().flex_none().h(px(1.)).my_1().bg(p.border)),
                Some((label, act)) => card.child(row(("choice", i), p).rounded_sm().child(label).on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.row_menu = None;
                    this.tab_menu = None;
                    act(this, window, cx);
                    cx.notify();
                }))),
            };
        }
        let shut = |this: &mut Ned, cx: &mut Context<Ned>| {
            this.row_menu = None;
            this.tab_menu = None;
            cx.notify();
        };
        div()
            .id("menu-shade")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, _, cx| shut(this, cx)))
            .on_click(cx.listener(move |this, _, _, cx| shut(this, cx)))
            .child(card)
            .into_any_element()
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
        let notice = self.notice.clone().map(|n| div().pl_3().min_w_0().truncate().text_color(p.text).child(n));
        bar = bar.children(notice);
        bar = bar.child(div().flex_1()).child(
            hint(chip("problems", false, p), "Show the checks")
                .child(icon(IconName::TriangleAlert, if problems > 0 { p.yellow } else { p.muted }))
                .child(format!("{} notes · {problems} {}", self.world.notes.len(), if problems == 1 { "check" } else { "checks" }))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_right = true;
                    this.right_mode = crate::app::RightMode::Links;
                    this.scope = crate::app::Scope::Project;
                    cx.notify();
                })),
        );
        if let Some(id) = self.current() {
            let path = &self.world.note(id).path;
            // Text that is not saved counts too.
            let words = self.docs.get(path).map_or_else(|| ned_core::md::words(&self.world.note(id).text), |d| ned_core::md::words(&d.text));
            let (all, chapters) = self.manuscript_words();
            let about = if chapters == 0 { "Words in this note".into() } else { format!("Manuscript: {} words in {chapters} {}", grouped(all), if chapters == 1 { "chapter" } else { "chapters" }) };
            bar = bar.child(hint(div().id("words").flex_none().px_2().text_color(p.muted), about).child(format!("{} {}", grouped(words), if words == 1 { "word" } else { "words" })));
        }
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
        for tab in BottomTab::ALL {
            let on = self.show_bottom && self.tool() == Some(tab);
            bar = bar.child(bottom_hint(status_button(("bottom", tab as usize), tab_bar::tool_icon(tab), on, p), tab).on_click(cx.listener(move |this, _, window, cx| {
                if this.show_bottom && this.tool() == Some(tab) {
                    window.dispatch_action(Box::new(ToggleBottom), cx);
                } else {
                    this.set_bottom(tab, window, cx);
                }
            })));
        }
        bar.child(hint_key(status_button("toggle-left", IconName::PanelLeft, false, p), "Left panel", ToggleLeft).on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleLeft), cx)))
            .child(hint_key(status_button("toggle-right", IconName::PanelRight, false, p), "Right panel", ToggleRight).on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleRight), cx)))
    }
}

impl Render for Ned {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Shortcuts travel from the focused element, so something must have focus.
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        let p = self.palette(cx);
        self.keep_session();
        self.viewport = window.viewport_size();
        crate::theme::set_body_size(self.text_size);
        self.load_views(window, cx);
        self.sync_terminal(cx);
        QUIET.set(self.search_open || self.settings_open || self.view_menu.is_some() || self.new_menu || self.filter_menu || self.row_menu.is_some() || self.tab_menu.is_some());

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
            .when_some(self.view_menu, |d, which| d.child(if which == ViewMenu::Look { self.look_panel(p, cx) } else { self.picker_view(which, p, cx) }))
            .children(self.popup_views(p, cx))
            .children(self.row_menu.clone().map(|(path, at)| self.row_choices(path, at, p, cx)))
            .children(self.tab_menu.clone().map(|(place, tab, at)| self.tab_choices(place, tab, at, p, cx)))
            .when(self.settings_open, |d| d.child(self.settings_panel(p, cx)));
        let root = if self.search_open { root.child(self.search_overlay(p, window, cx)) } else { root };
        self.actions(root, cx)
    }
}
