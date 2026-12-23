//! The lists that drop from the title bar: a search box, rows in sections and
//! actions at the foot, the way Zed lays out its pickers.

use super::{icon, popover, row};
use crate::app::{Ned, ViewMenu};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ned_core::{Kind, View, git};
use std::path::PathBuf;

#[derive(Clone)]
pub enum Pick {
    Folder(PathBuf),
    Branch(String),
    NewBranch(String),
    Theme(String),
    View(View),
    Facet(Kind, String, String),
    ClearFacets(Kind),
    Tag(String),
    Known(Option<String>),
    OpenView(String),
    SaveView(String),
    DeleteView(String),
    /// A line that only says something.
    Nothing,
}

pub struct Entry {
    section: String,
    /// The colour of a tag, or of a value that is a colour.
    dot: Option<String>,
    title: String,
    /// A second line.
    detail: String,
    /// Quiet words after the title.
    note: String,
    /// How many have it, at the right.
    count: Option<usize>,
    chosen: bool,
    pick: Pick,
}

fn short(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if text.starts_with(&home) => text.replacen(&home, "~", 1),
        _ => text,
    }
}

impl Ned {
    /// Opens one of the pickers, or closes it when it is the open one.
    pub fn pick(&mut self, which: ViewMenu, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_menu == Some(which) {
            self.view_menu = None;
            self.focus.focus(window, cx);
        } else {
            if which == ViewMenu::Theme {
                crate::theme::reload(cx);
            }
            self.refresh_git(cx);
            self.view_menu = Some(which);
            self.selected = 0;
            self.picker_scroll.scroll_to_item(0);
            let hint = match which {
                ViewMenu::Project => "Search folders…",
                ViewMenu::Branch => "Search or name a new branch…",
                ViewMenu::Theme => "Search themes…",
                ViewMenu::Facets(_) => "Search filters…",
                ViewMenu::Tags => "Search or type a new tag…",
                ViewMenu::Look => "Search icons, or type a colour…",
                ViewMenu::Timeline => "Search timelines…",
                ViewMenu::AsOf => "Search chapters…",
                ViewMenu::Known => "Search chapters…",
                ViewMenu::Views => "Open a view, or name a new one…",
            };
            self.picker.update(cx, |input, cx| {
                input.set_placeholder(hint, window, cx);
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
        }
        cx.notify();
    }

    fn pick_entries(&self, which: ViewMenu, cx: &App) -> Vec<Entry> {
        let typed = self.picker.read(cx).value().trim().to_string();
        let wanted = typed.to_lowercase();
        let entry = |section: &str, title: String, detail: String, chosen, pick| Entry { section: section.into(), dot: None, title, detail, note: String::new(), count: None, chosen, pick };
        let mut out = Vec::new();
        match which {
            ViewMenu::Project => {
                let here = &self.world.root;
                for (path, branch) in git::worktrees(here) {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let chosen = path == *here;
                    out.push(entry("Worktrees", name, format!("{branch}  ·  {}", short(&path)), chosen, Pick::Folder(path)));
                }
                for path in crate::settings::recent_all().into_iter().filter(|p| p != here) {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    out.push(entry("Recent", name, short(&path), false, Pick::Folder(path)));
                }
            }
            ViewMenu::Branch => {
                let status = &self.git.status;
                for branch in &status.branches {
                    out.push(entry("Branches", branch.clone(), String::new(), *branch == status.branch, Pick::Branch(branch.clone())));
                }
            }
            ViewMenu::Theme => {
                let choice = crate::theme::choice(cx);
                for name in crate::theme::names(cx) {
                    out.push(entry("Themes", name.clone(), String::new(), name == choice, Pick::Theme(name)));
                }
            }
            ViewMenu::Facets(_) | ViewMenu::Tags | ViewMenu::Look => {}
            ViewMenu::Known => {
                for chapter in std::iter::once(None).chain(self.chapter_titles.iter().cloned().map(Some)) {
                    let name = chapter.clone().unwrap_or_else(|| "All chapters".into());
                    out.push(entry("Knowledge up to", name, String::new(), chapter == self.known_upto, Pick::Known(chapter)));
                }
            }
            ViewMenu::Views => {
                for name in self.saved_views() {
                    out.push(entry("Saved views", name.clone(), String::new(), false, Pick::OpenView(name)));
                }
            }
            ViewMenu::Timeline => {
                let view = &self.world.view;
                for alternate in std::iter::once(None).chain(self.world.alternates.iter().cloned().map(Some)) {
                    let name = alternate.clone().unwrap_or_else(|| "Canon".into());
                    let section = if alternate.is_some() { "Alternate timelines" } else { "Timelines" };
                    let next = View { alternate, as_of: view.as_of.clone() };
                    out.push(entry(section, name, String::new(), next == *view, Pick::View(next)));
                }
            }
            ViewMenu::AsOf => {
                let view = &self.world.view;
                // The chapter list comes from the whole story, not from the view.
                for chapter in std::iter::once(None).chain(self.chapter_titles.iter().cloned().map(Some)) {
                    let name = chapter.clone().unwrap_or_else(|| "All chapters".into());
                    let next = View { alternate: view.alternate.clone(), as_of: chapter };
                    out.push(entry("Read up to", name, String::new(), next == *view, Pick::View(next)));
                }
            }
        }
        match which {
            ViewMenu::Facets(kind) => {
                let chosen = self.facets.get(&kind);
                if chosen.is_some_and(|c| !c.is_empty()) {
                    out.push(entry("", "Clear filters".into(), String::new(), false, Pick::ClearFacets(kind)));
                }
                for facet in self.world.facets(kind) {
                    let section = facet.name.strip_prefix("field:").unwrap_or(&facet.name).to_string();
                    for (value, count) in facet.values {
                        let on = chosen.is_some_and(|c| c.contains(&(facet.name.clone(), value.clone())));
                        let dot = if facet.name == "Colour" { Some(value.clone()) } else if facet.name.starts_with("field:") { None } else { Some(self.world.tag_colour(&value).to_string()) };
                        out.push(Entry { dot, count: Some(count), ..entry(&section, value.clone(), String::new(), on, Pick::Facet(kind, facet.name.clone(), value)) });
                    }
                }
            }
            ViewMenu::Tags => {
                let (kind, have) = self.target_tags();
                // The guide first, by its groups, then tags that are only in use.
                let mut known: Vec<(String, String, String)> = self
                    .world
                    .guide
                    .iter()
                    .filter(|r| r.suits(kind) || have.contains(&r.tag))
                    .map(|r| (if r.group.is_empty() { "Tags".to_string() } else { r.group.clone() }, r.tag.clone(), r.meaning.clone()))
                    .collect();
                known.sort_by(|a, b| a.0.cmp(&b.0));
                let used = self.world.all_tags().into_iter().map(|t| t.0).chain(self.world.tag_colours.iter().map(|t| t.0.clone())).chain(have.clone());
                for tag in used {
                    if !known.iter().any(|k| k.1 == tag) && !self.world.guide.iter().any(|r| r.tag == tag) {
                        known.push(("Other tags".into(), tag, String::new()));
                    }
                }
                for (group, tag, meaning) in known {
                    let dot = Some(self.world.tag_colour(&tag).to_string());
                    out.push(Entry { dot, note: meaning, ..entry(&group, tag.clone(), String::new(), have.contains(&tag), Pick::Tag(tag)) });
                }
            }
            _ => {}
        }
        out.retain(|e| e.title.to_lowercase().contains(&wanted) || e.note.to_lowercase().contains(&wanted) || e.detail.to_lowercase().contains(&wanted) || e.section.to_lowercase().contains(&wanted));
        if which == ViewMenu::Views {
            let views = self.saved_views();
            if typed.is_empty() {
                out.push(entry("Save", "Type a name to save what is open".into(), String::new(), false, Pick::Nothing));
            } else {
                let word = if views.contains(&typed) { "Replace" } else { "Save as" };
                out.push(entry("Save", format!("{word} {typed}"), String::new(), false, Pick::SaveView(typed.clone())));
                for name in views.into_iter().filter(|v| v.to_lowercase().contains(&wanted)) {
                    out.push(entry("Delete", format!("Delete {name}"), String::new(), false, Pick::DeleteView(name)));
                }
            }
        }
        if which == ViewMenu::Tags && !wanted.is_empty() && !out.iter().any(|e| matches!(&e.pick, Pick::Tag(t) if *t == wanted)) {
            out.push(entry("New", format!("Add tag {wanted}"), String::new(), false, Pick::Tag(wanted.clone())));
        }
        if which == ViewMenu::Branch && !typed.is_empty() && !self.git.status.branches.contains(&typed) {
            out.push(entry("Branches", format!("Create branch {typed}"), String::new(), false, Pick::NewBranch(typed)));
        }
        out
    }

    /// Takes the marked row, on Enter.
    pub fn accept_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(which) = self.view_menu else { return };
        if let Some(entry) = self.pick_entries(which, cx).into_iter().nth(self.selected) {
            self.take(entry.pick, window, cx);
        }
    }

    fn take(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            // The theme list stays open, so that themes can be tried in turn.
            Pick::Theme(name) => return self.set_theme(&name, window, cx),
            Pick::Folder(path) if path != self.world.root => {
                self.settle(self.unsaved(), window, cx, move |this, window, cx| this.load_folder(&path, window, cx));
            }
            Pick::Folder(_) => {}
            Pick::View(view) => self.set_view(view, cx),
            // Filters and tags stay open, to set more than one.
            Pick::Facet(kind, facet, value) => {
                let chosen = self.facets.entry(kind).or_default();
                if !chosen.remove(&(facet.clone(), value.clone())) {
                    chosen.insert((facet, value));
                }
                self.show_left = true;
                return cx.notify();
            }
            Pick::ClearFacets(kind) => {
                self.facets.remove(&kind);
                self.selected = 0;
                return cx.notify();
            }
            Pick::Tag(tag) => return self.toggle_target_tag(&tag, cx),
            Pick::Known(chapter) => self.known_upto = chapter,
            Pick::OpenView(name) => self.open_view_named(&name, window, cx),
            Pick::SaveView(name) => self.save_view(&name, cx),
            Pick::DeleteView(name) => self.delete_view(&name, cx),
            Pick::Nothing => return,
            Pick::Branch(name) => self.switch_branch(name, false, cx),
            Pick::NewBranch(name) => self.switch_branch(name, true, cx),
        }
        self.view_menu = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn switch_branch(&mut self, name: String, create: bool, cx: &mut Context<Self>) {
        if !self.unsaved().is_empty() {
            return self.say("Save your files first, then change the branch.", cx);
        }
        match git::switch(&self.world.root, &name, create) {
            Ok(()) => self.say(format!("On branch {name}."), cx),
            Err(error) => self.say(format!("{error:#}").lines().next().unwrap_or_default().to_string(), cx),
        }
        self.refresh_git(cx);
    }

    pub(super) fn picker_view(&self, which: ViewMenu, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.pick_entries(which, cx);
        let mut list = div().id("picker-list").flex().flex_col().py_1().max_h(rems(360./13.)).overflow_y_scroll().track_scroll(&self.picker_scroll);
        if entries.is_empty() {
            list = list.child(div().px_3().py_1().text_color(p.muted).child("No match"));
        }
        let mut section = String::new();
        let count = entries.len();
        // Where each row sits in the list, for scrolling to it.
        let mut places = Vec::with_capacity(count);
        let mut children = 0;
        for (i, entry) in entries.into_iter().enumerate() {
            if entry.section != section {
                section = entry.section.clone();
                list = list.child(div().flex_none().px_3().pt_1p5().pb_0p5().text_sm().text_color(p.muted).child(section.clone()));
                children += 1;
            }
            places.push(children);
            children += 1;
            let two = !entry.detail.is_empty();
            let pick = entry.pick.clone();
            list = list.child(
                row(("pick", i), p)
                    .mx_1()
                    .rounded_sm()
                    .when(two, |d| d.h(rems(38./13.)))
                    .when(i == self.selected, |d| d.bg(p.active))
                    .child(div().flex().flex_none().w(rems(14./13.)).when(entry.chosen, |d| d.child(icon(IconName::Check, p.accent))))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .children(entry.dot.map(|c| div().flex_none().size(rems(7. / 14.)).rounded_full().bg(p.named(&c))))
                                    .child(div().min_w_0().truncate().child(entry.title))
                                    .when(!entry.note.is_empty(), |d| d.child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.muted).child(entry.note))),
                            )
                            .when(two, |d| d.child(div().text_sm().text_color(p.muted).truncate().child(entry.detail))),
                    )
                    .children(entry.count.map(|n| div().flex_none().text_sm().text_color(p.muted).child(n.to_string())))
                    .on_click(cx.listener(move |this, _, window, cx| this.take(pick.clone(), window, cx))),
            );
        }
        let wide = match which {
            ViewMenu::Theme => 260.,
            ViewMenu::Facets(_) => 280.,
            ViewMenu::Tags => 420.,
            _ => 360.,
        };
        let head = self.target.as_ref().filter(|_| which == ViewMenu::Tags).map(|path| {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .pt_2()
                .pb_1()
                .child(self.path_icon(path, IconName::File, p.muted, p))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(super::button("edit-guide", p).child("Tag guide").on_click(cx.listener(|this, _, _, cx| {
                    this.view_menu = None;
                    this.open_guide(cx);
                })))
        });
        let mut card = popover(p)
            .id("picker")
            .w(rems(wide / 13.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "down" => this.selected = (this.selected + 1).min(count.saturating_sub(1)),
                    "up" => this.selected = this.selected.saturating_sub(1),
                    _ => return,
                }
                let at = if this.selected == 0 { 0 } else { places.get(this.selected).copied().unwrap_or(0) };
                this.picker_scroll.scroll_to_item(at);
                cx.stop_propagation();
                cx.notify();
            }))
            .children(head)
            .child(div().px_1().py_1().border_b_1().border_color(p.border).child(Input::new(&self.picker).appearance(false)))
            .child(list);
        // A list hangs from its button, and stays inside the window.
        let scale = crate::theme::scale();
        let (wide, room) = (px(wide * scale), self.viewport);
        card = match which {
            ViewMenu::Tags | ViewMenu::Known | ViewMenu::Views => card,
            ViewMenu::Facets(_) => {
                let tall = px((children as f32 * 21. + 54.).min(414.) * scale);
                let top = (self.menu_at + px(12. * scale)).min(room.height - tall - px(12.)).max(px(34. * scale));
                card.absolute().left(px(20. * scale)).top(top)
            }
            _ => {
                let at = self.anchors.borrow().iter().find(|a| a.0 == which).map_or(px(76. * scale), |a| a.1.left());
                card.absolute().top(rems(34. / 13.)).left(at.min(room.width - wide - px(8.)).max(px(8.)))
            }
        };
        if which == ViewMenu::Project {
            card = card.child(div().flex().flex_col().py_1().border_t_1().border_color(p.border).child(row("open-folder", p).mx_1().rounded_sm().child(icon(IconName::FolderOpen, p.muted)).child("Open Folder…").on_click(cx.listener(|this, _, window, cx| {
                this.view_menu = None;
                this.settle(this.unsaved(), window, cx, |this, window, cx| this.open_folder(window, cx));
                cx.notify();
            }))));
        }
        div()
            .id("picker-shade")
            .absolute()
            .inset_0()
            .occlude()
            // The tags of a file open where its icon panel does.
            .when(matches!(which, ViewMenu::Tags | ViewMenu::Known | ViewMenu::Views), |d| d.flex().justify_center().items_start().pt(rems(72. / 14.)))
            .on_click(cx.listener(|this, _, window, cx| {
                this.view_menu = None;
                this.focus.focus(window, cx);
                cx.notify();
            }))
            .child(card)
            .into_any_element()
    }
}
