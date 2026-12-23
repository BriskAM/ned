//! The window state and what changes it. Drawing is in `ui`.

use crate::theme::Palette;
use crate::ui::map::MapView;
use crate::tabs::{Closing, DockTab};
use crate::ui::popup::Popup;
use crate::{SavedViews, ShowKnowledge, CopyPath, CopyRelativePath, RenameFile, GoToHeading, MoveTab, EditTags, SetIcon, TagGuide, PickChapter, PickTimeline, ClearHistory, CloseOtherTabs, Commands, CopyLink, OpenSettings, ReopenTab, Reveal, NewNote, PickBranch, PickProject, ShowAssets, ShowChanges, ShowFiles, ShowGitGraph, ShowHistory, ShowLinks, ShowScenes, ShowTerminal, ShowTimeline, ShowTravel, ShowWorld, Back, CloseTab, Dismiss, Forward, NextTab, OpenFolder, PopupToTab, PrevTab, ZoomIn, ZoomOut, ZoomReset, UiZoomIn, UiZoomOut, UiZoomReset, PickTheme, Save, ToggleSource, Checkpoint, Quit, Search, SplitDown, SplitRight, Terminal, ToggleBottom, ToggleLeft, ToggleRight};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::text::TextViewState;
use gpui_kit::*;
use gpui_libghostty::{TerminalColor, TerminalOptions, TerminalTheme};
use ned_core::dock::{Place, Saved, Session};
use ned_core::history::History;
use ned_core::{GroupBy, Id, Kind, View, World, git};
use notify::Watcher as _;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Files that stay unchanged this long get a checkpoint.
const QUIET: Duration = Duration::from_secs(15);
/// And while they keep changing, one comes at least this often.
const LONGEST: Duration = Duration::from_secs(120);
/// The place of a note in the bottom panel, next to the panes and the popups.
pub const DOCK_SLOT: usize = 50;

#[derive(Clone, PartialEq)]
pub enum Tab {
    Note(PathBuf),
    Asset(PathBuf),
    /// A file of the folder that is not a note.
    File(PathBuf),
    /// The word changes of one file since a commit.
    Diff { path: PathBuf, rev: String, text: String },
}

/// One line of the search box.
#[derive(Clone)]
pub enum Hit {
    Note(Id),
    File(PathBuf),
    /// A line of the command list, by its number.
    Command(usize),
    /// A search that was made before.
    Query(String),
    /// A heading of a note, by its number.
    Heading(Id, usize),
    /// A new note: the template and the name.
    Make(String, String),
}

/// One line of the search box, and the heading that it is under.
pub struct Found {
    pub section: String,
    pub hit: Hit,
}

#[derive(Default)]
pub struct Pane {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub back: Vec<Tab>,
    pub forward: Vec<Tab>,
}

impl Pane {
    pub fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn show(&mut self, tab: Tab) {
        match self.tabs.iter().position(|t| *t == tab) {
            Some(i) => self.active = i,
            None => {
                self.tabs.push(tab);
                self.active = self.tabs.len() - 1;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum RightMode {
    Links,
    Git,
    History,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    File,
    Project,
}

#[derive(Clone, Copy, PartialEq)]
pub enum BottomTab {
    Terminal,
    Timeline,
    GitGraph,
    Scenes,
    Travel,
    Assets,
    Knowledge,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ViewMenu {
    Timeline,
    AsOf,
    Theme,
    Project,
    Branch,
    /// What the tree shows of one kind.
    Facets(Kind),
    /// The tags of the file that is the target.
    Tags,
    /// The icon and colour of the file that is the target.
    Look,
    /// The chapter that the knowledge tab reads up to.
    Known,
    /// The saved views.
    Views,
}

/// What git says, read away from the UI thread.
#[derive(Default)]
pub struct GitData {
    pub status: git::Status,
    pub log: Vec<git::Commit>,
    pub file_log: Vec<git::Commit>,
    pub file_diff: String,
    pub checkpoints: Vec<git::Commit>,
    pub file_checkpoints: Vec<git::Commit>,
    pub error: Option<String>,
    pub graph: Vec<git::Node>,
    pub lanes: Vec<ned_core::lanes::Row>,
}

pub struct Ned {
    pub world: World,
    /// The world graph, placed once for each load.
    pub layout: crate::ui::graph::Layout,
    pub pages: std::cell::RefCell<std::collections::HashMap<Id, crate::ui::center::Page>>,
    pub panes: Vec<Pane>,
    pub focused: usize,
    pub vertical_split: bool,
    pub expanded: HashSet<PathBuf>,
    pub closed_groups: HashSet<Kind>,
    pub filter: Option<Kind>,
    /// Only notes with this tag are in the tree.
    pub tag_filter: Option<String>,
    pub group_by: GroupBy,
    pub closed_sections: HashSet<String>,
    /// The file that the tag list or the icon panel is for.
    pub target: Option<PathBuf>,
    /// The filters of each kind in the tree: a facet and a value.
    pub facets: std::collections::HashMap<Kind, std::collections::BTreeSet<(String, String)>>,
    /// The menu with the grouping and tag filter of the tree.
    pub filter_menu: bool,
    /// The timeline shows reading order, not world time.
    pub told: bool,
    /// The chapter that the knowledge tab reads up to. `None` is all.
    pub known_upto: Option<String>,
    /// The knowledge tab shows claims, not what people know.
    pub claims: bool,
    pub known_here: bool,
    /// The scenes show as a grid of who is where, not as stages.
    pub grid: bool,
    /// Where the buttons of the title bar are, so that each list opens under its own.
    pub anchors: std::rc::Rc<std::cell::RefCell<Vec<(ViewMenu, Bounds<Pixels>)>>>,
    /// How far down the list of filters opens.
    pub menu_at: Pixels,
    /// Which title bar menu is open: the timeline or the chapter.
    pub view_menu: Option<ViewMenu>,
    /// Every chapter of the current timeline, also those after the view.
    pub chapter_titles: Vec<String>,
    pub show_left: bool,
    pub show_right: bool,
    pub show_bottom: bool,
    pub right_mode: RightMode,
    pub scope: Scope,
    /// The tabs of the bottom panel: its tools, and notes kept there.
    pub dock: Vec<DockTab>,
    pub dock_on: usize,
    /// You work in the bottom panel, not in a pane.
    pub dock_focused: bool,
    pub dock_scroll: ScrollHandle,
    /// Where the bottom panel is drawn.
    pub dock_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    /// The tab whose right click menu is open, its row, and where.
    pub tab_menu: Option<(Place, DockTab, Point<Pixels>)>,
    pub search_open: bool,
    pub search: Entity<InputState>,
    pub selected: usize,
    pub search_scroll: ScrollHandle,
    pub picker_scroll: ScrollHandle,
    pub options: crate::settings::Options,
    pub history: History,
    pub settings_open: bool,
    /// Closed tabs, for bringing them back.
    pub closed: Vec<(Place, DockTab)>,
    /// The open tabs as they were last kept.
    session: String,
    /// The search box of the open picker.
    pub picker: Entity<InputState>,
    pub commit_message: Entity<InputState>,
    pub git: GitData,
    /// How each graph is zoomed and pulled about, and where it is drawn.
    pub webs: std::collections::HashMap<String, crate::ui::web::WebView>,
    pub web_bounds: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Bounds<Pixels>>>>,
    /// A map shows as a graph of its places.
    pub map_graph: bool,
    /// The forces of each link graph.
    pub sims: std::cell::RefCell<std::collections::HashMap<String, crate::ui::web::Sim>>,
    /// The commit that the graph shows the files of.
    pub picked_commit: Option<(String, Vec<String>)>,
    /// Why the last git button failed.
    pub git_note: Option<String>,
    pub pushing: bool,
    pub travel_from: Option<PathBuf>,
    pub travel_to: Option<PathBuf>,
    pub month: Option<String>,
    pub terminal: Option<Entity<Terminal>>,
    pub terminal_error: Option<String>,
    /// Whether the terminal was last told to show itself.
    pub terminal_shown: Option<bool>,
    pub focus: FocusHandle,
    pub popups: Vec<Popup>,
    /// Where the dragged popup is held.
    pub popup_drag: Option<Point<Pixels>>,
    pub maps: std::collections::HashMap<PathBuf, MapView>,
    pub map_bounds: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, Bounds<Pixels>>>>,
    pub map_images: std::cell::RefCell<std::collections::HashMap<PathBuf, std::sync::Arc<Image>>>,
    pub map_drag: Option<Point<Pixels>>,
    pub map_moved: bool,
    /// Notes whose map is switched from its usual side: text or picture.
    pub map_flipped: HashSet<PathBuf>,
    pub text_size: f32,
    pub ui_scale: f32,
    /// The list of templates for a new note.
    pub new_menu: bool,
    /// What the name box is for, when it is open.
    pub naming: Option<crate::files_ops::Naming>,
    pub name_input: Entity<InputState>,
    /// The file whose right click menu is open, and where.
    pub row_menu: Option<(PathBuf, Point<Pixels>)>,
    /// The file that was cut or copied, and whether it was cut.
    pub clip: Option<(PathBuf, bool)>,
    /// Where the next shell starts, instead of the world folder.
    pub terminal_folder: Option<PathBuf>,
    pub notice: Option<SharedString>,
    pub _notice: Task<()>,
    /// The files of the folder that are not notes, for search.
    pub found_files: Vec<PathBuf>,
    /// Where each tab bar is scrolled to.
    pub tab_scroll: [ScrollHandle; 2],
    /// The left panel shows the folder, not the world.
    pub show_files: bool,
    pub open_dirs: HashSet<PathBuf>,
    pub listing: crate::ui::files::Listing,
    pub views: std::collections::HashMap<(usize, PathBuf), crate::ui::files::FileView>,
    pub docs: std::collections::HashMap<PathBuf, crate::ui::files::Doc>,
    /// The place and the parsed text of each reading view.
    pub reads: std::cell::RefCell<std::collections::HashMap<(usize, PathBuf), Entity<TextViewState>>>,
    /// The heading to bring into view: the slot, the file and its number.
    pub jump: Option<(usize, PathBuf, usize)>,
    /// The words and the number of the chapters, once counted.
    pub manuscript: std::cell::Cell<Option<(usize, usize)>>,
    /// The disk count that the open files are from.
    pub docs_seen: u64,
    /// Counts changes on disk, so that open files are read again.
    pub disk: u64,
    /// The closed headings of each file.
    pub folds: std::collections::HashMap<PathBuf, HashSet<String>>,
    /// Notes and Markdown files shown as their source.
    pub source: HashSet<PathBuf>,
    pub viewport: Size<Pixels>,
    pub note_input: Entity<InputState>,
    /// The note that a side note is being typed for.
    pub noting: Option<PathBuf>,
    /// The timeline shows only the open note.
    pub timeline_here: bool,
    pub assets_here: bool,
    /// The kind of file that the asset grid shows. `None` is all.
    pub media: Option<ned_core::Media>,
    /// Small pictures of files. `None` while one is made, or when it failed.
    pub thumbs: std::cell::RefCell<std::collections::HashMap<(PathBuf, Option<u32>), Option<PathBuf>>>,
    /// Width divided by height of each opened picture.
    pub ratios: std::cell::RefCell<std::collections::HashMap<PathBuf, f32>>,
    pub playing: Option<crate::media::Playing>,
    _watcher: Option<notify::RecommendedWatcher>,
    _reload: Task<()>,
    git_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

/// The words of a search, without its kind letter, tags and icons.
fn search_words(query: &str) -> String {
    let query = query.trim_start().to_lowercase();
    let rest = ["c ", "l ", "e ", "o ", "p "].iter().find_map(|k| query.strip_prefix(k)).unwrap_or(&query);
    rest.split_whitespace().filter(|w| !w.starts_with(['#', ':'])).collect::<Vec<_>>().join(" ")
}

fn titles(world: &World) -> Vec<String> {
    world.chapters().into_iter().map(|id| world.note(id).title.clone()).collect()
}

impl Ned {
    pub fn new(root: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let world = World::open(root).unwrap_or_else(|error| {
            eprintln!("ned: {error:#}");
            std::process::exit(2);
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search. > command, c character, l location, #tag, :icon, @ heading"));
        let commit_message = cx.new(|cx| InputState::new(window, cx).placeholder("Commit message"));
        let picker = cx.new(|cx| InputState::new(window, cx).placeholder("Search…"));
        let note_input = cx.new(|cx| InputState::new(window, cx).placeholder("A note for this file. It is not canon. Enter saves."));
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let subscriptions = vec![
            cx.subscribe_in(&picker, window, |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    this.selected = 0;
                    this.picker_scroll.scroll_to_item(0);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if this.view_menu == Some(ViewMenu::Look) {
                        this.accept_look(window, cx)
                    } else {
                        this.accept_picker(window, cx)
                    }
                }
                _ => {}
            }),
            cx.subscribe_in(&name_input, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.accept_name(window, cx);
                }
            }),
            cx.subscribe_in(&note_input, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.save_note(window, cx);
                }
            }),
            cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    this.selected = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { secondary, .. } => this.accept_search(*secondary, window, cx),
                _ => {}
            }),
            cx.subscribe_in(&commit_message, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.commit(window, cx);
                }
            }),
            cx.observe_window_appearance(window, |this, window, cx| {
                crate::theme::apply(cx);
                this.theme_terminal(cx);
                window.refresh();
            }),
        ];
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        let mut this = Ned {
            chapter_titles: titles(&world),
            pages: Default::default(),
            layout: crate::ui::graph::layout(&world),
            world,
            panes: vec![Pane::default()],
            focused: 0,
            vertical_split: false,
            expanded: HashSet::new(),
            closed_groups: [Kind::Reference, Kind::Map].into_iter().collect(),
            filter: None,
            tag_filter: None,
            group_by: GroupBy::Kind,
            closed_sections: HashSet::new(),
            target: None,
            facets: Default::default(),
            filter_menu: false,
            told: false,
            known_upto: None,
            claims: false,
            known_here: false,
            grid: false,
            view_menu: None,
            anchors: Default::default(),
            menu_at: px(0.),
            show_left: true,
            show_right: true,
            show_bottom: true,
            right_mode: RightMode::Links,
            scope: Scope::File,
            dock: BottomTab::ALL.map(DockTab::Tool).to_vec(),
            dock_on: 0,
            dock_focused: false,
            dock_scroll: Default::default(),
            dock_bounds: Default::default(),
            tab_menu: None,
            search_open: false,
            search,
            selected: 0,
            search_scroll: Default::default(),
            picker_scroll: Default::default(),
            options: crate::settings::options(),
            history: Default::default(),
            settings_open: false,
            closed: Vec::new(),
            session: String::new(),
            commit_message,
            git: GitData::default(),
            webs: Default::default(),
            web_bounds: Default::default(),
            map_graph: false,
            sims: Default::default(),
            picked_commit: None,
            git_note: None,
            pushing: false,
            travel_from: None,
            travel_to: None,
            month: None,
            terminal: None,
            terminal_error: None,
            terminal_shown: None,
            focus,
            _watcher: None,
            _reload: Task::ready(()),
            git_task: None,
            _subscriptions: subscriptions,
            picker,
            popups: Vec::new(),
            popup_drag: None,
            maps: Default::default(),
            map_bounds: Default::default(),
            map_images: Default::default(),
            map_drag: None,
            map_moved: false,
            map_flipped: HashSet::new(),
            text_size: crate::settings::load().1,
            ui_scale: crate::theme::scale(),
            new_menu: false,
            naming: None,
            name_input,
            row_menu: None,
            clip: None,
            terminal_folder: None,
            notice: None,
            _notice: Task::ready(()),
            found_files: Vec::new(),
            tab_scroll: Default::default(),
            show_files: false,
            open_dirs: HashSet::new(),
            listing: Default::default(),
            views: Default::default(),
            docs: Default::default(),
            reads: Default::default(),
            jump: None,
            manuscript: Default::default(),
            docs_seen: 0,
            disk: 0,
            folds: Default::default(),
            source: HashSet::new(),
            viewport: window.viewport_size(),
            note_input,
            noting: None,
            timeline_here: false,
            assets_here: false,
            media: None,
            thumbs: Default::default(),
            ratios: Default::default(),
            playing: None,
        };
        crate::settings::set_recent(&this.world.root);
        this.watch(cx);
        this.arrive(cx);
        if this.dock.contains(&DockTab::Tool(BottomTab::Terminal)) {
            this.start_terminal(window, cx);
        }
        let me = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            me.update(cx, |this, cx| {
                let files = this.unsaved();
                if files.is_empty() {
                    return true;
                }
                this.settle(files, window, cx, |_, _, cx| cx.quit());
                false
            })
            .unwrap_or(true)
        });
        this
    }

    /// Reads what is kept for this world, and opens its first tabs.
    fn arrive(&mut self, cx: &mut Context<Self>) {
        self.history = History::parse(&crate::settings::read_world("history", &self.world.root));
        if self.options.restore {
            self.restore(cx);
        }
        if self.panes.iter().all(|p| p.tabs.is_empty()) {
            let notes = &self.world.notes;
            let first = notes.iter().find(|n| n.kind == Kind::Chapter).or_else(|| notes.first()).map(|n| n.path.clone());
            if let Some(path) = first {
                self.panes[0].show(Tab::Note(path));
                self.refresh_git(cx);
            }
        }
    }

    /// The open tabs as lines of text.
    pub fn session_text(&self) -> String {
        let mut out = Session { down: self.vertical_split, panels: Some([self.show_left, self.show_right, self.show_bottom]), dock: true, tabs: Vec::new() };
        let kept = |place, active, tab: &Tab| {
            let (kind, path) = match tab {
                Tab::Note(path) => ('n', path),
                Tab::Asset(path) => ('a', path),
                Tab::File(path) => ('f', path),
                Tab::Diff { .. } => return None,
            };
            let name = path.strip_prefix(&self.world.root).unwrap_or(path).display().to_string();
            Some(Saved { place, active, kind, name })
        };
        for (i, pane) in self.panes.iter().enumerate() {
            out.tabs.extend(pane.tabs.iter().enumerate().filter_map(|(j, tab)| kept(Place::Pane(i), j == pane.active, tab)));
        }
        for (j, tab) in self.dock.iter().enumerate() {
            match tab {
                DockTab::Doc(tab) => out.tabs.extend(kept(Place::Dock, j == self.dock_on, tab)),
                DockTab::Tool(tool) => out.tabs.push(Saved { place: Place::Dock, active: j == self.dock_on, kind: 't', name: tool.label().into() }),
            }
        }
        out.text()
    }

    /// Keeps the open tabs, when they changed.
    pub fn keep_session(&mut self) {
        let now = self.session_text();
        if now != self.session {
            crate::settings::write_world("session", &self.world.root, now.clone());
            self.session = now;
        }
    }

    /// Puts the tabs and panels of a saved view in place of the open ones.
    pub fn apply_session(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.panes = vec![Pane::default()];
        self.focused = 0;
        self.dock_on = 0;
        self.dock_focused = false;
        self.popups.clear();
        self.restore_from(text, cx);
        if self.dock.get(self.dock_on) == Some(&DockTab::Tool(BottomTab::Terminal)) {
            self.start_terminal(window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        let text = crate::settings::read_world("session", &self.world.root);
        self.restore_from(&text, cx);
    }

    fn restore_from(&mut self, text: &str, cx: &mut Context<Self>) {
        let session = Session::parse(text);
        self.vertical_split = session.down;
        if let Some([left, right, bottom]) = session.panels {
            (self.show_left, self.show_right, self.show_bottom) = (left, right, bottom);
        }
        let mut panes: Vec<Pane> = vec![Pane::default(), Pane::default()];
        let mut dock = Vec::new();
        for saved in session.tabs {
            let tab = if saved.kind == 't' {
                let Some(tool) = BottomTab::ALL.into_iter().find(|t| t.label() == saved.name) else { continue };
                DockTab::Tool(tool)
            } else {
                let path = self.world.root.join(&saved.name);
                // A file that is gone stays gone. A travel place has no file.
                if !path.exists() && self.world.find_path(&path).is_none() {
                    continue;
                }
                DockTab::Doc(match saved.kind {
                    'n' => Tab::Note(path),
                    'a' => Tab::Asset(path),
                    _ => Tab::File(path),
                })
            };
            match (saved.place, tab) {
                (Place::Pane(i), DockTab::Doc(tab)) => {
                    panes[i].tabs.push(tab);
                    if saved.active {
                        panes[i].active = panes[i].tabs.len() - 1;
                    }
                }
                (Place::Dock, tab) => {
                    dock.push(tab);
                    if saved.active {
                        self.dock_on = dock.len() - 1;
                    }
                }
                _ => {}
            }
        }
        if session.dock {
            self.show_bottom &= !dock.is_empty();
            self.dock = dock;
        }
        panes.retain(|p| !p.tabs.is_empty());
        if !panes.is_empty() {
            self.panes = panes;
            self.focused = 0;
            self.refresh_git(cx);
        }
    }

    /// Notes one note or file that you opened.
    pub fn remember(&mut self, tab: &Tab) {
        let (Tab::Note(path) | Tab::Asset(path) | Tab::File(path)) = tab else { return };
        if !self.options.remember {
            return;
        }
        let inside = path.strip_prefix(&self.world.root).unwrap_or(path).to_string_lossy().into_owned();
        self.history.opened(&inside, now());
        crate::settings::write_world("history", &self.world.root, self.history.text());
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history = History::default();
        crate::settings::write_world("history", &self.world.root, String::new());
        self.say("Search history cleared.", cx);
    }

    pub fn set_options(&mut self, options: crate::settings::Options, cx: &mut Context<Self>) {
        self.options = options;
        crate::settings::set_options(options);
        cx.notify();
    }

    /// Copies a `[[link]]` to a note, or the path of another file.
    pub fn copy_link_to(&mut self, path: &Path, cx: &mut Context<Self>) {
        let text = match self.world.find_path(path) {
            Some(id) => format!("[[{}]]", self.world.note(id).title),
            None => path.strip_prefix(&self.world.root).unwrap_or(path).display().to_string(),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.say(format!("Copied {text}"), cx);
    }

    pub fn reveal(&mut self) {
        if let Some(path) = self.current_file() {
            crate::media::show_in_finder(&path);
        }
    }

    pub fn palette(&self, cx: &App) -> Palette {
        crate::theme::palette(cx)
    }

    pub fn pane(&self) -> &Pane {
        &self.panes[self.focused]
    }

    /// The note of the focused tab.
    pub fn current(&self) -> Option<Id> {
        match self.here()? {
            Tab::Note(path) | Tab::Diff { path, .. } => self.world.find_path(path),
            // A file stands for its note, so the panels follow it.
            Tab::Asset(path) => self.world.assets.iter().find(|a| a.path == *path)?.note,
            Tab::File(_) => None,
        }
    }

    /// The file of the focused tab.
    pub fn current_file(&self) -> Option<PathBuf> {
        match self.here()? {
            Tab::Note(path) | Tab::Diff { path, .. } => self.world.find_path(path).filter(|&id| !self.world.note(id).generated).map(|_| path.clone()),
            Tab::Asset(path) | Tab::File(path) => Some(path.clone()),
        }
    }

    /// The front popup, or else the tab that you work in, and its place in the
    /// maps and views.
    fn front(&self) -> Option<(usize, &Tab)> {
        if let Some(popup) = self.popups.last() {
            return Some((100 + self.popups.len() - 1, &popup.tab));
        }
        let below = self.dock_focused && self.show_bottom && self.dock_doc().is_some();
        Some((if below { DOCK_SLOT } else { self.focused }, self.here()?))
    }

    /// The file of the front popup, or else of the focused tab.
    fn front_path(&self) -> Option<PathBuf> {
        match self.front()?.1 {
            Tab::Note(path) | Tab::File(path) => Some(path.clone()).filter(|p| p.is_file()),
            _ => None,
        }
    }

    pub fn toggle_source(&mut self, path: &Path, cx: &mut Context<Self>) {
        if !self.source.remove(path) {
            self.source.insert(path.into());
        }
        cx.notify();
    }

    /// Enter in the name box: a new note from a template, or a new name.
    fn accept_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::files_ops::Naming;
        let Some(naming) = self.naming.clone() else { return };
        let name = self.name_input.read(cx).value().to_string();
        let done = match &naming {
            // Unsaved text is settled first, because a rename rewrites links.
            Naming::Rename(path) if !self.unsaved().is_empty() => {
                let path = path.clone();
                self.settle(self.unsaved(), window, cx, move |this, _, cx| {
                    if let Err(error) = this.rename(&path, &name, cx) {
                        this.say(error, cx);
                    }
                });
                Ok(())
            }
            Naming::Rename(path) => self.rename(path, &name, cx),
            Naming::New(template) => self.make_note(template, &name, cx),
            Naming::File(folder) => self.make_entry(folder, &name, false, cx),
            Naming::Folder(folder) => self.make_entry(folder, &name, true, cx),
        };
        match done {
            Ok(()) => {
                self.naming = None;
                self.name_input.update(cx, |input, cx| input.set_value("", window, cx));
                self.focus.focus(window, cx);
            }
            Err(error) => self.say(error, cx),
        }
        cx.notify();
    }

    /// Makes a note from a template and opens its source.
    fn make_note(&mut self, template: &str, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let path = ned_core::templates::create(&self.world.root, template, name)?;
        self.set_view(ned_core::View::default(), cx);
        self.listing.borrow_mut().clear();
        let path = path.canonicalize().unwrap_or(path);
        self.source.insert(path.clone());
        self.open_path(path, false, cx);
        Ok(())
    }

    /// Opens a note at a heading, in a popup or in a tab.
    pub fn open_heading(&mut self, id: Id, n: usize, popup: bool, cx: &mut Context<Self>) {
        if popup { self.open_popup(id, cx) } else { self.open(id, cx) }
        let path = self.world.note(id).path.clone();
        if self.world.map(id).is_some() && self.shows_map(id) && !self.source.contains(&path) {
            self.map_flipped.insert(path.clone());
        }
        self.jump = Some((if popup { 100 } else { self.focused }, path, n));
        cx.notify();
    }

    /// The words of the manuscript and its number of chapters.
    pub fn manuscript_words(&self) -> (usize, usize) {
        self.manuscript.get().unwrap_or_else(|| {
            let chapters = self.world.chapters();
            let all = (chapters.iter().map(|&id| ned_core::md::words(&self.world.note(id).text)).sum(), chapters.len());
            self.manuscript.set(Some(all));
            all
        })
    }

    /// The view that suits a file of the folder.
    pub fn tab_of(&self, path: PathBuf) -> Tab {
        if self.world.find_path(&path).is_some() {
            Tab::Note(path)
        } else if self.world.assets.iter().any(|a| a.path == path) {
            Tab::Asset(path)
        } else {
            Tab::File(path)
        }
    }

    pub fn open_path(&mut self, path: PathBuf, popup: bool, cx: &mut Context<Self>) {
        let tab = self.tab_of(path);
        if popup { self.open_popup_tab(tab, cx) } else { self.open_tab(tab, cx) }
    }

    pub fn open(&mut self, id: Id, cx: &mut Context<Self>) {
        let path = self.world.note(id).path.clone();
        self.open_tab(Tab::Note(path), cx);
    }

    /// Shows what changed in a file since `rev`.
    pub fn open_diff(&mut self, path: PathBuf, rev: String, cx: &mut Context<Self>) {
        let text = git::word_diff(&self.world.root, &rev, &path).unwrap_or_else(|e| e.to_string());
        self.open_tab(Tab::Diff { path, rev, text }, cx);
    }

    /// Shows another timeline or another point of the story.
    pub fn set_theme(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        crate::theme::choose(name, cx);
        self.theme_terminal(cx);
        window.refresh();
        cx.notify();
    }

    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        match World::open_view(&self.world.root, &view) {
            Ok(world) => {
                if view.as_of.is_none() {
                    self.chapter_titles = titles(&world);
                }
                self.layout = crate::ui::graph::layout(&world);
                self.world = world;
                self.forget_pages();
                self.map_images.borrow_mut().clear();
                self.popups.clear();
                // A tab stays while its file does, so that it is there again when
                // you leave the view of one chapter or timeline.
                let world = &self.world;
                let here = |tab: &Tab| match tab {
                    Tab::Note(path) | Tab::Diff { path, .. } => path.exists() || world.find_path(path).is_some(),
                    Tab::Asset(path) | Tab::File(path) => path.exists(),
                };
                let below = self.dock.get(self.dock_on).cloned();
                self.dock.retain(|t| !matches!(t, DockTab::Doc(tab) if !here(tab)));
                self.dock_on = below.and_then(|b| self.dock.iter().position(|t| *t == b)).unwrap_or(0);
                for pane in &mut self.panes {
                    let active = pane.tab().cloned();
                    pane.tabs.retain(|t| here(t));
                    pane.back.retain(|t| here(t));
                    pane.forward.retain(|t| here(t));
                    pane.active = active.and_then(|a| pane.tabs.iter().position(|t| *t == a)).unwrap_or(pane.tabs.len().saturating_sub(1));
                }
                self.refresh_git(cx);
            }
            Err(error) => self.say(format!("{error:#}"), cx),
        }
        self.view_menu = None;
        cx.notify();
    }

    pub fn filter_tag(&mut self, tag: &str, cx: &mut Context<Self>) {
        self.tag_filter = if self.tag_filter.as_deref() == Some(tag) { None } else { Some(tag.to_string()) };
        self.show_left = true;
        cx.notify();
    }

    /// Opens the tag list for a file.
    pub fn pick_tags(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.target = Some(path);
        self.view_menu = None;
        self.pick(ViewMenu::Tags, window, cx);
    }

    /// The kind and the tags of the file that the tag list is for.
    pub fn target_tags(&self) -> (Option<Kind>, Vec<String>) {
        let Some(path) = &self.target else { return (None, Vec::new()) };
        match self.world.find_path(path) {
            Some(id) => (Some(self.world.note(id).kind), self.world.note(id).tags.clone()),
            None => (None, self.world.looks.get(&self.world.item(path)).map(|l| l.tags.clone()).unwrap_or_default()),
        }
    }

    /// Adds or removes a tag. A note keeps it in its own file, and any other
    /// file in `.ned`.
    pub fn toggle_target_tag(&mut self, tag: &str, cx: &mut Context<Self>) {
        let Some(path) = self.target.clone() else { return };
        let (_, mut tags) = self.target_tags();
        match tags.iter().position(|t| t == tag) {
            Some(i) => {
                tags.remove(i);
            }
            None => tags.push(tag.to_string()),
        }
        let done = match self.world.find_path(&path) {
            Some(id) => self.world.set_tags(id, &tags).map(|()| self.world.notes[id].tags = tags),
            None => {
                let item = self.world.item(&path);
                let mut look = self.world.looks.get(&item).cloned().unwrap_or_default();
                look.tags = tags;
                ned_core::looks::set(&self.world.root, &item, look.clone()).map(|()| {
                    self.world.looks.insert(item, look);
                })
            }
        };
        if let Err(error) = done {
            self.say(format!("Cannot write the tag: {error}"), cx);
        }
        cx.notify();
    }

    /// Opens the tag guide of the project, and makes it first if need be.
    pub fn open_guide(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = ned_core::looks::start_guide(&self.world.root) {
            return self.say(format!("Cannot make the tag guide: {error}"), cx);
        }
        let path = self.world.root.join(ned_core::looks::GUIDE);
        self.source.insert(path.clone());
        self.open_path(path, false, cx);
    }

    pub fn open_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.remember(&tab);
        self.dock_focused = false;
        let pane = &mut self.panes[self.focused];
        if let Some(old) = pane.tab().cloned() {
            if old != tab {
                pane.back.push(old);
                pane.forward.clear();
            }
        }
        pane.show(tab);
        self.tab_scroll[self.focused].scroll_to_item(pane.active);
        self.refresh_git(cx);
        cx.notify();
    }

    pub fn step(&mut self, back: bool, cx: &mut Context<Self>) {
        let pane = &mut self.panes[self.focused];
        let next = if back { pane.back.pop() } else { pane.forward.pop() };
        let Some(next) = next else { return };
        if let Some(old) = pane.tab().cloned() {
            if back { pane.forward.push(old) } else { pane.back.push(old) }
        }
        pane.show(next);
        self.dock_focused = false;
        self.tab_scroll[self.focused].scroll_to_item(self.pane().active);
        self.refresh_git(cx);
        cx.notify();
    }

    pub fn focus_pane(&mut self, index: usize, cx: &mut Context<Self>) {
        if (self.focused != index || self.dock_focused) && index < self.panes.len() {
            self.focused = index;
            self.dock_focused = false;
            self.refresh_git(cx);
            cx.notify();
        }
    }

    /// Whether a file is also shown by another tab or popup.
    fn shown_elsewhere(&self, path: &Path) -> bool {
        self.open_docs().filter(|t| matches!(t, Tab::Note(x) | Tab::File(x) if x == path)).count() > 1
    }

    /// The unsaved file that is lost from view when this tab closes.
    pub fn unsaved_in(&self, tab: Option<&Tab>) -> Option<PathBuf> {
        match tab? {
            Tab::Note(path) | Tab::File(path) if self.dirty(path) && !self.shown_elsewhere(path) => Some(path.clone()),
            _ => None,
        }
    }

    /// Asks what to do with unsaved files, and goes on unless you cancel.
    pub fn settle(&mut self, files: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static) {
        if files.is_empty() {
            then(self, window, cx);
            return;
        }
        let names: Vec<String> = files.iter().map(|f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
        let answer = window.prompt(PromptLevel::Warning, "Save your changes?", Some(&names.join(", ")), &["Save", "Discard", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                match answer {
                    // A file that changed on disk is not written over, and
                    // stays open with its choice.
                    0 => {
                        if !files.iter().fold(true, |all, f| this.save(f, false, cx) && all) {
                            return;
                        }
                    }
                    1 => files.iter().for_each(|f| this.revert(f, cx)),
                    _ => return,
                }
                then(this, window, cx);
            });
        })
        .detach();
    }

    pub fn ask_close_popup(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let lost = self.unsaved_in(self.popups.get(index).map(|p| &p.tab));
        self.settle(lost.into_iter().collect(), window, cx, move |this, _, cx| this.close_popup(index, cx));
    }

    pub fn split(&mut self, vertical: bool, cx: &mut Context<Self>) {
        self.vertical_split = vertical;
        if self.panes.len() == 1 {
            let mut pane = Pane::default();
            if let Some(tab) = self.pane().tab().cloned() {
                pane.show(tab);
            }
            self.panes.push(pane);
            self.focused = 1;
            self.dock_focused = false;
            // The first pane is narrower now, so its tab may be out of view.
            self.tab_scroll[0].scroll_to_item(self.panes[0].active);
        }
        cx.notify();
    }

    pub fn open_search(&mut self, prefix: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = true;
        self.settings_open = false;
        self.view_menu = None;
        self.search_scroll.scroll_to_item(0);
        self.find_files();
        self.selected = 0;
        let prefix = prefix.to_string();
        self.search.update(cx, |input, cx| {
            input.set_value(prefix, window, cx);
            input.focus(window, cx);
        });
        self.sync_terminal(cx);
        cx.notify();
    }

    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = false;
        self.focus.focus(window, cx);
        self.sync_terminal(cx);
        cx.notify();
    }

    /// Lists the files that are not notes, for the search box.
    fn find_files(&mut self) {
        let mut folders = vec![self.world.root.clone()];
        let notes: HashSet<&Path> = self.world.notes.iter().map(|n| n.path.as_path()).collect();
        let mut found = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let Ok(kind) = entry.file_type() else { continue };
                if crate::ui::files::hidden(&entry.file_name().to_string_lossy()) {
                    continue;
                }
                let path = entry.path();
                if kind.is_dir() {
                    folders.push(path);
                } else if !notes.contains(path.as_path()) {
                    found.push(path);
                }
            }
            if found.len() > 20_000 {
                break;
            }
        }
        found.sort();
        self.found_files = found;
    }

    /// The lines of the search box. `>` lists commands and `f ` keeps files.
    /// With no text, what you did lately comes first.
    pub fn search_results(&self, cx: &App) -> Vec<Found> {
        let value = self.search.read(cx).value();
        let typed = value.trim_start().to_lowercase();
        let found = |section: &str, hit| Found { section: section.into(), hit };
        if let Some(rest) = typed.strip_prefix('>') {
            let words: Vec<&str> = rest.split_whitespace().collect();
            return crate::ui::COMMANDS.iter().enumerate().filter(|(_, c)| words.iter().all(|w| c.0.to_lowercase().contains(w))).map(|(i, _)| found("Commands", Hit::Command(i))).collect();
        }
        if typed.trim().is_empty() {
            return self.search_start();
        }
        if let Some(rest) = typed.strip_prefix('@') {
            let Some(id) = self.current() else { return Vec::new() };
            let heads = self.world.note(id).parsed.headings.iter().enumerate();
            return heads.filter(|(_, h)| rest.split_whitespace().all(|w| h.text.to_lowercase().contains(w))).map(|(n, _)| found(&self.world.note(id).title, Hit::Heading(id, n))).collect();
        }
        let only_files = typed.strip_prefix("f ");
        let mut notes = if only_files.is_some() { Vec::new() } else { self.note_hits(cx) };
        let query = only_files.unwrap_or(&typed).trim();
        // A kind letter or a tag asks for notes only.
        let for_notes = only_files.is_none() && (query.contains('#') || query.starts_with(':') || ["c ", "l ", "e ", "o ", "p "].iter().any(|k| query.starts_with(k)));
        let mut files: Vec<(u8, u32, &PathBuf)> = Vec::new();
        if !for_notes {
            let now = now();
            files = self
                .found_files
                .iter()
                .filter_map(|path| {
                    let name = path.file_name()?.to_string_lossy().to_lowercase();
                    let inside = path.strip_prefix(&self.world.root).unwrap_or(path).to_string_lossy();
                    let score = self.history.score(&inside, now);
                    let rank = if name.starts_with(query) { 0 } else if name.contains(query) { 1 } else if inside.to_lowercase().contains(query) { 2 } else { return None };
                    Some((rank, u32::MAX - score, path))
                })
                .collect();
            files.sort();
        }
        notes.truncate(14 - files.len().min(4));
        let room = 14 - notes.len();
        let first = notes.first().copied();
        let mut out: Vec<Found> = notes.iter().map(|&id| found("", Hit::Note(id))).collect();
        out.extend(files.into_iter().take(room).map(|f| found("", Hit::File(f.2.clone()))));
        if let Some(id) = first {
            let title = format!("Related to {}", self.world.note(id).title);
            let near = ned_core::history::related(&self.world, id, &self.history, now());
            out.extend(near.into_iter().filter(|n| !notes.contains(n)).take(5).map(|n| found(&title, Hit::Note(n))));
        }
        out.extend(self.makes(&value).into_iter().map(|hit| found("Make a note", hit)));
        let before = self.history.queries.iter().filter(|q| q.to_lowercase().starts_with(&typed) && q.to_lowercase() != typed.trim());
        out.extend(before.take(2).map(|q| found("Searched before", Hit::Query(q.clone()))));
        out
    }

    /// The notes that the search text could be the name of, when none has it.
    fn makes(&self, typed: &str) -> Vec<Hit> {
        let typed = typed.trim();
        let kinds = [("c ", "Character"), ("l ", "Place"), ("o ", "Object"), ("p ", "Plan")];
        let only = kinds.iter().find(|k| typed.get(..2).is_some_and(|t| t.eq_ignore_ascii_case(k.0)));
        let name = only.map_or(typed, |_| typed[2..].trim());
        let other = ["e ", "f "].iter().any(|k| typed.to_lowercase().starts_with(k));
        let low = name.to_lowercase();
        let known = self.world.notes.iter().any(|n| n.title.to_lowercase().contains(&low) || n.aliases.iter().any(|a| a.to_lowercase().contains(&low)));
        if other || known || name.starts_with(':') || name.chars().count() < 3 || !ned_core::templates::good_name(name) {
            return Vec::new();
        }
        match only {
            Some(kind) => vec![Hit::Make(kind.1.into(), name.into())],
            None => ned_core::templates::for_notes(&self.world.root).into_iter().map(|t| Hit::Make(t, name.into())).collect(),
        }
    }

    /// What the search box shows before you type.
    fn search_start(&self) -> Vec<Found> {
        let found = |section: &str, hit| Found { section: section.into(), hit };
        let mut out: Vec<Found> = self.history.queries.iter().take(4).map(|q| found("Recent searches", Hit::Query(q.clone()))).collect();
        let current = self.current();
        let mut shown: HashSet<Id> = current.into_iter().collect();
        for open in &self.history.opens {
            if shown.len() > 6 {
                break;
            }
            let path = self.world.root.join(&open.path);
            match self.world.find_path(&path) {
                Some(id) if shown.insert(id) => out.push(found("Recently opened", Hit::Note(id))),
                None if path.is_file() => out.push(found("Recently opened", Hit::File(path))),
                _ => {}
            }
        }
        if let Some(id) = current {
            let title = format!("Related to {}", self.world.note(id).title);
            let near = ned_core::history::related(&self.world, id, &self.history, now());
            out.extend(near.into_iter().filter(|&n| shown.insert(n)).take(6).map(|n| found(&title, Hit::Note(n))));
        }
        let room = 14usize.saturating_sub(out.len());
        out.extend(self.world.notes.iter().filter(|n| !shown.contains(&n.id)).take(room).map(|n| found("Notes", Hit::Note(n.id))));
        out
    }

    /// Notes that match the search text, best first. Of equal matches, those
    /// you open most come first.
    fn note_hits(&self, cx: &App) -> Vec<Id> {
        let value = self.search.read(cx).value();
        let mut query = value.trim_start().to_lowercase();
        let mut kind = None;
        for (prefix, k) in [("c ", Kind::Person), ("l ", Kind::Place), ("e ", Kind::Event), ("o ", Kind::Object), ("p ", Kind::Plan)] {
            if let Some(rest) = query.strip_prefix(prefix) {
                kind = Some(k);
                query = rest.to_string();
                break;
            }
        }
        // A `#word` keeps only notes with a tag that starts so, and a `:word`
        // only those with such an icon or colour.
        let (tags, words): (Vec<&str>, Vec<&str>) = query.split_whitespace().partition(|w| w.starts_with('#'));
        let (looks, words): (Vec<&str>, Vec<&str>) = words.into_iter().partition(|w| w.starts_with(':'));
        let query = words.join(" ");
        let query = query.as_str();
        let now = now();
        let mut hits: Vec<(u8, u32, &str, Id)> = self
            .world
            .notes
            .iter()
            .filter(|n| kind.is_none_or(|k| n.kind == k))
            .filter(|n| tags.iter().all(|want| n.tags.iter().any(|t| t.starts_with(&want[1..]))))
            .filter(|n| looks.iter().all(|want| crate::ui::look_matches(self.world.look(n.id), &want[1..])))
            .filter_map(|n| {
                let title = n.title.to_lowercase();
                let rank = if query.is_empty() || title.starts_with(query) {
                    0
                } else if title.contains(query) || n.aliases.iter().any(|a| a.to_lowercase().contains(query)) {
                    1
                } else if self.world.lower[n.id].contains(query) {
                    2
                } else {
                    return None;
                };
                let score = self.history.score(&n.path.strip_prefix(&self.world.root).unwrap_or(&n.path).to_string_lossy(), now);
                Some((rank, u32::MAX - score, n.title.as_str(), n.id))
            })
            .collect();
        hits.sort();
        hits.into_iter().take(14).map(|h| h.3).collect()
    }

    pub fn accept_search(&mut self, split: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search_open {
            return;
        }
        let Some(hit) = self.search_results(cx).into_iter().nth(self.selected).map(|f| f.hit) else { return };
        if let Hit::Query(query) = hit {
            self.selected = 0;
            self.search.update(cx, |input, cx| {
                input.set_value(query, window, cx);
                input.focus(window, cx);
            });
            cx.notify();
            return;
        }
        let query = self.search.read(cx).value().to_string();
        if self.options.remember && !query.trim_start().starts_with(['>', '@']) && !matches!(hit, Hit::Make(..)) {
            self.history.searched(&query);
            crate::settings::write_world("history", &self.world.root, self.history.text());
        }
        self.close_search(window, cx);
        match hit {
            Hit::Note(id) => match self.found_in(id, &query) {
                Some((_, Some(n))) => self.open_heading(id, n, split, cx),
                _ if split => self.open_popup(id, cx),
                _ => self.open(id, cx),
            },
            Hit::Heading(id, n) => self.open_heading(id, n, split, cx),
            Hit::Make(template, name) => {
                if let Err(error) = self.make_note(&template, &name, cx) {
                    self.say(error, cx);
                }
            }
            Hit::File(path) => self.open_path(path, split, cx),
            Hit::Command(i) => window.dispatch_action((crate::ui::COMMANDS[i].1)(), cx),
            Hit::Query(_) => {}
        }
    }

    /// For a note that has the words only in its text: that line, and the
    /// number of the heading it is under.
    pub fn found_in(&self, id: Id, query: &str) -> Option<(String, Option<usize>)> {
        let words = search_words(query);
        let note = self.world.note(id);
        if words.is_empty() || note.title.to_lowercase().contains(&words) || note.aliases.iter().any(|a| a.to_lowercase().contains(&words)) {
            return None;
        }
        let (at, line) = note.text.lines().enumerate().find(|(_, l)| l.to_lowercase().contains(&words))?;
        // The title is where a note opens anyway.
        let head = note.parsed.headings.iter().rposition(|h| h.line <= at + 1).filter(|&n| n > 0);
        Some((ned_core::md::excerpt(line, &words, 64), head))
    }

    fn watch(&mut self, cx: &mut Context<Self>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let root = self.world.root.clone();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            let Ok(event) = event else { return };
            if event.kind.is_access() {
                return;
            }
            // Git changes its own files all the time. A new commit is the part
            // that matters, and build output is never shown.
            let shown = |p: &&PathBuf| {
                let inside = p.strip_prefix(&root).unwrap_or(p);
                let mut parts = inside.components().map(|c| c.as_os_str().to_string_lossy());
                match parts.next().as_deref() {
                    Some(".git") => match parts.next().as_deref() {
                        Some("HEAD") => true,
                        // ned's own checkpoints are not news.
                        Some("refs") => parts.next().as_deref() != Some("checkpoints"),
                        _ => false,
                    },
                    _ => !inside.components().any(|c| crate::ui::files::hidden(&c.as_os_str().to_string_lossy())),
                }
            };
            let changed: Vec<&PathBuf> = event.paths.iter().filter(shown).collect();
            if !changed.is_empty() {
                // The world is only read again for a note or an asset.
                let world = changed.iter().any(|p| p.extension().is_some_and(|e| e == "md") || ned_core::Media::of(p).is_some());
                let _ = tx.send(world);
            }
        });
        let Ok(mut watcher) = watcher else { return };
        if watcher.watch(&self.world.root, notify::RecursiveMode::Recursive).is_err() {
            return;
        }
        self._watcher = Some(watcher);
        self._reload = cx.spawn(async move |this, cx| {
            // When the files last changed, and since when they are not kept.
            // One checkpoint at the start keeps what was there.
            let mut waiting: Option<(Instant, Instant)> = Some((Instant::now(), Instant::now()));
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                if waiting.is_some_and(|(last, first)| last.elapsed() > QUIET || first.elapsed() > LONGEST) {
                    waiting = None;
                    let Ok(root) = this.read_with(cx, |this, _| this.world.root.clone()) else { return };
                    // Picture runs leave the repository alone.
                    let wanted = this.read_with(cx, |this, _| this.options.checkpoints).unwrap_or(false);
                    if wanted && (!cfg!(feature = "shot") || std::env::var_os("NED_EDIT").is_some()) {
                        let _ = cx.background_spawn(async move { git::snapshot(&root) }).await;
                        let _ = this.update(cx, |this, cx| this.refresh_git(cx));
                    }
                }
                let Ok(mut notes) = rx.try_recv() else { continue };
                waiting = Some((Instant::now(), waiting.map_or_else(Instant::now, |w| w.1)));
                while let Ok(more) = rx.try_recv() {
                    notes |= more;
                }
                let seen = this.update(cx, |this, cx| {
                    this.disk += 1;
                    this.listing.borrow_mut().clear();
                    this.refresh_git(cx);
                    cx.notify();
                    (this.world.root.clone(), this.world.view.clone())
                });
                let Ok((root, view)) = seen else { return };
                if !notes {
                    continue;
                }
                let world = cx
                    .background_spawn(async move {
                        World::open_view(&root, &view).map(|world| (crate::ui::graph::layout(&world), world))
                    })
                    .await;
                if let Ok((layout, world)) = world {
                    if this
                        .update(cx, |this, cx| {
                            this.world = world;
                            this.layout = layout;
                            this.forget_pages();
                            this.map_images.borrow_mut().clear();
                            this.refresh_git(cx);
                            cx.notify();
                        })
                        .is_err()
                    {
                        return;
                    }
                }
            }
        });
    }

    pub fn refresh_git(&mut self, cx: &mut Context<Self>) {
        let root = self.world.root.clone();
        let file = self.current_file();
        self.git_task = Some(cx.spawn(async move |this, cx| {
            let data = cx
                .background_spawn(async move {
                    let mut data = GitData::default();
                    match git::status(&root) {
                        Ok(status) => data.status = status,
                        Err(error) => data.error = Some(error.to_string()),
                    }
                    data.log = git::log(&root, None).unwrap_or_default();
                    data.graph = git::graph(&root, 200).unwrap_or_default();
                    let links: Vec<(&str, Vec<&str>)> = data.graph.iter().map(|c| (c.hash.as_str(), c.parents.iter().map(String::as_str).collect())).collect();
                    data.lanes = ned_core::lanes::commits(&links);
                    data.checkpoints = git::checkpoints(&root).into_iter().take(20).collect();
                    if let Some(file) = file {
                        data.file_log = git::log(&root, Some(&file)).unwrap_or_default();
                        data.file_checkpoints = git::file_checkpoints(&root, &file);
                        data.file_diff = git::word_diff(&root, "HEAD", &file).unwrap_or_default();
                    }
                    data
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.git = data;
                cx.notify();
            });
        }));
    }

    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let message = self.commit_message.read(cx).value().trim().to_string();
        if message.is_empty() {
            self.checkpoint("Checkpoint", cx);
            return;
        }
        // Staged files make the commit. With none staged, all changes do.
        let commit = if self.git.status.staged.is_empty() { git::commit_all } else { git::commit_staged };
        let result = commit(&self.world.root, &message);
        if result.is_ok() {
            self.commit_message.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.after_git(result, cx);
    }

    pub fn stage(&mut self, path: &str, on: bool, cx: &mut Context<Self>) {
        let result = git::stage(&self.world.root, path, on);
        self.after_git(result, cx);
    }

    /// Puts the changes aside, or brings the last ones back.
    pub fn stash(&mut self, pop: bool, cx: &mut Context<Self>) {
        if !self.unsaved().is_empty() {
            return self.say("Save your files first.", cx);
        }
        let root = &self.world.root;
        let result = if pop { git::stash_pop(root) } else { git::snapshot(root).and_then(|_| git::stash(root)) };
        self.after_git(result, cx);
    }

    pub fn push(&mut self, cx: &mut Context<Self>) {
        if self.pushing {
            return;
        }
        self.pushing = true;
        let root = self.world.root.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { git::push(&root) }).await;
            let _ = this.update(cx, |this, cx| {
                this.pushing = false;
                this.after_git(result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Reads git again, and keeps the error on screen when there is one.
    fn after_git(&mut self, result: anyhow::Result<()>, cx: &mut Context<Self>) {
        self.git_note = result.err().map(|e| e.to_string());
        self.refresh_git(cx);
        cx.notify();
    }

    pub fn show_right_as(&mut self, mode: RightMode, cx: &mut Context<Self>) {
        self.show_right = true;
        self.right_mode = mode;
        self.refresh_git(cx);
        cx.notify();
    }

    pub fn show_tree(&mut self, files: bool, cx: &mut Context<Self>) {
        self.show_left = true;
        self.show_files = files;
        self.filter_menu = false;
        cx.notify();
    }

    pub fn start_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.is_some() || std::env::var_os("NED_NO_TERMINAL").is_some() {
            return;
        }
        // A plain login shell. Nothing tells the programs in it about ned.
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        // The picture mode types its example command before the shell starts.
        let command = if cfg!(feature = "shot") { format!("/bin/sh -c \"eval \\\"$NED_RUN\\\"; exec {shell} -l\"") } else { format!("{shell} -l") };
        let mut options = TerminalOptions::new(command, self.terminal_folder.take().unwrap_or_else(|| self.world.root.clone()));
        options.focus_on_spawn = false;
        options.quiet_login = true;
        match Terminal::spawn(options, window, cx) {
            Ok(terminal) => {
                self.terminal = Some(terminal);
                self.theme_terminal(cx);
            }
            Err(error) => self.terminal_error = Some(error),
        }
    }

    fn theme_terminal(&mut self, cx: &mut Context<Self>) {
        let p = self.palette(cx);
        let colour = |c: Hsla| {
            let c = Rgba::from(c);
            TerminalColor::new((c.r * 255.) as u8, (c.g * 255.) as u8, (c.b * 255.) as u8)
        };
        // Black and white swap ends on a light ground, so that both stay readable.
        let (black, white) = if p.dark { (p.bar, p.text) } else { (p.text, p.muted) };
        let ansi = [black, p.red, p.green, p.yellow, p.blue, p.purple, p.teal, white, p.muted, p.red, p.green, p.yellow, p.blue, p.purple, p.teal, p.text];
        let palette = std::array::from_fn(|i| colour(ansi[i]));
        let theme = TerminalTheme::new(colour(p.editor), colour(p.text), palette);
        if let Some(terminal) = &self.terminal {
            terminal.update(cx, |terminal, _| {
                let _ = terminal.update_theme(theme);
            });
        }
    }

    /// The terminal is a native layer, so it hides when something covers it.
    /// This runs on each frame, and tells the terminal only what is new.
    pub fn sync_terminal(&mut self, cx: &mut Context<Self>) {
        let visible = self.show_bottom && self.tool() == Some(BottomTab::Terminal) && !self.search_open && !self.settings_open && !self.over_dock();
        if self.terminal_shown == Some(visible) {
            return;
        }
        if let Some(terminal) = &self.terminal {
            terminal.update(cx, |terminal, _| terminal.set_visible(visible));
            self.terminal_shown = Some(visible);
        }
    }

    pub fn set_bottom(&mut self, tab: BottomTab, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom = true;
        self.dock_tool(tab);
        self.dock_focused = tab == BottomTab::Terminal;
        if tab == BottomTab::Terminal {
            // A shell that ended is replaced by a new one.
            if self.terminal.as_ref().is_some_and(|t| !t.read(cx).is_alive()) {
                self.terminal = None;
                self.terminal_shown = None;
            }
            self.start_terminal(window, cx);
            if let Some(terminal) = self.terminal.clone() {
                terminal.update(cx, |terminal, cx| terminal.focus(window, cx));
            }
        } else {
            self.focus.focus(window, cx);
        }
        self.sync_terminal(cx);
        cx.notify();
    }

    pub fn save_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.note_input.read(cx).value().trim().to_string();
        let Some(id) = self.noting.as_ref().and_then(|p| self.world.find_path(p)) else { return };
        if !line.is_empty() {
            if let Err(error) = self.world.add_note(id, &line) {
                self.say(format!("Cannot save the note: {error}"), cx);
            }
        }
        self.note_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.noting = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn cycle_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let below = self.dock_focused && self.show_bottom;
        let (n, on) = if below { (self.dock.len(), self.dock_on) } else { (self.pane().tabs.len(), self.pane().active) };
        if n < 2 {
            return;
        }
        let next = (on + if forward { 1 } else { n - 1 }) % n;
        if below {
            self.show_dock(next, window, cx);
            // The keys stay with this row.
            self.dock_focused = true;
            return;
        }
        self.panes[self.focused].active = next;
        self.tab_scroll[self.focused].scroll_to_item(next);
        self.refresh_git(cx);
        cx.notify();
    }

    /// Zooms the map in front, or else the text.
    pub fn zoom(&mut self, factor: f32, cx: &mut Context<Self>) {
        match self.front().map(|(slot, tab)| (slot, tab.clone())) {
            Some((slot, Tab::Note(path))) => {
                if let Some(map) = self.world.find_path(&path).filter(|&id| self.shows_map(id)).and_then(|id| self.world.map(id)) {
                    return self.zoom_picture(&path, slot, map.ratio, factor, cx);
                }
            }
            Some((slot, Tab::Asset(path))) => {
                let ratio = self.ratio(&path);
                return self.zoom_picture(&path, slot, ratio, factor, cx);
            }
            _ => {}
        }
        self.zoom_text(factor, cx);
    }

    fn zoom_picture(&mut self, path: &PathBuf, slot: usize, ratio: f32, factor: f32, cx: &mut Context<Self>) {
        if factor == 0. {
            self.maps.remove(path);
            cx.notify();
        } else {
            self.zoom_map(path, slot, ratio, factor, None, cx);
        }
    }

    /// Steps the size of the text, up for a factor over 1. 0 is the normal size.
    pub fn zoom_text(&mut self, factor: f32, cx: &mut Context<Self>) {
        use crate::settings::{TEXT, TEXT_LEAST, TEXT_MOST};
        self.text_size = if factor == 0. { TEXT } else if factor > 1. { (self.text_size + 1.).min(TEXT_MOST) } else { (self.text_size - 1.).max(TEXT_LEAST) };
        crate::settings::save(self.ui_scale, self.text_size);
        cx.notify();
    }

    /// Zooms everything but the text of notes and files. 0 is the normal size.
    pub fn zoom_ui(&mut self, step: f32, window: &mut Window, cx: &mut Context<Self>) {
        use crate::settings::{UI_LEAST, UI_MOST};
        let next = if step == 0. { 1. } else { ((self.ui_scale + step) * 10.).round() / 10. };
        self.ui_scale = next.clamp(UI_LEAST, UI_MOST);
        crate::theme::set_scale(self.ui_scale);
        crate::theme::apply(cx);
        self.theme_terminal(cx);
        crate::settings::save(self.ui_scale, self.text_size);
        window.refresh();
        cx.notify();
    }

    /// A map note opens as its picture, and another note with a map as text.
    pub fn shows_map(&self, id: Id) -> bool {
        let note = self.world.note(id);
        let picture = note.kind == Kind::Map || note.title.starts_with("Map") || note.text.len() < 600;
        picture != self.map_flipped.contains(&note.path)
    }

    pub fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| this.load_folder(&path, window, cx));
        })
        .detach();
    }

    pub fn load_folder(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(world) = World::open(path) else { return self.say("Cannot open this folder.", cx) };
        // What you had open is kept for the next time.
        self.keep_session();
        self.layout = crate::ui::graph::layout(&world);
        self.chapter_titles = titles(&world);
        self.world = world;
        self.forget_pages();
        self.map_images.borrow_mut().clear();
        self.popups.clear();
        self.views.clear();
        self.docs.clear();
        self.folds.clear();
        self.source.clear();
        self.open_dirs.clear();
        self.listing.borrow_mut().clear();
        // Filters, choices and graphs belong to the world that is gone.
        self.facets.clear();
        self.tag_filter = None;
        self.filter = None;
        self.expanded.clear();
        self.closed_sections.clear();
        self.webs.clear();
        self.sims.borrow_mut().clear();
        (self.travel_from, self.travel_to, self.month) = (None, None, None);
        (self.picked_commit, self.git_note, self.noting, self.naming, self.target) = (None, None, None, None, None);
        self.panes = vec![Pane::default()];
        self.focused = 0;
        self.dock = BottomTab::ALL.map(DockTab::Tool).to_vec();
        (self.dock_on, self.dock_focused) = (0, false);
        self.watch(cx);
        crate::settings::set_recent(&self.world.root);
        self.closed.clear();
        self.session.clear();
        self.arrive(cx);
        // An idle shell moves to the new folder. One with a program stays.
        if crate::tabs::program().is_none() {
            self.terminal = None;
            self.terminal_shown = None;
            if self.dock.contains(&DockTab::Tool(BottomTab::Terminal)) {
                self.start_terminal(window, cx);
            }
        }
        self.refresh_git(cx);
        cx.notify();
    }

    /// Attaches the keyboard actions to the root element.
    pub fn actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &Search, window, cx| {
            if this.search_open { this.close_search(window, cx) } else { this.open_search("", window, cx) }
        }))
        .on_action(cx.listener(|this, _: &GoToHeading, window, cx| if this.current().is_some() { this.open_search("@", window, cx) } else { this.say("Open a note first.", cx) }))
        .on_action(cx.listener(|this, _: &Commands, window, cx| {
            if this.search_open { this.close_search(window, cx) } else { this.open_search(">", window, cx) }
        }))
        .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
            this.settings_open = !this.settings_open;
            this.search_open = false;
            this.view_menu = None;
            this.focus.focus(window, cx);
            this.sync_terminal(cx);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &PickTimeline, window, cx| this.pick(ViewMenu::Timeline, window, cx)))
        .on_action(cx.listener(|this, _: &PickChapter, window, cx| this.pick(ViewMenu::AsOf, window, cx)))
        .on_action(cx.listener(|this, _: &SetIcon, window, cx| {
            if let Some(path) = this.current_file() {
                this.pick_look(path, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &EditTags, window, cx| {
            if let Some(path) = this.current_file() {
                this.pick_tags(path, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &TagGuide, _, cx| this.open_guide(cx)))
        .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
            if let Some(path) = this.current_file() {
                this.copy_path(&path, false, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &CopyRelativePath, _, cx| {
            if let Some(path) = this.current_file() {
                this.copy_path(&path, true, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &RenameFile, window, cx| {
            if let Some(path) = this.current_file() {
                this.start_rename(path, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &ReopenTab, window, cx| this.reopen_tab(window, cx)))
        .on_action(cx.listener(|this, _: &CloseOtherTabs, window, cx| {
            if let Some(tab) = this.here().cloned() {
                let place = if this.dock_focused && this.dock_doc().is_some() { Place::Dock } else { Place::Pane(this.focused) };
                this.ask_close(place, DockTab::Doc(tab), Closing::Others, window, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &MoveTab, _, cx| this.swap_dock(cx)))
        .on_action(cx.listener(|this, _: &CopyLink, _, cx| {
            if let Some(path) = this.current_file() {
                this.copy_link_to(&path, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &Reveal, _, _| this.reveal()))
        .on_action(cx.listener(|this, _: &ClearHistory, _, cx| this.clear_history(cx)))
        .on_action(cx.listener(|this, _: &Dismiss, window, cx| {
            if this.search_open {
                this.close_search(window, cx)
            } else if this.settings_open {
                this.settings_open = false;
                this.sync_terminal(cx);
                cx.notify();
            } else if this.noting.is_some() || this.naming.is_some() || this.new_menu || this.row_menu.is_some() || this.tab_menu.is_some() || this.view_menu.is_some() || this.filter_menu {
                this.noting = None;
                this.naming = None;
                this.new_menu = false;
                this.row_menu = None;
                this.tab_menu = None;
                this.view_menu = None;
                this.filter_menu = false;
                this.focus.focus(window, cx);
                cx.notify();
            } else if !this.popups.is_empty() {
                this.ask_close_popup(this.popups.len() - 1, window, cx)
            } else {
                // The terminal and other views use the key.
                cx.propagate()
            }
        }))
        .on_action(cx.listener(|this, _: &PopupToTab, _, cx| {
            if !this.popups.is_empty() {
                this.popup_to_tab(this.popups.len() - 1, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(1.3, cx)))
        .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(1. / 1.3, cx)))
        .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.zoom(0., cx)))
        .on_action(cx.listener(|this, _: &UiZoomIn, window, cx| this.zoom_ui(0.1, window, cx)))
        .on_action(cx.listener(|this, _: &UiZoomOut, window, cx| this.zoom_ui(-0.1, window, cx)))
        .on_action(cx.listener(|this, _: &UiZoomReset, window, cx| this.zoom_ui(0., window, cx)))
        .on_action(cx.listener(|this, _: &NextTab, window, cx| this.cycle_tab(true, window, cx)))
        .on_action(cx.listener(|this, _: &PrevTab, window, cx| this.cycle_tab(false, window, cx)))
        .on_action(cx.listener(|this, _: &ToggleBottom, window, cx| {
            if this.show_bottom {
                this.show_bottom = false;
                this.dock_focused = false;
                this.focus.focus(window, cx);
                this.sync_terminal(cx);
                cx.notify();
            } else {
                if this.dock.is_empty() {
                    this.set_bottom(BottomTab::Terminal, window, cx);
                } else {
                    this.show_dock(this.dock_on, window, cx);
                }
            }
        }))
        .on_action(cx.listener(|this, _: &ToggleRight, _, cx| {
            this.show_right = !this.show_right;
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &ToggleLeft, _, cx| {
            this.show_left = !this.show_left;
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &SplitRight, _, cx| this.split(false, cx)))
        .on_action(cx.listener(|this, _: &SplitDown, _, cx| this.split(true, cx)))
        .on_action(cx.listener(|this, _: &Back, _, cx| this.step(true, cx)))
        .on_action(cx.listener(|this, _: &Forward, _, cx| this.step(false, cx)))
        .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
            // A popup is in front, so it closes first.
            if this.popups.is_empty() {
                let below = this.dock_focused && this.show_bottom;
                let place = if below { Place::Dock } else { Place::Pane(this.focused) };
                let on = if below { this.dock_on } else { this.pane().active };
                if let Some(tab) = this.row_of(place).into_iter().nth(on) {
                    this.ask_close(place, tab, Closing::This, window, cx)
                }
            } else {
                this.ask_close_popup(this.popups.len() - 1, window, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &OpenFolder, window, cx| this.settle(this.unsaved(), window, cx, |this, window, cx| this.open_folder(window, cx))))
        .on_action(cx.listener(|this, _: &Quit, window, cx| this.settle(this.unsaved(), window, cx, |_, _, cx| cx.quit())))
        .on_action(cx.listener(|this, _: &Save, _, cx| {
            if let Some(path) = this.front_path() {
                this.save(&path, false, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &ShowTerminal, window, cx| this.set_bottom(BottomTab::Terminal, window, cx)))
        .on_action(cx.listener(|this, _: &ShowTimeline, window, cx| this.set_bottom(BottomTab::Timeline, window, cx)))
        .on_action(cx.listener(|this, _: &ShowGitGraph, window, cx| this.set_bottom(BottomTab::GitGraph, window, cx)))
        .on_action(cx.listener(|this, _: &ShowKnowledge, window, cx| this.set_bottom(BottomTab::Knowledge, window, cx)))
        .on_action(cx.listener(|this, _: &SavedViews, window, cx| this.pick(ViewMenu::Views, window, cx)))
        .on_action(cx.listener(|this, _: &ShowScenes, window, cx| this.set_bottom(BottomTab::Scenes, window, cx)))
        .on_action(cx.listener(|this, _: &ShowTravel, window, cx| this.set_bottom(BottomTab::Travel, window, cx)))
        .on_action(cx.listener(|this, _: &ShowAssets, window, cx| this.set_bottom(BottomTab::Assets, window, cx)))
        .on_action(cx.listener(|this, _: &ShowLinks, _, cx| this.show_right_as(RightMode::Links, cx)))
        .on_action(cx.listener(|this, _: &ShowChanges, _, cx| this.show_right_as(RightMode::Git, cx)))
        .on_action(cx.listener(|this, _: &ShowHistory, _, cx| this.show_right_as(RightMode::History, cx)))
        .on_action(cx.listener(|this, _: &ShowWorld, _, cx| this.show_tree(false, cx)))
        .on_action(cx.listener(|this, _: &ShowFiles, _, cx| this.show_tree(true, cx)))
        .on_action(cx.listener(|this, _: &PickProject, window, cx| this.pick(ViewMenu::Project, window, cx)))
        .on_action(cx.listener(|this, _: &PickBranch, window, cx| this.pick(ViewMenu::Branch, window, cx)))
        .on_action(cx.listener(|this, _: &NewNote, _, cx| {
            this.show_tree(false, cx);
            this.new_menu = true;
        }))
        .on_action(cx.listener(|this, _: &PickTheme, window, cx| this.pick(ViewMenu::Theme, window, cx)))
        .on_action(cx.listener(|this, _: &Checkpoint, _, cx| {
            this.checkpoint("Checkpoint", cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleSource, _, cx| {
            if let Some(path) = this.front_path().filter(|p| p.extension().is_some_and(|e| e == "md")) {
                this.toggle_source(&path, cx);
            }
        }))
    }
}

/// Seconds since 1970.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
