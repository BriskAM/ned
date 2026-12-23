//! Pictures, sound and video, and the note that each belongs to. Only file
//! names are read, so a large folder costs little.

use crate::{Id, World, md};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Image,
    Audio,
    Video,
}

impl Media {
    pub fn of(path: &Path) -> Option<Media> {
        Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "tiff" => Media::Image,
            "mp3" | "wav" | "m4a" | "aac" | "flac" | "aiff" | "ogg" => Media::Audio,
            "mp4" | "mov" | "m4v" | "webm" => Media::Video,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Asset {
    pub path: PathBuf,
    pub media: Media,
    pub note: Option<Id>,
}

/// The folders under which a folder or file name says whose file it is.
const HOMES: [&str; 3] = ["assets", "references", "media"];

fn walk(world: &World, dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let relative = path.strip_prefix(&world.root).unwrap_or(&path);
        if name.starts_with('.') || name == "target" || name == "node_modules" || world.rules.never_open.iter().any(|n| relative == Path::new(n)) {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(world, &path, out),
            Ok(kind) if kind.is_file() && Media::of(&path).is_some() => out.push(path),
            _ => {}
        }
    }
}

/// `..` and `.` taken out of a path, without asking the disk.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

pub fn find(world: &World) -> Vec<Asset> {
    let mut files = Vec::new();
    walk(world, &world.root, &mut files);
    files.sort();

    // A file that a note shows or links to is its own.
    let mut shown = std::collections::HashMap::new();
    for note in &world.notes {
        let Some(folder) = note.path.parent() else { continue };
        for part in note.text.split("](").skip(1) {
            let Some(target) = part.split(')').next() else { continue };
            let target = target.trim().trim_start_matches('<').trim_end_matches('>').replace("%20", " ");
            if Media::of(Path::new(&target)).is_some() && !target.contains("://") {
                shown.entry(tidy(&folder.join(target))).or_insert(note.id);
            }
        }
    }
    let titles: Vec<(String, Id)> = world.notes.iter().map(|n| (crate::map::slug(&n.title), n.id)).filter(|t| !t.0.is_empty()).collect();

    files
        .into_iter()
        .filter_map(|path| {
            let media = Media::of(&path)?;
            let note = shown.get(&path).copied().or_else(|| owner(world, &titles, &path));
            Some(Asset { path, media, note })
        })
        .collect()
}

/// `assets/references/<Note>/…`, or a file name that starts with a note name.
fn owner(world: &World, titles: &[(String, Id)], path: &Path) -> Option<Id> {
    let parts: Vec<String> = path.strip_prefix(&world.root).ok()?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let start = parts.iter().position(|p| HOMES.iter().any(|h| p.eq_ignore_ascii_case(h)))?;
    let folders = parts.get(start + 1..parts.len().saturating_sub(1))?;
    if let Some(id) = folders.iter().rev().filter(|f| !HOMES.contains(&f.as_str())).find_map(|f| world.find(&md::plain(f))) {
        return Some(id);
    }
    let stem = crate::map::slug(&path.file_stem()?.to_string_lossy());
    titles
        .iter()
        .filter(|(slug, _)| stem == *slug || stem.strip_prefix(slug.as_str()).is_some_and(|rest| rest.starts_with('-')))
        .max_by_key(|(slug, _)| slug.len())
        .map(|t| t.1)
}
