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
    /// Changed paths that are wholly in the next commit.
    pub staged: Vec<String>,
    /// Commits that the upstream does not have. `None` when there is no upstream.
    pub ahead: Option<usize>,
    pub stashes: usize,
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
    let text = run(dir, &["status", "--porcelain", "--untracked-files=all", "--", "."])?;
    let lines = || text.lines().filter(|l| l.len() > 3);
    let path = |l: &str| l[3..].trim_matches('"').to_string();
    let changes = lines().map(|l| (l[..2].trim().to_string(), path(l))).collect();
    // The first letter is what is staged, the second what is not.
    let staged = lines().filter(|l| !l.starts_with([' ', '?']) && l.as_bytes()[1] == b' ').map(path).collect();
    let ahead = run(dir, &["rev-list", "--count", "@{upstream}..HEAD"]).ok().and_then(|n| n.trim().parse().ok());
    let stashes = run(dir, &["stash", "list"]).map_or(0, |s| s.lines().count());
    let branches = run(dir, &["branch", "--format=%(refname:short)"])?.lines().map(str::to_string).collect();
    Ok(Status { branch, changes, branches, staged, ahead, stashes })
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

/// One commit of the graph.
#[derive(Debug, Clone)]
pub struct Node {
    pub hash: String,
    pub parents: Vec<String>,
    /// Branches and tags that point here.
    pub refs: Vec<String>,
    pub author: String,
    pub when: String,
    pub subject: String,
}

/// The commits of every branch and tag, children before parents. Stashes and
/// automatic checkpoints are left out.
pub fn graph(dir: &Path, most: usize) -> Result<Vec<Node>> {
    let count = most.to_string();
    let format = "--format=%h%x09%p%x09%D%x09%an%x09%cr%x09%s";
    let text = run(dir, &["log", "--date-order", "-n", &count, format, "HEAD", "--branches", "--remotes", "--tags"])?;
    Ok(text
        .lines()
        .filter_map(|l| {
            let mut p = l.splitn(6, '\t');
            Some(Node {
                hash: p.next()?.into(),
                parents: p.next()?.split_whitespace().map(str::to_string).collect(),
                refs: p.next()?.split(", ").filter(|r| !r.is_empty()).map(|r| r.trim_start_matches("HEAD -> ").to_string()).collect(),
                author: p.next()?.into(),
                when: p.next()?.into(),
                subject: p.next()?.into(),
            })
        })
        .collect())
}

/// The files that a commit changed.
pub fn commit_files(dir: &Path, rev: &str) -> Vec<String> {
    run(dir, &["show", "--name-only", "--format=", "-m", "--first-parent", rev]).map(|t| t.lines().filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default()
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

/// Puts one changed file in the next commit, or takes it out. `path` is as
/// `status` gives it, from the top of the repository.
pub fn stage(dir: &Path, path: &str, on: bool) -> Result<()> {
    // A rename reads `old -> new`, and both sides move together.
    let paths: Vec<String> = path.split(" -> ").map(|p| format!(":(top,literal){}", p.trim_matches('"'))).collect();
    let mut args = if on {
        vec!["add", "-A", "--"]
    } else if run(dir, &["rev-parse", "--verify", "HEAD"]).is_ok() {
        vec!["restore", "--staged", "--"]
    } else {
        vec!["rm", "--cached", "-q", "--"]
    };
    args.extend(paths.iter().map(String::as_str));
    run(dir, &args).map(drop)
}

/// Commits only what is staged.
pub fn commit_staged(dir: &Path, message: &str) -> Result<()> {
    let all = run(dir, &["diff", "--cached", "--name-only"])?;
    let here = run(dir, &["diff", "--cached", "--name-only", "--relative"])?;
    if all.lines().count() != here.lines().count() {
        bail!("files outside this folder are staged too. Commit them in the terminal.");
    }
    run(dir, &["commit", "-m", message]).map(drop)
}

/// Sends the branch to its upstream, or to `origin` the first time. It never
/// waits for a password, since no one could type it.
pub fn push(dir: &Path) -> Result<()> {
    let args: &[&str] = if run(dir, &["rev-parse", "--abbrev-ref", "@{upstream}"]).is_ok() { &["push"] } else { &["push", "-u", "origin", "HEAD"] };
    let out = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_TERMINAL_PROMPT", "0").stdin(std::process::Stdio::null()).output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

/// Puts the changes in this folder aside, new files too.
pub fn stash(dir: &Path) -> Result<()> {
    run(dir, &["stash", "push", "--include-untracked", "--", "."]).map(drop)
}

/// Brings back the last changes that were put aside.
pub fn stash_pop(dir: &Path) -> Result<()> {
    run(dir, &["stash", "pop"]).map(drop)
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
