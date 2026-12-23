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

impl Ned {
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
    fn retarget(&mut self, moves: &[(PathBuf, PathBuf)]) {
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
