//! The few `ned` commands behind the world's scripts: jobs that must be
//! computed. For reading and search, agents use their own tools.

use ned_core::{Id, Kind, View, World, travel};
use serde_json::json;
use std::path::PathBuf;

const USAGE: &str = "\
ned [folder]                        open a world
ned check [--all]                   problems; --all adds what each alternate breaks
ned checkpoint [message]            commit all changes
ned travel <from> <to>              fastest trip [--by walk,boat] [--month Frost]
ned export <folder>                 write an alternate or a reader view as plain files
ned new <kind> <name>               make a note from a template
ned rename <note> <new name>        rename, and repair every link [--dry-run]
ned tag <note> +red -blue           change the tags of a note
ned alt [list|archive|restore]      put an alternate into git history, or bring it back
ned init <folder>                   make an empty world
ned formats                         the structure page, for AGENTS.md

Options: --world <folder>, --json, --alt <name>, --as-of <chapter>";

pub fn is_command(first: Option<&str>) -> bool {
    matches!(first, Some("check" | "checkpoint" | "travel" | "export" | "new" | "rename" | "tag" | "alt" | "init" | "formats" | "help" | "--help" | "-h"))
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
    let mut dry = false;
    let (mut view, mut all) = (View::default(), false);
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
    let root = root.unwrap_or_else(|| PathBuf::from("."));
    if matches!(command, "tag" | "rename" | "new") && !view.is_full_canon() {
        return Err(format!("{command} changes canon files. Run it without --alt and --as-of."));
    }
    if command == "checkpoint" {
        let message = if words.len() > 1 { words[1..].join(" ") } else { "Checkpoint".to_string() };
        let done = ned_core::git::quick_commit(&root, &message).map_err(|e| e.to_string())?;
        println!("{}", if done { "Committed all changes." } else { "Nothing to commit." });
        return Ok(0);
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
        "export" => {
            let folder = PathBuf::from(words.get(1).ok_or("a folder is missing")?);
            if view.is_full_canon() {
                return Err("export needs --alt or --as-of. Canon is the world folder itself.".into());
            }
            let count = world.export(&folder).map_err(|e| format!("{e:#}"))?;
            println!("wrote {count} files to {}", folder.display());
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
