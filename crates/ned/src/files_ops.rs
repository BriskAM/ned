//! Changes to the folder that you ask for: rename, delete, checkpoint and
//! restore. Each can be taken back, from git or from the Trash.

use crate::app::{Ned, Tab};
use crate::tabs::DockTab;
use gpui_kit::*;
use ned_core::git;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the name box at the top of the tree is for.
#[derive(Clone)]
pub enum Naming {
    /// A new note from this template.
    New(String),
    Rename(PathBuf),
    /// A new file, or folder, in this folder.
    File(PathBuf),
    Folder(PathBuf),
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn trash(path: &Path) -> Result<(), String> {
    use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
    let mut context = trash::TrashContext::default();
    // The other way asks Finder, and needs your permission.
    context.set_delete_method(DeleteMethod::NsFileManager);
    context.delete(path).map_err(|e| e.to_string())
}

/// Asks a yes or no question, and goes on only for yes.
pub fn confirm(title: String, detail: String, yes: &'static str, window: &mut Window, cx: &mut Context<Ned>, then: impl FnOnce(&mut Ned, &mut Window, &mut Context<Ned>) + 'static) {
    let answer = window.prompt(PromptLevel::Warning, &title, Some(&detail), &[yes, "Cancel"], cx);
    cx.spawn_in(window, async move |this, cx| {
        if answer.await == Ok(0) {
            let _ = this.update_in(cx, then);
        }
    })
    .detach();
}

/// A name in `folder` that nothing has yet: `Name copy`, `Name copy 2`.
fn free_name(folder: &Path, path: &Path) -> PathBuf {
    let plain = folder.join(path.file_name().unwrap_or_default());
    if !plain.exists() {
        return plain;
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..)
        .map(|n| folder.join(if n == 1 { format!("{stem} copy{ext}") } else { format!("{stem} copy {n}{ext}") }))
        .find(|p| !p.exists())
        .expect("a free name")
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        copy_all(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

impl Ned {
    /// Makes an empty file or folder. A file with no ending is a note.
    pub fn make_entry(&mut self, folder: &Path, name: &str, is_folder: bool, cx: &mut Context<Self>) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.starts_with('/') || name.split('/').any(|part| part == "..") {
            return Err(format!("{name} cannot be a file name"));
        }
        let mut path = folder.join(name);
        if !is_folder && path.extension().is_none() {
            path.set_extension("md");
        }
        if path.exists() {
            return Err(format!("{name} is there already"));
        }
        let made = if is_folder {
            std::fs::create_dir_all(&path)
        } else {
            path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::File::create_new(&path).map(|_| ()))
        };
        made.map_err(|e| e.to_string())?;
        self.open_dirs.insert(folder.to_path_buf());
        self.reload(cx);
        if !is_folder {
            self.source.insert(path.clone());
            self.open_path(path, false, cx);
        }
        Ok(())
    }

    pub fn duplicate(&mut self, path: &Path, cx: &mut Context<Self>) {
        let to = free_name(path.parent().unwrap_or(&self.world.root), path);
        match copy_all(path, &to) {
            Ok(()) => self.reload(cx),
            Err(error) => self.say(format!("Cannot copy: {error}"), cx),
        }
    }

    /// Puts the cut or copied file into a folder.
    pub fn paste(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some((from, cut)) = self.clip.clone() else { return };
        if folder.starts_with(&from) {
            return self.say("A folder cannot go inside itself.", cx);
        }
        if cut && from.parent() == Some(folder) {
            return;
        }
        let to = free_name(folder, &from);
        let done = if cut { std::fs::rename(&from, &to) } else { copy_all(&from, &to) };
        if let Err(error) = done {
            return self.say(format!("Cannot paste: {error}"), cx);
        }
        if cut {
            self.clip = None;
            self.retarget(&[(from.clone(), to.clone())]);
            if let Err(error) = ned_core::looks::moved(&self.world.root, &self.world.item(&from), &self.world.item(&to)) {
                self.say(format!("The icon was not moved: {error}"), cx);
            }
        }
        self.open_dirs.insert(folder.to_path_buf());
        self.reload(cx);
    }

    pub fn copy_path(&mut self, path: &Path, relative: bool, cx: &mut Context<Self>) {
        let text = if relative { self.world.item(path) } else { path.display().to_string() };
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.say(format!("Copied {text}"), cx);
    }

    /// Adds a line to `.gitignore`, or to the list that only this copy has.
    pub fn ignore(&mut self, path: &Path, local: bool, cx: &mut Context<Self>) {
        let slash = if path.is_dir() { "/" } else { "" };
        let item = self.world.item(path);
        let (file, line) = if local {
            let ask = |what: &[&str]| git::run(&self.world.root, what).map(|t| t.trim().to_string());
            let (Ok(file), Ok(prefix)) = (ask(&["rev-parse", "--git-path", "info/exclude"]), ask(&["rev-parse", "--show-prefix"])) else {
                return self.say("This folder is not in git.", cx);
            };
            (self.world.root.join(file), format!("/{prefix}{item}{slash}"))
        } else {
            (self.world.root.join(".gitignore"), format!("/{item}{slash}"))
        };
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        if old.lines().any(|l| l == line) {
            return self.say("It is there already.", cx);
        }
        let gap = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
        let done = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, format!("{old}{gap}{line}\n")));
        match done {
            Ok(()) => self.say(format!("Added {line}"), cx),
            Err(error) => self.say(format!("Cannot write: {error}"), cx),
        }
        self.refresh_git(cx);
    }

    /// A short line in the status bar.
    pub fn say(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(text.into());
        self._notice = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |this, cx| {
                this.notice = None;
                cx.notify();
            });
        });
        cx.notify();
    }

    /// Saves what is open, and commits all changes.
    pub fn checkpoint(&mut self, message: &str, cx: &mut Context<Self>) -> bool {
        for path in self.unsaved() {
            if !self.save(&path, false, cx) {
                self.say(format!("Not committed: {} changed on disk.", file_name(&path)), cx);
                return false;
            }
        }
        let done = git::quick_commit(&self.world.root, message);
        let ok = done.is_ok();
        match done {
            Ok(true) => self.say("Committed all changes.", cx),
            Ok(false) => self.say("Nothing to commit.", cx),
            Err(error) => self.say(format!("Git: {error}"), cx),
        }
        self.refresh_git(cx);
        ok
    }

    pub fn restore_file(&mut self, rev: String, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "The present text is kept as a checkpoint first.".to_string();
        confirm(format!("Put back this version of {}?", file_name(&path)), detail, "Restore", window, cx, move |this, _, cx| {
            match git::restore_file(&this.world.root, &rev, &path) {
                Ok(()) => this.say("Restored.", cx),
                Err(error) => this.say(format!("Git: {error}"), cx),
            }
            this.refresh_git(cx);
        });
    }

    pub fn restore_all(&mut self, rev: String, when: String, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Every file that git follows goes back. The present state is kept as a checkpoint first. New files stay.".to_string();
        confirm(format!("Put the whole folder back to {when}?"), detail, "Restore", window, cx, move |this, _, cx| {
            match git::restore_all(&this.world.root, &rev) {
                Ok(()) => this.say("Restored.", cx),
                Err(error) => this.say(format!("Git: {error}"), cx),
            }
            this.refresh_git(cx);
        });
    }

    pub fn start_rename(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let note = self.world.find_path(&path).map(|id| self.world.note(id).title.clone());
        let now = note.unwrap_or_else(|| file_name(&path));
        self.naming = Some(Naming::Rename(path));
        self.show_left = true;
        self.name_input.update(cx, |input, cx| {
            input.set_value(now, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// Renames a note and repairs its links, or renames a plain file.
    pub fn rename(&mut self, path: &Path, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let name = name.trim();
        let moves = match self.world.find_path(path) {
            Some(id) => {
                let plan = self.world.plan_rename(id, name).map_err(|e| format!("{e:#}"))?;
                plan.apply().map_err(|e| format!("{e:#}"))?;
                let plain = plan.plain.len();
                if plain > 0 {
                    self.say(format!("Renamed. {plain} plain mention(s) keep the old words."), cx);
                }
                plan.moves.iter().cloned().chain([(plan.from, plan.to)]).collect()
            }
            None => {
                if name.is_empty() || name.contains('/') || name.starts_with("..") {
                    return Err(format!("{name} cannot be a file name"));
                }
                let to = path.with_file_name(name);
                if to.exists() && !name.eq_ignore_ascii_case(&file_name(path)) {
                    return Err(format!("{name} is there already"));
                }
                std::fs::rename(path, &to).map_err(|e| e.to_string())?;
                vec![(path.to_path_buf(), to)]
            }
        };
        self.retarget(&moves);
        for (from, to) in &moves {
            if let Err(error) = ned_core::looks::moved(&self.world.root, &self.world.item(from), &self.world.item(to)) {
                self.say(format!("The icon was not moved: {error}"), cx);
            }
        }
        self.reload(cx);
        Ok(())
    }

    /// Open tabs follow files that moved, also files in a moved folder.
    pub fn retarget(&mut self, moves: &[(PathBuf, PathBuf)]) {
        let moved = |path: &Path| moves.iter().find_map(|(from, to)| path.strip_prefix(from).ok().map(|rest| if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) }));
        let change = |tab: &mut Tab| {
            let (Tab::Note(path) | Tab::Asset(path) | Tab::File(path) | Tab::Diff { path, .. }) = tab;
            if let Some(new) = moved(path) {
                *path = new;
            }
        };
        for tab in &mut self.dock {
            if let DockTab::Doc(tab) = tab {
                change(tab);
            }
        }
        for pane in &mut self.panes {
            pane.tabs.iter_mut().chain(pane.back.iter_mut()).chain(pane.forward.iter_mut()).for_each(change);
        }
        self.popups.iter_mut().for_each(|p| change(&mut p.tab));
        for set in [&mut self.source, &mut self.open_dirs, &mut self.expanded] {
            *set = set.iter().map(|p| moved(p).unwrap_or_else(|| p.clone())).collect();
        }
        self.views.clear();
        self.docs = std::mem::take(&mut self.docs).into_iter().map(|(p, d)| (moved(&p).unwrap_or(p), d)).collect();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.set_view(self.world.view.clone(), cx);
        self.listing.borrow_mut().clear();
    }

    pub fn ask_delete(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let linked = self.world.find_path(&path).map_or(0, |id| self.world.links_to(id).len());
        let mut detail = "You can get it back from the Trash.".to_string();
        if linked > 0 {
            detail = format!("{linked} note(s) link to it, and will point at nothing. {detail}");
        }
        confirm(format!("Move {} to the Trash?", file_name(&path)), detail, "Move to Trash", window, cx, move |this, _, cx| this.delete(&path, cx));
    }

    pub fn delete(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Err(error) = trash(path) {
            self.say(format!("Cannot delete: {error}"), cx);
            return;
        }
        let gone = |tab: &Tab| {
            let (Tab::Note(p) | Tab::Asset(p) | Tab::File(p) | Tab::Diff { path: p, .. }) = tab;
            p.starts_with(path)
        };
        for pane in &mut self.panes {
            let active = pane.tab().cloned();
            pane.tabs.retain(|t| !gone(t));
            pane.back.retain(|t| !gone(t));
            pane.forward.retain(|t| !gone(t));
            pane.active = active.and_then(|a| pane.tabs.iter().position(|t| *t == a)).unwrap_or(pane.tabs.len().saturating_sub(1));
        }
        self.dock.retain(|t| !matches!(t, DockTab::Doc(tab) if gone(tab)));
        self.dock_on = self.dock_on.min(self.dock.len().saturating_sub(1));
        self.popups.retain(|p| !gone(&p.tab));
        self.docs.retain(|p, _| !p.starts_with(path));
        self.views.retain(|k, _| !k.1.starts_with(path));
        self.reload(cx);
    }
}
