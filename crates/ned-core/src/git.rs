//! Git through the `git` program, so worktrees, ssh remotes and the user's
//! own settings work as they do in a terminal.

use anyhow::{Result, bail};
use std::path::Path;
use std::process::Command;

pub fn run(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "core.quotepath=off"]).args(args).output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[derive(Debug, Clone)]
pub struct Commit {
    pub hash: String,
    pub when: String,
    pub subject: String,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub branch: String,
    /// Status letters and path.
    pub changes: Vec<(String, String)>,
    pub branches: Vec<String>,
}

/// Puts an alternate away. Its files leave the folder and stay in git history,
/// under a tag. Git stores them compressed, so no archive file is needed.
pub fn archive_alternate(root: &Path, folder: &str, name: &str) -> Result<String> {
    let path = format!("{folder}/{name}");
    if !root.join(&path).is_dir() {
        anyhow::bail!("there is no {path}");
    }
    if !run(root, &["status", "--porcelain", "--ignored", "--", &path])?.trim().is_empty() {
        anyhow::bail!("{path} has files that git has not saved. Commit them first.");
    }
    let tag = archive_tag(name);
    // `tag` fails if the name is taken, so an older archive is never lost.
    run(root, &["tag", &tag])?;
    std::fs::remove_dir_all(root.join(&path))?;
    Ok(tag)
}

pub fn restore_alternate(root: &Path, folder: &str, name: &str) -> Result<()> {
    let path = format!("{folder}/{name}");
    if root.join(&path).exists() {
        anyhow::bail!("{path} is there already");
    }
    run(root, &["restore", &format!("--source={}", archive_tag(name)), "--worktree", "--", &path])?;
    Ok(())
}

pub fn archived_alternates(root: &Path) -> Vec<String> {
    let tags = run(root, &["tag", "--list", "ned-alt/*"]).unwrap_or_default();
    tags.lines().filter_map(|t| t.strip_prefix("ned-alt/")).map(str::to_string).collect()
}

fn archive_tag(name: &str) -> String {
    format!("ned-alt/{}", crate::map::slug(name))
}

pub fn status(dir: &Path) -> Result<Status> {
    let branch = run(dir, &["branch", "--show-current"])?.trim().to_string();
    let changes = run(dir, &["status", "--porcelain", "--untracked-files=all", "--", "."])?
        .lines()
        .filter(|l| l.len() > 3)
        .map(|l| (l[..2].trim().to_string(), l[3..].trim_matches('"').to_string()))
        .collect();
    let branches = run(dir, &["branch", "--format=%(refname:short)"])?.lines().map(str::to_string).collect();
    Ok(Status { branch, changes, branches })
}

/// Commits that touched `path`, or the whole folder when `path` is `None`.
pub fn log(dir: &Path, path: Option<&Path>) -> Result<Vec<Commit>> {
    let format = "--format=%h%x09%cr%x09%s";
    let file = path.map(|p| p.to_string_lossy().into_owned());
    let mut args = vec!["log", "-n", "40", format];
    if let Some(file) = &file {
        args.extend(["--follow", "--", file]);
    } else {
        args.extend(["--", "."]);
    }
    Ok(run(dir, &args)?
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            Some(Commit { hash: p.next()?.into(), when: p.next()?.into(), subject: p.next()?.into() })
        })
        .collect())
}

/// A word diff of one file: since `rev`, with `[-old-]` and `{+new+}` marks.
pub fn word_diff(dir: &Path, rev: &str, path: &Path) -> Result<String> {
    let file = path.to_string_lossy();
    let out = run(dir, &["diff", "--word-diff=plain", "--no-color", "-U100000", rev, "--", &file])?;
    // Drop the diff header, and keep the text.
    Ok(out.split_once("\n@@").and_then(|(_, rest)| rest.split_once('\n')).map(|(_, body)| body.to_string()).unwrap_or_default())
}

pub fn commit_all(dir: &Path, message: &str) -> Result<()> {
    run(dir, &["add", "-A", "--", "."])?;
    run(dir, &["commit", "-m", message, "--", "."])?;
    Ok(())
}
