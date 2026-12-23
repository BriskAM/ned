//! The `ned` commands that an agent uses. They answer from the same code as
//! the app, and never change a note.

use ned_core::{GroupBy, Id, Kind, View, World, travel};
use serde_json::json;
use std::path::PathBuf;

const USAGE: &str = "\
ned [folder]                        open a world
ned check                           list problems
      [--all]                       canon, then what each alternate adds
ned find <text>                     search names
ned brief <note>                    a note in a few lines (start here)
ned get <address>                   Name, Name#Section or Name.Field
ned grep <text> [--limit 20]        lines with the text, with their address
ned pack <chapter>                  short facts on all that a chapter touches
ned path <note> <note>              how two notes are linked
ned show <note>                     one note: kind, names, facts
ned links <note>                    links in and out, with reasons
ned names <chapter>                 names found in a note
ned travel <from> <to>              fastest trip
      [--by walk,boat] [--month Frost]
ned list                            notes, filtered and grouped
      [--kind person] [--tag suspect] [--group tag|family|home|<field>]
ned who <place>                     who lives, lodges or works there
ned tags                            tags, colours and counts
ned tag <note> +red -blue           change the tags of a note
ned new <kind> <name>               make a note from a template
ned rename <note> <new name>        rename, and repair every link [--dry-run]
ned context <note>                  all facts of one note, for an agent
ned init <folder>                   make an empty world
ned alt [list]                      alternates in use and archived
ned alt archive|restore <name>      put one away into git history, or bring it back
ned formats                         the file formats, for AGENTS.md

Options for all commands: --world <folder>, --json
      --alt <name>      read an alternate timeline
      --as-of <chapter> only what the reader has seen by then
Only tag, rename, new and init write files.";

pub fn is_command(first: Option<&str>) -> bool {
    matches!(first, Some("check" | "find" | "show" | "links" | "names" | "travel" | "list" | "who" | "tags" | "tag" | "new" | "rename" | "brief" | "get" | "grep" | "pack" | "path" | "alt" | "context" | "init" | "formats" | "help" | "--help" | "-h"))
}

pub fn run(args: &[String]) -> i32 {
    match command(args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("ned: {message}");
            2
        }
    }
}

fn command(args: &[String]) -> Result<i32, String> {
    let mut words = Vec::new();
    let (mut root, mut by, mut month, mut as_json) = (None, Vec::new(), None, false);
    let (mut kind, mut tag, mut group, mut dry) = (None, None, None, false);
    let (mut view, mut all, mut limit) = (View::default(), false, 20usize);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--world" => root = Some(PathBuf::from(value()?)),
            "--by" => by = value()?.split(',').map(str::to_string).collect(),
            "--month" => month = Some(value()?),
            "--json" => as_json = true,
            "--dry-run" => dry = true,
            "--alt" => view.alternate = Some(value()?),
            "--as-of" => view.as_of = Some(value()?),
            "--all" => all = true,
            "--limit" => limit = value()?.parse().map_err(|_| "--limit needs a number".to_string())?,
            "--kind" => kind = Some(value()?),
            "--tag" => tag = Some(value()?.to_lowercase()),
            "--group" => group = Some(value()?),
            _ => words.push(arg.clone()),
        }
    }
    let command = words.first().map_or("help", String::as_str);
    if matches!(command, "help" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(0);
    }
    match command {
        "formats" => {
            print!("{}", crate::scaffold::FORMATS);
            return Ok(0);
        }
        "init" => {
            let folder = PathBuf::from(words.get(1).ok_or("a folder is missing")?);
            for path in crate::scaffold::init(&folder)? {
                println!("made {}", path.display());
            }
            return Ok(0);
        }
        _ => {}
    }
    let root = root.or_else(|| std::env::var_os("NED_WORLD").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
    if matches!(command, "tag" | "rename" | "new") && !view.is_full_canon() {
        return Err(format!("{command} changes canon files. Run it without --alt and --as-of."));
    }
    let world = World::open_view(&root, &view).map_err(|e| format!("{e:#}"))?;
    let title = |id: Id| world.note(id).title.clone();
    let find = |i: usize| -> Result<Id, String> {
        let name = words.get(i).ok_or("a name is missing")?;
        world.find(name).ok_or(format!("no note named {name}"))
    };

    match command {
        "check" if all => {
            let mut found = world.checks.len();
            println!("canon: {found} problem(s)");
            for c in &world.checks {
                println!("  {}: {}", c.title, c.detail);
            }
            let canon: std::collections::HashSet<&str> = world.checks.iter().map(|c| c.detail.as_str()).collect();
            for name in &world.alternates {
                let alt = World::open_view(&world.root, &View { alternate: Some(name.clone()), as_of: None }).map_err(|e| format!("{e:#}"))?;
                let new: Vec<_> = alt.checks.iter().filter(|c| !canon.contains(c.detail.as_str())).collect();
                found += new.len();
                println!("{name}: {} new problem(s)", new.len());
                for c in new {
                    println!("  {}: {}", c.title, c.detail);
                }
            }
            Ok(i32::from(found > 0))
        }
        "check" => {
            let checks = &world.checks;
            if as_json {
                let list: Vec<_> = checks.iter().map(|c| json!({"check": c.title, "detail": c.detail, "file": world.note(c.note).path})).collect();
                println!("{}", json!(list));
            } else if checks.is_empty() {
                println!("No problems.");
            } else {
                for c in checks {
                    println!("{}: {}", c.title, c.detail);
                }
            }
            Ok(i32::from(!checks.is_empty()))
        }
        "find" => {
            let text = words.get(1).ok_or("text is missing")?.to_lowercase();
            for note in &world.notes {
                if note.title.to_lowercase().contains(&text) || note.aliases.iter().any(|a| a.to_lowercase().contains(&text)) {
                    println!("{}\t{}\t{}", note.title, note.kind.title(), note.path.display());
                }
            }
            Ok(0)
        }
        "show" => {
            let note = world.note(find(1)?);
            println!("{} ({})\n{}", note.title, note.kind.title(), note.path.display());
            for f in &note.parsed.fields {
                println!("{}: {}  [line {}]", f.key, ned_core::md::plain(&f.value), f.line);
            }
            for h in note.parsed.headings.iter().filter(|h| h.level > 1) {
                println!("## {}  [line {}]", h.text, h.line);
            }
            Ok(0)
        }
        "links" => {
            let id = find(1)?;
            for e in world.links_from(id) {
                println!("out\t{}\t{}", e.label, title(e.to));
            }
            for e in world.links_to(id) {
                println!("in\t{}\t{}", e.label, title(e.to));
            }
            Ok(0)
        }
        "names" => {
            let id = find(1)?;
            let text = &world.note(id).text;
            for m in &world.mentions[id] {
                let line = text[..m.range.start].matches('\n').count() + 1;
                let names: Vec<_> = m.candidates.iter().map(|c| title(*c)).collect();
                println!("{line}\t{}\t{}\t{}", &text[m.range.clone()], names.join(" | "), m.reason.unwrap_or(""));
            }
            Ok(0)
        }
        "travel" => {
            let (from, to) = (find(1)?, find(2)?);
            let Some(trip) = travel::fastest(&world, from, to, &by, month.as_deref()) else {
                println!("No route in your data.");
                return Ok(1);
            };
            if as_json {
                let legs: Vec<_> = trip.legs.iter().map(|l| json!({"from": title(l.from), "to": title(l.to), "mode": l.mode, "km": l.km, "hours": l.hours})).collect();
                println!("{}", json!({"hours": trip.hours, "days": trip.days, "legs": legs}));
            } else {
                for l in &trip.legs {
                    println!("{} → {}  {}  {} km  {:.2} h", title(l.from), title(l.to), l.mode, l.km, l.hours);
                }
                println!("Total {:.2} h, {} day(s)", trip.hours, trip.days);
            }
            Ok(0)
        }
        "alt" => {
            let folder = &world.rules.alternates;
            let name = words.get(2..).map(|w| w.join(" ")).filter(|n| !n.is_empty());
            match (words.get(1).map(String::as_str), name) {
                (None | Some("list"), _) => {
                    for name in &world.alternates {
                        println!("in use\t{name}");
                    }
                    for name in ned_core::git::archived_alternates(&world.root) {
                        if !world.alternates.iter().any(|a| ned_core::map::slug(a) == name) {
                            println!("archived\t{name}");
                        }
                    }
                }
                (Some("archive"), Some(name)) => {
                    let tag = ned_core::git::archive_alternate(&world.root, folder, &name).map_err(|e| format!("{e:#}"))?;
                    println!("Archived {name} as the git tag {tag}. Commit the removal when you are ready.");
                    println!("The tag must go to your other machine too: git push <remote> {tag}");
                }
                (Some("restore"), Some(name)) => {
                    ned_core::git::restore_alternate(&world.root, folder, &name).map_err(|e| format!("{e:#}"))?;
                    println!("Restored {name}.");
                }
                _ => return Err("use: ned alt [list | archive <name> | restore <name>]".into()),
            }
            Ok(0)
        }
        "brief" => {
            print!("{}", world.brief(find(1)?));
            Ok(0)
        }
        "get" => {
            let address = words[1..].join(" ");
            if address.is_empty() {
                return Err("an address is missing".into());
            }
            println!("{}", world.get(&address).map_err(|e| e.to_string())?);
            Ok(0)
        }
        "grep" => {
            let text = words[1..].join(" ");
            if text.is_empty() {
                return Err("text is missing".into());
            }
            let (lines, total) = world.grep(&text, limit);
            for line in &lines {
                println!("{line}");
            }
            if total > lines.len() {
                println!("+{} more lines (raise --limit)", total - lines.len());
            }
            Ok(i32::from(total == 0))
        }
        "pack" => {
            print!("{}", world.pack(find(1)?));
            Ok(0)
        }
        "path" => {
            let (from, to) = (find(1)?, find(2)?);
            match world.connection(from, to) {
                Some(chain) => {
                    let mut line = title(from);
                    for (id, why) in chain {
                        line.push_str(&format!(" -[{why}]- {}", title(id)));
                    }
                    println!("{line}");
                    Ok(0)
                }
                None => {
                    println!("No chain of links joins them.");
                    Ok(1)
                }
            }
        }
        "tags" => {
            for (name, count) in world.all_tags() {
                println!("{name}\t{}\t{count}", world.tag_colour(&name));
            }
            Ok(0)
        }
        "tag" => {
            let id = find(1)?;
            if words.len() < 3 {
                return Err("give +tag or -tag".into());
            }
            let mut tags = world.note(id).tags.clone();
            for change in &words[2..] {
                if let Some(add) = change.strip_prefix('+') {
                    tags.extend(ned_core::tags_in(add).into_iter().filter(|t| !tags.contains(t)).collect::<Vec<_>>());
                } else if let Some(remove) = change.strip_prefix('-') {
                    tags.retain(|t| !t.eq_ignore_ascii_case(remove));
                } else {
                    return Err(format!("{change} must start with + or -"));
                }
            }
            world.set_tags(id, &tags).map_err(|e| e.to_string())?;
            println!("{}: {}", title(id), tags.join(", "));
            Ok(0)
        }
        "who" => {
            let place = find(1)?;
            let residents = world.residents(place);
            if as_json {
                let list: Vec<_> = residents.iter().map(|r| json!({"person": title(r.person), "how": r.how, "at": title(r.at)})).collect();
                println!("{}", json!(list));
            } else {
                for r in residents {
                    println!("{}\t{}\t{}", title(r.person), r.how, title(r.at));
                }
            }
            Ok(0)
        }
        "list" => {
            let kind = kind.map(|k| kind_named(&k).ok_or(format!("unknown kind {k}"))).transpose()?;
            let ids: Vec<Id> = world
                .notes
                .iter()
                .filter(|n| kind.is_none_or(|k| n.kind == k))
                .filter(|n| tag.as_ref().is_none_or(|t| n.tags.contains(t)))
                .map(|n| n.id)
                .collect();
            let by = GroupBy::parse(group.as_deref().unwrap_or("kind"));
            let groups = world.group(&ids, &by);
            if as_json {
                let list: Vec<_> = groups.iter().map(|(name, ids)| json!({"group": name, "notes": ids.iter().map(|&i| title(i)).collect::<Vec<_>>()})).collect();
                println!("{}", json!(list));
            } else {
                for (name, ids) in groups {
                    println!("{name}");
                    for id in ids {
                        println!("  {}", title(id));
                    }
                }
            }
            Ok(0)
        }
        "rename" => {
            let id = find(1)?;
            let name = words.get(2..).map(|w| w.join(" ")).filter(|n| !n.is_empty()).ok_or("a new name is missing")?;
            let plan = world.plan_rename(id, &name).map_err(|e| format!("{e:#}"))?;
            println!("{} {} → {}", if dry { "would rename" } else { "rename" }, plan.from.display(), plan.to.display());
            for (path, _) in &plan.writes {
                println!("{} {}", if dry { "would change" } else { "change" }, path.display());
            }
            for (path, line) in &plan.plain {
                println!("check by hand {}:{line}", path.display());
            }
            if !dry {
                plan.apply().map_err(|e| format!("{e:#}"))?;
            }
            Ok(0)
        }
        "context" => {
            let id = find(1)?;
            let note = world.note(id);
            let edges = |list: &[ned_core::Edge]| list.iter().map(|e| json!({"note": title(e.to), "as": e.label})).collect::<Vec<_>>();
            let value = json!({
                "name": note.title,
                "kind": note.kind.title(),
                "file": note.path.strip_prefix(&world.root).unwrap_or(&note.path),
                "other_names": note.aliases,
                "tags": note.tags,
                "facts": note.parsed.fields.iter().map(|f| json!({"key": f.key, "value": ned_core::md::plain(&f.value), "line": f.line})).collect::<Vec<_>>(),
                "headings": note.parsed.headings.iter().map(|h| json!({"text": h.text, "line": h.line})).collect::<Vec<_>>(),
                "links_out": edges(world.links_from(id)),
                "links_in": edges(world.links_to(id)),
                "people_here": world.residents(id).iter().map(|r| json!({"person": title(r.person), "how": r.how, "at": title(r.at)})).collect::<Vec<_>>(),
                "seen_in": world.seen_in(id).iter().map(|&c| title(c)).collect::<Vec<_>>(),
                "checks": world.checks.iter().filter(|c| c.note == id).map(|c| &c.detail).collect::<Vec<_>>(),
            });
            println!("{value}");
            Ok(0)
        }
        "new" => {
            let kind = words.get(1).and_then(|k| kind_named(k)).ok_or("give a kind: person, place, object, lore or plan")?;
            let name = words.get(2..).map(|w| w.join(" ")).filter(|n| !n.is_empty()).ok_or("a name is missing")?;
            if let Some(id) = world.find(&name) {
                return Err(format!("{name} is already {}", world.note(id).path.display()));
            }
            println!("made {}", crate::scaffold::new_note(&world.root, kind, &name)?.display());
            Ok(0)
        }
        _ => Err(format!("unknown command {command}\n{USAGE}")),
    }
}

fn kind_named(text: &str) -> Option<Kind> {
    Some(match text.to_lowercase().trim_end_matches('s') {
        "person" | "people" | "character" => Kind::Person,
        "place" | "location" => Kind::Place,
        "object" | "item" => Kind::Object,
        "lore" => Kind::Lore,
        "plan" | "arc" => Kind::Plan,
        "chapter" => Kind::Chapter,
        "map" => Kind::Map,
        _ => return None,
    })
}
