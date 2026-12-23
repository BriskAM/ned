//! The right panel: Links or Git, for the focused file or the whole project.

use super::web::OnDot;
use super::{button, caption, chip, graph, icon, panel_tab, row};
use crate::app::{Ned, RightMode, Scope};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Check, Id, Kind};

/// A panel list longer than this is not read, and costs time on each frame.
const MOST_ROWS: usize = 50;

/// A click on a dot opens its note. ⌘ click opens it in a popup.
fn open_dot() -> OnDot {
    std::rc::Rc::new(|this, id, event, _, cx| if event.modifiers().platform { this.open_popup(id, cx) } else { this.open(id, cx) })
}

/// A `git diff --word-diff=plain` text, with old words struck and new words green.
pub fn diff_text(text: &str, p: Palette) -> Div {
    let mut block = div().flex().flex_col().gap_0p5();
    if text.trim().is_empty() {
        return block.child(div().text_color(p.muted).child("No changes."));
    }
    for line in text.lines() {
        let mut shown = String::new();
        let mut marks = Vec::new();
        let mut rest = line;
        loop {
            let next = [("[-", "-]", false), ("{+", "+}", true)]
                .into_iter()
                .filter_map(|(open, close, added)| rest.find(open).map(|i| (i, close, added)))
                .min_by_key(|x| x.0);
            let Some((start, close, added)) = next else { break };
            let Some(length) = rest[start + 2..].find(close) else { break };
            shown.push_str(&rest[..start]);
            let from = shown.len();
            shown.push_str(&rest[start + 2..start + 2 + length]);
            let color = if added { p.green } else { p.red };
            let style = HighlightStyle {
                color: Some(color),
                background_color: Some(color.opacity(0.15)),
                strikethrough: (!added).then(|| StrikethroughStyle { thickness: px(1.), color: Some(color) }),
                ..Default::default()
            };
            marks.push((from..shown.len(), style));
            rest = &rest[start + 4 + length..];
        }
        shown.push_str(rest);
        if shown.is_empty() {
            block = block.child(div().h(rems(10./14.)));
        } else {
            block = block.child(div().child(StyledText::new(shown).with_highlights(marks)));
        }
    }
    block
}

impl Ned {
    pub(super) fn right(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        // Two equal tabs, then the scope on its own line.
        let mut head = div().flex().flex_none().h(rems(super::HEAD)).text_sm();
        for (mode, label) in [(RightMode::Links, "Links"), (RightMode::Git, "Changes"), (RightMode::History, "History")] {
            // The open tab is one with the panel under it. The others are darker.
            let on = self.right_mode == mode;
            let tab = panel_tab(label, label, on, p).flex_1().bg(if on { p.panel } else { p.editor });
            let tab = match mode {
                RightMode::Links => super::hint_key(tab, "Links and graph", crate::ShowLinks),
                RightMode::Git => super::hint_key(tab, "Git changes", crate::ShowChanges),
                RightMode::History => super::hint_key(tab, "History and checkpoints", crate::ShowHistory),
            };
            head = head.child(tab.on_click(cx.listener(move |this, _, _, cx| {
                this.right_mode = mode;
                this.refresh_git(cx);
                cx.notify();
            })));
        }
        let mut scopes = div().flex().flex_none().items_center().gap_0p5().h(rems(super::HEAD)).px_1p5().text_sm().border_b_1().border_color(p.border);
        for (scope, label) in [(Scope::File, "This file"), (Scope::Project, "Project")] {
            scopes = scopes.child(chip(label, self.scope == scope, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.scope = scope;
                cx.notify();
            })));
        }

        let body = div().id("right-body").flex_1().min_h_0().flex().flex_col().overflow_y_scroll().p_1().pb_4();
        let body = match (self.right_mode, self.scope) {
            (RightMode::Links, Scope::File) => self.links_file(body, p, cx),
            (RightMode::Links, Scope::Project) => self.links_project(body, p, cx),
            (RightMode::Git, Scope::File) => self.git_file(body, p),
            (RightMode::Git, Scope::Project) => self.git_project(body, p, cx),
            (RightMode::History, scope) => self.git_history(scope, body, p, cx),
        };
        div().size_full().flex().flex_col().bg(p.panel).text_size(rems(13./14.)).child(head).child(scopes).child(body).children((self.right_mode == RightMode::Git).then(|| self.commit_foot(p, cx)))
    }

    fn note_row(&self, key: (&'static str, usize), id: Id, detail: String, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let note = self.world.note(id);
        let detail = detail.replace('*', "");
        row(key, p)
            .child(self.note_icon(id, p.muted, p))
            .child(div().flex_1().min_w_0().truncate().child(note.title.clone()))
            .child(div().flex_none().max_w(relative(0.5)).truncate().text_sm().text_color(p.muted).child(detail))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.modifiers().platform { this.open_popup(id, cx) } else { this.open(id, cx) }
            }))
    }

    fn check_rows(&self, body: Stateful<Div>, checks: Vec<Check>, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut body = body.child(caption("Checks", p));
        if checks.is_empty() {
            return body.child(div().px_2().text_color(p.muted).child("No problems"));
        }
        for (i, check) in checks.into_iter().enumerate() {
            let note = check.note;
            body = body.child(
                div()
                    .id(("check", i))
                    .flex_none()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hover))
                    .child(div().flex().items_center().gap_1p5().text_color(p.yellow).child(icon(IconName::TriangleAlert, p.yellow)).child(check.title))
                    .child(div().text_sm().text_color(p.muted).child(check.detail))
                    .on_click(cx.listener(move |this, _, _, cx| this.open(note, cx))),
            );
        }
        body
    }

    fn links_file(&self, body: Stateful<Div>, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(id) = self.current() else {
            return body.child(caption("Open a note to see its links", p));
        };
        let mut body = match graph::local(&self.world, id, p) {
            Some(web) => body.child(div().flex_none().h(rems(20.)).child(self.web(web, open_dot(), p, cx))),
            None => body.child(div().px_2().py_1().flex().items_center().gap_1p5().text_color(p.muted).child(icon(IconName::Network, p.muted)).child("No links yet")),
        };
        let residents = self.world.residents(id);
        if !residents.is_empty() {
            body = body.child(caption("People here", p));
            for (i, r) in residents.iter().take(MOST_ROWS).enumerate() {
                body = body.child(self.note_row(("resident", i), r.person, r.how.clone(), p, cx));
            }
        }
        body = body.child(caption("Links", p));
        let links = self.world.neighbors(id).into_iter().filter(|e| !matches!(self.world.note(e.to).kind, Kind::Reference | Kind::Chapter) && !residents.iter().any(|r| r.person == e.to));
        let links: Vec<_> = links.collect();
        let more = links.len().saturating_sub(MOST_ROWS);
        for (i, edge) in links.into_iter().take(MOST_ROWS).enumerate() {
            let label = if edge.label == "link" || edge.label == "named" { String::new() } else { edge.label };
            body = body.child(self.note_row(("neighbor", i), edge.to, label, p, cx));
        }
        if more > 0 {
            body = body.child(div().flex_none().px_2().text_sm().text_color(p.muted).child(format!("and {more} more")));
        }
        let seen = self.world.seen_in(id);
        if !seen.is_empty() {
            body = body.child(caption("Seen in", p));
            for (i, &chapter) in seen.iter().take(MOST_ROWS).enumerate() {
                let count = self.world.mentions[chapter].iter().filter(|m| m.candidates.first() == Some(&id)).count();
                body = body.child(self.note_row(("seen", i), chapter, format!("{count}×"), p, cx));
            }
        }
        let checks = self.world.checks.iter().filter(|c| c.note == id).cloned().collect();
        self.check_rows(body, checks, p, cx)
    }

    fn links_project(&self, body: Stateful<Div>, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let web = graph::whole(&self.world, &self.layout, self.current(), p);
        let body = body.child(div().flex_none().h(rems(34.)).child(self.web(web, open_dot(), p, cx)));
        self.check_rows(body, self.world.checks.iter().take(100).cloned().collect(), p, cx)
    }

    fn git_error(&self, body: Stateful<Div>, p: Palette) -> Stateful<Div> {
        match self.git_note.as_ref().or(self.git.error.as_ref()) {
            Some(error) => body.child(div().px_2().py_1().text_sm().text_color(p.red).child(error.clone())),
            None => body,
        }
    }

    fn git_file(&self, body: Stateful<Div>, p: Palette) -> Stateful<Div> {
        let Some(path) = self.current_file() else {
            return body.child(caption("Open a file to see its history", p));
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let body = self.git_error(body, p).child(caption(name, p)).child(div().flex_none().px_2().child(diff_text(&self.git.file_diff, p)));
        body
    }

    fn git_project(&self, body: Stateful<Div>, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let status = &self.git.status;
        let mut body = self.git_error(body, p).child(caption(format!("Changes on {}", status.branch), p));
        if status.changes.is_empty() {
            body = body.child(div().px_2().text_color(p.muted).child("Nothing to commit"));
        }
        for (i, (code, path)) in status.changes.iter().enumerate() {
            // Paths from git start at the top of the repository.
            let found = self.world.notes.iter().find(|n| n.path.ends_with(path)).map(|n| n.path.clone()).or_else(|| Some(self.world.root.join(path)).filter(|p| p.is_file()));
            let color = if code.contains('?') || code.contains('A') { p.green } else if code.contains('D') { p.red } else { p.yellow };
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            let folder = path.rsplit_once('/').map_or("", |f| f.0).to_string();
            let staged = status.staged.contains(path);
            // Partly staged files have both letters.
            let part = !staged && code.len() == 2 && code != "??";
            let target = path.clone();
            let tick = div()
                .id(("stage", i))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(rems(14./14.))
                .rounded_xs()
                .border_1()
                .border_color(if staged { p.accent } else { p.border })
                .when(staged, |d| d.child(icon(IconName::Check, p.accent)))
                .when(part, |d| d.child(icon(IconName::Minus, p.muted)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.stage(&target, !staged, cx);
                }));
            body = body.child(
                row(("change", i), p)
                    .child(div().w(rems(18./14.)).text_color(color).child(code.replace("??", "U")))
                    .child(div().flex_none().max_w(relative(0.7)).truncate().child(name))
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(p.muted).child(folder))
                    .child(super::hint(tick, if staged { "Unstage" } else { "Stage" }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(path) = &found {
                            this.open_diff(path.clone(), "HEAD".into(), cx);
                        }
                    })),
            );
        }
        body
    }

    /// The branch, the message box and the last commit, pinned to the bottom.
    fn commit_foot(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let last = self.git.log.first().map(|c| c.subject.clone()).unwrap_or_default();
        let status = &self.git.status;
        let commit = if status.staged.is_empty() { "Commit All" } else { "Commit Staged" };
        let push = if self.pushing {
            "Pushing…".to_string()
        } else {
            match status.ahead {
                Some(0) | None => "Push".to_string(),
                Some(n) => format!("Push ↑{n}"),
            }
        };
        let mut branch = div().flex().items_center().gap_1().h(rems(super::HEAD)).px_2().text_sm()
            .child(icon(IconName::GitBranch, p.muted))
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(status.branch.clone()));
        if !status.changes.is_empty() {
            branch = branch.child(super::hint(button("stash", p), "Put the changes aside").child("Stash").on_click(cx.listener(|this, _, _, cx| this.stash(false, cx))));
        }
        if status.stashes > 0 {
            branch = branch.child(super::hint(button("pop", p), "Bring back the last stash").child("Pop").on_click(cx.listener(|this, _, _, cx| this.stash(true, cx))));
        }
        branch = branch.child(super::hint(button("push", p), "Send the commits to the remote").child(push).on_click(cx.listener(|this, _, _, cx| this.push(cx))));
        div()
            .flex()
            .flex_none()
            .flex_col()
            .border_t_1()
            .border_color(p.border)
            .child(branch)
            .child(
                div().flex().flex_col().bg(p.editor).border_t_1().border_color(p.border)
                    .child(div().px_1().pt_1().min_h(rems(64./13.)).child(Input::new(&self.commit_message).appearance(false)))
                    .child(div().flex().justify_end().px_1p5().pb_1p5().child(super::hint(button("commit", p), "Enter in the message box does this too").child(commit).on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))))),
            )
            .child(div().h(rems(super::HEAD)).flex().items_center().px_2().border_t_1().border_color(p.border).text_sm().text_color(p.muted).child(div().min_w_0().truncate().child(last)))
    }

    fn git_history(&self, scope: Scope, body: Stateful<Div>, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut body = self.git_error(body, p);
        let file = scope == Scope::File;
        let log = if file { &self.git.file_log } else { &self.git.log };
        for (i, commit) in log.iter().enumerate() {
            let rev = commit.hash.clone();
            let path = self.current_file().filter(|_| file);
            body = body.child(
                row(("commit-row", i), p)
                    .child(icon(IconName::GitCommitHorizontal, p.muted))
                    .child(div().flex_1().min_w_0().truncate().child(commit.subject.clone()))
                    .child(div().flex_none().text_sm().text_color(p.muted).child(commit.when.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        match &path {
                            Some(path) => this.open_diff(path.clone(), rev.clone(), cx),
                            // The git graph shows the files of a commit.
                            None => this.pick_commit(rev.clone(), window, cx),
                        }
                    })),
            );
        }
        let held = if file { &self.git.file_checkpoints } else { &self.git.checkpoints };
        if !held.is_empty() {
            body = body.child(caption(if file { "Checkpoints of this file" } else { "Checkpoints. Click to go back" }, p));
            for (i, held) in held.iter().enumerate() {
                let (rev, when) = (held.hash.clone(), held.when.clone());
                let path = self.current_file().filter(|_| file);
                body = body.child(
                    row(("checkpoint", i), p)
                        .child(icon(IconName::RotateCcwClock, p.muted))
                        .child(div().flex_1().child(held.when.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| match &path {
                            Some(path) => this.open_diff(path.clone(), rev.clone(), cx),
                            None => this.restore_all(rev.clone(), when.clone(), window, cx),
                        })),
                );
            }
        }
        body
    }
}
