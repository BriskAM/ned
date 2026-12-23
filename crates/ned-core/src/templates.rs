//! The `templates/` folder: one file for each kind of note or table. A new note
//! is a copy of its template, with `{{name}}` replaced.

use crate::Kind;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "templates";

/// The templates that a new world starts with: the file name and its text.
pub const STANDARD: [(&str, &str); 15] = [
    ("Character", include_str!("../templates/Character.md")),
    ("Place", include_str!("../templates/Place.md")),
    ("Object", include_str!("../templates/Object.md")),
    ("Lore", include_str!("../templates/Lore.md")),
    ("Plan", include_str!("../templates/Plan.md")),
    ("Chapter", include_str!("../templates/Chapter.md")),
    ("Calendar", include_str!("../templates/Calendar.md")),
    ("Timeline", include_str!("../templates/Timeline.md")),
    ("Routes", include_str!("../templates/Routes.md")),
    ("Travel Modes", include_str!("../templates/Travel Modes.md")),
    ("Travel Times", include_str!("../templates/Travel Times.md")),
    ("Scene Plan", include_str!("../templates/Scene Plan.md")),
    ("Reveals", include_str!("../templates/Reveals.md")),
    ("Tags", include_str!("../templates/Tags.md")),
    ("Map", include_str!("../templates/Map.md")),
];

/// The names of the templates of a world, or the standard ones.
pub fn names(root: &Path) -> Vec<String> {
    let mut own: Vec<String> = std::fs::read_dir(root.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    own.sort();
    if own.is_empty() {
        own = STANDARD.iter().map(|t| t.0.to_string()).collect();
    }
    own
}

/// Whether a new note can have this name.
pub fn good_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains(['/', '\\', '[', ']', '|', '#']) && !name.starts_with('.')
}

/// The templates that make a note of the story, not a table.
pub fn for_notes(root: &Path) -> Vec<String> {
    let place = |n: &str| STANDARD.iter().position(|t| t.0 == n);
    let mut out: Vec<String> = names(root).into_iter().filter(|n| place(n).is_none_or(|i| i < 6)).collect();
    // The usual ones first, and then those that a world added.
    out.sort_by_key(|n| place(n).unwrap_or(STANDARD.len()));
    out
}

fn text(root: &Path, name: &str) -> Option<String> {
    let own = std::fs::read_to_string(root.join(FOLDER).join(format!("{name}.md"))).ok();
    own.or_else(|| STANDARD.iter().find(|t| t.0.eq_ignore_ascii_case(name)).map(|t| t.1.to_string()))
}

/// The folder for a note of this kind, under `world/` when the world has one.
fn folder(root: &Path, kind: Kind) -> PathBuf {
    let base = if root.join("world").is_dir() { root.join("world") } else { root.to_path_buf() };
    match kind {
        Kind::Person => base.join("characters"),
        Kind::Place => base.join("places"),
        Kind::Object => base.join("objects"),
        Kind::Lore => base.join("lore"),
        Kind::Plan => base.join("plans"),
        Kind::Map => base.join("maps"),
        Kind::Reference => base.join("reference"),
        Kind::Chapter => root.join("manuscript"),
        _ => base,
    }
}

/// Makes a note from a template. The `type` in its header picks the folder. A
/// file that is there stays as it is.
pub fn create(root: &Path, template: &str, name: &str) -> Result<PathBuf, String> {
    if !good_name(name) {
        return Err(format!("\"{name}\" cannot be a file name"));
    }
    let body = text(root, template).ok_or_else(|| format!("there is no template named {template}"))?;
    let kind = crate::md::parse(&body).fields.iter().find(|f| f.key.eq_ignore_ascii_case("type")).map_or(Kind::Note, |f| Kind::from_type(&f.value));
    let path = folder(root, kind).join(format!("{}.md", name.trim()));
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(path.parent().unwrap_or(root)).map_err(fail)?;
    let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(format!("{} is there already", path.display())),
        Err(e) => return Err(fail(e)),
    };
    file.write_all(body.replace("{{name}}", name.trim()).as_bytes()).map_err(fail)?;
    Ok(path)
}
