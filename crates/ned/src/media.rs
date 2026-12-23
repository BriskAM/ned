//! Thumbnails and playback, with the tools that macOS has. Thumbnails are kept
//! outside the world, so nothing is added to it.

use crate::app::Ned;
use gpui_kit::*;
use ned_core::Media;
use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// One sound that is playing. It stops when this is dropped.
pub struct Playing {
    pub path: PathBuf,
    child: Child,
    pub since: Instant,
}

impl Drop for Playing {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn run(command: &mut Command) -> bool {
    command.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// GPUI cannot draw some very large SVG files, such as maps with pictures
/// inside. macOS draws them, once, into a PNG.
pub fn is_heavy(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) && path.metadata().is_ok_and(|m| m.len() > 1_000_000)
}

/// `size` is the longest side of the picture, or `None` for its own size.
fn make_thumb(path: &Path, media: Media, size: Option<u32>) -> Option<PathBuf> {
    let cache = PathBuf::from(std::env::var_os("HOME")?).join("Library/Caches/ned/thumbs");
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    size.hash(&mut hasher);
    path.metadata().ok()?.modified().ok()?.hash(&mut hasher);
    let folder = cache.join(format!("{:016x}", hasher.finish()));
    let out = match media {
        // Quick Look names its picture after the file.
        Media::Video => folder.join(format!("{}.png", path.file_name()?.to_string_lossy())),
        _ => folder.join("thumb.png"),
    };
    if out.is_file() {
        return Some(out);
    }
    std::fs::create_dir_all(&folder).ok()?;
    let made = match media {
        Media::Image => {
            let mut sips = Command::new("/usr/bin/sips");
            sips.args(["-s", "format", "png"]);
            if let Some(size) = size {
                sips.arg("-Z").arg(size.to_string());
            }
            run(sips.arg(path).arg("--out").arg(&out))
        }
        Media::Video => run(Command::new("/usr/bin/qlmanage").args(["-t", "-s", "480", "-o"]).arg(&folder).arg(path)),
        Media::Audio => false,
    };
    (made && out.is_file()).then_some(out)
}

impl Ned {
    /// The small picture of a file. The first call starts making it and the
    /// window draws again when it is ready.
    pub fn thumb(&self, path: &Path, media: Media, cx: &mut Context<Self>) -> Option<PathBuf> {
        if media == Media::Audio {
            return None;
        }
        // GPUI draws a small SVG well as it is.
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) && !is_heavy(path) {
            return Some(path.to_path_buf());
        }
        self.made(path, media, Some(480), cx)
    }

    /// The file to draw at full size. `None` while it is still being made.
    pub fn drawable(&self, path: &Path, cx: &mut Context<Self>) -> Option<PathBuf> {
        if is_heavy(path) { self.made(path, Media::Image, None, cx) } else { Some(path.to_path_buf()) }
    }

    fn made(&self, path: &Path, media: Media, size: Option<u32>, cx: &mut Context<Self>) -> Option<PathBuf> {
        let key = (path.to_path_buf(), size);
        if let Some(found) = self.thumbs.borrow().get(&key) {
            return found.clone();
        }
        self.thumbs.borrow_mut().insert(key.clone(), None);
        cx.spawn(async move |this, cx| {
            let from = key.0.clone();
            let made = cx.background_spawn(async move { make_thumb(&from, media, size) }).await;
            let _ = this.update(cx, |this, cx| {
                this.thumbs.borrow_mut().insert(key, made);
                cx.notify();
            });
        })
        .detach();
        None
    }

    /// Plays a sound, or stops it when it is the one playing.
    pub fn play(&mut self, path: &Path, cx: &mut Context<Self>) {
        let same = self.playing.as_ref().is_some_and(|p| p.path == path);
        self.playing = None;
        if !same {
            match Command::new("/usr/bin/afplay").arg(path).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                Ok(child) => self.playing = Some(Playing { path: path.to_path_buf(), child, since: Instant::now() }),
                Err(error) => self.git.error = Some(format!("Cannot play the sound: {error}")),
            }
            // Keep the time on screen, and notice the end.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(500)).await;
                    let going = this.update(cx, |this, cx| {
                        cx.notify();
                        if this.playing.as_mut().is_some_and(|p| p.child.try_wait().is_ok_and(|s| s.is_some())) {
                            this.playing = None;
                        }
                        this.playing.is_some()
                    });
                    if !going.unwrap_or(false) {
                        return;
                    }
                }
            })
            .detach();
        }
        cx.notify();
    }
}

/// The Quick Look window of macOS, which plays video with its controls.
pub fn quick_look(path: &Path) {
    let _ = Command::new("/usr/bin/qlmanage").arg("-p").arg(path).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

pub fn show_in_finder(path: &Path) {
    let _ = Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
}
