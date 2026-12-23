//! The search box, which also lists commands, and the settings panel.

use super::{HEAD, button, icon, icon_button, popover, row, tag_dots};
use crate::app::{Hit, Ned};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::*;
use gpui_kit::*;

type Command = (&'static str, fn() -> Box<dyn Action>);

macro_rules! commands {
    ($(($label:literal, $action:ident)),* $(,)?) => {
        &[$(($label, || Box::new(crate::$action) as Box<dyn Action>)),*]
    };
}

/// Every command, for the list that `>` opens.
pub const COMMANDS: &[Command] = commands![
    ("Settings", OpenSettings),
    ("Search notes and files", Search),
    ("Go to a heading of this note", GoToHeading),
    ("New note from a template", NewNote),
    ("Save", Save),
    ("Close tab", CloseTab),
    ("Close other tabs", CloseOtherTabs),
    ("Reopen closed tab", ReopenTab),
    ("Move tab to the bottom panel, or back", MoveTab),
    ("Next tab", NextTab),
    ("Previous tab", PrevTab),
    ("Go back", Back),
    ("Go forward", Forward),
    ("Split right", SplitRight),
    ("Split down", SplitDown),
    ("Copy link to this note", CopyLink),
    ("Show this file in Finder", Reveal),
    ("Show source or reading view", ToggleSource),
    ("Show or hide left panel", ToggleLeft),
    ("Show or hide right panel", ToggleRight),
    ("Show or hide bottom panel", ToggleBottom),
    ("Terminal", ShowTerminal),
    ("Timeline", ShowTimeline),
    ("Git graph", ShowGitGraph),
    ("Scenes", ShowScenes),
    ("Travel times", ShowTravel),
    ("Assets", ShowAssets),
    ("Who knows what, claims and lies", ShowKnowledge),
    ("Saved views", SavedViews),
    ("Links of this note", ShowLinks),
    ("Git changes", ShowChanges),
    ("File history", ShowHistory),
    ("World tree", ShowWorld),
    ("File tree", ShowFiles),
    ("Checkpoint: commit all", Checkpoint),
    ("Switch branch", PickBranch),
    ("Open recent project or worktree", PickProject),
    ("Open folder", OpenFolder),
    ("Choose theme", PickTheme),
    ("Copy path", CopyPath),
    ("Copy relative path", CopyRelativePath),
    ("Rename this file", RenameFile),
    ("Icon and colour of this file", SetIcon),
    ("Tags of this file", EditTags),
    ("Open the tag guide", TagGuide),
    ("Choose timeline", PickTimeline),
    ("Read up to a chapter", PickChapter),
    ("Zoom text in", ZoomIn),
    ("Zoom text out", ZoomOut),
    ("Actual text size", ZoomReset),
    ("Zoom interface in", UiZoomIn),
    ("Zoom interface out", UiZoomOut),
    ("Actual interface size", UiZoomReset),
    ("Clear search history", ClearHistory),
    ("Quit ned", Quit),
];

/// The card that floats over a shaded window.
fn card(p: Palette, width: f32) -> Div {
    popover(p).w(rems(width / 14.)).overflow_hidden()
}

fn shade(id: &'static str) -> Stateful<Div> {
    div().id(id).absolute().inset_0().flex().justify_center().items_start().pt(rems(72. / 14.)).occlude()
}

impl Ned {
    pub(super) fn search_overlay(&self, p: Palette, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let results = self.search_results(cx);
        let count = results.len();
        let mut list = div().id("search-list").flex().flex_col().p_1().max_h(rems(420. / 14.)).overflow_y_scroll().track_scroll(&self.search_scroll);
        if results.is_empty() {
            list = list.child(div().px_2().py_1().text_color(p.muted).child("No match"));
        }
        let typed = self.search.read(cx).value();
        let mut section = String::new();
        // Where each hit sits in the list, for scrolling to it.
        let mut places = Vec::with_capacity(count);
        let mut children = 0;
        for (i, found) in results.into_iter().enumerate() {
            if found.section != section {
                section = found.section;
                if !section.is_empty() {
                    list = list.child(div().flex_none().px_2().pt_1p5().pb_0p5().text_sm().text_color(p.muted).child(section.clone()));
                    children += 1;
                }
            }
            places.push(children);
            children += 1;
            let line = row(("result", i), p)
                .h(rems(HEAD))
                .rounded_sm()
                .when(i == self.selected, |d| d.bg(p.active))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.selected = i;
                    this.accept_search(false, window, cx);
                }));
            let side = |text: String| div().flex_none().text_sm().text_color(p.muted).child(text);
            list = list.child(match found.hit {
                Hit::Note(id) => {
                    let note = self.world.note(id);
                    // For a hit in the text, show the line that has the words.
                    let text = self.found_in(id, &typed).map(|f| f.0);
                    line.child(self.note_icon(id, p.muted, p))
                        .child(div().flex_none().child(note.title.clone()))
                        .child(tag_dots(&self.world, id, p))
                        .child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.muted).children(text))
                        .child(side(note.kind.title().into()))
                }
                Hit::File(path) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let folder = path.parent().and_then(|f| f.strip_prefix(&self.world.root).ok()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    line.child(self.path_icon(&path, IconName::File, p.muted, p)).child(name).child(div().flex_1()).child(side(folder))
                }
                Hit::Command(n) => {
                    let (label, action) = COMMANDS[n];
                    line.child(label).child(div().flex_1()).children(Kbd::binding_for_action(action().as_ref(), None, window))
                }
                Hit::Heading(id, n) => {
                    let head = &self.world.note(id).parsed.headings[n];
                    let depth = head.level.saturating_sub(1) as f32;
                    line.pl(rems(0.5 + depth * 0.875)).child(icon(IconName::Hash, p.muted)).child(div().min_w_0().truncate().child(ned_core::md::plain(&head.text)))
                }
                Hit::Make(template, name) => line.child(icon(IconName::Plus, p.muted)).child(div().min_w_0().truncate().child(name)).child(div().flex_1()).child(side(template)),
                Hit::Query(query) => line.child(icon(IconName::Search, p.muted)).child(query),
            });
        }
        shade("shade").on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx))).child(
            card(p, 560.)
                .id("search")
                .on_click(|_, _, cx| cx.stop_propagation())
                .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "down" => this.selected = (this.selected + 1).min(count.saturating_sub(1)),
                        "up" => this.selected = this.selected.saturating_sub(1),
                        "escape" => this.close_search(window, cx),
                        _ => return,
                    }
                    // The first hit also brings its heading into view.
                    let at = if this.selected == 0 { 0 } else { places.get(this.selected).copied().unwrap_or(0) };
                    this.search_scroll.scroll_to_item(at);
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(div().p_1().border_b_1().border_color(p.border).child(Input::new(&self.search).appearance(false)))
                .child(list),
        )
    }

    pub(super) fn settings_panel(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        // A name, a line about it and the control.
        let setting = |name: &'static str, about: String, control: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_4()
                .py_1p5()
                .child(div().flex().flex_col().flex_1().min_w_0().child(name).child(div().text_sm().text_color(p.muted).child(about)))
                .child(control)
        };
        let section = |name: &'static str| div().px_4().pt_3().pb_1().mt_2().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.muted).border_t_1().border_color(p.border).child(name);
        let stepper = |id: usize, value: String, step: fn(&mut Ned, bool, &mut Window, &mut Context<Ned>), cx: &mut Context<Self>| {
            let side = |up: bool, cx: &mut Context<Self>| {
                icon_button(("step", id * 2 + usize::from(up)), if up { IconName::Plus } else { IconName::Minus }, false, p).on_click(cx.listener(move |this, _, window, cx| step(this, up, window, cx)))
            };
            div().flex().flex_none().items_center().gap_1().child(side(false, cx)).child(div().w(rems(44. / 14.)).flex().justify_center().text_sm().child(value)).child(side(true, cx)).into_any_element()
        };
        let options = self.options;
        let switch = |id: usize, on: bool, flip: fn(&mut crate::settings::Options), cx: &mut Context<Self>| {
            Switch::new(("switch", id))
                .checked(on)
                .small()
                .color(p.accent)
                .on_click(cx.listener(move |this, _: &bool, _, cx| {
                    let mut next = this.options;
                    flip(&mut next);
                    this.set_options(next, cx);
                }))
                .into_any_element()
        };
        let text_size = format!("{}", self.text_size.round());
        let ui_size = format!("{:.0}%", self.ui_scale * 100.);
        let theme = button("settings-theme", p)
            .child(crate::theme::choice(cx))
            .on_click(cx.listener(|this, _, window, cx| {
                this.settings_open = false;
                this.pick(crate::app::ViewMenu::Theme, window, cx);
            }))
            .into_any_element();
        let clear = button("settings-clear", p).child("Clear").on_click(cx.listener(|this, _, _, cx| this.clear_history(cx))).into_any_element();
        let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let kept = format!("{} and {} in this world", count(self.history.queries.len(), "search", "searches"), count(self.history.opens.len(), "opened file", "opened files"));
        let body = card(p, 500.)
            .id("settings")
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div().flex().items_center().pl_4().pr_3().pt_2().child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child("Settings")).child(icon_button("settings-close", IconName::X, false, p).on_click(cx.listener(|this, _, _, cx| {
                    this.settings_open = false;
                    this.sync_terminal(cx);
                    cx.notify();
                }))),
            )
            .child(section("Look"))
            .child(setting("Theme", "Your own themes go in the themes folder.".into(), theme))
            .child(setting("Text size", "Notes and files.".into(), stepper(0, text_size, |this, up, _, cx| this.zoom_text(if up { 1.3 } else { 1. / 1.3 }, cx), cx)))
            .child(setting("Interface size", "Panels, tabs and buttons.".into(), stepper(1, ui_size, |this, up, window, cx| this.zoom_ui(if up { 0.1 } else { -0.1 }, window, cx), cx)))
            .child(section("Work"))
            .child(setting("Reopen tabs", "Start with the tabs that were open last.".into(), switch(0, options.restore, |o| o.restore = !o.restore, cx)))
            .child(setting("Automatic checkpoints", "Keep a hidden commit when files change.".into(), switch(1, options.checkpoints, |o| o.checkpoints = !o.checkpoints, cx)))
            .child(section("Search"))
            .child(setting("Remember searches", "Put what you use often first. Never stored in the world.".into(), switch(2, options.remember, |o| o.remember = !o.remember, cx)))
            .child(setting("Search history", kept, clear))
            .child(div().h_2());
        shade("settings-shade")
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_open = false;
                this.sync_terminal(cx);
                cx.notify();
            }))
            .child(body)
    }
}
