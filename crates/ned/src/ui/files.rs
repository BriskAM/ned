//! Any file of the folder: the list in the left panel, and source code or
//! Markdown in a tab or popup. ned shows these files and never writes them.

use super::{chip, icon, row};
use crate::app::{Ned, Tab};
use crate::theme::Palette;
use crate::{OpenNote, OpenPath, ToggleFold};
use gpui_kit::assets::IconName;
use gpui_kit::component::highlighter::Language;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// A larger file is not read into the window.
const LARGEST: u64 = 3 * 1024 * 1024;

/// The folders already listed: each entry and whether it is a folder.
pub type Listing = RefCell<HashMap<PathBuf, Rc<Vec<(PathBuf, bool)>>>>;

/// Files and folders that nobody reads.
pub fn hidden(name: &str) -> bool {
    matches!(name, ".git" | ".DS_Store" | "target" | "node_modules" | "__pycache__")
}

pub struct FileView {
    /// The disk count when the file was read.
    stamp: u64,
    content: Content,
}

enum Content {
    Code { editor: Entity<EditorState>, text: SharedString },
    Markdown(SharedString),
    Not(&'static str),
}

fn read(path: &Path) -> Result<String, &'static str> {
    let size = std::fs::metadata(path).map_err(|_| "This file is gone.")?.len();
    if size > LARGEST {
        return Err("This file is too large to show here.");
    }
    let bytes = std::fs::read(path).map_err(|_| "This file cannot be read.")?;
    if bytes.contains(&0) {
        return Err("This is not a text file.");
    }
    String::from_utf8(bytes).map_err(|_| "This is not a text file.")
}

/// The name of the highlighter for a file.
fn language(path: &Path) -> &'static str {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let kind = match name.as_str() {
        "makefile" => "make",
        "cmakelists.txt" => "cmake",
        ".zshrc" | ".zprofile" | ".bashrc" | ".bash_profile" | ".profile" | ".env" => "bash",
        "cargo.lock" => "toml",
        _ => return Language::from_str(&path.extension().unwrap_or_default().to_string_lossy().to_lowercase()).name(),
    };
    Language::from_str(kind).name()
}

fn markdown(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn file_icon(path: &Path) -> IconName {
    if markdown(path) {
        IconName::FileText
    } else if ned_core::Media::of(path).is_some() {
        IconName::Image
    } else if language(path) != "text" {
        IconName::FileCode
    } else {
        IconName::File
    }
}

/// The source of a link that is a file next to the note, or `None` for the web.
fn local(folder: &Path, url: &str) -> Option<PathBuf> {
    if url.contains("://") || url.starts_with("mailto:") {
        return None;
    }
    let name = url.split('#').next().unwrap_or(url).replace("%20", " ");
    let path = folder.join(name);
    path.is_file().then(|| path.canonicalize().unwrap_or(path))
}

/// What a click on a link of the reading view does.
pub fn follow(url: &str, tab: bool, folder: &Path, path: &Path, keys: &Arc<Vec<String>>, window: &mut Window, cx: &mut App) {
    if let Some(id) = url.strip_prefix("ned:") {
        if let Ok(id) = id.parse() {
            window.dispatch_action(Box::new(OpenNote { id, tab }), cx);
        }
    } else if let Some(key) = url.strip_prefix("fold:") {
        if let Some(key) = key.parse().ok().and_then(|i: usize| keys.get(i)) {
            window.dispatch_action(Box::new(ToggleFold { path: path.into(), key: key.clone() }), cx);
        }
    } else if let Some(file) = local(folder, url) {
        window.dispatch_action(Box::new(OpenPath { path: file, tab }), cx);
    } else if url.contains("://") || url.starts_with("mailto:") {
        cx.open_url(url);
    }
}

impl Ned {
    /// The text with its fold marks and without its closed sections.
    pub(super) fn folded(&self, path: &Path, text: &str) -> (String, Arc<Vec<String>>) {
        let keys: Vec<String> = ned_core::fold::headings(text).into_iter().map(|h| h.2).collect();
        let empty = Default::default();
        let folded = self.folds.get(path).unwrap_or(&empty);
        let out = ned_core::fold::apply(text, folded, |key, closed| {
            let i = keys.iter().position(|k| k == key).unwrap_or(0);
            format!("[{}](fold:{i})", if closed { "▸" } else { "▾" })
        });
        (out, Arc::new(keys))
    }

    /// Closes every section of a file, or opens all when one is closed.
    pub fn toggle_all_folds(&mut self, path: &Path, text: &str, cx: &mut Context<Self>) {
        if self.folds.remove(path).is_none_or(|set| set.is_empty()) {
            let heads = ned_core::fold::headings(text);
            // Only the highest sections, so that opening one shows its parts.
            let top = ned_core::fold::foldable(&heads).map(|h| h.1).min();
            let keys = ned_core::fold::foldable(&heads).filter(|h| Some(h.1) == top).map(|h| h.2.clone()).collect();
            self.folds.insert(path.into(), keys);
        }
        self.pages.borrow_mut().clear();
        cx.notify();
    }

    pub fn toggle_fold(&mut self, path: &Path, key: &str, cx: &mut Context<Self>) {
        let set = self.folds.entry(path.into()).or_default();
        if !set.remove(key) {
            set.insert(key.to_string());
        }
        self.pages.borrow_mut().clear();
        cx.notify();
    }

    /// Reads the files that are on screen. An editor needs the window, so this
    /// runs before drawing.
    pub(super) fn load_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = |i: usize, tab: &Tab| match tab {
            Tab::File(path) => Some((i, path.clone())),
            Tab::Note(path) if self.source.contains(path) => Some((i, path.clone())),
            _ => None,
        };
        let mut wanted: Vec<(usize, PathBuf)> = self.panes.iter().enumerate().filter_map(|(i, p)| shown(i, p.tab()?)).collect();
        wanted.extend(self.popups.iter().filter_map(|p| shown(100, &p.tab)));
        let open: std::collections::HashSet<&Path> = self
            .panes
            .iter()
            .flat_map(|p| p.tabs.iter())
            .chain(self.popups.iter().map(|p| &p.tab))
            .filter_map(|t| match t {
                Tab::File(path) | Tab::Note(path) => Some(path.as_path()),
                _ => None,
            })
            .collect();
        self.views.retain(|k, _| open.contains(k.1.as_path()));
        for key in wanted {
            let source = self.source.contains(&key.1);
            let old = self.views.get(&key);
            let code = source || !markdown(&key.1);
            if old.is_some_and(|v| v.stamp == self.disk && matches!(v.content, Content::Code { .. }) == code) {
                continue;
            }
            let old = self.views.remove(&key);
            let content = match read(&key.1) {
                Err(why) => Content::Not(why),
                Ok(text) if !code => Content::Markdown(text.into()),
                Ok(text) => {
                    let text = SharedString::from(text);
                    match old.map(|v| v.content) {
                        // The same editor keeps its place when the file changes.
                        Some(Content::Code { editor, text: was }) => {
                            if was != text {
                                editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
                            }
                            Content::Code { editor, text }
                        }
                        _ => {
                            let name = language(&key.1);
                            let value = text.clone();
                            let editor = cx.new(|cx| EditorState::new(window, cx).language(name).soft_wrap(markdown(&key.1)).default_value(value));
                            Content::Code { editor, text }
                        }
                    }
                }
            };
            self.views.insert(key, FileView { stamp: self.disk, content });
        }
    }

    /// The source of a file, highlighted.
    pub(super) fn code_view(&self, slot: usize, path: &Path, p: Palette) -> Option<AnyElement> {
        match &self.views.get(&(slot.min(100), path.to_path_buf()))?.content {
            Content::Code { editor, .. } => Some(div().size_full().text_color(p.text).child(Editor::new(editor).readonly(true).appearance(false).h(relative(1.)).text_size(px(self.text_size - 2.))).into_any_element()),
            _ => None,
        }
    }

    /// A file that is not a note.
    pub(super) fn file_view(&self, slot: usize, path: &Path, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        if let Some(code) = self.code_view(slot, path, p) {
            return code;
        }
        match self.views.get(&(slot.min(100), path.to_path_buf())).map(|v| &v.content) {
            Some(Content::Markdown(source)) => {
                let body = ned_core::front::body(source);
                let text = format!("{}{}", self.world.properties(source), self.world.linked_text(body));
                let (text, keys) = self.folded(path, &text);
                let folder = path.parent().map(PathBuf::from).unwrap_or_default();
                let path = path.to_path_buf();
                let images = folder.clone();
                let view = TextView::markdown(("file", slot), SharedString::from(text))
                    .selectable(true)
                    .scrollable(true)
                    .image_source(move |uri| if uri.contains("://") { ImageSource::from(uri.clone()) } else { ImageSource::from(images.join(uri.as_ref())) })
                    .on_link_click(move |url, event, window, cx| follow(url, event.modifiers().platform, &folder, &path, &keys, window, cx));
                let column = div().size_full().max_w(px(self.text_size * 52.)).px_8().py_3().text_size(px(self.text_size)).line_height(relative(1.7)).child(view);
                div().size_full().flex().justify_center().child(column).into_any_element()
            }
            content => {
                let why = match content {
                    Some(Content::Not(why)) => why,
                    _ => "",
                };
                let file = path.to_path_buf();
                let finder = file.clone();
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .text_color(p.muted)
                    .child(why)
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(chip(("open-with", slot), false, p).border_1().border_color(p.border).child("Open in default app").on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&file))))
                            .child(chip(("reveal", slot), false, p).border_1().border_color(p.border).child("Show in Finder").on_click(move |_, _, _| crate::media::show_in_finder(&finder))),
                    )
                    .into_any_element()
            }
        }
    }

    fn entries(&self, dir: &Path) -> Rc<Vec<(PathBuf, bool)>> {
        if let Some(found) = self.listing.borrow().get(dir) {
            return found.clone();
        }
        let mut out: Vec<(PathBuf, bool)> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !hidden(&e.file_name().to_string_lossy()))
            .map(|e| (e.path(), e.path().is_dir()))
            .collect();
        out.sort_by_key(|(p, dir)| (!dir, p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()));
        let out = Rc::new(out);
        self.listing.borrow_mut().insert(dir.into(), out.clone());
        out
    }

    /// The open folders as a flat list of rows.
    pub(super) fn file_items(&self, dir: &Path, depth: usize, out: &mut Vec<(PathBuf, bool, usize)>) {
        for (path, is_dir) in self.entries(dir).iter() {
            out.push((path.clone(), *is_dir, depth));
            if *is_dir && self.open_dirs.contains(path) {
                self.file_items(path, depth + 1, out);
            }
        }
    }

    pub(super) fn file_row(&self, i: usize, item: &(PathBuf, bool, usize), p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let (path, dir, depth) = item.clone();
        let open = dir && self.open_dirs.contains(&path);
        let glyph = match (dir, open) {
            (true, true) => IconName::ChevronDown,
            (true, false) => IconName::ChevronRight,
            _ => file_icon(&path),
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        row(("file", i), p)
            .pl(rems((8. + depth as f32 * 12.) / 14.))
            .when(self.pane().tab().is_some_and(|t| matches!(t, Tab::File(x) | Tab::Note(x) | Tab::Asset(x) if *x == path)), |d| d.bg(p.active))
            .child(icon(glyph, p.muted))
            .child(name)
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if dir {
                    if !this.open_dirs.remove(&path) {
                        this.open_dirs.insert(path.clone());
                    }
                    cx.notify();
                } else {
                    this.open_path(path.clone(), event.modifiers().platform, cx);
                }
            }))
    }
}
