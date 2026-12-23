//! Writes a view as plain files, so that an agent can read an alternate or a
//! reader view with its own tools and see nothing else.

use crate::World;
use anyhow::{Context as _, Result, bail};
use std::path::Path;

impl World {
    /// Writes every note into an empty folder outside the world.
    pub fn export(&self, folder: &Path) -> Result<usize> {
        if folder.read_dir().is_ok_and(|mut d| d.next().is_some()) {
            bail!("{} is not empty", folder.display());
        }
        std::fs::create_dir_all(folder).with_context(|| folder.display().to_string())?;
        if folder.canonicalize()?.starts_with(&self.root) {
            bail!("write the view outside the world folder");
        }
        let alternates = self.root.join(&self.rules.alternates);
        for note in self.notes.iter().filter(|n| !n.generated) {
            for side in &note.companions {
                let path = folder.join(side.path.strip_prefix(&self.root).unwrap_or(&side.path));
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, &side.text).with_context(|| path.display().to_string())?;
            }
            // A note that only an alternate has goes beside the others.
            let relative = note.path.strip_prefix(&alternates).ok().map(|p| p.components().skip(1).collect()).unwrap_or_else(|| note.path.strip_prefix(&self.root).unwrap_or(&note.path).to_path_buf());
            let path = folder.join(&relative);
            let path = if note.path.starts_with(&alternates) { path.with_file_name(format!("{}.md", note.title)) } else { path };
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, &note.text).with_context(|| path.display().to_string())?;
        }
        Ok(self.notes.iter().filter(|n| !n.generated).count())
    }
}
