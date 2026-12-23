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
