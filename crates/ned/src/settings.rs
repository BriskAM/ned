//! What ned keeps between runs: the zoom levels, the theme and the last folder. These
//! belong to you, so they are not stored in the world.

use std::path::{Path, PathBuf};

pub const TEXT: f32 = 14.;

fn file(name: &str) -> Option<PathBuf> {
    // Picture runs always start the same way, unless they are given a place.
    if cfg!(feature = "shot") {
        return Some(PathBuf::from(std::env::var_os("NED_HOME")?).join(name));
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/ned").join(name))
}

fn write(name: &str, text: String) {
    let Some(file) = file(name) else { return };
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(file, text);
}

/// The folder that was open last, if it is still there.
pub fn recent() -> Option<PathBuf> {
    let text = std::fs::read_to_string(file("folder")?).ok()?;
    Some(PathBuf::from(text.trim_end_matches('\n'))).filter(|p| p.is_dir())
}

pub fn set_recent(folder: &Path) {
    write("folder", format!("{}\n", folder.display()));
    let mut all = recent_all();
    all.retain(|f| f != folder);
    all.insert(0, folder.to_path_buf());
    write("folders", all.iter().take(12).map(|f| format!("{}\n", f.display())).collect());
}

/// The folders that were open, newest first.
pub fn recent_all() -> Vec<PathBuf> {
    let text = file("folders").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    text.lines().map(PathBuf::from).filter(|p| p.is_dir()).collect()
}

/// The UI scale and the text size.
pub fn load() -> (f32, f32) {
    let text = file("zoom").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let mut values = text.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
    let ui = values.next().unwrap_or(1.).clamp(UI_LEAST, UI_MOST);
    (ui, values.next().unwrap_or(TEXT).clamp(TEXT_LEAST, TEXT_MOST))
}

pub const UI_LEAST: f32 = 0.8;
pub const UI_MOST: f32 = 1.6;
pub const TEXT_LEAST: f32 = 11.;
pub const TEXT_MOST: f32 = 28.;

pub fn save(ui: f32, text: f32) {
    write("zoom", format!("{ui} {text}\n"));
}

/// Where your own theme files go.
pub fn themes_folder() -> Option<PathBuf> {
    file("themes")
}

pub fn theme() -> Option<String> {
    let text = std::fs::read_to_string(file("theme")?).ok()?;
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

pub fn set_theme(name: &str) {
    write("theme", format!("{name}\n"));
}

/// The choices of the settings panel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Options {
    /// Open the tabs that were open the last time.
    pub restore: bool,
    /// Commit a hidden checkpoint when files change.
    pub checkpoints: bool,
    /// Keep what you search for and open.
    pub remember: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { restore: true, checkpoints: true, remember: true }
    }
}

pub fn options() -> Options {
    let text = file("options").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let on = |name: &str| !text.lines().any(|l| l.split_once(' ') == Some((name, "off")));
    Options { restore: on("restore"), checkpoints: on("checkpoints"), remember: on("remember") }
}

pub fn set_options(o: Options) {
    let word = |on| if on { "on" } else { "off" };
    write("options", format!("restore {}\ncheckpoints {}\nremember {}\n", word(o.restore), word(o.checkpoints), word(o.remember)));
}

/// The file name for what belongs to one world folder.
fn of_world(kind: &str, world: &Path) -> String {
    // FNV-1a, so the name stays the same from one version of ned to the next.
    let hash = world.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{kind}/{hash:016x}")
}

pub fn read_world(kind: &str, world: &Path) -> String {
    file(&of_world(kind, world)).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
}

pub fn write_world(kind: &str, world: &Path, text: String) {
    write(&of_world(kind, world), text);
}
