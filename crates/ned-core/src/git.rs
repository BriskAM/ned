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
    let tags = run(root, &["tag", "--list", "alt/*"]).unwrap_or_default();
    tags.lines().filter_map(|t| t.strip_prefix("alt/")).map(str::to_string).collect()
}

fn archive_tag(name: &str) -> String {
    format!("alt/{}", crate::map::slug(name))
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

/// Commits everything that changed. `false` when there was nothing to commit.
pub fn quick_commit(dir: &Path, message: &str) -> Result<bool> {
    if run(dir, &["status", "--porcelain", "--", "."])?.trim().is_empty() {
        return Ok(false);
    }
    commit_all(dir, message)?;
    Ok(true)
}

/// Automatic checkpoints live here, apart from branches and tags. A normal push
/// does not send them.
const CHECKPOINTS: &str = "refs/checkpoints/";
const MOST_CHECKPOINTS: usize = 100;

fn run_with_index(dir: &Path, index: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").arg("-C").arg(dir).env("GIT_INDEX_FILE", index).args(args).output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Keeps the files as they are now, without touching your branch or your
/// staged changes. `false` when git already holds this state.
pub fn snapshot(dir: &Path) -> Result<bool> {
    let git_dir = std::path::PathBuf::from(run(dir, &["rev-parse", "--absolute-git-dir"])?.trim());
    let index = git_dir.join("checkpoint-index");
    // A copy of your index, so that git does not read every file again.
    if git_dir.join("index").exists() {
        std::fs::copy(git_dir.join("index"), &index)?;
    }
    run_with_index(dir, &index, &["add", "-A", "--", "."])?;
    let tree = run_with_index(dir, &index, &["write-tree"])?.trim().to_string();
    let last = checkpoints(dir).first().map(|c| format!("{}^{{tree}}", c.hash));
    for held in last.into_iter().chain(["HEAD^{tree}".to_string()]) {
        if run(dir, &["rev-parse", &held]).is_ok_and(|t| t.trim() == tree) {
            return Ok(false);
        }
    }
    let commit = run(dir, &["commit-tree", &tree, "-m", "Automatic checkpoint"])?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
    run(dir, &["update-ref", &format!("{CHECKPOINTS}{now:024}"), commit.trim()])?;
    let refs = run(dir, &["for-each-ref", "--sort=-refname", "--format=%(refname)", CHECKPOINTS])?;
    for old in refs.lines().skip(MOST_CHECKPOINTS) {
        run(dir, &["update-ref", "-d", old])?;
    }
    Ok(true)
}

/// The automatic checkpoints, newest first.
pub fn checkpoints(dir: &Path) -> Vec<Commit> {
    let format = "--format=%(objectname:short)%09%(committerdate:relative)";
    run(dir, &["for-each-ref", "--sort=-refname", format, CHECKPOINTS])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(hash, when)| Commit { hash: hash.into(), when: when.into(), subject: "Checkpoint".into() })
        .collect()
}

/// The checkpoints that hold a different text of one file.
pub fn file_checkpoints(dir: &Path, path: &Path) -> Vec<Commit> {
    let Ok(relative) = path.strip_prefix(dir) else { return Vec::new() };
    let relative = relative.to_string_lossy();
    let mut seen = String::new();
    checkpoints(dir)
        .into_iter()
        .filter(|c| {
            let Ok(blob) = run(dir, &["rev-parse", &format!("{}:./{relative}", c.hash)]) else { return false };
            let new = blob != seen;
            seen = blob;
            new
        })
        .take(20)
        .collect()
}

/// Puts one file back as it was. The present state is kept first.
pub fn restore_file(dir: &Path, rev: &str, path: &Path) -> Result<()> {
    snapshot(dir)?;
    run(dir, &["restore", &format!("--source={rev}"), "--worktree", "--", &path.to_string_lossy()])?;
    Ok(())
}

/// Puts every file that git follows back as it was. The present state is kept
/// first, so this can be undone.
pub fn restore_all(dir: &Path, rev: &str) -> Result<()> {
    snapshot(dir)?;
    run(dir, &["restore", &format!("--source={rev}"), "--worktree", "--", "."])?;
    Ok(())
}

/// Moves to a branch, or makes it first. Git refuses when changes would be lost.
pub fn switch(dir: &Path, branch: &str, create: bool) -> Result<()> {
    let mut args = vec!["switch"];
    if create {
        args.push("-c");
    }
    args.push(branch);
    run(dir, &args).map(drop)
}

/// The working folders of the repository, with their branch.
pub fn worktrees(dir: &Path) -> Vec<(std::path::PathBuf, String)> {
    let text = run(dir, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    text.split("\n\n")
        .filter_map(|block| {
            let path = block.lines().find_map(|l| l.strip_prefix("worktree "))?;
            let branch = block.lines().find_map(|l| l.strip_prefix("branch refs/heads/")).unwrap_or("detached");
            Some((path.into(), branch.to_string()))
        })
        .collect()
}
