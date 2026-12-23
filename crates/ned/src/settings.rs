//! What ned keeps between runs: the zoom levels, the theme and the last folder. These
//! belong to you, so they are not stored in the world.

use std::path::{Path, PathBuf};

pub const TEXT: f32 = 14.;

fn file(name: &str) -> Option<PathBuf> {
    // Picture runs always start the same way.
    if cfg!(feature = "shot") {
        return None;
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
