//! New worlds and new notes. An existing file is never written over.

use ned_core::Kind;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const FORMATS: &str = include_str!("../template/AGENTS.md");

const FILES: [(&str, &str); 12] = [
    ("AGENTS.md", FORMATS),
    ("world/reference/Calendar.md", include_str!("../template/Calendar.md")),
    ("world/reference/Routes.md", include_str!("../template/Routes.md")),
    ("world/reference/Travel Modes.md", include_str!("../template/Travel Modes.md")),
    ("world/reference/Timeline.md", include_str!("../template/Timeline.md")),
    ("world/reference/Tags.md", include_str!("../template/Tags.md")),
    ("scripts/README.md", include_str!("../template/scripts/README.md")),
    ("scripts/check.sh", include_str!("../template/scripts/check.sh")),
    ("scripts/travel.sh", include_str!("../template/scripts/travel.sh")),
    ("scripts/view.sh", include_str!("../template/scripts/view.sh")),
    ("scripts/rename.sh", include_str!("../template/scripts/rename.sh")),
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
            #[cfg(unix)]
            if name.ends_with(".sh") {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
            }
            made.push(path);
        }
    }
    Ok(made)
}

pub fn new_note(root: &Path, kind: Kind, name: &str) -> Result<PathBuf, String> {
    if name.contains(['/', '\\', '[', ']', '|', '#']) || name.starts_with('.') {
        return Err(format!("{name} has a character that a file name or link cannot have"));
    }
    let (folder, body) = match kind {
        Kind::Person => ("characters", "- Born: \n- Home: \n- Tags: \n\n## Summary\n\n## Backstory\n"),
        Kind::Place => ("places", "- Part of: \n- Tags: \n\n## Summary\n"),
        Kind::Object => ("objects", "- Kept at: \n- Tags: \n\n## Summary\n"),
        Kind::Lore => ("lore", "## Summary\n"),
        Kind::Plan => ("plans", "- People: \n- Places: \n- Objects: \n\n## Open questions\n"),
        _ => return Err("ned new makes a person, place, object, lore or plan".into()),
    };
    // A world keeps its notes in `world/`. A plain folder gets them at the top.
    let base = if root.join("world").is_dir() { root.join("world") } else { root.to_path_buf() };
    let path = base.join(folder).join(format!("{name}.md"));
    if write_new(&path, &format!("# {name}\n\n{body}"))? { Ok(path) } else { Err(format!("{} is there already", path.display())) }
}
