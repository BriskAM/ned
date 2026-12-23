//! The panes with their tabs, path line and reading view.

use super::{chip, icon, icon_button, kind_icon, menu, menu_row};
use crate::app::{Ned, Tab};
use gpui_kit::component::input::Input;
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::component::text::TextViewStyle;
use gpui_kit::*;
use ned_core::{Id, World};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A note made ready for the reading view.
#[derive(Clone)]
pub struct Page {
    text: SharedString,
    keys: Arc<Vec<String>>,
    cards: Arc<HashMap<String, Peek>>,
    dark: bool,
}

/// What the hover card shows for one link.
#[derive(Clone)]
pub struct Peek {
    title: SharedString,
    kind: SharedString,
    lines: Vec<SharedString>,
    palette: Palette,
}

impl Render for Peek {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        if self.title.is_empty() {
            return div().into_any_element();
        }
        let mut card = div()
            .w(rems(320./14.))
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .bg(p.panel)
            .text_color(p.text)
            .text_sm()
            .border_1()
            .border_color(p.border)
            .rounded_lg()
            .shadow_lg()
            .child(div().flex().justify_between().child(div().font_weight(FontWeight::SEMIBOLD).child(self.title.clone())).child(div().text_sm().text_color(p.muted).child(self.kind.clone())));
        for line in &self.lines {
            card = card.child(div().text_color(p.muted).child(line.clone()));
        }
        card.into_any_element()
    }
}

fn peek(world: &World, id: Id, reason: Option<&str>, palette: Palette) -> Peek {
    let note = world.note(id);
    let mut lines: Vec<SharedString> = note.parsed.fields.iter().take(4).map(|f| format!("{}: {}", f.key, ned_core::md::plain(&f.value)).into()).collect();
    let summary = ned_core::front::body(&note.text).lines().find(|l| !l.is_empty() && !l.starts_with(['#', '-', '|', '!', '>']) && !l.starts_with("Also known"));
    if let Some(summary) = summary {
        let mut short: String = ned_core::md::plain(summary).chars().take(180).collect();
        if short.len() < summary.len() {
            short.push('…');
        }
        lines.push(short.into());
    }
    let residents = world.residents(id);
    if !residents.is_empty() {
        let names: Vec<_> = residents.iter().map(|r| world.note(r.person).title.as_str()).collect();
        lines.push(format!("People here: {}", names.join(", ")).into());
    }
    if let Some(reason) = reason {
        lines.push(format!("Chosen because {reason}.").into());
    }
    Peek { title: note.title.clone().into(), kind: note.kind.title().into(), lines, palette }
}

/// How Markdown is laid out, with the measures of Zed's preview.
pub(super) fn prose(p: Palette) -> TextViewStyle {
    let mut style = TextViewStyle::default();
    style.paragraph_gap = rems(1.);
    // Zed steps its headings down by 30, 24, 20, 18, 16 and 14 on a body of 16.
    style.heading_font_size = Some(std::sync::Arc::new(|level, _| {
        let body = px(crate::theme::body_size());
        body * match level {
            1 => 1.875,
            2 => 1.5,
            3 => 1.25,
            4 => 1.125,
            5 => 1.,
            _ => 0.875,
        }
    }));
    style.table_cell = StyleRefinement::default().px(px(10.)).py(px(4.));
    style.code_block = StyleRefinement::default().p_2().border_1().border_color(p.border).rounded_md().bg(p.editor);
    style.inline_code.background_color = Some(p.text.opacity(0.08));
    style
}

impl Ned {
    pub(super) fn center(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.panes.len() == 1 {
            return self.pane_view(0, p, cx).into_any_element();
        }
        let group = if self.vertical_split { v_resizable("split-down") } else { h_resizable("split-right") };
        group
            .child(resizable_panel().child(self.pane_view(0, p, cx)))
            .child(resizable_panel().child(self.pane_view(1, p, cx)))
            .into_any_element()
    }

    fn pane_view(&self, index: usize, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let pane = &self.panes[index];
        let focused = self.focused == index;

        let mut tabs = div().id(("tabs", index)).flex().flex_none().h(rems(super::HEAD)).overflow_x_scroll().track_scroll(&self.tab_scroll[index]).bg(p.panel).text_sm();
        let arrow = |name: &'static str, glyph, back: bool, can: bool, cx: &mut Context<Self>| {
            if back { super::hint_key(icon_button((name, index), glyph, false, p), "Back", crate::Back) } else { super::hint_key(icon_button((name, index), glyph, false, p), "Forward", crate::Forward) }
                .when(!can, |d| d.opacity(0.4))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.focused = index;
                    this.step(back, cx);
                }))
        };
        tabs = tabs.child(
            div().flex().flex_none().h_full().items_center().px_1().border_r_1().border_b_1().border_color(p.border)
                .child(arrow("back", IconName::ArrowLeft, true, !pane.back.is_empty(), cx))
                .child(arrow("forward", IconName::ArrowRight, false, !pane.forward.is_empty(), cx)),
        );
        for (i, tab) in pane.tabs.iter().enumerate() {
            let (path, changed) = match tab {
                Tab::Note(path) | Tab::Asset(path) | Tab::File(path) => (path, false),
                Tab::Diff { path, .. } => (path, true),
            };
            let note = self.world.find_path(path).map(|id| self.world.note(id));
            let file = matches!(tab, Tab::Asset(_) | Tab::File(_)).then(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned());
            let title = file.or_else(|| note.map(|n| n.title.clone())).unwrap_or_else(|| "(gone)".to_string());
            let kind = note.map_or(ned_core::Kind::Note, |n| n.kind);
            let on = i == pane.active;
            tabs = tabs.child(
                div()
                    .id(("tab", index * 1000 + i))
                    .flex()
                    .flex_none()
                    .group("tab")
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
                    .child(icon(if changed { IconName::GitCompare } else if matches!(tab, Tab::Asset(_)) { IconName::Image } else if matches!(tab, Tab::File(_)) { IconName::File } else { kind_icon(kind) }, if on && focused { p.text } else { p.muted }))
                    .child(title)
                    .when(self.dirty(path), |d| d.child(div().size(rems(6./14.)).rounded_full().bg(p.yellow)))
                    .child(chip(("close", index * 1000 + i), false, p).px_0p5().when(!on, |d| d.invisible().group_hover("tab", |s| s.visible())).child(icon(IconName::X, p.muted)).on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.ask_close_tab(index, i, window, cx);
                    })))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.focused = index;
                        this.panes[index].active = i;
                        this.refresh_git(cx);
                        cx.notify();
                    })),
            );
        }

        // The line under the tabs runs on to the edge of the pane.
        tabs = tabs.child(div().flex_1().h_full().border_b_1().border_color(p.border));

        let crumb = pane.tab().map(|tab| {
            let (Tab::Note(path) | Tab::Asset(path) | Tab::File(path) | Tab::Diff { path, .. }) = tab;
            let relative: PathBuf = path.strip_prefix(&self.world.root).unwrap_or(path).into();
            let mut text = relative.iter().map(|c| c.to_string_lossy()).collect::<Vec<_>>().join("/");
            if self.world.find_path(path).is_some_and(|id| self.world.note(id).generated) {
                text = "From a travel table".into();
            }
            if let Tab::Diff { rev, .. } = tab {
                text.push_str(&format!("  ·  changes since {rev}"));
            }
            text
        });

        let body = match pane.tab() {
            None => div().size_full().flex().items_center().justify_center().text_color(p.muted).child("⌘K to search the world").into_any_element(),
            Some(Tab::Diff { text, path, rev }) => {
                let (path, rev) = (path.clone(), rev.clone());
                let restore = super::button(("restore", index), p)
                    .child("Restore this version")
                    .on_click(cx.listener(move |this, _, window, cx| this.restore_file(rev.clone(), path.clone(), window, cx)));
                div()
                    .id(("diff", index))
                    .size_full()
                    .overflow_y_scroll()
                    .px_8()
                    .py_4()
                    .child(div().flex().pb_3().text_sm().child(restore))
                    .child(super::right::diff_text(text, p))
                    .into_any_element()
            }
            Some(Tab::Note(path)) => match self.world.find_path(path) {
                Some(id) => self.note_body(index, id, p, cx),
                None => div().p_8().text_color(p.muted).child("Not in this view.").into_any_element(),
            },
            Some(Tab::Asset(path)) => self.asset_view(index, path, p, cx),
            Some(Tab::File(path)) => self.file_view(index, path, p, cx),
        };

        div()
            .id(("pane", index))
            .size_full()
            .flex()
            .flex_col()
            .min_w_0()
            .bg(p.editor)
            .capture_any_mouse_down(cx.listener(move |this, _, _, cx| this.focus_pane(index, cx)))
            .child(tabs)
            .children(crumb.map(|c| {
                let tags = match pane.tab() {
                    Some(Tab::Note(path)) => self.world.find_path(path).map(|id| self.tag_bar(index, id, p, cx)),
                    Some(Tab::File(path)) if path.extension().is_some_and(|e| e == "md") => Some(div().flex().flex_none().gap_0p5().child(self.source_button(index, path, p, cx))),
                    _ => None,
                };
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(rems(super::HEAD))
                    .pl_3()
                    .pr_1p5()
                    .text_sm()
                    .text_color(p.muted)
                    .border_b_1()
                    .border_color(p.border)
                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(c))
                    .children(self.dirty_mark(pane, p))
                    .children(tags)
                    .children(match pane.tab() {
                        Some(Tab::Note(path) | Tab::File(path)) if path.is_file() => {
                            let path = path.clone();
                            Some(super::hint(icon_button(("zed", index), IconName::ExternalLink, false, p), "Open in Zed").on_click(move |_, _, cx| super::files::open_in_zed(&path, cx)))
                        }
                        _ => None,
                    })
            }))
            .children((focused && self.noting.is_some() && pane.tab().is_some_and(|t| matches!(t, Tab::Note(path) if Some(path) == self.noting.as_ref()))).then(|| {
                div().flex_none().px_3().py_1().border_b_1().border_color(p.border).child(Input::new(&self.note_input).appearance(false))
            }))
            .child(div().flex_1().min_h_0().child(body))
    }

    /// Says that the file of the open tab is not saved.
    fn dirty_mark(&self, pane: &crate::app::Pane, p: Palette) -> Option<Div> {
        let (Tab::Note(path) | Tab::File(path)) = pane.tab()? else { return None };
        self.dirty(path).then(|| div().flex_none().px_1p5().text_color(p.yellow).child("Not saved  ⌘S"))
    }

    /// A note as its map or as its text.
    pub(super) fn note_body(&self, slot: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        if let Some(code) = self.code_view(slot, &self.world.note(id).path, p, cx) {
            return code;
        }
        match self.world.map(id).filter(|_| self.shows_map(id)) {
            Some(map) => self.map_view(slot, id, map, p, cx).into_any_element(),
            None => self.reading_view(slot, id, p, cx).into_any_element(),
        }
    }

    /// The linked text and hover cards of a note, built once for each load.
    fn page(&self, id: Id, p: Palette) -> Page {
        if let Some(page) = self.pages.borrow().get(&id).filter(|page| page.dark == p.dark) {
            return page.clone();
        }
        let note = self.world.note(id);
        let mut cards = HashMap::new();
        for link in &note.parsed.links {
            if let Some(to) = self.world.find(&link.target) {
                cards.entry(format!("ned:{to}")).or_insert_with(|| peek(&self.world, to, None, p));
            }
        }
        for mention in &self.world.mentions[id] {
            let Some(&to) = mention.candidates.first() else { continue };
            let url = format!("ned:{to}");
            if cards.contains_key(&url) && mention.candidates.len() == 1 {
                continue;
            }
            let mut card = peek(&self.world, to, mention.reason, p);
            if mention.reason.is_none() && mention.candidates.len() > 1 {
                let others: Vec<_> = mention.candidates.iter().map(|c| self.world.note(*c).title.clone()).collect();
                card.lines.push(format!("This name fits {}.", others.join(" and ")).into());
            }
            cards.insert(url, card);
        }
        let mut text = self.world.linked_markdown(id);
        if !note.companions.is_empty() {
            text.push_str("\n\n---\n\n## Notes\n");
        }
        for side in &note.companions {
            text.push_str(&format!("\n*Not canon. From the {} file.*\n\n", side.label));
            // The title of the file repeats the name, and its headings sit lower.
            let body: String = side.text.lines().filter(|l| !l.starts_with("# ")).map(|l| if l.starts_with('#') { format!("#{l}\n") } else { format!("{l}\n") }).collect();
            text.push_str(&self.world.linked_text(&body));
            for link in ned_core::md::parse(&body).links {
                if let Some(to) = self.world.find(&link.target) {
                    cards.entry(format!("ned:{to}")).or_insert_with(|| peek(&self.world, to, None, p));
                }
            }
        }
        let (text, keys) = self.folded(&note.path, &text);
        let page = Page { text: text.into(), keys, cards: Arc::new(cards), dark: p.dark };
        self.pages.borrow_mut().insert(id, page.clone());
        page
    }

    /// The tags of a note, at the end of its path line.
    fn tag_bar(&self, pane: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> Div {
        let note = self.world.note(id);
        let mut bar = div().relative().flex().flex_none().items_center().gap_0p5();
        for (i, tag) in note.tags.iter().enumerate() {
            let colour = p.named(self.world.tag_colour(tag));
            let tag = tag.clone();
            bar = bar.child(
                chip(("note-tag", pane * 1000 + i), false, p)
                    .px_1p5()
                    .child(div().size(rems(6./14.)).rounded_full().bg(colour))
                    .child(tag.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.filter_tag(&tag, cx))),
            );
        }
        if !note.generated {
            let path = note.path.clone();
            if !self.source.contains(&path) {
                bar = bar.child(super::hint(icon_button(("fold-all", pane), IconName::ChevronsDownUp, self.folds.get(&path).is_some_and(|f| !f.is_empty()), p), "Fold or open every heading").on_click(cx.listener(move |this, _, _, cx| {
                    let text = this.world.find_path(&path).map(|id| this.world.linked_markdown(id)).unwrap_or_default();
                    this.toggle_all_folds(&path, &text, cx);
                })));
            }
            bar = bar.child(self.source_button(pane, &note.path, p, cx));
        }
        if self.world.map(id).is_some() {
            let shown = self.shows_map(id);
            let path = note.path.clone();
            bar = bar.child(super::hint(icon_button(("show-map", pane), IconName::Map, shown, p), "Map or text").on_click(cx.listener(move |this, _, _, cx| {
                if !this.map_flipped.remove(&path) {
                    this.map_flipped.insert(path.clone());
                }
                cx.notify();
            })));
        }
        // Other views are read only.
        if !self.world.view.is_full_canon() {
            if let (Some(name), Some(_)) = (&self.world.view.alternate, &note.from_alternate) {
                bar = bar.child(div().px_1p5().text_color(p.yellow).child(format!("changed in {name}")));
            }
            return bar;
        }
        if note.generated {
            return bar;
        }
        let path = note.path.clone();
        let noting = self.noting.as_ref() == Some(&path);
        bar = bar.child(super::hint(icon_button(("add-note", pane), IconName::NotebookPen, noting, p), "Add a note about this file").on_click(cx.listener(move |this, _, window, cx| {
            this.noting = (this.noting.as_ref() != Some(&path)).then(|| path.clone());
            if this.noting.is_some() {
                this.note_input.update(cx, |input, cx| input.focus(window, cx));
            }
            cx.notify();
        })));
        let open = self.tag_menu == Some(id) && self.focused == pane;
        bar = bar.child(super::hint(icon_button(("add-tag", pane), IconName::Tag, open, p), "Tags").on_click(cx.listener(move |this, _, _, cx| {
            this.tag_menu = if this.tag_menu == Some(id) { None } else { Some(id) };
            cx.notify();
        })));
        if !open {
            return bar;
        }
        let mut choices: Vec<String> = self.world.tag_colours.iter().map(|t| t.0.clone()).collect();
        choices.extend(self.world.all_tags().into_iter().map(|t| t.0));
        choices.extend(["red", "orange", "yellow", "green", "blue", "purple"].map(String::from));
        let mut seen = std::collections::HashSet::new();
        choices.retain(|t| seen.insert(t.clone()));
        let mut list = menu(p).top(rems(24./14.)).right(px(0.)).text_color(p.text);
        for (i, tag) in choices.into_iter().enumerate() {
            let on = note.tags.contains(&tag);
            let colour = p.named(self.world.tag_colour(&tag));
            list = list.child(
                menu_row(("choose-tag", pane * 1000 + i), on, p)
                    .child(div().size(rems(6./14.)).rounded_full().bg(colour))
                    .child(tag.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_tag(id, &tag, cx))),
            );
        }
        // Drawn late, so the text of the note does not cover it.
        bar.child(deferred(list.on_mouse_down_out(cx.listener(|this, _, _, cx| {
            this.tag_menu = None;
            cx.notify();
        }))))
    }

    /// Switches a Markdown file between its reading view and its source.
    fn source_button(&self, pane: usize, path: &std::path::Path, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let path = path.to_path_buf();
        super::hint_key(icon_button(("source", pane), IconName::Code, self.source.contains(&path), p), "Markdown source", crate::ToggleSource).on_click(cx.listener(move |this, _, _, cx| this.toggle_source(&path, cx)))
    }

    /// The people of a place, as one line of names.
    fn people_line(&self, pane: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let residents = self.world.residents(id);
        if residents.is_empty() {
            return None;
        }
        let mut line = div().flex().flex_none().flex_wrap().items_center().gap_x_3().px_8().pt_3().text_sm().child(div().text_color(p.muted).child("People here"));
        for (i, r) in residents.into_iter().enumerate() {
            let person = r.person;
            line = line.child(
                div()
                    .id(("resident", pane * 100_000 + i))
                    .cursor_pointer()
                    .text_color(p.accent)
                    .hover(|s| s.underline())
                    .child(self.world.note(person).title.clone())
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.modifiers().platform { this.open(person, cx) } else { this.open_popup(person, cx) }
                    })),
            );
        }
        Some(line)
    }

    /// How the facts of a note change in the story. The reader view already
    /// shows the value of its chapter.
    fn change_line(&self, id: Id, p: Palette) -> Option<Div> {
        let changes = self.world.changes_of(id);
        if changes.is_empty() {
            return None;
        }
        let mut line = div().flex().flex_none().flex_wrap().items_center().gap_x_3().px_8().pt_2().text_sm().child(div().text_color(p.muted).child("Changes"));
        for (chapter, change) in changes {
            line = line.child(
                div()
                    .flex()
                    .gap_1()
                    .child(format!("{}: {}", change.fact, ned_core::md::plain(&change.now)))
                    .child(div().text_color(p.muted).child(format!("from {}", self.world.note(chapter).title))),
            );
        }
        Some(line)
    }

    fn reading_view(&self, pane: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let note = self.world.note(id);
        let Page { text, cards, keys, .. } = self.page(id, p);
        let folder = note.path.parent().map(PathBuf::from).unwrap_or_default();
        let (links, path) = (folder.clone(), note.path.clone());

        let view = TextView::markdown(("read", pane * 100_000 + id), text).style(prose(p))
            .selectable(true)
            .scrollable(true)
            .image_source(move |uri| {
                if uri.contains("://") {
                    ImageSource::from(uri.clone())
                } else {
                    ImageSource::from(folder.join(uri.as_ref()))
                }
            })
            .on_link_click(move |url, event, window, cx| super::files::follow(url, event.modifiers().platform, &links, &path, &keys, window, cx))
            .link_tooltip(move |url, _, cx| {
                let card = cards.get(url.as_ref()).cloned().unwrap_or_else(|| {
                    let (title, line) = match url.as_ref() {
                        // A fold mark needs no popup: the empty title draws nothing.
                        u if u.starts_with("fold:") => ("", ""),
                        "ned:missing" => ("Missing", "No note has this name."),
                        u => ("Link", u),
                    };
                    Peek { title: title.into(), kind: "".into(), lines: vec![line.to_string().into()], palette: p }
                });
                cx.new(|_| card).into()
            });

        let column = div()
            .h_full()
            .w_full()
            .max_w(px(self.text_size * 52.))
            .flex()
            .flex_col()
            .children(self.asset_strip(pane, id, p, cx))
            .children(self.people_line(pane, id, p, cx))
            .children(self.change_line(id, p))
            // The text view keeps 22 px on its left for the fold chevrons.
            .child(div().flex_1().min_h_0().pr_8().pl(px(4.)).py_3().text_size(px(self.text_size)).line_height(relative(1.5)).child(view));
        div().size_full().flex().justify_center().child(column)
    }
}
