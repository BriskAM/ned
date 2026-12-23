//! Saved views: the filters, the grouping and the open tabs under one name.
//! They are kept in `.ned/views`, with the project.

use crate::app::Ned;
use gpui_kit::*;
use ned_core::{GroupBy, Kind};
use std::path::PathBuf;

const KINDS: [Kind; 10] = [Kind::Chapter, Kind::Person, Kind::Place, Kind::Object, Kind::Lore, Kind::Plan, Kind::Event, Kind::Map, Kind::Reference, Kind::Note];

impl Ned {
    fn view_file(&self, name: &str) -> PathBuf {
        self.world.root.join(".ned/views").join(format!("{name}.view"))
    }

    pub fn saved_views(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(self.world.root.join(".ned/views"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "view"))
            .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        out.sort();
        out
    }

    pub fn save_view(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() || name.contains('/') || name.starts_with('.') {
            return self.say(format!("{name} cannot be a view name"), cx);
        }
        let mut out = String::new();
        if let Some(kind) = self.filter {
            out.push_str(&format!("only\t{}\n", kind.title()));
        }
        if let Some(tag) = &self.tag_filter {
            out.push_str(&format!("tag\t{tag}\n"));
        }
        let group = match &self.group_by {
            GroupBy::Kind => "kind",
            GroupBy::Tag => "tag",
            GroupBy::Family => "family",
            GroupBy::Field(field) => field,
        };
        out.push_str(&format!("group\t{group}\n"));
        for (kind, chosen) in &self.facets {
            for (facet, value) in chosen {
                out.push_str(&format!("facet\t{}\t{facet}\t{value}\n", kind.title()));
            }
        }
        out.push_str("---\n");
        out.push_str(&self.session_text());
        let file = self.view_file(name);
        let done = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, out));
        match done {
            Ok(()) => self.say(format!("Saved the view {name}."), cx),
            Err(error) => self.say(format!("Cannot save the view: {error}"), cx),
        }
    }

    pub fn open_view_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(text) = std::fs::read_to_string(self.view_file(name)) else { return self.say("That view is gone.", cx) };
        // Unsaved text is settled first, because its tab may close.
        self.settle(self.unsaved(), window, cx, move |this, window, cx| {
            let (filters, session) = text.split_once("---\n").unwrap_or((&text, ""));
            let kind = |title: &str| KINDS.into_iter().find(|k| k.title() == title);
            this.filter = None;
            this.tag_filter = None;
            this.facets.clear();
            this.group_by = GroupBy::Kind;
            for line in filters.lines() {
                match line.split('\t').collect::<Vec<_>>()[..] {
                    ["only", title] => this.filter = kind(title),
                    ["tag", tag] => this.tag_filter = Some(tag.into()),
                    ["group", by] => this.group_by = GroupBy::parse(by),
                    ["facet", title, facet, value] => {
                        if let Some(kind) = kind(title) {
                            this.facets.entry(kind).or_default().insert((facet.into(), value.into()));
                        }
                    }
                    _ => {}
                }
            }
            this.show_files = false;
            this.apply_session(session, window, cx);
        });
    }

    pub fn delete_view(&mut self, name: &str, cx: &mut Context<Self>) {
        match std::fs::remove_file(self.view_file(name)) {
            Ok(()) => self.say(format!("Deleted the view {name}."), cx),
            Err(error) => self.say(format!("Cannot delete the view: {error}"), cx),
        }
    }
}
