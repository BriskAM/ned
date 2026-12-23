//! Saves pictures of the window, so the interface can be checked without
//! permission to record the screen. Only in builds with the `shot` feature.

use crate::app::{BottomTab, Ned, RightMode, Scope, Tab};
use gpui_kit::*;
use std::path::PathBuf;
use std::time::Duration;

type Step = fn(&mut Ned, &mut Window, &mut Context<Ned>);

fn save(window: &mut Window, cx: &mut App, path: PathBuf) {
    window.draw(cx).clear(cx);
    match window.render_to_image() {
        Ok(image) => {
            if let Err(error) = image.save(&path) {
                eprintln!("shot {}: {error}", path.display());
            }
        }
        Err(error) => eprintln!("shot {}: {error:#}", path.display()),
    }
}

/// Sends real mouse and key events to the window, and reports what opened.
async fn check_input(window: AnyWindowHandle, ned: &Entity<Ned>, out: &std::path::Path, cx: &mut AsyncApp) {
    let wait = |cx: &AsyncApp| cx.background_executor().timer(Duration::from_millis(900));
    let report = |what: &str, cx: &mut AsyncApp| {
        let title = ned.read_with(cx, |ned, cx| {
            let note = ned.current().map_or("nothing".into(), |id| ned.world.note(id).title.clone());
            format!("{note}{}", if ned.search_open { format!(" (search {:?})", ned.search.read(cx).value()) } else { String::new() })
        });
        let tabs = ned.read_with(cx, |ned, _| {
            ned.panes.iter().map(|p| format!("{}/{}", p.active + 1, p.tabs.len())).collect::<Vec<_>>().join(" ")
        });
        eprintln!("shot input: {what} -> {title} [{tabs}]");
    };
    // The first name in the first chapter.
    let at = point(px(360.), px(157.));
    let modifiers = Modifiers::default();
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers }), cx);
    });
    wait(cx).await;
    let _ = window.update(cx, |_, window, cx| save(window, cx, out.join("0-hover.png")));
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: at, modifiers, click_count: 1, first_mouse: false }), cx);
        window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at, modifiers, click_count: 1 }), cx);
    });
    wait(cx).await;
    report("click on the first name", cx);
    for (label, keys) in [
        ("cmd-[", &["cmd-["][..]),
        ("cmd-] ", &["cmd-]"][..]),
        ("cmd-k, l, space, t, a, r", &["cmd-k", "l", "space", "t", "a", "r"][..]),
        ("enter", &["enter"][..]),
        ("cmd-\\", &["cmd-\\"][..]),
        ("cmd-w", &["cmd-w"][..]),
    ] {
        for key in keys {
            let _ = window.update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                let mut stroke = Keystroke::parse(key).expect("a known key");
                if !stroke.modifiers.platform {
                    stroke = stroke.with_simulated_ime();
                }
                let inside = ned.read(cx).focus.clone().contains_focused(window, cx);
                let handled = window.dispatch_keystroke(stroke, cx);
                eprintln!("shot key: {key} handled={handled} focused={} inside={inside}", window.focused(cx).is_some());
            });
            cx.background_executor().timer(Duration::from_millis(120)).await;
        }
        wait(cx).await;
        report(label, cx);
    }
    // Two more tabs, then the keys for popups.
    let _ = window.update(cx, |_, _, cx| {
        ned.update(cx, |ned, cx| {
            open(ned, "Ilsabet Dray", cx);
            open(ned, "Pell", cx);
        })
    });
    wait(cx).await;
    report("two more tabs", cx);
    let _ = window.update(cx, |_, _, cx| {
        ned.update(cx, |ned, cx| {
            if let Some(id) = ned.world.find("Tarn Abbey") {
                ned.open_popup(id, cx);
            }
        })
    });
    wait(cx).await;
    for key in ["cmd-o", "escape"] {
        let _ = window.update(cx, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_keystroke(Keystroke::parse(key).expect("a known key"), cx);
        });
        wait(cx).await;
        report(key, cx);
    }
    eprintln!("shot popups left: {}", ned.read_with(cx, |ned, _| ned.popups.len()));
}

/// Types into a file, saves it, and changes it from outside. It writes to the
/// world, so it only runs on a copy, when asked.
async fn check_editing(window: AnyWindowHandle, ned: &Entity<Ned>, out: &std::path::Path, cx: &mut gpui_kit::AsyncApp) {
    if std::env::var_os("NED_EDIT").is_none() {
        return;
    }
    let wait = |cx: &gpui_kit::AsyncApp| cx.background_executor().timer(std::time::Duration::from_millis(900));
    let file = ned.read_with(cx, |ned, _| ned.world.root.join("extras/tide_table.py"));
    let report = |what: &str, cx: &mut gpui_kit::AsyncApp| {
        let (dirty, stale) = ned.read_with(cx, |ned, _| (ned.dirty(&file), ned.docs.get(&file).is_some_and(|d| d.stale)));
        let first: String = std::fs::read_to_string(&file).unwrap_or_default().chars().take(24).collect();
        eprintln!("shot edit {what}: unsaved={dirty} stale={stale} disk={first:?}");
    };
    let keys = async |keys: &[&'static str], cx: &mut gpui_kit::AsyncApp| {
        for key in keys {
            let _ = window.update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.dispatch_keystroke(Keystroke::parse(key).expect("a known key"), cx);
            });
            wait(cx).await;
        }
    };
    let _ = window.update(cx, |_, window, cx| {
        ned.update(cx, |ned, cx| {
            ned.popups.clear();
            ned.open_path(file.clone(), false, cx);
        });
        window.draw(cx).clear(cx);
        let editor = ned.read(cx).views.iter().find_map(|(k, v)| match v {
            crate::ui::files::FileView::Code { editor, .. } if k.1 == file => Some(editor.clone()),
            _ => None,
        });
        if let Some(editor) = editor {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
    });
    wait(cx).await;
    keys(&["x", "y"], cx).await;
    report("typed", cx);
    keys(&["cmd-s"], cx).await;
    report("saved", cx);
    keys(&["z"], cx).await;
    std::fs::write(&file, "# from another program\n").expect("a writable copy");
    wait(cx).await;
    wait(cx).await;
    keys(&["cmd-s"], cx).await;
    report("changed outside, then cmd-s", cx);
    let _ = window.update(cx, |_, window, cx| {
        window.draw(cx).clear(cx);
        if let Ok(image) = window.render_to_image() {
            let _ = image.save(out.join("21-stale.png"));
        }
    });
    let _ = window.update(cx, |_, _, cx| ned.update(cx, |ned, cx| ned.revert(&file, cx)));
    wait(cx).await;
    report("loaded the file", cx);
    let _ = window.update(cx, |_, window, cx| {
        ned.update(cx, |ned, cx| {
            ned.naming = Some(crate::files_ops::Naming::New("Character".into()));
            ned.name_input.update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
        });
    });
    wait(cx).await;
    keys(&["a", "d", "a", "enter"], cx).await;
    let made = ned.read_with(cx, |ned, _| (ned.current().map(|id| ned.world.note(id).title.clone()), ned.current_file().is_some_and(|f| ned.source.contains(&f))));
    eprintln!("shot new: open={:?} as source={}", made.0, made.1);
    ops(window, ned, out, cx).await;
}

/// Search, checkpoint, rename and delete on the copy, and the zoom keys.
async fn ops(window: AnyWindowHandle, ned: &Entity<Ned>, out: &std::path::Path, cx: &mut gpui_kit::AsyncApp) {
    let wait = |cx: &gpui_kit::AsyncApp| cx.background_executor().timer(std::time::Duration::from_millis(900));
    let root = ned.read_with(cx, |ned, _| ned.world.root.clone());
    let snap = |name: &str, cx: &mut gpui_kit::AsyncApp| {
        let file = out.join(format!("{name}.png"));
        let _ = window.update(cx, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            if let Ok(image) = window.render_to_image() {
                let _ = image.save(file);
            }
        });
    };
    let _ = window.update(cx, |_, window, cx| ned.update(cx, |ned, cx| ned.open_search("tide", window, cx)));
    wait(cx).await;
    let hits = ned.read_with(cx, |ned, cx| ned.search_results(cx).len());
    snap("23-search-files", cx);
    let _ = window.update(cx, |_, window, cx| ned.update(cx, |ned, cx| ned.accept_search(false, window, cx)));
    wait(cx).await;
    eprintln!("shot search: {hits} hit(s), open={:?}", ned.read_with(cx, |ned, _| ned.current_file().and_then(|f| f.file_name().map(|n| n.to_owned()))));

    let done = window.update(cx, |_, _, cx| ned.update(cx, |ned, cx| ned.checkpoint("Checkpoint", cx))).unwrap_or(false);
    wait(cx).await;
    let dirty = ned_core::git::run(&root, &["status", "--porcelain"]).unwrap_or_default();
    eprintln!("shot checkpoint: ok={done} changes left={}", dirty.lines().count());

    std::fs::write(root.join("extras/tide_table.py"), "print(1)\n").expect("a writable copy");
    cx.background_executor().timer(std::time::Duration::from_secs(19)).await;
    let held = ned_core::git::checkpoints(&root).len();
    let _ = window.update(cx, |_, _, cx| {
        ned.update(cx, |ned, cx| {
            ned.right_mode = crate::app::RightMode::Git;
            ned.scope = crate::app::Scope::File;
            ned.open_path(root.join("extras/tide_table.py"), false, cx);
        })
    });
    wait(cx).await;
    wait(cx).await;
    snap("24-checkpoints", cx);
    eprintln!("shot automatic checkpoint: {held} held");

    let renamed = window.update(cx, |_, _, cx| {
        ned.update(cx, |ned, cx| {
            let from = ned.world.find("Pell").map(|id| ned.world.note(id).path.clone()).expect("a sample note");
            ned.rename(&from, "Pellford", cx)
        })
    });
    wait(cx).await;
    let links = std::fs::read_to_string(root.join("world/objects/The Toll Ledger.md")).unwrap_or_default().contains("[[Pellford]]");
    eprintln!("shot rename: {:?} links repaired={links}", renamed.map(|r| r.is_ok()));
    let _ = window.update(cx, |_, _, cx| ned.update(cx, |ned, cx| ned.delete(&root.join("extras/tide_table.py"), cx)));
    wait(cx).await;
    eprintln!("shot delete: gone={}", !root.join("extras/tide_table.py").exists());

    for (keys, name) in [(&["cmd-=", "cmd-=", "cmd-alt-="][..], "25-zoom-keys"), (&["cmd-0", "cmd-alt-0"][..], "26-zoom-reset")] {
        for key in keys {
            let _ = window.update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.dispatch_keystroke(Keystroke::parse(key).expect("a known key"), cx);
            });
            wait(cx).await;
        }
        let (ui, text) = ned.read_with(cx, |ned, _| (ned.ui_scale, ned.text_size));
        eprintln!("shot zoom {name}: ui={ui} text={text}");
    }
}

/// A place in the window from `x,y`.
fn spot(text: &str) -> Option<Point<Pixels>> {
    let (x, y) = text.split_once(',')?;
    Some(point(px(x.trim().parse().ok()?), px(y.trim().parse().ok()?)))
}

/// A walk through any world, from `NED_TOUR`: steps split by `;`, each saved
/// as a picture. Steps that click or type can write, so give those a copy.
async fn tour(window: AnyWindowHandle, ned: &Entity<Ned>, out: &std::path::Path, spec: &str, cx: &mut gpui_kit::AsyncApp) {
    use gpui_kit::*;
    let wait = |cx: &gpui_kit::AsyncApp| cx.background_executor().timer(std::time::Duration::from_millis(1500));
    let spec: &'static str = spec.to_string().leak();
    for (n, step) in spec.split(';').enumerate() {
        let (what, value) = step.split_once(':').unwrap_or((step, ""));
        let _ = window.update(cx, |_, window, cx| match what {
            "click" => {
                let Some(position) = spot(value) else { return };
                let modifiers = Modifiers::default();
                window.draw(cx).clear(cx);
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
                window.draw(cx).clear(cx);
                window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }), cx);
                window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }), cx);
            }
            // The terminal is a native layer, so it is saved by itself.
            "shell" => {
                let running = crate::tabs::program();
                let terminal = ned.read(cx).terminal.clone();
                eprintln!("shot shell: there={} alive={} running={running:?}", terminal.is_some(), terminal.as_ref().is_some_and(|t| t.read(cx).is_alive()));
                let frame = terminal.and_then(|t| t.update(cx, |t, _| t.snapshot()).ok());
                if let Some(frame) = frame {
                    let size = frame.size(0);
                    let mut pixels = frame.as_bytes(0).unwrap_or_default().to_vec();
                    pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                    if let Some(image) = image::RgbaImage::from_raw(i32::from(size.width) as u32, i32::from(size.height) as u32, pixels) {
                        let _ = image.save(out.join(format!("shell-{n:02}.png")));
                    }
                }
            }
            "hover" | "right" => {
                let Some(position) = spot(value) else { return };
                let modifiers = Modifiers::default();
                window.draw(cx).clear(cx);
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
                if what == "right" {
                    window.draw(cx).clear(cx);
                    window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Right, position, modifiers, click_count: 1, first_mouse: false }), cx);
                    window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Right, position, modifiers, click_count: 1 }), cx);
                }
            }
            // `drag:x,y,x2,y2`
            "drag" => {
                let mut parts = value.splitn(3, ',');
                let (Some(x), Some(y), Some(end)) = (parts.next(), parts.next(), parts.next()) else { return };
                let (Some(from), Some(to)) = (spot(&format!("{x},{y}")), spot(end)) else { return };
                let modifiers = Modifiers::default();
                window.draw(cx).clear(cx);
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: from, pressed_button: None, modifiers }), cx);
                window.draw(cx).clear(cx);
                window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: from, modifiers, click_count: 1, first_mouse: false }), cx);
                for i in 1..=8 {
                    let position = from + (to - from) * (i as f32 / 8.);
                    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers }), cx);
                    window.draw(cx).clear(cx);
                }
                window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: to, modifiers, click_count: 1 }), cx);
            }
            "size" => {
                if let Some(at) = spot(value) {
                    window.resize(size(at.x, at.y));
                }
            }
            "type" => {
                for letter in value.chars() {
                    window.draw(cx).clear(cx);
                    let key: &'static str = if letter == ' ' { "space" } else { letter.to_string().leak() };
                    window.dispatch_keystroke(Keystroke::parse(key).expect("a known key").with_simulated_ime(), cx);
                }
            }
            "key" => {
                window.draw(cx).clear(cx);
                window.dispatch_keystroke(Keystroke::parse(value).expect("a known key"), cx);
            }
            _ => ned.update(cx, |ned, cx| {
                match what {
                    "open" => open(ned, value, cx),
                    "search" => ned.open_search(value, window, cx),
                    "close" => ned.close_search(window, cx),
                    "bottom" => {
                        let tab = match value {
                            "timeline" => BottomTab::Timeline,
                            "graph" => BottomTab::GitGraph,
                            "travel" => BottomTab::Travel,
                            "assets" => BottomTab::Assets,
                            "scenes" => BottomTab::Scenes,
                            "knowledge" => BottomTab::Knowledge,
                            _ => BottomTab::Terminal,
                        };
                        ned.set_bottom(tab, window, cx);
                    }
                    "files" => ned.show_files = true,
                    "source" => {
                        if let Some(path) = ned.current_file() {
                            ned.toggle_source(&path, cx);
                        }
                    }
                    _ => {}
                }
                cx.notify();
            }),
        });
        // A long text starts to load when it is first drawn.
        let _ = window.update(cx, |_, window, cx| window.draw(cx).clear(cx));
        wait(cx).await;
        let _ = window.update(cx, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            let frame = std::time::Instant::now();
            window.refresh();
            window.draw(cx).clear(cx);
            eprintln!("shot tour {n:02} {step}: frame {:.1} ms{}", frame.elapsed().as_secs_f64() * 1000., ned.read(cx).notice.as_ref().map_or(String::new(), |n| format!(" says {n:?}")));
            if let Ok(image) = window.render_to_image() {
                let _ = image.save(out.join(format!("tour-{n:02}.png")));
            }
        });
    }
}

fn open(ned: &mut Ned, name: &str, cx: &mut Context<Ned>) {
    if let Some(id) = ned.world.find(name) {
        ned.open(id, cx);
    }
}

const STEPS: &[(&str, Step)] = &[
    ("1-chapter", |_, _, _| {}),
    ("2-character", |ned, _, cx| {
        open(ned, "Ilsabet Dray", cx);
        if let Some(id) = ned.current() {
            let path: PathBuf = ned.world.note(id).path.clone();
            ned.expanded.insert(path);
        }
    }),
    ("3-git-travel", |ned, window, cx| {
        open(ned, "Stonecap Mill", cx);
        ned.right_mode = RightMode::Git;
        ned.scope = Scope::Project;
        ned.travel_to = ned.world.find("Tarn Abbey").map(|id| ned.world.note(id).path.clone());
        ned.set_bottom(BottomTab::Travel, window, cx);
    }),
    ("4-timeline-project", |ned, window, cx| {
        ned.right_mode = RightMode::Links;
        ned.set_bottom(BottomTab::Timeline, window, cx);
    }),
    ("5-search", |ned, window, cx| ned.open_search("bell", window, cx)),
    ("6-split-map", |ned, window, cx| {
        ned.close_search(window, cx);
        ned.scope = Scope::File;
        ned.split(false, cx);
        open(ned, "Map of the Quern Hills", cx);
        ned.travel_from = ned.world.find("Stonecap Mill").map(|id| ned.world.note(id).path.clone());
        ned.travel_to = ned.world.find("Tarn Abbey").map(|id| ned.world.note(id).path.clone());
    }),
    ("7-git-file", |ned, _, cx| {
        ned.panes.truncate(1);
        ned.focused = 0;
        open(ned, "Maud Quillon", cx);
        ned.right_mode = RightMode::Git;
        ned.scope = Scope::File;
        if let Some(Tab::Note(_)) = ned.pane().tab() {
            ned.refresh_git(cx);
        }
    }),
    ("9-place-by-family", |ned, _, cx| {
        ned.right_mode = RightMode::Links;
        ned.group_by = ned_core::GroupBy::Family;
        open(ned, "Pell", cx);
        ned.target = ned.current_file();
        ned.view_menu = Some(crate::app::ViewMenu::Tags);
        ned.filter_menu = true;
    }),
    ("10-by-tag", |ned, _, cx| {
        ned.group_by = ned_core::GroupBy::Tag;
        ned.tag_filter = Some("suspect".into());
        open(ned, "Maud Quillon", cx);
        ned.view_menu = None;
        ned.filter_menu = false;
        ned.told = true;
    }),
    ("13-stages", |ned, window, cx| {
        ned.set_view(ned_core::View::default(), cx);
        open(ned, "Ilsabet Dray", cx);
        ned.grid = false;
        ned.set_bottom(BottomTab::Scenes, window, cx);
    }),
    ("14-grid", |ned, window, cx| {
        ned.grid = true;
        ned.set_bottom(BottomTab::Scenes, window, cx);
    }),
    ("11-alternate", |ned, _, cx| {
        ned.tag_filter = None;
        ned.group_by = ned_core::GroupBy::Kind;
        ned.set_view(ned_core::View { alternate: Some("Quiet Bell".into()), as_of: None }, cx);
        open(ned, "Maud Quillon", cx);
    }),
    ("15-popups", |ned, window, cx| {
        ned.set_view(ned_core::View::default(), cx);
        ned.view_menu = None;
        open(ned, "01 The Empty Loft", cx);
        ned.set_bottom(BottomTab::Timeline, window, cx);
        for name in ["Ilsabet Dray", "Stonecap Mill"] {
            if let Some(id) = ned.world.find(name) {
                ned.open_popup(id, cx);
            }
        }
    }),
    ("16-map-zoom", |ned, _, cx| {
        ned.popups.clear();
        open(ned, "Map of the Quern Hills", cx);
        if let Some(id) = ned.current() {
            let path = ned.world.note(id).path.clone();
            ned.maps.insert(path, crate::ui::map::MapView { zoom: 2.6, pan: (80., 0.) });
        }
    }),
    ("17-files-code", |ned, _, cx| {
        ned.popups.clear();
        ned.set_view(ned_core::View::default(), cx);
        ned.view_menu = None;
        ned.show_files = true;
        let root = ned.world.root.clone();
        ned.open_dirs.insert(root.join("extras"));
        ned.open_path(root.join("extras/tide_table.py"), false, cx);
    }),
    ("18-yaml-fold", |ned, _, cx| {
        ned.show_files = false;
        open(ned, "The Toll Ledger", cx);
        let root = ned.world.root.clone();
        ned.open_path(root.join("AGENTS.md"), true, cx);
        if let Some(Tab::File(path)) = ned.popups.last().map(|p| p.tab.clone()).as_ref() {
            ned.toggle_fold(path, "Assets~0", cx);
            ned.toggle_fold(path, "Where things are~0", cx);
        }
    }),
    ("19-ui-zoom", |ned, window, cx| {
        ned.popups.clear();
        ned.zoom_ui(0.3, window, cx);
        ned.text_size = 19.;
        open(ned, "Ilsabet Dray", cx);
        if let Some(path) = ned.current_file() {
            ned.toggle_fold(&path, "Backstory~0", cx);
        }
    }),
    ("20-source", |ned, window, cx| {
        ned.zoom_ui(0., window, cx);
        ned.text_size = 15.;
        open(ned, "The Toll Ledger", cx);
        if let Some(path) = ned.current_file() {
            ned.source.insert(path);
        }
    }),
    ("22-new", |ned, _, cx| {
        ned.set_view(ned_core::View::default(), cx);
        ned.popups.clear();
        ned.show_files = false;
        ned.new_menu = true;
    }),
    ("12-as-of", |ned, _, cx| {
        ned.set_view(ned_core::View { alternate: None, as_of: Some("01 The Empty Loft".into()) }, cx);
        open(ned, "Tobin Dray", cx);
        ned.view_menu = Some(crate::app::ViewMenu::AsOf);
    }),
];

pub fn run(window: AnyWindowHandle, ned: Entity<Ned>, out: PathBuf, cx: &mut App) {
    cx.spawn(async move |cx| {
        let pause = |cx: &AsyncApp| cx.background_executor().timer(Duration::from_millis(900));
        pause(cx).await;
        let _ = window.update(cx, |_, window, cx| {
            // The second draw is what a scroll or a key press costs.
            window.refresh();
            window.draw(cx).clear(cx);
            let start = std::time::Instant::now();
            let loops: u32 = std::env::var("NED_LOOPS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
            for _ in 0..loops {
                window.refresh();
                window.draw(cx).clear(cx);
            }
            eprintln!("shot frame: {:.2} ms", start.elapsed().as_secs_f64() * 1000.0 / f64::from(loops));
        });
        if let Ok(spec) = std::env::var("NED_TOUR") {
            tour(window, &ned, &out, &spec, cx).await;
            return;
        }
        check_input(window, &ned, &out, cx).await;
        check_editing(window, &ned, &out, cx).await;
        for (name, step) in STEPS {
            let _ = window.update(cx, |_, window, cx| {
                ned.update(cx, |ned, cx| {
                    step(ned, window, cx);
                    cx.notify();
                });
                window.refresh();
            });
            pause(cx).await;
            let _ = window.update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                match window.render_to_image() {
                    Ok(image) => {
                        if let Err(error) = image.save(out.join(format!("{name}.png"))) {
                            eprintln!("shot {name}: {error}");
                        }
                    }
                    Err(error) => eprintln!("shot {name}: {error:#}"),
                }
            });
        }
        // The terminal is a native layer, so it needs its own picture.
        let _ = window.update(cx, |_, window, cx| {
            ned.update(cx, |ned, cx| {
                ned.set_bottom(BottomTab::Terminal, window, cx);
                if let Some(terminal) = &ned.terminal {
                    terminal.update(cx, |terminal, _| terminal.set_hidden_rendering(true));
                }
            });
        });
        pause(cx).await;
        pause(cx).await;
        pause(cx).await;
        let _ = window.update(cx, |_, _, cx| {
            let Some(terminal) = ned.read(cx).terminal.clone() else { return };
            let shot = terminal.update(cx, |terminal, _| terminal.snapshot());
            match shot {
                Ok(frame) => {
                    let size = frame.size(0);
                    let mut pixels = frame.as_bytes(0).unwrap_or_default().to_vec();
                    pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                    let (w, h) = (i32::from(size.width) as u32, i32::from(size.height) as u32);
                    if let Some(image) = image::RgbaImage::from_raw(w, h, pixels) {
                        let _ = image.save(out.join("8-terminal.png"));
                    }
                }
                Err(error) => eprintln!("shot terminal: {error}"),
            }
        });
        cx.update(|cx| cx.quit());
    })
    .detach();
}
