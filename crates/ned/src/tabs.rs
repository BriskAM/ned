//! Tabs that move: along their row, to the other pane, and down into the bottom
//! panel, which holds notes next to its own tools.

use crate::app::{BottomTab, Ned, Pane, Tab};
use crate::files_ops::confirm;
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::dock::{Place, put, take};
use std::path::PathBuf;

/// One tab of the bottom panel.
#[derive(Clone, PartialEq)]
pub enum DockTab {
    Tool(BottomTab),
    Doc(Tab),
}

/// A tab while it is dragged.
#[derive(Clone)]
pub struct DragTab {
    pub from: Place,
    pub tab: DockTab,
}

/// What follows the pointer while a tab is dragged.
pub struct Ghost {
    pub label: SharedString,
    pub palette: Palette,
    pub grab: Point<Pixels>,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        // It hangs just under the pointer, so the place to drop on stays in view.
        div().pl(self.grab.x + px(8.)).pt(self.grab.y + px(8.)).child(div().px_3().py_1().rounded_md().border_1().border_color(p.border).bg(p.panel).text_color(p.text).text_sm().shadow_md().child(self.label.clone()))
    }
}

/// How many tabs beside one are closed.
#[derive(Clone, Copy, PartialEq)]
pub enum Closing {
    This,
    Others,
    Right,
}

impl BottomTab {
    pub const ALL: [BottomTab; 7] = [BottomTab::Terminal, BottomTab::Timeline, BottomTab::GitGraph, BottomTab::Scenes, BottomTab::Travel, BottomTab::Assets, BottomTab::Knowledge];

    pub fn label(self) -> &'static str {
        match self {
            BottomTab::Terminal => "Terminal",
            BottomTab::Timeline => "Timeline",
            BottomTab::GitGraph => "Git graph",
            BottomTab::Scenes => "Scenes",
            BottomTab::Travel => "Travel",
            BottomTab::Assets => "Assets",
            BottomTab::Knowledge => "Knowledge",
        }
    }
}

impl Ned {
    /// The tool that the bottom panel shows.
    pub fn tool(&self) -> Option<BottomTab> {
        match self.dock.get(self.dock_on)? {
            DockTab::Tool(tab) => Some(*tab),
            DockTab::Doc(_) => None,
        }
    }

    /// The note or file that the bottom panel shows.
    pub fn dock_doc(&self) -> Option<&Tab> {
        match self.dock.get(self.dock_on)? {
            DockTab::Doc(tab) => Some(tab),
            DockTab::Tool(_) => None,
        }
    }

    /// The tab that you work in: of the bottom panel, or of the focused pane.
    pub fn here(&self) -> Option<&Tab> {
        let below = if self.dock_focused && self.show_bottom { self.dock_doc() } else { None };
        below.or_else(|| self.pane().tab())
    }

    /// The tabs of a row.
    pub fn row_of(&self, place: Place) -> Vec<DockTab> {
        match place {
            Place::Pane(i) => self.panes.get(i).map(|p| p.tabs.iter().cloned().map(DockTab::Doc).collect()).unwrap_or_default(),
            Place::Dock => self.dock.clone(),
        }
    }

    /// Every open note and file, in all rows and popups.
    pub fn open_docs(&self) -> impl Iterator<Item = &Tab> {
        let below = self.dock.iter().filter_map(|t| match t {
            DockTab::Doc(tab) => Some(tab),
            DockTab::Tool(_) => None,
        });
        self.panes.iter().flat_map(|p| p.tabs.iter()).chain(below).chain(self.popups.iter().map(|p| &p.tab))
    }

    /// Shows a tab of the bottom panel. Its place in the row stays.
    pub fn show_dock(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.dock.get(index) {
            Some(DockTab::Tool(tab)) => self.set_bottom(*tab, window, cx),
            Some(DockTab::Doc(_)) => {
                self.dock_on = index;
                self.show_bottom = true;
                self.dock_focused = true;
                self.dock_scroll.scroll_to_item(index);
                self.focus.focus(window, cx);
                self.refresh_git(cx);
                cx.notify();
            }
            None => {}
        }
    }

    /// Puts a tool back in the row at its usual place, and shows it.
    pub fn dock_tool(&mut self, tab: BottomTab) {
        let there = self.dock.iter().position(|t| *t == DockTab::Tool(tab));
        self.dock_on = there.unwrap_or_else(|| {
            let after = |t: &DockTab| !matches!(t, DockTab::Tool(other) if (*other as usize) < tab as usize);
            let at = self.dock.iter().position(after).unwrap_or(self.dock.len());
            self.dock.insert(at, DockTab::Tool(tab));
            at
        });
        self.dock_scroll.scroll_to_item(self.dock_on);
    }

    /// Opens a file in the bottom panel, next to what is in the main view.
    pub fn dock_open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab_of(path);
        self.remember(&tab);
        put(&mut self.dock, &mut self.dock_on, None, DockTab::Doc(tab));
        self.show_dock(self.dock_on, window, cx);
    }

    /// Moves a tab to another row, or to another place in its own.
    pub fn move_tab(&mut self, from: Place, tab: DockTab, to: Place, at: Option<usize>, cx: &mut Context<Self>) {
        // The tools belong to the bottom panel.
        if matches!(tab, DockTab::Tool(_)) && to != Place::Dock {
            return;
        }
        let Some(index) = self.row_of(from).iter().position(|t| *t == tab) else { return };
        match from {
            Place::Pane(i) => {
                let pane = &mut self.panes[i];
                take(&mut pane.tabs, &mut pane.active, index);
            }
            Place::Dock => {
                take(&mut self.dock, &mut self.dock_on, index);
            }
        }
        match (to, tab) {
            (Place::Pane(i), DockTab::Doc(tab)) if i < self.panes.len() => {
                let pane = &mut self.panes[i];
                put(&mut pane.tabs, &mut pane.active, at, tab);
                self.focused = i;
                self.dock_focused = false;
            }
            (_, tab) => {
                self.dock_focused = matches!(tab, DockTab::Doc(_));
                put(&mut self.dock, &mut self.dock_on, at, tab);
                self.show_bottom = true;
            }
        }
        self.drop_empty();
        self.tab_scroll[self.focused].scroll_to_item(self.pane().active);
        self.refresh_git(cx);
        cx.notify();
    }

    /// A pane with no tabs goes when there is another. An empty bottom panel hides.
    fn drop_empty(&mut self) {
        if self.panes.len() > 1 {
            if let Some(i) = self.panes.iter().position(|p| p.tabs.is_empty()) {
                self.panes.remove(i);
                self.focused = 0;
            }
        }
        if self.dock.is_empty() {
            self.show_bottom = false;
            self.dock_focused = false;
        }
    }

    /// Sends the tab that you work in down to the bottom panel, or back up.
    pub fn swap_dock(&mut self, cx: &mut Context<Self>) {
        let below = self.dock_focused && self.show_bottom;
        let (from, to) = if below { (Place::Dock, Place::Pane(self.focused)) } else { (Place::Pane(self.focused), Place::Dock) };
        if let Some(tab) = self.here().cloned().filter(|_| !below || self.dock_doc().is_some()) {
            self.move_tab(from, DockTab::Doc(tab), to, None, cx);
        }
    }

    /// Moves a dropped tab to a new second pane, beside or below the first.
    pub fn split_drop(&mut self, from: Place, tab: DockTab, down: bool, cx: &mut Context<Self>) {
        if self.panes.len() != 1 || matches!(tab, DockTab::Tool(_)) {
            return;
        }
        self.panes.push(Pane::default());
        self.vertical_split = down;
        self.move_tab(from, tab, Place::Pane(1), None, cx);
    }

    /// Opens a tab beside the others as well, in the second pane.
    pub fn split_with(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.panes.len() == 1 {
            self.panes.push(Pane::default());
        }
        let pane = &mut self.panes[1];
        put(&mut pane.tabs, &mut pane.active, None, tab);
        self.focused = 1;
        self.dock_focused = false;
        self.refresh_git(cx);
        cx.notify();
    }

    /// Closes tabs of one row, after asking about unsaved text and about a
    /// program that runs in the terminal.
    pub fn ask_close(&mut self, place: Place, tab: DockTab, which: Closing, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.row_of(place);
        let Some(index) = row.iter().position(|t| *t == tab) else { return };
        let gone: Vec<DockTab> = row
            .into_iter()
            .enumerate()
            .filter(|(i, _)| match which {
                Closing::This => *i == index,
                Closing::Others => *i != index,
                Closing::Right => *i > index,
            })
            .map(|t| t.1)
            .collect();
        let lost: Vec<PathBuf> = gone.iter().filter_map(|t| if let DockTab::Doc(tab) = t { self.unsaved_in(Some(tab)) } else { None }).collect();
        self.settle(lost, window, cx, move |this, window, cx| {
            let running = if gone.contains(&DockTab::Tool(BottomTab::Terminal)) && this.terminal.is_some() { program() } else { None };
            match running {
                Some(name) => confirm("Close the terminal?".into(), format!("{name} is running in it, and will stop."), "Close", window, cx, move |this, window, cx| this.close_all(place, gone, window, cx)),
                None => this.close_all(place, gone, window, cx),
            }
        });
    }

    fn close_all(&mut self, place: Place, gone: Vec<DockTab>, window: &mut Window, cx: &mut Context<Self>) {
        for tab in gone {
            let Some(index) = self.row_of(place).iter().position(|t| *t == tab) else { continue };
            match place {
                Place::Pane(i) => {
                    let pane = &mut self.panes[i];
                    take(&mut pane.tabs, &mut pane.active, index);
                }
                Place::Dock => {
                    take(&mut self.dock, &mut self.dock_on, index);
                }
            }
            if tab == DockTab::Tool(BottomTab::Terminal) {
                // The shell ends with its tab. The next one starts afresh.
                self.terminal = None;
                self.terminal_error = None;
                self.terminal_shown = None;
            }
            self.closed.push((place, tab));
            if self.closed.len() > 30 {
                self.closed.remove(0);
            }
        }
        if place == Place::Dock {
            self.dock_focused = false;
            // The tool that comes into view may be a terminal that has no shell yet.
            if self.tool() == Some(BottomTab::Terminal) {
                self.start_terminal(window, cx);
            }
            self.focus.focus(window, cx);
        }
        self.drop_empty();
        self.refresh_git(cx);
        cx.notify();
    }

    pub fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some((place, tab)) = self.closed.pop() {
            let gone = matches!(&tab, DockTab::Doc(Tab::Note(p) | Tab::Asset(p) | Tab::File(p)) if !p.exists() && self.world.find_path(p).is_none());
            if gone {
                continue;
            }
            match (place, tab) {
                (_, DockTab::Tool(tool)) => self.set_bottom(tool, window, cx),
                (Place::Dock, tab) => {
                    put(&mut self.dock, &mut self.dock_on, None, tab);
                    self.show_dock(self.dock_on, window, cx);
                }
                (Place::Pane(i), DockTab::Doc(tab)) => {
                    self.focused = i.min(self.panes.len() - 1);
                    self.open_tab(tab, cx);
                }
            }
            return;
        }
        self.say("No closed tab to open.", cx);
    }
}

/// The program that runs in the terminal, if one does.
pub fn program() -> Option<String> {
    let out = std::process::Command::new("/bin/ps").args(["-axo", "pid=,ppid=,comm="]).output().ok()?;
    ned_core::dock::running(&String::from_utf8_lossy(&out.stdout), std::process::id())
}
