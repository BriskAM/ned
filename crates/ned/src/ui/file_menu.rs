//! The right click menu of a file or folder, grouped the way Zed's is.

use super::Choices;
use crate::app::{Ned, RightMode, Scope};
use crate::files_ops::Naming;
use gpui_kit::*;
use std::path::{Path, PathBuf};

impl Ned {
    pub(super) fn file_choices(&self, path: &Path) -> Choices {
        let dir = path.is_dir();
        let root = path == self.world.root;
        let inside = if dir { path.to_path_buf() } else { path.parent().unwrap_or(&self.world.root).to_path_buf() };
        let mut list = Choices::new();
        // Each action gets its own copy of the path.
        macro_rules! item {
            ($label:expr, $key:expr, |$this:ident, $window:ident, $cx:ident, $p:ident| $body:expr) => {{
                let $p: PathBuf = path.to_path_buf();
                list.add_key($label, $key, move |$this: &mut Ned, $window: &mut Window, $cx: &mut Context<Ned>| {
                    let _ = (&$window, &$p);
                    $body;
                });
            }};
        }
        if !dir {
            item!("Open in Second Pane", "", |this, window, cx, p| this.split_with(this.tab_of(p.clone()), cx));
            item!("Open in Bottom Panel", "", |this, window, cx, p| this.dock_open(p.clone(), window, cx));
            list.line();
        }
        let folder = inside.clone();
        list.add("New File…", move |this, window, cx| this.start_new(Naming::File(folder.clone()), window, cx));
        let folder = inside.clone();
        list.add("New Folder…", move |this, window, cx| this.start_new(Naming::Folder(folder.clone()), window, cx));
        list.line();
        item!("Reveal in Finder", "⌥⌘R", |this, window, cx, p| crate::media::show_in_finder(&p));
        item!("Open in Default App", "", |this, window, cx, p| open_default(&p));
        let folder = inside.clone();
        list.add("Open in Terminal", move |this, window, cx| this.terminal_at(&folder, window, cx));
        if dir {
            let folder = path.to_path_buf();
            list.add("Find in Folder…", move |this, window, cx| {
                let inside = this.world.item(&folder);
                let prefix = if inside.is_empty() { "f ".to_string() } else { format!("f {inside}/") };
                this.open_search(&prefix, window, cx);
            });
        }
        list.line();
        if !root {
            item!("Cut", "", |this, window, cx, p| this.clip = Some((p.clone(), true)));
            item!("Copy", "", |this, window, cx, p| this.clip = Some((p.clone(), false)));
            item!("Duplicate", "", |this, window, cx, p| this.duplicate(&p, cx));
        }
        if self.clip.as_ref().is_some_and(|c| c.0.exists()) {
            let folder = inside.clone();
            list.add("Paste", move |this, _, cx| this.paste(&folder, cx));
        }
        list.line();
        item!("Copy Path", "⌥⌘C", |this, window, cx, p| this.copy_path(&p, false, cx));
        item!("Copy Relative Path", "⌥⇧⌘C", |this, window, cx, p| this.copy_path(&p, true, cx));
        item!("Copy Link", "", |this, window, cx, p| this.copy_link_to(&p, cx));
        list.line();
        item!("Icon and Colour…", "", |this, window, cx, p| this.pick_look(p.clone(), window, cx));
        if !dir {
            item!("Tags…", "", |this, window, cx, p| this.pick_tags(p.clone(), window, cx));
        }
        list.line();
        if !root {
            item!("Add to .gitignore", "", |this, window, cx, p| this.ignore(&p, false, cx));
            item!("Add to .git/info/exclude", "", |this, window, cx, p| this.ignore(&p, true, cx));
        }
        if !dir {
            item!("View History", "", |this, window, cx, p| this.view_history(p.clone(), cx));
        }
        // The folder of the world stays where it is.
        if !root {
            list.line();
            item!("Rename…", "F2", |this, window, cx, p| this.start_rename(p.clone(), window, cx));
            item!("Move to Trash…", "", |this, window, cx, p| this.ask_delete(p.clone(), window, cx));
        }
        if dir {
            list.line();
            item!("Expand All", "", |this, window, cx, p| this.expand_all(&p));
            item!("Collapse All", "", |this, window, cx, p| this.open_dirs.retain(|d| !d.starts_with(&p)));
        }
        list
    }

    fn start_new(&mut self, naming: Naming, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = Some(naming);
        self.show_left = true;
        self.name_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn view_history(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.open_path(path, false, cx);
        self.scope = Scope::File;
        self.show_right_as(RightMode::History, cx);
    }

    fn expand_all(&mut self, folder: &Path) {
        let mut folders = vec![folder.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) && !super::files::hidden(&entry.file_name().to_string_lossy()) {
                    folders.push(entry.path());
                }
            }
            self.open_dirs.insert(folder);
            // Enough for any world, and it stops on a huge folder.
            if self.open_dirs.len() > 500 {
                break;
            }
        }
    }

    /// A new shell in this folder. A shell that runs a program is left alone.
    fn terminal_at(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if crate::tabs::program().is_some() {
            return self.say("The terminal is busy. Close its program first.", cx);
        }
        self.terminal = None;
        self.terminal_shown = None;
        self.terminal_folder = Some(folder.to_path_buf());
        self.set_bottom(crate::app::BottomTab::Terminal, window, cx);
    }
}

fn open_default(path: &Path) {
    let _ = std::process::Command::new("/usr/bin/open").arg(path).spawn();
}
