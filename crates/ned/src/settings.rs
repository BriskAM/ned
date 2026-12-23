//! The two zoom levels, kept between runs. They belong to the reader, so they
//! are not stored in the world.

use std::path::PathBuf;

pub const TEXT: f32 = 15.;

fn file() -> Option<PathBuf> {
    // Picture runs always start from the same size.
    if cfg!(feature = "shot") {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/ned/zoom"))
}

/// The UI scale and the text size.
pub fn load() -> (f32, f32) {
    let text = file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let mut values = text.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
    let ui = values.next().unwrap_or(1.).clamp(UI_LEAST, UI_MOST);
    (ui, values.next().unwrap_or(TEXT).clamp(TEXT_LEAST, TEXT_MOST))
}

pub const UI_LEAST: f32 = 0.8;
pub const UI_MOST: f32 = 1.6;
pub const TEXT_LEAST: f32 = 11.;
pub const TEXT_MOST: f32 = 28.;

pub fn save(ui: f32, text: f32) {
    let Some(file) = file() else { return };
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(file, format!("{ui} {text}\n"));
}
