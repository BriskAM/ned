//! The `ned` commands that an agent uses. They answer from the same code as
//! the app, and never change a note.

use ned_core::{Id, World, travel};
use serde_json::json;
use std::path::PathBuf;

const USAGE: &str = "\
ned [folder]                        open a world
ned check                           list problems
ned find <text>                     search names
ned show <note>                     one note: kind, names, facts
ned links <note>                    links in and out, with reasons
ned names <chapter>                 names found in a note
ned travel <from> <to>              fastest trip
      [--by walk,boat] [--month Frost]

Options for all commands: --world <folder>, --json";

pub fn is_command(first: Option<&str>) -> bool {
    matches!(first, Some("check" | "find" | "show" | "links" | "names" | "travel" | "help" | "--help" | "-h"))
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
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--world" => root = Some(PathBuf::from(value()?)),
            "--by" => by = value()?.split(',').map(str::to_string).collect(),
            "--month" => month = Some(value()?),
            "--json" => as_json = true,
            _ => words.push(arg.clone()),
        }
    }
    let command = words.first().map_or("help", String::as_str);
    if matches!(command, "help" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(0);
    }
    let root = root.or_else(|| std::env::var_os("NED_WORLD").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
    let world = World::open(&root).map_err(|e| format!("{e:#}"))?;
    let title = |id: Id| world.note(id).title.clone();
    let find = |i: usize| -> Result<Id, String> {
        let name = words.get(i).ok_or("a name is missing")?;
        world.find(name).ok_or(format!("no note named {name}"))
    };

    match command {
        "check" => {
            let checks = world.checks();
            if as_json {
                let list: Vec<_> = checks.iter().map(|c| json!({"check": c.title, "detail": c.detail, "file": world.note(c.note).path})).collect();
                println!("{}", json!(list));
            } else if checks.is_empty() {
                println!("No problems.");
            } else {
                for c in &checks {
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
        _ => Err(format!("unknown command {command}\n{USAGE}")),
    }
}
