//! Any file of the folder: the list in the left panel, and source code or
//! Markdown in a tab or popup. A file is written only when you save it.
//!
//! Every view of a file shares one buffer, so two views never disagree, and
//! unsaved text stays when its tab goes away.

use super::{chip, row};
use crate::app::{Ned, Tab};
use crate::theme::Palette;
use crate::{OpenNote, OpenPath, ToggleFold};
use gpui_kit::assets::IconName;
use gpui_kit::component::highlighter::Language;
use gpui_kit::component::input::{Editor, EditorState, InputEvent, Position};
use gpui_kit::component::text::{TextView, TextViewState};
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

/// The text of one file that is open in an editor.
pub struct Doc {
    pub text: SharedString,
    /// What the file held when it was last read or saved.
    saved: SharedString,
    /// Counts changes of `text`, so that each editor can follow.
    rev: u64,
    /// The file changed on disk while there is unsaved text.
    pub stale: bool,
}

impl Doc {
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
}

pub enum FileView {
    Code { editor: Entity<EditorState>, rev: u64, _changes: Subscription },
    /// The page is made once, not on each frame.
    Markdown { page: SharedString, keys: Arc<Vec<String>> },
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
        ".zshrc" | ".zprofile" | ".bashrc" | ".bash_profile" | ".profile" | ".env" => "bash",
        "cargo.lock" => "toml",
        _ => return Language::from_str(&path.extension().unwrap_or_default().to_string_lossy().to_lowercase()).name(),
    };
    Language::from_str(kind).name()
}

fn markdown(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

pub(super) fn file_icon(path: &Path) -> IconName {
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

/// Hands a file to Zed, or to its own app when Zed is not there.
pub fn open_in_zed(path: &Path, cx: &App) {
    let zed = std::process::Command::new("/usr/bin/open").args(["-a", "Zed"]).arg(path).status();
    if !zed.is_ok_and(|s| s.success()) {
        cx.open_with_system(path);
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
        self.forget_pages();
        cx.notify();
    }

    pub fn toggle_fold(&mut self, path: &Path, key: &str, cx: &mut Context<Self>) {
        let set = self.folds.entry(path.into()).or_default();
        if !set.remove(key) {
            set.insert(key.to_string());
        }
        self.forget_pages();
        cx.notify();
    }

    pub fn dirty(&self, path: &Path) -> bool {
        self.docs.get(path).is_some_and(Doc::dirty)
    }

    /// The files with unsaved text.
    pub fn unsaved(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self.docs.iter().filter(|d| d.1.dirty()).map(|d| d.0.clone()).collect();
        out.sort();
        out
    }

    /// Writes a file. It does not write over a change that you have not seen,
    /// unless `force` is set. Returns whether the text is now on disk.
    pub fn save(&mut self, path: &Path, force: bool, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.docs.get_mut(path) else { return true };
        if !doc.dirty() && !doc.stale {
            return true;
        }
        let there = read(path).ok();
        if !force && there.as_deref().is_some_and(|t| t != doc.saved.as_ref() && t != doc.text.as_ref()) {
            doc.stale = true;
            cx.notify();
            return false;
        }
        let done = std::fs::write(path, doc.text.as_bytes());
        match done {
            Ok(()) => {
                doc.saved = doc.text.clone();
                doc.stale = false;
            }
            Err(error) => self.say(format!("Cannot save {}: {error}", path.display()), cx),
        }
        cx.notify();
        !self.dirty(path)
    }

    /// Drops the unsaved text and takes what the file holds.
    pub fn revert(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(doc) = self.docs.get_mut(path) else { return };
        match read(path) {
            Ok(text) => {
                doc.saved = text.into();
                doc.text = doc.saved.clone();
                doc.rev += 1;
                doc.stale = false;
            }
            Err(_) => {
                self.docs.remove(path);
            }
        }
        cx.notify();
    }

    /// Takes changes made by other programs, and keeps unsaved text.
    fn follow_disk(&mut self) {
        self.docs.retain(|path, doc| {
            let Ok(there) = read(path) else {
                doc.stale = doc.dirty();
                return doc.stale;
            };
            if there == doc.saved.as_ref() {
                doc.stale = false;
            } else if there == doc.text.as_ref() {
                doc.saved = doc.text.clone();
                doc.stale = false;
            } else if doc.dirty() {
                doc.stale = true;
            } else {
                doc.saved = there.into();
                doc.text = doc.saved.clone();
                doc.rev += 1;
            }
            true
        });
    }

    fn editor(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> FileView {
        if !self.docs.contains_key(path) {
            match read(path) {
                Ok(text) => {
                    let text = SharedString::from(text);
                    self.docs.insert(path.into(), Doc { saved: text.clone(), text, rev: 0, stale: false });
                }
                Err(why) => return FileView::Not(why),
            }
        }
        let (value, rev) = (self.docs[path].text.clone(), self.docs[path].rev);
        let (name, wrap) = (language(path), markdown(path));
        let editor = cx.new(|cx| EditorState::new(window, cx).language(name).soft_wrap(wrap).default_value(value));
        let file = path.to_path_buf();
        let changes = cx.subscribe_in(&editor, window, move |this, editor, event, _, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let value = editor.read(cx).value();
            let Some(doc) = this.docs.get_mut(&file) else { return };
            if doc.text == value {
                return;
            }
            doc.text = value;
            doc.rev += 1;
            let rev = doc.rev;
            this.views.retain(|_, v| !matches!(v, FileView::Markdown { .. }));
            // This editor is already up to date.
            for (key, view) in &mut this.views {
                if let FileView::Code { editor: other, rev: at, .. } = view {
                    if key.1 == file && other == editor {
                        *at = rev;
                    }
                }
            }
            cx.notify();
        });
        FileView::Code { editor, rev, _changes: changes }
    }

    fn markdown_page(&self, path: &Path) -> FileView {
        // Unsaved text shows here too.
        let source = match self.docs.get(path) {
            Some(doc) => doc.text.clone(),
            None => match read(path) {
                Ok(text) => text.into(),
                Err(why) => return FileView::Not(why),
            },
        };
        let text = format!("{}{}", self.world.properties(&source), self.world.linked_text(ned_core::front::body(&source)));
        let (page, keys) = self.folded(path, &text);
        FileView::Markdown { page: page.into(), keys }
    }

    /// Drops the made pages, after a change of the text, the world or a fold.
    pub fn forget_pages(&mut self) {
        self.pages.borrow_mut().clear();
        self.manuscript.set(None);
        self.views.retain(|_, v| !matches!(v, FileView::Markdown { .. }));
    }

    /// Prepares the files that are on screen. An editor needs the window, so
    /// this runs before drawing.
    pub(super) fn load_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.docs_seen != self.disk {
            self.docs_seen = self.disk;
            self.follow_disk();
            self.views.retain(|_, v| matches!(v, FileView::Code { .. }));
        }
        let shown = |i: usize, tab: &Tab| match tab {
            Tab::File(path) => Some((i, path.clone())),
            Tab::Note(path) if self.source.contains(path) => Some((i, path.clone())),
            _ => None,
        };
        let mut wanted: Vec<(usize, PathBuf)> = self.panes.iter().enumerate().filter_map(|(i, p)| shown(i, p.tab()?)).collect();
        if let Some(tab) = self.dock_doc().filter(|_| self.show_bottom) {
            wanted.extend(shown(crate::app::DOCK_SLOT, tab));
        }
        wanted.extend(self.popups.iter().filter_map(|p| shown(100, &p.tab)));
        let open: std::collections::HashSet<PathBuf> = self
            .open_docs()
            .filter_map(|t| match t {
                Tab::File(path) | Tab::Note(path) => Some(path.clone()),
                _ => None,
            })
            .collect();
        self.views.retain(|k, _| open.contains(&k.1));
        self.docs.retain(|path, doc| open.contains(path) || doc.dirty());
        self.reads.borrow_mut().retain(|k, _| open.contains(&k.1));
        for key in wanted {
            let code = self.source.contains(&key.1) || !markdown(&key.1);
            match self.views.get_mut(&key) {
                Some(FileView::Code { editor, rev, .. }) if code => {
                    if let Some(doc) = self.docs.get(&key.1) {
                        if *rev != doc.rev {
                            let text = doc.text.clone();
                            *rev = doc.rev;
                            editor.clone().update(cx, |state, cx| state.set_value(text, window, cx));
                        }
                        continue;
                    }
                }
                Some(FileView::Markdown { .. }) if !code => continue,
                Some(FileView::Not(_)) => continue,
                _ => {}
            }
            let view = if code {
                self.editor(&key.1, window, cx)
            } else {
                self.markdown_page(&key.1)
            };
            self.views.insert(key, view);
        }
        if let Some((slot, path, n)) = self.jump.take() {
            self.show_heading(slot, path, n, window, cx);
        }
    }

    /// Brings a heading of an open note to the top of its view.
    fn show_heading(&mut self, slot: usize, path: PathBuf, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.world.find_path(&path) else { return };
        if let Some(FileView::Code { editor, .. }) = self.views.get(&(slot, path.clone())) {
            let Some(line) = self.world.note(id).parsed.headings.get(n).map(|h| h.line as u32 - 1) else { return };
            editor.clone().update(cx, |state, cx| state.set_cursor_position(Position::new(line, 0), window, cx));
            return;
        }
        // The heading may be in a closed section.
        if self.folds.remove(&path).is_some_and(|f| !f.is_empty()) {
            self.forget_pages();
        }
        let p = self.palette(cx);
        let text = self.page_text(id, p);
        if let Some(at) = ned_core::fold::heading_at(&text, n) {
            self.read_state(slot, &path, &text, cx).update(cx, |state, cx| state.scroll_to_source(at, cx));
        }
    }

    /// The reading view of a file keeps its place while other tabs are shown.
    pub(super) fn read_state(&self, slot: usize, path: &Path, text: &str, cx: &mut Context<Self>) -> Entity<TextViewState> {
        let mut reads = self.reads.borrow_mut();
        let state = reads.entry((slot.min(100), path.to_path_buf())).or_insert_with(|| {
            let state = cx.new(|cx| TextViewState::markdown(text, cx));
            // Long text is parsed aside, and shows when it is ready.
            cx.observe(&state, |_, _, cx| cx.notify()).detach();
            state
        });
        state.update(cx, |state, cx| state.set_text(text, cx));
        state.clone()
    }

    /// The source of a file, highlighted, to read and to change.
    pub(super) fn code_view(&self, slot: usize, path: &Path, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let FileView::Code { editor, .. } = self.views.get(&(slot.min(100), path.to_path_buf()))? else { return None };
        if !self.source.contains(path) && markdown(path) {
            return None;
        }
        let stale = self.docs.get(path).is_some_and(|d| d.stale).then(|| {
            let (mine, theirs) = (path.to_path_buf(), path.to_path_buf());
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .text_sm()
                .border_b_1()
                .border_color(p.border)
                .child(div().flex_1().text_color(p.yellow).child("Changed on disk. Your text is not saved."))
                .child(chip(("revert", slot), false, p).child("Load the file").on_click(cx.listener(move |this, _, _, cx| this.revert(&theirs, cx))))
                .child(chip(("overwrite", slot), false, p).child("Save mine").on_click(cx.listener(move |this, _, _, cx| {
                    this.save(&mine, true, cx);
                })))
        });
        let editor = Editor::new(editor).appearance(false).h(relative(1.)).text_size(px(self.text_size - 2.));
        Some(div().size_full().flex().flex_col().text_color(p.text).children(stale).child(div().flex_1().min_h_0().child(editor)).into_any_element())
    }

    /// A file that is not a note.
    pub(super) fn file_view(&self, slot: usize, path: &Path, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        if let Some(code) = self.code_view(slot, path, p, cx) {
            return code;
        }
        match self.views.get(&(slot.min(100), path.to_path_buf())) {
            Some(FileView::Markdown { page, keys }) => {
                let keys = keys.clone();
                let folder = path.parent().map(PathBuf::from).unwrap_or_default();
                let held = self.read_state(slot, path, page, cx);
                let path = path.to_path_buf();
                let images = folder.clone();
                let view = TextView::new(&held).style(super::center::prose(p))
                    .selectable(true)
                    .scrollable(true)
                    .image_source(move |uri| if uri.contains("://") { ImageSource::from(uri.clone()) } else { ImageSource::from(images.join(uri.as_ref())) })
                    .on_link_click(move |url, event, window, cx| follow(url, event.modifiers().platform, &folder, &path, &keys, window, cx));
                let column = div().size_full().max_w(px(self.text_size * 52.)).pr_8().pl(px(4.)).py_3().text_size(px(self.text_size)).line_height(relative(1.5)).child(view);
                div().size_full().flex().justify_center().child(column).into_any_element()
            }
            view => {
                let why = match view {
                    Some(FileView::Not(why)) => why,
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
        // The folder itself is the first row, and is always open.
        let root = path == self.world.root;
        let open = dir && (root || self.open_dirs.contains(&path));
        let glyph = match (dir, open) {
            (true, true) => IconName::FolderOpen,
            (true, false) => IconName::Folder,
            _ => file_icon(&path),
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let menu_for = path.clone();
        row(("file", i), p)
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.row_menu = Some((menu_for.clone(), event.position));
                cx.notify();
            }))
            .pl(rems(0.5 + depth as f32 * 0.875))
            .when(self.pane().tab().is_some_and(|t| matches!(t, Tab::File(x) | Tab::Note(x) | Tab::Asset(x) if *x == path)), |d| d.bg(p.active))
            // A guide line for each folder that this row is in.
            .children((0..depth).map(|d| div().absolute().top_0().bottom_0().left(rems(0.875 + d as f32 * 0.875)).w(px(1.)).bg(p.border)))
            .child(self.path_icon(&path, glyph, p.muted, p))
            .child(div().min_w_0().truncate().child(name))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if path == this.world.root {
                } else if dir {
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
