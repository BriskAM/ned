mod app;
mod files_ops;
mod cli;
mod media;
mod scaffold;
mod settings;
mod tabs;
#[cfg(feature = "shot")]
mod shot;
mod theme;
mod ui;

use gpui_kit::*;
use std::path::PathBuf;

gpui_libghostty::bind_gpui!(gpui_kit);

actions!(ned, [Search, ToggleBottom, ToggleRight, ToggleLeft, SplitRight, SplitDown, Back, Forward, CloseTab, OpenFolder, Quit, Dismiss, PopupToTab, ZoomIn, ZoomOut, ZoomReset, UiZoomIn, UiZoomOut, UiZoomReset, Save, ToggleSource, Checkpoint, PickTheme, NextTab, PrevTab, ShowTerminal, ShowTimeline, ShowGitGraph, ShowScenes, ShowTravel, ShowAssets, ShowLinks, ShowChanges, ShowHistory, ShowWorld, ShowFiles, NewNote, PickProject, PickBranch, Commands, OpenSettings, ReopenTab, CloseOtherTabs, CopyLink, Reveal, ClearHistory, PickTimeline, PickChapter, SetIcon, EditTags, TagGuide, MoveTab, GoToHeading, CopyPath, CopyRelativePath, RenameFile, ShowKnowledge, SavedViews]);

/// Sent by the fold mark of a heading.
#[derive(Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = ned, no_json)]
pub struct ToggleFold {
    pub path: PathBuf,
    pub key: String,
}

/// Sent by a link to a file of the world.
#[derive(Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = ned, no_json)]
pub struct OpenPath {
    pub path: PathBuf,
    pub tab: bool,
}

/// Sent by a link in the reading view.
#[derive(Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = ned, no_json)]
pub struct OpenNote {
    pub id: usize,
    /// In a tab of the focused pane, not in a popup.
    pub tab: bool,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if cli::is_command(args.first().map(String::as_str)) {
        std::process::exit(cli::run(&args));
    }
    let root = args.first().map(PathBuf::from).or_else(settings::recent).unwrap_or_else(default_root);

    let (ui, _) = settings::load();
    theme::set_scale(ui);

    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        theme::init(cx);
        theme::apply(cx);
        cx.bind_keys([
            KeyBinding::new("cmd-k", Search, None),
            KeyBinding::new("cmd-p", Search, None),
            KeyBinding::new("cmd-shift-k", GoToHeading, None),
            KeyBinding::new("cmd-shift-f", Search, None),
            KeyBinding::new("cmd-shift-p", Commands, None),
            KeyBinding::new("cmd-,", OpenSettings, None),
            KeyBinding::new("cmd-shift-t", ReopenTab, None),
            KeyBinding::new("cmd-shift-c", CopyLink, None),
            KeyBinding::new("cmd-alt-r", Reveal, None),
            KeyBinding::new("cmd-alt-c", CopyPath, None),
            KeyBinding::new("cmd-alt-shift-c", CopyRelativePath, None),
            KeyBinding::new("f2", RenameFile, None),
            KeyBinding::new("cmd-alt-l", PickTimeline, None),
            KeyBinding::new("cmd-alt-i", SetIcon, None),
            KeyBinding::new("cmd-alt-g", EditTags, None),
            KeyBinding::new("cmd-alt-a", PickChapter, None),
            KeyBinding::new("cmd-j", ToggleBottom, None),
            KeyBinding::new("cmd-shift-j", MoveTab, None),
            KeyBinding::new("cmd-r", ToggleRight, None),
            KeyBinding::new("cmd-b", ToggleLeft, None),
            KeyBinding::new("cmd-\\", SplitRight, None),
            KeyBinding::new("cmd-shift-\\", SplitDown, None),
            KeyBinding::new("cmd-[", Back, None),
            KeyBinding::new("cmd-]", Forward, None),
            KeyBinding::new("cmd-w", CloseTab, None),
            KeyBinding::new("cmd-o", PopupToTab, None),
            KeyBinding::new("cmd-shift-o", OpenFolder, None),
            KeyBinding::new("escape", Dismiss, None),
            KeyBinding::new("cmd-=", ZoomIn, None),
            KeyBinding::new("cmd--", ZoomOut, None),
            KeyBinding::new("cmd-0", ZoomReset, None),
            KeyBinding::new("cmd-s", Save, None),
            KeyBinding::new("cmd-e", ToggleSource, None),
            KeyBinding::new("cmd-alt-s", Checkpoint, None),
            KeyBinding::new("cmd-+", ZoomIn, None),
            KeyBinding::new("cmd-alt-=", UiZoomIn, None),
            KeyBinding::new("cmd-alt--", UiZoomOut, None),
            KeyBinding::new("cmd-alt-0", UiZoomReset, None),
            KeyBinding::new("cmd-shift-]", NextTab, None),
            KeyBinding::new("cmd-shift-[", PrevTab, None),
            KeyBinding::new("ctrl-tab", NextTab, None),
            KeyBinding::new("ctrl-shift-tab", PrevTab, None),
            KeyBinding::new("cmd-1", ShowTerminal, None),
            KeyBinding::new("cmd-2", ShowTimeline, None),
            KeyBinding::new("cmd-3", ShowGitGraph, None),
            KeyBinding::new("cmd-4", ShowScenes, None),
            KeyBinding::new("cmd-5", ShowTravel, None),
            KeyBinding::new("cmd-6", ShowAssets, None),
            KeyBinding::new("cmd-7", ShowKnowledge, None),
            KeyBinding::new("cmd-alt-v", SavedViews, None),
            KeyBinding::new("cmd-shift-l", ShowLinks, None),
            KeyBinding::new("ctrl-shift-g", ShowChanges, None),
            KeyBinding::new("cmd-shift-h", ShowHistory, None),
            KeyBinding::new("cmd-shift-w", ShowWorld, None),
            KeyBinding::new("cmd-shift-e", ShowFiles, None),
            KeyBinding::new("cmd-n", NewNote, None),
            KeyBinding::new("cmd-alt-o", PickProject, None),
            KeyBinding::new("cmd-alt-b", PickBranch, None),
            KeyBinding::new("cmd-alt-t", PickTheme, None),
            KeyBinding::new("cmd-q", Quit, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![
            Menu { name: "ned".into(), items: vec![MenuItem::action("Settings…", OpenSettings), MenuItem::action("Command Palette…", Commands), MenuItem::separator(), MenuItem::action("Open Folder…", OpenFolder), MenuItem::action("Save", Save), MenuItem::action("Checkpoint: Commit All", Checkpoint), MenuItem::action("Show Source", ToggleSource), MenuItem::action("Quit ned", Quit)], disabled: false },
            Menu {
                name: "View".into(),
                items: vec![
                    MenuItem::action("Zoom Text In", ZoomIn),
                    MenuItem::action("Zoom Text Out", ZoomOut),
                    MenuItem::action("Actual Text Size", ZoomReset),
                    MenuItem::separator(),
                    MenuItem::action("Zoom UI In", UiZoomIn),
                    MenuItem::action("Zoom UI Out", UiZoomOut),
                    MenuItem::action("Actual UI Size", UiZoomReset),
                    MenuItem::separator(),
                    MenuItem::action("Theme…", PickTheme),
                ],
                disabled: false,
            },
        ]);
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.), px(900.)), cx))),
            titlebar: Some(gpui_kit::component::TitleBar::title_bar_options()),
            ..Default::default()
        };
        let root = root.clone();
        let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| app::Ned::new(&root, window, cx)));
        #[cfg(feature = "shot")]
        if let Some(out) = std::env::var_os("NED_SHOT").map(PathBuf::from) {
            cx.spawn(async move |cx| {
                if let Ok((window, ned)) = opened.await {
                    cx.update(|cx| shot::run(window, ned, out, cx));
                }
            })
            .detach();
            return;
        }
        opened.detach_and_log_err(cx);
        cx.activate(true);
    });
}

/// The folder to open with no argument: the sample world, from the app bundle
/// or from this checkout.
fn default_root() -> PathBuf {
    let bundled = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.parent()?.join("Resources/sample-world")));
    let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sample-world");
    bundled.into_iter().chain([checkout]).find(|p| p.is_dir()).unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}
