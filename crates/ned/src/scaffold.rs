//! New worlds and new notes. An existing file is never written over.

use ned_core::{Kind, templates};
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const FORMATS: &str = include_str!("../template/AGENTS.md");

const FILES: [(&str, &str); 9] = [
    ("AGENTS.md", FORMATS),
    ("guide/Calendar.md", include_str!("../template/guide/Calendar.md")),
    ("guide/Travel and time.md", include_str!("../template/guide/Travel and time.md")),
    ("guide/Checks.md", include_str!("../template/guide/Checks.md")),
    ("guide/Alternates and reader view.md", include_str!("../template/guide/Alternates and reader view.md")),
    ("guide/Templates.md", include_str!("../template/guide/Templates.md")),
    ("world/reference/Calendar.md", include_str!("../template/Calendar.md")),
    ("world/reference/Timeline.md", include_str!("../template/Timeline.md")),
    ("rules/Writing.md", include_str!("../template/Writing.md")),
];

const FOLDERS: [&str; 11] = ["assets/references", "assets/maps", "assets/audio", "assets/video", "world/characters", "world/places", "world/objects", "world/lore", "world/plans", "world/maps", "manuscript"];

fn write_new(path: &Path, text: &str) -> Result<bool, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    match std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut file) => file.write_all(text.as_bytes()).map(|()| true).map_err(fail),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(fail(e)),
    }
}

/// Makes the folders and files of a world. Returns the files it made.
pub fn init(root: &Path) -> Result<Vec<PathBuf>, String> {
    for folder in FOLDERS {
        std::fs::create_dir_all(root.join(folder)).map_err(|e| e.to_string())?;
    }
    let mut made = Vec::new();
    for (name, text) in FILES {
        let path = root.join(name);
        if write_new(&path, text)? {
            made.push(path);
        }
    }
    for (name, text) in templates::STANDARD {
        let path = root.join(templates::FOLDER).join(format!("{name}.md"));
        if write_new(&path, text)? {
            made.push(path);
        }
    }
    Ok(made)
}

pub fn new_note(root: &Path, kind: Kind, name: &str) -> Result<PathBuf, String> {
    let template = match kind {
        Kind::Person => "Character",
        Kind::Place => "Place",
        Kind::Object => "Object",
        Kind::Lore => "Lore",
        Kind::Plan => "Plan",
        _ => return Err("ned new makes a person, place, object, lore or plan".into()),
    };
    templates::create(root, template, name)
}
